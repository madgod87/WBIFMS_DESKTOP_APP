import React, { useEffect, useState } from "react";
import {
  Search,
  Trash2,
  Download,
  Printer,
  FileSpreadsheet,
  Pencil,
  History,
  ArrowRightLeft,
  Link2,
} from "lucide-react";
import { api } from "../api/client";
import type {
  AllotmentRecord,
  BillDetail,
  BillSummary,
  BillType,
  BillTypeConfig,
} from "../types/wbifms";
import { formatINR } from "../utils/format";
import { BillEditModal } from "./BillEditModal";
import { BillAuditHistoryModal } from "./BillAuditHistoryModal";
import {
  ColumnFilterInput,
  matchesColumnFilter,
  PageSizeOption,
  paginateRows,
  TablePagination,
} from "./TableControls";

interface BillsRegisterViewProps {
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onDataChanged: () => void;
  onOpenPrintPreview: (bill: BillDetail) => void;
  onOpenBatchPrintPreview: (bills: BillDetail[]) => void;
}

export const BillsRegisterView: React.FC<BillsRegisterViewProps> = ({
  financialYear,
  onNotify,
  onDataChanged,
  onOpenPrintPreview,
  onOpenBatchPrintPreview,
}) => {
  const [bills, setBills] = useState<BillSummary[]>([]);
  const [search, setSearch] = useState("");
  const [billTypeFilter, setBillTypeFilter] = useState<"ALL" | BillType>("ALL");
  const [billTypes, setBillTypes] = useState<BillTypeConfig[]>([]);
  const [allotments, setAllotments] = useState<AllotmentRecord[]>([]);
  const [editingBill, setEditingBill] = useState<BillDetail | null>(null);
  const [historyBill, setHistoryBill] = useState<BillSummary | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<number | null>(null);
  const [selectedBillIds, setSelectedBillIds] = useState<Set<number>>(new Set());
  const [batchBusy, setBatchBusy] = useState(false);
  const [billNumbersToSelect, setBillNumbersToSelect] = useState("");
  const [bulkTargetType, setBulkTargetType] = useState("");
  const [bulkAllotmentKey, setBulkAllotmentKey] = useState("");
  const [colFilters, setColFilters] = useState({
    bill: "",
    type: "",
    sanction: "",
    hoa: "",
    amount: "",
  });
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<PageSizeOption>(50);

  const loadBills = async () => {
    try {
      const rows = await api.listBills(financialYear);
      setBills(rows);
    } catch (err) {
      onNotify(`Failed loading bills: ${String(err)}`, "error");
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

  const handleExportRegister = async () => {
    try {
      const saved = await api.downloadBillRegisterExcel(financialYear);
      onNotify(`Downloaded ${saved}`, "success");
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const handleExportFilteredRegister = async () => {
    try {
      const saved = await api.downloadFilteredBillRegisterExcel(financialYear, filtered);
      onNotify(`Downloaded filtered view (${filtered.length} bills): ${saved}`, "success");
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const filtered = bills.filter((b) => {
    if (billTypeFilter !== "ALL" && b.bill_type !== billTypeFilter) {
      return false;
    }
    const q = search.trim().toLowerCase();
    const globalMatch =
      !q ||
      b.bill_no.toLowerCase().includes(q) ||
      b.bill_type.toLowerCase().includes(q) ||
      b.sanction_order_no.toLowerCase().includes(q) ||
      b.hoa_accounting.toLowerCase().includes(q) ||
      b.purpose_text.toLowerCase().includes(q) ||
      b.allotment_keys_csv.toLowerCase().includes(q);
    const typeDisplay = billTypes.find((t) => t.code === b.bill_type)?.display_name ?? b.bill_type;
    return (
      globalMatch &&
      matchesColumnFilter(`${b.bill_no} ${b.bill_date} ${b.financial_year}`, colFilters.bill) &&
      matchesColumnFilter(`${b.bill_type} ${typeDisplay}`, colFilters.type) &&
      matchesColumnFilter(`${b.sanction_order_no} ${b.sanction_date}`, colFilters.sanction) &&
      matchesColumnFilter(`${b.hoa_accounting} ${b.allotment_keys_csv}`, colFilters.hoa) &&
      matchesColumnFilter(b.total_amount, colFilters.amount)
    );
  });

  const activeColFilterCount = Object.values(colFilters).filter((v) => v.trim() !== "").length;
  const hasActiveFilters =
    search.trim() !== "" || billTypeFilter !== "ALL" || activeColFilterCount > 0;
  const { visibleRows: visibleBills } = paginateRows(filtered, page, pageSize);

  const selectedOrdered = bills
    .filter((b) => selectedBillIds.has(b.bill_id))
    .map((b) => b.bill_id);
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
    setBillTypeFilter("ALL");
    setSearch("");
    setPage(1);
    onNotify(`Matched all ${matchedIds.length} bill(s) in FY ${financialYear}.`, "success");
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
            onClick={handleExportRegister}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 text-sm font-medium bg-emerald-700 text-white rounded-lg hover:bg-emerald-800"
          >
            <FileSpreadsheet className="w-4 h-4" />
            Export Bill Register (.xlsx)
          </button>
          {hasActiveFilters && (
            <button
              onClick={handleExportFilteredRegister}
              className="inline-flex items-center gap-1.5 px-3 py-2 text-sm font-medium bg-white border border-emerald-700 text-emerald-800 rounded-lg hover:bg-emerald-50"
            >
              <FileSpreadsheet className="w-4 h-4" />
              Export Filtered ({filtered.length})
            </button>
          )}
        </div>
      </div>

      <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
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
          <div className="flex flex-wrap items-center gap-2">
            <select
              value={billTypeFilter}
              onChange={(e) => {
                setBillTypeFilter(e.target.value as "ALL" | BillType);
                setPage(1);
              }}
              aria-label="Filter by Bill Type"
              className="px-3 py-1.5 text-sm border border-slate-300 rounded-lg bg-white text-slate-700"
            >
              <option value="ALL">All Bill Types</option>
              {billTypes.map((type) => (
                <option key={type.code} value={type.code}>{type.display_name}</option>
              ))}
            </select>
            <div className="relative w-80">
              <Search className="w-4 h-4 text-slate-400 absolute left-3 top-2.5" />
              <input
                placeholder="Search Bill No, Type, Sanction No, HOA..."
                value={search}
                onChange={(e) => {
                  setSearch(e.target.value);
                  setPage(1);
                }}
                className="w-full pl-9 pr-3 py-1.5 text-sm border border-slate-300 rounded-lg"
              />
            </div>
            {editingBill && (
              <BillEditModal
                bill={editingBill}
                billTypes={billTypes}
                onClose={() => setEditingBill(null)}
                onNotify={onNotify}
                onSaved={(saved) => {
                  setEditingBill(null);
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
        </div>

        <details className="border-b border-slate-200 px-4 py-3">
          <summary className="cursor-pointer text-xs font-semibold text-slate-700">
            Select bills by pasted bill numbers
          </summary>
          <div className="mt-3 flex flex-wrap items-end gap-3">
            <label className="min-w-[280px] flex-1 text-xs font-medium text-slate-700">
              Paste bill numbers (one per line or separated by commas)
              <textarea
                rows={3}
                value={billNumbersToSelect}
                onChange={(event) => setBillNumbersToSelect(event.target.value)}
                placeholder={"01000361122\n01000361136\n01000361188"}
                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 font-mono text-xs"
              />
            </label>
            <button
              type="button"
              onClick={handleSelectPastedBillNumbers}
              className="rounded-lg bg-navy-900 px-3 py-2 text-xs font-semibold text-white hover:bg-navy-800"
            >
              Match in FY {financialYear}
            </button>
            <p className="max-w-md text-[11px] text-slate-500">
              Requires every number to match exactly in the selected financial year. If you choose “ALL” and a number exists in multiple years, select a specific year first.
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
                <th className="py-2.5 px-3 text-left">Bill No & Date</th>
                <th className="py-2.5 px-3 text-left">Type</th>
                <th className="py-2.5 px-3 text-left">Sanction Order</th>
                <th className="py-2.5 px-3 text-left">HOA / Allotment IDs</th>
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
                    placeholder="HOA / ID..."
                  />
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
                  <td colSpan={7} className="py-10 text-center text-slate-400">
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
                    </td>
                    <td className="py-2.5 px-3 text-xs">
                      <div className="font-mono">{b.sanction_order_no || "—"}</div>
                      <div className="text-slate-500">{b.sanction_date}</div>
                    </td>
                    <td className="py-2.5 px-3 text-xs">
                      <div className="font-mono text-slate-800">{b.hoa_accounting}</div>
                      <div className="text-slate-500 font-mono text-[11px]">
                        IDs: {b.allotment_keys_csv || "—"} ({b.beneficiary_count} payee)
                      </div>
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
                      <div className="flex items-center justify-end gap-1.5">
                        <button
                          title="Edit bill"
                          onClick={() => handleEdit(b.bill_id)}
                          className="p-1.5 rounded-md border border-slate-200 text-slate-600 hover:bg-slate-100"
                        >
                          <Pencil className="w-3.5 h-3.5" />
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
          activeFilterCount={activeColFilterCount}
          onClearFilters={() => {
            setColFilters({ bill: "", type: "", sanction: "", hoa: "", amount: "" });
            setPage(1);
          }}
        />
      </div>
    </div>
  );
};
