import React, { useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  BookOpen,
  FileSpreadsheet,
  FileText,
  Pencil,
  Plus,
  Search,
  Store,
  Trash2,
  X,
} from "lucide-react";
import { api } from "../api/client";
import { formatINR } from "../utils/format";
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

export interface VendorRecord {
  id: number;
  vendor_name: string;
  gstin: string;
  pan: string;
  bank_account: string;
  ifsc: string;
  phone: string;
  notes: string;
  created_at?: string;
}

interface VendorPaymentSummary {
  vendor_name: string;
  bill_count: number;
  total_gross: number;
  max_single_bill: number;
  total_it: number;
  total_cgst: number;
  total_sgst: number;
  total_cess: number;
  total_sd: number;
  total_by_transfer: number;
  total_net: number;
  alert_194c_single: boolean;
  alert_194c_annual: boolean;
  alert_gst_tds_2pct: boolean;
}

interface VendorLedgerBillRow {
  bill_id: number;
  bill_no: string;
  bill_date: string;
  financial_year: string;
  bill_type: string;
  hoa_accounting: string;
  purpose_text: string;
  vendor_amount: number;
  bill_gross: number;
  it_deduction: number;
  cgst_deduction: number;
  sgst_deduction: number;
  cess_deduction: number;
  sd_deduction: number;
  by_transfer: number;
  net_amount: number;
  tv_no: string;
  tv_date: string;
}

interface VendorLedgerResponse {
  vendor_name: string;
  financial_year: string;
  summary: VendorPaymentSummary;
  bills: VendorLedgerBillRow[];
}

interface VendorsViewProps {
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}

const emptyForm = () => ({
  vendor_name: "",
  gstin: "",
  pan: "",
  bank_account: "",
  ifsc: "",
  phone: "",
  notes: "",
});

export const VendorsView: React.FC<VendorsViewProps> = ({ financialYear, onNotify }) => {
  const [vendors, setVendors] = useState<VendorRecord[]>([]);
  const [summaries, setSummaries] = useState<Record<string, VendorPaymentSummary>>({});
  const [loading, setLoading] = useState(false);
  const [search, setSearch] = useState("");
  const [quickFilter, setQuickFilter] = useState<
    "ALL" | "HAS_GSTIN" | "HAS_PAN" | "MISSING_BANK" | "ALERTS"
  >("ALL");
  const [colFilters, setColFilters] = useState({
    name: "",
    gstin: "",
    pan: "",
    bank: "",
    ifsc: "",
    phone: "",
    notes: "",
  });
  const [sortRules, setSortRules] = useState<SortRule[]>([]);
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<PageSizeOption>(50);

  const [showAdd, setShowAdd] = useState(false);
  const [addForm, setAddForm] = useState(emptyForm());
  const [editing, setEditing] = useState<VendorRecord | null>(null);
  const [saving, setSaving] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState<number | null>(null);

  const [ledgerData, setLedgerData] = useState<VendorLedgerResponse | null>(null);
  const [ledgerLoading, setLedgerLoading] = useState(false);

  const loadVendors = async () => {
    setLoading(true);
    try {
      const [vr, sr] = await Promise.all([
        fetch("/api/vendors").then((r) => {
          if (!r.ok) throw new Error("Failed loading vendors");
          return r.json();
        }),
        fetch(`/api/vendors/payment-summary?fy=${encodeURIComponent(financialYear)}`)
          .then((r) => (r.ok ? r.json() : []))
          .catch(() => []),
      ]);
      setVendors(Array.isArray(vr) ? vr : []);
      const map: Record<string, VendorPaymentSummary> = {};
      if (Array.isArray(sr)) {
        for (const s of sr) {
          map[String(s.vendor_name).trim().toUpperCase()] = s;
        }
      }
      setSummaries(map);
    } catch (err) {
      onNotify(`Failed loading vendors: ${String(err)}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadVendors();
  }, [financialYear]);

  const getSummary = (name: string): VendorPaymentSummary | undefined =>
    summaries[name.trim().toUpperCase()];

  const hasAlert = (s?: VendorPaymentSummary) =>
    Boolean(s && (s.alert_194c_single || s.alert_194c_annual || s.alert_gst_tds_2pct));

  const openLedger = async (vendorName: string) => {
    setLedgerLoading(true);
    setLedgerData(null);
    try {
      const res = await fetch(
        `/api/vendors/ledger?name=${encodeURIComponent(vendorName)}&fy=${encodeURIComponent(financialYear)}`
      );
      if (!res.ok) throw new Error(await res.text());
      setLedgerData(await res.json());
    } catch (err) {
      onNotify(`Failed loading vendor ledger: ${String(err)}`, "error");
    } finally {
      setLedgerLoading(false);
    }
  };

  const handleExportLedger = async (format: "excel" | "pdf") => {
    if (!ledgerData) return;
    try {
      const s = ledgerData.summary;
      const payload = {
        filename_prefix: `Vendor_Ledger_${ledgerData.vendor_name.replace(/[^0-9A-Za-z_-]/g, "_")}_${financialYear}`,
        sheet_name: "Vendor Ledger",
        title: `Vendor Payment Ledger — ${ledgerData.vendor_name}`,
        subtitle: `Financial Year: ${financialYear === "ALL" ? "All FYs" : financialYear} · ${s.bill_count} Bill(s) · Gross: ${formatINR(s.total_gross)}`,
        landscape: true,
        columns: [
          { label: "Bill No", align: "left" as const, width: 12 },
          { label: "Date", align: "center" as const, width: 12 },
          { label: "HOA", align: "left" as const, width: 26 },
          { label: "Gross (₹)", align: "right" as const, width: 14 },
          { label: "IT (₹)", align: "right" as const, width: 11 },
          { label: "CGST (₹)", align: "right" as const, width: 11 },
          { label: "SGST (₹)", align: "right" as const, width: 11 },
          { label: "CESS (₹)", align: "right" as const, width: 11 },
          { label: "SD (₹)", align: "right" as const, width: 11 },
          { label: "BT (₹)", align: "right" as const, width: 11 },
          { label: "Net (₹)", align: "right" as const, width: 14 },
          { label: "TV No / Date", align: "left" as const, width: 18 },
        ],
        rows: ledgerData.bills.map((b) => [
          b.bill_no,
          b.bill_date,
          b.hoa_accounting,
          b.vendor_amount.toFixed(2),
          b.it_deduction.toFixed(2),
          b.cgst_deduction.toFixed(2),
          b.sgst_deduction.toFixed(2),
          b.cess_deduction.toFixed(2),
          b.sd_deduction.toFixed(2),
          b.by_transfer.toFixed(2),
          b.net_amount.toFixed(2),
          [b.tv_no, b.tv_date].filter(Boolean).join(" / "),
        ]),
        totals: [
          "TOTAL",
          `${s.bill_count} Bill(s)`,
          "",
          s.total_gross.toFixed(2),
          s.total_it.toFixed(2),
          s.total_cgst.toFixed(2),
          s.total_sgst.toFixed(2),
          s.total_cess.toFixed(2),
          s.total_sd.toFixed(2),
          s.total_by_transfer.toFixed(2),
          s.total_net.toFixed(2),
          "",
        ],
      };
      const saved =
        format === "excel"
          ? await api.downloadReportExcel(payload)
          : await api.downloadReportPdf(payload);
      onNotify(`Downloaded ${format.toUpperCase()}: ${saved}`, "success");
    } catch (err) {
      onNotify(`Ledger export failed: ${String(err)}`, "error");
    }
  };

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return vendors.filter((v) => {
      const s = getSummary(v.vendor_name);
      if (quickFilter === "HAS_GSTIN" && !v.gstin.trim()) return false;
      if (quickFilter === "HAS_PAN" && !v.pan.trim()) return false;
      if (quickFilter === "MISSING_BANK" && v.bank_account.trim() && v.ifsc.trim()) return false;
      if (quickFilter === "ALERTS" && !hasAlert(s)) return false;
      if (
        q &&
        !`${v.vendor_name} ${v.gstin} ${v.pan} ${v.bank_account} ${v.ifsc} ${v.phone} ${v.notes}`
          .toLowerCase()
          .includes(q)
      ) {
        return false;
      }
      return (
        matchesColumnFilter(v.vendor_name, colFilters.name) &&
        matchesColumnFilter(v.gstin, colFilters.gstin) &&
        matchesColumnFilter(v.pan, colFilters.pan) &&
        matchesColumnFilter(v.bank_account, colFilters.bank) &&
        matchesColumnFilter(v.ifsc, colFilters.ifsc) &&
        matchesColumnFilter(v.phone, colFilters.phone) &&
        matchesColumnFilter(v.notes, colFilters.notes)
      );
    });
  }, [vendors, summaries, search, quickFilter, colFilters]);

  const sortColumns: SortColumnOption<VendorRecord>[] = [
    { key: "vendor_name", label: "Vendor Name", type: "string", getValue: (v) => v.vendor_name },
    { key: "fy_paid", label: "FY Paid", type: "number", getValue: (v) => getSummary(v.vendor_name)?.total_gross ?? 0 },
    { key: "gstin", label: "GSTIN", type: "string", getValue: (v) => v.gstin },
    { key: "pan", label: "PAN", type: "string", getValue: (v) => v.pan },
    { key: "ifsc", label: "IFSC", type: "string", getValue: (v) => v.ifsc },
  ];
  const sorted = useMemo(
    () => sortRowsMultiLayer(filtered, sortRules, sortColumns),
    [filtered, sortRules, summaries]
  );
  const { visibleRows } = paginateRows(sorted, page, pageSize);

  const hasFilters =
    search.trim() !== "" ||
    quickFilter !== "ALL" ||
    Object.values(colFilters).some((v) => v.trim() !== "");

  const handleExport = async (rows: VendorRecord[], format: "excel" | "pdf", isFiltered: boolean) => {
    try {
      const payload = {
        filename_prefix: `Vendors_Directory_${financialYear}${isFiltered ? "_Filtered" : ""}`,
        sheet_name: "Vendors",
        title: "Vendor / Agency Master Directory",
        subtitle: `FY: ${financialYear === "ALL" ? "All FYs" : financialYear} · ${
          isFiltered ? `Filtered (${rows.length} of ${vendors.length})` : `Total Vendors: ${rows.length}`
        }`,
        landscape: true,
        columns: [
          { label: "Sl.", align: "right" as const, width: 6 },
          { label: "Vendor / Agency Name", align: "left" as const, width: 28 },
          { label: "GSTIN", align: "left" as const, width: 17 },
          { label: "PAN", align: "left" as const, width: 13 },
          { label: "Bank / IFSC", align: "left" as const, width: 24 },
          { label: "Phone", align: "left" as const, width: 13 },
          { label: "Bills", align: "right" as const, width: 8 },
          { label: "FY Paid (₹)", align: "right" as const, width: 15 },
          { label: "TDS Alerts", align: "left" as const, width: 20 },
        ],
        rows: rows.map((v, idx) => {
          const s = getSummary(v.vendor_name);
          const alerts = [
            s?.alert_194c_single ? "194C >30k" : "",
            s?.alert_194c_annual ? "194C >1L" : "",
            s?.alert_gst_tds_2pct ? "GST >2.5L" : "",
          ]
            .filter(Boolean)
            .join(", ");
          return [
            String(idx + 1),
            v.vendor_name,
            v.gstin || "",
            v.pan || "",
            [v.bank_account, v.ifsc].filter(Boolean).join(" / "),
            v.phone || "",
            String(s?.bill_count ?? 0),
            (s?.total_gross ?? 0).toFixed(2),
            alerts,
          ];
        }),
        totals: [
          "",
          `${rows.length} Vendor(s)`,
          "",
          "",
          "",
          "",
          String(rows.reduce((acc, v) => acc + (getSummary(v.vendor_name)?.bill_count ?? 0), 0)),
          rows.reduce((acc, v) => acc + (getSummary(v.vendor_name)?.total_gross ?? 0), 0).toFixed(2),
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

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!addForm.vendor_name.trim()) return;
    setSaving(true);
    try {
      const res = await fetch("/api/vendors", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(addForm),
      });
      if (!res.ok) throw new Error(await res.text());
      setAddForm(emptyForm());
      setShowAdd(false);
      onNotify("Vendor saved cleanly.", "success");
      await loadVendors();
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setSaving(false);
    }
  };

  const handleSaveEdit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!editing || !editing.vendor_name.trim()) return;
    setSaving(true);
    try {
      const res = await fetch(`/api/vendors/${editing.id}`, {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          vendor_name: editing.vendor_name,
          gstin: editing.gstin,
          pan: editing.pan,
          bank_account: editing.bank_account,
          ifsc: editing.ifsc,
          phone: editing.phone,
          notes: editing.notes,
        }),
      });
      if (!res.ok) throw new Error(await res.text());
      setEditing(null);
      onNotify("Vendor updated.", "success");
      await loadVendors();
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (id: number) => {
    try {
      const res = await fetch(`/api/vendors/${id}`, { method: "DELETE" });
      if (!res.ok) throw new Error(await res.text());
      setConfirmDelete(null);
      onNotify("Vendor deleted.", "info");
      await loadVendors();
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-navy-900 flex items-center gap-2">
            <Store className="w-5 h-5 text-teal-700" />
            Vendors, Payment Ledger &amp; TDS Thresholds
          </h2>
          <p className="text-sm text-slate-500">
            Click any vendor for its FY payment ledger ({financialYear === "ALL" ? "All FYs" : `FY ${financialYear}`}). Auto-flags Sec 194C (&gt;₹30k single / &gt;₹1L yearly) &amp; GST TDS (&gt;₹2.5L).
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => void handleExport(sorted, "excel", false)}
            className="inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold bg-emerald-700 text-white rounded-lg hover:bg-emerald-800"
          >
            <FileSpreadsheet className="w-4 h-4" />
            Export Excel
          </button>
          <button
            type="button"
            onClick={() => void handleExport(sorted, "pdf", false)}
            className="inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold bg-rose-700 text-white rounded-lg hover:bg-rose-800"
          >
            <FileText className="w-4 h-4" />
            Export PDF (A4)
          </button>
          {hasFilters && (
            <>
              <button
                type="button"
                onClick={() => void handleExport(sorted, "excel", true)}
                className="inline-flex items-center gap-1 px-2.5 py-2 text-xs font-semibold bg-white border border-emerald-700 text-emerald-800 rounded-lg hover:bg-emerald-50"
              >
                Filtered Excel ({sorted.length})
              </button>
              <button
                type="button"
                onClick={() => void handleExport(sorted, "pdf", true)}
                className="inline-flex items-center gap-1 px-2.5 py-2 text-xs font-semibold bg-white border border-rose-700 text-rose-800 rounded-lg hover:bg-rose-50"
              >
                Filtered PDF ({sorted.length})
              </button>
            </>
          )}
          <button
            type="button"
            onClick={() => setShowAdd((v) => !v)}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-semibold bg-navy-900 text-white rounded-lg hover:bg-navy-800"
          >
            <Plus className="w-4 h-4" />
            {showAdd ? "Hide Add Form" : "Add Vendor"}
          </button>
        </div>
      </div>

      {/* Add Form */}
      {showAdd && (
        <form
          onSubmit={handleAdd}
          className="bg-white rounded-xl border border-teal-200 p-4 shadow-sm space-y-3"
        >
          <h3 className="text-sm font-bold text-teal-900">Add New Vendor / Agency</h3>
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-2.5 text-xs">
            <input required placeholder="Vendor / Agency Name *" value={addForm.vendor_name} onChange={(e) => setAddForm((f) => ({ ...f, vendor_name: e.target.value }))} className="px-3 py-2 border border-slate-300 rounded-lg" />
            <input placeholder="GSTIN" value={addForm.gstin} onChange={(e) => setAddForm((f) => ({ ...f, gstin: e.target.value.toUpperCase() }))} className="px-3 py-2 border border-slate-300 rounded-lg font-mono" />
            <input placeholder="PAN" value={addForm.pan} onChange={(e) => setAddForm((f) => ({ ...f, pan: e.target.value.toUpperCase() }))} className="px-3 py-2 border border-slate-300 rounded-lg font-mono" />
            <input placeholder="Phone" value={addForm.phone} onChange={(e) => setAddForm((f) => ({ ...f, phone: e.target.value }))} className="px-3 py-2 border border-slate-300 rounded-lg font-mono" />
            <input placeholder="Bank Account No." value={addForm.bank_account} onChange={(e) => setAddForm((f) => ({ ...f, bank_account: e.target.value }))} className="px-3 py-2 border border-slate-300 rounded-lg font-mono" />
            <input placeholder="IFSC Code" value={addForm.ifsc} onChange={(e) => setAddForm((f) => ({ ...f, ifsc: e.target.value.toUpperCase() }))} className="px-3 py-2 border border-slate-300 rounded-lg font-mono" />
            <input placeholder="Notes (optional)" value={addForm.notes} onChange={(e) => setAddForm((f) => ({ ...f, notes: e.target.value }))} className="px-3 py-2 border border-slate-300 rounded-lg sm:col-span-2" />
          </div>
          <div className="flex justify-end gap-2">
            <button type="button" onClick={() => setShowAdd(false)} className="px-3 py-1.5 text-xs border border-slate-300 rounded-lg">Cancel</button>
            <button type="submit" disabled={saving} className="px-4 py-1.5 text-xs font-semibold bg-teal-700 text-white rounded-lg hover:bg-teal-800 disabled:opacity-50">{saving ? "Saving..." : "Save Vendor"}</button>
          </div>
        </form>
      )}

      {/* Search & Quick Filter Bar */}
      <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
        <div className="p-4 border-b border-slate-200 flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-sm font-semibold text-slate-700">{filtered.length} Vendor(s)</span>
            <div className="flex flex-wrap items-center gap-1 ml-2">
              {(
                [
                  ["ALL", "All"],
                  ["ALERTS", "TDS / GST Alerts"],
                  ["HAS_GSTIN", "Has GSTIN"],
                  ["HAS_PAN", "Has PAN"],
                  ["MISSING_BANK", "Missing Bank/IFSC"],
                ] as const
              ).map(([key, label]) => (
                <button
                  key={key}
                  type="button"
                  onClick={() => {
                    setQuickFilter(key);
                    setPage(1);
                  }}
                  className={`px-2.5 py-1 rounded-full text-[11px] font-semibold border ${
                    quickFilter === key
                      ? key === "ALERTS"
                        ? "bg-amber-600 text-white border-amber-600"
                        : "bg-teal-700 text-white border-teal-700"
                      : "bg-slate-50 text-slate-600 border-slate-200 hover:bg-slate-100"
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>
          <div className="relative w-full sm:w-80">
            <Search className="w-4 h-4 text-slate-400 absolute left-3 top-2" />
            <input
              type="text"
              placeholder="Search name, GSTIN, PAN, bank, phone..."
              value={search}
              onChange={(e) => {
                setSearch(e.target.value);
                setPage(1);
              }}
              className="w-full pl-9 pr-3 py-1.5 text-sm border border-slate-300 rounded-lg"
            />
          </div>
        </div>

        <MultiSortBar columns={sortColumns} rules={sortRules} onChange={setSortRules} />

        <div className="overflow-x-auto">
          <table className="w-full text-xs">
            <thead className="bg-slate-50 border-b text-slate-600 uppercase">
              <tr>
                <th className="py-2 px-3 text-right w-10">Sl.</th>
                <th className="py-2 px-3 text-left">Vendor / Agency Name</th>
                <th className="py-2 px-3 text-left">GSTIN / PAN</th>
                <th className="py-2 px-3 text-left">Bank / IFSC</th>
                <th className="py-2 px-3 text-left">Phone</th>
                <th className="py-2 px-3 text-right">FY Paid ({financialYear === "ALL" ? "All" : financialYear})</th>
                <th className="py-2 px-3 text-left">Threshold Alerts</th>
                <th className="py-2 px-3 text-right w-36">Actions</th>
              </tr>
              <tr className="bg-slate-50/60 border-t border-slate-200 normal-case">
                <th></th>
                <th className="py-1.5 px-2"><ColumnFilterInput value={colFilters.name} onChange={(v) => { setColFilters((c) => ({ ...c, name: v })); setPage(1); }} placeholder="Filter name" /></th>
                <th className="py-1.5 px-2"><ColumnFilterInput value={colFilters.gstin} onChange={(v) => { setColFilters((c) => ({ ...c, gstin: v })); setPage(1); }} placeholder="GSTIN" /></th>
                <th className="py-1.5 px-2"><ColumnFilterInput value={colFilters.bank} onChange={(v) => { setColFilters((c) => ({ ...c, bank: v })); setPage(1); }} placeholder="Account" /></th>
                <th className="py-1.5 px-2"><ColumnFilterInput value={colFilters.phone} onChange={(v) => { setColFilters((c) => ({ ...c, phone: v })); setPage(1); }} placeholder="Phone" /></th>
                <th></th>
                <th></th>
                <th></th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {loading ? (
                <tr><td colSpan={8} className="py-8 text-center text-slate-400">Loading vendors...</td></tr>
              ) : visibleRows.length === 0 ? (
                <tr><td colSpan={8} className="py-8 text-center text-slate-400">{vendors.length === 0 ? "No vendors added yet." : "No vendors match the current filter."}</td></tr>
              ) : (
                visibleRows.map((v, i) => {
                  const s = getSummary(v.vendor_name);
                  return (
                    <tr key={v.id} className="hover:bg-slate-50">
                      <td className="py-2 px-3 text-right font-mono text-slate-400">
                        {(page - 1) * (pageSize === "ALL" ? 0 : pageSize) + i + 1}
                      </td>
                      <td className="py-2 px-3">
                        <button
                          type="button"
                          onClick={() => void openLedger(v.vendor_name)}
                          className="font-semibold text-navy-900 hover:text-teal-700 hover:underline text-left"
                        >
                          {v.vendor_name}
                        </button>
                      </td>
                      <td className="py-2 px-3 font-mono text-[11px] text-slate-700">
                        <div>{v.gstin || "—"}</div>
                        {v.pan && <div className="text-slate-400">PAN: {v.pan}</div>}
                      </td>
                      <td className="py-2 px-3 font-mono text-[11px] text-slate-700">
                        <div>{v.bank_account || "—"}</div>
                        {v.ifsc && <div className="text-slate-400">{v.ifsc}</div>}
                      </td>
                      <td className="py-2 px-3 font-mono text-slate-700">{v.phone || "—"}</td>
                      <td className="py-2 px-3 text-right font-mono">
                        <div className="font-semibold text-slate-900">
                          {formatINR(s?.total_gross ?? 0)}
                        </div>
                        <div className="text-[10px] text-slate-400">
                          {s?.bill_count ?? 0} bill(s)
                        </div>
                      </td>
                      <td className="py-2 px-3">
                        <div className="flex flex-wrap gap-1">
                          {s?.alert_194c_single && (
                            <span className="inline-flex items-center gap-0.5 px-1.5 py-0.5 rounded bg-amber-100 text-amber-900 text-[10px] font-bold">
                              <AlertTriangle className="w-2.5 h-2.5" />
                              194C &gt;30k
                            </span>
                          )}
                          {s?.alert_194c_annual && (
                            <span className="px-1.5 py-0.5 rounded bg-orange-100 text-orange-900 text-[10px] font-bold">
                              194C &gt;1L
                            </span>
                          )}
                          {s?.alert_gst_tds_2pct && (
                            <span className="px-1.5 py-0.5 rounded bg-rose-100 text-rose-900 text-[10px] font-bold">
                              GST TDS 2%
                            </span>
                          )}
                          {!hasAlert(s) && <span className="text-slate-300">—</span>}
                        </div>
                      </td>
                      <td className="py-2 px-3">
                        <div className="flex items-center justify-end gap-1">
                          <button
                            type="button"
                            onClick={() => void openLedger(v.vendor_name)}
                            className="inline-flex items-center gap-1 px-2 py-1 rounded border border-teal-300 bg-teal-50 text-teal-800 hover:bg-teal-100 text-[10px] font-bold"
                            title="Open Vendor Payment Ledger"
                          >
                            <BookOpen className="w-3 h-3" />
                            Ledger
                          </button>
                          <button type="button" title="Edit vendor" onClick={() => setEditing({ ...v })} className="p-1.5 rounded border border-slate-200 text-slate-600 hover:bg-slate-100">
                            <Pencil className="w-3.5 h-3.5" />
                          </button>
                          {confirmDelete === v.id ? (
                            <div className="flex items-center gap-1">
                              <button type="button" onClick={() => void handleDelete(v.id)} className="px-2 py-1 rounded bg-rose-600 text-white text-[10px] font-bold">Yes</button>
                              <button type="button" onClick={() => setConfirmDelete(null)} className="px-2 py-1 rounded bg-slate-200 text-slate-700 text-[10px]">No</button>
                            </div>
                          ) : (
                            <button type="button" title="Delete vendor" onClick={() => setConfirmDelete(v.id)} className="p-1.5 rounded border border-rose-200 text-rose-600 hover:bg-rose-50">
                              <Trash2 className="w-3.5 h-3.5" />
                            </button>
                          )}
                        </div>
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
        <TablePagination
          totalRows={sorted.length}
          page={page}
          pageSize={pageSize}
          onPageChange={setPage}
          onPageSizeChange={setPageSize}
          activeFilterCount={hasFilters ? 1 : 0}
          onClearFilters={() => {
            setSearch("");
            setQuickFilter("ALL");
            setColFilters({ name: "", gstin: "", pan: "", bank: "", ifsc: "", phone: "", notes: "" });
            setPage(1);
          }}
        />
      </div>

      {/* Vendor Payment Ledger Modal */}
      {(ledgerLoading || ledgerData) && (
        <div className="fixed inset-0 z-50 bg-slate-900/55 flex items-center justify-center p-4">
          <div className="bg-white rounded-2xl shadow-2xl border border-slate-200 w-full max-w-6xl max-h-[88vh] flex flex-col overflow-hidden">
            <div className="px-5 py-3.5 bg-navy-900 text-white flex items-center justify-between">
              <div>
                <h3 className="text-sm font-bold flex items-center gap-2">
                  <BookOpen className="w-4 h-4 text-emerald-300" />
                  Vendor Payment Ledger — {ledgerData?.vendor_name || "Loading..."}
                </h3>
                <p className="text-[11px] text-slate-300">
                  Financial Year: {financialYear === "ALL" ? "All Financial Years" : financialYear}
                </p>
              </div>
              <div className="flex items-center gap-2">
                {ledgerData && (
                  <>
                    <button
                      type="button"
                      onClick={() => void handleExportLedger("excel")}
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-semibold"
                    >
                      <FileSpreadsheet className="w-3.5 h-3.5" />
                      Excel
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleExportLedger("pdf")}
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-rose-600 hover:bg-rose-500 text-white text-xs font-semibold"
                    >
                      <FileText className="w-3.5 h-3.5" />
                      PDF (A4)
                    </button>
                  </>
                )}
                <button type="button" onClick={() => setLedgerData(null)} className="p-1 rounded hover:bg-white/10">
                  <X className="w-4 h-4" />
                </button>
              </div>
            </div>

            <div className="p-5 overflow-y-auto flex-1 space-y-4">
              {ledgerLoading || !ledgerData ? (
                <p className="text-center text-sm text-slate-500 py-10">Loading vendor ledger...</p>
              ) : (
                <>
                  {hasAlert(ledgerData.summary) && (
                    <div className="rounded-xl border border-amber-300 bg-amber-50 px-4 py-2.5 text-xs text-amber-950 flex flex-wrap items-center gap-2">
                      <AlertTriangle className="w-4 h-4 text-amber-600" />
                      <strong>Statutory TDS Threshold Crossed:</strong>
                      {ledgerData.summary.alert_194c_single && (
                        <span>Single bill &gt; ₹30,000 (Sec 194C)</span>
                      )}
                      {ledgerData.summary.alert_194c_annual && (
                        <span>· Annual total &gt; ₹1,00,000 (Sec 194C)</span>
                      )}
                      {ledgerData.summary.alert_gst_tds_2pct && (
                        <span>· Annual total &gt; ₹2,50,000 (GST TDS @ 2%)</span>
                      )}
                    </div>
                  )}

                  <div className="overflow-x-auto border border-slate-200 rounded-xl">
                    <table className="w-full text-xs">
                      <thead className="bg-slate-50 border-b text-slate-600 uppercase">
                        <tr>
                          <th className="py-2 px-2.5 text-left">Bill No</th>
                          <th className="py-2 px-2.5 text-center">Date</th>
                          <th className="py-2 px-2.5 text-left">HOA</th>
                          <th className="py-2 px-2.5 text-right">Gross</th>
                          <th className="py-2 px-2.5 text-right">IT</th>
                          <th className="py-2 px-2.5 text-right">CGST</th>
                          <th className="py-2 px-2.5 text-right">SGST</th>
                          <th className="py-2 px-2.5 text-right">CESS</th>
                          <th className="py-2 px-2.5 text-right">SD</th>
                          <th className="py-2 px-2.5 text-right">BT</th>
                          <th className="py-2 px-2.5 text-right">Net</th>
                          <th className="py-2 px-2.5 text-left">TV No / Date</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-slate-100">
                        {ledgerData.bills.length === 0 ? (
                          <tr>
                            <td colSpan={12} className="py-8 text-center text-slate-400">
                              No active bills found matching exact vendor name '{ledgerData.vendor_name}'.
                            </td>
                          </tr>
                        ) : (
                          ledgerData.bills.map((b) => (
                            <tr key={b.bill_id} className="hover:bg-slate-50">
                              <td className="py-2 px-2.5 font-mono font-semibold">{b.bill_no}</td>
                              <td className="py-2 px-2.5 text-center font-mono">{b.bill_date}</td>
                              <td className="py-2 px-2.5 font-mono text-[11px]">{b.hoa_accounting}</td>
                              <td className="py-2 px-2.5 text-right font-mono">{formatINR(b.vendor_amount)}</td>
                              <td className="py-2 px-2.5 text-right font-mono">{formatINR(b.it_deduction)}</td>
                              <td className="py-2 px-2.5 text-right font-mono">{formatINR(b.cgst_deduction)}</td>
                              <td className="py-2 px-2.5 text-right font-mono">{formatINR(b.sgst_deduction)}</td>
                              <td className="py-2 px-2.5 text-right font-mono">{formatINR(b.cess_deduction)}</td>
                              <td className="py-2 px-2.5 text-right font-mono">{formatINR(b.sd_deduction)}</td>
                              <td className="py-2 px-2.5 text-right font-mono">{formatINR(b.by_transfer)}</td>
                              <td className="py-2 px-2.5 text-right font-mono font-bold text-emerald-800">{formatINR(b.net_amount)}</td>
                              <td className="py-2 px-2.5 font-mono text-[11px]">
                                {[b.tv_no, b.tv_date].filter(Boolean).join(" / ") || "—"}
                              </td>
                            </tr>
                          ))
                        )}
                      </tbody>
                      {ledgerData.bills.length > 0 && (
                        <tfoot className="bg-slate-100 border-t font-mono font-bold">
                          <tr>
                            <td colSpan={3} className="py-2 px-2.5">TOTAL ({ledgerData.summary.bill_count} Bill(s))</td>
                            <td className="py-2 px-2.5 text-right">{formatINR(ledgerData.summary.total_gross)}</td>
                            <td className="py-2 px-2.5 text-right">{formatINR(ledgerData.summary.total_it)}</td>
                            <td className="py-2 px-2.5 text-right">{formatINR(ledgerData.summary.total_cgst)}</td>
                            <td className="py-2 px-2.5 text-right">{formatINR(ledgerData.summary.total_sgst)}</td>
                            <td className="py-2 px-2.5 text-right">{formatINR(ledgerData.summary.total_cess)}</td>
                            <td className="py-2 px-2.5 text-right">{formatINR(ledgerData.summary.total_sd)}</td>
                            <td className="py-2 px-2.5 text-right">{formatINR(ledgerData.summary.total_by_transfer)}</td>
                            <td className="py-2 px-2.5 text-right text-emerald-800">{formatINR(ledgerData.summary.total_net)}</td>
                            <td></td>
                          </tr>
                        </tfoot>
                      )}
                    </table>
                  </div>
                </>
              )}
            </div>
          </div>
        </div>
      )}

      {/* Edit Modal */}
      {editing && (
        <div className="fixed inset-0 z-50 bg-slate-900/55 flex items-center justify-center p-4">
          <form onSubmit={handleSaveEdit} className="bg-white rounded-2xl shadow-2xl border border-slate-200 w-full max-w-2xl overflow-hidden">
            <div className="px-5 py-3.5 bg-navy-900 text-white flex items-center justify-between">
              <h3 className="text-sm font-bold">Edit Vendor — {editing.vendor_name}</h3>
              <button type="button" onClick={() => setEditing(null)} className="p-1 hover:bg-white/10 rounded"><X className="w-4 h-4" /></button>
            </div>
            <div className="p-5 grid grid-cols-1 sm:grid-cols-2 gap-3 text-xs">
              <label className="sm:col-span-2 font-medium text-slate-700">Vendor / Agency Name *<input required value={editing.vendor_name} onChange={(e) => setEditing({ ...editing, vendor_name: e.target.value })} className="mt-1 w-full px-3 py-2 border border-slate-300 rounded-lg" /></label>
              <label className="font-medium text-slate-700">GSTIN<input value={editing.gstin} onChange={(e) => setEditing({ ...editing, gstin: e.target.value.toUpperCase() })} className="mt-1 w-full px-3 py-2 border border-slate-300 rounded-lg font-mono" /></label>
              <label className="font-medium text-slate-700">PAN<input value={editing.pan} onChange={(e) => setEditing({ ...editing, pan: e.target.value.toUpperCase() })} className="mt-1 w-full px-3 py-2 border border-slate-300 rounded-lg font-mono" /></label>
              <label className="font-medium text-slate-700">Bank Account<input value={editing.bank_account} onChange={(e) => setEditing({ ...editing, bank_account: e.target.value })} className="mt-1 w-full px-3 py-2 border border-slate-300 rounded-lg font-mono" /></label>
              <label className="font-medium text-slate-700">IFSC<input value={editing.ifsc} onChange={(e) => setEditing({ ...editing, ifsc: e.target.value.toUpperCase() })} className="mt-1 w-full px-3 py-2 border border-slate-300 rounded-lg font-mono" /></label>
              <label className="font-medium text-slate-700">Phone<input value={editing.phone} onChange={(e) => setEditing({ ...editing, phone: e.target.value })} className="mt-1 w-full px-3 py-2 border border-slate-300 rounded-lg font-mono" /></label>
              <label className="font-medium text-slate-700">Notes<input value={editing.notes} onChange={(e) => setEditing({ ...editing, notes: e.target.value })} className="mt-1 w-full px-3 py-2 border border-slate-300 rounded-lg" /></label>
            </div>
            <div className="px-5 py-3 bg-slate-50 border-t flex justify-end gap-2">
              <button type="button" onClick={() => setEditing(null)} className="px-4 py-1.5 text-xs border border-slate-300 rounded-lg">Cancel</button>
              <button type="submit" disabled={saving} className="px-4 py-1.5 text-xs font-semibold bg-teal-700 text-white rounded-lg hover:bg-teal-800 disabled:opacity-50">{saving ? "Saving..." : "Save Changes"}</button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
};
