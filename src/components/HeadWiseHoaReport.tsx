import React, { useEffect, useMemo, useState } from "react";
import {
  ArrowLeftRight,
  Download,
  FileSpreadsheet,
  FileText,
  Landmark,
  Receipt,
  Search,
  Wallet,
  X,
} from "lucide-react";
import { api } from "../api/client";
import type {
  AllotmentRecord,
  BillSummary,
  HoaMaster,
  MultiSectionReportRequest,
  ReportPdfColumn,
} from "../types/wbifms";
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

interface HeadWiseHoaReportProps {
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}

interface HoaSummaryOption {
  hoa: string;
  description: string;
  allotmentCount: number;
  netAllotted: number;
  billCount: number;
  grossBilled: number;
  remaining: number;
}

function fmtNum(v: number): string {
  return new Intl.NumberFormat("en-IN", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(Number.isFinite(v) ? v : 0);
}

function isVbgramgBill(b: BillSummary): boolean {
  const upper = (b.bill_type || "").trim().toUpperCase();
  return upper === "MGNREGA" || upper === "VBGRAMG" || upper === "VB-G RAM-G";
}

function billTotalDeductions(b: BillSummary): number {
  return (
    (b.it_deduction || 0) +
    (b.cess_deduction || 0) +
    (b.cgst_deduction || 0) +
    (b.sgst_deduction || 0) +
    (b.sd_deduction || 0) +
    (b.by_transfer || 0)
  );
}

function safeFileSegment(s: string): string {
  return s.replace(/[^0-9A-Za-z_-]/g, "_");
}

function normHoa(s: string): string {
  return (s || "").trim().toUpperCase().replace(/\s+/g, "");
}

export const HeadWiseHoaReportView: React.FC<HeadWiseHoaReportProps> = ({
  financialYear,
  onNotify,
}) => {
  const [pdfStyle, setPdfStyle] = usePdfStyle();
  const [loading, setLoading] = useState(false);
  const [exporting, setExporting] = useState<"excel" | "pdf" | null>(null);

  const [hoas, setHoas] = useState<HoaMaster[]>([]);
  const [allAllotments, setAllAllotments] = useState<AllotmentRecord[]>([]);
  const [allBills, setAllBills] = useState<BillSummary[]>([]);

  const [selectedHoa, setSelectedHoa] = useState<string>("");
  const [hoaPickerQuery, setHoaPickerQuery] = useState("");
  const [viewMode, setViewMode] = useState<"both" | "allotments" | "bills">("both");

  // Allotments table state
  const [aSearch, setASearch] = useState("");
  const [aCols, setACols] = useState({ id: "", type: "", agency: "", memo: "", date: "", remarks: "" });
  const [aSortRules, setASortRules] = useState<SortRule[]>([]);
  const [aPage, setAPage] = useState(1);
  const [aPageSize, setAPageSize] = useState<PageSizeOption>(50);

  // Bills table state
  const [bSearch, setBSearch] = useState("");
  const [bCols, setBCols] = useState({ billNo: "", billDate: "", type: "", purpose: "", status: "", gp: "", fto: "" });
  const [bSortRules, setBSortRules] = useState<SortRule[]>([]);
  const [bPage, setBPage] = useState(1);
  const [bPageSize, setBPageSize] = useState<PageSizeOption>(50);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    const load = async () => {
      try {
        const [hoaList, allotList, billList] = await Promise.all([
          api.listHoas(),
          api.listAllotments(financialYear),
          api.listBills(financialYear),
        ]);
        if (cancelled) return;
        setHoas(hoaList);
        setAllAllotments(allotList);
        setAllBills(billList);
      } catch (err) {
        if (!cancelled) onNotify(`Failed loading head-wise data: ${String(err)}`, "error");
      } finally {
        if (!cancelled) setLoading(false);
      }
    };
    void load();
    return () => {
      cancelled = true;
    };
  }, [financialYear]);

  // Reset table pagination when switching HOA or FY
  useEffect(() => {
    setAPage(1);
    setBPage(1);
  }, [selectedHoa, financialYear]);

  // Build unified sorted HOA option list from HOA Master + Allotments + Bills in FY
  const hoaOptions = useMemo<HoaSummaryOption[]>(() => {
    const map = new Map<string, HoaSummaryOption>();
    const ensure = (rawHoa: string, desc?: string) => {
      const key = normHoa(rawHoa);
      if (!key) return null;
      let entry = map.get(key);
      if (!entry) {
        entry = {
          hoa: rawHoa.trim(),
          description: desc?.trim() || "",
          allotmentCount: 0,
          netAllotted: 0,
          billCount: 0,
          grossBilled: 0,
          remaining: 0,
        };
        map.set(key, entry);
      } else if (!entry.description && desc?.trim()) {
        entry.description = desc.trim();
      }
      return entry;
    };

    for (const h of hoas) ensure(h.hoa_accounting, h.description);
    for (const a of allAllotments) {
      const entry = ensure(a.hoa_accounting);
      if (!entry) continue;
      entry.allotmentCount += 1;
      entry.netAllotted += a.net_allotted ?? a.allotted_amount - (a.withdrawal || 0);
    }
    for (const b of allBills) {
      const entry = ensure(b.hoa_accounting);
      if (!entry) continue;
      entry.billCount += 1;
      entry.grossBilled += b.total_amount || 0;
    }

    const list = Array.from(map.values()).map((e) => ({
      ...e,
      remaining: e.netAllotted - e.grossBilled,
    }));
    list.sort((a, b) => {
      // Prioritize HOAs with activity in selected FY first, then alphabetical
      const aAct = a.allotmentCount + a.billCount > 0 ? 0 : 1;
      const bAct = b.allotmentCount + b.billCount > 0 ? 0 : 1;
      if (aAct !== bAct) return aAct - bAct;
      return a.hoa.localeCompare(b.hoa);
    });
    return list;
  }, [hoas, allAllotments, allBills]);

  const filteredHoaOptions = useMemo(() => {
    const q = hoaPickerQuery.trim().toLowerCase();
    if (!q) return hoaOptions;
    return hoaOptions.filter(
      (o) =>
        o.hoa.toLowerCase().includes(q) ||
        o.description.toLowerCase().includes(q)
    );
  }, [hoaOptions, hoaPickerQuery]);

  const activeHoaMeta = useMemo(
    () => hoaOptions.find((o) => normHoa(o.hoa) === normHoa(selectedHoa)) || null,
    [hoaOptions, selectedHoa]
  );

  // Scoped records for selected HOA
  const hoaAllotments = useMemo(() => {
    if (!selectedHoa) return [];
    const target = normHoa(selectedHoa);
    return allAllotments.filter((a) => normHoa(a.hoa_accounting) === target);
  }, [allAllotments, selectedHoa]);

  const hoaBills = useMemo(() => {
    if (!selectedHoa) return [];
    const target = normHoa(selectedHoa);
    return allBills.filter((b) => normHoa(b.hoa_accounting) === target);
  }, [allBills, selectedHoa]);

  const hasVbgramgBills = useMemo(() => hoaBills.some(isVbgramgBill), [hoaBills]);

  // ---------- Allotments filtering & sorting ----------
  const allotSortColumns: SortColumnOption<AllotmentRecord>[] = useMemo(
    () => [
      { key: "date", label: "Allotment Date", type: "date", getValue: (a) => a.allotment_date || "" },
      { key: "id", label: "Allotment ID", type: "string", getValue: (a) => a.wbifms_allotment_id || "" },
      { key: "type", label: "Type", type: "string", getValue: (a) => a.allotment_type || "" },
      { key: "memo", label: "Memo No", type: "string", getValue: (a) => a.memo_no || "" },
      { key: "agency", label: "Agency", type: "string", getValue: (a) => a.agency_name || "" },
      {
        key: "net",
        label: "Net Allotted",
        type: "number",
        getValue: (a) => a.net_allotted ?? a.allotted_amount - (a.withdrawal || 0),
      },
      { key: "billed", label: "Billed", type: "number", getValue: (a) => a.total_billed || 0 },
      {
        key: "remaining",
        label: "Remaining",
        type: "number",
        getValue: (a) =>
          a.remaining_balance ??
          (a.net_allotted ?? a.allotted_amount - (a.withdrawal || 0)) - (a.total_billed || 0),
      },
    ],
    []
  );

  const filteredAllotments = useMemo(() => {
    const q = aSearch.trim().toLowerCase();
    const list = hoaAllotments.filter((a) => {
      const okQ =
        !q ||
        (a.wbifms_allotment_id || "").toLowerCase().includes(q) ||
        (a.memo_no || "").toLowerCase().includes(q) ||
        (a.agency_name || "").toLowerCase().includes(q) ||
        (a.remarks || "").toLowerCase().includes(q) ||
        (a.allotment_type || "").toLowerCase().includes(q);
      return (
        okQ &&
        matchesColumnFilter(a.wbifms_allotment_id || "", aCols.id) &&
        matchesColumnFilter(a.allotment_type || "", aCols.type) &&
        matchesColumnFilter(a.agency_name || "", aCols.agency) &&
        matchesColumnFilter(a.memo_no || "", aCols.memo) &&
        matchesColumnFilter(formatDateDDMMYYYY(a.allotment_date), aCols.date) &&
        matchesColumnFilter(a.remarks || "", aCols.remarks)
      );
    });
    return sortRowsMultiLayer(list, aSortRules, allotSortColumns);
  }, [hoaAllotments, aSearch, aCols, aSortRules, allotSortColumns]);

  const allotTotals = useMemo(() => {
    return filteredAllotments.reduce(
      (acc, a) => {
        const net = a.net_allotted ?? a.allotted_amount - (a.withdrawal || 0);
        acc.allotted += a.allotted_amount || 0;
        acc.withdrawal += a.withdrawal || 0;
        acc.net += net;
        acc.billed += a.total_billed || 0;
        acc.remaining += a.remaining_balance ?? net - (a.total_billed || 0);
        return acc;
      },
      { allotted: 0, withdrawal: 0, net: 0, billed: 0, remaining: 0 }
    );
  }, [filteredAllotments]);

  const aPaged = useMemo(
    () => paginateRows(filteredAllotments, aPage, aPageSize),
    [filteredAllotments, aPage, aPageSize]
  );

  // ---------- Bills filtering & sorting ----------
  const billSortColumns: SortColumnOption<BillSummary>[] = useMemo(
    () => [
      { key: "billDate", label: "Bill Date", type: "date", getValue: (b) => b.bill_date || "" },
      { key: "billNo", label: "Bill No", type: "string", getValue: (b) => b.bill_no || "" },
      { key: "type", label: "Bill Type", type: "string", getValue: (b) => b.bill_type || "" },
      { key: "status", label: "Status", type: "string", getValue: (b) => b.bill_status || "Prepared" },
      { key: "gross", label: "Gross Amount", type: "number", getValue: (b) => b.total_amount || 0 },
      {
        key: "deductions",
        label: "Total Deductions",
        type: "number",
        getValue: (b) => billTotalDeductions(b),
      },
      { key: "net", label: "Net Payable", type: "number", getValue: (b) => b.net_amount || 0 },
      ...(hasVbgramgBills
        ? [{ key: "gp", label: "GP Name", type: "string" as const, getValue: (b: BillSummary) => b.gp_name || "" }]
        : []),
    ],
    [hasVbgramgBills]
  );

  const filteredBills = useMemo(() => {
    const q = bSearch.trim().toLowerCase();
    const list = hoaBills.filter((b) => {
      const okQ =
        !q ||
        (b.bill_no || "").toLowerCase().includes(q) ||
        (b.sanction_order_no || "").toLowerCase().includes(q) ||
        (b.purpose_text || "").toLowerCase().includes(q) ||
        (b.bill_type || "").toLowerCase().includes(q) ||
        (b.gp_name || "").toLowerCase().includes(q) ||
        (b.fto_numbers_csv || "").toLowerCase().includes(q) ||
        (b.tv_no || "").toLowerCase().includes(q);
      const statusStr = b.bill_status || "Prepared";
      return (
        okQ &&
        matchesColumnFilter(b.bill_no || "", bCols.billNo) &&
        matchesColumnFilter(formatDateDDMMYYYY(b.bill_date), bCols.billDate) &&
        matchesColumnFilter(b.bill_type || "", bCols.type) &&
        matchesColumnFilter(b.purpose_text || "", bCols.purpose) &&
        matchesColumnFilter(statusStr, bCols.status) &&
        (!hasVbgramgBills ||
          (matchesColumnFilter(b.gp_name || "", bCols.gp) &&
            matchesColumnFilter(b.fto_numbers_csv || "", bCols.fto)))
      );
    });
    return sortRowsMultiLayer(list, bSortRules, billSortColumns);
  }, [hoaBills, bSearch, bCols, bSortRules, hasVbgramgBills, billSortColumns]);

  const billTotals = useMemo(() => {
    return filteredBills.reduce(
      (acc, b) => {
        acc.count += 1;
        acc.gross += b.total_amount || 0;
        acc.it += b.it_deduction || 0;
        acc.cess += b.cess_deduction || 0;
        acc.cgst += b.cgst_deduction || 0;
        acc.sgst += b.sgst_deduction || 0;
        acc.sd += b.sd_deduction || 0;
        acc.bt += b.by_transfer || 0;
        acc.ded += billTotalDeductions(b);
        acc.net += b.net_amount || 0;
        return acc;
      },
      {
        count: 0,
        gross: 0,
        it: 0,
        cess: 0,
        cgst: 0,
        sgst: 0,
        sd: 0,
        bt: 0,
        ded: 0,
        net: 0,
      }
    );
  }, [filteredBills]);

  const bPaged = useMemo(
    () => paginateRows(filteredBills, bPage, bPageSize),
    [filteredBills, bPage, bPageSize]
  );

  // HOA-level KPIs (always full selected HOA totals in FY)
  const kpi = useMemo(() => {
    const netAllotted = hoaAllotments.reduce(
      (s, a) => s + (a.net_allotted ?? a.allotted_amount - (a.withdrawal || 0)),
      0
    );
    const grossBilled = hoaBills.reduce((s, b) => s + (b.total_amount || 0), 0);
    const totalDed = hoaBills.reduce((s, b) => s + billTotalDeductions(b), 0);
    const netPayable = hoaBills.reduce((s, b) => s + (b.net_amount || 0), 0);
    const closingBalance = netAllotted - grossBilled;
    const utilPct = netAllotted > 0 ? (grossBilled / netAllotted) * 100 : 0;
    return {
      allotmentCount: hoaAllotments.length,
      netAllotted,
      billCount: hoaBills.length,
      grossBilled,
      totalDed,
      netPayable,
      closingBalance,
      utilPct,
    };
  }, [hoaAllotments, hoaBills]);

  const isAllotFiltered =
    aSearch.trim().length > 0 || Object.values(aCols).some((v) => v.trim().length > 0);
  const isBillFiltered =
    bSearch.trim().length > 0 || Object.values(bCols).some((v) => v.trim().length > 0);

  // Build unified multi-section export request (both Excel & PDF)
  const buildExportRequest = (): MultiSectionReportRequest => {
    const allotColumns: ReportPdfColumn[] = [
      { label: "Allotment ID", align: "left", width: 1.0 },
      { label: "Type", align: "center", width: 0.8 },
      { label: "Date", align: "center", width: 0.9 },
      { label: "Memo No", align: "left", width: 1.1 },
      { label: "Agency / Issuing Office", align: "left", width: 1.7 },
      { label: "Allotted (₹)", align: "right", width: 1.1 },
      { label: "Withdrawal (₹)", align: "right", width: 1.0 },
      { label: "Net Allotted (₹)", align: "right", width: 1.15 },
      { label: "Billed (₹)", align: "right", width: 1.05 },
      { label: "Remaining (₹)", align: "right", width: 1.1 },
      { label: "Remarks / Purpose", align: "left", width: 1.8 },
    ];
    const allotRows = filteredAllotments.map((a) => {
      const net = a.net_allotted ?? a.allotted_amount - (a.withdrawal || 0);
      return [
        a.wbifms_allotment_id || "",
        a.allotment_type || "",
        formatDateDDMMYYYY(a.allotment_date),
        a.memo_no || "",
        a.agency_name || "",
        fmtNum(a.allotted_amount || 0),
        fmtNum(a.withdrawal || 0),
        fmtNum(net),
        fmtNum(a.total_billed || 0),
        fmtNum(a.remaining_balance ?? net - (a.total_billed || 0)),
        a.remarks || "",
      ];
    });
    const allotTotalsRow = [
      "TOTAL",
      `${filteredAllotments.length} Rows`,
      "",
      "",
      "",
      fmtNum(allotTotals.allotted),
      fmtNum(allotTotals.withdrawal),
      fmtNum(allotTotals.net),
      fmtNum(allotTotals.billed),
      fmtNum(allotTotals.remaining),
      "",
    ];

    const billColumns: ReportPdfColumn[] = [
      { label: "Bill No", align: "left", width: 0.75 },
      { label: "Bill Date", align: "center", width: 0.85 },
      { label: "Type", align: "center", width: 0.8 },
      { label: "Sanction No", align: "left", width: 0.85 },
      ...(hasVbgramgBills
        ? [
            { label: "GP Name", align: "left" as const, width: 1.1 },
            { label: "FTO No(s)", align: "left" as const, width: 1.0 },
          ]
        : []),
      { label: "Purpose", align: "left", width: 1.65 },
      { label: "Status", align: "center", width: 0.85 },
      { label: "Gross (₹)", align: "right", width: 1.05 },
      { label: "IT (₹)", align: "right", width: 0.75 },
      { label: "CESS (₹)", align: "right", width: 0.75 },
      { label: "CGST (₹)", align: "right", width: 0.75 },
      { label: "SGST (₹)", align: "right", width: 0.75 },
      { label: "SD (₹)", align: "right", width: 0.8 },
      { label: "By Transfer (₹)", align: "right", width: 0.9 },
      { label: "Net (₹)", align: "right", width: 1.05 },
      { label: "TV No / Date", align: "left", width: 0.95 },
    ];
    const billRows = filteredBills.map((b) => [
      b.bill_no || "",
      formatDateDDMMYYYY(b.bill_date),
      b.bill_type || "",
      b.sanction_order_no || "",
      ...(hasVbgramgBills ? [b.gp_name || "", b.fto_numbers_csv || ""] : []),
      b.purpose_text || "",
      b.bill_status || "Prepared",
      fmtNum(b.total_amount || 0),
      fmtNum(b.it_deduction || 0),
      fmtNum(b.cess_deduction || 0),
      fmtNum(b.cgst_deduction || 0),
      fmtNum(b.sgst_deduction || 0),
      fmtNum(b.sd_deduction || 0),
      fmtNum(b.by_transfer || 0),
      fmtNum(b.net_amount || 0),
      [b.tv_no, b.tv_date ? formatDateDDMMYYYY(b.tv_date) : ""].filter(Boolean).join(" / "),
    ]);
    const billTotalsRow = [
      "TOTAL",
      `${billTotals.count} Bills`,
      "",
      "",
      ...(hasVbgramgBills ? ["", ""] : []),
      "",
      "",
      fmtNum(billTotals.gross),
      fmtNum(billTotals.it),
      fmtNum(billTotals.cess),
      fmtNum(billTotals.cgst),
      fmtNum(billTotals.sgst),
      fmtNum(billTotals.sd),
      fmtNum(billTotals.bt),
      fmtNum(billTotals.net),
      "",
    ];

    const descPart = activeHoaMeta?.description ? ` — ${activeHoaMeta.description}` : "";
    const fyLabel = financialYear === "ALL" ? "All Financial Years" : `FY ${financialYear}`;
    const filterNote =
      isAllotFiltered || isBillFiltered ? " (Filtered View)" : "";

    return {
      filename_prefix: `Head_Wise_Ledger_${safeFileSegment(selectedHoa)}_${safeFileSegment(financialYear)}`,
      title: `Head-Wise HOA Report: ${selectedHoa}`,
      subtitle: `${fyLabel}${descPart}${filterNote}`,
      landscape: true,
      style: pdfStyle,
      kpis: [
        {
          label: "Net Allotted",
          value: formatINR(kpi.netAllotted),
          sub: `${kpi.allotmentCount} allotment order(s)`,
        },
        {
          label: "Gross Expenditure",
          value: formatINR(kpi.grossBilled),
          sub: `${kpi.billCount} active bill(s)`,
        },
        {
          label: "Closing / Unspent",
          value: formatINR(kpi.closingBalance),
          sub: kpi.closingBalance < 0 ? "OVERDRAFT WARNING" : "Available balance",
        },
        {
          label: "Utilization",
          value: `${kpi.utilPct.toFixed(1)}%`,
          sub: kpi.netAllotted > 0 ? "Gross / Net Allotted" : "No allotment received",
        },
        {
          label: "Total Deductions",
          value: formatINR(kpi.totalDed),
          sub: `Net Paid: ${formatINR(kpi.netPayable)}`,
        },
      ],
      sections: [
        {
          sheet_name: "Allotments",
          title: `1. Allotments Received — ${selectedHoa}`,
          subtitle: `${filteredAllotments.length} record(s) · Net Allotted: ${formatINR(allotTotals.net)}`,
          columns: allotColumns,
          rows: allotRows,
          totals: filteredAllotments.length > 0 ? allotTotalsRow : null,
        },
        {
          sheet_name: "Bills",
          title: `2. Bills Drawn — ${selectedHoa}`,
          subtitle: `${billTotals.count} active bill(s) · Gross: ${formatINR(billTotals.gross)}`,
          columns: billColumns,
          rows: billRows,
          totals: filteredBills.length > 0 ? billTotalsRow : null,
        },
      ],
    };
  };

  const handleExportExcel = async () => {
    if (!selectedHoa) return;
    setExporting("excel");
    try {
      await api.downloadMultiSheetExcel(buildExportRequest());
      onNotify(`Exported Head-Wise Excel for ${selectedHoa} (Summary + Allotments + Bills).`, "success");
    } catch (err) {
      onNotify(`Excel export failed: ${String(err)}`, "error");
    } finally {
      setExporting(null);
    }
  };

  const handleExportPdf = async () => {
    if (!selectedHoa) return;
    setExporting("pdf");
    try {
      await api.downloadMultiSectionPdf(buildExportRequest());
      onNotify(
        `Exported Head-Wise ${pdfStyle === "modern" ? "Modern" : "B&W Low-Ink"} PDF for ${selectedHoa}.`,
        "success"
      );
    } catch (err) {
      onNotify(`PDF export failed: ${String(err)}`, "error");
    } finally {
      setExporting(null);
    }
  };

  // ---------- Picker View (Before HOA is selected) ----------
  if (!selectedHoa) {
    return (
      <div className="space-y-4">
        <div className="bg-white rounded-2xl border border-slate-200 shadow-xs p-5 space-y-4">
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div>
              <h3 className="text-lg font-bold text-navy-900 flex items-center gap-2">
                <Landmark className="w-5 h-5 text-indigo-700" />
                Head-Wise HOA Report (Allotments &amp; Bills)
              </h3>
              <p className="text-xs text-slate-500 mt-0.5">
                Select any Head of Account below to open its complete Allotment &amp; Bill Ledger for{" "}
                <strong>{financialYear === "ALL" ? "All Financial Years" : `FY ${financialYear}`}</strong>{" "}
                with combined Excel (.xlsx) &amp; A4 PDF exports.
              </p>
            </div>
            <PdfStyleToggle value={pdfStyle} onChange={setPdfStyle} />
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <div className="relative">
              <Search className="w-4 h-4 text-slate-400 absolute left-3 top-2.5" />
              <input
                type="text"
                value={hoaPickerQuery}
                onChange={(e) => setHoaPickerQuery(e.target.value)}
                placeholder="Search Head of Account code or description..."
                className="w-full pl-9 pr-3 py-2 text-sm border border-slate-300 rounded-xl focus:outline-none focus:ring-2 focus:ring-indigo-500/30 focus:border-indigo-500"
              />
            </div>
            <select
              value={selectedHoa}
              onChange={(e) => setSelectedHoa(e.target.value)}
              className="w-full px-3 py-2 text-sm font-mono border border-slate-300 rounded-xl bg-white focus:outline-none focus:ring-2 focus:ring-indigo-500/30 focus:border-indigo-500"
            >
              <option value="">-- Select a Head of Account to open report --</option>
              {filteredHoaOptions.map((o) => (
                <option key={o.hoa} value={o.hoa}>
                  {o.hoa}
                  {o.description ? ` — ${o.description.slice(0, 48)}` : ""} ({o.allotmentCount} allot ·{" "}
                  {o.billCount} bill)
                </option>
              ))}
            </select>
          </div>
        </div>

        {/* Clickable HOA cards */}
        <div className="bg-white rounded-2xl border border-slate-200 shadow-xs overflow-hidden">
          <div className="px-4 py-2.5 bg-slate-50 border-b border-slate-200 flex items-center justify-between text-xs text-slate-600 font-semibold">
            <span>
              {loading
                ? "Loading Heads of Account..."
                : `${filteredHoaOptions.length} Head(s) of Account available — click any row to open report`}
            </span>
          </div>
          {loading ? (
            <div className="p-8 text-center text-sm text-slate-500">Loading HOAs, allotments &amp; bills...</div>
          ) : filteredHoaOptions.length === 0 ? (
            <div className="p-8 text-center text-sm text-slate-500">
              No Heads of Account match &ldquo;{hoaPickerQuery}&rdquo;.
            </div>
          ) : (
            <div className="max-h-[60vh] overflow-y-auto divide-y divide-slate-100">
              {filteredHoaOptions.map((o) => {
                const hasActivity = o.allotmentCount > 0 || o.billCount > 0;
                return (
                  <button
                    key={o.hoa}
                    type="button"
                    onClick={() => setSelectedHoa(o.hoa)}
                    className="w-full px-4 py-3 text-left hover:bg-indigo-50/60 transition-colors flex flex-wrap items-center justify-between gap-3"
                  >
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="font-mono font-bold text-sm text-navy-900">{o.hoa}</span>
                        {!hasActivity && (
                          <span className="px-1.5 py-0.5 rounded bg-slate-100 text-slate-500 text-[10px] font-semibold">
                            No activity in FY
                          </span>
                        )}
                      </div>
                      {o.description && (
                        <div className="text-xs text-slate-500 truncate mt-0.5">{o.description}</div>
                      )}
                    </div>
                    <div className="flex flex-wrap items-center gap-4 text-xs font-mono">
                      <div className="text-right">
                        <div className="text-[10px] text-slate-400 font-sans uppercase">
                          Allotments ({o.allotmentCount})
                        </div>
                        <div className="font-semibold text-slate-800">{formatINR(o.netAllotted)}</div>
                      </div>
                      <div className="text-right">
                        <div className="text-[10px] text-slate-400 font-sans uppercase">
                          Bills ({o.billCount})
                        </div>
                        <div className="font-semibold text-indigo-700">{formatINR(o.grossBilled)}</div>
                      </div>
                      <div className="text-right min-w-[100px]">
                        <div className="text-[10px] text-slate-400 font-sans uppercase">Balance</div>
                        <div
                          className={`font-bold ${
                            o.remaining < 0 ? "text-rose-700" : "text-emerald-700"
                          }`}
                        >
                          {formatINR(o.remaining)}
                        </div>
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </div>
      </div>
    );
  }

  // ---------- Opened Head-Wise Ledger View ----------
  return (
    <div className="space-y-4">
      {/* Header Banner */}
      <div className="rounded-2xl bg-gradient-to-r from-navy-900 via-indigo-900 to-teal-900 text-white p-5 shadow-sm space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="space-y-1 min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-[10px] font-bold uppercase tracking-wider px-2 py-0.5 rounded-full bg-white/15 border border-white/25 text-teal-200">
                Head-Wise Ledger · {financialYear === "ALL" ? "All FYs" : `FY ${financialYear}`}
              </span>
              {(isAllotFiltered || isBillFiltered) && (
                <span className="text-[10px] font-bold uppercase tracking-wider px-2 py-0.5 rounded-full bg-amber-400/90 text-slate-950">
                  Filtered Export Active
                </span>
              )}
            </div>
            <h3 className="text-lg md:text-xl font-mono font-bold tracking-tight break-all">
              {selectedHoa}
            </h3>
            {activeHoaMeta?.description && (
              <p className="text-xs text-slate-200">{activeHoaMeta.description}</p>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <PdfStyleToggle value={pdfStyle} onChange={setPdfStyle} darkBg />
            <button
              type="button"
              disabled={exporting !== null}
              onClick={() => void handleExportExcel()}
              className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-semibold bg-emerald-500 hover:bg-emerald-600 text-white rounded-lg shadow-xs disabled:opacity-50"
            >
              <FileSpreadsheet className="w-4 h-4" />
              {exporting === "excel" ? "Exporting..." : "Export Excel (.xlsx)"}
            </button>
            <button
              type="button"
              disabled={exporting !== null}
              onClick={() => void handleExportPdf()}
              className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-semibold bg-rose-500 hover:bg-rose-600 text-white rounded-lg shadow-xs disabled:opacity-50"
            >
              <FileText className="w-4 h-4" />
              {exporting === "pdf" ? "Exporting..." : "Export PDF (A4)"}
            </button>
            <button
              type="button"
              onClick={() => setSelectedHoa("")}
              className="inline-flex items-center gap-1 px-3 py-2 text-xs font-semibold bg-white/15 hover:bg-white/25 border border-white/25 rounded-lg"
            >
              <ArrowLeftRight className="w-3.5 h-3.5" />
              Change HOA
            </button>
          </div>
        </div>

        {/* Inline quick HOA switcher */}
        <div className="flex flex-wrap items-center gap-2 pt-2 border-t border-white/15">
          <span className="text-[11px] text-slate-200 font-semibold">Switch HOA:</span>
          <select
            value={selectedHoa}
            onChange={(e) => setSelectedHoa(e.target.value)}
            className="text-xs font-mono bg-white text-slate-900 px-2.5 py-1.5 rounded-lg border border-white/30 max-w-full sm:max-w-md"
          >
            {hoaOptions.map((o) => (
              <option key={o.hoa} value={o.hoa}>
                {o.hoa} ({o.allotmentCount} allot · {o.billCount} bill)
              </option>
            ))}
          </select>
          <div className="ml-auto inline-flex rounded-lg bg-white/10 border border-white/20 p-0.5 text-[11px] font-semibold">
            {(
              [
                ["both", "Both Tables"],
                ["allotments", `Allotments (${hoaAllotments.length})`],
                ["bills", `Bills (${hoaBills.length})`],
              ] as const
            ).map(([m, lbl]) => (
              <button
                key={m}
                type="button"
                onClick={() => setViewMode(m)}
                className={`px-2.5 py-1 rounded-md transition-colors ${
                  viewMode === m ? "bg-white text-navy-900" : "text-white/85 hover:text-white"
                }`}
              >
                {lbl}
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* KPI Strip */}
      <div className="grid grid-cols-2 lg:grid-cols-5 gap-3">
        <div className="bg-white rounded-xl border border-indigo-200 p-3.5 shadow-2xs">
          <div className="text-[10px] font-bold uppercase text-indigo-700 flex items-center gap-1">
            <Wallet className="w-3.5 h-3.5" />
            Net Allotted
          </div>
          <div className="text-lg font-mono font-bold text-slate-900 mt-1">
            {formatINR(kpi.netAllotted)}
          </div>
          <div className="text-[11px] text-slate-500">{kpi.allotmentCount} allotment order(s)</div>
        </div>
        <div className="bg-white rounded-xl border border-sky-200 p-3.5 shadow-2xs">
          <div className="text-[10px] font-bold uppercase text-sky-700 flex items-center gap-1">
            <Receipt className="w-3.5 h-3.5" />
            Gross Expenditure
          </div>
          <div className="text-lg font-mono font-bold text-sky-900 mt-1">
            {formatINR(kpi.grossBilled)}
          </div>
          <div className="text-[11px] text-slate-500">
            {kpi.billCount} active bill(s)
          </div>
        </div>
        <div
          className={`rounded-xl border p-3.5 shadow-2xs ${
            kpi.closingBalance < 0
              ? "bg-rose-50 border-rose-300"
              : "bg-emerald-50/70 border-emerald-200"
          }`}
        >
          <div
            className={`text-[10px] font-bold uppercase ${
              kpi.closingBalance < 0 ? "text-rose-700" : "text-emerald-800"
            }`}
          >
            Closing / Unspent
          </div>
          <div
            className={`text-lg font-mono font-bold mt-1 ${
              kpi.closingBalance < 0 ? "text-rose-800" : "text-emerald-800"
            }`}
          >
            {formatINR(kpi.closingBalance)}
          </div>
          <div className="text-[11px] text-slate-600">
            {kpi.closingBalance < 0 ? "Overdraft warning" : "Available balance"}
          </div>
        </div>
        <div className="bg-white rounded-xl border border-amber-200 p-3.5 shadow-2xs">
          <div className="text-[10px] font-bold uppercase text-amber-800">Utilization</div>
          <div className="text-lg font-mono font-bold text-amber-900 mt-1">
            {kpi.utilPct.toFixed(1)}%
          </div>
          <div className="w-full h-1.5 bg-slate-100 rounded-full mt-1.5 overflow-hidden">
            <div
              className={`h-full rounded-full ${
                kpi.utilPct > 100
                  ? "bg-rose-500"
                  : kpi.utilPct >= 80
                  ? "bg-emerald-500"
                  : "bg-amber-500"
              }`}
              style={{ width: `${Math.min(100, Math.max(0, kpi.utilPct))}%` }}
            />
          </div>
        </div>
        <div className="bg-white rounded-xl border border-violet-200 p-3.5 shadow-2xs">
          <div className="text-[10px] font-bold uppercase text-violet-700 flex items-center gap-1">
            <Download className="w-3.5 h-3.5" />
            Deductions &amp; Net
          </div>
          <div className="text-lg font-mono font-bold text-violet-900 mt-1">
            {formatINR(kpi.totalDed)}
          </div>
          <div className="text-[11px] text-slate-500">Net Paid: {formatINR(kpi.netPayable)}</div>
        </div>
      </div>

      {/* SECTION 1: ALLOTMENTS */}
      {(viewMode === "both" || viewMode === "allotments") && (
        <div className="bg-white rounded-2xl border border-slate-200 shadow-xs overflow-hidden">
          <div className="px-4 py-3 bg-indigo-50/70 border-b border-indigo-200 flex flex-wrap items-center justify-between gap-3">
            <div>
              <h4 className="text-sm font-bold text-navy-900 flex items-center gap-2">
                <Wallet className="w-4 h-4 text-indigo-700" />
                1. Allotments Received ({filteredAllotments.length})
              </h4>
              <p className="text-[11px] text-slate-600">
                Net Allotted: <strong className="font-mono">{formatINR(allotTotals.net)}</strong> ·
                Billed: <strong className="font-mono">{formatINR(allotTotals.billed)}</strong> ·
                Remaining: <strong className="font-mono">{formatINR(allotTotals.remaining)}</strong>
              </p>
            </div>
            <div className="flex items-center gap-2">
              <div className="relative">
                <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-2" />
                <input
                  type="text"
                  value={aSearch}
                  onChange={(e) => {
                    setASearch(e.target.value);
                    setAPage(1);
                  }}
                  placeholder="Search allotments..."
                  className="pl-8 pr-7 py-1.5 text-xs bg-white border border-slate-300 rounded-lg"
                />
                {aSearch && (
                  <button
                    type="button"
                    onClick={() => setASearch("")}
                    className="absolute right-2 top-2 text-slate-400 hover:text-slate-700"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                )}
              </div>
            </div>
          </div>

          <div className="px-4 py-2 border-b border-slate-100 bg-slate-50/50">
            <MultiSortBar
              columns={allotSortColumns}
              rules={aSortRules}
              onChange={(r) => {
                setASortRules(r);
                setAPage(1);
              }}
            />
          </div>

          <div className="overflow-x-auto">
            <table className="w-full text-xs">
              <thead className="bg-slate-50 border-b text-slate-600 uppercase">
                <tr>
                  <th className="py-2 px-3 text-left">Allotment ID</th>
                  <th className="py-2 px-2 text-center">Type</th>
                  <th className="py-2 px-2 text-center">Date</th>
                  <th className="py-2 px-3 text-left">Memo No</th>
                  <th className="py-2 px-3 text-left">Agency</th>
                  <th className="py-2 px-3 text-right">Allotted</th>
                  <th className="py-2 px-3 text-right">Withdrawal</th>
                  <th className="py-2 px-3 text-right">Net Allotted</th>
                  <th className="py-2 px-3 text-right">Billed</th>
                  <th className="py-2 px-3 text-right">Remaining</th>
                  <th className="py-2 px-3 text-left">Remarks</th>
                </tr>
                <tr className="bg-white border-b">
                  <th className="py-1 px-2">
                    <ColumnFilterInput value={aCols.id} onChange={(v) => { setACols((c) => ({ ...c, id: v })); setAPage(1); }} placeholder="ID..." />
                  </th>
                  <th className="py-1 px-1.5">
                    <ColumnFilterInput value={aCols.type} onChange={(v) => { setACols((c) => ({ ...c, type: v })); setAPage(1); }} placeholder="Type..." />
                  </th>
                  <th className="py-1 px-1.5">
                    <ColumnFilterInput value={aCols.date} onChange={(v) => { setACols((c) => ({ ...c, date: v })); setAPage(1); }} placeholder="Date..." />
                  </th>
                  <th className="py-1 px-2">
                    <ColumnFilterInput value={aCols.memo} onChange={(v) => { setACols((c) => ({ ...c, memo: v })); setAPage(1); }} placeholder="Memo..." />
                  </th>
                  <th className="py-1 px-2">
                    <ColumnFilterInput value={aCols.agency} onChange={(v) => { setACols((c) => ({ ...c, agency: v })); setAPage(1); }} placeholder="Agency..." />
                  </th>
                  <th colSpan={5} />
                  <th className="py-1 px-2">
                    <ColumnFilterInput value={aCols.remarks} onChange={(v) => { setACols((c) => ({ ...c, remarks: v })); setAPage(1); }} placeholder="Remarks..." />
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {aPaged.visibleRows.length === 0 ? (
                  <tr>
                    <td colSpan={11} className="py-8 text-center text-slate-500">
                      No allotments found for this Head of Account in {financialYear}.
                    </td>
                  </tr>
                ) : (
                  aPaged.visibleRows.map((a) => {
                    const net = a.net_allotted ?? a.allotted_amount - (a.withdrawal || 0);
                    const rem = a.remaining_balance ?? net - (a.total_billed || 0);
                    return (
                      <tr key={a.allotment_key} className="hover:bg-slate-50">
                        <td className="py-2 px-3 font-mono font-bold text-navy-900">
                          {a.wbifms_allotment_id}
                        </td>
                        <td className="py-2 px-2 text-center">
                          <span
                            className={`px-1.5 py-0.5 rounded text-[10px] font-bold ${
                              a.allotment_type === "WBJIT"
                                ? "bg-indigo-100 text-indigo-800"
                                : "bg-teal-100 text-teal-800"
                            }`}
                          >
                            {a.allotment_type}
                          </span>
                        </td>
                        <td className="py-2 px-2 text-center font-mono text-slate-600">
                          {formatDateDDMMYYYY(a.allotment_date)}
                        </td>
                        <td className="py-2 px-3 font-mono text-slate-700">{a.memo_no || "—"}</td>
                        <td className="py-2 px-3 text-slate-700">{a.agency_name || "—"}</td>
                        <td className="py-2 px-3 text-right font-mono">{formatINR(a.allotted_amount)}</td>
                        <td className="py-2 px-3 text-right font-mono text-amber-700">
                          {a.withdrawal ? formatINR(a.withdrawal) : "—"}
                        </td>
                        <td className="py-2 px-3 text-right font-mono font-semibold text-navy-900">
                          {formatINR(net)}
                        </td>
                        <td className="py-2 px-3 text-right font-mono text-indigo-700">
                          {formatINR(a.total_billed || 0)}
                        </td>
                        <td
                          className={`py-2 px-3 text-right font-mono font-bold ${
                            rem < 0 ? "text-rose-700" : "text-emerald-700"
                          }`}
                        >
                          {formatINR(rem)}
                        </td>
                        <td className="py-2 px-3 text-slate-600 max-w-[260px] truncate" title={a.remarks}>
                          {a.remarks || "—"}
                        </td>
                      </tr>
                    );
                  })
                )}
              </tbody>
              {filteredAllotments.length > 0 && (
                <tfoot className="bg-slate-100 font-bold text-navy-900 border-t-2 border-slate-300">
                  <tr>
                    <td className="py-2 px-3" colSpan={5}>
                      TOTAL ({filteredAllotments.length} Allotment(s))
                    </td>
                    <td className="py-2 px-3 text-right font-mono">{formatINR(allotTotals.allotted)}</td>
                    <td className="py-2 px-3 text-right font-mono">{formatINR(allotTotals.withdrawal)}</td>
                    <td className="py-2 px-3 text-right font-mono">{formatINR(allotTotals.net)}</td>
                    <td className="py-2 px-3 text-right font-mono">{formatINR(allotTotals.billed)}</td>
                    <td className="py-2 px-3 text-right font-mono">{formatINR(allotTotals.remaining)}</td>
                    <td />
                  </tr>
                </tfoot>
              )}
            </table>
          </div>
          <TablePagination
            totalRows={filteredAllotments.length}
            page={aPage}
            pageSize={aPageSize}
            onPageChange={setAPage}
            onPageSizeChange={setAPageSize}
            activeFilterCount={Object.values(aCols).filter(Boolean).length + (aSearch ? 1 : 0)}
            onClearFilters={() => {
              setASearch("");
              setACols({ id: "", type: "", agency: "", memo: "", date: "", remarks: "" });
              setAPage(1);
            }}
          />
        </div>
      )}

      {/* SECTION 2: BILLS */}
      {(viewMode === "both" || viewMode === "bills") && (
        <div className="bg-white rounded-2xl border border-slate-200 shadow-xs overflow-hidden">
          <div className="px-4 py-3 bg-emerald-50/70 border-b border-emerald-200 flex flex-wrap items-center justify-between gap-3">
            <div>
              <h4 className="text-sm font-bold text-navy-900 flex items-center gap-2">
                <Receipt className="w-4 h-4 text-emerald-700" />
                2. Bills Drawn ({billTotals.count} active bills)
              </h4>
              <p className="text-[11px] text-slate-600">
                Active Gross: <strong className="font-mono">{formatINR(billTotals.gross)}</strong> ·
                Deductions: <strong className="font-mono">{formatINR(billTotals.ded)}</strong> ·
                Net Payable: <strong className="font-mono">{formatINR(billTotals.net)}</strong>
              </p>
            </div>
            <div className="relative">
              <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-2" />
              <input
                type="text"
                value={bSearch}
                onChange={(e) => {
                  setBSearch(e.target.value);
                  setBPage(1);
                }}
                placeholder="Search bills, TV no, purpose..."
                className="pl-8 pr-7 py-1.5 text-xs bg-white border border-slate-300 rounded-lg"
              />
              {bSearch && (
                <button
                  type="button"
                  onClick={() => setBSearch("")}
                  className="absolute right-2 top-2 text-slate-400 hover:text-slate-700"
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              )}
            </div>
          </div>

          <div className="px-4 py-2 border-b border-slate-100 bg-slate-50/50">
            <MultiSortBar
              columns={billSortColumns}
              rules={bSortRules}
              onChange={(r) => {
                setBSortRules(r);
                setBPage(1);
              }}
            />
          </div>

          <div className="overflow-x-auto">
            <table className="w-full text-xs">
              <thead className="bg-slate-50 border-b text-slate-600 uppercase">
                <tr>
                  <th className="py-2 px-3 text-left">Bill No</th>
                  <th className="py-2 px-2 text-center">Date</th>
                  <th className="py-2 px-2 text-center">Type</th>
                  {hasVbgramgBills && <th className="py-2 px-2 text-left">GP Name</th>}
                  {hasVbgramgBills && <th className="py-2 px-2 text-left">FTO No(s)</th>}
                  <th className="py-2 px-3 text-left">Purpose</th>
                  <th className="py-2 px-2 text-center">Status</th>
                  <th className="py-2 px-2 text-right">Gross</th>
                  <th className="py-2 px-2 text-right">IT</th>
                  <th className="py-2 px-2 text-right">CESS</th>
                  <th className="py-2 px-2 text-right">CGST</th>
                  <th className="py-2 px-2 text-right">SGST</th>
                  <th className="py-2 px-2 text-right">SD</th>
                  <th className="py-2 px-2 text-right">By Trf</th>
                  <th className="py-2 px-3 text-right">Net</th>
                  <th className="py-2 px-2 text-left">TV No / Date</th>
                </tr>
                <tr className="bg-white border-b">
                  <th className="py-1 px-2">
                    <ColumnFilterInput value={bCols.billNo} onChange={(v) => { setBCols((c) => ({ ...c, billNo: v })); setBPage(1); }} placeholder="Bill..." />
                  </th>
                  <th className="py-1 px-1.5">
                    <ColumnFilterInput value={bCols.billDate} onChange={(v) => { setBCols((c) => ({ ...c, billDate: v })); setBPage(1); }} placeholder="Date..." />
                  </th>
                  <th className="py-1 px-1.5">
                    <ColumnFilterInput value={bCols.type} onChange={(v) => { setBCols((c) => ({ ...c, type: v })); setBPage(1); }} placeholder="Type..." />
                  </th>
                  {hasVbgramgBills && (
                    <th className="py-1 px-1.5">
                      <ColumnFilterInput value={bCols.gp} onChange={(v) => { setBCols((c) => ({ ...c, gp: v })); setBPage(1); }} placeholder="GP..." />
                    </th>
                  )}
                  {hasVbgramgBills && (
                    <th className="py-1 px-1.5">
                      <ColumnFilterInput value={bCols.fto} onChange={(v) => { setBCols((c) => ({ ...c, fto: v })); setBPage(1); }} placeholder="FTO..." />
                    </th>
                  )}
                  <th className="py-1 px-2">
                    <ColumnFilterInput value={bCols.purpose} onChange={(v) => { setBCols((c) => ({ ...c, purpose: v })); setBPage(1); }} placeholder="Purpose..." />
                  </th>
                  <th className="py-1 px-1.5">
                    <ColumnFilterInput value={bCols.status} onChange={(v) => { setBCols((c) => ({ ...c, status: v })); setBPage(1); }} placeholder="Status..." />
                  </th>
                  <th colSpan={9} />
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {bPaged.visibleRows.length === 0 ? (
                  <tr>
                    <td colSpan={hasVbgramgBills ? 16 : 14} className="py-8 text-center text-slate-500">
                      No bills found for this Head of Account in {financialYear}.
                    </td>
                  </tr>
                ) : (
                  bPaged.visibleRows.map((b) => {
                    return (
                      <tr key={b.bill_id} className="hover:bg-slate-50">
                        <td className="py-2 px-3 font-mono font-bold text-navy-900">
                          {b.bill_no}
                        </td>
                        <td className="py-2 px-2 text-center font-mono text-slate-600">
                          {formatDateDDMMYYYY(b.bill_date)}
                        </td>
                        <td className="py-2 px-2 text-center">
                          <span className="px-1.5 py-0.5 rounded bg-slate-100 text-slate-700 text-[10px] font-semibold">
                            {b.bill_type}
                          </span>
                        </td>
                        {hasVbgramgBills && <td className="py-2 px-2">{b.gp_name || "—"}</td>}
                        {hasVbgramgBills && (
                          <td className="py-2 px-2 font-mono text-[11px]">{b.fto_numbers_csv || "—"}</td>
                        )}
                        <td className="py-2 px-3 max-w-[260px] truncate" title={b.purpose_text}>
                          {b.purpose_text || "—"}
                        </td>
                        <td className="py-2 px-2 text-center">
                          <span
                            className={`px-1.5 py-0.5 rounded text-[10px] font-bold inline-block ${
                              (b.bill_status || "").toLowerCase() === "passed"
                                ? "bg-emerald-100 text-emerald-800"
                                : "bg-sky-100 text-sky-800"
                            }`}
                          >
                            {b.bill_status || "Prepared"}
                          </span>
                        </td>
                        <td className="py-2 px-2 text-right font-mono font-semibold">
                          {formatINR(b.total_amount || 0)}
                        </td>
                        <td className="py-2 px-2 text-right font-mono">{b.it_deduction ? fmtNum(b.it_deduction) : "—"}</td>
                        <td className="py-2 px-2 text-right font-mono">{b.cess_deduction ? fmtNum(b.cess_deduction) : "—"}</td>
                        <td className="py-2 px-2 text-right font-mono">{b.cgst_deduction ? fmtNum(b.cgst_deduction) : "—"}</td>
                        <td className="py-2 px-2 text-right font-mono">{b.sgst_deduction ? fmtNum(b.sgst_deduction) : "—"}</td>
                        <td className="py-2 px-2 text-right font-mono">{b.sd_deduction ? fmtNum(b.sd_deduction) : "—"}</td>
                        <td className="py-2 px-2 text-right font-mono">{b.by_transfer ? fmtNum(b.by_transfer) : "—"}</td>
                        <td className="py-2 px-3 text-right font-mono font-bold text-emerald-800">
                          {formatINR(b.net_amount || 0)}
                        </td>
                        <td className="py-2 px-2 font-mono text-[11px] text-slate-600">
                          {[b.tv_no, b.tv_date ? formatDateDDMMYYYY(b.tv_date) : ""]
                            .filter(Boolean)
                            .join(" / ") || "—"}
                        </td>
                      </tr>
                    );
                  })
                )}
              </tbody>
              {filteredBills.length > 0 && (
                <tfoot className="bg-slate-100 font-bold text-navy-900 border-t-2 border-slate-300">
                  <tr>
                    <td className="py-2 px-3" colSpan={hasVbgramgBills ? 7 : 5}>
                      TOTAL ACTIVE ({billTotals.count} Bills)
                    </td>
                    <td className="py-2 px-2 text-right font-mono">{formatINR(billTotals.gross)}</td>
                    <td className="py-2 px-2 text-right font-mono">{fmtNum(billTotals.it)}</td>
                    <td className="py-2 px-2 text-right font-mono">{fmtNum(billTotals.cess)}</td>
                    <td className="py-2 px-2 text-right font-mono">{fmtNum(billTotals.cgst)}</td>
                    <td className="py-2 px-2 text-right font-mono">{fmtNum(billTotals.sgst)}</td>
                    <td className="py-2 px-2 text-right font-mono">{fmtNum(billTotals.sd)}</td>
                    <td className="py-2 px-2 text-right font-mono">{fmtNum(billTotals.bt)}</td>
                    <td className="py-2 px-3 text-right font-mono">{formatINR(billTotals.net)}</td>
                    <td />
                  </tr>
                </tfoot>
              )}
            </table>
          </div>
          <TablePagination
            totalRows={filteredBills.length}
            page={bPage}
            pageSize={bPageSize}
            onPageChange={setBPage}
            onPageSizeChange={setBPageSize}
            activeFilterCount={Object.values(bCols).filter(Boolean).length + (bSearch ? 1 : 0)}
            onClearFilters={() => {
              setBSearch("");
              setBCols({ billNo: "", billDate: "", type: "", purpose: "", status: "", gp: "", fto: "" });
              setBPage(1);
            }}
          />
        </div>
      )}
    </div>
  );
};
