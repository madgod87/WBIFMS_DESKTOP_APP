use crate::models::{ParsedAllotmentRow, PdfParsePreview};
use pdf_extract::{output_doc, Document, MediaBox, OutputDev, OutputError, Transform};
use regex::Regex;
use std::path::Path;
use std::sync::OnceLock;

/// Normalizes WBIFMS Head of Account strings (removes line breaks, extra spaces,
/// fixes wrapped hyphens, and formats raw compact WBIFMS HOA codes cleanly).
///
/// Examples:
/// - `"2053-00-093-00-\n001-13-02-V"` -> `"2053-00-093-00-001-13-02-V"`
/// - `"205300093000011302V"` -> `"2053-00-093-00-001-13-02-V"`
pub fn sanitize_hoa(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase()
        .replace(['–', '—', '_'], "-");

    if cleaned.is_empty() {
        return String::new();
    }

    // Already hyphenated -> collapse repeated hyphens and normalize 9-tier WBIFMS shorthand/swapped HOAs
    if cleaned.contains('-') {
        let parts: Vec<String> = cleaned
            .split('-')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect();
        return canonicalize_wbifms_hoa_parts(&parts);
    }

    // Raw 19-char WBIFMS string: 4-2-3-2-3-2-2-1 (e.g. 2053 00 093 00 001 13 02 V)
    if cleaned.len() == 19 && cleaned[..18].chars().all(|c| c.is_ascii_digit()) {
        return format!(
            "{}-{}-{}-{}-{}-{}-{}-{}",
            &cleaned[0..4],
            &cleaned[4..6],
            &cleaned[6..9],
            &cleaned[9..11],
            &cleaned[11..14],
            &cleaned[14..16],
            &cleaned[16..18],
            &cleaned[18..19]
        );
    }

    // Raw 17-char WBIFMS string: 4-2-3-3-2-2-1 (e.g. 2053 00 093 001 13 02 V)
    if cleaned.len() == 17 && cleaned[..16].chars().all(|c| c.is_ascii_digit()) {
        return format!(
            "{}-{}-{}-{}-{}-{}-{}",
            &cleaned[0..4],
            &cleaned[4..6],
            &cleaned[6..9],
            &cleaned[9..12],
            &cleaned[12..14],
            &cleaned[14..16],
            &cleaned[16..17]
        );
    }

    cleaned
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

/// Canonicalizes WBIFMS 9-tier Demand-prefixed Head of Account strings into:
/// `Demand(2)-Major(4)-SubMajor(2)-Minor(3)-SubHead(3)-GroupSubHead(2)-Detailed(2)-SubDetailed(2)-Voted/Charged(V/C/N)`
///
/// Unifies:
/// - Shorthand omitted `00` tiers (e.g. `07-2225-01-800-006-02-V` -> `07-2225-01-800-006-00-02-00-V`)
/// - Swapped GroupSubHead before SubHead (e.g. `07-2225-01-800-00-006-02-V` -> `07-2225-01-800-006-00-02-00-V`)
/// - Inline `V`/`C` before Detailed Head (e.g. `40-2515-00-197-00-025-V-36-00` -> `40-2515-00-197-025-00-36-00-V`)
/// - Zero-padded 3-digit SubMajor typo (`002` -> `02`)
fn canonicalize_wbifms_hoa_parts(parts: &[String]) -> String {
    if parts.len() >= 7
        && parts.len() <= 9
        && parts[0].len() == 2
        && is_digits(&parts[0])
        && parts[1].len() == 4
        && is_digits(&parts[1])
        && is_digits(&parts[2])
        && is_digits(&parts[3])
    {
        let tail = &parts[4..];
        let vc_pos = tail.iter().position(|t| matches!(t.as_str(), "V" | "C" | "N"));
        if let Some(pos) = vc_pos {
            let vc = &tail[pos];
            let nums: Vec<&str> = tail
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != pos)
                .map(|(_, s)| s.as_str())
                .collect();

            if nums.iter().all(|s| is_digits(s)) {
                let demand = &parts[0];
                let major = &parts[1];
                let sub_major = if parts[2].len() == 3 && parts[2].starts_with('0') {
                    &parts[2][1..]
                } else {
                    parts[2].as_str()
                };
                let minor = &parts[3];

                let resolved: Option<(&str, &str, &str, &str)> = match nums.as_slice() {
                    [a, b, c, d] => {
                        if a.len() == 2 && b.len() == 3 {
                            Some((b, a, c, d))
                        } else {
                            Some((a, b, c, d))
                        }
                    }
                    [a, b, c] => {
                        if a.len() == 2 && b.len() == 3 {
                            Some((b, a, c, "00"))
                        } else if b == &"00" {
                            Some((a, "00", c, "00"))
                        } else {
                            Some((a, "00", b, c))
                        }
                    }
                    [a, b] => Some((a, "00", b, "00")),
                    _ => None,
                };

                if let Some((sub_head, grp_sub, detailed, sub_detailed)) = resolved {
                    return format!(
                        "{}-{}-{}-{}-{}-{}-{}-{}-{}",
                        demand,
                        major,
                        sub_major,
                        minor,
                        sub_head,
                        grp_sub,
                        detailed,
                        sub_detailed,
                        vc
                    );
                }
            }
        }
    }

    parts.join("-")
}

/// Repairs common line wraps produced by PDF text extraction on WBIFMS tables:
/// - Wrapped HOAs split after a hyphen (`2053-00-093-\n001-13-02-V`)
/// - Wrapped dates split after a slash (`12/05/\n2026` or `12/\n05/2026`)
pub fn repair_wrapped_text(raw_text: &str) -> String {
    let normalized = raw_text.replace("\r\n", "\n").replace('\r', "\n");

    static RE_HOA_WRAP: OnceLock<Regex> = OnceLock::new();
    static RE_DATE_WRAP: OnceLock<Regex> = OnceLock::new();
    static RE_DATE_WRAP2: OnceLock<Regex> = OnceLock::new();
    // Rejoin HOA fragments split across newline right after a dash
    let re_hoa_wrap = RE_HOA_WRAP.get_or_init(|| Regex::new(r"([0-9]{2,4}-)\s*\n\s*([0-9A-Za-z]{1,4})").unwrap());
    let step1 = re_hoa_wrap.replace_all(&normalized, "$1$2").to_string();

    // Rejoin dates split across newline around '/'
    let re_date_wrap = RE_DATE_WRAP.get_or_init(|| Regex::new(r"(\d{2}/)\s*\n\s*(\d{2,4})").unwrap());
    let step2 = re_date_wrap.replace_all(&step1, "$1$2").to_string();

    let re_date_wrap2 = RE_DATE_WRAP2.get_or_init(|| Regex::new(r"(\d{2}/\d{2}/)\s*\n\s*(\d{4})").unwrap());
    re_date_wrap2.replace_all(&step2, "$1$2").to_string()
}

fn month_abbr_to_num(abbr: &str) -> Option<u32> {
    match abbr.to_ascii_lowercase().as_str() {
        "jan" => Some(1),
        "feb" => Some(2),
        "mar" => Some(3),
        "apr" => Some(4),
        "may" => Some(5),
        "jun" => Some(6),
        "jul" => Some(7),
        "aug" => Some(8),
        "sep" => Some(9),
        "oct" => Some(10),
        "nov" => Some(11),
        "dec" => Some(12),
        _ => None,
    }
}

/// Normalizes dates such as `29-Jul-26`, `01-Apr-2026`, or `14-05-2025` to `DD/MM/YYYY`.
fn normalize_wbifms_date(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let parts: Vec<&str> = trimmed.split(['/', '-']).collect();
    if parts.len() != 3 {
        return None;
    }

    let day: u32 = parts[0].parse().ok()?;
    let month: u32 = if let Ok(m) = parts[1].parse::<u32>() {
        m
    } else {
        month_abbr_to_num(parts[1])?
    };

    let year: u32 = match parts[2].len() {
        2 => 2000 + parts[2].parse::<u32>().ok()?,
        4 => parts[2].parse::<u32>().ok()?,
        _ => return None,
    };

    if !(1..=31).contains(&day) || !(1..=12).contains(&month) {
        return None;
    }

    Some(format!("{:02}/{:02}/{:04}", day, month, year))
}

fn fy_from_dd_mm_yyyy(date_str: &str) -> Option<String> {
    let parts: Vec<&str> = date_str.split('/').collect();
    if parts.len() != 3 {
        return None;
    }
    let month: u32 = parts[1].parse().ok()?;
    let year: i32 = parts[2].parse().ok()?;
    if month >= 4 {
        Some(format!("{}-{}", year, year + 1))
    } else {
        Some(format!("{}-{}", year - 1, year))
    }
}

/// Detects Financial Year from WBIFMS PDF headers (e.g. `2025-2026`, `2025-26`, or `From 01-Apr-2026 To 05-Dec-2026`).
pub fn detect_financial_year(text: &str) -> String {
    static RE_FULL: OnceLock<Regex> = OnceLock::new();
    static RE_SHORT: OnceLock<Regex> = OnceLock::new();
    static RE_RANGE: OnceLock<Regex> = OnceLock::new();
    static RE_ANY: OnceLock<Regex> = OnceLock::new();
    let re_full = RE_FULL.get_or_init(|| Regex::new(r"(?i)(?:financial\s*year|f\.?y\.?)\s*[:\-]?\s*(20\d{2})\s*[-/]\s*(20\d{2})").unwrap());
    if let Some(cap) = re_full.captures(text) {
        return format!("{}-{}", &cap[1], &cap[2]);
    }

    let re_short = RE_SHORT.get_or_init(|| Regex::new(r"(?i)(?:financial\s*year|f\.?y\.?)\s*[:\-]?\s*(20\d{2})\s*[-/]\s*(\d{2})\b").unwrap());
    if let Some(cap) = re_short.captures(text) {
        return format!("{}-20{}", &cap[1], &cap[2]);
    }

    let re_range = RE_RANGE.get_or_init(|| {
        Regex::new(
            r"(?i)From\s+(\d{2}[/-](?:[A-Za-z]{3}|\d{2})[/-]\d{2,4})\s+To\s+(\d{2}[/-](?:[A-Za-z]{3}|\d{2})[/-]\d{2,4})",
        )
        .unwrap()
    });
    if let Some(cap) = re_range.captures(text) {
        if let Some(norm) = normalize_wbifms_date(&cap[1]) {
            if let Some(fy) = fy_from_dd_mm_yyyy(&norm) {
                return fy;
            }
        }
    }

    let re_any = RE_ANY.get_or_init(|| Regex::new(r"\b(20\d{2})-(20\d{2})\b").unwrap());
    if let Some(cap) = re_any.captures(text) {
        return format!("{}-{}", &cap[1], &cap[2]);
    }

    // Fallback to current Indian Financial Year
    use chrono::Datelike;
    let now = chrono::Local::now();
    let y = now.year();
    if now.month() >= 4 {
        format!("{}-{}", y, y + 1)
    } else {
        format!("{}-{}", y - 1, y)
    }
}

fn parse_amount_str(s: &str) -> Option<f64> {
    let cleaned = s.replace([',', '₹'], "").trim().to_string();
    cleaned.parse::<f64>().ok()
}

struct PositionedSpan {
    page: u32,
    x: f64,
    y: f64,
    text: String,
}

/// Collects text runs with their visual `(page, x, y)` coordinates so table columns
/// (like `Allotment Date`, `ID`, `Alloted Amount`, `Withdrawal`) never merge into a single string.
struct LayoutTextCollector {
    current_page: u32,
    spans: Vec<PositionedSpan>,
    cur_start_x: f64,
    cur_y: f64,
    cur_last_end: f64,
    cur_font_size: f64,
    cur_buf: String,
}

impl LayoutTextCollector {
    fn new() -> Self {
        Self {
            current_page: 0,
            spans: Vec::new(),
            cur_start_x: 0.0,
            cur_y: 0.0,
            cur_last_end: 0.0,
            cur_font_size: 10.0,
            cur_buf: String::new(),
        }
    }

    fn flush_span(&mut self) {
        let trimmed = self.cur_buf.trim();
        if !trimmed.is_empty() {
            self.spans.push(PositionedSpan {
                page: self.current_page,
                x: self.cur_start_x,
                y: self.cur_y,
                text: trimmed.to_string(),
            });
        }
        self.cur_buf.clear();
    }

    fn into_layout_text(mut self) -> String {
        self.flush_span();
        if self.spans.is_empty() {
            return String::new();
        }

        // Sort top-to-bottom within each page, then left-to-right
        self.spans.sort_by(|a, b| {
            a.page
                .cmp(&b.page)
                .then_with(|| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
        });

        let mut lines: Vec<String> = Vec::new();
        let mut row_spans: Vec<PositionedSpan> = Vec::new();
        let mut row_page = self.spans[0].page;
        let mut row_y = self.spans[0].y;

        let flush_row = |spans: &mut Vec<PositionedSpan>, out: &mut Vec<String>| {
            if spans.is_empty() {
                return;
            }
            spans.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
            let line = spans
                .iter()
                .map(|s| s.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            out.push(line);
            spans.clear();
        };

        for span in self.spans {
            if span.page != row_page || (span.y - row_y).abs() > 3.0 {
                flush_row(&mut row_spans, &mut lines);
                row_page = span.page;
                row_y = span.y;
            }
            row_spans.push(span);
        }
        flush_row(&mut row_spans, &mut lines);

        lines.join("\n")
    }
}

impl OutputDev for LayoutTextCollector {
    fn begin_page(
        &mut self,
        page_num: u32,
        _media_box: &MediaBox,
        _art_box: Option<(f64, f64, f64, f64)>,
    ) -> Result<(), OutputError> {
        self.flush_span();
        self.current_page = page_num;
        Ok(())
    }

    fn end_page(&mut self) -> Result<(), OutputError> {
        self.flush_span();
        Ok(())
    }

    fn output_character(
        &mut self,
        trm: &Transform,
        width: f64,
        _spacing: f64,
        font_size: f64,
        ch: &str,
    ) -> Result<(), OutputError> {
        let len_u = (trm.m11 * trm.m11 + trm.m12 * trm.m12).sqrt().max(1e-6);
        let len_v = (trm.m21 * trm.m21 + trm.m22 * trm.m22).sqrt().max(1e-6);
        let (ux, uy) = (trm.m11 / len_u, trm.m12 / len_u);
        let (vx_dir, vy_dir) = (trm.m21 / len_v, trm.m22 / len_v);

        // Project onto visual reading coordinates regardless of 0/90/180/270-degree page rotation:
        // visual_x increases left-to-right along the glyph baseline; visual_y increases top-to-bottom.
        let x = trm.m31 * ux + trm.m32 * uy;
        let y = -(trm.m31 * vx_dir + trm.m32 * vy_dir);
        let eff_size = (font_size * (len_u * len_v).sqrt()).max(4.0);

        let start_new_span = if self.cur_buf.is_empty() {
            true
        } else {
            let y_diff = (y - self.cur_y).abs();
            let gap = x - self.cur_last_end;
            y_diff > eff_size * 0.45 || x < self.cur_start_x - 2.0 || gap > eff_size * 0.35
        };

        if start_new_span {
            self.flush_span();
            self.cur_start_x = x;
            self.cur_y = y;
            self.cur_font_size = eff_size;
        }

        self.cur_buf.push_str(ch);
        let char_adv = if width > 0.0 {
            width * eff_size
        } else {
            eff_size * 0.5
        };
        self.cur_last_end = x + char_adv;
        Ok(())
    }

    fn begin_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }

    fn end_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }

    fn end_line(&mut self) -> Result<(), OutputError> {
        self.flush_span();
        Ok(())
    }
}

fn extract_layout_aware_text(pdf_path: &Path) -> Result<String, String> {
    if let Ok(doc) = Document::load(pdf_path) {
        let mut collector = LayoutTextCollector::new();
        if output_doc(&doc, &mut collector).is_ok() {
            let layout_text = collector.into_layout_text();
            if !layout_text.trim().is_empty() {
                return Ok(layout_text);
            }
        }
    }

    pdf_extract::extract_text(pdf_path)
        .map_err(|e| format!("pdf-extract failed to read PDF: {}", e))
}

/// Parses a WBIFMS `ddoWiseAllotment.pdf` file natively in Rust.
pub fn parse_wbifms_pdf(
    pdf_path: &Path,
    override_fy: Option<&str>,
) -> Result<PdfParsePreview, String> {
    let raw_text = extract_layout_aware_text(pdf_path)?;
    parse_wbifms_extracted_text(&raw_text, override_fy)
}

fn is_non_data_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("chart of account wise total")
        || lower.contains("ddo wise total")
        || lower.contains("grand total")
        || lower.contains("ddo code & designation")
        || lower.contains("allotment date - id")
        || lower.contains("government of west bengal")
        || lower.contains("ddo wise allotment details")
        || (lower.starts_with("from ") && lower.contains(" to "))
        || (lower.contains("date:") && lower.contains("page "))
}

/// Core text parser separated out so it can be unit-tested and run via CLI easily.
pub fn parse_wbifms_extracted_text(
    raw_text: &str,
    override_fy: Option<&str>,
) -> Result<PdfParsePreview, String> {
    let repaired = repair_wrapped_text(raw_text);
    let detected_fy = override_fy
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| detect_financial_year(&repaired));

    let mut records: Vec<ParsedAllotmentRow> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    static RE_HOA: OnceLock<Regex> = OnceLock::new();
    static RE_DATE: OnceLock<Regex> = OnceLock::new();
    static RE_AMOUNT: OnceLock<Regex> = OnceLock::new();
    static RE_ALLOT_ID: OnceLock<Regex> = OnceLock::new();
    static RE_MEMO: OnceLock<Regex> = OnceLock::new();
    // Patterns for WBIFMS Head of Account (optional 2-digit Demand prefix + hyphenated HOA, or 17-19 char compact)
    let re_hoa = RE_HOA.get_or_init(|| {
        Regex::new(
            r"\b((?:\d{2}-)?\d{4}-\d{2}-\d{3}(?:-\d{2,3}){2,4}-[A-Za-z]|\d{16,18}[A-Za-z])\b",
        )
        .unwrap()
    });
    let re_date = RE_DATE.get_or_init(|| {
        Regex::new(
            r"\b(\d{2}[/-]\d{2}[/-]\d{4}|\d{2}[/-][A-Za-z]{3}[/-]\d{2,4})\b",
        )
        .unwrap()
    });
    // Indian or standard currency numbers (including smaller amounts like 350 or 0)
    let re_amount = RE_AMOUNT.get_or_init(|| Regex::new(r"\b(\d{1,3}(?:,\d{2,3})+(?:\.\d{1,2})?|\d+(?:\.\d{1,2})?)\b").unwrap());
    // WBIFMS Allotment ID / Sanction ID (typically 3-14 digits or AL/GO alphanumeric token)
    let re_allot_id = RE_ALLOT_ID.get_or_init(|| Regex::new(r"\b(\d{3,14}|[A-Z]{2,5}[-/]?\d{4,12})\b").unwrap());
    let re_memo = RE_MEMO.get_or_init(|| Regex::new(r"(?i)\b([A-Z0-9][A-Z0-9/\-]{3,30}(?:Memo|GO|FD|WB|FIN|[0-9]{2,})[A-Z0-9/\-]*)\b").unwrap());

    // Strategy 1: Line-by-line (or sliding 2-line window) table extraction
    let lines: Vec<&str> = repaired
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();

    let mut current_hoa_raw = String::new();
    let mut seen_keys = std::collections::HashSet::new();

    for (idx, line) in lines.iter().enumerate() {
        if is_non_data_line(line) {
            continue;
        }

        // Track section-level HOA headers when WBIFMS groups rows under a HOA subheading
        if let Some(m) = re_hoa.find(line) {
            current_hoa_raw = m.as_str().to_string();
        }

        // Combine with next line if the current line has a Date but no amounts yet
        let window = if idx + 1 < lines.len()
            && !is_non_data_line(lines[idx + 1])
            && !re_amount.is_match(line)
            && re_date.is_match(line)
        {
            format!("{} {}", line, lines[idx + 1])
        } else {
            (*line).to_string()
        };

        let date_match = re_date.find(&window);
        if date_match.is_none() {
            continue;
        }
        let raw_date = date_match.unwrap().as_str();
        let allotment_date = match normalize_wbifms_date(raw_date) {
            Some(d) => d,
            None => continue,
        };

        let row_hoa_raw = re_hoa
            .find(&window)
            .map(|m| m.as_str().to_string())
            .unwrap_or_else(|| current_hoa_raw.clone());

        if row_hoa_raw.is_empty() {
            continue;
        }
        let hoa_accounting = sanitize_hoa(&row_hoa_raw);

        // Remove the HOA and Date text before extracting Allotment ID and Amounts
        let stripped = window
            .replace(&row_hoa_raw, " ")
            .replace(raw_date, " ");

        // Collect all numeric amounts (usually Allotted Amount and optionally Withdrawal)
        let mut amounts: Vec<f64> = Vec::new();
        let mut candidate_ids: Vec<String> = Vec::new();

        for tok in stripped.split_whitespace() {
            let clean_tok = tok.trim_matches(|c: char| c == '|' || c == ';');
            // Tokens with decimals or commas are almost certainly money amounts
            if clean_tok.contains('.') || clean_tok.contains(',') {
                if let Some(val) = parse_amount_str(clean_tok) {
                    amounts.push(val);
                    continue;
                }
            }
            if re_allot_id.is_match(clean_tok) && candidate_ids.is_empty() {
                candidate_ids.push(clean_tok.to_string());
                continue;
            }
            if let Some(val) = parse_amount_str(clean_tok) {
                if val >= 0.0 {
                    amounts.push(val);
                }
            }
        }

        if amounts.is_empty() {
            continue;
        }

        let wbifms_allotment_id = if !candidate_ids.is_empty() {
            candidate_ids[0].clone()
        } else {
            format!("ROW-{:04}", idx + 1)
        };

        let allotted_amount = amounts[0];
        let withdrawal = if amounts.len() >= 2 { amounts[1] } else { 0.0 };

        // Attempt to extract memo/GO number
        let memo_no = re_memo
            .find(&stripped)
            .map(|m| m.as_str().to_string())
            .filter(|m| m != &wbifms_allotment_id && parse_amount_str(m).is_none())
            .unwrap_or_default();

        let allotment_key = format!("{}|{}", hoa_accounting, wbifms_allotment_id);
        if seen_keys.contains(&allotment_key) {
            continue;
        }
        seen_keys.insert(allotment_key.clone());

        records.push(ParsedAllotmentRow {
            allotment_key,
            wbifms_allotment_id,
            hoa_wbifms_raw: row_hoa_raw,
            hoa_accounting,
            financial_year: detected_fy.clone(),
            allotment_date,
            memo_no,
            agency_name: String::new(),
            remarks: String::new(),
            allotment_type: "E-BILLING".to_string(),
            allotted_amount,
            withdrawal,
        });
    }

    if records.is_empty() {
        warnings.push(
            "No allotment rows matched the default WBIFMS table layout. Inspect the Raw Extracted Text Preview below or test with `cargo run --bin test_pdf_parser` to tune the regex for your DDO PDF."
                .to_string(),
        );
    }

    let raw_text_preview: String = repaired.chars().take(4000).collect();

    Ok(PdfParsePreview {
        detected_fy,
        records,
        warnings,
        raw_text_preview,
    })
}

/// CSV fallback importer for WBIFMS allotments (useful for quick testing or MS Access CSV exports).
/// Expected header columns (case-insensitive):
/// `wbifms_allotment_id,hoa,financial_year,allotment_date,memo_no,allotted_amount,withdrawal`
pub fn parse_allotment_csv(
    csv_path: &Path,
    override_fy: Option<&str>,
) -> Result<PdfParsePreview, String> {
    let content = std::fs::read_to_string(csv_path)
        .map_err(|e| format!("Failed reading CSV file: {}", e))?;

    let mut records = Vec::new();
    let mut warnings = Vec::new();
    let default_fy = override_fy
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| detect_financial_year(&content));

    for (line_no, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Skip header row
        if line_no == 0 && trimmed.to_lowercase().contains("allotment") {
            continue;
        }
        let cols: Vec<String> = split_csv_line(trimmed);
        if cols.len() < 6 {
            warnings.push(format!("Skipped CSV line {}: expected at least 6 columns.", line_no + 1));
            continue;
        }
        let id = cols[0].trim().to_string();
        let hoa_raw = cols[1].trim().to_string();
        let hoa_accounting = sanitize_hoa(&hoa_raw);
        let fy = if cols[2].trim().is_empty() {
            default_fy.clone()
        } else {
            cols[2].trim().to_string()
        };
        let date = cols[3].trim().to_string();
        let memo = cols[4].trim().to_string();
        let allotted = parse_amount_str(&cols[5]).unwrap_or(0.0);
        let withdrawal = cols
            .get(6)
            .and_then(|s| parse_amount_str(s))
            .unwrap_or(0.0);

        if id.is_empty() || hoa_accounting.is_empty() {
            warnings.push(format!("Skipped CSV line {}: missing Allotment ID or HOA.", line_no + 1));
            continue;
        }

        records.push(ParsedAllotmentRow {
            allotment_key: format!("{}|{}", hoa_accounting, id),
            wbifms_allotment_id: id,
            hoa_wbifms_raw: hoa_raw,
            hoa_accounting,
            financial_year: fy,
            allotment_date: date,
            memo_no: memo,
            agency_name: String::new(),
            remarks: String::new(),
            allotment_type: String::new(),
            allotted_amount: allotted,
            withdrawal,
        });
    }

    Ok(PdfParsePreview {
        detected_fy: default_fy,
        records,
        warnings,
        raw_text_preview: content.chars().take(4000).collect(),
    })
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in line.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                out.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    out.push(cur.trim().to_string());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_hoa() {
        assert_eq!(
            sanitize_hoa("2053-00-093-00-\n001-13-02-V"),
            "2053-00-093-00-001-13-02-V"
        );
        assert_eq!(
            sanitize_hoa("205300093000011302V"),
            "2053-00-093-00-001-13-02-V"
        );
        // 9-tier canonicalization across shorthand, swapped 00, inline V, and SubMajor typo
        assert_eq!(
            sanitize_hoa("07-2225-01-800-006-02-V"),
            "07-2225-01-800-006-00-02-00-V"
        );
        assert_eq!(
            sanitize_hoa("07-2225-01-800-00-006-02-V"),
            "07-2225-01-800-006-00-02-00-V"
        );
        assert_eq!(
            sanitize_hoa("07-2225-01-800-006-00-02-00-V"),
            "07-2225-01-800-006-00-02-00-V"
        );
        assert_eq!(
            sanitize_hoa("40-2515-00-197-00-025-V-36-00"),
            "40-2515-00-197-025-00-36-00-V"
        );
        assert_eq!(
            sanitize_hoa("40-2515-00-197-025-36-00-V"),
            "40-2515-00-197-025-00-36-00-V"
        );
        assert_eq!(
            sanitize_hoa("40-2215-002-789-028-31-02-V"),
            "40-2215-02-789-028-00-31-02-V"
        );
        assert_eq!(
            sanitize_hoa("00-8443-00-103-00-001-0-23-00"),
            "00-8443-00-103-00-001-0-23-00"
        );

        let raw_fixtures = include_str!("../../scripts/parity_fixtures.json");
        let parsed: serde_json::Value = serde_json::from_str(raw_fixtures).unwrap();
        for case in parsed["hoa_cases"].as_array().unwrap() {
            let input = case["input"].as_str().unwrap();
            let expected = case["expected"].as_str().unwrap();
            assert_eq!(sanitize_hoa(input), expected, "fixture input={:?}", input);
        }
    }

    #[test]
    fn test_parse_sample_text() {
        let sample = r#"
            Government of West Bengal - WBIFMS
            DDO Wise Allotment Report   Financial Year: 2025-2026
            2053-00-093-00-
            001-13-02-V  98765432  14/05/
            2025  FD-245/2025  2,50,000.00  0.00
        "#;
        let res = parse_wbifms_extracted_text(sample, None).unwrap();
        assert_eq!(res.detected_fy, "2025-2026");
        assert_eq!(res.records.len(), 1);
        assert_eq!(res.records[0].hoa_accounting, "2053-00-093-00-001-13-02-V");
        assert_eq!(res.records[0].wbifms_allotment_id, "98765432");
        assert_eq!(res.records[0].allotted_amount, 250000.0);
    }

    #[test]
    fn test_parse_ddo_wise_allotment_details_format() {
        let sample = r#"
            GOVERNMENT OF WEST BENGAL
            DDO Wise Allotment Details
            From 01-Apr-2026 To 05-Dec-2026
            Chart of Account Allotment Date - ID Alloted Amount Withdrawal
            DDO Code & Designation: NAAPRA002 BDO, KRISHNAGAR-I
            07-2225-01-800-006-00-02-00-V
            29-Jul-26 1459 29304 0
            13-Nov-26 2812 58608 0
            Chart of Account wise total amount: 87912 0
            11-2851-00-001-004-00-01-04-V
            14-Sep-26 2220 350 0
            Chart of Account wise total amount: 350 0
            40-2515-00-001-002-00-01-03-V
            23-Apr-26 534 20962 0
            Date: 05-Dec-26 Page 2 of 9
            GOVERNMENT OF WEST BENGAL
            DDO Wise Allotment Details
            From 01-Apr-2026 To 05-Dec-2026
            Chart of Account wise total amount: 20962 0
            DDO wise total amount: 109224 0
            Grand Total: 109224 0
        "#;
        let res = parse_wbifms_extracted_text(sample, None).unwrap();
        assert_eq!(res.detected_fy, "2026-2027");
        assert_eq!(res.records.len(), 4);
        assert_eq!(res.records[0].hoa_accounting, "07-2225-01-800-006-00-02-00-V");
        assert_eq!(res.records[0].wbifms_allotment_id, "1459");
        assert_eq!(res.records[0].allotment_date, "29/07/2026");
        assert_eq!(res.records[0].allotted_amount, 29304.0);
        assert_eq!(res.records[2].wbifms_allotment_id, "2220");
        assert_eq!(res.records[2].allotted_amount, 350.0);
        assert_eq!(res.records[3].wbifms_allotment_id, "534");
        assert_eq!(res.records[3].allotted_amount, 20962.0);
    }
}
