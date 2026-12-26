import React, { useEffect, useState } from "react";
import { Plus, Trash2 } from "lucide-react";
import { formatINR } from "../utils/format";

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

interface Props {
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}

export const ChallanTrackerReport: React.FC<Props> = ({ financialYear, onNotify }) => {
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
    try {
      const qs = financialYear && financialYear !== "ALL" ? `?fy=${encodeURIComponent(financialYear)}` : "";
      const res = await fetch(`/api/reports/challan-quarterly${qs}`);
      if (!res.ok) throw new Error(await res.text());
      const data = await res.json();
      setSummary(data.summary || []);
      setChallans(data.challans || []);
    } catch (err) {
      onNotify(`Failed loading challan report: ${String(err)}`, "error");
    }
  };

  useEffect(() => {
    void load();
  }, [financialYear]);

  const handleAdd = async (e: React.FormEvent) => {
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

  const handleDelete = async (id: number) => {
    if (!window.confirm("Delete this challan entry?")) return;
    await fetch(`/api/challans/${id}`, { method: "DELETE" });
    onNotify("Challan removed.", "info");
    await load();
  };

  return (
    <div className="space-y-4">
      <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-xs">
        <h3 className="text-sm font-bold text-navy-900 mb-3">
          Quarterly TDS / GST / CESS / SD / By-Transfer Reconciliation ({financialYear})
        </h3>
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
                  <tr key={`${s.quarter}-${s.head_type}`}>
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

      <form onSubmit={handleAdd} className="bg-white rounded-xl border border-slate-200 p-4 shadow-xs space-y-3">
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
          <input value={remarks} onChange={(e) => setRemarks(e.target.value)} placeholder="Remarks (optional)" className="flex-1 min-w-[200px] px-2.5 py-1.5 text-xs border rounded-lg" />
          <button type="submit" className="inline-flex items-center gap-1 px-3.5 py-1.5 text-xs font-semibold bg-teal-700 text-white rounded-lg hover:bg-teal-800">
            <Plus className="w-3.5 h-3.5" /> Add Challan
          </button>
        </div>
      </form>

      {challans.length > 0 && (
        <div className="bg-white rounded-xl border border-slate-200 overflow-hidden shadow-xs">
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
                <tr key={c.id}>
                  <td className="py-1.5 px-3 font-mono font-bold">{c.quarter}</td>
                  <td className="py-1.5 px-3">{c.head_type}</td>
                  <td className="py-1.5 px-3 font-mono">{c.grn_no || "—"}</td>
                  <td className="py-1.5 px-3 font-mono">{c.challan_no || "—"}</td>
                  <td className="py-1.5 px-3 font-mono">{c.challan_date || "—"}</td>
                  <td className="py-1.5 px-3 text-right font-mono font-semibold">{formatINR(c.amount)}</td>
                  <td className="py-1.5 px-3">{c.remarks}</td>
                  <td className="py-1.5 px-3 text-center">
                    <button type="button" onClick={() => void handleDelete(c.id)} className="text-rose-500 hover:text-rose-700">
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
  );
};
