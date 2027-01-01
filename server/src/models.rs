use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HoaMaster {
    pub hoa_accounting: String,
    pub hoa_wbifms_raw: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllotmentRecord {
    pub allotment_key: String,
    pub wbifms_allotment_id: String,
    pub hoa_accounting: String,
    pub hoa_description: String,
    pub financial_year: String,
    pub allotment_date: String,
    pub memo_no: String,
    #[serde(default)]
    pub agency_name: String,
    #[serde(default)]
    pub remarks: String,
    #[serde(default)]
    pub allotment_type: String,
    pub allotted_amount: f64,
    pub withdrawal: f64,
    pub net_allotted: f64,
    pub total_billed: f64,
    pub remaining_balance: f64,
    pub imported_at: String,
    #[serde(default)]
    pub has_pdf: bool,
    #[serde(default)]
    pub pdf_filename: String,
    #[serde(default)]
    pub pdf_size_bytes: i64,
    #[serde(default)]
    pub pdf_uploaded_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllotmentPdfMeta {
    pub allotment_key: String,
    pub original_filename: String,
    pub stored_filename: String,
    pub size_bytes: i64,
    pub uploaded_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateAllotmentRequest {
    pub original_allotment_key: String,
    pub wbifms_allotment_id: String,
    pub hoa_accounting: String,
    pub hoa_description: Option<String>,
    pub financial_year: String,
    pub allotment_date: String,
    pub memo_no: String,
    #[serde(default)]
    pub agency_name: String,
    #[serde(default)]
    pub remarks: String,
    #[serde(default)]
    pub allotment_type: String,
    pub allotted_amount: f64,
    pub withdrawal: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManualAllotmentInput {
    pub wbifms_allotment_id: String,
    pub hoa_raw_or_accounting: String,
    pub hoa_description: Option<String>,
    pub financial_year: String,
    pub allotment_date: String,
    pub memo_no: String,
    #[serde(default)]
    pub agency_name: String,
    #[serde(default)]
    pub remarks: String,
    #[serde(default)]
    pub allotment_type: String,
    pub allotted_amount: f64,
    pub withdrawal: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedAllotmentRow {
    pub allotment_key: String,
    pub wbifms_allotment_id: String,
    pub hoa_wbifms_raw: String,
    pub hoa_accounting: String,
    pub financial_year: String,
    pub allotment_date: String,
    pub memo_no: String,
    #[serde(default)]
    pub agency_name: String,
    #[serde(default)]
    pub remarks: String,
    #[serde(default)]
    pub allotment_type: String,
    pub allotted_amount: f64,
    pub withdrawal: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfParsePreview {
    pub detected_fy: String,
    pub records: Vec<ParsedAllotmentRow>,
    pub warnings: Vec<String>,
    pub raw_text_preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllotmentImportSummary {
    pub inserted_count: usize,
    pub updated_count: usize,
    pub unchanged_count: usize,
    pub total_parsed: usize,
    pub new_allotments: Vec<ParsedAllotmentRow>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HoaClosingBalance {
    pub hoa_accounting: String,
    pub hoa_description: String,
    pub financial_year: String,
    pub allotment_count: i64,
    pub total_allotted: f64,
    pub total_withdrawal: f64,
    pub total_net_allotted: f64,
    pub total_expenditure: f64,
    pub closing_balance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardStats {
    pub financial_year: String,
    pub total_net_allotted: f64,
    pub total_expenditure: f64,
    pub total_closing_balance: f64,
    pub total_bills: i64,
    pub total_allotments: i64,
    pub hoa_balances: Vec<HoaClosingBalance>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeneficiaryInput {
    pub beneficiary_name: String,
    pub amount: f64,
    pub grn_number: String,
    pub challan_no: String,
    pub challan_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeneficiaryRow {
    pub id: i64,
    pub bill_no: String,
    pub beneficiary_name: String,
    pub amount: f64,
    pub grn_number: String,
    pub challan_no: String,
    pub challan_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillAllotmentChargeInput {
    pub allotment_key: String,
    pub amount_charged: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillAllotmentChargeRow {
    pub id: i64,
    pub bill_no: String,
    pub allotment_key: String,
    pub wbifms_allotment_id: String,
    pub memo_no: String,
    pub allotment_date: String,
    pub amount_charged: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BillFtoInput {
    pub fto_no: String,
    pub fto_amount: f64,
    #[serde(default)]
    pub it_deduction: f64,
    #[serde(default)]
    pub cess_deduction: f64,
    #[serde(default)]
    pub cgst_deduction: f64,
    #[serde(default)]
    pub sgst_deduction: f64,
    #[serde(default)]
    pub sd_deduction: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BillFtoRow {
    pub id: i64,
    pub bill_id: i64,
    pub fto_no: String,
    pub fto_amount: f64,
    #[serde(default)]
    pub it_deduction: f64,
    #[serde(default)]
    pub cess_deduction: f64,
    #[serde(default)]
    pub cgst_deduction: f64,
    #[serde(default)]
    pub sgst_deduction: f64,
    #[serde(default)]
    pub sd_deduction: f64,
    #[serde(default)]
    pub net_amount: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BillByTransferInput {
    pub amount: f64,
    #[serde(default)]
    pub transfer_to: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillByTransferRow {
    pub id: i64,
    pub bill_id: i64,
    pub amount: f64,
    pub transfer_to: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreateBillRequest {
    pub bill_no: String,
    pub bill_date: String,
    pub bill_type: String, // "STANDARD", "BENEFICIARY", or "EMD"
    pub sanction_order_no: String,
    pub sanction_date: String,
    pub hoa_accounting: String,
    pub financial_year: String,
    pub purpose_text: String,
    #[serde(default)]
    pub gp_name: String,
    #[serde(default)]
    pub vbgramg_bill_type: String,
    #[serde(default)]
    pub deduction_mode: String,
    #[serde(default)]
    pub bill_status: String,
    #[serde(default)]
    pub file_prep_status: String,
    #[serde(default)]
    pub it_deduction: f64,
    #[serde(default)]
    pub cess_deduction: f64,
    #[serde(default)]
    pub cgst_deduction: f64,
    #[serde(default)]
    pub sgst_deduction: f64,
    #[serde(default)]
    pub sd_deduction: f64,
    #[serde(default)]
    pub by_transfer: f64,
    #[serde(default)]
    pub by_transfers: Vec<BillByTransferInput>,
    #[serde(default)]
    pub gross_amount_override: f64,
    pub beneficiaries: Vec<BeneficiaryInput>,
    #[serde(default)]
    pub ftos: Vec<BillFtoInput>,
    pub allotment_charges: Vec<BillAllotmentChargeInput>,
    pub allow_overdraft: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateBillRequest {
    pub original_bill_id: i64,
    pub bill: CreateBillRequest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillTypeConfig {
    pub code: String,
    pub display_name: String,
    pub entry_mode: String,
    pub active: bool,
    pub template_source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeactivateBillTypeRequest {
    pub replacement_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillSummary {
    pub bill_id: i64,
    pub bill_no: String,
    pub bill_date: String,
    pub bill_type: String,
    pub sanction_order_no: String,
    pub sanction_date: String,
    pub hoa_accounting: String,
    pub hoa_description: String,
    pub financial_year: String,
    pub purpose_text: String,
    #[serde(default)]
    pub gp_name: String,
    #[serde(default)]
    pub vbgramg_bill_type: String,
    #[serde(default)]
    pub deduction_mode: String,
    #[serde(default)]
    pub bill_status: String,
    #[serde(default)]
    pub file_prep_status: String,
    #[serde(default)]
    pub bill_status_updated_at: String,
    #[serde(default)]
    pub file_prep_status_updated_at: String,
    pub total_amount: f64,
    pub it_deduction: f64,
    pub cess_deduction: f64,
    pub cgst_deduction: f64,
    pub sgst_deduction: f64,
    pub sd_deduction: f64,
    #[serde(default)]
    pub by_transfer: f64,
    #[serde(default)]
    pub by_transfer_details: String,
    #[serde(default)]
    pub reference_no: String,
    #[serde(default)]
    pub tr_form_no: String,
    #[serde(default)]
    pub treasury_module: String,
    #[serde(default)]
    pub token_no: String,
    #[serde(default)]
    pub token_date: String,
    #[serde(default)]
    pub tv_no: String,
    #[serde(default)]
    pub tv_date: String,
    #[serde(default)]
    pub cheque_no: String,
    #[serde(default)]
    pub treasury_passed_date: String,
    pub net_amount: f64,
    pub beneficiary_count: i64,
    #[serde(default)]
    pub fto_count: i64,
    #[serde(default)]
    pub fto_numbers_csv: String,
    pub allotment_keys_csv: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillDetail {
    pub bill_id: i64,
    pub bill_no: String,
    pub bill_date: String,
    pub bill_type: String,
    pub sanction_order_no: String,
    pub sanction_date: String,
    pub hoa_accounting: String,
    pub hoa_description: String,
    pub financial_year: String,
    pub purpose_text: String,
    #[serde(default)]
    pub gp_name: String,
    #[serde(default)]
    pub vbgramg_bill_type: String,
    #[serde(default)]
    pub deduction_mode: String,
    #[serde(default)]
    pub bill_status: String,
    #[serde(default)]
    pub file_prep_status: String,
    #[serde(default)]
    pub bill_status_updated_at: String,
    #[serde(default)]
    pub file_prep_status_updated_at: String,
    pub total_amount: f64,
    pub it_deduction: f64,
    pub cess_deduction: f64,
    pub cgst_deduction: f64,
    pub sgst_deduction: f64,
    pub sd_deduction: f64,
    #[serde(default)]
    pub by_transfer: f64,
    #[serde(default)]
    pub by_transfers: Vec<BillByTransferRow>,
    #[serde(default)]
    pub reference_no: String,
    #[serde(default)]
    pub tr_form_no: String,
    #[serde(default)]
    pub treasury_module: String,
    #[serde(default)]
    pub token_no: String,
    #[serde(default)]
    pub token_date: String,
    #[serde(default)]
    pub tv_no: String,
    #[serde(default)]
    pub tv_date: String,
    #[serde(default)]
    pub cheque_no: String,
    #[serde(default)]
    pub treasury_passed_date: String,
    #[serde(default)]
    pub gross_amount_override: f64,
    pub net_amount: f64,
    pub total_amount_words: String,
    pub beneficiaries: Vec<BeneficiaryRow>,
    #[serde(default)]
    pub ftos: Vec<BillFtoRow>,
    pub allotment_charges: Vec<BillAllotmentChargeRow>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkUpdateBillStatusRequest {
    pub bill_ids: Vec<i64>,
    #[serde(default)]
    pub bill_status: Option<String>,
    #[serde(default)]
    pub file_prep_status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VbgramgFtoSyncSummary {
    pub matched_bills: usize,
    pub added_bills: usize,
    pub ftos_written: usize,
    pub unmatched_db_bills: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillAuditEvent {
    pub id: i64,
    pub bill_id: i64,
    pub bill_no: String,
    pub financial_year: String,
    pub action: String,
    pub actor: String,
    pub before: Option<BillDetail>,
    pub after: Option<BillDetail>,
    pub created_at: String,
    pub undone_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub output_base_dir: String,
    pub office_name: String,
    pub office_address: String,
    #[serde(default)]
    pub office_email: String,
    pub ddo_designation: String,
    #[serde(default)]
    pub signature_office_name: String,
    pub ddo_code: String,
    pub treasury_name: String,
    #[serde(default)]
    pub treasury_address: String,
    #[serde(default)]
    pub emblem_path: String,
    #[serde(default)]
    pub auto_backup_dir: String,
    #[serde(default)]
    pub download_dir: String,
    #[serde(default)]
    pub backup_keep_count: usize,
    #[serde(default)]
    pub office_unit_name: String,
    #[serde(default)]
    pub gp_names_csv: String,
    pub typst_binary_path: String,
    pub default_fy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SanctionPdfResult {
    pub bill_folder: String,
    pub pdf_path: Option<String>,
    pub json_path: String,
    pub typst_used: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessImportSummary {
    pub hoas_added: usize,
    pub bills_inserted: usize,
    pub bills_updated: usize,
    pub beneficiaries_inserted: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchBillImportSummary {
    pub bills_created: usize,
    pub rows_processed: usize,
    pub created_bill_nos: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExcelRowsParseResult {
    pub rows: Vec<BeneficiaryInput>,
    pub it_deduction: f64,
    pub cess_deduction: f64,
    pub cgst_deduction: f64,
    pub sgst_deduction: f64,
    pub sd_deduction: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseStatus {
    pub db_path: String,
    pub last_backup_date: String,
    pub is_backed_up_today: bool,
    pub auto_backup_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseRestoreSummary {
    pub hoas_count: i64,
    pub allotments_count: i64,
    pub bills_count: i64,
    #[serde(default)]
    pub pdfs_restored: usize,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteAllDataResult {
    pub backup_path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmdBeneficiaryReportRow {
    pub bill_no: String,
    pub bill_date: String,
    pub sanction_order_no: String,
    pub sanction_date: String,
    pub hoa_accounting: String,
    pub financial_year: String,
    pub beneficiary_name: String,
    pub grn_number: String,
    pub challan_no: String,
    pub challan_date: String,
    pub amount: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PbaBeneficiaryReportRow {
    pub bill_no: String,
    pub bill_date: String,
    pub sanction_order_no: String,
    pub sanction_date: String,
    pub hoa_accounting: String,
    pub financial_year: String,
    pub purpose_text: String,
    pub beneficiary_name: String,
    pub amount: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillDeductionsReportRow {
    pub bill_id: i64,
    pub bill_no: String,
    pub bill_date: String,
    pub bill_type: String,
    pub sanction_order_no: String,
    pub sanction_date: String,
    pub hoa_accounting: String,
    pub financial_year: String,
    pub purpose_text: String,
    pub gross_amount: f64,
    pub it_deduction: f64,
    pub cess_deduction: f64,
    pub cgst_deduction: f64,
    pub sgst_deduction: f64,
    pub sd_deduction: f64,
    pub net_amount: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WbjitMgnregaGpRow {
    pub hoa_accounting: String,
    pub hoa_description: String,
    pub gp_name: String,
    pub agency_name: String,
    pub allotment_count: usize,
    pub total_allotted: f64,
    pub total_withdrawal: f64,
    pub net_allotted: f64,
    pub bill_count: usize,
    pub total_billed: f64,
    pub available_balance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WbjitMgnregaHeadRow {
    pub hoa_accounting: String,
    pub hoa_description: String,
    pub gp_count: usize,
    pub allotment_count: usize,
    pub net_allotted: f64,
    pub bill_count: usize,
    pub total_billed: f64,
    pub available_balance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WbjitMgnregaBillRow {
    pub bill_no: String,
    pub bill_date: String,
    pub sanction_order_no: String,
    pub hoa_accounting: String,
    pub gp_name: String,
    pub description: String,
    pub amount: f64,
    pub match_source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WbjitMgnregaReport {
    pub financial_year: String,
    pub gp_rows: Vec<WbjitMgnregaGpRow>,
    pub head_rows: Vec<WbjitMgnregaHeadRow>,
    pub bill_rows: Vec<WbjitMgnregaBillRow>,
    pub total_net_allotted: f64,
    pub total_billed: f64,
    pub total_available_balance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TypstStatus {
    pub installed: bool,
    pub path: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssignAllotmentRequest {
    pub bill_ids: Vec<i64>,
    pub allotment_key: String,
    #[serde(default)]
    pub allow_overdraft: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportPdfColumn {
    pub label: String,
    #[serde(default)]
    pub align: String,
    #[serde(default = "default_col_width")]
    pub width: f64,
}

fn default_col_width() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportPdfRequest {
    pub filename_prefix: String,
    pub title: String,
    pub subtitle: String,
    #[serde(default)]
    pub landscape: bool,
    #[serde(default)]
    pub style: String,
    #[serde(default)]
    pub generated_by: String,
    pub columns: Vec<ReportPdfColumn>,
    pub rows: Vec<Vec<String>>,
    #[serde(default)]
    pub totals: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportExcelRequest {
    pub filename_prefix: String,
    pub sheet_name: String,
    pub title: String,
    pub subtitle: String,
    #[serde(default)]
    pub landscape: bool,
    pub columns: Vec<ReportPdfColumn>,
    pub rows: Vec<Vec<String>>,
    #[serde(default)]
    pub totals: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportKpiItem {
    pub label: String,
    pub value: String,
    #[serde(default)]
    pub sub: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportSectionData {
    pub sheet_name: String,
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    pub columns: Vec<ReportPdfColumn>,
    pub rows: Vec<Vec<String>>,
    #[serde(default)]
    pub totals: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiSectionReportRequest {
    pub filename_prefix: String,
    pub title: String,
    pub subtitle: String,
    #[serde(default)]
    pub landscape: bool,
    #[serde(default)]
    pub style: String,
    #[serde(default)]
    pub generated_by: String,
    #[serde(default)]
    pub kpis: Vec<ReportKpiItem>,
    pub sections: Vec<ReportSectionData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VbgramgGpAllotmentExpRow {
    pub gp_name: String,
    pub others_allotted: f64,
    pub others_expenditure: f64,
    pub others_unspent: f64,
    pub sc_allotted: f64,
    pub sc_expenditure: f64,
    pub sc_unspent: f64,
    pub st_allotted: f64,
    pub st_expenditure: f64,
    pub st_unspent: f64,
    pub total_allotted: f64,
    pub total_expenditure: f64,
    pub total_unspent: f64,
    pub allotment_count: usize,
    pub bill_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VbgramgGpAllotmentItem {
    pub gp_name: String,
    pub category: String,
    pub allotment_key: String,
    pub wbifms_allotment_id: String,
    pub hoa_accounting: String,
    pub allotment_date: String,
    pub memo_no: String,
    pub agency_name: String,
    pub net_allotted: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VbgramgGpBillItem {
    pub gp_name: String,
    pub category: String,
    pub bill_id: i64,
    pub bill_no: String,
    pub bill_date: String,
    pub sanction_order_no: String,
    pub hoa_accounting: String,
    pub vbgramg_bill_type: String,
    pub bill_status: String,
    pub file_prep_status: String,
    pub fto_count: usize,
    pub fto_numbers_csv: String,
    pub total_amount: f64,
    pub net_amount: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VbgramgGpAllotmentExpReport {
    pub financial_year: String,
    pub rows: Vec<VbgramgGpAllotmentExpRow>,
    pub totals: VbgramgGpAllotmentExpRow,
    pub drilldown_allotments: Vec<VbgramgGpAllotmentItem>,
    pub drilldown_bills: Vec<VbgramgGpBillItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VbgramgGpStatusRow {
    pub gp_name: String,
    pub fto_count: usize,
    pub bill_count: usize,
    pub total_bill_amount: f64,
    pub submitted_bill_count: usize,
    pub submitted_bill_amount: f64,
    pub passed_bill_count: usize,
    pub passed_bill_amount: f64,
    pub fto_hard_copy_pending_count: usize,
    pub fto_hard_copy_pending_amount: f64,
    pub bill_hard_copy_pending_count: usize,
    pub bill_hard_copy_pending_amount: f64,
    pub bill_hard_copy_ready_count: usize,
    pub bill_hard_copy_ready_amount: f64,
    pub bill_send_today_count: usize,
    pub bill_send_today_amount: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VbgramgGpFtoItem {
    pub gp_name: String,
    pub bill_id: i64,
    pub bill_no: String,
    pub bill_date: String,
    pub sanction_order_no: String,
    pub hoa_accounting: String,
    pub vbgramg_bill_type: String,
    pub bill_status: String,
    pub file_prep_status: String,
    pub fto_no: String,
    pub fto_amount: f64,
    pub net_amount: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VbgramgGpStatusReport {
    pub financial_year: String,
    pub rows: Vec<VbgramgGpStatusRow>,
    pub totals: VbgramgGpStatusRow,
    pub drilldown_bills: Vec<VbgramgGpBillItem>,
    pub drilldown_ftos: Vec<VbgramgGpFtoItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Eb02ParsedBill {
    pub sl_no: usize,
    pub raw_bill_no: String,
    pub numeric_bill_no: String,
    pub bill_date: String,
    pub reference_no: String,
    pub module: String,
    pub tr_form_no: String,
    #[serde(default)]
    pub token_no: String,
    #[serde(default)]
    pub token_date: String,
    #[serde(default)]
    pub tv_no: String,
    #[serde(default)]
    pub tv_date: String,
    #[serde(default)]
    pub cheque_no: String,
    pub gross_amount: f64,
    pub by_transfer: f64,
    pub net_amount: f64,
    pub hoa_raw: String,
    pub hoa_accounting: String,
    pub financial_year: String,
    pub already_exists: bool,
    #[serde(default)]
    pub matched_bill_id: i64,
    pub matched_bill_no: String,
    pub matched_bill_type: String,
    #[serde(default)]
    pub mismatch_fields: Vec<String>,
    pub suggested_bill_type: String,
    pub suggested_purpose: String,
    pub suggested_description: String,
    pub without_beneficiary: bool,
    pub is_pba: bool,
    pub is_pnrdiosms: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Eb02PreviewResponse {
    pub period_from: String,
    pub period_to: String,
    pub detected_fy: String,
    pub total_parsed: usize,
    pub already_existing_count: usize,
    pub missing_count: usize,
    #[serde(default)]
    pub mismatch_count: usize,
    pub expected_total_bills: Option<usize>,
    pub rows: Vec<Eb02ParsedBill>,
    pub warnings: Vec<String>,
    pub raw_text_preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Eb02CommitBillInput {
    #[serde(default)]
    pub raw_bill_no: String,
    pub bill_no: String,
    pub bill_date: String,
    pub financial_year: String,
    pub hoa_accounting: String,
    pub bill_type: String,
    #[serde(default)]
    pub purpose_text: String,
    #[serde(default)]
    pub description: String,
    pub gross_amount: f64,
    #[serde(default)]
    pub by_transfer: f64,
    #[serde(default)]
    pub without_beneficiary: bool,
    #[serde(default)]
    pub reference_no: String,
    #[serde(default)]
    pub tr_form_no: String,
    #[serde(default)]
    pub module: String,
    #[serde(default)]
    pub token_no: String,
    #[serde(default)]
    pub token_date: String,
    #[serde(default)]
    pub tv_no: String,
    #[serde(default)]
    pub tv_date: String,
    #[serde(default)]
    pub cheque_no: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Eb02CommitRequest {
    pub bills: Vec<Eb02CommitBillInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Eb02CommitSummary {
    pub inserted_count: usize,
    pub skipped_existing_count: usize,
    pub inserted_bill_nos: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Eb02ReconcileItem {
    pub bill_id: i64,
    #[serde(default)]
    pub reference_no: String,
    #[serde(default)]
    pub tr_form_no: String,
    #[serde(default)]
    pub module: String,
    #[serde(default)]
    pub token_no: String,
    #[serde(default)]
    pub token_date: String,
    #[serde(default)]
    pub tv_no: String,
    #[serde(default)]
    pub tv_date: String,
    #[serde(default)]
    pub cheque_no: String,
    #[serde(default)]
    pub mark_passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Eb02ReconcileRequest {
    pub items: Vec<Eb02ReconcileItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Eb02ReconcileSummary {
    pub updated_count: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardAttentionItem {
    pub key: String,
    pub label: String,
    pub count: usize,
    pub amount: f64,
    pub severity: String, // "warning" | "info" | "danger"
    pub target_tab: String,
    pub hint: String,
    #[serde(default)]
    pub filter_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlyTrendPoint {
    pub month: String, // e.g. "Apr 2026"
    pub ym: String,    // e.g. "2026-04"
    pub allotted: f64,
    pub billed: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardInsightsResponse {
    pub attention: Vec<DashboardAttentionItem>,
    pub monthly_trend: Vec<MonthlyTrendPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalSearchResult {
    pub kind: String, // "bill" | "allotment" | "hoa" | "fto" | "beneficiary"
    pub title: String,
    pub subtitle: String,
    pub financial_year: String,
    pub amount: f64,
    pub target_tab: String,
    #[serde(default)]
    pub target_id: String,
    pub query_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttentionResolutionRow {
    pub id: i64,
    pub category: String,
    pub entity_key: String,
    pub resolution: String,
    pub note: String,
    pub resolved_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertAttentionResolutionRequest {
    pub category: String,
    pub entity_key: String,
    pub resolution: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ManualTreasuryUpdateRequest {
    #[serde(default)]
    pub reference_no: String,
    #[serde(default)]
    pub tr_form_no: String,
    #[serde(default)]
    pub treasury_module: String,
    #[serde(default)]
    pub token_no: String,
    #[serde(default)]
    pub token_date: String,
    #[serde(default)]
    pub tv_no: String,
    #[serde(default)]
    pub tv_date: String,
    #[serde(default)]
    pub cheque_no: String,
    #[serde(default)]
    pub treasury_passed_date: String,
    #[serde(default)]
    pub mark_passed: bool,
}
