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
    pub allotted_amount: f64,
    pub withdrawal: f64,
    pub net_allotted: f64,
    pub total_billed: f64,
    pub remaining_balance: f64,
    pub imported_at: String,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillFtoInput {
    pub fto_no: String,
    pub fto_amount: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillFtoRow {
    pub id: i64,
    pub bill_id: i64,
    pub fto_no: String,
    pub fto_amount: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
