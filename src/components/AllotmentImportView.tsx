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
  matchesColumnFilter,
  PageSizeOption,
  paginateRows,
  TablePagination,
} from "./TableControls";

interface AllotmentImportViewProps {
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onDataChanged: () => void;
}

export const AllotmentImportView: React.FC<AllotmentImportViewProps> = ({
  financialYear,
  onNotify,
  onDataChanged,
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
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  // Manual allotment form
  const [mId, setMId] = useState("");
  const [mHoa, setMHoa] = useState("");
  const [mDesc, setMDesc] = useState("");
  const [mDate, setMDate] = useState(todayDDMMYYYY());
  const [mMemo, setMMemo] = useState("");
  const [mAgency, setMAgency] = useState("");
  const [mRemarks, setMRemarks] = useState("");
  const [mAmt, setMAmt] = useState("");
  const [mWd, setMWd] = useState("0");

  // Allotment Register search, column filters, pagination & editing
  const [search, setSearch] = useState("");
  const [colFilters, setColFilters] = useState({
    id: "",
    agency: "",
    hoa: "",
    date: "",
    memo: "",
    net: "",
    billed: "",
    remaining: "",
    remarks: "",
  });
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<PageSizeOption>(50);
  const [editingAllot, setEditingAllot] = useState<UpdateAllotmentRequest | null>(null);
  const [savingEdit, setSavingEdit] = useState(false);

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

  const filteredAllotments = allotments.filter((a) => {
    const q = search.trim().toLowerCase();
    const globalMatch =
      !q ||
      a.wbifms_allotment_id.toLowerCase().includes(q) ||
      a.agency_name.toLowerCase().includes(q) ||
      a.hoa_accounting.toLowerCase().includes(q) ||
      a.memo_no.toLowerCase().includes(q) ||
      (a.remarks || "").toLowerCase().includes(q);
    return (
      globalMatch &&
      matchesColumnFilter(a.wbifms_allotment_id, colFilters.id) &&
      matchesColumnFilter(a.agency_name, colFilters.agency) &&
      matchesColumnFilter(a.hoa_accounting, colFilters.hoa) &&
      matchesColumnFilter(a.allotment_date, colFilters.date) &&
      matchesColumnFilter(a.memo_no, colFilters.memo) &&
      matchesColumnFilter(a.net_allotted, colFilters.net) &&
      matchesColumnFilter(a.total_billed, colFilters.billed) &&
      matchesColumnFilter(a.remaining_balance, colFilters.remaining) &&
      matchesColumnFilter(a.remarks, colFilters.remarks)
    );
  });

  const activeColFilterCount = Object.values(colFilters).filter((v) => v.trim() !== "").length;
  const { visibleRows: visibleAllotments } = paginateRows(filteredAllotments, page, pageSize);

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
    setIsWbjitExcel(/\.(xlsx?|xlsm|ods)$/i.test(file.name));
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
      const summary = await api.commitParsedAllotments(
        preview.records,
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
        <button
          onClick={() => setShowManual((v) => !v)}
          className="inline-flex items-center gap-1.5 px-3.5 py-2 text-sm font-medium bg-navy-900 text-white rounded-lg hover:bg-navy-800"
        >
          <Plus className="w-4 h-4" />
          {showManual ? "Hide Manual Entry" : "Add Manual Allotment"}
        </button>
      </div>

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
            <div className="md:col-span-2">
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
            <div className="flex items-center gap-2">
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
      <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
        <div className="p-4 border-b border-slate-200 flex flex-wrap items-center justify-between gap-3">
          <h3 className="font-semibold text-slate-800">
            Allotment Register ({filteredAllotments.length}
            {filteredAllotments.length !== allotments.length ? ` of ${allotments.length}` : ""})
          </h3>
          <div className="relative w-80">
            <Search className="w-4 h-4 text-slate-400 absolute left-3 top-2.5" />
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
        <div className="overflow-x-auto">
          <table className="w-full text-sm">
            <thead className="bg-slate-50 text-slate-600 text-xs uppercase border-b">
              <tr>
                <th className="py-2.5 px-3 text-left">Allotment / Sanction ID</th>
                <th className="py-2.5 px-3 text-left">Agency Name</th>
                <th className="py-2.5 px-3 text-left">Head of Account</th>
                <th className="py-2.5 px-3 text-left">Date</th>
                <th className="py-2.5 px-3 text-left">Memo</th>
                <th className="py-2.5 px-3 text-right">Net Allotted</th>
                <th className="py-2.5 px-3 text-right">Billed</th>
                <th className="py-2.5 px-3 text-right">Remaining</th>
                <th className="py-2.5 px-3 text-left">Remarks</th>
                <th className="py-2.5 px-3 text-right">Edit</th>
              </tr>
              <tr className="bg-slate-100/80 border-t border-slate-200">
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.id}
                    onChange={(v) => { setColFilters((c) => ({ ...c, id: v })); setPage(1); }}
                    placeholder="Filter ID..."
                  />
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.agency}
                    onChange={(v) => { setColFilters((c) => ({ ...c, agency: v })); setPage(1); }}
                    placeholder="Filter agency..."
                  />
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.hoa}
                    onChange={(v) => { setColFilters((c) => ({ ...c, hoa: v })); setPage(1); }}
                    placeholder="Filter HOA..."
                  />
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.date}
                    onChange={(v) => { setColFilters((c) => ({ ...c, date: v })); setPage(1); }}
                    placeholder="Date..."
                  />
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.memo}
                    onChange={(v) => { setColFilters((c) => ({ ...c, memo: v })); setPage(1); }}
                    placeholder="Memo..."
                  />
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.net}
                    onChange={(v) => { setColFilters((c) => ({ ...c, net: v })); setPage(1); }}
                    placeholder="e.g. >0"
                    alignRight
                  />
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.billed}
                    onChange={(v) => { setColFilters((c) => ({ ...c, billed: v })); setPage(1); }}
                    placeholder="e.g. >0"
                    alignRight
                  />
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.remaining}
                    onChange={(v) => { setColFilters((c) => ({ ...c, remaining: v })); setPage(1); }}
                    placeholder="e.g. >0"
                    alignRight
                  />
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.remarks}
                    onChange={(v) => { setColFilters((c) => ({ ...c, remarks: v })); setPage(1); }}
                    placeholder="Remarks..."
                  />
                </th>
                <th className="py-1.5 px-3"></th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {visibleAllotments.length === 0 ? (
                <tr>
                  <td colSpan={10} className="py-8 text-center text-slate-400">
                    {allotments.length === 0 ? "No allotments stored yet." : "No allotments match your search/column filters."}
                  </td>
                </tr>
              ) : (
                visibleAllotments.map((a) => (
                  <tr key={a.allotment_key} className="hover:bg-slate-50">
                    <td className="py-2 px-3 font-mono font-semibold text-navy-900">
                      {a.wbifms_allotment_id}
                    </td>
                    <td className="py-2 px-3 text-xs text-slate-700">
                      {a.agency_name || "—"}
                    </td>
                    <td className="py-2 px-3 font-mono text-xs">{a.hoa_accounting}</td>
                    <td className="py-2 px-3 text-xs">{a.allotment_date}</td>
                    <td className="py-2 px-3 text-xs text-slate-600">{a.memo_no || "—"}</td>
                    <td className="py-2 px-3 text-right font-mono text-xs">
                      {formatINR(a.net_allotted)}
                    </td>
                    <td className="py-2 px-3 text-right font-mono text-xs text-amber-700">
                      {formatINR(a.total_billed)}
                    </td>
                    <td
                      className={`py-2 px-3 text-right font-mono text-xs font-semibold ${
                        a.remaining_balance <= 0 ? "text-red-600" : "text-emerald-700"
                      }`}
                    >
                      {formatINR(a.remaining_balance)}
                    </td>
                    <td className="py-2 px-3 text-xs text-slate-600 max-w-[200px]">
                      {a.remarks || <span className="text-slate-300">—</span>}
                    </td>
                    <td className="py-2 px-3 text-right">
                      <button
                        type="button"
                        onClick={() => openEditAllotment(a)}
                        title="Edit allotment & remarks"
                        className="p-1.5 rounded-md border border-slate-200 text-slate-600 hover:bg-indigo-50 hover:text-indigo-700 hover:border-indigo-200"
                      >
                        <Pencil className="w-3.5 h-3.5" />
                      </button>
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
              agency: "",
              hoa: "",
              date: "",
              memo: "",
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
    </div>
  );
};
