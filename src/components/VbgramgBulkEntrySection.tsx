import React, { useEffect, useState } from "react";
import { Plus, Trash2, Save, CheckCircle2, Copy } from "lucide-react";
import { api } from "../api/client";
import { checkAndConfirmDuplicates } from "../utils/duplicateGuard";
import type {
  BillDetail,
  BillFtoInput,
  HoaMaster,
  VbgramgBillType,
} from "../types/wbifms";
import { formatINR, sanitizeHoaClient, todayDDMMYYYY } from "../utils/format";
import {
  descriptionForVbgramgBill,
  isMaterialOrAdminVbgramg,
  makeDefaultFtoRows,
  purposeForVbgramgType,
  sumFtoAmounts,
  sumFtoDeductions,
  VBGRAMG_BILL_TYPES,
  VBGRAMG_GP_NAMES,
} from "../utils/vbgramg";
import { FtoSpreadsheetGrid } from "./FtoSpreadsheetGrid";

interface VbgramgBulkEntrySectionProps {
  hoas: HoaMaster[];
  financialYear: string;
  initialHoa?: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onBillsCreated: (createdBills?: BillDetail[]) => void;
}

interface BulkVbgramgRow {
  localId: number;
  hoa: string;
  billNo: string;
  billDate: string;
  sanctionNo: string;
  sanctionDate: string;
  sanctionDateSynced: boolean;
  gpName: string;
  vbgramgBillType: VbgramgBillType;
  purpose: string;
  description: string;
  descriptionCustom: boolean;
  deductionMode: "BILL_WISE" | "FTO_WISE";
  ftos: BillFtoInput[];
  itDeduction: number;
  cessDeduction: number;
  cgstDeduction: number;
  sgstDeduction: number;
  sdDeduction: number;
}

let nextLocalId = 1;

function createEmptyBulkBill(
  defaultHoa = "",
  defaultType: VbgramgBillType = "Wage Bill",
  defaultDate = todayDDMMYYYY(),
  defaultSanctionDate = defaultDate
): BulkVbgramgRow {
  const purpose = purposeForVbgramgType(defaultType);
  const gpName = VBGRAMG_GP_NAMES[0];
  return {
    localId: nextLocalId++,
    hoa: defaultHoa,
    billNo: "",
    billDate: defaultDate,
    sanctionNo: "",
    sanctionDate: defaultSanctionDate,
    sanctionDateSynced: defaultDate === defaultSanctionDate,
    gpName,
    vbgramgBillType: defaultType,
    purpose,
    description: descriptionForVbgramgBill(purpose, gpName),
    descriptionCustom: false,
    deductionMode: isMaterialOrAdminVbgramg(defaultType) ? "FTO_WISE" : "BILL_WISE",
    ftos: makeDefaultFtoRows(10),
    itDeduction: 0,
    cessDeduction: 0,
    cgstDeduction: 0,
    sgstDeduction: 0,
    sdDeduction: 0,
  };
}

export const VbgramgBulkEntrySection: React.FC<VbgramgBulkEntrySectionProps> = ({
  hoas,
  financialYear,
  initialHoa,
  onNotify,
  onBillsCreated,
}) => {
  const defaultMgnHoa =
    initialHoa ||
    hoas.find((h) => h.hoa_accounting.includes("40-2505-02-101-011"))?.hoa_accounting ||
    hoas[0]?.hoa_accounting ||
    "";

  const [rows, setRows] = useState<BulkVbgramgRow[]>(() => [
    createEmptyBulkBill(defaultMgnHoa),
  ]);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!defaultMgnHoa) return;
    setRows((prev) =>
      prev.map((row) => (row.hoa.trim() === "" ? { ...row, hoa: defaultMgnHoa } : row))
    );
  }, [defaultMgnHoa]);

  const updateRow = (localId: number, patch: Partial<BulkVbgramgRow>) => {
    setRows((prev) =>
      prev.map((row) => (row.localId === localId ? { ...row, ...patch } : row))
    );
  };

  const handleBillTypeChange = (row: BulkVbgramgRow, newType: VbgramgBillType) => {
    const newPurpose = purposeForVbgramgType(newType);
    const patch: Partial<BulkVbgramgRow> = {
      vbgramgBillType: newType,
      purpose: newPurpose,
    };
    if (!row.descriptionCustom) {
      patch.description = descriptionForVbgramgBill(newPurpose, row.gpName);
    }
    if (newType === "Wage Bill") {
      patch.deductionMode = "BILL_WISE";
      patch.itDeduction = 0;
      patch.cessDeduction = 0;
      patch.cgstDeduction = 0;
      patch.sgstDeduction = 0;
      patch.sdDeduction = 0;
      patch.ftos = row.ftos.map((f) => ({
        ...f,
        it_deduction: 0,
        cess_deduction: 0,
        cgst_deduction: 0,
        sgst_deduction: 0,
        sd_deduction: 0,
      }));
    } else if (!isMaterialOrAdminVbgramg(newType)) {
      patch.deductionMode = "BILL_WISE";
      patch.ftos = row.ftos.map((f) => ({
        ...f,
        it_deduction: 0,
        cess_deduction: 0,
        cgst_deduction: 0,
        sgst_deduction: 0,
        sd_deduction: 0,
      }));
    } else if (!isMaterialOrAdminVbgramg(row.vbgramgBillType)) {
      patch.deductionMode = "FTO_WISE";
    }
    updateRow(row.localId, patch);
  };

  const handleDeductionModeChange = (
    row: BulkVbgramgRow,
    mode: "BILL_WISE" | "FTO_WISE"
  ) => {
    if (row.deductionMode === mode) return;
    if (mode === "BILL_WISE") {
      const s = sumFtoDeductions(row.ftos);
      updateRow(row.localId, {
        deductionMode: "BILL_WISE",
        ...(s.totalDed > 0
          ? {
              itDeduction: s.it,
              cessDeduction: s.cess,
              cgstDeduction: s.cgst,
              sgstDeduction: s.sgst,
              sdDeduction: s.sd,
            }
          : {}),
        ftos: row.ftos.map((f) => ({
          ...f,
          it_deduction: 0,
          cess_deduction: 0,
          cgst_deduction: 0,
          sgst_deduction: 0,
          sd_deduction: 0,
        })),
      });
    } else {
      updateRow(row.localId, {
        deductionMode: "FTO_WISE",
        itDeduction: 0,
        cessDeduction: 0,
        cgstDeduction: 0,
        sgstDeduction: 0,
        sdDeduction: 0,
      });
    }
  };

  const handleGpChange = (row: BulkVbgramgRow, newGp: string) => {
    const patch: Partial<BulkVbgramgRow> = { gpName: newGp };
    if (!row.descriptionCustom) {
      patch.description = descriptionForVbgramgBill(row.purpose, newGp);
    }
    updateRow(row.localId, patch);
  };

  const handlePurposeChange = (row: BulkVbgramgRow, newPurpose: string) => {
    const patch: Partial<BulkVbgramgRow> = { purpose: newPurpose };
    if (!row.descriptionCustom) {
      patch.description = descriptionForVbgramgBill(newPurpose, row.gpName);
    }
    updateRow(row.localId, patch);
  };

  const handleAddBillRow = () => {
    const last = rows[rows.length - 1];
    setRows((prev) => [
      ...prev,
      createEmptyBulkBill(
        last?.hoa || defaultMgnHoa,
        last?.vbgramgBillType || "Wage Bill",
        last?.billDate || todayDDMMYYYY(),
        last?.sanctionDate || last?.billDate || todayDDMMYYYY()
      ),
    ]);
  };

  const handleSaveAll = async () => {
    const validCandidates = rows.filter((r) => {
      const ftoTotal = sumFtoAmounts(r.ftos);
      return r.billNo.trim() !== "" || ftoTotal > 0;
    });
    if (validCandidates.length === 0) {
      onNotify("Enter at least one bill number and FTO amount before saving.", "error");
      return;
    }

    for (let i = 0; i < validCandidates.length; i++) {
      const r = validCandidates[i];
      const label = r.billNo.trim() || `Bill #${i + 1}`;
      if (!r.billNo.trim()) {
        onNotify(`Bill #${i + 1}: Bill Number is required.`, "error");
        return;
      }
      if (!sanitizeHoaClient(r.hoa)) {
        onNotify(`${label}: Head of Account is required.`, "error");
        return;
      }
      if (!r.gpName.trim()) {
        onNotify(`${label}: GP Name is required.`, "error");
        return;
      }
      const cleanFtos = r.ftos.filter(
        (f) => f.fto_no.trim() !== "" || (Number(f.fto_amount) || 0) > 0
      );
      if (cleanFtos.length === 0) {
        onNotify(`${label}: Enter at least one FTO Number and Amount.`, "error");
        return;
      }
      if (cleanFtos.some((f) => !f.fto_no.trim() || (Number(f.fto_amount) || 0) <= 0)) {
        onNotify(`${label}: Each FTO row must have both FTO Number and Amount > 0.`, "error");
        return;
      }
      const total = sumFtoAmounts(cleanFtos);
      const isFtoWise =
        isMaterialOrAdminVbgramg(r.vbgramgBillType) && r.deductionMode === "FTO_WISE";
      if (isFtoWise) {
        for (const f of cleanFtos) {
          const ftoGross = Number(f.fto_amount) || 0;
          const ftoDed =
            (Number(f.it_deduction) || 0) +
            (Number(f.cess_deduction) || 0) +
            (Number(f.cgst_deduction) || 0) +
            (Number(f.sgst_deduction) || 0) +
            (Number(f.sd_deduction) || 0);
          if (ftoDed > ftoGross + 0.004) {
            onNotify(
              `${label}: FTO '${f.fto_no}' deductions (${formatINR(ftoDed)}) exceed FTO gross (${formatINR(ftoGross)}).`,
              "error"
            );
            return;
          }
        }
      }
      const ftoSum = sumFtoDeductions(cleanFtos);
      const dedTotal =
        r.vbgramgBillType === "Wage Bill"
          ? 0
          : isFtoWise
          ? ftoSum.totalDed
          : (Number(r.itDeduction) || 0) +
            (Number(r.cessDeduction) || 0) +
            (Number(r.cgstDeduction) || 0) +
            (Number(r.sgstDeduction) || 0) +
            (Number(r.sdDeduction) || 0);
      if (dedTotal > total) {
        onNotify(`${label}: Deductions cannot exceed bill amount (${formatINR(total)}).`, "error");
        return;
      }
    }

    const allFtoNos = validCandidates.flatMap((r) =>
      r.ftos.map((f) => f.fto_no.trim()).filter(Boolean)
    );
    const proceedFto = await checkAndConfirmDuplicates({ ftoNos: allFtoNos });
    if (!proceedFto) return;

    setSaving(true);
    let createdCount = 0;
    const createdBills: BillDetail[] = [];
    const failedIds = new Set<number>();
    const errors: string[] = [];

    for (const r of validCandidates) {
      const isFtoWise =
        isMaterialOrAdminVbgramg(r.vbgramgBillType) && r.deductionMode === "FTO_WISE";
      const cleanFtos = r.ftos
        .filter((f) => f.fto_no.trim() !== "" && (Number(f.fto_amount) || 0) > 0)
        .map((f) => ({
          fto_no: f.fto_no.trim(),
          fto_amount: Math.round((Number(f.fto_amount) || 0) * 100) / 100,
          it_deduction: isFtoWise ? Math.round((Number(f.it_deduction) || 0) * 100) / 100 : 0,
          cess_deduction: isFtoWise ? Math.round((Number(f.cess_deduction) || 0) * 100) / 100 : 0,
          cgst_deduction: isFtoWise ? Math.round((Number(f.cgst_deduction) || 0) * 100) / 100 : 0,
          sgst_deduction: isFtoWise ? Math.round((Number(f.sgst_deduction) || 0) * 100) / 100 : 0,
          sd_deduction: isFtoWise ? Math.round((Number(f.sd_deduction) || 0) * 100) / 100 : 0,
        }));
      const total = sumFtoAmounts(cleanFtos);
      const isWage = r.vbgramgBillType === "Wage Bill";
      const ftoSum = sumFtoDeductions(cleanFtos);
      const desc =
        r.description.trim() || descriptionForVbgramgBill(r.purpose, r.gpName);

      try {
        const created = await api.createBill({
          bill_no: r.billNo.trim(),
          bill_date: r.billDate.trim() || todayDDMMYYYY(),
          bill_type: "MGNREGA",
          sanction_order_no: r.sanctionNo.trim(),
          sanction_date: r.sanctionDate.trim() || r.billDate.trim() || todayDDMMYYYY(),
          hoa_accounting: sanitizeHoaClient(r.hoa),
          financial_year: financialYear,
          purpose_text: r.purpose.trim(),
          gp_name: r.gpName,
          vbgramg_bill_type: r.vbgramgBillType,
          deduction_mode: isFtoWise ? "FTO_WISE" : "BILL_WISE",
          bill_status: "Prepared",
          file_prep_status: "Pending",
          it_deduction: isWage ? 0 : isFtoWise ? ftoSum.it : Number(r.itDeduction) || 0,
          cess_deduction: isWage ? 0 : isFtoWise ? ftoSum.cess : Number(r.cessDeduction) || 0,
          cgst_deduction: isWage ? 0 : isFtoWise ? ftoSum.cgst : Number(r.cgstDeduction) || 0,
          sgst_deduction: isWage ? 0 : isFtoWise ? ftoSum.sgst : Number(r.sgstDeduction) || 0,
          sd_deduction: isWage ? 0 : isFtoWise ? ftoSum.sd : Number(r.sdDeduction) || 0,
          beneficiaries: [
            {
              beneficiary_name: desc,
              amount: total,
              grn_number: "",
              challan_no: "",
              challan_date: "",
            },
          ],
          ftos: cleanFtos,
          allotment_charges: [],
          allow_overdraft: false,
        });
        createdBills.push(created);
        createdCount += 1;
      } catch (err) {
        failedIds.add(r.localId);
        errors.push(`${r.billNo}: ${String(err)}`);
      }
    }

    setSaving(false);
    if (createdCount > 0) {
      onBillsCreated(createdBills);
    }
    if (errors.length === 0) {
      setRows([createEmptyBulkBill(rows[rows.length - 1]?.hoa || defaultMgnHoa)]);
      onNotify(
        `Saved ${createdCount} VB-G RAM-G bill(s) with status Prepared / Pending.`,
        "success"
      );
    } else {
      setRows((prev) => prev.filter((r) => failedIds.has(r.localId)));
      onNotify(
        `Saved ${createdCount} bill(s). ${errors.length} failed: ${errors.join(" | ")}`,
        "error"
      );
    }
  };

  return (
    <div className="bg-white rounded-xl border border-emerald-200 p-5 shadow-sm space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 pb-3">
        <div>
          <h3 className="font-bold text-navy-900 text-base flex flex-wrap items-center gap-2">
            VB-G RAM-G Bill Entry
            <span className="text-[11px] font-semibold px-2 py-0.5 rounded-full bg-emerald-100 text-emerald-800">
              Default Status: Prepared · File Prep: Pending
            </span>
            <span className="text-[11px] font-mono px-2 py-0.5 rounded-full bg-slate-100 text-slate-700 border border-slate-200">
              FY {financialYear}
            </span>
          </h3>
          <p className="text-xs text-slate-500 mt-0.5">
            Enter one or multiple VB-G RAM-G bills with FTO numbers & amounts. Paste columns of FTO numbers or amounts directly into the 10 spreadsheet cells.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={handleAddBillRow}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-slate-100 hover:bg-slate-200 text-slate-800 rounded-lg border border-slate-300"
          >
            <Plus className="w-3.5 h-3.5" />
            Add Another Bill
          </button>
          <button
            type="button"
            disabled={saving}
            onClick={handleSaveAll}
            className="inline-flex items-center gap-1.5 px-4 py-1.5 text-xs font-semibold bg-emerald-700 hover:bg-emerald-800 text-white rounded-lg shadow-sm disabled:opacity-50"
          >
            <Save className="w-3.5 h-3.5" />
            {saving
              ? "Saving..."
              : rows.length === 1
              ? "Save Bill"
              : `Save All Bills (${rows.length})`}
          </button>
        </div>
      </div>

      <datalist id="vbgramg-hoa-list">
        {hoas.map((h) => (
          <option key={h.hoa_accounting} value={h.hoa_accounting}>
            {h.description}
          </option>
        ))}
      </datalist>

      <div className="space-y-5">
        {rows.map((row, idx) => {
          const billTotal = sumFtoAmounts(row.ftos);
          const isWage = row.vbgramgBillType === "Wage Bill";
          const allowFtoWise = isMaterialOrAdminVbgramg(row.vbgramgBillType);
          const isFtoWise = allowFtoWise && row.deductionMode === "FTO_WISE";
          const ftoDeds = sumFtoDeductions(row.ftos);
          const dedTotal = isWage
            ? 0
            : isFtoWise
            ? ftoDeds.totalDed
            : (Number(row.itDeduction) || 0) +
              (Number(row.cessDeduction) || 0) +
              (Number(row.cgstDeduction) || 0) +
              (Number(row.sgstDeduction) || 0) +
              (Number(row.sdDeduction) || 0);
          const netPayable = Math.max(0, billTotal - dedTotal);

          return (
            <div
              key={row.localId}
              className="rounded-xl border border-slate-300 bg-slate-50/60 p-4 space-y-3"
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <span className="px-2.5 py-0.5 rounded-md bg-navy-900 text-white text-xs font-bold">
                    Bill #{idx + 1}
                  </span>
                  <span className="font-mono text-xs font-semibold text-emerald-800">
                    Bill Amount: {formatINR(billTotal)}
                    {!isWage && dedTotal > 0 && ` · Net: ${formatINR(netPayable)}`}
                  </span>
                </div>
                <div className="flex items-center gap-2">
                  {idx > 0 && (
                    <button
                      type="button"
                      onClick={() => {
                        const prev = rows[idx - 1];
                        updateRow(row.localId, {
                          hoa: prev.hoa,
                          billDate: prev.billDate,
                          sanctionDate: prev.sanctionDate,
                          sanctionDateSynced: prev.sanctionDateSynced,
                        });
                      }}
                      className="inline-flex items-center gap-1 px-2 py-1 text-[11px] bg-white border border-slate-300 rounded hover:bg-slate-100 text-slate-700"
                    >
                      <Copy className="w-3 h-3" />
                      Copy HOA &amp; Dates
                    </button>
                  )}
                  <button
                    type="button"
                    disabled={rows.length === 1}
                    onClick={() =>
                      setRows((prev) => prev.filter((item) => item.localId !== row.localId))
                    }
                    className="inline-flex items-center gap-1 px-2 py-1 text-[11px] text-red-700 bg-white border border-red-200 rounded hover:bg-red-50 disabled:opacity-30"
                  >
                    <Trash2 className="w-3 h-3" />
                    Remove
                  </button>
                </div>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-12 gap-3">
                <label className="md:col-span-3 text-xs font-medium text-slate-700">
                  VB-G RAM-G Bill Type *
                  <select
                    value={row.vbgramgBillType}
                    onChange={(e) =>
                      handleBillTypeChange(row, e.target.value as VbgramgBillType)
                    }
                    className="mt-1 w-full px-2.5 py-2 text-xs bg-white border border-slate-300 rounded-lg font-medium"
                  >
                    {VBGRAMG_BILL_TYPES.map((t) => (
                      <option key={t} value={t}>
                        {t}
                      </option>
                    ))}
                  </select>
                </label>

                <label className="md:col-span-3 text-xs font-medium text-slate-700">
                  Head of Account (HOA) *
                  <input
                    list="vbgramg-hoa-list"
                    value={row.hoa}
                    onChange={(e) => updateRow(row.localId, { hoa: e.target.value })}
                    onBlur={(e) =>
                      updateRow(row.localId, { hoa: sanitizeHoaClient(e.target.value) })
                    }
                    placeholder="Select or type HOA"
                    className="mt-1 w-full px-2.5 py-2 text-xs font-mono bg-white border border-slate-300 rounded-lg"
                  />
                </label>

                <label className="md:col-span-2 text-xs font-medium text-slate-700">
                  Bill Number *
                  <input
                    value={row.billNo}
                    onChange={(e) => updateRow(row.localId, { billNo: e.target.value })}
                    placeholder="01000..."
                    className="mt-1 w-full px-2.5 py-2 text-xs font-mono bg-white border border-slate-300 rounded-lg"
                  />
                </label>

                <label className="md:col-span-2 text-xs font-medium text-slate-700">
                  Bill Date *
                  <input
                    value={row.billDate}
                    onChange={(e) => {
                      const val = e.target.value;
                      updateRow(row.localId, {
                        billDate: val,
                        ...(row.sanctionDateSynced ? { sanctionDate: val } : {}),
                      });
                    }}
                    placeholder="DD/MM/YYYY"
                    className="mt-1 w-full px-2.5 py-2 text-xs bg-white border border-slate-300 rounded-lg"
                  />
                </label>

                <label className="md:col-span-1 text-xs font-medium text-slate-700">
                  Sanction No
                  <input
                    value={row.sanctionNo}
                    onChange={(e) => updateRow(row.localId, { sanctionNo: e.target.value })}
                    placeholder="e.g. 6953"
                    className="mt-1 w-full px-2 py-2 text-xs font-mono bg-white border border-slate-300 rounded-lg"
                  />
                </label>

                <label className="md:col-span-1 text-xs font-medium text-slate-700">
                  Sanction Date
                  <input
                    value={row.sanctionDate}
                    onChange={(e) =>
                      updateRow(row.localId, {
                        sanctionDate: e.target.value,
                        sanctionDateSynced: false,
                      })
                    }
                    placeholder="DD/MM/YYYY"
                    className="mt-1 w-full px-2 py-2 text-xs bg-white border border-slate-300 rounded-lg"
                  />
                </label>

                <label className="md:col-span-3 text-xs font-medium text-slate-700">
                  GP Name *
                  <select
                    value={row.gpName}
                    onChange={(e) => handleGpChange(row, e.target.value)}
                    className="mt-1 w-full px-2.5 py-2 text-xs bg-white border border-slate-300 rounded-lg font-medium"
                  >
                    {VBGRAMG_GP_NAMES.map((gp) => (
                      <option key={gp} value={gp}>
                        {gp}
                      </option>
                    ))}
                  </select>
                </label>

                <label className="md:col-span-4 text-xs font-medium text-slate-700">
                  Purpose
                  <input
                    value={row.purpose}
                    onChange={(e) => handlePurposeChange(row, e.target.value)}
                    className="mt-1 w-full px-2.5 py-2 text-xs bg-white border border-slate-300 rounded-lg"
                  />
                </label>

                <label className="md:col-span-5 text-xs font-medium text-slate-700">
                  Description (Auto-generated, editable)
                  <input
                    value={row.description}
                    onChange={(e) =>
                      updateRow(row.localId, {
                        description: e.target.value,
                        descriptionCustom: true,
                      })
                    }
                    className="mt-1 w-full px-2.5 py-2 text-xs bg-white border border-slate-300 rounded-lg"
                  />
                </label>
              </div>

              {allowFtoWise && (
                <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-indigo-200 bg-indigo-50/70 px-3 py-2 text-xs">
                  <span className="font-semibold text-indigo-950">
                    Deduction Entry Mode ({row.vbgramgBillType}): How would you like to enter deductions?
                  </span>
                  <div className="inline-flex rounded-md border border-indigo-300 bg-white p-0.5">
                    <button
                      type="button"
                      onClick={() => handleDeductionModeChange(row, "FTO_WISE")}
                      className={`px-3 py-1 text-xs font-semibold rounded transition-colors ${
                        row.deductionMode === "FTO_WISE"
                          ? "bg-indigo-700 text-white"
                          : "text-slate-700 hover:bg-slate-100"
                      }`}
                    >
                      FTO Wise (Per-FTO Deductions)
                    </button>
                    <button
                      type="button"
                      onClick={() => handleDeductionModeChange(row, "BILL_WISE")}
                      className={`px-3 py-1 text-xs font-semibold rounded transition-colors ${
                        row.deductionMode === "BILL_WISE"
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
                rows={row.ftos}
                compact
                showDeductionColumns={isFtoWise}
                onChange={(nextFtos) => updateRow(row.localId, { ftos: nextFtos })}
              />

              {isWage ? (
                <div className="flex items-center gap-2 text-xs text-emerald-800 bg-emerald-50 border border-emerald-200 rounded-lg px-3 py-2">
                  <CheckCircle2 className="w-4 h-4 text-emerald-600 shrink-0" />
                  <span>Wage Bill selected: no deductions apply.</span>
                </div>
              ) : isFtoWise ? (
                <div className="bg-white rounded-lg border border-slate-200 px-3 py-2 flex flex-wrap items-center justify-between gap-2 text-xs">
                  <span className="font-semibold text-slate-700">
                    Deductions ({row.vbgramgBillType} · FTO-Wise Totals)
                  </span>
                  <span className="font-mono text-slate-700">
                    Gross: {formatINR(billTotal)} · IT: {formatINR(ftoDeds.it)} · CESS: {formatINR(ftoDeds.cess)} · CGST: {formatINR(ftoDeds.cgst)} · SGST: {formatINR(ftoDeds.sgst)} · SD: {formatINR(ftoDeds.sd)} · Net:{" "}
                    <strong className="text-emerald-800">{formatINR(netPayable)}</strong>
                  </span>
                </div>
              ) : (
                <div className="bg-white rounded-lg border border-slate-200 p-3 space-y-2">
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-semibold text-slate-700">
                      Deductions ({row.vbgramgBillType})
                    </span>
                    <span className="font-mono text-slate-700">
                      Gross: {formatINR(billTotal)} · Ded: {formatINR(dedTotal)} · Net:{" "}
                      <strong>{formatINR(netPayable)}</strong>
                    </span>
                  </div>
                  <div className="grid grid-cols-2 md:grid-cols-5 gap-2">
                    {(
                      [
                        ["IT", "itDeduction"],
                        ["CESS", "cessDeduction"],
                        ["CGST", "cgstDeduction"],
                        ["SGST", "sgstDeduction"],
                        ["SD (optional)", "sdDeduction"],
                      ] as const
                    ).map(([label, field]) => (
                      <label key={field} className="text-[11px] font-medium text-slate-600">
                        {label}
                        <input
                          type="number"
                          min="0"
                          step="0.01"
                          value={row[field] || ""}
                          onChange={(e) =>
                            updateRow(row.localId, {
                              [field]: Number.parseFloat(e.target.value) || 0,
                            })
                          }
                          placeholder="0.00"
                          className="mt-1 w-full px-2 py-1.5 text-xs font-mono border border-slate-300 rounded"
                        />
                      </label>
                    ))}
                  </div>
                </div>
              )}
            </div>
          );
        })}
      </div>

      <div className="pt-2 border-t border-slate-200 flex items-center justify-end gap-2">
        <button
          type="button"
          onClick={handleAddBillRow}
          className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-slate-100 hover:bg-slate-200 text-slate-800 rounded-lg border border-slate-300"
        >
          <Plus className="w-3.5 h-3.5" />
          Add Another Bill
        </button>
        <button
          type="button"
          disabled={saving}
          onClick={handleSaveAll}
          className="inline-flex items-center gap-1.5 px-4 py-2 text-xs font-semibold bg-emerald-700 hover:bg-emerald-800 text-white rounded-lg shadow-sm disabled:opacity-50"
        >
          <Save className="w-3.5 h-3.5" />
          {saving
            ? "Saving..."
            : rows.length === 1
            ? "Save Bill"
            : `Save All Bills (${rows.length})`}
        </button>
      </div>
    </div>
  );
};
