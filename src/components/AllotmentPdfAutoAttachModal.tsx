import React, { useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  FileArchive,
  FileCheck2,
  FolderOpen,
  ShieldCheck,
  UploadCloud,
  X,
} from "lucide-react";
import { api } from "../api/client";
import type {
  AllotmentPdfAutoAttachLink,
  AllotmentPdfAutoAttachSummary,
  AllotmentPdfAutoMatchPreviewResponse,
} from "../types/wbifms";
import { formatINR } from "../utils/format";

interface AllotmentPdfAutoAttachModalProps {
  financialYear: string;
  onClose: () => void;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onAttached: () => void;
}

export const AllotmentPdfAutoAttachModal: React.FC<AllotmentPdfAutoAttachModalProps> = ({
  financialYear,
  onClose,
  onNotify,
  onAttached,
}) => {
  const folderInputRef = useRef<HTMLInputElement | null>(null);
  const zipInputRef = useRef<HTMLInputElement | null>(null);

  const [files, setFiles] = useState<File[]>([]);
  const [dragging, setDragging] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [committing, setCommitting] = useState(false);
  const [preview, setPreview] = useState<AllotmentPdfAutoMatchPreviewResponse | null>(null);
  const [selectedLinks, setSelectedLinks] = useState<Record<string, boolean>>({});
  const [overwriteExisting, setOverwriteExisting] = useState(false);
  const [fillBlankMemo, setFillBlankMemo] = useState(true);
  const [fillBlankRemarks, setFillBlankRemarks] = useState(false);
  const [summary, setSummary] = useState<AllotmentPdfAutoAttachSummary | null>(null);
  const [statusFilter, setStatusFilter] = useState<"ALL" | "MATCHED" | "ISSUES">("ALL");

  const linkKey = (filename: string, allotmentKey: string) => `${filename}::${allotmentKey}`;

  const runPreview = async (incoming: File[]) => {
    const valid = incoming.filter((f) => {
      const n = f.name.toLowerCase();
      return n.endsWith(".pdf") || n.endsWith(".zip");
    });
    if (valid.length === 0) {
      onNotify("Select a folder containing PDFs or a single .zip archive.", "error");
      return;
    }

    setFiles(valid);
    setPreview(null);
    setSummary(null);
    setScanning(true);
    try {
      const res = await api.previewAllotmentPdfAutoMatch(valid, financialYear);
      setPreview(res);
      const sel: Record<string, boolean> = {};
      for (const f of res.files) {
        for (const m of f.matches) {
          sel[linkKey(f.filename, m.allotment_key)] = !m.already_has_pdf;
        }
      }
      setSelectedLinks(sel);
      onNotify(
        `Scanned ${res.total_files_scanned} PDF(s): ${res.matched_files} matched (${res.total_row_links} row link(s)).`,
        res.matched_files > 0 ? "success" : "info"
      );
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setScanning(false);
    }
  };

  const linksToCommit: AllotmentPdfAutoAttachLink[] = useMemo(() => {
    if (!preview) return [];
    const out: AllotmentPdfAutoAttachLink[] = [];
    for (const f of preview.files) {
      for (const m of f.matches) {
        if (!selectedLinks[linkKey(f.filename, m.allotment_key)]) continue;
        out.push({
          filename: f.filename,
          allotment_key: m.allotment_key,
          fill_memo_no: f.extracted_memo_no,
          fill_remarks: f.extracted_remarks,
        });
      }
    }
    return out;
  }, [preview, selectedLinks]);

  const handleCommit = async () => {
    if (!preview || linksToCommit.length === 0) return;
    setCommitting(true);
    try {
      const res = await api.commitAllotmentPdfAutoMatch(files, linksToCommit, {
        overwriteExisting,
        fillBlankMemo,
        fillBlankRemarks,
      });
      setSummary(res);
      onNotify(
        `Attached ${res.attached_count} PDF(s), filled ${res.memo_filled_count} memo(s) & ${res.remarks_filled_count} remark(s).`,
        res.errors.length > 0 ? "info" : "success"
      );
      if (res.attached_count > 0 || res.memo_filled_count > 0 || res.remarks_filled_count > 0) {
        onAttached();
      }
    } catch (err) {
      onNotify(`Auto-attach failed: ${String(err)}`, "error");
    } finally {
      setCommitting(false);
    }
  };

  const visibleFiles = useMemo(() => {
    if (!preview) return [];
    if (statusFilter === "MATCHED") return preview.files.filter((f) => f.status === "MATCHED");
    if (statusFilter === "ISSUES") return preview.files.filter((f) => f.status !== "MATCHED");
    return preview.files;
  }, [preview, statusFilter]);

  return (
    <div className="fixed inset-0 z-50 bg-slate-900/55 backdrop-blur-xs flex items-center justify-center p-4">
      <div className="bg-white rounded-2xl shadow-2xl border border-slate-200 w-full max-w-6xl max-h-[90vh] flex flex-col overflow-hidden">
        {/* Header */}
        <div className="px-5 py-3.5 bg-navy-900 text-white flex items-center justify-between">
          <div>
            <h3 className="text-base font-bold flex items-center gap-2">
              <FileCheck2 className="w-5 h-5 text-emerald-300" />
              Smart Allotment PDF Folder / ZIP Auto-Attach
            </h3>
            <p className="text-xs text-slate-300 mt-0.5 flex items-center gap-1.5">
              <ShieldCheck className="w-3.5 h-3.5 text-emerald-300" />
              Strict Rule: <strong>DDO Code (mandatory)</strong> + <strong>HOA</strong> +{" "}
              <strong>Exact Amount</strong> + <strong>Date (±2 days max)</strong>
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg hover:bg-white/10 text-slate-300 hover:text-white"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Body */}
        <div className="p-5 overflow-y-auto space-y-4 flex-1">
          {/* Upload Area */}
          <div
            onDragOver={(e) => {
              e.preventDefault();
              setDragging(true);
            }}
            onDragLeave={() => setDragging(false)}
            onDrop={(e) => {
              e.preventDefault();
              setDragging(false);
              if (e.dataTransfer.files?.length) {
                void runPreview(Array.from(e.dataTransfer.files));
              }
            }}
            className={`rounded-xl border-2 border-dashed p-5 transition-colors ${
              dragging ? "border-indigo-500 bg-indigo-50/70" : "border-slate-300 bg-slate-50/70"
            }`}
          >
            <input
              ref={folderInputRef}
              type="file"
              multiple
              // @ts-expect-error webkitdirectory is supported by Chromium/Edge/Firefox
              webkitdirectory=""
              accept=".pdf"
              className="hidden"
              onChange={(e) => {
                if (e.target.files?.length) void runPreview(Array.from(e.target.files));
                e.target.value = "";
              }}
            />
            <input
              ref={zipInputRef}
              type="file"
              accept=".zip,.pdf"
              multiple
              className="hidden"
              onChange={(e) => {
                if (e.target.files?.length) void runPreview(Array.from(e.target.files));
                e.target.value = "";
              }}
            />
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div className="flex items-center gap-3">
                <div className="w-11 h-11 rounded-xl bg-white border border-slate-200 flex items-center justify-center text-indigo-600 shadow-xs">
                  <UploadCloud className="w-6 h-6" />
                </div>
                <div>
                  <p className="text-sm font-semibold text-slate-800">
                    Drop PDFs or a ZIP archive, or choose a folder
                  </p>
                  <p className="text-xs text-slate-500">
                    Supports single-allotment orders, multi-DDO sub-allotment orders (like{" "}
                    <span className="font-mono">281/DM</span>), and Windows Explorer compressed{" "}
                    <span className="font-mono">.zip</span> archives.
                  </p>
                </div>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  disabled={scanning}
                  onClick={() => folderInputRef.current?.click()}
                  className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-semibold bg-indigo-600 text-white rounded-lg hover:bg-indigo-700 disabled:opacity-50"
                >
                  <FolderOpen className="w-4 h-4" />
                  {scanning ? "Scanning..." : "Choose Folder"}
                </button>
                <button
                  type="button"
                  disabled={scanning}
                  onClick={() => zipInputRef.current?.click()}
                  className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-semibold bg-white border border-slate-300 text-slate-700 rounded-lg hover:bg-slate-100 disabled:opacity-50"
                >
                  <FileArchive className="w-4 h-4" />
                  Browse PDFs / ZIP
                </button>
              </div>
            </div>
          </div>

          {summary && (
            <div className="rounded-xl border border-emerald-200 bg-emerald-50 p-3.5 text-xs text-emerald-900 space-y-1">
              <div className="font-bold flex items-center gap-1.5">
                <CheckCircle2 className="w-4 h-4 text-emerald-700" />
                Attached {summary.attached_count} PDF link(s) · Skipped {summary.skipped_existing_count} existing · Memo filled: {summary.memo_filled_count} · Remarks filled: {summary.remarks_filled_count}
              </div>
              {summary.errors.length > 0 && (
                <ul className="list-disc pl-5 text-amber-900">
                  {summary.errors.map((e, i) => (
                    <li key={i}>{e}</li>
                  ))}
                </ul>
              )}
            </div>
          )}

          {preview && (
            <>
              {/* KPI Summary */}
              <div className="grid grid-cols-2 md:grid-cols-5 gap-2.5 text-center">
                <div className="rounded-lg border border-slate-200 p-2.5 bg-white">
                  <p className="text-[10px] uppercase text-slate-500">DDO Verified</p>
                  <p className="text-sm font-mono font-bold text-navy-900 mt-0.5">
                    {preview.configured_ddo_code}
                  </p>
                </div>
                <div className="rounded-lg border border-slate-200 p-2.5 bg-white">
                  <p className="text-[10px] uppercase text-slate-500">PDFs Scanned</p>
                  <p className="text-lg font-mono font-bold text-slate-900">
                    {preview.total_files_scanned}
                  </p>
                </div>
                <div className="rounded-lg border border-emerald-200 p-2.5 bg-emerald-50">
                  <p className="text-[10px] uppercase text-emerald-800">Matched Files</p>
                  <p className="text-lg font-mono font-bold text-emerald-800">
                    {preview.matched_files}{" "}
                    <span className="text-xs font-normal">({preview.total_row_links} links)</span>
                  </p>
                </div>
                <div className="rounded-lg border border-rose-200 p-2.5 bg-rose-50">
                  <p className="text-[10px] uppercase text-rose-800">DDO Mismatch</p>
                  <p className="text-lg font-mono font-bold text-rose-800">
                    {preview.ddo_mismatch_files}
                  </p>
                </div>
                <div className="rounded-lg border border-amber-200 p-2.5 bg-amber-50">
                  <p className="text-[10px] uppercase text-amber-800">Unmatched / Scanned</p>
                  <p className="text-lg font-mono font-bold text-amber-800">
                    {preview.unmatched_files + preview.no_text_files}
                  </p>
                </div>
              </div>

              {/* Controls */}
              <div className="flex flex-wrap items-center justify-between gap-3 bg-slate-50 border border-slate-200 rounded-xl px-3.5 py-2.5 text-xs">
                <div className="flex flex-wrap items-center gap-3">
                  <label className="inline-flex items-center gap-1.5 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={overwriteExisting}
                      onChange={(e) => {
                        const checked = e.target.checked;
                        setOverwriteExisting(checked);
                        if (checked) {
                          setSelectedLinks((prev) => {
                            const next = { ...prev };
                            for (const f of preview.files) {
                              for (const m of f.matches) {
                                next[linkKey(f.filename, m.allotment_key)] = true;
                              }
                            }
                            return next;
                          });
                        }
                      }}
                    />
                    Overwrite existing PDFs
                  </label>
                  <label className="inline-flex items-center gap-1.5 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={fillBlankMemo}
                      onChange={(e) => setFillBlankMemo(e.target.checked)}
                    />
                    Fill blank Memo No
                  </label>
                  <label className="inline-flex items-center gap-1.5 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={fillBlankRemarks}
                      onChange={(e) => setFillBlankRemarks(e.target.checked)}
                    />
                    Fill blank Remarks
                  </label>
                </div>
                <div className="flex items-center gap-1.5">
                  {(["ALL", "MATCHED", "ISSUES"] as const).map((mode) => (
                    <button
                      key={mode}
                      type="button"
                      onClick={() => setStatusFilter(mode)}
                      className={`px-2.5 py-1 rounded-md text-[11px] font-semibold border ${
                        statusFilter === mode
                          ? "bg-navy-900 text-white border-navy-900"
                          : "bg-white text-slate-600 border-slate-300"
                      }`}
                    >
                      {mode}
                    </button>
                  ))}
                </div>
              </div>

              {/* Preview Table */}
              <div className="border border-slate-200 rounded-xl overflow-hidden">
                <table className="w-full text-xs">
                  <thead className="bg-slate-50 border-b text-slate-600 uppercase">
                    <tr>
                      <th className="py-2 px-3 text-left">PDF File</th>
                      <th className="py-2 px-3 text-left">Status</th>
                      <th className="py-2 px-3 text-left">Memo / Dates</th>
                      <th className="py-2 px-3 text-left">Matched Allotment Row(s)</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-100">
                    {visibleFiles.map((f) => (
                      <tr key={f.filename} className="align-top hover:bg-slate-50/70">
                        <td className="py-2 px-3 font-mono font-semibold text-slate-800 max-w-[220px] break-all">
                          {f.filename}
                          <div className="text-[10px] font-normal text-slate-400">
                            {(f.size_bytes / 1024).toFixed(1)} KB
                          </div>
                        </td>
                        <td className="py-2 px-3 whitespace-nowrap">
                          {f.status === "MATCHED" ? (
                            <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-emerald-100 text-emerald-800 text-[10px] font-semibold">
                              <CheckCircle2 className="w-3 h-3" />
                              Matched ({f.matches.length})
                            </span>
                          ) : f.status === "DDO_MISMATCH" ? (
                            <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-rose-100 text-rose-800 text-[10px] font-semibold">
                              <AlertTriangle className="w-3 h-3" />
                              DDO Mismatch
                            </span>
                          ) : (
                            <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-amber-100 text-amber-800 text-[10px] font-semibold">
                              <AlertTriangle className="w-3 h-3" />
                              {f.status}
                            </span>
                          )}
                        </td>
                        <td className="py-2 px-3 text-[11px] text-slate-600 max-w-[180px]">
                          {f.extracted_memo_no && (
                            <div className="font-mono font-semibold text-slate-800">
                              Memo: {f.extracted_memo_no}
                            </div>
                          )}
                          {f.extracted_dates.length > 0 && (
                            <div className="text-slate-500">
                              {f.extracted_dates.slice(0, 3).join(", ")}
                            </div>
                          )}
                        </td>
                        <td className="py-2 px-3 space-y-1.5">
                          {f.matches.length === 0 ? (
                            <span className="text-[11px] text-slate-500">{f.message}</span>
                          ) : (
                            f.matches.map((m) => {
                              const k = linkKey(f.filename, m.allotment_key);
                              const checked = !!selectedLinks[k];
                              return (
                                <label
                                  key={k}
                                  className={`flex items-start gap-2 p-2 rounded-lg border cursor-pointer ${
                                    checked
                                      ? "bg-emerald-50/50 border-emerald-200"
                                      : "bg-white border-slate-200"
                                  }`}
                                >
                                  <input
                                    type="checkbox"
                                    checked={checked}
                                    onChange={(e) =>
                                      setSelectedLinks((prev) => ({
                                        ...prev,
                                        [k]: e.target.checked,
                                      }))
                                    }
                                    className="mt-0.5"
                                  />
                                  <div className="flex-1 min-w-0 text-[11px]">
                                    <div className="flex flex-wrap items-center gap-1.5">
                                      <span className="font-mono font-bold text-navy-900">
                                        ID {m.wbifms_allotment_id}
                                      </span>
                                      <span className="font-mono text-slate-600">
                                        {m.hoa_accounting}
                                      </span>
                                      <span className="font-mono font-semibold text-emerald-700">
                                        {formatINR(m.allotted_amount)}
                                      </span>
                                      <span className="text-slate-500">{m.allotment_date}</span>
                                      <span
                                        className={`px-1.5 py-0.5 rounded text-[10px] font-semibold ${
                                          m.date_diff_days === 0
                                            ? "bg-emerald-100 text-emerald-800"
                                            : "bg-amber-100 text-amber-800"
                                        }`}
                                      >
                                        {m.date_diff_days === 0
                                          ? "Exact date"
                                          : `Date ${m.date_diff_days > 0 ? "+" : ""}${m.date_diff_days}d`}
                                      </span>
                                      {m.already_has_pdf && (
                                        <span className="px-1.5 py-0.5 rounded bg-slate-200 text-slate-700 text-[10px] font-semibold">
                                          Has PDF
                                        </span>
                                      )}
                                    </div>
                                    <div className="text-[10px] text-slate-400 mt-0.5">
                                      {m.match_reason}
                                    </div>
                                  </div>
                                </label>
                              );
                            })
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </>
          )}
        </div>

        {/* Footer */}
        <div className="px-5 py-3 bg-slate-50 border-t border-slate-200 flex items-center justify-between">
          <span className="text-xs text-slate-500">
            {preview
              ? `${linksToCommit.length} PDF-to-allotment link(s) selected`
              : "Upload a folder or ZIP to begin matching."}
          </span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-1.5 text-xs font-semibold bg-white border border-slate-300 text-slate-700 rounded-lg hover:bg-slate-100"
            >
              Close
            </button>
            <button
              type="button"
              disabled={linksToCommit.length === 0 || committing}
              onClick={() => void handleCommit()}
              className="px-4 py-1.5 text-xs font-semibold bg-emerald-700 text-white rounded-lg hover:bg-emerald-800 disabled:opacity-40"
            >
              {committing ? "Attaching..." : `Attach ${linksToCommit.length} Matched PDF(s)`}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
