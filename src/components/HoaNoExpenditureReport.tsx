import React, { useEffect, useMemo, useState } from "react";
import {
  Eye,
  FileSpreadsheet,
  FileText,
  RefreshCw,
  Search,
  X,
} from "lucide-react";
import { api } from "../api/client";
import type {
  AllotmentRecord,
  HoaClosingBalance,
  ReportPdfColumn,
} from "../types/wbifms";
import { formatINR } from "../utils/format";
import {
  ColumnFilterInput,
  matchesColumnFilter,
  MultiSortBar,
  type PageSizeOption,
  paginateRows,
  type SortColumnOption,
  type SortRule,
  sortRowsMultiLayer,
  TablePagination,
} from "./TableControls";

interface HoaNoExpenditureReportProps {
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}

interface UnspentHoaRow extends HoaClosingBalance {
  hoa_type: string; // "WBJIT" | "E-BILLING" | "WBJIT + E-BILLING" | ""
}

function fmtNum(n: number): string {
  return new Intl.NumberFormat("en-IN", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(Number.isFinite(n) ? n : 0);
}

function safeFileSegment(s: string): string {
  return s.replace(/[^0-9A-Za-z_-]/g, "_");
}

function deriveHoaType(types: Set<string>): string {
  const hasW = types.has("WBJIT");
  const hasE = types.has("E-BILLING");
  if (hasW && hasE) return "WBJIT + E-BILLING";
  if (hasW) return "WBJIT";
  if (hasE) return "E-BILLING";
  return "";
}

function renderHoaTypeBadge(hoaType: string) {
  if (hoaType === "WBJIT") {
    return (
      <span className="inline-block px-2 py-0.5 rounded-full bg-indigo-50 text-indigo-800 border border-indigo-200 text-[10px] font-semibold whitespace-nowrap">
        WBJIT
      </span>
    );
  }
  if (hoaType === "E-BILLING") {
    return (
      <span className="inline-block px-2 py-0.5 rounded-full bg-teal-50 text-teal-800 border border-teal-200 text-[10px] font-semibold whitespace-nowrap">
        E-BILLING
      </span>
    );
  }
  if (hoaType === "WBJIT + E-BILLING") {
    return (
      <span className="inline-block px-2 py-0.5 rounded-full bg-amber-50 text-amber-900 border border-amber-200 text-[10px] font-semibold whitespace-nowrap">
        WBJIT + E-BILLING
      </span>
    );
  }
  return <span className="text-slate-300">—</span>;
}

export const HoaNoExpenditureReportView: React.FC<HoaNoExpenditureReportProps> = ({
  financialYear,
  onNotify,
}) => {
  const [rows, setRows] = useState<UnspentHoaRow[]>([]);
  const [allAllotments, setAllAllotments] = useState<AllotmentRecord[]>([]);
  const [loading, setLoading] = useState(false);
  const [search, setSearch] = useState("");
  const [colFilters, setColFilters] = useState({
    hoa: "",
    type: "",
    desc: "",
    count: "",
    net: "",
  });
  const [sortRules, setSortRules] = useState<SortRule[]>([]);
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<PageSizeOption>(50);

  // Drilldown modal for HOA allotment details
  const [modalHoa, setModalHoa] = useState<UnspentHoaRow | null>(null);
  const [modalAllots, setModalAllots] = useState<AllotmentRecord[]>([]);
  const [modalLoading, setModalLoading] = useState(false);
  const [mSearch, setMSearch] = useState("");
  const [mFilters, setMFilters] = useState({
    id: "",
    type: "",
    agency: "",
    date: "",
    memo: "",
    net: "",
    remarks: "",
  });
  const [mSortRules, setMSortRules] = useState<SortRule[]>([]);

  const loadData = async () => {
    setLoading(true);
    try {
      const [stats, allotList] = await Promise.all([
        api.getDashboardStats(financialYear),
        api.listAllotments(financialYear),
      ]);
      setAllAllotments(allotList);
      const typesByHoaFy = new Map<string, Set<string>>();
      for (const a of allotList) {
        const key = `${a.hoa_accounting.trim().toLowerCase()}|${a.financial_year}`;
        if (!typesByHoaFy.has(key)) typesByHoaFy.set(key, new Set());
        const t = (a.allotment_type || "").trim().toUpperCase();
        if (t) typesByHoaFy.get(key)!.add(t);
      }

      // Strictly HOAs with positive allotment received and zero expenditure incurred
      const unspent: UnspentHoaRow[] = stats.hoa_balances
        .filter((h) => h.total_net_allotted > 0 && Math.abs(h.total_expenditure) < 0.005)
        .map((h) => {
          const key = `${h.hoa_accounting.trim().toLowerCase()}|${h.financial_year}`;
          return {
            ...h,
            hoa_type: deriveHoaType(typesByHoaFy.get(key) ?? new Set()),
          };
        });
      setRows(unspent);
    } catch (err) {
      onNotify(`Failed loading unspent HOAs report: ${String(err)}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadData();
    setPage(1);
    setModalHoa(null);
  }, [financialYear]);

  const sortColumns: SortColumnOption<UnspentHoaRow>[] = useMemo(
    () => [
      { key: "hoa", label: "Head of Account", type: "string", getValue: (r) => r.hoa_accounting },
      { key: "type", label: "HOA Type", type: "string", getValue: (r) => r.hoa_type },
      { key: "desc", label: "Description", type: "string", getValue: (r) => r.hoa_description },
      { key: "count", label: "Allotments", type: "number", getValue: (r) => r.allotment_count },
      { key: "allotted", label: "Total Allotted", type: "number", getValue: (r) => r.total_allotted },
      { key: "net", label: "Net Allotted", type: "number", getValue: (r) => r.total_net_allotted },
    ],
    []
  );

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return rows.filter((h) => {
      const gm =
        !q ||
        h.hoa_accounting.toLowerCase().includes(q) ||
        h.hoa_type.toLowerCase().includes(q) ||
        h.hoa_description.toLowerCase().includes(q);
      const tFilter = colFilters.type.trim().toUpperCase();
      const tMatch =
        !tFilter ||
        (tFilter === "UNASSIGNED"
          ? h.hoa_type === ""
          : tFilter === "MIXED"
          ? h.hoa_type === "WBJIT + E-BILLING"
          : h.hoa_type === tFilter);
      return (
        gm &&
        tMatch &&
        matchesColumnFilter(h.hoa_accounting, colFilters.hoa) &&
        matchesColumnFilter(h.hoa_description, colFilters.desc) &&
        matchesColumnFilter(h.allotment_count, colFilters.count) &&
        matchesColumnFilter(h.total_net_allotted, colFilters.net)
      );
    });
  }, [rows, search, colFilters]);

  const activeFilterCount = Object.values(colFilters).filter((v) => v.trim() !== "").length;
  const hasFilters = search.trim() !== "" || activeFilterCount > 0;
  const allSorted = useMemo(() => sortRowsMultiLayer(rows, sortRules, sortColumns), [rows, sortRules, sortColumns]);
  const sortedFiltered = useMemo(() => sortRowsMultiLayer(filtered, sortRules, sortColumns), [filtered, sortRules, sortColumns]);
  const { visibleRows } = paginateRows(sortedFiltered, page, pageSize);

  const totalNet = sortedFiltered.reduce((s, r) => s + r.total_net_allotted, 0);
  const totalAllotCount = sortedFiltered.reduce((s, r) => s + r.allotment_count, 0);

  const exportSummary = async (format: "excel" | "pdf", isFiltered: boolean) => {
    const list = isFiltered ? sortedFiltered : allSorted;
    const totAllot = list.reduce((s, r) => s + r.total_allotted, 0);
    const totWd = list.reduce((s, r) => s + r.total_withdrawal, 0);
    const totNet = list.reduce((s, r) => s + r.total_net_allotted, 0);
    const totCnt = list.reduce((s, r) => s + r.allotment_count, 0);
    const prefix = `Allotted_No_Expenditure_HOAs_${safeFileSegment(financialYear)}${
      isFiltered ? "_Filtered" : ""
    }`;
    const title = "HOAs With Allotment Received & Zero Expenditure";
    const subtitle = `Financial Year: ${financialYear === "ALL" ? "All FYs" : financialYear} | ${
      isFiltered ? `Filtered (${list.length} of ${rows.length} HOAs)` : `Total HOAs: ${list.length}`
    }`;
    const columns: ReportPdfColumn[] = [
      { label: "Sl.", align: "right", width: 0.45 },
      { label: "Head of Account", align: "left", width: 2.25 },
      { label: "HOA Type", align: "center", width: 1.15 },
      { label: "Description", align: "left", width: 2.25 },
      { label: "FY", align: "center", width: 0.85 },
      { label: "Allots", align: "right", width: 0.6 },
      { label: "Allotted (Rs.)", align: "right", width: 1.3 },
      { label: "Withdrawal (Rs.)", align: "right", width: 1.1 },
      { label: "Net Allotted (Rs.)", align: "right", width: 1.35 },
      { label: "Expenditure (Rs.)", align: "right", width: 1.05 },
    ];
    const body = list.map((r, i) => [
      String(i + 1),
      r.hoa_accounting,
      r.hoa_type || "",
      r.hoa_description || "",
      r.financial_year,
      String(r.allotment_count),
      fmtNum(r.total_allotted),
      fmtNum(r.total_withdrawal),
      fmtNum(r.total_net_allotted),
      "0.00",
    ]);
    const totals = [
      "",
      "TOTAL",
      "",
      "",
      "",
      String(totCnt),
      fmtNum(totAllot),
      fmtNum(totWd),
      fmtNum(totNet),
      "0.00",
    ];
    try {
      const saved =
        format === "pdf"
          ? await api.downloadReportPdf({
              filename_prefix: prefix,
              title,
              subtitle,
              landscape: true,
              columns,
              rows: body,
              totals,
            })
          : await api.downloadReportExcel({
              filename_prefix: prefix,
              sheet_name: "Unspent HOAs",
              title,
              subtitle,
              columns,
              rows: body,
              totals,
            });
      onNotify(`Downloaded ${saved}`, "success");
    } catch (err) {
      onNotify(`Export failed: ${String(err)}`, "error");
    }
  };

  // ---------- Drilldown Modal ----------
  const openModal = async (hoaRow: UnspentHoaRow) => {
    setModalHoa(hoaRow);
    setMSearch("");
    setMFilters({ id: "", type: "", agency: "", date: "", memo: "", net: "", remarks: "" });
    setMSortRules([]);
    const cached = allAllotments.filter(
      (a) =>
        a.hoa_accounting.trim().toLowerCase() === hoaRow.hoa_accounting.trim().toLowerCase() &&
        a.financial_year === hoaRow.financial_year
    );
    if (cached.length > 0) {
      setModalAllots(cached);
      setModalLoading(false);
      return;
    }
    setModalLoading(true);
    try {
      const list = await api.listAllotments(financialYear, hoaRow.hoa_accounting);
      setModalAllots(list);
    } catch (err) {
      onNotify(`Failed loading allotment details: ${String(err)}`, "error");
    } finally {
      setModalLoading(false);
    }
  };

  const mSortColumns: SortColumnOption<AllotmentRecord>[] = useMemo(
    () => [
      { key: "id", label: "Allotment ID", type: "string", getValue: (r) => r.wbifms_allotment_id },
      { key: "type", label: "Type", type: "string", getValue: (r) => r.allotment_type || "" },
      { key: "agency", label: "Agency Name", type: "string", getValue: (r) => r.agency_name },
      { key: "date", label: "Date", type: "date", getValue: (r) => r.allotment_date },
      { key: "memo", label: "Memo", type: "string", getValue: (r) => r.memo_no },
      { key: "net", label: "Net Allotted", type: "number", getValue: (r) => r.net_allotted },
      { key: "remarks", label: "Remarks", type: "string", getValue: (r) => r.remarks },
    ],
    []
  );

  const mFiltered = useMemo(() => {
    const q = mSearch.trim().toLowerCase();
    return modalAllots.filter((a) => {
      const gm =
        !q ||
        a.wbifms_allotment_id.toLowerCase().includes(q) ||
        (a.allotment_type || "").toLowerCase().includes(q) ||
        a.agency_name.toLowerCase().includes(q) ||
        a.memo_no.toLowerCase().includes(q) ||
        (a.remarks || "").toLowerCase().includes(q);
      const tNorm = (a.allotment_type || "").trim().toUpperCase();
      const tMatch =
        !mFilters.type ||
        (mFilters.type === "UNASSIGNED" ? tNorm === "" : tNorm === mFilters.type.toUpperCase());
      return (
        gm &&
        tMatch &&
        matchesColumnFilter(a.wbifms_allotment_id, mFilters.id) &&
        matchesColumnFilter(a.agency_name, mFilters.agency) &&
        matchesColumnFilter(a.allotment_date, mFilters.date) &&
        matchesColumnFilter(a.memo_no, mFilters.memo) &&
        matchesColumnFilter(a.net_allotted, mFilters.net) &&
        matchesColumnFilter(a.remarks, mFilters.remarks)
      );
    });
  }, [modalAllots, mSearch, mFilters]);

  const mHasFilters =
    mSearch.trim() !== "" || Object.values(mFilters).some((v) => v.trim() !== "");
  const mAllSorted = useMemo(() => sortRowsMultiLayer(modalAllots, mSortRules, mSortColumns), [modalAllots, mSortRules, mSortColumns]);
  const mSortedFiltered = useMemo(() => sortRowsMultiLayer(mFiltered, mSortRules, mSortColumns), [mFiltered, mSortRules, mSortColumns]);

  const exportModalAllots = async (format: "excel" | "pdf", isFiltered: boolean) => {
    if (!modalHoa) return;
    const list = isFiltered ? mSortedFiltered : mAllSorted;
    const totNet = list.reduce((s, r) => s + r.net_allotted, 0);
    const hasAgency = list.some((r) => (r.agency_name || "").trim() !== "");
    const hasMemo = list.some((r) => (r.memo_no || "").trim() !== "");
    const hasRemarks = list.some((r) => (r.remarks || "").trim() !== "");
    const columns: ReportPdfColumn[] = [
      { label: "Sl.", align: "right", width: 0.45 },
      { label: "Allotment ID", align: "left", width: 2.15 },
      { label: "Type", align: "center", width: 0.9 },
    ];
    if (hasAgency) columns.push({ label: "Agency Name", align: "left", width: 1.8 });
    columns.push({ label: "Date", align: "center", width: 0.85 });
    if (hasMemo) columns.push({ label: "Memo", align: "left", width: 1.0 });
    columns.push({ label: "Net Allotted (Rs.)", align: "right", width: 1.4 });
    if (hasRemarks) columns.push({ label: "Remarks", align: "left", width: 2.1 });

    const body = list.map((r, i) => {
      const line = [String(i + 1), r.wbifms_allotment_id, r.allotment_type || ""];
      if (hasAgency) line.push(r.agency_name || "");
      line.push(r.allotment_date);
      if (hasMemo) line.push(r.memo_no || "");
      line.push(fmtNum(r.net_allotted));
      if (hasRemarks) line.push(r.remarks || "");
      return line;
    });
    const totals: string[] = ["", "TOTAL", ""];
    if (hasAgency) totals.push("");
    totals.push(`${list.length} Allots`);
    if (hasMemo) totals.push("");
    totals.push(fmtNum(totNet));
    if (hasRemarks) totals.push("");

    const prefix = `Unspent_HOA_Allotments_${safeFileSegment(modalHoa.hoa_accounting)}${
      isFiltered ? "_Filtered" : ""
    }`;
    const title = `Allotment Details (No Expenditure) — ${modalHoa.hoa_accounting}`;
    const subtitle = `FY: ${financialYear === "ALL" ? "All FYs" : financialYear}${
      modalHoa.hoa_type ? ` | HOA Type: ${modalHoa.hoa_type}` : ""
    } | ${isFiltered ? `Filtered (${list.length} of ${modalAllots.length})` : `Total: ${list.length}`}`;
    try {
      const saved =
        format === "pdf"
          ? await api.downloadReportPdf({ filename_prefix: prefix, title, subtitle, landscape: true, columns, rows: body, totals })
          : await api.downloadReportExcel({ filename_prefix: prefix, sheet_name: "Allotment Details", title, subtitle, columns, rows: body, totals });
      onNotify(`Downloaded ${saved}`, "success");
    } catch (err) {
      onNotify(`Export failed: ${String(err)}`, "error");
    }
  };

  return (
    <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
      <div className="p-4 border-b border-slate-200 flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-3">
          <span className="text-sm font-semibold text-slate-800">
            {sortedFiltered.length} HOA(s) with Zero Expenditure
          </span>
          <span className="text-xs font-mono font-semibold text-amber-900 bg-amber-50 border border-amber-200 px-2.5 py-0.5 rounded">
            Unspent Total: {formatINR(totalNet)} ({totalAllotCount} allotments)
          </span>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => void loadData()}
            className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs bg-white border border-slate-300 rounded-lg hover:bg-slate-50"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </button>
          <button
            type="button"
            disabled={rows.length === 0}
            onClick={() => void exportSummary("excel", false)}
            className="inline-flex items-center gap-1 px-3 py-1.5 text-xs font-semibold bg-emerald-700 text-white rounded-lg hover:bg-emerald-800 disabled:opacity-40"
          >
            <FileSpreadsheet className="w-3.5 h-3.5" />
            Export Excel
          </button>
          <button
            type="button"
            disabled={rows.length === 0}
            onClick={() => void exportSummary("pdf", false)}
            className="inline-flex items-center gap-1 px-3 py-1.5 text-xs font-semibold bg-rose-700 text-white rounded-lg hover:bg-rose-800 disabled:opacity-40"
          >
            <FileText className="w-3.5 h-3.5" />
            Export PDF
          </button>
          {hasFilters && (
            <>
              <button
                type="button"
                onClick={() => void exportSummary("excel", true)}
                className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-semibold bg-white border border-emerald-700 text-emerald-800 rounded-lg hover:bg-emerald-50"
              >
                <FileSpreadsheet className="w-3.5 h-3.5" />
                Filtered Excel ({sortedFiltered.length})
              </button>
              <button
                type="button"
                onClick={() => void exportSummary("pdf", true)}
                className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-semibold bg-white border border-rose-700 text-rose-800 rounded-lg hover:bg-rose-50"
              >
                <FileText className="w-3.5 h-3.5" />
                Filtered PDF ({sortedFiltered.length})
              </button>
            </>
          )}
          <div className="relative w-full sm:w-64">
            <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              type="text"
              value={search}
              onChange={(e) => { setSearch(e.target.value); setPage(1); }}
              placeholder="Search HOA, type, description..."
              className="w-full pl-8 pr-3 py-1.5 text-xs border border-slate-300 rounded-lg"
            />
          </div>
        </div>
      </div>

      <div className="px-4 py-2 border-b border-slate-100">
        <MultiSortBar
          columns={sortColumns}
          rules={sortRules}
          onChange={(r) => { setSortRules(r); setPage(1); }}
        />
      </div>

      <div className="overflow-x-auto">
        <table className="w-full text-sm">
          <thead className="bg-slate-50 text-slate-600 text-xs uppercase border-b">
            <tr>
              <th className="py-2.5 px-3 text-left">Head of Account</th>
              <th className="py-2.5 px-3 text-left">HOA Type</th>
              <th className="py-2.5 px-3 text-left">Description</th>
              <th className="py-2.5 px-3 text-center">FY</th>
              <th className="py-2.5 px-3 text-right">Allotments</th>
              <th className="py-2.5 px-3 text-right">Net Allotted</th>
              <th className="py-2.5 px-3 text-right">Expenditure</th>
              <th className="py-2.5 px-3 text-right">Action</th>
            </tr>
            <tr className="bg-slate-100/80 border-t border-slate-200">
              <th className="p-1.5">
                <ColumnFilterInput value={colFilters.hoa} onChange={(v) => { setColFilters((c) => ({ ...c, hoa: v })); setPage(1); }} placeholder="Filter HOA..." />
              </th>
              <th className="p-1.5">
                <select
                  value={colFilters.type}
                  onChange={(e) => { setColFilters((c) => ({ ...c, type: e.target.value })); setPage(1); }}
                  className="w-full px-1.5 py-1 text-[11px] font-normal normal-case bg-white border border-slate-200 rounded-md text-slate-800"
                >
                  <option value="">All</option>
                  <option value="WBJIT">WBJIT</option>
                  <option value="E-BILLING">E-BILLING</option>
                  <option value="MIXED">Mixed</option>
                  <option value="UNASSIGNED">Unassigned</option>
                </select>
              </th>
              <th className="p-1.5">
                <ColumnFilterInput value={colFilters.desc} onChange={(v) => { setColFilters((c) => ({ ...c, desc: v })); setPage(1); }} placeholder="Description..." />
              </th>
              <th className="p-1.5"></th>
              <th className="p-1.5">
                <ColumnFilterInput value={colFilters.count} onChange={(v) => { setColFilters((c) => ({ ...c, count: v })); setPage(1); }} placeholder=">1" alignRight />
              </th>
              <th className="p-1.5">
                <ColumnFilterInput value={colFilters.net} onChange={(v) => { setColFilters((c) => ({ ...c, net: v })); setPage(1); }} placeholder=">0" alignRight />
              </th>
              <th className="p-1.5"></th>
              <th className="p-1.5"></th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {loading ? (
              <tr><td colSpan={8} className="py-8 text-center text-slate-400">Loading unspent HOAs...</td></tr>
            ) : visibleRows.length === 0 ? (
              <tr><td colSpan={8} className="py-8 text-center text-slate-400">All allotted HOAs have incurred expenditure or no records match filters.</td></tr>
            ) : (
              visibleRows.map((h) => (
                <tr key={`${h.hoa_accounting}-${h.financial_year}`} className="hover:bg-slate-50">
                  <td className="py-2.5 px-3 font-mono font-semibold text-navy-900">{h.hoa_accounting}</td>
                  <td className="py-2.5 px-3">{renderHoaTypeBadge(h.hoa_type)}</td>
                  <td className="py-2.5 px-3 text-slate-600 text-xs">{h.hoa_description || "—"}</td>
                  <td className="py-2.5 px-3 text-center font-mono text-xs">{h.financial_year}</td>
                  <td className="py-2.5 px-3 text-right font-mono">{h.allotment_count}</td>
                  <td className="py-2.5 px-3 text-right font-mono font-semibold text-amber-800">{formatINR(h.total_net_allotted)}</td>
                  <td className="py-2.5 px-3 text-right font-mono text-slate-400">{formatINR(0)}</td>
                  <td className="py-2.5 px-3 text-right">
                    <button
                      type="button"
                      onClick={() => void openModal(h)}
                      className="inline-flex items-center gap-1 px-2.5 py-1 text-xs font-semibold rounded-md bg-indigo-50 text-indigo-800 border border-indigo-200 hover:bg-indigo-100"
                    >
                      <Eye className="w-3.5 h-3.5" />
                      View Allotments
                    </button>
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>
      <TablePagination
        totalRows={sortedFiltered.length}
        page={page}
        pageSize={pageSize}
        onPageChange={setPage}
        onPageSizeChange={setPageSize}
        activeFilterCount={activeFilterCount}
        onClearFilters={() => { setColFilters({ hoa: "", type: "", desc: "", count: "", net: "" }); setSearch(""); setPage(1); }}
      />

      {/* Allotment Details Drilldown Modal */}
      {modalHoa && (
        <div className="fixed inset-0 z-50 bg-slate-950/65 p-4 flex items-center justify-center">
          <div className="w-full max-w-6xl max-h-[90vh] bg-white rounded-xl shadow-2xl border border-slate-200 flex flex-col overflow-hidden">
            <div className="px-5 py-3.5 bg-slate-50 border-b border-slate-200 flex flex-wrap items-center justify-between gap-2">
              <div>
                <h3 className="font-bold text-navy-900 text-sm flex items-center gap-2">
                  <span>
                    Allotment Details — <span className="font-mono">{modalHoa.hoa_accounting}</span>
                  </span>
                  {renderHoaTypeBadge(modalHoa.hoa_type)}
                </h3>
                <p className="text-xs text-slate-500">
                  {modalHoa.hoa_description || "Zero Expenditure HOA"} · Net Allotted: {formatINR(modalHoa.total_net_allotted)}
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-1.5">
                <button type="button" onClick={() => void exportModalAllots("excel", false)} className="inline-flex items-center gap-1 px-2.5 py-1 text-xs font-semibold bg-emerald-700 text-white rounded-md hover:bg-emerald-800">
                  <FileSpreadsheet className="w-3.5 h-3.5" /> Excel
                </button>
                <button type="button" onClick={() => void exportModalAllots("pdf", false)} className="inline-flex items-center gap-1 px-2.5 py-1 text-xs font-semibold bg-rose-700 text-white rounded-md hover:bg-rose-800">
                  <FileText className="w-3.5 h-3.5" /> PDF
                </button>
                {mHasFilters && (
                  <>
                    <button type="button" onClick={() => void exportModalAllots("excel", true)} className="inline-flex items-center gap-1 px-2.5 py-1 text-xs font-semibold bg-white border border-emerald-700 text-emerald-800 rounded-md hover:bg-emerald-50">
                      <FileSpreadsheet className="w-3.5 h-3.5" /> Filtered Excel ({mSortedFiltered.length})
                    </button>
                    <button type="button" onClick={() => void exportModalAllots("pdf", true)} className="inline-flex items-center gap-1 px-2.5 py-1 text-xs font-semibold bg-white border border-rose-700 text-rose-800 rounded-md hover:bg-rose-50">
                      <FileText className="w-3.5 h-3.5" /> Filtered PDF ({mSortedFiltered.length})
                    </button>
                  </>
                )}
                <button type="button" onClick={() => setModalHoa(null)} className="p-1.5 rounded-lg hover:bg-slate-200 text-slate-600">
                  <X className="w-4 h-4" />
                </button>
              </div>
            </div>
            <div className="p-4 space-y-2.5 overflow-y-auto flex-1">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="relative w-full sm:w-72">
                  <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
                  <input type="text" value={mSearch} onChange={(e) => setMSearch(e.target.value)} placeholder="Search ID, agency, memo, remarks..." className="w-full pl-8 pr-3 py-1 text-xs border border-slate-300 rounded-lg" />
                </div>
                {mHasFilters && (
                  <button type="button" onClick={() => { setMSearch(""); setMFilters({ id: "", type: "", agency: "", date: "", memo: "", net: "", remarks: "" }); }} className="text-[11px] px-2 py-1 rounded bg-indigo-50 text-indigo-700 border border-indigo-200">
                    Clear Filters
                  </button>
                )}
              </div>
              <MultiSortBar columns={mSortColumns} rules={mSortRules} onChange={setMSortRules} />
              <div className="border border-slate-200 rounded-lg overflow-hidden">
                <table className="w-full text-xs">
                  <thead className="bg-slate-100 text-slate-600 border-b">
                    <tr>
                      <th className="py-1.5 px-2.5 text-left">Allotment ID</th>
                      <th className="py-1.5 px-2.5 text-left">Type</th>
                      <th className="py-1.5 px-2.5 text-left">Agency Name</th>
                      <th className="py-1.5 px-2.5 text-left">Date</th>
                      <th className="py-1.5 px-2.5 text-left">Memo</th>
                      <th className="py-1.5 px-2.5 text-right">Net Allotted</th>
                      <th className="py-1.5 px-2.5 text-left">Remarks</th>
                    </tr>
                    <tr className="bg-slate-50 border-t">
                      <th className="p-1"><ColumnFilterInput value={mFilters.id} onChange={(v) => setMFilters((c) => ({ ...c, id: v }))} placeholder="ID..." /></th>
                      <th className="p-1">
                        <select value={mFilters.type} onChange={(e) => setMFilters((c) => ({ ...c, type: e.target.value }))} className="w-full px-1 py-1 text-[11px] bg-white border border-slate-200 rounded-md">
                          <option value="">All</option>
                          <option value="WBJIT">WBJIT</option>
                          <option value="E-BILLING">E-BILLING</option>
                          <option value="UNASSIGNED">Unassigned</option>
                        </select>
                      </th>
                      <th className="p-1"><ColumnFilterInput value={mFilters.agency} onChange={(v) => setMFilters((c) => ({ ...c, agency: v }))} placeholder="Agency..." /></th>
                      <th className="p-1"><ColumnFilterInput value={mFilters.date} onChange={(v) => setMFilters((c) => ({ ...c, date: v }))} placeholder="Date..." /></th>
                      <th className="p-1"><ColumnFilterInput value={mFilters.memo} onChange={(v) => setMFilters((c) => ({ ...c, memo: v }))} placeholder="Memo..." /></th>
                      <th className="p-1"><ColumnFilterInput value={mFilters.net} onChange={(v) => setMFilters((c) => ({ ...c, net: v }))} placeholder=">0" alignRight /></th>
                      <th className="p-1"><ColumnFilterInput value={mFilters.remarks} onChange={(v) => setMFilters((c) => ({ ...c, remarks: v }))} placeholder="Remarks..." /></th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-100">
                    {modalLoading ? (
                      <tr><td colSpan={7} className="py-6 text-center text-slate-400">Loading allotments...</td></tr>
                    ) : mSortedFiltered.length === 0 ? (
                      <tr><td colSpan={7} className="py-6 text-center text-slate-400">No allotments found.</td></tr>
                    ) : (
                      mSortedFiltered.map((a) => (
                        <tr key={a.allotment_key} className="hover:bg-slate-50">
                          <td className="py-1.5 px-2.5 font-mono font-medium">{a.wbifms_allotment_id}</td>
                          <td className="py-1.5 px-2.5 whitespace-nowrap">
                            {renderHoaTypeBadge((a.allotment_type || "").trim().toUpperCase())}
                          </td>
                          <td className="py-1.5 px-2.5">{a.agency_name || "—"}</td>
                          <td className="py-1.5 px-2.5 whitespace-nowrap">{a.allotment_date}</td>
                          <td className="py-1.5 px-2.5">{a.memo_no || "—"}</td>
                          <td className="py-1.5 px-2.5 text-right font-mono font-semibold text-amber-800">{formatINR(a.net_allotted)}</td>
                          <td className="py-1.5 px-2.5">{a.remarks || "—"}</td>
                        </tr>
                      ))
                    )}
                  </tbody>
                  {mSortedFiltered.length > 0 && (
                    <tfoot className="bg-slate-100 border-t font-semibold">
                      <tr>
                        <td colSpan={5} className="py-1.5 px-2.5 text-right">Total ({mSortedFiltered.length} allotments):</td>
                        <td className="py-1.5 px-2.5 text-right font-mono text-amber-900">
                          {formatINR(mSortedFiltered.reduce((s, r) => s + r.net_allotted, 0))}
                        </td>
                        <td className="py-1.5 px-2.5"></td>
                      </tr>
                    </tfoot>
                  )}
                </table>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
