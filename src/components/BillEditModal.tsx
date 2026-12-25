import React, { useEffect, useMemo, useState } from "react";
import { api } from "../api/client";
import type {
  AllotmentRecord,
  BillDetail,
  BillFtoInput,
  BillTypeConfig,
  CreateBillRequest,
  HoaMaster,
} from "../types/wbifms";
import { formatDateDDMMYYYY, formatINR } from "../utils/format";
import {
  BILL_STATUS_OPTIONS,
  FILE_PREP_STATUS_OPTIONS,
  isMaterialOrAdminVbgramg,
  normalizeDisplayFtoRows,
  sumFtoAmounts,
  sumFtoDeductions,
  supportsBillAndFileStatus,
  VBGRAMG_BILL_TYPES,
  VBGRAMG_GP_NAMES,
} from "../utils/vbgramg";
import { FtoSpreadsheetGrid } from "./FtoSpreadsheetGrid";

interface BillEditModalProps {
  bill: BillDetail;
  billTypes: BillTypeConfig[];
  onClose: () => void;
  onSaved: (bill: BillDetail) => void;
  onNotify: (message: string, type?: "success" | "error" | "info") => void;
}

const emptyBeneficiary = () => ({
  beneficiary_name: "",
  amount: 0,
  grn_number: "",
  challan_no: "",
  challan_date: "",
});

export const BillEditModal: React.FC<BillEditModalProps> = ({
  bill,
  billTypes,
  onClose,
  onSaved,
  onNotify,
}) => {
  const [form, setForm] = useState<CreateBillRequest>({
    bill_no: bill.bill_no,
    bill_date: bill.bill_date,
    bill_type: bill.bill_type,
    sanction_order_no: bill.sanction_order_no,
    sanction_date: bill.sanction_date,
    hoa_accounting: bill.hoa_accounting,
    financial_year: bill.financial_year,
    purpose_text: bill.purpose_text,
    gp_name: bill.gp_name || "",
    vbgramg_bill_type: bill.vbgramg_bill_type || "",
    deduction_mode: bill.deduction_mode || "BILL_WISE",
    bill_status: bill.bill_status || "Prepared",
    file_prep_status: bill.file_prep_status || "Pending",
    it_deduction: bill.it_deduction,
    cess_deduction: bill.cess_deduction,
    cgst_deduction: bill.cgst_deduction,
    sgst_deduction: bill.sgst_deduction,
    sd_deduction: bill.sd_deduction,
    by_transfer: bill.by_transfer ?? 0,
    gross_amount_override: bill.gross_amount_override ?? 0,
    beneficiaries: bill.beneficiaries.map(({ beneficiary_name, amount, grn_number, challan_no, challan_date }) => ({
      beneficiary_name,
      amount,
      grn_number,
      challan_no,
      challan_date,
    })),
    ftos: normalizeDisplayFtoRows(
      (bill.ftos || []).map((f) => ({
        fto_no: f.fto_no,
        fto_amount: f.fto_amount,
        it_deduction: f.it_deduction || 0,
        cess_deduction: f.cess_deduction || 0,
        cgst_deduction: f.cgst_deduction || 0,
        sgst_deduction: f.sgst_deduction || 0,
        sd_deduction: f.sd_deduction || 0,
      })),
      10
    ),
    allotment_charges: bill.allotment_charges.map(({ allotment_key, amount_charged }) => ({
      allotment_key,
      amount_charged,
    })),
    allow_overdraft: false,
  });
  const [hoas, setHoas] = useState<HoaMaster[]>([]);
  const [allotments, setAllotments] = useState<AllotmentRecord[]>([]);
  const [saving, setSaving] = useState(false);
  const [showByTransfer, setShowByTransfer] = useState((bill.by_transfer ?? 0) > 0);
  const gross = useMemo(
    () => form.beneficiaries.reduce((sum, item) => sum + (Number(item.amount) || 0), 0),
    [form.beneficiaries]
  );
  const deductions =
    form.it_deduction + form.cess_deduction + form.cgst_deduction + form.sgst_deduction + form.sd_deduction + (form.by_transfer || 0);

  useEffect(() => {
    api.listHoas().then(setHoas).catch((err) => onNotify(`Failed loading HOAs: ${String(err)}`, "error"));
  }, []);

  useEffect(() => {
    api.listAllotments(form.financial_year, form.hoa_accounting)
      .then(setAllotments)
      .catch((err) => onNotify(`Failed loading allotments: ${String(err)}`, "error"));
  }, [form.financial_year, form.hoa_accounting]);

  const update = <K extends keyof CreateBillRequest>(key: K, value: CreateBillRequest[K]) => {
    setForm((current) => ({ ...current, [key]: value }));
  };

  const updateBeneficiary = (index: number, key: string, value: string | number) => {
    setForm((current) => ({
      ...current,
      beneficiaries: current.beneficiaries.map((item, i) =>
        i === index ? { ...item, [key]: value } : item
      ),
    }));
  };

  const typeChanged = form.bill_type !== bill.bill_type;
  const isEmdBill =
    billTypes.find((type) => type.code === form.bill_type)?.entry_mode === "EMD";
  const isVbgramgBill =
    form.bill_type === "MGNREGA" ||
    Boolean(form.gp_name) ||
    Boolean(form.vbgramg_bill_type) ||
    (bill.ftos && bill.ftos.length > 0);
  const isWageBill = form.vbgramg_bill_type === "Wage Bill";
  const allowFtoWise = isVbgramgBill && isMaterialOrAdminVbgramg(form.vbgramg_bill_type);
  const isFtoWiseMode = allowFtoWise && form.deduction_mode === "FTO_WISE";
  const ftoDeds = useMemo(
    () => sumFtoDeductions((form.ftos || []) as BillFtoInput[]),
    [form.ftos]
  );
  const effectiveDeductions = isWageBill ? 0 : isFtoWiseMode ? ftoDeds.totalDed : deductions;

  const handleSave = async (event: React.FormEvent) => {
    event.preventDefault();
    setSaving(true);
    try {
      const cleanFtos = (form.ftos || [])
        .filter((f) => f.fto_no.trim() !== "" && (Number(f.fto_amount) || 0) > 0)
        .map((f) => ({
          fto_no: f.fto_no.trim(),
          fto_amount: Math.round((Number(f.fto_amount) || 0) * 100) / 100,
          it_deduction: isFtoWiseMode ? Math.round((Number(f.it_deduction) || 0) * 100) / 100 : 0,
          cess_deduction: isFtoWiseMode ? Math.round((Number(f.cess_deduction) || 0) * 100) / 100 : 0,
          cgst_deduction: isFtoWiseMode ? Math.round((Number(f.cgst_deduction) || 0) * 100) / 100 : 0,
          sgst_deduction: isFtoWiseMode ? Math.round((Number(f.sgst_deduction) || 0) * 100) / 100 : 0,
          sd_deduction: isFtoWiseMode ? Math.round((Number(f.sd_deduction) || 0) * 100) / 100 : 0,
        }));
      const isWage = form.vbgramg_bill_type === "Wage Bill";
      const usesStatus = supportsBillAndFileStatus(form.bill_type);
      const payload: CreateBillRequest = {
        ...form,
        deduction_mode: isFtoWiseMode ? "FTO_WISE" : "BILL_WISE",
        bill_status: usesStatus ? form.bill_status || "Prepared" : "",
        file_prep_status: usesStatus ? form.file_prep_status || "Pending" : "",
        it_deduction: isWage ? 0 : isFtoWiseMode ? ftoDeds.it : form.it_deduction,
        cess_deduction: isWage ? 0 : isFtoWiseMode ? ftoDeds.cess : form.cess_deduction,
        cgst_deduction: isWage ? 0 : isFtoWiseMode ? ftoDeds.cgst : form.cgst_deduction,
        sgst_deduction: isWage ? 0 : isFtoWiseMode ? ftoDeds.sgst : form.sgst_deduction,
        sd_deduction: isWage ? 0 : isFtoWiseMode ? ftoDeds.sd : form.sd_deduction,
        ftos: cleanFtos,
      };
      const saved = await api.updateBill({ original_bill_id: bill.bill_id, bill: payload });
      onSaved(saved);
    } catch (err) {
      onNotify(`Bill update failed: ${String(err)}`, "error");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-slate-950/60 p-4 overflow-y-auto" role="dialog" aria-modal="true" aria-label="Edit bill">
      <form onSubmit={handleSave} className="mx-auto my-6 max-w-5xl rounded-xl bg-white shadow-2xl">
        <div className="sticky top-0 z-10 flex items-center justify-between border-b bg-white px-5 py-4 rounded-t-xl">
          <div>
            <h2 className="font-bold text-navy-900">Edit Bill</h2>
            <p className="text-xs text-slate-500">Changes update allotment balances transactionally.</p>
          </div>
          <button type="button" onClick={onClose} className="text-sm text-slate-600 hover:text-slate-900">Close</button>
        </div>
        <div className="p-5 space-y-5">
          <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
            {([
              ["Bill number", "bill_no"],
              ["Bill date", "bill_date"],
              ["Sanction order no.", "sanction_order_no"],
              ["Sanction date", "sanction_date"],
              ["Financial year", "financial_year"],
              ["Purpose", "purpose_text"],
            ] as const).map(([label, key]) => (
              <label key={key} className="text-xs font-medium text-slate-700">
                {label}
                <input
                  required={key !== "purpose_text"}
                  value={form[key] as string}
                  onChange={(e) => update(key, e.target.value)}
                  className="mt-1 w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg"
                />
              </label>
            ))}
            <label className="text-xs font-medium text-slate-700">
              Bill type
              <select
                value={form.bill_type}
                onChange={(e) => update("bill_type", e.target.value)}
                className="mt-1 w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg bg-white"
              >
                {billTypes.filter((type) => type.active).map((type) => (
                  <option key={type.code} value={type.code}>{type.display_name}</option>
                ))}
              </select>
            </label>
            <label className="text-xs font-medium text-slate-700">
              Head of Account
              <select
                value={form.hoa_accounting}
                onChange={(e) => update("hoa_accounting", e.target.value)}
                className="mt-1 w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg bg-white"
              >
                {hoas.map((hoa) => (
                  <option key={hoa.hoa_accounting} value={hoa.hoa_accounting}>{hoa.hoa_accounting}</option>
                ))}
              </select>
            </label>
            {supportsBillAndFileStatus(form.bill_type) && (
              <>
                <label className="text-xs font-medium text-slate-700">
                  Bill Status {bill.bill_status_updated_at ? `(${formatDateDDMMYYYY(bill.bill_status_updated_at)})` : ""}
                  <select
                    value={form.bill_status || "Prepared"}
                    onChange={(e) => update("bill_status", e.target.value)}
                    className="mt-1 w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg bg-white"
                  >
                    {BILL_STATUS_OPTIONS.map((st) => (
                      <option key={st} value={st}>{st}</option>
                    ))}
                  </select>
                </label>
                <label className="text-xs font-medium text-slate-700">
                  File Prep Status {bill.file_prep_status_updated_at ? `(${formatDateDDMMYYYY(bill.file_prep_status_updated_at)})` : ""}
                  <select
                    value={form.file_prep_status || "Pending"}
                    onChange={(e) => update("file_prep_status", e.target.value)}
                    className="mt-1 w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg bg-white"
                  >
                    {FILE_PREP_STATUS_OPTIONS.map((st) => (
                      <option key={st} value={st}>{st}</option>
                    ))}
                  </select>
                </label>
              </>
            )}
            {isVbgramgBill && (
              <>
                <label className="text-xs font-medium text-slate-700">
                  VB-G RAM-G Bill Type
                  <select
                    value={form.vbgramg_bill_type || ""}
                    onChange={(e) => {
                      const next = e.target.value;
                      setForm((cur) => ({
                        ...cur,
                        vbgramg_bill_type: next,
                        deduction_mode: isMaterialOrAdminVbgramg(next)
                          ? cur.deduction_mode || "BILL_WISE"
                          : "BILL_WISE",
                        ...(next === "Wage Bill"
                          ? { it_deduction: 0, cess_deduction: 0, cgst_deduction: 0, sgst_deduction: 0, sd_deduction: 0 }
                          : {}),
                        ...(!isMaterialOrAdminVbgramg(next)
                          ? {
                              ftos: (cur.ftos || []).map((f) => ({
                                ...f,
                                it_deduction: 0,
                                cess_deduction: 0,
                                cgst_deduction: 0,
                                sgst_deduction: 0,
                                sd_deduction: 0,
                              })),
                            }
                          : {}),
                      }));
                    }}
                    className="mt-1 w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg bg-white"
                  >
                    <option value="">-- Select --</option>
                    {VBGRAMG_BILL_TYPES.map((t) => (
                      <option key={t} value={t}>{t}</option>
                    ))}
                  </select>
                </label>
                <label className="text-xs font-medium text-slate-700">
                  GP Name
                  <select
                    value={form.gp_name || ""}
                    onChange={(e) => update("gp_name", e.target.value)}
                    className="mt-1 w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg bg-white"
                  >
                    <option value="">-- Select GP --</option>
                    {VBGRAMG_GP_NAMES.map((gp) => (
                      <option key={gp} value={gp}>{gp}</option>
                    ))}
                    {form.gp_name && !VBGRAMG_GP_NAMES.includes(form.gp_name) && (
                      <option value={form.gp_name}>{form.gp_name}</option>
                    )}
                  </select>
                </label>
              </>
            )}
          </div>
          {typeChanged && (
            <p className="rounded-lg border border-amber-300 bg-amber-50 p-3 text-xs text-amber-900">
              Changing the bill type changes which template will be used for future PDF generation.
            </p>
          )}

          {isVbgramgBill && (
            <section className="space-y-2">
              {allowFtoWise && (
                <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-indigo-200 bg-indigo-50/70 px-3 py-2 text-xs">
                  <span className="font-semibold text-indigo-950">
                    Deduction Entry Mode ({form.vbgramg_bill_type}):
                  </span>
                  <div className="inline-flex rounded-md border border-indigo-300 bg-white p-0.5">
                    <button
                      type="button"
                      onClick={() => {
                        setForm((cur) => ({
                          ...cur,
                          deduction_mode: "FTO_WISE",
                          it_deduction: 0,
                          cess_deduction: 0,
                          cgst_deduction: 0,
                          sgst_deduction: 0,
                          sd_deduction: 0,
                        }));
                      }}
                      className={`px-3 py-1 text-xs font-semibold rounded transition-colors ${
                        isFtoWiseMode
                          ? "bg-indigo-700 text-white"
                          : "text-slate-700 hover:bg-slate-100"
                      }`}
                    >
                      FTO Wise
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        const s = sumFtoDeductions((form.ftos || []) as BillFtoInput[]);
                        setForm((cur) => ({
                          ...cur,
                          deduction_mode: "BILL_WISE",
                          ...(s.totalDed > 0
                            ? {
                                it_deduction: s.it,
                                cess_deduction: s.cess,
                                cgst_deduction: s.cgst,
                                sgst_deduction: s.sgst,
                                sd_deduction: s.sd,
                              }
                            : {}),
                          ftos: (cur.ftos || []).map((f) => ({
                            ...f,
                            it_deduction: 0,
                            cess_deduction: 0,
                            cgst_deduction: 0,
                            sgst_deduction: 0,
                            sd_deduction: 0,
                          })),
                        }));
                      }}
                      className={`px-3 py-1 text-xs font-semibold rounded transition-colors ${
                        !isFtoWiseMode
                          ? "bg-indigo-700 text-white"
                          : "text-slate-700 hover:bg-slate-100"
                      }`}
                    >
                      Total Bill Wise
                    </button>
                  </div>
                </div>
              )}
              <FtoSpreadsheetGrid
                rows={(form.ftos || []) as BillFtoInput[]}
                compact
                showDeductionColumns={isFtoWiseMode}
                onChange={(nextFtos) => {
                  const total = sumFtoAmounts(nextFtos);
                  setForm((cur) => ({
                    ...cur,
                    ftos: nextFtos,
                    beneficiaries:
                      total > 0 && cur.beneficiaries.length === 1
                        ? [{ ...cur.beneficiaries[0], amount: total }]
                        : cur.beneficiaries,
                  }));
                }}
              />
            </section>
          )}

          <section className="space-y-2">
            <h3 className="text-sm font-semibold">Beneficiaries / descriptions</h3>
            {form.beneficiaries.map((item, index) => (
              <div key={index} className="grid grid-cols-1 md:grid-cols-12 gap-2">
                <input
                  required
                  value={item.beneficiary_name}
                  onChange={(e) => updateBeneficiary(index, "beneficiary_name", e.target.value)}
                  placeholder="Name / description"
                  className={`${isEmdBill ? "md:col-span-4" : "md:col-span-8"} px-2.5 py-2 text-sm border border-slate-300 rounded-lg`}
                />
                <input
                  type="number" min="0" step="0.01" required
                  value={item.amount}
                  onChange={(e) => updateBeneficiary(index, "amount", Number(e.target.value) || 0)}
                  aria-label="Beneficiary amount"
                  className={`${isEmdBill ? "md:col-span-2" : "md:col-span-3"} px-2.5 py-2 text-sm border border-slate-300 rounded-lg`}
                />
                {isEmdBill && (
                  <>
                    <input
                      value={item.grn_number}
                      onChange={(e) => updateBeneficiary(index, "grn_number", e.target.value)}
                      placeholder="GRN"
                      className="md:col-span-2 px-2.5 py-2 text-sm border border-slate-300 rounded-lg"
                    />
                    <input
                      value={item.challan_no}
                      onChange={(e) => updateBeneficiary(index, "challan_no", e.target.value)}
                      placeholder="Challan no."
                      className="md:col-span-1 px-2.5 py-2 text-sm border border-slate-300 rounded-lg"
                    />
                    <input
                      value={item.challan_date}
                      onChange={(e) => updateBeneficiary(index, "challan_date", e.target.value)}
                      placeholder="Challan date"
                      className="md:col-span-2 px-2.5 py-2 text-sm border border-slate-300 rounded-lg"
                    />
                  </>
                )}
                <button
                  type="button"
                  onClick={() => update("beneficiaries", form.beneficiaries.filter((_, i) => i !== index))}
                  className="text-xs text-red-700"
                  aria-label="Remove row"
                  style={{ gridColumn: "span 1" }}
                >
                  Remove
                </button>
              </div>
            ))}
            <button type="button" onClick={() => update("beneficiaries", [...form.beneficiaries, emptyBeneficiary()])} className="text-xs text-teal-700 underline">
              Add beneficiary / description
            </button>
          </section>

          <section className="space-y-2">
            <h3 className="text-sm font-semibold">Allotment charges</h3>
            {form.allotment_charges.map((charge, index) => (
              <div key={index} className="grid grid-cols-1 md:grid-cols-6 gap-2">
                <select
                  value={charge.allotment_key}
                  onChange={(e) => update("allotment_charges", form.allotment_charges.map((item, i) => i === index ? { ...item, allotment_key: e.target.value } : item))}
                  className="md:col-span-4 px-2.5 py-2 text-sm border border-slate-300 rounded-lg bg-white"
                >
                  <option value="">Select allotment</option>
                  {allotments.map((allotment) => (
                    <option key={allotment.allotment_key} value={allotment.allotment_key}>
                      {allotment.wbifms_allotment_id} · balance {formatINR(allotment.remaining_balance)}
                    </option>
                  ))}
                  {!allotments.some((item) => item.allotment_key === charge.allotment_key) && charge.allotment_key && (
                    <option value={charge.allotment_key}>{charge.allotment_key} · existing charge</option>
                  )}
                </select>
                <input
                  type="number" min="0" step="0.01"
                  value={charge.amount_charged}
                  onChange={(e) => update("allotment_charges", form.allotment_charges.map((item, i) => i === index ? { ...item, amount_charged: Number(e.target.value) || 0 } : item))}
                  className="md:col-span-1 px-2.5 py-2 text-sm border border-slate-300 rounded-lg"
                />
                <button
                  type="button"
                  onClick={() => update("allotment_charges", form.allotment_charges.filter((_, i) => i !== index))}
                  className="text-xs text-red-700"
                >
                  Remove
                </button>
              </div>
            ))}
            <div className="flex flex-wrap gap-3">
              <button type="button" onClick={() => update("allotment_charges", [...form.allotment_charges, { allotment_key: "", amount_charged: 0 }])} className="text-xs text-teal-700 underline">
                Add allotment charge
              </button>
              <label className="text-xs text-amber-800">
                <input type="checkbox" checked={form.allow_overdraft} onChange={(e) => update("allow_overdraft", e.target.checked)} /> Allow overdraft
              </label>
            </div>
          </section>

          <section className="space-y-2">
            <h3 className="text-sm font-semibold">Deductions</h3>
            {isWageBill ? (
              <p className="text-xs text-emerald-700">Wage Bill: no deductions applicable.</p>
            ) : isFtoWiseMode ? (
              <p className="text-xs text-indigo-800">
                FTO-wise deductions enabled: edit IT, CESS, CGST, SGST, and SD directly in each FTO row above.
              </p>
            ) : (
              <div className="grid grid-cols-2 md:grid-cols-5 gap-2">
                {([
                  ["IT", "it_deduction"],
                  ["CESS", "cess_deduction"],
                  ["CGST", "cgst_deduction"],
                  ["SGST", "sgst_deduction"],
                  ["SD (optional)", "sd_deduction"],
                ] as const).map(([label, key]) => (
                  <label key={key} className="text-xs text-slate-700">
                    {label}
                    <input type="number" min="0" step="0.01" value={form[key]} onChange={(e) => update(key, Number(e.target.value) || 0)} className="mt-1 w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg" />
                  </label>
                ))}
              </div>
            )}
            <p className="text-xs text-slate-600">Gross {formatINR(gross)} · Deductions + By Transfer {formatINR(effectiveDeductions)} · Net {formatINR(Math.max(0, gross - effectiveDeductions))}</p>
            <div className="pt-2 border-t border-slate-100 flex flex-wrap items-center gap-3">
              <label className="inline-flex items-center gap-2 text-xs font-medium text-slate-700 cursor-pointer select-none">
                <input
                  type="checkbox"
                  checked={(form.by_transfer || 0) > 0 || showByTransfer}
                  onChange={(e) => {
                    const on = e.target.checked;
                    setShowByTransfer(on);
                    if (!on) update("by_transfer", 0);
                  }}
                  className="rounded border-slate-300 text-indigo-600"
                />
                Enable By Transfer (Optional)
              </label>
              {((form.by_transfer || 0) > 0 || showByTransfer) && (
                <label className="inline-flex items-center gap-2 text-xs font-medium text-slate-700">
                  <span>By Transfer (₹):</span>
                  <input
                    type="number"
                    min="0"
                    step="0.01"
                    value={form.by_transfer || 0}
                    onChange={(e) => update("by_transfer", Number(e.target.value) || 0)}
                    className="w-40 px-2.5 py-1.5 text-sm border border-indigo-300 rounded-lg font-mono bg-indigo-50/40"
                  />
                </label>
              )}
            </div>
          </section>
        </div>
        <div className="flex justify-end gap-2 border-t px-5 py-4">
          <button type="button" onClick={onClose} className="px-4 py-2 text-sm border border-slate-300 rounded-lg">Cancel</button>
          <button disabled={saving} type="submit" className="px-4 py-2 text-sm font-semibold bg-teal-700 text-white rounded-lg disabled:opacity-50">
            {saving ? "Saving..." : "Save Bill Changes"}
          </button>
        </div>
      </form>
    </div>
  );
};
