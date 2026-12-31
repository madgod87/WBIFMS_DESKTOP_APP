import React, { useEffect, useState } from "react";
import {
  Download,
  RefreshCw,
  Search,
  Wallet,
  ArrowDownCircle,
  IndianRupee,
  FileSpreadsheet,
  FileText,
  ChevronDown,
  ChevronRight,
  Receipt,
} from "lucide-react";
import { api } from "../api/client";
import type {
  AllotmentRecord,
  BillSummary,
  DashboardStats,
  HoaClosingBalance,
  NavTab,
} from "../types/wbifms";
import { formatINR } from "../utils/format";
import { HoaDrilldownPanel, type HoaDrilldownTab } from "./HoaDrilldownPanel";
import {
  ColumnFilterInput,
  matchesColumnFilter,
  MultiSortBar,
  type SortColumnOption,
  type SortRule,
  sortRowsMultiLayer,
} from "./TableControls";

interface DashboardViewProps {
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onQuickBill: (hoa: string) => void;
  onNavigateTab?: (tab: NavTab) => void;
  onOpenAttentionItem?: (item: {
    key: string;
    label: string;
    target_tab: NavTab;
    filter_ids: string[];
  }) => void;
  focusHoa?: string | null;
  onClearFocusHoa?: () => void;
}

export const DashboardView: React.FC<DashboardViewProps> = ({
  financialYear,
  onNotify,
  onQuickBill,
  focusHoa,
  onClearFocusHoa,
}) => {
  const [stats, setStats] = useState<DashboardStats | null>(null);
  const [search, setSearch] = useState("");
  const [colFilters, setColFilters] = useState({
    hoa: "",
    desc: "",
    net: "",
    exp: "",
    closing: "",
  });
  const [loading, setLoading] = useState(false);
  const [expandedHoa, setExpandedHoa] = useState<string | null>(null);
  const [expandedTab, setExpandedTab] = useState<HoaDrilldownTab>("allotments");
  const [hoaAllotments, setHoaAllotments] = useState<AllotmentRecord[]>([]);
  const [fyBills, setFyBills] = useState<BillSummary[] | null>(null);
  const [loadingAllotments, setLoadingAllotments] = useState(false);
  const [loadingBills, setLoadingBills] = useState(false);
  const [sortRules, setSortRules] = useState<SortRule[]>([]);

  const loadData = async () => {
    setLoading(true);
    try {
      const data = await api.getDashboardStats(financialYear);
      setStats(data);
      setFyBills(null);
      if (expandedHoa) {
        await loadHoaAllotments(expandedHoa);
        const list = await api.listBills(financialYear);
        setFyBills(list);
      }
    } catch (err) {
      onNotify(`Failed loading dashboard: ${String(err)}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadData();
    setExpandedHoa(null);
    setHoaAllotments([]);
    setFyBills(null);
  }, [financialYear]);

  const ensureBillsLoaded = async () => {
    if (fyBills !== null) return;
    setLoadingBills(true);
    try {
      const list = await api.listBills(financialYear);
      setFyBills(list);
    } catch (err) {
      onNotify(`Failed loading HOA bills: ${String(err)}`, "error");
    } finally {
      setLoadingBills(false);
    }
  };

  const loadHoaAllotments = async (hoa: string) => {
    setLoadingAllotments(true);
    try {
      const rows = await api.listAllotments(financialYear, hoa);
      setHoaAllotments(rows);
    } catch (err) {
      onNotify(`Failed loading allotments: ${String(err)}`, "error");
    } finally {
      setLoadingAllotments(false);
    }
  };

  const openHoaPanel = async (hoa: string, tab: HoaDrilldownTab) => {
    if (expandedHoa === hoa && expandedTab === tab) {
      setExpandedHoa(null);
      return;
    }
    const switchingHoa = expandedHoa !== hoa;
    setExpandedHoa(hoa);
    setExpandedTab(tab);
    if (switchingHoa) {
      setHoaAllotments([]);
      await Promise.all([loadHoaAllotments(hoa), ensureBillsLoaded()]);
    } else {
      void ensureBillsLoaded();
    }
  };

  const toggleExpand = (hoa: string) => {
    void openHoaPanel(hoa, "allotments");
  };

  useEffect(() => {
    if (!focusHoa) return;
    setSearch(focusHoa);
    void openHoaPanel(focusHoa, "allotments");
    onClearFocusHoa?.();
  }, [focusHoa]);

  const handleExportExcel = async () => {
    try {
      const saved = await api.downloadClosingBalanceExcel(financialYear);
      onNotify(`Downloaded ${saved}`, "success");
    } catch (err) {
      onNotify(`Excel export failed: ${String(err)}`, "error");
    }
  };

  const handleExportFilteredExcel = async () => {
    try {
      const allowedHoas = new Set(filtered.map((h) => h.hoa_accounting));
      const allAllotments = await api.listAllotments(financialYear);
      const filteredAllotments = allAllotments.filter((a) =>
        allowedHoas.has(a.hoa_accounting)
      );
      const saved = await api.downloadFilteredClosingBalanceExcel(
        financialYear,
        filtered,
        filteredAllotments
      );
      onNotify(`Downloaded filtered view (${filtered.length} HOAs): ${saved}`, "success");
    } catch (err) {
      onNotify(`Filtered Excel export failed: ${String(err)}`, "error");
    }
  };

  const filtered = (stats?.hoa_balances ?? []).filter((h) => {
    const q = search.trim().toLowerCase();
    const globalMatch =
      !q ||
      h.hoa_accounting.toLowerCase().includes(q) ||
      h.hoa_description.toLowerCase().includes(q);
    return (
      globalMatch &&
      matchesColumnFilter(h.hoa_accounting, colFilters.hoa) &&
      matchesColumnFilter(h.hoa_description, colFilters.desc) &&
      matchesColumnFilter(h.total_net_allotted, colFilters.net) &&
      matchesColumnFilter(h.total_expenditure, colFilters.exp) &&
      matchesColumnFilter(h.closing_balance, colFilters.closing)
    );
  });

  const activeColFilterCount = Object.values(colFilters).filter((v) => v.trim() !== "").length;
  const hasActiveFilters = search.trim() !== "" || activeColFilterCount > 0;

  const sortColumns: SortColumnOption<HoaClosingBalance>[] = [
    { key: "hoa", label: "Head of Account", type: "string", getValue: (r) => r.hoa_accounting },
    { key: "desc", label: "Description", type: "string", getValue: (r) => r.hoa_description },
    { key: "net", label: "Net Allotted", type: "number", getValue: (r) => r.total_net_allotted },
    { key: "exp", label: "Expenditure", type: "number", getValue: (r) => r.total_expenditure },
    { key: "closing", label: "Closing Balance", type: "number", getValue: (r) => r.closing_balance },
    { key: "count", label: "Allotments", type: "number", getValue: (r) => r.allotment_count },
  ];
  const allSortedHoas = sortRowsMultiLayer(stats?.hoa_balances ?? [], sortRules, sortColumns);
  const sortedFiltered = sortRowsMultiLayer(filtered, sortRules, sortColumns);

  const fmtNum = (n: number) =>
    new Intl.NumberFormat("en-IN", { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(n || 0);

  const handleExportPdf = async (rowsToExport: HoaClosingBalance[], isFiltered: boolean) => {
    try {
      const totNet = rowsToExport.reduce((s, r) => s + r.total_net_allotted, 0);
      const totExp = rowsToExport.reduce((s, r) => s + r.total_expenditure, 0);
      const totClose = rowsToExport.reduce((s, r) => s + r.closing_balance, 0);
      const totCount = rowsToExport.reduce((s, r) => s + r.allotment_count, 0);
      const saved = await api.downloadReportPdf({
        filename_prefix: `Closing_Balance_${financialYear}${isFiltered ? "_Filtered" : ""}`,
        title: "Head of Account Wise Closing Balance Report",
        subtitle: `Financial Year: ${financialYear === "ALL" ? "All FYs" : financialYear}${
          isFiltered ? ` | Filtered (${rowsToExport.length} HOAs)` : ` | Total HOAs: ${rowsToExport.length}`
        }`,
        landscape: false,
        columns: [
          { label: "Sl.", align: "right", width: 0.45 },
          { label: "Head of Account", align: "left", width: 2.0 },
          { label: "Description", align: "left", width: 2.3 },
          { label: "Allots", align: "right", width: 0.6 },
          { label: "Net Allotted (Rs.)", align: "right", width: 1.2 },
          { label: "Expenditure (Rs.)", align: "right", width: 1.2 },
          { label: "Closing Balance (Rs.)", align: "right", width: 1.25 },
        ],
        rows: rowsToExport.map((r, i) => [
          String(i + 1),
          r.hoa_accounting,
          r.hoa_description || "-",
          String(r.allotment_count),
          fmtNum(r.total_net_allotted),
          fmtNum(r.total_expenditure),
          fmtNum(r.closing_balance),
        ]),
        totals: [
          "",
          "TOTAL",
          "",
          String(totCount),
          fmtNum(totNet),
          fmtNum(totExp),
          fmtNum(totClose),
        ],
      });
      onNotify(`Downloaded ${saved}`, "success");
    } catch (err) {
      onNotify(`PDF export failed: ${String(err)}`, "error");
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-navy-900">
            Closing Balance Dashboard
          </h2>
          <p className="text-sm text-slate-500">
            Live SQLite balance views across Heads of Account ({financialYear === "ALL" ? "All FYs" : `FY ${financialYear}`})
          </p>
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={loadData}
            className="inline-flex items-center gap-1.5 px-3 py-2 text-sm bg-white border border-slate-300 rounded-lg hover:bg-slate-50"
          >
            <RefreshCw className={`w-4 h-4 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </button>
          <button
            onClick={handleExportExcel}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 text-sm font-medium bg-emerald-700 text-white rounded-lg hover:bg-emerald-800 shadow-sm"
          >
            <FileSpreadsheet className="w-4 h-4" />
            Export Excel (.xlsx)
          </button>
          <button
            onClick={() => void handleExportPdf(allSortedHoas, false)}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 text-sm font-medium bg-rose-700 text-white rounded-lg hover:bg-rose-800 shadow-sm"
          >
            <FileText className="w-4 h-4" />
            Export PDF (A4)
          </button>
          {hasActiveFilters && (
            <>
              <button
                onClick={handleExportFilteredExcel}
                className="inline-flex items-center gap-1.5 px-3 py-2 text-sm font-medium bg-white border border-emerald-700 text-emerald-800 rounded-lg hover:bg-emerald-50 shadow-sm"
              >
                <FileSpreadsheet className="w-4 h-4" />
                Filtered Excel ({filtered.length})
              </button>
              <button
                onClick={() => void handleExportPdf(sortedFiltered, true)}
                className="inline-flex items-center gap-1.5 px-3 py-2 text-sm font-medium bg-white border border-rose-700 text-rose-800 rounded-lg hover:bg-rose-50 shadow-sm"
              >
                <FileText className="w-4 h-4" />
                Filtered PDF ({filtered.length})
              </button>
            </>
          )}
        </div>
      </div>

      {/* KPI Cards */}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-sm">
          <div className="flex items-center justify-between text-slate-500 text-xs uppercase tracking-wider">
            <span>Net Allotted</span>
            <ArrowDownCircle className="w-4 h-4 text-sky-600" />
          </div>
          <div className="mt-2 text-xl font-bold text-slate-900 font-mono">
            {formatINR(stats?.total_net_allotted ?? 0)}
          </div>
          <div className="mt-1 text-xs text-slate-500">
            {stats?.total_allotments ?? 0} allotment entries
          </div>
        </div>

        <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-sm">
          <div className="flex items-center justify-between text-slate-500 text-xs uppercase tracking-wider">
            <span>Total Expenditure</span>
            <IndianRupee className="w-4 h-4 text-amber-600" />
          </div>
          <div className="mt-2 text-xl font-bold text-slate-900 font-mono">
            {formatINR(stats?.total_expenditure ?? 0)}
          </div>
          <div className="mt-1 text-xs text-slate-500">
            {stats?.total_bills ?? 0} bills booked
          </div>
        </div>

        <div className="bg-white rounded-xl border border-teal-200 p-4 shadow-sm bg-teal-50/30">
          <div className="flex items-center justify-between text-teal-800 text-xs uppercase tracking-wider font-semibold">
            <span>Closing Balance</span>
            <Wallet className="w-4 h-4 text-teal-600" />
          </div>
          <div className="mt-2 text-xl font-bold text-teal-900 font-mono">
            {formatINR(stats?.total_closing_balance ?? 0)}
          </div>
          <div className="mt-1 text-xs text-teal-700">
            Available across {stats?.hoa_balances.length ?? 0} HOAs
          </div>
        </div>

        <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-sm">
          <div className="flex items-center justify-between text-slate-500 text-xs uppercase tracking-wider">
            <span>Utilization Rate</span>
            <Download className="w-4 h-4 text-slate-400" />
          </div>
          <div className="mt-2 text-xl font-bold text-slate-900 font-mono">
            {stats && stats.total_net_allotted > 0
              ? `${((stats.total_expenditure / stats.total_net_allotted) * 100).toFixed(1)}%`
              : "0.0%"}
          </div>
          <div className="mt-2 w-full h-1.5 bg-slate-100 rounded-full overflow-hidden">
            <div
              className="h-full bg-teal-600 rounded-full"
              style={{
                width: `${
                  stats && stats.total_net_allotted > 0
                    ? Math.min(100, (stats.total_expenditure / stats.total_net_allotted) * 100)
                    : 0
                }%`,
              }}
            />
          </div>
        </div>
      </div>

      {/* HOA Closing Balance Table */}
      <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
        <div className="p-4 border-b border-slate-200 flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <h3 className="font-semibold text-slate-800">
              Head of Account Wise Closing Balance ({filtered.length})
            </h3>
            {activeColFilterCount > 0 && (
              <button
                type="button"
                onClick={() => setColFilters({ hoa: "", desc: "", net: "", exp: "", closing: "" })}
                className="text-xs px-2 py-0.5 rounded-md bg-indigo-50 text-indigo-700 border border-indigo-200 hover:bg-indigo-100"
              >
                Clear {activeColFilterCount} filter(s)
              </button>
            )}
          </div>
          <div className="relative w-full sm:w-72">
            <Search className="w-4 h-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              type="text"
              placeholder="Search HOA or description..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="w-full pl-9 pr-3 py-1.5 text-sm border border-slate-300 rounded-lg"
            />
          </div>
        </div>

        <div className="px-4 py-2 border-b border-slate-100">
          <MultiSortBar columns={sortColumns} rules={sortRules} onChange={setSortRules} />
        </div>

        <div className="overflow-x-auto">
          <table className="w-full text-sm">
            <thead className="bg-slate-50 text-slate-600 text-xs uppercase border-b border-slate-200">
              <tr>
                <th className="py-2.5 px-3 text-left w-8"></th>
                <th className="py-2.5 px-3 text-left">Head of Account</th>
                <th className="py-2.5 px-3 text-left">Description</th>
                <th className="py-2.5 px-3 text-right">Net Allotted</th>
                <th className="py-2.5 px-3 text-right">Expenditure</th>
                <th className="py-2.5 px-3 text-right">Closing Balance</th>
                <th className="py-2.5 px-3 text-right">Action</th>
              </tr>
              <tr className="bg-slate-100/80 border-t border-slate-200">
                <th className="py-1.5 px-3"></th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.hoa}
                    onChange={(v) => setColFilters((c) => ({ ...c, hoa: v }))}
                    placeholder="Filter HOA..."
                  />
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.desc}
                    onChange={(v) => setColFilters((c) => ({ ...c, desc: v }))}
                    placeholder="Filter description..."
                  />
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.net}
                    onChange={(v) => setColFilters((c) => ({ ...c, net: v }))}
                    placeholder="e.g. >0"
                    alignRight
                  />
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.exp}
                    onChange={(v) => setColFilters((c) => ({ ...c, exp: v }))}
                    placeholder="e.g. >0"
                    alignRight
                  />
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.closing}
                    onChange={(v) => setColFilters((c) => ({ ...c, closing: v }))}
                    placeholder="e.g. <0 or >0"
                    alignRight
                  />
                </th>
                <th className="py-1.5 px-3"></th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {sortedFiltered.length === 0 ? (
                <tr>
                  <td colSpan={7} className="py-10 text-center text-slate-400">
                    No allotment data found for this Financial Year. Import a WBIFMS{" "}
                    <span className="font-mono text-slate-600">ddoWiseAllotment.pdf</span>{" "}
                    or add a manual allotment to get started.
                  </td>
                </tr>
              ) : (
                sortedFiltered.map((h) => {
                  const isExpanded = expandedHoa === h.hoa_accounting;
                  const lowBalance = h.closing_balance < 0;
                  return (
                    <React.Fragment key={`${h.hoa_accounting}-${h.financial_year}`}>
                      <tr className="hover:bg-slate-50/80">
                        <td className="py-2.5 px-3">
                          <button
                            onClick={() => toggleExpand(h.hoa_accounting)}
                            className="text-slate-500 hover:text-slate-900"
                            title="Show Sanction IDs under this HOA"
                          >
                            {isExpanded ? (
                              <ChevronDown className="w-4 h-4" />
                            ) : (
                              <ChevronRight className="w-4 h-4" />
                            )}
                          </button>
                        </td>
                        <td className="py-2.5 px-3 font-mono font-semibold text-navy-900">
                          {h.hoa_accounting}
                          <span className="ml-2 text-[11px] font-sans font-normal text-slate-400">
                            ({h.allotment_count})
                          </span>
                        </td>
                        <td className="py-2.5 px-3 text-slate-600 max-w-xs truncate">
                          {h.hoa_description || <span className="italic text-slate-400">—</span>}
                        </td>
                        <td className="py-2.5 px-3 text-right font-mono">
                          {formatINR(h.total_net_allotted)}
                        </td>
                        <td className="py-2.5 px-3 text-right font-mono text-amber-700">
                          {formatINR(h.total_expenditure)}
                        </td>
                        <td
                          className={`py-2.5 px-3 text-right font-mono font-semibold ${
                            lowBalance ? "text-red-600" : "text-emerald-700"
                          }`}
                        >
                          {formatINR(h.closing_balance)}
                        </td>
                        <td className="py-2.5 px-3 text-right whitespace-nowrap">
                          <div className="inline-flex items-center gap-1.5">
                            <button
                              type="button"
                              onClick={() => void openHoaPanel(h.hoa_accounting, "bills")}
                              className={`inline-flex items-center gap-1 text-xs px-2.5 py-1 rounded-md border transition-colors ${
                                isExpanded && expandedTab === "bills"
                                  ? "bg-amber-600 text-white border-amber-700"
                                  : "bg-amber-50 text-amber-800 border-amber-200 hover:bg-amber-100"
                              }`}
                              title="View, filter, sort & export bills under this HOA"
                            >
                              <Receipt className="w-3 h-3" />
                              View Bills
                            </button>
                            <button
                              onClick={() => onQuickBill(h.hoa_accounting)}
                              className="text-xs px-2.5 py-1 rounded-md bg-navy-900 text-white hover:bg-navy-800"
                            >
                              + Bill
                            </button>
                          </div>
                        </td>
                      </tr>
                      {isExpanded && (
                        <tr className="bg-slate-50/70">
                          <td colSpan={7} className="px-6 py-3">
                            <HoaDrilldownPanel
                              hoa={h.hoa_accounting}
                              financialYear={financialYear}
                              activeTab={expandedTab}
                              onChangeTab={(tab) => {
                                setExpandedTab(tab);
                                if (tab === "bills") void ensureBillsLoaded();
                              }}
                              allotments={hoaAllotments}
                              bills={(fyBills ?? []).filter(
                                (b) =>
                                  b.hoa_accounting.trim().toLowerCase() ===
                                  h.hoa_accounting.trim().toLowerCase()
                              )}
                              loadingAllotments={loadingAllotments}
                              loadingBills={loadingBills}
                              onNotify={onNotify}
                            />
                          </td>
                        </tr>
                      )}
                    </React.Fragment>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};
