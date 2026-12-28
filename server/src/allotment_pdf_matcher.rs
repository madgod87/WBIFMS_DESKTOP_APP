//! Smart Allotment PDF Folder / ZIP auto-matcher.
//!
//! Matching rule (enforced strictly):
//! 1. DDO Code from Settings MUST appear in the PDF text (mandatory).
//! 2. Canonical Head of Account (HOA) MUST match the allotment row.
//! 3. Exact allotment amount MUST match (integer paise precision).
//! 4. Allotment / Memo date must match within +/- 2 calendar days max.
//!
//! Multi-DDO sub-allotment orders (e.g. `281/DM`) are scoped to the office's DDO block(s)
//! when multiple DDO codes appear in the annexure, and one PDF may attach to multiple rows.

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
            r"(?i)Memo\s*No\.?\s*[:\-]\s*(?:Date\s*[:\-]\s*)?([A-Za-z0-9][A-Za-z0-9/.\-_()&+]{1,48})",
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
        Regex::new(r"(?i)(?:Purpose\s+of\s+(?:Sanction|Grant)|Remarks|\bSub\s*:)\s*[:\-]?\s*([^\r\n]{4,180})")
            .unwrap()
    })
}

fn re_sub_allotment_box() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"(?i)\b((?:Sub[\s\-]*allotment|Re[\s\-]*allotment)\s+of\s+[^\r\n]{8,180})")
            .unwrap()
    })
}

fn re_annexure_ddo_row() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    // Matches WBIFMS annexure row: `<ID> <HOA> <scheme / object text> <amount>`
    R.get_or_init(|| {
        Regex::new(
            r"(?is)\b(\d{4,10})\s+((?:\d{2}-)?\d{4}-\d{2}-\d{3}-\d{2,3}(?:-\d{2,3})?-\d{2}-\d{2}-[VCN0])\b.{0,220}?\s(\d{1,3}(?:,\d{2,3})+|\d{3,11})(?:\.(\d{1,2}))?\b",
        )
        .unwrap()
    })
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

/// Extracts exact `(allotment_id, hoas, exact_amounts_paise)` strictly scoped to our DDO code.
/// Handles both:
/// 1) WBIFMS per-DDO annexure page: `Allotment From DO - ... to - NAAPRA002-...`
/// 2) DDO summary table row: `11. NAAPRA002-BDO, KRISHNAGAR-I 99,000.00`
fn extract_ddo_exact_annexure(
    full_text: &str,
    ddo_upper: &str,
) -> (String, BTreeSet<String>, Vec<i64>) {
    let mut found_id = String::new();
    let mut found_hoas = BTreeSet::new();
    let mut found_amounts: Vec<i64> = Vec::new();
    let mut id_numbers_to_skip: HashSet<i64> = HashSet::new();

    // Strategy 1: Per-DDO annexure block ("Allotment From ... to ... <DDO_CODE>")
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
        let mut block_end = next_allot.min(next_annex).min(block_start + 3500);
        while block_end < full_text.len() && !full_text.is_char_boundary(block_end) {
            block_end += 1;
        }
        let header_end = (block_start + 260).min(block_end);
        let mut he = header_end;
        while he < full_text.len() && !full_text.is_char_boundary(he) {
            he += 1;
        }
        // Only accept this annexure block if our DDO appears as the recipient ("to - <DDO>")
        if contains_ddo_code(&full_text[block_start..he], ddo_upper) {
            let block = &full_text[block_start..block_end];
            for caps in re_annexure_ddo_row().captures_iter(block) {
                let row_id = caps[1].trim().to_string();
                let row_hoa = sanitize_hoa(&caps[2]);
                if let Ok(id_num) = row_id.parse::<i64>() {
                    id_numbers_to_skip.insert(id_num * 100);
                }
                if found_id.is_empty() {
                    found_id = row_id;
                }
                found_hoas.insert(row_hoa);
                if let Some(p) = parse_amount_str_paise(&caps[3], caps.get(4).map(|m| m.as_str())) {
                    if !id_numbers_to_skip.contains(&p) && !found_amounts.contains(&p) {
                        found_amounts.push(p);
                    }
                }
            }
            // Fallback inside our exact annexure block if OCR reordered header/columns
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

    (found_id, found_hoas, found_amounts)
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

    // 2. HOA
    let hoa_accounting = info.hoas.iter().next().cloned().unwrap_or_default();

    // 3. Date & FY
    let allotment_date = info.date_strings.first().cloned().unwrap_or_default();
    let financial_year = if let Some(first_nd) = info.dates.first() {
        derive_fy_from_date(*first_nd)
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
    // Never pull grand total or another DDO's share or Allotment IDs when DDO amount is found.
    let allot_id_paise = wbifms_allotment_id
        .parse::<i64>()
        .ok()
        .and_then(|v| v.checked_mul(100));

    let candidate_paise: Vec<i64> = if !info.ddo_exact_amount_paise.is_empty() {
        info.ddo_exact_amount_paise
            .iter()
            .copied()
            .filter(|p| Some(*p) != allot_id_paise)
            .collect()
    } else {
        let mut labeled: BTreeSet<i64> = BTreeSet::new();
        for caps in re_labeled_amount().captures_iter(full_text) {
            if let Some(p) = parse_amount_str_paise(&caps[1], caps.get(2).map(|m| m.as_str())) {
                if Some(p) != allot_id_paise {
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
                .filter(|p| Some(*p) != allot_id_paise)
                .collect()
        };
        list.sort_by(|a, b| b.cmp(a));
        for p in info.amount_paise_set.iter().rev() {
            if Some(*p) != allot_id_paise && !list.contains(p) && list.len() < 12 {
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

/// Extracts amounts in exact integer paise from text.
fn extract_amounts_paise(text: &str) -> BTreeSet<i64> {
    let mut out = BTreeSet::new();
    for caps in re_amount_any().captures_iter(text) {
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
    let p = sanitize_hoa(pdf_hoa);
    let d = sanitize_hoa(db_hoa);
    if p == d {
        return true;
    }
    // If PDF omitted the 2-digit demand prefix (e.g. `4202-01-800-00-005-53-00-V` vs `15-4202-01-800-005-00-53-00-V`),
    // compare canonicalized 8-tier body (stripping 2-digit demand prefix).
    let strip_demand = |s: &str| -> String {
        let mut parts = s.splitn(2, '-');
        if let (Some(first), Some(rest)) = (parts.next(), parts.next()) {
            if first.len() == 2 && first.bytes().all(|b| b.is_ascii_digit()) {
                return rest.to_string();
            }
        }
        s.to_string()
    };
    let p_body = strip_demand(&p);
    let d_body = strip_demand(&d);
    if p_body == d_body {
        return true;
    }
    // Also handle WBIFMS PDFs swapping/padding 00 between SubHead(3) & GroupSubHead(2)
    let p_with_demand = if d.len() > 3 && d.as_bytes()[2] == b'-' && !p.starts_with(&d[..3]) {
        sanitize_hoa(&format!("{}{}", &d[..3], p_body))
    } else {
        p
    };
    p_with_demand == d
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
    let (ddo_allotment_id, annex_hoas, ddo_exact_amount_paise) = if ddo_matched {
        extract_ddo_exact_annexure(trimmed, &ddo_upper)
    } else {
        (String::new(), BTreeSet::new(), Vec::new())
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

    // Extract Remarks / Purpose: prefer explicit sub-allotment box text, then Purpose/Remarks/Sub:
    let remarks_from_box = re_sub_allotment_box()
        .captures_iter(trimmed)
        .map(|c| c[1].trim().replace(['\n', '\r'], " "))
        .find(|s| {
            let up = s.to_ascii_uppercase();
            !up.contains("AS PER ANNEXURE") && s.len() >= 10
        });
    let remarks = remarks_from_box
        .or_else(|| {
            re_purpose()
                .captures_iter(trimmed)
                .map(|c| c[1].trim().replace(['\n', '\r'], " "))
                .find(|s| {
                    let up = s.to_ascii_uppercase();
                    !up.is_empty() && !up.starts_with("AS PER ANNEXURE") && s.len() >= 4
                })
        })
        .map(|s| s.chars().take(180).collect::<String>())
        .unwrap_or_default();

    // Extract Memo/Allotment dates (prefer labeled dates, fallback to all dates)
    let mut dates_set: BTreeSet<NaiveDate> = BTreeSet::new();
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
    // If multi-DDO slicing missed an HOA header slightly above the annexure table, also include full-text HOAs.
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
        is_multi_ddo,
        scoped_text_used,
    }
}

/// Core pure matcher enforcing the user's strict rule:
/// - DDO Code mandatory match
/// - Canonical HOA mandatory match
/// - Exact Amount mandatory match
/// - Date within +/- 2 calendar days max
pub fn match_extracted_pdf_to_rows(
    info: &ExtractedAllotmentPdfInfo,
    ddo_code: &str,
    rows: &[AllotmentRowForMatch],
) -> Vec<AllotmentPdfMatchCandidate> {
    if !info.has_text || !info.ddo_matched {
        return Vec::new();
    }

    let mut matches = Vec::new();
    for row in rows {
        if row.amount_paise <= 0 {
            continue;
        }
        // 1. Mandatory HOA match
        let hoa_ok = info
            .hoas
            .iter()
            .any(|pdf_hoa| hoa_matches_canonical(pdf_hoa, &row.hoa_accounting));
        if !hoa_ok {
            continue;
        }
        // 2. Mandatory Exact Amount match (integer paise)
        if !info.amount_paise_set.contains(&row.amount_paise) {
            continue;
        }
        // 3. Date match within +/- 2 days max
        let Some(db_date) = row.parsed_date else {
            continue;
        };
        let best_diff = info
            .dates
            .iter()
            .map(|pdf_date| (*pdf_date - db_date).num_days())
            .min_by_key(|d| d.abs());
        let Some(diff) = best_diff else {
            continue;
        };
        if diff.abs() > 2 {
            continue;
        }

        let date_label = if diff == 0 {
            "Date exact".to_string()
        } else if diff > 0 {
            format!("Date +{}d", diff)
        } else {
            format!("Date {}d", diff)
        };
        matches.push(AllotmentPdfMatchCandidate {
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
                if info.is_multi_ddo {
                    " (multi-DDO scoped)"
                } else {
                    ""
                }
            ),
        });
    }

    // Sort exact date matches first, then by allotment date/ID
    matches.sort_by_key(|m| (m.date_diff_days.abs(), m.wbifms_allotment_id.clone()));
    matches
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
            });
            continue;
        }

        let matches = match_extracted_pdf_to_rows(&info, &ddo, &db_rows);
        if matches.is_empty() {
            unmatched_files += 1;
            let draft = extract_suggested_new_allotment(&filename, &text, &info, fy_filter);
            results.push(AllotmentPdfAutoMatchFileResult {
                filename,
                size_bytes,
                status: "UNMATCHED".into(),
                ddo_matched: true,
                extracted_memo_no: info.memo_no,
                extracted_remarks: info.remarks,
                extracted_dates: info.date_strings,
                extracted_hoas: info.hoas.into_iter().collect(),
                message: "DDO matched, no existing row matched — review extracted details below to create new allotment & attach PDF."
                    .into(),
                matches,
                suggested_new_allotment: Some(draft),
            });
        } else {
            matched_files += 1;
            total_row_links += matches.len();
            results.push(AllotmentPdfAutoMatchFileResult {
                filename,
                size_bytes,
                status: "MATCHED".into(),
                ddo_matched: true,
                extracted_memo_no: info.memo_no,
                extracted_remarks: info.remarks,
                extracted_dates: info.date_strings,
                extracted_hoas: info.hoas.into_iter().collect(),
                message: format!("Matched {} allotment row(s).", matches.len()),
                matches,
                suggested_new_allotment: None,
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
    fn enforces_mandatory_ddo_hoa_amount_and_2day_date_window() {
        let text = r#"
Memo No:2459/NZP Memo Date:24/09/2026
Allotment From DO - LD04013-DM, NADIA to - NAAPRA002-BDO, KRISHNAGAR-I
304498 40-2216-03-002-001-35-00-V Banglar Bari (Gramin) 7,980,000.00
Purpose of Grant : BANGLAR BARI PHASE II
"#;
        let row_exact = sample_row("K1", "40-2216-03-002-001-00-35-00-V", "24/09/2026", 7980000.0);
        let row_plus_2 = sample_row("K2", "40-2216-03-002-001-00-35-00-V", "26/09/2026", 7980000.0);
        let row_plus_3 = sample_row("K3", "40-2216-03-002-001-00-35-00-V", "27/09/2026", 7980000.0);
        let row_wrong_amt = sample_row("K4", "40-2216-03-002-001-00-35-00-V", "24/09/2026", 7980001.0);
        let row_wrong_hoa = sample_row("K5", "40-2216-03-789-007-00-35-00-V", "24/09/2026", 7980000.0);

        // Correct DDO matches exact and +/-2 days ONLY
        let info = analyze_allotment_pdf_text(text, "NAAPRA002");
        assert!(info.ddo_matched);
        assert_eq!(info.memo_no, "2459/NZP");
        let matched = match_extracted_pdf_to_rows(
            &info,
            "NAAPRA002",
            &[row_exact.clone(), row_plus_2, row_plus_3, row_wrong_amt, row_wrong_hoa],
        );
        let keys: Vec<&str> = matched.iter().map(|m| m.allotment_key.as_str()).collect();
        assert_eq!(keys, vec!["K1", "K2"]);

        // Wrong DDO MUST return zero matches even when HOA, Amount, and Date match!
        let bad_ddo = analyze_allotment_pdf_text(text, "NAAPRA999");
        assert!(!bad_ddo.ddo_matched);
        assert!(match_extracted_pdf_to_rows(&bad_ddo, "NAAPRA999", &[row_exact]).is_empty());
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
}
