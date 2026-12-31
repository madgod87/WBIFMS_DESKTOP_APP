import React, { useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  FileSearch,
  FileText,
  FileUp,
  PlusCircle,
  Search,
  Terminal,
  Trash2,
  UploadCloud,
  X,
} from "lucide-react";
import { api } from "../api/client";
import type {
  Eb02CommitBillInput,
  Eb02CommitSummary,
  Eb02ParsedBill,
  Eb02PreviewResponse,
} from "../types/wbifms";
import { formatINR } from "../utils/format";

interface Eb02ScannerViewProps {
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onDataChanged: () => void;
}

interface ScannedPdfBatch {
  id: string;
  filename: string;
  preview: Eb02PreviewResponse;
}

interface CombinedRow {
  rowKey: string;
  sourceFile: string;
  sourceBatchId: string;
  row: Eb02ParsedBill;
}

interface EditableMissingRow {
  selected: boolean;
  billNo: string;
  billType: string;
  purpose: string;
  description: string;
  byTransfer: number;
  withoutBeneficiary: boolean;
}

function makeDedupKey(r: Eb02ParsedBill): string {
  if (r.reference_no && r.reference_no.trim() !== "") {
    return `ref:${r.reference_no.trim()}`;
  }
  return `num:${r.financial_year}|${r.numeric_bill_no || r.raw_bill_no}`;
}

export const Eb02ScannerView: React.FC<Eb02ScannerViewProps> = ({
  financialYear,
  onNotify,
  onDataChanged,
}) => {
  const inputRef = useRef<HTMLInputElement | null>(null);
  const [dragging, setDragging] = useState(false);
  const [loading, setLoading] = useState(false);
  const [scanProgress, setScanProgress] = useState("");
  const [committing, setCommitting] = useState(false);
  const [batches, setBatches] = useState<ScannedPdfBatch[]>([]);
  const [drafts, setDrafts] = useState<Record<string, EditableMissingRow>>({});
  const [filterMode, setFilterMode] = useState<"ALL" | "MISSING" | "EXISTS">("MISSING");
  const [sourceFilter, setSourceFilter] = useState<string>("ALL");
  const [search, setSearch] = useState("");
  const [rawBatchId, setRawBatchId] = useState<string | null>(null);
  const [summary, setSummary] = useState<Eb02CommitSummary | null>(null);

  const handleFiles = async (fileList: FileList | File[]) => {
    const pdfs = Array.from(fileList).filter(
      (f) => f.name.toLowerCase().endsWith(".pdf") || f.type === "application/pdf"
    );
    if (pdfs.length === 0) {
      onNotify("Please select one or more valid EB-02 PDF files.", "error");
      return;
    }

    setSummary(null);
    setLoading(true);
    const addedBatches: ScannedPdfBatch[] = [];
    const failedFiles: string[] = [];

    for (let i = 0; i < pdfs.length; i++) {
      const file = pdfs[i];
      setScanProgress(`Scanning ${i + 1} / ${pdfs.length}: ${file.name}`);
      try {
        const res = await api.previewEb02Pdf(file);
        addedBatches.push({
          id: `${Date.now()}-${i}-${Math.random().toString(36).slice(2, 7)}`,
          filename: file.name,
          preview: res,
        });
      } catch (err) {
        failedFiles.push(`${file.name}: ${String(err)}`);
      }
    }

    setScanProgress("");
    setLoading(false);

    if (addedBatches.length > 0) {
      setBatches((prev) => [...prev, ...addedBatches]);
      setDrafts((prev) => {
        const next = { ...prev };
        for (const batch of addedBatches) {
          for (const r of batch.preview.rows) {
            const key = makeDedupKey(r);
            if (next[key]) continue;
            const fyShort = r.financial_year
              ? `${r.financial_year.slice(2, 4)}-${r.financial_year.slice(7, 9)}`
              : "";
            const defaultBillNo = r.raw_bill_no
              ? fyShort && !/\/\d{2}-\d{2}$/.test(r.raw_bill_no)
                ? `${r.raw_bill_no}/${fyShort}`
                : r.raw_bill_no
              : r.numeric_bill_no;
            next[key] = {
              selected: !r.already_exists,
              billNo: defaultBillNo,
              billType: r.suggested_bill_type,
              purpose: r.suggested_purpose,
              description: r.suggested_description,
              byTransfer: r.by_transfer,
              withoutBeneficiary: r.without_beneficiary,
            };
          }
        }
        return next;
      });
    }

    const totalAddedMissing = addedBatches.reduce(
      (s, b) => s + b.preview.missing_count,
      0
    );
    if (totalAddedMissing > 0) {
      setFilterMode("MISSING");
    }
    if (failedFiles.length > 0) {
      onNotify(
        `Scanned ${addedBatches.length} PDF(s), failed ${failedFiles.length}: ${failedFiles[0]}`,
        "error"
      );
    } else {
      onNotify(
        `Scanned ${addedBatches.length} PDF file(s) successfully (${totalAddedMissing} missing row(s) detected before de-duplication).`,
        totalAddedMissing > 0 ? "info" : "success"
      );
    }
  };

  const removeBatch = (id: string) => {
    setBatches((prev) => prev.filter((b) => b.id !== id));
    if (rawBatchId === id) setRawBatchId(null);
    if (sourceFilter === id) setSourceFilter("ALL");
  };

  const clearAllBatches = () => {
    setBatches([]);
    setDrafts({});
    setRawBatchId(null);
    setSourceFilter("ALL");
    setSummary(null);
  };

  // Deduplicate rows across all scanned PDFs
  const combinedRows: CombinedRow[] = useMemo(() => {
    const seen = new Set<string>();
    const out: CombinedRow[] = [];
    for (const batch of batches) {
      for (const r of batch.preview.rows) {
        const key = makeDedupKey(r);
        if (seen.has(key)) continue;
        seen.add(key);
        out.push({
          rowKey: key,
          sourceFile: batch.filename,
          sourceBatchId: batch.id,
          row: r,
        });
      }
    }
    return out;
  }, [batches]);

  const duplicateCountAcrossPdfs = useMemo(() => {
    const rawTotal = batches.reduce((s, b) => s + b.preview.rows.length, 0);
    return Math.max(0, rawTotal - combinedRows.length);
  }, [batches, combinedRows]);

  const existingTotal = useMemo(
    () => combinedRows.filter((x) => x.row.already_exists).length,
    [combinedRows]
  );
  const missingTotal = useMemo(
    () => combinedRows.filter((x) => !x.row.already_exists).length,
    [combinedRows]
  );

  const allWarnings = useMemo(() => {
    const list: { file: string; message: string }[] = [];
    for (const b of batches) {
      if (b.preview.total_parsed === 0) {
        list.push({
          file: b.filename,
          message:
            "0 bills could be parsed from this PDF. Do NOT assume no bills are missing — click the >_ icon on the file chip to inspect raw extracted text.",
        });
      }
      for (const w of b.preview.warnings) {
        list.push({ file: b.filename, message: w });
      }
    }
    return list;
  }, [batches]);

  const visibleRows = useMemo(() => {
    const q = search.trim().toLowerCase();
    return combinedRows.filter((item) => {
      if (sourceFilter !== "ALL" && item.sourceBatchId !== sourceFilter) return false;
      const r = item.row;
      if (filterMode === "MISSING" && r.already_exists) return false;
      if (filterMode === "EXISTS" && !r.already_exists) return false;
      if (!q) return true;
      return (
        r.raw_bill_no.toLowerCase().includes(q) ||
        r.numeric_bill_no.toLowerCase().includes(q) ||
        r.hoa_accounting.toLowerCase().includes(q) ||
        r.module.toLowerCase().includes(q) ||
        r.matched_bill_no.toLowerCase().includes(q) ||
        item.sourceFile.toLowerCase().includes(q)
      );
    });
  }, [combinedRows, filterMode, sourceFilter, search]);

  const selectedMissing = useMemo(
    () =>
      combinedRows.filter(
        (item) => !item.row.already_exists && drafts[item.rowKey]?.selected
      ),
    [combinedRows, drafts]
  );

  const toggleAllVisibleMissing = (checked: boolean) => {
    setDrafts((prev) => {
      const next = { ...prev };
      for (const item of visibleRows) {
        if (item.row.already_exists) continue;
        if (next[item.rowKey]) {
          next[item.rowKey] = { ...next[item.rowKey], selected: checked };
        }
      }
      return next;
    });
  };

  const handleCommit = async () => {
    if (selectedMissing.length === 0) return;
    setCommitting(true);
    try {
      const payload: Eb02CommitBillInput[] = selectedMissing.map((item) => {
        const d = drafts[item.rowKey];
        const r = item.row;
        return {
          raw_bill_no: r.raw_bill_no,
          bill_no: d.billNo.trim(),
          bill_date: r.bill_date,
          financial_year: r.financial_year || financialYear,
          hoa_accounting: r.hoa_accounting,
          bill_type: d.billType,
          purpose_text: d.purpose.trim(),
          description: d.description.trim(),
          gross_amount: r.gross_amount,
          by_transfer: Number(d.byTransfer) || 0,
          without_beneficiary: d.withoutBeneficiary || d.billType === "BENEFICIARY",
          reference_no: r.reference_no,
          tr_form_no: r.tr_form_no,
          module: r.module,
          token_no: r.token_no || "",
          token_date: r.token_date || "",
          tv_no: r.tv_no || "",
          tv_date: r.tv_date || "",
          cheque_no: r.cheque_no || "",
        };
      });
      const res = await api.commitEb02Bills(payload);
      setSummary(res);
      onNotify(
        `Added ${res.inserted_count} missing bill(s) to SQLite (${res.skipped_existing_count} skipped).`,
        res.inserted_count > 0 ? "success" : "info"
      );
      if (res.inserted_count > 0) {
        onDataChanged();
        const addedKeys = new Set(selectedMissing.map((x) => x.rowKey));
        setBatches((prev) =>
          prev.map((batch) => {
            const updatedRows = batch.preview.rows.map((r) => {
              const k = makeDedupKey(r);
              if (!addedKeys.has(k)) return r;
              const d = drafts[k];
              return {
                ...r,
                already_exists: true,
                matched_bill_no: d?.billNo || r.raw_bill_no,
                matched_bill_type: d?.billType || r.suggested_bill_type,
              };
            });
            return {
              ...batch,
              preview: {
                ...batch.preview,
                rows: updatedRows,
                already_existing_count: updatedRows.filter((x) => x.already_exists).length,
                missing_count: updatedRows.filter((x) => !x.already_exists).length,
              },
            };
          })
        );
      }
    } catch (err) {
      onNotify(`Commit failed: ${String(err)}`, "error");
    } finally {
      setCommitting(false);
    }
  };

  const matchedForSync = useMemo(
    () =>
      combinedRows.filter(
        (x) => x.row.already_exists && (x.row.matched_bill_id ?? 0) > 0 && x.row.reference_no
      ),
    [combinedRows]
  );

  const handleSyncTreasuryMetadata = async () => {
    if (matchedForSync.length === 0) return;
    setCommitting(true);
    try {
      const items = matchedForSync.map(({ row: r }) => ({
        bill_id: r.matched_bill_id || 0,
        reference_no: r.reference_no,
        tr_form_no: r.tr_form_no,
        module: r.module,
        token_no: r.token_no || "",
        token_date: r.token_date || "",
        tv_no: r.tv_no || "",
        tv_date: r.tv_date || "",
        cheque_no: r.cheque_no || "",
        mark_passed: true,
      }));
      const res = await api.reconcileEb02Bills(items);
      onNotify(
        `Synced Treasury metadata (TV/Token/Cheque/Ref) on ${res.updated_count} bill(s).`,
        res.errors.length > 0 ? "info" : "success"
      );
      if (res.updated_count > 0) onDataChanged();
    } catch (err) {
      onNotify(`Treasury sync failed: ${String(err)}`, "error");
    } finally {
      setCommitting(false);
    }
  };

  const rawBatch = batches.find((b) => b.id === rawBatchId) || null;

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-navy-900 flex items-center gap-2">
            <FileSearch className="w-5 h-5 text-indigo-700" />
            EB-02 Processed Bills Scanner (Multi-PDF)
          </h2>
          <p className="text-sm text-slate-500">
            Drop or select <strong>one or multiple</strong> WBIFMS Treasury{" "}
            <span className="font-mono">EB-02</span> PDFs together. Automatically de-duplicates across files, matches bills by{" "}
            <strong>numeric-only bill number</strong> (1–4 digits), and lets you add all missing bills in one click.
          </p>
        </div>
        {batches.length > 0 && (
          <button
            type="button"
            onClick={clearAllBatches}
            className="inline-flex items-center gap-1 px-3 py-1.5 text-xs font-medium bg-white border border-slate-300 rounded-lg text-slate-700 hover:bg-slate-50"
          >
            <Trash2 className="w-3.5 h-3.5" />
            Clear All ({batches.length})
          </button>
        )}
      </div>

      {/* Upload Dropzone */}
      <div
        onDragOver={(e) => {
          e.preventDefault();
          setDragging(true);
        }}
        onDragLeave={() => setDragging(false)}
        onDrop={(e) => {
          e.preventDefault();
          setDragging(false);
          if (e.dataTransfer.files && e.dataTransfer.files.length > 0) {
            void handleFiles(e.dataTransfer.files);
          }
        }}
        className={`rounded-xl border-2 border-dashed p-6 transition-colors ${
          dragging ? "border-indigo-500 bg-indigo-50/60" : "border-slate-300 bg-white"
        }`}
      >
        <input
          ref={inputRef}
          type="file"
          multiple
          accept=".pdf,application/pdf"
          onChange={(e) => {
            if (e.target.files && e.target.files.length > 0) {
              void handleFiles(e.target.files);
            }
            e.target.value = "";
          }}
          className="hidden"
        />
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-4">
            <div className="w-12 h-12 rounded-xl bg-indigo-50 border border-indigo-200 flex items-center justify-center text-indigo-700">
              <UploadCloud className="w-6 h-6" />
            </div>
            <div>
              <h3 className="font-semibold text-slate-800">
                Drop one or multiple EB-02 PDFs here or click Browse PDFs
              </h3>
              <p className="text-xs text-slate-500 mt-0.5">
                Auto-classifies: <strong>PBA</strong> → Beneficiary (without beneficiary rows),{" "}
                <strong>PNRDIOSMS</strong> → Standard (GP Staff Salary Bill),{" "}
                <strong>HRMS</strong> → Standard (Salary / Arrear / Bonus Bill),{" "}
                <strong>e-Billing</strong> → Standard (UNKNOWN).
              </p>
              {scanProgress && (
                <p className="text-xs font-mono text-indigo-700 mt-1">{scanProgress}</p>
              )}
            </div>
          </div>
          <button
            type="button"
            disabled={loading}
            onClick={() => inputRef.current?.click()}
            className="inline-flex items-center gap-1.5 px-4 py-2 text-sm font-semibold bg-indigo-600 text-white rounded-lg hover:bg-indigo-700 disabled:opacity-50"
          >
            <FileUp className="w-4 h-4" />
            {loading
              ? "Scanning..."
              : batches.length > 0
              ? "Add More PDFs"
              : "Browse PDFs (Multi)"}
          </button>
        </div>
      </div>

      {/* Scanned PDF Files Strip */}
      {batches.length > 0 && (
        <div className="flex flex-wrap gap-2">
          {batches.map((b) => (
            <div
              key={b.id}
              className="inline-flex items-center gap-2 px-3 py-1.5 rounded-lg bg-white border border-slate-200 shadow-sm text-xs"
            >
              <FileText className="w-3.5 h-3.5 text-indigo-600 shrink-0" />
              <span className="font-medium text-slate-800 max-w-[200px] truncate" title={b.filename}>
                {b.filename}
              </span>
              <span
                className={`text-[10px] font-mono ${
                  b.preview.total_parsed === 0
                    ? "px-1.5 py-0.5 rounded bg-rose-50 text-rose-700 border border-rose-200 font-semibold"
                    : "text-slate-500"
                }`}
              >
                {b.preview.total_parsed} parsed
              </span>
              <span
                className={`text-[10px] font-mono px-1.5 py-0.5 rounded border ${
                  b.preview.total_parsed === 0
                    ? "bg-slate-50 text-slate-400 border-slate-200"
                    : b.preview.missing_count > 0
                    ? "bg-amber-50 text-amber-800 border-amber-200"
                    : "bg-emerald-50 text-emerald-700 border-emerald-200"
                }`}
              >
                {b.preview.missing_count} missing
              </span>
              <button
                type="button"
                onClick={() => setRawBatchId((prev) => (prev === b.id ? null : b.id))}
                title="Inspect raw extracted PDF text"
                className="p-0.5 text-slate-400 hover:text-indigo-700"
              >
                <Terminal className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                onClick={() => removeBatch(b.id)}
                title="Remove this PDF from batch"
                className="p-0.5 text-slate-400 hover:text-rose-600"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          ))}
        </div>
      )}

      {summary && (
        <div className="rounded-xl border border-emerald-200 bg-emerald-50 p-4 text-sm text-emerald-900 space-y-1">
          <div className="flex items-center gap-2 font-semibold">
            <CheckCircle2 className="w-4 h-4 text-emerald-700" />
            Import Complete: {summary.inserted_count} bill(s) added · {summary.skipped_existing_count} skipped
          </div>
          {summary.errors.length > 0 && (
            <ul className="list-disc pl-6 text-xs text-amber-900">
              {summary.errors.map((e, i) => (
                <li key={i}>{e}</li>
              ))}
            </ul>
          )}
        </div>
      )}

      {batches.length > 0 && (
        <div className="space-y-4">
          {/* KPIs */}
          <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
            <div className="bg-white border border-slate-200 rounded-xl p-3.5 shadow-sm">
              <p className="text-[11px] uppercase text-slate-500">PDFs Scanned</p>
              <p className="text-xl font-bold font-mono text-navy-900 mt-0.5">
                {batches.length}
              </p>
              {duplicateCountAcrossPdfs > 0 && (
                <p className="text-[11px] text-indigo-600">
                  {duplicateCountAcrossPdfs} duplicate(s) merged
                </p>
              )}
            </div>
            <div className="bg-white border border-slate-200 rounded-xl p-3.5 shadow-sm">
              <p className="text-[11px] uppercase text-slate-500">Unique Parsed Bills</p>
              <p className="text-xl font-bold font-mono text-slate-900 mt-0.5">
                {combinedRows.length}
              </p>
            </div>
            <div className="bg-emerald-50/60 border border-emerald-200 rounded-xl p-3.5 shadow-sm">
              <p className="text-[11px] uppercase text-emerald-800">Already in DB</p>
              <p className="text-xl font-bold font-mono text-emerald-800 mt-0.5">
                {existingTotal}
              </p>
            </div>
            <div className="bg-amber-50/70 border border-amber-300 rounded-xl p-3.5 shadow-sm">
              <p className="text-[11px] uppercase text-amber-900">Missing (Ready to Add)</p>
              <p className="text-xl font-bold font-mono text-amber-900 mt-0.5">
                {missingTotal}
              </p>
            </div>
          </div>

          {allWarnings.length > 0 && (
            <div className="rounded-xl border border-amber-300 bg-amber-50 p-3 text-xs text-amber-900 space-y-1 max-h-40 overflow-y-auto">
              {allWarnings.map((w, i) => (
                <div key={i} className="flex items-start gap-1.5">
                  <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                  <span>
                    <strong className="font-mono">{w.file}:</strong> {w.message}
                  </span>
                </div>
              ))}
            </div>
          )}

          {rawBatch && (
            <div className="rounded-xl overflow-hidden border border-slate-700">
              <div className="px-4 py-2 bg-slate-800 text-slate-200 text-xs flex items-center justify-between">
                <span className="font-mono">Raw Text: {rawBatch.filename}</span>
                <button
                  type="button"
                  onClick={() => setRawBatchId(null)}
                  className="text-slate-400 hover:text-white"
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              </div>
              <pre className="p-4 bg-slate-900 text-emerald-300 text-xs overflow-x-auto max-h-56 font-mono">
                {rawBatch.preview.raw_text_preview}
              </pre>
            </div>
          )}

          {/* Toolbar & Combined Table */}
          <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
            <div className="p-4 border-b border-slate-200 flex flex-wrap items-center justify-between gap-3">
              <div className="flex flex-wrap items-center gap-2">
                {(["MISSING", "ALL", "EXISTS"] as const).map((m) => (
                  <button
                    key={m}
                    type="button"
                    onClick={() => setFilterMode(m)}
                    className={`px-3 py-1.5 text-xs font-semibold rounded-lg border ${
                      filterMode === m
                        ? "bg-navy-900 text-white border-navy-900"
                        : "bg-white text-slate-700 border-slate-300 hover:bg-slate-50"
                    }`}
                  >
                    {m === "MISSING"
                      ? `Missing (${missingTotal})`
                      : m === "EXISTS"
                      ? `Already in DB (${existingTotal})`
                      : `All (${combinedRows.length})`}
                  </button>
                ))}
                {batches.length > 1 && (
                  <select
                    value={sourceFilter}
                    onChange={(e) => setSourceFilter(e.target.value)}
                    className="px-2.5 py-1.5 text-xs bg-white border border-slate-300 rounded-lg text-slate-700"
                  >
                    <option value="ALL">All PDFs ({batches.length})</option>
                    {batches.map((b) => (
                      <option key={b.id} value={b.id}>
                        {b.filename}
                      </option>
                    ))}
                  </select>
                )}
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <div className="relative w-full sm:w-64">
                  <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
                  <input
                    type="text"
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                    placeholder="Search bill no, HOA, file..."
                    className="w-full pl-8 pr-3 py-1.5 text-xs border border-slate-300 rounded-lg"
                  />
                </div>
                <button
                  type="button"
                  disabled={matchedForSync.length === 0 || committing}
                  onClick={() => void handleSyncTreasuryMetadata()}
                  className="inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-semibold bg-indigo-700 text-white rounded-lg hover:bg-indigo-800 disabled:opacity-40"
                  title="Update matched DB bills with TV No, TV Date, Token No, Token Date, Cheque No & Reference No and mark Passed"
                >
                  <CheckCircle2 className="w-3.5 h-3.5" />
                  Sync Treasury ({matchedForSync.length})
                </button>
                <button
                  type="button"
                  disabled={selectedMissing.length === 0 || committing}
                  onClick={() => void handleCommit()}
                  className="inline-flex items-center gap-1.5 px-4 py-1.5 text-xs font-semibold bg-emerald-700 text-white rounded-lg hover:bg-emerald-800 disabled:opacity-40"
                >
                  <PlusCircle className="w-3.5 h-3.5" />
                  {committing
                    ? "Adding Bills..."
                    : `Add ${selectedMissing.length} Missing Bill(s)`}
                </button>
              </div>
            </div>

            <div className="overflow-x-auto">
              <table className="w-full text-xs">
                <thead className="bg-slate-50 text-slate-600 uppercase border-b">
                  <tr>
                    <th className="py-2 px-2 text-center w-8">
                      <input
                        type="checkbox"
                        checked={
                          visibleRows.some((x) => !x.row.already_exists) &&
                          visibleRows
                            .filter((x) => !x.row.already_exists)
                            .every((x) => drafts[x.rowKey]?.selected)
                        }
                        onChange={(e) => toggleAllVisibleMissing(e.target.checked)}
                      />
                    </th>
                    {batches.length > 1 && (
                      <th className="py-2 px-2 text-left">Source PDF</th>
                    )}
                    <th className="py-2 px-2 text-left">Sl.</th>
                    <th className="py-2 px-2 text-left">PDF Bill No</th>
                    <th className="py-2 px-2 text-left">Num</th>
                    <th className="py-2 px-2 text-left">Date</th>
                    <th className="py-2 px-2 text-left">Module</th>
                    <th className="py-2 px-2 text-left">HOA</th>
                    <th className="py-2 px-2 text-right">Gross</th>
                    <th className="py-2 px-2 text-right">By Transfer</th>
                    <th className="py-2 px-2 text-right">Net</th>
                    <th className="py-2 px-2 text-left">Status / Save As</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {visibleRows.length === 0 ? (
                    <tr>
                      <td
                        colSpan={batches.length > 1 ? 12 : 11}
                        className="py-8 text-center text-slate-400"
                      >
                        No rows match the current filter.
                      </td>
                    </tr>
                  ) : (
                    visibleRows.map(({ rowKey: k, sourceFile, row: r }) => {
                      const d = drafts[k];
                      return (
                        <tr
                          key={k}
                          className={r.already_exists ? "bg-emerald-50/30" : "hover:bg-slate-50"}
                        >
                          <td className="py-2 px-2 text-center">
                            {!r.already_exists && d && (
                              <input
                                type="checkbox"
                                checked={d.selected}
                                onChange={(e) =>
                                  setDrafts((prev) => ({
                                    ...prev,
                                    [k]: { ...prev[k], selected: e.target.checked },
                                  }))
                                }
                              />
                            )}
                          </td>
                          {batches.length > 1 && (
                            <td
                              className="py-2 px-2 text-[10px] font-mono text-slate-500 max-w-[140px] truncate"
                              title={sourceFile}
                            >
                              {sourceFile}
                            </td>
                          )}
                          <td className="py-2 px-2 font-mono text-slate-500">{r.sl_no}</td>
                          <td className="py-2 px-2 font-mono font-semibold text-navy-900">
                            {r.raw_bill_no}
                          </td>
                          <td className="py-2 px-2 font-mono text-slate-600">
                            {r.numeric_bill_no || "—"}
                          </td>
                          <td className="py-2 px-2 whitespace-nowrap">{r.bill_date}</td>
                          <td className="py-2 px-2 whitespace-nowrap">
                            <span
                              className={`px-1.5 py-0.5 rounded text-[10px] font-semibold ${
                                r.module === "HRMS"
                                  ? "bg-violet-50 text-violet-800 border border-violet-200"
                                  : "bg-sky-50 text-sky-800 border border-sky-200"
                              }`}
                            >
                              {r.module}
                            </span>
                          </td>
                          <td className="py-2 px-2 font-mono">{r.hoa_accounting}</td>
                          <td className="py-2 px-2 text-right font-mono">
                            {formatINR(r.gross_amount)}
                          </td>
                          <td className="py-2 px-2 text-right font-mono text-amber-700">
                            {formatINR(r.by_transfer)}
                          </td>
                          <td className="py-2 px-2 text-right font-mono font-semibold text-emerald-700">
                            {formatINR(r.net_amount)}
                          </td>
                          <td className="py-2 px-2 min-w-[260px]">
                            {r.already_exists ? (
                              <div className="space-y-1">
                                <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-emerald-100 text-emerald-800 text-[10px] font-semibold">
                                  <CheckCircle2 className="w-3 h-3" />
                                  Exists: {r.matched_bill_no} ({r.matched_bill_type})
                                </span>
                                {(r.tv_no || r.token_no || r.cheque_no) && (
                                  <div className="text-[10px] font-mono text-slate-500">
                                    {r.tv_no ? `TV ${r.tv_no}` : ""}
                                    {r.token_no ? ` · Tok ${r.token_no}` : ""}
                                    {r.cheque_no ? ` · Chq ${r.cheque_no}` : ""}
                                  </div>
                                )}
                                {r.mismatch_fields && r.mismatch_fields.length > 0 && (
                                  <div className="text-[10px] text-rose-700 font-semibold flex items-start gap-1">
                                    <AlertTriangle className="w-3 h-3 shrink-0 mt-0.5" />
                                    <span>Mismatch: {r.mismatch_fields.join(" | ")}</span>
                                  </div>
                                )}
                              </div>
                            ) : d ? (
                              <div className="space-y-1">
                                <div className="flex items-center gap-1">
                                  <input
                                    type="text"
                                    value={d.billNo}
                                    onChange={(e) =>
                                      setDrafts((prev) => ({
                                        ...prev,
                                        [k]: { ...prev[k], billNo: e.target.value },
                                      }))
                                    }
                                    className="w-28 px-1.5 py-0.5 border border-slate-300 rounded font-mono text-[11px]"
                                    title="Bill No to save"
                                  />
                                  <select
                                    value={d.billType}
                                    onChange={(e) =>
                                      setDrafts((prev) => ({
                                        ...prev,
                                        [k]: {
                                          ...prev[k],
                                          billType: e.target.value,
                                          withoutBeneficiary: e.target.value === "BENEFICIARY",
                                        },
                                      }))
                                    }
                                    className="px-1.5 py-0.5 border border-slate-300 rounded text-[11px] bg-white font-semibold"
                                  >
                                    <option value="STANDARD">STANDARD</option>
                                    <option value="BENEFICIARY">PBA (No Ben.)</option>
                                  </select>
                                </div>
                                <input
                                  type="text"
                                  value={d.purpose}
                                  onChange={(e) =>
                                    setDrafts((prev) => ({
                                      ...prev,
                                      [k]: { ...prev[k], purpose: e.target.value },
                                    }))
                                  }
                                  placeholder="Purpose"
                                  className="w-full px-1.5 py-0.5 border border-slate-200 rounded text-[11px]"
                                />
                              </div>
                            ) : null}
                          </td>
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
