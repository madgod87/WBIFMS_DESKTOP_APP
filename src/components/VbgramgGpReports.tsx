import React, { useEffect, useMemo, useState } from "react";
import {
  CheckSquare,
  Download,
  Eye,
  FileCheck2,
  FileSpreadsheet,
  FileText,
  RefreshCw,
  Search,
  SlidersHorizontal,
  Square,
  TableProperties,
  X,
} from "lucide-react";
import { api } from "../api/client";
import type {
  ReportPdfColumn,
  ReportPdfStyle,
  VbgramgGpAllotmentExpReport,
  VbgramgGpAllotmentExpRow,
  VbgramgGpAllotmentItem,
  VbgramgGpBillItem,
  VbgramgGpFtoItem,
  VbgramgGpStatusReport,
  VbgramgGpStatusRow,
} from "../types/wbifms";
import { formatDateDDMMYYYY, formatINR } from "../utils/format";
import { PdfStyleToggle, usePdfStyle } from "./PdfStyleToggle";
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

function fmtNum(v: number): string {
  return new Intl.NumberFormat("en-IN", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(Number.isFinite(v) ? v : 0);
}

interface ExportColumnDef<R> {
  key: string;
  label: string;
  pdfLabel?: string;
  align: "left" | "right" | "center";
  width: number;
  getCell: (row: R) => string;
  getTotal?: (rows: R[], fallbackTotalRow?: R | null) => string;
}

interface ColumnPickerProps {
  columns: { key: string; label: string }[];
  selectedKeys: string[];
  onChange: (keys: string[]) => void;
  title?: string;
}

const ColumnSelectionPanel: React.FC<ColumnPickerProps> = ({
  columns,
  selectedKeys,
  onChange,
  title = "Select Columns for Export (Excel & PDF)",
}) => {
  const [open, setOpen] = useState(false);

  const toggle = (key: string) => {
    if (selectedKeys.includes(key)) {
      if (selectedKeys.length <= 1) return;
      onChange(selectedKeys.filter((k) => k !== key));
    } else {
      const next = columns
        .map((c) => c.key)
        .filter((k) => selectedKeys.includes(k) || k === key);
      onChange(next);
    }
  };

  return (
    <div className="bg-slate-50 border border-slate-200 rounded-xl p-3 space-y-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <button
          type="button"
          onClick={() => setOpen((v) => !v)}
          className="inline-flex items-center gap-2 text-xs font-semibold text-slate-800 hover:text-indigo-700"
        >
          <SlidersHorizontal className="w-3.5 h-3.5 text-indigo-600" />
          {title} ({selectedKeys.length} of {columns.length} selected)
          <span className="text-[11px] font-normal text-indigo-600 underline">
            {open ? "Hide" : "Customize Columns"}
          </span>
        </button>
        <div className="flex items-center gap-2 text-[11px]">
          <button
            type="button"
            onClick={() => onChange(columns.map((c) => c.key))}
            className="px-2 py-0.5 rounded bg-white border border-slate-300 text-slate-700 hover:bg-slate-100"
          >
            Select All
          </button>
          <button
            type="button"
            onClick={() => onChange([columns[0].key])}
            className="px-2 py-0.5 rounded bg-white border border-slate-300 text-slate-700 hover:bg-slate-100"
          >
            Clear Extras
          </button>
        </div>
      </div>

      {open && (
        <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-1.5 pt-2 border-t border-slate-200">
          {columns.map((col) => {
            const checked = selectedKeys.includes(col.key);
            return (
              <button
                key={col.key}
                type="button"
                onClick={() => toggle(col.key)}
                className={`flex items-center gap-1.5 px-2 py-1.5 rounded-lg border text-left text-[11px] transition-colors ${
                  checked
                    ? "bg-indigo-50 border-indigo-300 text-indigo-950 font-medium"
                    : "bg-white border-slate-200 text-slate-500 hover:bg-slate-100"
                }`}
              >
                {checked ? (
                  <CheckSquare className="w-3.5 h-3.5 text-indigo-600 shrink-0" />
                ) : (
                  <Square className="w-3.5 h-3.5 text-slate-400 shrink-0" />
                )}
                <span className="truncate">{col.label}</span>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
};

async function exportDynamicTable<R>(
  format: "pdf" | "excel",
  opts: {
    filenamePrefix: string;
    sheetName: string;
    title: string;
    subtitle: string;
    allColumns: ExportColumnDef<R>[];
    selectedKeys: string[];
    rows: R[];
    totalsRow?: R | null;
    landscape?: boolean;
    pdfStyle?: ReportPdfStyle;
  }
): Promise<string> {
  const activeCols = opts.allColumns.filter((c) => opts.selectedKeys.includes(c.key));
  const pdfCols: ReportPdfColumn[] = activeCols.map((c) => ({
    label: c.pdfLabel || c.label,
    align: c.align,
    width: c.width,
  }));
  const bodyRows = opts.rows.map((r) => activeCols.map((c) => c.getCell(r)));
  const totals = activeCols.map((c, idx) => {
    if (c.getTotal) return c.getTotal(opts.rows, opts.totalsRow);
    return idx === 0 ? "TOTAL" : "";
  });

  if (format === "pdf") {
    return api.downloadReportPdf({
      filename_prefix: opts.filenamePrefix,
      title: opts.title,
      subtitle: opts.subtitle,
      landscape: opts.landscape ?? activeCols.length >= 6,
      style: opts.pdfStyle ?? "classic",
      columns: pdfCols,
      rows: bodyRows,
      totals,
    });
  }
  return api.downloadReportExcel({
    filename_prefix: opts.filenamePrefix,
    sheet_name: opts.sheetName,
    title: opts.title,
    subtitle: opts.subtitle,
    landscape: opts.landscape ?? activeCols.length >= 6,
    columns: pdfCols,
    rows: bodyRows,
    totals,
  });
}

// ---------------------------------------------------------------------------
// Drilldown Modal for Bills, FTOs, or Allotments
// ---------------------------------------------------------------------------
type DrilldownState =
  | { kind: "bills"; gp: string; rows: VbgramgGpBillItem[] }
  | { kind: "ftos"; gp: string; rows: VbgramgGpFtoItem[] }
  | { kind: "allotments"; gp: string; rows: VbgramgGpAllotmentItem[] };

interface DrilldownModalProps {
  state: DrilldownState;
  financialYear: string;
  onClose: () => void;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}

const DrilldownModal: React.FC<DrilldownModalProps> = ({
  state,
  financialYear,
  onClose,
  onNotify,
}) => {
  const [pdfStyle, setPdfStyle] = usePdfStyle();
  const [search, setSearch] = useState("");
  const [quickFilter, setQuickFilter] = useState<string>("ALL");
  const [sortRules, setSortRules] = useState<SortRule[]>([]);
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<PageSizeOption>(50);

  const billSortCols: SortColumnOption<VbgramgGpBillItem>[] = [
    { key: "gp", label: "GP Name", type: "string", getValue: (r) => r.gp_name },
    { key: "bill_no", label: "Bill No", type: "string", getValue: (r) => r.bill_no },
    { key: "bill_date", label: "Bill Date", type: "date", getValue: (r) => r.bill_date },
    { key: "cat", label: "Category", type: "string", getValue: (r) => r.category },
    { key: "status", label: "Bill Status", type: "string", getValue: (r) => r.bill_status },
    { key: "file", label: "File Prep", type: "string", getValue: (r) => r.file_prep_status },
    { key: "amt", label: "Gross Amt", type: "number", getValue: (r) => r.total_amount },
  ];

  const ftoSortCols: SortColumnOption<VbgramgGpFtoItem>[] = [
    { key: "gp", label: "GP Name", type: "string", getValue: (r) => r.gp_name },
    { key: "fto_no", label: "FTO No", type: "string", getValue: (r) => r.fto_no },
    { key: "bill_no", label: "Bill No", type: "string", getValue: (r) => r.bill_no },
    { key: "bill_date", label: "Bill Date", type: "date", getValue: (r) => r.bill_date },
    { key: "status", label: "Bill Status", type: "string", getValue: (r) => r.bill_status },
    { key: "file", label: "File Prep", type: "string", getValue: (r) => r.file_prep_status },
    { key: "amt", label: "FTO Amount", type: "number", getValue: (r) => r.fto_amount },
  ];

  const allotSortCols: SortColumnOption<VbgramgGpAllotmentItem>[] = [
    { key: "gp", label: "GP Name", type: "string", getValue: (r) => r.gp_name },
    { key: "cat", label: "Category", type: "string", getValue: (r) => r.category },
    { key: "id", label: "Allotment ID", type: "string", getValue: (r) => r.wbifms_allotment_id },
    { key: "date", label: "Date", type: "date", getValue: (r) => r.allotment_date },
    { key: "amt", label: "Net Allotted", type: "number", getValue: (r) => r.net_allotted },
  ];

  const filteredBills = useMemo(() => {
    if (state.kind !== "bills") return [];
    const q = search.trim().toLowerCase();
    const base = state.rows.filter((b) => {
      if (quickFilter === "SUBMITTED" && b.bill_status !== "Submitted") return false;
      if (quickFilter === "PASSED" && b.bill_status !== "Passed") return false;
      if (quickFilter === "PREPARED" && (b.bill_status || "Prepared") !== "Prepared") return false;
      if (quickFilter === "FILE_PENDING" && (b.file_prep_status || "Pending") !== "Pending") return false;
      if (quickFilter === "FILE_SEND_TODAY" && b.file_prep_status !== "Send Today") return false;
      if (quickFilter === "FILE_READY_SUBMITTED" && !(b.file_prep_status === "Done" && b.bill_status === "Submitted")) return false;
      if (quickFilter === "FILE_DONE" && b.file_prep_status !== "Done") return false;
      if (!q) return true;
      return [
        b.gp_name,
        b.bill_no,
        b.sanction_order_no,
        b.hoa_accounting,
        b.vbgramg_bill_type,
        b.fto_numbers_csv,
        b.category,
        b.bill_status,
        b.file_prep_status,
      ].some((v) => v.toLowerCase().includes(q));
    });
    return sortRowsMultiLayer(base, sortRules, billSortCols);
  }, [state, search, quickFilter, sortRules]);

  const filteredFtos = useMemo(() => {
    if (state.kind !== "ftos") return [];
    const q = search.trim().toLowerCase();
    const base = state.rows.filter((f) => {
      if (quickFilter === "FTO_PENDING" && (f.file_prep_status || "Pending") !== "Pending") return false;
      if (quickFilter === "SEND_TODAY" && f.file_prep_status !== "Send Today") return false;
      if (quickFilter === "DONE" && f.file_prep_status !== "Done") return false;
      if (!q) return true;
      return [
        f.gp_name,
        f.fto_no,
        f.bill_no,
        f.sanction_order_no,
        f.hoa_accounting,
        f.bill_status,
        f.file_prep_status,
      ].some((v) => v.toLowerCase().includes(q));
    });
    return sortRowsMultiLayer(base, sortRules, ftoSortCols);
  }, [state, search, quickFilter, sortRules]);

  const filteredAllots = useMemo(() => {
    if (state.kind !== "allotments") return [];
    const q = search.trim().toLowerCase();
    const base = state.rows.filter((a) => {
      if (quickFilter !== "ALL" && a.category !== quickFilter) return false;
      if (!q) return true;
      return [
        a.gp_name,
        a.wbifms_allotment_id,
        a.hoa_accounting,
        a.memo_no,
        a.agency_name,
        a.category,
      ].some((v) => v.toLowerCase().includes(q));
    });
    return sortRowsMultiLayer(base, sortRules, allotSortCols);
  }, [state, search, quickFilter, sortRules]);

  const activeCount =
    state.kind === "bills"
      ? filteredBills.length
      : state.kind === "ftos"
        ? filteredFtos.length
        : filteredAllots.length;

  const pagedBills = paginateRows(filteredBills, page, pageSize);
  const pagedFtos = paginateRows(filteredFtos, page, pageSize);
  const pagedAllots = paginateRows(filteredAllots, page, pageSize);

  const exportDrilldown = async (format: "pdf" | "excel") => {
    try {
      const gpLabel = state.gp === "ALL" ? "All_GPs" : state.gp.replace(/[^0-9A-Za-z_-]/g, "_");
      const titleSuffix = state.gp === "ALL" ? "All GPs" : `${state.gp} GP`;
      let saved = "";

      if (state.kind === "bills") {
        const cols: ExportColumnDef<VbgramgGpBillItem>[] = [
          { key: "gp", label: "GP Name", align: "left", width: 1.2, getCell: (r) => r.gp_name },
          { key: "cat", label: "Cat", align: "center", width: 0.7, getCell: (r) => r.category },
          { key: "bill_no", label: "Bill No", align: "left", width: 1.0, getCell: (r) => r.bill_no },
          { key: "date", label: "Bill Date", align: "center", width: 0.85, getCell: (r) => formatDateDDMMYYYY(r.bill_date) },
          { key: "hoa", label: "Head of Account", align: "left", width: 1.7, getCell: (r) => r.hoa_accounting },
          { key: "btype", label: "Bill Type", align: "left", width: 1.0, getCell: (r) => r.vbgramg_bill_type || "-" },
          { key: "status", label: "Bill Status", align: "center", width: 0.8, getCell: (r) => r.bill_status || "Prepared" },
          { key: "file", label: "File Prep", align: "center", width: 0.85, getCell: (r) => r.file_prep_status || "Pending" },
          { key: "ftos", label: "FTO Numbers", align: "left", width: 1.6, getCell: (r) => r.fto_numbers_csv || "-" },
          {
            key: "amt",
            label: "Bill Amt (Rs.)",
            align: "right",
            width: 1.0,
            getCell: (r) => fmtNum(r.total_amount),
            getTotal: (rows) => fmtNum(rows.reduce((s, x) => s + x.total_amount, 0)),
          },
        ];
        saved = await exportDynamicTable(format, {
          filenamePrefix: `VBGRAMG_Bills_List_${gpLabel}_${financialYear}`,
          sheetName: "Bills List",
          title: `VB-G RAM-G Bills List (${titleSuffix})`,
          subtitle: `Financial Year: ${financialYear} | Bills Shown: ${filteredBills.length}`,
          allColumns: cols,
          selectedKeys: cols.map((c) => c.key),
          rows: filteredBills,
          landscape: true,
          pdfStyle,
        });
      } else if (state.kind === "ftos") {
        const cols: ExportColumnDef<VbgramgGpFtoItem>[] = [
          { key: "gp", label: "GP Name", align: "left", width: 1.2, getCell: (r) => r.gp_name },
          { key: "fto", label: "FTO Number", align: "left", width: 1.8, getCell: (r) => r.fto_no },
          { key: "bill", label: "Bill No", align: "left", width: 1.0, getCell: (r) => r.bill_no },
          { key: "date", label: "Bill Date", align: "center", width: 0.85, getCell: (r) => formatDateDDMMYYYY(r.bill_date) },
          { key: "hoa", label: "HOA", align: "left", width: 1.6, getCell: (r) => r.hoa_accounting },
          { key: "status", label: "Bill Status", align: "center", width: 0.85, getCell: (r) => r.bill_status || "Prepared" },
          { key: "file", label: "File Prep", align: "center", width: 0.85, getCell: (r) => r.file_prep_status || "Pending" },
          {
            key: "amt",
            label: "FTO Amt (Rs.)",
            align: "right",
            width: 1.0,
            getCell: (r) => fmtNum(r.fto_amount),
            getTotal: (rows) => fmtNum(rows.reduce((s, x) => s + x.fto_amount, 0)),
          },
        ];
        saved = await exportDynamicTable(format, {
          filenamePrefix: `VBGRAMG_FTO_List_${gpLabel}_${financialYear}`,
          sheetName: "FTO List",
          title: `VB-G RAM-G FTO List (${titleSuffix})`,
          subtitle: `Financial Year: ${financialYear} | FTOs Shown: ${filteredFtos.length}`,
          allColumns: cols,
          selectedKeys: cols.map((c) => c.key),
          rows: filteredFtos,
          landscape: true,
          pdfStyle,
        });
      } else {
        const cols: ExportColumnDef<VbgramgGpAllotmentItem>[] = [
          { key: "gp", label: "GP Name", align: "left", width: 1.3, getCell: (r) => r.gp_name },
          { key: "cat", label: "Category", align: "center", width: 0.75, getCell: (r) => r.category },
          { key: "id", label: "Allotment ID", align: "left", width: 1.4, getCell: (r) => r.wbifms_allotment_id },
          { key: "hoa", label: "Head of Account", align: "left", width: 1.8, getCell: (r) => r.hoa_accounting },
          { key: "date", label: "Date", align: "center", width: 0.85, getCell: (r) => r.allotment_date },
          { key: "memo", label: "Memo", align: "left", width: 0.9, getCell: (r) => r.memo_no || "-" },
          {
            key: "amt",
            label: "Net Allotted (Rs.)",
            align: "right",
            width: 1.1,
            getCell: (r) => fmtNum(r.net_allotted),
            getTotal: (rows) => fmtNum(rows.reduce((s, x) => s + x.net_allotted, 0)),
          },
        ];
        saved = await exportDynamicTable(format, {
          filenamePrefix: `VBGRAMG_Allotments_List_${gpLabel}_${financialYear}`,
          sheetName: "Allotments List",
          title: `VB-G RAM-G Allotments List (${titleSuffix})`,
          subtitle: `Financial Year: ${financialYear} | Allotments Shown: ${filteredAllots.length}`,
          allColumns: cols,
          selectedKeys: cols.map((c) => c.key),
          rows: filteredAllots,
          landscape: true,
          pdfStyle,
        });
      }
      onNotify(`Exported drilldown ${format.toUpperCase()}: ${saved}`, "success");
    } catch (err) {
      onNotify(`Drilldown export failed: ${String(err)}`, "error");
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-slate-950/70 p-4 flex items-center justify-center"
      role="dialog"
      aria-modal="true"
    >
      <div className="w-full max-w-6xl max-h-[90vh] bg-white rounded-2xl shadow-2xl border border-slate-200 flex flex-col overflow-hidden">
        <div className="px-5 py-3.5 border-b border-slate-200 bg-slate-50 flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="font-bold text-navy-900 text-base">
              {state.kind === "bills"
                ? "Bills Drilldown List"
                : state.kind === "ftos"
                  ? "FTO Drilldown List"
                  : "Allotments Drilldown List"}{" "}
              — {state.gp === "ALL" ? "All GPs" : state.gp} ({activeCount})
            </h3>
            <p className="text-xs text-slate-500">
              Filter, multi-sort, and export this list to Excel or A4 PDF.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <PdfStyleToggle value={pdfStyle} onChange={setPdfStyle} />
            <button
              type="button"
              onClick={() => void exportDrilldown("excel")}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-emerald-700 text-white rounded-lg hover:bg-emerald-800"
            >
              <FileSpreadsheet className="w-3.5 h-3.5" />
              Export Excel
            </button>
            <button
              type="button"
              onClick={() => void exportDrilldown("pdf")}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-rose-700 text-white rounded-lg hover:bg-rose-800"
            >
              <FileText className="w-3.5 h-3.5" />
              Export PDF
            </button>
            <button
              type="button"
              onClick={onClose}
              className="p-1.5 rounded-lg hover:bg-slate-200 text-slate-600"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        <div className="p-3 border-b border-slate-200 space-y-2 bg-white">
          <div className="flex flex-wrap items-center gap-2 justify-between">
            <div className="flex flex-wrap items-center gap-1.5">
              {state.kind === "bills" &&
                [
                  ["ALL", "All Bills"],
                  ["SUBMITTED", "Submitted"],
                  ["PASSED", "Passed"],
                  ["PREPARED", "Prepared"],
                  ["FILE_PENDING", "File Pending"],
                  ["FILE_SEND_TODAY", "Send Today"],
                  ["FILE_READY_SUBMITTED", "Ready (Submitted + Done)"],
                  ["FILE_DONE", "All File Done"],
                ].map(([val, lbl]) => (
                  <button
                    key={val}
                    type="button"
                    onClick={() => {
                      setQuickFilter(val);
                      setPage(1);
                    }}
                    className={`px-2.5 py-1 rounded-md text-xs font-medium border ${
                      quickFilter === val
                        ? "bg-indigo-600 text-white border-indigo-600"
                        : "bg-white text-slate-700 border-slate-300 hover:bg-slate-50"
                    }`}
                  >
                    {lbl}
                  </button>
                ))}
              {state.kind === "ftos" &&
                [
                  ["ALL", "All FTOs"],
                  ["FTO_PENDING", "Hard Copy Pending"],
                  ["SEND_TODAY", "Send Today"],
                  ["DONE", "Done"],
                ].map(([val, lbl]) => (
                  <button
                    key={val}
                    type="button"
                    onClick={() => {
                      setQuickFilter(val);
                      setPage(1);
                    }}
                    className={`px-2.5 py-1 rounded-md text-xs font-medium border ${
                      quickFilter === val
                        ? "bg-indigo-600 text-white border-indigo-600"
                        : "bg-white text-slate-700 border-slate-300 hover:bg-slate-50"
                    }`}
                  >
                    {lbl}
                  </button>
                ))}
              {state.kind === "allotments" &&
                ["ALL", "OTHERS", "SC", "ST"].map((cat) => (
                  <button
                    key={cat}
                    type="button"
                    onClick={() => {
                      setQuickFilter(cat);
                      setPage(1);
                    }}
                    className={`px-2.5 py-1 rounded-md text-xs font-medium border ${
                      quickFilter === cat
                        ? "bg-indigo-600 text-white border-indigo-600"
                        : "bg-white text-slate-700 border-slate-300 hover:bg-slate-50"
                    }`}
                  >
                    {cat === "ALL" ? "All Categories" : cat}
                  </button>
                ))}
            </div>
            <div className="relative w-full sm:w-72">
              <Search className="w-3.5 h-3.5 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
              <input
                type="text"
                value={search}
                onChange={(e) => {
                  setSearch(e.target.value);
                  setPage(1);
                }}
                placeholder="Search GP, Bill, FTO, HOA..."
                className="w-full pl-8 pr-3 py-1.5 text-xs border border-slate-300 rounded-lg"
              />
            </div>
          </div>

          {state.kind === "bills" && (
            <MultiSortBar columns={billSortCols} rules={sortRules} onChange={setSortRules} />
          )}
          {state.kind === "ftos" && (
            <MultiSortBar columns={ftoSortCols} rules={sortRules} onChange={setSortRules} />
          )}
          {state.kind === "allotments" && (
            <MultiSortBar columns={allotSortCols} rules={sortRules} onChange={setSortRules} />
          )}
        </div>

        <div className="flex-1 overflow-auto">
          {state.kind === "bills" && (
            <table className="w-full text-xs">
              <thead className="bg-slate-50 border-b text-slate-600 uppercase sticky top-0">
                <tr>
                  <th className="py-2 px-3 text-left">GP Name</th>
                  <th className="py-2 px-2 text-center">Cat</th>
                  <th className="py-2 px-3 text-left">Bill No & Date</th>
                  <th className="py-2 px-3 text-left">HOA</th>
                  <th className="py-2 px-2 text-left">Type</th>
                  <th className="py-2 px-2 text-center">Bill Status</th>
                  <th className="py-2 px-2 text-center">File Prep</th>
                  <th className="py-2 px-3 text-left">FTOs</th>
                  <th className="py-2 px-3 text-right">Amount</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {pagedBills.visibleRows.map((b) => (
                  <tr key={`${b.bill_id}-${b.category}`} className="hover:bg-slate-50">
                    <td className="py-2 px-3 font-semibold">{b.gp_name}</td>
                    <td className="py-2 px-2 text-center font-mono">{b.category}</td>
                    <td className="py-2 px-3">
                      <div className="font-mono font-semibold">{b.bill_no}</div>
                      <div className="text-[11px] text-slate-500">{formatDateDDMMYYYY(b.bill_date)}</div>
                    </td>
                    <td className="py-2 px-3 font-mono">{b.hoa_accounting}</td>
                    <td className="py-2 px-2">{b.vbgramg_bill_type || "-"}</td>
                    <td className="py-2 px-2 text-center font-semibold">{b.bill_status || "Prepared"}</td>
                    <td className="py-2 px-2 text-center font-semibold">{b.file_prep_status || "Pending"}</td>
                    <td className="py-2 px-3 font-mono text-[11px] max-w-[220px] truncate" title={b.fto_numbers_csv}>
                      {b.fto_numbers_csv || "-"} ({b.fto_count})
                    </td>
                    <td className="py-2 px-3 text-right font-mono font-semibold">{formatINR(b.total_amount)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}

          {state.kind === "ftos" && (
            <table className="w-full text-xs">
              <thead className="bg-slate-50 border-b text-slate-600 uppercase sticky top-0">
                <tr>
                  <th className="py-2 px-3 text-left">GP Name</th>
                  <th className="py-2 px-3 text-left">FTO Number</th>
                  <th className="py-2 px-3 text-left">Bill No & Date</th>
                  <th className="py-2 px-3 text-left">HOA</th>
                  <th className="py-2 px-2 text-center">Bill Status</th>
                  <th className="py-2 px-2 text-center">File Prep</th>
                  <th className="py-2 px-3 text-right">FTO Amount</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {pagedFtos.visibleRows.map((f, idx) => (
                  <tr key={`${f.fto_no}-${f.bill_id}-${idx}`} className="hover:bg-slate-50">
                    <td className="py-2 px-3 font-semibold">{f.gp_name}</td>
                    <td className="py-2 px-3 font-mono font-semibold text-navy-900">{f.fto_no}</td>
                    <td className="py-2 px-3">
                      <div className="font-mono">{f.bill_no}</div>
                      <div className="text-[11px] text-slate-500">{formatDateDDMMYYYY(f.bill_date)}</div>
                    </td>
                    <td className="py-2 px-3 font-mono">{f.hoa_accounting}</td>
                    <td className="py-2 px-2 text-center">{f.bill_status || "Prepared"}</td>
                    <td className="py-2 px-2 text-center">{f.file_prep_status || "Pending"}</td>
                    <td className="py-2 px-3 text-right font-mono font-semibold">{formatINR(f.fto_amount)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}

          {state.kind === "allotments" && (
            <table className="w-full text-xs">
              <thead className="bg-slate-50 border-b text-slate-600 uppercase sticky top-0">
                <tr>
                  <th className="py-2 px-3 text-left">GP Name</th>
                  <th className="py-2 px-2 text-center">Category</th>
                  <th className="py-2 px-3 text-left">Allotment ID</th>
                  <th className="py-2 px-3 text-left">HOA</th>
                  <th className="py-2 px-2 text-center">Date</th>
                  <th className="py-2 px-3 text-left">Memo</th>
                  <th className="py-2 px-3 text-right">Net Allotted</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {pagedAllots.visibleRows.map((a) => (
                  <tr key={a.allotment_key} className="hover:bg-slate-50">
                    <td className="py-2 px-3 font-semibold">{a.gp_name}</td>
                    <td className="py-2 px-2 text-center font-mono">{a.category}</td>
                    <td className="py-2 px-3 font-mono">{a.wbifms_allotment_id}</td>
                    <td className="py-2 px-3 font-mono">{a.hoa_accounting}</td>
                    <td className="py-2 px-2 text-center">{a.allotment_date}</td>
                    <td className="py-2 px-3">{a.memo_no || "-"}</td>
                    <td className="py-2 px-3 text-right font-mono font-semibold">{formatINR(a.net_allotted)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>

        <TablePagination
          totalRows={activeCount}
          page={page}
          pageSize={pageSize}
          onPageChange={setPage}
          onPageSizeChange={setPageSize}
        />
      </div>
    </div>
  );
};

// ---------------------------------------------------------------------------
// 1. GP-Wise Allotment, Expenditure & Unspent Balance (OTHERS, SC, ST, Total)
// ---------------------------------------------------------------------------
export const VbgramgGpAllotmentReportView: React.FC<{
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}> = ({ financialYear, onNotify }) => {
  const [pdfStyle, setPdfStyle] = usePdfStyle();
  const [report, setReport] = useState<VbgramgGpAllotmentExpReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [search, setSearch] = useState("");
  const [gpFilter, setGpFilter] = useState("");
  const [sortRules, setSortRules] = useState<SortRule[]>([]);
  const [drilldown, setDrilldown] = useState<DrilldownState | null>(null);

  const exportCols: ExportColumnDef<VbgramgGpAllotmentExpRow>[] = useMemo(
    () => [
      { key: "gp", label: "GP Name", align: "left", width: 1.5, getCell: (r) => r.gp_name, getTotal: () => "TOTAL" },
      { key: "o_allot", label: "OTHERS (101) Allotment", align: "right", width: 1.0, getCell: (r) => fmtNum(r.others_allotted), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.others_allotted, 0)) },
      { key: "o_exp", label: "OTHERS (101) Expenditure", align: "right", width: 1.0, getCell: (r) => fmtNum(r.others_expenditure), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.others_expenditure, 0)) },
      { key: "o_bal", label: "OTHERS (101) Unspent", align: "right", width: 1.0, getCell: (r) => fmtNum(r.others_unspent), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.others_unspent, 0)) },
      { key: "sc_allot", label: "SC (789) Allotment", align: "right", width: 0.95, getCell: (r) => fmtNum(r.sc_allotted), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.sc_allotted, 0)) },
      { key: "sc_exp", label: "SC (789) Expenditure", align: "right", width: 0.95, getCell: (r) => fmtNum(r.sc_expenditure), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.sc_expenditure, 0)) },
      { key: "sc_bal", label: "SC (789) Unspent", align: "right", width: 0.95, getCell: (r) => fmtNum(r.sc_unspent), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.sc_unspent, 0)) },
      { key: "st_allot", label: "ST (796) Allotment", align: "right", width: 0.95, getCell: (r) => fmtNum(r.st_allotted), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.st_allotted, 0)) },
      { key: "st_exp", label: "ST (796) Expenditure", align: "right", width: 0.95, getCell: (r) => fmtNum(r.st_expenditure), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.st_expenditure, 0)) },
      { key: "st_bal", label: "ST (796) Unspent", align: "right", width: 0.95, getCell: (r) => fmtNum(r.st_unspent), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.st_unspent, 0)) },
      { key: "t_allot", label: "Total Allotment", align: "right", width: 1.05, getCell: (r) => fmtNum(r.total_allotted), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.total_allotted, 0)) },
      { key: "t_exp", label: "Total Expenditure", align: "right", width: 1.05, getCell: (r) => fmtNum(r.total_expenditure), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.total_expenditure, 0)) },
      { key: "t_bal", label: "Total Unspent", align: "right", width: 1.05, getCell: (r) => fmtNum(r.total_unspent), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.total_unspent, 0)) },
      { key: "allots", label: "Allotment Count", align: "right", width: 0.6, getCell: (r) => String(r.allotment_count), getTotal: (rows) => String(rows.reduce((s, r) => s + r.allotment_count, 0)) },
      { key: "bills", label: "Bill Count", align: "right", width: 0.6, getCell: (r) => String(r.bill_count), getTotal: (rows) => String(rows.reduce((s, r) => s + r.bill_count, 0)) },
    ],
    []
  );

  const [selectedCols, setSelectedCols] = useState<string[]>(() => exportCols.map((c) => c.key));

  const sortColumns: SortColumnOption<VbgramgGpAllotmentExpRow>[] = useMemo(
    () => [
      { key: "gp", label: "GP Name", type: "string", getValue: (r) => r.gp_name },
      { key: "t_allot", label: "Total Allotment", type: "number", getValue: (r) => r.total_allotted },
      { key: "t_exp", label: "Total Exp", type: "number", getValue: (r) => r.total_expenditure },
      { key: "t_bal", label: "Total Unspent", type: "number", getValue: (r) => r.total_unspent },
      { key: "o_bal", label: "OTHERS Unspent", type: "number", getValue: (r) => r.others_unspent },
      { key: "sc_bal", label: "SC Unspent", type: "number", getValue: (r) => r.sc_unspent },
      { key: "st_bal", label: "ST Unspent", type: "number", getValue: (r) => r.st_unspent },
      { key: "bills", label: "Bills Count", type: "number", getValue: (r) => r.bill_count },
    ],
    []
  );

  const load = async () => {
    setLoading(true);
    try {
      setReport(await api.getVbgramgGpAllotmentReport(financialYear));
    } catch (err) {
      onNotify(`Failed loading GP Allotment/Expenditure report: ${String(err)}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
  }, [financialYear]);

  const filtered = useMemo(() => {
    if (!report) return [];
    const q = search.trim().toLowerCase();
    const base = report.rows.filter((r) => {
      const globalMatch = !q || r.gp_name.toLowerCase().includes(q);
      return globalMatch && matchesColumnFilter(r.gp_name, gpFilter);
    });
    return sortRowsMultiLayer(base, sortRules, sortColumns);
  }, [report, search, gpFilter, sortRules, sortColumns]);

  const totals = useMemo(() => {
    return filtered.reduce(
      (acc, r) => ({
        gp_name: "TOTAL",
        others_allotted: acc.others_allotted + r.others_allotted,
        others_expenditure: acc.others_expenditure + r.others_expenditure,
        others_unspent: acc.others_unspent + r.others_unspent,
        sc_allotted: acc.sc_allotted + r.sc_allotted,
        sc_expenditure: acc.sc_expenditure + r.sc_expenditure,
        sc_unspent: acc.sc_unspent + r.sc_unspent,
        st_allotted: acc.st_allotted + r.st_allotted,
        st_expenditure: acc.st_expenditure + r.st_expenditure,
        st_unspent: acc.st_unspent + r.st_unspent,
        total_allotted: acc.total_allotted + r.total_allotted,
        total_expenditure: acc.total_expenditure + r.total_expenditure,
        total_unspent: acc.total_unspent + r.total_unspent,
        allotment_count: acc.allotment_count + r.allotment_count,
        bill_count: acc.bill_count + r.bill_count,
      }),
      {
        gp_name: "TOTAL",
        others_allotted: 0,
        others_expenditure: 0,
        others_unspent: 0,
        sc_allotted: 0,
        sc_expenditure: 0,
        sc_unspent: 0,
        st_allotted: 0,
        st_expenditure: 0,
        st_unspent: 0,
        total_allotted: 0,
        total_expenditure: 0,
        total_unspent: 0,
        allotment_count: 0,
        bill_count: 0,
      }
    );
  }, [filtered]);

  const isFiltered = search.trim() !== "" || gpFilter.trim() !== "";

  const handleExport = async (format: "pdf" | "excel", onlyFiltered: boolean) => {
    if (!report) return;
    const rowsToUse = onlyFiltered ? filtered : sortRowsMultiLayer(report.rows, sortRules, sortColumns);
    try {
      const saved = await exportDynamicTable(format, {
        filenamePrefix: `VBGRAMG_GP_Allotment_Exp_${financialYear}${onlyFiltered ? "_Filtered" : ""}`,
        sheetName: "GP Allotment Exp",
        title: "VB-G RAM-G GP-Wise Allotment, Expenditure & Unspent Balance (OTHERS / SC / ST)",
        subtitle: `FY: ${financialYear} | HOAs: OTHERS (40-2505-02-101-011-00-31-02-V), SC (...789...), ST (...796...) | GPs: ${rowsToUse.length}`,
        allColumns: exportCols,
        selectedKeys: selectedCols,
        rows: rowsToUse,
        landscape: true,
        pdfStyle,
      });
      onNotify(`Downloaded ${saved}`, "success");
    } catch (err) {
      onNotify(`Export failed: ${String(err)}`, "error");
    }
  };

  const utilPct =
    totals.total_allotted > 0
      ? Math.min(100, Math.max(0, (totals.total_expenditure / totals.total_allotted) * 100))
      : 0;

  return (
    <div className="space-y-4">
      {/* Modern Hero Header */}
      <div className="rounded-2xl bg-gradient-to-r from-navy-900 via-slate-800 to-emerald-900 text-white p-5 shadow-md space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div>
            <div className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-white/15 border border-white/20 text-[10px] font-bold uppercase tracking-wider text-emerald-200 mb-2">
              <TableProperties className="w-3 h-3" />
              VB-G RAM-G · Category Breakdown
            </div>
            <h3 className="text-xl font-bold tracking-tight">
              VB-G RAM-G GP-Wise Allotment, Expenditure &amp; Unspent Balance
            </h3>
            <p className="text-xs text-slate-200/90 mt-1">
              Split by <span className="font-semibold text-sky-200">OTHERS (101)</span> ·{" "}
              <span className="font-semibold text-indigo-200">SC (789)</span> ·{" "}
              <span className="font-semibold text-violet-200">ST (796)</span> · FY{" "}
              <span className="font-mono font-semibold text-white">{financialYear}</span>. Click any GP&apos;s Allotments or Bills count to drill down.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => void load()}
              className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-semibold bg-white/10 hover:bg-white/20 border border-white/25 rounded-lg"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
              Refresh
            </button>
            <PdfStyleToggle value={pdfStyle} onChange={setPdfStyle} darkBg />
            <button
              type="button"
              disabled={!report}
              onClick={() => void handleExport("excel", false)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-emerald-500 hover:bg-emerald-600 text-white rounded-lg shadow-sm disabled:opacity-50"
            >
              <FileSpreadsheet className="w-3.5 h-3.5" />
              Export Excel
            </button>
            <button
              type="button"
              disabled={!report}
              onClick={() => void handleExport("pdf", false)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-rose-500 hover:bg-rose-600 text-white rounded-lg shadow-sm disabled:opacity-50"
            >
              <FileText className="w-3.5 h-3.5" />
              Export PDF
            </button>
            {isFiltered && report && (
              <>
                <button
                  type="button"
                  onClick={() => void handleExport("excel", true)}
                  className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-semibold bg-white text-emerald-800 rounded-lg hover:bg-emerald-50"
                >
                  <Download className="w-3 h-3" />
                  Filtered Excel ({filtered.length})
                </button>
                <button
                  type="button"
                  onClick={() => void handleExport("pdf", true)}
                  className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-semibold bg-white text-rose-800 rounded-lg hover:bg-rose-50"
                >
                  <Download className="w-3 h-3" />
                  Filtered PDF ({filtered.length})
                </button>
              </>
            )}
          </div>
        </div>

        {/* Executive KPI Cards */}
        <div className="grid grid-cols-2 lg:grid-cols-4 gap-3 pt-1">
          <div className="rounded-xl bg-white/10 border border-white/15 p-3">
            <div className="text-[10px] font-bold uppercase tracking-wider text-sky-200">Total Allotment</div>
            <div className="text-lg font-bold font-mono text-white mt-0.5">{formatINR(totals.total_allotted)}</div>
            <div className="text-[11px] text-slate-300 mt-0.5">{totals.allotment_count} allotment(s) · {filtered.length} GPs</div>
          </div>
          <div className="rounded-xl bg-white/10 border border-white/15 p-3">
            <div className="text-[10px] font-bold uppercase tracking-wider text-amber-200">Total Expenditure</div>
            <div className="text-lg font-bold font-mono text-white mt-0.5">{formatINR(totals.total_expenditure)}</div>
            <div className="text-[11px] text-slate-300 mt-0.5">{totals.bill_count} active bill(s)</div>
          </div>
          <div className="rounded-xl bg-white/10 border border-white/15 p-3">
            <div className="text-[10px] font-bold uppercase tracking-wider text-emerald-200">Total Unspent Balance</div>
            <div className={`text-lg font-bold font-mono mt-0.5 ${totals.total_unspent < 0 ? "text-rose-300" : "text-emerald-300"}`}>
              {formatINR(totals.total_unspent)}
            </div>
            <div className="text-[11px] text-slate-300 mt-0.5">Available across all categories</div>
          </div>
          <div className="rounded-xl bg-white/10 border border-white/15 p-3">
            <div className="flex items-center justify-between text-[10px] font-bold uppercase tracking-wider text-teal-200">
              <span>Utilization</span>
              <span className="font-mono text-white">{utilPct.toFixed(1)}%</span>
            </div>
            <div className="h-2 rounded-full bg-white/20 overflow-hidden mt-2.5">
              <div className="h-full rounded-full bg-emerald-400 transition-all" style={{ width: `${utilPct}%` }} />
            </div>
            {report && (
              <div className="flex items-center gap-2 mt-2">
                <button
                  type="button"
                  onClick={() => setDrilldown({ kind: "bills", gp: "ALL", rows: report.drilldown_bills })}
                  className="text-[10px] font-semibold px-2 py-0.5 rounded bg-white/15 hover:bg-white/25 text-white"
                >
                  All Bills ({report.drilldown_bills.length})
                </button>
                <button
                  type="button"
                  onClick={() => setDrilldown({ kind: "allotments", gp: "ALL", rows: report.drilldown_allotments })}
                  className="text-[10px] font-semibold px-2 py-0.5 rounded bg-white/15 hover:bg-white/25 text-white"
                >
                  All Allotments ({report.drilldown_allotments.length})
                </button>
              </div>
            )}
          </div>
        </div>
      </div>

      <ColumnSelectionPanel
        columns={exportCols.map((c) => ({ key: c.key, label: c.label }))}
        selectedKeys={selectedCols}
        onChange={setSelectedCols}
      />

      <div className="bg-white rounded-2xl border border-slate-200 shadow-sm overflow-hidden">
        <div className="p-3.5 border-b border-slate-200 bg-slate-50/60 flex flex-wrap items-center justify-between gap-3">
          <div className="relative w-full sm:w-72">
            <Search className="w-4 h-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search GP name..."
              className="w-full pl-9 pr-3 py-1.5 text-xs border border-slate-300 rounded-lg bg-white"
            />
          </div>
          <MultiSortBar columns={sortColumns} rules={sortRules} onChange={setSortRules} />
        </div>

        <div className="overflow-x-auto">
          <table className="w-full text-xs">
            <thead className="text-white">
              <tr className="bg-navy-900 uppercase text-[10.5px] tracking-wide">
                <th rowSpan={2} className="sticky left-0 z-10 bg-navy-900 py-2.5 px-3 text-left border-r border-slate-700 min-w-[160px]">
                  GP Name
                </th>
                <th colSpan={3} className="py-1.5 px-2 text-center border-r border-slate-700 bg-sky-800">
                  OTHERS (101)
                </th>
                <th colSpan={3} className="py-1.5 px-2 text-center border-r border-slate-700 bg-indigo-800">
                  SC (789)
                </th>
                <th colSpan={3} className="py-1.5 px-2 text-center border-r border-slate-700 bg-violet-800">
                  ST (796)
                </th>
                <th colSpan={3} className="py-1.5 px-2 text-center border-r border-slate-700 bg-emerald-800">
                  TOTAL (ALL CATEGORIES)
                </th>
                <th rowSpan={2} className="py-2.5 px-2.5 text-center bg-navy-900">
                  View Details
                </th>
              </tr>
              <tr className="bg-slate-800 border-t border-slate-700 text-[10.5px]">
                <th className="py-1.5 px-2 text-right">Allotment</th>
                <th className="py-1.5 px-2 text-right">Expenditure</th>
                <th className="py-1.5 px-2 text-right border-r border-slate-700">Unspent</th>
                <th className="py-1.5 px-2 text-right">Allotment</th>
                <th className="py-1.5 px-2 text-right">Expenditure</th>
                <th className="py-1.5 px-2 text-right border-r border-slate-700">Unspent</th>
                <th className="py-1.5 px-2 text-right">Allotment</th>
                <th className="py-1.5 px-2 text-right">Expenditure</th>
                <th className="py-1.5 px-2 text-right border-r border-slate-700">Unspent</th>
                <th className="py-1.5 px-2 text-right">Allotment</th>
                <th className="py-1.5 px-2 text-right">Expenditure</th>
                <th className="py-1.5 px-2 text-right border-r border-slate-700">Unspent</th>
              </tr>
              <tr className="bg-slate-100 text-slate-700 border-b border-slate-200">
                <th className="sticky left-0 z-10 bg-slate-100 py-1 px-2 border-r border-slate-200">
                  <ColumnFilterInput value={gpFilter} onChange={setGpFilter} placeholder="Filter GP..." />
                </th>
                <th colSpan={13}></th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100 font-mono">
              {loading ? (
                <tr>
                  <td colSpan={14} className="py-10 text-center text-slate-400 font-sans">
                    Loading GP-wise allotment &amp; expenditure report...
                  </td>
                </tr>
              ) : filtered.length === 0 ? (
                <tr>
                  <td colSpan={14} className="py-10 text-center text-slate-400 font-sans">
                    No VB-G RAM-G GP data found for this Financial Year.
                  </td>
                </tr>
              ) : (
                <>
                  {filtered.map((r, i) => (
                    <tr key={r.gp_name} className={`hover:bg-emerald-50/40 transition-colors ${i % 2 === 1 ? "bg-slate-50/70" : "bg-white"}`}>
                      <td className={`sticky left-0 z-10 py-2 px-3 font-sans font-semibold text-navy-900 border-r border-slate-200 ${i % 2 === 1 ? "bg-slate-50" : "bg-white"}`}>
                        {r.gp_name}
                      </td>
                      <td className="py-2 px-2 text-right">{fmtNum(r.others_allotted)}</td>
                      <td className="py-2 px-2 text-right text-amber-700">{fmtNum(r.others_expenditure)}</td>
                      <td className={`py-2 px-2 text-right font-semibold border-r border-slate-100 ${r.others_unspent < 0 ? "text-rose-600" : "text-emerald-700"}`}>
                        {fmtNum(r.others_unspent)}
                      </td>
                      <td className="py-2 px-2 text-right">{fmtNum(r.sc_allotted)}</td>
                      <td className="py-2 px-2 text-right text-amber-700">{fmtNum(r.sc_expenditure)}</td>
                      <td className={`py-2 px-2 text-right font-semibold border-r border-slate-100 ${r.sc_unspent < 0 ? "text-rose-600" : "text-emerald-700"}`}>
                        {fmtNum(r.sc_unspent)}
                      </td>
                      <td className="py-2 px-2 text-right">{fmtNum(r.st_allotted)}</td>
                      <td className="py-2 px-2 text-right text-amber-700">{fmtNum(r.st_expenditure)}</td>
                      <td className={`py-2 px-2 text-right font-semibold border-r border-slate-100 ${r.st_unspent < 0 ? "text-rose-600" : "text-emerald-700"}`}>
                        {fmtNum(r.st_unspent)}
                      </td>
                      <td className="py-2 px-2 text-right font-semibold">{fmtNum(r.total_allotted)}</td>
                      <td className="py-2 px-2 text-right text-amber-700 font-semibold">{fmtNum(r.total_expenditure)}</td>
                      <td className={`py-2 px-2 text-right font-bold border-r border-slate-100 ${r.total_unspent < 0 ? "text-rose-600" : "text-emerald-700"}`}>
                        {fmtNum(r.total_unspent)}
                      </td>
                      <td className="py-1.5 px-2 font-sans text-center whitespace-nowrap">
                        <div className="inline-flex items-center gap-1">
                          <button
                            type="button"
                            onClick={() =>
                              setDrilldown({
                                kind: "allotments",
                                gp: r.gp_name,
                                rows: (report?.drilldown_allotments || []).filter(
                                  (a) => a.gp_name === r.gp_name
                                ),
                              })
                            }
                            className="px-1.5 py-0.5 rounded bg-teal-50 border border-teal-200 text-teal-800 hover:bg-teal-100 text-[11px] font-medium"
                          >
                            Allots ({r.allotment_count})
                          </button>
                          <button
                            type="button"
                            onClick={() =>
                              setDrilldown({
                                kind: "bills",
                                gp: r.gp_name,
                                rows: (report?.drilldown_bills || []).filter(
                                  (b) => b.gp_name === r.gp_name
                                ),
                              })
                            }
                            className="px-1.5 py-0.5 rounded bg-indigo-50 border border-indigo-200 text-indigo-800 hover:bg-indigo-100 text-[11px] font-medium"
                          >
                            Bills ({r.bill_count})
                          </button>
                        </div>
                      </td>
                    </tr>
                  ))}
                  <tr className="bg-slate-100 font-bold border-t-2 border-slate-300">
                    <td className="py-2.5 px-3 font-sans">TOTAL ({filtered.length} GPs)</td>
                    <td className="py-2.5 px-2 text-right">{fmtNum(totals.others_allotted)}</td>
                    <td className="py-2.5 px-2 text-right">{fmtNum(totals.others_expenditure)}</td>
                    <td className="py-2.5 px-2 text-right">{fmtNum(totals.others_unspent)}</td>
                    <td className="py-2.5 px-2 text-right">{fmtNum(totals.sc_allotted)}</td>
                    <td className="py-2.5 px-2 text-right">{fmtNum(totals.sc_expenditure)}</td>
                    <td className="py-2.5 px-2 text-right">{fmtNum(totals.sc_unspent)}</td>
                    <td className="py-2.5 px-2 text-right">{fmtNum(totals.st_allotted)}</td>
                    <td className="py-2.5 px-2 text-right">{fmtNum(totals.st_expenditure)}</td>
                    <td className="py-2.5 px-2 text-right">{fmtNum(totals.st_unspent)}</td>
                    <td className="py-2.5 px-2 text-right">{fmtNum(totals.total_allotted)}</td>
                    <td className="py-2.5 px-2 text-right">{fmtNum(totals.total_expenditure)}</td>
                    <td className="py-2.5 px-2 text-right">{fmtNum(totals.total_unspent)}</td>
                    <td className="py-2.5 px-2 text-center font-sans text-[11px]">
                      {totals.allotment_count} / {totals.bill_count}
                    </td>
                  </tr>
                </>
              )}
            </tbody>
          </table>
        </div>
      </div>

      {drilldown && (
        <DrilldownModal
          state={drilldown}
          financialYear={financialYear}
          onClose={() => setDrilldown(null)}
          onNotify={onNotify}
        />
      )}
    </div>
  );
};

// ---------------------------------------------------------------------------
// 2. GP-Wise FTO & Bill Status / Hard Copy Tracker
// ---------------------------------------------------------------------------
export const VbgramgGpStatusReportView: React.FC<{
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}> = ({ financialYear, onNotify }) => {
  const [pdfStyle, setPdfStyle] = usePdfStyle();
  const [report, setReport] = useState<VbgramgGpStatusReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [search, setSearch] = useState("");
  const [gpFilter, setGpFilter] = useState("");
  const [quickFilter, setQuickFilter] = useState<"ALL" | "PENDING" | "SEND_TODAY" | "SUBMITTED">("ALL");
  const [sortRules, setSortRules] = useState<SortRule[]>([]);
  const [drilldown, setDrilldown] = useState<DrilldownState | null>(null);

  const exportCols: ExportColumnDef<VbgramgGpStatusRow>[] = useMemo(
    () => [
      { key: "gp", label: "GP Name", align: "left", width: 1.5, getCell: (r) => r.gp_name, getTotal: () => "TOTAL" },
      { key: "ftos", label: "Total FTO Count", align: "right", width: 0.7, getCell: (r) => String(r.fto_count), getTotal: (rows) => String(rows.reduce((s, r) => s + r.fto_count, 0)) },
      { key: "bills", label: "Total Bill Count", align: "right", width: 0.7, getCell: (r) => String(r.bill_count), getTotal: (rows) => String(rows.reduce((s, r) => s + r.bill_count, 0)) },
      { key: "bill_amt", label: "Total Bill Amount (Rs.)", align: "right", width: 1.05, getCell: (r) => fmtNum(r.total_bill_amount), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.total_bill_amount, 0)) },
      { key: "sub_cnt", label: "Submitted Bills (Count)", align: "right", width: 0.72, getCell: (r) => String(r.submitted_bill_count), getTotal: (rows) => String(rows.reduce((s, r) => s + r.submitted_bill_count, 0)) },
      { key: "sub_amt", label: "Submitted Bills Amount (Rs.)", align: "right", width: 1.05, getCell: (r) => fmtNum(r.submitted_bill_amount), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.submitted_bill_amount, 0)) },
      { key: "pass_cnt", label: "Passed Bills (Count)", align: "right", width: 0.72, getCell: (r) => String(r.passed_bill_count), getTotal: (rows) => String(rows.reduce((s, r) => s + r.passed_bill_count, 0)) },
      { key: "pass_amt", label: "Passed Bills Amount (Rs.)", align: "right", width: 1.05, getCell: (r) => fmtNum(r.passed_bill_amount), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.passed_bill_amount, 0)) },
      { key: "fto_pend_cnt", label: "FTO Hard Copy Pending (Count)", align: "right", width: 0.78, getCell: (r) => String(r.fto_hard_copy_pending_count), getTotal: (rows) => String(rows.reduce((s, r) => s + r.fto_hard_copy_pending_count, 0)) },
      { key: "fto_pend_amt", label: "FTO Hard Copy Pending Amount (Rs.)", align: "right", width: 1.08, getCell: (r) => fmtNum(r.fto_hard_copy_pending_amount), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.fto_hard_copy_pending_amount, 0)) },
      { key: "bill_pend_cnt", label: "Bill Hard Copy Pending (Count)", align: "right", width: 0.78, getCell: (r) => String(r.bill_hard_copy_pending_count), getTotal: (rows) => String(rows.reduce((s, r) => s + r.bill_hard_copy_pending_count, 0)) },
      { key: "bill_pend_amt", label: "Bill Hard Copy Pending Amount (Rs.)", align: "right", width: 1.08, getCell: (r) => fmtNum(r.bill_hard_copy_pending_amount), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.bill_hard_copy_pending_amount, 0)) },
      { key: "bill_rdy_cnt", label: "Bill Hard Copy Ready — Submitted & Done (Count)", align: "right", width: 0.82, getCell: (r) => String(r.bill_hard_copy_ready_count), getTotal: (rows) => String(rows.reduce((s, r) => s + r.bill_hard_copy_ready_count, 0)) },
      { key: "bill_rdy_amt", label: "Bill Hard Copy Ready — Submitted & Done (Rs.)", align: "right", width: 1.1, getCell: (r) => fmtNum(r.bill_hard_copy_ready_amount), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.bill_hard_copy_ready_amount, 0)) },
      { key: "send_cnt", label: "Send Today Bills (Count)", align: "right", width: 0.75, getCell: (r) => String(r.bill_send_today_count), getTotal: (rows) => String(rows.reduce((s, r) => s + r.bill_send_today_count, 0)) },
      { key: "send_amt", label: "Send Today Bills Amount (Rs.)", align: "right", width: 1.05, getCell: (r) => fmtNum(r.bill_send_today_amount), getTotal: (rows) => fmtNum(rows.reduce((s, r) => s + r.bill_send_today_amount, 0)) },
    ],
    []
  );

  const [selectedCols, setSelectedCols] = useState<string[]>(() => exportCols.map((c) => c.key));

  const sortColumns: SortColumnOption<VbgramgGpStatusRow>[] = useMemo(
    () => [
      { key: "gp", label: "GP Name", type: "string", getValue: (r) => r.gp_name },
      { key: "ftos", label: "No. of FTOs", type: "number", getValue: (r) => r.fto_count },
      { key: "bills", label: "No. of Bills", type: "number", getValue: (r) => r.bill_count },
      { key: "bill_amt", label: "Total Bill Amt", type: "number", getValue: (r) => r.total_bill_amount },
      { key: "sub_amt", label: "Submitted Amt", type: "number", getValue: (r) => r.submitted_bill_amount },
      { key: "pass_amt", label: "Passed Amt", type: "number", getValue: (r) => r.passed_bill_amount },
      { key: "bill_pend_amt", label: "Bill Pending Amt", type: "number", getValue: (r) => r.bill_hard_copy_pending_amount },
      { key: "bill_rdy_amt", label: "Bill Ready Amt", type: "number", getValue: (r) => r.bill_hard_copy_ready_amount },
      { key: "send_amt", label: "Send Today Amt", type: "number", getValue: (r) => r.bill_send_today_amount },
    ],
    []
  );

  const load = async () => {
    setLoading(true);
    try {
      setReport(await api.getVbgramgGpStatusReport(financialYear));
    } catch (err) {
      onNotify(`Failed loading GP FTO & Bill Status report: ${String(err)}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
  }, [financialYear]);

  const filtered = useMemo(() => {
    if (!report) return [];
    const q = search.trim().toLowerCase();
    const base = report.rows.filter((r) => {
      if (quickFilter === "PENDING" && r.bill_hard_copy_pending_count === 0) return false;
      if (quickFilter === "SEND_TODAY" && r.bill_send_today_count === 0) return false;
      if (quickFilter === "SUBMITTED" && r.submitted_bill_count === 0) return false;
      const globalMatch = !q || r.gp_name.toLowerCase().includes(q);
      return globalMatch && matchesColumnFilter(r.gp_name, gpFilter);
    });
    return sortRowsMultiLayer(base, sortRules, sortColumns);
  }, [report, search, gpFilter, quickFilter, sortRules, sortColumns]);

  const totals = useMemo(() => {
    return filtered.reduce<VbgramgGpStatusRow>(
      (acc, r) => ({
        gp_name: "TOTAL",
        fto_count: acc.fto_count + r.fto_count,
        bill_count: acc.bill_count + r.bill_count,
        total_bill_amount: acc.total_bill_amount + r.total_bill_amount,
        submitted_bill_count: acc.submitted_bill_count + r.submitted_bill_count,
        submitted_bill_amount: acc.submitted_bill_amount + r.submitted_bill_amount,
        passed_bill_count: acc.passed_bill_count + r.passed_bill_count,
        passed_bill_amount: acc.passed_bill_amount + r.passed_bill_amount,
        fto_hard_copy_pending_count: acc.fto_hard_copy_pending_count + r.fto_hard_copy_pending_count,
        fto_hard_copy_pending_amount: acc.fto_hard_copy_pending_amount + r.fto_hard_copy_pending_amount,
        bill_hard_copy_pending_count: acc.bill_hard_copy_pending_count + r.bill_hard_copy_pending_count,
        bill_hard_copy_pending_amount: acc.bill_hard_copy_pending_amount + r.bill_hard_copy_pending_amount,
        bill_hard_copy_ready_count: acc.bill_hard_copy_ready_count + r.bill_hard_copy_ready_count,
        bill_hard_copy_ready_amount: acc.bill_hard_copy_ready_amount + r.bill_hard_copy_ready_amount,
        bill_send_today_count: acc.bill_send_today_count + r.bill_send_today_count,
        bill_send_today_amount: acc.bill_send_today_amount + r.bill_send_today_amount,
      }),
      {
        gp_name: "TOTAL",
        fto_count: 0,
        bill_count: 0,
        total_bill_amount: 0,
        submitted_bill_count: 0,
        submitted_bill_amount: 0,
        passed_bill_count: 0,
        passed_bill_amount: 0,
        fto_hard_copy_pending_count: 0,
        fto_hard_copy_pending_amount: 0,
        bill_hard_copy_pending_count: 0,
        bill_hard_copy_pending_amount: 0,
        bill_hard_copy_ready_count: 0,
        bill_hard_copy_ready_amount: 0,
        bill_send_today_count: 0,
        bill_send_today_amount: 0,
      }
    );
  }, [filtered]);

  const isFiltered = search.trim() !== "" || gpFilter.trim() !== "" || quickFilter !== "ALL";

  const handleExport = async (format: "pdf" | "excel", onlyFiltered: boolean) => {
    if (!report) return;
    const rowsToUse = onlyFiltered ? filtered : sortRowsMultiLayer(report.rows, sortRules, sortColumns);
    try {
      const saved = await exportDynamicTable(format, {
        filenamePrefix: `VBGRAMG_GP_Status_${financialYear}${onlyFiltered ? "_Filtered" : ""}`,
        sheetName: "GP FTO Bill Status",
        title: "VB-G RAM-G GP-Wise FTO, Bill Status & Hard Copy Tracker",
        subtitle: `Financial Year: ${financialYear} | GPs: ${rowsToUse.length} | Selected Columns: ${selectedCols.length}`,
        allColumns: exportCols,
        selectedKeys: selectedCols,
        rows: rowsToUse,
        landscape: true,
        pdfStyle,
      });
      onNotify(`Downloaded ${saved}`, "success");
    } catch (err) {
      onNotify(`Export failed: ${String(err)}`, "error");
    }
  };

  return (
    <div className="space-y-4">
      {/* Modern Hero Banner */}
      <div className="rounded-2xl bg-gradient-to-r from-navy-900 via-slate-800 to-indigo-900 text-white p-5 shadow-md space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div>
            <div className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-white/15 border border-white/20 text-[10px] font-bold uppercase tracking-wider text-indigo-200 mb-2">
              <FileCheck2 className="w-3 h-3" />
              VB-G RAM-G · Workflow &amp; Hard Copy Status
            </div>
            <h3 className="text-xl font-bold tracking-tight">
              VB-G RAM-G GP-Wise FTO &amp; Bill Status / Hard Copy Report
            </h3>
            <p className="text-xs text-slate-200/90 mt-1">
              Clear grouped counts &amp; amounts across Submitted, Passed, Hard Copy Pending, Ready &amp; Send Today · FY{" "}
              <span className="font-mono font-semibold text-white">{financialYear}</span> (excludes rejected bills).
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => void load()}
              className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-semibold bg-white/10 hover:bg-white/20 border border-white/25 rounded-lg"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
              Refresh
            </button>
            <PdfStyleToggle value={pdfStyle} onChange={setPdfStyle} darkBg />
            <button
              type="button"
              disabled={!report}
              onClick={() => void handleExport("excel", false)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-emerald-500 hover:bg-emerald-600 text-white rounded-lg shadow-sm disabled:opacity-50"
            >
              <FileSpreadsheet className="w-3.5 h-3.5" />
              Export Excel
            </button>
            <button
              type="button"
              disabled={!report}
              onClick={() => void handleExport("pdf", false)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-rose-500 hover:bg-rose-600 text-white rounded-lg shadow-sm disabled:opacity-50"
            >
              <FileText className="w-3.5 h-3.5" />
              Export PDF
            </button>
            {isFiltered && report && (
              <>
                <button
                  type="button"
                  onClick={() => void handleExport("excel", true)}
                  className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-semibold bg-white text-emerald-800 rounded-lg hover:bg-emerald-50"
                >
                  <Download className="w-3 h-3" />
                  Filtered Excel ({filtered.length})
                </button>
                <button
                  type="button"
                  onClick={() => void handleExport("pdf", true)}
                  className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-semibold bg-white text-rose-800 rounded-lg hover:bg-rose-50"
                >
                  <Download className="w-3 h-3" />
                  Filtered PDF ({filtered.length})
                </button>
              </>
            )}
          </div>
        </div>

        {/* Executive KPI Cards */}
        <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-6 gap-2.5 pt-1">
          <div className="rounded-xl bg-white/10 border border-white/15 p-3">
            <div className="text-[10px] font-bold uppercase text-slate-300">Total FTOs / Bills</div>
            <div className="text-lg font-bold font-mono text-white mt-0.5">{totals.fto_count} / {totals.bill_count}</div>
            <div className="text-[10.5px] font-mono text-slate-300 truncate">{formatINR(totals.total_bill_amount)}</div>
          </div>
          <div className="rounded-xl bg-white/10 border border-white/15 p-3">
            <div className="text-[10px] font-bold uppercase text-indigo-200">Submitted Bills</div>
            <div className="text-lg font-bold font-mono text-white mt-0.5">{totals.submitted_bill_count}</div>
            <div className="text-[10.5px] font-mono text-indigo-200 truncate">{formatINR(totals.submitted_bill_amount)}</div>
          </div>
          <div className="rounded-xl bg-white/10 border border-white/15 p-3">
            <div className="text-[10px] font-bold uppercase text-emerald-200">Passed Bills</div>
            <div className="text-lg font-bold font-mono text-emerald-300 mt-0.5">{totals.passed_bill_count}</div>
            <div className="text-[10.5px] font-mono text-emerald-200 truncate">{formatINR(totals.passed_bill_amount)}</div>
          </div>
          <div className="rounded-xl bg-white/10 border border-white/15 p-3">
            <div className="text-[10px] font-bold uppercase text-amber-200">FTO HC Pending</div>
            <div className="text-lg font-bold font-mono text-amber-300 mt-0.5">{totals.fto_hard_copy_pending_count}</div>
            <div className="text-[10.5px] font-mono text-amber-200 truncate">{formatINR(totals.fto_hard_copy_pending_amount)}</div>
          </div>
          <div className="rounded-xl bg-white/10 border border-white/15 p-3">
            <div className="text-[10px] font-bold uppercase text-rose-200">Bill HC Pending</div>
            <div className="text-lg font-bold font-mono text-rose-300 mt-0.5">{totals.bill_hard_copy_pending_count}</div>
            <div className="text-[10.5px] font-mono text-rose-200 truncate">{formatINR(totals.bill_hard_copy_pending_amount)}</div>
          </div>
          <div className="rounded-xl bg-white/10 border border-white/15 p-3">
            <div className="text-[10px] font-bold uppercase text-teal-200">Ready / Send Today</div>
            <div className="text-lg font-bold font-mono text-teal-200 mt-0.5">{totals.bill_hard_copy_ready_count} / {totals.bill_send_today_count}</div>
            {report && (
              <div className="flex items-center gap-1.5 mt-1">
                <button
                  type="button"
                  onClick={() => setDrilldown({ kind: "bills", gp: "ALL", rows: report.drilldown_bills })}
                  className="text-[10px] font-semibold px-1.5 py-0.5 rounded bg-white/15 hover:bg-white/25 text-white"
                >
                  All Bills
                </button>
                <button
                  type="button"
                  onClick={() => setDrilldown({ kind: "ftos", gp: "ALL", rows: report.drilldown_ftos })}
                  className="text-[10px] font-semibold px-1.5 py-0.5 rounded bg-white/15 hover:bg-white/25 text-white"
                >
                  All FTOs
                </button>
              </div>
            )}
          </div>
        </div>
      </div>

      <ColumnSelectionPanel
        columns={exportCols.map((c) => ({ key: c.key, label: c.label }))}
        selectedKeys={selectedCols}
        onChange={setSelectedCols}
      />

      <div className="bg-white rounded-2xl border border-slate-200 shadow-sm overflow-hidden">
        <div className="p-3.5 border-b border-slate-200 bg-slate-50/60 space-y-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-1.5">
              {[
                ["ALL", "All GPs"],
                ["PENDING", "Has Hard Copy Pending"],
                ["SEND_TODAY", "Has Send Today"],
                ["SUBMITTED", "Has Submitted Bills"],
              ].map(([val, lbl]) => (
                <button
                  key={val}
                  type="button"
                  onClick={() => setQuickFilter(val as typeof quickFilter)}
                  className={`px-2.5 py-1 rounded-lg text-xs font-semibold border transition-colors ${
                    quickFilter === val
                      ? "bg-indigo-700 text-white border-indigo-700"
                      : "bg-white text-slate-700 border-slate-300 hover:bg-slate-100"
                  }`}
                >
                  {lbl}
                </button>
              ))}
            </div>
            <div className="relative w-full sm:w-72">
              <Search className="w-4 h-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
              <input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search GP name..."
                className="w-full pl-9 pr-3 py-1.5 text-xs border border-slate-300 rounded-lg bg-white"
              />
            </div>
          </div>
          <MultiSortBar columns={sortColumns} rules={sortRules} onChange={setSortRules} />
        </div>

        <div className="overflow-x-auto">
          <table className="w-full text-[11px]">
            <thead className="text-white">
              <tr className="bg-navy-900 uppercase text-[10px] tracking-wide">
                <th rowSpan={2} className="sticky left-0 z-10 bg-navy-900 py-2.5 px-3 text-left border-r border-slate-700 min-w-[155px]">
                  GP Name
                </th>
                <th colSpan={3} className="py-1.5 px-2 text-center border-r border-slate-700 bg-slate-700">
                  Overall Volume
                </th>
                <th colSpan={2} className="py-1.5 px-2 text-center border-r border-slate-700 bg-indigo-800">
                  Submitted Bills
                </th>
                <th colSpan={2} className="py-1.5 px-2 text-center border-r border-slate-700 bg-emerald-800">
                  Passed Bills
                </th>
                <th colSpan={2} className="py-1.5 px-2 text-center border-r border-slate-700 bg-amber-700">
                  FTO Hard Copy Pending
                </th>
                <th colSpan={2} className="py-1.5 px-2 text-center border-r border-slate-700 bg-rose-800">
                  Bill Hard Copy Pending
                </th>
                <th colSpan={2} className="py-1.5 px-2 text-center border-r border-slate-700 bg-teal-800">
                  Hard Copy Ready (Sub + Done)
                </th>
                <th colSpan={2} className="py-1.5 px-2 text-center border-r border-slate-700 bg-sky-800">
                  Send Today
                </th>
                <th rowSpan={2} className="py-2.5 px-2.5 text-center bg-navy-900 whitespace-nowrap">
                  View Lists
                </th>
              </tr>
              <tr className="bg-slate-800 border-t border-slate-700 text-[10.5px]">
                <th className="py-1.5 px-2 text-right whitespace-nowrap">FTO Count</th>
                <th className="py-1.5 px-2 text-right whitespace-nowrap">Bill Count</th>
                <th className="py-1.5 px-2 text-right border-r border-slate-700 whitespace-nowrap">Total Amount (₹)</th>
                <th className="py-1.5 px-2 text-right whitespace-nowrap">Count</th>
                <th className="py-1.5 px-2 text-right border-r border-slate-700 whitespace-nowrap">Amount (₹)</th>
                <th className="py-1.5 px-2 text-right whitespace-nowrap">Count</th>
                <th className="py-1.5 px-2 text-right border-r border-slate-700 whitespace-nowrap">Amount (₹)</th>
                <th className="py-1.5 px-2 text-right whitespace-nowrap">Count</th>
                <th className="py-1.5 px-2 text-right border-r border-slate-700 whitespace-nowrap">Amount (₹)</th>
                <th className="py-1.5 px-2 text-right whitespace-nowrap">Count</th>
                <th className="py-1.5 px-2 text-right border-r border-slate-700 whitespace-nowrap">Amount (₹)</th>
                <th className="py-1.5 px-2 text-right whitespace-nowrap">Count</th>
                <th className="py-1.5 px-2 text-right border-r border-slate-700 whitespace-nowrap">Amount (₹)</th>
                <th className="py-1.5 px-2 text-right whitespace-nowrap">Count</th>
                <th className="py-1.5 px-2 text-right border-r border-slate-700 whitespace-nowrap">Amount (₹)</th>
              </tr>
              <tr className="bg-slate-100 text-slate-700 border-b border-slate-200">
                <th className="sticky left-0 z-10 bg-slate-100 py-1 px-2 border-r border-slate-200">
                  <ColumnFilterInput value={gpFilter} onChange={setGpFilter} placeholder="Filter GP..." />
                </th>
                <th colSpan={16}></th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100 font-mono">
              {loading ? (
                <tr>
                  <td colSpan={17} className="py-10 text-center text-slate-400 font-sans">
                    Loading GP FTO &amp; Bill status report...
                  </td>
                </tr>
              ) : filtered.length === 0 ? (
                <tr>
                  <td colSpan={17} className="py-10 text-center text-slate-400 font-sans">
                    No GP status records match your filters.
                  </td>
                </tr>
              ) : (
                <>
                  {filtered.map((r, i) => (
                    <tr key={r.gp_name} className={`hover:bg-indigo-50/40 transition-colors ${i % 2 === 1 ? "bg-slate-50/70" : "bg-white"}`}>
                      <td className={`sticky left-0 z-10 py-2 px-3 font-sans font-semibold text-navy-900 border-r border-slate-200 ${i % 2 === 1 ? "bg-slate-50" : "bg-white"}`}>
                        {r.gp_name}
                      </td>
                      <td className="py-2 px-1.5 text-right">{r.fto_count}</td>
                      <td className="py-2 px-1.5 text-right">{r.bill_count}</td>
                      <td className="py-2 px-1.5 text-right font-semibold">{fmtNum(r.total_bill_amount)}</td>
                      <td className="py-2 px-1.5 text-right text-indigo-700">{r.submitted_bill_count}</td>
                      <td className="py-2 px-1.5 text-right text-indigo-700">{fmtNum(r.submitted_bill_amount)}</td>
                      <td className="py-2 px-1.5 text-right text-emerald-700">{r.passed_bill_count}</td>
                      <td className="py-2 px-1.5 text-right text-emerald-700">{fmtNum(r.passed_bill_amount)}</td>
                      <td className="py-2 px-1.5 text-right text-amber-700">{r.fto_hard_copy_pending_count}</td>
                      <td className="py-2 px-1.5 text-right text-amber-700">{fmtNum(r.fto_hard_copy_pending_amount)}</td>
                      <td className="py-2 px-1.5 text-right text-rose-700">{r.bill_hard_copy_pending_count}</td>
                      <td className="py-2 px-1.5 text-right text-rose-700">{fmtNum(r.bill_hard_copy_pending_amount)}</td>
                      <td className="py-2 px-1.5 text-right text-teal-700">{r.bill_hard_copy_ready_count}</td>
                      <td className="py-2 px-1.5 text-right text-teal-700">{fmtNum(r.bill_hard_copy_ready_amount)}</td>
                      <td className="py-2 px-1.5 text-right text-sky-700">{r.bill_send_today_count}</td>
                      <td className="py-2 px-1.5 text-right text-sky-700">{fmtNum(r.bill_send_today_amount)}</td>
                      <td className="py-1.5 px-2 font-sans text-center whitespace-nowrap">
                        <div className="inline-flex items-center gap-1">
                          <button
                            type="button"
                            onClick={() =>
                              setDrilldown({
                                kind: "bills",
                                gp: r.gp_name,
                                rows: (report?.drilldown_bills || []).filter(
                                  (b) => b.gp_name === r.gp_name
                                ),
                              })
                            }
                            className="px-1.5 py-0.5 rounded bg-indigo-50 border border-indigo-200 text-indigo-800 hover:bg-indigo-100 text-[10px] font-semibold"
                          >
                            Bills
                          </button>
                          <button
                            type="button"
                            onClick={() =>
                              setDrilldown({
                                kind: "ftos",
                                gp: r.gp_name,
                                rows: (report?.drilldown_ftos || []).filter(
                                  (f) => f.gp_name === r.gp_name
                                ),
                              })
                            }
                            className="px-1.5 py-0.5 rounded bg-teal-50 border border-teal-200 text-teal-800 hover:bg-teal-100 text-[10px] font-semibold"
                          >
                            FTOs
                          </button>
                        </div>
                      </td>
                    </tr>
                  ))}
                  <tr className="bg-slate-100 font-bold border-t-2 border-slate-300">
                    <td className="py-2 px-2.5 font-sans">TOTAL ({filtered.length} GPs)</td>
                    <td className="py-2 px-1.5 text-right">{totals.fto_count}</td>
                    <td className="py-2 px-1.5 text-right">{totals.bill_count}</td>
                    <td className="py-2 px-1.5 text-right">{fmtNum(totals.total_bill_amount)}</td>
                    <td className="py-2 px-1.5 text-right">{totals.submitted_bill_count}</td>
                    <td className="py-2 px-1.5 text-right">{fmtNum(totals.submitted_bill_amount)}</td>
                    <td className="py-2 px-1.5 text-right">{totals.passed_bill_count}</td>
                    <td className="py-2 px-1.5 text-right">{fmtNum(totals.passed_bill_amount)}</td>
                    <td className="py-2 px-1.5 text-right">{totals.fto_hard_copy_pending_count}</td>
                    <td className="py-2 px-1.5 text-right">{fmtNum(totals.fto_hard_copy_pending_amount)}</td>
                    <td className="py-2 px-1.5 text-right">{totals.bill_hard_copy_pending_count}</td>
                    <td className="py-2 px-1.5 text-right">{fmtNum(totals.bill_hard_copy_pending_amount)}</td>
                    <td className="py-2 px-1.5 text-right">{totals.bill_hard_copy_ready_count}</td>
                    <td className="py-2 px-1.5 text-right">{fmtNum(totals.bill_hard_copy_ready_amount)}</td>
                    <td className="py-2 px-1.5 text-right">{totals.bill_send_today_count}</td>
                    <td className="py-2 px-1.5 text-right">{fmtNum(totals.bill_send_today_amount)}</td>
                    <td></td>
                  </tr>
                </>
              )}
            </tbody>
          </table>
        </div>
      </div>

      {drilldown && (
        <DrilldownModal
          state={drilldown}
          financialYear={financialYear}
          onClose={() => setDrilldown(null)}
          onNotify={onNotify}
        />
      )}
    </div>
  );
};
