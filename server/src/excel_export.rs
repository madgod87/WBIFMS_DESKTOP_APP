use crate::models::{
    AllotmentRecord, BillDeductionsReportRow, BillDetail, BillSummary, EmdBeneficiaryReportRow,
    HoaClosingBalance, PbaBeneficiaryReportRow, ReportExcelRequest, WbjitMgnregaReport,
};
use rust_xlsxwriter::{
    Color, ExcelDateTime, Format, FormatAlign, FormatBorder, Formula, Workbook, Worksheet,
};

const INR_EXCEL_FMT: &str = r###"[>=10000000]"₹"##\,##\,##\,##0.00;[>=100000]"₹"##\,##\,##0.00;"₹"#,##0.00"###;
const PLAIN_INR_EXCEL_FMT: &str =
    r###"[>=10000000]##\,##\,##\,##0.00;[>=100000]##\,##\,##0.00;#,##0.00"###;

const NAVY_HEX: u32 = 0x0F2A44;
const HEADER_BORDER_HEX: u32 = 0x1E3A5F;
const TEXT_HEX: u32 = 0x0F172A;
const SUBTITLE_HEX: u32 = 0x475569;
const CELL_BORDER_HEX: u32 = 0xCBD5E1;
const ZEBRA_HEX: u32 = 0xF8FAFC;
const TOTAL_BG_HEX: u32 = 0xE2E8F0;

struct ExcelReportStyles {
    title: Format,
    subtitle: Format,
    header: Format,
    text_left_even: Format,
    text_left_odd: Format,
    text_center_even: Format,
    text_center_odd: Format,
    text_right_even: Format,
    text_right_odd: Format,
    num_inr_even: Format,
    num_inr_odd: Format,
    num_plain_even: Format,
    num_plain_odd: Format,
    num_int_even: Format,
    num_int_odd: Format,
    num_int_center_even: Format,
    num_int_center_odd: Format,
    total_left: Format,
    total_center: Format,
    total_right: Format,
    total_inr: Format,
    total_plain: Format,
    total_int: Format,
}

impl ExcelReportStyles {
    fn new() -> Self {
        let even_bg = Color::White;
        let odd_bg = Color::RGB(ZEBRA_HEX);

        Self {
            title: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(14)
                .set_font_color(Color::RGB(NAVY_HEX))
                .set_align(FormatAlign::Left)
                .set_align(FormatAlign::VerticalCenter)
                .set_text_wrap(),
            subtitle: Format::new()
                .set_italic()
                .set_font_name("Calibri")
                .set_font_size(9.5)
                .set_font_color(Color::RGB(SUBTITLE_HEX))
                .set_align(FormatAlign::Left)
                .set_align(FormatAlign::VerticalCenter)
                .set_text_wrap(),
            header: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(9.5)
                .set_font_color(Color::White)
                .set_background_color(Color::RGB(NAVY_HEX))
                .set_border(FormatBorder::Thin)
                .set_border_color(Color::RGB(HEADER_BORDER_HEX))
                .set_align(FormatAlign::Center)
                .set_align(FormatAlign::VerticalCenter)
                .set_text_wrap(),
            text_left_even: build_data_format(FormatAlign::Left, even_bg, None, true),
            text_left_odd: build_data_format(FormatAlign::Left, odd_bg, None, true),
            text_center_even: build_data_format(FormatAlign::Center, even_bg, None, true),
            text_center_odd: build_data_format(FormatAlign::Center, odd_bg, None, true),
            text_right_even: build_data_format(FormatAlign::Right, even_bg, None, true),
            text_right_odd: build_data_format(FormatAlign::Right, odd_bg, None, true),
            num_inr_even: build_data_format(FormatAlign::Right, even_bg, Some(INR_EXCEL_FMT), false),
            num_inr_odd: build_data_format(FormatAlign::Right, odd_bg, Some(INR_EXCEL_FMT), false),
            num_plain_even: build_data_format(
                FormatAlign::Right,
                even_bg,
                Some(PLAIN_INR_EXCEL_FMT),
                false,
            ),
            num_plain_odd: build_data_format(
                FormatAlign::Right,
                odd_bg,
                Some(PLAIN_INR_EXCEL_FMT),
                false,
            ),
            num_int_even: build_data_format(FormatAlign::Right, even_bg, Some("0"), false),
            num_int_odd: build_data_format(FormatAlign::Right, odd_bg, Some("0"), false),
            num_int_center_even: build_data_format(FormatAlign::Center, even_bg, Some("0"), false),
            num_int_center_odd: build_data_format(FormatAlign::Center, odd_bg, Some("0"), false),
            total_left: build_total_format(FormatAlign::Left, None),
            total_center: build_total_format(FormatAlign::Center, None),
            total_right: build_total_format(FormatAlign::Right, None),
            total_inr: build_total_format(FormatAlign::Right, Some(INR_EXCEL_FMT)),
            total_plain: build_total_format(FormatAlign::Right, Some(PLAIN_INR_EXCEL_FMT)),
            total_int: build_total_format(FormatAlign::Right, Some("0")),
        }
    }

    fn text_left(&self, is_odd: bool) -> &Format {
        if is_odd { &self.text_left_odd } else { &self.text_left_even }
    }

    fn text_center(&self, is_odd: bool) -> &Format {
        if is_odd { &self.text_center_odd } else { &self.text_center_even }
    }

    fn text_right(&self, is_odd: bool) -> &Format {
        if is_odd { &self.text_right_odd } else { &self.text_right_even }
    }

    fn num_inr(&self, is_odd: bool) -> &Format {
        if is_odd { &self.num_inr_odd } else { &self.num_inr_even }
    }

    fn num_plain(&self, is_odd: bool) -> &Format {
        if is_odd { &self.num_plain_odd } else { &self.num_plain_even }
    }

    fn num_int(&self, is_odd: bool) -> &Format {
        if is_odd { &self.num_int_odd } else { &self.num_int_even }
    }

    fn num_int_center(&self, is_odd: bool) -> &Format {
        if is_odd { &self.num_int_center_odd } else { &self.num_int_center_even }
    }
}

fn build_data_format(
    align: FormatAlign,
    bg_color: Color,
    num_format: Option<&str>,
    wrap: bool,
) -> Format {
    let mut fmt = Format::new()
        .set_font_name("Calibri")
        .set_font_size(9.5)
        .set_font_color(Color::RGB(TEXT_HEX))
        .set_background_color(bg_color)
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(CELL_BORDER_HEX))
        .set_align(align)
        .set_align(FormatAlign::VerticalCenter);
    if wrap {
        fmt = fmt.set_text_wrap();
    }
    if let Some(nf) = num_format {
        fmt = fmt.set_num_format(nf);
    }
    fmt
}

fn build_total_format(align: FormatAlign, num_format: Option<&str>) -> Format {
    let mut fmt = Format::new()
        .set_bold()
        .set_font_name("Calibri")
        .set_font_size(9.5)
        .set_font_color(Color::RGB(NAVY_HEX))
        .set_background_color(Color::RGB(TOTAL_BG_HEX))
        .set_border_top(FormatBorder::Medium)
        .set_border_top_color(Color::RGB(NAVY_HEX))
        .set_border_bottom(FormatBorder::Double)
        .set_border_bottom_color(Color::RGB(NAVY_HEX))
        .set_border_left(FormatBorder::Thin)
        .set_border_left_color(Color::RGB(CELL_BORDER_HEX))
        .set_border_right(FormatBorder::Thin)
        .set_border_right_color(Color::RGB(CELL_BORDER_HEX))
        .set_align(align)
        .set_align(FormatAlign::VerticalCenter)
        .set_text_wrap();
    if let Some(nf) = num_format {
        fmt = fmt.set_num_format(nf);
    }
    fmt
}

fn estimate_wrapped_lines(text: &str, col_width_chars: f64) -> usize {
    if text.trim().is_empty() {
        return 1;
    }
    // Excel column widths are calibrated for 11pt Calibri '0' glyphs; at 9.5pt slightly more fits.
    let usable = (col_width_chars * 1.02 - 1.2).max(4.0);
    let mut total_lines = 0usize;

    for paragraph in text.split('\n') {
        let p = paragraph.trim();
        if p.is_empty() {
            total_lines += 1;
            continue;
        }
        // Split keeping delimiters (spaces, commas, semicolons) so wrap matches Excel's line breaking.
        let mut tokens: Vec<String> = Vec::new();
        let mut current = String::new();
        for ch in p.chars() {
            current.push(ch);
            if matches!(ch, ' ' | ',' | ';' | '\t') {
                tokens.push(std::mem::take(&mut current));
            }
        }
        if !current.is_empty() {
            tokens.push(current);
        }

        let mut line_len = 0.0f64;
        let mut lines_in_p = 1usize;
        for tok in tokens {
            let tok_len = tok.chars().count() as f64;
            let trimmed_len = tok.trim_end().chars().count() as f64;
            if line_len == 0.0 {
                if trimmed_len <= usable {
                    line_len = tok_len;
                } else {
                    let full_wraps = (trimmed_len / usable).ceil() as usize;
                    lines_in_p += full_wraps.saturating_sub(1);
                    let rem = trimmed_len % usable;
                    line_len = if rem == 0.0 { usable } else { rem };
                    if tok_len > trimmed_len && line_len + (tok_len - trimmed_len) <= usable {
                        line_len += tok_len - trimmed_len;
                    }
                }
            } else if line_len + trimmed_len <= usable {
                line_len += tok_len;
            } else {
                lines_in_p += 1;
                let t = tok.trim_start();
                let t_len = t.chars().count() as f64;
                let t_trim = t.trim_end().chars().count() as f64;
                if t_trim <= usable {
                    line_len = t_len;
                } else {
                    let full_wraps = (t_trim / usable).ceil() as usize;
                    lines_in_p += full_wraps.saturating_sub(1);
                    let rem = t_trim % usable;
                    line_len = if rem == 0.0 { usable } else { rem };
                }
            }
        }
        total_lines += lines_in_p.max(1);
    }

    total_lines.max(1)
}

fn format_heading(office_name: &str, title: &str) -> String {
    if office_name.trim().is_empty() {
        title.to_string()
    } else {
        format!("{} — {}", office_name.trim(), title)
    }
}

fn write_banner_and_headers(
    sheet: &mut Worksheet,
    heading: &str,
    subtitle: &str,
    headers: &[&str],
    widths: &[f64],
    styles: &ExcelReportStyles,
) -> Result<u32, String> {
    let last_col = (headers.len().saturating_sub(1)) as u16;
    let total_width: f64 = widths.iter().sum();

    if last_col > 0 {
        sheet
            .merge_range(0, 0, 0, last_col, heading, &styles.title)
            .map_err(|e| e.to_string())?;
        sheet
            .merge_range(1, 0, 1, last_col, subtitle, &styles.subtitle)
            .map_err(|e| e.to_string())?;
    } else {
        sheet
            .write_string_with_format(0, 0, heading, &styles.title)
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(1, 0, subtitle, &styles.subtitle)
            .map_err(|e| e.to_string())?;
    }

    let title_lines = estimate_wrapped_lines(heading, (total_width * 0.72).max(20.0));
    let sub_lines = estimate_wrapped_lines(subtitle, total_width.max(20.0));
    sheet
        .set_row_height(0, (title_lines as f64 * 19.0 + 8.0).clamp(26.0, 72.0))
        .map_err(|e| e.to_string())?;
    sheet
        .set_row_height(1, (sub_lines as f64 * 14.0 + 6.0).clamp(19.0, 64.0))
        .map_err(|e| e.to_string())?;
    sheet.set_row_height(2, 6.0).map_err(|e| e.to_string())?;

    let header_row: u32 = 3;
    sheet
        .set_freeze_panes(header_row + 1, 0)
        .map_err(|e| e.to_string())?;

    let mut header_max_lines = 1usize;
    for (col_idx, h) in headers.iter().enumerate() {
        sheet
            .write_string_with_format(header_row, col_idx as u16, *h, &styles.header)
            .map_err(|e| e.to_string())?;
        let w = widths.get(col_idx).copied().unwrap_or(14.0);
        sheet
            .set_column_width(col_idx as u16, w)
            .map_err(|e| e.to_string())?;
        let lines = estimate_wrapped_lines(h, w);
        if lines > header_max_lines {
            header_max_lines = lines;
        }
    }
    sheet
        .set_row_height(
            header_row,
            (header_max_lines as f64 * 14.0 + 10.0).clamp(24.0, 60.0),
        )
        .map_err(|e| e.to_string())?;

    Ok(header_row)
}

fn set_auto_row_height(
    sheet: &mut Worksheet,
    row: u32,
    wrapped_pairs: &[(&str, f64)],
    min_pt: f64,
    line_pt: f64,
    pad_pt: f64,
) -> Result<(), String> {
    let mut max_lines = 1usize;
    for (text, col_width) in wrapped_pairs {
        let lines = estimate_wrapped_lines(text, *col_width);
        if lines > max_lines {
            max_lines = lines;
        }
    }
    let height = (max_lines as f64 * line_pt + pad_pt).clamp(min_pt, 409.0);
    sheet
        .set_row_height(row, height)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn write_total_row_blanks(
    sheet: &mut Worksheet,
    row: u32,
    col_count: usize,
    styles: &ExcelReportStyles,
) -> Result<(), String> {
    for col in 0..col_count {
        sheet
            .write_blank(row, col as u16, &styles.total_left)
            .map_err(|e| e.to_string())?;
    }
    sheet
        .set_row_height(row, 24.0)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn apply_sheet_print_setup(
    sheet: &mut Worksheet,
    office_name: &str,
    header_row: u32,
    col_count: usize,
    total_table_width: f64,
    force_landscape: bool,
) -> Result<(), String> {
    sheet.set_paper_size(9); // A4
    if force_landscape || col_count > 6 || total_table_width > 95.0 {
        sheet.set_landscape();
    } else {
        sheet.set_portrait();
    }
    sheet.set_margins(0.3, 0.3, 0.45, 0.45, 0.2, 0.2);
    sheet.set_print_center_horizontally(true);
    sheet.set_print_fit_to_pages(1, 0);
    sheet.set_print_gridlines(false);
    sheet.set_print_headings(false);
    sheet
        .set_repeat_rows(header_row, header_row)
        .map_err(|e| e.to_string())?;

    let footer_left = if office_name.trim().is_empty() {
        "WBIFMS Bill && Allotment Manager".to_string()
    } else {
        office_name.trim().replace('&', "&&")
    };
    sheet.set_footer(&format!("&L{}&RPage &P of &N", footer_left));
    Ok(())
}

fn finalize_report_sheet(
    sheet: &mut Worksheet,
    office_name: &str,
    header_row: u32,
    data_row_count: u32,
    col_count: usize,
    total_table_width: f64,
    force_landscape: bool,
) -> Result<(), String> {
    let last_col = (col_count.saturating_sub(1)) as u16;
    if data_row_count > 0 {
        sheet
            .autofilter(header_row, 0, header_row + data_row_count, last_col)
            .map_err(|e| e.to_string())?;
    }
    apply_sheet_print_setup(
        sheet,
        office_name,
        header_row,
        col_count,
        total_table_width,
        force_landscape,
    )
}

fn is_single_code_token(s: &str) -> bool {
    let t = s.trim();
    !t.is_empty() && !t.contains(' ') && t.chars().count() >= 10
}

fn adjust_col_width_from_values(
    base_width: f64,
    header_label: &str,
    align: &str,
    samples: &[&str],
    min_w: f64,
    max_w: f64,
) -> f64 {
    let label_len = header_label.trim().chars().count() as f64;
    let max_label_word = header_label
        .split_whitespace()
        .map(|w| w.chars().count())
        .max()
        .unwrap_or(0) as f64;

    let mut max_len = 0usize;
    let mut p90_samples: Vec<usize> = Vec::with_capacity(samples.len());
    let mut max_code_len = 0usize;
    let mut has_long_csv = false;

    for raw in samples {
        let val = raw.trim();
        if val.is_empty() {
            continue;
        }
        for part in val.split('\n') {
            let len = part.trim().chars().count();
            if len > max_len {
                max_len = len;
            }
            p90_samples.push(len);
            if is_single_code_token(part) && len > max_code_len {
                max_code_len = len;
            }
            if len > 90 && part.contains(',') {
                has_long_csv = true;
            }
        }
    }

    let mut w = base_width;
    w = w.max((max_label_word + 2.5).min(20.0));
    if label_len <= 14.0 {
        w = w.max((label_len + 2.5).min(16.0));
    }

    if align == "right" {
        if max_len <= 5 && label_len <= 6.0 {
            w = w.clamp(min_w, 8.5).max(max_len as f64 + 2.0);
        } else {
            let est_num_chars = if max_len > 6 && max_len <= 12 {
                max_len + 3
            } else {
                max_len + 2
            };
            w = w.max((est_num_chars as f64).min(22.0));
        }
    } else if align == "center" && max_len <= 14 {
        w = w.max((max_len as f64 + 2.5).min(18.0));
    } else {
        if max_code_len > 0 {
            w = w.max((max_code_len as f64 + 2.0).min(34.0));
        }
        if has_long_csv {
            w = w.max(50.0);
        } else if !p90_samples.is_empty() {
            p90_samples.sort_unstable();
            let idx90 = ((p90_samples.len() as f64) * 0.9).floor() as usize;
            let p90 = p90_samples[idx90.min(p90_samples.len() - 1)];
            let target = if max_len <= 34 {
                max_len as f64 + 2.2
            } else {
                (p90 as f64 * 0.95 + 2.0).clamp(24.0, 38.0)
            };
            w = w.max(target);
        }
    }

    let cap = if has_long_csv { max_w.max(52.0) } else { max_w };
    w.clamp(min_w, cap)
}

fn compute_dynamic_column_widths(req: &ReportExcelRequest) -> Vec<f64> {
    let max_hint = req
        .columns
        .iter()
        .map(|c| c.width)
        .fold(0.0f64, f64::max);
    let is_char_width_hint = max_hint > 4.5;

    let mut widths = Vec::with_capacity(req.columns.len());
    for (col_idx, col) in req.columns.iter().enumerate() {
        let base = if is_char_width_hint {
            col.width.clamp(5.5, 48.0)
        } else {
            (col.width * 13.5).clamp(5.5, 42.0)
        };
        let mut samples: Vec<&str> = req
            .rows
            .iter()
            .filter_map(|r| r.get(col_idx).map(String::as_str))
            .collect();
        if let Some(totals) = &req.totals {
            if let Some(t) = totals.get(col_idx) {
                samples.push(t.as_str());
            }
        }
        widths.push(adjust_col_width_from_values(
            base,
            &col.label,
            &col.align,
            &samples,
            5.5,
            42.0,
        ));
    }
    widths
}

pub fn export_closing_balance_bytes(
    office_name: &str,
    financial_year: &str,
    hoa_balances: &[HoaClosingBalance],
    allotments: &[AllotmentRecord],
) -> Result<Vec<u8>, String> {
    let mut workbook = Workbook::new();
    let styles = ExcelReportStyles::new();
    let generated = chrono::Local::now().format("%d/%m/%Y %I:%M %p");

    // Sheet 1: HOA Closing Balance Summary
    let sheet1 = workbook.add_worksheet();
    sheet1
        .set_name("HOA Closing Balance")
        .map_err(|e| e.to_string())?;
    let headers1 = [
        "Sl.",
        "Head of Account (HOA)",
        "Description",
        "FY",
        "Allotments",
        "Total Allotted (₹)",
        "Withdrawal (₹)",
        "Net Allotted (₹)",
        "Expenditure (₹)",
        "Closing Balance (₹)",
    ];
    let mut widths1 = vec![6.0, 31.0, 32.0, 12.0, 11.0, 18.0, 16.0, 18.0, 18.0, 20.0];
    let hoas: Vec<&str> = hoa_balances.iter().map(|h| h.hoa_accounting.as_str()).collect();
    let descs: Vec<&str> = hoa_balances.iter().map(|h| h.hoa_description.as_str()).collect();
    widths1[1] = adjust_col_width_from_values(widths1[1], headers1[1], "left", &hoas, 26.0, 38.0);
    widths1[2] = adjust_col_width_from_values(widths1[2], headers1[2], "left", &descs, 24.0, 44.0);

    let hr1 = write_banner_and_headers(
        sheet1,
        &format_heading(office_name, "CLOSING BALANCE STATEMENT"),
        &format!(
            "Financial Year: {} | HOAs: {} | Generated: {}",
            financial_year,
            hoa_balances.len(),
            generated
        ),
        &headers1,
        &widths1,
        &styles,
    )?;

    let mut row_idx: u32 = hr1 + 1;
    for (i, h) in hoa_balances.iter().enumerate() {
        let odd = i % 2 == 1;
        sheet1
            .write_number_with_format(row_idx, 0, (i + 1) as f64, styles.num_int(odd))
            .map_err(|e| e.to_string())?;
        sheet1
            .write_string_with_format(row_idx, 1, &h.hoa_accounting, styles.text_left(odd))
            .map_err(|e| e.to_string())?;
        sheet1
            .write_string_with_format(row_idx, 2, &h.hoa_description, styles.text_left(odd))
            .map_err(|e| e.to_string())?;
        sheet1
            .write_string_with_format(row_idx, 3, &h.financial_year, styles.text_center(odd))
            .map_err(|e| e.to_string())?;
        sheet1
            .write_number_with_format(row_idx, 4, h.allotment_count as f64, styles.num_int_center(odd))
            .map_err(|e| e.to_string())?;
        sheet1
            .write_number_with_format(row_idx, 5, h.total_allotted, styles.num_inr(odd))
            .map_err(|e| e.to_string())?;
        sheet1
            .write_number_with_format(row_idx, 6, h.total_withdrawal, styles.num_inr(odd))
            .map_err(|e| e.to_string())?;
        sheet1
            .write_number_with_format(row_idx, 7, h.total_net_allotted, styles.num_inr(odd))
            .map_err(|e| e.to_string())?;
        sheet1
            .write_number_with_format(row_idx, 8, h.total_expenditure, styles.num_inr(odd))
            .map_err(|e| e.to_string())?;
        sheet1
            .write_number_with_format(row_idx, 9, h.closing_balance, styles.num_inr(odd))
            .map_err(|e| e.to_string())?;
        set_auto_row_height(
            sheet1,
            row_idx,
            &[
                (&h.hoa_accounting, widths1[1]),
                (&h.hoa_description, widths1[2]),
            ],
            19.0,
            13.0,
            7.0,
        )?;
        row_idx += 1;
    }

    if !hoa_balances.is_empty() {
        let last_data_row = row_idx;
        write_total_row_blanks(sheet1, row_idx, headers1.len(), &styles)?;
        sheet1
            .write_string_with_format(row_idx, 4, "GRAND TOTAL", &styles.total_right)
            .map_err(|e| e.to_string())?;
        for (col, letter) in [(5u16, "F"), (6, "G"), (7, "H"), (8, "I"), (9, "J")] {
            let formula = format!("=SUM({}5:{}{})", letter, letter, last_data_row);
            sheet1
                .write_formula_with_format(row_idx, col, Formula::new(formula), &styles.total_inr)
                .map_err(|e| e.to_string())?;
        }
    }

    finalize_report_sheet(
        sheet1,
        office_name,
        hr1,
        hoa_balances.len() as u32,
        headers1.len(),
        widths1.iter().sum(),
        true,
    )?;

    // Sheet 2: Allotment-wise Detailed Ledger
    let sheet2 = workbook.add_worksheet();
    sheet2
        .set_name("Allotment Ledger")
        .map_err(|e| e.to_string())?;
    let headers2 = [
        "Allotment / Sanction ID",
        "Allotment Type",
        "Agency Name",
        "Head of Account",
        "FY",
        "Allotment Date",
        "Memo / GO No",
        "Allotted (₹)",
        "Withdrawal (₹)",
        "Net Allotted (₹)",
        "Billed (₹)",
        "Remaining Balance (₹)",
        "Remarks",
    ];
    let mut widths2 = vec![
        26.0, 14.0, 26.0, 31.0, 12.0, 13.0, 20.0, 17.0, 16.0, 17.0, 17.0, 18.0, 30.0,
    ];
    let agencies2: Vec<&str> = allotments.iter().map(|a| a.agency_name.as_str()).collect();
    let remarks2: Vec<&str> = allotments.iter().map(|a| a.remarks.as_str()).collect();
    let memos2: Vec<&str> = allotments.iter().map(|a| a.memo_no.as_str()).collect();
    widths2[2] = adjust_col_width_from_values(widths2[2], headers2[2], "left", &agencies2, 20.0, 38.0);
    widths2[6] = adjust_col_width_from_values(widths2[6], headers2[6], "left", &memos2, 16.0, 32.0);
    widths2[12] = adjust_col_width_from_values(widths2[12], headers2[12], "left", &remarks2, 22.0, 42.0);

    let hr2 = write_banner_and_headers(
        sheet2,
        &format_heading(office_name, &format!("ALLOTMENT-WISE BALANCE LEDGER ({})", financial_year)),
        &format!(
            "Financial Year: {} | Allotments: {} | Generated: {}",
            financial_year,
            allotments.len(),
            generated
        ),
        &headers2,
        &widths2,
        &styles,
    )?;

    let mut r2 = hr2 + 1;
    for (i, a) in allotments.iter().enumerate() {
        let odd = i % 2 == 1;
        sheet2
            .write_string_with_format(r2, 0, &a.wbifms_allotment_id, styles.text_left(odd))
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 1, &a.allotment_type, styles.text_center(odd))
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 2, &a.agency_name, styles.text_left(odd))
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 3, &a.hoa_accounting, styles.text_left(odd))
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 4, &a.financial_year, styles.text_center(odd))
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 5, &a.allotment_date, styles.text_center(odd))
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 6, &a.memo_no, styles.text_left(odd))
            .map_err(|e| e.to_string())?;
        sheet2
            .write_number_with_format(r2, 7, a.allotted_amount, styles.num_inr(odd))
            .map_err(|e| e.to_string())?;
        sheet2
            .write_number_with_format(r2, 8, a.withdrawal, styles.num_inr(odd))
            .map_err(|e| e.to_string())?;
        sheet2
            .write_number_with_format(r2, 9, a.net_allotted, styles.num_inr(odd))
            .map_err(|e| e.to_string())?;
        sheet2
            .write_number_with_format(r2, 10, a.total_billed, styles.num_inr(odd))
            .map_err(|e| e.to_string())?;
        sheet2
            .write_number_with_format(r2, 11, a.remaining_balance, styles.num_inr(odd))
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 12, &a.remarks, styles.text_left(odd))
            .map_err(|e| e.to_string())?;
        set_auto_row_height(
            sheet2,
            r2,
            &[
                (&a.wbifms_allotment_id, widths2[0]),
                (&a.agency_name, widths2[2]),
                (&a.hoa_accounting, widths2[3]),
                (&a.memo_no, widths2[6]),
                (&a.remarks, widths2[12]),
            ],
            19.0,
            13.0,
            7.0,
        )?;
        r2 += 1;
    }

    if !allotments.is_empty() {
        write_total_row_blanks(sheet2, r2, headers2.len(), &styles)?;
        sheet2
            .write_string_with_format(r2, 6, "GRAND TOTAL", &styles.total_right)
            .map_err(|e| e.to_string())?;
        for (col, letter) in [(7u16, "H"), (8, "I"), (9, "J"), (10, "K"), (11, "L")] {
            let formula = format!("=SUM({}5:{}{})", letter, letter, r2);
            sheet2
                .write_formula_with_format(r2, col, Formula::new(formula), &styles.total_inr)
                .map_err(|e| e.to_string())?;
        }
    }

    finalize_report_sheet(
        sheet2,
        office_name,
        hr2,
        allotments.len() as u32,
        headers2.len(),
        widths2.iter().sum(),
        true,
    )?;

    workbook
        .save_to_buffer()
        .map_err(|e| format!("Failed generating Excel workbook: {}", e))
}

pub fn export_emd_beneficiaries_bytes(
    office_name: &str,
    financial_year: &str,
    rows: &[EmdBeneficiaryReportRow],
) -> Result<Vec<u8>, String> {
    let mut workbook = Workbook::new();
    let styles = ExcelReportStyles::new();

    let sheet = workbook.add_worksheet();
    sheet
        .set_name("EMD Beneficiaries")
        .map_err(|e| e.to_string())?;

    let headers = [
        "Sl.",
        "Bill No",
        "Bill Date",
        "Sanction No",
        "Sanction Date",
        "Head of Account",
        "Agency / Beneficiary Name",
        "GRN Number",
        "Challan No",
        "Challan Date",
        "Amount (₹)",
        "FY",
    ];
    let mut widths = vec![6.0, 16.0, 12.0, 13.0, 12.0, 31.0, 30.0, 22.0, 16.0, 12.0, 17.0, 12.0];
    let names: Vec<&str> = rows.iter().map(|r| r.beneficiary_name.as_str()).collect();
    let grns: Vec<&str> = rows.iter().map(|r| r.grn_number.as_str()).collect();
    widths[6] = adjust_col_width_from_values(widths[6], headers[6], "left", &names, 22.0, 42.0);
    widths[7] = adjust_col_width_from_values(widths[7], headers[7], "left", &grns, 20.0, 30.0);

    let hr = write_banner_and_headers(
        sheet,
        &format_heading(office_name, "RELEASED EMD BENEFICIARIES REPORT"),
        &format!(
            "Financial Year: {} | Records: {} | Generated: {}",
            financial_year,
            rows.len(),
            chrono::Local::now().format("%d/%m/%Y %I:%M %p")
        ),
        &headers,
        &widths,
        &styles,
    )?;

    let mut r = hr + 1;
    for (i, item) in rows.iter().enumerate() {
        let odd = i % 2 == 1;
        sheet.write_number_with_format(r, 0, (i + 1) as f64, styles.num_int(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 1, &item.bill_no, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 2, &item.bill_date, styles.text_center(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 3, &item.sanction_order_no, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 4, &item.sanction_date, styles.text_center(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 5, &item.hoa_accounting, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 6, &item.beneficiary_name, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 7, &item.grn_number, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 8, &item.challan_no, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 9, &item.challan_date, styles.text_center(odd)).map_err(|e| e.to_string())?;
        sheet.write_number_with_format(r, 10, item.amount, styles.num_inr(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 11, &item.financial_year, styles.text_center(odd)).map_err(|e| e.to_string())?;
        set_auto_row_height(
            sheet,
            r,
            &[
                (&item.bill_no, widths[1]),
                (&item.hoa_accounting, widths[5]),
                (&item.beneficiary_name, widths[6]),
                (&item.grn_number, widths[7]),
                (&item.challan_no, widths[8]),
            ],
            19.0,
            13.0,
            7.0,
        )?;
        r += 1;
    }

    if !rows.is_empty() {
        write_total_row_blanks(sheet, r, headers.len(), &styles)?;
        sheet.write_string_with_format(r, 9, "TOTAL", &styles.total_right).map_err(|e| e.to_string())?;
        sheet
            .write_formula_with_format(r, 10, Formula::new(format!("=SUM(K5:K{})", r)), &styles.total_inr)
            .map_err(|e| e.to_string())?;
    }

    finalize_report_sheet(
        sheet,
        office_name,
        hr,
        rows.len() as u32,
        headers.len(),
        widths.iter().sum(),
        true,
    )?;

    workbook
        .save_to_buffer()
        .map_err(|e| format!("Failed generating EMD report workbook: {}", e))
}

pub fn export_pba_beneficiaries_bytes(
    office_name: &str,
    financial_year: &str,
    rows: &[PbaBeneficiaryReportRow],
) -> Result<Vec<u8>, String> {
    let mut workbook = Workbook::new();
    let styles = ExcelReportStyles::new();

    let sheet = workbook.add_worksheet();
    sheet
        .set_name("PBA Beneficiaries")
        .map_err(|e| e.to_string())?;

    let headers = [
        "Sl.",
        "Bill No",
        "Bill Date",
        "Sanction No",
        "Sanction Date",
        "Head of Account",
        "PBA Beneficiary Details",
        "Amount (₹)",
        "Purpose",
        "FY",
    ];
    let mut widths = vec![6.0, 18.0, 12.0, 13.0, 12.0, 31.0, 44.0, 17.0, 26.0, 12.0];
    let names: Vec<&str> = rows.iter().map(|r| r.beneficiary_name.as_str()).collect();
    let purposes: Vec<&str> = rows.iter().map(|r| r.purpose_text.as_str()).collect();
    widths[6] = adjust_col_width_from_values(widths[6], headers[6], "left", &names, 32.0, 48.0);
    widths[8] = adjust_col_width_from_values(widths[8], headers[8], "left", &purposes, 20.0, 38.0);

    let hr = write_banner_and_headers(
        sheet,
        &format_heading(office_name, "PBA BENEFICIARIES REPORT"),
        &format!(
            "Financial Year: {} | Records: {} | Generated: {}",
            financial_year,
            rows.len(),
            chrono::Local::now().format("%d/%m/%Y %I:%M %p")
        ),
        &headers,
        &widths,
        &styles,
    )?;

    let mut r = hr + 1;
    for (i, item) in rows.iter().enumerate() {
        let odd = i % 2 == 1;
        sheet.write_number_with_format(r, 0, (i + 1) as f64, styles.num_int(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 1, &item.bill_no, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 2, &item.bill_date, styles.text_center(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 3, &item.sanction_order_no, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 4, &item.sanction_date, styles.text_center(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 5, &item.hoa_accounting, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 6, &item.beneficiary_name, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_number_with_format(r, 7, item.amount, styles.num_inr(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 8, &item.purpose_text, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 9, &item.financial_year, styles.text_center(odd)).map_err(|e| e.to_string())?;
        set_auto_row_height(
            sheet,
            r,
            &[
                (&item.bill_no, widths[1]),
                (&item.hoa_accounting, widths[5]),
                (&item.beneficiary_name, widths[6]),
                (&item.purpose_text, widths[8]),
            ],
            19.0,
            13.0,
            7.0,
        )?;
        r += 1;
    }

    if !rows.is_empty() {
        write_total_row_blanks(sheet, r, headers.len(), &styles)?;
        sheet.write_string_with_format(r, 6, "TOTAL", &styles.total_right).map_err(|e| e.to_string())?;
        sheet
            .write_formula_with_format(r, 7, Formula::new(format!("=SUM(H5:H{})", r)), &styles.total_inr)
            .map_err(|e| e.to_string())?;
    }

    finalize_report_sheet(
        sheet,
        office_name,
        hr,
        rows.len() as u32,
        headers.len(),
        widths.iter().sum(),
        true,
    )?;

    workbook
        .save_to_buffer()
        .map_err(|e| format!("Failed generating PBA report workbook: {}", e))
}

pub fn export_bill_deductions_bytes(
    office_name: &str,
    financial_year: &str,
    rows: &[BillDeductionsReportRow],
) -> Result<Vec<u8>, String> {
    let mut workbook = Workbook::new();
    let styles = ExcelReportStyles::new();
    let sheet = workbook.add_worksheet();
    sheet
        .set_name("Bill Deductions")
        .map_err(|e| e.to_string())?;

    let headers = [
        "Sl.",
        "Bill No",
        "Bill Date",
        "Bill Type",
        "Sanction No",
        "Sanction Date",
        "Head of Account",
        "FY",
        "Gross Amount (₹)",
        "IT (₹)",
        "CESS (₹)",
        "CGST (₹)",
        "SGST (₹)",
        "SD (₹)",
        "Net Amount (₹)",
        "Purpose",
    ];
    let mut widths = vec![
        6.0, 16.0, 12.0, 16.0, 15.0, 12.0, 31.0, 12.0, 17.0, 14.0, 14.0, 14.0, 14.0, 14.0,
        17.0, 34.0,
    ];
    let purposes: Vec<&str> = rows.iter().map(|r| r.purpose_text.as_str()).collect();
    widths[15] = adjust_col_width_from_values(widths[15], headers[15], "left", &purposes, 24.0, 44.0);

    let hr = write_banner_and_headers(
        sheet,
        &format_heading(office_name, "BILL-WISE DEDUCTIONS REPORT"),
        &format!(
            "Financial Year: {} | Bills: {} | Generated: {}",
            financial_year,
            rows.len(),
            chrono::Local::now().format("%d/%m/%Y %I:%M %p")
        ),
        &headers,
        &widths,
        &styles,
    )?;

    let mut row = hr + 1;
    for (index, item) in rows.iter().enumerate() {
        let odd = index % 2 == 1;
        sheet
            .write_number_with_format(row, 0, (index + 1) as f64, styles.num_int(odd))
            .map_err(|e| e.to_string())?;
        sheet.write_string_with_format(row, 1, &item.bill_no, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(row, 2, &item.bill_date, styles.text_center(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(row, 3, &item.bill_type, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(row, 4, &item.sanction_order_no, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(row, 5, &item.sanction_date, styles.text_center(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(row, 6, &item.hoa_accounting, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(row, 7, &item.financial_year, styles.text_center(odd)).map_err(|e| e.to_string())?;

        let amounts = [
            item.gross_amount,
            item.it_deduction,
            item.cess_deduction,
            item.cgst_deduction,
            item.sgst_deduction,
            item.sd_deduction,
            item.net_amount,
        ];
        for (offset, amount) in amounts.iter().enumerate() {
            sheet
                .write_number_with_format(row, (offset + 8) as u16, *amount, styles.num_inr(odd))
                .map_err(|e| e.to_string())?;
        }
        sheet
            .write_string_with_format(row, 15, &item.purpose_text, styles.text_left(odd))
            .map_err(|e| e.to_string())?;
        set_auto_row_height(
            sheet,
            row,
            &[
                (&item.bill_no, widths[1]),
                (&item.bill_type, widths[3]),
                (&item.sanction_order_no, widths[4]),
                (&item.hoa_accounting, widths[6]),
                (&item.purpose_text, widths[15]),
            ],
            19.0,
            13.0,
            7.0,
        )?;
        row += 1;
    }

    if !rows.is_empty() {
        write_total_row_blanks(sheet, row, headers.len(), &styles)?;
        sheet
            .write_string_with_format(row, 7, "TOTAL", &styles.total_right)
            .map_err(|e| e.to_string())?;
        for col in 8..=14 {
            let excel_col = (b'A' + col as u8) as char;
            sheet
                .write_formula_with_format(
                    row,
                    col,
                    Formula::new(format!("=SUM({}5:{}{})", excel_col, excel_col, row)),
                    &styles.total_inr,
                )
                .map_err(|e| e.to_string())?;
        }
    }

    finalize_report_sheet(
        sheet,
        office_name,
        hr,
        rows.len() as u32,
        headers.len(),
        widths.iter().sum(),
        true,
    )?;

    workbook
        .save_to_buffer()
        .map_err(|e| format!("Failed generating bill deductions workbook: {}", e))
}

pub fn export_wbjit_mgnrega_bytes(
    office_name: &str,
    report: &WbjitMgnregaReport,
) -> Result<Vec<u8>, String> {
    let mut workbook = Workbook::new();
    let styles = ExcelReportStyles::new();
    let generated = chrono::Local::now().format("%d/%m/%Y %I:%M %p");

    // Sheet 1: GP & Head Wise Balance
    let sheet1 = workbook.add_worksheet();
    sheet1.set_name("GP & Head Balance").map_err(|e| e.to_string())?;
    let h1 = [
        "Sl.",
        "Head of Account",
        "GP Name",
        "Agency Name",
        "Allotments",
        "Net Allotted (₹)",
        "Bills",
        "Total Billed (₹)",
        "Available Balance (₹)",
    ];
    let mut w1 = vec![6.0, 31.0, 22.0, 34.0, 11.0, 18.0, 9.0, 18.0, 20.0];
    let agencies: Vec<&str> = report.gp_rows.iter().map(|r| r.agency_name.as_str()).collect();
    w1[3] = adjust_col_width_from_values(w1[3], h1[3], "left", &agencies, 24.0, 42.0);
    let hr1 = write_banner_and_headers(
        sheet1,
        &format_heading(office_name, "WBJIT MGNREGS / MGNREGA (HEAD & GP WISE REPORT)"),
        &format!(
            "Financial Year: {} | Rows: {} | Generated: {}",
            report.financial_year,
            report.gp_rows.len(),
            generated
        ),
        &h1,
        &w1,
        &styles,
    )?;

    let mut r = hr1 + 1;
    for (i, row) in report.gp_rows.iter().enumerate() {
        let odd = i % 2 == 1;
        sheet1.write_number_with_format(r, 0, (i + 1) as f64, styles.num_int(odd)).map_err(|e| e.to_string())?;
        sheet1.write_string_with_format(r, 1, &row.hoa_accounting, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet1.write_string_with_format(r, 2, &row.gp_name, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet1.write_string_with_format(r, 3, &row.agency_name, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet1.write_number_with_format(r, 4, row.allotment_count as f64, styles.num_int_center(odd)).map_err(|e| e.to_string())?;
        sheet1.write_number_with_format(r, 5, row.net_allotted, styles.num_inr(odd)).map_err(|e| e.to_string())?;
        sheet1.write_number_with_format(r, 6, row.bill_count as f64, styles.num_int_center(odd)).map_err(|e| e.to_string())?;
        sheet1.write_number_with_format(r, 7, row.total_billed, styles.num_inr(odd)).map_err(|e| e.to_string())?;
        sheet1.write_number_with_format(r, 8, row.available_balance, styles.num_inr(odd)).map_err(|e| e.to_string())?;
        set_auto_row_height(
            sheet1,
            r,
            &[
                (&row.hoa_accounting, w1[1]),
                (&row.gp_name, w1[2]),
                (&row.agency_name, w1[3]),
            ],
            19.0,
            13.0,
            7.0,
        )?;
        r += 1;
    }

    if !report.gp_rows.is_empty() {
        write_total_row_blanks(sheet1, r, h1.len(), &styles)?;
        sheet1.write_string_with_format(r, 4, "GRAND TOTAL", &styles.total_right).map_err(|e| e.to_string())?;
        sheet1.write_formula_with_format(r, 5, Formula::new(format!("=SUM(F5:F{})", r)), &styles.total_inr).map_err(|e| e.to_string())?;
        sheet1.write_formula_with_format(r, 6, Formula::new(format!("=SUM(G5:G{})", r)), &styles.total_int).map_err(|e| e.to_string())?;
        sheet1.write_formula_with_format(r, 7, Formula::new(format!("=SUM(H5:H{})", r)), &styles.total_inr).map_err(|e| e.to_string())?;
        sheet1.write_formula_with_format(r, 8, Formula::new(format!("=SUM(I5:I{})", r)), &styles.total_inr).map_err(|e| e.to_string())?;
    }
    finalize_report_sheet(
        sheet1,
        office_name,
        hr1,
        report.gp_rows.len() as u32,
        h1.len(),
        w1.iter().sum(),
        true,
    )?;

    // Sheet 2: Head-Wise Summary
    let sheet2 = workbook.add_worksheet();
    sheet2.set_name("Head-Wise Summary").map_err(|e| e.to_string())?;
    let h2 = [
        "Head of Account",
        "GPs",
        "Allotments",
        "Net Allotted (₹)",
        "Bills",
        "Total Billed (₹)",
        "Available Balance (₹)",
    ];
    let w2 = [31.0, 9.0, 12.0, 18.0, 9.0, 18.0, 20.0];
    let hr2 = write_banner_and_headers(
        sheet2,
        &format_heading(office_name, &format!("WBJIT MGNREGS / MGNREGA — HEAD-WISE SUMMARY ({})", report.financial_year)),
        &format!(
            "Financial Year: {} | Heads: {} | Generated: {}",
            report.financial_year,
            report.head_rows.len(),
            generated
        ),
        &h2,
        &w2,
        &styles,
    )?;

    let mut r2 = hr2 + 1;
    for (i, row) in report.head_rows.iter().enumerate() {
        let odd = i % 2 == 1;
        sheet2.write_string_with_format(r2, 0, &row.hoa_accounting, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet2.write_number_with_format(r2, 1, row.gp_count as f64, styles.num_int_center(odd)).map_err(|e| e.to_string())?;
        sheet2.write_number_with_format(r2, 2, row.allotment_count as f64, styles.num_int_center(odd)).map_err(|e| e.to_string())?;
        sheet2.write_number_with_format(r2, 3, row.net_allotted, styles.num_inr(odd)).map_err(|e| e.to_string())?;
        sheet2.write_number_with_format(r2, 4, row.bill_count as f64, styles.num_int_center(odd)).map_err(|e| e.to_string())?;
        sheet2.write_number_with_format(r2, 5, row.total_billed, styles.num_inr(odd)).map_err(|e| e.to_string())?;
        sheet2.write_number_with_format(r2, 6, row.available_balance, styles.num_inr(odd)).map_err(|e| e.to_string())?;
        set_auto_row_height(sheet2, r2, &[(&row.hoa_accounting, w2[0])], 19.0, 13.0, 7.0)?;
        r2 += 1;
    }
    if !report.head_rows.is_empty() {
        write_total_row_blanks(sheet2, r2, h2.len(), &styles)?;
        sheet2.write_string_with_format(r2, 0, "TOTAL", &styles.total_left).map_err(|e| e.to_string())?;
        sheet2.write_formula_with_format(r2, 2, Formula::new(format!("=SUM(C5:C{})", r2)), &styles.total_int).map_err(|e| e.to_string())?;
        sheet2.write_formula_with_format(r2, 3, Formula::new(format!("=SUM(D5:D{})", r2)), &styles.total_inr).map_err(|e| e.to_string())?;
        sheet2.write_formula_with_format(r2, 4, Formula::new(format!("=SUM(E5:E{})", r2)), &styles.total_int).map_err(|e| e.to_string())?;
        sheet2.write_formula_with_format(r2, 5, Formula::new(format!("=SUM(F5:F{})", r2)), &styles.total_inr).map_err(|e| e.to_string())?;
        sheet2.write_formula_with_format(r2, 6, Formula::new(format!("=SUM(G5:G{})", r2)), &styles.total_inr).map_err(|e| e.to_string())?;
    }
    finalize_report_sheet(
        sheet2,
        office_name,
        hr2,
        report.head_rows.len() as u32,
        h2.len(),
        w2.iter().sum(),
        true,
    )?;

    // Sheet 3: Matched Bill Ledger
    let sheet3 = workbook.add_worksheet();
    sheet3.set_name("Bill Details").map_err(|e| e.to_string())?;
    let h3 = [
        "Bill No",
        "Bill Date",
        "Sanction No",
        "Head of Account",
        "GP Name",
        "Description",
        "Amount (₹)",
        "Match Method",
    ];
    let mut w3 = vec![16.0, 12.0, 13.0, 31.0, 22.0, 42.0, 17.0, 16.0];
    let descs3: Vec<&str> = report.bill_rows.iter().map(|b| b.description.as_str()).collect();
    w3[5] = adjust_col_width_from_values(w3[5], h3[5], "left", &descs3, 28.0, 48.0);
    let hr3 = write_banner_and_headers(
        sheet3,
        &format_heading(office_name, &format!("WBJIT MGNREGS / MGNREGA — MATCHED BILL DETAILS ({})", report.financial_year)),
        &format!(
            "Financial Year: {} | Bills: {} | Generated: {}",
            report.financial_year,
            report.bill_rows.len(),
            generated
        ),
        &h3,
        &w3,
        &styles,
    )?;

    let mut r3 = hr3 + 1;
    for (i, b) in report.bill_rows.iter().enumerate() {
        let odd = i % 2 == 1;
        sheet3.write_string_with_format(r3, 0, &b.bill_no, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet3.write_string_with_format(r3, 1, &b.bill_date, styles.text_center(odd)).map_err(|e| e.to_string())?;
        sheet3.write_string_with_format(r3, 2, &b.sanction_order_no, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet3.write_string_with_format(r3, 3, &b.hoa_accounting, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet3.write_string_with_format(r3, 4, &b.gp_name, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet3.write_string_with_format(r3, 5, &b.description, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet3.write_number_with_format(r3, 6, b.amount, styles.num_inr(odd)).map_err(|e| e.to_string())?;
        sheet3.write_string_with_format(r3, 7, &b.match_source, styles.text_center(odd)).map_err(|e| e.to_string())?;
        set_auto_row_height(
            sheet3,
            r3,
            &[
                (&b.hoa_accounting, w3[3]),
                (&b.gp_name, w3[4]),
                (&b.description, w3[5]),
            ],
            19.0,
            13.0,
            7.0,
        )?;
        r3 += 1;
    }
    if !report.bill_rows.is_empty() {
        write_total_row_blanks(sheet3, r3, h3.len(), &styles)?;
        sheet3.write_string_with_format(r3, 5, "TOTAL", &styles.total_right).map_err(|e| e.to_string())?;
        sheet3.write_formula_with_format(r3, 6, Formula::new(format!("=SUM(G5:G{})", r3)), &styles.total_inr).map_err(|e| e.to_string())?;
    }
    finalize_report_sheet(
        sheet3,
        office_name,
        hr3,
        report.bill_rows.len() as u32,
        h3.len(),
        w3.iter().sum(),
        true,
    )?;

    workbook
        .save_to_buffer()
        .map_err(|e| format!("Failed generating WBJIT MGNREGA workbook: {}", e))
}

pub fn export_bill_register_bytes(
    office_name: &str,
    financial_year: &str,
    bills: &[BillSummary],
) -> Result<Vec<u8>, String> {
    let mut workbook = Workbook::new();
    let styles = ExcelReportStyles::new();

    let sheet = workbook.add_worksheet();
    sheet
        .set_name("Bill Register")
        .map_err(|e| e.to_string())?;

    let headers = [
        "Sl.",
        "Bill No",
        "Bill Date",
        "Type",
        "Sanction Order No",
        "Sanction Date",
        "Head of Account",
        "Allotment ID(s)",
        "Beneficiaries",
        "Gross Amount (₹)",
        "IT (₹)",
        "CESS (₹)",
        "CGST (₹)",
        "SGST (₹)",
        "SD (₹)",
        "By Transfer (₹)",
        "By Transfer Details",
        "Net Payable (₹)",
        "Reference No",
        "TR Form",
        "Module",
        "Token No",
        "Token Date",
        "TV No",
        "TV Date",
        "Cheque No",
        "Treasury Passed Date",
    ];
    let mut widths = vec![
        6.0, 16.0, 12.0, 16.0, 18.0, 12.0, 31.0, 26.0, 12.0, 17.0, 13.0, 13.0, 13.0, 13.0,
        13.0, 15.0, 28.0, 17.0, 18.0, 10.0, 12.0, 12.0, 12.0, 14.0, 12.0, 14.0, 14.0,
    ];
    let allot_ids: Vec<&str> = bills.iter().map(|b| b.allotment_keys_csv.as_str()).collect();
    let bt_details: Vec<&str> = bills.iter().map(|b| b.by_transfer_details.as_str()).collect();
    widths[7] = adjust_col_width_from_values(widths[7], headers[7], "left", &allot_ids, 20.0, 42.0);
    widths[16] = adjust_col_width_from_values(widths[16], headers[16], "left", &bt_details, 20.0, 40.0);

    let hr = write_banner_and_headers(
        sheet,
        &format_heading(office_name, "BILL REGISTER"),
        &format!(
            "Financial Year: {} | Bills: {} | Generated: {}",
            financial_year,
            bills.len(),
            chrono::Local::now().format("%d/%m/%Y %I:%M %p")
        ),
        &headers,
        &widths,
        &styles,
    )?;

    let mut r = hr + 1;
    for (i, b) in bills.iter().enumerate() {
        let odd = i % 2 == 1;
        sheet
            .write_number_with_format(r, 0, (i + 1) as f64, styles.num_int(odd))
            .map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 1, &b.bill_no, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 2, &b.bill_date, styles.text_center(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 3, &b.bill_type, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 4, &b.sanction_order_no, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 5, &b.sanction_date, styles.text_center(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 6, &b.hoa_accounting, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 7, &b.allotment_keys_csv, styles.text_left(odd)).map_err(|e| e.to_string())?;
        sheet
            .write_number_with_format(r, 8, b.beneficiary_count as f64, styles.num_int_center(odd))
            .map_err(|e| e.to_string())?;
        sheet
            .write_number_with_format(r, 9, b.total_amount, styles.num_inr(odd))
            .map_err(|e| e.to_string())?;
        for (col, value) in [
            (10, b.it_deduction),
            (11, b.cess_deduction),
            (12, b.cgst_deduction),
            (13, b.sgst_deduction),
            (14, b.sd_deduction),
            (15, b.by_transfer),
        ] {
            sheet
                .write_number_with_format(r, col, value, styles.num_inr(odd))
                .map_err(|e| e.to_string())?;
        }
        sheet
            .write_string_with_format(r, 16, &b.by_transfer_details, styles.text_left(odd))
            .map_err(|e| e.to_string())?;
        sheet
            .write_number_with_format(r, 17, b.net_amount, styles.num_inr(odd))
            .map_err(|e| e.to_string())?;
        for (col, txt, centered) in [
            (18, &b.reference_no, false),
            (19, &b.tr_form_no, true),
            (20, &b.treasury_module, true),
            (21, &b.token_no, false),
            (22, &b.token_date, true),
            (23, &b.tv_no, false),
            (24, &b.tv_date, true),
            (25, &b.cheque_no, false),
            (26, &b.treasury_passed_date, true),
        ] {
            let fmt = if centered {
                styles.text_center(odd)
            } else {
                styles.text_left(odd)
            };
            sheet
                .write_string_with_format(r, col, txt, fmt)
                .map_err(|e| e.to_string())?;
        }
        set_auto_row_height(
            sheet,
            r,
            &[
                (&b.bill_no, widths[1]),
                (&b.sanction_order_no, widths[4]),
                (&b.hoa_accounting, widths[6]),
                (&b.allotment_keys_csv, widths[7]),
                (&b.by_transfer_details, widths[16]),
                (&b.reference_no, widths[18]),
            ],
            19.0,
            13.0,
            7.0,
        )?;
        r += 1;
    }

    if !bills.is_empty() {
        write_total_row_blanks(sheet, r, headers.len(), &styles)?;
        sheet
            .write_string_with_format(r, 8, "TOTAL", &styles.total_right)
            .map_err(|e| e.to_string())?;
        for col in 9_u16..16 {
            let column_letter = char::from(b'A' + col as u8);
            let formula = format!("=SUM({}5:{}{})", column_letter, column_letter, r);
            sheet
                .write_formula_with_format(r, col, Formula::new(formula), &styles.total_inr)
                .map_err(|e| e.to_string())?;
        }
        let net_formula = format!("=SUM(R5:R{})", r);
        sheet
            .write_formula_with_format(r, 17, Formula::new(net_formula), &styles.total_inr)
            .map_err(|e| e.to_string())?;
    }

    finalize_report_sheet(
        sheet,
        office_name,
        hr,
        bills.len() as u32,
        headers.len(),
        widths.iter().sum(),
        true,
    )?;

    workbook
        .save_to_buffer()
        .map_err(|e| format!("Failed generating Bill Register Excel: {}", e))
}

fn parse_naive_date_flex(raw: &str) -> Option<chrono::NaiveDate> {
    let trimmed = raw.trim();
    for fmt in ["%d/%m/%Y", "%d-%m-%Y", "%Y-%m-%d", "%d.%m.%Y", "%Y/%m/%d"] {
        if let Ok(d) = chrono::NaiveDate::parse_from_str(trimmed, fmt) {
            return Some(d);
        }
    }
    None
}

/// Exports selected bills in the exact VB-G RAM-G `BILL DATA` Excel format:
/// - Row 0 header kept intact so `sync_vbgramg_fto_excel` roundtrips seamlessly
/// - Date columns (`BILL DATE`, `SANCTION DATE`) stored as Excel dates formatted `dd"-"mm"-"yyyy`
/// - Amount columns (`FTO AMOUNT`, `BILL AMOUNT`) stored as plain numeric `0.00` (no commas or `₹`)
/// - All other fields stored in text mode (`@`), with clean navy styling, zebra striping, wrap text,
///   dynamic row heights, AutoFilter, and A4 1-page-wide print setup.
pub fn export_vbgramg_bills_excel_bytes(bills: &[BillDetail]) -> Result<Vec<u8>, String> {
    use chrono::Datelike;

    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("BILL DATA").map_err(|e| e.to_string())?;
    sheet.set_freeze_panes(1, 0).map_err(|e| e.to_string())?;

    let header_fmt = Format::new()
        .set_bold()
        .set_font_name("Calibri")
        .set_font_size(9.5)
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(NAVY_HEX))
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(HEADER_BORDER_HEX))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_text_wrap()
        .set_num_format("@");

    let text_fmt_even = Format::new()
        .set_font_name("Calibri")
        .set_font_size(9.5)
        .set_font_color(Color::RGB(TEXT_HEX))
        .set_background_color(Color::White)
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(CELL_BORDER_HEX))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_text_wrap()
        .set_num_format("@");

    let text_fmt_odd = Format::new()
        .set_font_name("Calibri")
        .set_font_size(9.5)
        .set_font_color(Color::RGB(TEXT_HEX))
        .set_background_color(Color::RGB(ZEBRA_HEX))
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(CELL_BORDER_HEX))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_text_wrap()
        .set_num_format("@");

    let date_fmt_even = Format::new()
        .set_font_name("Calibri")
        .set_font_size(9.5)
        .set_font_color(Color::RGB(TEXT_HEX))
        .set_background_color(Color::White)
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(CELL_BORDER_HEX))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_num_format(r#"dd"-"mm"-"yyyy"#);

    let date_fmt_odd = Format::new()
        .set_font_name("Calibri")
        .set_font_size(9.5)
        .set_font_color(Color::RGB(TEXT_HEX))
        .set_background_color(Color::RGB(ZEBRA_HEX))
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(CELL_BORDER_HEX))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_num_format(r#"dd"-"mm"-"yyyy"#);

    let curr_fmt_even = Format::new()
        .set_font_name("Calibri")
        .set_font_size(9.5)
        .set_font_color(Color::RGB(TEXT_HEX))
        .set_background_color(Color::White)
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(CELL_BORDER_HEX))
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
        .set_num_format("0.00");

    let curr_fmt_odd = Format::new()
        .set_font_name("Calibri")
        .set_font_size(9.5)
        .set_font_color(Color::RGB(TEXT_HEX))
        .set_background_color(Color::RGB(ZEBRA_HEX))
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(CELL_BORDER_HEX))
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
        .set_num_format("0.00");

    let headers = [
        ("SL NO", 8.0),
        ("BILL NUMBER", 16.0),
        ("BILL DATE", 13.0),
        ("SANCTION NUMBER", 16.0),
        ("SANCTION DATE", 13.0),
        ("GP NAME", 18.0),
        ("HOA", 31.0),
        ("FTO NUMBER", 26.0),
        ("FTO AMOUNT", 16.0),
        ("STATUS", 14.0),
        ("BILL AMOUNT", 16.0),
        ("FILE PREPARATION STATUS", 22.0),
    ];
    let widths: Vec<f64> = headers.iter().map(|(_, w)| *w).collect();
    for (col, (title, width)) in headers.iter().enumerate() {
        sheet
            .write_string_with_format(0, col as u16, *title, &header_fmt)
            .map_err(|e| e.to_string())?;
        sheet
            .set_column_width(col as u16, *width)
            .map_err(|e| e.to_string())?;
    }
    sheet.set_row_height(0, 28.0).map_err(|e| e.to_string())?;

    let mut ordered: Vec<&BillDetail> = bills.iter().collect();
    ordered.sort_by(|a, b| {
        let da = parse_naive_date_flex(&a.bill_date);
        let db = parse_naive_date_flex(&b.bill_date);
        da.cmp(&db)
            .then_with(|| a.sanction_order_no.cmp(&b.sanction_order_no))
            .then_with(|| a.bill_no.cmp(&b.bill_no))
    });

    let write_date_cell = |sheet: &mut Worksheet,
                           r: u32,
                           c: u16,
                           raw: &str,
                           dfmt: &Format,
                           tfmt: &Format|
     -> Result<(), String> {
        if let Some(d) = parse_naive_date_flex(raw) {
            if let Ok(dt) = ExcelDateTime::from_ymd(d.year() as u16, d.month() as u8, d.day() as u8)
            {
                sheet
                    .write_datetime_with_format(r, c, &dt, dfmt)
                    .map_err(|e| e.to_string())?;
                return Ok(());
            }
        }
        sheet
            .write_string_with_format(r, c, raw, tfmt)
            .map(|_| ())
            .map_err(|e| e.to_string())
    };

    let mut r: u32 = 1;
    let mut sl_no: usize = 1;
    for b in ordered {
        let gp_display = b.gp_name.trim().to_ascii_uppercase();
        let status_display = if b.bill_status.trim().is_empty() {
            "PREPARED".to_string()
        } else {
            b.bill_status.trim().to_ascii_uppercase()
        };
        let file_status_display = if b.file_prep_status.trim().is_empty() {
            "PENDING".to_string()
        } else {
            b.file_prep_status.trim().to_ascii_uppercase()
        };

        if b.ftos.is_empty() {
            let odd = (sl_no - 1) % 2 == 1;
            let tfmt = if odd { &text_fmt_odd } else { &text_fmt_even };
            let dfmt = if odd { &date_fmt_odd } else { &date_fmt_even };
            let cfmt = if odd { &curr_fmt_odd } else { &curr_fmt_even };
            sheet.write_string_with_format(r, 0, sl_no.to_string(), tfmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(r, 1, &b.bill_no, tfmt).map_err(|e| e.to_string())?;
            write_date_cell(sheet, r, 2, &b.bill_date, dfmt, tfmt)?;
            sheet.write_string_with_format(r, 3, &b.sanction_order_no, tfmt).map_err(|e| e.to_string())?;
            write_date_cell(sheet, r, 4, &b.sanction_date, dfmt, tfmt)?;
            sheet.write_string_with_format(r, 5, &gp_display, tfmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(r, 6, &b.hoa_accounting, tfmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(r, 7, "", tfmt).map_err(|e| e.to_string())?;
            sheet.write_blank(r, 8, cfmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(r, 9, &status_display, tfmt).map_err(|e| e.to_string())?;
            sheet.write_number_with_format(r, 10, b.total_amount, cfmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(r, 11, &file_status_display, tfmt).map_err(|e| e.to_string())?;
            set_auto_row_height(
                sheet,
                r,
                &[(&gp_display, widths[5]), (&b.hoa_accounting, widths[6])],
                19.0,
                13.0,
                7.0,
            )?;
            r += 1;
            sl_no += 1;
        } else {
            for (fto_idx, fto) in b.ftos.iter().enumerate() {
                let odd = (sl_no - 1) % 2 == 1;
                let tfmt = if odd { &text_fmt_odd } else { &text_fmt_even };
                let dfmt = if odd { &date_fmt_odd } else { &date_fmt_even };
                let cfmt = if odd { &curr_fmt_odd } else { &curr_fmt_even };
                sheet.write_string_with_format(r, 0, sl_no.to_string(), tfmt).map_err(|e| e.to_string())?;
                sheet.write_string_with_format(r, 1, &b.bill_no, tfmt).map_err(|e| e.to_string())?;
                write_date_cell(sheet, r, 2, &b.bill_date, dfmt, tfmt)?;
                sheet.write_string_with_format(r, 3, &b.sanction_order_no, tfmt).map_err(|e| e.to_string())?;
                write_date_cell(sheet, r, 4, &b.sanction_date, dfmt, tfmt)?;
                sheet.write_string_with_format(r, 5, &gp_display, tfmt).map_err(|e| e.to_string())?;
                sheet.write_string_with_format(r, 6, &b.hoa_accounting, tfmt).map_err(|e| e.to_string())?;
                sheet.write_string_with_format(r, 7, &fto.fto_no, tfmt).map_err(|e| e.to_string())?;
                sheet.write_number_with_format(r, 8, fto.fto_amount, cfmt).map_err(|e| e.to_string())?;
                sheet.write_string_with_format(r, 9, &status_display, tfmt).map_err(|e| e.to_string())?;
                if fto_idx == 0 {
                    sheet.write_number_with_format(r, 10, b.total_amount, cfmt).map_err(|e| e.to_string())?;
                } else {
                    sheet.write_blank(r, 10, cfmt).map_err(|e| e.to_string())?;
                }
                sheet.write_string_with_format(r, 11, &file_status_display, tfmt).map_err(|e| e.to_string())?;
                set_auto_row_height(
                    sheet,
                    r,
                    &[
                        (&gp_display, widths[5]),
                        (&b.hoa_accounting, widths[6]),
                        (&fto.fto_no, widths[7]),
                    ],
                    19.0,
                    13.0,
                    7.0,
                )?;
                r += 1;
                sl_no += 1;
            }
        }
    }

    finalize_report_sheet(
        sheet,
        "VB-G RAM-G Bill Data",
        0,
        r.saturating_sub(1),
        headers.len(),
        widths.iter().sum(),
        true,
    )?;

    workbook
        .save_to_buffer()
        .map_err(|e| format!("Failed generating VB-G RAM-G Excel: {}", e))
}

pub fn export_dynamic_report_excel_bytes(
    office_name: &str,
    req: &ReportExcelRequest,
) -> Result<Vec<u8>, String> {
    if req.columns.is_empty() {
        return Err("Select at least one column before exporting Excel.".into());
    }
    let mut workbook = Workbook::new();
    let styles = ExcelReportStyles::new();

    let safe_sheet: String = req
        .sheet_name
        .chars()
        .filter(|c| !matches!(c, '\\' | '/' | '?' | '*' | '[' | ']' | ':'))
        .take(31)
        .collect();
    let sheet_title = if safe_sheet.trim().is_empty() {
        "Report".to_string()
    } else {
        safe_sheet
    };

    let sheet = workbook.add_worksheet();
    sheet.set_name(&sheet_title).map_err(|e| e.to_string())?;

    let col_widths = compute_dynamic_column_widths(req);
    let headers: Vec<&str> = req.columns.iter().map(|c| c.label.as_str()).collect();
    let hr = write_banner_and_headers(
        sheet,
        &format_heading(office_name, &req.title),
        &req.subtitle,
        &headers,
        &col_widths,
        &styles,
    )?;

    let try_parse_num = |s: &str| -> Option<f64> {
        let t = s.trim().replace(['₹', ','], "");
        if t.is_empty() {
            return None;
        }
        if t.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-') {
            t.parse::<f64>().ok().filter(|v| v.is_finite())
        } else {
            None
        }
    };

    let mut r = hr + 1;
    for (row_idx, row) in req.rows.iter().enumerate() {
        let odd = row_idx % 2 == 1;
        let mut max_lines = 1usize;

        for (col_idx, col) in req.columns.iter().enumerate() {
            let val = row.get(col_idx).map(String::as_str).unwrap_or("");
            if col.align == "right" {
                if let Some(num) = try_parse_num(val) {
                    let fmt = if val.trim().contains('.') {
                        styles.num_plain(odd)
                    } else {
                        styles.num_int(odd)
                    };
                    sheet
                        .write_number_with_format(r, col_idx as u16, num, fmt)
                        .map_err(|e| e.to_string())?;
                    continue;
                }
            }
            let fmt = match col.align.as_str() {
                "center" => styles.text_center(odd),
                "right" => styles.text_right(odd),
                _ => styles.text_left(odd),
            };
            sheet
                .write_string_with_format(r, col_idx as u16, val, fmt)
                .map_err(|e| e.to_string())?;
            let lines = estimate_wrapped_lines(val, col_widths[col_idx]);
            if lines > max_lines {
                max_lines = lines;
            }
        }
        let row_h = (max_lines as f64 * 13.0 + 7.0).clamp(19.0, 409.0);
        sheet.set_row_height(r, row_h).map_err(|e| e.to_string())?;
        r += 1;
    }

    if let Some(totals) = &req.totals {
        if !totals.is_empty() {
            let mut max_lines = 1usize;
            for (col_idx, col) in req.columns.iter().enumerate() {
                let val = totals.get(col_idx).map(String::as_str).unwrap_or("");
                if col.align == "right" {
                    if let Some(num) = try_parse_num(val) {
                        let fmt = if val.trim().contains('.') {
                            &styles.total_plain
                        } else {
                            &styles.total_int
                        };
                        sheet
                            .write_number_with_format(r, col_idx as u16, num, fmt)
                            .map_err(|e| e.to_string())?;
                        continue;
                    }
                }
                let fmt = match col.align.as_str() {
                    "center" => &styles.total_center,
                    "right" => &styles.total_right,
                    _ => &styles.total_left,
                };
                sheet
                    .write_string_with_format(r, col_idx as u16, val, fmt)
                    .map_err(|e| e.to_string())?;
                let lines = estimate_wrapped_lines(val, col_widths[col_idx]);
                if lines > max_lines {
                    max_lines = lines;
                }
            }
            let total_h = (max_lines as f64 * 13.5 + 10.0).clamp(24.0, 80.0);
            sheet.set_row_height(r, total_h).map_err(|e| e.to_string())?;
        }
    }

    finalize_report_sheet(
        sheet,
        office_name,
        hr,
        req.rows.len() as u32,
        req.columns.len(),
        col_widths.iter().sum(),
        req.landscape,
    )?;

    workbook
        .save_to_buffer()
        .map_err(|e| format!("Failed generating Excel report: {}", e))
}

/// Exports a multi-section report (e.g., Head-Wise HOA Ledger: Allotments + Bills)
/// into one print-ready `.xlsx` workbook with a separate formatted sheet per section
/// (plus an optional Overview KPI sheet when `kpis` are provided).
pub fn export_multi_sheet_excel_bytes(
    office_name: &str,
    req: &crate::models::MultiSectionReportRequest,
) -> Result<Vec<u8>, String> {
    if req.sections.is_empty() {
        return Err("Provide at least one section before exporting Excel.".into());
    }
    let mut workbook = Workbook::new();
    let styles = ExcelReportStyles::new();

    // Optional Summary KPI sheet first
    if !req.kpis.is_empty() {
        let sheet = workbook.add_worksheet();
        sheet.set_name("Summary").map_err(|e| e.to_string())?;
        let col_widths = vec![34.0, 26.0, 44.0];
        let headers = ["Metric", "Value", "Details"];
        let hr = write_banner_and_headers(
            sheet,
            &format_heading(office_name, &req.title),
            &req.subtitle,
            &headers,
            &col_widths,
            &styles,
        )?;
        let mut r = hr + 1;
        for (idx, k) in req.kpis.iter().enumerate() {
            let odd = idx % 2 == 1;
            sheet
                .write_string_with_format(r, 0, &k.label, styles.text_left(odd))
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(r, 1, &k.value, styles.text_right(odd))
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(r, 2, &k.sub, styles.text_left(odd))
                .map_err(|e| e.to_string())?;
            let max_lines = estimate_wrapped_lines(&k.sub, col_widths[2])
                .max(estimate_wrapped_lines(&k.label, col_widths[0]));
            sheet
                .set_row_height(r, (max_lines as f64 * 13.0 + 8.0).clamp(20.0, 120.0))
                .map_err(|e| e.to_string())?;
            r += 1;
        }
        finalize_report_sheet(
            sheet,
            office_name,
            hr,
            req.kpis.len() as u32,
            3,
            col_widths.iter().sum(),
            false,
        )?;
    }

    let try_parse_num = |s: &str| -> Option<f64> {
        let t = s.trim().replace(['₹', ','], "");
        if t.is_empty() {
            return None;
        }
        if t.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-') {
            t.parse::<f64>().ok().filter(|v| v.is_finite())
        } else {
            None
        }
    };

    let mut used_names = std::collections::HashSet::<String>::new();
    for (s_idx, sec) in req.sections.iter().enumerate() {
        if sec.columns.is_empty() {
            continue;
        }
        let mut safe_sheet: String = sec
            .sheet_name
            .chars()
            .filter(|c| !matches!(c, '\\' | '/' | '?' | '*' | '[' | ']' | ':'))
            .take(28)
            .collect();
        if safe_sheet.trim().is_empty() {
            safe_sheet = format!("Section {}", s_idx + 1);
        }
        let mut unique_name = safe_sheet.clone();
        let mut n = 2usize;
        while used_names.contains(&unique_name.to_ascii_lowercase()) {
            unique_name = format!("{} {}", safe_sheet, n);
            n += 1;
        }
        used_names.insert(unique_name.to_ascii_lowercase());

        let sheet = workbook.add_worksheet();
        sheet.set_name(&unique_name).map_err(|e| e.to_string())?;

        let single_req = ReportExcelRequest {
            filename_prefix: req.filename_prefix.clone(),
            sheet_name: unique_name.clone(),
            title: sec.title.clone(),
            subtitle: if sec.subtitle.is_empty() {
                req.subtitle.clone()
            } else {
                sec.subtitle.clone()
            },
            landscape: req.landscape || sec.columns.len() >= 7,
            columns: sec.columns.clone(),
            rows: sec.rows.clone(),
            totals: sec.totals.clone(),
        };
        let col_widths = compute_dynamic_column_widths(&single_req);
        let headers: Vec<&str> = sec.columns.iter().map(|c| c.label.as_str()).collect();
        let hr = write_banner_and_headers(
            sheet,
            &format_heading(office_name, &single_req.title),
            &single_req.subtitle,
            &headers,
            &col_widths,
            &styles,
        )?;

        let mut r = hr + 1;
        for (row_idx, row) in sec.rows.iter().enumerate() {
            let odd = row_idx % 2 == 1;
            let mut max_lines = 1usize;
            for (col_idx, col) in sec.columns.iter().enumerate() {
                let val = row.get(col_idx).map(String::as_str).unwrap_or("");
                if col.align == "right" {
                    if let Some(num) = try_parse_num(val) {
                        let fmt = if val.trim().contains('.') {
                            styles.num_plain(odd)
                        } else {
                            styles.num_int(odd)
                        };
                        sheet
                            .write_number_with_format(r, col_idx as u16, num, fmt)
                            .map_err(|e| e.to_string())?;
                        continue;
                    }
                }
                let fmt = match col.align.as_str() {
                    "center" => styles.text_center(odd),
                    "right" => styles.text_right(odd),
                    _ => styles.text_left(odd),
                };
                sheet
                    .write_string_with_format(r, col_idx as u16, val, fmt)
                    .map_err(|e| e.to_string())?;
                let lines = estimate_wrapped_lines(val, col_widths[col_idx]);
                if lines > max_lines {
                    max_lines = lines;
                }
            }
            let row_h = (max_lines as f64 * 13.0 + 7.0).clamp(19.0, 409.0);
            sheet.set_row_height(r, row_h).map_err(|e| e.to_string())?;
            r += 1;
        }

        if let Some(totals) = &sec.totals {
            if !totals.is_empty() {
                let mut max_lines = 1usize;
                for (col_idx, col) in sec.columns.iter().enumerate() {
                    let val = totals.get(col_idx).map(String::as_str).unwrap_or("");
                    if col.align == "right" {
                        if let Some(num) = try_parse_num(val) {
                            let fmt = if val.trim().contains('.') {
                                &styles.total_plain
                            } else {
                                &styles.total_int
                            };
                            sheet
                                .write_number_with_format(r, col_idx as u16, num, fmt)
                                .map_err(|e| e.to_string())?;
                            continue;
                        }
                    }
                    let fmt = match col.align.as_str() {
                        "center" => &styles.total_center,
                        "right" => &styles.total_right,
                        _ => &styles.total_left,
                    };
                    sheet
                        .write_string_with_format(r, col_idx as u16, val, fmt)
                        .map_err(|e| e.to_string())?;
                    let lines = estimate_wrapped_lines(val, col_widths[col_idx]);
                    if lines > max_lines {
                        max_lines = lines;
                    }
                }
                let total_h = (max_lines as f64 * 13.5 + 10.0).clamp(24.0, 80.0);
                sheet.set_row_height(r, total_h).map_err(|e| e.to_string())?;
            }
        }

        finalize_report_sheet(
            sheet,
            office_name,
            hr,
            sec.rows.len() as u32,
            sec.columns.len(),
            col_widths.iter().sum(),
            single_req.landscape,
        )?;
    }

    workbook
        .save_to_buffer()
        .map_err(|e| format!("Failed generating multi-sheet Excel report: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        ReportPdfColumn, WbjitMgnregaBillRow, WbjitMgnregaGpRow, WbjitMgnregaHeadRow,
    };
    use std::io::{Cursor, Read};

    fn assert_sheet_print_formatted(bytes: &[u8], sheet_xml_name: &str, expect_wrap: bool) {
        let mut cursor = Cursor::new(bytes.to_vec());
        let sheet_xml = extract_zip_entry_text(&mut cursor, sheet_xml_name);
        let styles_xml = extract_zip_entry_text(&mut cursor, "xl/styles.xml");

        assert!(
            sheet_xml.contains("fitToPage=\"1\""),
            "{sheet_xml_name}: expected fitToPage=\"1\""
        );
        assert!(
            sheet_xml.contains("paperSize=\"9\""),
            "{sheet_xml_name}: expected A4 paperSize=\"9\""
        );
        assert!(
            sheet_xml.contains("fitToHeight=\"0\""),
            "{sheet_xml_name}: expected fitToHeight=\"0\""
        );
        assert!(
            sheet_xml.contains("horizontalCentered=\"1\""),
            "{sheet_xml_name}: expected horizontalCentered=\"1\""
        );
        assert!(
            sheet_xml.contains("Page &amp;P of &amp;N"),
            "{sheet_xml_name}: expected Page X of Y footer"
        );
        assert!(
            styles_xml.contains("vertical=\"center\""),
            "{sheet_xml_name}: expected vertical center alignment"
        );
        if expect_wrap {
            assert!(
                styles_xml.contains("wrapText=\"1\""),
                "{sheet_xml_name}: expected wrapText=\"1\""
            );
        }
    }

    #[test]
    fn test_dynamic_excel_wrap_print_and_row_heights() {
        let long_ftos = (0..26)
            .map(|i| format!("202612041852{:02}1329{:04}", i, i))
            .collect::<Vec<_>>()
            .join(", ");

        let req = ReportExcelRequest {
            filename_prefix: "Bill_Register_Test".into(),
            sheet_name: "Bill Register".into(),
            title: "Bills Register Report".into(),
            subtitle: "Financial Year: 2026-2027 | Filtered (2 bills)".into(),
            landscape: true,
            columns: vec![
                ReportPdfColumn { label: "Sl.".into(), align: "right".into(), width: 0.35 },
                ReportPdfColumn { label: "Bill No".into(), align: "left".into(), width: 1.0 },
                ReportPdfColumn { label: "Bill Date".into(), align: "center".into(), width: 0.78 },
                ReportPdfColumn { label: "Type".into(), align: "left".into(), width: 0.9 },
                ReportPdfColumn { label: "Sanction No".into(), align: "left".into(), width: 0.7 },
                ReportPdfColumn { label: "Head of Account".into(), align: "left".into(), width: 1.9 },
                ReportPdfColumn { label: "GP / Payee / Purpose".into(), align: "left".into(), width: 1.65 },
                ReportPdfColumn { label: "FTOs".into(), align: "left".into(), width: 1.5 },
                ReportPdfColumn { label: "Gross (Rs.)".into(), align: "right".into(), width: 0.95 },
            ],
            rows: vec![
                vec![
                    "1".into(),
                    "01000516556".into(),
                    "15/12/2026".into(),
                    "MGNREGA (Wage Bill)".into(),
                    "6732".into(),
                    "40-2505-02-101-011-00-31-02-V".into(),
                    "BHANDERKHOLA - VB-G RAM-G Wage Bill Payment".into(),
                    long_ftos,
                    "14198588.00".into(),
                ],
                vec![
                    "2".into(),
                    "01000535023".into(),
                    "21/12/2026".into(),
                    "MGNREGA (Wage Bill)".into(),
                    "6876".into(),
                    "40-2505-02-101-011-00-31-02-V".into(),
                    "BHANDERKHOLA - VB-G RAM-G WAGE BILL".into(),
                    "2026121817050214369326".into(),
                    "319995.00".into(),
                ],
            ],
            totals: Some(vec![
                "".into(),
                "TOTAL".into(),
                "".into(),
                "2 Bills".into(),
                "".into(),
                "".into(),
                "".into(),
                "".into(),
                "14518583.00".into(),
            ]),
        };

        let bytes = export_dynamic_report_excel_bytes("Office of the BDO", &req).unwrap();
        assert_sheet_print_formatted(&bytes, "xl/worksheets/sheet1.xml", true);

        let mut cursor = Cursor::new(bytes);
        let sheet_xml = extract_zip_entry_text(&mut cursor, "xl/worksheets/sheet1.xml");
        assert!(sheet_xml.contains("orientation=\"landscape\""));
        assert!(sheet_xml.contains("autoFilter"));
        assert!(sheet_xml.contains("mergeCell ref=\"A1:I1\""));

        let r5_pos = sheet_xml.find("r=\"5\"").expect("row 5 present");
        let r5_slice = &sheet_xml[r5_pos..sheet_xml.len().min(r5_pos + 120)];
        let ht_idx = r5_slice.find("ht=\"").expect("row 5 should have explicit ht");
        let ht_val_start = ht_idx + 4;
        let ht_val_end = r5_slice[ht_val_start..].find('"').unwrap() + ht_val_start;
        let ht: f64 = r5_slice[ht_val_start..ht_val_end].parse().unwrap();
        assert!(ht > 120.0 && ht <= 409.0, "expected expanded height for 26 FTOs, got {}", ht);
    }

    #[test]
    fn test_all_dedicated_excel_exports_share_pdf_grade_formatting() {
        let closing = export_closing_balance_bytes(
            "Office of the BDO",
            "2026-2027",
            &[HoaClosingBalance {
                hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                hoa_description: "VB-G RAM-G Wage Payment Across Gram Panchayats".into(),
                financial_year: "2026-2027".into(),
                allotment_count: 2,
                total_allotted: 500000.0,
                total_withdrawal: 0.0,
                total_net_allotted: 500000.0,
                total_expenditure: 150000.0,
                closing_balance: 350000.0,
            }],
            &[AllotmentRecord {
                allotment_key: "40-2505-02-101-011-00-31-02-V|AL-1".into(),
                wbifms_allotment_id: "AL-1".into(),
                allotment_type: "WBJIT".into(),
                agency_name: "GPO DEYPARA".into(),
                hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                hoa_description: "Wage".into(),
                financial_year: "2026-2027".into(),
                allotment_date: "10/10/2026".into(),
                memo_no: "123/P&RD".into(),
                allotted_amount: 500000.0,
                withdrawal: 0.0,
                net_allotted: 500000.0,
                total_billed: 150000.0,
                remaining_balance: 350000.0,
                remarks: "Initial wage release".into(),
                imported_at: String::new(),
                has_pdf: false,
                pdf_filename: String::new(),
                pdf_size_bytes: 0,
                pdf_uploaded_at: String::new(),
            }],
        )
        .unwrap();
        assert_sheet_print_formatted(&closing, "xl/worksheets/sheet1.xml", true);
        assert_sheet_print_formatted(&closing, "xl/worksheets/sheet2.xml", true);

        let emd = export_emd_beneficiaries_bytes(
            "Office of the BDO",
            "2026-2027 (Filtered View)",
            &[EmdBeneficiaryReportRow {
                bill_no: "454".into(),
                bill_date: "23/12/2026".into(),
                sanction_order_no: "6953".into(),
                sanction_date: "23/12/2026".into(),
                hoa_accounting: "00-8443-00-103-00-001-0-23-00".into(),
                beneficiary_name: "STEELUX FURNITURE PVT LTD".into(),
                grn_number: "192025260132095954".into(),
                challan_no: "8443101722".into(),
                challan_date: "30/06/2025".into(),
                amount: 28320.0,
                financial_year: "2026-2027".into(),
            }],
        )
        .unwrap();
        assert_sheet_print_formatted(&emd, "xl/worksheets/sheet1.xml", true);

        let pba = export_pba_beneficiaries_bytes(
            "Office of the BDO",
            "2026-2027",
            &[PbaBeneficiaryReportRow {
                bill_no: "101".into(),
                bill_date: "12/12/2026".into(),
                sanction_order_no: "5001".into(),
                sanction_date: "12/12/2026".into(),
                hoa_accounting: "40-2515-00-198-026-00-36-00-V".into(),
                beneficiary_name: "PBA BENEFICIARY ID-123 NAME-SAMPLE BENEFICIARY".into(),
                amount: 12000.0,
                purpose_text: "Financial assistance".into(),
                financial_year: "2026-2027".into(),
            }],
        )
        .unwrap();
        assert_sheet_print_formatted(&pba, "xl/worksheets/sheet1.xml", true);

        let deductions = export_bill_deductions_bytes(
            "Office of the BDO",
            "2026-2027 (Filtered View)",
            &[BillDeductionsReportRow {
                bill_id: 3,
                bill_no: "202".into(),
                bill_date: "15/12/2026".into(),
                bill_type: "STANDARD".into(),
                sanction_order_no: "5010".into(),
                sanction_date: "15/12/2026".into(),
                hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                financial_year: "2026-2027".into(),
                gross_amount: 100000.0,
                it_deduction: 2000.0,
                cess_deduction: 1000.0,
                cgst_deduction: 1000.0,
                sgst_deduction: 1000.0,
                sd_deduction: 5000.0,
                net_amount: 90000.0,
                purpose_text: "Sample work bill with deductions".into(),
            }],
        )
        .unwrap();
        assert_sheet_print_formatted(&deductions, "xl/worksheets/sheet1.xml", true);

        let wbjit = export_wbjit_mgnrega_bytes(
            "Office of the BDO",
            &WbjitMgnregaReport {
                financial_year: "2026-2027".into(),
                head_rows: vec![WbjitMgnregaHeadRow {
                    hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                    hoa_description: "Wage".into(),
                    gp_count: 1,
                    allotment_count: 1,
                    net_allotted: 100000.0,
                    bill_count: 1,
                    total_billed: 50000.0,
                    available_balance: 50000.0,
                }],
                gp_rows: vec![WbjitMgnregaGpRow {
                    hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                    hoa_description: "Wage".into(),
                    gp_name: "BHANDERKHOLA".into(),
                    agency_name: "GPO BHANDERKHOLA".into(),
                    allotment_count: 1,
                    total_allotted: 100000.0,
                    total_withdrawal: 0.0,
                    net_allotted: 100000.0,
                    bill_count: 1,
                    total_billed: 50000.0,
                    available_balance: 50000.0,
                }],
                bill_rows: vec![WbjitMgnregaBillRow {
                    bill_no: "01000516556".into(),
                    bill_date: "15/12/2026".into(),
                    sanction_order_no: "6732".into(),
                    hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                    gp_name: "BHANDERKHOLA".into(),
                    description: "VB-G RAM-G Wage Bill".into(),
                    amount: 50000.0,
                    match_source: "GP_NAME".into(),
                }],
                total_net_allotted: 100000.0,
                total_billed: 50000.0,
                total_available_balance: 50000.0,
            },
        )
        .unwrap();
        assert_sheet_print_formatted(&wbjit, "xl/worksheets/sheet1.xml", true);
        assert_sheet_print_formatted(&wbjit, "xl/worksheets/sheet2.xml", true);
        assert_sheet_print_formatted(&wbjit, "xl/worksheets/sheet3.xml", true);

        let register = export_bill_register_bytes(
            "Office of the BDO",
            "2026-2027 (Filtered View)",
            &[BillSummary {
                bill_id: 1,
                bill_no: "454".into(),
                bill_date: "23/12/2026".into(),
                bill_type: "EMD".into(),
                sanction_order_no: "6953".into(),
                sanction_date: "23/12/2026".into(),
                hoa_accounting: "00-8443-00-103-00-001-0-23-00".into(),
                hoa_description: "EMD".into(),
                financial_year: "2026-2027".into(),
                purpose_text: "EMD Release".into(),
                gp_name: String::new(),
                vbgramg_bill_type: String::new(),
                deduction_mode: String::new(),
                bill_status: String::new(),
                file_prep_status: String::new(),
                bill_status_updated_at: String::new(),
                file_prep_status_updated_at: String::new(),
                fto_numbers_csv: String::new(),
                fto_count: 0,
                total_amount: 10000.0,
                it_deduction: 0.0,
                cess_deduction: 0.0,
                cgst_deduction: 0.0,
                sgst_deduction: 0.0,
                sd_deduction: 0.0,
                by_transfer: 0.0,
                by_transfer_details: String::new(),
                net_amount: 10000.0,
                reference_no: "REF123".into(),
                tr_form_no: "TR-18".into(),
                treasury_module: "e-Billing".into(),
                token_no: "101".into(),
                token_date: "24/12/2026".into(),
                tv_no: "TV-99".into(),
                tv_date: "25/12/2026".into(),
                cheque_no: String::new(),
                treasury_passed_date: "25/12/2026".into(),
                beneficiary_count: 1,
                allotment_keys_csv: "AL-1".into(),
                created_at: String::new(),
            }],
        )
        .unwrap();
        assert_sheet_print_formatted(&register, "xl/worksheets/sheet1.xml", true);

        let vbgramg = export_vbgramg_bills_excel_bytes(&[]).unwrap();
        assert_sheet_print_formatted(&vbgramg, "xl/worksheets/sheet1.xml", true);
    }

    fn extract_zip_entry_text(cursor: &mut Cursor<Vec<u8>>, name: &str) -> String {
        let data = cursor.get_ref();
        let mut pos = 0usize;
        while pos + 30 <= data.len() {
            if &data[pos..pos + 4] != b"PK\x03\x04" {
                break;
            }
            let method = u16::from_le_bytes([data[pos + 8], data[pos + 9]]);
            let comp_size = u32::from_le_bytes([
                data[pos + 18],
                data[pos + 19],
                data[pos + 20],
                data[pos + 21],
            ]) as usize;
            let name_len = u16::from_le_bytes([data[pos + 26], data[pos + 27]]) as usize;
            let extra_len = u16::from_le_bytes([data[pos + 28], data[pos + 29]]) as usize;
            let entry_name = std::str::from_utf8(&data[pos + 30..pos + 30 + name_len]).unwrap_or("");
            let data_start = pos + 30 + name_len + extra_len;
            let data_end = data_start + comp_size;
            if entry_name == name {
                let raw = &data[data_start..data_end];
                return if method == 0 {
                    String::from_utf8_lossy(raw).into_owned()
                } else {
                    let mut dec = flate2::read::DeflateDecoder::new(raw);
                    let mut out = String::new();
                    dec.read_to_string(&mut out).unwrap();
                    out
                };
            }
            pos = data_end;
        }
        panic!("zip entry {} not found", name);
    }
}
