import React, { useEffect, useMemo, useState } from "react";
import {
  FileSpreadsheet,
  FileText,
  Landmark,
  Plus,
  ReceiptText,
  RefreshCw,
  Search,
  Trash2,
} from "lucide-react";
import { api } from "../api/client";
import type { BillSummary, ReportPdfColumn } from "../types/wbifms";
import { formatDateDDMMYYYY, formatINR } from "../utils/format";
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

interface DeductionChallanRow {
  id: number;
  financial_year: string;
  quarter: string;
  head_type: string;
  grn_no: string;
  challan_no: string;
  challan_date: string;
  amount: number;
  remarks: string;
}

interface QuarterlyBucket {
  quarter: string;
  head_type: string;
  deducted_amount: number;
  deposited_amount: number;
  pending_amount: number;
  challan_count: number;
}

interface BillWithDeduction extends BillSummary {
  quarter: "Q1" | "Q2" | "Q3" | "Q4" | "—";
  total_deductions: number;
}

interface Props {
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}

type HeadFilter = "ALL" | "IT" | "CESS" | "CGST" | "SGST" | "SD" | "BY_TRANSFER";

function fmtNum(v: number): string {
  return new Intl.NumberFormat("en-IN", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(Number.isFinite(v) ? v : 0);
}

function getIndianFiscalQuarter(rawDate: string): "Q1" | "Q2" | "Q3" | "Q4" | "—" {
  const s = (rawDate || "").trim();
  let month = 0;
  const ymd = s.match(/^(\d{4})[-/.](\d{1,2})[-/.](\d{1,2})(?:$|[T\s])/);
  const dmy = s.match(/^(\d{1,2})[-/.](\d{1,2})[-/.](\d{4})(?:$|[T\s])/);
  if (ymd) month = Number(ymd[2]);
  else if (dmy) month = Number(dmy[2]);
  if (month >= 4 && month <= 6) return "Q1";
  if (month >= 7 && month <= 9) return "Q2";
  if (month >= 10 && month <= 12) return "Q3";
  if (month >= 1 && month <= 3) return "Q4";
  return "—";
}

export const ChallanTrackerReport: React.FC<Props> = ({ financialYear, onNotify }) => {
  const [viewMode, setViewMode] = useState<"bills" | "challans">("bills");
  const [pdfStyle, setPdfStyle] = usePdfStyle();
  const [loading, setLoading] = useState(false);

  // Bill-wise deductions data
  const [bills, setBills] = useState<BillSummary[]>([]);
  const [search, setSearch] = useState("");
  const [quarterFilter, setQuarterFilter] = useState<string>("ALL");
  const [headFilter, setHeadFilter] = useState<HeadFilter>("ALL");
  const [billColFilter, setBillColFilter] = useState("");
  const [hoaColFilter, setHoaColFilter] = useState("");
  const [purposeColFilter, setPurposeColFilter] = useState("");
  const [sortRules, setSortRules] = useState<SortRule[]>([
    { key: "bill_date", dir: "desc" },
  ]);
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<PageSizeOption>(50);

  // Quarterly challan reconciliation state
  const [summary, setSummary] = useState<QuarterlyBucket[]>([]);
  const [challans, setChallans] = useState<DeductionChallanRow[]>([]);
  const [quarter, setQuarter] = useState("Q1");
  const [headType, setHeadType] = useState("IT");
  const [grnNo, setGrnNo] = useState("");
  const [challanNo, setChallanNo] = useState("");
  const [challanDate, setChallanDate] = useState("");
  const [amount, setAmount] = useState("");
  const [remarks, setRemarks] = useState("");

  const load = async () => {
    setLoading(true);
    try {
      const qs =
        financialYear && financialYear !== "ALL"
          ? `?fy=${encodeURIComponent(financialYear)}`
          : "";
      const [billRows, challanRes] = await Promise.all([
        api.listBills(financialYear),
        fetch(`/api/reports/challan-quarterly${qs}`),
      ]);
      setBills(billRows || []);
      if (challanRes.ok) {
        const data = await challanRes.json();
        setSummary(data.summary || []);
        setChallans(data.challans || []);
      }
    } catch (err) {
      onNotify(`Failed loading deductions & challans report: ${String(err)}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
  }, [financialYear]);

  const billsWithDeductions = useMemo<BillWithDeduction[]>(() => {
    return bills
      .map((b) => {
        const it = Number(b.it_deduction || 0);
        const cess = Number(b.cess_deduction || 0);
        const cgst = Number(b.cgst_deduction || 0);
        const sgst = Number(b.sgst_deduction || 0);
        const sd = Number(b.sd_deduction || 0);
        const bt = Number(b.by_transfer || 0);
        const totalDed = it + cess + cgst + sgst + sd + bt;
        return {
          ...b,
          quarter: getIndianFiscalQuarter(b.bill_date),
          total_deductions: totalDed,
        };
      })
      .filter((b) => b.total_deductions > 0.001);
  }, [bills]);

  const sortColumns: SortColumnOption<BillWithDeduction>[] = useMemo(
    () => [
      { key: "bill_date", label: "Bill Date", type: "date", getValue: (b) => b.bill_date },
      { key: "bill_no", label: "Bill No", type: "string", getValue: (b) => b.bill_no },
      { key: "quarter", label: "Quarter", type: "string", getValue: (b) => b.quarter },
      { key: "gross", label: "Gross Amount", type: "number", getValue: (b) => b.total_amount },
      { key: "total_ded", label: "Total Deductions", type: "number", getValue: (b) => b.total_deductions },
      { key: "it", label: "IT (TDS)", type: "number", getValue: (b) => b.it_deduction },
      { key: "cess", label: "CESS", type: "number", getValue: (b) => b.cess_deduction },
      { key: "cgst", label: "CGST", type: "number", getValue: (b) => b.cgst_deduction },
      { key: "sgst", label: "SGST", type: "number", getValue: (b) => b.sgst_deduction },
      { key: "sd", label: "SD", type: "number", getValue: (b) => b.sd_deduction },
      { key: "by_transfer", label: "By Transfer", type: "number", getValue: (b) => b.by_transfer || 0 },
      { key: "net", label: "Net Amount", type: "number", getValue: (b) => b.net_amount },
    ],
    []
  );

  const filteredBills = useMemo(() => {
    const q = search.trim().toLowerCase();
    const base = billsWithDeductions.filter((b) => {
      if (quarterFilter !== "ALL" && b.quarter !== quarterFilter) return false;
      if (headFilter === "IT" && !(b.it_deduction > 0)) return false;
      if (headFilter === "CESS" && !(b.cess_deduction > 0)) return false;
      if (headFilter === "CGST" && !(b.cgst_deduction > 0)) return false;
      if (headFilter === "SGST" && !(b.sgst_deduction > 0)) return false;
      if (headFilter === "SD" && !(b.sd_deduction > 0)) return false;
      if (headFilter === "BY_TRANSFER" && !((b.by_transfer || 0) > 0)) return false;

      const globalMatch =
        !q ||
        [
          b.bill_no,
          b.bill_date,
          b.bill_type,
          b.sanction_order_no,
          b.hoa_accounting,
          b.purpose_text,
          b.gp_name,
          b.by_transfer_details,
          b.quarter,
        ]
          .join(" ")
          .toLowerCase()
          .includes(q);
      return (
        globalMatch &&
        matchesColumnFilter(`${b.bill_no} ${b.bill_date} ${b.sanction_order_no}`, billColFilter) &&
        matchesColumnFilter(b.hoa_accounting, hoaColFilter) &&
        matchesColumnFilter(`${b.purpose_text} ${b.gp_name || ""} ${b.by_transfer_details || ""}`, purposeColFilter)
      );
    });
    return sortRowsMultiLayer(base, sortRules, sortColumns);
  }, [
    billsWithDeductions,
    quarterFilter,
    headFilter,
    search,
    billColFilter,
    hoaColFilter,
    purposeColFilter,
    sortRules,
    sortColumns,
  ]);

  const totals = useMemo(() => {
    return filteredBills.reduce(
      (acc, b) => ({
        gross: acc.gross + (b.total_amount || 0),
        it: acc.it + (b.it_deduction || 0),
        cess: acc.cess + (b.cess_deduction || 0),
        cgst: acc.cgst + (b.cgst_deduction || 0),
        sgst: acc.sgst + (b.sgst_deduction || 0),
        sd: acc.sd + (b.sd_deduction || 0),
        bt: acc.bt + (b.by_transfer || 0),
        ded: acc.ded + b.total_deductions,
        net: acc.net + (b.net_amount || 0),
      }),
      { gross: 0, it: 0, cess: 0, cgst: 0, sgst: 0, sd: 0, bt: 0, ded: 0, net: 0 }
    );
  }, [filteredBills]);

  const isFiltered =
    search.trim() !== "" ||
    quarterFilter !== "ALL" ||
    headFilter !== "ALL" ||
    billColFilter.trim() !== "" ||
    hoaColFilter.trim() !== "" ||
    purposeColFilter.trim() !== "";

  const { visibleRows } = paginateRows(filteredBills, page, pageSize);

  const handleExportBills = async (format: "excel" | "pdf", onlyFiltered: boolean) => {
    const rowsToUse = onlyFiltered
      ? filteredBills
      : sortRowsMultiLayer(billsWithDeductions, sortRules, sortColumns);
    const t = rowsToUse.reduce(
      (acc, b) => ({
        gross: acc.gross + (b.total_amount || 0),
        it: acc.it + (b.it_deduction || 0),
        cess: acc.cess + (b.cess_deduction || 0),
        cgst: acc.cgst + (b.cgst_deduction || 0),
        sgst: acc.sgst + (b.sgst_deduction || 0),
        sd: acc.sd + (b.sd_deduction || 0),
        bt: acc.bt + (b.by_transfer || 0),
        net: acc.net + (b.net_amount || 0),
      }),
      { gross: 0, it: 0, cess: 0, cgst: 0, sgst: 0, sd: 0, bt: 0, net: 0 }
    );
    const fmt = (v: number) => (format === "pdf" ? fmtNum(v) : v.toFixed(2));
    const columns: ReportPdfColumn[] = [
      { label: "Sl.", align: "right", width: 0.4 },
      { label: "Bill No", align: "left", width: 0.9 },
      { label: "Bill Date", align: "center", width: 0.8 },
      { label: "Qtr", align: "center", width: 0.45 },
      { label: "Type", align: "left", width: 0.85 },
      { label: "Head of Account", align: "left", width: 1.8 },
      { label: "Purpose / Payee", align: "left", width: 1.5 },
      { label: "Gross (Rs.)", align: "right", width: 0.9 },
      { label: "IT (Rs.)", align: "right", width: 0.72 },
      { label: "CESS (Rs.)", align: "right", width: 0.72 },
      { label: "CGST (Rs.)", align: "right", width: 0.72 },
      { label: "SGST (Rs.)", align: "right", width: 0.72 },
      { label: "SD (Rs.)", align: "right", width: 0.72 },
      { label: "By Transfer (Rs.)", align: "right", width: 0.85 },
      { label: "By Transfer To", align: "left", width: 1.2 },
      { label: "Net (Rs.)", align: "right", width: 0.9 },
    ];
    const body = rowsToUse.map((b, i) => [
      String(i + 1),
      b.bill_no,
      formatDateDDMMYYYY(b.bill_date),
      b.quarter,
      b.bill_type,
      b.hoa_accounting,
      [b.gp_name, b.purpose_text].filter(Boolean).join(" - ") || "-",
      fmt(b.total_amount || 0),
      fmt(b.it_deduction || 0),
      fmt(b.cess_deduction || 0),
      fmt(b.cgst_deduction || 0),
      fmt(b.sgst_deduction || 0),
      fmt(b.sd_deduction || 0),
      fmt(b.by_transfer || 0),
      b.by_transfer_details || "-",
      fmt(b.net_amount || 0),
    ]);
    const totalRow = [
      "",
      "TOTAL",
      `${rowsToUse.length} Bills`,
      "",
      "",
      "",
      "",
      fmt(t.gross),
      fmt(t.it),
      fmt(t.cess),
      fmt(t.cgst),
      fmt(t.sgst),
      fmt(t.sd),
      fmt(t.bt),
      "",
      fmt(t.net),
    ];
    try {
      const payload = {
        filename_prefix: `Bills_With_Deductions_${financialYear}${onlyFiltered ? "_Filtered" : ""}`,
        sheet_name: "Bills with Deductions",
        title: "Bills with Deductions (IT / CESS / CGST / SGST / SD / By Transfer)",
        subtitle: `Financial Year: ${financialYear === "ALL" ? "All FYs" : financialYear}${
          quarterFilter !== "ALL" ? ` | Quarter: ${quarterFilter}` : ""
        }${headFilter !== "ALL" ? ` | Head: ${headFilter}` : ""} | Bills: ${rowsToUse.length}`,
        landscape: true,
        style: pdfStyle,
        columns,
        rows: body,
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

  const handleAddChallan = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await fetch("/api/challans", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          financial_year: financialYear === "ALL" ? "2026-2027" : financialYear,
          quarter,
          head_type: headType,
          grn_no: grnNo,
          challan_no: challanNo,
          challan_date: challanDate,
          amount: Number(amount) || 0,
          remarks,
        }),
      });
      if (!res.ok) throw new Error(await res.text());
      setGrnNo("");
      setChallanNo("");
      setChallanDate("");
      setAmount("");
      setRemarks("");
      onNotify("Challan deposit recorded.", "success");
      await load();
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const handleDeleteChallan = async (id: number) => {
    if (!window.confirm("Delete this challan entry?")) return;
    await fetch(`/api/challans/${id}`, { method: "DELETE" });
    onNotify("Challan removed.", "info");
    await load();
  };

  return (
    <div className="space-y-4">
      {/* Header Banner */}
      <div className="rounded-2xl bg-gradient-to-r from-navy-900 via-slate-800 to-teal-900 text-white p-5 shadow-md">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div>
            <div className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-white/15 border border-white/20 text-[10px] font-bold uppercase tracking-wider text-teal-200 mb-2">
              <ReceiptText className="w-3 h-3" />
              TDS · GST · CESS · SD · By-Transfer
            </div>
            <h3 className="text-xl font-bold tracking-tight">
              Bills with Deductions &amp; Challan Tracker ({financialYear === "ALL" ? "All FYs" : financialYear})
            </h3>
            <p className="text-xs text-slate-200/90 mt-1">
              Point-of-view list of every active bill containing IT, CESS, CGST, SGST, SD, or By-Transfer deductions — plus optional quarterly challan reconciliation.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => void load()}
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-semibold bg-white/10 hover:bg-white/20 border border-white/25 rounded-lg"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
              Refresh
            </button>
            {viewMode === "bills" && (
              <>
                <PdfStyleToggle value={pdfStyle} onChange={setPdfStyle} darkBg />
                <button
                  type="button"
                  onClick={() => void handleExportBills("excel", isFiltered)}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-emerald-500 hover:bg-emerald-600 text-white rounded-lg shadow-sm"
                >
                  <FileSpreadsheet className="w-3.5 h-3.5" />
                  {isFiltered ? `Filtered Excel (${filteredBills.length})` : "Export Excel"}
                </button>
                <button
                  type="button"
                  onClick={() => void handleExportBills("pdf", isFiltered)}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-rose-500 hover:bg-rose-600 text-white rounded-lg shadow-sm"
                >
                  <FileText className="w-3.5 h-3.5" />
                  {isFiltered ? `Filtered PDF (${filteredBills.length})` : "Export PDF"}
                </button>
              </>
            )}
          </div>
        </div>

        {/* Sub-view switcher */}
        <div className="mt-4 pt-3 border-t border-white/15 flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setViewMode("bills")}
            className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
              viewMode === "bills"
                ? "bg-white text-navy-900 shadow-sm"
                : "bg-white/10 text-white/85 hover:bg-white/20"
            }`}
          >
            <ReceiptText className="w-3.5 h-3.5" />
            Bills with Deductions ({billsWithDeductions.length})
          </button>
          <button
            type="button"
            onClick={() => setViewMode("challans")}
            className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
              viewMode === "challans"
                ? "bg-white text-navy-900 shadow-sm"
                : "bg-white/10 text-white/85 hover:bg-white/20"
            }`}
          >
            <Landmark className="w-3.5 h-3.5" />
            Quarterly Summary &amp; Challans ({challans.length})
          </button>
        </div>
      </div>

      {viewMode === "bills" ? (
        <>
          {/* KPI Strip */}
          <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-6 gap-3">
            <div className="rounded-xl bg-white border border-slate-200 p-3 shadow-xs">
              <div className="text-[10px] font-bold uppercase text-slate-500">Bills</div>
              <div className="text-lg font-bold text-navy-900 mt-0.5">{filteredBills.length}</div>
            </div>
            <div className="rounded-xl bg-indigo-50/70 border border-indigo-200 p-3 shadow-xs">
              <div className="text-[10px] font-bold uppercase text-indigo-700">IT (TDS)</div>
              <div className="text-sm font-bold font-mono text-indigo-950 mt-0.5">{formatINR(totals.it)}</div>
            </div>
            <div className="rounded-xl bg-violet-50/70 border border-violet-200 p-3 shadow-xs">
              <div className="text-[10px] font-bold uppercase text-violet-700">Labour CESS</div>
              <div className="text-sm font-bold font-mono text-violet-950 mt-0.5">{formatINR(totals.cess)}</div>
            </div>
            <div className="rounded-xl bg-sky-50/70 border border-sky-200 p-3 shadow-xs">
              <div className="text-[10px] font-bold uppercase text-sky-700">CGST + SGST</div>
              <div className="text-sm font-bold font-mono text-sky-950 mt-0.5">{formatINR(totals.cgst + totals.sgst)}</div>
            </div>
            <div className="rounded-xl bg-amber-50/70 border border-amber-200 p-3 shadow-xs">
              <div className="text-[10px] font-bold uppercase text-amber-700">Security Deposit</div>
              <div className="text-sm font-bold font-mono text-amber-950 mt-0.5">{formatINR(totals.sd)}</div>
            </div>
            <div className="rounded-xl bg-teal-50/70 border border-teal-200 p-3 shadow-xs">
              <div className="text-[10px] font-bold uppercase text-teal-700">By Transfer</div>
              <div className="text-sm font-bold font-mono text-teal-950 mt-0.5">{formatINR(totals.bt)}</div>
            </div>
          </div>

          {/* Filters & Table */}
          <div className="bg-white rounded-2xl border border-slate-200 shadow-sm overflow-hidden">
            <div className="p-3.5 border-b border-slate-200 space-y-2.5 bg-slate-50/60">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-1.5">
                  {[
                    ["ALL", "All Qtrs"],
                    ["Q1", "Q1 (Apr–Jun)"],
                    ["Q2", "Q2 (Jul–Sep)"],
                    ["Q3", "Q3 (Oct–Dec)"],
                    ["Q4", "Q4 (Jan–Mar)"],
                  ].map(([val, lbl]) => (
                    <button
                      key={val}
                      type="button"
                      onClick={() => {
                        setQuarterFilter(val);
                        setPage(1);
                      }}
                      className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold border transition-colors ${
                        quarterFilter === val
                          ? "bg-navy-900 text-white border-navy-900"
                          : "bg-white text-slate-700 border-slate-300 hover:bg-slate-100"
                      }`}
                    >
                      {lbl}
                    </button>
                  ))}
                  <select
                    value={headFilter}
                    onChange={(e) => {
                      setHeadFilter(e.target.value as HeadFilter);
                      setPage(1);
                    }}
                    aria-label="Filter by deduction head"
                    className="ml-1 px-2.5 py-1 rounded-lg text-[11px] font-semibold border border-slate-300 bg-white text-slate-700"
                  >
                    <option value="ALL">All Deduction Heads</option>
                    <option value="IT">Has IT (TDS)</option>
                    <option value="CESS">Has CESS</option>
                    <option value="CGST">Has CGST</option>
                    <option value="SGST">Has SGST</option>
                    <option value="SD">Has SD</option>
                    <option value="BY_TRANSFER">Has By Transfer</option>
                  </select>
                </div>

                <div className="relative w-72 max-w-full">
                  <Search className="w-3.5 h-3.5 text-slate-400 absolute left-3 top-2.5" />
                  <input
                    value={search}
                    onChange={(e) => {
                      setSearch(e.target.value);
                      setPage(1);
                    }}
                    placeholder="Search Bill No, HOA, Purpose, Transfer To..."
                    className="w-full pl-8 pr-3 py-1.5 text-xs border border-slate-300 rounded-lg bg-white"
                  />
                </div>
              </div>
              <MultiSortBar columns={sortColumns} rules={sortRules} onChange={setSortRules} />
            </div>

            <div className="overflow-x-auto">
              <table className="w-full text-[11px]">
                <thead className="bg-navy-900 text-white">
                  <tr>
                    <th className="py-2.5 px-2 text-right w-10">Sl.</th>
                    <th className="py-2.5 px-2.5 text-left">Bill No &amp; Date</th>
                    <th className="py-2.5 px-2 text-center">Qtr</th>
                    <th className="py-2.5 px-2 text-left">Type</th>
                    <th className="py-2.5 px-2.5 text-left">Head of Account</th>
                    <th className="py-2.5 px-2.5 text-left">Purpose / Transfer To</th>
                    <th className="py-2.5 px-2 text-right">Gross (₹)</th>
                    <th className="py-2.5 px-2 text-right">IT (₹)</th>
                    <th className="py-2.5 px-2 text-right">CESS (₹)</th>
                    <th className="py-2.5 px-2 text-right">CGST (₹)</th>
                    <th className="py-2.5 px-2 text-right">SGST (₹)</th>
                    <th className="py-2.5 px-2 text-right">SD (₹)</th>
                    <th className="py-2.5 px-2 text-right">By Transfer (₹)</th>
                    <th className="py-2.5 px-2.5 text-right">Net Payable (₹)</th>
                  </tr>
                  <tr className="bg-slate-100 text-slate-700 border-b border-slate-200">
                    <th className="py-1 px-1" />
                    <th className="py-1 px-1.5">
                      <ColumnFilterInput value={billColFilter} onChange={(v) => { setBillColFilter(v); setPage(1); }} placeholder="Bill / Date..." />
                    </th>
                    <th colSpan={2} />
                    <th className="py-1 px-1.5">
                      <ColumnFilterInput value={hoaColFilter} onChange={(v) => { setHoaColFilter(v); setPage(1); }} placeholder="Filter HOA..." />
                    </th>
                    <th className="py-1 px-1.5">
                      <ColumnFilterInput value={purposeColFilter} onChange={(v) => { setPurposeColFilter(v); setPage(1); }} placeholder="Purpose / To..." />
                    </th>
                    <th colSpan={8} />
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {loading ? (
                    <tr>
                      <td colSpan={14} className="py-12 text-center text-slate-400">
                        Loading bills with deductions...
                      </td>
                    </tr>
                  ) : visibleRows.length === 0 ? (
                    <tr>
                      <td colSpan={14} className="py-12 text-center text-slate-400">
                        No bills with deductions match your filters.
                      </td>
                    </tr>
                  ) : (
                    <>
                      {visibleRows.map((b, i) => (
                        <tr
                          key={b.bill_id}
                          className={`hover:bg-teal-50/40 transition-colors ${i % 2 === 1 ? "bg-slate-50/60" : "bg-white"}`}
                        >
                          <td className="py-2 px-2 text-right font-mono text-slate-500">
                            {(page - 1) * (pageSize === "ALL" ? filteredBills.length : pageSize) + i + 1}
                          </td>
                          <td className="py-2 px-2.5 whitespace-nowrap">
                            <div className="font-mono font-bold text-navy-900">{b.bill_no}</div>
                            <div className="text-[10px] text-slate-500">{formatDateDDMMYYYY(b.bill_date)}</div>
                          </td>
                          <td className="py-2 px-2 text-center">
                            <span className="px-1.5 py-0.5 rounded bg-slate-100 border border-slate-200 font-mono font-bold text-[10px] text-slate-700">
                              {b.quarter}
                            </span>
                          </td>
                          <td className="py-2 px-2 text-slate-700 whitespace-nowrap">{b.bill_type}</td>
                          <td className="py-2 px-2.5 font-mono text-[10.5px] text-slate-700">{b.hoa_accounting}</td>
                          <td className="py-2 px-2.5 text-slate-700 max-w-[240px]">
                            <div className="line-clamp-2">
                              {[b.gp_name, b.purpose_text].filter(Boolean).join(" - ") || "—"}
                            </div>
                            {b.by_transfer_details && (
                              <div className="text-[10px] text-teal-700 mt-0.5">
                                BT To: {b.by_transfer_details}
                              </div>
                            )}
                          </td>
                          <td className="py-2 px-2 text-right font-mono font-semibold text-slate-800">{fmtNum(b.total_amount)}</td>
                          <td className={`py-2 px-2 text-right font-mono ${b.it_deduction > 0 ? "font-semibold text-indigo-800" : "text-slate-300"}`}>{fmtNum(b.it_deduction)}</td>
                          <td className={`py-2 px-2 text-right font-mono ${b.cess_deduction > 0 ? "font-semibold text-violet-800" : "text-slate-300"}`}>{fmtNum(b.cess_deduction)}</td>
                          <td className={`py-2 px-2 text-right font-mono ${b.cgst_deduction > 0 ? "font-semibold text-sky-800" : "text-slate-300"}`}>{fmtNum(b.cgst_deduction)}</td>
                          <td className={`py-2 px-2 text-right font-mono ${b.sgst_deduction > 0 ? "font-semibold text-sky-800" : "text-slate-300"}`}>{fmtNum(b.sgst_deduction)}</td>
                          <td className={`py-2 px-2 text-right font-mono ${b.sd_deduction > 0 ? "font-semibold text-amber-800" : "text-slate-300"}`}>{fmtNum(b.sd_deduction)}</td>
                          <td className={`py-2 px-2 text-right font-mono ${(b.by_transfer || 0) > 0 ? "font-semibold text-teal-800" : "text-slate-300"}`}>{fmtNum(b.by_transfer || 0)}</td>
                          <td className="py-2 px-2.5 text-right font-mono font-bold text-emerald-800">{fmtNum(b.net_amount)}</td>
                        </tr>
                      ))}
                      <tr className="bg-slate-200/80 font-bold border-t-2 border-navy-900 text-navy-900">
                        <td colSpan={6} className="py-2.5 px-3 text-right uppercase text-[10.5px]">
                          Filtered Totals ({filteredBills.length} bills):
                        </td>
                        <td className="py-2.5 px-2 text-right font-mono">{fmtNum(totals.gross)}</td>
                        <td className="py-2.5 px-2 text-right font-mono">{fmtNum(totals.it)}</td>
                        <td className="py-2.5 px-2 text-right font-mono">{fmtNum(totals.cess)}</td>
                        <td className="py-2.5 px-2 text-right font-mono">{fmtNum(totals.cgst)}</td>
                        <td className="py-2.5 px-2 text-right font-mono">{fmtNum(totals.sgst)}</td>
                        <td className="py-2.5 px-2 text-right font-mono">{fmtNum(totals.sd)}</td>
                        <td className="py-2.5 px-2 text-right font-mono">{fmtNum(totals.bt)}</td>
                        <td className="py-2.5 px-2.5 text-right font-mono text-emerald-900">{fmtNum(totals.net)}</td>
                      </tr>
                    </>
                  )}
                </tbody>
              </table>
            </div>

            <TablePagination
              totalRows={filteredBills.length}
              page={page}
              pageSize={pageSize}
              onPageChange={setPage}
              onPageSizeChange={setPageSize}
              activeFilterCount={
                (quarterFilter !== "ALL" ? 1 : 0) +
                (headFilter !== "ALL" ? 1 : 0) +
                (billColFilter ? 1 : 0) +
                (hoaColFilter ? 1 : 0) +
                (purposeColFilter ? 1 : 0)
              }
              onClearFilters={() => {
                setQuarterFilter("ALL");
                setHeadFilter("ALL");
                setSearch("");
                setBillColFilter("");
                setHoaColFilter("");
                setPurposeColFilter("");
                setPage(1);
              }}
            />
          </div>
        </>
      ) : (
        <div className="space-y-4">
          <div className="bg-white rounded-2xl border border-slate-200 p-4 shadow-sm">
            <h4 className="text-sm font-bold text-navy-900 mb-3">
              Quarterly TDS / GST / CESS / SD / By-Transfer Summary ({financialYear})
            </h4>
            <div className="overflow-x-auto">
              <table className="w-full text-xs">
                <thead className="bg-slate-50 border-b text-slate-600 uppercase">
                  <tr>
                    <th className="py-2 px-3 text-left">Quarter</th>
                    <th className="py-2 px-3 text-left">Head</th>
                    <th className="py-2 px-3 text-right">Deducted (₹)</th>
                    <th className="py-2 px-3 text-right">Deposited (₹)</th>
                    <th className="py-2 px-3 text-right">Pending (₹)</th>
                    <th className="py-2 px-3 text-center">Challans</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {summary.length === 0 ? (
                    <tr>
                      <td colSpan={6} className="py-6 text-center text-slate-400">
                        No deductions or challans found for this period.
                      </td>
                    </tr>
                  ) : (
                    summary.map((s) => (
                      <tr key={`${s.quarter}-${s.head_type}`} className="hover:bg-slate-50">
                        <td className="py-2 px-3 font-mono font-bold">{s.quarter}</td>
                        <td className="py-2 px-3 font-semibold">{s.head_type}</td>
                        <td className="py-2 px-3 text-right font-mono">{formatINR(s.deducted_amount)}</td>
                        <td className="py-2 px-3 text-right font-mono text-emerald-700">{formatINR(s.deposited_amount)}</td>
                        <td className={`py-2 px-3 text-right font-mono font-semibold ${s.pending_amount > 0 ? "text-rose-700" : "text-emerald-700"}`}>
                          {formatINR(s.pending_amount)}
                        </td>
                        <td className="py-2 px-3 text-center font-mono">{s.challan_count}</td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </div>

          <form onSubmit={handleAddChallan} className="bg-white rounded-2xl border border-slate-200 p-4 shadow-sm space-y-3">
            <h4 className="text-xs font-bold uppercase text-slate-600">Record Deposited Challan / GRN</h4>
            <div className="grid grid-cols-2 md:grid-cols-6 gap-2">
              <select value={quarter} onChange={(e) => setQuarter(e.target.value)} className="px-2 py-1.5 text-xs border rounded-lg">
                <option value="Q1">Q1 (Apr–Jun)</option>
                <option value="Q2">Q2 (Jul–Sep)</option>
                <option value="Q3">Q3 (Oct–Dec)</option>
                <option value="Q4">Q4 (Jan–Mar)</option>
              </select>
              <select value={headType} onChange={(e) => setHeadType(e.target.value)} className="px-2 py-1.5 text-xs border rounded-lg">
                <option value="IT">IT (TDS)</option>
                <option value="CESS">CESS</option>
                <option value="CGST">CGST</option>
                <option value="SGST">SGST</option>
                <option value="SD">SD</option>
                <option value="BY_TRANSFER">By Transfer</option>
              </select>
              <input value={grnNo} onChange={(e) => setGrnNo(e.target.value)} placeholder="GRN No" className="px-2 py-1.5 text-xs border rounded-lg font-mono" />
              <input value={challanNo} onChange={(e) => setChallanNo(e.target.value)} placeholder="Challan No" className="px-2 py-1.5 text-xs border rounded-lg font-mono" />
              <input value={challanDate} onChange={(e) => setChallanDate(e.target.value)} placeholder="DD/MM/YYYY" className="px-2 py-1.5 text-xs border rounded-lg font-mono" />
              <input required type="number" min="0.01" step="0.01" value={amount} onChange={(e) => setAmount(e.target.value)} placeholder="Amount (₹)" className="px-2 py-1.5 text-xs border rounded-lg font-mono" />
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <input value={remarks} onChange={(e) => setRemarks(e.target.value)} placeholder="Remarks (optional)" className="flex-1 w-full sm:w-auto sm:min-w-[200px] px-2.5 py-1.5 text-xs border rounded-lg" />
              <button type="submit" className="inline-flex items-center gap-1 px-3.5 py-1.5 text-xs font-semibold bg-teal-700 text-white rounded-lg hover:bg-teal-800">
                <Plus className="w-3.5 h-3.5" /> Add Challan
              </button>
            </div>
          </form>

          {challans.length > 0 && (
            <div className="bg-white rounded-2xl border border-slate-200 overflow-hidden shadow-sm">
              <table className="w-full text-xs">
                <thead className="bg-slate-50 border-b text-slate-600 uppercase">
                  <tr>
                    <th className="py-2 px-3 text-left">Q</th>
                    <th className="py-2 px-3 text-left">Head</th>
                    <th className="py-2 px-3 text-left">GRN</th>
                    <th className="py-2 px-3 text-left">Challan</th>
                    <th className="py-2 px-3 text-left">Date</th>
                    <th className="py-2 px-3 text-right">Amount</th>
                    <th className="py-2 px-3 text-left">Remarks</th>
                    <th className="py-2 px-3 text-center">Del</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {challans.map((c) => (
                    <tr key={c.id} className="hover:bg-slate-50">
                      <td className="py-1.5 px-3 font-mono font-bold">{c.quarter}</td>
                      <td className="py-1.5 px-3">{c.head_type}</td>
                      <td className="py-1.5 px-3 font-mono">{c.grn_no || "—"}</td>
                      <td className="py-1.5 px-3 font-mono">{c.challan_no || "—"}</td>
                      <td className="py-1.5 px-3 font-mono">{c.challan_date || "—"}</td>
                      <td className="py-1.5 px-3 text-right font-mono font-semibold">{formatINR(c.amount)}</td>
                      <td className="py-1.5 px-3">{c.remarks}</td>
                      <td className="py-1.5 px-3 text-center">
                        <button type="button" onClick={() => void handleDeleteChallan(c.id)} className="text-rose-500 hover:text-rose-700">
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}
    </div>
  );
};
