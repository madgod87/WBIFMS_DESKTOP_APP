import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AllotmentImportSummary,
  AllotmentRecord,
  AppSettings,
  BillDetail,
  BillSummary,
  CreateBillRequest,
  DashboardStats,
  HoaMaster,
  ManualAllotmentInput,
  ParsedAllotmentRow,
  PdfParsePreview,
  SanctionPdfResult,
} from "../types/wbifms";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export const api = {
  getDashboardStats: (financialYear: string) =>
    invoke<DashboardStats>("get_dashboard_stats", { financialYear }),

  listFinancialYears: () => invoke<string[]>("list_financial_years"),

  listHoas: () => invoke<HoaMaster[]>("list_hoas"),

  upsertHoa: (hoa: HoaMaster) => invoke<HoaMaster>("upsert_hoa", { hoa }),

  deleteHoa: (hoaAccounting: string) =>
    invoke<void>("delete_hoa", { hoaAccounting }),

  sanitizeHoa: (raw: string) => invoke<string>("sanitize_hoa_input", { raw }),

  previewAllotmentFile: (filePath: string, overrideFy?: string) =>
    invoke<PdfParsePreview>("preview_allotment_file", {
      filePath,
      overrideFy: overrideFy?.trim() ? overrideFy.trim() : null,
    }),

  commitParsedAllotments: (records: ParsedAllotmentRow[], warnings: string[]) =>
    invoke<AllotmentImportSummary>("commit_parsed_allotments", {
      records,
      warnings,
    }),

  addManualAllotment: (input: ManualAllotmentInput) =>
    invoke<AllotmentRecord>("add_manual_allotment", { input }),

  listAllotments: (financialYear?: string, hoaAccounting?: string) =>
    invoke<AllotmentRecord[]>("list_allotments", {
      financialYear: financialYear || null,
      hoaAccounting: hoaAccounting || null,
    }),

  createBill: (request: CreateBillRequest) =>
    invoke<BillDetail>("create_bill", { request }),

  listBills: (financialYear?: string) =>
    invoke<BillSummary[]>("list_bills", {
      financialYear: financialYear || null,
    }),

  getBillDetail: (billNo: string) =>
    invoke<BillDetail>("get_bill_detail", { billNo }),

  deleteBill: (billNo: string) => invoke<void>("delete_bill", { billNo }),

  generateSanctionPdf: (billNo: string) =>
    invoke<SanctionPdfResult>("generate_sanction_pdf", { billNo }),

  openBillFolder: (billNo: string) =>
    invoke<string>("open_bill_folder", { billNo }),

  exportClosingBalanceExcel: (financialYear: string, outputPath: string) =>
    invoke<string>("export_closing_balance_excel", {
      financialYear,
      outputPath,
    }),

  exportBillRegisterExcel: (financialYear: string, outputPath: string) =>
    invoke<string>("export_bill_register_excel", {
      financialYear,
      outputPath,
    }),

  getSettings: () => invoke<AppSettings>("get_settings"),

  saveSettings: (settings: AppSettings) =>
    invoke<void>("save_settings", { settings }),

  getDatabasePath: () => invoke<string>("get_database_path"),

  backupDatabase: (destPath: string) =>
    invoke<string>("backup_database", { destPath }),

  pickAllotmentFile: async (): Promise<string | null> => {
    const selected = await open({
      multiple: false,
      title: "Select WBIFMS ddoWiseAllotment.pdf or CSV",
      filters: [
        { name: "WBIFMS Allotment File", extensions: ["pdf", "csv"] },
      ],
    });
    return typeof selected === "string" ? selected : null;
  },

  pickFolder: async (title: string): Promise<string | null> => {
    const selected = await open({
      directory: true,
      multiple: false,
      title,
    });
    return typeof selected === "string" ? selected : null;
  },

  pickExecutable: async (title: string): Promise<string | null> => {
    const selected = await open({
      multiple: false,
      title,
      filters: [{ name: "Executable", extensions: ["exe", "bin"] }],
    });
    return typeof selected === "string" ? selected : null;
  },

  pickSaveExcelPath: async (defaultName: string): Promise<string | null> => {
    const selected = await save({
      title: "Save Excel Report",
      defaultPath: defaultName,
      filters: [{ name: "Excel Workbook", extensions: ["xlsx"] }],
    });
    return selected ?? null;
  },

  pickSaveDbPath: async (defaultName: string): Promise<string | null> => {
    const selected = await save({
      title: "Save SQLite Database Backup",
      defaultPath: defaultName,
      filters: [{ name: "SQLite Database", extensions: ["db"] }],
    });
    return selected ?? null;
  },
};
