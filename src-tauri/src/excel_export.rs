use crate::models::{AllotmentRecord, BillSummary, HoaClosingBalance};
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Formula, Workbook};
use std::path::Path;

const INR_EXCEL_FMT: &str = r###"[>=10000000]"₹"##\,##\,##\,##0.00;[>=100000]"₹"##\,##\,##0.00;"₹"#,##0.00"###;

fn make_styles() -> (Format, Format, Format, Format, Format, Format, Format) {
    let title_fmt = Format::new()
        .set_bold()
        .set_font_size(14)
        .set_font_color(Color::RGB(0x0F2A44))
        .set_align(FormatAlign::Left);

    let subtitle_fmt = Format::new()
        .set_italic()
        .set_font_size(10)
        .set_font_color(Color::RGB(0x475569));

    let header_fmt = Format::new()
        .set_bold()
        .set_font_size(10)
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x0F2A44))
        .set_border(FormatBorder::Thin)
        .set_align(FormatAlign::Center)
        .set_text_wrap();

    let cell_text = Format::new()
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0xCBD5E1))
        .set_align(FormatAlign::Left);

    let cell_num = Format::new()
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0xCBD5E1))
        .set_num_format(INR_EXCEL_FMT)
        .set_align(FormatAlign::Right);

    let total_label = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0xE2E8F0))
        .set_border(FormatBorder::Medium)
        .set_align(FormatAlign::Right);

    let total_num = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0xE2E8F0))
        .set_border(FormatBorder::Medium)
        .set_num_format(INR_EXCEL_FMT)
        .set_align(FormatAlign::Right);

    (
        title_fmt,
        subtitle_fmt,
        header_fmt,
        cell_text,
        cell_num,
        total_label,
        total_num,
    )
}

pub fn export_closing_balance_xlsx(
    output_path: &Path,
    office_name: &str,
    financial_year: &str,
    hoa_balances: &[HoaClosingBalance],
    allotments: &[AllotmentRecord],
) -> Result<String, String> {
    let mut workbook = Workbook::new();
    let (title_fmt, subtitle_fmt, header_fmt, cell_text, cell_num, total_label, total_num) =
        make_styles();

    // Sheet 1: HOA Closing Balance Summary
    let sheet1 = workbook.add_worksheet();
    sheet1
        .set_name("HOA Closing Balance")
        .map_err(|e| e.to_string())?;
    sheet1.set_freeze_panes(4, 0).map_err(|e| e.to_string())?;

    sheet1
        .write_string_with_format(
            0,
            0,
            format!("{} — CLOSING BALANCE STATEMENT", office_name),
            &title_fmt,
        )
        .map_err(|e| e.to_string())?;
    sheet1
        .write_string_with_format(
            1,
            0,
            format!(
                "Financial Year: {} | Generated: {}",
                financial_year,
                chrono::Local::now().format("%d/%m/%Y %I:%M %p")
            ),
            &subtitle_fmt,
        )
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
    for (col, h) in headers1.iter().enumerate() {
        sheet1
            .write_string_with_format(3, col as u16, *h, &header_fmt)
            .map_err(|e| e.to_string())?;
    }

    let mut row_idx: u32 = 4;
    for (i, h) in hoa_balances.iter().enumerate() {
        sheet1
            .write_number_with_format(row_idx, 0, (i + 1) as f64, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet1
            .write_string_with_format(row_idx, 1, &h.hoa_accounting, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet1
            .write_string_with_format(row_idx, 2, &h.hoa_description, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet1
            .write_string_with_format(row_idx, 3, &h.financial_year, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet1
            .write_number_with_format(row_idx, 4, h.allotment_count as f64, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet1
            .write_number_with_format(row_idx, 5, h.total_allotted, &cell_num)
            .map_err(|e| e.to_string())?;
        sheet1
            .write_number_with_format(row_idx, 6, h.total_withdrawal, &cell_num)
            .map_err(|e| e.to_string())?;
        sheet1
            .write_number_with_format(row_idx, 7, h.total_net_allotted, &cell_num)
            .map_err(|e| e.to_string())?;
        sheet1
            .write_number_with_format(row_idx, 8, h.total_expenditure, &cell_num)
            .map_err(|e| e.to_string())?;
        sheet1
            .write_number_with_format(row_idx, 9, h.closing_balance, &cell_num)
            .map_err(|e| e.to_string())?;
        row_idx += 1;
    }

    if !hoa_balances.is_empty() {
        let last_data_row = row_idx; // 1-indexed Excel row number for last data row
        sheet1
            .write_string_with_format(row_idx, 4, "GRAND TOTAL", &total_label)
            .map_err(|e| e.to_string())?;
        for (col, letter) in [(5u16, "F"), (6, "G"), (7, "H"), (8, "I"), (9, "J")] {
            let formula = format!("=SUM({}5:{}{})", letter, letter, last_data_row);
            sheet1
                .write_formula_with_format(row_idx, col, Formula::new(formula), &total_num)
                .map_err(|e| e.to_string())?;
        }
    }

    let widths1 = [6.0, 28.0, 32.0, 12.0, 11.0, 18.0, 16.0, 18.0, 18.0, 20.0];
    for (col, w) in widths1.iter().enumerate() {
        sheet1
            .set_column_width(col as u16, *w)
            .map_err(|e| e.to_string())?;
    }

    // Sheet 2: Allotment-wise Detailed Ledger
    let sheet2 = workbook.add_worksheet();
    sheet2
        .set_name("Allotment Ledger")
        .map_err(|e| e.to_string())?;
    sheet2.set_freeze_panes(3, 0).map_err(|e| e.to_string())?;
    sheet2
        .write_string_with_format(
            0,
            0,
            format!("ALLOTMENT-WISE BALANCE LEDGER ({})", financial_year),
            &title_fmt,
        )
        .map_err(|e| e.to_string())?;

    let headers2 = [
        "Allotment ID",
        "Head of Account",
        "FY",
        "Allotment Date",
        "Memo / GO No",
        "Allotted (₹)",
        "Withdrawal (₹)",
        "Net Allotted (₹)",
        "Billed (₹)",
        "Remaining Balance (₹)",
    ];
    for (col, h) in headers2.iter().enumerate() {
        sheet2
            .write_string_with_format(2, col as u16, *h, &header_fmt)
            .map_err(|e| e.to_string())?;
    }

    let mut r2: u32 = 3;
    for a in allotments {
        sheet2
            .write_string_with_format(r2, 0, &a.wbifms_allotment_id, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 1, &a.hoa_accounting, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 2, &a.financial_year, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 3, &a.allotment_date, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 4, &a.memo_no, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_number_with_format(r2, 5, a.allotted_amount, &cell_num)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_number_with_format(r2, 6, a.withdrawal, &cell_num)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_number_with_format(r2, 7, a.net_allotted, &cell_num)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_number_with_format(r2, 8, a.total_billed, &cell_num)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_number_with_format(r2, 9, a.remaining_balance, &cell_num)
            .map_err(|e| e.to_string())?;
        r2 += 1;
    }

    let widths2 = [18.0, 28.0, 12.0, 14.0, 24.0, 18.0, 16.0, 18.0, 18.0, 20.0];
    for (col, w) in widths2.iter().enumerate() {
        sheet2
            .set_column_width(col as u16, *w)
            .map_err(|e| e.to_string())?;
    }

    workbook
        .save(output_path)
        .map_err(|e| format!("Failed saving Excel workbook: {}", e))?;

    Ok(output_path.display().to_string())
}

pub fn export_bill_register_xlsx(
    output_path: &Path,
    office_name: &str,
    financial_year: &str,
    bills: &[BillSummary],
) -> Result<String, String> {
    let mut workbook = Workbook::new();
    let (title_fmt, subtitle_fmt, header_fmt, cell_text, cell_num, total_label, total_num) =
        make_styles();

    let sheet = workbook.add_worksheet();
    sheet
        .set_name("Bill Register")
        .map_err(|e| e.to_string())?;
    sheet.set_freeze_panes(4, 0).map_err(|e| e.to_string())?;

    sheet
        .write_string_with_format(
            0,
            0,
            format!("{} — BILL REGISTER", office_name),
            &title_fmt,
        )
        .map_err(|e| e.to_string())?;
    sheet
        .write_string_with_format(
            1,
            0,
            format!(
                "Financial Year: {} | Generated: {}",
                financial_year,
                chrono::Local::now().format("%d/%m/%Y %I:%M %p")
            ),
            &subtitle_fmt,
        )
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
        "Total Amount (₹)",
    ];
    for (col, h) in headers.iter().enumerate() {
        sheet
            .write_string_with_format(3, col as u16, *h, &header_fmt)
            .map_err(|e| e.to_string())?;
    }

    let mut r: u32 = 4;
    for (i, b) in bills.iter().enumerate() {
        sheet
            .write_number_with_format(r, 0, (i + 1) as f64, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(r, 1, &b.bill_no, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(r, 2, &b.bill_date, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(r, 3, &b.bill_type, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(r, 4, &b.sanction_order_no, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(r, 5, &b.sanction_date, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(r, 6, &b.hoa_accounting, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(r, 7, &b.allotment_keys_csv, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet
            .write_number_with_format(r, 8, b.beneficiary_count as f64, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet
            .write_number_with_format(r, 9, b.total_amount, &cell_num)
            .map_err(|e| e.to_string())?;
        r += 1;
    }

    if !bills.is_empty() {
        sheet
            .write_string_with_format(r, 8, "TOTAL", &total_label)
            .map_err(|e| e.to_string())?;
        let formula = format!("=SUM(J5:J{})", r);
        sheet
            .write_formula_with_format(r, 9, Formula::new(formula), &total_num)
            .map_err(|e| e.to_string())?;
    }

    let widths = [6.0, 20.0, 12.0, 11.0, 22.0, 13.0, 28.0, 24.0, 13.0, 18.0];
    for (col, w) in widths.iter().enumerate() {
        sheet
            .set_column_width(col as u16, *w)
            .map_err(|e| e.to_string())?;
    }

    workbook
        .save(output_path)
        .map_err(|e| format!("Failed saving Bill Register Excel: {}", e))?;

    Ok(output_path.display().to_string())
}
