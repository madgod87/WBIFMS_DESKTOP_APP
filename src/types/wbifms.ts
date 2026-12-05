export type NavTab =
  | "dashboard"
  | "allotments"
  | "bill-entry"
  | "bills"
  | "hoa-master"
  | "settings";

export interface HoaMaster {
  hoa_accounting: string;
  hoa_wbifms_raw: string;
  description: string;
}

export interface AllotmentRecord {
  allotment_key: string;
  wbifms_allotment_id: string;
  hoa_accounting: string;
  hoa_description: string;
  financial_year: string;
  allotment_date: string;
  memo_no: string;
  allotted_amount: number;
  withdrawal: number;
  net_allotted: number;
  total_billed: number;
  remaining_balance: number;
  imported_at: string;
}

export interface ManualAllotmentInput {
  wbifms_allotment_id: string;
  hoa_raw_or_accounting: string;
  hoa_description?: string;
  financial_year: string;
  allotment_date: string;
  memo_no: string;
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

export interface CreateBillRequest {
  bill_no: string;
  bill_date: string;
  bill_type: "STANDARD" | "EMD";
  sanction_order_no: string;
  sanction_date: string;
  hoa_accounting: string;
  financial_year: string;
  purpose_text: string;
  beneficiaries: BeneficiaryInput[];
  allotment_charges: BillAllotmentChargeInput[];
  allow_overdraft: boolean;
}

export interface BillSummary {
  bill_no: string;
  bill_date: string;
  bill_type: "STANDARD" | "EMD";
  sanction_order_no: string;
  sanction_date: string;
  hoa_accounting: string;
  hoa_description: string;
  financial_year: string;
  purpose_text: string;
  total_amount: number;
  beneficiary_count: number;
  allotment_keys_csv: string;
  created_at: string;
}

export interface BillDetail {
  bill_no: string;
  bill_date: string;
  bill_type: "STANDARD" | "EMD";
  sanction_order_no: string;
  sanction_date: string;
  hoa_accounting: string;
  hoa_description: string;
  financial_year: string;
  purpose_text: string;
  total_amount: number;
  total_amount_words: string;
  beneficiaries: BeneficiaryRow[];
  allotment_charges: BillAllotmentChargeRow[];
  created_at: string;
}

export interface AppSettings {
  output_base_dir: string;
  office_name: string;
  office_address: string;
  ddo_designation: string;
  ddo_code: string;
  treasury_name: string;
  typst_binary_path: string;
  default_fy: string;
}

export interface SanctionPdfResult {
  bill_folder: string;
  pdf_path: string | null;
  json_path: string;
  typst_used: boolean;
  message: string;
}
