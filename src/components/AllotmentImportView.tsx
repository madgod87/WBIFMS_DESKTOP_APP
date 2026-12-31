import React, { useEffect, useRef, useState } from "react";
import {
  FileUp,
  CheckCircle2,
  AlertTriangle,
  Plus,
  Terminal,
  UploadCloud,
  Pencil,
  Search,
  X,
  FileSpreadsheet,
  FileText,
  Printer,
  Trash2,
  Paperclip,
  Download,
  ExternalLink,
  History,
} from "lucide-react";
import { api } from "../api/client";
import type {
  AllotmentImportSummary,
  AllotmentRecord,
  PdfParsePreview,
  UpdateAllotmentRequest,
} from "../types/wbifms";
import {
  currentIndianFY,
  formatINR,
  sanitizeHoaClient,
  todayDDMMYYYY,
} from "../utils/format";
import {
  ColumnFilterInput,
  matchesAnyColumnFilter,
  matchesColumnFilter,
  MultiSortBar,
  PageSizeOption,
  paginateRows,
  type SortColumnOption,
  type SortRule,
  sortRowsMultiLayer,
  TablePagination,
} from "./TableControls";
import { AllotmentPdfAutoAttachModal } from "./AllotmentPdfAutoAttachModal";
import { AllotmentAuditHistoryModal } from "./AllotmentAuditHistoryModal";

interface AllotmentImportViewProps {
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onDataChanged: () => void;
  attentionFilter?: { key: string; label: string; ids: string[] } | null;
  onClearAttentionFilter?: () => void;
  focusAllotmentKey?: string | null;
  onClearFocusAllotment?: () => void;
}

export const AllotmentImportView: React.FC<AllotmentImportViewProps> = ({
  financialYear,
  onNotify,
  onDataChanged,
  attentionFilter,
  onClearAttentionFilter,
  focusAllotmentKey,
  onClearFocusAllotment,
}) => {
  const [overrideFy, setOverrideFy] = useState("");
  const [preview, setPreview] = useState<PdfParsePreview | null>(null);
  const [selectedFile, setSelectedFile] = useState<string>("");
  const [isWbjitExcel, setIsWbjitExcel] = useState(false);
  const [importSummary, setImportSummary] = useState<AllotmentImportSummary | null>(null);
  const [allotments, setAllotments] = useState<AllotmentRecord[]>([]);
  const [isDragging, setIsDragging] = useState(false);
  const [showRawText, setShowRawText] = useState(false);
  const [showManual, setShowManual] = useState(false);
  const [showAutoAttach, setShowAutoAttach] = useState(false);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  // Manual allotment form
  const [mId, setMId] = useState("");
  const [mType, setMType] = useState<"WBJIT" | "E-BILLING">("E-BILLING");
  const [mHoa, setMHoa] = useState("");
  const [mDesc, setMDesc] = useState("");
  const [mDate, setMDate] = useState(todayDDMMYYYY());
  const [mMemo, setMMemo] = useState("");
  const [mAgency, setMAgency] = useState("");
  const [mRemarks, setMRemarks] = useState("");
  const [mAmt, setMAmt] = useState("");
  const [mWd, setMWd] = useState("0");
  const [importAllotType, setImportAllotType] = useState<"WBJIT" | "E-BILLING">("E-BILLING");

  // Allotment Register search, column filters, pagination & editing
  const [search, setSearch] = useState("");
  const [colFilters, setColFilters] = useState({
    id: "",
    type: "",
    agency: "",
    hoa: "",
    date: "",
    net: "",
    billed: "",
    remaining: "",
    remarks: "",
  });
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<PageSizeOption>(50);
  const [sortRules, setSortRules] = useState<SortRule[]>([]);
  const [editingAllot, setEditingAllot] = useState<UpdateAllotmentRequest | null>(null);
  const [savingEdit, setSavingEdit] = useState(false);

  // Allotment PDF attachment & viewer modal
  const pdfAttachInputRef = useRef<HTMLInputElement | null>(null);
  const pdfIframeRef = useRef<HTMLIFrameElement | null>(null);
  const [pdfTargetKey, setPdfTargetKey] = useState<string | null>(null);
  const [uploadingPdfKey, setUploadingPdfKey] = useState<string | null>(null);
  const [viewingPdfAllot, setViewingPdfAllot] = useState<AllotmentRecord | null>(null);
  const [historyAllot, setHistoryAllot] = useState<AllotmentRecord | null>(null);

  const loadAllotments = async () => {
    try {
      const list = await api.listAllotments(financialYear);
      setAllotments(list);
    } catch (err) {
      onNotify(`Failed loading allotments: ${String(err)}`, "error");
    }
  };

  useEffect(() => {
    loadAllotments();
    setPage(1);
  }, [financialYear]);

  useEffect(() => {
    if (!focusAllotmentKey || allotments.length === 0) return;
    const match = allotments.find((a) => a.allotment_key === focusAllotmentKey);
    if (match) {
      openEditAllotment(match);
      onClearFocusAllotment?.();
    }
  }, [focusAllotmentKey, allotments]);

  const attentionKeySet = attentionFilter ? new Set(attentionFilter.ids) : null;
  const filteredAllotments = allotments.filter((a) => {
    if (attentionKeySet && !attentionKeySet.has(a.allotment_key)) return false;
    const q = search.trim().toLowerCase();
    const globalMatch =
      !q ||
      a.wbifms_allotment_id.toLowerCase().includes(q) ||
      (a.allotment_type || "").toLowerCase().includes(q) ||
      a.agency_name.toLowerCase().includes(q) ||
      a.hoa_accounting.toLowerCase().includes(q) ||
      (a.memo_no || "").toLowerCase().includes(q) ||
      (a.remarks || "").toLowerCase().includes(q);
    const typeNorm = (a.allotment_type || "").trim().toUpperCase();
    const typeFilterMatch =
      !colFilters.type ||
      (colFilters.type === "UNASSIGNED"
        ? typeNorm === ""
        : typeNorm === colFilters.type.toUpperCase());
    return (
      globalMatch &&
      typeFilterMatch &&
      matchesAnyColumnFilter([a.wbifms_allotment_id, a.memo_no], colFilters.id) &&
      matchesColumnFilter(a.agency_name, colFilters.agency) &&
      matchesColumnFilter(a.hoa_accounting, colFilters.hoa) &&
      matchesColumnFilter(a.allotment_date, colFilters.date) &&
      matchesColumnFilter(a.net_allotted, colFilters.net) &&
      matchesColumnFilter(a.total_billed, colFilters.billed) &&
      matchesColumnFilter(a.remaining_balance, colFilters.remaining) &&
      matchesColumnFilter(a.remarks, colFilters.remarks)
    );
  });

  const activeColFilterCount = Object.values(colFilters).filter((v) => v.trim() !== "").length;
  const hasActiveAllotFilters = search.trim() !== "" || activeColFilterCount > 0;

  const sortColumns: SortColumnOption<AllotmentRecord>[] = [
    { key: "id", label: "Allotment ID", type: "string", getValue: (r) => r.wbifms_allotment_id },
    { key: "type", label: "Allotment Type", type: "string", getValue: (r) => r.allotment_type || "" },
    { key: "agency", label: "Agency Name", type: "string", getValue: (r) => r.agency_name },
    { key: "hoa", label: "Head of Account", type: "string", getValue: (r) => r.hoa_accounting },
    { key: "date", label: "Date", type: "date", getValue: (r) => r.allotment_date },
    { key: "memo", label: "Memo", type: "string", getValue: (r) => r.memo_no },
    { key: "net", label: "Net Allotted", type: "number", getValue: (r) => r.net_allotted },
    { key: "billed", label: "Billed", type: "number", getValue: (r) => r.total_billed },
    { key: "remaining", label: "Remaining", type: "number", getValue: (r) => r.remaining_balance },
  ];
  const allSortedAllotments = sortRowsMultiLayer(allotments, sortRules, sortColumns);
  const sortedAllotments = sortRowsMultiLayer(filteredAllotments, sortRules, sortColumns);
  const { visibleRows: visibleAllotments } = paginateRows(sortedAllotments, page, pageSize);

  const handleAttachPdfClick = (allotmentKey: string) => {
    setPdfTargetKey(allotmentKey);
    pdfAttachInputRef.current?.click();
  };

  const handlePdfAttachSelected = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    const targetKey = pdfTargetKey;
    setPdfTargetKey(null);
    if (!file || !targetKey) return;
    setUploadingPdfKey(targetKey);
    try {
      const updated = await api.uploadAllotmentPdf(targetKey, file);
      setAllotments((prev) =>
        prev.map((a) => (a.allotment_key === targetKey ? updated : a))
      );
      onNotify(
        `Attached PDF "${updated.pdf_filename || file.name}" to allotment ${updated.wbifms_allotment_id}.`,
        "success"
      );
    } catch (err) {
      onNotify(`Failed attaching PDF: ${String(err)}`, "error");
    } finally {
      setUploadingPdfKey(null);
    }
  };

  const handleDeleteAllotmentPdf = async (a: AllotmentRecord) => {
    if (!window.confirm(`Remove attached PDF for allotment ${a.wbifms_allotment_id}?`)) {
      return;
    }
    try {
      const updated = await api.deleteAllotmentPdf(a.allotment_key);
      setAllotments((prev) =>
        prev.map((row) => (row.allotment_key === a.allotment_key ? updated : row))
      );
      if (viewingPdfAllot?.allotment_key === a.allotment_key) {
        setViewingPdfAllot(null);
      }
      onNotify(`Removed PDF from allotment ${a.wbifms_allotment_id}.`, "info");
    } catch (err) {
      onNotify(`Failed deleting PDF: ${String(err)}`, "error");
    }
  };

  const handleExportAllotmentsExcel = async (rowsToExport: AllotmentRecord[], isFiltered: boolean) => {
    try {
      const fmtNum = (n: number) =>
        new Intl.NumberFormat("en-IN", { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(n || 0);
      const totAllotted = rowsToExport.reduce((s, r) => s + r.allotted_amount, 0);
      const totWd = rowsToExport.reduce((s, r) => s + r.withdrawal, 0);
      const totNet = rowsToExport.reduce((s, r) => s + r.net_allotted, 0);
      const totBilled = rowsToExport.reduce((s, r) => s + r.total_billed, 0);
      const totRem = rowsToExport.reduce((s, r) => s + r.remaining_balance, 0);
      const saved = await api.downloadReportExcel({
        filename_prefix: `Allotment_Register_${financialYear}${isFiltered ? "_Filtered" : ""}`,
        sheet_name: "Allotment Register",
        title: "WBIFMS / WBJIT Allotment Register Report",
        subtitle: `Financial Year: ${financialYear === "ALL" ? "All FYs" : financialYear}${
          isFiltered ? ` | Filtered (${rowsToExport.length} of ${allotments.length} records)` : ` | Total Records: ${rowsToExport.length}`
        }`,
        columns: [
          { label: "Sl.", align: "right", width: 0.6 },
          { label: "Allotment / Sanction ID", align: "left", width: 2.2 },
          { label: "Type", align: "center", width: 1.1 },
          { label: "Agency Name", align: "left", width: 2.3 },
          { label: "Head of Account", align: "left", width: 2.4 },
          { label: "FY", align: "center", width: 1.0 },
          { label: "Date", align: "center", width: 1.0 },
          { label: "Memo No", align: "left", width: 1.5 },
          { label: "Allotted (Rs.)", align: "right", width: 1.35 },
          { label: "Withdrawal (Rs.)", align: "right", width: 1.35 },
          { label: "Net Allotted (Rs.)", align: "right", width: 1.35 },
          { label: "Billed (Rs.)", align: "right", width: 1.3 },
          { label: "Remaining (Rs.)", align: "right", width: 1.35 },
          { label: "Remarks", align: "left", width: 2.8 },
          { label: "Attached PDF", align: "left", width: 2.2 },
        ],
        rows: rowsToExport.map((r, i) => [
          String(i + 1),
          r.wbifms_allotment_id,
          r.allotment_type || "",
          r.agency_name || "",
          r.hoa_accounting,
          r.financial_year,
          r.allotment_date,
          r.memo_no || "",
          fmtNum(r.allotted_amount),
          fmtNum(r.withdrawal),
          fmtNum(r.net_allotted),
          fmtNum(r.total_billed),
          fmtNum(r.remaining_balance),
          r.remarks || "",
          r.has_pdf ? r.pdf_filename || "Yes" : "",
        ]),
        totals: [
          "",
          "TOTAL",
          "",
          "",
          "",
          "",
          "",
          `${rowsToExport.length} Allots`,
          fmtNum(totAllotted),
          fmtNum(totWd),
          fmtNum(totNet),
          fmtNum(totBilled),
          fmtNum(totRem),
          "",
          `${rowsToExport.filter((r) => r.has_pdf).length} PDF(s)`,
        ],
      });
      onNotify(`Downloaded Excel: ${saved}`, "success");
    } catch (err) {
      onNotify(`Allotment Excel export failed: ${String(err)}`, "error");
    }
  };

  const handleExportAllotmentsPdf = async (rowsToExport: AllotmentRecord[], isFiltered: boolean) => {
    try {
      const fmtNum = (n: number) =>
        new Intl.NumberFormat("en-IN", { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(n || 0);
      const totNet = rowsToExport.reduce((s, r) => s + r.net_allotted, 0);
      const totBilled = rowsToExport.reduce((s, r) => s + r.total_billed, 0);
      const totRem = rowsToExport.reduce((s, r) => s + r.remaining_balance, 0);
      const saved = await api.downloadReportPdf({
        filename_prefix: `Allotment_Register_${financialYear}${isFiltered ? "_Filtered" : ""}`,
        title: "WBIFMS / WBJIT Allotment Register Report",
        subtitle: `Financial Year: ${financialYear === "ALL" ? "All FYs" : financialYear}${
          isFiltered ? ` | Filtered (${rowsToExport.length} of ${allotments.length} records)` : ` | Total Records: ${rowsToExport.length}`
        }`,
        landscape: true,
        columns: [
          { label: "Sl.", align: "right", width: 0.45 },
          { label: "Allotment / Sanction ID", align: "left", width: 2.15 },
          { label: "Type", align: "center", width: 0.9 },
          { label: "Agency Name", align: "left", width: 1.65 },
          { label: "Head of Account", align: "left", width: 2.25 },
          { label: "Date", align: "center", width: 0.85 },
          { label: "Memo", align: "left", width: 0.9 },
          { label: "Net Allotted (Rs.)", align: "right", width: 1.45 },
          { label: "Billed (Rs.)", align: "right", width: 1.15 },
          { label: "Remaining (Rs.)", align: "right", width: 1.45 },
          { label: "Remarks", align: "left", width: 1.8 },
        ],
        rows: rowsToExport.map((r, i) => [
          String(i + 1),
          r.wbifms_allotment_id,
          r.allotment_type || "",
          r.agency_name || "",
          r.hoa_accounting,
          r.allotment_date,
          r.memo_no || "",
          fmtNum(r.net_allotted),
          fmtNum(r.total_billed),
          fmtNum(r.remaining_balance),
          r.remarks || "",
        ]),
        totals: [
          "",
          "TOTAL",
          "",
          "",
          "",
          "",
          `${rowsToExport.length} Allots`,
          fmtNum(totNet),
          fmtNum(totBilled),
          fmtNum(totRem),
          "",
        ],
      });
      onNotify(`Downloaded PDF: ${saved}`, "success");
    } catch (err) {
      onNotify(`Allotment PDF export failed: ${String(err)}`, "error");
    }
  };

  const [editingTotalBilled, setEditingTotalBilled] = useState(0);

  const openEditAllotment = (a: AllotmentRecord) => {
    setEditingTotalBilled(a.total_billed);
    setEditingAllot({
      original_allotment_key: a.allotment_key,
      wbifms_allotment_id: a.wbifms_allotment_id,
      hoa_accounting: a.hoa_accounting,
      hoa_description: a.hoa_description,
      financial_year: a.financial_year,
      allotment_date: a.allotment_date,
      memo_no: a.memo_no,
      agency_name: a.agency_name,
      remarks: a.remarks || "",
      allotment_type: a.allotment_type || "",
      allotted_amount: a.allotted_amount,
      withdrawal: a.withdrawal,
    });
  };

  const projectedNetAllotted = editingAllot
    ? Math.round((editingAllot.allotted_amount - editingAllot.withdrawal) * 100) / 100
    : 0;
  const projectedRemainingBalance = editingAllot
    ? Math.round((projectedNetAllotted - editingTotalBilled) * 100) / 100
    : 0;

  const handleSaveAllotmentEdit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!editingAllot) return;
    if (projectedRemainingBalance < 0) {
      const ok = window.confirm(
        `This change leaves Net Allotted (${formatINR(projectedNetAllotted)}) below already billed amount (${formatINR(editingTotalBilled)}), making Remaining Balance ${formatINR(projectedRemainingBalance)}. Save anyway?`
      );
      if (!ok) return;
    }
    setSavingEdit(true);
    try {
      const updated = await api.updateAllotment(editingAllot);
      setEditingAllot(null);
      onNotify(`Updated allotment '${updated.wbifms_allotment_id}'.`, "success");
      await loadAllotments();
      onDataChanged();
    } catch (err) {
      onNotify(`Allotment update failed: ${String(err)}`, "error");
    } finally {
      setSavingEdit(false);
    }
  };

  const handleParseFile = async (file: File) => {
    setSelectedFile(file.name);
    const isExcel = /\.(xlsx?|xlsm|ods)$/i.test(file.name);
    setIsWbjitExcel(isExcel);
    setImportAllotType(isExcel ? "WBJIT" : "E-BILLING");
    setImportSummary(null);
    try {
      const res = await api.previewAllotmentFile(file, overrideFy);
      setPreview(res);
      if (res.records.length > 0) {
        onNotify(
          `Parsed ${res.records.length} allotment row(s) from file. Review and click Commit.`,
          "info"
        );
      } else {
        onNotify(
          "No rows auto-matched. Open Raw Text Preview to inspect extraction order.",
          "error"
        );
      }
    } catch (err) {
      onNotify(`Parse error: ${String(err)}`, "error");
    }
  };

  const handlePickFile = () => {
    fileInputRef.current?.click();
  };

  const handleFileInputChange = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (file) {
      await handleParseFile(file);
    }
    e.target.value = "";
  };

  const handleDragOver = (e: React.DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setIsDragging(true);
  };

  const handleDragLeave = (e: React.DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setIsDragging(false);
  };

  const handleDrop = async (e: React.DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setIsDragging(false);
    const file = e.dataTransfer.files?.[0];
    if (file) {
      await handleParseFile(file);
    }
  };

  const handleCommitImport = async () => {
    if (!preview || preview.records.length === 0) return;
    try {
      const taggedRecords = preview.records.map((r) => ({
        ...r,
        allotment_type: importAllotType,
      }));
      const summary = await api.commitParsedAllotments(
        taggedRecords,
        preview.warnings,
        isWbjitExcel
      );
      setImportSummary(summary);
      setPreview(null);
      onNotify(
        isWbjitExcel
          ? `WBJIT daily sync complete: ${summary.inserted_count} new sanction(s) added, ${summary.unchanged_count} existing skipped.`
          : `Import complete: ${summary.inserted_count} new, ${summary.updated_count} updated, ${summary.unchanged_count} unchanged.`,
        "success"
      );
      await loadAllotments();
      onDataChanged();
    } catch (err) {
      onNotify(`Commit failed: ${String(err)}`, "error");
    }
  };

  const handleManualSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await api.addManualAllotment({
        wbifms_allotment_id: mId.trim(),
        hoa_raw_or_accounting: mHoa.trim(),
        hoa_description: mDesc.trim(),
        financial_year: overrideFy.trim() || currentIndianFY(),
        allotment_date: mDate.trim(),
        memo_no: mMemo.trim(),
        agency_name: mAgency.trim(),
        remarks: mRemarks.trim(),
        allotment_type: mType,
        allotted_amount: parseFloat(mAmt) || 0,
        withdrawal: parseFloat(mWd) || 0,
      });
      onNotify("Manual allotment saved.", "success");
      setMId("");
      setMMemo("");
      setMAgency("");
      setMRemarks("");
      setMAmt("");
      setMWd("0");
      setShowManual(false);
      await loadAllotments();
      onDataChanged();
    } catch (err) {
      onNotify(`Error saving allotment: ${String(err)}`, "error");
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-navy-900">
            WBIFMS & WBJIT Allotment Importer
          </h2>
          <p className="text-sm text-slate-500">
            Drop WBJIT <span className="font-mono">AllotmentList.xlsx</span> (daily new-sanction sync),{" "}
            <span className="font-mono">ddoWiseAllotment.pdf</span>, or CSV into SQLite.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setShowAutoAttach(true)}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 text-sm font-semibold bg-emerald-700 text-white rounded-lg hover:bg-emerald-800 shadow-xs"
            title="Select multiple PDFs, a folder, or ZIP to auto-attach by DDO (mandatory) + HOA + Amount + Date (±2d) — or create new allotments for unmatched same-DDO PDFs"
          >
            <Paperclip className="w-4 h-4" />
            Auto-Attach PDFs / ZIP
          </button>
          <button
            onClick={() => setShowManual((v) => !v)}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 text-sm font-medium bg-navy-900 text-white rounded-lg hover:bg-navy-800"
          >
            <Plus className="w-4 h-4" />
            {showManual ? "Hide Manual Entry" : "Add Manual Allotment"}
          </button>
        </div>
      </div>

      {attentionFilter && (
        <div className="rounded-xl border border-amber-300 bg-amber-50 px-4 py-2.5 flex items-center justify-between gap-3 text-xs text-amber-950">
          <span>
            <strong>Needs Attention Filter:</strong> {attentionFilter.label} ({filteredAllotments.length} allotment(s) shown)
          </span>
          <button
            type="button"
            onClick={() => onClearAttentionFilter?.()}
            className="px-2.5 py-1 rounded-md bg-white border border-amber-400 font-semibold hover:bg-amber-100"
          >
            Clear Queue Filter
          </button>
        </div>
      )}

      {/* Drop Zone */}
      <div
        onDragOver={handleDragOver}
        onDragLeave={handleDragLeave}
        onDrop={handleDrop}
        className={`rounded-xl border-2 border-dashed p-6 transition-colors ${
          isDragging
            ? "border-teal-500 bg-teal-50/70"
            : "border-slate-300 bg-white"
        }`}
      >
        <input
          ref={fileInputRef}
          type="file"
          accept=".pdf,.csv,.xlsx,.xls,application/pdf,text/csv,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet,application/vnd.ms-excel"
          onChange={handleFileInputChange}
          className="hidden"
        />
        <div className="flex flex-col md:flex-row items-center justify-between gap-4">
          <div className="flex items-center gap-4">
            <div className="w-12 h-12 rounded-xl bg-teal-50 border border-teal-200 flex items-center justify-center text-teal-700">
              <UploadCloud className="w-6 h-6" />
            </div>
            <div>
              <h3 className="font-semibold text-slate-800">
                Drop WBJIT AllotmentList.xlsx or WBIFMS PDF here or click Browse
              </h3>
              <p className="text-xs text-slate-500 mt-0.5">
                WBJIT Excel uploads add only new sanctions (existing sanctions skipped automatically). Supports WBIFMS PDF & CSV too.
              </p>
              {selectedFile && (
                <p className="text-xs font-mono text-teal-700 mt-1 truncate max-w-lg">
                  Selected: {selectedFile}
                </p>
              )}
            </div>
          </div>

          <div className="flex items-center gap-2">
            <div>
              <label className="block text-[10px] uppercase text-slate-500">
                FY Override (Optional)
              </label>
              <input
                type="text"
                value={overrideFy}
                onChange={(e) => setOverrideFy(e.target.value)}
                placeholder="Auto-detect"
                className="w-28 px-2.5 py-1.5 text-sm border border-slate-300 rounded-lg font-mono"
              />
            </div>
            <button
              onClick={handlePickFile}
              className="mt-4 inline-flex items-center gap-1.5 px-4 py-2 text-sm font-medium bg-teal-600 text-white rounded-lg hover:bg-teal-700"
            >
              <FileUp className="w-4 h-4" />
              Browse PDF / CSV
            </button>
          </div>
        </div>
      </div>

      {/* Manual Entry Panel */}
      {showManual && (
        <form
          onSubmit={handleManualSubmit}
          className="bg-white rounded-xl border border-slate-200 p-5 shadow-sm space-y-4"
        >
          <h3 className="font-semibold text-slate-800 text-sm">
            Manual Allotment Entry / Adjustment
          </h3>
          <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
            <div>
              <label className="block text-xs text-slate-600 mb-1">
                WBIFMS Allotment ID *
              </label>
              <input
                required
                value={mId}
                onChange={(e) => setMId(e.target.value)}
                placeholder="e.g. WB25000101"
                className="w-full px-2.5 py-1.5 text-sm border border-slate-300 rounded-lg font-mono"
              />
            </div>
            <div>
              <label className="block text-xs text-slate-600 mb-1">
                Allotment Type *
              </label>
              <select
                value={mType}
                onChange={(e) => setMType(e.target.value as "WBJIT" | "E-BILLING")}
                className="w-full px-2.5 py-1.5 text-sm border border-slate-300 rounded-lg bg-white font-medium"
              >
                <option value="E-BILLING">E-BILLING</option>
                <option value="WBJIT">WBJIT</option>
              </select>
            </div>
            <div>
              <label className="block text-xs text-slate-600 mb-1">
                Head of Account (Auto-Sanitized) *
              </label>
              <input
                required
                value={mHoa}
                onChange={(e) => setMHoa(e.target.value)}
                onBlur={() => setMHoa(sanitizeHoaClient(mHoa))}
                placeholder="2053-00-093-00-001-13-02-V or 205300093000011302V"
                className="w-full px-2.5 py-1.5 text-sm border border-slate-300 rounded-lg font-mono"
              />
            </div>
            <div>
              <label className="block text-xs text-slate-600 mb-1">
                Allotment Date *
              </label>
              <input
                required
                value={mDate}
                onChange={(e) => setMDate(e.target.value)}
                placeholder="DD/MM/YYYY"
                className="w-full px-2.5 py-1.5 text-sm border border-slate-300 rounded-lg"
              />
            </div>
            <div className="md:col-span-2">
              <label className="block text-xs text-slate-600 mb-1">
                HOA Description (Optional)
              </label>
              <input
                value={mDesc}
                onChange={(e) => setMDesc(e.target.value)}
                placeholder="e.g. Office Expenses / Wages"
                className="w-full px-2.5 py-1.5 text-sm border border-slate-300 rounded-lg"
              />
            </div>
            <div>
              <label className="block text-xs text-slate-600 mb-1">Memo / G.O. No</label>
              <input
                value={mMemo}
                onChange={(e) => setMMemo(e.target.value)}
                placeholder="FD-123/2025"
                className="w-full px-2.5 py-1.5 text-sm border border-slate-300 rounded-lg"
              />
            </div>
            <div>
              <label className="block text-xs text-slate-600 mb-1">Agency Name (Optional)</label>
              <input
                value={mAgency}
                onChange={(e) => setMAgency(e.target.value)}
                placeholder="e.g. Agency / GP Name"
                className="w-full px-2.5 py-1.5 text-sm border border-slate-300 rounded-lg"
              />
            </div>
            <div className="md:col-span-2">
              <label className="block text-xs text-slate-600 mb-1">Remarks (Optional)</label>
              <input
                value={mRemarks}
                onChange={(e) => setMRemarks(e.target.value)}
                placeholder="Notes / Reference remarks"
                className="w-full px-2.5 py-1.5 text-sm border border-slate-300 rounded-lg"
              />
            </div>
            <div className="grid grid-cols-2 gap-2">
              <div>
                <label className="block text-xs text-slate-600 mb-1">Allotted (₹) *</label>
                <input
                  required
                  type="number"
                  step="0.01"
                  value={mAmt}
                  onChange={(e) => setMAmt(e.target.value)}
                  className="w-full px-2.5 py-1.5 text-sm border border-slate-300 rounded-lg font-mono"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-600 mb-1">Withdrawal (₹)</label>
                <input
                  type="number"
                  step="0.01"
                  value={mWd}
                  onChange={(e) => setMWd(e.target.value)}
                  className="w-full px-2.5 py-1.5 text-sm border border-slate-300 rounded-lg font-mono"
                />
              </div>
            </div>
          </div>
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setShowManual(false)}
              className="px-3 py-1.5 text-sm border border-slate-300 rounded-lg"
            >
              Cancel
            </button>
            <button
              type="submit"
              className="px-4 py-1.5 text-sm font-medium bg-teal-600 text-white rounded-lg hover:bg-teal-700"
            >
              Save Allotment
            </button>
          </div>
        </form>
      )}

      {/* Parse Preview Table */}
      {preview && (
        <div className="bg-white rounded-xl border border-teal-300 shadow-sm overflow-hidden">
          <div className="p-4 bg-teal-50/70 border-b border-teal-200 flex flex-wrap items-center justify-between gap-3">
            <div>
              <h3 className="font-semibold text-teal-950">
                Parsed Preview — {preview.records.length} Row(s) Found (FY {preview.detected_fy})
              </h3>
              {preview.warnings.length > 0 && (
                <div className="mt-1 text-xs text-amber-800 flex items-center gap-1">
                  <AlertTriangle className="w-3.5 h-3.5" />
                  {preview.warnings[0]}
                </div>
              )}
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <label className="inline-flex items-center gap-1.5 text-xs font-medium text-teal-900 bg-white border border-teal-300 rounded-lg px-2 py-1">
                <span>Type:</span>
                <select
                  value={importAllotType}
                  onChange={(e) => setImportAllotType(e.target.value as "WBJIT" | "E-BILLING")}
                  className="text-xs font-semibold bg-transparent focus:outline-none"
                >
                  <option value="WBJIT">WBJIT</option>
                  <option value="E-BILLING">E-BILLING</option>
                </select>
              </label>
              <button
                onClick={() => setShowRawText((v) => !v)}
                className="inline-flex items-center gap-1 px-3 py-1.5 text-xs bg-white border border-slate-300 rounded-lg"
              >
                <Terminal className="w-3.5 h-3.5" />
                {showRawText ? "Hide Raw Text" : "Inspect Raw Extracted Text"}
              </button>
              <button
                onClick={() => setPreview(null)}
                className="px-3 py-1.5 text-xs bg-white border border-slate-300 rounded-lg"
              >
                Discard
              </button>
              <button
                disabled={preview.records.length === 0}
                onClick={handleCommitImport}
                className="inline-flex items-center gap-1.5 px-4 py-1.5 text-sm font-medium bg-emerald-700 text-white rounded-lg hover:bg-emerald-800 disabled:opacity-50"
              >
                <CheckCircle2 className="w-4 h-4" />
                {isWbjitExcel
                  ? `Add New Sanctions Only (${preview.records.length} Checked)`
                  : `Upsert ${preview.records.length} Row(s) into SQLite`}
              </button>
            </div>
          </div>

          {showRawText && (
            <pre className="p-4 bg-slate-900 text-emerald-300 text-xs overflow-x-auto max-h-56 font-mono">
              {preview.raw_text_preview}
            </pre>
          )}

          {preview.records.length > 0 && (
            <div className="overflow-x-auto max-h-72">
              <table className="w-full text-xs">
                <thead className="bg-slate-50 text-slate-600 sticky top-0 border-b">
                  <tr>
                    <th className="py-2 px-3 text-left">Allotment / Sanction No</th>
                    <th className="py-2 px-3 text-left">Agency Name</th>
                    <th className="py-2 px-3 text-left">Sanitized HOA</th>
                    <th className="py-2 px-3 text-left">Date</th>
                    <th className="py-2 px-3 text-left">Memo</th>
                    <th className="py-2 px-3 text-right">Allotted</th>
                    <th className="py-2 px-3 text-right">Withdrawal</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {preview.records.map((r) => (
                    <tr key={r.allotment_key}>
                      <td className="py-1.5 px-3 font-mono font-semibold">
                        {r.wbifms_allotment_id}
                      </td>
                      <td className="py-1.5 px-3 text-slate-700">
                        {r.agency_name || "—"}
                      </td>
                      <td className="py-1.5 px-3 font-mono">{r.hoa_accounting}</td>
                      <td className="py-1.5 px-3">{r.allotment_date}</td>
                      <td className="py-1.5 px-3">{r.memo_no || "—"}</td>
                      <td className="py-1.5 px-3 text-right font-mono">
                        {formatINR(r.allotted_amount)}
                      </td>
                      <td className="py-1.5 px-3 text-right font-mono">
                        {formatINR(r.withdrawal)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}

      {/* Commit Result Banner */}
      {importSummary && (
        <div className="bg-emerald-50 border border-emerald-200 rounded-xl p-4 flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5 text-emerald-900 text-sm">
            <CheckCircle2 className="w-5 h-5 text-emerald-600" />
            <span>
              <strong>Import Summary:</strong> {importSummary.inserted_count} New Added ·{" "}
              {importSummary.updated_count} Updated · {importSummary.unchanged_count} Existing Skipped
            </span>
          </div>
          <button
            onClick={() => setImportSummary(null)}
            className="text-xs text-emerald-800 underline"
          >
            Dismiss
          </button>
        </div>
      )}

      {/* Existing Allotments Ledger */}
      <input
        ref={pdfAttachInputRef}
        type="file"
        accept=".pdf,application/pdf"
        onChange={(e) => void handlePdfAttachSelected(e)}
        className="hidden"
      />
      <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
        <div className="p-4 border-b border-slate-200 flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="font-semibold text-slate-800">
              Allotment Register ({sortedAllotments.length}
              {sortedAllotments.length !== allotments.length ? ` of ${allotments.length}` : ""})
            </h3>
            <p className="text-[11px] text-slate-500">
              Search any allotment to attach, view, or print its downloaded WBIFMS PDF order.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => void handleExportAllotmentsExcel(allSortedAllotments, false)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-emerald-700 text-white rounded-lg hover:bg-emerald-800"
            >
              <FileSpreadsheet className="w-3.5 h-3.5" />
              Export Excel (.xlsx)
            </button>
            <button
              type="button"
              onClick={() => void handleExportAllotmentsPdf(allSortedAllotments, false)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-rose-700 text-white rounded-lg hover:bg-rose-800"
            >
              <FileText className="w-3.5 h-3.5" />
              Export PDF (A4)
            </button>
            {hasActiveAllotFilters && (
              <>
                <button
                  type="button"
                  onClick={() => void handleExportAllotmentsExcel(sortedAllotments, true)}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-white border border-emerald-700 text-emerald-800 rounded-lg hover:bg-emerald-50"
                >
                  <FileSpreadsheet className="w-3.5 h-3.5" />
                  Filtered Excel ({sortedAllotments.length})
                </button>
                <button
                  type="button"
                  onClick={() => void handleExportAllotmentsPdf(sortedAllotments, true)}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-white border border-rose-700 text-rose-800 rounded-lg hover:bg-rose-50"
                >
                  <FileText className="w-3.5 h-3.5" />
                  Filtered PDF ({sortedAllotments.length})
                </button>
              </>
            )}
            <div className="relative w-full sm:w-72">
              <Search className="w-4 h-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
              <input
                type="text"
                value={search}
                onChange={(e) => {
                  setSearch(e.target.value);
                  setPage(1);
                }}
                placeholder="Search ID, Agency, HOA, Memo, Remarks..."
                className="w-full pl-9 pr-3 py-1.5 text-sm border border-slate-300 rounded-lg"
              />
            </div>
          </div>
        </div>
        <div className="px-4 py-2 border-b border-slate-100">
          <MultiSortBar
            columns={sortColumns}
            rules={sortRules}
            onChange={(rules) => {
              setSortRules(rules);
              setPage(1);
            }}
          />
        </div>
        <div
          className="overflow-x-auto"
          tabIndex={0}
          role="region"
          aria-label="Allotment records table"
        >
          <table className="w-full min-w-[760px] lg:min-w-0 table-fixed text-xs">
            <thead className="bg-slate-50 text-slate-600 text-[11px] uppercase border-b">
              <tr>
                <th className="py-2 px-2.5 text-left w-[15%]">ID / Type / Date</th>
                <th className="py-2 px-2.5 text-left w-[24%]">HOA &amp; Agency</th>
                <th className="py-2 px-2 text-right w-[10%]">Net Allotted</th>
                <th className="py-2 px-2 text-right w-[9%]">Billed</th>
                <th className="py-2 px-2 text-right w-[10%]">Remaining</th>
                <th className="py-2 px-2 text-left w-[12%]">Remarks</th>
                <th className="py-2 px-2 text-center w-[12%]">PDF</th>
                <th className="py-2 px-2 text-right w-[8%]">Actions</th>
              </tr>
              <tr className="bg-slate-100/80 border-t border-slate-200 normal-case">
                <th className="py-1.5 px-2 space-y-1">
                  <ColumnFilterInput
                    value={colFilters.id}
                    onChange={(v) => { setColFilters((c) => ({ ...c, id: v })); setPage(1); }}
                    placeholder="ID / memo..."
                  />
                  <div className="flex gap-1">
                    <select
                      value={colFilters.type}
                      onChange={(e) => { setColFilters((c) => ({ ...c, type: e.target.value })); setPage(1); }}
                      className="w-1/2 px-1 py-0.5 text-[10px] font-normal bg-white border border-slate-200 rounded text-slate-800"
                    >
                      <option value="">All</option>
                      <option value="WBJIT">WBJIT</option>
                      <option value="E-BILLING">E-BILLING</option>
                      <option value="UNASSIGNED">None</option>
                    </select>
                    <input
                      type="text"
                      value={colFilters.date}
                      onChange={(e) => { setColFilters((c) => ({ ...c, date: e.target.value })); setPage(1); }}
                      placeholder="Date"
                      className="w-1/2 px-1 py-0.5 text-[10px] font-normal bg-white border border-slate-200 rounded text-slate-800"
                    />
                  </div>
                </th>
                <th className="py-1.5 px-2 space-y-1">
                  <ColumnFilterInput
                    value={colFilters.hoa}
                    onChange={(v) => { setColFilters((c) => ({ ...c, hoa: v })); setPage(1); }}
                    placeholder="Filter HOA..."
                  />
                  <ColumnFilterInput
                    value={colFilters.agency}
                    onChange={(v) => { setColFilters((c) => ({ ...c, agency: v })); setPage(1); }}
                    placeholder="Filter agency..."
                  />
                </th>
                <th className="py-1.5 px-1.5 align-top">
                  <ColumnFilterInput
                    value={colFilters.net}
                    onChange={(v) => { setColFilters((c) => ({ ...c, net: v })); setPage(1); }}
                    placeholder=">0"
                    alignRight
                  />
                </th>
                <th className="py-1.5 px-1.5 align-top">
                  <ColumnFilterInput
                    value={colFilters.billed}
                    onChange={(v) => { setColFilters((c) => ({ ...c, billed: v })); setPage(1); }}
                    placeholder=">0"
                    alignRight
                  />
                </th>
                <th className="py-1.5 px-1.5 align-top">
                  <ColumnFilterInput
                    value={colFilters.remaining}
                    onChange={(v) => { setColFilters((c) => ({ ...c, remaining: v })); setPage(1); }}
                    placeholder=">0"
                    alignRight
                  />
                </th>
                <th className="py-1.5 px-1.5 align-top">
                  <ColumnFilterInput
                    value={colFilters.remarks}
                    onChange={(v) => { setColFilters((c) => ({ ...c, remarks: v })); setPage(1); }}
                    placeholder="Remarks..."
                  />
                </th>
                <th className="py-1.5 px-1.5"></th>
                <th className="py-1.5 px-1.5"></th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {visibleAllotments.length === 0 ? (
                <tr>
                  <td colSpan={8} className="py-8 text-center text-slate-400">
                    {allotments.length === 0 ? "No allotments stored yet." : "No allotments match your search/column filters."}
                  </td>
                </tr>
              ) : (
                visibleAllotments.map((a) => (
                  <tr key={a.allotment_key} className="hover:bg-slate-50 align-top">
                    <td className="py-2 px-2.5">
                      <div className="flex flex-wrap items-center gap-1">
                        <span className="font-mono font-bold text-navy-900 break-all">
                          {a.wbifms_allotment_id}
                        </span>
                        {a.allotment_type === "WBJIT" ? (
                          <span className="px-1.5 py-0.5 rounded-full bg-indigo-50 text-indigo-800 border border-indigo-200 text-[9px] font-semibold">
                            WBJIT
                          </span>
                        ) : a.allotment_type === "E-BILLING" ? (
                          <span className="px-1.5 py-0.5 rounded-full bg-teal-50 text-teal-800 border border-teal-200 text-[9px] font-semibold">
                            E-BILL
                          </span>
                        ) : null}
                      </div>
                      <div className="text-[10px] text-slate-500 mt-0.5 font-mono">
                        {a.allotment_date}
                        {a.memo_no ? ` · ${a.memo_no}` : ""}
                      </div>
                    </td>
                    <td className="py-2 px-2.5 min-w-0">
                      <div className="font-mono text-[11px] font-medium text-slate-900 break-words leading-snug">
                        {a.hoa_accounting}
                      </div>
                      {a.agency_name && (
                        <div className="text-[10px] text-slate-500 mt-0.5 break-words leading-snug">
                          {a.agency_name}
                        </div>
                      )}
                    </td>
                    <td className="py-2 px-2 text-right font-mono text-[11px] whitespace-nowrap">
                      {formatINR(a.net_allotted)}
                    </td>
                    <td className="py-2 px-2 text-right font-mono text-[11px] text-amber-700 whitespace-nowrap">
                      {formatINR(a.total_billed)}
                    </td>
                    <td
                      className={`py-2 px-2 text-right font-mono text-[11px] font-semibold whitespace-nowrap ${
                        a.remaining_balance <= 0 ? "text-red-600" : "text-emerald-700"
                      }`}
                    >
                      {formatINR(a.remaining_balance)}
                    </td>
                    <td className="py-2 px-2 text-[10px] text-slate-600 break-words leading-snug">
                      {a.remarks || <span className="text-slate-300">—</span>}
                    </td>
                    <td className="py-2 px-1.5 text-center">
                      {a.has_pdf ? (
                        <div className="inline-flex items-center gap-0.5">
                          <button
                            type="button"
                            onClick={() => setViewingPdfAllot(a)}
                            title={`View / Print ${a.pdf_filename || "Allotment PDF"}`}
                            className="inline-flex items-center gap-1 px-1.5 py-1 rounded bg-emerald-50 border border-emerald-200 text-emerald-800 hover:bg-emerald-100 text-[10px] font-semibold"
                          >
                            <Printer className="w-3 h-3" />
                            View
                          </button>
                          <button
                            type="button"
                            disabled={uploadingPdfKey === a.allotment_key}
                            onClick={() => handleAttachPdfClick(a.allotment_key)}
                            title="Replace attached PDF"
                            className="p-1 rounded border border-slate-200 text-slate-500 hover:bg-slate-100"
                          >
                            <Paperclip className="w-3 h-3" />
                          </button>
                          <button
                            type="button"
                            onClick={() => void handleDeleteAllotmentPdf(a)}
                            title="Remove attached PDF"
                            className="p-1 rounded border border-slate-200 text-slate-400 hover:text-rose-600 hover:bg-rose-50"
                          >
                            <Trash2 className="w-3 h-3" />
                          </button>
                        </div>
                      ) : (
                        <button
                          type="button"
                          disabled={uploadingPdfKey === a.allotment_key}
                          onClick={() => handleAttachPdfClick(a.allotment_key)}
                          className="inline-flex items-center gap-1 px-1.5 py-1 rounded border border-dashed border-slate-300 text-slate-600 hover:border-teal-500 hover:text-teal-700 hover:bg-teal-50/50 text-[10px]"
                        >
                          <Paperclip className="w-3 h-3" />
                          {uploadingPdfKey === a.allotment_key ? "..." : "Attach"}
                        </button>
                      )}
                    </td>
                    <td className="py-2 px-1.5 text-right whitespace-nowrap">
                      <div className="inline-flex items-center gap-1">
                        <button
                          type="button"
                          onClick={() => setHistoryAllot(a)}
                          title="View allotment edit & PDF audit history"
                          className="p-1 rounded border border-slate-200 text-slate-600 hover:bg-teal-50 hover:text-teal-700 hover:border-teal-200"
                        >
                          <History className="w-3.5 h-3.5" />
                        </button>
                        <button
                          type="button"
                          onClick={() => openEditAllotment(a)}
                          title="Edit allotment & remarks"
                          className="p-1 rounded border border-slate-200 text-slate-600 hover:bg-indigo-50 hover:text-indigo-700 hover:border-indigo-200"
                        >
                          <Pencil className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
        <TablePagination
          totalRows={filteredAllotments.length}
          page={page}
          pageSize={pageSize}
          onPageChange={setPage}
          onPageSizeChange={setPageSize}
          activeFilterCount={activeColFilterCount}
          onClearFilters={() => {
            setColFilters({
              id: "",
              type: "",
              agency: "",
              hoa: "",
              date: "",
              net: "",
              billed: "",
              remaining: "",
              remarks: "",
            });
            setPage(1);
          }}
        />
      </div>

      {editingAllot && (
        <div
          className="fixed inset-0 z-50 bg-slate-950/60 p-4 flex items-center justify-center overflow-y-auto"
          role="dialog"
          aria-modal="true"
          aria-label="Edit allotment"
        >
          <form
            onSubmit={handleSaveAllotmentEdit}
            className="w-full max-w-2xl bg-white rounded-xl shadow-2xl border border-slate-200 overflow-hidden"
          >
            <div className="px-5 py-4 border-b border-slate-200 flex items-center justify-between bg-slate-50">
              <div>
                <h3 className="font-bold text-navy-900">Edit Allotment</h3>
                <p className="text-xs text-slate-500">
                  Updates allotment details, amounts, and remarks transactionally.
                </p>
              </div>
              <button
                type="button"
                onClick={() => setEditingAllot(null)}
                className="p-1 rounded hover:bg-slate-200 text-slate-500"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <div className="p-5 grid grid-cols-1 md:grid-cols-2 gap-3 text-xs">
              <label className="font-medium text-slate-700">
                Allotment / Sanction ID *
                <input
                  required
                  value={editingAllot.wbifms_allotment_id}
                  onChange={(e) =>
                    setEditingAllot({ ...editingAllot, wbifms_allotment_id: e.target.value })
                  }
                  className="mt-1 w-full px-2.5 py-2 text-sm font-mono border border-slate-300 rounded-lg"
                />
              </label>
              <label className="font-medium text-slate-700">
                Financial Year *
                <input
                  required
                  value={editingAllot.financial_year}
                  onChange={(e) =>
                    setEditingAllot({ ...editingAllot, financial_year: e.target.value })
                  }
                  className="mt-1 w-full px-2.5 py-2 text-sm font-mono border border-slate-300 rounded-lg"
                />
              </label>
              <label className="font-medium text-slate-700 md:col-span-2">
                Head of Account *
                <input
                  required
                  value={editingAllot.hoa_accounting}
                  onChange={(e) =>
                    setEditingAllot({ ...editingAllot, hoa_accounting: e.target.value })
                  }
                  onBlur={() =>
                    setEditingAllot({
                      ...editingAllot,
                      hoa_accounting: sanitizeHoaClient(editingAllot.hoa_accounting),
                    })
                  }
                  className="mt-1 w-full px-2.5 py-2 text-sm font-mono border border-slate-300 rounded-lg"
                />
              </label>
              <label className="font-medium text-slate-700">
                Agency Name
                <input
                  value={editingAllot.agency_name}
                  onChange={(e) =>
                    setEditingAllot({ ...editingAllot, agency_name: e.target.value })
                  }
                  className="mt-1 w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg"
                />
              </label>
              <label className="font-medium text-slate-700">
                Allotment Type
                <select
                  value={editingAllot.allotment_type || ""}
                  onChange={(e) =>
                    setEditingAllot({ ...editingAllot, allotment_type: e.target.value })
                  }
                  className="mt-1 w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg bg-white font-medium"
                >
                  <option value="">Unassigned</option>
                  <option value="WBJIT">WBJIT</option>
                  <option value="E-BILLING">E-BILLING</option>
                </select>
              </label>
              <label className="font-medium text-slate-700">
                Allotment Date *
                <input
                  required
                  value={editingAllot.allotment_date}
                  onChange={(e) =>
                    setEditingAllot({ ...editingAllot, allotment_date: e.target.value })
                  }
                  className="mt-1 w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg"
                />
              </label>
              <label className="font-medium text-slate-700">
                Memo / G.O. No
                <input
                  value={editingAllot.memo_no}
                  onChange={(e) =>
                    setEditingAllot({ ...editingAllot, memo_no: e.target.value })
                  }
                  className="mt-1 w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg"
                />
              </label>
              <div className="grid grid-cols-2 gap-2">
                <label className="font-medium text-slate-700">
                  Allotted (₹) *
                  <input
                    required
                    type="number"
                    step="0.01"
                    min="0"
                    value={editingAllot.allotted_amount}
                    onChange={(e) =>
                      setEditingAllot({
                        ...editingAllot,
                        allotted_amount: parseFloat(e.target.value) || 0,
                      })
                    }
                    className="mt-1 w-full px-2.5 py-2 text-sm font-mono border border-slate-300 rounded-lg"
                  />
                </label>
                <label className="font-medium text-slate-700">
                  Withdrawal (₹)
                  <input
                    type="number"
                    step="0.01"
                    min="0"
                    value={editingAllot.withdrawal}
                    onChange={(e) =>
                      setEditingAllot({
                        ...editingAllot,
                        withdrawal: parseFloat(e.target.value) || 0,
                      })
                    }
                    className="mt-1 w-full px-2.5 py-2 text-sm font-mono border border-slate-300 rounded-lg"
                  />
                </label>
              </div>
              <label className="font-medium text-slate-700 md:col-span-2">
                Remarks
                <textarea
                  rows={2}
                  value={editingAllot.remarks}
                  onChange={(e) =>
                    setEditingAllot({ ...editingAllot, remarks: e.target.value })
                  }
                  placeholder="Enter remarks for this allotment..."
                  className="mt-1 w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg"
                />
              </label>
              <div className="md:col-span-2 rounded-lg border border-slate-200 bg-slate-50 px-3 py-2 flex flex-wrap items-center justify-between gap-2 text-xs">
                <span className="text-slate-600">
                  Net Allotted: <span className="font-mono font-semibold text-slate-900">{formatINR(projectedNetAllotted)}</span>
                  {" · "}
                  Billed: <span className="font-mono font-semibold text-slate-900">{formatINR(editingTotalBilled)}</span>
                </span>
                <span
                  className={`font-mono font-bold ${
                    projectedRemainingBalance < 0 ? "text-rose-700" : "text-emerald-700"
                  }`}
                >
                  Projected Remaining: {formatINR(projectedRemainingBalance)}
                </span>
              </div>
              {projectedRemainingBalance < 0 && (
                <div className="md:col-span-2 rounded-lg border border-amber-300 bg-amber-50 px-3 py-2 text-xs text-amber-900">
                  Warning: Net allotted amount is lower than bills already linked to this allotment ({formatINR(editingTotalBilled)}). Saving will produce a negative remaining balance.
                </div>
              )}
            </div>
            <div className="px-5 py-3 border-t border-slate-200 bg-slate-50 flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setEditingAllot(null)}
                className="px-3.5 py-2 text-xs font-medium border border-slate-300 rounded-lg bg-white hover:bg-slate-100"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={savingEdit}
                className="px-4 py-2 text-xs font-semibold bg-indigo-600 text-white rounded-lg hover:bg-indigo-700 disabled:opacity-50"
              >
                {savingEdit ? "Saving..." : "Save Changes"}
              </button>
            </div>
          </form>
        </div>
      )}

      {/* Allotment PDF Viewer & Print Modal */}
      {viewingPdfAllot && (
        <div
          className="fixed inset-0 z-50 bg-slate-950/75 p-4 flex items-center justify-center"
          role="dialog"
          aria-modal="true"
          aria-label="Allotment PDF viewer"
        >
          <div className="w-full max-w-5xl h-[90vh] bg-white rounded-xl shadow-2xl border border-slate-200 flex flex-col overflow-hidden">
            <div className="px-5 py-3 border-b border-slate-200 bg-slate-50 flex flex-wrap items-center justify-between gap-3">
              <div>
                <h3 className="font-bold text-navy-900 text-sm">
                  Allotment PDF — {viewingPdfAllot.wbifms_allotment_id}
                </h3>
                <p className="text-xs text-slate-500">
                  {viewingPdfAllot.pdf_filename || "allotment.pdf"} · HOA: {viewingPdfAllot.hoa_accounting}
                  {viewingPdfAllot.agency_name ? ` · ${viewingPdfAllot.agency_name}` : ""}
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() => {
                    try {
                      pdfIframeRef.current?.contentWindow?.focus();
                      pdfIframeRef.current?.contentWindow?.print();
                    } catch {
                      window.open(api.getAllotmentPdfViewUrl(viewingPdfAllot.allotment_key, true), "_blank");
                    }
                  }}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-navy-900 text-white rounded-lg hover:bg-navy-800"
                >
                  <Printer className="w-3.5 h-3.5" />
                  Print PDF
                </button>
                <a
                  href={api.getAllotmentPdfViewUrl(viewingPdfAllot.allotment_key, true)}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-indigo-50 border border-indigo-200 text-indigo-800 rounded-lg hover:bg-indigo-100"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                  Open in New Tab
                </a>
                <a
                  href={api.getAllotmentPdfViewUrl(viewingPdfAllot.allotment_key, false)}
                  download={viewingPdfAllot.pdf_filename || `${viewingPdfAllot.wbifms_allotment_id}.pdf`}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-emerald-50 border border-emerald-200 text-emerald-800 rounded-lg hover:bg-emerald-100"
                >
                  <Download className="w-3.5 h-3.5" />
                  Download
                </a>
                <button
                  type="button"
                  onClick={() => setViewingPdfAllot(null)}
                  className="p-1.5 rounded-lg hover:bg-slate-200 text-slate-600"
                >
                  <X className="w-4 h-4" />
                </button>
              </div>
            </div>
            <iframe
              ref={pdfIframeRef}
              src={api.getAllotmentPdfViewUrl(viewingPdfAllot.allotment_key, true)}
              title={`Allotment PDF ${viewingPdfAllot.wbifms_allotment_id}`}
              className="flex-1 w-full bg-slate-200 border-0"
            />
          </div>
        </div>
      )}

      {historyAllot && (
        <AllotmentAuditHistoryModal
          allotmentKey={historyAllot.allotment_key}
          allotmentId={historyAllot.wbifms_allotment_id}
          onClose={() => setHistoryAllot(null)}
        />
      )}

      {showAutoAttach && (
        <AllotmentPdfAutoAttachModal
          financialYear={financialYear}
          onClose={() => setShowAutoAttach(false)}
          onNotify={onNotify}
          onAttached={() => {
            void loadAllotments();
            onDataChanged();
          }}
        />
      )}
    </div>
  );
};
