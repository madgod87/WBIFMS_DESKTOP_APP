import React, { useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  FileArchive,
  FileCheck2,
  FilePlus2,
  Files,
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
  AllotmentPdfNewAllotmentCommit,
} from "../types/wbifms";
import { formatINR } from "../utils/format";

interface AllotmentPdfAutoAttachModalProps {
  financialYear: string;
  onClose: () => void;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onAttached: () => void;
}

interface EditableNewAllotment {
  filename: string;
  enabled: boolean;
  wbifms_allotment_id: string;
  hoa_accounting: string;
  financial_year: string;
  allotment_date: string;
  memo_no: string;
  agency_name: string;
  remarks: string;
  allotment_type: "E-BILLING" | "WBJIT";
  allotted_amount: number;
  extracted_amounts: number[];
}

export const AllotmentPdfAutoAttachModal: React.FC<AllotmentPdfAutoAttachModalProps> = ({
  financialYear,
  onClose,
  onNotify,
  onAttached,
}) => {
  const multiPdfInputRef = useRef<HTMLInputElement | null>(null);
  const folderInputRef = useRef<HTMLInputElement | null>(null);
  const zipInputRef = useRef<HTMLInputElement | null>(null);

  const [files, setFiles] = useState<File[]>([]);
  const [dragging, setDragging] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [committing, setCommitting] = useState(false);
  const [preview, setPreview] = useState<AllotmentPdfAutoMatchPreviewResponse | null>(null);
  const [selectedLinks, setSelectedLinks] = useState<Record<string, boolean>>({});
  const [newDrafts, setNewDrafts] = useState<Record<string, EditableNewAllotment>>({});
  const [overwriteExisting, setOverwriteExisting] = useState(false);
  const [fillBlankMemo, setFillBlankMemo] = useState(true);
  const [fillBlankRemarks, setFillBlankRemarks] = useState(true);
  const [summary, setSummary] = useState<AllotmentPdfAutoAttachSummary | null>(null);
  const [statusFilter, setStatusFilter] = useState<"ALL" | "MATCHED" | "NEW" | "ISSUES">("ALL");

  const linkKey = (filename: string, allotmentKey: string) => `${filename}::${allotmentKey}`;
  const draftKey = (filename: string, idx: number) => `${filename}::new::${idx}`;

  const runPreview = async (incoming: File[]) => {
    const valid = incoming.filter((f) => {
      const n = f.name.toLowerCase();
      return n.endsWith(".pdf") || n.endsWith(".zip");
    });
    if (valid.length === 0) {
      onNotify("Select one or more PDF files, a folder of PDFs, or a .zip archive.", "error");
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
      const drafts: Record<string, EditableNewAllotment> = {};
      for (const f of res.files) {
        for (const m of f.matches) {
          sel[linkKey(f.filename, m.allotment_key)] = !m.already_has_pdf;
        }
        const rawDrafts =
          f.suggested_new_allotments && f.suggested_new_allotments.length > 0
            ? f.suggested_new_allotments
            : f.status === "UNMATCHED" && f.ddo_matched && f.suggested_new_allotment
            ? [f.suggested_new_allotment]
            : [];
        if (f.ddo_matched && rawDrafts.length > 0) {
          rawDrafts.forEach((d, idx) => {
            drafts[draftKey(f.filename, idx)] = {
              filename: f.filename,
              enabled: false, // require user review before creating new allotment
              wbifms_allotment_id: d.wbifms_allotment_id || "",
              hoa_accounting: d.hoa_accounting || "",
              financial_year: d.financial_year || "",
              allotment_date: d.allotment_date || "",
              memo_no: d.memo_no || "",
              agency_name: d.agency_name || "",
              remarks: d.remarks || "",
              allotment_type: d.allotment_type === "WBJIT" ? "WBJIT" : "E-BILLING",
              allotted_amount: Number(d.allotted_amount) || 0,
              extracted_amounts: d.extracted_amounts || [],
            };
          });
        }
      }
      setSelectedLinks(sel);
      setNewDrafts(drafts);
      const newCount = Object.keys(drafts).length;
      onNotify(
        `Scanned ${res.total_files_scanned} PDF(s): ${res.matched_files} matched (${res.total_row_links} link(s))${
          newCount > 0 ? `, ${newCount} new allotment row(s) ready for review` : ""
        }.`,
        res.matched_files > 0 || newCount > 0 ? "success" : "info"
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

  const newAllotmentsToCommit: AllotmentPdfNewAllotmentCommit[] = useMemo(() => {
    const out: AllotmentPdfNewAllotmentCommit[] = [];
    for (const d of Object.values(newDrafts)) {
      if (!d.enabled) continue;
      out.push({
        filename: d.filename,
        wbifms_allotment_id: d.wbifms_allotment_id.trim(),
        hoa_accounting: d.hoa_accounting.trim(),
        financial_year: d.financial_year.trim(),
        allotment_date: d.allotment_date.trim(),
        memo_no: d.memo_no.trim(),
        agency_name: d.agency_name.trim(),
        remarks: d.remarks.trim(),
        allotment_type: d.allotment_type,
        allotted_amount: Number(d.allotted_amount) || 0,
      });
    }
    return out;
  }, [newDrafts]);

  const totalPendingActions = linksToCommit.length + newAllotmentsToCommit.length;

  const handleCommit = async () => {
    if (!preview || totalPendingActions === 0) return;
    // Validate enabled new allotments
    for (const item of newAllotmentsToCommit) {
      if (!item.wbifms_allotment_id) {
        onNotify(`Enter Allotment ID for '${item.filename}' before saving.`, "error");
        return;
      }
      if (!item.hoa_accounting) {
        onNotify(`Enter Head of Account for '${item.filename}' before saving.`, "error");
        return;
      }
      if (!item.allotment_date) {
        onNotify(`Enter Allotment Date (DD/MM/YYYY) for '${item.filename}' before saving.`, "error");
        return;
      }
      if (item.allotted_amount <= 0) {
        onNotify(`Enter a positive Allotted Amount for '${item.filename}' before saving.`, "error");
        return;
      }
    }

    setCommitting(true);
    try {
      const res = await api.commitAllotmentPdfAutoMatch(files, linksToCommit, {
        overwriteExisting,
        fillBlankMemo,
        fillBlankRemarks,
        newAllotments: newAllotmentsToCommit,
      });
      setSummary(res);
      const created = res.created_allotments_count ?? 0;
      onNotify(
        `Attached ${res.attached_count} PDF(s), created ${created} new allotment(s), filled ${res.memo_filled_count} memo(s) & ${res.remarks_filled_count} remark(s).`,
        res.errors.length > 0 ? "info" : "success"
      );
      if (
        res.attached_count > 0 ||
        created > 0 ||
        res.memo_filled_count > 0 ||
        res.remarks_filled_count > 0
      ) {
        onAttached();
      }
    } catch (err) {
      onNotify(`Auto-attach failed: ${String(err)}`, "error");
    } finally {
      setCommitting(false);
    }
  };

  const draftKeysByFile = useMemo(() => {
    const map: Record<string, string[]> = {};
    for (const [dk, d] of Object.entries(newDrafts)) {
      if (!map[d.filename]) map[d.filename] = [];
      map[d.filename].push(dk);
    }
    return map;
  }, [newDrafts]);

  const visibleFiles = useMemo(() => {
    if (!preview) return [];
    if (statusFilter === "MATCHED") return preview.files.filter((f) => f.status === "MATCHED");
    if (statusFilter === "NEW")
      return preview.files.filter((f) => (draftKeysByFile[f.filename]?.length || 0) > 0);
    if (statusFilter === "ISSUES")
      return preview.files.filter(
        (f) => f.status !== "MATCHED" && (draftKeysByFile[f.filename]?.length || 0) === 0
      );
    return preview.files;
  }, [preview, statusFilter, draftKeysByFile]);

  const updateDraft = <K extends keyof EditableNewAllotment>(
    dKey: string,
    key: K,
    value: EditableNewAllotment[K]
  ) => {
    setNewDrafts((prev) => ({
      ...prev,
      [dKey]: { ...prev[dKey], [key]: value },
    }));
  };

  const newCandidateKeys = Object.keys(newDrafts);
  const newCandidateCount = newCandidateKeys.length;
  const allNewSelected =
    newCandidateCount > 0 && newCandidateKeys.every((k) => newDrafts[k]?.enabled);
  const selectedNewCount = newCandidateKeys.filter((k) => newDrafts[k]?.enabled).length;

  const toggleAllNew = (enabled: boolean) => {
    setNewDrafts((prev) => {
      const next: Record<string, EditableNewAllotment> = {};
      for (const [k, d] of Object.entries(prev)) {
        next[k] = { ...d, enabled };
      }
      return next;
    });
  };

  const toggleAllMatched = (enabled: boolean) => {
    if (!preview) return;
    setSelectedLinks((prev) => {
      const next = { ...prev };
      for (const f of preview.files) {
        for (const m of f.matches) {
          if (enabled && m.already_has_pdf && !overwriteExisting) continue;
          next[linkKey(f.filename, m.allotment_key)] = enabled;
        }
      }
      return next;
    });
  };

  const visibleNewKeys = visibleFiles.flatMap((f) => draftKeysByFile[f.filename] || []);
  const allVisibleNewSelected =
    visibleNewKeys.length > 0 && visibleNewKeys.every((k) => newDrafts[k]?.enabled);

  return (
    <div className="fixed inset-0 z-50 bg-slate-900/55 backdrop-blur-xs flex items-center justify-center p-4">
      <div className="bg-white rounded-2xl shadow-2xl border border-slate-200 w-full max-w-6xl max-h-[90vh] flex flex-col overflow-hidden">
        {/* Header */}
        <div className="px-5 py-3.5 bg-navy-900 text-white flex items-center justify-between">
          <div>
            <h3 className="text-base font-bold flex items-center gap-2">
              <FileCheck2 className="w-5 h-5 text-emerald-300" />
              Smart Allotment PDF Auto-Attach &amp; New Entry
            </h3>
            <p className="text-xs text-slate-300 mt-0.5 flex items-center gap-1.5">
              <ShieldCheck className="w-3.5 h-3.5 text-emerald-300" />
              Rule: <strong>DDO Code (mandatory)</strong> + <strong>HOA</strong> +{" "}
              <strong>Exact Amount</strong> + <strong>Date (±5 days max)</strong>. Unmatched same-DDO PDFs can create new allotments after review.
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
              dragging ? "border-teal-500 bg-teal-50/70" : "border-slate-300 bg-slate-50/70"
            }`}
          >
            <input
              ref={multiPdfInputRef}
              type="file"
              accept=".pdf"
              multiple
              className="hidden"
              onChange={(e) => {
                if (e.target.files?.length) void runPreview(Array.from(e.target.files));
                e.target.value = "";
              }}
            />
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
              accept=".zip"
              className="hidden"
              onChange={(e) => {
                if (e.target.files?.length) void runPreview(Array.from(e.target.files));
                e.target.value = "";
              }}
            />
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div className="flex items-center gap-3">
                <div className="w-11 h-11 rounded-xl bg-white border border-slate-200 flex items-center justify-center text-teal-700 shadow-xs">
                  <UploadCloud className="w-6 h-6" />
                </div>
                <div>
                  <p className="text-sm font-semibold text-slate-800">
                    Select multiple PDFs, drop files here, or upload a ZIP / folder
                  </p>
                  <p className="text-xs text-slate-500">
                    Matches existing allotments automatically. If DDO matches but no row is found, edit &amp; approve the extracted new allotment entry.
                  </p>
                </div>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  disabled={scanning}
                  onClick={() => multiPdfInputRef.current?.click()}
                  className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-semibold bg-teal-700 text-white rounded-lg hover:bg-teal-800 disabled:opacity-50"
                >
                  <Files className="w-4 h-4" />
                  {scanning ? "Scanning..." : "Select Multiple PDFs"}
                </button>
                <button
                  type="button"
                  disabled={scanning}
                  onClick={() => zipInputRef.current?.click()}
                  className="inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold bg-white border border-slate-300 text-slate-700 rounded-lg hover:bg-slate-100 disabled:opacity-50"
                >
                  <FileArchive className="w-4 h-4" />
                  Upload ZIP
                </button>
                <button
                  type="button"
                  disabled={scanning}
                  onClick={() => folderInputRef.current?.click()}
                  className="inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold bg-white border border-slate-300 text-slate-700 rounded-lg hover:bg-slate-100 disabled:opacity-50"
                >
                  <FolderOpen className="w-4 h-4" />
                  Folder
                </button>
              </div>
            </div>
          </div>

          {summary && (
            <div className="rounded-xl border border-emerald-200 bg-emerald-50 p-3.5 text-xs text-emerald-900 space-y-1">
              <div className="font-bold flex items-center gap-1.5">
                <CheckCircle2 className="w-4 h-4 text-emerald-700" />
                Attached {summary.attached_count} PDF link(s) · Created{" "}
                {summary.created_allotments_count ?? 0} new allotment(s) · Skipped{" "}
                {summary.skipped_existing_count} existing · Memo filled: {summary.memo_filled_count}{" "}
                · Remarks filled: {summary.remarks_filled_count}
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
                <div className="rounded-lg border border-indigo-200 p-2.5 bg-indigo-50">
                  <p className="text-[10px] uppercase text-indigo-800">Ready as New</p>
                  <p className="text-lg font-mono font-bold text-indigo-800">
                    {newCandidateCount}
                  </p>
                </div>
                <div className="rounded-lg border border-rose-200 p-2.5 bg-rose-50">
                  <p className="text-[10px] uppercase text-rose-800">DDO / Scan Issues</p>
                  <p className="text-lg font-mono font-bold text-rose-800">
                    {preview.ddo_mismatch_files + preview.no_text_files}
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
                  {(
                    [
                      ["ALL", "All"],
                      ["MATCHED", `Matched (${preview.matched_files})`],
                      ["NEW", `New Entry (${newCandidateCount})`],
                      ["ISSUES", "Issues"],
                    ] as const
                  ).map(([mode, label]) => (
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
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              {/* Preview Table */}
              <div className="flex flex-wrap items-center justify-between gap-2 px-1 text-xs">
                <div className="flex flex-wrap items-center gap-2">
                  {newCandidateCount > 0 && (
                    <>
                      <button
                        type="button"
                        onClick={() => toggleAllNew(!allNewSelected)}
                        className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg font-semibold border transition-colors ${
                          allNewSelected
                            ? "bg-indigo-700 text-white border-indigo-700 hover:bg-indigo-800"
                            : "bg-indigo-50 text-indigo-800 border-indigo-300 hover:bg-indigo-100"
                        }`}
                      >
                        <input
                          type="checkbox"
                          readOnly
                          checked={allNewSelected}
                          className="pointer-events-none"
                        />
                        {allNewSelected
                          ? `Deselect All New (${newCandidateCount})`
                          : `Select All New (${newCandidateCount})`}
                      </button>
                      <span className="text-[11px] text-slate-500">
                        {selectedNewCount} of {newCandidateCount} new allotment(s) selected
                      </span>
                    </>
                  )}
                  {preview.matched_files > 0 && (
                    <div className="inline-flex items-center gap-1">
                      <button
                        type="button"
                        onClick={() => toggleAllMatched(true)}
                        className="px-2.5 py-1.5 rounded-lg bg-emerald-50 text-emerald-800 border border-emerald-200 hover:bg-emerald-100 font-semibold text-[11px]"
                      >
                        Select All Matched
                      </button>
                      <button
                        type="button"
                        onClick={() => toggleAllMatched(false)}
                        className="px-2.5 py-1.5 rounded-lg bg-white text-slate-600 border border-slate-300 hover:bg-slate-100 font-medium text-[11px]"
                      >
                        Clear Matched
                      </button>
                    </div>
                  )}
                </div>
              </div>

              <div className="border border-slate-200 rounded-xl overflow-hidden">
                <table className="w-full text-xs">
                  <thead className="bg-slate-50 border-b text-slate-600 uppercase">
                    <tr>
                      <th className="py-2 px-3 text-left">PDF File</th>
                      <th className="py-2 px-3 text-left">Status</th>
                      <th className="py-2 px-3 text-left">
                        <div className="flex items-center justify-between gap-2">
                          <span>Matched Row(s) / New Allotment Review</span>
                          {visibleNewKeys.length > 0 && (
                            <label className="inline-flex items-center gap-1.5 text-[10px] font-bold normal-case text-indigo-700 cursor-pointer">
                              <input
                                type="checkbox"
                                checked={allVisibleNewSelected}
                                onChange={(e) => {
                                  const checked = e.target.checked;
                                  setNewDrafts((prev) => {
                                    const next = { ...prev };
                                    for (const k of visibleNewKeys) {
                                      if (next[k]) next[k] = { ...next[k], enabled: checked };
                                    }
                                    return next;
                                  });
                                }}
                              />
                              Select all shown ({visibleNewKeys.length})
                            </label>
                          )}
                        </div>
                      </th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-100">
                    {visibleFiles.map((f) => {
                      const fileDraftKeys = draftKeysByFile[f.filename] || [];
                      const allFileDraftsSelected =
                        fileDraftKeys.length > 0 && fileDraftKeys.every((k) => newDrafts[k]?.enabled);
                      return (
                        <tr key={f.filename} className="align-top hover:bg-slate-50/70">
                          <td className="py-2.5 px-3 font-mono font-semibold text-slate-800 max-w-[230px] break-all">
                            {f.filename}
                            <div className="text-[10px] font-normal text-slate-400">
                              {(f.size_bytes / 1024).toFixed(1)} KB
                            </div>
                            {f.extracted_memo_no && (
                              <div className="text-[10px] font-normal text-slate-600 mt-1">
                                Memo: <span className="font-semibold">{f.extracted_memo_no}</span>
                              </div>
                            )}
                            {f.extracted_dates.length > 0 && (
                              <div className="text-[10px] font-normal text-slate-500">
                                {f.extracted_dates.slice(0, 3).join(", ")}
                              </div>
                            )}
                            {fileDraftKeys.length > 1 && (
                              <div className="mt-1.5 inline-flex items-center gap-1 px-1.5 py-0.5 rounded bg-indigo-50 text-indigo-700 border border-indigo-200 text-[10px] font-semibold font-sans">
                                {fileDraftKeys.length} allotments in PDF
                              </div>
                            )}
                          </td>
                          <td className="py-2.5 px-3 whitespace-nowrap">
                            {f.status === "MATCHED" && fileDraftKeys.length > 0 ? (
                              <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-teal-100 text-teal-900 text-[10px] font-semibold">
                                <CheckCircle2 className="w-3 h-3" />
                                {f.matches.length} Matched + {fileDraftKeys.length} New
                              </span>
                            ) : f.status === "MATCHED" ? (
                              <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-emerald-100 text-emerald-800 text-[10px] font-semibold">
                                <CheckCircle2 className="w-3 h-3" />
                                Matched ({f.matches.length})
                              </span>
                            ) : f.status === "UNMATCHED" && f.ddo_matched ? (
                              <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-indigo-100 text-indigo-800 text-[10px] font-semibold">
                                <FilePlus2 className="w-3 h-3" />
                                {fileDraftKeys.length > 1
                                  ? `${fileDraftKeys.length} New — Review`
                                  : "No Match — Review New"}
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
                          <td className="py-2.5 px-3 space-y-2">
                            {f.matches.length > 0 &&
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
                              })}

                            {fileDraftKeys.length > 0 && (
                              <div className="space-y-2">
                                <datalist id={`hoas-${f.filename}`}>
                                  {f.extracted_hoas.map((h) => (
                                    <option key={h} value={h} />
                                  ))}
                                </datalist>
                                {fileDraftKeys.length > 1 && (
                                  <div className="flex items-center justify-between px-2.5 py-1.5 rounded-lg bg-indigo-50/70 border border-indigo-200 text-[11px]">
                                    <span className="font-semibold text-indigo-900">
                                      Found {fileDraftKeys.length} new allotment rows for this DDO in this PDF
                                    </span>
                                    <button
                                      type="button"
                                      onClick={() => {
                                        const nextVal = !allFileDraftsSelected;
                                        setNewDrafts((prev) => {
                                          const next = { ...prev };
                                          for (const dk of fileDraftKeys) {
                                            if (next[dk]) next[dk] = { ...next[dk], enabled: nextVal };
                                          }
                                          return next;
                                        });
                                      }}
                                      className="px-2 py-0.5 rounded bg-white border border-indigo-300 text-indigo-800 font-semibold hover:bg-indigo-100"
                                    >
                                      {allFileDraftsSelected
                                        ? "Deselect all in PDF"
                                        : `Select all ${fileDraftKeys.length} in PDF`}
                                    </button>
                                  </div>
                                )}
                                {fileDraftKeys.map((dk, rowIdx) => {
                                  const draft = newDrafts[dk];
                                  if (!draft) return null;
                                  return (
                                    <div
                                      key={dk}
                                      className={`rounded-lg border p-3 space-y-2 ${
                                        draft.enabled
                                          ? "bg-indigo-50/60 border-indigo-300"
                                          : "bg-slate-50/80 border-slate-200"
                                      }`}
                                    >
                                      <label className="flex items-center justify-between gap-2 text-[11px] font-semibold text-indigo-950 cursor-pointer">
                                        <span className="inline-flex items-center gap-2">
                                          <input
                                            type="checkbox"
                                            checked={draft.enabled}
                                            onChange={(e) =>
                                              updateDraft(dk, "enabled", e.target.checked)
                                            }
                                          />
                                          <span>
                                            {fileDraftKeys.length > 1
                                              ? `Row ${rowIdx + 1}/${fileDraftKeys.length}: Create NEW allotment & attach PDF`
                                              : "Create this NEW allotment & attach PDF (please verify details below)"}
                                          </span>
                                        </span>
                                        {draft.allotted_amount > 0 && (
                                          <span className="font-mono font-bold text-emerald-700">
                                            {formatINR(draft.allotted_amount)}
                                          </span>
                                        )}
                                      </label>
                                      <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 text-[11px]">
                                        <label className="text-slate-600">
                                          Allotment ID *
                                          <input
                                            type="text"
                                            value={draft.wbifms_allotment_id}
                                            onChange={(e) =>
                                              updateDraft(dk, "wbifms_allotment_id", e.target.value)
                                            }
                                            placeholder="e.g. 2294"
                                            className="mt-0.5 w-full px-2 py-1 font-mono bg-white border border-slate-300 rounded"
                                          />
                                        </label>
                                        <label className="text-slate-600">
                                          Type
                                          <select
                                            value={draft.allotment_type}
                                            onChange={(e) =>
                                              updateDraft(
                                                dk,
                                                "allotment_type",
                                                e.target.value === "WBJIT" ? "WBJIT" : "E-BILLING"
                                              )
                                            }
                                            className="mt-0.5 w-full px-2 py-1 bg-white border border-slate-300 rounded"
                                          >
                                            <option value="E-BILLING">E-BILLING</option>
                                            <option value="WBJIT">WBJIT</option>
                                          </select>
                                        </label>
                                        <label className="text-slate-600">
                                          Date (DD/MM/YYYY) *
                                          <input
                                            type="text"
                                            value={draft.allotment_date}
                                            onChange={(e) =>
                                              updateDraft(dk, "allotment_date", e.target.value)
                                            }
                                            placeholder="DD/MM/YYYY"
                                            className="mt-0.5 w-full px-2 py-1 font-mono bg-white border border-slate-300 rounded"
                                          />
                                        </label>
                                        <label className="text-slate-600">
                                          Financial Year *
                                          <input
                                            type="text"
                                            value={draft.financial_year}
                                            onChange={(e) =>
                                              updateDraft(dk, "financial_year", e.target.value)
                                            }
                                            className="mt-0.5 w-full px-2 py-1 font-mono bg-white border border-slate-300 rounded"
                                          />
                                        </label>
                                        <label className="text-slate-600 sm:col-span-2">
                                          Head of Account *
                                          <input
                                            type="text"
                                            list={`hoas-${f.filename}`}
                                            value={draft.hoa_accounting}
                                            onChange={(e) =>
                                              updateDraft(dk, "hoa_accounting", e.target.value)
                                            }
                                            className="mt-0.5 w-full px-2 py-1 font-mono bg-white border border-slate-300 rounded"
                                          />
                                        </label>
                                        <label className="text-slate-600">
                                          Amount (₹) *
                                          <input
                                            type="number"
                                            step="0.01"
                                            min="0"
                                            value={draft.allotted_amount || ""}
                                            onChange={(e) =>
                                              updateDraft(
                                                dk,
                                                "allotted_amount",
                                                Number.parseFloat(e.target.value) || 0
                                              )
                                            }
                                            className="mt-0.5 w-full px-2 py-1 font-mono text-right bg-white border border-slate-300 rounded"
                                          />
                                        </label>
                                        <label className="text-slate-600">
                                          Memo No
                                          <input
                                            type="text"
                                            value={draft.memo_no}
                                            onChange={(e) =>
                                              updateDraft(dk, "memo_no", e.target.value)
                                            }
                                            className="mt-0.5 w-full px-2 py-1 font-mono bg-white border border-slate-300 rounded"
                                          />
                                        </label>
                                        <label className="text-slate-600 sm:col-span-2">
                                          Agency / Dept
                                          <input
                                            type="text"
                                            value={draft.agency_name}
                                            onChange={(e) =>
                                              updateDraft(dk, "agency_name", e.target.value)
                                            }
                                            className="mt-0.5 w-full px-2 py-1 bg-white border border-slate-300 rounded"
                                          />
                                        </label>
                                        <label className="text-slate-600 sm:col-span-2">
                                          Remarks / Purpose
                                          <input
                                            type="text"
                                            value={draft.remarks}
                                            onChange={(e) =>
                                              updateDraft(dk, "remarks", e.target.value)
                                            }
                                            className="mt-0.5 w-full px-2 py-1 bg-white border border-slate-300 rounded"
                                          />
                                        </label>
                                      </div>
                                      {draft.extracted_amounts.length > 1 && (
                                        <div className="flex flex-wrap items-center gap-1 text-[10px] text-slate-500">
                                          <span>Amounts found in PDF:</span>
                                          {draft.extracted_amounts.slice(0, 6).map((amt) => (
                                            <button
                                              key={amt}
                                              type="button"
                                              onClick={() => updateDraft(dk, "allotted_amount", amt)}
                                              className={`px-1.5 py-0.5 rounded border font-mono ${
                                                Math.abs(draft.allotted_amount - amt) < 0.01
                                                  ? "bg-indigo-600 text-white border-indigo-600"
                                                  : "bg-white text-slate-700 border-slate-300 hover:bg-indigo-50"
                                              }`}
                                            >
                                              {formatINR(amt)}
                                            </button>
                                          ))}
                                        </div>
                                      )}
                                    </div>
                                  );
                                })}
                              </div>
                            )}

                            {f.matches.length === 0 && fileDraftKeys.length === 0 && (
                              <span className="text-[11px] text-slate-500">{f.message}</span>
                            )}
                          </td>
                        </tr>
                      );
                    })}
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
              ? `${linksToCommit.length} existing PDF link(s) · ${newAllotmentsToCommit.length} new allotment(s) checked`
              : "Select multiple PDFs, a ZIP, or a folder to begin."}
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
              disabled={totalPendingActions === 0 || committing}
              onClick={() => void handleCommit()}
              className="px-4 py-1.5 text-xs font-semibold bg-emerald-700 text-white rounded-lg hover:bg-emerald-800 disabled:opacity-40"
            >
              {committing
                ? "Saving..."
                : newAllotmentsToCommit.length > 0
                ? `Attach ${linksToCommit.length} & Create ${newAllotmentsToCommit.length} New`
                : `Attach ${linksToCommit.length} Matched PDF(s)`}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
