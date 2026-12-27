import React, { useEffect, useMemo, useState } from "react";
import { Eye, FileSpreadsheet, FileText, Search, X } from "lucide-react";
import { api } from "../api/client";
import { formatINR } from "../utils/format";
import {
  MultiSortBar,
  type SortColumnOption,
  type SortRule,
  sortRowsMultiLayer,
} from "./TableControls";

interface SurrenderRow {
  allotment_key: string;
  wbifms_allotment_id: string;
  allotment_type: string;
  hoa_accounting: string;
  allotment_date: string;
  memo_no: string;
  net_allotted: number;
  total_billed: number;
  remaining_balance: number;
  utilization_pct: number;
  age_days: number;
  remarks: string;
}

interface HoaSurrenderGroup {
  hoa_accounting: string;
  allotment_count: number;
  oldest_age_days: number;
  net_allotted: number;
  total_billed: number;
  remaining_balance: number;
  utilization_pct: number;
  types_label: string;
  allotments: SurrenderRow[];
}

interface Props {
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}

export const SurrenderPlanningReport: React.FC<Props> = ({ financialYear, onNotify }) => {
  const [rows, setRows] = useState<SurrenderRow[]>([]);
  const [minAge, setMinAge] = useState(0);
  const [search, setSearch] = useState("");
  const [sortRules, setSortRules] = useState<SortRule[]>([]);
  const [viewingHoa, setViewingHoa] = useState<HoaSurrenderGroup | null>(null);

  useEffect(() => {
    const qs =
      financialYear && financialYear !== "ALL"
        ? `?fy=${encodeURIComponent(financialYear)}`
        : "";
    fetch(`/api/reports/surrender-planning${qs}`)
      .then((r) => r.json())
      .then((data) => setRows(Array.isArray(data) ? data : []))
      .catch((err) => onNotify(`Failed loading surrender sheet: ${String(err)}`, "error"));
  }, [financialYear]);

  const ageFiltered = useMemo(
    () => rows.filter((r) => r.age_days >= minAge),
    [rows, minAge]
  );

  const hoaGroups: HoaSurrenderGroup[] = useMemo(() => {
    const map = new Map<string, SurrenderRow[]>();
    for (const r of ageFiltered) {
      const list = map.get(r.hoa_accounting) ?? [];
      list.push(r);
      map.set(r.hoa_accounting, list);
    }
    const q = search.trim().toLowerCase();
    const out: HoaSurrenderGroup[] = [];
    for (const [hoa, list] of map.entries()) {
      const net = Math.round(list.reduce((s, x) => s + x.net_allotted, 0) * 100) / 100;
      const billed = Math.round(list.reduce((s, x) => s + x.total_billed, 0) * 100) / 100;
      const rem = Math.round(list.reduce((s, x) => s + x.remaining_balance, 0) * 100) / 100;
      const util = net > 0 ? (billed / net) * 100 : 0;
      const oldest = Math.max(0, ...list.map((x) => x.age_days));
      const types = [...new Set(list.map((x) => (x.allotment_type || "").trim()).filter(Boolean))].sort();
      const group: HoaSurrenderGroup = {
        hoa_accounting: hoa,
        allotment_count: list.length,
        oldest_age_days: oldest,
        net_allotted: net,
        total_billed: billed,
        remaining_balance: rem,
        utilization_pct: util,
        types_label: types.length > 0 ? types.join(" + ") : "—",
        allotments: [...list].sort((a, b) => b.age_days - a.age_days),
      };
      if (q) {
        const hay = `${hoa} ${group.types_label} ${list
          .map((a) => `${a.wbifms_allotment_id} ${a.memo_no} ${a.remarks}`)
          .join(" ")}`.toLowerCase();
        if (!hay.includes(q)) continue;
      }
      out.push(group);
    }
    return out.sort((a, b) => b.remaining_balance - a.remaining_balance);
  }, [ageFiltered, search]);

  const sortCols: SortColumnOption<HoaSurrenderGroup>[] = [
    { key: "hoa", label: "HOA", type: "string", getValue: (g) => g.hoa_accounting },
    { key: "allotment_count", label: "Allotments", type: "number", getValue: (g) => g.allotment_count },
    { key: "oldest_age_days", label: "Oldest Age (d)", type: "number", getValue: (g) => g.oldest_age_days },
    { key: "net_allotted", label: "Net Allotted", type: "number", getValue: (g) => g.net_allotted },
    { key: "total_billed", label: "Billed", type: "number", getValue: (g) => g.total_billed },
    { key: "remaining_balance", label: "Unspent", type: "number", getValue: (g) => g.remaining_balance },
    { key: "utilization_pct", label: "Util %", type: "number", getValue: (g) => g.utilization_pct },
  ];

  const sortedGroups = useMemo(
    () => sortRowsMultiLayer(hoaGroups, sortRules, sortCols),
    [hoaGroups, sortRules]
  );

  const totAllot = sortedGroups.reduce((s, g) => s + g.allotment_count, 0);
  const totNet = sortedGroups.reduce((s, g) => s + g.net_allotted, 0);
  const totBilled = sortedGroups.reduce((s, g) => s + g.total_billed, 0);
  const totRem = sortedGroups.reduce((s, g) => s + g.remaining_balance, 0);
  const overallUtil = totNet > 0 ? (totBilled / totNet) * 100 : 0;

  const exportHoaSummary = async (fmt: "excel" | "pdf") => {
    try {
      const payload = {
        filename_prefix: `Surrender_Planning_HOA_Wise_${financialYear}`,
        sheet_name: "Surrender HOA Summary",
        title: "Allotment Surrender Planning — HOA-Wise Summary",
        subtitle: `FY: ${financialYear === "ALL" ? "All FYs" : financialYear} | Min Age: ${minAge}+ days | ${sortedGroups.length} HOAs | Unspent: Rs. ${totRem.toFixed(2)}`,
        landscape: true,
        columns: [
          { label: "Sl.", align: "right" as const, width: 0.45 },
          { label: "Head of Account", align: "left" as const, width: 2.3 },
          { label: "Type", align: "center" as const, width: 1.0 },
          { label: "Allots", align: "right" as const, width: 0.65 },
          { label: "Oldest (d)", align: "right" as const, width: 0.75 },
          { label: "Net Allotted", align: "right" as const, width: 1.2 },
          { label: "Billed", align: "right" as const, width: 1.15 },
          { label: "Unspent (Surrender)", align: "right" as const, width: 1.3 },
          { label: "Util %", align: "right" as const, width: 0.7 },
        ],
        rows: sortedGroups.map((g, i) => [
          String(i + 1),
          g.hoa_accounting,
          g.types_label,
          String(g.allotment_count),
          String(g.oldest_age_days),
          g.net_allotted.toFixed(2),
          g.total_billed.toFixed(2),
          g.remaining_balance.toFixed(2),
          `${g.utilization_pct.toFixed(1)}%`,
        ]),
        totals: [
          "",
          "TOTAL",
          "",
          String(totAllot),
          "",
          totNet.toFixed(2),
          totBilled.toFixed(2),
          totRem.toFixed(2),
          `${overallUtil.toFixed(1)}%`,
        ],
      };
      const saved =
        fmt === "excel"
          ? await api.downloadReportExcel(payload)
          : await api.downloadReportPdf(payload);
      onNotify(`Downloaded ${saved}`, "success");
    } catch (err) {
      onNotify(`Export failed: ${String(err)}`, "error");
    }
  };

  const exportDrilldownHoa = async (group: HoaSurrenderGroup, fmt: "excel" | "pdf") => {
    try {
      const safeHoa = group.hoa_accounting.replace(/[^0-9A-Za-z_-]/g, "_");
      const payload = {
        filename_prefix: `Surrender_Allotments_${safeHoa}_${financialYear}`,
        sheet_name: "Allotments to Surrender",
        title: `Allotments Pending Surrender — ${group.hoa_accounting}`,
        subtitle: `FY: ${financialYear === "ALL" ? "All FYs" : financialYear} | Min Age: ${minAge}+ days | ${group.allotment_count} Allotment(s) | Unspent: Rs. ${group.remaining_balance.toFixed(2)}`,
        landscape: true,
        columns: [
          { label: "Sl.", align: "right" as const, width: 0.4 },
          { label: "Allotment ID", align: "left" as const, width: 1.4 },
          { label: "Type", align: "center" as const, width: 0.8 },
          { label: "Date", align: "center" as const, width: 0.85 },
          { label: "Memo No", align: "left" as const, width: 1.1 },
          { label: "Age (d)", align: "right" as const, width: 0.6 },
          { label: "Net Allotted", align: "right" as const, width: 1.1 },
          { label: "Billed", align: "right" as const, width: 1.05 },
          { label: "Unspent", align: "right" as const, width: 1.1 },
          { label: "Util %", align: "right" as const, width: 0.65 },
        ],
        rows: group.allotments.map((a, i) => [
          String(i + 1),
          a.wbifms_allotment_id,
          a.allotment_type || "-",
          a.allotment_date,
          a.memo_no || "-",
          String(a.age_days),
          a.net_allotted.toFixed(2),
          a.total_billed.toFixed(2),
          a.remaining_balance.toFixed(2),
          `${a.utilization_pct.toFixed(1)}%`,
        ]),
        totals: [
          "",
          "TOTAL",
          "",
          `${group.allotment_count} rows`,
          "",
          "",
          group.net_allotted.toFixed(2),
          group.total_billed.toFixed(2),
          group.remaining_balance.toFixed(2),
          `${group.utilization_pct.toFixed(1)}%`,
        ],
      };
      const saved =
        fmt === "excel"
          ? await api.downloadReportExcel(payload)
          : await api.downloadReportPdf(payload);
      onNotify(`Downloaded ${saved}`, "success");
    } catch (err) {
      onNotify(`Export failed: ${String(err)}`, "error");
    }
  };

  return (
    <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-xs space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-base font-bold text-navy-900">
            Allotment Surrender Planning — HOA-Wise ({sortedGroups.length} HOAs · {totAllot} Allotments)
          </h3>
          <p className="text-xs text-slate-500">
            Total Unspent Balance to Surrender:{" "}
            <strong className="font-mono text-rose-700">{formatINR(totRem)}</strong>{" "}
            · Net Allotted: <span className="font-mono">{formatINR(totNet)}</span> · Overall Util:{" "}
            <span className="font-mono">{overallUtil.toFixed(1)}%</span>
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <div className="relative w-56">
            <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-2" />
            <input
              type="text"
              placeholder="Search HOA, ID, memo..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="w-full pl-8 pr-2.5 py-1.5 text-xs border border-slate-300 rounded-lg"
            />
          </div>
          <select
            value={minAge}
            onChange={(e) => setMinAge(Number(e.target.value))}
            className="px-2.5 py-1.5 text-xs border border-slate-300 rounded-lg bg-white"
          >
            <option value={0}>All unspent allotments</option>
            <option value={30}>Older than 30 days</option>
            <option value={60}>Older than 60 days</option>
            <option value={90}>Older than 90 days</option>
          </select>
          <button
            type="button"
            onClick={() => void exportHoaSummary("excel")}
            className="inline-flex items-center gap-1 px-3 py-1.5 text-xs font-semibold bg-emerald-700 text-white rounded-lg hover:bg-emerald-800"
          >
            <FileSpreadsheet className="w-3.5 h-3.5" /> Excel
          </button>
          <button
            type="button"
            onClick={() => void exportHoaSummary("pdf")}
            className="inline-flex items-center gap-1 px-3 py-1.5 text-xs font-semibold bg-rose-700 text-white rounded-lg hover:bg-rose-800"
          >
            <FileText className="w-3.5 h-3.5" /> PDF
          </button>
        </div>
      </div>

      <MultiSortBar columns={sortCols} rules={sortRules} onChange={setSortRules} />

      <div className="overflow-x-auto">
        <table className="w-full text-xs">
          <thead className="bg-slate-50 border-b text-slate-600 uppercase">
            <tr>
              <th className="py-2 px-2.5 text-left">Head of Account (HOA)</th>
              <th className="py-2 px-2 text-center">Type</th>
              <th className="py-2 px-2 text-right">Allotments</th>
              <th className="py-2 px-2 text-right">Oldest Age</th>
              <th className="py-2 px-2 text-right">Net Allotted</th>
              <th className="py-2 px-2 text-right">Billed</th>
              <th className="py-2 px-2 text-right">Unspent Total</th>
              <th className="py-2 px-2 text-right">Util %</th>
              <th className="py-2 px-2.5 text-right">Action</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {sortedGroups.length === 0 ? (
              <tr>
                <td colSpan={9} className="py-8 text-center text-slate-400">
                  No unspent allotments match the selected aging filter.
                </td>
              </tr>
            ) : (
              sortedGroups.map((g) => (
                <tr
                  key={g.hoa_accounting}
                  className={g.oldest_age_days > 90 ? "bg-rose-50/40 hover:bg-rose-50/70" : "hover:bg-slate-50"}
                >
                  <td className="py-2 px-2.5 font-mono font-semibold text-navy-900">
                    {g.hoa_accounting}
                  </td>
                  <td className="py-2 px-2 text-center text-[10px] font-semibold text-slate-600">
                    {g.types_label}
                  </td>
                  <td className="py-2 px-2 text-right font-mono font-semibold">
                    {g.allotment_count}
                  </td>
                  <td
                    className={`py-2 px-2 text-right font-mono font-semibold ${
                      g.oldest_age_days > 90
                        ? "text-rose-700"
                        : g.oldest_age_days > 60
                        ? "text-amber-700"
                        : "text-slate-600"
                    }`}
                  >
                    {g.oldest_age_days}d
                  </td>
                  <td className="py-2 px-2 text-right font-mono">{formatINR(g.net_allotted)}</td>
                  <td className="py-2 px-2 text-right font-mono">{formatINR(g.total_billed)}</td>
                  <td className="py-2 px-2 text-right font-mono font-bold text-teal-800">
                    {formatINR(g.remaining_balance)}
                  </td>
                  <td className="py-2 px-2 text-right font-mono">{g.utilization_pct.toFixed(1)}%</td>
                  <td className="py-2 px-2.5 text-right whitespace-nowrap">
                    <button
                      type="button"
                      onClick={() => setViewingHoa(g)}
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded-md border border-sky-300 bg-sky-50 text-sky-900 hover:bg-sky-100 text-[11px] font-semibold"
                    >
                      <Eye className="w-3.5 h-3.5" />
                      View Allotments ({g.allotment_count})
                    </button>
                  </td>
                </tr>
              ))
            )}
          </tbody>
          {sortedGroups.length > 0 && (
            <tfoot className="bg-slate-100 border-t border-slate-300 font-mono font-bold text-slate-800">
              <tr>
                <td className="py-2 px-2.5" colSpan={2}>
                  TOTAL ({sortedGroups.length} HOAs)
                </td>
                <td className="py-2 px-2 text-right">{totAllot}</td>
                <td></td>
                <td className="py-2 px-2 text-right">{formatINR(totNet)}</td>
                <td className="py-2 px-2 text-right">{formatINR(totBilled)}</td>
                <td className="py-2 px-2 text-right text-rose-800">{formatINR(totRem)}</td>
                <td className="py-2 px-2 text-right">{overallUtil.toFixed(1)}%</td>
                <td></td>
              </tr>
            </tfoot>
          )}
        </table>
      </div>

      {/* View Allotments under HOA Modal */}
      {viewingHoa && (
        <div className="fixed inset-0 z-50 bg-slate-900/55 flex items-center justify-center p-4">
          <div className="bg-white rounded-2xl shadow-2xl border border-slate-200 w-full max-w-5xl max-h-[86vh] flex flex-col overflow-hidden">
            <div className="px-5 py-3.5 bg-navy-900 text-white flex flex-wrap items-center justify-between gap-2">
              <div>
                <h3 className="text-sm font-bold font-mono">
                  Allotments Pending Surrender — {viewingHoa.hoa_accounting}
                </h3>
                <p className="text-[11px] text-slate-300">
                  {viewingHoa.allotment_count} allotment(s) · Total Unspent:{" "}
                  <strong className="text-emerald-300 font-mono">
                    {formatINR(viewingHoa.remaining_balance)}
                  </strong>{" "}
                  (Filter: {minAge}+ days)
                </p>
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => void exportDrilldownHoa(viewingHoa, "excel")}
                  className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-semibold"
                >
                  <FileSpreadsheet className="w-3.5 h-3.5" /> Excel
                </button>
                <button
                  type="button"
                  onClick={() => void exportDrilldownHoa(viewingHoa, "pdf")}
                  className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-rose-600 hover:bg-rose-500 text-white text-xs font-semibold"
                >
                  <FileText className="w-3.5 h-3.5" /> PDF
                </button>
                <button
                  type="button"
                  onClick={() => setViewingHoa(null)}
                  className="p-1 rounded hover:bg-white/10"
                >
                  <X className="w-4 h-4" />
                </button>
              </div>
            </div>
            <div className="p-4 overflow-y-auto flex-1">
              <table className="w-full text-xs">
                <thead className="bg-slate-50 border-b text-slate-600 uppercase">
                  <tr>
                    <th className="py-2 px-2 text-left">Allotment ID</th>
                    <th className="py-2 px-2 text-center">Type</th>
                    <th className="py-2 px-2 text-center">Date</th>
                    <th className="py-2 px-2 text-left">Memo</th>
                    <th className="py-2 px-2 text-right">Age</th>
                    <th className="py-2 px-2 text-right">Net Allotted</th>
                    <th className="py-2 px-2 text-right">Billed</th>
                    <th className="py-2 px-2 text-right">Unspent</th>
                    <th className="py-2 px-2 text-right">Util %</th>
                    <th className="py-2 px-2 text-left">Remarks</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {viewingHoa.allotments.map((a) => (
                    <tr
                      key={a.allotment_key}
                      className={a.age_days > 90 ? "bg-rose-50/40" : "hover:bg-slate-50"}
                    >
                      <td className="py-2 px-2 font-mono font-bold text-navy-900">
                        {a.wbifms_allotment_id}
                      </td>
                      <td className="py-2 px-2 text-center text-[10px] font-semibold">
                        {a.allotment_type || "—"}
                      </td>
                      <td className="py-2 px-2 text-center font-mono">{a.allotment_date}</td>
                      <td className="py-2 px-2 font-mono text-slate-600">{a.memo_no || "—"}</td>
                      <td
                        className={`py-2 px-2 text-right font-mono font-semibold ${
                          a.age_days > 90
                            ? "text-rose-700"
                            : a.age_days > 60
                            ? "text-amber-700"
                            : "text-slate-600"
                        }`}
                      >
                        {a.age_days}d
                      </td>
                      <td className="py-2 px-2 text-right font-mono">{formatINR(a.net_allotted)}</td>
                      <td className="py-2 px-2 text-right font-mono">{formatINR(a.total_billed)}</td>
                      <td className="py-2 px-2 text-right font-mono font-bold text-teal-800">
                        {formatINR(a.remaining_balance)}
                      </td>
                      <td className="py-2 px-2 text-right font-mono">
                        {a.utilization_pct.toFixed(1)}%
                      </td>
                      <td className="py-2 px-2 text-slate-600 max-w-[180px] truncate">
                        {a.remarks || "—"}
                      </td>
                    </tr>
                  ))}
                </tbody>
                <tfoot className="bg-slate-100 border-t font-mono font-bold">
                  <tr>
                    <td colSpan={5} className="py-2 px-2">
                      TOTAL ({viewingHoa.allotment_count} Allotment(s))
                    </td>
                    <td className="py-2 px-2 text-right">{formatINR(viewingHoa.net_allotted)}</td>
                    <td className="py-2 px-2 text-right">{formatINR(viewingHoa.total_billed)}</td>
                    <td className="py-2 px-2 text-right text-rose-800">
                      {formatINR(viewingHoa.remaining_balance)}
                    </td>
                    <td className="py-2 px-2 text-right">
                      {viewingHoa.utilization_pct.toFixed(1)}%
                    </td>
                    <td></td>
                  </tr>
                </tfoot>
              </table>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
