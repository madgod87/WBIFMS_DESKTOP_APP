import React, { useEffect, useState } from "react";
import { FileSpreadsheet, FileText } from "lucide-react";
import { api } from "../api/client";
import { formatINR } from "../utils/format";

interface SurrenderRow {
  allotment_key: string;
  wbifms_allotment_id: string;
  allotment_type: string;
  hoa_accounting: string;
  allotment_date: string;
  memo_no: string;
  net_allotted: number;
  total_billed: number;
  remaining_balance: number;
  utilization_pct: number;
  age_days: number;
  remarks: string;
}

interface Props {
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}

export const SurrenderPlanningReport: React.FC<Props> = ({ financialYear, onNotify }) => {
  const [rows, setRows] = useState<SurrenderRow[]>([]);
  const [minAge, setMinAge] = useState(0);

  useEffect(() => {
    const qs = financialYear && financialYear !== "ALL" ? `?fy=${encodeURIComponent(financialYear)}` : "";
    fetch(`/api/reports/surrender-planning${qs}`)
      .then((r) => r.json())
      .then(setRows)
      .catch((err) => onNotify(`Failed loading surrender sheet: ${String(err)}`, "error"));
  }, [financialYear]);

  const visible = rows.filter((r) => r.age_days >= minAge);
  const totRem = visible.reduce((s, r) => s + r.remaining_balance, 0);

  const exportSheet = async (fmt: "excel" | "pdf") => {
    const payload = {
      filename_prefix: `Surrender_Planning_${financialYear}`,
      sheet_name: "Surrender Planning",
      title: "Allotment Utilization & Surrender Planning Sheet",
      subtitle: `Financial Year: ${financialYear} | Min Age: ${minAge}+ days | Unspent Total: Rs. ${totRem.toFixed(2)}`,
      landscape: true,
      columns: [
        { label: "Sl.", align: "right" as const, width: 0.4 },
        { label: "Allotment ID", align: "left" as const, width: 1.5 },
        { label: "Type", align: "center" as const, width: 0.8 },
        { label: "HOA", align: "left" as const, width: 2.0 },
        { label: "Date", align: "center" as const, width: 0.85 },
        { label: "Age (d)", align: "right" as const, width: 0.65 },
        { label: "Net Allotted", align: "right" as const, width: 1.15 },
        { label: "Billed", align: "right" as const, width: 1.05 },
        { label: "Unspent Balance", align: "right" as const, width: 1.15 },
        { label: "Util %", align: "right" as const, width: 0.65 },
      ],
      rows: visible.map((r, i) => [
        String(i + 1),
        r.wbifms_allotment_id,
        r.allotment_type || "-",
        r.hoa_accounting,
        r.allotment_date,
        String(r.age_days),
        r.net_allotted.toFixed(2),
        r.total_billed.toFixed(2),
        r.remaining_balance.toFixed(2),
        `${r.utilization_pct.toFixed(1)}%`,
      ]),
      totals: ["", "TOTAL", "", `${visible.length} rows`, "", "", "", "", totRem.toFixed(2), ""],
    };
    const saved = fmt === "excel" ? await api.downloadReportExcel(payload) : await api.downloadReportPdf(payload);
    onNotify(`Downloaded ${saved}`, "success");
  };

  return (
    <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-xs space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-sm font-bold text-navy-900">
            Allotment Utilization &amp; Surrender Planning Sheet ({visible.length})
          </h3>
          <p className="text-xs text-slate-500">
            Total Unspent Balance: <strong className="font-mono text-rose-700">{formatINR(totRem)}</strong>
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <select value={minAge} onChange={(e) => setMinAge(Number(e.target.value))} className="px-2.5 py-1.5 text-xs border rounded-lg">
            <option value={0}>All unspent allotments</option>
            <option value={30}>Older than 30 days</option>
            <option value={60}>Older than 60 days</option>
            <option value={90}>Older than 90 days</option>
          </select>
          <button type="button" onClick={() => void exportSheet("excel")} className="inline-flex items-center gap-1 px-3 py-1.5 text-xs font-semibold bg-emerald-700 text-white rounded-lg">
            <FileSpreadsheet className="w-3.5 h-3.5" /> Excel
          </button>
          <button type="button" onClick={() => void exportSheet("pdf")} className="inline-flex items-center gap-1 px-3 py-1.5 text-xs font-semibold bg-rose-700 text-white rounded-lg">
            <FileText className="w-3.5 h-3.5" /> PDF
          </button>
        </div>
      </div>

      <div className="overflow-x-auto">
        <table className="w-full text-xs">
          <thead className="bg-slate-50 border-b text-slate-600 uppercase">
            <tr>
              <th className="py-2 px-2 text-left">ID</th>
              <th className="py-2 px-2 text-left">HOA</th>
              <th className="py-2 px-2 text-left">Date</th>
              <th className="py-2 px-2 text-right">Age</th>
              <th className="py-2 px-2 text-right">Net Allotted</th>
              <th className="py-2 px-2 text-right">Billed</th>
              <th className="py-2 px-2 text-right">Unspent</th>
              <th className="py-2 px-2 text-right">Util %</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {visible.map((r) => (
              <tr key={r.allotment_key} className={r.age_days > 90 ? "bg-rose-50/40" : ""}>
                <td className="py-1.5 px-2 font-mono font-semibold">{r.wbifms_allotment_id}</td>
                <td className="py-1.5 px-2 font-mono">{r.hoa_accounting}</td>
                <td className="py-1.5 px-2 font-mono">{r.allotment_date}</td>
                <td className={`py-1.5 px-2 text-right font-mono font-semibold ${r.age_days > 90 ? "text-rose-700" : r.age_days > 60 ? "text-amber-700" : "text-slate-600"}`}>
                  {r.age_days}d
                </td>
                <td className="py-1.5 px-2 text-right font-mono">{formatINR(r.net_allotted)}</td>
                <td className="py-1.5 px-2 text-right font-mono">{formatINR(r.total_billed)}</td>
                <td className="py-1.5 px-2 text-right font-mono font-bold text-teal-800">{formatINR(r.remaining_balance)}</td>
                <td className="py-1.5 px-2 text-right font-mono">{r.utilization_pct.toFixed(1)}%</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
};
