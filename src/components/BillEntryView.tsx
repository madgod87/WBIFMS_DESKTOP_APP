import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  Plus,
  Trash2,
  AlertTriangle,
  CheckCircle2,
  FileText,
  Printer,
  Wand2,
  Upload,
  Download,
  FileSpreadsheet,
} from "lucide-react";
import { api } from "../api/client";
import type {
  AllotmentRecord,
  BatchBillImportSummary,
  BeneficiaryInput,
  BillAllotmentChargeInput,
  BillDetail,
  BillType,
  BillTypeConfig,
  HoaMaster,
  VbgramgFtoSyncSummary,
} from "../types/wbifms";
import {
  currentIndianFY,
  formatINR,
  rupeesToWordsClient,
  sanitizeHoaClient,
  todayDDMMYYYY,
} from "../utils/format";
import { VbgramgBulkEntrySection } from "./VbgramgBulkEntrySection";
import { supportsBillAndFileStatus } from "../utils/vbgramg";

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

  const [billType, setBillType] = useState<BillType>("STANDARD");
  const [billTypes, setBillTypes] = useState<BillTypeConfig[]>([]);
  const activeBillTypes = billTypes.filter((type) => type.active);
  const selectedBillType = billTypes.find((type) => type.code === billType);
  const entryMode = selectedBillType?.entry_mode ?? "STANDARD";
  const showBatchExcelUpload =
    Boolean(billType) && (entryMode === "STANDARD" || entryMode === "BENEFICIARY" || billType !== "EMD");
  const [fy, setFy] = useState(
    financialYear === "ALL" ? currentIndianFY() : financialYear
  );
  const [billNo, setBillNo] = useState("");
  const [billDate, setBillDate] = useState(todayDDMMYYYY());
  const [sanctionOrderNo, setSanctionOrderNo] = useState("");
  const [sanctionDate, setSanctionDate] = useState(todayDDMMYYYY());
  const [sanctionDateSynced, setSanctionDateSynced] = useState(true);
  const [purposeText, setPurposeText] = useState("");
  const [ftoSyncSummary, setFtoSyncSummary] = useState<VbgramgFtoSyncSummary | null>(null);
  const [ftoSyncing, setFtoSyncing] = useState(false);
  const [itDeduction, setItDeduction] = useState(0);
  const [cessDeduction, setCessDeduction] = useState(0);
  const [cgstDeduction, setCgstDeduction] = useState(0);
  const [sgstDeduction, setSgstDeduction] = useState(0);
  const [sdDeduction, setSdDeduction] = useState(0);
  const [enableByTransfer, setEnableByTransfer] = useState(false);
  const [byTransfer, setByTransfer] = useState(0);
  const [showBulkPaste, setShowBulkPaste] = useState(false);
  const [bulkText, setBulkText] = useState("");
  const [formatAsPba, setFormatAsPba] = useState(true);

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
  const [batchUploading, setBatchUploading] = useState(false);
  const [batchSummary, setBatchSummary] = useState<BatchBillImportSummary | null>(null);

  const stdExcelRef = useRef<HTMLInputElement | null>(null);
  const ftoExcelRef = useRef<HTMLInputElement | null>(null);
  const emdExcelRef = useRef<HTMLInputElement | null>(null);
  const pbaExcelRef = useRef<HTMLInputElement | null>(null);
  const isVbgramg = billType === "MGNREGA";

  useEffect(() => {
    api.listHoas().then(setHoas).catch(() => {});
    api.listBillTypes()
      .then((types) => {
        setBillTypes(types);
        if (!types.some((type) => type.active && type.code === billType)) {
          setBillType(types.find((type) => type.active)?.code ?? "");
        }
      })
      .catch((err) => onNotify(`Failed loading bill types: ${String(err)}`, "error"));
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
  const deductionTotal =
    (Number(itDeduction) || 0) +
    (Number(cessDeduction) || 0) +
    (Number(cgstDeduction) || 0) +
    (Number(sgstDeduction) || 0) +
    (Number(sdDeduction) || 0) +
    (enableByTransfer ? Number(byTransfer) || 0 : 0);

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

  const hasActiveCharges = chargeTotal > 0;
  const totalsMatch =
    Math.round(beneficiaryTotal * 100) === Math.round(chargeTotal * 100) &&
    beneficiaryTotal > 0;
  const canSubmit =
    beneficiaryTotal > 0 &&
    deductionTotal <= beneficiaryTotal &&
    Boolean(billType) &&
    (!hasActiveCharges || totalsMatch) &&
    (overdraftItems.length === 0 || allowOverdraft);

  const autoMatchSingleAllotment = () => {
    if (charges.length === 1 && beneficiaryTotal > 0) {
      setCharges([{ ...charges[0], amount_charged: beneficiaryTotal }]);
    }
  };

  const handleVbgramgFtoSync = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    setFtoSyncing(true);
    setFtoSyncSummary(null);
    try {
      const res = await api.uploadVbgramgFtoExcel(file, fy);
      setFtoSyncSummary(res);
      onBillCreated();
      onNotify(
        `VB-G RAM-G Excel synced: ${res.matched_bills} existing bill(s) updated, ${res.added_bills} missing bill(s) added, ${res.ftos_written} FTO(s) saved.`,
        "success"
      );
    } catch (err) {
      onNotify(`VB-G RAM-G Excel sync failed: ${String(err)}`, "error");
    } finally {
      setFtoSyncing(false);
    }
  };

  const handleStdBatchUpload = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    setBatchUploading(true);
    setBatchSummary(null);
    try {
      const res = await api.uploadStandardBatchExcel(file, fy, billType);
      setBatchSummary(res);
      onBillCreated();
      api.listHoas().then(setHoas).catch(() => {});
      const typeLabel = selectedBillType?.display_name ?? billType;
      onNotify(
        `Batch Excel import: ${res.bills_created} ${typeLabel} bill(s) created from ${res.rows_processed} row(s).`,
        res.bills_created > 0 ? "success" : "info"
      );
    } catch (err) {
      onNotify(`Batch upload failed: ${String(err)}`, "error");
    } finally {
      setBatchUploading(false);
    }
  };

  const applyParsedDeductions = (res: {
    it_deduction: number;
    cess_deduction: number;
    cgst_deduction: number;
    sgst_deduction: number;
    sd_deduction: number;
  }) => {
    const hasAny =
      res.it_deduction > 0 ||
      res.cess_deduction > 0 ||
      res.cgst_deduction > 0 ||
      res.sgst_deduction > 0 ||
      res.sd_deduction > 0;
    if (hasAny) {
      setItDeduction(res.it_deduction);
      setCessDeduction(res.cess_deduction);
      setCgstDeduction(res.cgst_deduction);
      setSgstDeduction(res.sgst_deduction);
      setSdDeduction(res.sd_deduction);
    }
    return hasAny;
  };

  const handleEmdExcelUpload = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    try {
      const res = await api.uploadEmdExcelRows(file);
      setBeneficiaries(res.rows);
      const hasDed = applyParsedDeductions(res);
      onNotify(
        `Loaded ${res.rows.length} EMD agency/challan row(s) from Excel${hasDed ? " with deductions" : ""}.`,
        "success"
      );
    } catch (err) {
      onNotify(`EMD Excel parse failed: ${String(err)}`, "error");
    }
  };

  const handlePbaExcelUpload = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    try {
      const res = await api.uploadPbaExcelRows(file);
      setBeneficiaries(res.rows);
      const hasDed = applyParsedDeductions(res);
      onNotify(
        `Loaded ${res.rows.length} PBA beneficiary row(s) from Excel${hasDed ? " with deductions" : ""}.`,
        "success"
      );
    } catch (err) {
      onNotify(`PBA Excel parse failed: ${String(err)}`, "error");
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
    if (beneficiaryTotal <= 0) {
      onNotify("Total beneficiary / description amount must be greater than ₹0.", "error");
      return;
    }
    if (hasActiveCharges && !totalsMatch) {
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
        gp_name: "",
        vbgramg_bill_type: "",
        bill_status: supportsBillAndFileStatus(billType) ? "Prepared" : "",
        file_prep_status: supportsBillAndFileStatus(billType) ? "Pending" : "",
        it_deduction: Number(itDeduction) || 0,
        cess_deduction: Number(cessDeduction) || 0,
        cgst_deduction: Number(cgstDeduction) || 0,
        sgst_deduction: Number(sgstDeduction) || 0,
        sd_deduction: Number(sdDeduction) || 0,
        by_transfer: enableByTransfer ? Number(byTransfer) || 0 : 0,
        beneficiaries: beneficiaries.map((b) => ({
          ...b,
          amount: Number(b.amount) || 0,
        })),
        ftos: [],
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
          const pdfRes = await api.generateSanctionPdf(created.bill_id);
          if (pdfRes.typst_used) {
            const filename = await api.downloadSanctionPdf(created.bill_id);
            onNotify(`Bill '${created.bill_no}' saved & downloaded ${filename}`, "success");
          } else {
            onNotify(pdfRes.message, "info");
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
      setPurposeText("");
      setBeneficiaries([emptyBeneficiary()]);
      setItDeduction(0);
      setCessDeduction(0);
      setCgstDeduction(0);
      setSgstDeduction(0);
      setSdDeduction(0);
      setEnableByTransfer(false);
      setByTransfer(0);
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

  const handleDownloadLastCreatedBill = async () => {
    if (!lastCreatedBill) return;
    try {
      const pdfResult = await api.generateSanctionPdf(lastCreatedBill.bill_id);
      if (pdfResult.typst_used) {
        const filename = await api.downloadSanctionPdf(lastCreatedBill.bill_id);
        onNotify(`Downloaded ${filename}`, "success");
      } else {
        onNotify(pdfResult.message, "info");
        onOpenPrintPreview(lastCreatedBill);
      }
    } catch (err) {
      onNotify(`PDF generation failed: ${String(err)}`, "error");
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
        <div className="flex flex-wrap gap-1 rounded-lg border border-slate-300 bg-white p-1">
          {activeBillTypes.map((type) => (
            <button
              key={type.code}
              type="button"
              onClick={() => {
                setBillType(type.code);
                setBatchSummary(null);
                setFtoSyncSummary(null);
              }}
              className={`px-3.5 py-1.5 text-xs font-semibold rounded-md transition-colors ${
                billType === type.code
                  ? "bg-navy-900 text-white"
                  : "text-slate-600 hover:bg-slate-100"
              }`}
            >
              {type.display_name}
            </button>
          ))}
        </div>
      </div>

      {/* Batch Excel Upload Card (Standard, WBJIT, and all manually created bill types) */}
      {showBatchExcelUpload && (
        <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-sm space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h3 className="font-semibold text-slate-800 text-sm flex items-center gap-2">
                <FileSpreadsheet className="w-4 h-4 text-emerald-700" />
                Batch {selectedBillType?.display_name ?? billType} Bill Entry via Excel (.xlsx / .xls / .csv)
              </h3>
              <p className="text-xs text-slate-500 mt-0.5">
                {entryMode === "BENEFICIARY" ? (
                  <>
                    Columns: <span className="font-mono">HOA · BILL NO · BILL DATE · SANCTION NO · SANCTION DATE · ALLOTMENT ID (Optional) · PURPOSE (Optional) · PBA BENEFICIARY DETAILS · AMOUNT</span> · Optional Deductions:{" "}
                    <span className="font-mono">IT · CESS · CGST · SGST · SD · NET AMOUNT</span>
                  </>
                ) : (
                  <>
                    Columns: <span className="font-mono">BILL NO · BILL DATE · SANCTION NO · SANCTION DATE · PURPOSE (Optional) · DESCRIPTION · HOA · ALLOTMENT ID (Optional) · AMOUNT</span> · Optional Deductions:{" "}
                    <span className="font-mono">IT · CESS · CGST · SGST · SD · NET AMOUNT</span>
                  </>
                )}{" "}
                (Dates: <span className="font-mono">DD/MM/YYYY</span>; saved as <span className="font-semibold text-slate-700">{selectedBillType?.display_name ?? billType}</span>)
              </p>
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() =>
                  api
                    .downloadSampleStandardExcel(billType)
                    .catch((e) => onNotify(String(e), "error"))
                }
                className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium bg-slate-100 hover:bg-slate-200 text-slate-800 rounded-lg border border-slate-300"
              >
                <Download className="w-3.5 h-3.5" />
                Download Sample Excel
              </button>
              <input
                ref={stdExcelRef}
                type="file"
                accept=".xlsx,.xls,.csv"
                onChange={handleStdBatchUpload}
                className="hidden"
              />
              <button
                type="button"
                disabled={batchUploading}
                onClick={() => stdExcelRef.current?.click()}
                className="inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-semibold bg-emerald-700 hover:bg-emerald-800 text-white rounded-lg disabled:opacity-50"
              >
                <Upload className="w-3.5 h-3.5" />
                {batchUploading ? "Importing..." : "Upload Batch Excel"}
              </button>
              {isVbgramg && (
                <>
                  <input
                    ref={ftoExcelRef}
                    type="file"
                    accept=".xlsx,.xls,.csv"
                    onChange={handleVbgramgFtoSync}
                    className="hidden"
                  />
                  <button
                    type="button"
                    disabled={ftoSyncing}
                    onClick={() => ftoExcelRef.current?.click()}
                    className="inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-semibold bg-indigo-700 hover:bg-indigo-800 text-white rounded-lg disabled:opacity-50"
                  >
                    <FileSpreadsheet className="w-3.5 h-3.5" />
                    {ftoSyncing ? "Syncing FTOs..." : "Sync VB-G RAM-G FTO Excel"}
                  </button>
                </>
              )}
            </div>
          </div>

          {ftoSyncSummary && (
            <div className="bg-indigo-50 border border-indigo-200 rounded-lg p-3 text-xs text-indigo-950 flex items-center justify-between gap-2">
              <span>
                FTO Excel sync complete: <strong>{ftoSyncSummary.matched_bills}</strong> existing bill(s) updated,{" "}
                <strong>{ftoSyncSummary.added_bills}</strong> missing bill(s) added,{" "}
                <strong>{ftoSyncSummary.ftos_written}</strong> FTO(s) saved.
              </span>
              <button
                type="button"
                onClick={() => setFtoSyncSummary(null)}
                className="underline text-indigo-800"
              >
                Dismiss
              </button>
            </div>
          )}

          {batchSummary && (
            <div className="bg-emerald-50 border border-emerald-200 rounded-lg p-3 text-xs text-emerald-900 space-y-1">
              <div className="flex items-center justify-between">
                <span className="font-semibold">
                  Created {batchSummary.bills_created} {selectedBillType?.display_name ?? billType} bill(s) from {batchSummary.rows_processed} row(s)
                  {batchSummary.created_bill_nos.length > 0 &&
                    `: ${batchSummary.created_bill_nos.slice(0, 6).join(", ")}${batchSummary.created_bill_nos.length > 6 ? "..." : ""}`}
                </span>
                <button
                  type="button"
                  onClick={() => setBatchSummary(null)}
                  className="underline text-emerald-800"
                >
                  Dismiss
                </button>
              </div>
              {batchSummary.warnings.length > 0 && (
                <ul className="list-disc ml-5 text-amber-800 space-y-0.5">
                  {batchSummary.warnings.slice(0, 8).map((w, i) => (
                    <li key={i}>{w}</li>
                  ))}
                </ul>
              )}
            </div>
          )}
        </div>
      )}

      {/* Dedicated VB-G RAM-G Bill Entry Section */}
      {isVbgramg && (
        <VbgramgBulkEntrySection
          hoas={hoas}
          financialYear={fy}
          initialHoa={selectedHoa}
          onNotify={onNotify}
          onBillsCreated={(createdBills) => {
            if (createdBills && createdBills.length > 0) {
              setLastCreatedBill(createdBills[createdBills.length - 1]);
            }
            onBillCreated();
          }}
        />
      )}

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
              onClick={handleDownloadLastCreatedBill}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium bg-emerald-700 text-white rounded-lg hover:bg-emerald-800"
            >
              <Download className="w-3.5 h-3.5" />
              Download PDF
            </button>
          </div>
        </div>
      )}

      {!isVbgramg && (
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
                onChange={(e) => {
                  const val = e.target.value;
                  setBillDate(val);
                  if (sanctionDateSynced) {
                    setSanctionDate(val);
                  }
                }}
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
                onChange={(e) => {
                  setSanctionDate(e.target.value);
                  setSanctionDateSynced(false);
                }}
                placeholder="DD/MM/YYYY"
                className="w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg"
              />
            </div>

            <div className="md:col-span-7">
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Purpose / Subject Text{" "}
                <span className="font-normal text-slate-400">
                  {entryMode === "BENEFICIARY"
                    ? "(used in: for the purpose of <Purpose> in favour of Nnos beneficiaries)"
                    : entryMode === "EMD"
                    ? "(optional — leave blank for auto summary of challans & agencies)"
                    : "(optional — leave blank for 'purpose as mentioned below')"}
                </span>
              </label>
              <input
                value={purposeText}
                onChange={(e) => setPurposeText(e.target.value)}
                placeholder={
                  entryMode === "EMD"
                    ? "Leave blank for auto: Release of Earnest Money of N challans in favour of M nos agencies"
                    : entryMode === "BENEFICIARY"
                    ? "e.g. PBA 2nd instalment"
                    : "Leave blank or enter custom Purpose line"
                }
                className="w-full px-3 py-2 text-sm border border-slate-300 rounded-lg"
              />
            </div>
          </div>
        </div>

        <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-sm space-y-3">
          <div>
            <h3 className="font-semibold text-slate-800 text-sm">Bill Deductions</h3>
            <p className="text-xs text-slate-500">
              Gross is the total of the description/payee amounts. Enter deductions in rupees; SD is optional.
            </p>
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
            <div className="rounded-lg border border-slate-200 bg-slate-50 px-3 py-2">
              <p className="text-xs text-slate-500">Gross Amount</p>
              <p className="text-sm font-semibold font-mono text-slate-800">{formatINR(beneficiaryTotal)}</p>
            </div>
            <div className="rounded-lg border border-slate-200 bg-slate-50 px-3 py-2">
              <p className="text-xs text-slate-500">Total Deductions</p>
              <p className="text-sm font-semibold font-mono text-slate-800">{formatINR(deductionTotal)}</p>
            </div>
            <div className="rounded-lg border border-slate-200 bg-slate-50 px-3 py-2">
              <p className="text-xs text-slate-500">Net Payable</p>
              <p className="text-sm font-semibold font-mono text-slate-800">{formatINR(Math.max(0, beneficiaryTotal - deductionTotal))}</p>
            </div>
          </div>
          <div className="grid grid-cols-2 md:grid-cols-5 gap-3">
            {([
              ["IT", itDeduction, setItDeduction],
              ["CESS", cessDeduction, setCessDeduction],
              ["CGST", cgstDeduction, setCgstDeduction],
              ["SGST", sgstDeduction, setSgstDeduction],
              ["SD (optional)", sdDeduction, setSdDeduction],
            ] as const).map(([label, value, setter]) => (
              <label key={label} className="text-xs font-medium text-slate-700">
                {label}
                <input
                  type="number"
                  min="0"
                  step="0.01"
                  value={value}
                  onChange={(e) => setter(Number(e.target.value) || 0)}
                  className="mt-1 w-full px-2.5 py-2 text-sm border border-slate-300 rounded-lg"
                />
              </label>
            ))}
          </div>
          {deductionTotal > beneficiaryTotal && (
            <p className="text-xs text-red-700">Deductions + By Transfer cannot exceed the gross bill amount.</p>
          )}
          <div className="pt-2 border-t border-slate-100 flex flex-wrap items-center gap-3">
            <label className="inline-flex items-center gap-2 text-xs font-medium text-slate-700 cursor-pointer select-none">
              <input
                type="checkbox"
                checked={enableByTransfer}
                onChange={(e) => {
                  const on = e.target.checked;
                  setEnableByTransfer(on);
                  if (!on) setByTransfer(0);
                }}
                className="rounded border-slate-300 text-indigo-600"
              />
              Enable By Transfer (Optional)
            </label>
            {enableByTransfer && (
              <label className="inline-flex items-center gap-2 text-xs font-medium text-slate-700">
                <span>By Transfer (₹):</span>
                <input
                  type="number"
                  min="0"
                  step="0.01"
                  value={byTransfer}
                  onChange={(e) => setByTransfer(Number(e.target.value) || 0)}
                  className="w-40 px-2.5 py-1.5 text-sm border border-indigo-300 rounded-lg font-mono bg-indigo-50/40"
                />
              </label>
            )}
          </div>
        </div>

        {/* Section 2: Beneficiaries Grid */}
        <div className="bg-white rounded-xl border border-slate-200 p-5 shadow-sm space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="font-semibold text-slate-800 text-sm">
              1. {entryMode === "EMD" ? "Agencies / Challan Details" : "Description / Payees"}{" "}
              <span className="text-xs font-normal text-slate-500">
                ({beneficiaries.length} {beneficiaries.length === 1 ? "row" : "rows"})
              </span>
            </h3>
            <div className="flex flex-wrap items-center gap-2">
              {entryMode === "EMD" && (
                <>
                  <button
                    type="button"
                    onClick={() =>
                      api
                        .downloadSampleEmdExcel()
                        .catch((e) => onNotify(String(e), "error"))
                    }
                    className="inline-flex items-center gap-1 text-xs font-medium px-2.5 py-1.5 rounded-lg bg-slate-100 hover:bg-slate-200 text-slate-800 border border-slate-300"
                  >
                    <Download className="w-3.5 h-3.5" />
                    Sample EMD Excel
                  </button>
                  <input
                    ref={emdExcelRef}
                    type="file"
                    accept=".xlsx,.xls,.csv"
                    onChange={handleEmdExcelUpload}
                    className="hidden"
                  />
                  <button
                    type="button"
                    onClick={() => emdExcelRef.current?.click()}
                    className="inline-flex items-center gap-1 text-xs font-medium px-2.5 py-1.5 rounded-lg bg-teal-50 hover:bg-teal-100 text-teal-800 border border-teal-200"
                  >
                    <Upload className="w-3.5 h-3.5" />
                    Upload EMD Excel
                  </button>
                </>
              )}
              {entryMode === "BENEFICIARY" && (
                <>
                  <button
                    type="button"
                    onClick={() =>
                      api
                        .downloadSamplePbaExcel()
                        .catch((e) => onNotify(String(e), "error"))
                    }
                    className="inline-flex items-center gap-1 text-xs font-medium px-2.5 py-1.5 rounded-lg bg-slate-100 hover:bg-slate-200 text-slate-800 border border-slate-300"
                  >
                    <Download className="w-3.5 h-3.5" />
                    Sample PBA Excel
                  </button>
                  <input
                    ref={pbaExcelRef}
                    type="file"
                    accept=".xlsx,.xls,.csv"
                    onChange={handlePbaExcelUpload}
                    className="hidden"
                  />
                  <button
                    type="button"
                    onClick={() => pbaExcelRef.current?.click()}
                    className="inline-flex items-center gap-1 text-xs font-medium px-2.5 py-1.5 rounded-lg bg-indigo-50 hover:bg-indigo-100 text-indigo-800 border border-indigo-200"
                  >
                    <Upload className="w-3.5 h-3.5" />
                    Upload PBA Excel
                  </button>
                  <button
                    type="button"
                    onClick={() => setShowBulkPaste((v) => !v)}
                    className="inline-flex items-center gap-1 text-xs font-medium px-2.5 py-1.5 rounded-lg bg-indigo-50 hover:bg-indigo-100 text-indigo-800 border border-indigo-200"
                  >
                    {showBulkPaste ? "Hide Bulk Paste" : "Bulk Paste"}
                  </button>
                </>
              )}
              <button
                type="button"
                onClick={() => setBeneficiaries((prev) => [...prev, emptyBeneficiary()])}
                className="inline-flex items-center gap-1 text-xs font-medium px-2.5 py-1.5 rounded-lg bg-slate-100 hover:bg-slate-200 text-slate-800"
              >
                <Plus className="w-3.5 h-3.5" />
                Add Row (Alt+B)
              </button>
            </div>
          </div>

          {showBulkPaste && entryMode === "BENEFICIARY" && (
            <div className="bg-indigo-50/60 border border-indigo-200 rounded-lg p-3 space-y-2">
              <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-indigo-950">
                <span>
                  Paste from Excel / CSV (one per line):{" "}
                  <code className="bg-white px-1 rounded">ID [tab/comma] Name [tab/comma] Amount</code>{" "}
                  or <code className="bg-white px-1 rounded">Description [tab/comma] Amount</code>
                </span>
                <label className="inline-flex items-center gap-1.5 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={formatAsPba}
                    onChange={(e) => setFormatAsPba(e.target.checked)}
                  />
                  <span>Format 3-col rows as PBA BENEFICIARY ID- ... NAME- ...</span>
                </label>
              </div>
              <textarea
                rows={4}
                value={bulkText}
                onChange={(e) => setBulkText(e.target.value)}
                placeholder={"WB120380903\tSURENDRA NATHMANDAL\t60000\nWB119607455\tSHANKAR MALLICK\t60000"}
                className="w-full p-2 text-xs font-mono bg-white border border-indigo-200 rounded-md"
              />
              <div className="flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => {
                    const parsed: BeneficiaryInput[] = [];
                    for (const rawLine of bulkText.split(/\r?\n/)) {
                      const line = rawLine.trim();
                      if (!line) continue;
                      const cols = line.includes("\t")
                        ? line.split("\t").map((s) => s.trim())
                        : line.split(",").map((s) => s.trim());
                      if (cols.length >= 3) {
                        const amt = parseFloat(cols[2].replace(/[₹,\s]/g, "")) || 0;
                        const desc = formatAsPba
                          ? `PBA BENEFICIARY ID- ${cols[0]} NAME- ${cols[1]}`
                          : `${cols[0]} - ${cols[1]}`;
                        parsed.push({
                          beneficiary_name: desc,
                          amount: amt,
                          grn_number: "",
                          challan_no: "",
                          challan_date: "",
                        });
                      } else if (cols.length === 2) {
                        const amt = parseFloat(cols[1].replace(/[₹,\s]/g, "")) || 0;
                        parsed.push({
                          beneficiary_name: cols[0],
                          amount: amt,
                          grn_number: "",
                          challan_no: "",
                          challan_date: "",
                        });
                      }
                    }
                    if (parsed.length === 0) {
                      onNotify("No valid rows found in pasted text.", "error");
                      return;
                    }
                    setBeneficiaries(parsed);
                    setBulkText("");
                    setShowBulkPaste(false);
                    onNotify(`Loaded ${parsed.length} beneficiary rows.`, "success");
                  }}
                  className="px-3 py-1.5 text-xs font-medium bg-indigo-700 text-white rounded-md hover:bg-indigo-800"
                >
                  Replace Rows ({bulkText.split(/\r?\n/).filter((l) => l.trim()).length} lines)
                </button>
              </div>
            </div>
          )}

          <div className="space-y-2">
            {beneficiaries.map((b, idx) => (
              <div
                key={idx}
                className="grid grid-cols-12 gap-2 items-center bg-slate-50/70 p-2 rounded-lg border border-slate-200/80"
              >
                <div className={entryMode === "EMD" ? "col-span-3" : "col-span-8"}>
                  <input
                    required
                    placeholder={
                      entryMode === "EMD"
                        ? "Agency Name"
                        : entryMode === "BENEFICIARY"
                        ? "PBA BENEFICIARY ID- ... NAME- ..."
                        : "Description (e.g. SD AND CESS TRANSFER TO HOLDING A/C)"
                    }
                    value={b.beneficiary_name}
                    onChange={(e) => {
                      const next = [...beneficiaries];
                      next[idx] = { ...next[idx], beneficiary_name: e.target.value };
                      setBeneficiaries(next);
                    }}
                    className="w-full px-2.5 py-1.5 text-sm bg-white border border-slate-300 rounded-md"
                  />
                </div>

                {entryMode === "EMD" && (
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

                <div className={entryMode === "EMD" ? "col-span-2" : "col-span-3"}>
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
                2. Charge Against WBIFMS Allotment / Sanction ID(s){" "}
                <span className="text-xs font-normal text-slate-500">(Optional)</span>
              </h3>
              <p className="text-xs text-slate-500">
                Optional — leave amount at ₹0 to save without charging a specific Allotment ID. Expenditure still counts toward HOA Closing Balance.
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
                        value={c.allotment_key}
                        onChange={(e) => {
                          const next = [...charges];
                          next[idx] = { ...next[idx], allotment_key: e.target.value };
                          setCharges(next);
                        }}
                        className="w-full px-2.5 py-1.5 text-sm font-mono bg-white border border-slate-300 rounded-md"
                      >
                        <option value="">-- Optional: Select Allotment ID --</option>
                        {availableAllotments.map((a) => (
                          <option key={a.allotment_key} value={a.allotment_key}>
                            {a.wbifms_allotment_id}
                            {a.agency_name ? ` — ${a.agency_name}` : ""} ({a.allotment_date}) — Rem:{" "}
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
              {!hasActiveCharges && beneficiaryTotal > 0 ? (
                <span className="inline-flex items-center gap-1.5 text-teal-700 font-medium">
                  <CheckCircle2 className="w-4 h-4" />
                  Ready ({formatINR(beneficiaryTotal)} — no Allotment ID linked; counts toward HOA expenditure)
                </span>
              ) : totalsMatch ? (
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
                disabled={saving || !canSubmit}
                onClick={(e) => handleSubmit(e, false)}
                className="px-4 py-2 text-sm font-medium bg-white border border-slate-300 text-slate-800 rounded-lg hover:bg-slate-50 disabled:opacity-50"
              >
                Save Bill Only
              </button>
              <button
                type="submit"
                disabled={saving || !canSubmit}
                className="inline-flex items-center gap-1.5 px-5 py-2 text-sm font-semibold bg-teal-600 text-white rounded-lg hover:bg-teal-700 shadow-sm disabled:opacity-50"
              >
                <FileText className="w-4 h-4" />
                {saving ? "Saving..." : "Save & Generate Sanction Order PDF"}
              </button>
            </div>
          </div>
        </div>
      </form>
      )}
    </div>
  );
};
