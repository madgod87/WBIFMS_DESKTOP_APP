import React, { useEffect, useMemo, useState } from "react";
import { FileSpreadsheet, Search, Users, Landmark, ShieldCheck } from "lucide-react";
import { api } from "../api/client";
import type {
  BillDeductionsReportRow,
  EmdBeneficiaryReportRow,
  PbaBeneficiaryReportRow,
  WbjitMgnregaReport,
} from "../types/wbifms";
import { formatDateDDMMYYYY, formatINR } from "../utils/format";

interface ReportsViewProps {
  financialYear: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}

type ReportTab = "emd" | "pba" | "deductions" | "mgnrega";

export const ReportsView: React.FC<ReportsViewProps> = ({
  financialYear,
  onNotify,
}) => {
  const [tab, setTab] = useState<ReportTab>("emd");
  const [search, setSearch] = useState("");
  const [loading, setLoading] = useState(false);

  const [emdRows, setEmdRows] = useState<EmdBeneficiaryReportRow[]>([]);
  const [pbaRows, setPbaRows] = useState<PbaBeneficiaryReportRow[]>([]);
  const [deductionRows, setDeductionRows] = useState<BillDeductionsReportRow[]>([]);
  const [mgnReport, setMgnReport] = useState<WbjitMgnregaReport | null>(null);
  const [mgnSubView, setMgnSubView] = useState<"gp" | "head" | "bills">("gp");
  const [mgnHoaFilter, setMgnHoaFilter] = useState<string>("ALL");

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    Promise.all([
      api.getEmdBeneficiariesReport(financialYear),
      api.getPbaBeneficiariesReport(financialYear),
      api.getBillDeductionsReport(financialYear),
      api.getWbjitMgnregaReport(financialYear),
    ])
      .then(([emd, pba, deductions, mgn]) => {
        if (cancelled) return;
        setEmdRows(emd);
        setPbaRows(pba);
        setDeductionRows(deductions);
        setMgnReport(mgn);
      })
      .catch((err) => {
        if (!cancelled) onNotify(`Failed loading reports: ${String(err)}`, "error");
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [financialYear]);

  const filteredEmd = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return emdRows;
    return emdRows.filter(
      (r) =>
        r.bill_no.toLowerCase().includes(q) ||
        r.beneficiary_name.toLowerCase().includes(q) ||
        r.grn_number.toLowerCase().includes(q) ||
        r.challan_no.toLowerCase().includes(q) ||
        r.hoa_accounting.toLowerCase().includes(q)
    );
  }, [emdRows, search]);

  const emdTotal = useMemo(
    () => filteredEmd.reduce((s, r) => s + r.amount, 0),
    [filteredEmd]
  );

  const filteredPba = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return pbaRows;
    return pbaRows.filter(
      (r) =>
        r.bill_no.toLowerCase().includes(q) ||
        r.beneficiary_name.toLowerCase().includes(q) ||
        r.sanction_order_no.toLowerCase().includes(q) ||
        r.hoa_accounting.toLowerCase().includes(q) ||
        r.purpose_text.toLowerCase().includes(q)
    );
  }, [pbaRows, search]);

  const pbaTotal = useMemo(
    () => filteredPba.reduce((s, r) => s + r.amount, 0),
    [filteredPba]
  );

  const filteredDeductions = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return deductionRows;
    return deductionRows.filter((r) =>
      [
        r.bill_no,
        r.bill_type,
        r.sanction_order_no,
        r.hoa_accounting,
        r.purpose_text,
      ].some((value) => value.toLowerCase().includes(q))
    );
  }, [deductionRows, search]);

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
      if (!q) return true;
      return (
        r.gp_name.toLowerCase().includes(q) ||
        r.hoa_accounting.toLowerCase().includes(q) ||
        r.agency_name.toLowerCase().includes(q)
      );
    });
  }, [mgnReport, mgnHoaFilter, search]);

  const filteredMgnBills = useMemo(() => {
    if (!mgnReport) return [];
    const q = search.trim().toLowerCase();
    return mgnReport.bill_rows.filter((r) => {
      if (mgnHoaFilter !== "ALL" && r.hoa_accounting !== mgnHoaFilter) return false;
      if (!q) return true;
      return (
        r.bill_no.toLowerCase().includes(q) ||
        r.gp_name.toLowerCase().includes(q) ||
        r.hoa_accounting.toLowerCase().includes(q) ||
        r.description.toLowerCase().includes(q)
      );
    });
  }, [mgnReport, mgnHoaFilter, search]);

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
      onNotify(`Exported report: ${saved}`, "success");
    } catch (err) {
      onNotify(`Excel export failed: ${String(err)}`, "error");
    }
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-navy-900">Reports Center</h2>
          <p className="text-sm text-slate-500">
            Bill-wise deduction totals across all bill types, plus detailed EMD, PBA, and WBJIT MGNREGA registers.
          </p>
        </div>

        <button
          onClick={handleExport}
          className="inline-flex items-center gap-1.5 px-3.5 py-2 text-sm font-medium bg-emerald-700 text-white rounded-lg hover:bg-emerald-800"
        >
          <FileSpreadsheet className="w-4 h-4" />
          Export Current Report (.xlsx)
        </button>
      </div>

      {/* Report Switcher Tabs */}
      <div className="inline-flex flex-wrap rounded-xl border border-slate-300 bg-white p-1 gap-1 shadow-sm">
        <button
          type="button"
          onClick={() => setTab("emd")}
          className={`inline-flex items-center gap-1.5 px-4 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "emd"
              ? "bg-teal-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          <ShieldCheck className="w-3.5 h-3.5" />
          1. EMD Released Beneficiaries ({emdRows.length})
        </button>
        <button
          type="button"
          onClick={() => setTab("pba")}
          className={`inline-flex items-center gap-1.5 px-4 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "pba"
              ? "bg-indigo-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          <Users className="w-3.5 h-3.5" />
          2. PBA Beneficiaries ({pbaRows.length})
        </button>
        <button
          type="button"
          onClick={() => setTab("deductions")}
          className={`inline-flex items-center gap-1.5 px-4 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "deductions"
              ? "bg-emerald-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          3. Bill-wise Deductions ({deductionRows.length})
        </button>
        <button
          type="button"
          onClick={() => setTab("mgnrega")}
          className={`inline-flex items-center gap-1.5 px-4 py-2 text-xs font-semibold rounded-lg transition-colors ${
            tab === "mgnrega"
              ? "bg-amber-700 text-white"
              : "text-slate-600 hover:bg-slate-100"
          }`}
        >
          <Landmark className="w-3.5 h-3.5" />
          4. WBJIT MGNREGA (Head &amp; GP Wise)
        </button>
      </div>

      {/* Search Bar & Context Filters */}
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
                    onClick={() => setMgnSubView("gp")}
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
                    onClick={() => setMgnSubView("head")}
                    className={`px-2.5 py-1 rounded-md ${
                      mgnSubView === "head"
                        ? "bg-navy-900 text-white font-semibold"
                        : "text-slate-600"
                    }`}
                  >
                    Head Summary ({mgnReport.head_rows.length})
                  </button>
                  <button
                    type="button"
                    onClick={() => setMgnSubView("bills")}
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
                    onChange={(e) => setMgnHoaFilter(e.target.value)}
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

          <div className="relative w-80">
            <Search className="w-4 h-4 text-slate-400 absolute left-3 top-2.5" />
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
              onChange={(e) => setSearch(e.target.value)}
              className="w-full pl-9 pr-3 py-1.5 text-sm border border-slate-300 rounded-lg"
            />
          </div>
        </div>

        {loading ? (
          <div className="p-8 text-center text-sm text-slate-500">Loading report data...</div>
        ) : tab === "emd" ? (
          <div className="overflow-x-auto max-h-[64vh]">
            <table className="w-full text-xs">
              <thead className="bg-slate-50 text-slate-600 uppercase sticky top-0 border-b">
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
              </thead>
              <tbody className="divide-y divide-slate-100">
                {filteredEmd.length === 0 ? (
                  <tr>
                    <td colSpan={8} className="py-10 text-center text-slate-400">
                      No EMD beneficiary rows found for FY {financialYear}.
                    </td>
                  </tr>
                ) : (
                  filteredEmd.map((r, i) => (
                    <tr key={`${r.bill_no}-${r.grn_number}-${r.challan_no}-${i}`} className="hover:bg-slate-50">
                      <td className="py-2 px-3 text-slate-500">{i + 1}</td>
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
        ) : tab === "pba" ? (
          <div className="overflow-x-auto max-h-[64vh]">
            <table className="w-full text-xs">
              <thead className="bg-slate-50 text-slate-600 uppercase sticky top-0 border-b">
                <tr>
                  <th className="py-2.5 px-3 text-left">Sl.</th>
                  <th className="py-2.5 px-3 text-left">Bill No &amp; Date</th>
                  <th className="py-2.5 px-3 text-left">Sanction Order</th>
                  <th className="py-2.5 px-3 text-left">HOA</th>
                  <th className="py-2.5 px-3 text-left">PBA Beneficiary Details</th>
                  <th className="py-2.5 px-3 text-left">Purpose</th>
                  <th className="py-2.5 px-3 text-right">Amount</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {filteredPba.length === 0 ? (
                  <tr>
                    <td colSpan={7} className="py-10 text-center text-slate-400">
                      No PBA beneficiary rows found for FY {financialYear}.
                    </td>
                  </tr>
                ) : (
                  filteredPba.map((r, i) => (
                    <tr key={`${r.bill_no}-${i}`} className="hover:bg-slate-50">
                      <td className="py-2 px-3 text-slate-500">{i + 1}</td>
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
        ) : tab === "deductions" ? (
          <div className="space-y-4 p-4">
            <div className="grid grid-cols-2 md:grid-cols-4 xl:grid-cols-7 gap-2">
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
            <div className="overflow-x-auto max-h-[58vh]">
              <table className="w-full text-xs">
                <thead className="bg-slate-50 text-slate-600 uppercase sticky top-0 border-y">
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
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {filteredDeductions.length === 0 ? (
                    <tr>
                      <td colSpan={10} className="py-10 text-center text-slate-400">
                        No bills found for FY {financialYear}.
                      </td>
                    </tr>
                  ) : (
                    filteredDeductions.map((row) => (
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
              <div className="overflow-x-auto max-h-[58vh]">
                <table className="w-full text-xs">
                  <thead className="bg-slate-50 text-slate-600 uppercase sticky top-0 border-y">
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
                  </thead>
                  <tbody className="divide-y divide-slate-100">
                    {filteredMgnGp.map((r) => (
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
            ) : mgnSubView === "head" ? (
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
                  </thead>
                  <tbody className="divide-y divide-slate-100">
                    {mgnReport?.head_rows.map((h) => (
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
            ) : (
              <div className="overflow-x-auto max-h-[58vh]">
                <table className="w-full text-xs">
                  <thead className="bg-slate-50 text-slate-600 uppercase sticky top-0 border-y">
                    <tr>
                      <th className="py-2.5 px-3 text-left">Bill No &amp; Date</th>
                      <th className="py-2.5 px-3 text-left">Head of Account</th>
                      <th className="py-2.5 px-3 text-left">Matched GP</th>
                      <th className="py-2.5 px-3 text-left">Description</th>
                      <th className="py-2.5 px-3 text-left">Match</th>
                      <th className="py-2.5 px-3 text-right">Amount</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-100">
                    {filteredMgnBills.map((b, i) => (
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
            )}
          </div>
        )}
      </div>
    </div>
  );
};
