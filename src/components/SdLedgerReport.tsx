import React, { useEffect, useMemo, useState } from "react";
import { CheckCircle2, FileSpreadsheet, FileText, RefreshCw, Search, Trash2, X } from "lucide-react";
import { api } from "../api/client";
import { formatINR, todayDDMMYYYY } from "../utils/format";
import {
  MultiSortBar,
  PageSizeOption,
  paginateRows,
  type SortColumnOption,
  type SortRule,
  sortRowsMultiLayer,
  TablePagination,
} from "./TableControls";

interface SdReleaseRow {
  id: number;
  bill_id: number;
  release_ref_no: string;
  release_date: string;
  released_amount: number;
  remarks: string;
  created_at: string;
}

interface SdVendorRow {
  party_name: string;
  sd_held: number;
  sd_refunded: number;
  sd_pending: number;
  held_count: number;
  refund_count: number;
}

interface SdTxnRow {
  direction: string;
  party_name: string;
  bill_id: number;
  bill_no: string;
  bill_date: string;
  financial_year: string;
  hoa_accounting: string;
  amount: number;
  released_amount: number;
  pending_amount: number;
  age_days: number;
  releases: SdReleaseRow[];
  note: string;
}

interface SdLedgerData {
  financial_year: string;
  total_sd_held: number;
  total_sd_refunded: number;
  total_sd_pending: number;
  pending_bill_count: number;
  vendors: SdVendorRow[];
  transactions: SdTxnRow[];
}

export const SdLedgerReport: React.FC<{
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}> = ({ financialYear, onNotify }) => {
  const [data, setData] = useState<SdLedgerData | null>(null);
  const [loading, setLoading] = useState(false);
  const [view, setView] = useState<"PENDING" | "VENDORS" | "ALL">("PENDING");
  const [search, setSearch] = useState("");
  const [sortRules, setSortRules] = useState<SortRule[]>([]);
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<PageSizeOption>(50);

  const [releasingRow, setReleasingRow] = useState<SdTxnRow | null>(null);
  const [relRefNo, setRelRefNo] = useState("");
  const [relDate, setRelDate] = useState(todayDDMMYYYY());
  const [relAmt, setRelAmt] = useState("");
  const [relRemarks, setRelRemarks] = useState("");
  const [savingRel, setSavingRel] = useState(false);

  const load = async () => {
    setLoading(true);
    try {
      const res = await fetch(`/api/reports/sd-ledger?fy=${encodeURIComponent(financialYear)}`);
      if (!res.ok) throw new Error(await res.text());
      setData(await res.json());
    } catch (err) {
      onNotify(`Failed loading SD Deduction Ledger: ${String(err)}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
  }, [financialYear]);

  const openRelease = (row: SdTxnRow) => {
    setReleasingRow(row);
    setRelRefNo("");
    setRelDate(todayDDMMYYYY());
    setRelAmt(row.pending_amount.toFixed(2));
    setRelRemarks("");
  };

  const handleSaveRelease = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!releasingRow) return;
    const amt = Number.parseFloat(relAmt) || 0;
    if (amt <= 0) {
      onNotify("Enter a positive release/surrender amount.", "error");
      return;
    }
    setSavingRel(true);
    try {
      const res = await fetch("/api/sd-releases", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          bill_id: releasingRow.bill_id,
          release_ref_no: relRefNo,
          release_date: relDate,
          released_amount: amt,
          remarks: relRemarks,
        }),
      });
      if (!res.ok) throw new Error(await res.text());
      onNotify(`Recorded SD release of ${formatINR(amt)} for bill '${releasingRow.bill_no}'.`, "success");
      setReleasingRow(null);
      await load();
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setSavingRel(false);
    }
  };

  const handleDeleteRelease = async (releaseId: number) => {
    if (!window.confirm("Undo this SD release/surrender record?")) return;
    try {
      const res = await fetch(`/api/sd-releases/${releaseId}`, { method: "DELETE" });
      if (!res.ok) throw new Error(await res.text());
      onNotify("SD release entry removed; amount is back in Pending to Surrender.", "info");
      await load();
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const q = search.trim().toLowerCase();
  const filteredTxns = useMemo(
    () =>
      (data?.transactions ?? []).filter((t) => {
        if (view === "PENDING" && t.pending_amount <= 0.01) return false;
        if (!q) return true;
        return `${t.party_name} ${t.bill_no} ${t.hoa_accounting} ${t.note}`
          .toLowerCase()
          .includes(q);
      }),
    [data, view, q]
  );

  const filteredVendors = useMemo(
    () => (data?.vendors ?? []).filter((v) => !q || v.party_name.toLowerCase().includes(q)),
    [data, q]
  );

  const vendorSortCols: SortColumnOption<SdVendorRow>[] = [
    { key: "party_name", label: "Vendor / Party", type: "string", getValue: (r) => r.party_name },
    { key: "sd_held", label: "SD Deducted", type: "number", getValue: (r) => r.sd_held },
    { key: "sd_refunded", label: "Released", type: "number", getValue: (r) => r.sd_refunded },
    { key: "sd_pending", label: "Pending", type: "number", getValue: (r) => r.sd_pending },
  ];

  const txnSortCols: SortColumnOption<SdTxnRow>[] = [
    { key: "bill_date", label: "Bill Date", type: "date", getValue: (r) => r.bill_date },
    { key: "age_days", label: "Age (days)", type: "number", getValue: (r) => r.age_days },
    { key: "party_name", label: "Vendor / Party", type: "string", getValue: (r) => r.party_name },
    { key: "amount", label: "SD Deducted", type: "number", getValue: (r) => r.amount },
    { key: "pending_amount", label: "Pending SD", type: "number", getValue: (r) => r.pending_amount },
  ];

  const sortedVendors = useMemo(
    () => sortRowsMultiLayer(filteredVendors, sortRules, vendorSortCols),
    [filteredVendors, sortRules]
  );
  const sortedTxns = useMemo(
    () => sortRowsMultiLayer(filteredTxns, sortRules, txnSortCols),
    [filteredTxns, sortRules]
  );

  const activeRows = view === "VENDORS" ? sortedVendors : sortedTxns;
  const { visibleRows } = paginateRows(activeRows as unknown[], page, pageSize);

  const handleExport = async (format: "excel" | "pdf") => {
    try {
      const payload =
        view === "VENDORS"
          ? {
              filename_prefix: `SD_Vendor_Summary_${financialYear}`,
              sheet_name: "SD Vendors",
              title: "Security Deposit (SD) Vendor Summary",
              subtitle: `FY: ${financialYear === "ALL" ? "All FYs" : financialYear} · Parties: ${sortedVendors.length} (Excludes Earnest Money / EMD)`,
              landscape: true,
              columns: [
                { label: "Sl.", align: "right" as const, width: 6 },
                { label: "Vendor / Party Name", align: "left" as const, width: 34 },
                { label: "SD Bills", align: "right" as const, width: 10 },
                { label: "SD Deducted (₹)", align: "right" as const, width: 16 },
                { label: "Released / Surrendered (₹)", align: "right" as const, width: 18 },
                { label: "Pending to Surrender (₹)", align: "right" as const, width: 18 },
              ],
              rows: sortedVendors.map((v, i) => [
                String(i + 1),
                v.party_name,
                String(v.held_count),
                v.sd_held.toFixed(2),
                v.sd_refunded.toFixed(2),
                v.sd_pending.toFixed(2),
              ]),
              totals: [
                "",
                "TOTAL",
                String(sortedVendors.reduce((s, v) => s + v.held_count, 0)),
                sortedVendors.reduce((s, v) => s + v.sd_held, 0).toFixed(2),
                sortedVendors.reduce((s, v) => s + v.sd_refunded, 0).toFixed(2),
                sortedVendors.reduce((s, v) => s + v.sd_pending, 0).toFixed(2),
              ],
            }
          : {
              filename_prefix: `SD_${view === "PENDING" ? "Pending_to_Surrender" : "All_Bills"}_${financialYear}`,
              sheet_name: view === "PENDING" ? "SD Pending" : "All SD Bills",
              title:
                view === "PENDING"
                  ? "Security Deposits (SD) Pending to Surrender"
                  : "Security Deposit (SD) Bill-Wise Ledger",
              subtitle: `FY: ${financialYear === "ALL" ? "All FYs" : financialYear} · Bills: ${sortedTxns.length} (Strictly SD — Excludes EMD)`,
              landscape: true,
              columns: [
                { label: "Bill No", align: "left" as const, width: 12 },
                { label: "Date", align: "center" as const, width: 11 },
                { label: "Age (d)", align: "right" as const, width: 8 },
                { label: "Vendor / Party", align: "left" as const, width: 26 },
                { label: "HOA", align: "left" as const, width: 25 },
                { label: "SD Deducted (₹)", align: "right" as const, width: 14 },
                { label: "Released (₹)", align: "right" as const, width: 14 },
                { label: "Pending (₹)", align: "right" as const, width: 14 },
              ],
              rows: sortedTxns.map((t) => [
                t.bill_no,
                t.bill_date,
                String(t.age_days),
                t.party_name,
                t.hoa_accounting,
                t.amount.toFixed(2),
                t.released_amount.toFixed(2),
                t.pending_amount.toFixed(2),
              ]),
              totals: [
                "TOTAL",
                `${sortedTxns.length} Bill(s)`,
                "",
                "",
                "",
                sortedTxns.reduce((s, t) => s + t.amount, 0).toFixed(2),
                sortedTxns.reduce((s, t) => s + t.released_amount, 0).toFixed(2),
                sortedTxns.reduce((s, t) => s + t.pending_amount, 0).toFixed(2),
              ],
            };
      const saved =
        format === "excel"
          ? await api.downloadReportExcel(payload)
          : await api.downloadReportPdf(payload);
      onNotify(`Downloaded ${format.toUpperCase()}: ${saved}`, "success");
    } catch (err) {
      onNotify(`Export failed: ${String(err)}`, "error");
    }
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-lg font-bold text-navy-900">
            Security Deposit (SD) Deduction &amp; Surrender Ledger
          </h3>
          <p className="text-xs text-slate-500">
            Dedicated report tracking <strong>SD deducted</strong> and <strong>SD pending to surrender / release</strong>. Strictly excludes <strong>Earnest Money (EMD)</strong> bills.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => void load()}
            className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs bg-white border border-slate-300 rounded-lg hover:bg-slate-50"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </button>
          <button
            type="button"
            onClick={() => void handleExport("excel")}
            className="inline-flex items-center gap-1 px-3 py-1.5 text-xs font-semibold bg-emerald-700 text-white rounded-lg hover:bg-emerald-800"
          >
            <FileSpreadsheet className="w-3.5 h-3.5" />
            Excel
          </button>
          <button
            type="button"
            onClick={() => void handleExport("pdf")}
            className="inline-flex items-center gap-1 px-3 py-1.5 text-xs font-semibold bg-rose-700 text-white rounded-lg hover:bg-rose-800"
          >
            <FileText className="w-3.5 h-3.5" />
            PDF (A4)
          </button>
        </div>
      </div>

      {/* KPIs */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
        <div className="bg-white rounded-xl border border-slate-200 p-3.5">
          <p className="text-[11px] uppercase text-slate-500 font-semibold">Total SD Deducted</p>
          <p className="text-lg font-mono font-bold text-slate-900 mt-1">
            {formatINR(data?.total_sd_held ?? 0)}
          </p>
        </div>
        <div className="bg-white rounded-xl border border-emerald-200 bg-emerald-50/40 p-3.5">
          <p className="text-[11px] uppercase text-emerald-800 font-semibold">SD Released / Surrendered</p>
          <p className="text-lg font-mono font-bold text-emerald-800 mt-1">
            {formatINR(data?.total_sd_refunded ?? 0)}
          </p>
        </div>
        <div className="bg-white rounded-xl border border-amber-300 bg-amber-50/50 p-3.5">
          <p className="text-[11px] uppercase text-amber-900 font-semibold">SD Pending to Surrender</p>
          <p className="text-lg font-mono font-bold text-amber-900 mt-1">
            {formatINR(data?.total_sd_pending ?? 0)}
          </p>
        </div>
        <div className="bg-white rounded-xl border border-slate-200 p-3.5">
          <p className="text-[11px] uppercase text-slate-500 font-semibold">Bills Pending Surrender</p>
          <p className="text-lg font-mono font-bold text-navy-900 mt-1">
            {data?.pending_bill_count ?? 0}
          </p>
        </div>
      </div>

      {/* Controls */}
      <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
        <div className="p-3.5 border-b flex flex-wrap items-center justify-between gap-2">
          <div className="inline-flex rounded-lg border border-slate-300 p-0.5 text-xs">
            <button
              type="button"
              onClick={() => {
                setView("PENDING");
                setSortRules([]);
                setPage(1);
              }}
              className={`px-3 py-1 rounded-md font-semibold ${
                view === "PENDING" ? "bg-amber-700 text-white" : "text-slate-600"
              }`}
            >
              Pending to Surrender ({data?.pending_bill_count ?? 0})
            </button>
            <button
              type="button"
              onClick={() => {
                setView("VENDORS");
                setSortRules([]);
                setPage(1);
              }}
              className={`px-3 py-1 rounded-md font-semibold ${
                view === "VENDORS" ? "bg-navy-900 text-white" : "text-slate-600"
              }`}
            >
              By Vendor / Party ({data?.vendors.length ?? 0})
            </button>
            <button
              type="button"
              onClick={() => {
                setView("ALL");
                setSortRules([]);
                setPage(1);
              }}
              className={`px-3 py-1 rounded-md font-semibold ${
                view === "ALL" ? "bg-navy-900 text-white" : "text-slate-600"
              }`}
            >
              All SD Bills ({data?.transactions.length ?? 0})
            </button>
          </div>
          <div className="relative w-full sm:w-72">
            <Search className="w-3.5 h-3.5 text-slate-400 absolute left-3 top-2.5" />
            <input
              type="text"
              placeholder="Search party, bill no, HOA, purpose..."
              value={search}
              onChange={(e) => {
                setSearch(e.target.value);
                setPage(1);
              }}
              className="w-full pl-8 pr-3 py-1.5 text-xs border border-slate-300 rounded-lg"
            />
          </div>
        </div>

        <MultiSortBar
          columns={(view === "VENDORS" ? vendorSortCols : txnSortCols) as SortColumnOption<any>[]}
          rules={sortRules}
          onChange={setSortRules}
        />

        <div className="overflow-x-auto">
          {view === "VENDORS" ? (
            <table className="w-full text-xs">
              <thead className="bg-slate-50 border-b text-slate-600 uppercase">
                <tr>
                  <th className="py-2 px-3 text-right w-12">Sl.</th>
                  <th className="py-2 px-3 text-left">Vendor / Party Name</th>
                  <th className="py-2 px-3 text-right">SD Bills</th>
                  <th className="py-2 px-3 text-right">SD Deducted</th>
                  <th className="py-2 px-3 text-right">Released</th>
                  <th className="py-2 px-3 text-right">Pending to Surrender</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {(visibleRows as SdVendorRow[]).length === 0 ? (
                  <tr>
                    <td colSpan={6} className="py-8 text-center text-slate-400">
                      No Security Deposit (SD) deductions found.
                    </td>
                  </tr>
                ) : (
                  (visibleRows as SdVendorRow[]).map((v, idx) => (
                    <tr key={v.party_name} className="hover:bg-slate-50">
                      <td className="py-2 px-3 text-right font-mono text-slate-400">
                        {(page - 1) * (pageSize === "ALL" ? 0 : pageSize) + idx + 1}
                      </td>
                      <td className="py-2 px-3 font-semibold text-navy-900">{v.party_name}</td>
                      <td className="py-2 px-3 text-right font-mono">{v.held_count}</td>
                      <td className="py-2 px-3 text-right font-mono">{formatINR(v.sd_held)}</td>
                      <td className="py-2 px-3 text-right font-mono text-emerald-700">
                        {formatINR(v.sd_refunded)}
                      </td>
                      <td className="py-2 px-3 text-right font-mono font-bold text-amber-800">
                        {formatINR(v.sd_pending)}
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          ) : (
            <table className="w-full text-xs">
              <thead className="bg-slate-50 border-b text-slate-600 uppercase">
                <tr>
                  <th className="py-2 px-3 text-left">Bill No / Date</th>
                  <th className="py-2 px-3 text-right">Age</th>
                  <th className="py-2 px-3 text-left">Vendor / Party</th>
                  <th className="py-2 px-3 text-left">HOA</th>
                  <th className="py-2 px-3 text-right">SD Deducted</th>
                  <th className="py-2 px-3 text-right">Released</th>
                  <th className="py-2 px-3 text-right">Pending</th>
                  <th className="py-2 px-3 text-right">Action</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {(visibleRows as SdTxnRow[]).length === 0 ? (
                  <tr>
                    <td colSpan={8} className="py-8 text-center text-slate-400">
                      {view === "PENDING"
                        ? "All SD deductions have been surrendered / released!"
                        : "No SD deduction bills found."}
                    </td>
                  </tr>
                ) : (
                  (visibleRows as SdTxnRow[]).map((t) => (
                    <tr key={t.bill_id} className="hover:bg-slate-50 align-top">
                      <td className="py-2 px-3">
                        <div className="font-mono font-semibold text-navy-900">{t.bill_no}</div>
                        <div className="text-[10px] text-slate-500 font-mono">{t.bill_date}</div>
                      </td>
                      <td
                        className={`py-2 px-3 text-right font-mono font-semibold ${
                          t.pending_amount > 0 && t.age_days > 90
                            ? "text-rose-700"
                            : "text-slate-500"
                        }`}
                      >
                        {t.age_days}d
                      </td>
                      <td className="py-2 px-3">
                        <div className="font-semibold text-slate-800">{t.party_name}</div>
                        {t.releases.length > 0 && (
                          <div className="mt-1 space-y-0.5">
                            {t.releases.map((rel) => (
                              <div
                                key={rel.id}
                                className="inline-flex items-center gap-1 mr-1 px-1.5 py-0.5 rounded bg-emerald-50 border border-emerald-200 text-[10px] text-emerald-800"
                              >
                                <span>
                                  Released {formatINR(rel.released_amount)}
                                  {rel.release_ref_no ? ` · ${rel.release_ref_no}` : ""}
                                  {rel.release_date ? ` (${rel.release_date})` : ""}
                                </span>
                                <button
                                  type="button"
                                  onClick={() => void handleDeleteRelease(rel.id)}
                                  title="Undo release"
                                  className="text-rose-600 hover:text-rose-800"
                                >
                                  <Trash2 className="w-2.5 h-2.5" />
                                </button>
                              </div>
                            ))}
                          </div>
                        )}
                      </td>
                      <td className="py-2 px-3 font-mono text-[11px]">{t.hoa_accounting}</td>
                      <td className="py-2 px-3 text-right font-mono">{formatINR(t.amount)}</td>
                      <td className="py-2 px-3 text-right font-mono text-emerald-700">
                        {formatINR(t.released_amount)}
                      </td>
                      <td className="py-2 px-3 text-right font-mono font-bold text-amber-800">
                        {formatINR(t.pending_amount)}
                      </td>
                      <td className="py-2 px-3 text-right whitespace-nowrap">
                        {t.pending_amount > 0.01 ? (
                          <button
                            type="button"
                            onClick={() => openRelease(t)}
                            className="inline-flex items-center gap-1 px-2.5 py-1 rounded-md border border-emerald-300 bg-emerald-50 text-emerald-800 hover:bg-emerald-100 text-[10px] font-bold"
                          >
                            <CheckCircle2 className="w-3 h-3" />
                            Release / Surrender
                          </button>
                        ) : (
                          <span className="text-[10px] font-semibold text-emerald-700">
                            Surrendered
                          </span>
                        )}
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          )}
        </div>
        <TablePagination
          totalRows={activeRows.length}
          page={page}
          pageSize={pageSize}
          onPageChange={setPage}
          onPageSizeChange={setPageSize}
        />
      </div>

      {/* Release / Surrender SD Modal */}
      {releasingRow && (
        <div className="fixed inset-0 z-50 bg-slate-900/55 flex items-center justify-center p-4">
          <form
            onSubmit={handleSaveRelease}
            className="bg-white rounded-2xl shadow-2xl border border-slate-200 w-full max-w-md overflow-hidden"
          >
            <div className="px-5 py-3.5 bg-navy-900 text-white flex items-center justify-between">
              <h3 className="text-sm font-bold">
                Release / Surrender SD — Bill {releasingRow.bill_no}
              </h3>
              <button
                type="button"
                onClick={() => setReleasingRow(null)}
                className="p-1 rounded hover:bg-white/10"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <div className="p-5 space-y-3 text-xs">
              <p className="text-slate-600">
                Party: <strong>{releasingRow.party_name}</strong> · Pending SD:{" "}
                <strong className="font-mono text-amber-800">
                  {formatINR(releasingRow.pending_amount)}
                </strong>
              </p>
              <label className="block font-medium text-slate-700">
                Amount to Release / Surrender (₹) *
                <input
                  type="number"
                  required
                  min="0.01"
                  max={releasingRow.pending_amount}
                  step="0.01"
                  value={relAmt}
                  onChange={(e) => setRelAmt(e.target.value)}
                  className="mt-1 w-full px-3 py-2 border border-slate-300 rounded-lg font-mono"
                />
              </label>
              <div className="grid grid-cols-2 gap-2">
                <label className="block font-medium text-slate-700">
                  Release Bill / Memo No
                  <input
                    type="text"
                    value={relRefNo}
                    onChange={(e) => setRelRefNo(e.target.value)}
                    placeholder="e.g. SD-REL-12"
                    className="mt-1 w-full px-3 py-2 border border-slate-300 rounded-lg font-mono"
                  />
                </label>
                <label className="block font-medium text-slate-700">
                  Release Date
                  <input
                    type="text"
                    value={relDate}
                    onChange={(e) => setRelDate(e.target.value)}
                    placeholder="DD/MM/YYYY"
                    className="mt-1 w-full px-3 py-2 border border-slate-300 rounded-lg font-mono"
                  />
                </label>
              </div>
              <label className="block font-medium text-slate-700">
                Remarks (Optional)
                <input
                  type="text"
                  value={relRemarks}
                  onChange={(e) => setRelRemarks(e.target.value)}
                  placeholder="Refunded after DLP completion..."
                  className="mt-1 w-full px-3 py-2 border border-slate-300 rounded-lg"
                />
              </label>
            </div>
            <div className="px-5 py-3 bg-slate-50 border-t flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setReleasingRow(null)}
                className="px-4 py-1.5 text-xs border border-slate-300 rounded-lg"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={savingRel}
                className="px-4 py-1.5 text-xs font-semibold bg-emerald-700 text-white rounded-lg hover:bg-emerald-800 disabled:opacity-50"
              >
                {savingRel ? "Saving..." : "Confirm SD Release"}
              </button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
};
