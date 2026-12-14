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

async function requestJson<T>(url: string, init?: RequestInit): Promise<T> {
  const res = await fetch(url, init);
  if (!res.ok) {
    const errText = await res.text().catch(() => res.statusText);
    throw new Error(errText || `HTTP ${res.status}`);
  }
  if (res.status === 204) {
    return undefined as T;
  }
  return (await res.json()) as T;
}

async function downloadFile(url: string, fallbackName: string): Promise<string> {
  const res = await fetch(url);
  if (!res.ok) {
    const errText = await res.text().catch(() => res.statusText);
    throw new Error(errText || `HTTP ${res.status}`);
  }
  const disposition = res.headers.get("content-disposition") || "";
  const match = disposition.match(/filename="([^"]+)"/i);
  const filename = match?.[1] || fallbackName;

  const blob = await res.blob();
  const objUrl = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = objUrl;
  link.download = filename;
  document.body.appendChild(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(objUrl), 1000);
  return filename;
}

export const api = {
  healthCheck: () =>
    requestJson<{ status: string; version: string }>("/api/health"),

  getDashboardStats: (financialYear: string) =>
    requestJson<DashboardStats>(
      `/api/dashboard?fy=${encodeURIComponent(financialYear)}`
    ),

  listFinancialYears: () => requestJson<string[]>("/api/financial-years"),

  listHoas: () => requestJson<HoaMaster[]>("/api/hoas"),

  upsertHoa: (hoa: HoaMaster) =>
    requestJson<HoaMaster>("/api/hoas", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(hoa),
    }),

  deleteHoa: (hoaAccounting: string) =>
    requestJson<void>(`/api/hoas?hoa=${encodeURIComponent(hoaAccounting)}`, {
      method: "DELETE",
    }),

  sanitizeHoa: async (raw: string) => {
    const res = await requestJson<{ result: string }>("/api/utils/sanitize-hoa", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ value: raw }),
    });
    return res.result;
  },

  previewAllotmentFile: (file: File, overrideFy?: string) => {
    const form = new FormData();
    form.append("file", file);
    if (overrideFy?.trim()) {
      form.append("override_fy", overrideFy.trim());
    }
    return requestJson<PdfParsePreview>("/api/allotments/preview", {
      method: "POST",
      body: form,
    });
  },

  commitParsedAllotments: (records: ParsedAllotmentRow[], warnings: string[]) =>
    requestJson<AllotmentImportSummary>("/api/allotments/commit", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ records, warnings }),
    }),

  addManualAllotment: (input: ManualAllotmentInput) =>
    requestJson<AllotmentRecord>("/api/allotments/manual", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(input),
    }),

  listAllotments: (financialYear?: string, hoaAccounting?: string) => {
    const params = new URLSearchParams();
    if (financialYear) params.set("fy", financialYear);
    if (hoaAccounting) params.set("hoa", hoaAccounting);
    const qs = params.toString();
    return requestJson<AllotmentRecord[]>(`/api/allotments${qs ? `?${qs}` : ""}`);
  },

  createBill: (request: CreateBillRequest) =>
    requestJson<BillDetail>("/api/bills", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(request),
    }),

  listBills: (financialYear?: string) => {
    const qs = financialYear ? `?fy=${encodeURIComponent(financialYear)}` : "";
    return requestJson<BillSummary[]>(`/api/bills${qs}`);
  },

  getBillDetail: (billNo: string) =>
    requestJson<BillDetail>(
      `/api/bills/detail?bill_no=${encodeURIComponent(billNo)}`
    ),

  deleteBill: (billNo: string) =>
    requestJson<void>(`/api/bills?bill_no=${encodeURIComponent(billNo)}`, {
      method: "DELETE",
    }),

  generateSanctionPdf: (billNo: string) =>
    requestJson<SanctionPdfResult>(
      `/api/bills/sanction-pdf?bill_no=${encodeURIComponent(billNo)}`,
      { method: "POST" }
    ),

  downloadSanctionPdf: (billNo: string) =>
    downloadFile(
      `/api/bills/sanction-pdf?bill_no=${encodeURIComponent(billNo)}`,
      `Sanction_Order.pdf`
    ),

  openBillFolder: async (billNo: string) => {
    const res = await requestJson<{ folder: string }>(
      `/api/bills/open-folder?bill_no=${encodeURIComponent(billNo)}`,
      { method: "POST" }
    );
    return res.folder;
  },

  downloadClosingBalanceExcel: (financialYear: string) => {
    const safeFy = financialYear.replace(/[^0-9A-Za-z-]/g, "_");
    return downloadFile(
      `/api/export/closing-balance?fy=${encodeURIComponent(financialYear)}`,
      `Closing_Balance_${safeFy}.xlsx`
    );
  },

  downloadBillRegisterExcel: (financialYear: string) => {
    const safeFy = financialYear.replace(/[^0-9A-Za-z-]/g, "_");
    return downloadFile(
      `/api/export/bill-register?fy=${encodeURIComponent(financialYear)}`,
      `Bill_Register_${safeFy}.xlsx`
    );
  },

  getSettings: () => requestJson<AppSettings>("/api/settings"),

  saveSettings: (settings: AppSettings) =>
    requestJson<void>("/api/settings", {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(settings),
    }),

  getDatabasePath: async () => {
    const res = await requestJson<{ result: string }>("/api/database/path");
    return res.result;
  },

  downloadDatabaseBackup: () => {
    const stamp = new Date().toISOString().slice(0, 10);
    return downloadFile("/api/database/backup", `wbifms_backup_${stamp}.db`);
  },
};
