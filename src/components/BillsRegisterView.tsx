import React, { useEffect, useRef, useState } from "react";
import {
  Search,
  Trash2,
  Download,
  Printer,
  FileSpreadsheet,
  FileText,
  Pencil,
  History,
  ArrowRightLeft,
  Link2,
  ArrowUpDown,
  ChevronDown,
  CheckSquare,
  Square,
  X,
} from "lucide-react";
import { api } from "../api/client";
import type {
  AllotmentRecord,
  BillDetail,
  BillSummary,
  BillTypeConfig,
} from "../types/wbifms";
import { formatDateDDMMYYYY, formatINR } from "../utils/format";
import {
  BILL_STATUS_OPTIONS,
  billMatchesFtoTokens,
  billMatchesGlobalSearch,
  billMatchesStatusFilters,
  FILE_PREP_STATUS_OPTIONS,
  matchBillsByFtoNumbers,
  splitFtoCsv,
  supportsBillAndFileStatus,
} from "../utils/vbgramg";
import { BillEditModal } from "./BillEditModal";
import { BillAuditHistoryModal } from "./BillAuditHistoryModal";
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

interface BillsRegisterViewProps {
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onDataChanged: () => void;
  onOpenPrintPreview: (bill: BillDetail) => void;
  onOpenBatchPrintPreview: (bills: BillDetail[]) => void;
  attentionFilter?: { key: string; label: string; ids: string[] } | null;
  onClearAttentionFilter?: () => void;
  onResolveAttentionItem?: (category: string, billId: number) => void;
  openBillId?: number | null;
  onClearOpenBill?: () => void;
}

interface RegisterExportColDef {
  key: string;
  label: string;
  align: "left" | "center" | "right";
  width: number;
  getText: (b: BillSummary, idx: number) => string;
  isNumeric?: boolean;
  getNum?: (b: BillSummary) => number;
}

const REGISTER_EXPORT_COLS: RegisterExportColDef[] = [
  { key: "sl", label: "Sl.", align: "right", width: 0.35, getText: (_, i) => String(i + 1) },
  { key: "bill_no", label: "Bill No", align: "left", width: 1.0, getText: (b) => b.bill_no },
  { key: "bill_date", label: "Bill Date", align: "center", width: 0.78, getText: (b) => formatDateDDMMYYYY(b.bill_date) },
  {
    key: "type",
    label: "Type",
    align: "left",
    width: 0.9,
    getText: (b) => (b.vbgramg_bill_type ? `${b.bill_type} (${b.vbgramg_bill_type})` : b.bill_type),
  },
  { key: "sanction_no", label: "Sanction No", align: "left", width: 0.7, getText: (b) => b.sanction_order_no || "-" },
  { key: "sanction_date", label: "Sanction Date", align: "center", width: 0.75, getText: (b) => b.sanction_date || "-" },
  { key: "hoa", label: "Head of Account", align: "left", width: 1.9, getText: (b) => b.hoa_accounting },
  { key: "allotments", label: "Allotment ID(s)", align: "left", width: 1.1, getText: (b) => b.allotment_keys_csv || "-" },
  {
    key: "purpose",
    label: "GP / Payee / Purpose",
    align: "left",
    width: 1.65,
    getText: (b) => [b.gp_name, b.purpose_text].filter(Boolean).join(" - ") || "-",
  },
  { key: "ftos", label: "FTOs", align: "left", width: 1.5, getText: (b) => b.fto_numbers_csv || "-" },
  {
    key: "status",
    label: "Status / File",
    align: "left",
    width: 0.9,
    getText: (b) =>
      supportsBillAndFileStatus(b.bill_type)
        ? `${b.bill_status || "Prepared"} / ${b.file_prep_status || "Pending"}`
        : "-",
  },
  { key: "gross", label: "Gross (Rs.)", align: "right", width: 0.95, isNumeric: true, getNum: (b) => b.total_amount, getText: (b) => new Intl.NumberFormat("en-IN", { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(b.total_amount || 0) },
  { key: "it", label: "IT (Rs.)", align: "right", width: 0.7, isNumeric: true, getNum: (b) => b.it_deduction, getText: (b) => new Intl.NumberFormat("en-IN", { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(b.it_deduction || 0) },
  { key: "cess", label: "CESS (Rs.)", align: "right", width: 0.7, isNumeric: true, getNum: (b) => b.cess_deduction, getText: (b) => new Intl.NumberFormat("en-IN", { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(b.cess_deduction || 0) },
  { key: "cgst", label: "CGST (Rs.)", align: "right", width: 0.7, isNumeric: true, getNum: (b) => b.cgst_deduction, getText: (b) => new Intl.NumberFormat("en-IN", { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(b.cgst_deduction || 0) },
  { key: "sgst", label: "SGST (Rs.)", align: "right", width: 0.7, isNumeric: true, getNum: (b) => b.sgst_deduction, getText: (b) => new Intl.NumberFormat("en-IN", { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(b.sgst_deduction || 0) },
  { key: "sd", label: "SD (Rs.)", align: "right", width: 0.7, isNumeric: true, getNum: (b) => b.sd_deduction, getText: (b) => new Intl.NumberFormat("en-IN", { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(b.sd_deduction || 0) },
  { key: "by_transfer", label: "By Transfer (Rs.)", align: "right", width: 0.85, isNumeric: true, getNum: (b) => b.by_transfer || 0, getText: (b) => new Intl.NumberFormat("en-IN", { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(b.by_transfer || 0) },
  { key: "bt_details", label: "By Transfer To", align: "left", width: 1.35, getText: (b) => b.by_transfer_details || "-" },
  { key: "net", label: "Net (Rs.)", align: "right", width: 0.95, isNumeric: true, getNum: (b) => b.net_amount, getText: (b) => new Intl.NumberFormat("en-IN", { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(b.net_amount || 0) },
  { key: "reference_no", label: "Reference No", align: "left", width: 1.15, getText: (b) => b.reference_no || "-" },
  { key: "tr_form_no", label: "TR Form", align: "center", width: 0.65, getText: (b) => b.tr_form_no || "-" },
  { key: "treasury_module", label: "Module", align: "center", width: 0.75, getText: (b) => b.treasury_module || "-" },
  { key: "token_no", label: "Token No", align: "left", width: 0.65, getText: (b) => b.token_no || "-" },
  { key: "token_date", label: "Token Date", align: "center", width: 0.75, getText: (b) => b.token_date || "-" },
  { key: "tv_no", label: "TV No", align: "left", width: 0.85, getText: (b) => b.tv_no || "-" },
  { key: "tv_date", label: "TV Date", align: "center", width: 0.75, getText: (b) => b.tv_date || "-" },
  { key: "cheque_no", label: "Cheque No", align: "left", width: 0.75, getText: (b) => b.cheque_no || "-" },
  { key: "treasury_passed_date", label: "Passed Date", align: "center", width: 0.78, getText: (b) => b.treasury_passed_date || "-" },
];

const DEFAULT_REGISTER_EXPORT_KEYS = [
  "sl",
  "bill_no",
  "bill_date",
  "type",
  "sanction_no",
  "hoa",
  "purpose",
  "ftos",
  "status",
  "gross",
  "by_transfer",
  "net",
  "reference_no",
  "tv_no",
  "token_no",
];

export const BillsRegisterView: React.FC<BillsRegisterViewProps> = ({
  financialYear,
  onNotify,
  onDataChanged,
  onOpenPrintPreview,
  onOpenBatchPrintPreview,
  attentionFilter,
  onClearAttentionFilter,
  onResolveAttentionItem,
  openBillId,
  onClearOpenBill,
}) => {
  const [bills, setBills] = useState<BillSummary[]>([]);
  const [registerView, setRegisterView] = useState<"ACTIVE" | "REJECTED">("ACTIVE");
  const [rejectedBills, setRejectedBills] = useState<
    Array<{
      bill_id: number;
      bill_no: string;
      bill_date: string;
      bill_type: string;
      sanction_order_no: string;
      sanction_date: string;
      hoa_accounting: string;
      financial_year: string;
      purpose_text: string;
      gp_name: string;
      total_amount: number;
      net_amount: number;
      rejected_reason: string;
      rejected_at: string;
    }>
  >([]);
  const [search, setSearch] = useState("");
  const [ftoSearch, setFtoSearch] = useState("");
  const [selectedBillTypes, setSelectedBillTypes] = useState<Set<string>>(new Set());
  const [typeMenuOpen, setTypeMenuOpen] = useState(false);
  const typeMenuRef = useRef<HTMLDivElement | null>(null);
  const [billTypes, setBillTypes] = useState<BillTypeConfig[]>([]);
  const [allotments, setAllotments] = useState<AllotmentRecord[]>([]);
  const [editingBill, setEditingBill] = useState<BillDetail | null>(null);
  const [focusTreasuryOnEdit, setFocusTreasuryOnEdit] = useState(false);
  const [historyBill, setHistoryBill] = useState<BillSummary | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<number | null>(null);
  const [selectedBillIds, setSelectedBillIds] = useState<Set<number>>(new Set());
  const [batchBusy, setBatchBusy] = useState(false);
  const [billNumbersToSelect, setBillNumbersToSelect] = useState("");
  const [bulkTargetType, setBulkTargetType] = useState("");
  const [bulkAllotmentKey, setBulkAllotmentKey] = useState("");
  const [bulkBillStatus, setBulkBillStatus] = useState("");
  const [bulkFileStatus, setBulkFileStatus] = useState("");
  const [billStatusFilter, setBillStatusFilter] = useState("");
  const [filePrepFilter, setFilePrepFilter] = useState("");
  const [billDateSort, setBillDateSort] = useState<"desc" | "asc">("desc");
  const [colFilters, setColFilters] = useState({
    bill: "",
    type: "",
    sanction: "",
    hoa: "",
    amount: "",
  });
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<PageSizeOption>(50);
  const [sortRules, setSortRules] = useState<SortRule[]>([]);
  const [showColPicker, setShowColPicker] = useState(false);
  const [selectedExportKeys, setSelectedExportKeys] = useState<string[]>(DEFAULT_REGISTER_EXPORT_KEYS);

  useEffect(() => {
    if (!typeMenuOpen) return;
    const handleOutside = (e: MouseEvent) => {
      if (typeMenuRef.current && !typeMenuRef.current.contains(e.target as Node)) {
        setTypeMenuOpen(false);
      }
    };
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setTypeMenuOpen(false);
    };
    document.addEventListener("mousedown", handleOutside);
    document.addEventListener("keydown", handleKey);
    return () => {
      document.removeEventListener("mousedown", handleOutside);
      document.removeEventListener("keydown", handleKey);
    };
  }, [typeMenuOpen]);

  useEffect(() => {
    if (!openBillId || openBillId <= 0) return;
    api
      .getBillDetail(openBillId)
      .then((detail) => {
        setEditingBill(detail);
        onClearOpenBill?.();
      })
      .catch((err) => {
        onNotify(`Failed opening bill: ${String(err)}`, "error");
        onClearOpenBill?.();
      });
  }, [openBillId]);

  const loadBills = async () => {
    try {
      const [rows, rejRows] = await Promise.all([
        api.listBills(financialYear),
        fetch(`/api/bills/rejected?fy=${encodeURIComponent(financialYear)}`)
          .then((r) => (r.ok ? r.json() : []))
          .catch(() => []),
      ]);
      setBills(rows);
      setRejectedBills(Array.isArray(rejRows) ? rejRows : []);
    } catch (err) {
      onNotify(`Failed loading bills: ${String(err)}`, "error");
    }
  };

  const handleRejectBill = async (billId: number, billNo: string) => {
    const reason = window.prompt(
      `Reject bill '${billNo}'?\n\nIts amount will be released from HOA & Allotment balances and moved to the Rejected Bills database (you can restore it anytime if marked by mistake).\n\nRejection reason (optional):`,
      ""
    );
    if (reason === null) return;
    try {
      const res = await fetch(`/api/bills/${billId}/reject`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ reason }),
      });
      if (!res.ok) throw new Error(await res.text());
      onNotify(`Bill '${billNo}' moved to Rejected Bills & balance released.`, "info");
      await loadBills();
      onDataChanged();
    } catch (err) {
      onNotify(`Reject failed: ${String(err)}`, "error");
    }
  };

  const handleRestoreRejected = async (billId: number, billNo: string) => {
    try {
      const res = await fetch(`/api/bills/${billId}/restore`, { method: "POST" });
      if (!res.ok) throw new Error(await res.text());
      onNotify(`Bill '${billNo}' restored to Active Bills & balance re-applied.`, "success");
      await loadBills();
      onDataChanged();
    } catch (err) {
      onNotify(`Restore failed: ${String(err)}`, "error");
    }
  };

  const handleExportRejected = async (format: "excel" | "pdf") => {
    try {
      const payload = {
        filename_prefix: `Rejected_Bills_${financialYear}`,
        sheet_name: "Rejected Bills",
        title: "Rejected Bills Database",
        subtitle: `Financial Year: ${financialYear === "ALL" ? "All FYs" : financialYear} · ${rejectedBills.length} Rejected Bill(s) (excluded from HOA balances)`,
        landscape: true,
        columns: [
          { label: "Bill No", align: "left" as const, width: 14 },
          { label: "Bill Date", align: "center" as const, width: 12 },
          { label: "Type", align: "left" as const, width: 12 },
          { label: "HOA", align: "left" as const, width: 26 },
          { label: "Gross (₹)", align: "right" as const, width: 14 },
          { label: "Net (₹)", align: "right" as const, width: 14 },
          { label: "Rejected Reason", align: "left" as const, width: 28 },
          { label: "Rejected At", align: "left" as const, width: 18 },
        ],
        rows: rejectedBills.map((r) => [
          r.bill_no,
          r.bill_date,
          r.bill_type,
          r.hoa_accounting,
          r.total_amount.toFixed(2),
          r.net_amount.toFixed(2),
          r.rejected_reason,
          r.rejected_at,
        ]),
        totals: [
          "TOTAL",
          `${rejectedBills.length} Bill(s)`,
          "",
          "",
          rejectedBills.reduce((s, r) => s + r.total_amount, 0).toFixed(2),
          rejectedBills.reduce((s, r) => s + r.net_amount, 0).toFixed(2),
          "",
          "",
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

  const loadAllotments = () => {
    api
      .listAllotments(financialYear)
      .then(setAllotments)
      .catch(() => {});
  };

  useEffect(() => {
    setSelectedBillIds(new Set());
    setBulkAllotmentKey("");
    setPage(1);
    loadBills();
    loadAllotments();
    api.listBillTypes().then(setBillTypes).catch((err) => onNotify(`Failed loading bill types: ${String(err)}`, "error"));
  }, [financialYear]);

  const handleEdit = async (billId: number) => {
    try {
      setEditingBill(await api.getBillDetail(billId));
    } catch (err) {
      onNotify(`Failed loading bill for edit: ${String(err)}`, "error");
    }
  };

  const handleDelete = async (billId: number, billNo: string) => {
    try {
      await api.deleteBill(billId);
      setConfirmDelete(null);
      onNotify(
        `Bill '${billNo}' deleted atomically. Allotment balances have been restored.`,
        "success"
      );
      await loadBills();
      onDataChanged();
    } catch (err) {
      onNotify(`Delete failed: ${String(err)}`, "error");
    }
  };

  const handleRegeneratePdf = async (billId: number) => {
    try {
      const res = await api.generateSanctionPdf(billId);
      onNotify(res.message, res.typst_used ? "success" : "info");
      if (res.typst_used) {
        await api.downloadSanctionPdf(billId);
      } else {
        const detail = await api.getBillDetail(billId);
        onOpenPrintPreview(detail);
      }
    } catch (err) {
      onNotify(`Sanction PDF error: ${String(err)}`, "error");
    }
  };

  const handlePreview = async (billId: number) => {
    try {
      const detail = await api.getBillDetail(billId);
      onOpenPrintPreview(detail);
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const activeExportCols = REGISTER_EXPORT_COLS.filter((c) =>
    selectedExportKeys.includes(c.key)
  );
  const fmtMoneyPlain = (v: number) =>
    new Intl.NumberFormat("en-IN", { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(v || 0);

  const handleExportRegisterCustom = async (
    rowsToExport: BillSummary[],
    format: "excel" | "pdf",
    isFiltered: boolean
  ) => {
    try {
      const cols = activeExportCols.length > 0 ? activeExportCols : REGISTER_EXPORT_COLS.slice(0, 8);
      const totals = cols.map((c, idx) => {
        if (idx === 1 || (idx === 0 && cols.length === 1)) return "TOTAL";
        if (c.key === "type") return `${rowsToExport.length} Bills`;
        if (c.isNumeric && c.getNum) {
          const sum = rowsToExport.reduce((s, b) => s + (c.getNum!(b) || 0), 0);
          return format === "pdf" ? fmtMoneyPlain(sum) : sum.toFixed(2);
        }
        return "";
      });
      const payload = {
        filename_prefix: `Bill_Register_${financialYear}${isFiltered ? "_Filtered" : ""}`,
        sheet_name: "Bill Register",
        title: "Bills Register Report",
        subtitle: `Financial Year: ${financialYear === "ALL" ? "All FYs" : financialYear}${
          selectedBillTypes.size > 0
            ? ` | Types: ${Array.from(selectedBillTypes).join(", ")}`
            : ""
        }${
          attentionFilter ? ` | Queue: ${attentionFilter.label}` : ""
        }${isFiltered ? ` | Filtered (${rowsToExport.length} bills)` : ` | Total Bills: ${rowsToExport.length}`}`,
        landscape: cols.length > 7,
        columns: cols.map((c) => ({ label: c.label, align: c.align, width: c.width })),
        rows: rowsToExport.map((b, i) =>
          cols.map((c) =>
            format === "excel" && c.isNumeric && c.getNum
              ? Number(c.getNum(b) || 0).toFixed(2)
              : c.getText(b, i)
          )
        ),
        totals,
      };
      const saved =
        format === "excel"
          ? await api.downloadReportExcel(payload)
          : await api.downloadReportPdf(payload);
      onNotify(`Downloaded ${format.toUpperCase()}: ${saved}`, "success");
    } catch (err) {
      onNotify(`${format.toUpperCase()} export failed: ${String(err)}`, "error");
    }
  };

  const handleExportRegister = () => handleExportRegisterCustom(sortedFiltered, "excel", false);
  const handleExportFilteredRegister = () => handleExportRegisterCustom(sortedFiltered, "excel", true);
  const handleExportRegisterPdf = (rowsToExport: BillSummary[], isFiltered: boolean) =>
    handleExportRegisterCustom(rowsToExport, "pdf", isFiltered);

  const attentionIdSet = attentionFilter ? new Set(attentionFilter.ids) : null;
  const filtered = bills.filter((b) => {
    if (attentionIdSet && !attentionIdSet.has(String(b.bill_id))) {
      return false;
    }
    if (selectedBillTypes.size > 0 && !selectedBillTypes.has(b.bill_type)) {
      return false;
    }
    const statusEnabled = supportsBillAndFileStatus(b.bill_type);
    const globalMatch = billMatchesGlobalSearch(b, search, statusEnabled);
    const ftoMatch = billMatchesFtoTokens(b.fto_numbers_csv, ftoSearch);
    const statusMatch = billMatchesStatusFilters(b, billStatusFilter, filePrepFilter);
    const typeDisplay = billTypes.find((t) => t.code === b.bill_type)?.display_name ?? b.bill_type;
    return (
      globalMatch &&
      ftoMatch &&
      statusMatch &&
      matchesColumnFilter(`${b.bill_no} ${b.bill_date} ${b.financial_year}`, colFilters.bill) &&
      matchesColumnFilter(`${b.bill_type} ${typeDisplay} ${b.vbgramg_bill_type || ""}`, colFilters.type) &&
      matchesColumnFilter(`${b.sanction_order_no} ${b.sanction_date}`, colFilters.sanction) &&
      matchesColumnFilter(`${b.hoa_accounting} ${b.gp_name || ""} ${b.fto_numbers_csv || ""} ${b.allotment_keys_csv}`, colFilters.hoa) &&
      matchesColumnFilter(b.total_amount, colFilters.amount)
    );
  });

  const billSortColumns: SortColumnOption<BillSummary>[] = [
    { key: "bill_date", label: "Bill Date", type: "date", getValue: (b) => b.bill_date },
    { key: "bill_no", label: "Bill No", type: "string", getValue: (b) => b.bill_no },
    { key: "gp_name", label: "GP Name", type: "string", getValue: (b) => b.gp_name },
    { key: "hoa", label: "Head of Account", type: "string", getValue: (b) => b.hoa_accounting },
    { key: "bill_type", label: "Bill Type", type: "string", getValue: (b) => b.vbgramg_bill_type || b.bill_type },
    { key: "sanction_no", label: "Sanction No", type: "string", getValue: (b) => b.sanction_order_no },
    { key: "bill_status", label: "Bill Status", type: "string", getValue: (b) => b.bill_status },
    { key: "file_prep", label: "File Prep Status", type: "string", getValue: (b) => b.file_prep_status },
    { key: "gross", label: "Gross Amount", type: "number", getValue: (b) => b.total_amount },
    { key: "net", label: "Net Amount", type: "number", getValue: (b) => b.net_amount },
  ];

  const baseDateOrdered =
    billDateSort === "desc" ? filtered : [...filtered].reverse();
  const sortedFiltered = sortRowsMultiLayer(baseDateOrdered, sortRules, billSortColumns);

  const activeColFilterCount =
    Object.values(colFilters).filter((v) => v.trim() !== "").length +
    (billStatusFilter ? 1 : 0) +
    (filePrepFilter ? 1 : 0);
  const hasActiveFilters =
    search.trim() !== "" ||
    ftoSearch.trim() !== "" ||
    billStatusFilter !== "" ||
    filePrepFilter !== "" ||
    selectedBillTypes.size > 0 ||
    activeColFilterCount > 0;
  const { visibleRows: visibleBills } = paginateRows(sortedFiltered, page, pageSize);

  const selectedBills = bills.filter((b) => selectedBillIds.has(b.bill_id));
  const selectedOrdered = selectedBills.map((b) => b.bill_id);
  const selectedSupportsStatus =
    selectedBills.length > 0 &&
    selectedBills.every((b) => supportsBillAndFileStatus(b.bill_type));
  const allFilteredSelected =
    filtered.length > 0 && filtered.every((bill) => selectedBillIds.has(bill.bill_id));

  const handleSelectPastedBillNumbers = () => {
    const requested = [...new Set(
      billNumbersToSelect.split(/[\s,;]+/).map((value) => value.trim()).filter(Boolean)
    )];
    if (requested.length === 0) {
      onNotify("Paste at least one bill number.", "error");
      return;
    }

    const ambiguous: string[] = [];
    const missing: string[] = [];
    const matchedIds: number[] = [];
    for (const billNo of requested) {
      const matches = bills.filter((bill) => bill.bill_no === billNo);
      if (matches.length > 1) {
        ambiguous.push(billNo);
      } else if (matches.length === 0) {
        missing.push(billNo);
      } else {
        matchedIds.push(matches[0].bill_id);
      }
    }
    if (ambiguous.length > 0 || missing.length > 0) {
      const reasons = [
        ambiguous.length > 0 ? `Ambiguous across financial years: ${ambiguous.join(", ")}` : "",
        missing.length > 0 ? `Not found in FY ${financialYear}: ${missing.join(", ")}` : "",
      ].filter(Boolean);
      onNotify(`No bills selected. ${reasons.join(". ")}. Choose a specific financial year and try again.`, "error");
      return;
    }

    setSelectedBillIds(new Set(matchedIds));
    setSelectedBillTypes(new Set());
    setSearch("");
    setFtoSearch("");
    setPage(1);
    onNotify(`Matched all ${matchedIds.length} bill(s) in FY ${financialYear}.`, "success");
  };

  const handleMarkByFtoNumbers = (inputText: string, clearFilterAfter: boolean) => {
    const { matchedBillIds, unmatchedTokens } = matchBillsByFtoNumbers(bills, inputText);
    if (matchedBillIds.length === 0 && unmatchedTokens.length === 0) {
      onNotify("Enter or paste at least one FTO number.", "error");
      return;
    }
    if (matchedBillIds.length === 0) {
      onNotify(
        `No bills found matching FTO(s): ${unmatchedTokens.slice(0, 5).join(", ")}${
          unmatchedTokens.length > 5 ? "..." : ""
        }`,
        "error"
      );
      return;
    }
    setSelectedBillIds((prev) => {
      const next = new Set(prev);
      matchedBillIds.forEach((id) => next.add(id));
      return next;
    });
    if (clearFilterAfter) {
      setFtoSearch("");
    }
    const warn =
      unmatchedTokens.length > 0
        ? ` (${unmatchedTokens.length} not found: ${unmatchedTokens.slice(0, 3).join(", ")}${
            unmatchedTokens.length > 3 ? "..." : ""
          })`
        : "";
    onNotify(
      `Marked ${matchedBillIds.length} bill(s) by FTO number.${warn}`,
      unmatchedTokens.length > 0 ? "info" : "success"
    );
  };

  const handleMarkVisibleFiltered = () => {
    if (filtered.length === 0) return;
    setSelectedBillIds((prev) => {
      const next = new Set(prev);
      filtered.forEach((b) => next.add(b.bill_id));
      return next;
    });
    onNotify(`Marked ${filtered.length} filtered bill(s).`, "success");
  };

  const handleBulkBillTypeChange = async () => {
    if (selectedOrdered.length === 0) return;
    if (!bulkTargetType) {
      onNotify("Choose the bill type to assign to the selected bills.", "error");
      return;
    }
    const selectedBills = bills.filter((bill) => selectedBillIds.has(bill.bill_id));
    const sourceCodes = [...new Set(selectedBills.map((bill) => bill.bill_type))];
    if (sourceCodes.length !== 1) {
      onNotify("Select bills of one current bill type at a time.", "error");
      return;
    }
    const sourceCode = sourceCodes[0];
    if (sourceCode === bulkTargetType) {
      onNotify("The selected bills already have that bill type.", "info");
      return;
    }
    const sourceName = billTypes.find((type) => type.code === sourceCode)?.display_name ?? sourceCode;
    const targetName = billTypes.find((type) => type.code === bulkTargetType)?.display_name ?? bulkTargetType;
    if (!window.confirm(`Change only these ${selectedBills.length} ${sourceName} bill(s) to ${targetName}? Other bills and the source bill type will not be changed.`)) {
      return;
    }

    setBatchBusy(true);
    try {
      const result = await api.reassignBillTypes(selectedOrdered, sourceCode, bulkTargetType);
      setSelectedBillIds(new Set());
      await loadBills();
      onDataChanged();
      onNotify(`Changed ${result.updated_count} bill(s) from ${sourceName} to ${targetName}.`, "success");
    } catch (error) {
      onNotify(`Bill-type change failed: ${String(error)}`, "error");
    } finally {
      setBatchBusy(false);
    }
  };

  const handleBulkAssignAllotment = async () => {
    if (selectedOrdered.length === 0) return;
    if (!bulkAllotmentKey) {
      onNotify("Choose an allotment to link to the selected bills.", "error");
      return;
    }
    const targetAllot = allotments.find((a) => a.allotment_key === bulkAllotmentKey);
    const label = targetAllot
      ? `${targetAllot.wbifms_allotment_id}${targetAllot.agency_name ? ` (${targetAllot.agency_name})` : ""}`
      : bulkAllotmentKey;
    if (
      !window.confirm(
        `Link allotment ${label} to all ${selectedOrdered.length} selected bill(s) for their full gross amounts? Existing allotment links on those bills will be replaced.`
      )
    ) {
      return;
    }

    setBatchBusy(true);
    try {
      let result: { updated_count: number };
      try {
        result = await api.assignAllotmentToBills(selectedOrdered, bulkAllotmentKey, false);
      } catch (err) {
        const msg = String(err);
        if (msg.includes("OVERDRAFT BLOCKED")) {
          if (
            !window.confirm(
              `${msg.replace(/^Error:\s*/, "")}\n\nProceed and allow negative remaining balance (overdraft) on this allotment?`
            )
          ) {
            return;
          }
          result = await api.assignAllotmentToBills(selectedOrdered, bulkAllotmentKey, true);
        } else {
          throw err;
        }
      }
      setSelectedBillIds(new Set());
      setBulkAllotmentKey("");
      await loadBills();
      loadAllotments();
      onDataChanged();
      onNotify(`Linked ${result.updated_count} bill(s) to allotment ${label}.`, "success");
    } catch (error) {
      onNotify(`Bulk allotment link failed: ${String(error)}`, "error");
    } finally {
      setBatchBusy(false);
    }
  };

  const handleBulkStatusUpdate = async (kind: "bill" | "file") => {
    if (selectedOrdered.length === 0) return;
    if (kind === "bill" && !bulkBillStatus) {
      onNotify("Choose a Bill Status to apply.", "error");
      return;
    }
    if (kind === "file" && !bulkFileStatus) {
      onNotify("Choose a File Preparation Status to apply.", "error");
      return;
    }
    setBatchBusy(true);
    try {
      const result = await api.bulkUpdateBillStatuses(
        selectedOrdered,
        kind === "bill" ? bulkBillStatus : undefined,
        kind === "file" ? bulkFileStatus : undefined
      );
      if (kind === "bill") setBulkBillStatus("");
      else setBulkFileStatus("");
      await loadBills();
      onDataChanged();
      onNotify(
        `Updated ${kind === "bill" ? "Bill Status" : "File Preparation Status"} for ${result.updated_count} bill(s).`,
        "success"
      );
    } catch (error) {
      onNotify(`Bulk status update failed: ${String(error)}`, "error");
    } finally {
      setBatchBusy(false);
    }
  };

  const handleDownloadVbgramgExcel = async () => {
    if (selectedOrdered.length === 0) return;
    setBatchBusy(true);
    try {
      const saved = await api.downloadVbgramgBillsExcel(selectedOrdered);
      onNotify(`Downloaded ${saved} (${selectedOrdered.length} bill(s))`, "success");
    } catch (error) {
      onNotify(`VB-G RAM-G Excel export failed: ${String(error)}`, "error");
    } finally {
      setBatchBusy(false);
    }
  };

  const toggleSelectOne = (billId: number) => {
    setSelectedBillIds((prev) => {
      const next = new Set(prev);
      if (next.has(billId)) next.delete(billId);
      else next.add(billId);
      return next;
    });
  };

  const toggleSelectAllFiltered = () => {
    setSelectedBillIds((prev) => {
      const next = new Set(prev);
      if (allFilteredSelected) {
        filtered.forEach((b) => next.delete(b.bill_id));
      } else {
        filtered.forEach((b) => next.add(b.bill_id));
      }
      return next;
    });
  };

  const handleBatchPrintPreview = async () => {
    if (selectedOrdered.length === 0) return;
    setBatchBusy(true);
    try {
      const details = await Promise.all(
        selectedOrdered.map((billId) => api.getBillDetail(billId))
      );
      onOpenBatchPrintPreview(details);
    } catch (err) {
      onNotify(`Batch print load failed: ${String(err)}`, "error");
    } finally {
      setBatchBusy(false);
    }
  };

  const handleBatchDownloadPdf = async () => {
    if (selectedOrdered.length === 0) return;
    setBatchBusy(true);
    try {
      const saved = await api.downloadBatchSanctionPdf(selectedOrdered);
      onNotify(
        `Downloaded combined Sanction Order PDF (${selectedOrdered.length} bills): ${saved}`,
        "success"
      );
    } catch (err) {
      if (String(err).includes("Typst is not installed or configured")) {
        try {
          const details = await Promise.all(
            selectedOrdered.map((billId) => api.getBillDetail(billId))
          );
          onNotify(
            "Typst is unavailable. The HTML print preview is opening; choose Print / Save PDF to create the combined PDF.",
            "info"
          );
          onOpenBatchPrintPreview(details);
        } catch (previewErr) {
          onNotify(`Batch PDF preview failed: ${String(previewErr)}`, "error");
        }
      } else {
        onNotify(`Batch PDF error: ${String(err)}`, "error");
      }
    } finally {
      setBatchBusy(false);
    }
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-navy-900">Bills Register</h2>
          <p className="text-sm text-slate-500">
            Select one or multiple bills to print or download a combined Sanction Order PDF. Deleting a bill releases allotment balances.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setShowColPicker((v) => !v)}
            className={`inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold rounded-lg border ${
              showColPicker
                ? "bg-indigo-600 text-white border-indigo-600"
                : "bg-white text-indigo-700 border-indigo-300 hover:bg-indigo-50"
            }`}
          >
            Customize Columns ({selectedExportKeys.length}/{REGISTER_EXPORT_COLS.length})
          </button>
          <button
            onClick={handleExportRegister}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 text-sm font-medium bg-emerald-700 text-white rounded-lg hover:bg-emerald-800"
          >
            <FileSpreadsheet className="w-4 h-4" />
            Export Excel (.xlsx)
          </button>
          <button
            onClick={() => void handleExportRegisterPdf(sortedFiltered, false)}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 text-sm font-medium bg-rose-700 text-white rounded-lg hover:bg-rose-800"
          >
            <FileText className="w-4 h-4" />
            Export PDF (A4)
          </button>
          {(hasActiveFilters || !!attentionFilter) && (
            <>
              <button
                onClick={handleExportFilteredRegister}
                className="inline-flex items-center gap-1.5 px-3 py-2 text-sm font-medium bg-white border border-emerald-700 text-emerald-800 rounded-lg hover:bg-emerald-50"
              >
                <FileSpreadsheet className="w-4 h-4" />
                Filtered Excel ({filtered.length})
              </button>
              <button
                onClick={() => void handleExportRegisterPdf(sortedFiltered, true)}
                className="inline-flex items-center gap-1.5 px-3 py-2 text-sm font-medium bg-white border border-rose-700 text-rose-800 rounded-lg hover:bg-rose-50"
              >
                <FileText className="w-4 h-4" />
                Filtered PDF ({filtered.length})
              </button>
            </>
          )}
        </div>
      </div>

      {/* Active vs Rejected Database Switcher */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="inline-flex rounded-xl border border-slate-300 bg-white p-1 text-xs shadow-xs">
          <button
            type="button"
            onClick={() => setRegisterView("ACTIVE")}
            className={`px-3.5 py-1.5 rounded-lg font-semibold transition-colors ${
              registerView === "ACTIVE" ? "bg-navy-900 text-white" : "text-slate-600 hover:bg-slate-100"
            }`}
          >
            Active Bills ({bills.length})
          </button>
          <button
            type="button"
            onClick={() => setRegisterView("REJECTED")}
            className={`px-3.5 py-1.5 rounded-lg font-semibold transition-colors ${
              registerView === "REJECTED" ? "bg-rose-700 text-white" : "text-rose-700 hover:bg-rose-50"
            }`}
          >
            Rejected Bills Database ({rejectedBills.length})
          </button>
        </div>
        {registerView === "REJECTED" && (
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => void handleExportRejected("excel")}
              className="inline-flex items-center gap-1 px-3 py-1.5 text-xs font-semibold bg-emerald-700 text-white rounded-lg hover:bg-emerald-800"
            >
              <FileSpreadsheet className="w-3.5 h-3.5" />
              Export Rejected Excel
            </button>
            <button
              type="button"
              onClick={() => void handleExportRejected("pdf")}
              className="inline-flex items-center gap-1 px-3 py-1.5 text-xs font-semibold bg-rose-700 text-white rounded-lg hover:bg-rose-800"
            >
              <FileText className="w-3.5 h-3.5" />
              Export Rejected PDF
            </button>
          </div>
        )}
      </div>

      {registerView === "REJECTED" ? (
        <div className="bg-white rounded-xl border border-rose-200 shadow-sm overflow-hidden">
          <div className="px-4 py-3 bg-rose-50 border-b border-rose-200 text-xs text-rose-900">
            Rejected bills are <strong>excluded from HOA Closing Balances &amp; Allotment Balances</strong> while preserving serial numbers and full audit history. Click <strong>Restore to Active</strong> if a bill was rejected by mistake.
          </div>
          <div className="overflow-x-auto">
            <table className="w-full text-xs">
              <thead className="bg-slate-50 border-b text-slate-600 uppercase">
                <tr>
                  <th className="py-2.5 px-3 text-left">Bill No / Date</th>
                  <th className="py-2.5 px-3 text-left">Type</th>
                  <th className="py-2.5 px-3 text-left">HOA</th>
                  <th className="py-2.5 px-3 text-right">Gross / Net</th>
                  <th className="py-2.5 px-3 text-left">Rejection Reason</th>
                  <th className="py-2.5 px-3 text-left">Rejected At</th>
                  <th className="py-2.5 px-3 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {rejectedBills.length === 0 ? (
                  <tr>
                    <td colSpan={7} className="py-10 text-center text-slate-400">
                      No rejected bills for this Financial Year.
                    </td>
                  </tr>
                ) : (
                  rejectedBills.map((r) => (
                    <tr key={r.bill_id} className="hover:bg-rose-50/30">
                      <td className="py-2.5 px-3">
                        <div className="font-mono font-bold text-rose-900">{r.bill_no}</div>
                        <div className="text-[11px] text-slate-500">{r.bill_date} · FY {r.financial_year}</div>
                      </td>
                      <td className="py-2.5 px-3">{r.bill_type}</td>
                      <td className="py-2.5 px-3 font-mono text-[11px]">{r.hoa_accounting}</td>
                      <td className="py-2.5 px-3 text-right font-mono">
                        <div className="font-semibold">{formatINR(r.total_amount)}</div>
                        {r.net_amount !== r.total_amount && (
                          <div className="text-[10px] text-slate-500">Net {formatINR(r.net_amount)}</div>
                        )}
                      </td>
                      <td className="py-2.5 px-3 text-slate-700 max-w-[240px]">
                        {r.rejected_reason || <span className="text-slate-400">—</span>}
                      </td>
                      <td className="py-2.5 px-3 font-mono text-[11px] text-slate-500">
                        {r.rejected_at}
                      </td>
                      <td className="py-2.5 px-3 text-right whitespace-nowrap">
                        <div className="inline-flex items-center gap-1.5">
                          <button
                            type="button"
                            onClick={() => void handleRestoreRejected(r.bill_id, r.bill_no)}
                            className="px-2.5 py-1 rounded-md border border-emerald-300 bg-emerald-50 text-emerald-800 hover:bg-emerald-100 text-[10px] font-bold"
                          >
                            Restore to Active
                          </button>
                          <button
                            type="button"
                            title="Edit rejected bill"
                            onClick={() => void handleEdit(r.bill_id)}
                            className="p-1.5 rounded border border-slate-200 text-slate-600 hover:bg-slate-100"
                          >
                            <Pencil className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>
      ) : null}

      {registerView === "ACTIVE" && attentionFilter && (
        <div className="rounded-xl border border-amber-300 bg-amber-50 px-4 py-2.5 flex items-center justify-between gap-3 text-xs text-amber-950">
          <span>
            <strong>Needs Attention Filter:</strong> {attentionFilter.label} ({filtered.length} matching bill(s) shown)
          </span>
          <button
            type="button"
            onClick={() => onClearAttentionFilter?.()}
            className="px-2.5 py-1 rounded-md bg-white border border-amber-400 font-semibold hover:bg-amber-100"
          >
            Clear Queue Filter
          </button>
        </div>
      )}

      {registerView === "ACTIVE" && showColPicker && (
        <div className="rounded-xl border border-indigo-200 bg-indigo-50/40 p-4 space-y-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span className="font-bold text-indigo-950">
              Select Columns for Excel &amp; PDF Export (All &amp; Filtered)
            </span>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => setSelectedExportKeys(REGISTER_EXPORT_COLS.map((c) => c.key))}
                className="px-2 py-1 rounded bg-white border border-indigo-200 text-indigo-700 font-semibold"
              >
                Select All
              </button>
              <button
                type="button"
                onClick={() => setSelectedExportKeys(DEFAULT_REGISTER_EXPORT_KEYS)}
                className="px-2 py-1 rounded bg-white border border-indigo-200 text-indigo-700 font-semibold"
              >
                Default + Treasury
              </button>
              <button
                type="button"
                onClick={() => setSelectedExportKeys(["sl", "bill_no", "bill_date", "hoa", "gross", "net"])}
                className="px-2 py-1 rounded bg-white border border-slate-200 text-slate-600 font-semibold"
              >
                Minimal
              </button>
            </div>
          </div>
          <div className="grid grid-cols-2 sm:grid-cols-4 md:grid-cols-6 gap-2 text-[11px]">
            {REGISTER_EXPORT_COLS.map((col) => {
              const checked = selectedExportKeys.includes(col.key);
              return (
                <label
                  key={col.key}
                  className={`inline-flex items-center gap-1.5 px-2 py-1 rounded border cursor-pointer ${
                    checked
                      ? "bg-white border-indigo-400 text-indigo-900 font-semibold"
                      : "bg-white/60 border-slate-200 text-slate-500"
                  }`}
                >
                  <input
                    type="checkbox"
                    checked={checked}
                    onChange={(e) => {
                      const on = e.target.checked;
                      setSelectedExportKeys((prev) =>
                        on
                          ? REGISTER_EXPORT_COLS.map((c) => c.key).filter(
                              (k) => prev.includes(k) || k === col.key
                            )
                          : prev.length > 1
                          ? prev.filter((k) => k !== col.key)
                          : prev
                      );
                    }}
                  />
                  <span className="truncate">{col.label}</span>
                </label>
              );
            })}
          </div>
        </div>
      )}

      {registerView === "ACTIVE" && (
      <div className="bg-white rounded-xl border border-slate-200 shadow-sm">
        <div className="p-4 border-b border-slate-200 flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-sm font-semibold text-slate-700">
              {filtered.length} Bill(s)
            </span>
            {selectedOrdered.length > 0 && (
              <div className="flex flex-wrap items-center gap-2 ml-2 pl-3 border-l border-slate-300">
                <span className="text-xs font-semibold text-teal-800 bg-teal-50 px-2 py-1 rounded">
                  {selectedOrdered.length} selected
                </span>
                <button
                  type="button"
                  disabled={batchBusy}
                  onClick={handleBatchPrintPreview}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium bg-navy-900 text-white rounded-lg hover:bg-navy-800 disabled:opacity-50"
                >
                  <Printer className="w-3.5 h-3.5" />
                  Print Selected ({selectedOrdered.length})
                </button>
                <button
                  type="button"
                  disabled={batchBusy}
                  onClick={handleBatchDownloadPdf}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium bg-teal-700 text-white rounded-lg hover:bg-teal-800 disabled:opacity-50"
                >
                  <Download className="w-3.5 h-3.5" />
                  Download Combined PDF ({selectedOrdered.length})
                </button>
                <button
                  type="button"
                  disabled={batchBusy}
                  onClick={async () => {
                    setBatchBusy(true);
                    try {
                      const res = await fetch("/api/bills/file-movement-zip", {
                        method: "POST",
                        headers: { "Content-Type": "application/json" },
                        body: JSON.stringify({ bill_ids: selectedOrdered }),
                      });
                      if (!res.ok) throw new Error(await res.text());
                      const blob = await res.blob();
                      const url = URL.createObjectURL(blob);
                      const a = document.createElement("a");
                      a.href = url;
                      a.download = `WBIFMS_File_Movement_${selectedOrdered.length}_Bills.zip`;
                      a.click();
                      URL.revokeObjectURL(url);
                      onNotify(`Downloaded File Movement ZIP (${selectedOrdered.length} bills + allotment PDFs).`, "success");
                    } catch (err) {
                      onNotify(`File Movement ZIP failed: ${String(err)}`, "error");
                    } finally {
                      setBatchBusy(false);
                    }
                  }}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium bg-teal-700 text-white rounded-lg hover:bg-teal-800 disabled:opacity-50"
                  title="ZIP bundle with each bill's Sanction Order PDF + linked Allotment Order PDFs"
                >
                  <Download className="w-3.5 h-3.5" />
                  File Movement ZIP
                </button>
                <select
                  value={bulkTargetType}
                  onChange={(event) => setBulkTargetType(event.target.value)}
                  aria-label="New bill type for selected bills"
                  className="px-2 py-1.5 text-xs border border-slate-300 rounded-lg bg-white"
                >
                  <option value="">Change type to...</option>
                  {billTypes.filter((type) => type.active).map((type) => (
                    <option key={type.code} value={type.code}>{type.display_name}</option>
                  ))}
                </select>
                <button
                  type="button"
                  disabled={batchBusy || !bulkTargetType}
                  onClick={() => void handleBulkBillTypeChange()}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium bg-amber-700 text-white rounded-lg hover:bg-amber-800 disabled:opacity-50"
                >
                  <ArrowRightLeft className="w-3.5 h-3.5" />
                  Change Type ({selectedOrdered.length})
                </button>
                <select
                  value={bulkAllotmentKey}
                  onChange={(event) => setBulkAllotmentKey(event.target.value)}
                  aria-label="Allotment to link for selected bills"
                  className="px-2 py-1.5 text-xs border border-slate-300 rounded-lg bg-white max-w-[240px]"
                >
                  <option value="">Link allotment to...</option>
                  {allotments.map((a) => (
                    <option key={a.allotment_key} value={a.allotment_key}>
                      {a.wbifms_allotment_id} · {a.hoa_accounting}
                      {a.agency_name ? ` · ${a.agency_name}` : ""} (Bal: {formatINR(a.remaining_balance)})
                    </option>
                  ))}
                </select>
                <button
                  type="button"
                  disabled={batchBusy || !bulkAllotmentKey}
                  onClick={() => void handleBulkAssignAllotment()}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium bg-indigo-700 text-white rounded-lg hover:bg-indigo-800 disabled:opacity-50"
                >
                  <Link2 className="w-3.5 h-3.5" />
                  Link Allotment ({selectedOrdered.length})
                </button>
                {selectedSupportsStatus && (
                  <>
                    <select
                      value={bulkBillStatus}
                      onChange={(event) => setBulkBillStatus(event.target.value)}
                      aria-label="Bulk Bill Status"
                      className="px-2 py-1.5 text-xs border border-slate-300 rounded-lg bg-white"
                    >
                      <option value="">Bill Status...</option>
                      {BILL_STATUS_OPTIONS.map((st) => (
                        <option key={st} value={st}>{st}</option>
                      ))}
                    </select>
                    <button
                      type="button"
                      disabled={batchBusy || !bulkBillStatus}
                      onClick={() => void handleBulkStatusUpdate("bill")}
                      className="px-2.5 py-1.5 text-xs font-medium bg-sky-700 text-white rounded-lg hover:bg-sky-800 disabled:opacity-50"
                    >
                      Set Status
                    </button>
                    <select
                      value={bulkFileStatus}
                      onChange={(event) => setBulkFileStatus(event.target.value)}
                      aria-label="Bulk File Preparation Status"
                      className="px-2 py-1.5 text-xs border border-slate-300 rounded-lg bg-white"
                    >
                      <option value="">File Prep...</option>
                      {FILE_PREP_STATUS_OPTIONS.map((st) => (
                        <option key={st} value={st}>{st}</option>
                      ))}
                    </select>
                    <button
                      type="button"
                      disabled={batchBusy || !bulkFileStatus}
                      onClick={() => void handleBulkStatusUpdate("file")}
                      className="px-2.5 py-1.5 text-xs font-medium bg-violet-700 text-white rounded-lg hover:bg-violet-800 disabled:opacity-50"
                    >
                      Set File Prep
                    </button>
                  </>
                )}
                <button
                  type="button"
                  disabled={batchBusy}
                  onClick={() => void handleDownloadVbgramgExcel()}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium bg-emerald-700 text-white rounded-lg hover:bg-emerald-800 disabled:opacity-50"
                >
                  <FileSpreadsheet className="w-3.5 h-3.5" />
                  VB-G RAM-G Excel ({selectedOrdered.length})
                </button>
                <button
                  type="button"
                  onClick={() => setSelectedBillIds(new Set())}
                  className="text-xs text-slate-500 hover:text-slate-700 underline ml-1"
                >
                  Clear
                </button>
              </div>
            )}
          </div>
          <div className="flex flex-wrap items-center gap-2 w-full sm:w-auto">
            <div className="relative" ref={typeMenuRef}>
              <button
                type="button"
                onClick={() => setTypeMenuOpen((v) => !v)}
                aria-label="Filter by Bill Type"
                title={
                  selectedBillTypes.size > 0
                    ? Array.from(selectedBillTypes)
                        .map((code) => billTypes.find((t) => t.code === code)?.display_name ?? code)
                        .join(", ")
                    : "All Bill Types"
                }
                className={`inline-flex items-center gap-2 px-3 py-1.5 text-sm border rounded-lg transition-colors ${
                  selectedBillTypes.size > 0
                    ? "bg-indigo-50 border-indigo-400 text-indigo-950 font-semibold"
                    : "bg-white border-slate-300 text-slate-900 hover:bg-slate-50"
                }`}
              >
                <span className="truncate max-w-[190px]">
                  {selectedBillTypes.size === 0
                    ? "All Bill Types"
                    : selectedBillTypes.size === 1
                    ? (() => {
                        const code = Array.from(selectedBillTypes)[0];
                        return billTypes.find((t) => t.code === code)?.display_name ?? code;
                      })()
                    : `${selectedBillTypes.size} Bill Types`}
                </span>
                <ChevronDown className="w-3.5 h-3.5 shrink-0 opacity-70" />
              </button>
              {typeMenuOpen && (
                <div className="absolute left-0 sm:left-auto sm:right-0 mt-1.5 z-50 w-72 max-w-[calc(100vw-2.5rem)] bg-white text-slate-900 border border-slate-300 rounded-xl shadow-2xl p-2 space-y-1">
                  <div className="flex items-center justify-between px-2 py-1 border-b border-slate-100">
                    <span className="text-[11px] font-bold text-slate-700 uppercase">
                      Select Bill Types
                    </span>
                    <button
                      type="button"
                      onClick={() => {
                        setSelectedBillTypes(new Set());
                        setPage(1);
                      }}
                      className="compact-control text-[11px] font-semibold text-indigo-700 hover:text-indigo-900 px-1 py-0.5"
                    >
                      All / Clear
                    </button>
                  </div>
                  <div className="max-h-64 overflow-y-auto space-y-0.5 py-0.5">
                    {billTypes.length === 0 ? (
                      <div className="px-2 py-3 text-xs text-slate-600 text-center">
                        No bill types configured.
                      </div>
                    ) : (
                      billTypes.map((type) => {
                        const checked = selectedBillTypes.has(type.code);
                        const count = bills.filter((b) => b.bill_type === type.code).length;
                        return (
                          <button
                            key={type.code}
                            type="button"
                            onClick={() => {
                              setSelectedBillTypes((prev) => {
                                const next = new Set(prev);
                                if (next.has(type.code)) next.delete(type.code);
                                else next.add(type.code);
                                return next;
                              });
                              setPage(1);
                            }}
                            className={`w-full flex items-center justify-between gap-2 px-2.5 py-2 rounded-lg text-xs text-left transition-colors ${
                              checked
                                ? "bg-indigo-50 text-indigo-950 font-semibold"
                                : "bg-white text-slate-900 hover:bg-slate-100"
                            }`}
                          >
                            <span className="flex items-center gap-2 min-w-0 flex-1">
                              {checked ? (
                                <CheckSquare className="w-4 h-4 text-indigo-600 shrink-0" />
                              ) : (
                                <Square className="w-4 h-4 text-slate-500 shrink-0" />
                              )}
                              <span className="whitespace-normal break-words leading-snug text-slate-900">
                                {type.display_name || type.code}
                              </span>
                            </span>
                            <span className="shrink-0 text-[10px] font-mono px-1.5 py-0.5 rounded bg-slate-100 text-slate-700">
                              {count}
                            </span>
                          </button>
                        );
                      })
                    )}
                  </div>
                </div>
              )}
            </div>
            <div className="relative flex-1 sm:flex-none w-full sm:w-72 min-w-[180px]">
              <Search className="w-4 h-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
              <input
                placeholder="Search Bill No, FTO No, GP, HOA..."
                value={search}
                onChange={(e) => {
                  setSearch(e.target.value);
                  setPage(1);
                }}
                className="w-full pl-9 pr-3 py-1.5 text-sm text-slate-900 bg-white border border-slate-300 rounded-lg"
              />
            </div>
          </div>
        </div>

        {selectedBillTypes.size > 0 && (
          <div className="border-b border-indigo-100 bg-indigo-50/50 px-4 py-2 flex flex-wrap items-center gap-1.5">
            <span className="text-[11px] font-semibold text-indigo-900 mr-1">
              Filtered Bill Types:
            </span>
            {Array.from(selectedBillTypes).map((code) => {
              const label = billTypes.find((t) => t.code === code)?.display_name ?? code;
              return (
                <button
                  key={code}
                  type="button"
                  onClick={() => {
                    setSelectedBillTypes((prev) => {
                      const next = new Set(prev);
                      next.delete(code);
                      return next;
                    });
                    setPage(1);
                  }}
                  className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-white border border-indigo-300 text-[11px] font-semibold text-indigo-800 hover:bg-indigo-100"
                >
                  {label}
                  <X className="w-3 h-3" />
                </button>
              );
            })}
            <button
              type="button"
              onClick={() => {
                setSelectedBillTypes(new Set());
                setPage(1);
              }}
              className="text-[11px] text-indigo-700 hover:text-indigo-900 underline ml-1"
            >
              Clear types
            </button>
          </div>
        )}

        <div className="border-b border-slate-200 bg-slate-50/70 px-4 py-2.5 flex flex-wrap items-center gap-2">
          <span className="text-xs font-semibold text-navy-900 whitespace-nowrap">
            Search / Mark by FTO No:
          </span>
          <div className="relative flex-1 w-full sm:w-auto sm:min-w-[260px] max-w-xl">
            <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              value={ftoSearch}
              onChange={(e) => {
                setFtoSearch(e.target.value);
                setPage(1);
              }}
              onPaste={(e) => {
                const pasted = e.clipboardData.getData("text");
                if (/[\r\n\t]/.test(pasted)) {
                  e.preventDefault();
                  const normalized = pasted
                    .split(/[\r\n\t,;]+/)
                    .map((s) => s.trim())
                    .filter(Boolean)
                    .join(", ");
                  setFtoSearch(normalized);
                  setPage(1);
                }
              }}
              onKeyDown={(e) => {
                if (e.key === "Enter" && ftoSearch.trim()) {
                  e.preventDefault();
                  handleMarkByFtoNumbers(ftoSearch, true);
                }
              }}
              placeholder="Type or paste 1 or more FTO numbers (from Excel column)..."
              className="w-full pl-8 pr-3 py-1.5 text-xs font-mono bg-white border border-slate-300 rounded-lg"
            />
          </div>
          <button
            type="button"
            disabled={!ftoSearch.trim() || filtered.length === 0}
            onClick={() => handleMarkByFtoNumbers(ftoSearch, true)}
            className="px-3 py-1.5 text-xs font-semibold bg-emerald-700 text-white rounded-lg hover:bg-emerald-800 disabled:opacity-40"
            title="Add all matching bills to selection and clear FTO search box so you can search the next FTO"
          >
            + Mark &amp; Next FTO
          </button>
          <button
            type="button"
            disabled={!ftoSearch.trim() || filtered.length === 0}
            onClick={() => handleMarkByFtoNumbers(ftoSearch, false)}
            className="px-3 py-1.5 text-xs font-medium bg-white border border-emerald-700 text-emerald-800 rounded-lg hover:bg-emerald-50 disabled:opacity-40"
          >
            Mark Shown ({ftoSearch.trim() ? filtered.length : 0})
          </button>
          {ftoSearch.trim() && (
            <button
              type="button"
              onClick={() => {
                setFtoSearch("");
                setPage(1);
              }}
              className="text-xs text-slate-500 hover:text-slate-800 underline"
            >
              Clear FTO
            </button>
          )}
          {search.trim() && !ftoSearch.trim() && filtered.length > 0 && !allFilteredSelected && (
            <button
              type="button"
              onClick={handleMarkVisibleFiltered}
              className="px-2.5 py-1.5 text-xs font-medium bg-teal-50 text-teal-800 border border-teal-200 rounded-lg hover:bg-teal-100"
            >
              + Mark Search Results ({filtered.length})
            </button>
          )}
        </div>

        <div className="px-4 py-2 border-b border-slate-200 bg-white">
          <MultiSortBar
            columns={billSortColumns}
            rules={sortRules}
            onChange={(rules) => {
              setSortRules(rules);
              setPage(1);
            }}
          />
        </div>

        <details className="border-b border-slate-200 px-4 py-3">
          <summary className="cursor-pointer text-xs font-semibold text-slate-700">
            Select bills by pasted bill numbers or bulk FTO list
          </summary>
          <div className="mt-3 flex flex-wrap items-end gap-3">
            <label className="w-full sm:w-auto sm:min-w-[280px] flex-1 text-xs font-medium text-slate-700">
              Paste bill numbers or FTO numbers (one per line or separated by commas)
              <textarea
                rows={3}
                value={billNumbersToSelect}
                onChange={(event) => setBillNumbersToSelect(event.target.value)}
                placeholder={"01000361122\n2026121817062814370226"}
                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 font-mono text-xs"
              />
            </label>
            <button
              type="button"
              onClick={() => handleMarkByFtoNumbers(billNumbersToSelect, false)}
              className="rounded-lg bg-emerald-700 px-3 py-2 text-xs font-semibold text-white hover:bg-emerald-800"
            >
              Add Bills Matching FTO(s)
            </button>
            <button
              type="button"
              onClick={handleSelectPastedBillNumbers}
              className="rounded-lg bg-navy-900 px-3 py-2 text-xs font-semibold text-white hover:bg-navy-800"
            >
              Match Bill Nos in FY {financialYear}
            </button>
            <p className="max-w-md text-[11px] text-slate-500">
              <strong>Add Bills Matching FTO(s)</strong> adds matching bills to your current selection so you can change their statuses in bulk. <strong>Match Bill Nos</strong> replaces the selection with exact bill numbers.
            </p>
          </div>
        </details>

        <div className="overflow-x-auto">
          <table className="w-full text-sm">
            <thead className="bg-slate-50 text-slate-600 text-xs uppercase border-b">
              <tr>
                <th className="py-2.5 pl-3 pr-2 w-9 text-center">
                  <input
                    type="checkbox"
                    checked={allFilteredSelected}
                    onChange={toggleSelectAllFiltered}
                    aria-label="Select all filtered bills"
                    className="rounded border-slate-300 accent-teal-600 cursor-pointer"
                  />
                </th>
                <th className="py-2.5 px-3 text-left">
                  <button
                    type="button"
                    onClick={() => {
                      setBillDateSort((prev) => (prev === "desc" ? "asc" : "desc"));
                      setPage(1);
                    }}
                    className="inline-flex items-center gap-1 hover:text-navy-900"
                    title="Toggle sort by Bill Date"
                  >
                    Bill No &amp; Date
                    <ArrowUpDown className="w-3 h-3" />
                    <span className="text-[10px] font-normal">
                      ({billDateSort === "desc" ? "Newest" : "Oldest"})
                    </span>
                  </button>
                </th>
                <th className="py-2.5 px-3 text-left">Type</th>
                <th className="py-2.5 px-3 text-left">Sanction Order</th>
                <th className="py-2.5 px-3 text-left">HOA / GP / FTOs</th>
                <th className="py-2.5 px-3 text-left">Bill &amp; File Status</th>
                <th className="py-2.5 px-3 text-right">Amount</th>
                <th className="py-2.5 px-3 text-right">Actions</th>
              </tr>
              <tr className="bg-slate-100/80 border-t border-slate-200">
                <th className="py-1.5 pl-3 pr-2"></th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.bill}
                    onChange={(v) => { setColFilters((c) => ({ ...c, bill: v })); setPage(1); }}
                    placeholder="Bill / Date..."
                  />
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.type}
                    onChange={(v) => { setColFilters((c) => ({ ...c, type: v })); setPage(1); }}
                    placeholder="Type..."
                  />
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.sanction}
                    onChange={(v) => { setColFilters((c) => ({ ...c, sanction: v })); setPage(1); }}
                    placeholder="Sanction..."
                  />
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.hoa}
                    onChange={(v) => { setColFilters((c) => ({ ...c, hoa: v })); setPage(1); }}
                    placeholder="HOA / GP / FTO..."
                  />
                </th>
                <th className="py-1.5 px-2">
                  <div className="space-y-1">
                    <select
                      aria-label="Filter by Bill Status"
                      value={billStatusFilter}
                      onChange={(e) => {
                        setBillStatusFilter(e.target.value);
                        setPage(1);
                      }}
                      className="w-full rounded border border-slate-300 bg-white px-1.5 py-1 text-[11px] font-normal text-slate-700"
                    >
                      <option value="">Bill: All</option>
                      {BILL_STATUS_OPTIONS.map((st) => (
                        <option key={st} value={st}>
                          Bill: {st}
                        </option>
                      ))}
                    </select>
                    <select
                      aria-label="Filter by File Preparation Status"
                      value={filePrepFilter}
                      onChange={(e) => {
                        setFilePrepFilter(e.target.value);
                        setPage(1);
                      }}
                      className="w-full rounded border border-slate-300 bg-white px-1.5 py-1 text-[11px] font-normal text-slate-700"
                    >
                      <option value="">File: All</option>
                      {FILE_PREP_STATUS_OPTIONS.map((st) => (
                        <option key={st} value={st}>
                          File: {st}
                        </option>
                      ))}
                    </select>
                  </div>
                </th>
                <th className="py-1.5 px-2">
                  <ColumnFilterInput
                    value={colFilters.amount}
                    onChange={(v) => { setColFilters((c) => ({ ...c, amount: v })); setPage(1); }}
                    placeholder="e.g. >1000"
                    alignRight
                  />
                </th>
                <th className="py-1.5 px-3"></th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {visibleBills.length === 0 ? (
                <tr>
                  <td colSpan={8} className="py-10 text-center text-slate-400">
                    {bills.length === 0 ? "No bills recorded for this Financial Year." : "No bills match your search/column filters."}
                  </td>
                </tr>
              ) : (
                visibleBills.map((b) => (
                  <tr
                    key={b.bill_id}
                    className={`hover:bg-slate-50 ${
                      selectedBillIds.has(b.bill_id) ? "bg-teal-50/40" : ""
                    }`}
                  >
                    <td className="py-2.5 pl-3 pr-2 text-center">
                      <input
                        type="checkbox"
                        checked={selectedBillIds.has(b.bill_id)}
                        onChange={() => toggleSelectOne(b.bill_id)}
                        aria-label={`Select bill ${b.bill_no}`}
                        className="rounded border-slate-300 accent-teal-600 cursor-pointer"
                      />
                    </td>
                    <td className="py-2.5 px-3">
                      <div className="font-mono font-semibold text-navy-900">
                        {b.bill_no}
                      </div>
                      <div className="text-xs text-slate-500">
                        {b.bill_date} · FY {b.financial_year}
                      </div>
                    </td>
                    <td className="py-2.5 px-3">
                      <span
                        className={`text-[11px] font-semibold px-2 py-0.5 rounded-full ${
                          b.bill_type === "EMD"
                            ? "bg-teal-100 text-teal-800"
                            : b.bill_type === "BENEFICIARY"
                            ? "bg-indigo-100 text-indigo-800"
                            : b.bill_type === "WBJIT" || b.bill_type === "WBJIT_BILLS"
                            ? "bg-amber-100 text-amber-800"
                            : b.bill_type === "MGNREGA"
                            ? "bg-emerald-100 text-emerald-800"
                            : "bg-slate-100 text-slate-700"
                        }`}
                      >
                        {billTypes.find((type) => type.code === b.bill_type)?.display_name ?? b.bill_type}
                      </span>
                      {b.vbgramg_bill_type && (
                        <div className="text-[10px] text-slate-500 mt-0.5">
                          {b.vbgramg_bill_type}
                        </div>
                      )}
                    </td>
                    <td className="py-2.5 px-3 text-xs">
                      <div className="font-mono">{b.sanction_order_no || "—"}</div>
                      <div className="text-slate-500">{b.sanction_date}</div>
                    </td>
                    <td className="py-2.5 px-3 text-xs">
                      <div className="font-mono text-slate-800">{b.hoa_accounting}</div>
                      <div className="text-slate-500 text-[11px]">
                        {b.gp_name ? <span className="font-semibold text-slate-700">{b.gp_name} · </span> : null}
                        <span className="font-mono">IDs: {b.allotment_keys_csv || "—"} ({b.beneficiary_count} payee)</span>
                      </div>
                      {b.fto_count > 0 && (
                        <div className="mt-1 flex flex-wrap items-center gap-1">
                          <span className="text-[10px] font-semibold text-emerald-800">
                            {b.fto_count} FTO(s):
                          </span>
                          {splitFtoCsv(b.fto_numbers_csv).map((fto, idx) => (
                            <span
                              key={`${b.bill_id}-fto-${idx}`}
                              className="inline-block rounded bg-emerald-50 px-1.5 py-0.5 font-mono text-[10px] text-emerald-900 border border-emerald-200"
                            >
                              {fto}
                            </span>
                          ))}
                        </div>
                      )}
                    </td>
                    <td className="py-2.5 px-3 text-xs space-y-1">
                      {supportsBillAndFileStatus(b.bill_type) ? (
                        <>
                          <div className="flex items-center gap-1.5">
                            <span
                              className={`text-[10px] font-semibold px-2 py-0.5 rounded-full ${
                                b.bill_status === "Passed"
                                  ? "bg-emerald-100 text-emerald-800"
                                  : b.bill_status === "Submitted"
                                  ? "bg-sky-100 text-sky-800"
                                  : "bg-slate-100 text-slate-700"
                              }`}
                            >
                              {b.bill_status || "Prepared"}
                            </span>
                            {b.bill_status_updated_at && (
                              <span className="text-[10px] text-slate-400">
                                {formatDateDDMMYYYY(b.bill_status_updated_at)}
                              </span>
                            )}
                          </div>
                          <div className="flex items-center gap-1.5">
                            <span
                              className={`text-[10px] font-semibold px-2 py-0.5 rounded-full ${
                                b.file_prep_status === "Done"
                                  ? "bg-teal-100 text-teal-800"
                                  : b.file_prep_status === "Send Today"
                                  ? "bg-amber-100 text-amber-800"
                                  : "bg-rose-50 text-rose-700"
                              }`}
                            >
                              File: {b.file_prep_status || "Pending"}
                            </span>
                            {b.file_prep_status_updated_at && (
                              <span className="text-[10px] text-slate-400">
                                {formatDateDDMMYYYY(b.file_prep_status_updated_at)}
                              </span>
                            )}
                          </div>
                        </>
                      ) : (
                        <span className="text-slate-300">—</span>
                      )}
                    </td>
                    <td className="py-2.5 px-3 text-right font-mono font-semibold text-slate-900">
                      {formatINR(b.total_amount)}
                      {b.net_amount !== b.total_amount && (
                        <div className="text-[10px] font-normal text-slate-500">
                          Net {formatINR(b.net_amount)}
                        </div>
                      )}
                    </td>
                    <td className="py-2.5 px-3">
                      <div className="flex flex-wrap items-center justify-end gap-1.5">
                        {attentionFilter?.key === "pending-treasury" && (
                          <button
                            type="button"
                            onClick={async () => {
                              try {
                                const detail = await api.getBillDetail(b.bill_id);
                                setFocusTreasuryOnEdit(true);
                                setEditingBill(detail);
                              } catch (err) {
                                onNotify(String(err), "error");
                              }
                            }}
                            className="px-2 py-1 rounded-md border border-amber-400 bg-amber-50 text-amber-900 hover:bg-amber-100 text-[10px] font-bold"
                            title="Manually enter Token No, TV No, Reference No, Cheque No"
                          >
                            Enter Treasury
                          </button>
                        )}
                        {attentionFilter?.key === "duplicate-bills" && (
                          <>
                            <button
                              type="button"
                              onClick={async () => {
                                try {
                                  await api.saveAttentionResolution({
                                    category: "duplicate-bills",
                                    entity_key: String(b.bill_id),
                                    resolution: "duplicate",
                                    note: `Marked Duplicate from queue (${b.bill_no})`,
                                  });
                                  onNotify(`Bill '${b.bill_no}' marked as Duplicate & removed from queue.`, "info");
                                  onResolveAttentionItem?.("duplicate-bills", b.bill_id);
                                  onDataChanged();
                                } catch (err) {
                                  onNotify(String(err), "error");
                                }
                              }}
                              className="px-2 py-1 rounded-md border border-rose-300 bg-rose-50 text-rose-800 hover:bg-rose-100 text-[10px] font-bold"
                            >
                              Duplicate
                            </button>
                            <button
                              type="button"
                              onClick={async () => {
                                try {
                                  await api.saveAttentionResolution({
                                    category: "duplicate-bills",
                                    entity_key: String(b.bill_id),
                                    resolution: "not_duplicate",
                                    note: `Marked Not Duplicate from queue (${b.bill_no})`,
                                  });
                                  onNotify(`Bill '${b.bill_no}' marked as Not Duplicate & resolved.`, "success");
                                  onResolveAttentionItem?.("duplicate-bills", b.bill_id);
                                  onDataChanged();
                                } catch (err) {
                                  onNotify(String(err), "error");
                                }
                              }}
                              className="px-2 py-1 rounded-md border border-emerald-300 bg-emerald-50 text-emerald-800 hover:bg-emerald-100 text-[10px] font-bold"
                            >
                              Not Duplicate
                            </button>
                          </>
                        )}
                        {attentionFilter?.key === "fy-date-mismatch" && (
                          <button
                            type="button"
                            onClick={async () => {
                              try {
                                await api.saveAttentionResolution({
                                  category: "fy-date-mismatch",
                                  entity_key: String(b.bill_id),
                                  resolution: "resolved",
                                  note: `Resolved FY mismatch from queue (${b.bill_no})`,
                                });
                                onNotify(`FY mismatch for '${b.bill_no}' marked resolved.`, "success");
                                onResolveAttentionItem?.("fy-date-mismatch", b.bill_id);
                                onDataChanged();
                              } catch (err) {
                                onNotify(String(err), "error");
                              }
                            }}
                            className="px-2 py-1 rounded-md border border-emerald-300 bg-emerald-50 text-emerald-800 hover:bg-emerald-100 text-[10px] font-bold"
                          >
                            Mark Resolved
                          </button>
                        )}
                        <button
                          title="Edit bill"
                          onClick={() => {
                            setFocusTreasuryOnEdit(false);
                            handleEdit(b.bill_id);
                          }}
                          className="p-1.5 rounded-md border border-slate-200 text-slate-600 hover:bg-slate-100"
                        >
                          <Pencil className="w-3.5 h-3.5" />
                        </button>
                        <button
                          type="button"
                          title="Clone bill (duplicate with incremented Bill No)"
                          onClick={async () => {
                            try {
                              const detail = await api.getBillDetail(b.bill_id);
                              const bumpedNo = detail.bill_no.replace(/(\d+)$/, (m) =>
                                String(Number(m) + 1).padStart(m.length, "0")
                              );
                              const suggestedNo =
                                bumpedNo === detail.bill_no ? `${detail.bill_no}-COPY` : bumpedNo;
                              const nextNo = window.prompt(
                                `Clone Bill '${detail.bill_no}' as new Bill No:`,
                                suggestedNo
                              );
                              if (!nextNo?.trim()) return;
                              await api.createBill({
                                bill_no: nextNo.trim(),
                                bill_date: formatDateDDMMYYYY(new Date().toLocaleDateString("en-GB")),
                                bill_type: detail.bill_type,
                                sanction_order_no: detail.sanction_order_no,
                                sanction_date: formatDateDDMMYYYY(new Date().toLocaleDateString("en-GB")),
                                hoa_accounting: detail.hoa_accounting,
                                financial_year: detail.financial_year,
                                purpose_text: detail.purpose_text,
                                gp_name: detail.gp_name,
                                vbgramg_bill_type: detail.vbgramg_bill_type,
                                deduction_mode: detail.deduction_mode,
                                it_deduction: detail.it_deduction,
                                cess_deduction: detail.cess_deduction,
                                cgst_deduction: detail.cgst_deduction,
                                sgst_deduction: detail.sgst_deduction,
                                sd_deduction: detail.sd_deduction,
                                by_transfer: detail.by_transfer || 0,
                                by_transfers: (detail.by_transfers || []).map((bt) => ({
                                  amount: bt.amount,
                                  transfer_to: bt.transfer_to,
                                })),
                                gross_amount_override: detail.gross_amount_override || 0,
                                beneficiaries: detail.beneficiaries.map((bn) => ({
                                  beneficiary_name: bn.beneficiary_name,
                                  amount: bn.amount,
                                  grn_number: bn.grn_number,
                                  challan_no: bn.challan_no,
                                  challan_date: bn.challan_date,
                                })),
                                ftos: (detail.ftos || []).map((f) => ({
                                  fto_no: f.fto_no,
                                  fto_amount: f.fto_amount,
                                })),
                                allotment_charges: [],
                                allow_overdraft: true,
                              });
                              onNotify(`Cloned '${detail.bill_no}' → '${nextNo.trim()}'.`, "success");
                              await loadBills();
                              onDataChanged();
                            } catch (err) {
                              onNotify(`Clone failed: ${String(err)}`, "error");
                            }
                          }}
                          className="p-1.5 rounded-md border border-teal-200 text-teal-700 hover:bg-teal-50 text-[10px] font-bold"
                        >
                          Copy
                        </button>
                        <button
                          title="Bill change history"
                          onClick={() => setHistoryBill(b)}
                          className="p-1.5 rounded-md border border-slate-200 text-slate-600 hover:bg-slate-100"
                        >
                          <History className="w-3.5 h-3.5" />
                        </button>
                        <button
                          title="Print Preview / A4 PDF View"
                          onClick={() => handlePreview(b.bill_id)}
                          className="p-1.5 rounded-md border border-slate-200 text-slate-600 hover:bg-slate-100"
                        >
                          <Printer className="w-3.5 h-3.5" />
                        </button>
                        <button
                          title="Download Sanction Order PDF"
                          onClick={() => handleRegeneratePdf(b.bill_id)}
                          className="p-1.5 rounded-md border border-teal-200 text-teal-700 hover:bg-teal-50"
                        >
                          <Download className="w-3.5 h-3.5" />
                        </button>

                        <button
                          type="button"
                          title="Mark bill as Rejected (releases HOA & Allotment balance; preserved in Rejected Bills DB)"
                          onClick={() => void handleRejectBill(b.bill_id, b.bill_no)}
                          className="px-2 py-1 rounded-md border border-rose-200 text-rose-700 hover:bg-rose-50 text-[10px] font-bold"
                        >
                          Reject
                        </button>
                        {confirmDelete === b.bill_id ? (
                          <div className="flex items-center gap-1 ml-1">
                            <button
                              onClick={() => handleDelete(b.bill_id, b.bill_no)}
                              className="px-2 py-1 text-xs font-semibold bg-red-600 text-white rounded"
                            >
                              Confirm
                            </button>
                            <button
                              onClick={() => setConfirmDelete(null)}
                              className="px-2 py-1 text-xs bg-slate-200 text-slate-700 rounded"
                            >
                              No
                            </button>
                          </div>
                        ) : (
                          <button
                            title="Delete Bill (Cascade)"
                            onClick={() => setConfirmDelete(b.bill_id)}
                            className="p-1.5 rounded-md border border-red-200 text-red-600 hover:bg-red-50"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </div>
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
          activeFilterCount={activeColFilterCount + (selectedBillTypes.size > 0 ? 1 : 0)}
          onClearFilters={() => {
            setColFilters({ bill: "", type: "", sanction: "", hoa: "", amount: "" });
            setSelectedBillTypes(new Set());
            setBillStatusFilter("");
            setFilePrepFilter("");
            setPage(1);
          }}
        />
      </div>
      )}

      {editingBill && (
        <BillEditModal
          bill={editingBill}
          billTypes={billTypes}
          initialFocusTreasury={focusTreasuryOnEdit}
          onClose={() => {
            setEditingBill(null);
            setFocusTreasuryOnEdit(false);
          }}
          onNotify={onNotify}
          onSaved={(saved) => {
            setEditingBill(null);
            setFocusTreasuryOnEdit(false);
            onNotify(`Bill '${saved.bill_no}' updated. Allotment balances recalculated.`, "success");
            void loadBills();
            onDataChanged();
          }}
        />
      )}
      {historyBill && (
        <BillAuditHistoryModal
          billId={historyBill.bill_id}
          billNo={historyBill.bill_no}
          onClose={() => setHistoryBill(null)}
          onNotify={onNotify}
          onRestored={() => {
            void loadBills();
            onDataChanged();
          }}
        />
      )}
    </div>
  );
};
