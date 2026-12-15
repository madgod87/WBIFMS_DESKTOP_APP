import React, { useEffect, useState } from "react";
import {
  Search,
  Trash2,
  Download,
  Printer,
  FileSpreadsheet,
} from "lucide-react";
import { api } from "../api/client";
import type { BillDetail, BillSummary, BillType } from "../types/wbifms";
import { formatINR } from "../utils/format";

interface BillsRegisterViewProps {
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onDataChanged: () => void;
  onOpenPrintPreview: (bill: BillDetail) => void;
}

export const BillsRegisterView: React.FC<BillsRegisterViewProps> = ({
  financialYear,
  onNotify,
  onDataChanged,
  onOpenPrintPreview,
}) => {
  const [bills, setBills] = useState<BillSummary[]>([]);
  const [search, setSearch] = useState("");
  const [billTypeFilter, setBillTypeFilter] = useState<"ALL" | BillType>("ALL");
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);

  const loadBills = async () => {
    try {
      const rows = await api.listBills(financialYear);
      setBills(rows);
    } catch (err) {
      onNotify(`Failed loading bills: ${String(err)}`, "error");
    }
  };

  useEffect(() => {
    loadBills();
  }, [financialYear]);

  const handleDelete = async (billNo: string) => {
    try {
      await api.deleteBill(billNo);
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

  const handleRegeneratePdf = async (billNo: string) => {
    try {
      const res = await api.generateSanctionPdf(billNo);
      onNotify(res.message, res.typst_used ? "success" : "info");
      if (res.typst_used) {
        await api.downloadSanctionPdf(billNo);
      } else {
        const detail = await api.getBillDetail(billNo);
        onOpenPrintPreview(detail);
      }
    } catch (err) {
      onNotify(`Sanction PDF error: ${String(err)}`, "error");
    }
  };

  const handlePreview = async (billNo: string) => {
    try {
      const detail = await api.getBillDetail(billNo);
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

  const filtered = bills.filter((b) => {
    if (billTypeFilter !== "ALL" && b.bill_type !== billTypeFilter) {
      return false;
    }
    const q = search.trim().toLowerCase();
    if (!q) return true;
    return (
      b.bill_no.toLowerCase().includes(q) ||
      b.bill_type.toLowerCase().includes(q) ||
      b.sanction_order_no.toLowerCase().includes(q) ||
      b.hoa_accounting.toLowerCase().includes(q) ||
      b.purpose_text.toLowerCase().includes(q) ||
      b.allotment_keys_csv.toLowerCase().includes(q)
    );
  });

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-navy-900">Bills Register</h2>
          <p className="text-sm text-slate-500">
            Deleting a bill uses SQLite <span className="font-mono">ON DELETE CASCADE</span> to atomically release allotment balances.
          </p>
        </div>
        <button
          onClick={handleExportRegister}
          className="inline-flex items-center gap-1.5 px-3.5 py-2 text-sm font-medium bg-emerald-700 text-white rounded-lg hover:bg-emerald-800"
        >
          <FileSpreadsheet className="w-4 h-4" />
          Export Bill Register (.xlsx)
        </button>
      </div>

      <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
        <div className="p-4 border-b border-slate-200 flex flex-wrap items-center justify-between gap-3">
          <span className="text-sm font-semibold text-slate-700">
            {filtered.length} Bill(s)
          </span>
          <div className="flex flex-wrap items-center gap-2">
            <select
              value={billTypeFilter}
              onChange={(e) => setBillTypeFilter(e.target.value as "ALL" | BillType)}
              aria-label="Filter by Bill Type"
              className="px-3 py-1.5 text-sm border border-slate-300 rounded-lg bg-white text-slate-700"
            >
              <option value="ALL">All Bill Types</option>
              <option value="STANDARD">STANDARD</option>
              <option value="BENEFICIARY">BENEFICIARY (PBA)</option>
              <option value="EMD">EMD</option>
            </select>
            <div className="relative w-80">
              <Search className="w-4 h-4 text-slate-400 absolute left-3 top-2.5" />
              <input
                placeholder="Search Bill No, Type, Sanction No, HOA..."
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                className="w-full pl-9 pr-3 py-1.5 text-sm border border-slate-300 rounded-lg"
              />
            </div>
          </div>
        </div>

        <div className="overflow-x-auto">
          <table className="w-full text-sm">
            <thead className="bg-slate-50 text-slate-600 text-xs uppercase border-b">
              <tr>
                <th className="py-2.5 px-3 text-left">Bill No & Date</th>
                <th className="py-2.5 px-3 text-left">Type</th>
                <th className="py-2.5 px-3 text-left">Sanction Order</th>
                <th className="py-2.5 px-3 text-left">HOA / Allotment IDs</th>
                <th className="py-2.5 px-3 text-right">Amount</th>
                <th className="py-2.5 px-3 text-right">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {filtered.length === 0 ? (
                <tr>
                  <td colSpan={6} className="py-10 text-center text-slate-400">
                    No bills recorded for this Financial Year.
                  </td>
                </tr>
              ) : (
                filtered.map((b) => (
                  <tr key={b.bill_no} className="hover:bg-slate-50">
                    <td className="py-2.5 px-3">
                      <div className="font-mono font-semibold text-navy-900">
                        {b.bill_no}
                      </div>
                      <div className="text-xs text-slate-500">{b.bill_date}</div>
                    </td>
                    <td className="py-2.5 px-3">
                      <span
                        className={`text-[11px] font-semibold px-2 py-0.5 rounded-full ${
                          b.bill_type === "EMD"
                            ? "bg-teal-100 text-teal-800"
                            : b.bill_type === "BENEFICIARY"
                            ? "bg-indigo-100 text-indigo-800"
                            : "bg-slate-100 text-slate-700"
                        }`}
                      >
                        {b.bill_type}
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
                    </td>
                    <td className="py-2.5 px-3">
                      <div className="flex items-center justify-end gap-1.5">
                        <button
                          title="Print Preview / A4 PDF View"
                          onClick={() => handlePreview(b.bill_no)}
                          className="p-1.5 rounded-md border border-slate-200 text-slate-600 hover:bg-slate-100"
                        >
                          <Printer className="w-3.5 h-3.5" />
                        </button>
                        <button
                          title="Download Sanction Order PDF"
                          onClick={() => handleRegeneratePdf(b.bill_no)}
                          className="p-1.5 rounded-md border border-teal-200 text-teal-700 hover:bg-teal-50"
                        >
                          <Download className="w-3.5 h-3.5" />
                        </button>

                        {confirmDelete === b.bill_no ? (
                          <div className="flex items-center gap-1 ml-1">
                            <button
                              onClick={() => handleDelete(b.bill_no)}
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
                            onClick={() => setConfirmDelete(b.bill_no)}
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
      </div>
    </div>
  );
};
