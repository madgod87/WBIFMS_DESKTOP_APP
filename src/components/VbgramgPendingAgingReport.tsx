import React, { useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  Clock,
  Eye,
  FileSpreadsheet,
  FileText,
  RefreshCw,
  Search,
  X,
} from "lucide-react";
import { api } from "../api/client";
import type {
  ReportPdfColumn,
  ReportPdfStyle,
  VbgramgGpBillItem,
  VbgramgGpStatusReport,
} from "../types/wbifms";
import { formatDateDDMMYYYY, formatINR } from "../utils/format";
import { VBGRAMG_BILL_TYPES } from "../utils/vbgramg";
import { PdfStyleToggle, usePdfStyle } from "./PdfStyleToggle";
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

interface PendingBillItem extends VbgramgGpBillItem {
  age_days: number;
}

interface PendingGpSummaryRow {
  gp_name: string;
  bill_count: number;
  fto_count: number;
  total_amount: number;
  net_amount: number;
  oldest_days: number;
  oldest_bill_date: string;
  bills: PendingBillItem[];
}

function fmtNum(v: number): string {
  return new Intl.NumberFormat("en-IN", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(Number.isFinite(v) ? v : 0);
}

export function parseBillDateLocal(raw: string): Date | null {
  const s = (raw || "").trim();
  if (!s) return null;
  let day = 0;
  let month = 0;
  let year = 0;

  const ymd = s.match(/^(\d{4})[-/.](\d{1,2})[-/.](\d{1,2})(?:$|[T\s])/);
  const dmy = s.match(/^(\d{1,2})[-/.](\d{1,2})[-/.](\d{4})(?:$|[T\s])/);
  if (ymd) {
    year = Number(ymd[1]);
    month = Number(ymd[2]);
    day = Number(ymd[3]);
  } else if (dmy) {
    day = Number(dmy[1]);
    month = Number(dmy[2]);
    year = Number(dmy[3]);
  } else {
    return null;
  }

  const dt = new Date(year, month - 1, day);
  if (
    dt.getFullYear() !== year ||
    dt.getMonth() !== month - 1 ||
    dt.getDate() !== day
  ) {
    return null;
  }
  dt.setHours(0, 0, 0, 0);
  return dt;
}

export function daysElapsedFromBillDate(raw: string, today: Date = new Date()): number | null {
  const billDt = parseBillDateLocal(raw);
  if (!billDt) return null;
  const todayMid = new Date(today.getFullYear(), today.getMonth(), today.getDate());
  return Math.floor((todayMid.getTime() - billDt.getTime()) / 86_400_000);
}

function ageBadgeClass(days: number): string {
  if (days > 14) return "bg-rose-100 text-rose-800 border-rose-200";
  if (days > 7) return "bg-orange-100 text-orange-800 border-orange-200";
  if (days > 3) return "bg-amber-100 text-amber-800 border-amber-200";
  return "bg-slate-100 text-slate-700 border-slate-200";
}

function buildBillExportCols(): ReportPdfColumn[] {
  return [
    { label: "Sl.", align: "right", width: 0.45 },
    { label: "GP Name", align: "left", width: 1.4 },
    { label: "Bill No", align: "left", width: 1.15 },
    { label: "Bill Date", align: "center", width: 0.9 },
    { label: "Age (Days)", align: "right", width: 0.7 },
    { label: "Sanction No", align: "left", width: 0.85 },
    { label: "Sub-Type", align: "left", width: 1.1 },
    { label: "Head of Account", align: "left", width: 2.0 },
    { label: "FTOs", align: "left", width: 1.8 },
    { label: "Gross (Rs.)", align: "right", width: 1.05 },
    { label: "Net (Rs.)", align: "right", width: 1.05 },
  ];
}

async function exportPendingBills(
  format: "excel" | "pdf",
  financialYear: string,
  label: string,
  subtitleDetail: string,
  bills: PendingBillItem[],
  pdfStyle: ReportPdfStyle = "modern"
): Promise<string> {
  const safeLabel = label.replace(/[^A-Za-z0-9_-]+/g, "_").slice(0, 32);
  const columns = buildBillExportCols();
  const rows = bills.map((b, i) => [
    String(i + 1),
    b.gp_name,
    b.bill_no,
    formatDateDDMMYYYY(b.bill_date),
    String(b.age_days),
    b.sanction_order_no || "-",
    b.vbgramg_bill_type || "-",
    b.hoa_accounting,
    b.fto_numbers_csv || "-",
    format === "pdf" ? fmtNum(b.total_amount) : b.total_amount.toFixed(2),
    format === "pdf" ? fmtNum(b.net_amount) : b.net_amount.toFixed(2),
  ]);
  const totalGross = bills.reduce((s, b) => s + (b.total_amount || 0), 0);
  const totalNet = bills.reduce((s, b) => s + (b.net_amount || 0), 0);
  const totalFtos = bills.reduce((s, b) => s + (b.fto_count || 0), 0);
  const totals = [
    "",
    "TOTAL",
    `${bills.length} Bills`,
    "",
    "",
    "",
    "",
    "",
    `${totalFtos} FTO(s)`,
    format === "pdf" ? fmtNum(totalGross) : totalGross.toFixed(2),
    format === "pdf" ? fmtNum(totalNet) : totalNet.toFixed(2),
  ];

  const payload = {
    filename_prefix: `VBGRAMG_Submitted_FilePending_${safeLabel}_${financialYear}`,
    sheet_name: "Pending Bills",
    title: `VB-G RAM-G Submitted & File Prep Pending Bills — ${label}`,
    subtitle: `Financial Year: ${financialYear === "ALL" ? "All FYs" : financialYear} | ${subtitleDetail} | Bills: ${bills.length}`,
    landscape: true,
    style: pdfStyle,
    columns,
    rows,
    totals,
  };
  return format === "pdf"
    ? api.downloadReportPdf(payload)
    : api.downloadReportExcel(payload);
}

interface PendingBillsModalProps {
  title: string;
  subtitleDetail: string;
  bills: PendingBillItem[];
  financialYear: string;
  onClose: () => void;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}

const PendingBillsModal: React.FC<PendingBillsModalProps> = ({
  title,
  subtitleDetail,
  bills,
  financialYear,
  onClose,
  onNotify,
}) => {
  const [pdfStyle, setPdfStyle] = usePdfStyle();
  const [search, setSearch] = useState("");
  const [sortRules, setSortRules] = useState<SortRule[]>([
    { key: "age_days", dir: "desc" },
  ]);
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<PageSizeOption>(50);

  const sortCols: SortColumnOption<PendingBillItem>[] = [
    { key: "age_days", label: "Age (Days)", type: "number", getValue: (r) => r.age_days },
    { key: "gp_name", label: "GP Name", type: "string", getValue: (r) => r.gp_name },
    { key: "bill_date", label: "Bill Date", type: "date", getValue: (r) => r.bill_date },
    { key: "bill_no", label: "Bill No", type: "string", getValue: (r) => r.bill_no },
    { key: "sub_type", label: "Sub-Type", type: "string", getValue: (r) => r.vbgramg_bill_type },
    { key: "gross", label: "Gross Amount", type: "number", getValue: (r) => r.total_amount },
    { key: "fto_count", label: "FTO Count", type: "number", getValue: (r) => r.fto_count },
  ];

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    const base = !q
      ? bills
      : bills.filter((b) =>
          [
            b.gp_name,
            b.bill_no,
            b.bill_date,
            b.sanction_order_no,
            b.hoa_accounting,
            b.vbgramg_bill_type,
            b.fto_numbers_csv,
          ]
            .join(" ")
            .toLowerCase()
            .includes(q)
        );
    return sortRowsMultiLayer(base, sortRules, sortCols);
  }, [bills, search, sortRules]);

  const { visibleRows } = paginateRows(filtered, page, pageSize);
  const totalGross = useMemo(
    () => filtered.reduce((s, b) => s + (b.total_amount || 0), 0),
    [filtered]
  );
  const totalFtos = useMemo(
    () => filtered.reduce((s, b) => s + (b.fto_count || 0), 0),
    [filtered]
  );

  const handleExport = async (format: "excel" | "pdf") => {
    try {
      const saved = await exportPendingBills(
        format,
        financialYear,
        title,
        subtitleDetail,
        filtered,
        pdfStyle
      );
      onNotify(`Downloaded ${format.toUpperCase()}: ${saved}`, "success");
    } catch (err) {
      onNotify(`${format.toUpperCase()} export failed: ${String(err)}`, "error");
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-slate-900/55 flex items-center justify-center p-4">
      <div className="bg-white rounded-2xl shadow-2xl border border-slate-200 w-full max-w-6xl max-h-[90vh] flex flex-col overflow-hidden">
        <div className="px-5 py-4 border-b border-slate-200 flex flex-wrap items-center justify-between gap-3 bg-slate-50">
          <div>
            <h3 className="text-base font-bold text-navy-900">
              Pending Bills — {title}
            </h3>
            <p className="text-xs text-slate-500">
              {subtitleDetail} · {filtered.length} bill(s) · {totalFtos} FTO(s) · Gross:{" "}
              <span className="font-mono font-semibold text-navy-900">
                {formatINR(totalGross)}
              </span>
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <PdfStyleToggle value={pdfStyle} onChange={setPdfStyle} />
            <button
              type="button"
              onClick={() => void handleExport("excel")}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-emerald-700 hover:bg-emerald-800 text-white rounded-lg"
            >
              <FileSpreadsheet className="w-3.5 h-3.5" />
              Excel (.xlsx)
            </button>
            <button
              type="button"
              onClick={() => void handleExport("pdf")}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-rose-700 hover:bg-rose-800 text-white rounded-lg"
            >
              <FileText className="w-3.5 h-3.5" />
              PDF
            </button>
            <button
              type="button"
              onClick={onClose}
              className="p-1.5 rounded-lg hover:bg-slate-200 text-slate-600"
              aria-label="Close"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        <div className="px-5 py-3 border-b border-slate-200 flex flex-wrap items-center justify-between gap-2">
          <div className="relative w-72 max-w-full">
            <Search className="w-3.5 h-3.5 text-slate-400 absolute left-3 top-2.5" />
            <input
              value={search}
              onChange={(e) => {
                setSearch(e.target.value);
                setPage(1);
              }}
              placeholder="Search GP, Bill No, Sanction, FTO..."
              className="w-full pl-8 pr-3 py-1.5 text-xs border border-slate-300 rounded-lg"
            />
          </div>
          <MultiSortBar columns={sortCols} rules={sortRules} onChange={setSortRules} />
        </div>

        <div className="overflow-auto flex-1">
          <table className="w-full text-xs">
            <thead className="bg-slate-100 text-slate-700 sticky top-0 border-b border-slate-200">
              <tr>
                <th className="py-2.5 px-3 text-right">Sl.</th>
                <th className="py-2.5 px-3 text-left">GP Name</th>
                <th className="py-2.5 px-3 text-left">Bill No &amp; Date</th>
                <th className="py-2.5 px-3 text-center">Age</th>
                <th className="py-2.5 px-3 text-left">Sanction / Type</th>
                <th className="py-2.5 px-3 text-left">Head of Account</th>
                <th className="py-2.5 px-3 text-left">FTOs</th>
                <th className="py-2.5 px-3 text-right">Gross (₹)</th>
                <th className="py-2.5 px-3 text-right">Net (₹)</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {visibleRows.length === 0 ? (
                <tr>
                  <td colSpan={9} className="py-10 text-center text-slate-500">
                    No bills match the current search filter.
                  </td>
                </tr>
              ) : (
                visibleRows.map((b, i) => (
                  <tr key={`${b.bill_id}-${b.gp_name}`} className="hover:bg-slate-50 align-top">
                    <td className="py-2 px-3 text-right font-mono text-slate-500">
                      {(page - 1) * (pageSize === "ALL" ? filtered.length : pageSize) + i + 1}
                    </td>
                    <td className="py-2 px-3 font-semibold text-navy-900">{b.gp_name}</td>
                    <td className="py-2 px-3">
                      <div className="font-mono font-semibold text-slate-900">{b.bill_no}</div>
                      <div className="text-[11px] text-slate-500">
                        {formatDateDDMMYYYY(b.bill_date)}
                      </div>
                    </td>
                    <td className="py-2 px-3 text-center">
                      <span
                        className={`inline-flex items-center px-2 py-0.5 rounded-full text-[11px] font-bold border ${ageBadgeClass(
                          b.age_days
                        )}`}
                      >
                        {b.age_days}d
                      </span>
                    </td>
                    <td className="py-2 px-3">
                      <div className="font-mono text-slate-700">{b.sanction_order_no || "—"}</div>
                      <div className="text-[11px] text-slate-500">
                        {b.vbgramg_bill_type || "—"}
                      </div>
                    </td>
                    <td className="py-2 px-3 font-mono text-[11px] text-slate-700">
                      {b.hoa_accounting}
                    </td>
                    <td className="py-2 px-3 font-mono text-[11px] text-slate-600 max-w-[220px] break-words">
                      {b.fto_count > 0 ? (
                        <div>
                          <span className="font-semibold text-indigo-700 mr-1">
                            ({b.fto_count})
                          </span>
                          {b.fto_numbers_csv}
                        </div>
                      ) : (
                        "—"
                      )}
                    </td>
                    <td className="py-2 px-3 text-right font-mono font-semibold text-navy-900">
                      {fmtNum(b.total_amount)}
                    </td>
                    <td className="py-2 px-3 text-right font-mono text-slate-700">
                      {fmtNum(b.net_amount)}
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>

        <TablePagination
          totalRows={filtered.length}
          page={page}
          pageSize={pageSize}
          onPageChange={setPage}
          onPageSizeChange={setPageSize}
        />
      </div>
    </div>
  );
};

export const VbgramgPendingAgingReportView: React.FC<{
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}> = ({ financialYear, onNotify }) => {
  const [pdfStyle, setPdfStyle] = usePdfStyle();
  const [report, setReport] = useState<VbgramgGpStatusReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [minDays, setMinDays] = useState<number>(3);
  const [includeRecent, setIncludeRecent] = useState(false);
  const [subTypeFilter, setSubTypeFilter] = useState<string>("ALL");
  const [search, setSearch] = useState("");
  const [gpFilter, setGpFilter] = useState("");
  const [sortRules, setSortRules] = useState<SortRule[]>([
    { key: "oldest_days", dir: "desc" },
  ]);
  const [drilldown, setDrilldown] = useState<{
    title: string;
    bills: PendingBillItem[];
  } | null>(null);

  const loadData = async () => {
    setLoading(true);
    try {
      const data = await api.getVbgramgGpStatusReport(financialYear);
      setReport(data);
    } catch (err) {
      onNotify(`Failed loading VB-G RAM-G pending aging report: ${String(err)}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadData();
  }, [financialYear]);

  // All VB-G RAM-G bills that are Submitted + File Prep Pending (with valid bill date age)
  const baseEligibleBills = useMemo<PendingBillItem[]>(() => {
    const bills = report?.drilldown_bills || [];
    const today = new Date();
    const out: PendingBillItem[] = [];
    for (const b of bills) {
      const bStat = (b.bill_status || "Prepared").trim().toLowerCase();
      const fStat = (b.file_prep_status || "Pending").trim().toLowerCase();
      if (bStat !== "submitted" || fStat !== "pending") continue;
      if (subTypeFilter !== "ALL" && b.vbgramg_bill_type !== subTypeFilter) continue;
      const age = daysElapsedFromBillDate(b.bill_date, today);
      if (age === null || age < 0) continue;
      out.push({ ...b, age_days: age });
    }
    return out;
  }, [report, subTypeFilter]);

  const maxAgeDays = useMemo(() => {
    if (baseEligibleBills.length === 0) return 3;
    return Math.max(3, ...baseEligibleBills.map((b) => b.age_days));
  }, [baseEligibleBills]);

  // Keep selected threshold within valid dynamic range if FY/sub-type changes
  useEffect(() => {
    if (minDays > maxAgeDays) {
      setMinDays(maxAgeDays);
    } else if (minDays < 3) {
      setMinDays(3);
    }
  }, [maxAgeDays, minDays]);

  const dayOptions = useMemo(() => {
    const list: number[] = [];
    for (let d = 3; d <= maxAgeDays; d++) {
      list.push(d);
    }
    return list;
  }, [maxAgeDays]);

  const quickPresets = useMemo(
    () => [3, 4, 5, 6, 7, 10, 14, 21, 30].filter((d) => d <= maxAgeDays),
    [maxAgeDays]
  );

  // Filter strictly > minDays from Bill Date (unless user toggles Show All 0+ days)
  const thresholdBills = useMemo(() => {
    const q = search.trim().toLowerCase();
    return baseEligibleBills.filter((b) => {
      if (!includeRecent && b.age_days <= minDays) return false;
      if (!q) return true;
      return [
        b.gp_name,
        b.bill_no,
        b.bill_date,
        b.sanction_order_no,
        b.hoa_accounting,
        b.vbgramg_bill_type,
        b.fto_numbers_csv,
      ]
        .join(" ")
        .toLowerCase()
        .includes(q);
    });
  }, [baseEligibleBills, minDays, includeRecent, search]);

  const gpSummaryRows = useMemo<PendingGpSummaryRow[]>(() => {
    const map = new Map<string, PendingGpSummaryRow>();
    for (const b of thresholdBills) {
      const existing = map.get(b.gp_name);
      if (!existing) {
        map.set(b.gp_name, {
          gp_name: b.gp_name,
          bill_count: 1,
          fto_count: b.fto_count || 0,
          total_amount: b.total_amount || 0,
          net_amount: b.net_amount || 0,
          oldest_days: b.age_days,
          oldest_bill_date: b.bill_date,
          bills: [b],
        });
      } else {
        existing.bill_count += 1;
        existing.fto_count += b.fto_count || 0;
        existing.total_amount += b.total_amount || 0;
        existing.net_amount += b.net_amount || 0;
        if (b.age_days > existing.oldest_days) {
          existing.oldest_days = b.age_days;
          existing.oldest_bill_date = b.bill_date;
        }
        existing.bills.push(b);
      }
    }
    return Array.from(map.values());
  }, [thresholdBills]);

  const sortCols: SortColumnOption<PendingGpSummaryRow>[] = [
    { key: "gp_name", label: "GP Name", type: "string", getValue: (r) => r.gp_name },
    { key: "bill_count", label: "Pending Bills", type: "number", getValue: (r) => r.bill_count },
    { key: "total_amount", label: "Pending Amount", type: "number", getValue: (r) => r.total_amount },
    { key: "oldest_days", label: "Oldest Age (Days)", type: "number", getValue: (r) => r.oldest_days },
    { key: "fto_count", label: "FTO Count", type: "number", getValue: (r) => r.fto_count },
  ];

  const filteredGps = useMemo(() => {
    const base = gpSummaryRows.filter((r) => matchesColumnFilter(r.gp_name, gpFilter));
    return sortRowsMultiLayer(base, sortRules, sortCols);
  }, [gpSummaryRows, gpFilter, sortRules]);

  const visibleBills = useMemo(
    () => filteredGps.flatMap((g) => g.bills),
    [filteredGps]
  );

  const totals = useMemo(() => {
    const billCount = filteredGps.reduce((s, r) => s + r.bill_count, 0);
    const ftoCount = filteredGps.reduce((s, r) => s + r.fto_count, 0);
    const amount = filteredGps.reduce((s, r) => s + r.total_amount, 0);
    const net = filteredGps.reduce((s, r) => s + r.net_amount, 0);
    const oldest = filteredGps.reduce((m, r) => Math.max(m, r.oldest_days), 0);
    const oldestDate =
      filteredGps.find((r) => r.oldest_days === oldest)?.oldest_bill_date || "";
    return { billCount, ftoCount, amount, net, oldest, oldestDate };
  }, [filteredGps]);

  const filterLabel = includeRecent
    ? "Submitted & File Prep Pending (All Days)"
    : `Submitted & File Prep Pending (> ${minDays} days from Bill Date)`;
  const subtitleDetail = `${filterLabel}${
    subTypeFilter !== "ALL" ? ` | Sub-Type: ${subTypeFilter}` : ""
  }`;

  const handleExportGpSummary = async (format: "excel" | "pdf") => {
    try {
      const columns: ReportPdfColumn[] = [
        { label: "Sl.", align: "right", width: 0.5 },
        { label: "GP Name", align: "left", width: 2.0 },
        { label: "Pending Bills", align: "right", width: 1.0 },
        { label: "FTO Count", align: "right", width: 0.9 },
        { label: "Pending Amount (Rs.)", align: "right", width: 1.5 },
        { label: "Net Amount (Rs.)", align: "right", width: 1.5 },
        { label: "Oldest Age (Days)", align: "right", width: 1.0 },
        { label: "Oldest Bill Date", align: "center", width: 1.1 },
      ];
      const rows = filteredGps.map((r, i) => [
        String(i + 1),
        r.gp_name,
        String(r.bill_count),
        String(r.fto_count),
        format === "pdf" ? fmtNum(r.total_amount) : r.total_amount.toFixed(2),
        format === "pdf" ? fmtNum(r.net_amount) : r.net_amount.toFixed(2),
        String(r.oldest_days),
        formatDateDDMMYYYY(r.oldest_bill_date),
      ]);
      const totalRow = [
        "",
        `TOTAL (${filteredGps.length} GPs)`,
        String(totals.billCount),
        String(totals.ftoCount),
        format === "pdf" ? fmtNum(totals.amount) : totals.amount.toFixed(2),
        format === "pdf" ? fmtNum(totals.net) : totals.net.toFixed(2),
        totals.billCount > 0 ? String(totals.oldest) : "0",
        totals.oldestDate ? formatDateDDMMYYYY(totals.oldestDate) : "-",
      ];
      const payload = {
        filename_prefix: `VBGRAMG_Pending_FilePrep_GP_Summary_GT${includeRecent ? 0 : minDays}d_${financialYear}`,
        sheet_name: "GP Pending Aging",
        title: "VB-G RAM-G Submitted & File Prep Pending (GP-Wise Aging)",
        subtitle: `Financial Year: ${financialYear === "ALL" ? "All FYs" : financialYear} | ${subtitleDetail}`,
        landscape: true,
        style: pdfStyle,
        columns,
        rows,
        totals: totalRow,
      };
      const saved =
        format === "pdf"
          ? await api.downloadReportPdf(payload)
          : await api.downloadReportExcel(payload);
      onNotify(`Downloaded ${format.toUpperCase()}: ${saved}`, "success");
    } catch (err) {
      onNotify(`${format.toUpperCase()} export failed: ${String(err)}`, "error");
    }
  };

  const handleExportBills = async (
    format: "excel" | "pdf",
    label: string,
    bills: PendingBillItem[]
  ) => {
    try {
      const saved = await exportPendingBills(
        format,
        financialYear,
        label,
        subtitleDetail,
        bills,
        pdfStyle
      );
      onNotify(`Downloaded ${format.toUpperCase()}: ${saved}`, "success");
    } catch (err) {
      onNotify(`${format.toUpperCase()} export failed: ${String(err)}`, "error");
    }
  };

  return (
    <div className="space-y-4">
      {/* Modern Hero Banner */}
      <div className="rounded-2xl bg-gradient-to-r from-navy-900 via-slate-800 to-rose-900 text-white p-5 shadow-md space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div>
            <div className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-white/15 border border-white/20 text-[10px] font-bold uppercase tracking-wider text-rose-200 mb-2">
              <Clock className="w-3 h-3" />
              VB-G RAM-G · Pending Aging Alert
            </div>
            <h3 className="text-xl font-bold tracking-tight">
              VB-G RAM-G Submitted Bills — File Prep Pending Aging
            </h3>
            <p className="text-xs text-slate-200/90 mt-1">
              Active VB-G RAM-G bills in{" "}
              <span className="font-semibold text-amber-200">Submitted</span> state with{" "}
              <span className="font-semibold text-rose-200">File Preparation Pending</span>{" "}
              for more than <span className="font-semibold text-white">{includeRecent ? "0 (all)" : minDays}</span>{" "}
              day(s) from Bill Date.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => void loadData()}
              className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-semibold bg-white/10 hover:bg-white/20 border border-white/25 rounded-lg"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
              Refresh
            </button>
            <PdfStyleToggle value={pdfStyle} onChange={setPdfStyle} darkBg />
            <button
              type="button"
              disabled={filteredGps.length === 0}
              onClick={() => void handleExportGpSummary("excel")}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-emerald-500 hover:bg-emerald-600 disabled:opacity-50 text-white rounded-lg shadow-sm"
            >
              <FileSpreadsheet className="w-3.5 h-3.5" />
              GP Summary Excel
            </button>
            <button
              type="button"
              disabled={filteredGps.length === 0}
              onClick={() => void handleExportGpSummary("pdf")}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-rose-500 hover:bg-rose-600 disabled:opacity-50 text-white rounded-lg shadow-sm"
            >
              <FileText className="w-3.5 h-3.5" />
              GP Summary PDF
            </button>
            <button
              type="button"
              disabled={visibleBills.length === 0}
              onClick={() =>
                void handleExportBills("excel", "All_GPs", visibleBills)
              }
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-semibold bg-white text-emerald-800 hover:bg-emerald-50 disabled:opacity-50 rounded-lg"
            >
              <FileSpreadsheet className="w-3.5 h-3.5" />
              All Bills Excel ({visibleBills.length})
            </button>
            <button
              type="button"
              disabled={visibleBills.length === 0}
              onClick={() =>
                void handleExportBills("pdf", "All_GPs", visibleBills)
              }
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-semibold bg-white text-rose-800 hover:bg-rose-50 disabled:opacity-50 rounded-lg"
            >
              <FileText className="w-3.5 h-3.5" />
              All Bills PDF ({visibleBills.length})
            </button>
          </div>
        </div>

        {/* Summary KPI Strip */}
        <div className="grid grid-cols-2 lg:grid-cols-4 gap-3 pt-1">
          <div className="rounded-xl bg-white/10 border border-white/15 p-3">
            <div className="text-[10px] font-bold uppercase tracking-wider text-slate-300">Affected GPs</div>
            <div className="text-xl font-bold text-white mt-0.5">{filteredGps.length}</div>
          </div>
          <div className="rounded-xl bg-white/10 border border-white/15 p-3">
            <div className="text-[10px] font-bold uppercase tracking-wider text-amber-200">Pending Bills</div>
            <div className="text-xl font-bold text-amber-300 mt-0.5">
              {totals.billCount}{" "}
              <span className="text-xs font-normal text-amber-100">({totals.ftoCount} FTOs)</span>
            </div>
          </div>
          <div className="rounded-xl bg-white/10 border border-white/15 p-3">
            <div className="text-[10px] font-bold uppercase tracking-wider text-rose-200">Pending Amount</div>
            <div className="text-xl font-bold font-mono text-white mt-0.5">{formatINR(totals.amount)}</div>
          </div>
          <div className="rounded-xl bg-white/10 border border-white/15 p-3">
            <div className="text-[10px] font-bold uppercase tracking-wider text-indigo-200">Oldest Pending</div>
            <div className="text-xl font-bold text-indigo-200 mt-0.5">
              {totals.billCount > 0 ? `${totals.oldest} days` : "—"}
              {totals.oldestDate && (
                <span className="text-xs font-normal text-slate-300 ml-1.5">
                  ({formatDateDDMMYYYY(totals.oldestDate)})
                </span>
              )}
            </div>
          </div>
        </div>
      </div>

      {/* Controls Card */}
      <div className="bg-white rounded-2xl border border-slate-200 p-4 shadow-sm space-y-3">

        {/* Dynamic Age Threshold Controls (3, 4, 5, 6 ... maxAgeDays) */}
        <div className="bg-amber-50/60 border border-amber-200 rounded-xl p-3 flex flex-wrap items-center gap-3">
          <div className="flex items-center gap-2">
            <span className="text-xs font-bold text-amber-950">Pending more than:</span>
            <button
              type="button"
              disabled={includeRecent || minDays <= 3}
              onClick={() => setMinDays((d) => Math.max(3, d - 1))}
              className="w-7 h-7 rounded-lg bg-white border border-amber-300 text-amber-900 font-bold hover:bg-amber-100 disabled:opacity-40"
              aria-label="Decrease days"
            >
              −
            </button>
            <select
              value={minDays}
              disabled={includeRecent}
              onChange={(e) => setMinDays(Number(e.target.value))}
              aria-label="Minimum days pending"
              className="px-2.5 py-1.5 text-xs font-bold bg-white border border-amber-300 rounded-lg text-navy-900 disabled:opacity-50"
            >
              {dayOptions.map((d) => (
                <option key={d} value={d}>
                  {d} days ({d + 1}+ days old)
                </option>
              ))}
            </select>
            <button
              type="button"
              disabled={includeRecent || minDays >= maxAgeDays}
              onClick={() => setMinDays((d) => Math.min(maxAgeDays, d + 1))}
              className="w-7 h-7 rounded-lg bg-white border border-amber-300 text-amber-900 font-bold hover:bg-amber-100 disabled:opacity-40"
              aria-label="Increase days"
            >
              +
            </button>
          </div>

          {maxAgeDays > 3 && (
            <div className="flex items-center gap-2 min-w-[160px] flex-1 max-w-xs">
              <input
                type="range"
                min={3}
                max={maxAgeDays}
                step={1}
                value={minDays}
                disabled={includeRecent}
                onChange={(e) => setMinDays(Number(e.target.value))}
                className="w-full accent-rose-600"
              />
              <span className="text-[11px] font-mono text-slate-600 whitespace-nowrap">
                max {maxAgeDays}d
              </span>
            </div>
          )}

          <div className="flex flex-wrap items-center gap-1.5">
            {quickPresets.map((d) => (
              <button
                key={d}
                type="button"
                onClick={() => {
                  setIncludeRecent(false);
                  setMinDays(d);
                }}
                className={`px-2 py-1 rounded-md text-[11px] font-semibold border transition-colors ${
                  !includeRecent && minDays === d
                    ? "bg-rose-700 text-white border-rose-700"
                    : "bg-white text-slate-700 border-slate-300 hover:bg-slate-100"
                }`}
              >
                &gt; {d}d
              </button>
            ))}
            <button
              type="button"
              onClick={() => setIncludeRecent((v) => !v)}
              className={`px-2 py-1 rounded-md text-[11px] font-semibold border transition-colors ${
                includeRecent
                  ? "bg-navy-900 text-white border-navy-900"
                  : "bg-white text-slate-700 border-slate-300 hover:bg-slate-100"
              }`}
            >
              Show All (0+ d)
            </button>
          </div>
        </div>

        {/* Search, Sub-type & Multi-Sort */}
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <div className="relative w-72 max-w-full">
              <Search className="w-3.5 h-3.5 text-slate-400 absolute left-3 top-2.5" />
              <input
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search GP, Bill No, Sanction, FTO..."
                className="w-full pl-8 pr-3 py-1.5 text-xs border border-slate-300 rounded-lg"
              />
            </div>
            <select
              value={subTypeFilter}
              onChange={(e) => setSubTypeFilter(e.target.value)}
              aria-label="Filter by VB-G RAM-G Bill Sub-Type"
              className="px-2.5 py-1.5 text-xs border border-slate-300 rounded-lg bg-white text-slate-700"
            >
              <option value="ALL">All Sub-Types</option>
              {VBGRAMG_BILL_TYPES.map((t) => (
                <option key={t} value={t}>
                  {t}
                </option>
              ))}
            </select>
          </div>
          <MultiSortBar columns={sortCols} rules={sortRules} onChange={setSortRules} />
        </div>
      </div>

      {/* GP-Wise Summary Table */}
      <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
        <div className="overflow-x-auto">
          <table className="w-full text-xs">
            <thead className="bg-navy-900 text-white">
              <tr>
                <th className="py-2.5 px-3 text-right w-12">Sl.</th>
                <th className="py-2.5 px-3 text-left">GP Name</th>
                <th className="py-2.5 px-3 text-right">Pending Bills</th>
                <th className="py-2.5 px-3 text-right">FTO Count</th>
                <th className="py-2.5 px-3 text-right">Pending Amount (₹)</th>
                <th className="py-2.5 px-3 text-right">Net Amount (₹)</th>
                <th className="py-2.5 px-3 text-center">Oldest Age</th>
                <th className="py-2.5 px-3 text-center">Oldest Bill Date</th>
                <th className="py-2.5 px-3 text-center">Bills</th>
              </tr>
              <tr className="bg-slate-100 border-b border-slate-200">
                <th className="py-1.5 px-2" />
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={gpFilter}
                    onChange={setGpFilter}
                    placeholder="Filter GP name..."
                  />
                </th>
                <th colSpan={7} className="py-1.5 px-2 text-left text-[11px] font-normal text-slate-500">
                  Showing {baseEligibleBills.length} total Submitted + File Prep Pending bill(s);{" "}
                  {thresholdBills.length} match {includeRecent ? "all days" : `> ${minDays} days`}.
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {loading ? (
                <tr>
                  <td colSpan={9} className="py-12 text-center text-slate-500">
                    Loading VB-G RAM-G submitted &amp; file-pending bills...
                  </td>
                </tr>
              ) : filteredGps.length === 0 ? (
                <tr>
                  <td colSpan={9} className="py-12 text-center text-slate-500">
                    <div className="inline-flex items-center gap-2 text-emerald-700 font-semibold">
                      <AlertTriangle className="w-4 h-4" />
                      No Submitted bills with File Preparation Pending{" "}
                      {includeRecent ? "" : `more than ${minDays} days `}found.
                    </div>
                  </td>
                </tr>
              ) : (
                <>
                  {filteredGps.map((row, idx) => (
                    <tr key={row.gp_name} className="hover:bg-slate-50">
                      <td className="py-2.5 px-3 text-right font-mono text-slate-500">
                        {idx + 1}
                      </td>
                      <td className="py-2.5 px-3 font-semibold text-navy-900">
                        {row.gp_name}
                      </td>
                      <td className="py-2.5 px-3 text-right font-mono font-bold text-amber-800">
                        {row.bill_count}
                      </td>
                      <td className="py-2.5 px-3 text-right font-mono text-slate-700">
                        {row.fto_count}
                      </td>
                      <td className="py-2.5 px-3 text-right font-mono font-semibold text-rose-800">
                        {fmtNum(row.total_amount)}
                      </td>
                      <td className="py-2.5 px-3 text-right font-mono text-slate-700">
                        {fmtNum(row.net_amount)}
                      </td>
                      <td className="py-2.5 px-3 text-center">
                        <span
                          className={`inline-flex items-center px-2 py-0.5 rounded-full text-[11px] font-bold border ${ageBadgeClass(
                            row.oldest_days
                          )}`}
                        >
                          {row.oldest_days}d
                        </span>
                      </td>
                      <td className="py-2.5 px-3 text-center font-mono text-slate-600">
                        {formatDateDDMMYYYY(row.oldest_bill_date)}
                      </td>
                      <td className="py-2.5 px-3">
                        <div className="flex items-center justify-center gap-1.5">
                          <button
                            type="button"
                            onClick={() =>
                              setDrilldown({ title: row.gp_name, bills: row.bills })
                            }
                            className="inline-flex items-center gap-1 px-2 py-1 rounded-md bg-indigo-50 border border-indigo-200 text-indigo-800 hover:bg-indigo-100 text-[11px] font-semibold"
                          >
                            <Eye className="w-3 h-3" />
                            View ({row.bill_count})
                          </button>
                          <button
                            type="button"
                            title={`Download ${row.gp_name} pending bills as Excel`}
                            onClick={() =>
                              void handleExportBills("excel", row.gp_name, row.bills)
                            }
                            className="p-1 rounded-md bg-emerald-50 border border-emerald-200 text-emerald-700 hover:bg-emerald-100"
                          >
                            <FileSpreadsheet className="w-3.5 h-3.5" />
                          </button>
                          <button
                            type="button"
                            title={`Download ${row.gp_name} pending bills as PDF`}
                            onClick={() =>
                              void handleExportBills("pdf", row.gp_name, row.bills)
                            }
                            className="p-1 rounded-md bg-rose-50 border border-rose-200 text-rose-700 hover:bg-rose-100"
                          >
                            <FileText className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      </td>
                    </tr>
                  ))}

                  {/* Total Row with View All Bills & Downloads */}
                  <tr className="bg-slate-100 font-bold border-t-2 border-slate-300">
                    <td className="py-3 px-3" />
                    <td className="py-3 px-3 text-navy-900">
                      TOTAL ({filteredGps.length} GPs)
                    </td>
                    <td className="py-3 px-3 text-right font-mono text-amber-900">
                      {totals.billCount}
                    </td>
                    <td className="py-3 px-3 text-right font-mono text-slate-800">
                      {totals.ftoCount}
                    </td>
                    <td className="py-3 px-3 text-right font-mono text-rose-900">
                      {fmtNum(totals.amount)}
                    </td>
                    <td className="py-3 px-3 text-right font-mono text-slate-800">
                      {fmtNum(totals.net)}
                    </td>
                    <td className="py-3 px-3 text-center">
                      <span
                        className={`inline-flex items-center px-2 py-0.5 rounded-full text-[11px] font-bold border ${ageBadgeClass(
                          totals.oldest
                        )}`}
                      >
                        max {totals.oldest}d
                      </span>
                    </td>
                    <td className="py-3 px-3 text-center font-mono text-slate-700">
                      {totals.oldestDate ? formatDateDDMMYYYY(totals.oldestDate) : "—"}
                    </td>
                    <td className="py-3 px-3">
                      <div className="flex items-center justify-center gap-1.5">
                        <button
                          type="button"
                          onClick={() =>
                            setDrilldown({ title: "All GPs", bills: visibleBills })
                          }
                          className="inline-flex items-center gap-1 px-2.5 py-1 rounded-md bg-navy-900 hover:bg-navy-800 text-white text-[11px] font-semibold"
                        >
                          <Eye className="w-3 h-3" />
                          View All ({visibleBills.length})
                        </button>
                        <button
                          type="button"
                          title="Download ALL pending bills together as Excel"
                          onClick={() =>
                            void handleExportBills("excel", "All_GPs", visibleBills)
                          }
                          className="p-1 rounded-md bg-emerald-700 hover:bg-emerald-800 text-white"
                        >
                          <FileSpreadsheet className="w-3.5 h-3.5" />
                        </button>
                        <button
                          type="button"
                          title="Download ALL pending bills together as PDF"
                          onClick={() =>
                            void handleExportBills("pdf", "All_GPs", visibleBills)
                          }
                          className="p-1 rounded-md bg-rose-700 hover:bg-rose-800 text-white"
                        >
                          <FileText className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </td>
                  </tr>
                </>
              )}
            </tbody>
          </table>
        </div>
      </div>

      {drilldown && (
        <PendingBillsModal
          title={drilldown.title}
          subtitleDetail={subtitleDetail}
          bills={drilldown.bills}
          financialYear={financialYear}
          onClose={() => setDrilldown(null)}
          onNotify={onNotify}
        />
      )}
    </div>
  );
};
