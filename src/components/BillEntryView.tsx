import React, { useEffect, useMemo, useState } from "react";
import {
  Plus,
  Trash2,
  AlertTriangle,
  CheckCircle2,
  FileText,
  FolderOpen,
  Printer,
  Wand2,
} from "lucide-react";
import { api } from "../api/client";
import type {
  AllotmentRecord,
  BeneficiaryInput,
  BillAllotmentChargeInput,
  BillDetail,
  HoaMaster,
} from "../types/wbifms";
import {
  currentIndianFY,
  formatINR,
  rupeesToWordsClient,
  sanitizeHoaClient,
  todayDDMMYYYY,
} from "../utils/format";

interface BillEntryViewProps {
  financialYear: string;
  initialHoa?: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onBillCreated: () => void;
  onOpenPrintPreview: (bill: BillDetail) => void;
}

const emptyBeneficiary = (): BeneficiaryInput => ({
  beneficiary_name: "",
  amount: 0,
  grn_number: "",
  challan_no: "",
  challan_date: "",
});

export const BillEntryView: React.FC<BillEntryViewProps> = ({
  financialYear,
  initialHoa,
  onNotify,
  onBillCreated,
  onOpenPrintPreview,
}) => {
  const [hoas, setHoas] = useState<HoaMaster[]>([]);
  const [hoaQuery, setHoaQuery] = useState(initialHoa ?? "");
  const [selectedHoa, setSelectedHoa] = useState(initialHoa ?? "");
  const [hoaDropdownOpen, setHoaDropdownOpen] = useState(false);

  const [billType, setBillType] = useState<"STANDARD" | "EMD">("STANDARD");
  const [fy, setFy] = useState(
    financialYear === "ALL" ? currentIndianFY() : financialYear
  );
  const [billNo, setBillNo] = useState("");
  const [billDate, setBillDate] = useState(todayDDMMYYYY());
  const [sanctionOrderNo, setSanctionOrderNo] = useState("");
  const [sanctionDate, setSanctionDate] = useState(todayDDMMYYYY());
  const [purposeText, setPurposeText] = useState("");

  const [availableAllotments, setAvailableAllotments] = useState<AllotmentRecord[]>([]);
  const [charges, setCharges] = useState<BillAllotmentChargeInput[]>([
    { allotment_key: "", amount_charged: 0 },
  ]);
  const [beneficiaries, setBeneficiaries] = useState<BeneficiaryInput[]>([
    emptyBeneficiary(),
  ]);
  const [allowOverdraft, setAllowOverdraft] = useState(false);
  const [saving, setSaving] = useState(false);
  const [lastCreatedBill, setLastCreatedBill] = useState<BillDetail | null>(null);

  useEffect(() => {
    api.listHoas().then(setHoas).catch(() => {});
  }, []);

  useEffect(() => {
    if (initialHoa) {
      setSelectedHoa(initialHoa);
      setHoaQuery(initialHoa);
    }
  }, [initialHoa]);

  useEffect(() => {
    if (financialYear !== "ALL") setFy(financialYear);
  }, [financialYear]);

  // Cascading Allotment loader whenever HOA or FY changes
  useEffect(() => {
    if (!selectedHoa) {
      setAvailableAllotments([]);
      return;
    }
    api
      .listAllotments(fy, selectedHoa)
      .then((list) => {
        setAvailableAllotments(list);
        if (list.length > 0 && (!charges[0]?.allotment_key || !list.some((a) => a.allotment_key === charges[0].allotment_key))) {
          setCharges([{ allotment_key: list[0].allotment_key, amount_charged: 0 }]);
        }
      })
      .catch((err) => onNotify(`Failed loading HOA allotments: ${String(err)}`, "error"));
  }, [selectedHoa, fy]);

  const filteredHoas = useMemo(() => {
    const q = hoaQuery.trim().toLowerCase();
    if (!q) return hoas;
    return hoas.filter(
      (h) =>
        h.hoa_accounting.toLowerCase().includes(q) ||
        h.hoa_wbifms_raw.toLowerCase().includes(q) ||
        h.description.toLowerCase().includes(q)
    );
  }, [hoas, hoaQuery]);

  const beneficiaryTotal = useMemo(
    () =>
      Math.round(
        beneficiaries.reduce((sum, b) => sum + (Number(b.amount) || 0), 0) * 100
      ) / 100,
    [beneficiaries]
  );

  const chargeTotal = useMemo(
    () =>
      Math.round(
        charges.reduce((sum, c) => sum + (Number(c.amount_charged) || 0), 0) * 100
      ) / 100,
    [charges]
  );

  const balanceMap = useMemo(() => {
    const map = new Map<string, AllotmentRecord>();
    for (const a of availableAllotments) map.set(a.allotment_key, a);
    return map;
  }, [availableAllotments]);

  const overdraftItems = useMemo(() => {
    return charges
      .map((c) => {
        const allot = balanceMap.get(c.allotment_key);
        if (!allot) return null;
        const remainingAfter = allot.remaining_balance - (Number(c.amount_charged) || 0);
        if (remainingAfter < -0.005) {
          return {
            id: allot.wbifms_allotment_id,
            remaining: allot.remaining_balance,
            requested: c.amount_charged,
          };
        }
        return null;
      })
      .filter(Boolean) as { id: string; remaining: number; requested: number }[];
  }, [charges, balanceMap]);

  const totalsMatch =
    Math.round(beneficiaryTotal * 100) === Math.round(chargeTotal * 100) &&
    beneficiaryTotal > 0;

  const autoMatchSingleAllotment = () => {
    if (charges.length === 1 && beneficiaryTotal > 0) {
      setCharges([{ ...charges[0], amount_charged: beneficiaryTotal }]);
    }
  };

  // Keyboard shortcuts: Alt+B adds beneficiary, Alt+A adds allotment split
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.altKey && e.key.toLowerCase() === "b") {
        e.preventDefault();
        setBeneficiaries((prev) => [...prev, emptyBeneficiary()]);
      } else if (e.altKey && e.key.toLowerCase() === "a") {
        e.preventDefault();
        setCharges((prev) => [...prev, { allotment_key: "", amount_charged: 0 }]);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const handleEnterNext = (e: React.KeyboardEvent<HTMLFormElement>) => {
    if (e.key === "Enter" && (e.target as HTMLElement).tagName !== "TEXTAREA") {
      const form = e.currentTarget;
      const focusables = Array.from(
        form.querySelectorAll<HTMLElement>(
          'input:not([disabled]):not([type="checkbox"]), select:not([disabled])'
        )
      );
      const idx = focusables.indexOf(e.target as HTMLElement);
      if (idx >= 0 && idx < focusables.length - 1) {
        e.preventDefault();
        focusables[idx + 1].focus();
      }
    }
  };

  const handleSubmit = async (e: React.SyntheticEvent, generatePdfAfter: boolean) => {
    e.preventDefault();
    if (!selectedHoa) {
      onNotify("Please select a Head of Account first.", "error");
      return;
    }
    if (!totalsMatch) {
      onNotify(
        `Beneficiary total (${formatINR(beneficiaryTotal)}) must match Allotment charge total (${formatINR(chargeTotal)}).`,
        "error"
      );
      return;
    }

    setSaving(true);
    try {
      const created = await api.createBill({
        bill_no: billNo.trim(),
        bill_date: billDate.trim(),
        bill_type: billType,
        sanction_order_no: sanctionOrderNo.trim(),
        sanction_date: sanctionDate.trim(),
        hoa_accounting: selectedHoa,
        financial_year: fy.trim(),
        purpose_text: purposeText.trim(),
        beneficiaries: beneficiaries.map((b) => ({
          ...b,
          amount: Number(b.amount) || 0,
        })),
        allotment_charges: charges
          .filter((c) => c.allotment_key && Number(c.amount_charged) > 0)
          .map((c) => ({
            allotment_key: c.allotment_key,
            amount_charged: Number(c.amount_charged) || 0,
          })),
        allow_overdraft: allowOverdraft,
      });

      setLastCreatedBill(created);
      onBillCreated();

      if (generatePdfAfter) {
        try {
          const pdfRes = await api.generateSanctionPdf(created.bill_no);
          onNotify(pdfRes.message, pdfRes.typst_used ? "success" : "info");
          if (!pdfRes.typst_used) {
            onOpenPrintPreview(created);
          }
        } catch (pdfErr) {
          onNotify(`Bill saved, but PDF generation failed: ${String(pdfErr)}`, "error");
        }
      } else {
        onNotify(`Bill '${created.bill_no}' saved cleanly.`, "success");
      }

      // Refresh live allotment balances for this HOA
      const refreshed = await api.listAllotments(fy, selectedHoa);
      setAvailableAllotments(refreshed);

      // Reset bill number & rows for quick next entry
      setBillNo("");
      setSanctionOrderNo("");
      setBeneficiaries([emptyBeneficiary()]);
      setCharges([
        {
          allotment_key: refreshed[0]?.allotment_key ?? "",
          amount_charged: 0,
        },
      ]);
      setAllowOverdraft(false);
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-navy-900">
            Keyboard-Driven Bill Entry
          </h2>
          <p className="text-xs text-slate-500">
            Press <kbd className="px-1.5 py-0.5 bg-slate-200 rounded">Tab</kbd> /{" "}
            <kbd className="px-1.5 py-0.5 bg-slate-200 rounded">Enter</kbd> to move across fields ·{" "}
            <kbd className="px-1.5 py-0.5 bg-slate-200 rounded">Alt+B</kbd> Add Beneficiary ·{" "}
            <kbd className="px-1.5 py-0.5 bg-slate-200 rounded">Alt+A</kbd> Split Allotment
          </p>
        </div>

        {/* Bill Type Switcher */}
        <div className="inline-flex rounded-lg border border-slate-300 bg-white p-1">
          <button
            type="button"
            onClick={() => setBillType("STANDARD")}
            className={`px-3.5 py-1.5 text-xs font-semibold rounded-md transition-colors ${
              billType === "STANDARD"
                ? "bg-navy-900 text-white"
                : "text-slate-600 hover:bg-slate-100"
            }`}
          >
            Standard Bill
          </button>
          <button
            type="button"
            onClick={() => setBillType("EMD")}
            className={`px-3.5 py-1.5 text-xs font-semibold rounded-md transition-colors ${
              billType === "EMD"
                ? "bg-teal-700 text-white"
                : "text-slate-600 hover:bg-slate-100"
            }`}
          >
            EMD Refund Bill
          </button>
        </div>
      </div>

      {/* Post-save quick action bar */}
      {lastCreatedBill && (
        <div className="bg-emerald-50 border border-emerald-200 rounded-xl p-3.5 flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2 text-sm text-emerald-900">
            <CheckCircle2 className="w-5 h-5 text-emerald-600" />
            <span>
              Last saved: <strong className="font-mono">{lastCreatedBill.bill_no}</strong> (
              {formatINR(lastCreatedBill.total_amount)})
            </span>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => onOpenPrintPreview(lastCreatedBill)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium bg-white border border-emerald-300 text-emerald-900 rounded-lg hover:bg-emerald-100"
            >
              <Printer className="w-3.5 h-3.5" />
              Print / Preview Order
            </button>
            <button
              type="button"
              onClick={() =>
                api
                  .openBillFolder(lastCreatedBill.bill_no)
                  .catch((e) => onNotify(String(e), "error"))
              }
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium bg-emerald-700 text-white rounded-lg hover:bg-emerald-800"
            >
              <FolderOpen className="w-3.5 h-3.5" />
              Open Bill Folder
            </button>
          </div>
        </div>
      )}

      <form
        onKeyDown={handleEnterNext}
        onSubmit={(e) => handleSubmit(e, true)}
        className="space-y-5"
      >
        {/* Section 1: Bill & Sanction Header */}
        <div className="bg-white rounded-xl border border-slate-200 p-5 shadow-sm space-y-4">
          <div className="grid grid-cols-1 md:grid-cols-12 gap-3">
            {/* Searchable HOA Selector */}
            <div className="md:col-span-6 relative">
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Head of Account (Searchable + Auto-Sanitizer) *
              </label>
              <input
                type="text"
                value={hoaQuery}
                onFocus={() => setHoaDropdownOpen(true)}
                onChange={(e) => {
                  setHoaQuery(e.target.value);
                  setHoaDropdownOpen(true);
                }}
                onBlur={() => {
                  setTimeout(() => setHoaDropdownOpen(false), 180);
                  const sanitized = sanitizeHoaClient(hoaQuery);
                  if (sanitized && hoas.some((h) => h.hoa_accounting === sanitized)) {
                    setSelectedHoa(sanitized);
                    setHoaQuery(sanitized);
                  }
                }}
                placeholder="Type HOA code or description..."
                className="w-full px-3 py-2 text-sm font-mono border border-slate-300 rounded-lg"
              />
              {hoaDropdownOpen && filteredHoas.length > 0 && (
                <div className="absolute z-20 mt-1 w-full bg-white border border-slate-300 rounded-lg shadow-lg max-h-56 overflow-y-auto">
                  {filteredHoas.map((h) => (
                    <button
                      key={h.hoa_accounting}
                      type="button"
                      onMouseDown={() => {
                        setSelectedHoa(h.hoa_accounting);
                        setHoaQuery(h.hoa_accounting);
                        setHoaDropdownOpen(false);
                      }}
                      className="w-full text-left px-3 py-2 hover:bg-teal-50 border-b border-slate-100 last:border-0"
                    >
                      <div className="font-mono text-xs font-semibold text-navy-900">
                        {h.hoa_accounting}
                      </div>
                      {h.description && (
                        <div className="text-[11px] text-slate-500 truncate">
                          {h.description}
                        </div>
                      )}
                    </button>
                  ))}
                </div>
              )}
            </div>

            <div className="md:col-span-2">
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Financial Year *
              </label>
              <input
                required
                value={fy}
                onChange={(e) => setFy(e.target.value)}
                className="w-full px-2.5 py-2 text-sm font-mono border border-slate-300 rounded-lg"
              />
            </div>

            <div className="md:col-span-2">
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Bill No *
              </label>
              <input
                required
                value={billNo}
                onChange={(e) => setBillNo(e.target.value)}
                placeholder="BILL/25-26/001"
                className="w-full px-2.5 py-2 text-sm font-mono border border-slate-300 rounded-lg"
              />
            </div>

            <div className="md:col-span-2">
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Bill Date *
              </label>
              <input
                required
                value={billDate}
                onChange={(e) => setBillDate(e.target.value)}
                placeholder="DD/MM/YYYY"
                className="w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg"
              />
            </div>

            <div className="md:col-span-3">
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Sanction Order No *
              </label>
              <input
                required
                value={sanctionOrderNo}
                onChange={(e) => setSanctionOrderNo(e.target.value)}
                placeholder="e.g. 412/BDO/2025"
                className="w-full px-2.5 py-2 text-sm font-mono border border-slate-300 rounded-lg"
              />
            </div>

            <div className="md:col-span-2">
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Sanction Date *
              </label>
              <input
                required
                value={sanctionDate}
                onChange={(e) => setSanctionDate(e.target.value)}
                placeholder="DD/MM/YYYY"
                className="w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg"
              />
            </div>

            <div className="md:col-span-7">
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Purpose / Sanction Order "Magic Paragraph" Subject
              </label>
              <input
                value={purposeText}
                onChange={(e) => setPurposeText(e.target.value)}
                placeholder={
                  billType === "EMD"
                    ? "e.g. refund of Earnest Money Deposit for NIT No. 05/2025-26"
                    : "e.g. purchase of office stationery & contingency items for Q2"
                }
                className="w-full px-3 py-2 text-sm border border-slate-300 rounded-lg"
              />
            </div>
          </div>
        </div>

        {/* Section 2: Beneficiaries Grid */}
        <div className="bg-white rounded-xl border border-slate-200 p-5 shadow-sm space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="font-semibold text-slate-800 text-sm">
              1. Payees / Beneficiaries {billType === "EMD" && "(with GRN & Challan Details)"}
            </h3>
            <button
              type="button"
              onClick={() => setBeneficiaries((prev) => [...prev, emptyBeneficiary()])}
              className="inline-flex items-center gap-1 text-xs font-medium px-2.5 py-1.5 rounded-lg bg-slate-100 hover:bg-slate-200 text-slate-800"
            >
              <Plus className="w-3.5 h-3.5" />
              Add Row (Alt+B)
            </button>
          </div>

          <div className="space-y-2">
            {beneficiaries.map((b, idx) => (
              <div
                key={idx}
                className="grid grid-cols-12 gap-2 items-center bg-slate-50/70 p-2 rounded-lg border border-slate-200/80"
              >
                <div className={billType === "EMD" ? "col-span-3" : "col-span-8"}>
                  <input
                    required
                    placeholder="Beneficiary / Agency Name"
                    value={b.beneficiary_name}
                    onChange={(e) => {
                      const next = [...beneficiaries];
                      next[idx] = { ...next[idx], beneficiary_name: e.target.value };
                      setBeneficiaries(next);
                    }}
                    className="w-full px-2.5 py-1.5 text-sm bg-white border border-slate-300 rounded-md"
                  />
                </div>

                {billType === "EMD" && (
                  <>
                    <div className="col-span-2">
                      <input
                        placeholder="GRN No."
                        value={b.grn_number}
                        onChange={(e) => {
                          const next = [...beneficiaries];
                          next[idx] = { ...next[idx], grn_number: e.target.value };
                          setBeneficiaries(next);
                        }}
                        className="w-full px-2 py-1.5 text-xs font-mono bg-white border border-slate-300 rounded-md"
                      />
                    </div>
                    <div className="col-span-2">
                      <input
                        placeholder="Challan No."
                        value={b.challan_no}
                        onChange={(e) => {
                          const next = [...beneficiaries];
                          next[idx] = { ...next[idx], challan_no: e.target.value };
                          setBeneficiaries(next);
                        }}
                        className="w-full px-2 py-1.5 text-xs font-mono bg-white border border-slate-300 rounded-md"
                      />
                    </div>
                    <div className="col-span-2">
                      <input
                        placeholder="Challan Date"
                        value={b.challan_date}
                        onChange={(e) => {
                          const next = [...beneficiaries];
                          next[idx] = { ...next[idx], challan_date: e.target.value };
                          setBeneficiaries(next);
                        }}
                        className="w-full px-2 py-1.5 text-xs bg-white border border-slate-300 rounded-md"
                      />
                    </div>
                  </>
                )}

                <div className={billType === "EMD" ? "col-span-2" : "col-span-3"}>
                  <input
                    required
                    type="number"
                    step="0.01"
                    min="0"
                    placeholder="Amount (₹)"
                    value={b.amount || ""}
                    onChange={(e) => {
                      const next = [...beneficiaries];
                      next[idx] = {
                        ...next[idx],
                        amount: parseFloat(e.target.value) || 0,
                      };
                      setBeneficiaries(next);
                    }}
                    className="w-full px-2.5 py-1.5 text-sm font-mono text-right bg-white border border-slate-300 rounded-md"
                  />
                </div>

                <div className="col-span-1 flex justify-end">
                  <button
                    type="button"
                    disabled={beneficiaries.length === 1}
                    onClick={() =>
                      setBeneficiaries((prev) => prev.filter((_, i) => i !== idx))
                    }
                    className="p-1.5 text-slate-400 hover:text-red-600 disabled:opacity-30"
                  >
                    <Trash2 className="w-4 h-4" />
                  </button>
                </div>
              </div>
            ))}
          </div>

          <div className="pt-2 border-t border-slate-100 flex flex-wrap items-center justify-between gap-2 text-xs">
            <span className="text-slate-600 italic">
              <strong>In Words:</strong> {rupeesToWordsClient(beneficiaryTotal)}
            </span>
            <span className="font-mono text-sm font-bold text-navy-900">
              Total: {formatINR(beneficiaryTotal)}
            </span>
          </div>
        </div>

        {/* Section 3: Cascading Sanction / Allotment Selector with Live Balance Badge */}
        <div className="bg-white rounded-xl border border-slate-200 p-5 shadow-sm space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h3 className="font-semibold text-slate-800 text-sm">
                2. Charge Against WBIFMS Allotment / Sanction ID(s)
              </h3>
              <p className="text-xs text-slate-500">
                Live balance badges update automatically from SQLite. Split across multiple allotments if needed.
              </p>
            </div>
            <div className="flex items-center gap-2">
              {charges.length === 1 && beneficiaryTotal > 0 && (
                <button
                  type="button"
                  onClick={autoMatchSingleAllotment}
                  className="inline-flex items-center gap-1 text-xs font-medium px-2.5 py-1.5 rounded-lg bg-teal-50 text-teal-800 border border-teal-200 hover:bg-teal-100"
                >
                  <Wand2 className="w-3.5 h-3.5" />
                  Auto-Fill {formatINR(beneficiaryTotal)}
                </button>
              )}
              <button
                type="button"
                onClick={() =>
                  setCharges((prev) => [
                    ...prev,
                    { allotment_key: "", amount_charged: 0 },
                  ])
                }
                className="inline-flex items-center gap-1 text-xs font-medium px-2.5 py-1.5 rounded-lg bg-slate-100 hover:bg-slate-200 text-slate-800"
              >
                <Plus className="w-3.5 h-3.5" />
                Split Allotment (Alt+A)
              </button>
            </div>
          </div>

          {availableAllotments.length === 0 ? (
            <div className="text-xs text-amber-800 bg-amber-50 border border-amber-200 rounded-lg p-3">
              {selectedHoa
                ? `No allotments found under HOA ${selectedHoa} for FY ${fy}. Import allotments or add one manually first.`
                : "Select a Head of Account above to load its available WBIFMS Sanction IDs."}
            </div>
          ) : (
            <div className="space-y-2.5">
              {charges.map((c, idx) => {
                const allot = balanceMap.get(c.allotment_key);
                const remAfter = allot
                  ? allot.remaining_balance - (Number(c.amount_charged) || 0)
                  : 0;
                const isOver = allot ? remAfter < -0.005 : false;
                return (
                  <div
                    key={idx}
                    className="grid grid-cols-12 gap-2 items-center bg-slate-50/70 p-2.5 rounded-lg border border-slate-200"
                  >
                    <div className="col-span-5">
                      <select
                        required
                        value={c.allotment_key}
                        onChange={(e) => {
                          const next = [...charges];
                          next[idx] = { ...next[idx], allotment_key: e.target.value };
                          setCharges(next);
                        }}
                        className="w-full px-2.5 py-1.5 text-sm font-mono bg-white border border-slate-300 rounded-md"
                      >
                        <option value="">-- Select WBIFMS Sanction / Allotment ID --</option>
                        {availableAllotments.map((a) => (
                          <option key={a.allotment_key} value={a.allotment_key}>
                            {a.wbifms_allotment_id} ({a.allotment_date}) — Rem:{" "}
                            {formatINR(a.remaining_balance)}
                          </option>
                        ))}
                      </select>
                    </div>

                    {/* Live Balance Badge */}
                    <div className="col-span-3">
                      {allot ? (
                        <div
                          className={`text-xs px-2.5 py-1.5 rounded-md border font-mono flex items-center justify-between ${
                            isOver
                              ? "bg-red-50 border-red-300 text-red-700 font-semibold"
                              : "bg-emerald-50 border-emerald-200 text-emerald-800"
                          }`}
                        >
                          <span>Avail:</span>
                          <span>{formatINR(allot.remaining_balance)}</span>
                        </div>
                      ) : (
                        <span className="text-xs text-slate-400">Select an ID</span>
                      )}
                    </div>

                    <div className="col-span-3">
                      <input
                        required
                        type="number"
                        step="0.01"
                        min="0"
                        placeholder="Charge Amount (₹)"
                        value={c.amount_charged || ""}
                        onChange={(e) => {
                          const next = [...charges];
                          next[idx] = {
                            ...next[idx],
                            amount_charged: parseFloat(e.target.value) || 0,
                          };
                          setCharges(next);
                        }}
                        className="w-full px-2.5 py-1.5 text-sm font-mono text-right bg-white border border-slate-300 rounded-md"
                      />
                    </div>

                    <div className="col-span-1 flex justify-end">
                      <button
                        type="button"
                        disabled={charges.length === 1}
                        onClick={() =>
                          setCharges((prev) => prev.filter((_, i) => i !== idx))
                        }
                        className="p-1.5 text-slate-400 hover:text-red-600 disabled:opacity-30"
                      >
                        <Trash2 className="w-4 h-4" />
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}

          {/* Overdraft Warning */}
          {overdraftItems.length > 0 && (
            <div className="bg-red-50 border border-red-300 rounded-lg p-3 text-xs text-red-800 space-y-2">
              <div className="flex items-center gap-2 font-semibold">
                <AlertTriangle className="w-4 h-4 text-red-600" />
                Overdraft Warning Detected!
              </div>
              {overdraftItems.map((o) => (
                <div key={o.id}>
                  Allotment <span className="font-mono font-semibold">{o.id}</span> has only{" "}
                  <span className="font-mono">{formatINR(o.remaining)}</span> remaining, but you
                  are charging <span className="font-mono">{formatINR(o.requested)}</span>.
                </div>
              ))}
              <label className="inline-flex items-center gap-2 pt-1 cursor-pointer">
                <input
                  type="checkbox"
                  checked={allowOverdraft}
                  onChange={(e) => setAllowOverdraft(e.target.checked)}
                />
                <span>Override overdraft guard (not recommended)</span>
              </label>
            </div>
          )}

          {/* Footer Reconciliation & Submit */}
          <div className="pt-3 border-t border-slate-200 flex flex-wrap items-center justify-between gap-3">
            <div className="text-xs">
              {totalsMatch ? (
                <span className="inline-flex items-center gap-1.5 text-emerald-700 font-semibold">
                  <CheckCircle2 className="w-4 h-4" />
                  Balanced: Beneficiaries = Allotments ({formatINR(beneficiaryTotal)})
                </span>
              ) : (
                <span className="inline-flex items-center gap-1.5 text-amber-700 font-medium">
                  <AlertTriangle className="w-4 h-4" />
                  Difference: {formatINR(beneficiaryTotal - chargeTotal)} (Beneficiaries:{" "}
                  {formatINR(beneficiaryTotal)} vs Charged: {formatINR(chargeTotal)})
                </span>
              )}
            </div>

            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={saving || !totalsMatch || (overdraftItems.length > 0 && !allowOverdraft)}
                onClick={(e) => handleSubmit(e, false)}
                className="px-4 py-2 text-sm font-medium bg-white border border-slate-300 text-slate-800 rounded-lg hover:bg-slate-50 disabled:opacity-50"
              >
                Save Bill Only
              </button>
              <button
                type="submit"
                disabled={saving || !totalsMatch || (overdraftItems.length > 0 && !allowOverdraft)}
                className="inline-flex items-center gap-1.5 px-5 py-2 text-sm font-semibold bg-teal-600 text-white rounded-lg hover:bg-teal-700 shadow-sm disabled:opacity-50"
              >
                <FileText className="w-4 h-4" />
                {saving ? "Saving..." : "Save & Generate Sanction Order PDF"}
              </button>
            </div>
          </div>
        </div>
      </form>
    </div>
  );
};
