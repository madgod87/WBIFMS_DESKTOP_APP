use crate::models::{
    AllotmentRecord, BillDeductionsReportRow, BillDetail, BillSummary, EmdBeneficiaryReportRow,
    HoaClosingBalance, PbaBeneficiaryReportRow, ReportExcelRequest, WbjitMgnregaReport,
};
use rust_xlsxwriter::{Color, ExcelDateTime, Format, FormatAlign, FormatBorder, Formula, Workbook};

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

pub fn export_closing_balance_bytes(
    office_name: &str,
    financial_year: &str,
    hoa_balances: &[HoaClosingBalance],
    allotments: &[AllotmentRecord],
) -> Result<Vec<u8>, String> {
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
        let last_data_row = row_idx;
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
    for (col, h) in headers2.iter().enumerate() {
        sheet2
            .write_string_with_format(2, col as u16, *h, &header_fmt)
            .map_err(|e| e.to_string())?;
    }

    for (r2, a) in (3_u32..).zip(allotments.iter()) {
        sheet2
            .write_string_with_format(r2, 0, &a.wbifms_allotment_id, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 1, &a.allotment_type, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 2, &a.agency_name, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 3, &a.hoa_accounting, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 4, &a.financial_year, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 5, &a.allotment_date, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 6, &a.memo_no, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_number_with_format(r2, 7, a.allotted_amount, &cell_num)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_number_with_format(r2, 8, a.withdrawal, &cell_num)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_number_with_format(r2, 9, a.net_allotted, &cell_num)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_number_with_format(r2, 10, a.total_billed, &cell_num)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_number_with_format(r2, 11, a.remaining_balance, &cell_num)
            .map_err(|e| e.to_string())?;
        sheet2
            .write_string_with_format(r2, 12, &a.remarks, &cell_text)
            .map_err(|e| e.to_string())?;
    }

    let widths2 = [
        26.0, 14.0, 26.0, 28.0, 12.0, 14.0, 22.0, 18.0, 16.0, 18.0, 18.0, 20.0, 30.0,
    ];
    for (col, w) in widths2.iter().enumerate() {
        sheet2
            .set_column_width(col as u16, *w)
            .map_err(|e| e.to_string())?;
    }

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
    let (title_fmt, subtitle_fmt, header_fmt, cell_text, cell_num, total_label, total_num) =
        make_styles();

    let sheet = workbook.add_worksheet();
    sheet
        .set_name("EMD Beneficiaries")
        .map_err(|e| e.to_string())?;
    sheet.set_freeze_panes(4, 0).map_err(|e| e.to_string())?;

    sheet
        .write_string_with_format(
            0,
            0,
            format!("{} — RELEASED EMD BENEFICIARIES REPORT", office_name),
            &title_fmt,
        )
        .map_err(|e| e.to_string())?;
    sheet
        .write_string_with_format(
            1,
            0,
            format!(
                "Financial Year: {} | Records: {} | Generated: {}",
                financial_year,
                rows.len(),
                chrono::Local::now().format("%d/%m/%Y %I:%M %p")
            ),
            &subtitle_fmt,
        )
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
    for (col, h) in headers.iter().enumerate() {
        sheet
            .write_string_with_format(3, col as u16, *h, &header_fmt)
            .map_err(|e| e.to_string())?;
    }

    let mut r: u32 = 4;
    for (i, item) in rows.iter().enumerate() {
        sheet.write_number_with_format(r, 0, (i + 1) as f64, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 1, &item.bill_no, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 2, &item.bill_date, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 3, &item.sanction_order_no, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 4, &item.sanction_date, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 5, &item.hoa_accounting, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 6, &item.beneficiary_name, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 7, &item.grn_number, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 8, &item.challan_no, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 9, &item.challan_date, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_number_with_format(r, 10, item.amount, &cell_num).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 11, &item.financial_year, &cell_text).map_err(|e| e.to_string())?;
        r += 1;
    }

    if !rows.is_empty() {
        sheet.write_string_with_format(r, 9, "TOTAL", &total_label).map_err(|e| e.to_string())?;
        sheet
            .write_formula_with_format(r, 10, Formula::new(format!("=SUM(K5:K{})", r)), &total_num)
            .map_err(|e| e.to_string())?;
    }

    let widths = [6.0, 18.0, 12.0, 14.0, 12.0, 28.0, 30.0, 22.0, 16.0, 13.0, 16.0, 12.0];
    for (col, w) in widths.iter().enumerate() {
        sheet.set_column_width(col as u16, *w).map_err(|e| e.to_string())?;
    }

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
    let (title_fmt, subtitle_fmt, header_fmt, cell_text, cell_num, total_label, total_num) =
        make_styles();

    let sheet = workbook.add_worksheet();
    sheet
        .set_name("PBA Beneficiaries")
        .map_err(|e| e.to_string())?;
    sheet.set_freeze_panes(4, 0).map_err(|e| e.to_string())?;

    sheet
        .write_string_with_format(
            0,
            0,
            format!("{} — PBA BENEFICIARIES REPORT", office_name),
            &title_fmt,
        )
        .map_err(|e| e.to_string())?;
    sheet
        .write_string_with_format(
            1,
            0,
            format!(
                "Financial Year: {} | Records: {} | Generated: {}",
                financial_year,
                rows.len(),
                chrono::Local::now().format("%d/%m/%Y %I:%M %p")
            ),
            &subtitle_fmt,
        )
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
    for (col, h) in headers.iter().enumerate() {
        sheet
            .write_string_with_format(3, col as u16, *h, &header_fmt)
            .map_err(|e| e.to_string())?;
    }

    let mut r: u32 = 4;
    for (i, item) in rows.iter().enumerate() {
        sheet.write_number_with_format(r, 0, (i + 1) as f64, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 1, &item.bill_no, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 2, &item.bill_date, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 3, &item.sanction_order_no, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 4, &item.sanction_date, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 5, &item.hoa_accounting, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 6, &item.beneficiary_name, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_number_with_format(r, 7, item.amount, &cell_num).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 8, &item.purpose_text, &cell_text).map_err(|e| e.to_string())?;
        sheet.write_string_with_format(r, 9, &item.financial_year, &cell_text).map_err(|e| e.to_string())?;
        r += 1;
    }

    if !rows.is_empty() {
        sheet.write_string_with_format(r, 6, "TOTAL", &total_label).map_err(|e| e.to_string())?;
        sheet
            .write_formula_with_format(r, 7, Formula::new(format!("=SUM(H5:H{})", r)), &total_num)
            .map_err(|e| e.to_string())?;
    }

    let widths = [6.0, 20.0, 12.0, 14.0, 12.0, 28.0, 52.0, 16.0, 26.0, 12.0];
    for (col, w) in widths.iter().enumerate() {
        sheet.set_column_width(col as u16, *w).map_err(|e| e.to_string())?;
    }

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
    let (title_fmt, subtitle_fmt, header_fmt, cell_text, cell_num, total_label, total_num) =
        make_styles();
    let sheet = workbook.add_worksheet();
    sheet
        .set_name("Bill Deductions")
        .map_err(|e| e.to_string())?;
    sheet.set_freeze_panes(4, 0).map_err(|e| e.to_string())?;
    sheet
        .write_string_with_format(
            0,
            0,
            format!("{} — BILL-WISE DEDUCTIONS REPORT", office_name),
            &title_fmt,
        )
        .map_err(|e| e.to_string())?;
    sheet
        .write_string_with_format(
            1,
            0,
            format!(
                "Financial Year: {} | Bills: {} | Generated: {}",
                financial_year,
                rows.len(),
                chrono::Local::now().format("%d/%m/%Y %I:%M %p")
            ),
            &subtitle_fmt,
        )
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
    for (col, header) in headers.iter().enumerate() {
        sheet
            .write_string_with_format(3, col as u16, *header, &header_fmt)
            .map_err(|e| e.to_string())?;
    }

    let mut row: u32 = 4;
    for (index, item) in rows.iter().enumerate() {
        let text_values = [
            item.bill_no.as_str(),
            item.bill_date.as_str(),
            item.bill_type.as_str(),
            item.sanction_order_no.as_str(),
            item.sanction_date.as_str(),
            item.hoa_accounting.as_str(),
            item.financial_year.as_str(),
        ];
        sheet
            .write_number_with_format(row, 0, (index + 1) as f64, &cell_text)
            .map_err(|e| e.to_string())?;
        for (offset, value) in text_values.iter().enumerate() {
            sheet
                .write_string_with_format(row, (offset + 1) as u16, *value, &cell_text)
                .map_err(|e| e.to_string())?;
        }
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
                .write_number_with_format(row, (offset + 8) as u16, *amount, &cell_num)
                .map_err(|e| e.to_string())?;
        }
        sheet
            .write_string_with_format(row, 15, &item.purpose_text, &cell_text)
            .map_err(|e| e.to_string())?;
        row += 1;
    }

    if !rows.is_empty() {
        sheet
            .write_string_with_format(row, 7, "TOTAL", &total_label)
            .map_err(|e| e.to_string())?;
        for col in 8..=14 {
            let excel_col = (b'A' + col as u8) as char;
            sheet
                .write_formula_with_format(
                    row,
                    col,
                    Formula::new(format!("=SUM({}5:{}{})", excel_col, excel_col, row)),
                    &total_num,
                )
                .map_err(|e| e.to_string())?;
        }
    }

    let widths = [
        6.0, 18.0, 13.0, 18.0, 18.0, 13.0, 30.0, 12.0, 18.0, 14.0, 14.0, 14.0, 14.0, 14.0,
        18.0, 36.0,
    ];
    for (col, width) in widths.iter().enumerate() {
        sheet
            .set_column_width(col as u16, *width)
            .map_err(|e| e.to_string())?;
    }

    workbook
        .save_to_buffer()
        .map_err(|e| format!("Failed generating bill deductions workbook: {}", e))
}

pub fn export_wbjit_mgnrega_bytes(
    office_name: &str,
    report: &WbjitMgnregaReport,
) -> Result<Vec<u8>, String> {
    let mut workbook = Workbook::new();
    let (title_fmt, subtitle_fmt, header_fmt, cell_text, cell_num, total_label, total_num) =
        make_styles();

    // Sheet 1: GP & Head Wise Balance
    let sheet1 = workbook.add_worksheet();
    sheet1.set_name("GP & Head Balance").map_err(|e| e.to_string())?;
    sheet1.set_freeze_panes(4, 0).map_err(|e| e.to_string())?;
    sheet1
        .write_string_with_format(
            0,
            0,
            format!("{} — WBJIT MGNREGS / MGNREGA (HEAD & GP WISE REPORT)", office_name),
            &title_fmt,
        )
        .map_err(|e| e.to_string())?;
    sheet1
        .write_string_with_format(
            1,
            0,
            format!(
                "Financial Year: {} | Generated: {}",
                report.financial_year,
                chrono::Local::now().format("%d/%m/%Y %I:%M %p")
            ),
            &subtitle_fmt,
        )
        .map_err(|e| e.to_string())?;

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
    for (col, h) in h1.iter().enumerate() {
        sheet1.write_string_with_format(3, col as u16, *h, &header_fmt).map_err(|e| e.to_string())?;
    }

    let mut r: u32 = 4;
    for (i, row) in report.gp_rows.iter().enumerate() {
        sheet1.write_number_with_format(r, 0, (i + 1) as f64, &cell_text).map_err(|e| e.to_string())?;
        sheet1.write_string_with_format(r, 1, &row.hoa_accounting, &cell_text).map_err(|e| e.to_string())?;
        sheet1.write_string_with_format(r, 2, &row.gp_name, &cell_text).map_err(|e| e.to_string())?;
        sheet1.write_string_with_format(r, 3, &row.agency_name, &cell_text).map_err(|e| e.to_string())?;
        sheet1.write_number_with_format(r, 4, row.allotment_count as f64, &cell_text).map_err(|e| e.to_string())?;
        sheet1.write_number_with_format(r, 5, row.net_allotted, &cell_num).map_err(|e| e.to_string())?;
        sheet1.write_number_with_format(r, 6, row.bill_count as f64, &cell_text).map_err(|e| e.to_string())?;
        sheet1.write_number_with_format(r, 7, row.total_billed, &cell_num).map_err(|e| e.to_string())?;
        sheet1.write_number_with_format(r, 8, row.available_balance, &cell_num).map_err(|e| e.to_string())?;
        r += 1;
    }

    if !report.gp_rows.is_empty() {
        sheet1.write_string_with_format(r, 4, "GRAND TOTAL", &total_label).map_err(|e| e.to_string())?;
        sheet1.write_formula_with_format(r, 5, Formula::new(format!("=SUM(F5:F{})", r)), &total_num).map_err(|e| e.to_string())?;
        sheet1.write_formula_with_format(r, 6, Formula::new(format!("=SUM(G5:G{})", r)), &total_label).map_err(|e| e.to_string())?;
        sheet1.write_formula_with_format(r, 7, Formula::new(format!("=SUM(H5:H{})", r)), &total_num).map_err(|e| e.to_string())?;
        sheet1.write_formula_with_format(r, 8, Formula::new(format!("=SUM(I5:I{})", r)), &total_num).map_err(|e| e.to_string())?;
    }
    let w1 = [6.0, 28.0, 22.0, 36.0, 11.0, 18.0, 9.0, 18.0, 20.0];
    for (col, w) in w1.iter().enumerate() {
        sheet1.set_column_width(col as u16, *w).map_err(|e| e.to_string())?;
    }

    // Sheet 2: Head-Wise Summary
    let sheet2 = workbook.add_worksheet();
    sheet2.set_name("Head-Wise Summary").map_err(|e| e.to_string())?;
    sheet2.set_freeze_panes(3, 0).map_err(|e| e.to_string())?;
    sheet2
        .write_string_with_format(
            0,
            0,
            format!("WBJIT MGNREGS / MGNREGA — HEAD-WISE SUMMARY ({})", report.financial_year),
            &title_fmt,
        )
        .map_err(|e| e.to_string())?;
    let h2 = [
        "Head of Account",
        "GPs",
        "Allotments",
        "Net Allotted (₹)",
        "Bills",
        "Total Billed (₹)",
        "Available Balance (₹)",
    ];
    for (col, h) in h2.iter().enumerate() {
        sheet2.write_string_with_format(2, col as u16, *h, &header_fmt).map_err(|e| e.to_string())?;
    }
    let mut r2: u32 = 3;
    for row in &report.head_rows {
        sheet2.write_string_with_format(r2, 0, &row.hoa_accounting, &cell_text).map_err(|e| e.to_string())?;
        sheet2.write_number_with_format(r2, 1, row.gp_count as f64, &cell_text).map_err(|e| e.to_string())?;
        sheet2.write_number_with_format(r2, 2, row.allotment_count as f64, &cell_text).map_err(|e| e.to_string())?;
        sheet2.write_number_with_format(r2, 3, row.net_allotted, &cell_num).map_err(|e| e.to_string())?;
        sheet2.write_number_with_format(r2, 4, row.bill_count as f64, &cell_text).map_err(|e| e.to_string())?;
        sheet2.write_number_with_format(r2, 5, row.total_billed, &cell_num).map_err(|e| e.to_string())?;
        sheet2.write_number_with_format(r2, 6, row.available_balance, &cell_num).map_err(|e| e.to_string())?;
        r2 += 1;
    }
    for (col, w) in [28.0, 9.0, 12.0, 18.0, 9.0, 18.0, 20.0].iter().enumerate() {
        sheet2.set_column_width(col as u16, *w).map_err(|e| e.to_string())?;
    }

    // Sheet 3: Matched Bill Ledger
    let sheet3 = workbook.add_worksheet();
    sheet3.set_name("Bill Details").map_err(|e| e.to_string())?;
    sheet3.set_freeze_panes(3, 0).map_err(|e| e.to_string())?;
    sheet3
        .write_string_with_format(
            0,
            0,
            format!("WBJIT MGNREGS / MGNREGA — MATCHED BILL DETAILS ({})", report.financial_year),
            &title_fmt,
        )
        .map_err(|e| e.to_string())?;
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
    for (col, h) in h3.iter().enumerate() {
        sheet3.write_string_with_format(2, col as u16, *h, &header_fmt).map_err(|e| e.to_string())?;
    }
    for (r3, b) in (3_u32..).zip(report.bill_rows.iter()) {
        sheet3.write_string_with_format(r3, 0, &b.bill_no, &cell_text).map_err(|e| e.to_string())?;
        sheet3.write_string_with_format(r3, 1, &b.bill_date, &cell_text).map_err(|e| e.to_string())?;
        sheet3.write_string_with_format(r3, 2, &b.sanction_order_no, &cell_text).map_err(|e| e.to_string())?;
        sheet3.write_string_with_format(r3, 3, &b.hoa_accounting, &cell_text).map_err(|e| e.to_string())?;
        sheet3.write_string_with_format(r3, 4, &b.gp_name, &cell_text).map_err(|e| e.to_string())?;
        sheet3.write_string_with_format(r3, 5, &b.description, &cell_text).map_err(|e| e.to_string())?;
        sheet3.write_number_with_format(r3, 6, b.amount, &cell_num).map_err(|e| e.to_string())?;
        sheet3.write_string_with_format(r3, 7, &b.match_source, &cell_text).map_err(|e| e.to_string())?;
    }
    for (col, w) in [18.0, 12.0, 14.0, 28.0, 22.0, 48.0, 16.0, 16.0].iter().enumerate() {
        sheet3.set_column_width(col as u16, *w).map_err(|e| e.to_string())?;
    }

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
        for (col, value) in [
            (10, b.it_deduction),
            (11, b.cess_deduction),
            (12, b.cgst_deduction),
            (13, b.sgst_deduction),
            (14, b.sd_deduction),
            (15, b.by_transfer),
        ] {
            sheet
                .write_number_with_format(r, col, value, &cell_num)
                .map_err(|e| e.to_string())?;
        }
        sheet
            .write_string_with_format(r, 16, &b.by_transfer_details, &cell_text)
            .map_err(|e| e.to_string())?;
        sheet
            .write_number_with_format(r, 17, b.net_amount, &cell_num)
            .map_err(|e| e.to_string())?;
        for (col, txt) in [
            (18, &b.reference_no),
            (19, &b.tr_form_no),
            (20, &b.treasury_module),
            (21, &b.token_no),
            (22, &b.token_date),
            (23, &b.tv_no),
            (24, &b.tv_date),
            (25, &b.cheque_no),
            (26, &b.treasury_passed_date),
        ] {
            sheet
                .write_string_with_format(r, col, txt, &cell_text)
                .map_err(|e| e.to_string())?;
        }
        r += 1;
    }

    if !bills.is_empty() {
        sheet
            .write_string_with_format(r, 8, "TOTAL", &total_label)
            .map_err(|e| e.to_string())?;
        for col in 9_u16..16 {
            let column_letter = char::from(b'A' + col as u8);
            let formula = format!("=SUM({}5:{}{})", column_letter, column_letter, r);
            sheet
                .write_formula_with_format(r, col, Formula::new(formula), &total_num)
                .map_err(|e| e.to_string())?;
        }
        let net_formula = format!("=SUM(R5:R{})", r);
        sheet
            .write_formula_with_format(r, 17, Formula::new(net_formula), &total_num)
            .map_err(|e| e.to_string())?;
    }

    let widths = [
        6.0, 20.0, 12.0, 16.0, 22.0, 13.0, 28.0, 24.0, 13.0, 18.0, 14.0, 14.0, 14.0, 14.0,
        14.0, 16.0, 28.0, 18.0, 18.0, 10.0, 12.0, 12.0, 13.0, 14.0, 13.0, 14.0, 14.0,
    ];
    for (col, w) in widths.iter().enumerate() {
        sheet
            .set_column_width(col as u16, *w)
            .map_err(|e| e.to_string())?;
    }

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
/// - Date columns (`BILL DATE`, `SANCTION DATE`) stored as Excel dates formatted `dd"-"mm"-"yyyy`
/// - Amount columns (`FTO AMOUNT`, `BILL AMOUNT`) stored as plain numeric `0.00` (no commas or `₹`)
/// - All other fields stored in text mode (`@`)
pub fn export_vbgramg_bills_excel_bytes(bills: &[BillDetail]) -> Result<Vec<u8>, String> {
    use chrono::Datelike;

    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("BILL DATA").map_err(|e| e.to_string())?;
    sheet.set_freeze_panes(1, 0).map_err(|e| e.to_string())?;

    let header_fmt = Format::new()
        .set_bold()
        .set_font_size(11)
        .set_border(FormatBorder::Thin)
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_text_wrap()
        .set_num_format("@");

    let text_fmt = Format::new()
        .set_font_size(11)
        .set_border(FormatBorder::Thin)
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_text_wrap()
        .set_num_format("@");

    let date_fmt = Format::new()
        .set_font_size(11)
        .set_border(FormatBorder::Thin)
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_num_format(r#"dd"-"mm"-"yyyy"#);

    let curr_fmt = Format::new()
        .set_font_size(11)
        .set_border(FormatBorder::Thin)
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
        .set_num_format("0.00");

    let headers = [
        ("SL NO", 9.0),
        ("BILL NUMBER", 16.0),
        ("BILL DATE", 14.0),
        ("SANCTION NUMBER", 16.0),
        ("SANCTION DATE", 14.0),
        ("GP NAME", 18.0),
        ("HOA", 28.0),
        ("FTO NUMBER", 26.0),
        ("FTO AMOUNT", 16.0),
        ("STATUS", 14.0),
        ("BILL AMOUNT", 16.0),
        ("FILE PREPARATION STATUS", 22.0),
    ];
    for (col, (title, width)) in headers.iter().enumerate() {
        sheet
            .write_string_with_format(0, col as u16, *title, &header_fmt)
            .map_err(|e| e.to_string())?;
        sheet
            .set_column_width(col as u16, *width)
            .map_err(|e| e.to_string())?;
    }

    let mut ordered: Vec<&BillDetail> = bills.iter().collect();
    ordered.sort_by(|a, b| {
        let da = parse_naive_date_flex(&a.bill_date);
        let db = parse_naive_date_flex(&b.bill_date);
        da.cmp(&db)
            .then_with(|| a.sanction_order_no.cmp(&b.sanction_order_no))
            .then_with(|| a.bill_no.cmp(&b.bill_no))
    });

    let write_date_cell = |sheet: &mut rust_xlsxwriter::Worksheet,
                           r: u32,
                           c: u16,
                           raw: &str|
     -> Result<(), String> {
        if let Some(d) = parse_naive_date_flex(raw) {
            if let Ok(dt) = ExcelDateTime::from_ymd(d.year() as u16, d.month() as u8, d.day() as u8)
            {
                sheet
                    .write_datetime_with_format(r, c, &dt, &date_fmt)
                    .map_err(|e| e.to_string())?;
                return Ok(());
            }
        }
        sheet
            .write_string_with_format(r, c, raw, &text_fmt)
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
            sheet
                .write_string_with_format(r, 0, sl_no.to_string(), &text_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(r, 1, &b.bill_no, &text_fmt)
                .map_err(|e| e.to_string())?;
            write_date_cell(sheet, r, 2, &b.bill_date)?;
            sheet
                .write_string_with_format(r, 3, &b.sanction_order_no, &text_fmt)
                .map_err(|e| e.to_string())?;
            write_date_cell(sheet, r, 4, &b.sanction_date)?;
            sheet
                .write_string_with_format(r, 5, &gp_display, &text_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(r, 6, &b.hoa_accounting, &text_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(r, 7, "", &text_fmt)
                .map_err(|e| e.to_string())?;
            sheet.write_blank(r, 8, &curr_fmt).map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(r, 9, &status_display, &text_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_number_with_format(r, 10, b.total_amount, &curr_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(r, 11, &file_status_display, &text_fmt)
                .map_err(|e| e.to_string())?;
            r += 1;
            sl_no += 1;
        } else {
            for (fto_idx, fto) in b.ftos.iter().enumerate() {
                sheet
                    .write_string_with_format(r, 0, sl_no.to_string(), &text_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_string_with_format(r, 1, &b.bill_no, &text_fmt)
                    .map_err(|e| e.to_string())?;
                write_date_cell(sheet, r, 2, &b.bill_date)?;
                sheet
                    .write_string_with_format(r, 3, &b.sanction_order_no, &text_fmt)
                    .map_err(|e| e.to_string())?;
                write_date_cell(sheet, r, 4, &b.sanction_date)?;
                sheet
                    .write_string_with_format(r, 5, &gp_display, &text_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_string_with_format(r, 6, &b.hoa_accounting, &text_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_string_with_format(r, 7, &fto.fto_no, &text_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_number_with_format(r, 8, fto.fto_amount, &curr_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_string_with_format(r, 9, &status_display, &text_fmt)
                    .map_err(|e| e.to_string())?;
                if fto_idx == 0 {
                    sheet
                        .write_number_with_format(r, 10, b.total_amount, &curr_fmt)
                        .map_err(|e| e.to_string())?;
                } else {
                    sheet
                        .write_blank(r, 10, &curr_fmt)
                        .map_err(|e| e.to_string())?;
                }
                sheet
                    .write_string_with_format(r, 11, &file_status_display, &text_fmt)
                    .map_err(|e| e.to_string())?;
                r += 1;
                sl_no += 1;
            }
        }
    }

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
    let (title_fmt, subtitle_fmt, header_fmt, cell_text, _cell_num, total_label, _total_num) =
        make_styles();
    let plain_num_fmt = Format::new()
        .set_font_size(10)
        .set_border(FormatBorder::Thin)
        .set_align(FormatAlign::Right)
        .set_num_format("0.00");
    let total_plain_num = Format::new()
        .set_bold()
        .set_font_size(10)
        .set_background_color(Color::RGB(0xECFDF5))
        .set_border(FormatBorder::Thin)
        .set_align(FormatAlign::Right)
        .set_num_format("0.00");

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
    sheet.set_freeze_panes(4, 0).map_err(|e| e.to_string())?;

    let heading = if office_name.trim().is_empty() {
        req.title.clone()
    } else {
        format!("{} — {}", office_name.trim(), req.title)
    };
    sheet
        .write_string_with_format(0, 0, heading, &title_fmt)
        .map_err(|e| e.to_string())?;
    sheet
        .write_string_with_format(1, 0, &req.subtitle, &subtitle_fmt)
        .map_err(|e| e.to_string())?;

    for (col_idx, col) in req.columns.iter().enumerate() {
        sheet
            .write_string_with_format(3, col_idx as u16, &col.label, &header_fmt)
            .map_err(|e| e.to_string())?;
        let width = (col.width * 13.0).clamp(11.0, 38.0);
        sheet
            .set_column_width(col_idx as u16, width)
            .map_err(|e| e.to_string())?;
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

    let mut r: u32 = 4;
    for row in &req.rows {
        for (col_idx, col) in req.columns.iter().enumerate() {
            let val = row.get(col_idx).map(String::as_str).unwrap_or("");
            if col.align == "right" {
                if let Some(num) = try_parse_num(val) {
                    if val.trim().contains('.') {
                        sheet
                            .write_number_with_format(r, col_idx as u16, num, &plain_num_fmt)
                            .map_err(|e| e.to_string())?;
                    } else {
                        sheet
                            .write_number_with_format(r, col_idx as u16, num, &cell_text)
                            .map_err(|e| e.to_string())?;
                    }
                    continue;
                }
            }
            sheet
                .write_string_with_format(r, col_idx as u16, val, &cell_text)
                .map_err(|e| e.to_string())?;
        }
        r += 1;
    }

    if let Some(totals) = &req.totals {
        if !totals.is_empty() {
            for (col_idx, col) in req.columns.iter().enumerate() {
                let val = totals.get(col_idx).map(String::as_str).unwrap_or("");
                if col.align == "right" {
                    if let Some(num) = try_parse_num(val) {
                        if val.trim().contains('.') {
                            sheet
                                .write_number_with_format(r, col_idx as u16, num, &total_plain_num)
                                .map_err(|e| e.to_string())?;
                        } else {
                            sheet
                                .write_number_with_format(r, col_idx as u16, num, &total_label)
                                .map_err(|e| e.to_string())?;
                        }
                        continue;
                    }
                }
                sheet
                    .write_string_with_format(r, col_idx as u16, val, &total_label)
                    .map_err(|e| e.to_string())?;
            }
        }
    }

    workbook
        .save_to_buffer()
        .map_err(|e| format!("Failed generating Excel report: {}", e))
}
