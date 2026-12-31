import React, { useEffect, useMemo, useState } from "react";
import {
  FileSpreadsheet,
  FileText,
  Receipt,
  Search,
  Wallet,
  X,
} from "lucide-react";
import { api } from "../api/client";
import type { AllotmentRecord, BillSummary, ReportPdfColumn } from "../types/wbifms";
import { formatDateDDMMYYYY, formatINR } from "../utils/format";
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

export type HoaDrilldownTab = "allotments" | "bills";

interface HoaDrilldownPanelProps {
  hoa: string;
  financialYear: string;
  activeTab: HoaDrilldownTab;
  onChangeTab: (tab: HoaDrilldownTab) => void;
  allotments: AllotmentRecord[];
  bills: BillSummary[];
  loadingAllotments?: boolean;
  loadingBills?: boolean;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}

function fmtNum(n: number): string {
  return new Intl.NumberFormat("en-IN", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(Number.isFinite(n) ? n : 0);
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

function isVbgramgBill(b: BillSummary): boolean {
  const upper = (b.bill_type || "").trim().toUpperCase();
  return upper === "MGNREGA" || upper === "VBGRAMG" || upper === "VB-G RAM-G";
}

function safeFileSegment(s: string): string {
  return s.replace(/[^0-9A-Za-z_-]/g, "_");
}

export const HoaDrilldownPanel: React.FC<HoaDrilldownPanelProps> = ({
  hoa,
  financialYear,
  activeTab,
  onChangeTab,
  allotments,
  bills,
  loadingAllotments = false,
  loadingBills = false,
  onNotify,
}) => {
  // Allotments tab state
  const [aSearch, setASearch] = useState("");
  const [aFilters, setAFilters] = useState({
    id: "",
    type: "",
    agency: "",
    date: "",
    memo: "",
    net: "",
    billed: "",
    remaining: "",
    remarks: "",
  });
  const [aSortRules, setASortRules] = useState<SortRule[]>([]);
  const [aPage, setAPage] = useState(1);
  const [aPageSize, setAPageSize] = useState<PageSizeOption>(50);

  // Bills tab state
  const [bSearch, setBSearch] = useState("");
  const [bFilters, setBFilters] = useState({
    billNo: "",
    billDate: "",
    type: "",
    sanctionNo: "",
    gp: "",
    purpose: "",
    fto: "",
    status: "",
    gross: "",
    deductions: "",
    net: "",
  });
  const [bSortRules, setBSortRules] = useState<SortRule[]>([]);
  const [bPage, setBPage] = useState(1);
  const [bPageSize, setBPageSize] = useState<PageSizeOption>(50);

  useEffect(() => {
    setAPage(1);
    setBPage(1);
  }, [hoa, financialYear]);

  const hasVbgramgBills = useMemo(() => bills.some(isVbgramgBill), [bills]);

  // ---------- Allotments filtering & sorting ----------
  const allotmentSortColumns: SortColumnOption<AllotmentRecord>[] = useMemo(
    () => [
      { key: "id", label: "Allotment ID", type: "string", getValue: (r) => r.wbifms_allotment_id },
      { key: "type", label: "Allotment Type", type: "string", getValue: (r) => r.allotment_type || "" },
      { key: "agency", label: "Agency Name", type: "string", getValue: (r) => r.agency_name },
      { key: "date", label: "Date", type: "date", getValue: (r) => r.allotment_date },
      { key: "memo", label: "Memo No", type: "string", getValue: (r) => r.memo_no },
      { key: "net", label: "Net Allotted", type: "number", getValue: (r) => r.net_allotted },
      { key: "billed", label: "Billed", type: "number", getValue: (r) => r.total_billed },
      { key: "remaining", label: "Remaining", type: "number", getValue: (r) => r.remaining_balance },
      { key: "remarks", label: "Remarks", type: "string", getValue: (r) => r.remarks },
    ],
    []
  );

  const filteredAllotments = useMemo(() => {
    const q = aSearch.trim().toLowerCase();
    return allotments.filter((a) => {
      const globalMatch =
        !q ||
        a.wbifms_allotment_id.toLowerCase().includes(q) ||
        (a.allotment_type || "").toLowerCase().includes(q) ||
        a.agency_name.toLowerCase().includes(q) ||
        a.memo_no.toLowerCase().includes(q) ||
        (a.remarks || "").toLowerCase().includes(q);
      const typeNorm = (a.allotment_type || "").trim().toUpperCase();
      const typeFilterMatch =
        !aFilters.type ||
        (aFilters.type === "UNASSIGNED"
          ? typeNorm === ""
          : typeNorm === aFilters.type.toUpperCase());
      return (
        globalMatch &&
        typeFilterMatch &&
        matchesColumnFilter(a.wbifms_allotment_id, aFilters.id) &&
        matchesColumnFilter(a.agency_name, aFilters.agency) &&
        matchesColumnFilter(a.allotment_date, aFilters.date) &&
        matchesColumnFilter(a.memo_no, aFilters.memo) &&
        matchesColumnFilter(a.net_allotted, aFilters.net) &&
        matchesColumnFilter(a.total_billed, aFilters.billed) &&
        matchesColumnFilter(a.remaining_balance, aFilters.remaining) &&
        matchesColumnFilter(a.remarks, aFilters.remarks)
      );
    });
  }, [allotments, aSearch, aFilters]);

  const aActiveColFilters = Object.values(aFilters).filter((v) => v.trim() !== "").length;
  const aHasFilters = aSearch.trim() !== "" || aActiveColFilters > 0;

  const allSortedAllotments = useMemo(
    () => sortRowsMultiLayer(allotments, aSortRules, allotmentSortColumns),
    [allotments, aSortRules, allotmentSortColumns]
  );
  const sortedFilteredAllotments = useMemo(
    () => sortRowsMultiLayer(filteredAllotments, aSortRules, allotmentSortColumns),
    [filteredAllotments, aSortRules, allotmentSortColumns]
  );
  const { visibleRows: visibleAllotments } = paginateRows(sortedFilteredAllotments, aPage, aPageSize);

  const aTotals = useMemo(() => {
    return sortedFilteredAllotments.reduce(
      (acc, r) => ({
        net: acc.net + (r.net_allotted || 0),
        billed: acc.billed + (r.total_billed || 0),
        remaining: acc.remaining + (r.remaining_balance || 0),
      }),
      { net: 0, billed: 0, remaining: 0 }
    );
  }, [sortedFilteredAllotments]);

  const clearAllotmentFilters = () => {
    setASearch("");
    setAFilters({
      id: "",
      type: "",
      agency: "",
      date: "",
      memo: "",
      net: "",
      billed: "",
      remaining: "",
      remarks: "",
    });
    setAPage(1);
  };

  const exportHoaAllotments = async (format: "excel" | "pdf", isFiltered: boolean) => {
    const rowsToExport = isFiltered ? sortedFilteredAllotments : allSortedAllotments;
    const fyLabel = financialYear === "ALL" ? "All FYs" : `FY ${financialYear}`;
    const prefix = `HOA_Allotments_${safeFileSegment(hoa)}_${safeFileSegment(financialYear)}${
      isFiltered ? "_Filtered" : ""
    }`;
    const title = `HOA Wise Allotments — ${hoa}`;
    const subtitle = `${fyLabel}${
      isFiltered
        ? ` | Filtered (${rowsToExport.length} of ${allotments.length} allotments)`
        : ` | Total Allotments: ${rowsToExport.length}`
    }`;

    const hasAgency = rowsToExport.some((r) => (r.agency_name || "").trim() !== "");
    const hasMemo = rowsToExport.some((r) => (r.memo_no || "").trim() !== "");
    const hasRemarks = rowsToExport.some((r) => (r.remarks || "").trim() !== "");
    const hasPdf = rowsToExport.some((r) => Boolean(r.has_pdf));

    const totAllotted = rowsToExport.reduce((s, r) => s + (r.allotted_amount || 0), 0);
    const totWd = rowsToExport.reduce((s, r) => s + (r.withdrawal || 0), 0);
    const totNet = rowsToExport.reduce((s, r) => s + (r.net_allotted || 0), 0);
    const totBilled = rowsToExport.reduce((s, r) => s + (r.total_billed || 0), 0);
    const totRem = rowsToExport.reduce((s, r) => s + (r.remaining_balance || 0), 0);

    try {
      if (format === "pdf") {
        const columns: ReportPdfColumn[] = [
          { label: "Sl.", align: "right", width: 0.45 },
          { label: "Allotment / Sanction ID", align: "left", width: 2.15 },
          { label: "Type", align: "center", width: 0.9 },
        ];
        if (hasAgency) columns.push({ label: "Agency Name", align: "left", width: 1.85 });
        columns.push({ label: "Date", align: "center", width: 0.85 });
        if (hasMemo) columns.push({ label: "Memo / GO No", align: "left", width: 1.05 });
        columns.push(
          { label: "Net Allotted (Rs.)", align: "right", width: 1.4 },
          { label: "Billed (Rs.)", align: "right", width: 1.15 },
          { label: "Remaining (Rs.)", align: "right", width: 1.4 }
        );
        if (hasRemarks) columns.push({ label: "Remarks", align: "left", width: 2.25 });

        const rows = rowsToExport.map((r, i) => {
          const line = [String(i + 1), r.wbifms_allotment_id, r.allotment_type || ""];
          if (hasAgency) line.push(r.agency_name || "");
          line.push(r.allotment_date);
          if (hasMemo) line.push(r.memo_no || "");
          line.push(fmtNum(r.net_allotted), fmtNum(r.total_billed), fmtNum(r.remaining_balance));
          if (hasRemarks) line.push(r.remarks || "");
          return line;
        });

        const totals: string[] = ["", "TOTAL", ""];
        if (hasAgency) totals.push("");
        totals.push(`${rowsToExport.length} Allots`);
        if (hasMemo) totals.push("");
        totals.push(fmtNum(totNet), fmtNum(totBilled), fmtNum(totRem));
        if (hasRemarks) totals.push("");

        const saved = await api.downloadReportPdf({
          filename_prefix: prefix,
          title,
          subtitle,
          landscape: true,
          columns,
          rows,
          totals,
        });
        onNotify(`Downloaded ${saved}`, "success");
      } else {
        const columns: ReportPdfColumn[] = [
          { label: "Sl.", align: "right", width: 0.6 },
          { label: "Allotment / Sanction ID", align: "left", width: 2.2 },
          { label: "Type", align: "center", width: 1.1 },
        ];
        if (hasAgency) columns.push({ label: "Agency Name", align: "left", width: 2.3 });
        columns.push(
          { label: "FY", align: "center", width: 1.0 },
          { label: "Date", align: "center", width: 1.0 }
        );
        if (hasMemo) columns.push({ label: "Memo / GO No", align: "left", width: 1.5 });
        columns.push(
          { label: "Allotted (Rs.)", align: "right", width: 1.35 },
          { label: "Withdrawal (Rs.)", align: "right", width: 1.35 },
          { label: "Net Allotted (Rs.)", align: "right", width: 1.35 },
          { label: "Billed (Rs.)", align: "right", width: 1.3 },
          { label: "Remaining (Rs.)", align: "right", width: 1.35 }
        );
        if (hasRemarks) columns.push({ label: "Remarks", align: "left", width: 2.8 });
        if (hasPdf) columns.push({ label: "Attached PDF", align: "left", width: 2.2 });

        const rows = rowsToExport.map((r, i) => {
          const line = [String(i + 1), r.wbifms_allotment_id, r.allotment_type || ""];
          if (hasAgency) line.push(r.agency_name || "");
          line.push(r.financial_year, r.allotment_date);
          if (hasMemo) line.push(r.memo_no || "");
          line.push(
            fmtNum(r.allotted_amount),
            fmtNum(r.withdrawal),
            fmtNum(r.net_allotted),
            fmtNum(r.total_billed),
            fmtNum(r.remaining_balance)
          );
          if (hasRemarks) line.push(r.remarks || "");
          if (hasPdf) line.push(r.has_pdf ? r.pdf_filename || "Yes" : "");
          return line;
        });

        const totals: string[] = ["", "TOTAL", ""];
        if (hasAgency) totals.push("");
        totals.push("", `${rowsToExport.length} Allots`);
        if (hasMemo) totals.push("");
        totals.push(
          fmtNum(totAllotted),
          fmtNum(totWd),
          fmtNum(totNet),
          fmtNum(totBilled),
          fmtNum(totRem)
        );
        if (hasRemarks) totals.push("");
        if (hasPdf) totals.push(`${rowsToExport.filter((r) => r.has_pdf).length} PDF(s)`);

        const saved = await api.downloadReportExcel({
          filename_prefix: prefix,
          sheet_name: "HOA Allotments",
          title,
          subtitle,
          columns,
          rows,
          totals,
        });
        onNotify(`Downloaded ${saved}`, "success");
      }
    } catch (err) {
      onNotify(`HOA allotments ${format.toUpperCase()} export failed: ${String(err)}`, "error");
    }
  };

  // ---------- Bills filtering & sorting ----------
  const billSortColumns: SortColumnOption<BillSummary>[] = useMemo(() => {
    const cols: SortColumnOption<BillSummary>[] = [
      { key: "billDate", label: "Bill Date", type: "date", getValue: (r) => r.bill_date },
      { key: "billNo", label: "Bill No", type: "string", getValue: (r) => r.bill_no },
      {
        key: "type",
        label: "Bill Type",
        type: "string",
        getValue: (r) => (hasVbgramgBills ? r.vbgramg_bill_type || r.bill_type : r.bill_type),
      },
      { key: "sanctionNo", label: "Sanction Order No", type: "string", getValue: (r) => r.sanction_order_no },
    ];
    if (hasVbgramgBills) {
      cols.push({ key: "gp", label: "GP Name", type: "string", getValue: (r) => r.gp_name });
    }
    cols.push({ key: "purpose", label: "Purpose", type: "string", getValue: (r) => r.purpose_text });
    if (hasVbgramgBills) {
      cols.push(
        { key: "status", label: "Bill Status", type: "string", getValue: (r) => r.bill_status },
        { key: "fileStatus", label: "File Prep Status", type: "string", getValue: (r) => r.file_prep_status }
      );
    }
    cols.push(
      { key: "gross", label: "Gross Amount", type: "number", getValue: (r) => r.total_amount },
      { key: "deductions", label: "Deductions", type: "number", getValue: (r) => billTotalDeductions(r) },
      { key: "net", label: "Net Payable", type: "number", getValue: (r) => r.net_amount }
    );
    return cols;
  }, [hasVbgramgBills]);

  const filteredBills = useMemo(() => {
    const q = bSearch.trim().toLowerCase();
    return bills.filter((b) => {
      const typeLabel = hasVbgramgBills && b.vbgramg_bill_type
        ? `${b.bill_type} (${b.vbgramg_bill_type})`
        : b.bill_type;
      const statusLabel = hasVbgramgBills
        ? [b.bill_status, b.file_prep_status].filter(Boolean).join(" / ")
        : "";
      const ded = billTotalDeductions(b);
      const globalMatch =
        !q ||
        b.bill_no.toLowerCase().includes(q) ||
        b.bill_date.toLowerCase().includes(q) ||
        typeLabel.toLowerCase().includes(q) ||
        (b.sanction_order_no || "").toLowerCase().includes(q) ||
        (b.purpose_text || "").toLowerCase().includes(q) ||
        (hasVbgramgBills &&
          ((b.gp_name || "").toLowerCase().includes(q) ||
            (b.fto_numbers_csv || "").toLowerCase().includes(q) ||
            statusLabel.toLowerCase().includes(q)));
      return (
        globalMatch &&
        matchesColumnFilter(b.bill_no, bFilters.billNo) &&
        matchesColumnFilter(formatDateDDMMYYYY(b.bill_date), bFilters.billDate) &&
        matchesColumnFilter(typeLabel, bFilters.type) &&
        matchesColumnFilter(b.sanction_order_no, bFilters.sanctionNo) &&
        (!hasVbgramgBills || matchesColumnFilter(b.gp_name, bFilters.gp)) &&
        matchesColumnFilter(b.purpose_text, bFilters.purpose) &&
        (!hasVbgramgBills || matchesColumnFilter(b.fto_numbers_csv, bFilters.fto)) &&
        (!hasVbgramgBills || matchesColumnFilter(statusLabel, bFilters.status)) &&
        matchesColumnFilter(b.total_amount, bFilters.gross) &&
        matchesColumnFilter(ded, bFilters.deductions) &&
        matchesColumnFilter(b.net_amount, bFilters.net)
      );
    });
  }, [bills, bSearch, bFilters, hasVbgramgBills]);

  const bActiveColFilters = useMemo(() => {
    const keys: (keyof typeof bFilters)[] = hasVbgramgBills
      ? (Object.keys(bFilters) as (keyof typeof bFilters)[])
      : ["billNo", "billDate", "type", "sanctionNo", "purpose", "gross", "deductions", "net"];
    return keys.filter((k) => bFilters[k].trim() !== "").length;
  }, [bFilters, hasVbgramgBills]);
  const bHasFilters = bSearch.trim() !== "" || bActiveColFilters > 0;

  const allSortedBills = useMemo(
    () => sortRowsMultiLayer(bills, bSortRules, billSortColumns),
    [bills, bSortRules, billSortColumns]
  );
  const sortedFilteredBills = useMemo(
    () => sortRowsMultiLayer(filteredBills, bSortRules, billSortColumns),
    [filteredBills, bSortRules, billSortColumns]
  );
  const { visibleRows: visibleBills } = paginateRows(sortedFilteredBills, bPage, bPageSize);

  const bTotals = useMemo(() => {
    return sortedFilteredBills.reduce(
      (acc, r) => ({
        gross: acc.gross + (r.total_amount || 0),
        deductions: acc.deductions + billTotalDeductions(r),
        net: acc.net + (r.net_amount || 0),
      }),
      { gross: 0, deductions: 0, net: 0 }
    );
  }, [sortedFilteredBills]);

  const clearBillFilters = () => {
    setBSearch("");
    setBFilters({
      billNo: "",
      billDate: "",
      type: "",
      sanctionNo: "",
      gp: "",
      purpose: "",
      fto: "",
      status: "",
      gross: "",
      deductions: "",
      net: "",
    });
    setBPage(1);
  };

  const exportHoaBills = async (format: "excel" | "pdf", isFiltered: boolean) => {
    const rowsToExport = isFiltered ? sortedFilteredBills : allSortedBills;
    const fyLabel = financialYear === "ALL" ? "All FYs" : `FY ${financialYear}`;
    const prefix = `HOA_Bills_${safeFileSegment(hoa)}_${safeFileSegment(financialYear)}${
      isFiltered ? "_Filtered" : ""
    }`;
    const title = `HOA Wise Bills — ${hoa}`;
    const subtitle = `${fyLabel}${
      isFiltered
        ? ` | Filtered (${rowsToExport.length} of ${bills.length} bills)`
        : ` | Total Bills: ${rowsToExport.length}`
    }`;

    // Only include VB-G RAM-G columns when the exported bill list has at least one VB-G RAM-G bill
    const includeVbgramgCols = rowsToExport.some(isVbgramgBill);

    const totGross = rowsToExport.reduce((s, r) => s + (r.total_amount || 0), 0);
    const totIt = rowsToExport.reduce((s, r) => s + (r.it_deduction || 0), 0);
    const totCess = rowsToExport.reduce((s, r) => s + (r.cess_deduction || 0), 0);
    const totCgst = rowsToExport.reduce((s, r) => s + (r.cgst_deduction || 0), 0);
    const totSgst = rowsToExport.reduce((s, r) => s + (r.sgst_deduction || 0), 0);
    const totSd = rowsToExport.reduce((s, r) => s + (r.sd_deduction || 0), 0);
    const totDed = rowsToExport.reduce((s, r) => s + billTotalDeductions(r), 0);
    const totNet = rowsToExport.reduce((s, r) => s + (r.net_amount || 0), 0);

    try {
      if (format === "pdf") {
        const columns: ReportPdfColumn[] = [
          { label: "Sl.", align: "right", width: 0.4 },
          { label: "Bill No", align: "left", width: 1.15 },
          { label: "Bill Date", align: "center", width: 0.85 },
          { label: "Type", align: "left", width: 0.95 },
          { label: "Sanction No", align: "left", width: 1.0 },
          {
            label: includeVbgramgCols ? "GP / Purpose" : "Purpose",
            align: "left",
            width: includeVbgramgCols ? 1.85 : 2.3,
          },
        ];
        if (includeVbgramgCols) {
          columns.push(
            { label: "FTO No(s)", align: "left", width: 1.4 },
            { label: "Status", align: "left", width: 0.95 }
          );
        }
        columns.push(
          { label: "Gross (Rs.)", align: "right", width: 1.3 },
          { label: "Ded. (Rs.)", align: "right", width: 1.05 },
          { label: "Net (Rs.)", align: "right", width: 1.3 }
        );

        const rows = rowsToExport.map((b, i) => {
          const typeText =
            includeVbgramgCols && b.vbgramg_bill_type
              ? `${b.bill_type} - ${b.vbgramg_bill_type}`
              : b.bill_type;
          const desc = includeVbgramgCols
            ? [b.gp_name, b.purpose_text].filter(Boolean).join(" | ")
            : b.purpose_text || "";
          const line = [
            String(i + 1),
            b.bill_no,
            formatDateDDMMYYYY(b.bill_date),
            typeText,
            b.sanction_order_no || "",
            desc,
          ];
          if (includeVbgramgCols) {
            line.push(
              b.fto_numbers_csv || "",
              [b.bill_status, b.file_prep_status].filter(Boolean).join(" / ")
            );
          }
          line.push(
            fmtNum(b.total_amount),
            fmtNum(billTotalDeductions(b)),
            fmtNum(b.net_amount)
          );
          return line;
        });

        const totals: string[] = ["", "TOTAL", "", `${rowsToExport.length} Bills`, "", ""];
        if (includeVbgramgCols) totals.push("", "");
        totals.push(fmtNum(totGross), fmtNum(totDed), fmtNum(totNet));

        const saved = await api.downloadReportPdf({
          filename_prefix: prefix,
          title,
          subtitle,
          landscape: true,
          columns,
          rows,
          totals,
        });
        onNotify(`Downloaded ${saved}`, "success");
      } else {
        const columns: ReportPdfColumn[] = [
          { label: "Sl.", align: "right", width: 0.6 },
          { label: "Bill No", align: "left", width: 1.4 },
          { label: "Bill Date", align: "center", width: 1.0 },
          { label: "FY", align: "center", width: 0.95 },
          { label: "Bill Type", align: "left", width: 1.15 },
        ];
        if (includeVbgramgCols) {
          columns.push({ label: "Subtype", align: "left", width: 1.25 });
        }
        columns.push(
          { label: "Sanction Order No", align: "left", width: 1.4 },
          { label: "Sanction Date", align: "center", width: 1.0 }
        );
        if (includeVbgramgCols) {
          columns.push({ label: "GP Name", align: "left", width: 1.5 });
        }
        columns.push({ label: "Purpose", align: "left", width: 2.3 });
        if (includeVbgramgCols) {
          columns.push(
            { label: "FTO No(s)", align: "left", width: 2.0 },
            { label: "Bill Status", align: "center", width: 1.05 },
            { label: "File Prep", align: "center", width: 1.05 }
          );
        }
        columns.push(
          { label: "Gross (Rs.)", align: "right", width: 1.25 },
          { label: "IT (Rs.)", align: "right", width: 1.05 },
          { label: "CESS (Rs.)", align: "right", width: 1.05 },
          { label: "CGST (Rs.)", align: "right", width: 1.05 },
          { label: "SGST (Rs.)", align: "right", width: 1.05 },
          { label: "SD (Rs.)", align: "right", width: 1.05 },
          { label: "Total Ded. (Rs.)", align: "right", width: 1.25 },
          { label: "Net Payable (Rs.)", align: "right", width: 1.25 }
        );

        const rows = rowsToExport.map((b, i) => {
          const line = [
            String(i + 1),
            b.bill_no,
            formatDateDDMMYYYY(b.bill_date),
            b.financial_year,
            b.bill_type,
          ];
          if (includeVbgramgCols) line.push(b.vbgramg_bill_type || "");
          line.push(
            b.sanction_order_no || "",
            b.sanction_date ? formatDateDDMMYYYY(b.sanction_date) : ""
          );
          if (includeVbgramgCols) line.push(b.gp_name || "");
          line.push(b.purpose_text || "");
          if (includeVbgramgCols) {
            line.push(b.fto_numbers_csv || "", b.bill_status || "", b.file_prep_status || "");
          }
          line.push(
            fmtNum(b.total_amount),
            fmtNum(b.it_deduction),
            fmtNum(b.cess_deduction),
            fmtNum(b.cgst_deduction),
            fmtNum(b.sgst_deduction),
            fmtNum(b.sd_deduction),
            fmtNum(billTotalDeductions(b)),
            fmtNum(b.net_amount)
          );
          return line;
        });

        const totals: string[] = ["", "TOTAL", "", "", `${rowsToExport.length} Bills`];
        if (includeVbgramgCols) totals.push("");
        totals.push("", "");
        if (includeVbgramgCols) totals.push("");
        totals.push("");
        if (includeVbgramgCols) totals.push("", "", "");
        totals.push(
          fmtNum(totGross),
          fmtNum(totIt),
          fmtNum(totCess),
          fmtNum(totCgst),
          fmtNum(totSgst),
          fmtNum(totSd),
          fmtNum(totDed),
          fmtNum(totNet)
        );

        const saved = await api.downloadReportExcel({
          filename_prefix: prefix,
          sheet_name: "HOA Bills",
          title,
          subtitle,
          columns,
          rows,
          totals,
        });
        onNotify(`Downloaded ${saved}`, "success");
      }
    } catch (err) {
      onNotify(`HOA bills ${format.toUpperCase()} export failed: ${String(err)}`, "error");
    }
  };

  const billColSpan = hasVbgramgBills ? 11 : 8;
  const billFooterLabelSpan = hasVbgramgBills ? 8 : 5;

  return (
    <div className="space-y-3 rounded-xl border border-slate-200 bg-white p-3.5 shadow-sm">
      {/* Header & Tabs */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-200 pb-2.5">
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-xs font-bold text-navy-900 font-mono mr-1">{hoa}</span>
          <button
            type="button"
            onClick={() => onChangeTab("allotments")}
            className={`inline-flex items-center gap-1.5 px-3 py-1 rounded-lg text-xs font-semibold transition-colors ${
              activeTab === "allotments"
                ? "bg-indigo-600 text-white shadow-sm"
                : "bg-slate-100 text-slate-700 hover:bg-slate-200"
            }`}
          >
            <Wallet className="w-3.5 h-3.5" />
            Allotments ({allotments.length})
          </button>
          <button
            type="button"
            onClick={() => onChangeTab("bills")}
            className={`inline-flex items-center gap-1.5 px-3 py-1 rounded-lg text-xs font-semibold transition-colors ${
              activeTab === "bills"
                ? "bg-amber-600 text-white shadow-sm"
                : "bg-slate-100 text-slate-700 hover:bg-slate-200"
            }`}
          >
            <Receipt className="w-3.5 h-3.5" />
            Bills ({bills.length})
          </button>
        </div>

        {/* Export buttons for active tab */}
        {activeTab === "allotments" ? (
          <div className="flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              disabled={allotments.length === 0}
              onClick={() => void exportHoaAllotments("excel", false)}
              className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] font-semibold bg-emerald-700 text-white rounded-md hover:bg-emerald-800 disabled:opacity-40"
            >
              <FileSpreadsheet className="w-3 h-3" />
              Allotments Excel
            </button>
            <button
              type="button"
              disabled={allotments.length === 0}
              onClick={() => void exportHoaAllotments("pdf", false)}
              className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] font-semibold bg-rose-700 text-white rounded-md hover:bg-rose-800 disabled:opacity-40"
            >
              <FileText className="w-3 h-3" />
              Allotments PDF
            </button>
            {aHasFilters && (
              <>
                <button
                  type="button"
                  disabled={sortedFilteredAllotments.length === 0}
                  onClick={() => void exportHoaAllotments("excel", true)}
                  className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] font-semibold bg-white border border-emerald-700 text-emerald-800 rounded-md hover:bg-emerald-50 disabled:opacity-40"
                >
                  <FileSpreadsheet className="w-3 h-3" />
                  Filtered Excel ({sortedFilteredAllotments.length})
                </button>
                <button
                  type="button"
                  disabled={sortedFilteredAllotments.length === 0}
                  onClick={() => void exportHoaAllotments("pdf", true)}
                  className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] font-semibold bg-white border border-rose-700 text-rose-800 rounded-md hover:bg-rose-50 disabled:opacity-40"
                >
                  <FileText className="w-3 h-3" />
                  Filtered PDF ({sortedFilteredAllotments.length})
                </button>
              </>
            )}
          </div>
        ) : (
          <div className="flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              disabled={bills.length === 0}
              onClick={() => void exportHoaBills("excel", false)}
              className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] font-semibold bg-emerald-700 text-white rounded-md hover:bg-emerald-800 disabled:opacity-40"
            >
              <FileSpreadsheet className="w-3 h-3" />
              Bills Excel
            </button>
            <button
              type="button"
              disabled={bills.length === 0}
              onClick={() => void exportHoaBills("pdf", false)}
              className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] font-semibold bg-rose-700 text-white rounded-md hover:bg-rose-800 disabled:opacity-40"
            >
              <FileText className="w-3 h-3" />
              Bills PDF
            </button>
            {bHasFilters && (
              <>
                <button
                  type="button"
                  disabled={sortedFilteredBills.length === 0}
                  onClick={() => void exportHoaBills("excel", true)}
                  className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] font-semibold bg-white border border-emerald-700 text-emerald-800 rounded-md hover:bg-emerald-50 disabled:opacity-40"
                >
                  <FileSpreadsheet className="w-3 h-3" />
                  Filtered Excel ({sortedFilteredBills.length})
                </button>
                <button
                  type="button"
                  disabled={sortedFilteredBills.length === 0}
                  onClick={() => void exportHoaBills("pdf", true)}
                  className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] font-semibold bg-white border border-rose-700 text-rose-800 rounded-md hover:bg-rose-50 disabled:opacity-40"
                >
                  <FileText className="w-3 h-3" />
                  Filtered PDF ({sortedFilteredBills.length})
                </button>
              </>
            )}
          </div>
        )}
      </div>

      {/* ALLOTMENTS TAB */}
      {activeTab === "allotments" && (
        <div className="space-y-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="relative w-full sm:w-72">
              <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
              <input
                type="text"
                value={aSearch}
                onChange={(e) => {
                  setASearch(e.target.value);
                  setAPage(1);
                }}
                placeholder="Search ID, Agency, Memo, Remarks..."
                className="w-full pl-8 pr-3 py-1 text-xs border border-slate-300 rounded-lg"
              />
            </div>
            {aHasFilters && (
              <button
                type="button"
                onClick={clearAllotmentFilters}
                className="inline-flex items-center gap-1 text-[11px] px-2 py-1 rounded-md bg-indigo-50 text-indigo-700 border border-indigo-200 hover:bg-indigo-100"
              >
                <X className="w-3 h-3" />
                Clear all filters
              </button>
            )}
          </div>

          <MultiSortBar
            columns={allotmentSortColumns}
            rules={aSortRules}
            onChange={(rules) => {
              setASortRules(rules);
              setAPage(1);
            }}
          />

          <div className="border border-slate-200 rounded-lg overflow-hidden">
            <div className="overflow-x-auto">
              <table className="w-full text-xs">
                <thead className="bg-slate-100 text-slate-600 border-b border-slate-200">
                  <tr>
                    <th className="py-1.5 px-2.5 text-left">Allotment / Sanction ID</th>
                    <th className="py-1.5 px-2.5 text-left">Type</th>
                    <th className="py-1.5 px-2.5 text-left">Agency Name</th>
                    <th className="py-1.5 px-2.5 text-left">Date</th>
                    <th className="py-1.5 px-2.5 text-left">Memo / GO No</th>
                    <th className="py-1.5 px-2.5 text-right">Net Allotted</th>
                    <th className="py-1.5 px-2.5 text-right">Billed</th>
                    <th className="py-1.5 px-2.5 text-right">Remaining</th>
                    <th className="py-1.5 px-2.5 text-left">Remarks</th>
                  </tr>
                  <tr className="bg-slate-50 border-t border-slate-200">
                    <th className="p-1">
                      <ColumnFilterInput
                        value={aFilters.id}
                        onChange={(v) => { setAFilters((c) => ({ ...c, id: v })); setAPage(1); }}
                        placeholder="ID..."
                      />
                    </th>
                    <th className="p-1">
                      <select
                        value={aFilters.type}
                        onChange={(e) => { setAFilters((c) => ({ ...c, type: e.target.value })); setAPage(1); }}
                        className="w-full px-1 py-1 text-[11px] font-normal normal-case bg-white border border-slate-200 rounded-md text-slate-800"
                      >
                        <option value="">All</option>
                        <option value="WBJIT">WBJIT</option>
                        <option value="E-BILLING">E-BILLING</option>
                        <option value="UNASSIGNED">Unassigned</option>
                      </select>
                    </th>
                    <th className="p-1">
                      <ColumnFilterInput
                        value={aFilters.agency}
                        onChange={(v) => { setAFilters((c) => ({ ...c, agency: v })); setAPage(1); }}
                        placeholder="Agency..."
                      />
                    </th>
                    <th className="p-1">
                      <ColumnFilterInput
                        value={aFilters.date}
                        onChange={(v) => { setAFilters((c) => ({ ...c, date: v })); setAPage(1); }}
                        placeholder="Date..."
                      />
                    </th>
                    <th className="p-1">
                      <ColumnFilterInput
                        value={aFilters.memo}
                        onChange={(v) => { setAFilters((c) => ({ ...c, memo: v })); setAPage(1); }}
                        placeholder="Memo..."
                      />
                    </th>
                    <th className="p-1">
                      <ColumnFilterInput
                        value={aFilters.net}
                        onChange={(v) => { setAFilters((c) => ({ ...c, net: v })); setAPage(1); }}
                        placeholder=">0"
                        alignRight
                      />
                    </th>
                    <th className="p-1">
                      <ColumnFilterInput
                        value={aFilters.billed}
                        onChange={(v) => { setAFilters((c) => ({ ...c, billed: v })); setAPage(1); }}
                        placeholder=">0"
                        alignRight
                      />
                    </th>
                    <th className="p-1">
                      <ColumnFilterInput
                        value={aFilters.remaining}
                        onChange={(v) => { setAFilters((c) => ({ ...c, remaining: v })); setAPage(1); }}
                        placeholder="<0"
                        alignRight
                      />
                    </th>
                    <th className="p-1">
                      <ColumnFilterInput
                        value={aFilters.remarks}
                        onChange={(v) => { setAFilters((c) => ({ ...c, remarks: v })); setAPage(1); }}
                        placeholder="Remarks..."
                      />
                    </th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100 bg-white">
                  {loadingAllotments ? (
                    <tr>
                      <td colSpan={9} className="py-6 text-center text-slate-400">
                        Loading allotments...
                      </td>
                    </tr>
                  ) : visibleAllotments.length === 0 ? (
                    <tr>
                      <td colSpan={9} className="py-6 text-center text-slate-400">
                        {allotments.length === 0
                          ? "No allotments found under this HOA."
                          : "No allotments match the current filters."}
                      </td>
                    </tr>
                  ) : (
                    visibleAllotments.map((a) => (
                      <tr key={a.allotment_key} className="hover:bg-slate-50">
                        <td className="py-1.5 px-2.5 font-mono font-medium text-navy-900">
                          {a.wbifms_allotment_id}
                        </td>
                        <td className="py-1.5 px-2.5 whitespace-nowrap">
                          {a.allotment_type === "WBJIT" ? (
                            <span className="inline-block px-1.5 py-0.5 rounded-full bg-indigo-50 text-indigo-800 border border-indigo-200 text-[10px] font-semibold">
                              WBJIT
                            </span>
                          ) : a.allotment_type === "E-BILLING" ? (
                            <span className="inline-block px-1.5 py-0.5 rounded-full bg-teal-50 text-teal-800 border border-teal-200 text-[10px] font-semibold">
                              E-BILLING
                            </span>
                          ) : (
                            <span className="text-slate-300">—</span>
                          )}
                        </td>
                        <td className="py-1.5 px-2.5 text-slate-700">{a.agency_name || "—"}</td>
                        <td className="py-1.5 px-2.5 whitespace-nowrap">{a.allotment_date}</td>
                        <td className="py-1.5 px-2.5">{a.memo_no || "—"}</td>
                        <td className="py-1.5 px-2.5 text-right font-mono">
                          {formatINR(a.net_allotted)}
                        </td>
                        <td className="py-1.5 px-2.5 text-right font-mono text-amber-700">
                          {formatINR(a.total_billed)}
                        </td>
                        <td
                          className={`py-1.5 px-2.5 text-right font-mono font-semibold ${
                            a.remaining_balance <= 0 ? "text-red-600" : "text-emerald-700"
                          }`}
                        >
                          {formatINR(a.remaining_balance)}
                        </td>
                        <td className="py-1.5 px-2.5 text-slate-600 max-w-[220px]">
                          {a.remarks || "—"}
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
                {sortedFilteredAllotments.length > 0 && (
                  <tfoot className="bg-slate-100 border-t border-slate-300 font-semibold">
                    <tr>
                      <td colSpan={5} className="py-1.5 px-2.5 text-right text-slate-700">
                        Total ({sortedFilteredAllotments.length} allotments):
                      </td>
                      <td className="py-1.5 px-2.5 text-right font-mono">
                        {formatINR(aTotals.net)}
                      </td>
                      <td className="py-1.5 px-2.5 text-right font-mono text-amber-800">
                        {formatINR(aTotals.billed)}
                      </td>
                      <td
                        className={`py-1.5 px-2.5 text-right font-mono ${
                          aTotals.remaining < 0 ? "text-red-700" : "text-emerald-800"
                        }`}
                      >
                        {formatINR(aTotals.remaining)}
                      </td>
                      <td className="py-1.5 px-2.5"></td>
                    </tr>
                  </tfoot>
                )}
              </table>
            </div>
            <TablePagination
              totalRows={sortedFilteredAllotments.length}
              page={aPage}
              pageSize={aPageSize}
              onPageChange={setAPage}
              onPageSizeChange={setAPageSize}
              activeFilterCount={aActiveColFilters}
              onClearFilters={clearAllotmentFilters}
            />
          </div>
        </div>
      )}

      {/* BILLS TAB */}
      {activeTab === "bills" && (
        <div className="space-y-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="relative w-full sm:w-80">
              <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
              <input
                type="text"
                value={bSearch}
                onChange={(e) => {
                  setBSearch(e.target.value);
                  setBPage(1);
                }}
                placeholder={
                  hasVbgramgBills
                    ? "Search bill no, sanction, GP, purpose, FTO..."
                    : "Search bill no, type, sanction, purpose..."
                }
                className="w-full pl-8 pr-3 py-1 text-xs border border-slate-300 rounded-lg"
              />
            </div>
            {bHasFilters && (
              <button
                type="button"
                onClick={clearBillFilters}
                className="inline-flex items-center gap-1 text-[11px] px-2 py-1 rounded-md bg-indigo-50 text-indigo-700 border border-indigo-200 hover:bg-indigo-100"
              >
                <X className="w-3 h-3" />
                Clear all filters
              </button>
            )}
          </div>

          <MultiSortBar
            columns={billSortColumns}
            rules={bSortRules}
            onChange={(rules) => {
              setBSortRules(rules);
              setBPage(1);
            }}
          />

          <div className="border border-slate-200 rounded-lg overflow-hidden">
            <div className="overflow-x-auto">
              <table className="w-full text-xs">
                <thead className="bg-slate-100 text-slate-600 border-b border-slate-200">
                  <tr>
                    <th className="py-1.5 px-2.5 text-left">Bill No</th>
                    <th className="py-1.5 px-2.5 text-left">Bill Date</th>
                    <th className="py-1.5 px-2.5 text-left">Type</th>
                    <th className="py-1.5 px-2.5 text-left">Sanction No</th>
                    {hasVbgramgBills && (
                      <th className="py-1.5 px-2.5 text-left">GP Name</th>
                    )}
                    <th className="py-1.5 px-2.5 text-left">Purpose</th>
                    {hasVbgramgBills && (
                      <>
                        <th className="py-1.5 px-2.5 text-left">FTO No(s)</th>
                        <th className="py-1.5 px-2.5 text-left">Status</th>
                      </>
                    )}
                    <th className="py-1.5 px-2.5 text-right">Gross</th>
                    <th className="py-1.5 px-2.5 text-right">Deductions</th>
                    <th className="py-1.5 px-2.5 text-right">Net Payable</th>
                  </tr>
                  <tr className="bg-slate-50 border-t border-slate-200">
                    <th className="p-1">
                      <ColumnFilterInput
                        value={bFilters.billNo}
                        onChange={(v) => { setBFilters((c) => ({ ...c, billNo: v })); setBPage(1); }}
                        placeholder="Bill..."
                      />
                    </th>
                    <th className="p-1">
                      <ColumnFilterInput
                        value={bFilters.billDate}
                        onChange={(v) => { setBFilters((c) => ({ ...c, billDate: v })); setBPage(1); }}
                        placeholder="Date..."
                      />
                    </th>
                    <th className="p-1">
                      <ColumnFilterInput
                        value={bFilters.type}
                        onChange={(v) => { setBFilters((c) => ({ ...c, type: v })); setBPage(1); }}
                        placeholder="Type..."
                      />
                    </th>
                    <th className="p-1">
                      <ColumnFilterInput
                        value={bFilters.sanctionNo}
                        onChange={(v) => { setBFilters((c) => ({ ...c, sanctionNo: v })); setBPage(1); }}
                        placeholder="Sanction..."
                      />
                    </th>
                    {hasVbgramgBills && (
                      <th className="p-1">
                        <ColumnFilterInput
                          value={bFilters.gp}
                          onChange={(v) => { setBFilters((c) => ({ ...c, gp: v })); setBPage(1); }}
                          placeholder="GP..."
                        />
                      </th>
                    )}
                    <th className="p-1">
                      <ColumnFilterInput
                        value={bFilters.purpose}
                        onChange={(v) => { setBFilters((c) => ({ ...c, purpose: v })); setBPage(1); }}
                        placeholder="Purpose..."
                      />
                    </th>
                    {hasVbgramgBills && (
                      <>
                        <th className="p-1">
                          <ColumnFilterInput
                            value={bFilters.fto}
                            onChange={(v) => { setBFilters((c) => ({ ...c, fto: v })); setBPage(1); }}
                            placeholder="FTO..."
                          />
                        </th>
                        <th className="p-1">
                          <ColumnFilterInput
                            value={bFilters.status}
                            onChange={(v) => { setBFilters((c) => ({ ...c, status: v })); setBPage(1); }}
                            placeholder="Status..."
                          />
                        </th>
                      </>
                    )}
                    <th className="p-1">
                      <ColumnFilterInput
                        value={bFilters.gross}
                        onChange={(v) => { setBFilters((c) => ({ ...c, gross: v })); setBPage(1); }}
                        placeholder=">0"
                        alignRight
                      />
                    </th>
                    <th className="p-1">
                      <ColumnFilterInput
                        value={bFilters.deductions}
                        onChange={(v) => { setBFilters((c) => ({ ...c, deductions: v })); setBPage(1); }}
                        placeholder=">0"
                        alignRight
                      />
                    </th>
                    <th className="p-1">
                      <ColumnFilterInput
                        value={bFilters.net}
                        onChange={(v) => { setBFilters((c) => ({ ...c, net: v })); setBPage(1); }}
                        placeholder=">0"
                        alignRight
                      />
                    </th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100 bg-white">
                  {loadingBills ? (
                    <tr>
                      <td colSpan={billColSpan} className="py-6 text-center text-slate-400">
                        Loading bills...
                      </td>
                    </tr>
                  ) : visibleBills.length === 0 ? (
                    <tr>
                      <td colSpan={billColSpan} className="py-6 text-center text-slate-400">
                        {bills.length === 0
                          ? "No bills booked under this HOA."
                          : "No bills match the current filters."}
                      </td>
                    </tr>
                  ) : (
                    visibleBills.map((b) => {
                      const ded = billTotalDeductions(b);
                      return (
                        <tr key={b.bill_id} className="hover:bg-slate-50">
                          <td className="py-1.5 px-2.5 font-mono font-semibold text-navy-900 whitespace-nowrap">
                            {b.bill_no}
                          </td>
                          <td className="py-1.5 px-2.5 whitespace-nowrap">
                            {formatDateDDMMYYYY(b.bill_date)}
                          </td>
                          <td className="py-1.5 px-2.5 whitespace-nowrap">
                            <span className="font-medium text-slate-800">{b.bill_type}</span>
                            {hasVbgramgBills && b.vbgramg_bill_type && (
                              <span className="block text-[10px] text-slate-500">
                                {b.vbgramg_bill_type}
                              </span>
                            )}
                          </td>
                          <td className="py-1.5 px-2.5 font-mono text-slate-700">
                            {b.sanction_order_no || "—"}
                          </td>
                          {hasVbgramgBills && (
                            <td className="py-1.5 px-2.5 text-slate-700">{b.gp_name || "—"}</td>
                          )}
                          <td className="py-1.5 px-2.5 text-slate-600 max-w-[220px]">
                            {b.purpose_text || "—"}
                          </td>
                          {hasVbgramgBills && (
                            <>
                              <td className="py-1.5 px-2.5 font-mono text-[11px] text-slate-600 max-w-[180px] break-all">
                                {b.fto_numbers_csv || "—"}
                              </td>
                              <td className="py-1.5 px-2.5 whitespace-nowrap">
                                {b.bill_status || b.file_prep_status ? (
                                  <div className="space-y-0.5">
                                    {b.bill_status && (
                                      <span className="inline-block px-1.5 py-0.5 rounded bg-indigo-50 text-indigo-800 border border-indigo-200 text-[10px] font-medium">
                                        {b.bill_status}
                                      </span>
                                    )}
                                    {b.file_prep_status && (
                                      <span className="inline-block ml-1 px-1.5 py-0.5 rounded bg-amber-50 text-amber-800 border border-amber-200 text-[10px] font-medium">
                                        {b.file_prep_status}
                                      </span>
                                    )}
                                  </div>
                                ) : (
                                  <span className="text-slate-300">—</span>
                                )}
                              </td>
                            </>
                          )}
                          <td className="py-1.5 px-2.5 text-right font-mono">
                            {formatINR(b.total_amount)}
                          </td>
                          <td className="py-1.5 px-2.5 text-right font-mono text-slate-600">
                            {formatINR(ded)}
                          </td>
                          <td className="py-1.5 px-2.5 text-right font-mono font-semibold text-emerald-700">
                            {formatINR(b.net_amount)}
                          </td>
                        </tr>
                      );
                    })
                  )}
                </tbody>
                {sortedFilteredBills.length > 0 && (
                  <tfoot className="bg-slate-100 border-t border-slate-300 font-semibold">
                    <tr>
                      <td colSpan={billFooterLabelSpan} className="py-1.5 px-2.5 text-right text-slate-700">
                        Total ({sortedFilteredBills.length} bills):
                      </td>
                      <td className="py-1.5 px-2.5 text-right font-mono">
                        {formatINR(bTotals.gross)}
                      </td>
                      <td className="py-1.5 px-2.5 text-right font-mono text-slate-700">
                        {formatINR(bTotals.deductions)}
                      </td>
                      <td className="py-1.5 px-2.5 text-right font-mono text-emerald-800">
                        {formatINR(bTotals.net)}
                      </td>
                    </tr>
                  </tfoot>
                )}
              </table>
            </div>
            <TablePagination
              totalRows={sortedFilteredBills.length}
              page={bPage}
              pageSize={bPageSize}
              onPageChange={setBPage}
              onPageSizeChange={setBPageSize}
              activeFilterCount={bActiveColFilters}
              onClearFilters={clearBillFilters}
            />
          </div>
        </div>
      )}
    </div>
  );
};
