import React, { useEffect, useMemo, useState } from "react";
import {
  ArrowLeft,
  Clock,
  ExternalLink,
  FileCheck2,
  FileSpreadsheet,
  FileText,
  Landmark,
  Search,
  ShieldCheck,
  TableProperties,
  Users,
} from "lucide-react";
import { api } from "../api/client";
import type {
  BillDeductionsReportRow,
  EmdBeneficiaryReportRow,
  PbaBeneficiaryReportRow,
  WbjitMgnregaBillRow,
  WbjitMgnregaGpRow,
  WbjitMgnregaHeadRow,
  WbjitMgnregaReport,
} from "../types/wbifms";
import { formatDateDDMMYYYY, formatINR } from "../utils/format";
import {
  ColumnFilterInput,
  matchesColumnFilter,
  MultiSortBar,
  PageSizeOption,
  paginateRows,
  type SortColumnOption,
  type SortRule,
  sortRowsMultiLayer,
  TablePagination,
} from "./TableControls";
import {
  VbgramgGpAllotmentReportView,
  VbgramgGpStatusReportView,
} from "./VbgramgGpReports";
import { VbgramgPendingAgingReportView } from "./VbgramgPendingAgingReport";
import { HoaNoExpenditureReportView } from "./HoaNoExpenditureReport";
import { ChallanTrackerReport } from "./ChallanTrackerReport";
import { SurrenderPlanningReport } from "./SurrenderPlanningReport";
import { SdLedgerReport } from "./SdLedgerReport";
import { HeadWiseHoaReportView } from "./HeadWiseHoaReport";
import { buildAppTabUrl } from "../App";

interface ReportsViewProps {
  financialYear: string;
  initialReportId?: string | null;
  onReportChange?: (id: string | null) => void;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}

type ReportTab =
  | "emd"
  | "pba"
  | "deductions"
  | "mgnrega"
  | "vbgramg-gp-allotment"
  | "vbgramg-gp-status"
  | "vbgramg-pending-aging"
  | "hoa-no-exp"
  | "challan-quarterly"
  | "surrender-planning"
  | "sd-ledger"
  | "hoa-head-ledger";

const VALID_REPORT_TABS: ReportTab[] = [
  "emd",
  "pba",
  "deductions",
  "mgnrega",
  "vbgramg-gp-allotment",
  "vbgramg-gp-status",
  "vbgramg-pending-aging",
  "hoa-no-exp",
  "challan-quarterly",
  "surrender-planning",
  "sd-ledger",
  "hoa-head-ledger",
];

function fmtNum(v: number): string {
  return new Intl.NumberFormat("en-IN", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(Number.isFinite(v) ? v : 0);
}

export const ReportsView: React.FC<ReportsViewProps> = ({
  financialYear,
  initialReportId,
  onReportChange,
  onNotify,
}) => {
  const initialTab =
    initialReportId && VALID_REPORT_TABS.includes(initialReportId as ReportTab)
      ? (initialReportId as ReportTab)
      : null;

  const [tab, setTab] = useState<ReportTab | null>(initialTab);
  const [search, setSearch] = useState("");
  const [loading, setLoading] = useState(false);

  const [emdRows, setEmdRows] = useState<EmdBeneficiaryReportRow[]>([]);
  const [pbaRows, setPbaRows] = useState<PbaBeneficiaryReportRow[]>([]);
  const [deductionRows, setDeductionRows] = useState<BillDeductionsReportRow[]>([]);
  const [mgnReport, setMgnReport] = useState<WbjitMgnregaReport | null>(null);
  const [mgnSubView, setMgnSubView] = useState<"gp" | "head" | "bills">("gp");
  const [mgnHoaFilter, setMgnHoaFilter] = useState<string>("ALL");

  // Multi-layer sort rules (reset on tab switch)
  const [sortRules, setSortRules] = useState<SortRule[]>([]);

  // Pagination (default 50 rows/page, toggleable to 100 or All)
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<PageSizeOption>(50);

  const selectTab = (next: ReportTab | null) => {
    setTab(next);
    setSortRules([]);
    setPage(1);
    onReportChange?.(next);
  };

  useEffect(() => {
    if (initialReportId && VALID_REPORT_TABS.includes(initialReportId as ReportTab)) {
      setTab(initialReportId as ReportTab);
    }
  }, [initialReportId]);

  // Column filters per report tab
  const [emdCols, setEmdCols] = useState({
    bill: "",
    sanction: "",
    hoa: "",
    agency: "",
    grn: "",
    challan: "",
    amount: "",
  });
  const [pbaCols, setPbaCols] = useState({
    bill: "",
    sanction: "",
    hoa: "",
    beneficiary: "",
    purpose: "",
    amount: "",
  });
  const [dedCols, setDedCols] = useState({
    bill: "",
    type: "",
    sanctionHoa: "",
    gross: "",
    it: "",
    cess: "",
    cgst: "",
    sgst: "",
    sd: "",
    net: "",
  });
  const [mgnGpCols, setMgnGpCols] = useState({
    hoa: "",
    gp: "",
    agency: "",
    allots: "",
    netAllotted: "",
    bills: "",
    billed: "",
    avail: "",
  });
  const [mgnHeadCols, setMgnHeadCols] = useState({
    hoa: "",
    gps: "",
    allots: "",
    netAllotted: "",
    bills: "",
    billed: "",
    avail: "",
  });
  const [mgnBillCols, setMgnBillCols] = useState({
    bill: "",
    hoa: "",
    gp: "",
    desc: "",
    match: "",
    amount: "",
  });

  useEffect(() => {
    if (
      !tab ||
      tab === "vbgramg-gp-allotment" ||
      tab === "vbgramg-gp-status" ||
      tab === "vbgramg-pending-aging" ||
      tab === "hoa-no-exp" ||
      tab === "challan-quarterly" ||
      tab === "surrender-planning" ||
      tab === "sd-ledger" ||
      tab === "hoa-head-ledger"
    ) {
      return;
    }
    let cancelled = false;
    setLoading(true);
    setPage(1);
    const loadActive = async () => {
      try {
        if (tab === "emd") {
          const rows = await api.getEmdBeneficiariesReport(financialYear);
          if (!cancelled) setEmdRows(rows);
        } else if (tab === "pba") {
          const rows = await api.getPbaBeneficiariesReport(financialYear);
          if (!cancelled) setPbaRows(rows);
        } else if (tab === "deductions") {
          const rows = await api.getBillDeductionsReport(financialYear);
          if (!cancelled) setDeductionRows(rows);
        } else if (tab === "mgnrega") {
          const rep = await api.getWbjitMgnregaReport(financialYear);
          if (!cancelled) setMgnReport(rep);
        }
      } catch (err) {
        if (!cancelled) onNotify(`Failed loading report: ${String(err)}`, "error");
      } finally {
        if (!cancelled) setLoading(false);
      }
    };
    void loadActive();
    return () => {
      cancelled = true;
    };
  }, [financialYear, tab]);

  // Filtering runs over the ENTIRE database dataset returned for the FY
  const filteredEmd = useMemo(() => {
    const q = search.trim().toLowerCase();
    return emdRows.filter((r) => {
      const globalMatch =
        !q ||
        r.bill_no.toLowerCase().includes(q) ||
        r.beneficiary_name.toLowerCase().includes(q) ||
        r.grn_number.toLowerCase().includes(q) ||
        r.challan_no.toLowerCase().includes(q) ||
        r.hoa_accounting.toLowerCase().includes(q);
      return (
        globalMatch &&
        matchesColumnFilter(`${r.bill_no} ${r.bill_date}`, emdCols.bill) &&
        matchesColumnFilter(`${r.sanction_order_no} ${r.sanction_date}`, emdCols.sanction) &&
        matchesColumnFilter(r.hoa_accounting, emdCols.hoa) &&
        matchesColumnFilter(r.beneficiary_name, emdCols.agency) &&
        matchesColumnFilter(r.grn_number, emdCols.grn) &&
        matchesColumnFilter(`${r.challan_no} ${r.challan_date}`, emdCols.challan) &&
        matchesColumnFilter(r.amount, emdCols.amount)
      );
    });
  }, [emdRows, search, emdCols]);

  const emdTotal = useMemo(
    () => filteredEmd.reduce((s, r) => s + r.amount, 0),
    [filteredEmd]
  );

  const filteredPba = useMemo(() => {
    const q = search.trim().toLowerCase();
    return pbaRows.filter((r) => {
      const globalMatch =
        !q ||
        r.bill_no.toLowerCase().includes(q) ||
        r.beneficiary_name.toLowerCase().includes(q) ||
        r.sanction_order_no.toLowerCase().includes(q) ||
        r.hoa_accounting.toLowerCase().includes(q) ||
        r.purpose_text.toLowerCase().includes(q);
      return (
        globalMatch &&
        matchesColumnFilter(`${r.bill_no} ${r.bill_date}`, pbaCols.bill) &&
        matchesColumnFilter(`${r.sanction_order_no} ${r.sanction_date}`, pbaCols.sanction) &&
        matchesColumnFilter(r.hoa_accounting, pbaCols.hoa) &&
        matchesColumnFilter(r.beneficiary_name, pbaCols.beneficiary) &&
        matchesColumnFilter(r.purpose_text, pbaCols.purpose) &&
        matchesColumnFilter(r.amount, pbaCols.amount)
      );
    });
  }, [pbaRows, search, pbaCols]);

  const pbaTotal = useMemo(
    () => filteredPba.reduce((s, r) => s + r.amount, 0),
    [filteredPba]
  );

  const filteredDeductions = useMemo(() => {
    const q = search.trim().toLowerCase();
    return deductionRows.filter((r) => {
      const globalMatch =
        !q ||
        [
          r.bill_no,
          r.bill_type,
          r.sanction_order_no,
          r.hoa_accounting,
          r.purpose_text,
        ].some((value) => value.toLowerCase().includes(q));
      return (
        globalMatch &&
        matchesColumnFilter(`${r.bill_no} ${formatDateDDMMYYYY(r.bill_date)}`, dedCols.bill) &&
        matchesColumnFilter(r.bill_type, dedCols.type) &&
        matchesColumnFilter(`${r.sanction_order_no} ${r.hoa_accounting}`, dedCols.sanctionHoa) &&
        matchesColumnFilter(r.gross_amount, dedCols.gross) &&
        matchesColumnFilter(r.it_deduction, dedCols.it) &&
        matchesColumnFilter(r.cess_deduction, dedCols.cess) &&
        matchesColumnFilter(r.cgst_deduction, dedCols.cgst) &&
        matchesColumnFilter(r.sgst_deduction, dedCols.sgst) &&
        matchesColumnFilter(r.sd_deduction, dedCols.sd) &&
        matchesColumnFilter(r.net_amount, dedCols.net)
      );
    });
  }, [deductionRows, search, dedCols]);

  const deductionTotals = useMemo(
    () =>
      filteredDeductions.reduce(
        (totals, row) => ({
          gross: totals.gross + row.gross_amount,
          it: totals.it + row.it_deduction,
          cess: totals.cess + row.cess_deduction,
          cgst: totals.cgst + row.cgst_deduction,
          sgst: totals.sgst + row.sgst_deduction,
          sd: totals.sd + row.sd_deduction,
          net: totals.net + row.net_amount,
        }),
        { gross: 0, it: 0, cess: 0, cgst: 0, sgst: 0, sd: 0, net: 0 }
      ),
    [filteredDeductions]
  );

  const filteredMgnGp = useMemo(() => {
    if (!mgnReport) return [];
    const q = search.trim().toLowerCase();
    return mgnReport.gp_rows.filter((r) => {
      if (mgnHoaFilter !== "ALL" && r.hoa_accounting !== mgnHoaFilter) return false;
      const globalMatch =
        !q ||
        r.gp_name.toLowerCase().includes(q) ||
        r.hoa_accounting.toLowerCase().includes(q) ||
        r.agency_name.toLowerCase().includes(q);
      return (
        globalMatch &&
        matchesColumnFilter(r.hoa_accounting, mgnGpCols.hoa) &&
        matchesColumnFilter(r.gp_name, mgnGpCols.gp) &&
        matchesColumnFilter(r.agency_name, mgnGpCols.agency) &&
        matchesColumnFilter(r.allotment_count, mgnGpCols.allots) &&
        matchesColumnFilter(r.net_allotted, mgnGpCols.netAllotted) &&
        matchesColumnFilter(r.bill_count, mgnGpCols.bills) &&
        matchesColumnFilter(r.total_billed, mgnGpCols.billed) &&
        matchesColumnFilter(r.available_balance, mgnGpCols.avail)
      );
    });
  }, [mgnReport, mgnHoaFilter, search, mgnGpCols]);

  const filteredMgnHeads = useMemo(() => {
    if (!mgnReport) return [];
    const q = search.trim().toLowerCase();
    return mgnReport.head_rows.filter((h) => {
      if (mgnHoaFilter !== "ALL" && h.hoa_accounting !== mgnHoaFilter) return false;
      const globalMatch =
        !q ||
        h.hoa_accounting.toLowerCase().includes(q) ||
        h.hoa_description.toLowerCase().includes(q);
      return (
        globalMatch &&
        matchesColumnFilter(h.hoa_accounting, mgnHeadCols.hoa) &&
        matchesColumnFilter(h.gp_count, mgnHeadCols.gps) &&
        matchesColumnFilter(h.allotment_count, mgnHeadCols.allots) &&
        matchesColumnFilter(h.net_allotted, mgnHeadCols.netAllotted) &&
        matchesColumnFilter(h.bill_count, mgnHeadCols.bills) &&
        matchesColumnFilter(h.total_billed, mgnHeadCols.billed) &&
        matchesColumnFilter(h.available_balance, mgnHeadCols.avail)
      );
    });
  }, [mgnReport, mgnHoaFilter, search, mgnHeadCols]);

  const filteredMgnBills = useMemo(() => {
    if (!mgnReport) return [];
    const q = search.trim().toLowerCase();
    return mgnReport.bill_rows.filter((r) => {
      if (mgnHoaFilter !== "ALL" && r.hoa_accounting !== mgnHoaFilter) return false;
      const globalMatch =
        !q ||
        r.bill_no.toLowerCase().includes(q) ||
        r.gp_name.toLowerCase().includes(q) ||
        r.hoa_accounting.toLowerCase().includes(q) ||
        r.description.toLowerCase().includes(q);
      return (
        globalMatch &&
        matchesColumnFilter(`${r.bill_no} ${r.bill_date}`, mgnBillCols.bill) &&
        matchesColumnFilter(r.hoa_accounting, mgnBillCols.hoa) &&
        matchesColumnFilter(r.gp_name, mgnBillCols.gp) &&
        matchesColumnFilter(r.description, mgnBillCols.desc) &&
        matchesColumnFilter(r.match_source, mgnBillCols.match) &&
        matchesColumnFilter(r.amount, mgnBillCols.amount)
      );
    });
  }, [mgnReport, mgnHoaFilter, search, mgnBillCols]);

  const emdSortCols: SortColumnOption<EmdBeneficiaryReportRow>[] = useMemo(
    () => [
      { key: "bill_no", label: "Bill No", type: "string", getValue: (r) => r.bill_no },
      { key: "bill_date", label: "Bill Date", type: "date", getValue: (r) => r.bill_date },
      { key: "agency", label: "Agency Name", type: "string", getValue: (r) => r.beneficiary_name },
      { key: "hoa", label: "HOA", type: "string", getValue: (r) => r.hoa_accounting },
      { key: "grn", label: "GRN Number", type: "string", getValue: (r) => r.grn_number },
      { key: "amount", label: "Amount", type: "number", getValue: (r) => r.amount },
    ],
    []
  );
  const pbaSortCols: SortColumnOption<PbaBeneficiaryReportRow>[] = useMemo(
    () => [
      { key: "bill_no", label: "Bill No", type: "string", getValue: (r) => r.bill_no },
      { key: "bill_date", label: "Bill Date", type: "date", getValue: (r) => r.bill_date },
      { key: "beneficiary", label: "Beneficiary", type: "string", getValue: (r) => r.beneficiary_name },
      { key: "hoa", label: "HOA", type: "string", getValue: (r) => r.hoa_accounting },
      { key: "amount", label: "Amount", type: "number", getValue: (r) => r.amount },
    ],
    []
  );
  const dedSortCols: SortColumnOption<BillDeductionsReportRow>[] = useMemo(
    () => [
      { key: "bill_no", label: "Bill No", type: "string", getValue: (r) => r.bill_no },
      { key: "bill_date", label: "Bill Date", type: "date", getValue: (r) => r.bill_date },
      { key: "type", label: "Bill Type", type: "string", getValue: (r) => r.bill_type },
      { key: "hoa", label: "HOA", type: "string", getValue: (r) => r.hoa_accounting },
      { key: "gross", label: "Gross", type: "number", getValue: (r) => r.gross_amount },
      { key: "net", label: "Net Payable", type: "number", getValue: (r) => r.net_amount },
    ],
    []
  );
  const mgnGpSortCols: SortColumnOption<WbjitMgnregaGpRow>[] = useMemo(
    () => [
      { key: "gp", label: "GP Name", type: "string", getValue: (r) => r.gp_name },
      { key: "hoa", label: "HOA", type: "string", getValue: (r) => r.hoa_accounting },
      { key: "net", label: "Net Allotted", type: "number", getValue: (r) => r.net_allotted },
      { key: "billed", label: "Billed", type: "number", getValue: (r) => r.total_billed },
      { key: "avail", label: "Available Bal", type: "number", getValue: (r) => r.available_balance },
    ],
    []
  );
  const mgnHeadSortCols: SortColumnOption<WbjitMgnregaHeadRow>[] = useMemo(
    () => [
      { key: "hoa", label: "HOA", type: "string", getValue: (r) => r.hoa_accounting },
      { key: "net", label: "Net Allotted", type: "number", getValue: (r) => r.net_allotted },
      { key: "billed", label: "Billed", type: "number", getValue: (r) => r.total_billed },
      { key: "avail", label: "Available Bal", type: "number", getValue: (r) => r.available_balance },
    ],
    []
  );
  const mgnBillSortCols: SortColumnOption<WbjitMgnregaBillRow>[] = useMemo(
    () => [
      { key: "gp", label: "GP Name", type: "string", getValue: (r) => r.gp_name },
      { key: "bill_no", label: "Bill No", type: "string", getValue: (r) => r.bill_no },
      { key: "bill_date", label: "Bill Date", type: "date", getValue: (r) => r.bill_date },
      { key: "hoa", label: "HOA", type: "string", getValue: (r) => r.hoa_accounting },
      { key: "amount", label: "Amount", type: "number", getValue: (r) => r.amount },
    ],
    []
  );

  const sortedEmd = useMemo(
    () => (tab === "emd" ? sortRowsMultiLayer(filteredEmd, sortRules, emdSortCols) : filteredEmd),
    [tab, filteredEmd, sortRules, emdSortCols]
  );
  const sortedPba = useMemo(
    () => (tab === "pba" ? sortRowsMultiLayer(filteredPba, sortRules, pbaSortCols) : filteredPba),
    [tab, filteredPba, sortRules, pbaSortCols]
  );
  const sortedDeductions = useMemo(
    () =>
      tab === "deductions"
        ? sortRowsMultiLayer(filteredDeductions, sortRules, dedSortCols)
        : filteredDeductions,
    [tab, filteredDeductions, sortRules, dedSortCols]
  );
  const sortedMgnGp = useMemo(
    () =>
      tab === "mgnrega" && mgnSubView === "gp"
        ? sortRowsMultiLayer(filteredMgnGp, sortRules, mgnGpSortCols)
        : filteredMgnGp,
    [tab, mgnSubView, filteredMgnGp, sortRules, mgnGpSortCols]
  );
  const sortedMgnHeads = useMemo(
    () =>
      tab === "mgnrega" && mgnSubView === "head"
        ? sortRowsMultiLayer(filteredMgnHeads, sortRules, mgnHeadSortCols)
        : filteredMgnHeads,
    [tab, mgnSubView, filteredMgnHeads, sortRules, mgnHeadSortCols]
  );
  const sortedMgnBills = useMemo(
    () =>
      tab === "mgnrega" && mgnSubView === "bills"
        ? sortRowsMultiLayer(filteredMgnBills, sortRules, mgnBillSortCols)
        : filteredMgnBills,
    [tab, mgnSubView, filteredMgnBills, sortRules, mgnBillSortCols]
  );

  const emdPaged = paginateRows(sortedEmd, page, pageSize);
  const pbaPaged = paginateRows(sortedPba, page, pageSize);
  const dedPaged = paginateRows(sortedDeductions, page, pageSize);
  const mgnGpPaged = paginateRows(sortedMgnGp, page, pageSize);
  const mgnHeadPaged = paginateRows(sortedMgnHeads, page, pageSize);
  const mgnBillPaged = paginateRows(sortedMgnBills, page, pageSize);

  const countActive = (obj: Record<string, string>) =>
    Object.values(obj).filter((v) => v.trim() !== "").length;

  const hasActiveFilters =
    search.trim() !== "" ||
    (tab === "emd" && countActive(emdCols) > 0) ||
    (tab === "pba" && countActive(pbaCols) > 0) ||
    (tab === "deductions" && countActive(dedCols) > 0) ||
    (tab === "mgnrega" &&
      (mgnHoaFilter !== "ALL" ||
        countActive(mgnGpCols) > 0 ||
        countActive(mgnHeadCols) > 0 ||
        countActive(mgnBillCols) > 0));

  const filteredRowCount =
    tab === "emd"
      ? filteredEmd.length
      : tab === "pba"
        ? filteredPba.length
        : tab === "deductions"
          ? filteredDeductions.length
          : filteredMgnGp.length;

  const handleExport = async () => {
    try {
      let saved = "";
      if (tab === "emd") {
        saved = await api.downloadEmdBeneficiariesExcel(financialYear);
      } else if (tab === "pba") {
        saved = await api.downloadPbaBeneficiariesExcel(financialYear);
      } else if (tab === "deductions") {
        saved = await api.downloadBillDeductionsExcel(financialYear);
      } else {
        saved = await api.downloadWbjitMgnregaExcel(financialYear);
      }
      onNotify(`Exported full report: ${saved}`, "success");
    } catch (err) {
      onNotify(`Excel export failed: ${String(err)}`, "error");
    }
  };

  const handleExportFiltered = async () => {
    try {
      let saved = "";
      if (tab === "emd") {
        saved = await api.downloadFilteredEmdBeneficiariesExcel(financialYear, sortedEmd);
      } else if (tab === "pba") {
        saved = await api.downloadFilteredPbaBeneficiariesExcel(financialYear, sortedPba);
      } else if (tab === "deductions") {
        saved = await api.downloadFilteredBillDeductionsExcel(
          financialYear,
          sortedDeductions
        );
      } else if (mgnReport) {
        const filteredReport: WbjitMgnregaReport = {
          financial_year: mgnReport.financial_year,
          gp_rows: sortedMgnGp,
          head_rows: sortedMgnHeads,
          bill_rows: sortedMgnBills,
          total_net_allotted: sortedMgnGp.reduce((s, r) => s + r.net_allotted, 0),
          total_billed: sortedMgnGp.reduce((s, r) => s + r.total_billed, 0),
          total_available_balance: sortedMgnGp.reduce(
            (s, r) => s + r.available_balance,
            0
          ),
        };
        saved = await api.downloadFilteredWbjitMgnregaExcel(filteredReport);
      }
      if (saved) {
        onNotify(`Exported filtered report: ${saved}`, "success");
      }
    } catch (err) {
      onNotify(`Filtered Excel export failed: ${String(err)}`, "error");
    }
  };

  const handleExportPdf = async (isFiltered: boolean) => {
    try {
      let saved = "";
      if (tab === "emd") {
        const rows = isFiltered ? sortedEmd : sortRowsMultiLayer(emdRows, sortRules, emdSortCols);
        saved = await api.downloadReportPdf({
          filename_prefix: `EMD_Beneficiaries_${financialYear}${isFiltered ? "_Filtered" : ""}`,
          title: "EMD Released Beneficiaries Report",
          subtitle: `Financial Year: ${financialYear} | Rows: ${rows.length}`,
          landscape: true,
          columns: [
            { label: "Sl.", align: "right", width: 0.4 },
            { label: "Bill No", align: "left", width: 1.0 },
            { label: "Bill Date", align: "center", width: 0.85 },
            { label: "Sanction No", align: "left", width: 0.9 },
            { label: "HOA", align: "left", width: 1.65 },
            { label: "Agency Name", align: "left", width: 1.8 },
            { label: "GRN Number", align: "left", width: 1.1 },
            { label: "Challan No & Date", align: "left", width: 1.2 },
            { label: "Amount (Rs.)", align: "right", width: 1.05 },
          ],
          rows: rows.map((r, i) => [
            String(i + 1),
            r.bill_no,
            r.bill_date,
            r.sanction_order_no || "-",
            r.hoa_accounting,
            r.beneficiary_name,
            r.grn_number || "-",
            `${r.challan_no || "-"} (${r.challan_date || "-"})`,
            fmtNum(r.amount),
          ]),
          totals: [
            "",
            "TOTAL",
            "",
            "",
            "",
            `${rows.length} entries`,
            "",
            "",
            fmtNum(rows.reduce((s, r) => s + r.amount, 0)),
          ],
        });
      } else if (tab === "pba") {
        const rows = isFiltered ? sortedPba : sortRowsMultiLayer(pbaRows, sortRules, pbaSortCols);
        saved = await api.downloadReportPdf({
          filename_prefix: `PBA_Beneficiaries_${financialYear}${isFiltered ? "_Filtered" : ""}`,
          title: "PBA Beneficiaries Report",
          subtitle: `Financial Year: ${financialYear} | Rows: ${rows.length}`,
          landscape: true,
          columns: [
            { label: "Sl.", align: "right", width: 0.4 },
            { label: "Bill No", align: "left", width: 1.0 },
            { label: "Bill Date", align: "center", width: 0.85 },
            { label: "Sanction No", align: "left", width: 0.9 },
            { label: "HOA", align: "left", width: 1.7 },
            { label: "Beneficiary Name", align: "left", width: 1.8 },
            { label: "Purpose", align: "left", width: 1.9 },
            { label: "Amount (Rs.)", align: "right", width: 1.05 },
          ],
          rows: rows.map((r, i) => [
            String(i + 1),
            r.bill_no,
            r.bill_date,
            r.sanction_order_no || "-",
            r.hoa_accounting,
            r.beneficiary_name,
            r.purpose_text || "-",
            fmtNum(r.amount),
          ]),
          totals: [
            "",
            "TOTAL",
            "",
            "",
            "",
            `${rows.length} beneficiaries`,
            "",
            fmtNum(rows.reduce((s, r) => s + r.amount, 0)),
          ],
        });
      } else if (tab === "deductions") {
        const rows = isFiltered
          ? sortedDeductions
          : sortRowsMultiLayer(deductionRows, sortRules, dedSortCols);
        saved = await api.downloadReportPdf({
          filename_prefix: `Bill_Deductions_${financialYear}${isFiltered ? "_Filtered" : ""}`,
          title: "Bill-Wise Deductions Report",
          subtitle: `Financial Year: ${financialYear} | Bills: ${rows.length}`,
          landscape: true,
          columns: [
            { label: "Sl.", align: "right", width: 0.38 },
            { label: "Bill No", align: "left", width: 0.95 },
            { label: "Date", align: "center", width: 0.8 },
            { label: "Type", align: "left", width: 0.85 },
            { label: "HOA", align: "left", width: 1.55 },
            { label: "Gross (Rs.)", align: "right", width: 0.95 },
            { label: "IT", align: "right", width: 0.75 },
            { label: "CESS", align: "right", width: 0.75 },
            { label: "CGST", align: "right", width: 0.75 },
            { label: "SGST", align: "right", width: 0.75 },
            { label: "SD", align: "right", width: 0.75 },
            { label: "Net (Rs.)", align: "right", width: 0.95 },
          ],
          rows: rows.map((r, i) => [
            String(i + 1),
            r.bill_no,
            formatDateDDMMYYYY(r.bill_date),
            r.bill_type,
            r.hoa_accounting,
            fmtNum(r.gross_amount),
            fmtNum(r.it_deduction),
            fmtNum(r.cess_deduction),
            fmtNum(r.cgst_deduction),
            fmtNum(r.sgst_deduction),
            fmtNum(r.sd_deduction),
            fmtNum(r.net_amount),
          ]),
          totals: [
            "",
            "TOTAL",
            "",
            "",
            `${rows.length} Bills`,
            fmtNum(rows.reduce((s, r) => s + r.gross_amount, 0)),
            fmtNum(rows.reduce((s, r) => s + r.it_deduction, 0)),
            fmtNum(rows.reduce((s, r) => s + r.cess_deduction, 0)),
            fmtNum(rows.reduce((s, r) => s + r.cgst_deduction, 0)),
            fmtNum(rows.reduce((s, r) => s + r.sgst_deduction, 0)),
            fmtNum(rows.reduce((s, r) => s + r.sd_deduction, 0)),
            fmtNum(rows.reduce((s, r) => s + r.net_amount, 0)),
          ],
        });
      } else if (tab === "mgnrega" && mgnReport) {
        if (mgnSubView === "head") {
          const rows = isFiltered ? sortedMgnHeads : mgnReport.head_rows;
          saved = await api.downloadReportPdf({
            filename_prefix: `WBJIT_MGNREGA_Heads_${financialYear}${isFiltered ? "_Filtered" : ""}`,
            title: "WBJIT MGNREGA Head-Wise Summary Report",
            subtitle: `Financial Year: ${financialYear} | Heads: ${rows.length}`,
            landscape: true,
            columns: [
              { label: "Sl.", align: "right", width: 0.4 },
              { label: "Head of Account", align: "left", width: 2.0 },
              { label: "Description", align: "left", width: 2.1 },
              { label: "GPs", align: "right", width: 0.55 },
              { label: "Allots", align: "right", width: 0.6 },
              { label: "Net Allotted", align: "right", width: 1.15 },
              { label: "Bills", align: "right", width: 0.55 },
              { label: "Billed", align: "right", width: 1.15 },
              { label: "Available Bal", align: "right", width: 1.15 },
            ],
            rows: rows.map((h, i) => [
              String(i + 1),
              h.hoa_accounting,
              h.hoa_description || "-",
              String(h.gp_count),
              String(h.allotment_count),
              fmtNum(h.net_allotted),
              String(h.bill_count),
              fmtNum(h.total_billed),
              fmtNum(h.available_balance),
            ]),
            totals: [
              "",
              "TOTAL",
              "",
              "",
              String(rows.reduce((s, r) => s + r.allotment_count, 0)),
              fmtNum(rows.reduce((s, r) => s + r.net_allotted, 0)),
              String(rows.reduce((s, r) => s + r.bill_count, 0)),
              fmtNum(rows.reduce((s, r) => s + r.total_billed, 0)),
              fmtNum(rows.reduce((s, r) => s + r.available_balance, 0)),
            ],
          });
        } else if (mgnSubView === "bills") {
          const rows = isFiltered ? sortedMgnBills : mgnReport.bill_rows;
          saved = await api.downloadReportPdf({
            filename_prefix: `WBJIT_MGNREGA_Bills_${financialYear}${isFiltered ? "_Filtered" : ""}`,
            title: "WBJIT MGNREGA Bill Ledger Report",
            subtitle: `Financial Year: ${financialYear} | Bills: ${rows.length}`,
            landscape: true,
            columns: [
              { label: "Sl.", align: "right", width: 0.4 },
              { label: "Bill No", align: "left", width: 1.0 },
              { label: "Date", align: "center", width: 0.85 },
              { label: "HOA", align: "left", width: 1.75 },
              { label: "Matched GP", align: "left", width: 1.3 },
              { label: "Description", align: "left", width: 2.3 },
              { label: "Source", align: "left", width: 0.9 },
              { label: "Amount (Rs.)", align: "right", width: 1.05 },
            ],
            rows: rows.map((b, i) => [
              String(i + 1),
              b.bill_no,
              b.bill_date,
              b.hoa_accounting,
              b.gp_name,
              b.description,
              b.match_source,
              fmtNum(b.amount),
            ]),
            totals: [
              "",
              "TOTAL",
              "",
              "",
              `${rows.length} Bills`,
              "",
              "",
              fmtNum(rows.reduce((s, r) => s + r.amount, 0)),
            ],
          });
        } else {
          const rows = isFiltered ? sortedMgnGp : mgnReport.gp_rows;
          saved = await api.downloadReportPdf({
            filename_prefix: `WBJIT_MGNREGA_GP_${financialYear}${isFiltered ? "_Filtered" : ""}`,
            title: "WBJIT MGNREGA GP & Head Wise Report",
            subtitle: `Financial Year: ${financialYear} | Rows: ${rows.length}`,
            landscape: true,
            columns: [
              { label: "Sl.", align: "right", width: 0.4 },
              { label: "GP Name", align: "left", width: 1.35 },
              { label: "Head of Account", align: "left", width: 1.8 },
              { label: "Agency", align: "left", width: 1.6 },
              { label: "Allots", align: "right", width: 0.55 },
              { label: "Net Allotted", align: "right", width: 1.15 },
              { label: "Bills", align: "right", width: 0.55 },
              { label: "Billed", align: "right", width: 1.15 },
              { label: "Available Bal", align: "right", width: 1.15 },
            ],
            rows: rows.map((g, i) => [
              String(i + 1),
              g.gp_name,
              g.hoa_accounting,
              g.agency_name || "-",
              String(g.allotment_count),
              fmtNum(g.net_allotted),
              String(g.bill_count),
              fmtNum(g.total_billed),
              fmtNum(g.available_balance),
            ]),
            totals: [
              "",
              "TOTAL",
              "",
              "",
              String(rows.reduce((s, r) => s + r.allotment_count, 0)),
              fmtNum(rows.reduce((s, r) => s + r.net_allotted, 0)),
              String(rows.reduce((s, r) => s + r.bill_count, 0)),
              fmtNum(rows.reduce((s, r) => s + r.total_billed, 0)),
              fmtNum(rows.reduce((s, r) => s + r.available_balance, 0)),
            ],
          });
        }
      }
      if (saved) {
        onNotify(`Exported PDF: ${saved}`, "success");
      }
    } catch (err) {
      onNotify(`PDF export failed: ${String(err)}`, "error");
    }
  };

  const reportCards: {
    id: ReportTab;
    title: string;
    subtitle: string;
    badge: string;
    icon: React.ReactNode;
    accent: string;
  }[] = [
    {
      id: "hoa-head-ledger",
      title: "Head-Wise HOA Report (Allotments & Bills)",
      subtitle:
        "Select any Head of Account to view all allotments and all bills drawn in that FY with KPIs, multi-sort, Excel (3 sheets) & A4 PDF export.",
      badge: "NEW · HOA Ledger",
      icon: <Landmark className="w-5 h-5 text-indigo-700" />,
      accent: "border-indigo-200 hover:border-indigo-400 bg-indigo-50/40",
    },
    {
      id: "vbgramg-gp-allotment",
      title: "VB-G RAM-G GP Allotment & Expenditure",
      subtitle:
        "GP-wise Allotment, Expenditure & Unspent Balance split by OTHERS (101), SC (789), ST (796), and Total with column selection & drilldown.",
      badge: "NEW · GP Category",
      icon: <TableProperties className="w-5 h-5 text-emerald-700" />,
      accent: "border-emerald-200 hover:border-emerald-400 bg-emerald-50/35",
    },
    {
      id: "vbgramg-gp-status",
      title: "VB-G RAM-G GP FTO & Bill Status Tracker",
      subtitle:
        "GP-wise FTO count, Bill count, Submitted & Passed bills, FTO/Bill Hard Copy Pending, Ready & Send Today counts/amounts + Bills/FTO drilldown.",
      badge: "NEW · Status & Hard Copy",
      icon: <FileCheck2 className="w-5 h-5 text-indigo-700" />,
      accent: "border-indigo-200 hover:border-indigo-400 bg-indigo-50/35",
    },
    {
      id: "vbgramg-pending-aging",
      title: "VB-G RAM-G Submitted & File Pending Aging",
      subtitle:
        "GP-wise count & amount of Submitted bills with File Prep Pending for > 3 days (adjustable 3, 4, 5, ... max days) + viewable & downloadable bill lists.",
      badge: "NEW · Pending Aging",
      icon: <Clock className="w-5 h-5 text-rose-700" />,
      accent: "border-rose-200 hover:border-rose-400 bg-rose-50/35",
    },
    {
      id: "emd",
      title: "1. EMD Released Beneficiaries",
      subtitle:
        "Agency-wise Earnest Money Deposit refund register with Challan No, Challan Date, GRN numbers, multi-sort, Excel & PDF export.",
      badge: "EMD",
      icon: <ShieldCheck className="w-5 h-5 text-teal-700" />,
      accent: "border-teal-200 hover:border-teal-400 bg-teal-50/35",
    },
    {
      id: "pba",
      title: "2. PBA Beneficiaries",
      subtitle:
        "Payee-by-Account beneficiary disbursement list across HOAs and sanctions with filtering, multi-sort, Excel & PDF export.",
      badge: "PBA",
      icon: <Users className="w-5 h-5 text-sky-700" />,
      accent: "border-sky-200 hover:border-sky-400 bg-sky-50/35",
    },
    {
      id: "deductions",
      title: "3. Bill-Wise Deductions",
      subtitle:
        "Complete IT, Labour CESS, CGST, SGST, and Security Deposit deduction summary across all bills in the Financial Year.",
      badge: "Taxes & SD",
      icon: <FileText className="w-5 h-5 text-violet-700" />,
      accent: "border-violet-200 hover:border-violet-400 bg-violet-50/35",
    },
    {
      id: "mgnrega",
      title: "4. WBJIT MGNREGA (Head & GP Wise)",
      subtitle:
        "Allotment vs Expenditure ledger across MGNREGA Heads of Account, GPs, and matched Bills with sub-views & PDF export.",
      badge: "MGNREGA Ledger",
      icon: <Landmark className="w-5 h-5 text-amber-700" />,
      accent: "border-amber-200 hover:border-amber-400 bg-amber-50/35",
    },
    {
      id: "hoa-no-exp",
      title: "5. Unspent Allotments (No Expenditure)",
      subtitle:
        "HOA-wise list where allotment has been received but zero expenditure incurred, with View Allotments drilldown, Excel & PDF exports.",
      badge: "Zero Exp",
      icon: <Landmark className="w-5 h-5 text-rose-700" />,
      accent: "border-rose-200 hover:border-rose-400 bg-rose-50/35",
    },
    {
      id: "challan-quarterly",
      title: "6. Bills with Deductions & TDS / GST Challans",
      subtitle:
        "Point-of-view list of every bill with IT, Labour CESS, CGST, SGST, SD, or By-Transfer deductions, plus optional quarterly GRN / challan tracking.",
      badge: "Deductions & Challans",
      icon: <FileText className="w-5 h-5 text-indigo-700" />,
      accent: "border-indigo-200 hover:border-indigo-400 bg-indigo-50/35",
    },
    {
      id: "surrender-planning",
      title: "7. Allotment Surrender Planning",
      subtitle:
        "Allotment utilization & aging sheet (30 / 60 / 90+ days) highlighting unspent grant balances for FY surrender review with Excel & PDF export.",
      badge: "Allotments",
      icon: <TableProperties className="w-5 h-5 text-sky-700" />,
      accent: "border-sky-200 hover:border-sky-400 bg-sky-50/35",
    },
    {
      id: "sd-ledger",
      title: "8. SD Deduction & Surrender Ledger",
      subtitle:
        "Dedicated Security Deposit (SD) tracker showing SD deducted, SD released / surrendered, and SD pending to surrender per vendor or bill (excludes EMD).",
      badge: "SD Only",
      icon: <ShieldCheck className="w-5 h-5 text-amber-700" />,
      accent: "border-amber-200 hover:border-amber-400 bg-amber-50/35",
    },
  ];

  if (tab === null) {
    return (
      <div className="space-y-5">
        <div>
          <h2 className="text-xl font-bold text-navy-900">Reports Center</h2>
          <p className="text-sm text-slate-500">
            Select a report below to load its data on demand (reduces RAM &amp; CPU usage), or open any report in a new browser tab.
          </p>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
          {reportCards.map((card) => (
            <div
              key={card.id}
              className={`rounded-2xl border p-5 shadow-xs transition-all flex flex-col justify-between gap-4 bg-white ${card.accent}`}
            >
              <div className="space-y-2.5">
                <div className="flex items-center justify-between gap-2">
                  <div className="p-2.5 rounded-xl bg-white border border-slate-200 shadow-2xs">
                    {card.icon}
                  </div>
                  <span className="text-[10px] font-bold uppercase tracking-wider px-2 py-0.5 rounded-full bg-white border border-slate-200 text-slate-700">
                    {card.badge}
                  </span>
                </div>
                <h3 className="text-base font-bold text-navy-900">{card.title}</h3>
                <p className="text-xs text-slate-600 leading-relaxed">{card.subtitle}</p>
              </div>

              <div className="flex items-center gap-2 pt-2 border-t border-slate-200/70">
                <button
                  type="button"
                  onClick={() => selectTab(card.id)}
                  className="flex-1 py-2 px-3 rounded-lg bg-navy-900 hover:bg-navy-800 text-white text-xs font-semibold transition-colors"
                >
                  Open Report
                </button>
                <a
                  href={buildAppTabUrl("reports", financialYear, card.id)}
                  target="_blank"
                  rel="noreferrer"
                  title="Open this report in a new browser tab"
                  className="inline-flex items-center gap-1 px-2.5 py-2 rounded-lg bg-white border border-slate-300 hover:bg-slate-100 text-slate-700 text-xs font-medium"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                  New Tab
                </a>
              </div>
            </div>
          ))}
        </div>
      </div>
    );
  }

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <button
            type="button"
            onClick={() => selectTab(null)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white border border-slate-300 hover:bg-slate-50 text-xs font-semibold text-slate-700"
          >
            <ArrowLeft className="w-3.5 h-3.5" />
            All Reports
          </button>
          <div>
            <h2 className="text-xl font-bold text-navy-900">Reports Center</h2>
            <p className="text-xs text-slate-500">
              Multi-layer sort, filter, and export full or filtered views to Excel (.xlsx) &amp; low-ink A4 PDF.
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <a
            href={buildAppTabUrl("reports", financialYear, tab)}
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1 px-3 py-2 text-xs font-medium bg-white border border-slate-300 text-slate-700 rounded-lg hover:bg-slate-50"
          >
            <ExternalLink className="w-3.5 h-3.5" />
            Open in New Tab
          </a>
          {tab !== "vbgramg-gp-allotment" &&
            tab !== "vbgramg-gp-status" &&
            tab !== "vbgramg-pending-aging" &&
            tab !== "hoa-no-exp" &&
            tab !== "challan-quarterly" &&
            tab !== "surrender-planning" &&
            tab !== "sd-ledger" &&
            tab !== "hoa-head-ledger" && (
            <>
              <button
                onClick={handleExport}
                className="inline-flex items-center gap-1.5 px-3.5 py-2 text-sm font-medium bg-emerald-700 text-white rounded-lg hover:bg-emerald-800 shadow-sm"
              >
                <FileSpreadsheet className="w-4 h-4" />
                Export Excel
              </button>
              <button
                onClick={() => void handleExportPdf(false)}
                className="inline-flex items-center gap-1.5 px-3.5 py-2 text-sm font-medium bg-rose-700 text-white rounded-lg hover:bg-rose-800 shadow-sm"
              >
                <FileText className="w-4 h-4" />
                Export PDF (A4)
              </button>
              {hasActiveFilters && (
                <>
                  <button
                    onClick={handleExportFiltered}
                    className="inline-flex items-center gap-1.5 px-3 py-2 text-sm font-medium bg-white border border-emerald-700 text-emerald-800 rounded-lg hover:bg-emerald-50 shadow-sm"
                  >
                    <FileSpreadsheet className="w-4 h-4" />
                    Filtered Excel ({filteredRowCount})
                  </button>
                  <button
                    onClick={() => void handleExportPdf(true)}
                    className="inline-flex items-center gap-1.5 px-3 py-2 text-sm font-medium bg-white border border-rose-700 text-rose-800 rounded-lg hover:bg-rose-50 shadow-sm"
                  >
                    <FileText className="w-4 h-4" />
                    Filtered PDF ({filteredRowCount})
                  </button>
                </>
              )}
            </>
          )}
        </div>
      </div>

      {/* Report Switcher Tabs */}
      <div className="inline-flex flex-wrap rounded-xl border border-slate-300 bg-white p-1 gap-1 shadow-sm">
        <button
          type="button"
          onClick={() => selectTab("hoa-head-ledger")}
          className={`inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "hoa-head-ledger"
              ? "bg-indigo-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          <Landmark className="w-3.5 h-3.5" />
          Head-Wise HOA Report
        </button>
        <button
          type="button"
          onClick={() => selectTab("vbgramg-gp-allotment")}
          className={`inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "vbgramg-gp-allotment"
              ? "bg-emerald-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          <TableProperties className="w-3.5 h-3.5" />
          VB-G RAM-G GP Allotment/Exp
        </button>
        <button
          type="button"
          onClick={() => selectTab("vbgramg-gp-status")}
          className={`inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "vbgramg-gp-status"
              ? "bg-indigo-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          <FileCheck2 className="w-3.5 h-3.5" />
          VB-G RAM-G GP Status Tracker
        </button>
        <button
          type="button"
          onClick={() => selectTab("vbgramg-pending-aging")}
          className={`inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "vbgramg-pending-aging"
              ? "bg-rose-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          <Clock className="w-3.5 h-3.5" />
          Submitted &amp; File Pending Aging
        </button>
        <button
          type="button"
          onClick={() => selectTab("emd")}
          className={`inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "emd"
              ? "bg-teal-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          <ShieldCheck className="w-3.5 h-3.5" />
          EMD Beneficiaries
        </button>
        <button
          type="button"
          onClick={() => selectTab("pba")}
          className={`inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "pba"
              ? "bg-sky-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          <Users className="w-3.5 h-3.5" />
          PBA Beneficiaries
        </button>
        <button
          type="button"
          onClick={() => selectTab("deductions")}
          className={`inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "deductions"
              ? "bg-violet-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          Bill Deductions
        </button>
        <button
          type="button"
          onClick={() => selectTab("mgnrega")}
          className={`inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "mgnrega"
              ? "bg-amber-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          <Landmark className="w-3.5 h-3.5" />
          WBJIT MGNREGA
        </button>
        <button
          type="button"
          onClick={() => selectTab("hoa-no-exp")}
          className={`inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "hoa-no-exp"
              ? "bg-rose-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          <Landmark className="w-3.5 h-3.5" />
          No Expenditure HOAs
        </button>
        <button
          type="button"
          onClick={() => selectTab("challan-quarterly")}
          className={`inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "challan-quarterly"
              ? "bg-teal-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          <FileText className="w-3.5 h-3.5" />
          Bills with Deductions &amp; Challans
        </button>
        <button
          type="button"
          onClick={() => selectTab("surrender-planning")}
          className={`inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "surrender-planning"
              ? "bg-sky-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          Allotment Surrender
        </button>
        <button
          type="button"
          onClick={() => selectTab("sd-ledger")}
          className={`inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "sd-ledger"
              ? "bg-amber-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          SD Deduction Ledger
        </button>
      </div>

      {tab === "vbgramg-gp-allotment" ? (
        <VbgramgGpAllotmentReportView financialYear={financialYear} onNotify={onNotify} />
      ) : tab === "vbgramg-gp-status" ? (
        <VbgramgGpStatusReportView financialYear={financialYear} onNotify={onNotify} />
      ) : tab === "vbgramg-pending-aging" ? (
        <VbgramgPendingAgingReportView financialYear={financialYear} onNotify={onNotify} />
      ) : tab === "hoa-no-exp" ? (
        <HoaNoExpenditureReportView financialYear={financialYear} onNotify={onNotify} />
      ) : tab === "challan-quarterly" ? (
        <ChallanTrackerReport financialYear={financialYear} onNotify={onNotify} />
      ) : tab === "surrender-planning" ? (
        <SurrenderPlanningReport financialYear={financialYear} onNotify={onNotify} />
      ) : tab === "sd-ledger" ? (
        <SdLedgerReport financialYear={financialYear} onNotify={onNotify} />
      ) : tab === "hoa-head-ledger" ? (
        <HeadWiseHoaReportView financialYear={financialYear} onNotify={onNotify} />
      ) : (
        <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
        <div className="p-4 border-b border-slate-200 flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-3 text-sm font-semibold text-slate-700">
            {tab === "emd" && (
              <>
                <span>{filteredEmd.length} Challan Row(s)</span>
                <span className="text-teal-800 bg-teal-50 px-2.5 py-0.5 rounded font-mono text-xs">
                  Total Released: {formatINR(emdTotal)}
                </span>
              </>
            )}
            {tab === "pba" && (
              <>
                <span>{filteredPba.length} Beneficiary Row(s)</span>
                <span className="text-indigo-800 bg-indigo-50 px-2.5 py-0.5 rounded font-mono text-xs">
                  Total PBA Amount: {formatINR(pbaTotal)}
                </span>
              </>
            )}
            {tab === "deductions" && (
              <>
                <span>{filteredDeductions.length} Bill(s)</span>
                <span className="text-emerald-800 bg-emerald-50 px-2.5 py-0.5 rounded font-mono text-xs">
                  Total Net: {formatINR(deductionTotals.net)}
                </span>
              </>
            )}
            {tab === "mgnrega" && mgnReport && (
              <div className="flex flex-wrap items-center gap-2">
                <div className="inline-flex rounded-lg border border-slate-300 bg-slate-50 p-0.5 text-xs">
                  <button
                    type="button"
                    onClick={() => {
                      setMgnSubView("gp");
                      setPage(1);
                    }}
                    className={`px-2.5 py-1 rounded-md ${
                      mgnSubView === "gp"
                        ? "bg-navy-900 text-white font-semibold"
                        : "text-slate-600"
                    }`}
                  >
                    GP &amp; Head Wise ({filteredMgnGp.length})
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      setMgnSubView("head");
                      setPage(1);
                    }}
                    className={`px-2.5 py-1 rounded-md ${
                      mgnSubView === "head"
                        ? "bg-navy-900 text-white font-semibold"
                        : "text-slate-600"
                    }`}
                  >
                    Head Summary ({filteredMgnHeads.length})
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      setMgnSubView("bills");
                      setPage(1);
                    }}
                    className={`px-2.5 py-1 rounded-md ${
                      mgnSubView === "bills"
                        ? "bg-navy-900 text-white font-semibold"
                        : "text-slate-600"
                    }`}
                  >
                    Bill Ledger ({filteredMgnBills.length})
                  </button>
                </div>

                {mgnReport.head_rows.length > 0 && (
                  <select
                    value={mgnHoaFilter}
                    onChange={(e) => {
                      setMgnHoaFilter(e.target.value);
                      setPage(1);
                    }}
                    className="px-2.5 py-1.5 text-xs font-mono border border-slate-300 rounded-lg bg-white"
                  >
                    <option value="ALL">All MGNREGA Heads ({mgnReport.head_rows.length})</option>
                    {mgnReport.head_rows.map((h) => (
                      <option key={h.hoa_accounting} value={h.hoa_accounting}>
                        {h.hoa_accounting}
                      </option>
                    ))}
                  </select>
                )}
              </div>
            )}
          </div>

          <div className="relative w-full sm:w-80">
            <Search className="w-4 h-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              placeholder={
                tab === "emd"
                  ? "Search Agency, GRN, Challan, Bill No, HOA..."
                  : tab === "pba"
                  ? "Search Beneficiary ID/Name, Bill No, HOA..."
                  : tab === "deductions"
                  ? "Search Bill No, type, sanction, HOA, purpose..."
                  : "Search GP Name, HOA, Agency, Bill No..."
              }
              value={search}
              onChange={(e) => {
                setSearch(e.target.value);
                setPage(1);
              }}
              className="w-full pl-9 pr-3 py-1.5 text-sm border border-slate-300 rounded-lg"
            />
          </div>
        </div>

        <div className="px-4 py-2 border-b border-slate-100">
          {tab === "emd" && (
            <MultiSortBar columns={emdSortCols} rules={sortRules} onChange={setSortRules} />
          )}
          {tab === "pba" && (
            <MultiSortBar columns={pbaSortCols} rules={sortRules} onChange={setSortRules} />
          )}
          {tab === "deductions" && (
            <MultiSortBar columns={dedSortCols} rules={sortRules} onChange={setSortRules} />
          )}
          {tab === "mgnrega" && mgnSubView === "gp" && (
            <MultiSortBar columns={mgnGpSortCols} rules={sortRules} onChange={setSortRules} />
          )}
          {tab === "mgnrega" && mgnSubView === "head" && (
            <MultiSortBar columns={mgnHeadSortCols} rules={sortRules} onChange={setSortRules} />
          )}
          {tab === "mgnrega" && mgnSubView === "bills" && (
            <MultiSortBar columns={mgnBillSortCols} rules={sortRules} onChange={setSortRules} />
          )}
        </div>

        {loading ? (
          <div className="p-8 text-center text-sm text-slate-500">Loading report data...</div>
        ) : tab === "emd" ? (
          <>
            <div className="overflow-x-auto">
              <table className="w-full text-xs">
                <thead className="bg-slate-50 text-slate-600 uppercase border-b">
                  <tr>
                    <th className="py-2.5 px-3 text-left">Sl.</th>
                    <th className="py-2.5 px-3 text-left">Bill No &amp; Date</th>
                    <th className="py-2.5 px-3 text-left">Sanction Order</th>
                    <th className="py-2.5 px-3 text-left">HOA</th>
                    <th className="py-2.5 px-3 text-left">Agency / Beneficiary Name</th>
                    <th className="py-2.5 px-3 text-left">GRN Number</th>
                    <th className="py-2.5 px-3 text-left">Challan No &amp; Date</th>
                    <th className="py-2.5 px-3 text-right">Amount</th>
                  </tr>
                  <tr className="bg-slate-100/80 border-t border-slate-200">
                    <th className="py-1.5 px-3"></th>
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={emdCols.bill} onChange={(v) => { setEmdCols((c) => ({ ...c, bill: v })); setPage(1); }} placeholder="Bill / Date..." />
                    </th>
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={emdCols.sanction} onChange={(v) => { setEmdCols((c) => ({ ...c, sanction: v })); setPage(1); }} placeholder="Sanction..." />
                    </th>
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={emdCols.hoa} onChange={(v) => { setEmdCols((c) => ({ ...c, hoa: v })); setPage(1); }} placeholder="HOA..." />
                    </th>
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={emdCols.agency} onChange={(v) => { setEmdCols((c) => ({ ...c, agency: v })); setPage(1); }} placeholder="Agency..." />
                    </th>
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={emdCols.grn} onChange={(v) => { setEmdCols((c) => ({ ...c, grn: v })); setPage(1); }} placeholder="GRN..." />
                    </th>
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={emdCols.challan} onChange={(v) => { setEmdCols((c) => ({ ...c, challan: v })); setPage(1); }} placeholder="Challan..." />
                    </th>
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={emdCols.amount} onChange={(v) => { setEmdCols((c) => ({ ...c, amount: v })); setPage(1); }} placeholder=">0" alignRight />
                    </th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {emdPaged.visibleRows.length === 0 ? (
                    <tr>
                      <td colSpan={8} className="py-10 text-center text-slate-400">
                        No EMD beneficiary rows found for FY {financialYear}.
                      </td>
                    </tr>
                  ) : (
                    emdPaged.visibleRows.map((r, i) => (
                      <tr key={`${r.bill_no}-${r.grn_number}-${r.challan_no}-${i}`} className="hover:bg-slate-50">
                        <td className="py-2 px-3 text-slate-500">{emdPaged.startIndex + i}</td>
                        <td className="py-2 px-3">
                          <div className="font-mono font-semibold text-navy-900">{r.bill_no}</div>
                          <div className="text-slate-500">{r.bill_date}</div>
                        </td>
                        <td className="py-2 px-3">
                          <div className="font-mono">{r.sanction_order_no || "—"}</div>
                          <div className="text-slate-500">{r.sanction_date}</div>
                        </td>
                        <td className="py-2 px-3 font-mono">{r.hoa_accounting}</td>
                        <td className="py-2 px-3 font-medium text-slate-800">{r.beneficiary_name}</td>
                        <td className="py-2 px-3 font-mono">{r.grn_number || "—"}</td>
                        <td className="py-2 px-3">
                          <div className="font-mono">{r.challan_no || "—"}</div>
                          <div className="text-slate-500">{r.challan_date}</div>
                        </td>
                        <td className="py-2 px-3 text-right font-mono font-semibold text-slate-900">
                          {formatINR(r.amount)}
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
            <TablePagination
              totalRows={filteredEmd.length}
              page={page}
              pageSize={pageSize}
              onPageChange={setPage}
              onPageSizeChange={setPageSize}
              activeFilterCount={countActive(emdCols)}
              onClearFilters={() => {
                setEmdCols({ bill: "", sanction: "", hoa: "", agency: "", grn: "", challan: "", amount: "" });
                setPage(1);
              }}
            />
          </>
        ) : tab === "pba" ? (
          <>
            <div className="overflow-x-auto">
              <table className="w-full text-xs">
                <thead className="bg-slate-50 text-slate-600 uppercase border-b">
                  <tr>
                    <th className="py-2.5 px-3 text-left">Sl.</th>
                    <th className="py-2.5 px-3 text-left">Bill No &amp; Date</th>
                    <th className="py-2.5 px-3 text-left">Sanction Order</th>
                    <th className="py-2.5 px-3 text-left">HOA</th>
                    <th className="py-2.5 px-3 text-left">PBA Beneficiary Details</th>
                    <th className="py-2.5 px-3 text-left">Purpose</th>
                    <th className="py-2.5 px-3 text-right">Amount</th>
                  </tr>
                  <tr className="bg-slate-100/80 border-t border-slate-200">
                    <th className="py-1.5 px-3"></th>
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={pbaCols.bill} onChange={(v) => { setPbaCols((c) => ({ ...c, bill: v })); setPage(1); }} placeholder="Bill / Date..." />
                    </th>
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={pbaCols.sanction} onChange={(v) => { setPbaCols((c) => ({ ...c, sanction: v })); setPage(1); }} placeholder="Sanction..." />
                    </th>
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={pbaCols.hoa} onChange={(v) => { setPbaCols((c) => ({ ...c, hoa: v })); setPage(1); }} placeholder="HOA..." />
                    </th>
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={pbaCols.beneficiary} onChange={(v) => { setPbaCols((c) => ({ ...c, beneficiary: v })); setPage(1); }} placeholder="Beneficiary..." />
                    </th>
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={pbaCols.purpose} onChange={(v) => { setPbaCols((c) => ({ ...c, purpose: v })); setPage(1); }} placeholder="Purpose..." />
                    </th>
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={pbaCols.amount} onChange={(v) => { setPbaCols((c) => ({ ...c, amount: v })); setPage(1); }} placeholder=">0" alignRight />
                    </th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {pbaPaged.visibleRows.length === 0 ? (
                    <tr>
                      <td colSpan={7} className="py-10 text-center text-slate-400">
                        No PBA beneficiary rows found for FY {financialYear}.
                      </td>
                    </tr>
                  ) : (
                    pbaPaged.visibleRows.map((r, i) => (
                      <tr key={`${r.bill_no}-${i}`} className="hover:bg-slate-50">
                        <td className="py-2 px-3 text-slate-500">{pbaPaged.startIndex + i}</td>
                        <td className="py-2 px-3">
                          <div className="font-mono font-semibold text-navy-900">{r.bill_no}</div>
                          <div className="text-slate-500">{r.bill_date}</div>
                        </td>
                        <td className="py-2 px-3">
                          <div className="font-mono">{r.sanction_order_no || "—"}</div>
                          <div className="text-slate-500">{r.sanction_date}</div>
                        </td>
                        <td className="py-2 px-3 font-mono">{r.hoa_accounting}</td>
                        <td className="py-2 px-3 font-medium text-slate-800">{r.beneficiary_name}</td>
                        <td className="py-2 px-3 text-slate-600">{r.purpose_text || "—"}</td>
                        <td className="py-2 px-3 text-right font-mono font-semibold text-slate-900">
                          {formatINR(r.amount)}
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
            <TablePagination
              totalRows={filteredPba.length}
              page={page}
              pageSize={pageSize}
              onPageChange={setPage}
              onPageSizeChange={setPageSize}
              activeFilterCount={countActive(pbaCols)}
              onClearFilters={() => {
                setPbaCols({ bill: "", sanction: "", hoa: "", beneficiary: "", purpose: "", amount: "" });
                setPage(1);
              }}
            />
          </>
        ) : tab === "deductions" ? (
          <div className="space-y-4">
            <div className="grid grid-cols-2 md:grid-cols-4 xl:grid-cols-7 gap-2 px-4 pt-4">
              {[
                ["Gross", deductionTotals.gross],
                ["IT", deductionTotals.it],
                ["CESS", deductionTotals.cess],
                ["CGST", deductionTotals.cgst],
                ["SGST", deductionTotals.sgst],
                ["SD", deductionTotals.sd],
                ["Net", deductionTotals.net],
              ].map(([label, amount]) => (
                <div key={label} className="rounded-lg border border-slate-200 bg-slate-50 p-2.5">
                  <div className="text-[10px] uppercase text-slate-500">{label}</div>
                  <div className="mt-0.5 text-xs font-semibold font-mono text-slate-900">
                    {formatINR(Number(amount))}
                  </div>
                </div>
              ))}
            </div>
            <div className="overflow-x-auto">
              <table className="w-full text-xs">
                <thead className="bg-slate-50 text-slate-600 uppercase border-y">
                  <tr>
                    <th className="py-2.5 px-3 text-left">Bill No &amp; Date</th>
                    <th className="py-2.5 px-3 text-left">Bill Type</th>
                    <th className="py-2.5 px-3 text-left">Sanction / HOA</th>
                    <th className="py-2.5 px-3 text-right">Gross</th>
                    <th className="py-2.5 px-3 text-right">IT</th>
                    <th className="py-2.5 px-3 text-right">CESS</th>
                    <th className="py-2.5 px-3 text-right">CGST</th>
                    <th className="py-2.5 px-3 text-right">SGST</th>
                    <th className="py-2.5 px-3 text-right">SD</th>
                    <th className="py-2.5 px-3 text-right">Net</th>
                  </tr>
                  <tr className="bg-slate-100/80 border-t border-slate-200">
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={dedCols.bill} onChange={(v) => { setDedCols((c) => ({ ...c, bill: v })); setPage(1); }} placeholder="Bill / Date..." />
                    </th>
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={dedCols.type} onChange={(v) => { setDedCols((c) => ({ ...c, type: v })); setPage(1); }} placeholder="Type..." />
                    </th>
                    <th className="py-1.5 px-2">
                      <ColumnFilterInput value={dedCols.sanctionHoa} onChange={(v) => { setDedCols((c) => ({ ...c, sanctionHoa: v })); setPage(1); }} placeholder="Sanction / HOA..." />
                    </th>
                    {(["gross", "it", "cess", "cgst", "sgst", "sd", "net"] as const).map((key) => (
                      <th key={key} className="py-1.5 px-2">
                        <ColumnFilterInput
                          value={dedCols[key]}
                          onChange={(v) => { setDedCols((c) => ({ ...c, [key]: v })); setPage(1); }}
                          placeholder=">0"
                          alignRight
                        />
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {dedPaged.visibleRows.length === 0 ? (
                    <tr>
                      <td colSpan={10} className="py-10 text-center text-slate-400">
                        No bills with deductions found for FY {financialYear}.
                      </td>
                    </tr>
                  ) : (
                    dedPaged.visibleRows.map((row) => (
                      <tr key={row.bill_id} className="hover:bg-slate-50">
                        <td className="py-2 px-3">
                          <div className="font-mono font-semibold text-navy-900">{row.bill_no}</div>
                          <div className="text-slate-500">{formatDateDDMMYYYY(row.bill_date)}</div>
                        </td>
                        <td className="py-2 px-3 font-medium">{row.bill_type}</td>
                        <td className="py-2 px-3">
                          <div className="font-mono">{row.sanction_order_no || "—"}</div>
                          <div className="text-slate-500 font-mono">{row.hoa_accounting}</div>
                        </td>
                        {[
                          row.gross_amount,
                          row.it_deduction,
                          row.cess_deduction,
                          row.cgst_deduction,
                          row.sgst_deduction,
                          row.sd_deduction,
                          row.net_amount,
                        ].map((amount, index) => (
                          <td key={index} className="py-2 px-3 text-right font-mono">
                            {formatINR(amount)}
                          </td>
                        ))}
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
            <TablePagination
              totalRows={filteredDeductions.length}
              page={page}
              pageSize={pageSize}
              onPageChange={setPage}
              onPageSizeChange={setPageSize}
              activeFilterCount={countActive(dedCols)}
              onClearFilters={() => {
                setDedCols({
                  bill: "",
                  type: "",
                  sanctionHoa: "",
                  gross: "",
                  it: "",
                  cess: "",
                  cgst: "",
                  sgst: "",
                  sd: "",
                  net: "",
                });
                setPage(1);
              }}
            />
          </div>
        ) : (
          <div className="space-y-4">
            {mgnReport && (
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-3 px-4 pt-4">
                <div className="bg-slate-50 border border-slate-200 rounded-lg p-3">
                  <div className="text-[11px] uppercase text-slate-500">MGNREGA Net Allotted</div>
                  <div className="text-base font-bold font-mono text-navy-900 mt-0.5">
                    {formatINR(mgnReport.total_net_allotted)}
                  </div>
                </div>
                <div className="bg-amber-50/70 border border-amber-200 rounded-lg p-3">
                  <div className="text-[11px] uppercase text-amber-700">Total Billed</div>
                  <div className="text-base font-bold font-mono text-amber-900 mt-0.5">
                    {formatINR(mgnReport.total_billed)}
                  </div>
                </div>
                <div className="bg-emerald-50/70 border border-emerald-200 rounded-lg p-3">
                  <div className="text-[11px] uppercase text-emerald-700">Available Balance</div>
                  <div
                    className={`text-base font-bold font-mono mt-0.5 ${
                      mgnReport.total_available_balance < 0 ? "text-red-700" : "text-emerald-800"
                    }`}
                  >
                    {formatINR(mgnReport.total_available_balance)}
                  </div>
                </div>
              </div>
            )}

            {mgnReport && mgnReport.gp_rows.length === 0 ? (
              <div className="p-8 text-center text-sm text-slate-500">
                No WBJIT allotments ending with <span className="font-mono font-semibold">MGNREGS</span> or{" "}
                <span className="font-mono font-semibold">MGNREGA</span> found in SQLite for FY {financialYear}. Upload{" "}
                <span className="font-mono">AllotmentList.xlsx</span> in the <strong>Allotment Importer</strong> tab to populate GP-wise MGNREGA balances.
              </div>
            ) : mgnSubView === "gp" ? (
              <>
                <div className="overflow-x-auto">
                  <table className="w-full text-xs">
                    <thead className="bg-slate-50 text-slate-600 uppercase border-y">
                      <tr>
                        <th className="py-2.5 px-3 text-left">Head of Account</th>
                        <th className="py-2.5 px-3 text-left">GP Name</th>
                        <th className="py-2.5 px-3 text-left">WBJIT Agency</th>
                        <th className="py-2.5 px-3 text-right">Allots</th>
                        <th className="py-2.5 px-3 text-right">Net Allotted</th>
                        <th className="py-2.5 px-3 text-right">Bills</th>
                        <th className="py-2.5 px-3 text-right">Total Billed</th>
                        <th className="py-2.5 px-3 text-right">Available Balance</th>
                      </tr>
                      <tr className="bg-slate-100/80 border-t border-slate-200">
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnGpCols.hoa} onChange={(v) => { setMgnGpCols((c) => ({ ...c, hoa: v })); setPage(1); }} placeholder="HOA..." />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnGpCols.gp} onChange={(v) => { setMgnGpCols((c) => ({ ...c, gp: v })); setPage(1); }} placeholder="GP Name..." />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnGpCols.agency} onChange={(v) => { setMgnGpCols((c) => ({ ...c, agency: v })); setPage(1); }} placeholder="Agency..." />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnGpCols.allots} onChange={(v) => { setMgnGpCols((c) => ({ ...c, allots: v })); setPage(1); }} placeholder=">0" alignRight />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnGpCols.netAllotted} onChange={(v) => { setMgnGpCols((c) => ({ ...c, netAllotted: v })); setPage(1); }} placeholder=">0" alignRight />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnGpCols.bills} onChange={(v) => { setMgnGpCols((c) => ({ ...c, bills: v })); setPage(1); }} placeholder=">0" alignRight />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnGpCols.billed} onChange={(v) => { setMgnGpCols((c) => ({ ...c, billed: v })); setPage(1); }} placeholder=">0" alignRight />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnGpCols.avail} onChange={(v) => { setMgnGpCols((c) => ({ ...c, avail: v })); setPage(1); }} placeholder="<0 or >0" alignRight />
                        </th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-100">
                      {mgnGpPaged.visibleRows.map((r) => (
                        <tr key={`${r.hoa_accounting}|${r.gp_name}`} className="hover:bg-slate-50">
                          <td className="py-2 px-3 font-mono text-slate-800">{r.hoa_accounting}</td>
                          <td className="py-2 px-3 font-semibold text-navy-900">{r.gp_name}</td>
                          <td className="py-2 px-3 text-slate-600">{r.agency_name || "—"}</td>
                          <td className="py-2 px-3 text-right">{r.allotment_count}</td>
                          <td className="py-2 px-3 text-right font-mono">{formatINR(r.net_allotted)}</td>
                          <td className="py-2 px-3 text-right">{r.bill_count}</td>
                          <td className="py-2 px-3 text-right font-mono text-amber-800">
                            {formatINR(r.total_billed)}
                          </td>
                          <td
                            className={`py-2 px-3 text-right font-mono font-semibold ${
                              r.available_balance < 0 ? "text-red-600" : "text-emerald-700"
                            }`}
                          >
                            {formatINR(r.available_balance)}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
                <TablePagination
                  totalRows={filteredMgnGp.length}
                  page={page}
                  pageSize={pageSize}
                  onPageChange={setPage}
                  onPageSizeChange={setPageSize}
                  activeFilterCount={countActive(mgnGpCols)}
                  onClearFilters={() => {
                    setMgnGpCols({ hoa: "", gp: "", agency: "", allots: "", netAllotted: "", bills: "", billed: "", avail: "" });
                    setPage(1);
                  }}
                />
              </>
            ) : mgnSubView === "head" ? (
              <>
                <div className="overflow-x-auto">
                  <table className="w-full text-xs">
                    <thead className="bg-slate-50 text-slate-600 uppercase border-y">
                      <tr>
                        <th className="py-2.5 px-3 text-left">Head of Account</th>
                        <th className="py-2.5 px-3 text-right">GPs</th>
                        <th className="py-2.5 px-3 text-right">Allotments</th>
                        <th className="py-2.5 px-3 text-right">Net Allotted</th>
                        <th className="py-2.5 px-3 text-right">Bills</th>
                        <th className="py-2.5 px-3 text-right">Total Billed</th>
                        <th className="py-2.5 px-3 text-right">Available Balance</th>
                      </tr>
                      <tr className="bg-slate-100/80 border-t border-slate-200">
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnHeadCols.hoa} onChange={(v) => { setMgnHeadCols((c) => ({ ...c, hoa: v })); setPage(1); }} placeholder="HOA..." />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnHeadCols.gps} onChange={(v) => { setMgnHeadCols((c) => ({ ...c, gps: v })); setPage(1); }} placeholder=">0" alignRight />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnHeadCols.allots} onChange={(v) => { setMgnHeadCols((c) => ({ ...c, allots: v })); setPage(1); }} placeholder=">0" alignRight />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnHeadCols.netAllotted} onChange={(v) => { setMgnHeadCols((c) => ({ ...c, netAllotted: v })); setPage(1); }} placeholder=">0" alignRight />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnHeadCols.bills} onChange={(v) => { setMgnHeadCols((c) => ({ ...c, bills: v })); setPage(1); }} placeholder=">0" alignRight />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnHeadCols.billed} onChange={(v) => { setMgnHeadCols((c) => ({ ...c, billed: v })); setPage(1); }} placeholder=">0" alignRight />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnHeadCols.avail} onChange={(v) => { setMgnHeadCols((c) => ({ ...c, avail: v })); setPage(1); }} placeholder="<0 or >0" alignRight />
                        </th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-100">
                      {mgnHeadPaged.visibleRows.map((h) => (
                        <tr key={h.hoa_accounting} className="hover:bg-slate-50">
                          <td className="py-2 px-3 font-mono font-semibold text-navy-900">
                            {h.hoa_accounting}
                          </td>
                          <td className="py-2 px-3 text-right">{h.gp_count}</td>
                          <td className="py-2 px-3 text-right">{h.allotment_count}</td>
                          <td className="py-2 px-3 text-right font-mono">{formatINR(h.net_allotted)}</td>
                          <td className="py-2 px-3 text-right">{h.bill_count}</td>
                          <td className="py-2 px-3 text-right font-mono text-amber-800">
                            {formatINR(h.total_billed)}
                          </td>
                          <td
                            className={`py-2 px-3 text-right font-mono font-semibold ${
                              h.available_balance < 0 ? "text-red-600" : "text-emerald-700"
                            }`}
                          >
                            {formatINR(h.available_balance)}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
                <TablePagination
                  totalRows={filteredMgnHeads.length}
                  page={page}
                  pageSize={pageSize}
                  onPageChange={setPage}
                  onPageSizeChange={setPageSize}
                  activeFilterCount={countActive(mgnHeadCols)}
                  onClearFilters={() => {
                    setMgnHeadCols({ hoa: "", gps: "", allots: "", netAllotted: "", bills: "", billed: "", avail: "" });
                    setPage(1);
                  }}
                />
              </>
            ) : (
              <>
                <div className="overflow-x-auto">
                  <table className="w-full text-xs">
                    <thead className="bg-slate-50 text-slate-600 uppercase border-y">
                      <tr>
                        <th className="py-2.5 px-3 text-left">Bill No &amp; Date</th>
                        <th className="py-2.5 px-3 text-left">Head of Account</th>
                        <th className="py-2.5 px-3 text-left">Matched GP</th>
                        <th className="py-2.5 px-3 text-left">Description</th>
                        <th className="py-2.5 px-3 text-left">Match</th>
                        <th className="py-2.5 px-3 text-right">Amount</th>
                      </tr>
                      <tr className="bg-slate-100/80 border-t border-slate-200">
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnBillCols.bill} onChange={(v) => { setMgnBillCols((c) => ({ ...c, bill: v })); setPage(1); }} placeholder="Bill / Date..." />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnBillCols.hoa} onChange={(v) => { setMgnBillCols((c) => ({ ...c, hoa: v })); setPage(1); }} placeholder="HOA..." />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnBillCols.gp} onChange={(v) => { setMgnBillCols((c) => ({ ...c, gp: v })); setPage(1); }} placeholder="Matched GP..." />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnBillCols.desc} onChange={(v) => { setMgnBillCols((c) => ({ ...c, desc: v })); setPage(1); }} placeholder="Description..." />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnBillCols.match} onChange={(v) => { setMgnBillCols((c) => ({ ...c, match: v })); setPage(1); }} placeholder="Source..." />
                        </th>
                        <th className="py-1.5 px-2">
                          <ColumnFilterInput value={mgnBillCols.amount} onChange={(v) => { setMgnBillCols((c) => ({ ...c, amount: v })); setPage(1); }} placeholder=">0" alignRight />
                        </th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-100">
                      {mgnBillPaged.visibleRows.map((b, i) => (
                        <tr key={`${b.bill_no}-${b.gp_name}-${i}`} className="hover:bg-slate-50">
                          <td className="py-2 px-3">
                            <div className="font-mono font-semibold text-navy-900">{b.bill_no}</div>
                            <div className="text-slate-500">{b.bill_date}</div>
                          </td>
                          <td className="py-2 px-3 font-mono">{b.hoa_accounting}</td>
                          <td className="py-2 px-3 font-semibold text-slate-800">{b.gp_name}</td>
                          <td className="py-2 px-3 text-slate-700">{b.description}</td>
                          <td className="py-2 px-3 text-slate-500">{b.match_source}</td>
                          <td className="py-2 px-3 text-right font-mono font-semibold">
                            {formatINR(b.amount)}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
                <TablePagination
                  totalRows={filteredMgnBills.length}
                  page={page}
                  pageSize={pageSize}
                  onPageChange={setPage}
                  onPageSizeChange={setPageSize}
                  activeFilterCount={countActive(mgnBillCols)}
                  onClearFilters={() => {
                    setMgnBillCols({ bill: "", hoa: "", gp: "", desc: "", match: "", amount: "" });
                    setPage(1);
                  }}
                />
              </>
            )}
          </div>
        )}
      </div>
      )}
    </div>
  );
};
