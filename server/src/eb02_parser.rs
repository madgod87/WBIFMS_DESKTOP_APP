//! Parser for WBIFMS Treasury EB-02 PDFs ("REPORT SHOWING BILLS PROCESSED BY P.A.O/TREASURY").
//! Handles multi-line wrapped bill numbers (e.g. `150-\nPBA/KGR-I`, `PNRDIOSMS2\n32`),
//! matches against existing DB bills by 1..=4 digit numeric-only bill number within the FY,
//! and classifies missing bills (`PBA` -> `BENEFICIARY` without beneficiary,
//! `PNRDIOSMS` -> `STANDARD` GP Staff Salary Bill, `HRMS` -> Salary/Arrear/Bonus Bill,
//! `e-Billing` -> UNKNOWN).

use crate::models::{Eb02ParsedBill, Eb02PreviewResponse};
use crate::pdf_parser::sanitize_hoa;
use regex::Regex;
use rusqlite::{params, Connection};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// Extracts a 1-to-4 digit numeric-only bill number (ignoring prefixes/suffixes like
/// `PBA/KGR-I`, `PBG/KGR-I`, `PNRDIOSMS`, `/26-27`, leading zeros).
/// Returns `None` for 5+ digit numbers (such as 11-digit WBJIT / VB-G RAM-G `01000*` bills).
pub fn extract_numeric_bill_no(raw: &str) -> Option<String> {
    static FY_RE: OnceLock<Regex> = OnceLock::new();
    static DIGITS_RE: OnceLock<Regex> = OnceLock::new();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let fy_re = FY_RE.get_or_init(|| Regex::new(r"/\d{2}-\d{2}$").unwrap());
    let before_fy = fy_re.replace(trimmed, "");
    let digits_re = DIGITS_RE.get_or_init(|| Regex::new(r"\d+").unwrap());
    let m = digits_re.find(&before_fy)?;
    let num_str = m.as_str();
    if num_str.is_empty() || num_str.len() > 4 {
        return None;
    }
    let parsed: u32 = num_str.parse().ok()?;
    if parsed == 0 {
        return None;
    }
    Some(parsed.to_string())
}

fn fy_from_ddmmyyyy(date: &str) -> Option<String> {
    let parts: Vec<&str> = date.trim().split('/').collect();
    if parts.len() != 3 {
        return None;
    }
    let month: u32 = parts[1].parse().ok()?;
    let year: i32 = parts[2].parse().ok()?;
    if !(1..=12).contains(&month) || !(2000..=2100).contains(&year) {
        return None;
    }
    if month >= 4 {
        Some(format!("{}-{}", year, year + 1))
    } else {
        Some(format!("{}-{}", year - 1, year))
    }
}

fn parse_amount_token(raw: &str) -> Option<f64> {
    let cleaned = raw.trim().replace(',', "");
    if cleaned.is_empty() {
        return None;
    }
    cleaned.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)
}

pub fn classify_eb02_bill(raw_bill_no: &str, module: &str) -> (String, String, String, bool, bool, bool) {
    let upper_no = raw_bill_no.to_ascii_uppercase();
    let upper_mod = module.trim().to_ascii_uppercase();
    let is_pba = upper_no.contains("PBA") || upper_no.contains("PBG");
    let is_pnrdiosms = upper_no.contains("PNRDIOSMS");

    if is_pba {
        (
            "BENEFICIARY".to_string(),
            "PBA Bill".to_string(),
            String::new(),
            true,
            true,
            false,
        )
    } else if is_pnrdiosms {
        (
            "STANDARD".to_string(),
            "GP Staff Salary Bill".to_string(),
            "Gram Panchayat Staff Salary Bill".to_string(),
            false,
            false,
            true,
        )
    } else if upper_mod.contains("HRMS") {
        (
            "STANDARD".to_string(),
            "Salary / Arrear / Bonus Bill".to_string(),
            "Salary / Arrear / Bonus Bill".to_string(),
            false,
            false,
            false,
        )
    } else {
        (
            "STANDARD".to_string(),
            "UNKNOWN".to_string(),
            "UNKNOWN".to_string(),
            false,
            false,
            false,
        )
    }
}

/// Parses a rupee string (integer or up to 2 decimal places) into exact integer paise.
fn parse_paise(raw: &str) -> Option<i64> {
    let s = raw.trim().replace(',', "");
    if s.is_empty() {
        return None;
    }
    if s.contains('.') {
        let mut parts = s.split('.');
        let int_part = parts.next()?;
        let frac_part = parts.next()?;
        if parts.next().is_some() || int_part.is_empty() || frac_part.is_empty() || frac_part.len() > 2 {
            return None;
        }
        if !int_part.bytes().all(|b| b.is_ascii_digit())
            || !frac_part.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        if int_part.len() > 1 && int_part.starts_with('0') {
            return None;
        }
        let whole: i64 = int_part.parse().ok()?;
        let frac: i64 = if frac_part.len() == 1 {
            frac_part.parse::<i64>().ok()? * 10
        } else {
            frac_part.parse::<i64>().ok()?
        };
        whole.checked_mul(100)?.checked_add(frac)
    } else {
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        if s.len() > 1 && s.starts_with('0') {
            return None;
        }
        let whole: i64 = s.parse().ok()?;
        whole.checked_mul(100)
    }
}

fn paise_candidates(paise: i64) -> Vec<String> {
    if paise % 100 == 0 {
        vec![format!("{}", paise / 100), format!("{:.2}", paise as f64 / 100.0)]
    } else if paise % 10 == 0 {
        vec![
            format!("{:.2}", paise as f64 / 100.0),
            format!("{:.1}", paise as f64 / 100.0),
        ]
    } else {
        vec![format!("{:.2}", paise as f64 / 100.0)]
    }
}

/// Solves concatenated `<Net><Gross>` against `<ByTransfer>[<ChequeNo>]` using exact paise math.
/// Returns `(gross_paise, bt_paise, net_paise, cheque_no, exact_match)`.
fn solve_compact_amounts(net_gross: &str, bt_tail: &str) -> Option<(i64, i64, i64, String, bool)> {
    let ng = net_gross.trim().replace(',', "");
    let bt = bt_tail.trim().replace(',', "");
    if ng.len() < 2 {
        return None;
    }

    let mut best: Option<(i32, i64, i64, i64, String)> = None;

    for i in 1..ng.len() {
        let net_s = &ng[..i];
        let gross_s = &ng[i..];
        let Some(net_p) = parse_paise(net_s) else {
            continue;
        };
        let Some(gross_p) = parse_paise(gross_s) else {
            continue;
        };
        if gross_p <= 0 || net_p < 0 || net_p > gross_p {
            continue;
        }
        let expected_bt_p = gross_p - net_p;

        // Check whether `bt_tail` equals `expected_bt` or starts with `expected_bt` + cheque number
        for cand in paise_candidates(expected_bt_p) {
            if bt == cand {
                let score = 100 + if expected_bt_p == 0 && net_p == gross_p { 5 } else { 0 };
                if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
                    best = Some((score, gross_p, expected_bt_p, net_p, String::new()));
                }
            } else if bt.starts_with(&cand) {
                let rem = &bt[cand.len()..];
                // Valid cheque numbers in WBIFMS EB-02 are typically 6 digits (allow 4..=10 digits)
                if rem.bytes().all(|b| b.is_ascii_digit()) && (4..=10).contains(&rem.len()) {
                    let score = if rem.len() == 6 { 90 } else { 70 };
                    if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
                        best = Some((score, gross_p, expected_bt_p, net_p, rem.to_string()));
                    }
                }
            }
        }
    }

    if let Some((_score, g, b, n, chq)) = best {
        return Some((g, b, n, chq, true));
    }

    // Fallback when `bt_tail` was empty or noisy: prefer exact half (`Net == Gross`, `BT == 0`)
    if ng.len() % 2 == 0 && &ng[..ng.len() / 2] == &ng[ng.len() / 2..] {
        if let Some(v) = parse_paise(&ng[..ng.len() / 2]) {
            if v > 0 {
                return Some((v, 0, v, String::new(), false));
            }
        }
    }
    if ng.starts_with('0') && ng.len() > 1 {
        if let Some(g) = parse_paise(&ng[1..]) {
            if g > 0 {
                return Some((g, g, 0, String::new(), false));
            }
        }
    }

    None
}

/// Parses the concatenated footer digits right after `Total Number of Bill passed during the period:`.
/// Format emitted by `pdf_extract` is `<TotalGross><TotalBT><TotalNet><TotalCount>`.
fn parse_compact_total_footer(
    footer_digits: &str,
    sum_gross_p: i64,
    sum_bt_p: i64,
    sum_net_p: i64,
    parsed_count: usize,
) -> (Option<usize>, bool) {
    let clean = footer_digits.trim().replace(',', "");
    if clean.is_empty() {
        return (None, false);
    }

    // Direct proof against our parsed row sums
    for g in paise_candidates(sum_gross_p) {
        for b in paise_candidates(sum_bt_p) {
            for n in paise_candidates(sum_net_p) {
                if clean == format!("{}{}{}{}", g, b, n, parsed_count) {
                    return (Some(parsed_count), true);
                }
            }
        }
    }

    // If single short number (spaced layout), parse directly as bill count
    if clean.len() <= 5 {
        return (clean.parse::<usize>().ok(), false);
    }

    // Otherwise solve `<G><B><N><C>` where `G - B == N` and `C` is 1..=4 digits
    for c_len in 1..=4.min(clean.len().saturating_sub(3)) {
        let count_s = &clean[clean.len() - c_len..];
        if count_s.starts_with('0') {
            continue;
        }
        let Ok(cnt) = count_s.parse::<usize>() else {
            continue;
        };
        if cnt == 0 || cnt > 5000 {
            continue;
        }
        let amt_part = &clean[..clean.len() - c_len];
        for i in 1..amt_part.len() {
            let Some(g_p) = parse_paise(&amt_part[..i]) else {
                continue;
            };
            if g_p <= 0 {
                continue;
            }
            for j in (i + 1)..amt_part.len() {
                let Some(b_p) = parse_paise(&amt_part[i..j]) else {
                    continue;
                };
                let Some(n_p) = parse_paise(&amt_part[j..]) else {
                    continue;
                };
                if g_p - b_p == n_p && (cnt == parsed_count || g_p == sum_gross_p) {
                    return (Some(cnt), false);
                }
            }
        }
    }

    // Fallback: still look for a unique `(G, B, N, C)` triple with `G - B == N`
    let mut fallback_cnt: Option<usize> = None;
    for c_len in 1..=4.min(clean.len().saturating_sub(3)) {
        let count_s = &clean[clean.len() - c_len..];
        if count_s.starts_with('0') {
            continue;
        }
        let Ok(cnt) = count_s.parse::<usize>() else {
            continue;
        };
        if cnt == 0 || cnt > 5000 {
            continue;
        }
        let amt_part = &clean[..clean.len() - c_len];
        for i in 1..amt_part.len() {
            let Some(g_p) = parse_paise(&amt_part[..i]) else {
                continue;
            };
            if g_p <= 0 {
                continue;
            }
            for j in (i + 1)..amt_part.len() {
                let Some(b_p) = parse_paise(&amt_part[i..j]) else {
                    continue;
                };
                let Some(n_p) = parse_paise(&amt_part[j..]) else {
                    continue;
                };
                if g_p - b_p == n_p {
                    if fallback_cnt.is_none() || (n_p > 0 && b_p <= g_p) {
                        fallback_cnt = Some(cnt);
                    }
                }
            }
        }
    }
    (fallback_cnt, false)
}

/// Parses the real right-to-left concatenated layout emitted by `pdf-extract` for WBIFMS EB-02 PDFs:
/// `<SlNo><TVMajor>/<TVSeq> & <TVDate><TokenDate><TokenNo><ESubDate><Net><Gross><TRForm><Module><BillNo><BillDate><RefNo><HOA><ByTransfer>[<ChequeNo>]`
fn parse_eb02_compact(
    raw_text: &str,
) -> (String, String, Option<usize>, Vec<Eb02ParsedBill>, Vec<String>) {
    let mut warnings = Vec::new();
    let normalized = raw_text
        .replace('\r', " ")
        .replace('\u{00a0}', " ")
        .replace('\u{fffd}', "-");

    // Extract period dates (concatenated or spaced)
    let period_pair_re = Regex::new(
        r"(?is)Period\s*From:.*?Period\s*To:.*?(\d{2}/\d{2}/\d{4})\s*(\d{2}/\d{2}/\d{4})",
    )
    .unwrap();
    let fallback_period_re =
        Regex::new(r"(?i)(\d{2}/\d{2}/\d{4})(?:\s+Period\s+To:?)?\s*(\d{2}/\d{2}/\d{4})").unwrap();
    let (period_from, period_to) = if let Some(caps) = period_pair_re.captures(&normalized) {
        (caps[1].to_string(), caps[2].to_string())
    } else if let Some(caps) = fallback_period_re.captures(&normalized) {
        (caps[1].to_string(), caps[2].to_string())
    } else {
        (String::new(), String::new())
    };

    // Each row match starts at `<TVMajor>/<TVSeq> & <TVDate>` and ends at `<HOA>`
    static ROW_RE: OnceLock<Regex> = OnceLock::new();
    let row_re = ROW_RE.get_or_init(|| {
        Regex::new(
            r"(?is)(\d{4}/\d+\s*&\s*\d{2}/\d{2}/\d{4})\s*(\d{2}/\d{2}/\d{4})\s*(\d+)\s*(\d{2}/\d{2}/\d{4})\s*([\d,\.]+?)\s*(TR-\d+[A-Z]?)\s*(e-?Billing|HRMS)\s*(.+?)\s*(\d{2}/\d{2}/\d{4})\s*(20\d{12})\s*(\d{2}-\d{4}-\d{2}-\d{3}-\d{2}-\d{3}-\d{2}-\d{2}-[VCN0])",
        )
        .unwrap()
    });

    let matches: Vec<regex::Captures<'_>> = row_re.captures_iter(&normalized).collect();
    if matches.is_empty() {
        return (period_from, period_to, None, Vec::new(), warnings);
    }

    // Extract raw footer string after `Total Number of Bill passed during the period:`
    static TOTAL_FOOTER_RE: OnceLock<Regex> = OnceLock::new();
    static TOTAL_START_RE: OnceLock<Regex> = OnceLock::new();
    let total_footer_re = TOTAL_FOOTER_RE.get_or_init(|| {
        Regex::new(
            r"(?is)Total\s+Number\s+of\s+Bill\s+passed\s+during\s+the\s+period\s*:?\s*([\d,\.]+)",
        )
        .unwrap()
    });
    let total_start_re = TOTAL_START_RE.get_or_init(|| Regex::new(r"(?is)Total\s*:").unwrap());
    let last_hoa_end = matches.last().unwrap().get(0).unwrap().end();
    let footer_raw = total_footer_re
        .captures(&normalized)
        .map(|c| c[1].to_string())
        .unwrap_or_default();

    struct PendingRow {
        sl_no: usize,
        raw_bill_no: String,
        bill_date: String,
        reference_no: String,
        module: String,
        tr_form_no: String,
        token_no: String,
        token_date: String,
        tv_no: String,
        tv_date: String,
        net_gross: String,
        bt_tail: String,
        hoa_raw: String,
    }

    let mut pending: Vec<PendingRow> = Vec::with_capacity(matches.len());

    for idx in 0..matches.len() {
        let caps = &matches[idx];
        let full_m = caps.get(0).unwrap();
        let tv_pair = caps[1].to_string();
        let mut tv_split = tv_pair.split('&');
        let tv_no = tv_split.next().unwrap_or("").trim().to_string();
        let tv_date = tv_split.next().unwrap_or("").trim().to_string();
        let token_date = caps[2].trim().to_string();
        let token_no = caps[3].trim().to_string();
        let net_gross = caps[5].to_string();
        let tr_form_no = caps[6].to_string();
        let module_raw = caps[7].to_string();
        let module = if module_raw.eq_ignore_ascii_case("hrms") {
            "HRMS".to_string()
        } else {
            "e-Billing".to_string()
        };
        let raw_bill_no: String = caps[8].chars().filter(|c| !c.is_whitespace()).collect();
        let bill_date = caps[9].to_string();
        let reference_no = caps[10].to_string();
        let hoa_raw = caps[11].to_string();

        // Extract `sl_no` from immediately before `full_m.start()`
        let prev_end = if idx == 0 {
            0
        } else {
            matches[idx - 1].get(0).unwrap().end()
        };
        let gap_before = &normalized[prev_end..full_m.start()];
        let expected_sl = idx + 1;
        let expected_sl_str = expected_sl.to_string();

        let sl_no = if let Some(hoa_hdr) = gap_before.rfind("Head of Account:") {
            let after_hdr = gap_before[hoa_hdr + "Head of Account:".len()..].trim();
            after_hdr.parse::<usize>().unwrap_or(expected_sl)
        } else if gap_before.trim().bytes().all(|b| b.is_ascii_digit())
            && gap_before.trim().ends_with(&expected_sl_str)
        {
            expected_sl
        } else {
            let trailing_digits: String = gap_before
                .trim_end()
                .chars()
                .rev()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            if trailing_digits.ends_with(&expected_sl_str) {
                expected_sl
            } else {
                trailing_digits.parse::<usize>().unwrap_or(expected_sl)
            }
        };

        // Extract `bt_tail` from immediately after `full_m.end()` up to next row/header/footer
        let next_start = if idx + 1 < matches.len() {
            matches[idx + 1].get(0).unwrap().start()
        } else {
            total_start_re
                .find(&normalized[last_hoa_end..])
                .map(|m| last_hoa_end + m.start())
                .unwrap_or(normalized.len())
        };
        let gap_after = &normalized[full_m.end()..next_start];
        let bt_tail = if idx + 1 < matches.len() {
            if let Some(non_digit_pos) = gap_after.find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',') {
                // Page break between rows — `bt_tail` ends right before whitespace / `DDO Designation`
                gap_after[..non_digit_pos].trim().to_string()
            } else {
                // Same page — strip the next row's `sl_no` suffix
                let trimmed = gap_after.trim();
                let next_expected_sl = (sl_no + 1).to_string();
                if trimmed.len() > next_expected_sl.len() && trimmed.ends_with(&next_expected_sl) {
                    trimmed[..trimmed.len() - next_expected_sl.len()].to_string()
                } else {
                    trimmed.to_string()
                }
            }
        } else {
            gap_after
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
                .collect()
        };

        pending.push(PendingRow {
            sl_no,
            raw_bill_no,
            bill_date,
            reference_no,
            module,
            tr_form_no,
            token_no,
            token_date,
            tv_no,
            tv_date,
            net_gross,
            bt_tail,
            hoa_raw,
        });
    }

    let mut rows: Vec<Eb02ParsedBill> = Vec::with_capacity(pending.len());
    let mut seen_refs: HashSet<String> = HashSet::new();
    let mut sum_gross_p: i64 = 0;
    let mut sum_bt_p: i64 = 0;
    let mut sum_net_p: i64 = 0;

    for p in pending {
        if !seen_refs.insert(p.reference_no.clone()) {
            continue;
        }
        let (gross_amount, by_transfer, net_amount, cheque_no) =
            if let Some((g_p, b_p, n_p, chq, exact)) = solve_compact_amounts(&p.net_gross, &p.bt_tail) {
                sum_gross_p += g_p;
                sum_bt_p += b_p;
                sum_net_p += n_p;
                if !exact {
                    warnings.push(format!(
                        "Row {} ({}, ref {}): Verify By Transfer / Net split manually (raw='{}', tail='{}').",
                        p.sl_no, p.raw_bill_no, p.reference_no, p.net_gross, p.bt_tail
                    ));
                }
                (g_p as f64 / 100.0, b_p as f64 / 100.0, n_p as f64 / 100.0, chq)
            } else {
                warnings.push(format!(
                    "Row {} ({}, ref {}): Could not decode Gross/ByTransfer/Net (raw='{}', tail='{}').",
                    p.sl_no, p.raw_bill_no, p.reference_no, p.net_gross, p.bt_tail
                ));
                (0.0, 0.0, 0.0, String::new())
            };

        let hoa_accounting = sanitize_hoa(&p.hoa_raw);
        let numeric_bill_no = extract_numeric_bill_no(&p.raw_bill_no).unwrap_or_default();
        let financial_year = fy_from_ddmmyyyy(&p.bill_date).unwrap_or_default();
        let (
            suggested_bill_type,
            suggested_purpose,
            suggested_description,
            without_beneficiary,
            is_pba,
            is_pnrdiosms,
        ) = classify_eb02_bill(&p.raw_bill_no, &p.module);

        rows.push(Eb02ParsedBill {
            sl_no: p.sl_no,
            raw_bill_no: p.raw_bill_no,
            numeric_bill_no,
            bill_date: p.bill_date,
            reference_no: p.reference_no,
            module: p.module,
            tr_form_no: p.tr_form_no,
            token_no: p.token_no,
            token_date: p.token_date,
            tv_no: p.tv_no,
            tv_date: p.tv_date,
            cheque_no,
            gross_amount,
            by_transfer,
            net_amount,
            hoa_raw: p.hoa_raw,
            hoa_accounting,
            financial_year,
            already_exists: false,
            matched_bill_id: 0,
            matched_bill_no: String::new(),
            matched_bill_type: String::new(),
            mismatch_fields: Vec::new(),
            suggested_bill_type,
            suggested_purpose,
            suggested_description,
            without_beneficiary,
            is_pba,
            is_pnrdiosms,
        });
    }

    rows.sort_by_key(|r| r.sl_no);

    let (expected_total_bills, exact_footer_match) = parse_compact_total_footer(
        &footer_raw,
        sum_gross_p,
        sum_bt_p,
        sum_net_p,
        rows.len(),
    );

    if let Some(exp) = expected_total_bills {
        if rows.len() != exp {
            warnings.push(format!(
                "PDF header/footer reports {} bill(s), parsed {} row(s). Check Raw Text Preview if any row needs manual entry.",
                exp,
                rows.len()
            ));
        }
    } else if !footer_raw.is_empty() && !exact_footer_match {
        warnings.push(format!(
            "Could not fully verify PDF footer totals ('{}') against {} parsed row(s).",
            footer_raw,
            rows.len()
        ));
    }

    (period_from, period_to, expected_total_bills, rows, warnings)
}

/// Parses EB-02 extracted text into structured rows.
/// Supports both:
/// 1) Real `pdf-extract` compact right-to-left concatenated layout, and
/// 2) Whitespace-separated left-to-right layout (synthetic/alternate PDF extractors).
pub fn parse_eb02_text(raw_text: &str) -> (String, String, Option<usize>, Vec<Eb02ParsedBill>, Vec<String>) {
    // Try real compact stream layout first — it matches exact `pdf-extract` WBIFMS EB-02 output.
    let (c_from, c_to, c_exp, c_rows, c_warnings) = parse_eb02_compact(raw_text);
    if !c_rows.is_empty() {
        return (c_from, c_to, c_exp, c_rows, c_warnings);
    }

    let mut warnings = Vec::new();
    let period_re = Regex::new(
        r"(?i)(\d{2}/\d{2}/\d{4})(?:\s+Period\s+To:?)?\s+(\d{2}/\d{2}/\d{4})",
    )
    .unwrap();
    let mut period_from = String::new();
    let mut period_to = String::new();
    if let Some(caps) = period_re.captures(raw_text) {
        period_from = caps[1].to_string();
        period_to = caps[2].to_string();
    }

    let total_bills_re =
        Regex::new(r"(?i)Total\s+Number\s+of\s+Bill\s+passed\s+during\s+the\s+period\s*:?\s*(\d+)")
            .unwrap();
    let expected_total_bills = total_bills_re
        .captures(raw_text)
        .and_then(|c| c[1].parse::<usize>().ok());

    // Normalize line endings and collapse weird PDF replacement characters
    let normalized = raw_text
        .replace('\r', "\n")
        .replace('\u{00a0}', " ")
        .replace('\u{fffd}', "-");
    let lines: Vec<&str> = normalized.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();

    // Join lines belonging to a single row: each row starts with `<sl_no> ` followed by bill no/date/ref
    // and ends once a line contains a full Head of Account (`\d{2}-\d{4}-\d{2}-\d{3}-...-[VCN0]`).
    let hoa_re = Regex::new(r"\d{2}-\d{4}-\d{2}-\d{3}-\d{2}-\d{3}-\d{2}-\d{2}-[VCN0]").unwrap();
    let ref_re = Regex::new(r"\b(20\d{12})\b").unwrap();
    let date_re = Regex::new(r"\b(\d{2}/\d{2}/\d{4})\b").unwrap();
    let module_re = Regex::new(r"(?i)\b(e-Billing|HRMS)\b").unwrap();
    let tr_re = Regex::new(r"\b(TR-\d+[A-Z]?)\b").unwrap();
    let sl_start_re = Regex::new(r"^(\d{1,4})\s+(.+)$").unwrap();
    let row_num_re = Regex::new(r"^\d{1,3}(?:,\d{3})*(?:\.\d{1,2})?$|^\d+(?:\.\d{1,2})?$").unwrap();

    // Accumulate raw chunks between HOA occurrences, filtering out header/footer noise.
    let mut chunks: Vec<String> = Vec::new();
    let mut current = String::new();

    for line in &lines {
        let upper = line.to_ascii_uppercase();
        if upper.starts_with("DDO CODE")
            || upper.starts_with("DDO DESIGNATION")
            || upper.starts_with("PERIOD FROM")
            || upper.starts_with("REPORT SHOWING")
            || upper.starts_with("OFFICE NAME")
            || upper.starts_with("EB -")
            || upper.starts_with("SL")
            || upper.starts_with("NO:")
            || upper.starts_with("SUBMISSION")
            || upper.starts_with("TOKEN")
            || upper.starts_with("TREAURY")
            || upper.starts_with("TREASURY")
            || upper.starts_with("FORM")
            || upper.starts_with("GROS")
            || upper.starts_with("TRANSFER")
            || upper.starts_with("AMOUNT:")
            || upper.starts_with("CHEQUE")
            || upper.starts_with("TOTAL:")
            || upper == "BY"
            || upper == "NET"
            || upper == "T.R"
            || upper == "(₹)"
            || upper == "₹"
        {
            continue;
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(line);

        if hoa_re.is_match(line) && ref_re.is_match(&current) {
            chunks.push(current.clone());
            current.clear();
        }
    }

    let mut rows: Vec<Eb02ParsedBill> = Vec::new();
    let mut seen_refs: HashSet<String> = HashSet::new();

    for chunk in chunks {
        let Some(ref_m) = ref_re.find(&chunk) else {
            continue;
        };
        let reference_no = ref_m.as_str().to_string();
        if !seen_refs.insert(reference_no.clone()) {
            continue;
        }

        let Some(hoa_m) = hoa_re.find(&chunk) else {
            continue;
        };
        let hoa_raw = hoa_m.as_str().to_string();
        let hoa_accounting = sanitize_hoa(&hoa_raw);

        let before_ref = chunk[..ref_m.start()].trim();
        let after_ref = chunk[ref_m.end()..hoa_m.start()].trim();

        // Parse Sl No + Raw Bill No + Bill Date from `before_ref`
        let Some(date_m) = date_re.find(before_ref) else {
            warnings.push(format!("Skipped ref {} (missing Bill Date).", reference_no));
            continue;
        };
        let bill_date = date_m.as_str().to_string();

        // Extract prefix before first date OR module marker (handles wrapped rows where
        // `e-Billing TR-31 <amounts>` appears before the wrapped suffix & bill date!)
        let cut_pos = [
            date_m.start(),
            module_re.find(before_ref).map(|m| m.start()).unwrap_or(usize::MAX),
            tr_re.find(before_ref).map(|m| m.start()).unwrap_or(usize::MAX),
        ]
        .into_iter()
        .min()
        .unwrap_or(date_m.start());
        let prefix = before_ref[..cut_pos].trim();
        let (sl_no, mut raw_bill_no) = if let Some(caps) = sl_start_re.captures(prefix) {
            (
                caps[1].parse::<usize>().unwrap_or(rows.len() + 1),
                caps[2].trim().to_string(),
            )
        } else {
            (rows.len() + 1, prefix.to_string())
        };

        // Rejoin wrapped suffixes anywhere in the row chunk (`150-` + `PBA/KGR-I`, `PNRDIOSMS2` + `32`)
        raw_bill_no = raw_bill_no.replace(' ', "");
        let pba_suffix_re = Regex::new(r"(?i)\b(PB[AG]/[A-Z0-9-]+)\b").unwrap();
        if let Some(em) = pba_suffix_re.find(&chunk) {
            if !raw_bill_no.to_ascii_uppercase().contains(&em.as_str().to_ascii_uppercase()) {
                if raw_bill_no.ends_with('-') {
                    raw_bill_no.push_str(em.as_str());
                } else {
                    raw_bill_no.push('-');
                    raw_bill_no.push_str(em.as_str());
                }
            }
        }
        if raw_bill_no.to_ascii_uppercase().contains("PNRDIOSMS") {
            let cont_re = Regex::new(r"(?i)\b(PNRDIOSMS\d+)\b.*?\s(\d{1,2})\s+\d{2}/\d{2}/\d{4}").unwrap();
            if let Some(c) = cont_re.captures(&chunk) {
                raw_bill_no = format!("{}{}", &c[1], &c[2]);
            }
        }

        // Module & TR form
        let module = module_re
            .find(&chunk)
            .map(|m| {
                if m.as_str().eq_ignore_ascii_case("hrms") {
                    "HRMS".to_string()
                } else {
                    "e-Billing".to_string()
                }
            })
            .unwrap_or_else(|| "e-Billing".to_string());
        let tr_form_no = tr_re
            .find(&chunk)
            .map(|m| m.as_str().to_string())
            .unwrap_or_default();

        // Extract Gross, By Transfer, Net: find the numeric triple before the e-submission date!
        // Look at tokens after `tr_form_no` (or `after_ref`) up to the first date token after ref.
        let search_amounts_region = if let Some(tm) = tr_re.find(&chunk) {
            &chunk[tm.end()..hoa_m.start()]
        } else {
            after_ref
        };
        let mut amount_candidates: Vec<f64> = Vec::new();
        for tok in search_amounts_region.split_whitespace() {
            // Stop once we hit a date (e-submission date / token date) after we already have >= 2 numbers
            if date_re.is_match(tok) && amount_candidates.len() >= 2 {
                break;
            }
            if row_num_re.is_match(tok) {
                if let Some(v) = parse_amount_token(tok) {
                    amount_candidates.push(v);
                }
            }
        }
        // Also collect numbers between `ref` and `hoa` in case pdf_extract reordered `By Transfer = 0` after `ref`!
        let mut gross_amount = 0.0;
        let mut by_transfer = 0.0;
        let mut net_amount = 0.0;
        let mut found_triple = false;
        if amount_candidates.len() >= 3 {
            // Search for exact triple where gross - bt == net (within 0.01)
            for i in 0..=amount_candidates.len() - 3 {
                let g = amount_candidates[i];
                let b = amount_candidates[i + 1];
                let n = amount_candidates[i + 2];
                if g > 0.0 && ((g - b) - n).abs() < 0.02 {
                    gross_amount = g;
                    by_transfer = b;
                    net_amount = n;
                    found_triple = true;
                    break;
                }
            }
        }
        if !found_triple {
            // Fallback: handle wrapped `e-Billing TR-31 <gross> <net> ... <ref> <bt>` order
            let mut all_nums: Vec<f64> = Vec::new();
            for tok in after_ref.split_whitespace() {
                if date_re.is_match(tok) && all_nums.len() >= 2 {
                    break;
                }
                if row_num_re.is_match(tok) {
                    if let Some(v) = parse_amount_token(tok) {
                        all_nums.push(v);
                    }
                }
            }
            // Collect 1st & 2nd positive amounts after TR form as (gross, net) and check (gross - net)
            if let Some(tm) = tr_re.find(&chunk) {
                let tr_tail = &chunk[tm.end()..hoa_m.start()];
                let mut tr_nums: Vec<f64> = Vec::new();
                for tok in tr_tail.split_whitespace() {
                    if date_re.is_match(tok) {
                        break;
                    }
                    if row_num_re.is_match(tok) {
                        if let Some(v) = parse_amount_token(tok) {
                            tr_nums.push(v);
                        }
                    }
                }
                if tr_nums.len() == 2 && tr_nums[0] >= tr_nums[1] {
                    gross_amount = tr_nums[0];
                    net_amount = tr_nums[1];
                    by_transfer = ((gross_amount - net_amount) * 100.0).round() / 100.0;
                    found_triple = true;
                } else if tr_nums.len() >= 3 && ((tr_nums[0] - tr_nums[1]) - tr_nums[2]).abs() < 0.02 {
                    gross_amount = tr_nums[0];
                    by_transfer = tr_nums[1];
                    net_amount = tr_nums[2];
                    found_triple = true;
                }
            }
            if !found_triple && all_nums.len() >= 2 {
                gross_amount = all_nums[0];
                net_amount = all_nums[1];
                by_transfer = ((gross_amount - net_amount).max(0.0) * 100.0).round() / 100.0;
            }
        }

        if gross_amount <= 0.0 {
            warnings.push(format!(
                "Row {} ({}, ref {}): Could not parse positive Gross Amount — verify manually.",
                sl_no, raw_bill_no, reference_no
            ));
        }

        let numeric_bill_no = extract_numeric_bill_no(&raw_bill_no).unwrap_or_default();
        let financial_year = fy_from_ddmmyyyy(&bill_date).unwrap_or_default();
        let (suggested_bill_type, suggested_purpose, suggested_description, without_beneficiary, is_pba, is_pnrdiosms) =
            classify_eb02_bill(&raw_bill_no, &module);

        rows.push(Eb02ParsedBill {
            sl_no,
            raw_bill_no,
            numeric_bill_no,
            bill_date,
            reference_no,
            module,
            tr_form_no,
            token_no: String::new(),
            token_date: String::new(),
            tv_no: String::new(),
            tv_date: String::new(),
            cheque_no: String::new(),
            gross_amount,
            by_transfer,
            net_amount,
            hoa_raw,
            hoa_accounting,
            financial_year,
            already_exists: false,
            matched_bill_id: 0,
            matched_bill_no: String::new(),
            matched_bill_type: String::new(),
            mismatch_fields: Vec::new(),
            suggested_bill_type,
            suggested_purpose,
            suggested_description,
            without_beneficiary,
            is_pba,
            is_pnrdiosms,
        });
    }

    rows.sort_by_key(|r| r.sl_no);

    if let Some(exp) = expected_total_bills {
        if rows.len() != exp {
            warnings.push(format!(
                "PDF header reports {} bill(s), parsed {} row(s). Check Raw Text Preview if any row needs manual entry.",
                exp,
                rows.len()
            ));
        }
    }

    (period_from, period_to, expected_total_bills, rows, warnings)
}

pub fn preview_eb02_pdf(conn: &Connection, bytes: &[u8]) -> Result<Eb02PreviewResponse, String> {
    if !bytes.starts_with(b"%PDF") {
        return Err("Uploaded file is not a valid PDF document (%PDF header missing).".into());
    }
    let raw_text = pdf_extract::extract_text_from_mem(bytes)
        .map_err(|e| format!("Failed extracting text from EB-02 PDF: {}", e))?;

    let (period_from, period_to, expected_total_bills, mut rows, warnings) =
        parse_eb02_text(&raw_text);

    let detected_fy = fy_from_ddmmyyyy(&period_to)
        .or_else(|| fy_from_ddmmyyyy(&period_from))
        .or_else(|| rows.first().and_then(|r| if r.financial_year.is_empty() { None } else { Some(r.financial_year.clone()) }))
        .unwrap_or_default();

    struct ExistingBillInfo {
        bill_id: i64,
        bill_no: String,
        bill_type: String,
        bill_date: String,
        hoa_accounting: String,
        gross_amount: f64,
        by_transfer: f64,
    }

    // Load existing non-WBJIT / non-MGNREGA bills keyed by (fy, numeric_bill_no)
    let mut existing_map: HashMap<(String, String), ExistingBillInfo> = HashMap::new();
    let mut stmt = conn
        .prepare(
            "SELECT b.bill_id, b.financial_year, b.bill_no, b.bill_type, b.bill_date, b.hoa_accounting,
                    CASE WHEN b.gross_amount_override > 0 AND COALESCE((SELECT COUNT(*) FROM beneficiaries bn WHERE bn.bill_id = b.bill_id), 0) = 0
                         THEN b.gross_amount_override
                         ELSE COALESCE((SELECT SUM(bn.amount) FROM beneficiaries bn WHERE bn.bill_id = b.bill_id), 0.0)
                    END AS gross_amount,
                    b.by_transfer
             FROM bills b
             WHERE UPPER(TRIM(b.bill_type)) NOT IN ('MGNREGA', 'WBJIT_BILLS', 'WBJIT', 'VBGRAMG')",
        )
        .map_err(|e| e.to_string())?;
    let db_rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, f64>(6)?,
                r.get::<_, f64>(7)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    for (bill_id, fy, bill_no, bill_type, bill_date, hoa_accounting, gross_amount, by_transfer) in db_rows {
        if let Some(num) = extract_numeric_bill_no(&bill_no) {
            existing_map.entry((fy, num)).or_insert(ExistingBillInfo {
                bill_id,
                bill_no,
                bill_type,
                bill_date,
                hoa_accounting,
                gross_amount,
                by_transfer,
            });
        }
    }

    let mut already_existing_count = 0usize;
    let mut missing_count = 0usize;
    let mut mismatch_count = 0usize;
    for row in &mut rows {
        if row.financial_year.is_empty() {
            row.financial_year = detected_fy.clone();
        }
        if !row.numeric_bill_no.is_empty() {
            if let Some(info) =
                existing_map.get(&(row.financial_year.clone(), row.numeric_bill_no.clone()))
            {
                row.already_exists = true;
                row.matched_bill_id = info.bill_id;
                row.matched_bill_no = info.bill_no.clone();
                row.matched_bill_type = info.bill_type.clone();
                // Full Treasury Reconciliation: flag mismatches on Gross, By Transfer, HOA, Date
                let mut mm = Vec::new();
                if (info.gross_amount - row.gross_amount).abs() > 0.5 {
                    mm.push(format!("Gross (DB {:.0} vs PDF {:.0})", info.gross_amount, row.gross_amount));
                }
                if (info.by_transfer - row.by_transfer).abs() > 0.5 {
                    mm.push(format!("By Transfer (DB {:.0} vs PDF {:.0})", info.by_transfer, row.by_transfer));
                }
                if sanitize_hoa(&info.hoa_accounting) != sanitize_hoa(&row.hoa_accounting) {
                    mm.push(format!("HOA (DB {} vs PDF {})", info.hoa_accounting, row.hoa_accounting));
                }
                if info.bill_date.trim() != row.bill_date.trim() {
                    mm.push(format!("Date (DB {} vs PDF {})", info.bill_date, row.bill_date));
                }
                if !mm.is_empty() {
                    mismatch_count += 1;
                }
                row.mismatch_fields = mm;
                already_existing_count += 1;
                continue;
            }
        }
        missing_count += 1;
    }

    let raw_text_preview: String = raw_text.chars().take(5000).collect();
    Ok(Eb02PreviewResponse {
        period_from,
        period_to,
        detected_fy,
        total_parsed: rows.len(),
        already_existing_count,
        missing_count,
        mismatch_count,
        expected_total_bills,
        rows,
        warnings,
        raw_text_preview,
    })
}

/// Also keeps `params` import used cleanly across builds
#[allow(dead_code)]
pub fn db_bill_exists_by_numeric(
    conn: &Connection,
    financial_year: &str,
    numeric_bill_no: &str,
) -> Result<Option<(String, String)>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT bill_no, bill_type
             FROM bills
             WHERE financial_year = ?1
               AND UPPER(TRIM(bill_type)) NOT IN ('MGNREGA', 'WBJIT_BILLS', 'WBJIT', 'VBGRAMG')",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![financial_year.trim()], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    for (bno, btype) in rows {
        if extract_numeric_bill_no(&bno).as_deref() == Some(numeric_bill_no) {
            return Ok(Some((bno, btype)));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_numeric_bill_no_handles_prefixes_suffixes_and_ignores_long_ids() {
        assert_eq!(extract_numeric_bill_no("150-PBA/KGR-I"), Some("150".into()));
        assert_eq!(extract_numeric_bill_no("150-PBA/KGR-I/26-27"), Some("150".into()));
        assert_eq!(extract_numeric_bill_no("204-PBG/KGR-I"), Some("204".into()));
        assert_eq!(extract_numeric_bill_no("PNRDIOSMS232"), Some("232".into()));
        assert_eq!(extract_numeric_bill_no("PNRDIOSMS25"), Some("25".into()));
        assert_eq!(extract_numeric_bill_no("009/26-27"), Some("9".into()));
        assert_eq!(extract_numeric_bill_no("9"), Some("9".into()));
        assert_eq!(extract_numeric_bill_no("1234/26-27"), Some("1234".into()));
        assert_eq!(extract_numeric_bill_no("01000550931"), None);
    }

    #[test]
    fn classify_eb02_bill_follows_rules() {
        let (t, p, d, wo, is_pba, is_pnr) = classify_eb02_bill("150-PBA/KGR-I", "e-Billing");
        assert_eq!(t, "BENEFICIARY");
        assert!(wo && is_pba && !is_pnr);
        assert_eq!(p, "PBA Bill");
        assert_eq!(d, "");

        let (t, p, d, wo, is_pba, is_pnr) = classify_eb02_bill("PNRDIOSMS232", "e-Billing");
        assert_eq!(t, "STANDARD");
        assert!(!wo && !is_pba && is_pnr);
        assert_eq!(p, "GP Staff Salary Bill");
        assert_eq!(d, "Gram Panchayat Staff Salary Bill");

        let (t, p, _, wo, _, _) = classify_eb02_bill("196", "HRMS");
        assert_eq!(t, "STANDARD");
        assert!(!wo);
        assert_eq!(p, "Salary / Arrear / Bonus Bill");

        let (t, p, d, wo, _, _) = classify_eb02_bill("104", "e-Billing");
        assert_eq!(t, "STANDARD");
        assert!(!wo);
        assert_eq!(p, "UNKNOWN");
        assert_eq!(d, "UNKNOWN");
    }

    #[test]
    fn parse_eb02_text_extracts_standard_hrms_and_wrapped_rows() {
        let sample = r#"
REPORT SHOWING BILLS PROCESSED BY P.A.O/TREASURY
Period From: 01/08/2026 Period To: 31/08/2026
1 104 20/07/2026 20260718786811 e-Billing TR-26 1096478 0 1096478 23/07/2026 3947 27/07/2026 2015/7 & 12/08/2026 68-2015-00-106-00-001-50-00-V
10 202 21/08/2026 20260818950864 HRMS TR-26 35000 150 34850 21/08/2026 5157 24/08/2026 2204/26 & 24/08/2026 59-2204-00-001-00-003-02-00-V
11 150- e-Billing TR-31 6000000 6000000 10/08/2026 4577 10/08/2026 2216/25 & 11/08/2026
PBA/KGR-I
10/08/2026 20260818872033 0 40-2216-03-002-00-001-35-00-V
77 PNRDIOSMS2 e-Billing TR-31 3662514 3122659 27/08/2026 5434 27/08/2026 2515/25 & 31/08/2026
32
27/08/2026 20260818979453 539855 823648 40-2515-00-198-00-026-36-00-V
Total Number of Bill passed during the period: 4
"#;
        let (from, to, exp, rows, _warnings) = parse_eb02_text(sample);
        assert_eq!(from, "01/08/2026");
        assert_eq!(to, "31/08/2026");
        assert_eq!(exp, Some(4));
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].numeric_bill_no, "104");
        assert_eq!(rows[0].gross_amount, 1096478.0);
        assert_eq!(rows[1].numeric_bill_no, "202");
        assert_eq!(rows[1].by_transfer, 150.0);
        assert_eq!(rows[1].net_amount, 34850.0);
        assert_eq!(rows[2].numeric_bill_no, "150");
        assert!(rows[2].is_pba);
        assert_eq!(rows[2].gross_amount, 6000000.0);
        assert_eq!(rows[3].numeric_bill_no, "232");
        assert!(rows[3].is_pnrdiosms);
        assert_eq!(rows[3].by_transfer, 539855.0);
        assert_eq!(rows[3].net_amount, 3122659.0);
    }

    #[test]
    fn parse_eb02_compact_real_layout_and_extracts_treasury_fields() {
        let compact = concat!(
            "Period From:   Period To:   DDO Code:SAMPLE00101/07/202631/07/2026SampleTreasury ",
            "Head of Account:",
            "12015/20 & 24/07/202624/07/2026387823/07/2026203000203000TR-26e-Billing10522/07/20262026071879691368-2015-00-106-00-001-50-00-V0",
            "22515/33 & 31/07/202630/07/2026419230/07/202630518033573774TR-31e-BillingPNRDIOSMS440824/07/20262026071883214540-2515-00-101-00-004-36-00-V521971823641",
            "Total:Total Number of Bill passed during the period:377677452197132548032"
        );
        let (from, to, exp, rows, warnings) = parse_eb02_text(compact);
        assert_eq!(from, "01/07/2026");
        assert_eq!(to, "31/07/2026");
        assert_eq!(exp, Some(2));
        assert!(warnings.is_empty(), "warnings: {:?}", warnings);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].tv_no, "2015/20");
        assert_eq!(rows[0].tv_date, "24/07/2026");
        assert_eq!(rows[0].token_no, "3878");
        assert_eq!(rows[0].token_date, "24/07/2026");
        assert_eq!(rows[1].cheque_no, "823641");
        assert_eq!(rows[1].by_transfer, 521971.0);
        assert_eq!(rows[1].net_amount, 3051803.0);
    }

    #[test]
    fn parse_all_real_eb02_pdfs_if_present() {
        let Ok(base) = std::env::var("WBIFMS_EB02_TEST_DIR") else {
            return;
        };
        let cases = [
            ("APRIL_26.pdf",     "media_1798225536641_17576723.pdf", 18usize,   6844170.0, 1508016.0,   5336154.0),
            ("MAY_26.pdf",       "media_1798225536613_f6b81c2a.pdf", 29usize,   4427045.0,  924551.0,   3502494.0),
            ("JUNE_2026.pdf",    "media_1798225536636_1cf0f727.pdf", 26usize,  11298295.0, 2070541.0,   9227754.0),
            ("JULY_26.pdf",      "media_1798225536613_3526cf9c.pdf", 27usize,   7927416.0, 1523816.0,   6403600.0),
            ("AUGUST_26.pdf",    "media_1798225536644_8bd3ec97.pdf", 86usize, 320762152.0, 1671913.0, 319090239.0),
            ("SEPTEMBER_26.pdf", "media_1798225536612_be1f3f42.pdf", 67usize, 105447666.0, 1516500.0, 103931166.0),
            ("OCTOBER_26.pdf",   "media_1798225536653_d967e8df.pdf", 54usize,  35794599.0, 2061145.0,  33733454.0),
            ("NOVEMBER_26.pdf",  "media_1798225536653_4bb34ef4.pdf", 61usize,  29864753.0, 3346702.0,  26518051.0),
            ("DECEMBER_26.pdf",  "media_1798225536612_c16db950.pdf", 23usize,  18888973.0,    4418.0,  18884555.0),
        ];

        for (label, fname, exp_cnt, exp_gross, exp_bt, exp_net) in cases {
            let path = std::path::Path::new(&base).join(fname);
            if !path.exists() {
                continue;
            }
            let bytes = std::fs::read(&path).expect("read pdf");
            let text = pdf_extract::extract_text_from_mem(&bytes).expect("extract text");
            let (from, to, exp_hdr, rows, warnings) = parse_eb02_text(&text);
            let sum_g: f64 = rows.iter().map(|r| r.gross_amount).sum();
            let sum_b: f64 = rows.iter().map(|r| r.by_transfer).sum();
            let sum_n: f64 = rows.iter().map(|r| r.net_amount).sum();
            println!(
                "{:17} | {}..{} | rows={}/{} (hdr={:?}) | G={:.0}/{:.0} B={:.0}/{:.0} N={:.0}/{:.0} | warn={:?}",
                label, from, to, rows.len(), exp_cnt, exp_hdr, sum_g, exp_gross, sum_b, exp_bt, sum_n, exp_net, warnings
            );
            assert_eq!(rows.len(), exp_cnt, "{}: row count mismatch", label);
            assert!((sum_g - exp_gross).abs() < 0.01, "{}: gross mismatch", label);
            assert!((sum_b - exp_bt).abs() < 0.01, "{}: bt mismatch", label);
            assert!((sum_n - exp_net).abs() < 0.01, "{}: net mismatch", label);
            assert!(warnings.is_empty(), "{}: unexpected warnings: {:?}", label, warnings);
        }
    }
}
