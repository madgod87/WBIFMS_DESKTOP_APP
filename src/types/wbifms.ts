export type NavTab =
  | "overview"
  | "dashboard"
  | "allotments"
  | "bill-entry"
  | "bills"
  | "reports"
  | "hoa-master"
  | "eb02-scanner"
  | "vendors"
  | "settings";

export interface HoaMaster {
  hoa_accounting: string;
  hoa_wbifms_raw: string;
  description: string;
}

export type AllotmentType = "WBJIT" | "E-BILLING" | "";

export interface AllotmentRecord {
  allotment_key: string;
  wbifms_allotment_id: string;
  hoa_accounting: string;
  hoa_description: string;
  financial_year: string;
  allotment_date: string;
  memo_no: string;
  agency_name: string;
  remarks: string;
  allotment_type?: AllotmentType | string;
  allotted_amount: number;
  withdrawal: number;
  net_allotted: number;
  total_billed: number;
  remaining_balance: number;
  imported_at: string;
  has_pdf?: boolean;
  pdf_filename?: string;
  pdf_size_bytes?: number;
  pdf_uploaded_at?: string;
}

export interface UpdateAllotmentRequest {
  original_allotment_key: string;
  wbifms_allotment_id: string;
  hoa_accounting: string;
  hoa_description?: string;
  financial_year: string;
  allotment_date: string;
  memo_no: string;
  agency_name: string;
  remarks: string;
  allotment_type?: AllotmentType | string;
  allotted_amount: number;
  withdrawal: number;
}

export interface ManualAllotmentInput {
  wbifms_allotment_id: string;
  hoa_raw_or_accounting: string;
  hoa_description?: string;
  financial_year: string;
  allotment_date: string;
  memo_no: string;
  agency_name?: string;
  remarks?: string;
  allotment_type?: AllotmentType | string;
  allotted_amount: number;
  withdrawal: number;
}

export interface ParsedAllotmentRow {
  allotment_key: string;
  wbifms_allotment_id: string;
  hoa_wbifms_raw: string;
  hoa_accounting: string;
  financial_year: string;
  allotment_date: string;
  memo_no: string;
  agency_name: string;
  remarks?: string;
  allotment_type?: AllotmentType | string;
  allotted_amount: number;
  withdrawal: number;
}

export interface PdfParsePreview {
  detected_fy: string;
  records: ParsedAllotmentRow[];
  warnings: string[];
  raw_text_preview: string;
}

export interface AllotmentImportSummary {
  inserted_count: number;
  updated_count: number;
  unchanged_count: number;
  total_parsed: number;
  new_allotments: ParsedAllotmentRow[];
  warnings: string[];
}

export interface HoaClosingBalance {
  hoa_accounting: string;
  hoa_description: string;
  financial_year: string;
  allotment_count: number;
  total_allotted: number;
  total_withdrawal: number;
  total_net_allotted: number;
  total_expenditure: number;
  closing_balance: number;
}

export interface DashboardStats {
  financial_year: string;
  total_net_allotted: number;
  total_expenditure: number;
  total_closing_balance: number;
  total_bills: number;
  total_allotments: number;
  hoa_balances: HoaClosingBalance[];
}

export interface BeneficiaryInput {
  beneficiary_name: string;
  amount: number;
  grn_number: string;
  challan_no: string;
  challan_date: string;
}

export interface BeneficiaryRow extends BeneficiaryInput {
  id: number;
  bill_no: string;
}

export interface BillAllotmentChargeInput {
  allotment_key: string;
  amount_charged: number;
}

export interface BillAllotmentChargeRow {
  id: number;
  bill_no: string;
  allotment_key: string;
  wbifms_allotment_id: string;
  memo_no: string;
  allotment_date: string;
  amount_charged: number;
}

export type BillType = string;

export interface BillTypeConfig {
  code: string;
  display_name: string;
  entry_mode: "STANDARD" | "BENEFICIARY" | "EMD";
  active: boolean;
  template_source: string;
}

export interface BillFtoInput {
  fto_no: string;
  fto_amount: number;
  it_deduction?: number;
  cess_deduction?: number;
  cgst_deduction?: number;
  sgst_deduction?: number;
  sd_deduction?: number;
}

export interface BillFtoRow extends BillFtoInput {
  id: number;
  bill_id: number;
  it_deduction: number;
  cess_deduction: number;
  cgst_deduction: number;
  sgst_deduction: number;
  sd_deduction: number;
  net_amount: number;
}

export type BillStatus = "Prepared" | "Submitted" | "Passed";
export type FilePrepStatus = "Pending" | "Send Today" | "Done";
export type VbgramgBillType =
  | "Wage Bill"
  | "SSK Bill"
  | "Skilled Labour Bill"
  | "Materials Bill"
  | "Admin Bill";
export type DeductionMode = "BILL_WISE" | "FTO_WISE";

export interface BillByTransferInput {
  amount: number;
  transfer_to?: string;
}

export interface BillByTransferRow {
  id: number;
  bill_id: number;
  amount: number;
  transfer_to: string;
}

export interface CreateBillRequest {
  bill_no: string;
  bill_date: string;
  bill_type: BillType;
  sanction_order_no: string;
  sanction_date: string;
  hoa_accounting: string;
  financial_year: string;
  purpose_text: string;
  gp_name?: string;
  vbgramg_bill_type?: string;
  deduction_mode?: string;
  bill_status?: string;
  file_prep_status?: string;
  it_deduction: number;
  cess_deduction: number;
  cgst_deduction: number;
  sgst_deduction: number;
  sd_deduction: number;
  by_transfer?: number;
  by_transfers?: BillByTransferInput[];
  gross_amount_override?: number;
  beneficiaries: BeneficiaryInput[];
  ftos?: BillFtoInput[];
  allotment_charges: BillAllotmentChargeInput[];
  allow_overdraft: boolean;
}

export interface UpdateBillRequest {
  original_bill_id: number;
  bill: CreateBillRequest;
}

export interface BillSummary {
  bill_id: number;
  bill_no: string;
  bill_date: string;
  bill_type: BillType;
  sanction_order_no: string;
  sanction_date: string;
  hoa_accounting: string;
  hoa_description: string;
  financial_year: string;
  purpose_text: string;
  gp_name: string;
  vbgramg_bill_type: string;
  deduction_mode: string;
  bill_status: string;
  file_prep_status: string;
  bill_status_updated_at: string;
  file_prep_status_updated_at: string;
  total_amount: number;
  it_deduction: number;
  cess_deduction: number;
  cgst_deduction: number;
  sgst_deduction: number;
  sd_deduction: number;
  by_transfer?: number;
  by_transfer_details?: string;
  reference_no?: string;
  tr_form_no?: string;
  treasury_module?: string;
  token_no?: string;
  token_date?: string;
  tv_no?: string;
  tv_date?: string;
  cheque_no?: string;
  treasury_passed_date?: string;
  net_amount: number;
  beneficiary_count: number;
  fto_count: number;
  fto_numbers_csv: string;
  allotment_keys_csv: string;
  created_at: string;
}

export interface BillDetail {
  bill_id: number;
  bill_no: string;
  bill_date: string;
  bill_type: BillType;
  sanction_order_no: string;
  sanction_date: string;
  hoa_accounting: string;
  hoa_description: string;
  financial_year: string;
  purpose_text: string;
  gp_name: string;
  vbgramg_bill_type: string;
  deduction_mode: string;
  bill_status: string;
  file_prep_status: string;
  bill_status_updated_at: string;
  file_prep_status_updated_at: string;
  total_amount: number;
  it_deduction: number;
  cess_deduction: number;
  cgst_deduction: number;
  sgst_deduction: number;
  sd_deduction: number;
  by_transfer?: number;
  by_transfers?: BillByTransferRow[];
  reference_no?: string;
  tr_form_no?: string;
  treasury_module?: string;
  token_no?: string;
  token_date?: string;
  tv_no?: string;
  tv_date?: string;
  cheque_no?: string;
  treasury_passed_date?: string;
  gross_amount_override?: number;
  net_amount: number;
  total_amount_words: string;
  beneficiaries: BeneficiaryRow[];
  ftos: BillFtoRow[];
  allotment_charges: BillAllotmentChargeRow[];
  created_at: string;
}

export interface VbgramgFtoSyncSummary {
  matched_bills: number;
  added_bills: number;
  ftos_written: number;
  unmatched_db_bills: number;
  warnings: string[];
}

export interface BillAuditEvent {
  id: number;
  bill_id: number;
  bill_no: string;
  financial_year: string;
  action: string;
  actor: string;
  before: BillDetail | null;
  after: BillDetail | null;
  created_at: string;
  undone_at: string | null;
}

export interface AppSettings {
  output_base_dir: string;
  office_name: string;
  office_address: string;
  office_email: string;
  ddo_designation: string;
  signature_office_name: string;
  ddo_code: string;
  treasury_name: string;
  treasury_address: string;
  emblem_path: string;
  auto_backup_dir: string;
  download_dir?: string;
  backup_keep_count?: number;
  office_unit_name?: string;
  gp_names_csv?: string;
  typst_binary_path: string;
  default_fy: string;
}

export interface UndoStackItem {
  id: number;
  action_type: string;
  entity_type: string;
  entity_key: string;
  summary: string;
  created_at: string;
  step_number: number;
  can_undo: boolean;
}

export interface UndoListResponse {
  items: UndoStackItem[];
  max_steps: number;
}

export interface UndoExecuteResponse {
  undone: UndoStackItem;
  message: string;
  remaining: UndoStackItem[];
}

export interface GdrivePublicStatus {
  configured: boolean;
  connected: boolean;
  client_id: string;
  has_client_secret: boolean;
  scope: "drive.appdata" | "drive.file" | "drive.readonly" | string;
  auto_fetch_on_open: boolean;
  auto_backup_on_change: boolean;
  encrypt_cloud_backup: boolean;
  keep_snapshots: number;
  device_id: string;
  account_email: string;
  last_synced_at: string;
  last_synced_sha256: string;
  last_cloud_file_id: string;
  drive_folder_id: string;
  shared_folder_id: string;
}

export interface UpdateCheckResponse {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  platform: string;
  variant: "android" | "tauri" | "desktop" | string;
  asset_name: string;
  asset_size_bytes: number;
  download_url: string;
  release_url: string;
  published_at: string;
  release_notes: string;
}

export type UserRole = "admin" | "operator" | "viewer";
export type ModuleCode = "F1" | "F2" | "F3" | "F4" | "F5" | "F6" | "F7" | "F8" | "F9" | "F10";

export interface AuthUser {
  user_id: string;
  display_name: string;
  email?: string;
  role: UserRole;
  allowed_modules: ModuleCode[];
  effective_modules: ModuleCode[];
  active: boolean;
  created_at: string;
  updated_at: string;
  gdrive_client_id?: string;
  has_gdrive_client_secret?: boolean;
  gdrive_shared_folder_id?: string;
}

export interface AuthStatusResponse {
  needs_setup: boolean;
  authenticated: boolean;
  user?: AuthUser | null;
  user_count: number;
}

export interface GdriveCloudMeta {
  version: number;
  updated_at: string;
  device_id: string;
  file_id: string;
  filename: string;
  sha256: string;
  size_bytes: number;
  encrypted: boolean;
}

export interface GdriveSnapshotInfo {
  file_id: string;
  name: string;
  modified_time: string;
  size_bytes: number;
  encrypted: boolean;
}

export interface GdriveSyncCheckResponse {
  state:
    | "disabled"
    | "offline"
    | "no_remote"
    | "up_to_date"
    | "fetched"
    | "needs_password"
    | "conflict"
    | "error";
  message: string;
  remote_meta?: GdriveCloudMeta;
}

export interface SanctionPdfResult {
  bill_folder: string;
  pdf_path: string | null;
  json_path: string;
  typst_used: boolean;
  message: string;
}

export interface AccessImportSummary {
  hoas_added: number;
  bills_inserted: number;
  bills_updated: number;
  beneficiaries_inserted: number;
  warnings: string[];
}

export interface BatchBillImportSummary {
  bills_created: number;
  rows_processed: number;
  created_bill_nos: string[];
  warnings: string[];
}

export interface ExcelRowsParseResult {
  rows: BeneficiaryInput[];
  it_deduction: number;
  cess_deduction: number;
  cgst_deduction: number;
  sgst_deduction: number;
  sd_deduction: number;
}

export interface DatabaseStatus {
  db_path: string;
  last_backup_date: string;
  is_backed_up_today: boolean;
  auto_backup_dir: string;
}

export interface DatabaseRestoreSummary {
  hoas_count: number;
  allotments_count: number;
  bills_count: number;
  pdfs_restored?: number;
  message: string;
}

export interface DeleteAllDataResult {
  backup_path: string;
  message: string;
}

export interface EmdBeneficiaryReportRow {
  bill_no: string;
  bill_date: string;
  sanction_order_no: string;
  sanction_date: string;
  hoa_accounting: string;
  financial_year: string;
  beneficiary_name: string;
  grn_number: string;
  challan_no: string;
  challan_date: string;
  amount: number;
}

export interface PbaBeneficiaryReportRow {
  bill_no: string;
  bill_date: string;
  sanction_order_no: string;
  sanction_date: string;
  hoa_accounting: string;
  financial_year: string;
  purpose_text: string;
  beneficiary_name: string;
  amount: number;
}

export interface BillDeductionsReportRow {
  bill_id: number;
  bill_no: string;
  bill_date: string;
  bill_type: string;
  sanction_order_no: string;
  sanction_date: string;
  hoa_accounting: string;
  financial_year: string;
  purpose_text: string;
  gross_amount: number;
  it_deduction: number;
  cess_deduction: number;
  cgst_deduction: number;
  sgst_deduction: number;
  sd_deduction: number;
  net_amount: number;
}

export interface WbjitMgnregaGpRow {
  hoa_accounting: string;
  hoa_description: string;
  gp_name: string;
  agency_name: string;
  allotment_count: number;
  total_allotted: number;
  total_withdrawal: number;
  net_allotted: number;
  bill_count: number;
  total_billed: number;
  available_balance: number;
}

export interface WbjitMgnregaHeadRow {
  hoa_accounting: string;
  hoa_description: string;
  gp_count: number;
  allotment_count: number;
  net_allotted: number;
  bill_count: number;
  total_billed: number;
  available_balance: number;
}

export interface WbjitMgnregaBillRow {
  bill_no: string;
  bill_date: string;
  sanction_order_no: string;
  hoa_accounting: string;
  gp_name: string;
  description: string;
  amount: number;
  match_source: string;
}

export interface WbjitMgnregaReport {
  financial_year: string;
  gp_rows: WbjitMgnregaGpRow[];
  head_rows: WbjitMgnregaHeadRow[];
  bill_rows: WbjitMgnregaBillRow[];
  total_net_allotted: number;
  total_billed: number;
  total_available_balance: number;
}

export interface TypstStatus {
  installed: boolean;
  path: string;
  version: string;
}

export interface ReportPdfColumn {
  label: string;
  align?: "left" | "right" | "center";
  width?: number;
}

export type ReportPdfStyle = "modern" | "classic";

export interface ReportPdfRequest {
  filename_prefix: string;
  title: string;
  subtitle: string;
  landscape?: boolean;
  style?: ReportPdfStyle;
  columns: ReportPdfColumn[];
  rows: string[][];
  totals?: string[] | null;
}

export interface ReportExcelRequest {
  filename_prefix: string;
  sheet_name: string;
  title: string;
  subtitle: string;
  landscape?: boolean;
  columns: ReportPdfColumn[];
  rows: string[][];
  totals?: string[] | null;
}

export interface ReportKpiItem {
  label: string;
  value: string;
  sub?: string;
}

export interface ReportSectionData {
  sheet_name: string;
  title: string;
  subtitle?: string;
  columns: ReportPdfColumn[];
  rows: string[][];
  totals?: string[] | null;
}

export interface MultiSectionReportRequest {
  filename_prefix: string;
  title: string;
  subtitle: string;
  landscape?: boolean;
  style?: ReportPdfStyle;
  kpis?: ReportKpiItem[];
  sections: ReportSectionData[];
}

export interface VbgramgGpAllotmentExpRow {
  gp_name: string;
  others_allotted: number;
  others_expenditure: number;
  others_unspent: number;
  sc_allotted: number;
  sc_expenditure: number;
  sc_unspent: number;
  st_allotted: number;
  st_expenditure: number;
  st_unspent: number;
  total_allotted: number;
  total_expenditure: number;
  total_unspent: number;
  allotment_count: number;
  bill_count: number;
}

export interface VbgramgGpAllotmentItem {
  gp_name: string;
  category: string;
  allotment_key: string;
  wbifms_allotment_id: string;
  hoa_accounting: string;
  allotment_date: string;
  memo_no: string;
  agency_name: string;
  net_allotted: number;
}

export interface VbgramgGpBillItem {
  gp_name: string;
  category: string;
  bill_id: number;
  bill_no: string;
  bill_date: string;
  sanction_order_no: string;
  hoa_accounting: string;
  vbgramg_bill_type: string;
  bill_status: string;
  file_prep_status: string;
  fto_count: number;
  fto_numbers_csv: string;
  total_amount: number;
  net_amount: number;
}

export interface VbgramgGpAllotmentExpReport {
  financial_year: string;
  rows: VbgramgGpAllotmentExpRow[];
  totals: VbgramgGpAllotmentExpRow;
  drilldown_allotments: VbgramgGpAllotmentItem[];
  drilldown_bills: VbgramgGpBillItem[];
}

export interface VbgramgGpStatusRow {
  gp_name: string;
  fto_count: number;
  bill_count: number;
  total_bill_amount: number;
  submitted_bill_count: number;
  submitted_bill_amount: number;
  passed_bill_count: number;
  passed_bill_amount: number;
  fto_hard_copy_pending_count: number;
  fto_hard_copy_pending_amount: number;
  bill_hard_copy_pending_count: number;
  bill_hard_copy_pending_amount: number;
  bill_hard_copy_ready_count: number;
  bill_hard_copy_ready_amount: number;
  bill_send_today_count: number;
  bill_send_today_amount: number;
}

export interface VbgramgGpFtoItem {
  gp_name: string;
  bill_id: number;
  bill_no: string;
  bill_date: string;
  sanction_order_no: string;
  hoa_accounting: string;
  vbgramg_bill_type: string;
  bill_status: string;
  file_prep_status: string;
  fto_no: string;
  fto_amount: number;
  net_amount: number;
}

export interface Eb02ParsedBill {
  sl_no: number;
  raw_bill_no: string;
  numeric_bill_no: string;
  bill_date: string;
  reference_no: string;
  module: string;
  tr_form_no: string;
  token_no?: string;
  token_date?: string;
  tv_no?: string;
  tv_date?: string;
  cheque_no?: string;
  gross_amount: number;
  by_transfer: number;
  net_amount: number;
  hoa_raw: string;
  hoa_accounting: string;
  financial_year: string;
  already_exists: boolean;
  matched_bill_id?: number;
  matched_bill_no: string;
  matched_bill_type: string;
  mismatch_fields?: string[];
  suggested_bill_type: string;
  suggested_purpose: string;
  suggested_description: string;
  without_beneficiary: boolean;
  is_pba: boolean;
  is_pnrdiosms: boolean;
}

export interface Eb02PreviewResponse {
  period_from: string;
  period_to: string;
  detected_fy: string;
  total_parsed: number;
  already_existing_count: number;
  missing_count: number;
  mismatch_count?: number;
  expected_total_bills: number | null;
  rows: Eb02ParsedBill[];
  warnings: string[];
  raw_text_preview: string;
}

export interface Eb02CommitBillInput {
  raw_bill_no: string;
  bill_no: string;
  bill_date: string;
  financial_year: string;
  hoa_accounting: string;
  bill_type: string;
  purpose_text: string;
  description: string;
  gross_amount: number;
  by_transfer: number;
  without_beneficiary: boolean;
  reference_no: string;
  tr_form_no: string;
  module: string;
  token_no?: string;
  token_date?: string;
  tv_no?: string;
  tv_date?: string;
  cheque_no?: string;
}

export interface Eb02CommitSummary {
  inserted_count: number;
  skipped_existing_count: number;
  inserted_bill_nos: string[];
  errors: string[];
}

export interface Eb02ReconcileItem {
  bill_id: number;
  reference_no: string;
  tr_form_no: string;
  module: string;
  token_no: string;
  token_date: string;
  tv_no: string;
  tv_date: string;
  cheque_no: string;
  mark_passed: boolean;
}

export interface Eb02ReconcileSummary {
  updated_count: number;
  errors: string[];
}

export interface DashboardAttentionItem {
  key: string;
  label: string;
  count: number;
  amount: number;
  severity: "warning" | "info" | "danger" | string;
  target_tab: NavTab | string;
  hint: string;
  filter_ids?: string[];
}

export interface MonthlyTrendPoint {
  month: string;
  ym: string;
  allotted: number;
  billed: number;
}

export interface DashboardInsightsResponse {
  attention: DashboardAttentionItem[];
  monthly_trend: MonthlyTrendPoint[];
}

export interface GlobalSearchResult {
  kind: "bill" | "allotment" | "hoa" | "fto" | "beneficiary" | string;
  title: string;
  subtitle: string;
  financial_year: string;
  amount: number;
  target_tab: NavTab | string;
  target_id?: string;
  query_hint: string;
}

export interface AllotmentPdfMatchCandidate {
  allotment_key: string;
  wbifms_allotment_id: string;
  financial_year: string;
  hoa_accounting: string;
  allotment_date: string;
  allotted_amount: number;
  existing_memo_no: string;
  existing_remarks: string;
  already_has_pdf: boolean;
  date_diff_days: number;
  match_reason: string;
}

export interface AllotmentPdfNewAllotmentDraft {
  wbifms_allotment_id: string;
  hoa_accounting: string;
  financial_year: string;
  allotment_date: string;
  memo_no: string;
  agency_name: string;
  remarks: string;
  allotment_type: string;
  allotted_amount: number;
  extracted_amounts: number[];
}

export interface AllotmentPdfNewAllotmentCommit {
  filename: string;
  wbifms_allotment_id: string;
  hoa_accounting: string;
  financial_year: string;
  allotment_date: string;
  memo_no: string;
  agency_name: string;
  remarks: string;
  allotment_type: string;
  allotted_amount: number;
}

export interface AllotmentPdfAutoMatchFileResult {
  filename: string;
  size_bytes: number;
  status: "MATCHED" | "DDO_MISMATCH" | "NO_TEXT" | "UNMATCHED" | "ERROR" | string;
  ddo_matched: boolean;
  extracted_memo_no: string;
  extracted_remarks: string;
  extracted_dates: string[];
  extracted_hoas: string[];
  message: string;
  matches: AllotmentPdfMatchCandidate[];
  suggested_new_allotment?: AllotmentPdfNewAllotmentDraft | null;
  suggested_new_allotments?: AllotmentPdfNewAllotmentDraft[];
}

export interface AllotmentPdfAutoMatchPreviewResponse {
  configured_ddo_code: string;
  total_files_scanned: number;
  matched_files: number;
  total_row_links: number;
  ddo_mismatch_files: number;
  no_text_files: number;
  unmatched_files: number;
  files: AllotmentPdfAutoMatchFileResult[];
}

export interface AllotmentPdfAutoAttachLink {
  filename: string;
  allotment_key: string;
  fill_memo_no?: string;
  fill_remarks?: string;
}

export interface AllotmentPdfAutoAttachSummary {
  attached_count: number;
  skipped_existing_count: number;
  memo_filled_count: number;
  remarks_filled_count: number;
  created_allotments_count?: number;
  errors: string[];
}

export interface VbgramgGpStatusReport {
  financial_year: string;
  rows: VbgramgGpStatusRow[];
  totals: VbgramgGpStatusRow;
  drilldown_bills: VbgramgGpBillItem[];
  drilldown_ftos: VbgramgGpFtoItem[];
}
