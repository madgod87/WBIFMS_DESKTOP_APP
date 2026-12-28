//! Smart Allotment PDF Folder / ZIP auto-matcher.
//!
//! Matching rule (enforced strictly):
//! 1. DDO Code from Settings MUST appear in the PDF text (mandatory).
//! 2. Canonical Head of Account (HOA) MUST match the allotment row
//!    (handles 8-part, 9-part with extra `-00-`, and demand-less HOAs identically).
//! 3. Exact allotment amount MUST match (integer paise precision).
//! 4. Allotment / Memo date must match within +/- 5 calendar days max
//!    (exact date matches ranked first, then smallest day shift).
//!
//! Supports all four WBIFMS order formats (`A_` Allotment, `S_` Sanction,
//! `G_` Grant-in-Aid, `P_` Projectwise), including multi-DDO annexures,
//! multi-row per-DDO annexures, and `Annexure To Project Based Sanction Cum Allotment of Funds`.

use crate::pdf_parser::sanitize_hoa;
use crate::zip_bundle::extract_zip_archive;
use chrono::NaiveDate;
use regex::Regex;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllotmentPdfMatchCandidate {
    pub allotment_key: String,
    pub wbifms_allotment_id: String,
    pub financial_year: String,
    pub hoa_accounting: String,
    pub allotment_date: String,
    pub allotted_amount: f64,
    pub existing_memo_no: String,
    pub existing_remarks: String,
    pub already_has_pdf: bool,
    pub date_diff_days: i64,
    pub match_reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AllotmentPdfNewAllotmentDraft {
    pub wbifms_allotment_id: String,
    pub hoa_accounting: String,
    pub financial_year: String,
    pub allotment_date: String,
    pub memo_no: String,
    pub agency_name: String,
    pub remarks: String,
    pub allotment_type: String,
    pub allotted_amount: f64,
    #[serde(default)]
    pub extracted_amounts: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllotmentPdfAutoMatchFileResult {
    pub filename: String,
    pub size_bytes: usize,
    pub status: String, // "MATCHED" | "DDO_MISMATCH" | "NO_TEXT" | "UNMATCHED" | "ERROR"
    pub ddo_matched: bool,
    pub extracted_memo_no: String,
    pub extracted_remarks: String,
    pub extracted_dates: Vec<String>,
    pub extracted_hoas: Vec<String>,
    pub message: String,
    pub matches: Vec<AllotmentPdfMatchCandidate>,
    #[serde(default)]
    pub suggested_new_allotment: Option<AllotmentPdfNewAllotmentDraft>,
    #[serde(default)]
    pub suggested_new_allotments: Vec<AllotmentPdfNewAllotmentDraft>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllotmentPdfAutoMatchPreviewResponse {
    pub configured_ddo_code: String,
    pub total_files_scanned: usize,
    pub matched_files: usize,
    pub total_row_links: usize,
    pub ddo_mismatch_files: usize,
    pub no_text_files: usize,
    pub unmatched_files: usize,
    pub files: Vec<AllotmentPdfAutoMatchFileResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllotmentPdfAutoAttachLink {
    pub filename: String,
    pub allotment_key: String,
    #[serde(default)]
    pub fill_memo_no: String,
    #[serde(default)]
    pub fill_remarks: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllotmentPdfNewAllotmentCommit {
    pub filename: String,
    pub wbifms_allotment_id: String,
    pub hoa_accounting: String,
    pub financial_year: String,
    pub allotment_date: String,
    #[serde(default)]
    pub memo_no: String,
    #[serde(default)]
    pub agency_name: String,
    #[serde(default)]
    pub remarks: String,
    #[serde(default)]
    pub allotment_type: String,
    pub allotted_amount: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllotmentPdfAutoAttachSummary {
    pub attached_count: usize,
    pub skipped_existing_count: usize,
    pub memo_filled_count: usize,
    pub remarks_filled_count: usize,
    #[serde(default)]
    pub created_allotments_count: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct AllotmentRowForMatch {
    pub allotment_key: String,
    pub wbifms_allotment_id: String,
    pub financial_year: String,
    pub hoa_accounting: String,
    pub allotment_date: String,
    pub parsed_date: Option<NaiveDate>,
    pub allotted_amount: f64,
    pub amount_paise: i64,
    pub memo_no: String,
    pub remarks: String,
    pub already_has_pdf: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdoAllotmentRow {
    pub id: String,
    pub hoa: String,
    pub amount_paise: i64,
    pub date: Option<NaiveDate>,
}

#[derive(Debug, Clone)]
pub struct ExtractedAllotmentPdfInfo {
    pub ddo_matched: bool,
    pub has_text: bool,
    pub memo_no: String,
    pub remarks: String,
    pub dates: Vec<NaiveDate>,
    pub date_strings: Vec<String>,
    pub hoas: BTreeSet<String>,
    pub amount_paise_set: BTreeSet<i64>,
    pub ddo_allotment_id: String,
    pub ddo_exact_amount_paise: Vec<i64>,
    pub ddo_rows: Vec<DdoAllotmentRow>,
    pub all_seen_id_paise: HashSet<i64>,
    pub is_multi_ddo: bool,
    pub scoped_text_used: bool,
}

fn re_ddo_token() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\b([A-Z]{6}\d{3})\b").unwrap())
}

fn re_hoa_any() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    // Do NOT require word boundaries `\b`: `pdf-extract` glues Budget IDs before Demand
    // and Scheme descriptions immediately after `V`/`C`/`N`
    // (e.g. `20499773-2235-02-001-004-01-12-VDirectorate`).
    R.get_or_init(|| {
        Regex::new(
            r"(?i)(?:\d{2}-)?\d{4}-\d{2}-\d{3}-\d{2,3}(?:-\d{2,3})?-\d{2}-\d{2}-[VCN0]",
        )
        .unwrap()
    })
}

fn re_date_any() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\b(\d{2})[/\-.](\d{2})[/\-.](\d{4})\b").unwrap())
}

fn re_memo_date() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"(?i)(?:Memo\s*Date|Date)\s*[:\-]\s*(\d{2})[/\-.](\d{2})[/\-.](\d{4})\b")
            .unwrap()
    })
}

fn re_memo_no() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(
            r"(?i)Memo\s*No\.?\s*[:\-]\s*(?:Date\s*[:\-]\s*)?([A-Za-z0-9][A-Za-z0-9/.\-_()&+]{0,40}(?:\s+\(\d{1,3}\))?)",
        )
        .unwrap()
    })
}

fn re_amount_any() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?i)(?:Rs\.?|₹)?\s*(\d{1,3}(?:,\d{2,3})+|\d{3,11})(?:\.(\d{1,2}))?").unwrap())
}

fn re_purpose() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(
            r"(?i)(?:Purpose\s+of\s+(?:Sanction|Grant)|\b13\.\s*Purpose[^\r\n:]{0,40}|\b19\.\s*Remarks|\bPurpose\b|\bRemarks\b|Scheme\s+Name)\s*[:\-]\s*([^\r\n]{4,220})",
        )
        .unwrap()
    })
}

fn re_project_name() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"(?i)Project\s*Name\s*[:\-]?\s*([^\r\n]{4,180})").unwrap()
    })
}

fn re_subject_line() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"(?i)(?:\bSubject\b|\bSub)\s*:\s*([^\r\n]{4,180})").unwrap()
    })
}

fn re_sub_allotment_box() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"(?i)\b((?:Sub[\s\-]*allotment|Re[\s\-]*allotment)\s+of\s+[^\r\n]{8,180})")
            .unwrap()
    })
}

fn re_project_annexure_row() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    // Matches Project-Based Annexure row:
    // `<Budget ID> <DD/MM/YYYY Allotment Date> <HOA> <Amount> [UO details...]`
    R.get_or_init(|| {
        Regex::new(
            r"(?i)\b(\d{4,10})\s+(\d{2}[/\-.]\d{2}[/\-.]\d{4})\s+((?:\d{2}-)?\d{4}-\d{2}-\d{3}-\d{2,3}(?:-\d{2,3})?-\d{2}-\d{2}-[VCN0])\s+(\d{1,3}(?:,\d{2,3})+|\d{3,11})(?:\.(\d{1,2}))?\b",
        )
        .unwrap()
    })
}

fn re_annexure_ddo_row() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    // Matches WBIFMS annexure row (even when `pdf-extract` glues `<ID>` to `<Demand>-<Major>` or text to amount).
    // Trailing/leading `-` boundaries are validated in Rust so adjacent rows' newlines are never consumed.
    R.get_or_init(|| {
        Regex::new(
            r"(?is)(\d{4,8})\s*((?:\d{2}-)\d{4}-\d{2}-\d{3}-\d{2,3}(?:-\d{2,3})?-\d{2}-\d{2}-[VCN0]|\d{4}-\d{2}-\d{3}-\d{2,3}(?:-\d{2,3})?-\d{2}-\d{2}-[VCN0]).{0,260}?(\d{1,3}(?:,\d{2,3})+|\d{3,11})(?:\.(\d{1,2}))?",
        )
        .unwrap()
    })
}

fn re_annexure_ddo_row_hoa_first() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    // Handles WBIFMS `A_`/`S_`/`G_` annexures where `pdf-extract` emits `<HOA><ID> <Amount>`
    // (e.g. `59-2204-00-001-003-02-00-V151471 99000Directorate...`).
    R.get_or_init(|| {
        Regex::new(
            r"(?i)((?:\d{2}-)?\d{4}-\d{2}-\d{3}-\d{2,3}(?:-\d{2,3})?-\d{2}-\d{2}-[VCN0])\s*(\d{4,8})\s+(\d{1,3}(?:,\d{2,3})+|\d{3,11})(?:\.(\d{1,2}))?",
        )
        .unwrap()
    })
}

fn re_inline_id() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\b(\d{5,8})\b").unwrap())
}

fn re_standalone_id_line() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^\s*(\d{5,8})\s*$").unwrap())
}

fn re_standalone_amount_line() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^\s*(\d{1,3}(?:,\d{2,3})+|\d{3,11})(?:\.(\d{1,2}))?\s*$").unwrap())
}

fn re_ddo_summary_line() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    // Matches summary row like `11. NAAPRA002-BDO, KRISHNAGAR-I 99,000.00`
    R.get_or_init(|| {
        Regex::new(
            r"(?i)\b([A-Z]{6}\d{3})\b[^\r\n]{0,120}?(\d{1,3}(?:,\d{2,3})+|\d{3,11})\.(\d{2})\b",
        )
        .unwrap()
    })
}

fn parse_amount_str_paise(int_raw: &str, frac_opt: Option<&str>) -> Option<i64> {
    let int_s = int_raw.replace(',', "");
    if int_s.is_empty() || (int_s.starts_with('0') && int_s.len() > 1) {
        return None;
    }
    let whole = int_s.parse::<i64>().ok()?;
    if whole <= 0 || whole > 99_999_999_999 {
        return None;
    }
    let frac = frac_opt
        .map(|fs| {
            if fs.len() == 1 {
                fs.parse::<i64>().unwrap_or(0) * 10
            } else {
                fs.parse::<i64>().unwrap_or(0)
            }
        })
        .unwrap_or(0);
    whole.checked_mul(100).and_then(|v| v.checked_add(frac))
}

fn clean_purpose_text(raw: &str) -> String {
    let mut s = raw.replace(['\n', '\r', '\t'], " ");
    // Collapse multiple spaces
    s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    // Strip trailing boilerplate / OCR-glued next form field
    for marker in [
        " 4. Amount of this",
        " 4.Amount of this",
        " Amount of this Financial",
        " Demand No.",
        " Financial Year",
        " GO25",
        " GO26",
        " GO27",
    ] {
        if let Some(idx) = s.to_ascii_lowercase().find(&marker.to_ascii_lowercase()) {
            s.truncate(idx);
        }
    }
    s.trim().trim_end_matches(['.', ',', ';', '-']).trim().chars().take(180).collect()
}

/// Normalizes Head of Account so Register (9 parts with extra `-00-`),
/// standard PDF annexures (8 parts), Project annexures (`-00-` at pos 4),
/// and demand-less HOAs all produce the exact same match key.
pub fn normalize_hoa_match_key(hoa: &str) -> String {
    let cleaned: String = hoa
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_uppercase()
        .replace(['–', '—', '_'], "-");
    let mut parts: Vec<&str> = cleaned.split('-').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return String::new();
    }
    // Strip 2-digit demand prefix when followed by a 4-digit major head
    if parts.len() >= 8
        && parts[0].len() == 2
        && parts[0].bytes().all(|b| b.is_ascii_digit())
        && parts[1].len() == 4
        && parts[1].bytes().all(|b| b.is_ascii_digit())
    {
        parts.remove(0);
    }
    // After stripping demand, a 9-part WBIFMS HOA becomes 8 parts:
    // Major(0)-SubMajor(1)-Minor(2)-SubHead/00(3)-00/SubHead(4)-Detailed(5)-SubDetailed(6)-VC(7)
    if parts.len() == 8 {
        if parts[4] == "00" {
            parts.remove(4);
        } else if parts[3] == "00" {
            parts.remove(3);
        }
    }
    parts.join("-")
}

/// Strategy 0: Parse `Annexure To Project Based Sanction Cum Allotment of Funds` sections,
/// strictly scoped to `SAO/DDO CODE <target_ddo>` blocks.
/// Captures exact `(Budget ID, Allotment Date, HOA, Amount)` rows and optional meaningful Project Name.
fn extract_project_annexure_rows(
    full_text: &str,
    ddo_upper: &str,
) -> (Vec<DdoAllotmentRow>, Vec<String>) {
    let mut rows: Vec<DdoAllotmentRow> = Vec::new();
    let mut project_names: Vec<String> = Vec::new();
    let upper = full_text.to_ascii_uppercase();

    let mut search_from = 0usize;
    while let Some(rel) = upper[search_from..].find("SAO/DDO CODE") {
        let block_start = search_from + rel;
        let after = block_start + "SAO/DDO CODE".len();
        let next_sao = upper[after..]
            .find("SAO/DDO CODE")
            .map(|i| after + i)
            .unwrap_or(full_text.len());
        let next_total = upper[after..]
            .find("TOTAL AMOUNT")
            .map(|i| after + i)
            .unwrap_or(full_text.len());
        let next_annex = upper[after..]
            .find("ANNEXURE TO PROJECT")
            .map(|i| after + i)
            .unwrap_or(full_text.len());
        let mut block_end = next_sao.min(next_total).min(next_annex).min(block_start + 2500);
        while block_end < full_text.len() && !full_text.is_char_boundary(block_end) {
            block_end += 1;
        }
        let mut header_end = (block_start + 80).min(block_end);
        while header_end < full_text.len() && !full_text.is_char_boundary(header_end) {
            header_end += 1;
        }

        if contains_ddo_code(&full_text[block_start..header_end], ddo_upper) {
            let block = &full_text[block_start..block_end];
            let mut matched_in_block = false;
            for caps in re_project_annexure_row().captures_iter(block) {
                let id = caps[1].trim().to_string();
                let date = parse_ddmmyyyy_naive(&caps[2]);
                let hoa = sanitize_hoa(&caps[3]);
                let Some(amount_paise) =
                    parse_amount_str_paise(&caps[4], caps.get(5).map(|m| m.as_str()))
                else {
                    continue;
                };
                if amount_paise == id.parse::<i64>().unwrap_or(-1) * 100 {
                    continue;
                }
                matched_in_block = true;
                let duplicate = rows.iter().any(|r| {
                    r.id == id
                        && r.amount_paise == amount_paise
                        && normalize_hoa_match_key(&r.hoa) == normalize_hoa_match_key(&hoa)
                });
                if !duplicate {
                    rows.push(DdoAllotmentRow {
                        id,
                        hoa,
                        amount_paise,
                        date,
                    });
                }
            }
            if matched_in_block {
                // Grab nearest preceding Project Name (within ~900 bytes before SAO/DDO CODE)
                let mut look_start = block_start.saturating_sub(900);
                while look_start > 0 && !full_text.is_char_boundary(look_start) {
                    look_start -= 1;
                }
                let prefix = &full_text[look_start..block_start];
                if let Some(caps) = re_project_name().captures_iter(prefix).last() {
                    let pn = clean_purpose_text(&caps[1]);
                    // Keep meaningful human descriptions (ignore bare ID codes like `P2021100000000000978`)
                    if pn.len() >= 6 && pn.contains(' ') && !project_names.contains(&pn) {
                        project_names.push(pn);
                    }
                }
            }
        }
        search_from = block_end.max(after);
    }

    (rows, project_names)
}

/// Extracts exact `(allotment_id, hoas, exact_amounts_paise, structured_rows, project_names)`
/// strictly scoped to our DDO code.
/// Handles:
/// 0) `Annexure To Project Based Sanction Cum Allotment of Funds` (`SAO/DDO CODE <DDO>`)
/// 1) Per-DDO annexure page: `Allotment From DO - ... to - NAAPRA002-...` (multi-row + column-split fallback)
/// 2) DDO summary table row: `11. NAAPRA002-BDO, KRISHNAGAR-I 99,000.00`
fn extract_ddo_exact_annexure(
    full_text: &str,
    ddo_upper: &str,
) -> (
    String,
    BTreeSet<String>,
    Vec<i64>,
    Vec<DdoAllotmentRow>,
    Vec<String>,
    HashSet<i64>,
) {
    let (mut structured_rows, project_names) = extract_project_annexure_rows(full_text, ddo_upper);
    let mut found_id = structured_rows
        .first()
        .map(|r| r.id.clone())
        .unwrap_or_default();
    let mut found_hoas: BTreeSet<String> = structured_rows.iter().map(|r| r.hoa.clone()).collect();
    let mut found_amounts: Vec<i64> = Vec::new();
    for r in &structured_rows {
        if !found_amounts.contains(&r.amount_paise) {
            found_amounts.push(r.amount_paise);
        }
    }
    let mut id_numbers_to_skip: HashSet<i64> = structured_rows
        .iter()
        .filter_map(|r| r.id.parse::<i64>().ok().map(|n| n * 100))
        .collect();

    // Strategy 1: Per-DDO annexure block ("Allotment From ... to ... <DDO_CODE>")
    // Explicitly stops before Project-Based Annexure or DDO Summary sections.
    let upper = full_text.to_ascii_uppercase();
    let mut search_from = 0usize;
    while let Some(rel) = upper[search_from..].find("ALLOTMENT FROM") {
        let block_start = search_from + rel;
        let after = block_start + "ALLOTMENT FROM".len();
        let next_allot = upper[after..]
            .find("ALLOTMENT FROM")
            .map(|i| after + i)
            .unwrap_or(full_text.len());
        let next_annex = upper[after..]
            .find("ANNEXURE OF MEMO")
            .map(|i| after + i)
            .unwrap_or(full_text.len());
        let next_proj = upper[after..]
            .find("ANNEXURE TO PROJECT")
            .map(|i| after + i)
            .unwrap_or(full_text.len());
        let mut block_end = next_allot
            .min(next_annex)
            .min(next_proj)
            .min(block_start + 5000);
        while block_end < full_text.len() && !full_text.is_char_boundary(block_end) {
            block_end += 1;
        }
        let mut he = (block_start + 260).min(block_end);
        while he < full_text.len() && !full_text.is_char_boundary(he) {
            he += 1;
        }
        // Only accept this annexure block if our DDO appears as the recipient ("to - <DDO>")
        if contains_ddo_code(&full_text[block_start..he], ddo_upper) {
            let block = &full_text[block_start..block_end];
            // Skip if this accidentally starts inside the Summary table
            if !block
                .to_ascii_uppercase()
                .contains("SUB-ALLOTING OFFICER / DDO WISE ALLOTED AMOUNT SUMMARY")
            {
                let mut block_row_count = 0usize;
                let block_bytes = block.as_bytes();
                // Pre-collect EVERY 5-8 digit ID immediately adjacent to an HOA inside this DDO block
                // so a sibling row's Allotment ID (e.g. `493281`) can NEVER be mistaken for an amount!
                let hoa_matches: Vec<regex::Match<'_>> = re_hoa_any().find_iter(block).collect();
                for hm in &hoa_matches {
                    // Check digits immediately before HOA (e.g. `493271 55-2702-...` or glued `49327155-2702-...`)
                    let mut look_s = hm.start().saturating_sub(14);
                    while look_s > 0 && !block.is_char_boundary(look_s) {
                        look_s -= 1;
                    }
                    let before = &block[look_s..hm.start()];
                    if let Some(m_id) = re_inline_id().find_iter(before).last() {
                        if let Ok(n) = m_id.as_str().parse::<i64>() {
                            if n >= 10_000 {
                                id_numbers_to_skip.insert(n * 100);
                            }
                        }
                    }
                    // Also handle glued `<ID><Demand>-<Major>` (e.g. `15147159-2204-...`)
                    let before_digits_rev: String = before
                        .chars()
                        .rev()
                        .take_while(|c| c.is_ascii_digit())
                        .collect();
                    if before_digits_rev.len() >= 5 && before_digits_rev.len() <= 8 {
                        let d_str: String = before_digits_rev.chars().rev().collect();
                        if let Ok(n) = d_str.parse::<i64>() {
                            id_numbers_to_skip.insert(n * 100);
                        }
                    }
                    // Check digits immediately after `-V`/`-C`/`-N` (e.g. `59-2204-...-V151471 99000`)
                    let mut look_e = (hm.end() + 12).min(block.len());
                    while look_e < block.len() && !block.is_char_boundary(look_e) {
                        look_e += 1;
                    }
                    let after_hoa = &block[hm.end()..look_e];
                    let after_digits: String = after_hoa
                        .trim_start()
                        .chars()
                        .take_while(|c| c.is_ascii_digit())
                        .collect();
                    if after_digits.len() >= 5 && after_digits.len() <= 8 {
                        if let Ok(n) = after_digits.parse::<i64>() {
                            id_numbers_to_skip.insert(n * 100);
                        }
                    }
                }

                for caps in re_annexure_ddo_row().captures_iter(block) {
                    let Some(m_id) = caps.get(1) else { continue };
                    let Some(m_hoa) = caps.get(2) else { continue };
                    let Some(m_amt) = caps.get(3) else { continue };
                    let id_prev = if m_id.start() > 0 { block_bytes[m_id.start() - 1] } else { b' ' };
                    let amt_prev = if m_amt.start() > 0 { block_bytes[m_amt.start() - 1] } else { b' ' };
                    let amt_end = caps.get(4).map(|f| f.end()).unwrap_or_else(|| m_amt.end());
                    let amt_next = if amt_end < block_bytes.len() { block_bytes[amt_end] } else { b' ' };
                    if id_prev == b'-' || amt_prev == b'-' || amt_next == b'-' || amt_prev.is_ascii_digit() || amt_next.is_ascii_digit() {
                        continue;
                    }
                    // Never allow the row span to cross into another row's HOA
                    if m_hoa.end() < m_amt.start()
                        && re_hoa_any().find(&block[m_hoa.end()..m_amt.start()]).is_some()
                    {
                        continue;
                    }
                    // Never accept a number immediately followed by an HOA (that's the next row's ID!)
                    let mut post_end = (amt_end + 20).min(block.len());
                    while post_end < block.len() && !block.is_char_boundary(post_end) {
                        post_end += 1;
                    }
                    if re_hoa_any().find(&block[amt_end..post_end]).is_some()
                        || block[amt_end..post_end].trim_start().starts_with('-')
                    {
                        continue;
                    }
                    let row_id = m_id.as_str().trim().to_string();
                    let row_hoa = sanitize_hoa(m_hoa.as_str());
                    if let Ok(id_num) = row_id.parse::<i64>() {
                        id_numbers_to_skip.insert(id_num * 100);
                    }
                    let Some(amt_p) =
                        parse_amount_str_paise(m_amt.as_str(), caps.get(4).map(|m| m.as_str()))
                    else {
                        continue;
                    };
                    if id_numbers_to_skip.contains(&amt_p) {
                        continue;
                    }
                    block_row_count += 1;
                    if found_id.is_empty() {
                        found_id = row_id.clone();
                    }
                    found_hoas.insert(row_hoa.clone());
                    if !found_amounts.contains(&amt_p) {
                        found_amounts.push(amt_p);
                    }
                    let exists = structured_rows.iter().any(|r| {
                        r.id == row_id
                            && r.amount_paise == amt_p
                            && normalize_hoa_match_key(&r.hoa) == normalize_hoa_match_key(&row_hoa)
                    });
                    if !exists {
                        structured_rows.push(DdoAllotmentRow {
                            id: row_id,
                            hoa: row_hoa,
                            amount_paise: amt_p,
                            date: None,
                        });
                    }
                }

                // Strategy 1b: Handle `<HOA><ID> <Amount>` column order produced by `pdf-extract` on `A_`/`S_`/`G_` PDFs
                if block_row_count == 0 {
                    for caps in re_annexure_ddo_row_hoa_first().captures_iter(block) {
                        let Some(m_amt) = caps.get(3) else { continue };
                        let amt_end = caps.get(4).map(|f| f.end()).unwrap_or_else(|| m_amt.end());
                        let mut post_end = (amt_end + 20).min(block.len());
                        while post_end < block.len() && !block.is_char_boundary(post_end) {
                            post_end += 1;
                        }
                        if re_hoa_any().find(&block[amt_end..post_end]).is_some()
                            || block[amt_end..post_end].trim_start().starts_with('-')
                        {
                            continue;
                        }
                        let row_hoa = sanitize_hoa(&caps[1]);
                        let row_id = caps[2].trim().to_string();
                        if let Ok(id_num) = row_id.parse::<i64>() {
                            id_numbers_to_skip.insert(id_num * 100);
                        }
                        let Some(amt_p) =
                            parse_amount_str_paise(m_amt.as_str(), caps.get(4).map(|m| m.as_str()))
                        else {
                            continue;
                        };
                        if id_numbers_to_skip.contains(&amt_p) {
                            continue;
                        }
                        block_row_count += 1;
                        if found_id.is_empty() {
                            found_id = row_id.clone();
                        }
                        found_hoas.insert(row_hoa.clone());
                        if !found_amounts.contains(&amt_p) {
                            found_amounts.push(amt_p);
                        }
                        let exists = structured_rows.iter().any(|r| {
                            r.id == row_id
                                && r.amount_paise == amt_p
                                && normalize_hoa_match_key(&r.hoa)
                                    == normalize_hoa_match_key(&row_hoa)
                        });
                        if !exists {
                            structured_rows.push(DdoAllotmentRow {
                                id: row_id,
                                hoa: row_hoa,
                                amount_paise: amt_p,
                                date: None,
                            });
                        }
                    }
                }

                // Strategy 1c: HOA-anchored row slicer for multi-row annexures where IDs/amounts wrap across lines
                if block_row_count == 0 && !hoa_matches.is_empty() {
                    for (idx, hm) in hoa_matches.iter().enumerate() {
                        let row_hoa = sanitize_hoa(hm.as_str());
                        found_hoas.insert(row_hoa.clone());
                        let mut prev_end = if idx == 0 {
                            0
                        } else {
                            hoa_matches[idx - 1].end()
                        };
                        while prev_end < hm.start() && !block.is_char_boundary(prev_end) {
                            prev_end += 1;
                        }
                        let mut next_start = if idx + 1 < hoa_matches.len() {
                            hoa_matches[idx + 1].start()
                        } else {
                            block.len()
                        };
                        while next_start > hm.end() && !block.is_char_boundary(next_start) {
                            next_start -= 1;
                        }
                        // Truncate trailing slice at footer markers
                        let tail_raw = &block[hm.end()..next_start];
                        let tail_up = tail_raw.to_ascii_uppercase();
                        let footer_cut = ["DISTRICT MAGISTRATE", "DM, NADIA", "TOTAL AMOUNT"]
                            .iter()
                            .filter_map(|kw| tail_up.find(kw))
                            .min()
                            .unwrap_or(tail_raw.len());
                        let mut f_end = footer_cut;
                        while f_end > 0 && !tail_raw.is_char_boundary(f_end) {
                            f_end -= 1;
                        }
                        let tail = &tail_raw[..f_end];
                        let before = &block[prev_end..hm.start()];

                        // Extract row ID from right before HOA (or glued after `-V`/`-C`/`-N`)
                        let row_id = re_inline_id()
                            .find_iter(before)
                            .last()
                            .map(|m| m.as_str().to_string())
                            .or_else(|| {
                                let d: String = tail
                                    .trim_start()
                                    .chars()
                                    .take_while(|c| c.is_ascii_digit())
                                    .collect();
                                if (5..=8).contains(&d.len()) {
                                    Some(d)
                                } else {
                                    None
                                }
                            })
                            .unwrap_or_default();
                        if let Ok(n) = row_id.parse::<i64>() {
                            id_numbers_to_skip.insert(n * 100);
                        }

                        // Find valid non-ID amount(s) inside this row's tail slice
                        let mut row_amts: Vec<i64> = Vec::new();
                        let tail_bytes = tail.as_bytes();
                        for caps in re_amount_any().captures_iter(tail) {
                            let Some(m) = caps.get(1) else { continue };
                            let prev_ch = if m.start() > 0 { tail_bytes[m.start() - 1] } else { b' ' };
                            let next_pos = caps.get(2).map(|f| f.end()).unwrap_or_else(|| m.end());
                            let next_ch = if next_pos < tail_bytes.len() { tail_bytes[next_pos] } else { b' ' };
                            if prev_ch == b'-' || next_ch == b'-' {
                                continue;
                            }
                            if let Some(p) =
                                parse_amount_str_paise(m.as_str(), caps.get(2).map(|x| x.as_str()))
                            {
                                if !id_numbers_to_skip.contains(&p) {
                                    row_amts.push(p);
                                }
                            }
                        }
                        if let Some(&amt_p) = row_amts.first() {
                            block_row_count += 1;
                            if found_id.is_empty() && !row_id.is_empty() {
                                found_id = row_id.clone();
                            }
                            if !found_amounts.contains(&amt_p) {
                                found_amounts.push(amt_p);
                            }
                            let exists = structured_rows.iter().any(|r| {
                                r.id == row_id
                                    && r.amount_paise == amt_p
                                    && normalize_hoa_match_key(&r.hoa)
                                        == normalize_hoa_match_key(&row_hoa)
                            });
                            if !exists {
                                structured_rows.push(DdoAllotmentRow {
                                    id: row_id,
                                    hoa: row_hoa,
                                    amount_paise: amt_p,
                                    date: None,
                                });
                            }
                        }
                    }
                }

                // Column-split fallback inside our exact DDO annexure block (handles vertical column ordering)
                if block_row_count == 0 {
                    let mut col_ids: Vec<String> = Vec::new();
                    let mut col_hoas: Vec<String> = Vec::new();
                    let mut col_amts: Vec<i64> = Vec::new();
                    for raw_ln in block.lines() {
                        let ln = raw_ln.trim();
                        if ln.is_empty() {
                            continue;
                        }
                        let up_ln = ln.to_ascii_uppercase();
                        if up_ln.contains("MEMO NO")
                            || up_ln.contains("TREASURY NAME")
                            || up_ln.contains("ALLOTMENT FROM")
                        {
                            continue;
                        }
                        if let Some(m_hoa) = re_hoa_any().find(ln) {
                            let h = sanitize_hoa(m_hoa.as_str());
                            col_hoas.push(h.clone());
                            found_hoas.insert(h);
                            let before = &ln[..m_hoa.start()];
                            if let Some(m_id) = re_inline_id().find(before) {
                                let rid = m_id.as_str().to_string();
                                if let Ok(n) = rid.parse::<i64>() {
                                    id_numbers_to_skip.insert(n * 100);
                                }
                                if !col_ids.contains(&rid) {
                                    col_ids.push(rid);
                                }
                            }
                            let tail = &ln[m_hoa.end()..];
                            if let Some(caps) = re_amount_any().captures_iter(tail).last() {
                                if let Some(p) =
                                    parse_amount_str_paise(&caps[1], caps.get(2).map(|m| m.as_str()))
                                {
                                    if !id_numbers_to_skip.contains(&p) {
                                        col_amts.push(p);
                                    }
                                }
                            }
                        } else if let Some(caps) = re_standalone_id_line().captures(ln) {
                            let rid = caps[1].to_string();
                            if let Ok(n) = rid.parse::<i64>() {
                                id_numbers_to_skip.insert(n * 100);
                            }
                            if !col_ids.contains(&rid) {
                                col_ids.push(rid);
                            }
                        } else if let Some(caps) = re_standalone_amount_line().captures(ln) {
                            if let Some(p) =
                                parse_amount_str_paise(&caps[1], caps.get(2).map(|m| m.as_str()))
                            {
                                if !id_numbers_to_skip.contains(&p) {
                                    col_amts.push(p);
                                }
                            }
                        }
                    }
                    let n = col_ids.len().min(col_hoas.len()).min(col_amts.len());
                    for i in 0..n {
                        if found_id.is_empty() {
                            found_id = col_ids[i].clone();
                        }
                        if !found_amounts.contains(&col_amts[i]) {
                            found_amounts.push(col_amts[i]);
                        }
                        let exists = structured_rows.iter().any(|r| {
                            r.id == col_ids[i]
                                && r.amount_paise == col_amts[i]
                                && normalize_hoa_match_key(&r.hoa)
                                    == normalize_hoa_match_key(&col_hoas[i])
                        });
                        if !exists {
                            structured_rows.push(DdoAllotmentRow {
                                id: col_ids[i].clone(),
                                hoa: col_hoas[i].clone(),
                                amount_paise: col_amts[i],
                                date: None,
                            });
                        }
                    }
                    if found_hoas.is_empty() {
                        for m in re_hoa_any().find_iter(block) {
                            found_hoas.insert(sanitize_hoa(m.as_str()));
                        }
                    }
                    if found_amounts.is_empty() {
                        for p in extract_amounts_paise(block) {
                            if !id_numbers_to_skip.contains(&p) && !found_amounts.contains(&p) {
                                found_amounts.push(p);
                            }
                        }
                    }
                }
            }
        }
        search_from = block_end.max(after);
    }

    // Strategy 2: Summary line fallback ("11. NAAPRA002-BDO, KRISHNAGAR-I 99,000.00")
    if found_amounts.is_empty() {
        for caps in re_ddo_summary_line().captures_iter(full_text) {
            if caps[1].eq_ignore_ascii_case(ddo_upper) {
                if let Some(p) = parse_amount_str_paise(&caps[2], caps.get(3).map(|m| m.as_str())) {
                    if !id_numbers_to_skip.contains(&p) && !found_amounts.contains(&p) {
                        found_amounts.push(p);
                    }
                }
            }
        }
    }

    (found_id, found_hoas, found_amounts, structured_rows, project_names, id_numbers_to_skip)
}

fn re_allotment_id() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(
            r"(?i)(?:Sub[\s\-]*Allotment|Allotment)\s*(?:Id|ID|No\.?)\s*[:\-#]?\s*([A-Za-z0-9][A-Za-z0-9/\-_]{1,28})",
        )
        .unwrap()
    })
}

fn re_agency_from_pdf() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(
            r"(?i)(?:Allotment\s+From\s+DO\s*[-:]\s*[A-Z0-9]+\s*[-–]\s*|Department\s+of\s+|Directorate\s+of\s+)([^\r\n]{3,90})",
        )
        .unwrap()
    })
}

fn re_filename_allot_id() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"(?i)(?:^|[_\-\s])(D-[A-Za-z0-9\-]+|\d{3,8})(?:[_\-\s].*)?\.pdf$").unwrap()
    })
}

fn re_labeled_amount() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(
            r"(?i)(?:Total(?:\s+Amount|\s+Allotted)?|Sanctioned\s+Amount|Allotted\s+Amount|Grand\s+Total|Rs\.?|₹)\s*[:\-]?\s*(\d{1,3}(?:,\d{2,3})+|\d{3,11})(?:\.(\d{1,2}))?",
        )
        .unwrap()
    })
}

fn derive_fy_from_date(nd: NaiveDate) -> String {
    use chrono::Datelike;
    if nd.month() >= 4 {
        format!("{}-{}", nd.year(), nd.year() + 1)
    } else {
        format!("{}-{}", nd.year() - 1, nd.year())
    }
}

fn extract_suggested_new_allotment(
    filename: &str,
    full_text: &str,
    info: &ExtractedAllotmentPdfInfo,
    fy_filter: Option<&str>,
) -> AllotmentPdfNewAllotmentDraft {
    // 1. Allotment ID: prefer DDO-scoped annexure row ID (e.g. `151471`), then explicit PDF label, else filename
    let id_from_text = re_allotment_id()
        .captures_iter(full_text)
        .map(|c| c[1].trim().trim_end_matches(['.', ',', ';']).to_string())
        .find(|cand| {
            let up = cand.to_ascii_uppercase();
            !matches!(up.as_str(), "NO" | "ID" | "DATE" | "DT" | "OF" | "THE")
                && cand.bytes().any(|b| b.is_ascii_digit())
                && parse_ddmmyyyy_naive(cand).is_none()
        });
    let id_from_file = re_filename_allot_id()
        .captures(filename)
        .map(|c| c[1].trim().to_string())
        .filter(|s| parse_ddmmyyyy_naive(s).is_none() && s.len() <= 24);
    let wbifms_allotment_id = if !info.ddo_allotment_id.is_empty() {
        info.ddo_allotment_id.clone()
    } else {
        id_from_text.or(id_from_file).unwrap_or_default()
    };

    // 2. HOA (prefer first structured DDO row)
    let hoa_accounting = info
        .ddo_rows
        .first()
        .map(|r| r.hoa.clone())
        .or_else(|| info.hoas.iter().next().cloned())
        .unwrap_or_default();

    // 3. Date & FY (prefer structured DDO row allotment date if available)
    let first_nd = info
        .ddo_rows
        .iter()
        .find_map(|r| r.date)
        .or_else(|| info.dates.first().copied());
    let allotment_date = first_nd
        .map(|d| d.format("%d/%m/%Y").to_string())
        .or_else(|| info.date_strings.first().cloned())
        .unwrap_or_default();
    let financial_year = if let Some(nd) = first_nd {
        derive_fy_from_date(nd)
    } else {
        let f = fy_filter.unwrap_or("").trim();
        if !f.is_empty() && !f.eq_ignore_ascii_case("ALL") {
            f.to_string()
        } else {
            derive_fy_from_date(chrono::Local::now().date_naive())
        }
    };

    // 4. Agency / Issuing Office
    let agency_name = re_agency_from_pdf()
        .captures(full_text)
        .map(|c| {
            let raw = c[1].trim();
            raw.split(" to ")
                .next()
                .unwrap_or(raw)
                .trim()
                .trim_end_matches(['.', ',', ';', '-'])
                .chars()
                .take(80)
                .collect::<String>()
        })
        .unwrap_or_default();

    // 5. Amounts: ALWAYS prefer exact DDO-scoped annexure/summary amount(s)!
    // Never pull grand total, another DDO's share, or ANY Allotment ID seen in the PDF.
    let allot_id_paise = wbifms_allotment_id
        .parse::<i64>()
        .ok()
        .and_then(|v| v.checked_mul(100));
    let is_id_paise = |p: i64| -> bool {
        Some(p) == allot_id_paise || info.all_seen_id_paise.contains(&p)
    };

    let candidate_paise: Vec<i64> = if !info.ddo_exact_amount_paise.is_empty() {
        info.ddo_exact_amount_paise
            .iter()
            .copied()
            .filter(|p| !is_id_paise(*p))
            .collect()
    } else {
        let mut labeled: BTreeSet<i64> = BTreeSet::new();
        for caps in re_labeled_amount().captures_iter(full_text) {
            if let Some(p) = parse_amount_str_paise(&caps[1], caps.get(2).map(|m| m.as_str())) {
                if !is_id_paise(p) {
                    labeled.insert(p);
                }
            }
        }
        let mut list: Vec<i64> = if !labeled.is_empty() {
            labeled.into_iter().collect()
        } else {
            info.amount_paise_set
                .iter()
                .copied()
                .filter(|p| !is_id_paise(*p))
                .collect()
        };
        list.sort_by(|a, b| b.cmp(a));
        for p in info.amount_paise_set.iter().rev() {
            if !is_id_paise(*p) && !list.contains(p) && list.len() < 12 {
                list.push(*p);
            }
        }
        list
    };
    let extracted_amounts: Vec<f64> = candidate_paise
        .into_iter()
        .take(12)
        .map(|p| (p as f64) / 100.0)
        .collect();
    let allotted_amount = extracted_amounts.first().copied().unwrap_or(0.0);

    AllotmentPdfNewAllotmentDraft {
        wbifms_allotment_id,
        hoa_accounting,
        financial_year,
        allotment_date,
        memo_no: info.memo_no.clone(),
        agency_name,
        remarks: info.remarks.clone(),
        allotment_type: "E-BILLING".to_string(),
        allotted_amount,
        extracted_amounts,
    }
}

/// Builds reviewable new-allotment drafts for EVERY extracted DDO row that did NOT match
/// an existing DB row (supporting multi-allotment orders like `Memo No- 70 (9)` with 11 rows
/// and mixed orders where some rows already exist in DB and others are missing).
pub fn build_suggested_new_allotments(
    filename: &str,
    full_text: &str,
    info: &ExtractedAllotmentPdfInfo,
    fy_filter: Option<&str>,
    matches: &[AllotmentPdfMatchCandidate],
) -> Vec<AllotmentPdfNewAllotmentDraft> {
    if !info.ddo_rows.is_empty() {
        let base_agency = re_agency_from_pdf()
            .captures(full_text)
            .map(|c| {
                let raw = c[1].trim();
                raw.split(" to ")
                    .next()
                    .unwrap_or(raw)
                    .trim()
                    .trim_end_matches(['.', ',', ';', '-'])
                    .chars()
                    .take(80)
                    .collect::<String>()
            })
            .unwrap_or_default();

        let fallback_date = info.date_strings.first().cloned().unwrap_or_default();
        let fallback_fy = if let Some(nd) = info.dates.first() {
            derive_fy_from_date(*nd)
        } else {
            let f = fy_filter.unwrap_or("").trim();
            if !f.is_empty() && !f.eq_ignore_ascii_case("ALL") {
                f.to_string()
            } else {
                derive_fy_from_date(chrono::Local::now().date_naive())
            }
        };

        let mut drafts = Vec::new();
        for row in &info.ddo_rows {
            // Skip rows already matched to an existing DB allotment
            let row_hoa_key = normalize_hoa_match_key(&row.hoa);
            let already_matched = matches.iter().any(|m| {
                let m_paise = (m.allotted_amount * 100.0).round() as i64;
                let id_match = !row.id.is_empty()
                    && m.wbifms_allotment_id.trim().eq_ignore_ascii_case(row.id.trim());
                id_match
                    || (m_paise == row.amount_paise
                        && normalize_hoa_match_key(&m.hoa_accounting) == row_hoa_key)
            });
            if already_matched {
                continue;
            }
            let allotment_date = row
                .date
                .map(|d| d.format("%d/%m/%Y").to_string())
                .unwrap_or_else(|| fallback_date.clone());
            let financial_year = row
                .date
                .map(derive_fy_from_date)
                .unwrap_or_else(|| fallback_fy.clone());
            let amt = (row.amount_paise as f64) / 100.0;
            drafts.push(AllotmentPdfNewAllotmentDraft {
                wbifms_allotment_id: row.id.clone(),
                hoa_accounting: row.hoa.clone(),
                financial_year,
                allotment_date,
                memo_no: info.memo_no.clone(),
                agency_name: base_agency.clone(),
                remarks: info.remarks.clone(),
                allotment_type: "E-BILLING".to_string(),
                allotted_amount: amt,
                extracted_amounts: vec![amt],
            });
        }
        return drafts;
    }

    if matches.is_empty() {
        vec![extract_suggested_new_allotment(filename, full_text, info, fy_filter)]
    } else {
        Vec::new()
    }
}

pub fn parse_ddmmyyyy_naive(raw: &str) -> Option<NaiveDate> {
    let parts: Vec<&str> = raw
        .trim()
        .split(['/', '-', '.'])
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() != 3 {
        return None;
    }
    let d: u32 = parts[0].parse().ok()?;
    let m: u32 = parts[1].parse().ok()?;
    let y: i32 = parts[2].parse().ok()?;
    if !(2000..=2100).contains(&y) {
        return None;
    }
    NaiveDate::from_ymd_opt(y, m, d)
}

fn contains_ddo_code(text: &str, ddo_upper: &str) -> bool {
    if ddo_upper.is_empty() {
        return false;
    }
    let upper = text.to_ascii_uppercase();
    let needle = ddo_upper.as_bytes();
    let hay = upper.as_bytes();
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        if &hay[i..i + needle.len()] == needle {
            let before_ok = i == 0 || !hay[i - 1].is_ascii_alphanumeric();
            let after_ok =
                i + needle.len() == hay.len() || !hay[i + needle.len()].is_ascii_alphanumeric();
            if before_ok && after_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Extracts amounts in exact integer paise from text, skipping hyphen-joined HOA segments (e.g. `59-2204-00-...`).
fn extract_amounts_paise(text: &str) -> BTreeSet<i64> {
    let mut out = BTreeSet::new();
    let bytes = text.as_bytes();
    for caps in re_amount_any().captures_iter(text) {
        let Some(m) = caps.get(1) else { continue };
        let prev_ch = if m.start() > 0 { bytes[m.start() - 1] } else { b' ' };
        let next_pos = caps.get(2).map(|fm| fm.end()).unwrap_or_else(|| m.end());
        let next_ch = if next_pos < bytes.len() { bytes[next_pos] } else { b' ' };
        if prev_ch == b'-' || next_ch == b'-' {
            continue;
        }
        let int_s = caps[1].replace(',', "");
        if int_s.is_empty() || int_s.starts_with('0') && int_s.len() > 1 {
            continue;
        }
        let Ok(whole) = int_s.parse::<i64>() else {
            continue;
        };
        if whole <= 0 || whole > 99_999_999_999 {
            continue;
        }
        let frac = if let Some(fm) = caps.get(2) {
            let fs = fm.as_str();
            if fs.len() == 1 {
                fs.parse::<i64>().unwrap_or(0) * 10
            } else {
                fs.parse::<i64>().unwrap_or(0)
            }
        } else {
            0
        };
        if let Some(p) = whole.checked_mul(100).and_then(|v| v.checked_add(frac)) {
            out.insert(p);
        }
    }
    out
}

/// For multi-DDO annexures (like `281/DM`), collect text slices around our `ddo_code`
/// up to the next distinct DDO code marker so amounts/HOAs from other blocks are excluded.
fn extract_ddo_scoped_sections(full_text: &str, ddo_upper: &str) -> (String, bool) {
    let upper = full_text.to_ascii_uppercase();
    let mut distinct_ddos: HashSet<String> = HashSet::new();
    let mut occurrences: Vec<(usize, String)> = Vec::new();
    for m in re_ddo_token().find_iter(&upper) {
        let code = m.as_str().to_string();
        distinct_ddos.insert(code.clone());
        occurrences.push((m.start(), code));
    }

    if distinct_ddos.len() <= 1 {
        return (full_text.to_string(), false);
    }

    // Collect slices starting near each occurrence of our DDO code in annexure sections
    // (skipping short "Copy forwarded" lines where DDO code isn't present anyway).
    let mut slices = Vec::new();
    for (idx, (pos, code)) in occurrences.iter().enumerate() {
        if code != ddo_upper {
            continue;
        }
        let end = occurrences
            .get(idx + 1)
            .map(|(next_pos, _)| (*next_pos).min(pos + 6000))
            .unwrap_or_else(|| (pos + 6000).min(full_text.len()));
        // Step back slightly to capture headers/HOAs right before the DDO code in table rows
        let start = pos.saturating_sub(250);
        // Safe char boundary slicing
        let mut s = start;
        while s > 0 && !full_text.is_char_boundary(s) {
            s -= 1;
        }
        let mut e = end;
        while e < full_text.len() && !full_text.is_char_boundary(e) {
            e += 1;
        }
        slices.push(&full_text[s..e]);
    }
    if slices.is_empty() {
        (full_text.to_string(), false)
    } else {
        (slices.join("\n---\n"), true)
    }
}

fn hoa_matches_canonical(pdf_hoa: &str, db_hoa: &str) -> bool {
    let p_key = normalize_hoa_match_key(pdf_hoa);
    let d_key = normalize_hoa_match_key(db_hoa);
    if !p_key.is_empty() && p_key == d_key {
        return true;
    }
    let p = sanitize_hoa(pdf_hoa);
    let d = sanitize_hoa(db_hoa);
    if p == d {
        return true;
    }
    // Fallback strip 2-digit demand prefix on sanitized strings
    let strip_demand = |s: &str| -> String {
        let mut parts = s.splitn(2, '-');
        if let (Some(first), Some(rest)) = (parts.next(), parts.next()) {
            if first.len() == 2 && first.bytes().all(|b| b.is_ascii_digit()) {
                return rest.to_string();
            }
        }
        s.to_string()
    };
    strip_demand(&p) == strip_demand(&d)
}

pub fn analyze_allotment_pdf_text(text: &str, ddo_code: &str) -> ExtractedAllotmentPdfInfo {
    let ddo_upper = ddo_code.trim().to_ascii_uppercase();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return ExtractedAllotmentPdfInfo {
            ddo_matched: false,
            has_text: false,
            memo_no: String::new(),
            remarks: String::new(),
            dates: Vec::new(),
            date_strings: Vec::new(),
            hoas: BTreeSet::new(),
            amount_paise_set: BTreeSet::new(),
            ddo_allotment_id: String::new(),
            ddo_exact_amount_paise: Vec::new(),
            ddo_rows: Vec::new(),
            all_seen_id_paise: HashSet::new(),
            is_multi_ddo: false,
            scoped_text_used: false,
        };
    }

    let ddo_matched = contains_ddo_code(trimmed, &ddo_upper);
    let (scoped_text, is_multi_ddo) = if ddo_matched {
        extract_ddo_scoped_sections(trimmed, &ddo_upper)
    } else {
        (String::new(), false)
    };
    let (ddo_allotment_id, annex_hoas, ddo_exact_amount_paise, ddo_rows, project_names, all_seen_id_paise) =
        if ddo_matched {
            extract_ddo_exact_annexure(trimmed, &ddo_upper)
        } else {
            (
                String::new(),
                BTreeSet::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                HashSet::new(),
            )
        };

    // Extract Memo No from full document header/annexure (require at least one digit so prose words like "The" are skipped)
    let memo_no = re_memo_no()
        .captures_iter(trimmed)
        .map(|c| c[1].trim().trim_end_matches(['.', ',', ';']).to_string())
        .find(|m| {
            let up = m.to_ascii_uppercase();
            !matches!(
                up.as_str(),
                "DATE" | "NO" | "DATED" | "DT" | "MEMO" | "NA" | "THE" | "THIS" | "SUB"
            ) && m.bytes().any(|b| b.is_ascii_digit())
                && !up.starts_with("202")
                && parse_ddmmyyyy_naive(m).is_none()
        })
        .unwrap_or_default();

    // Extract Remarks / Purpose:
    // 1) Explicit `Purpose of Sanction:` / `Purpose of Grant:` / `13. Purpose:` / `19. Remarks:` / `Purpose:` / `Remarks:` / `Scheme Name:`
    // 2) Non-boilerplate `Sub-allotment of ...` / `Re-allotment of ...` purpose box
    // 3) Meaningful `Project Name` from our DDO's Project-Based Annexure
    // 4) `Subject:` / `Sub:` fallback
    let is_boilerplate_remark = |s: &str| {
        let up = s.to_ascii_uppercase();
        let alpha_words = up
            .split(|c: char| !c.is_ascii_alphabetic())
            .filter(|w| !w.is_empty() && !matches!(*w, "DATE" | "MEMO" | "NO" | "DT" | "NA" | "NIL" | "NONE" | "THE" | "OF"))
            .count();
        up.is_empty()
            || alpha_words == 0
            || up.starts_with("AS PER ANNEXURE")
            || up.contains("IN FAVOUR OF")
            || up.contains("FINANCIAL POWERS")
            || up.contains("SHALL NOT BE USED")
            || up.contains("IN WORDS")
            || up.contains("OF FUND OF RS")
            || up.contains("SANCTION IS HEREBY ACCORDED")
            || up.contains("MEMO NO")
            || up.contains("MEMO DATE")
            || up.contains("DATE :")
            || up.contains("DATE:")
            || up.contains("SUB-ALLOTING")
            || up.contains("TREASURY NAME")
            || up == "SEE ANNEXURE"
    };
    let explicit_purpose = re_purpose()
        .captures_iter(trimmed)
        .map(|c| clean_purpose_text(&c[1]))
        .find(|s| s.len() >= 4 && !is_boilerplate_remark(s));
    let remarks_from_box = re_sub_allotment_box()
        .captures_iter(trimmed)
        .map(|c| clean_purpose_text(&c[1]))
        .find(|s| s.len() >= 10 && !is_boilerplate_remark(s) && !s.to_ascii_uppercase().contains("AS PER ANNEXURE"));
    let remarks_from_project = project_names
        .iter()
        .find(|s| s.len() >= 6 && !is_boilerplate_remark(s))
        .cloned();
    let remarks_from_subject = re_subject_line()
        .captures_iter(trimmed)
        .map(|c| clean_purpose_text(&c[1]))
        .find(|s| s.len() >= 4 && !is_boilerplate_remark(s));

    let remarks = explicit_purpose
        .or(remarks_from_box)
        .or(remarks_from_project)
        .or(remarks_from_subject)
        .unwrap_or_default();

    // Extract Memo/Allotment dates (prefer Project Annexure exact allotment dates + labeled Memo Dates, fallback to all dates)
    let mut dates_set: BTreeSet<NaiveDate> = BTreeSet::new();
    for r in &ddo_rows {
        if let Some(d) = r.date {
            dates_set.insert(d);
        }
    }
    for caps in re_memo_date().captures_iter(trimmed) {
        let raw = format!("{}/{}/{}", &caps[1], &caps[2], &caps[3]);
        if let Some(d) = parse_ddmmyyyy_naive(&raw) {
            dates_set.insert(d);
        }
    }
    if dates_set.is_empty() {
        for caps in re_date_any().captures_iter(trimmed) {
            let raw = format!("{}/{}/{}", &caps[1], &caps[2], &caps[3]);
            if let Some(d) = parse_ddmmyyyy_naive(&raw) {
                dates_set.insert(d);
            }
        }
    }
    let dates: Vec<NaiveDate> = dates_set.into_iter().collect();
    let date_strings: Vec<String> = dates
        .iter()
        .map(|d| d.format("%d/%m/%Y").to_string())
        .collect();

    // Extract HOAs & Amounts: prefer exact DDO annexure extraction when present!
    let search_target = if is_multi_ddo {
        scoped_text.as_str()
    } else {
        trimmed
    };
    let mut hoas: BTreeSet<String> = if !annex_hoas.is_empty() {
        annex_hoas
    } else {
        let mut hset = BTreeSet::new();
        for m in re_hoa_any().find_iter(search_target) {
            hset.insert(sanitize_hoa(m.as_str()));
        }
        hset
    };
    if hoas.is_empty() && is_multi_ddo {
        for m in re_hoa_any().find_iter(trimmed) {
            hoas.insert(sanitize_hoa(m.as_str()));
        }
    }

    let amount_paise_set: BTreeSet<i64> = if !ddo_exact_amount_paise.is_empty() {
        ddo_exact_amount_paise.iter().copied().collect()
    } else {
        let mut raw_set = extract_amounts_paise(search_target);
        if let Ok(id_num) = ddo_allotment_id.parse::<i64>() {
            raw_set.remove(&(id_num * 100));
        }
        for id_p in &all_seen_id_paise {
            raw_set.remove(id_p);
        }
        raw_set
    };

    let scoped_text_used = is_multi_ddo || !ddo_allotment_id.is_empty();
    ExtractedAllotmentPdfInfo {
        ddo_matched,
        has_text: true,
        memo_no,
        remarks,
        dates,
        date_strings,
        hoas,
        amount_paise_set,
        ddo_allotment_id,
        ddo_exact_amount_paise,
        ddo_rows,
        all_seen_id_paise,
        is_multi_ddo,
        scoped_text_used,
    }
}

/// Core pure matcher enforcing the user's strict rule:
/// - DDO Code mandatory match
/// - Canonical HOA mandatory match (8-part / 9-part / demand-less normalized)
/// - Exact Amount mandatory match (per structured DDO row when available)
/// - Date within +/- 5 calendar days max (exact date ranked first)
pub fn match_extracted_pdf_to_rows(
    info: &ExtractedAllotmentPdfInfo,
    ddo_code: &str,
    rows: &[AllotmentRowForMatch],
) -> Vec<AllotmentPdfMatchCandidate> {
    if !info.has_text || !info.ddo_matched {
        return Vec::new();
    }

    const DATE_TOLERANCE_DAYS: i64 = 5;
    let mut matches: Vec<(bool, AllotmentPdfMatchCandidate)> = Vec::new();

    for row in rows {
        if row.amount_paise <= 0 {
            continue;
        }
        let Some(db_date) = row.parsed_date else {
            continue;
        };

        // Prefer matching directly against structured per-DDO rows `(id, hoa, amount, date)`
        // so multi-row annexures never cross-match wrong HOA/amount pairs.
        let mut best_id_match = false;
        let mut best_diff_opt: Option<i64> = None;

        if !info.ddo_rows.is_empty() {
            for pr in &info.ddo_rows {
                if pr.amount_paise != row.amount_paise {
                    continue;
                }
                if !hoa_matches_canonical(&pr.hoa, &row.hoa_accounting) {
                    continue;
                }
                // Check against row-specific allotment date first, plus memo dates
                let diff_opt = pr
                    .date
                    .into_iter()
                    .chain(info.dates.iter().copied())
                    .map(|pdf_date| (pdf_date - db_date).num_days())
                    .min_by_key(|d| d.abs());
                if let Some(d) = diff_opt {
                    if d.abs() <= DATE_TOLERANCE_DAYS {
                        let id_eq = !pr.id.is_empty()
                            && row.wbifms_allotment_id.trim().eq_ignore_ascii_case(pr.id.trim());
                        let replace = match best_diff_opt {
                            None => true,
                            Some(cur) => (id_eq && !best_id_match) || (id_eq == best_id_match && d.abs() < cur.abs()),
                        };
                        if replace {
                            best_diff_opt = Some(d);
                            best_id_match = id_eq;
                        }
                    }
                }
            }
        } else {
            // Fallback when PDF only had summary table / free text without structured annexure rows
            let hoa_ok = info
                .hoas
                .iter()
                .any(|pdf_hoa| hoa_matches_canonical(pdf_hoa, &row.hoa_accounting));
            if hoa_ok && info.amount_paise_set.contains(&row.amount_paise) {
                best_diff_opt = info
                    .dates
                    .iter()
                    .map(|pdf_date| (*pdf_date - db_date).num_days())
                    .min_by_key(|d| d.abs())
                    .filter(|d| d.abs() <= DATE_TOLERANCE_DAYS);
            }
        }

        let Some(diff) = best_diff_opt else {
            continue;
        };

        let date_label = if diff == 0 {
            "Date exact".to_string()
        } else if diff > 0 {
            format!("Date +{}d", diff)
        } else {
            format!("Date {}d", diff)
        };
        let extra = if best_id_match {
            " (ID+DDO exact)"
        } else if info.is_multi_ddo {
            " (multi-DDO scoped)"
        } else {
            ""
        };
        matches.push((
            best_id_match,
            AllotmentPdfMatchCandidate {
                allotment_key: row.allotment_key.clone(),
                wbifms_allotment_id: row.wbifms_allotment_id.clone(),
                financial_year: row.financial_year.clone(),
                hoa_accounting: row.hoa_accounting.clone(),
                allotment_date: row.allotment_date.clone(),
                allotted_amount: row.allotted_amount,
                existing_memo_no: row.memo_no.clone(),
                existing_remarks: row.remarks.clone(),
                already_has_pdf: row.already_has_pdf,
                date_diff_days: diff,
                match_reason: format!(
                    "DDO {} + HOA + Amount + {}{}",
                    ddo_code.trim().to_ascii_uppercase(),
                    date_label,
                    extra
                ),
            },
        ));
    }

    // Sort ID-exact first, then smallest date difference, then allotment ID
    matches.sort_by_key(|(id_eq, m)| (!*id_eq, m.date_diff_days.abs(), m.wbifms_allotment_id.clone()));
    matches.into_iter().map(|(_, m)| m).collect()
}

/// Expands uploaded `.pdf` and `.zip` entries into a flat `(filename, pdf_bytes)` list.
pub fn expand_pdf_inputs(uploads: Vec<(String, Vec<u8>)>) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out = Vec::new();
    for (name, bytes) in uploads {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".zip") {
            let entries = extract_zip_archive(&bytes)?;
            for (rel_path, entry_bytes) in entries {
                let rel_lower = rel_path.to_ascii_lowercase();
                if rel_lower.contains("__macosx/") || rel_lower.ends_with(".ds_store") {
                    continue;
                }
                let base = rel_path
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or(&rel_path)
                    .to_string();
                if base.starts_with("._") {
                    continue;
                }
                if rel_lower.ends_with(".pdf") && entry_bytes.starts_with(b"%PDF") {
                    out.push((base, entry_bytes));
                }
            }
        } else if lower.ends_with(".pdf") || bytes.starts_with(b"%PDF") {
            let base = name.rsplit(['/', '\\']).next().unwrap_or(&name).to_string();
            out.push((base, bytes));
        }
    }
    Ok(out)
}

pub fn load_allotments_for_matching(
    conn: &Connection,
    fy_filter: Option<&str>,
) -> Result<Vec<AllotmentRowForMatch>, String> {
    let fy = fy_filter.unwrap_or("").trim();
    let mut sql = String::from(
        "SELECT a.allotment_key, a.wbifms_allotment_id, a.financial_year, a.hoa_accounting,
                a.allotment_date, a.allotted_amount, a.memo_no, a.remarks,
                CASE WHEN p.allotment_key IS NOT NULL THEN 1 ELSE 0 END AS has_pdf
         FROM allotments a
         LEFT JOIN allotment_pdfs p ON p.allotment_key = a.allotment_key",
    );
    if !fy.is_empty() && !fy.eq_ignore_ascii_case("ALL") {
        sql.push_str(" WHERE a.financial_year = ?1");
    }
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<AllotmentRowForMatch> {
        let amt: f64 = r.get(5)?;
        let date_str: String = r.get(4)?;
        Ok(AllotmentRowForMatch {
            allotment_key: r.get(0)?,
            wbifms_allotment_id: r.get(1)?,
            financial_year: r.get(2)?,
            hoa_accounting: r.get(3)?,
            parsed_date: parse_ddmmyyyy_naive(&date_str),
            allotment_date: date_str,
            allotted_amount: amt,
            amount_paise: (amt * 100.0).round() as i64,
            memo_no: r.get(6)?,
            remarks: r.get(7)?,
            already_has_pdf: r.get::<_, i64>(8)? != 0,
        })
    };
    let rows = if !fy.is_empty() && !fy.eq_ignore_ascii_case("ALL") {
        stmt.query_map(params![fy], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    } else {
        stmt.query_map([], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };
    Ok(rows)
}

pub fn preview_auto_match_allotment_pdfs(
    conn: &Connection,
    ddo_code: &str,
    fy_filter: Option<&str>,
    uploads: Vec<(String, Vec<u8>)>,
) -> Result<AllotmentPdfAutoMatchPreviewResponse, String> {
    let ddo = ddo_code.trim().to_ascii_uppercase();
    if ddo.is_empty() {
        return Err(
            "DDO Code is not configured. Please set your DDO Code in Settings (F7) before running Smart PDF Auto-Attach (DDO matching is mandatory)."
                .into(),
        );
    }

    let pdf_files = expand_pdf_inputs(uploads)?;
    if pdf_files.is_empty() {
        return Err("No valid PDF files found in the selected folder or ZIP archive.".into());
    }

    let db_rows = load_allotments_for_matching(conn, fy_filter)?;
    let mut results = Vec::with_capacity(pdf_files.len());
    let mut matched_files = 0usize;
    let mut total_row_links = 0usize;
    let mut ddo_mismatch_files = 0usize;
    let mut no_text_files = 0usize;
    let mut unmatched_files = 0usize;

    for (filename, bytes) in pdf_files {
        let size_bytes = bytes.len();
        if !bytes.starts_with(b"%PDF") {
            unmatched_files += 1;
            results.push(AllotmentPdfAutoMatchFileResult {
                filename,
                size_bytes,
                status: "ERROR".into(),
                ddo_matched: false,
                extracted_memo_no: String::new(),
                extracted_remarks: String::new(),
                extracted_dates: Vec::new(),
                extracted_hoas: Vec::new(),
                message: "Not a valid PDF file (%PDF header missing).".into(),
                matches: Vec::new(),
                suggested_new_allotment: None,
                suggested_new_allotments: Vec::new(),
            });
            continue;
        }
        let text = match pdf_extract::extract_text_from_mem(&bytes) {
            Ok(t) => t,
            Err(err) => {
                no_text_files += 1;
                results.push(AllotmentPdfAutoMatchFileResult {
                    filename,
                    size_bytes,
                    status: "ERROR".into(),
                    ddo_matched: false,
                    extracted_memo_no: String::new(),
                    extracted_remarks: String::new(),
                    extracted_dates: Vec::new(),
                    extracted_hoas: Vec::new(),
                    message: format!("Failed extracting text: {}", err),
                    matches: Vec::new(),
                    suggested_new_allotment: None,
                    suggested_new_allotments: Vec::new(),
                });
                continue;
            }
        };

        let info = analyze_allotment_pdf_text(&text, &ddo);
        if !info.has_text {
            no_text_files += 1;
            results.push(AllotmentPdfAutoMatchFileResult {
                filename,
                size_bytes,
                status: "NO_TEXT".into(),
                ddo_matched: false,
                extracted_memo_no: String::new(),
                extracted_remarks: String::new(),
                extracted_dates: Vec::new(),
                extracted_hoas: Vec::new(),
                message: "Scanned/image PDF (no selectable text found). Attach manually.".into(),
                matches: Vec::new(),
                suggested_new_allotment: None,
                suggested_new_allotments: Vec::new(),
            });
            continue;
        }
        if !info.ddo_matched {
            ddo_mismatch_files += 1;
            results.push(AllotmentPdfAutoMatchFileResult {
                filename,
                size_bytes,
                status: "DDO_MISMATCH".into(),
                ddo_matched: false,
                extracted_memo_no: info.memo_no,
                extracted_remarks: info.remarks,
                extracted_dates: info.date_strings,
                extracted_hoas: info.hoas.into_iter().collect(),
                message: format!("Mandatory DDO Code '{}' not found in PDF text.", ddo),
                matches: Vec::new(),
                suggested_new_allotment: None,
                suggested_new_allotments: Vec::new(),
            });
            continue;
        }

        let matches = match_extracted_pdf_to_rows(&info, &ddo, &db_rows);
        let new_drafts = build_suggested_new_allotments(&filename, &text, &info, fy_filter, &matches);
        let first_draft = new_drafts.first().cloned();
        if matches.is_empty() {
            unmatched_files += 1;
            let count = new_drafts.len();
            results.push(AllotmentPdfAutoMatchFileResult {
                filename,
                size_bytes,
                status: "UNMATCHED".into(),
                ddo_matched: true,
                extracted_memo_no: info.memo_no,
                extracted_remarks: info.remarks,
                extracted_dates: info.date_strings,
                extracted_hoas: info.hoas.into_iter().collect(),
                message: if count > 1 {
                    format!(
                        "DDO matched — found {} allotments in this PDF (none in DB yet). Review & select rows to add.",
                        count
                    )
                } else {
                    "DDO matched, no existing row matched — review extracted details below to create new allotment & attach PDF."
                        .into()
                },
                matches,
                suggested_new_allotment: first_draft,
                suggested_new_allotments: new_drafts,
            });
        } else {
            matched_files += 1;
            total_row_links += matches.len();
            let extra_new = new_drafts.len();
            results.push(AllotmentPdfAutoMatchFileResult {
                filename,
                size_bytes,
                status: "MATCHED".into(),
                ddo_matched: true,
                extracted_memo_no: info.memo_no,
                extracted_remarks: info.remarks,
                extracted_dates: info.date_strings,
                extracted_hoas: info.hoas.into_iter().collect(),
                message: if extra_new > 0 {
                    format!(
                        "Matched {} existing row(s) + {} new allotment row(s) to review.",
                        matches.len(),
                        extra_new
                    )
                } else {
                    format!("Matched {} allotment row(s).", matches.len())
                },
                matches,
                suggested_new_allotment: first_draft,
                suggested_new_allotments: new_drafts,
            });
        }
    }

    Ok(AllotmentPdfAutoMatchPreviewResponse {
        configured_ddo_code: ddo,
        total_files_scanned: results.len(),
        matched_files,
        total_row_links,
        ddo_mismatch_files,
        no_text_files,
        unmatched_files,
        files: results,
    })
}

pub fn commit_auto_attach_allotment_pdfs(
    conn: &mut Connection,
    db_path: &Path,
    uploads: Vec<(String, Vec<u8>)>,
    links: &[AllotmentPdfAutoAttachLink],
    new_allotments: &[AllotmentPdfNewAllotmentCommit],
    overwrite_existing: bool,
    fill_blank_memo: bool,
    fill_blank_remarks: bool,
) -> Result<AllotmentPdfAutoAttachSummary, String> {
    use std::collections::HashMap;
    let pdf_files = expand_pdf_inputs(uploads)?;
    let mut by_name: HashMap<String, Vec<u8>> = HashMap::new();
    for (name, bytes) in pdf_files {
        by_name.insert(name.to_ascii_lowercase(), bytes);
    }

    let mut attached_count = 0usize;
    let mut skipped_existing_count = 0usize;
    let mut memo_filled_count = 0usize;
    let mut remarks_filled_count = 0usize;
    let mut created_allotments_count = 0usize;
    let mut errors = Vec::new();

    for link in links {
        let lookup = link.filename.rsplit(['/', '\\']).next().unwrap_or(&link.filename).to_ascii_lowercase();
        let Some(bytes) = by_name.get(&lookup) else {
            errors.push(format!("PDF '{}' not found in uploaded batch.", link.filename));
            continue;
        };

        let existing: Option<(bool, String, String)> = conn
            .query_row(
                "SELECT CASE WHEN p.allotment_key IS NOT NULL THEN 1 ELSE 0 END,
                        a.memo_no, a.remarks
                 FROM allotments a
                 LEFT JOIN allotment_pdfs p ON p.allotment_key = a.allotment_key
                 WHERE a.allotment_key = ?1",
                params![link.allotment_key],
                |r| Ok((r.get::<_, i64>(0)? != 0, r.get(1)?, r.get(2)?)),
            )
            .ok();
        let Some((has_pdf, cur_memo, cur_remarks)) = existing else {
            errors.push(format!("Allotment '{}' not found.", link.allotment_key));
            continue;
        };

        if has_pdf && !overwrite_existing {
            skipped_existing_count += 1;
        } else {
            match crate::db::save_allotment_pdf(
                conn,
                db_path,
                &link.allotment_key,
                &link.filename,
                bytes,
            ) {
                Ok(_) => attached_count += 1,
                Err(e) => {
                    errors.push(format!(
                        "Failed attaching '{}' to '{}': {}",
                        link.filename, link.allotment_key, e
                    ));
                    continue;
                }
            }
        }

        if fill_blank_memo && cur_memo.trim().is_empty() && !link.fill_memo_no.trim().is_empty() {
            if conn
                .execute(
                    "UPDATE allotments SET memo_no = ?1 WHERE allotment_key = ?2",
                    params![link.fill_memo_no.trim(), link.allotment_key],
                )
                .is_ok()
            {
                memo_filled_count += 1;
            }
        }
        if fill_blank_remarks
            && cur_remarks.trim().is_empty()
            && !link.fill_remarks.trim().is_empty()
        {
            if conn
                .execute(
                    "UPDATE allotments SET remarks = ?1 WHERE allotment_key = ?2",
                    params![link.fill_remarks.trim(), link.allotment_key],
                )
                .is_ok()
            {
                remarks_filled_count += 1;
            }
        }
    }

    for item in new_allotments {
        let lookup = item
            .filename
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&item.filename)
            .to_ascii_lowercase();
        let Some(bytes) = by_name.get(&lookup) else {
            errors.push(format!("PDF '{}' not found in uploaded batch.", item.filename));
            continue;
        };
        let allot_id = item.wbifms_allotment_id.trim();
        if allot_id.is_empty() {
            errors.push(format!("'{}': Allotment ID is required to create new allotment.", item.filename));
            continue;
        }
        if item.hoa_accounting.trim().is_empty() || item.allotted_amount <= 0.0 {
            errors.push(format!(
                "'{}': HOA and positive Allotted Amount are required.",
                item.filename
            ));
            continue;
        }
        let manual = crate::models::ManualAllotmentInput {
            wbifms_allotment_id: allot_id.to_string(),
            hoa_raw_or_accounting: item.hoa_accounting.trim().to_string(),
            hoa_description: None,
            financial_year: item.financial_year.trim().to_string(),
            allotment_date: item.allotment_date.trim().to_string(),
            memo_no: item.memo_no.trim().to_string(),
            agency_name: item.agency_name.trim().to_string(),
            remarks: item.remarks.trim().to_string(),
            allotment_type: if item.allotment_type.trim().is_empty() {
                "E-BILLING".to_string()
            } else {
                item.allotment_type.trim().to_string()
            },
            allotted_amount: item.allotted_amount,
            withdrawal: 0.0,
        };
        match crate::db::add_manual_allotment(conn, &manual) {
            Ok(created) => {
                created_allotments_count += 1;
                match crate::db::save_allotment_pdf(
                    conn,
                    db_path,
                    &created.allotment_key,
                    &item.filename,
                    bytes,
                ) {
                    Ok(_) => attached_count += 1,
                    Err(e) => errors.push(format!(
                        "Created allotment '{}' but failed attaching PDF '{}': {}",
                        created.wbifms_allotment_id, item.filename, e
                    )),
                }
            }
            Err(e) => errors.push(format!(
                "Failed creating allotment '{}' from '{}': {}",
                allot_id, item.filename, e
            )),
        }
    }

    Ok(AllotmentPdfAutoAttachSummary {
        attached_count,
        skipped_existing_count,
        memo_filled_count,
        remarks_filled_count,
        created_allotments_count,
        errors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_row(key: &str, hoa: &str, date: &str, amt: f64) -> AllotmentRowForMatch {
        AllotmentRowForMatch {
            allotment_key: key.into(),
            wbifms_allotment_id: "2294".into(),
            financial_year: "2026-2027".into(),
            hoa_accounting: hoa.into(),
            allotment_date: date.into(),
            parsed_date: parse_ddmmyyyy_naive(date),
            allotted_amount: amt,
            amount_paise: (amt * 100.0).round() as i64,
            memo_no: String::new(),
            remarks: String::new(),
            already_has_pdf: false,
        }
    }

    #[test]
    fn enforces_mandatory_ddo_hoa_amount_and_5day_date_window() {
        let text = r#"
Memo No:2459/NZP Memo Date:24/09/2026
Allotment From DO - LD04013-DM, NADIA to - NAAPRA002-BDO, KRISHNAGAR-I
304498 40-2216-03-002-001-35-00-V Banglar Bari (Gramin) 7,980,000.00
Purpose of Grant : BANGLAR BARI PHASE II
"#;
        let row_exact = sample_row("K1", "40-2216-03-002-001-00-35-00-V", "24/09/2026", 7980000.0);
        let row_plus_5 = sample_row("K2", "40-2216-03-002-001-00-35-00-V", "29/09/2026", 7980000.0);
        let row_plus_6 = sample_row("K3", "40-2216-03-002-001-00-35-00-V", "30/09/2026", 7980000.0);
        let row_wrong_amt = sample_row("K4", "40-2216-03-002-001-00-35-00-V", "24/09/2026", 7980001.0);
        let row_wrong_hoa = sample_row("K5", "40-2216-03-789-007-00-35-00-V", "24/09/2026", 7980000.0);

        // Correct DDO matches exact and +/-5 days ONLY
        let info = analyze_allotment_pdf_text(text, "NAAPRA002");
        assert!(info.ddo_matched);
        assert_eq!(info.memo_no, "2459/NZP");
        let matched = match_extracted_pdf_to_rows(
            &info,
            "NAAPRA002",
            &[row_exact.clone(), row_plus_5, row_plus_6, row_wrong_amt, row_wrong_hoa],
        );
        let keys: Vec<&str> = matched.iter().map(|m| m.allotment_key.as_str()).collect();
        assert_eq!(keys, vec!["K1", "K2"]);

        // Wrong DDO MUST return zero matches even when HOA, Amount, and Date match!
        let bad_ddo = analyze_allotment_pdf_text(text, "NAAPRA999");
        assert!(!bad_ddo.ddo_matched);
        assert!(match_extracted_pdf_to_rows(&bad_ddo, "NAAPRA999", &[row_exact]).is_empty());
    }

    #[test]
    fn parses_project_based_annexure_and_multi_row_ddo_orders() {
        // Reproduces real 732/ICD(N) PDF with 4 distinct rows under NAAPRA002
        let text_732 = r#"
Memo No : Date: 732/ICD(N)
18/12/2025
3. Purpose of Sanction: RIDF-XXVI
4. Amount of this Financial Sanction : Rs. 4024344
Sub-Alloting Officer / DDO wise Alloted Amount Summary
1. NAAPRA002-BDO, KRISHNAGAR-I 4,024,344.00
Annexure of Memo No- 732/ICD(N) Date- 18/12/2025
Allotment From DO - LD04013-DM, NADIA to - NAAPRA002-BDO, KRISHNAGAR-I
Treasury Name : KrishnaNagar-I Treasury
390659 74-4235-02-102-012-53-00-V Implementation of RIDF Projects 1015140
390655 74-4235-02-102-012-53-00-V Implementation of RIDF Projects 1013188
390656 74-4235-02-102-012-53-00-V Implementation of RIDF Projects 984786
390658 74-4235-02-102-012-53-00-V Implementation of RIDF Projects 1011230
4,024,344.00
Annexure To Project Based Sanction Cum Allotment of Funds
Memo No 732/ICD(N) Date- 18/12/2025
Project Id C232414865M017 Project Name P2021100000000000978
SAO/DDO CODE NAAPRA002 SAO/DDO NAME - BDO, KRISHNAGAR-I Treasury KrishnaNagar-I
Budget ID Allotment Date HOA Amount UO details
390655 18/12/2025 74-4235-02-102-00-012-53-00-V 1013188 FR2526119160FA00 - dt. 15/12/2025
Total Amount 1013188
"#;
        let info = analyze_allotment_pdf_text(text_732, "NAAPRA002");
        assert!(info.ddo_matched);
        assert_eq!(info.memo_no, "732/ICD(N)");
        assert_eq!(info.remarks, "RIDF-XXVI");
        assert_eq!(info.ddo_rows.len(), 4);

        let r1 = sample_row("R1", "74-4235-02-102-012-00-53-00-V", "18/12/2025", 1015140.0);
        let r2 = sample_row("R2", "74-4235-02-102-012-00-53-00-V", "18/12/2025", 1013188.0);
        let r3 = sample_row("R3", "74-4235-02-102-012-00-53-00-V", "18/12/2025", 984786.0);
        let r4 = sample_row("R4", "74-4235-02-102-012-00-53-00-V", "18/12/2025", 1011230.0);
        let r_wrong_total = sample_row("RTOT", "74-4235-02-102-012-00-53-00-V", "18/12/2025", 4024344.0);
        let matched = match_extracted_pdf_to_rows(&info, "NAAPRA002", &[r1, r2, r3, r4, r_wrong_total]);
        let keys: BTreeSet<&str> = matched.iter().map(|m| m.allotment_key.as_str()).collect();
        assert_eq!(keys, BTreeSet::from(["R1", "R2", "R3", "R4"]));

        // Reproduces real 281(21)/Dev PDF with Memo Date 24/03/2026 & Project Allotment Date 27/03/2026
        let text_281 = r#"
Memo No : Date: 281(21)/Dev
24/03/2026
3. Purpose of Sanction: Contingency allotment of APAS scheme
Annexure To Project Based Sanction Cum Allotment of Funds
Memo No 281(21)/Dev Date- 24/03/2026
Project Id PS252646135S000 Project Name Contingency Fund for APAS for Nadia
SAO/DDO CODE NAAPRA002 SAO/DDO NAME - BDO, KRISHNAGAR-I Treasury KrishnaNagar-I
Budget ID Allotment Date HOA Amount UO details
556668 27/03/2026 71-2515-00-001-00-020-27-00-V 100000 FR2526120355FA00 - dt. 26/12/2025
SAO/DDO CODE NAAPRA003 SAO/DDO NAME - BDO, KRISHNAGAR-II Treasury KrishnaNagar-I
556669 27/03/2026 71-2515-00-001-00-020-27-00-V 100000 FR2526120355FA00 - dt. 26/12/2025
Total Amount 200000
"#;
        let info_281 = analyze_allotment_pdf_text(text_281, "NAAPRA002");
        assert_eq!(info_281.memo_no, "281(21)/Dev");
        assert_eq!(info_281.ddo_rows.len(), 1);
        assert_eq!(info_281.ddo_rows[0].id, "556668");
        assert_eq!(info_281.ddo_rows[0].amount_paise, 10_000_000);
        let row_reg = sample_row("K556668", "71-2515-00-001-020-00-27-00-V", "27/03/2026", 100000.0);
        let m281 = match_extracted_pdf_to_rows(&info_281, "NAAPRA002", &[row_reg]);
        assert_eq!(m281.len(), 1);
        assert_eq!(m281[0].date_diff_days, 0);

        // HOA normalization checks across 8-part, 9-part (-00- at pos 4 or 5), and demand-less
        assert_eq!(
            normalize_hoa_match_key("40-2515-00-198-026-00-36-00-V"),
            normalize_hoa_match_key("40-2515-00-198-026-36-00-V")
        );
        assert_eq!(
            normalize_hoa_match_key("15-4202-01-800-00-005-53-00-V"),
            normalize_hoa_match_key("4202-01-800-00-005-53-00-V")
        );
        assert_eq!(
            normalize_hoa_match_key("40-5054-04-337-00-031-53-00-V"),
            normalize_hoa_match_key("40-5054-04-337-031-53-00-V")
        );
    }

    #[test]
    fn handles_demand_less_hoa_in_project_sanction_pdf() {
        let text = r#"
Memo No:866/SSM Memo Date:07/08/2026
1. NAAPRA002-BDO, KRISHNAGAR-I 1,007,679.00
Head(s) of Account(s): 4202-01-800-00-005-53-00-V
Purpose of Sanction: For Infrastructure Development Work at Krishnagar High School
"#;
        let row = sample_row("K1571", "15-4202-01-800-005-00-53-00-V", "08/08/2026", 1007679.0);
        let info = analyze_allotment_pdf_text(text, "NAAPRA002");
        let matched = match_extracted_pdf_to_rows(&info, "NAAPRA002", &[row]);
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].date_diff_days, -1);
    }

    #[test]
    fn extracts_exact_ddo_share_and_id_from_multi_ddo_sub_allotment_pdf() {
        let text = r#"
Memo No : 100/SHG&SE/25 Date : 22/05/2025
SUB- ALLOTMENT ORDER
Sub: Allotment of fund under Major Head- 2204 - Self-Help Group & Self-Employment for the financial Year 2025 - 2026
Sanction is hereby accorded to the re-allotment of fund of Rs. 1611000 (in words Rs. Sixteen Lakh Eleven Thousand Only. ) under various Heads of accounts in favour of to the Sub-Allotting Officers/DDOs as per annexure enclosed to meet the expenditure related to their own establishment and/or establishment, within their financial powers.
Sub-allotment of remuneration of SHGSE Supervisors for the period April 2025 to June 2025
Sub-Alloting Officer / DDO wise Alloted Amount Summary
4. NAAHMA001-D.M. & COLLECTOR, NADIA 149,400.00
11. NAAPRA002-BDO, KRISHNAGAR-I 99,000.00
12. NAAPRA005-B.D.O, NABADWIP 102,000.00
1,611,000.00
Annexure of Memo No- 100/SHG&SE/25 Date- 22/05/2025
Allotment From DO - LD04013-DM, NADIA to - NAAHMA001-D.M. & COLLECTOR, NADIA
Treasury Name : KrishnaNagar-I Treasury
ID Head of Account Scheme Description Object of Expenditure Alloted Amount
151469 59-2204-00-001-003-02-00-V Directorate of Self-Help Group and Self Employment (SHG& SE) Wages 149400
149,400.00
Annexure of Memo No- 100/SHG&SE/25 Date- 22/05/2025
Allotment From DO - LD04013-DM, NADIA to - NAAPRA002-BDO, KRISHNAGAR-I
Treasury Name : KrishnaNagar-I Treasury
ID Head of Account Scheme Description Object of Expenditure Alloted Amount
151471 59-2204-00-001-003-02-00-V Directorate of Self-Help Group and Self Employment (SHG& SE) Wages 99000
99,000.00
Annexure of Memo No- 100/SHG&SE/25 Date- 22/05/2025
Allotment From DO - LD04013-DM, NADIA to - NAAPRA003-BDO, KRISHNAGAR-II DEVELOPMENT BLOCK, NADIA
Treasury Name : KrishnaNagar-I Treasury
ID Head of Account Scheme Description Object of Expenditure Alloted Amount
151472 59-2204-00-001-003-02-00-V Directorate of Self-Help Group and Self Employment (SHG& SE) Wages 83400
83,400.00
"#;
        let info = analyze_allotment_pdf_text(text, "NAAPRA002");
        assert!(info.ddo_matched);
        assert_eq!(info.memo_no, "100/SHG&SE/25");
        assert_eq!(info.ddo_allotment_id, "151471");
        assert_eq!(info.ddo_exact_amount_paise, vec![9_900_000]);
        assert!(info.remarks.starts_with("Sub-allotment of remuneration of SHGSE Supervisors"));

        // Ensure explicit `Purpose of Sanction:` beats any incidental sub-allotment box text
        let proj = "Sub-allotment of fund in favour of DDOs\nPurpose of Sanction: School Boundary Wall Construction\nSub: Minor grant";
        let proj_info = analyze_allotment_pdf_text(proj, "NAAPRA002");
        assert_eq!(proj_info.remarks, "School Boundary Wall Construction");

        // Ensure plain `Purpose:` / `Remarks:` labels also extract cleanly
        let plain = "Remarks: Road Repair Phase III\nDDO NAAPRA002";
        let plain_info = analyze_allotment_pdf_text(plain, "NAAPRA002");
        assert_eq!(plain_info.remarks, "Road Repair Phase III");

        let draft = extract_suggested_new_allotment(
            "A_100-SHG&SE-25_22-05-2025.pdf",
            text,
            &info,
            Some("2025-2026"),
        );
        assert_eq!(draft.wbifms_allotment_id, "151471");
        assert_eq!(draft.hoa_accounting, "59-2204-00-001-003-00-02-00-V");
        assert_eq!(draft.memo_no, "100/SHG&SE/25");
        assert_eq!(draft.allotted_amount, 99000.0);
        assert_eq!(draft.extracted_amounts, vec![99000.0]);
        assert_eq!(draft.financial_year, "2025-2026");
    }

    #[test]
    fn matches_real_allotment_pdfs_when_env_dir_set() {
        let Ok(dir) = std::env::var("WBIFMS_ALLOT_PDF_TEST_DIR") else {
            return;
        };
        let p2294 = std::path::Path::new(&dir).join("40-2216-03-002-001-00-35-00-V_2294.pdf");
        let p1571 = std::path::Path::new(&dir).join("15-4202-01-800-005-00-53-00-V_1571.pdf");
        let p1535 = std::path::Path::new(&dir).join("73-2235-02-001-004-00-01-12-V_1535.pdf");
        let rows = vec![
            sample_row("K2294", "40-2216-03-002-001-00-35-00-V", "24/09/2026", 7980000.0),
            sample_row("K1571", "15-4202-01-800-005-00-53-00-V", "07/08/2026", 1007679.0),
            sample_row("K1535", "73-2235-02-001-004-00-01-12-V", "05/08/2026", 1000.0),
        ];
        for (label, path, exp_memo, exp_key) in [
            ("2294", p2294, "2459/NZP", "K2294"),
            ("1571", p1571, "866/SSM", "K1571"),
            ("1535", p1535, "281/DM", "K1535"),
        ] {
            if !path.exists() {
                continue;
            }
            let bytes = std::fs::read(&path).unwrap();
            let text = pdf_extract::extract_text_from_mem(&bytes).unwrap();
            let info = analyze_allotment_pdf_text(&text, "NAAPRA002");
            let matched = match_extracted_pdf_to_rows(&info, "NAAPRA002", &rows);
            println!(
                "REAL {} | ddo={} multi={} memo={} dates={:?} hoas={:?} matched={:?}",
                label,
                info.ddo_matched,
                info.is_multi_ddo,
                info.memo_no,
                info.date_strings,
                info.hoas,
                matched.iter().map(|m| &m.allotment_key).collect::<Vec<_>>()
            );
            assert!(info.ddo_matched, "{}: DDO failed", label);
            assert_eq!(info.memo_no, exp_memo, "{}: memo mismatch", label);
            assert!(
                matched.iter().any(|m| m.allotment_key == exp_key),
                "{}: expected key {} not matched",
                label,
                exp_key
            );
        }
    }

    #[test]
    fn parses_multi_row_same_ddo_never_uses_id_as_amount_and_filters_memo_remarks() {
        // Reproduces real screenshot `Memo No- 70 (9) Date- 27/02/2026` with 11 rows + sibling ID `493281`
        let text = r#"
Memo No : Date :Memo No :
70 (9)
Date- 27/02/2026
Purpose: Date :Memo No :
Annexure of Memo No- 70 (9) Date- 27/02/2026
Allotment From SDO - WI05151- AE (AI) KRISHNAGAR -I (AI) SUBDIVISION to - NAAPRA002-BDO, KRISHNAGAR-I
Treasury Name : KrishnaNagar-I Treasury
ID Head of Account Scheme Description Object of Expenditure Alloted Amount
493271 55-2702-03-103-001-01-01-V Deep Tubewell Irrigation [WI] Pay 3000000
493272 55-2702-03-103-001-01-01-V Deep Tubewell Irrigation [WI] Pay 1850000
493274 55-2702-03-103-001-01-02-V Deep Tubewell Irrigation [WI] Dearness Allowance 300000
493273 55-2702-03-103-001-01-02-V Deep Tubewell Irrigation [WI] Dearness Allowance 450000
493319 55-2702-03-103-001-01-03-V Deep Tubewell Irrigation [WI] House Rent Allowance 30000
493276 55-2702-03-103-001-01-03-V Deep Tubewell Irrigation [WI] House Rent Allowance 100000
493275 55-2702-03-103-001-01-03-V Deep Tubewell Irrigation [WI] House Rent Allowance 272120
493277 55-2702-03-103-001-01-04-V Deep Tubewell Irrigation [WI] Ad-hoc Bonus 8500
493278 55-2702-03-103-001-01-07-V Deep Tubewell Irrigation [WI] Other Allowance 4500
493280 55-2702-03-103-001-01-12-V Deep Tubewell Irrigation [WI] Medical Allowance 8000
493279 55-2702-03-103-001-01-12-V Deep Tubewell Irrigation [WI] Medical Allowance 3000
493281 55-2702-03-103-001-01-12-V
DISTRICT MAGISTRATE NADIA
"#;
        let info = analyze_allotment_pdf_text(text, "NAAPRA002");
        assert!(info.ddo_matched);
        assert_eq!(info.memo_no, "70 (9)");
        assert_eq!(info.remarks, "", "Boilerplate 'Date :Memo No :' must be rejected!");
        assert_eq!(info.ddo_rows.len(), 11, "Expected all 11 rows extracted for NAAPRA002");
        assert!(!info.all_seen_id_paise.is_empty());
        assert!(info.all_seen_id_paise.contains(&(493281 * 100)));
        for r in &info.ddo_rows {
            assert_ne!(r.amount_paise, 493281 * 100, "Sibling ID 493281 must NEVER be treated as amount");
            assert_ne!(r.amount_paise, 493280 * 100);
        }

        // Mixed case: 2 rows already exist in DB -> remaining 9 returned as new drafts!
        let db_existing = vec![
            sample_row("EX1", "55-2702-03-103-001-01-01-V", "27/02/2026", 3000000.0),
            sample_row("EX2", "55-2702-03-103-001-01-12-V", "27/02/2026", 3000.0),
        ];
        let matched = match_extracted_pdf_to_rows(&info, "NAAPRA002", &db_existing);
        assert_eq!(matched.len(), 2);
        let drafts = build_suggested_new_allotments("memo70_2008.pdf", text, &info, Some("2025-2026"), &matched);
        assert_eq!(drafts.len(), 9, "Expected 9 remaining unmatched allotments as review drafts");
        assert!(drafts.iter().all(|d| d.allotted_amount != 493281.0));
        assert!(drafts.iter().any(|d| d.wbifms_allotment_id == "493272" && d.allotted_amount == 1850000.0));
        assert!(drafts.iter().any(|d| d.wbifms_allotment_id == "493275" && d.allotted_amount == 272120.0));
        assert!(drafts.iter().any(|d| d.wbifms_allotment_id == "493280" && d.allotted_amount == 8000.0));
    }

    #[test]
    fn parses_real_uploaded_batch_when_env_dir_set() {
        let Ok(dir) = std::env::var("WBIFMS_RESEARCH_PDF_DIR") else {
            return;
        };
        let entries: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .map(|ext| ext.eq_ignore_ascii_case("pdf"))
                    .unwrap_or(false)
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.starts_with("media_1798482446") || n.starts_with("media_1798477048"))
                        .unwrap_or(false)
            })
            .collect();
        assert!(!entries.is_empty(), "No matching uploaded PDFs found");
        let mut parsed_ok = 0usize;
        for path in entries {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            let bytes = std::fs::read(&path).unwrap();
            let text = match pdf_extract::extract_text_from_mem(&bytes) {
                Ok(t) => t,
                Err(e) => {
                    println!("ERR {} => {}", name, e);
                    continue;
                }
            };
            let info = analyze_allotment_pdf_text(&text, "NAAPRA002");
            let draft = extract_suggested_new_allotment(&name, &text, &info, Some("2025-2026"));
            assert!(!info.ddo_rows.is_empty(), "{}: expected >=1 structured DDO row", name);
            println!(
                "PDF {} | ddo={} | memo='{}' | rows={} | amts={:?} | id='{}' | hoa='{}' | dt='{}' | rem='{}'",
                name,
                info.ddo_matched,
                info.memo_no,
                info.ddo_rows.len(),
                draft.extracted_amounts,
                draft.wbifms_allotment_id,
                draft.hoa_accounting,
                draft.allotment_date,
                draft.remarks
            );
            assert!(info.ddo_matched, "{}: NAAPRA002 not matched", name);
            assert!(!info.memo_no.is_empty(), "{}: memo missing", name);
            assert!(!draft.extracted_amounts.is_empty(), "{}: no DDO amount extracted", name);
            assert!(!draft.hoa_accounting.is_empty(), "{}: no HOA extracted", name);
            assert!(!info.remarks.is_empty(), "{}: remarks/purpose empty", name);
            parsed_ok += 1;
        }
        assert!(parsed_ok >= 15, "Expected >=15 real PDFs parsed, got {}", parsed_ok);
    }
}
