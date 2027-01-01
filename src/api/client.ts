import type {
  AccessImportSummary,
  AllotmentImportSummary,
  AllotmentRecord,
  AppSettings,
  BatchBillImportSummary,
  BeneficiaryInput,
  BillDetail,
  BillAuditEvent,
  BillDeductionsReportRow,
  BillSummary,
  BillTypeConfig,
  CreateBillRequest,
  DashboardStats,
  DatabaseRestoreSummary,
  DatabaseStatus,
  DeleteAllDataResult,
  AllotmentPdfAutoAttachLink,
  AllotmentPdfAutoAttachSummary,
  AllotmentPdfAutoMatchPreviewResponse,
  AllotmentPdfNewAllotmentCommit,
  DashboardInsightsResponse,
  Eb02CommitBillInput,
  Eb02CommitSummary,
  Eb02PreviewResponse,
  Eb02ReconcileItem,
  Eb02ReconcileSummary,
  GlobalSearchResult,
  EmdBeneficiaryReportRow,
  ExcelRowsParseResult,
  HoaClosingBalance,
  HoaMaster,
  ManualAllotmentInput,
  MultiSectionReportRequest,
  ParsedAllotmentRow,
  PbaBeneficiaryReportRow,
  PdfParsePreview,
  ReportExcelRequest,
  ReportPdfRequest,
  SanctionPdfResult,
  TypstStatus,
  UpdateAllotmentRequest,
  UndoExecuteResponse,
  UndoListResponse,
  GdrivePublicStatus,
  GdriveSnapshotInfo,
  GdriveSyncCheckResponse,
  AuthStatusResponse,
  AuthUser,
  ModuleCode,
  UserRole,
  VbgramgFtoSyncSummary,
  VbgramgGpAllotmentExpReport,
  VbgramgGpStatusReport,
  WbjitMgnregaReport,
  UpdateBillRequest,
} from "../types/wbifms";
import { getCachedDownloadDir, isAndroidNativeBridge, saveFileOnAndroid } from "../utils/tauri";

async function requestJson<T>(url: string, init?: RequestInit): Promise<T> {
  const res = await fetch(url, { credentials: "same-origin", ...init });
  if (res.status === 401 && !url.startsWith("/api/auth/")) {
    window.dispatchEvent(new CustomEvent("wbifms:unauthorized"));
  }
  if (!res.ok) {
    const errText = await res.text().catch(() => res.statusText);
    throw new Error(errText || `HTTP ${res.status}`);
  }
  if (res.status === 204) {
    return undefined as T;
  }
  return (await res.json()) as T;
}

async function downloadFile(
  url: string,
  fallbackName: string,
  init?: RequestInit
): Promise<string> {
  const res = await fetch(url, init);
  if (!res.ok) {
    const errText = await res.text().catch(() => res.statusText);
    throw new Error(errText || `HTTP ${res.status}`);
  }
  const disposition = res.headers.get("content-disposition") || "";
  const match = disposition.match(/filename="([^"]+)"/i);
  const filename = match?.[1] || fallbackName;

  const blob = await res.blob();

  // Android APK: WebView cannot download blob: URLs natively; save via MediaStore bridge.
  if (isAndroidNativeBridge()) {
    const isPdf =
      filename.toLowerCase().endsWith(".pdf") ||
      (blob.type || "").toLowerCase().includes("pdf");
    const savedAndroid = await saveFileOnAndroid(blob, filename, isPdf);
    if (savedAndroid) {
      return savedAndroid;
    }
  }

  // If the user configured a custom download folder, save directly there via local server.
  if (getCachedDownloadDir()) {
    try {
      const form = new FormData();
      form.append("filename", filename);
      form.append("file", blob, filename);
      const saveRes = await fetch("/api/downloads/save-file", {
        method: "POST",
        body: form,
      });
      if (saveRes.ok) {
        const saved = (await saveRes.json()) as {
          saved_path: string;
          filename: string;
        };
        window.dispatchEvent(
          new CustomEvent("wbifms:download-saved", { detail: saved })
        );
        return saved.saved_path || saved.filename || filename;
      }
    } catch {
      // Fall through to standard browser download if custom folder save fails.
    }
  }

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

function downloadPostedExcel(
  url: string,
  fallbackName: string,
  payload: unknown
): Promise<string> {
  return downloadFile(url, fallbackName, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
}

export const api = {
  healthCheck: () =>
    requestJson<{ status: string; version: string }>("/api/health"),

  getDashboardStats: (financialYear: string) =>
    requestJson<DashboardStats>(
      `/api/dashboard?fy=${encodeURIComponent(financialYear)}`
    ),

  listFinancialYears: () => requestJson<string[]>("/api/financial-years"),

  createFinancialYear: (financialYear: string) =>
    requestJson<string>("/api/financial-years", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ financial_year: financialYear }),
    }),

  updateFinancialYear: (oldFinancialYear: string, newFinancialYear: string) =>
    requestJson<string>("/api/financial-years", {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        old_financial_year: oldFinancialYear,
        new_financial_year: newFinancialYear,
      }),
    }),

  deleteFinancialYear: (financialYear: string) =>
    requestJson<void>(
      `/api/financial-years?fy=${encodeURIComponent(financialYear)}`,
      { method: "DELETE" }
    ),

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

  commitParsedAllotments: (
    records: ParsedAllotmentRow[],
    warnings: string[],
    insertOnly = false
  ) =>
    requestJson<AllotmentImportSummary>("/api/allotments/commit", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ records, warnings, insert_only: insertOnly }),
    }),

  addManualAllotment: (input: ManualAllotmentInput) =>
    requestJson<AllotmentRecord>("/api/allotments/manual", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(input),
    }),

  updateAllotment: (req: UpdateAllotmentRequest) =>
    requestJson<AllotmentRecord>("/api/allotments", {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(req),
    }),

  listAllotments: (financialYear?: string, hoaAccounting?: string) => {
    const params = new URLSearchParams();
    if (financialYear) params.set("fy", financialYear);
    if (hoaAccounting) params.set("hoa", hoaAccounting);
    const qs = params.toString();
    return requestJson<AllotmentRecord[]>(`/api/allotments${qs ? `?${qs}` : ""}`);
  },

  uploadAllotmentPdf: (allotmentKey: string, file: File) => {
    const form = new FormData();
    form.append("allotment_key", allotmentKey);
    form.append("file", file);
    return requestJson<AllotmentRecord>("/api/allotments/pdf", {
      method: "POST",
      body: form,
    });
  },

  getAllotmentPdfViewUrl: (allotmentKey: string, inline = true) =>
    `/api/allotments/pdf?allotment_key=${encodeURIComponent(allotmentKey)}&inline=${
      inline ? "1" : "0"
    }`,

  deleteAllotmentPdf: (allotmentKey: string) =>
    requestJson<AllotmentRecord>(
      `/api/allotments/pdf?allotment_key=${encodeURIComponent(allotmentKey)}`,
      { method: "DELETE" }
    ),

  createBill: (request: CreateBillRequest) =>
    requestJson<BillDetail>("/api/bills", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(request),
    }),

  updateBill: (request: UpdateBillRequest) =>
    requestJson<BillDetail>("/api/bills", {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(request),
    }),

  listBills: (financialYear?: string) => {
    const qs = financialYear ? `?fy=${encodeURIComponent(financialYear)}` : "";
    return requestJson<BillSummary[]>(`/api/bills${qs}`);
  },

  getBillDetail: (billId: number) =>
    requestJson<BillDetail>(
      `/api/bills/detail?bill_id=${encodeURIComponent(billId)}`
    ),

  getBillAuditHistory: (billId: number) =>
    requestJson<BillAuditEvent[]>(`/api/bills/${billId}/history`),

  undoBillAuditEvent: (billId: number, eventId: number) =>
    requestJson<BillDetail>(`/api/bills/${billId}/history/${eventId}/undo`, {
      method: "POST",
    }),

  deleteBill: (billId: number) =>
    requestJson<void>(`/api/bills?bill_id=${encodeURIComponent(billId)}`, {
      method: "DELETE",
    }),

  reassignBillTypes: (billIds: number[], expectedSourceCode: string, targetCode: string) =>
    requestJson<{ updated_count: number }>("/api/bills/reassign-type", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        bill_ids: billIds,
        expected_source_code: expectedSourceCode,
        target_code: targetCode,
      }),
    }),

  assignAllotmentToBills: (
    billIds: number[],
    allotmentKey: string,
    allowOverdraft = false
  ) =>
    requestJson<{ updated_count: number }>("/api/bills/assign-allotment", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        bill_ids: billIds,
        allotment_key: allotmentKey,
        allow_overdraft: allowOverdraft,
      }),
    }),

  bulkUpdateBillStatuses: (
    billIds: number[],
    billStatus?: string,
    filePrepStatus?: string
  ) =>
    requestJson<{ updated_count: number }>("/api/bills/bulk-status", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        bill_ids: billIds,
        bill_status: billStatus || null,
        file_prep_status: filePrepStatus || null,
      }),
    }),

  uploadVbgramgFtoExcel: (file: File, defaultFy?: string) => {
    const form = new FormData();
    form.append("file", file);
    if (defaultFy?.trim()) {
      form.append("default_fy", defaultFy.trim());
    }
    return requestJson<VbgramgFtoSyncSummary>("/api/bills/import-vbgramg-excel", {
      method: "POST",
      body: form,
    });
  },

  previewEb02Pdf: (file: File) => {
    const form = new FormData();
    form.append("file", file);
    return requestJson<Eb02PreviewResponse>("/api/bills/eb02/preview", {
      method: "POST",
      body: form,
    });
  },

  commitEb02Bills: (bills: Eb02CommitBillInput[]) =>
    requestJson<Eb02CommitSummary>("/api/bills/eb02/commit", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ bills }),
    }),

  reconcileEb02Bills: (items: Eb02ReconcileItem[]) =>
    requestJson<Eb02ReconcileSummary>("/api/bills/eb02/reconcile", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ items }),
    }),

  getDashboardInsights: (fy?: string) => {
    const qs = fy && fy !== "ALL" ? `?fy=${encodeURIComponent(fy)}` : "";
    return requestJson<DashboardInsightsResponse>(`/api/dashboard/insights${qs}`);
  },

  globalSearch: (q: string, fy?: string) => {
    const params = new URLSearchParams({ q });
    if (fy && fy !== "ALL") params.set("fy", fy);
    return requestJson<GlobalSearchResult[]>(`/api/search?${params.toString()}`);
  },

  previewAllotmentPdfAutoMatch: (files: File[], fy?: string) => {
    const form = new FormData();
    if (fy && fy !== "ALL") form.append("fy", fy);
    for (const f of files) {
      form.append("files", f, f.name);
    }
    return requestJson<AllotmentPdfAutoMatchPreviewResponse>(
      "/api/allotments/pdf/auto-match/preview",
      { method: "POST", body: form }
    );
  },

  commitAllotmentPdfAutoMatch: (
    files: File[],
    links: AllotmentPdfAutoAttachLink[],
    options: {
      overwriteExisting: boolean;
      fillBlankMemo: boolean;
      fillBlankRemarks: boolean;
      newAllotments?: AllotmentPdfNewAllotmentCommit[];
    }
  ) => {
    const form = new FormData();
    form.append("links", JSON.stringify(links));
    if (options.newAllotments && options.newAllotments.length > 0) {
      form.append("new_allotments", JSON.stringify(options.newAllotments));
    }
    form.append("overwrite_existing", options.overwriteExisting ? "true" : "false");
    form.append("fill_blank_memo", options.fillBlankMemo ? "true" : "false");
    form.append("fill_blank_remarks", options.fillBlankRemarks ? "true" : "false");
    for (const f of files) {
      form.append("files", f, f.name);
    }
    return requestJson<AllotmentPdfAutoAttachSummary>(
      "/api/allotments/pdf/auto-match/commit",
      { method: "POST", body: form }
    );
  },

  downloadAuditPack: (fy: string) => {
    const safe = fy === "ALL" ? "ALL_FY" : fy.replace(/\//g, "-");
    return downloadFile(
      `/api/export/audit-pack?fy=${encodeURIComponent(fy)}`,
      `WBIFMS_Audit_Pack_${safe}.zip`
    );
  },

  downloadVbgramgBillsExcel: (billIds: number[]) => {
    const stamp = new Date().toISOString().slice(0, 10);
    return downloadPostedExcel(
      "/api/export/vbgramg-bills",
      `VBGRAMG_Bills_${stamp}.xlsx`,
      { bill_ids: billIds }
    );
  },

  generateSanctionPdf: (billId: number) =>
    requestJson<SanctionPdfResult>(
      `/api/bills/sanction-pdf?bill_id=${encodeURIComponent(billId)}`,
      { method: "POST" }
    ),

  downloadSanctionPdf: (billId: number) =>
    downloadFile(
      `/api/bills/sanction-pdf?bill_id=${encodeURIComponent(billId)}`,
      `Sanction_Order.pdf`
    ),

  downloadBatchSanctionPdf: (billIds: number[]) =>
    downloadFile(
      "/api/bills/sanction-pdf/batch",
      `Sanction_Orders_Batch_${billIds.length}_Bills.pdf`,
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ bill_ids: billIds, inline: false }),
      }
    ),

  fetchBatchSanctionPdfBlob: async (billIds: number[]) => {
    const res = await fetch("/api/bills/sanction-pdf/batch", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ bill_ids: billIds, inline: true }),
    });
    if (!res.ok) {
      const msg = (await res.text()) || `HTTP ${res.status}`;
      throw new Error(msg);
    }
    return res.blob();
  },

  downloadClosingBalanceExcel: (financialYear: string) => {
    const safeFy = financialYear.replace(/[^0-9A-Za-z-]/g, "_");
    return downloadFile(
      `/api/export/closing-balance?fy=${encodeURIComponent(financialYear)}`,
      `Closing_Balance_${safeFy}.xlsx`
    );
  },

  downloadFilteredClosingBalanceExcel: (
    financialYear: string,
    hoaBalances: HoaClosingBalance[],
    allotments: AllotmentRecord[]
  ) => {
    const safeFy = financialYear.replace(/[^0-9A-Za-z-]/g, "_");
    return downloadPostedExcel(
      "/api/export/filtered/closing-balance",
      `Closing_Balance_${safeFy}_Filtered.xlsx`,
      { financial_year: financialYear, hoa_balances: hoaBalances, allotments }
    );
  },

  downloadBillRegisterExcel: (financialYear: string) => {
    const safeFy = financialYear.replace(/[^0-9A-Za-z-]/g, "_");
    return downloadFile(
      `/api/export/bill-register?fy=${encodeURIComponent(financialYear)}`,
      `Bill_Register_${safeFy}.xlsx`
    );
  },

  downloadFilteredBillRegisterExcel: (
    financialYear: string,
    bills: BillSummary[]
  ) => {
    const safeFy = financialYear.replace(/[^0-9A-Za-z-]/g, "_");
    return downloadPostedExcel(
      "/api/export/filtered/bill-register",
      `Bill_Register_${safeFy}_Filtered.xlsx`,
      { financial_year: financialYear, bills }
    );
  },

  getEmdBeneficiariesReport: (financialYear?: string) =>
    requestJson<EmdBeneficiaryReportRow[]>(
      `/api/reports/emd-beneficiaries?fy=${encodeURIComponent(financialYear || "ALL")}`
    ),

  getPbaBeneficiariesReport: (financialYear?: string) =>
    requestJson<PbaBeneficiaryReportRow[]>(
      `/api/reports/pba-beneficiaries?fy=${encodeURIComponent(financialYear || "ALL")}`
    ),

  getBillDeductionsReport: (financialYear?: string) =>
    requestJson<BillDeductionsReportRow[]>(
      `/api/reports/bill-deductions?fy=${encodeURIComponent(financialYear || "ALL")}`
    ),

  getWbjitMgnregaReport: (financialYear?: string) =>
    requestJson<WbjitMgnregaReport>(
      `/api/reports/wbjit-mgnrega?fy=${encodeURIComponent(financialYear || "ALL")}`
    ),

  getVbgramgGpAllotmentReport: (financialYear?: string) =>
    requestJson<VbgramgGpAllotmentExpReport>(
      `/api/reports/vbgramg-gp-allotment?fy=${encodeURIComponent(financialYear || "ALL")}`
    ),

  getVbgramgGpStatusReport: (financialYear?: string) =>
    requestJson<VbgramgGpStatusReport>(
      `/api/reports/vbgramg-gp-status?fy=${encodeURIComponent(financialYear || "ALL")}`
    ),

  downloadReportPdf: (req: ReportPdfRequest) => {
    const stamp = new Date().toISOString().slice(0, 10);
    const prefix = req.filename_prefix.replace(/[^0-9A-Za-z_-]/g, "_");
    return downloadPostedExcel(
      "/api/export/report-pdf",
      `${prefix}_${stamp}.pdf`,
      req
    );
  },

  downloadReportExcel: (req: ReportExcelRequest) => {
    const stamp = new Date().toISOString().slice(0, 10);
    const prefix = req.filename_prefix.replace(/[^0-9A-Za-z_-]/g, "_");
    return downloadPostedExcel(
      "/api/export/report-excel",
      `${prefix}_${stamp}.xlsx`,
      req
    );
  },

  downloadMultiSectionPdf: (req: MultiSectionReportRequest) => {
    const stamp = new Date().toISOString().slice(0, 10);
    const prefix = req.filename_prefix.replace(/[^0-9A-Za-z_-]/g, "_");
    return downloadPostedExcel(
      "/api/export/multi-section-pdf",
      `${prefix}_${stamp}.pdf`,
      req
    );
  },

  downloadMultiSheetExcel: (req: MultiSectionReportRequest) => {
    const stamp = new Date().toISOString().slice(0, 10);
    const prefix = req.filename_prefix.replace(/[^0-9A-Za-z_-]/g, "_");
    return downloadPostedExcel(
      "/api/export/multi-sheet-excel",
      `${prefix}_${stamp}.xlsx`,
      req
    );
  },

  downloadEmdBeneficiariesExcel: (financialYear: string) => {
    const safeFy = financialYear.replace(/[^0-9A-Za-z-]/g, "_");
    return downloadFile(
      `/api/export/emd-beneficiaries?fy=${encodeURIComponent(financialYear)}`,
      `EMD_Beneficiaries_Report_${safeFy}.xlsx`
    );
  },

  downloadFilteredEmdBeneficiariesExcel: (
    financialYear: string,
    rows: EmdBeneficiaryReportRow[]
  ) => {
    const safeFy = financialYear.replace(/[^0-9A-Za-z-]/g, "_");
    return downloadPostedExcel(
      "/api/export/filtered/emd-beneficiaries",
      `EMD_Beneficiaries_Report_${safeFy}_Filtered.xlsx`,
      { financial_year: financialYear, rows }
    );
  },

  downloadPbaBeneficiariesExcel: (financialYear: string) => {
    const safeFy = financialYear.replace(/[^0-9A-Za-z-]/g, "_");
    return downloadFile(
      `/api/export/pba-beneficiaries?fy=${encodeURIComponent(financialYear)}`,
      `PBA_Beneficiaries_Report_${safeFy}.xlsx`
    );
  },

  downloadFilteredPbaBeneficiariesExcel: (
    financialYear: string,
    rows: PbaBeneficiaryReportRow[]
  ) => {
    const safeFy = financialYear.replace(/[^0-9A-Za-z-]/g, "_");
    return downloadPostedExcel(
      "/api/export/filtered/pba-beneficiaries",
      `PBA_Beneficiaries_Report_${safeFy}_Filtered.xlsx`,
      { financial_year: financialYear, rows }
    );
  },

  downloadBillDeductionsExcel: (financialYear: string) => {
    const safeFy = financialYear.replace(/[^0-9A-Za-z-]/g, "_");
    return downloadFile(
      `/api/export/bill-deductions?fy=${encodeURIComponent(financialYear)}`,
      `Bill_Deductions_Report_${safeFy}.xlsx`
    );
  },

  downloadFilteredBillDeductionsExcel: (
    financialYear: string,
    rows: BillDeductionsReportRow[]
  ) => {
    const safeFy = financialYear.replace(/[^0-9A-Za-z-]/g, "_");
    return downloadPostedExcel(
      "/api/export/filtered/bill-deductions",
      `Bill_Deductions_Report_${safeFy}_Filtered.xlsx`,
      { financial_year: financialYear, rows }
    );
  },

  downloadWbjitMgnregaExcel: (financialYear: string) => {
    const safeFy = financialYear.replace(/[^0-9A-Za-z-]/g, "_");
    return downloadFile(
      `/api/export/wbjit-mgnrega?fy=${encodeURIComponent(financialYear)}`,
      `WBJIT_MGNREGA_Report_${safeFy}.xlsx`
    );
  },

  downloadFilteredWbjitMgnregaExcel: (report: WbjitMgnregaReport) => {
    const safeFy = report.financial_year.replace(/[^0-9A-Za-z-]/g, "_");
    return downloadPostedExcel(
      "/api/export/filtered/wbjit-mgnrega",
      `WBJIT_MGNREGA_Report_${safeFy}_Filtered.xlsx`,
      report
    );
  },

  getSettings: () => requestJson<AppSettings>("/api/settings"),

  getTypstStatus: () => requestJson<TypstStatus>("/api/settings/typst-status"),

  saveSettings: (settings: AppSettings) =>
    requestJson<void>("/api/settings", {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(settings),
    }),

  listBillTypes: () => requestJson<BillTypeConfig[]>("/api/bill-types"),

  saveBillType: (billType: BillTypeConfig) =>
    requestJson<{ bill_types: BillTypeConfig[]; validation_message: string }>("/api/bill-types", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(billType),
    }),

  previewBillType: async (code: string) => {
    const res = await fetch(`/api/bill-types/${encodeURIComponent(code)}/preview`);
    if (!res.ok) {
      const message = (await res.text()) || `Preview failed (${res.status})`;
      throw new Error(message);
    }
    return res.blob();
  },

  deactivateBillType: (code: string, replacementCode: string) =>
    requestJson<number>(`/api/bill-types/${encodeURIComponent(code)}/deactivate`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ replacement_code: replacementCode }),
    }),

  deleteBillType: (code: string) =>
    requestJson<void>(`/api/bill-types/${encodeURIComponent(code)}`, {
      method: "DELETE",
    }),

  uploadEmblem: async (file: File) => {
    const form = new FormData();
    form.append("file", file);
    const res = await requestJson<{ result: string }>("/api/settings/emblem", {
      method: "POST",
      body: form,
    });
    return res.result;
  },

  getDatabasePath: async () => {
    const res = await requestJson<{ result: string }>("/api/database/path");
    return res.result;
  },

  getDatabaseStatus: () => requestJson<DatabaseStatus>("/api/database/status"),

  downloadDatabaseBackup: () => {
    const stamp = new Date().toISOString().slice(0, 10);
    return downloadFile("/api/database/backup", `wbifms_backup_${stamp}.db`);
  },

  downloadFullBackupBundle: () => {
    const stamp = new Date().toISOString().slice(0, 10);
    return downloadFile(
      "/api/database/backup-bundle",
      `wbifms_full_backup_with_pdfs_${stamp}.zip`
    );
  },

  runAutoBackupNow: async () => {
    const res = await requestJson<{ result: string }>("/api/database/backup-now", {
      method: "POST",
    });
    return res.result;
  },

  restoreDatabase: (file: File) => {
    const form = new FormData();
    form.append("file", file);
    return requestJson<DatabaseRestoreSummary>("/api/database/restore", {
      method: "POST",
      body: form,
    });
  },

  deleteAllData: () =>
    requestJson<DeleteAllDataResult>("/api/database/delete-all", {
      method: "POST",
    }),

  importAccessCsvs: (
    tblBills: File,
    tblBeneficiaries: File,
    tblHoa?: File
  ) => {
    const form = new FormData();
    form.append("tbl_bills", tblBills);
    form.append("tbl_beneficiaries", tblBeneficiaries);
    if (tblHoa) {
      form.append("tbl_hoa", tblHoa);
    }
    return requestJson<AccessImportSummary>("/api/database/import-access", {
      method: "POST",
      body: form,
    });
  },

  importAccessFile: (file: File) => {
    const form = new FormData();
    form.append("file", file);
    return requestJson<AccessImportSummary>("/api/database/import-access-file", {
      method: "POST",
      body: form,
    });
  },

  uploadStandardBatchExcel: (file: File, defaultFy?: string, billType?: string) => {
    const form = new FormData();
    form.append("file", file);
    if (defaultFy?.trim()) {
      form.append("default_fy", defaultFy.trim());
    }
    if (billType?.trim()) {
      form.append("bill_type", billType.trim());
    }
    return requestJson<BatchBillImportSummary>("/api/bills/batch-excel", {
      method: "POST",
      body: form,
    });
  },

  uploadEmdExcelRows: (file: File) => {
    const form = new FormData();
    form.append("file", file);
    return requestJson<ExcelRowsParseResult>("/api/bills/parse-emd-excel", {
      method: "POST",
      body: form,
    });
  },

  uploadPbaExcelRows: (file: File) => {
    const form = new FormData();
    form.append("file", file);
    return requestJson<ExcelRowsParseResult>("/api/bills/parse-pba-excel", {
      method: "POST",
      body: form,
    });
  },

  downloadSampleStandardExcel: (billType?: string) => {
    const trimmed = billType?.trim();
    const qs = trimmed ? `?bill_type=${encodeURIComponent(trimmed)}` : "";
    const safeType = trimmed ? trimmed.replace(/[^0-9A-Za-z_-]/g, "_") : "Standard";
    const fallbackName =
      safeType.toUpperCase() === "STANDARD"
        ? "Sample_Standard_Batch_Bills.xlsx"
        : `Sample_${safeType}_Batch_Bills.xlsx`;
    return downloadFile(
      `/api/templates/excel/standard-batch${qs}`,
      fallbackName
    );
  },

  downloadSampleEmdExcel: () =>
    downloadFile("/api/templates/excel/emd-rows", "Sample_EMD_Agencies.xlsx"),

  downloadSamplePbaExcel: () =>
    downloadFile(
      "/api/templates/excel/pba-rows",
      "Sample_PBA_Beneficiaries.xlsx"
    ),

  updateBillTreasury: (
    billId: number,
    payload: {
      reference_no: string;
      tr_form_no: string;
      treasury_module: string;
      token_no: string;
      token_date: string;
      tv_no: string;
      tv_date: string;
      cheque_no: string;
      treasury_passed_date: string;
      mark_passed: boolean;
    }
  ) =>
    requestJson<BillDetail>(`/api/bills/${billId}/treasury`, {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    }),

  listAttentionResolutions: (category?: string) =>
    requestJson<
      Array<{
        id: number;
        category: string;
        entity_key: string;
        resolution: string;
        note: string;
        resolved_at: string;
      }>
    >(
      category
        ? `/api/attention-resolutions?category=${encodeURIComponent(category)}`
        : "/api/attention-resolutions"
    ),

  saveAttentionResolution: (payload: {
    category: string;
    entity_key: string;
    resolution: string;
    note?: string;
  }) =>
    requestJson<{
      id: number;
      category: string;
      entity_key: string;
      resolution: string;
      note: string;
      resolved_at: string;
    }>("/api/attention-resolutions", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    }),

  deleteAttentionResolution: (category: string, entityKey: string) =>
    requestJson<void>(
      `/api/attention-resolutions?category=${encodeURIComponent(category)}&entity_key=${encodeURIComponent(entityKey)}`,
      { method: "DELETE" }
    ),

  listUndo: () => requestJson<UndoListResponse>("/api/undo"),

  executeUndo: (id: number) =>
    requestJson<UndoExecuteResponse>(`/api/undo/${encodeURIComponent(String(id))}`, {
      method: "POST",
    }),

  openDownloadDir: () =>
    requestJson<{ opened: string }>("/api/settings/open-download-dir", {
      method: "POST",
    }),

  gdriveStatus: () => requestJson<GdrivePublicStatus>("/api/gdrive/status"),

  gdriveSaveConfig: (payload: {
    client_id: string;
    client_secret?: string;
    scope: string;
    auto_fetch_on_open: boolean;
    auto_backup_on_change: boolean;
    encrypt_cloud_backup: boolean;
    keep_snapshots: number;
    shared_folder_id?: string;
  }) =>
    requestJson<GdrivePublicStatus>("/api/gdrive/config", {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    }),

  gdriveAuthStart: (redirectUri: string) =>
    requestJson<{ auth_url: string; redirect_uri: string; state: string }>(
      "/api/gdrive/auth/start",
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ redirect_uri: redirectUri }),
      }
    ),

  gdriveAuthComplete: (codeOrUrl: string) =>
    requestJson<GdrivePublicStatus>("/api/gdrive/auth/complete", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ code_or_url: codeOrUrl }),
    }),

  gdriveDisconnect: () =>
    requestJson<GdrivePublicStatus>("/api/gdrive/disconnect", { method: "POST" }),

  gdriveListSnapshots: () =>
    requestJson<GdriveSnapshotInfo[]>("/api/gdrive/snapshots"),

  gdriveCheckOnOpen: () =>
    requestJson<GdriveSyncCheckResponse>("/api/gdrive/sync/check-on-open", {
      method: "POST",
    }),

  gdriveBackup: (password?: string) =>
    requestJson<{ meta: unknown; pruned_count: number; message: string }>(
      "/api/gdrive/backup",
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ password }),
      }
    ),

  gdriveRestore: (payload: {
    file_id?: string;
    encrypted?: boolean;
    password?: string;
  }) =>
    requestJson<DatabaseRestoreSummary>("/api/gdrive/restore", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    }),

  // Authentication & User Management (Admin only for /api/users*)
  authStatus: () => requestJson<AuthStatusResponse>("/api/auth/status"),

  authSetup: (payload: {
    user_id: string;
    display_name: string;
    email?: string;
    password: string;
  }) =>
    requestJson<{ user: AuthUser }>("/api/auth/setup", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    }),

  authLogin: (payload: { user_id: string; password: string }) =>
    requestJson<{ user: AuthUser }>("/api/auth/login", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    }),

  authLogout: () =>
    requestJson<{ ok: boolean }>("/api/auth/logout", { method: "POST" }),

  authMe: () => requestJson<AuthUser>("/api/auth/me"),

  listUsers: () => requestJson<AuthUser[]>("/api/users"),

  createUser: (payload: {
    user_id: string;
    display_name: string;
    email?: string;
    password: string;
    role: UserRole;
    allowed_modules: ModuleCode[];
    gdrive_client_id?: string;
    gdrive_client_secret?: string;
    gdrive_shared_folder_id?: string;
  }) =>
    requestJson<AuthUser>("/api/users", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    }),

  updateUser: (
    userId: string,
    payload: {
      display_name?: string;
      email?: string;
      role?: UserRole;
      allowed_modules?: ModuleCode[];
      active?: boolean;
      gdrive_client_id?: string;
      gdrive_client_secret?: string;
      gdrive_shared_folder_id?: string;
    }
  ) =>
    requestJson<AuthUser>(`/api/users/${encodeURIComponent(userId)}`, {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    }),

  changeUserPassword: (userId: string, newPassword: string) =>
    requestJson<{ ok: boolean }>(
      `/api/users/${encodeURIComponent(userId)}/password`,
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ new_password: newPassword }),
      }
    ),

  deleteUser: (userId: string) =>
    requestJson<void>(`/api/users/${encodeURIComponent(userId)}`, {
      method: "DELETE",
    }),

  checkForUpdate: (variant?: "android" | "tauri" | "desktop") =>
    requestJson<import("../types/wbifms").UpdateCheckResponse>(
      variant
        ? `/api/system/check-update?variant=${encodeURIComponent(variant)}`
        : "/api/system/check-update"
    ),
};
