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
  BillFtoInput,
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
import { checkAndConfirmDuplicates } from "../utils/duplicateGuard";
import { FtoSpreadsheetGrid } from "./FtoSpreadsheetGrid";
import {
  BeneficiarySpreadsheetGrid,
  emptyBeneficiaryRow,
  makeDefaultBeneficiaryRows,
} from "./BeneficiarySpreadsheetGrid";
import {
  makeDefaultFtoRows,
  sumFtoAmounts,
  sumFtoDeductions,
  supportsBillAndFileStatus,
} from "../utils/vbgramg";

interface BillEntryViewProps {
  financialYear: string;
  initialHoa?: string;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onBillCreated: () => void;
  onOpenPrintPreview: (bill: BillDetail) => void;
}

const emptyBeneficiary = (): BeneficiaryInput => emptyBeneficiaryRow();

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
  const [byTransfers, setByTransfers] = useState<{ amount: number; transfer_to: string }[]>([
    { amount: 0, transfer_to: "" },
  ]);
  const byTransferTotal = enableByTransfer
    ? byTransfers.reduce((s, r) => s + (Number(r.amount) || 0), 0)
    : 0;
  const [showBulkPaste, setShowBulkPaste] = useState(false);
  const [bulkText, setBulkText] = useState("");
  const [formatAsPba, setFormatAsPba] = useState(true);
  const [vendorNames, setVendorNames] = useState<string[]>([]);
  const [draftLoaded, setDraftLoaded] = useState(false);

  const [availableAllotments, setAvailableAllotments] = useState<AllotmentRecord[]>([]);
  const [charges, setCharges] = useState<BillAllotmentChargeInput[]>([
    { allotment_key: "", amount_charged: 0 },
  ]);
  const [beneficiaries, setBeneficiaries] = useState<BeneficiaryInput[]>([
    emptyBeneficiary(),
  ]);

  useEffect(() => {
    fetch("/api/vendors")
      .then((r) => (r.ok ? r.json() : []))
      .then((list) => {
        if (Array.isArray(list)) {
          setVendorNames(list.map((v: { vendor_name: string }) => v.vendor_name).filter(Boolean));
        }
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (!draftLoaded) return;
    if (!billNo && !purposeText && beneficiaries.every((b) => !b.beneficiary_name && !b.amount)) {
      return;
    }
    try {
      localStorage.setItem(
        "wbifms_bill_entry_draft_v1",
        JSON.stringify({
          billNo,
          billDate,
          selectedHoa,
          hoaQuery,
          purposeText,
          billType,
          sanctionOrderNo,
          beneficiaries,
          enableByTransfer,
          byTransfers,
        })
      );
    } catch {
      // ignore quota errors
    }
  }, [
    draftLoaded,
    billNo,
    billDate,
    selectedHoa,
    hoaQuery,
    purposeText,
    billType,
    sanctionOrderNo,
    beneficiaries,
    enableByTransfer,
    byTransfers,
  ]);

  useEffect(() => {
    try {
      const raw = localStorage.getItem("wbifms_bill_entry_draft_v1");
      if (raw && !initialHoa) {
        const d = JSON.parse(raw);
        if (d.billNo || d.purposeText) {
          if (d.billNo) setBillNo(d.billNo);
          if (d.billDate) setBillDate(d.billDate);
          if (d.selectedHoa) setSelectedHoa(d.selectedHoa);
          if (d.hoaQuery) setHoaQuery(d.hoaQuery);
          if (d.purposeText) setPurposeText(d.purposeText);
          if (d.sanctionOrderNo) setSanctionOrderNo(d.sanctionOrderNo);
          if (Array.isArray(d.beneficiaries) && d.beneficiaries.length > 0) {
            setBeneficiaries(d.beneficiaries);
          }
          if (d.enableByTransfer) setEnableByTransfer(true);
          if (Array.isArray(d.byTransfers) && d.byTransfers.length > 0) {
            setByTransfers(d.byTransfers);
          }
        }
      }
    } catch {
      // ignore corrupt draft
    }
    setDraftLoaded(true);
  }, []);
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
  const isWbjit =
    !isVbgramg &&
    (billType.toUpperCase() === "WBJIT_BILLS" || billType.toUpperCase() === "WBJIT");
  const [wbjitFtos, setWbjitFtos] = useState<BillFtoInput[]>(() => makeDefaultFtoRows(10));
  const [wbjitDedMode, setWbjitDedMode] = useState<"BILL_WISE" | "FTO_WISE">("FTO_WISE");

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

  const wbjitFtoSummary = useMemo(() => sumFtoDeductions(wbjitFtos), [wbjitFtos]);
  const wbjitFtoGross = useMemo(() => sumFtoAmounts(wbjitFtos), [wbjitFtos]);
  const isWbjitFtoWise = isWbjit && wbjitDedMode === "FTO_WISE";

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
  const deductionTotal = isWbjitFtoWise
    ? wbjitFtoSummary.totalDed + byTransferTotal
    : (Number(itDeduction) || 0) +
      (Number(cessDeduction) || 0) +
      (Number(cgstDeduction) || 0) +
      (Number(sgstDeduction) || 0) +
      (Number(sdDeduction) || 0) +
      byTransferTotal;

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

  const effectiveBillGross =
    beneficiaryTotal > 0 ? beneficiaryTotal : isWbjit ? wbjitFtoGross : 0;
  const hasActiveCharges = chargeTotal > 0;
  const totalsMatch =
    Math.round(effectiveBillGross * 100) === Math.round(chargeTotal * 100) &&
    effectiveBillGross > 0;
  const canSubmit =
    effectiveBillGross > 0 &&
    deductionTotal <= effectiveBillGross &&
    Boolean(billType) &&
    (!hasActiveCharges || totalsMatch) &&
    (overdraftItems.length === 0 || allowOverdraft);

  const autoMatchSingleAllotment = () => {
    if (charges.length === 1 && effectiveBillGross > 0) {
      setCharges([{ ...charges[0], amount_charged: effectiveBillGross }]);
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
    const nonBlankBeneficiaries = beneficiaries.filter(
      (b) => b.beneficiary_name.trim() !== "" || (Number(b.amount) || 0) > 0
    );
    const cleanWbjitFtos = isWbjit
      ? wbjitFtos
          .filter((f) => f.fto_no.trim() !== "" || (Number(f.fto_amount) || 0) > 0)
          .map((f) => ({
            fto_no: f.fto_no.trim(),
            fto_amount: Math.round((Number(f.fto_amount) || 0) * 100) / 100,
            it_deduction: isWbjitFtoWise ? Math.round((Number(f.it_deduction) || 0) * 100) / 100 : 0,
            cess_deduction: isWbjitFtoWise ? Math.round((Number(f.cess_deduction) || 0) * 100) / 100 : 0,
            cgst_deduction: isWbjitFtoWise ? Math.round((Number(f.cgst_deduction) || 0) * 100) / 100 : 0,
            sgst_deduction: isWbjitFtoWise ? Math.round((Number(f.sgst_deduction) || 0) * 100) / 100 : 0,
            sd_deduction: isWbjitFtoWise ? Math.round((Number(f.sd_deduction) || 0) * 100) / 100 : 0,
          }))
      : [];
    const effectiveBeneficiaries =
      nonBlankBeneficiaries.length > 0
        ? nonBlankBeneficiaries
        : isWbjit && wbjitFtoGross > 0
        ? [
            {
              beneficiary_name: purposeText.trim() || `WBJIT Bill ${billNo.trim()}`,
              amount: wbjitFtoGross,
              grn_number: "",
              challan_no: "",
              challan_date: "",
            },
          ]
        : [];
    if (effectiveBeneficiaries.some((b) => b.beneficiary_name.trim() === "")) {
      onNotify("Every filled row with an amount must also have a Description / Name.", "error");
      return;
    }
    const effectiveGross = effectiveBeneficiaries.reduce((s, b) => s + (Number(b.amount) || 0), 0);
    if (effectiveGross <= 0) {
      onNotify("Total beneficiary / description amount must be greater than ₹0.", "error");
      return;
    }
    if (hasActiveCharges && Math.round(effectiveGross * 100) !== Math.round(chargeTotal * 100)) {
      onNotify(
        `Beneficiary total (${formatINR(effectiveGross)}) must match Allotment charge total (${formatINR(chargeTotal)}).`,
        "error"
      );
      return;
    }

    const proceedDup = await checkAndConfirmDuplicates({
      grnNumbers: entryMode === "EMD" ? effectiveBeneficiaries.map((b) => b.grn_number) : [],
      challanNos: entryMode === "EMD" ? effectiveBeneficiaries.map((b) => b.challan_no) : [],
      ftoNos: isWbjit ? cleanWbjitFtos.map((f) => f.fto_no) : [],
    });
    if (!proceedDup) return;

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
        deduction_mode: isWbjitFtoWise ? "FTO_WISE" : "BILL_WISE",
        bill_status: supportsBillAndFileStatus(billType) ? "Prepared" : "",
        file_prep_status: supportsBillAndFileStatus(billType) ? "Pending" : "",
        it_deduction: isWbjitFtoWise ? wbjitFtoSummary.it : Number(itDeduction) || 0,
        cess_deduction: isWbjitFtoWise ? wbjitFtoSummary.cess : Number(cessDeduction) || 0,
        cgst_deduction: isWbjitFtoWise ? wbjitFtoSummary.cgst : Number(cgstDeduction) || 0,
        sgst_deduction: isWbjitFtoWise ? wbjitFtoSummary.sgst : Number(sgstDeduction) || 0,
        sd_deduction: isWbjitFtoWise ? wbjitFtoSummary.sd : Number(sdDeduction) || 0,
        by_transfer: byTransferTotal,
        by_transfers: enableByTransfer
          ? byTransfers
              .filter((r) => (Number(r.amount) || 0) > 0)
              .map((r) => ({ amount: Number(r.amount) || 0, transfer_to: r.transfer_to.trim() }))
          : [],
        beneficiaries: effectiveBeneficiaries.map((b) => ({
          ...b,
          amount: Number(b.amount) || 0,
        })),
        ftos: cleanWbjitFtos,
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
      setBeneficiaries(makeDefaultBeneficiaryRows(entryMode));
      if (isWbjit) setWbjitFtos(makeDefaultFtoRows(10));
      setItDeduction(0);
      setCessDeduction(0);
      setCgstDeduction(0);
      setSgstDeduction(0);
      setSdDeduction(0);
      setEnableByTransfer(false);
      setByTransfers([{ amount: 0, transfer_to: "" }]);
      try {
        localStorage.removeItem("wbifms_bill_entry_draft_v1");
      } catch {
        // ignore
      }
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
                setBeneficiaries(makeDefaultBeneficiaryRows(type.entry_mode));
                if (type.code.toUpperCase() === "WBJIT_BILLS" || type.code.toUpperCase() === "WBJIT") {
                  setWbjitFtos(makeDefaultFtoRows(10));
                }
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
              <p className="text-sm font-semibold font-mono text-slate-800">{formatINR(effectiveBillGross)}</p>
            </div>
            <div className="rounded-lg border border-slate-200 bg-slate-50 px-3 py-2">
              <p className="text-xs text-slate-500">Total Deductions</p>
              <p className="text-sm font-semibold font-mono text-slate-800">{formatINR(deductionTotal)}</p>
            </div>
            <div className="rounded-lg border border-slate-200 bg-slate-50 px-3 py-2">
              <p className="text-xs text-slate-500">Net Payable</p>
              <p className="text-sm font-semibold font-mono text-slate-800">{formatINR(Math.max(0, effectiveBillGross - deductionTotal))}</p>
            </div>
          </div>
          <div className="grid grid-cols-2 md:grid-cols-5 gap-3">
            {isWbjitFtoWise ? (
              <p className="col-span-full text-xs text-indigo-800 bg-indigo-50 border border-indigo-200 rounded-lg px-3 py-2">
                FTO-wise deduction mode active: enter IT, CESS, CGST, SGST, and SD directly inside each WBJIT FTO row below. Totals calculate automatically.
              </p>
            ) : (
              ([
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
              ))
            )}
          </div>
          {deductionTotal > effectiveBillGross && (
            <p className="text-xs text-red-700">Deductions + By Transfer cannot exceed the gross bill amount.</p>
          )}
          <div className="pt-2 border-t border-slate-100 space-y-2.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <label className="inline-flex items-center gap-2 text-xs font-medium text-slate-700 cursor-pointer select-none">
                <input
                  type="checkbox"
                  checked={enableByTransfer}
                  onChange={(e) => {
                    const on = e.target.checked;
                    setEnableByTransfer(on);
                    if (!on) setByTransfers([{ amount: 0, transfer_to: "" }]);
                  }}
                  className="rounded border-slate-300 text-indigo-600"
                />
                Enable By Transfer (Optional)
              </label>
              {enableByTransfer && (
                <div className="flex items-center gap-3 text-xs">
                  <span className="font-mono font-semibold text-indigo-800">
                    Total By Transfer: {formatINR(byTransferTotal)}
                  </span>
                  <button
                    type="button"
                    onClick={() =>
                      setByTransfers((prev) => [...prev, { amount: 0, transfer_to: "" }])
                    }
                    className="inline-flex items-center gap-1 px-2 py-1 text-[11px] font-semibold bg-indigo-50 text-indigo-700 border border-indigo-200 rounded-md hover:bg-indigo-100"
                  >
                    + Add By Transfer
                  </button>
                </div>
              )}
            </div>
            {enableByTransfer && (
              <div className="space-y-2">
                {byTransfers.map((bt, idx) => (
                  <div key={idx} className="flex flex-wrap items-center gap-2">
                    <span className="text-[11px] font-mono text-slate-400 w-5">{idx + 1}.</span>
                    <input
                      type="number"
                      min="0"
                      step="0.01"
                      placeholder="Amount (₹)"
                      value={bt.amount}
                      onChange={(e) =>
                        setByTransfers((prev) =>
                          prev.map((row, i) =>
                            i === idx ? { ...row, amount: Number(e.target.value) || 0 } : row
                          )
                        )
                      }
                      className="w-36 px-2.5 py-1.5 text-sm border border-indigo-300 rounded-lg font-mono bg-indigo-50/40"
                    />
                    <input
                      type="text"
                      placeholder="By Transfer To / Where (Optional, e.g. PF, IT, Holding A/c, HOA)"
                      value={bt.transfer_to}
                      onChange={(e) =>
                        setByTransfers((prev) =>
                          prev.map((row, i) =>
                            i === idx ? { ...row, transfer_to: e.target.value } : row
                          )
                        )
                      }
                      className="flex-1 w-full sm:w-auto sm:min-w-[220px] px-2.5 py-1.5 text-sm border border-slate-300 rounded-lg"
                    />
                    {byTransfers.length > 1 && (
                      <button
                        type="button"
                        onClick={() =>
                          setByTransfers((prev) => prev.filter((_, i) => i !== idx))
                        }
                        className="px-2 py-1 text-xs text-rose-600 hover:bg-rose-50 rounded border border-rose-200"
                      >
                        Remove
                      </button>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>

        {/* Section 1b: WBJIT FTO Entry & Deductions (like Materials Bill in VB-G RAM-G) */}
        {isWbjit && (
          <div className="bg-white rounded-xl border border-indigo-200 p-5 shadow-sm space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h3 className="font-semibold text-indigo-950 text-sm">
                  WBJIT FTO Numbers, Amounts &amp; Deductions
                </h3>
                <p className="text-xs text-slate-500">
                  Enter FTO numbers, gross amounts, and deductions just like VB-G RAM-G Materials Bill. Pasting from Excel fills rows automatically.
                </p>
              </div>
              <div className="inline-flex rounded-md border border-indigo-300 bg-white p-0.5 text-xs">
                <button
                  type="button"
                  onClick={() => {
                    setWbjitDedMode("FTO_WISE");
                    setItDeduction(0);
                    setCessDeduction(0);
                    setCgstDeduction(0);
                    setSgstDeduction(0);
                    setSdDeduction(0);
                  }}
                  className={`px-3 py-1 font-semibold rounded transition-colors ${
                    wbjitDedMode === "FTO_WISE"
                      ? "bg-indigo-700 text-white"
                      : "text-slate-700 hover:bg-slate-100"
                  }`}
                >
                  FTO Wise
                </button>
                <button
                  type="button"
                  onClick={() => {
                    if (wbjitFtoSummary.totalDed > 0) {
                      setItDeduction(wbjitFtoSummary.it);
                      setCessDeduction(wbjitFtoSummary.cess);
                      setCgstDeduction(wbjitFtoSummary.cgst);
                      setSgstDeduction(wbjitFtoSummary.sgst);
                      setSdDeduction(wbjitFtoSummary.sd);
                    }
                    setWbjitDedMode("BILL_WISE");
                  }}
                  className={`px-3 py-1 font-semibold rounded transition-colors ${
                    wbjitDedMode === "BILL_WISE"
                      ? "bg-indigo-700 text-white"
                      : "text-slate-700 hover:bg-slate-100"
                  }`}
                >
                  Total Bill Wise
                </button>
              </div>
            </div>
            <FtoSpreadsheetGrid
              rows={wbjitFtos}
              showDeductionColumns={wbjitDedMode === "FTO_WISE"}
              onChange={(nextFtos) => {
                setWbjitFtos(nextFtos);
                const total = sumFtoAmounts(nextFtos);
                if (total > 0 && beneficiaries.length === 1) {
                  setBeneficiaries([{ ...beneficiaries[0], amount: total }]);
                }
              }}
            />
          </div>
        )}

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

          <BeneficiarySpreadsheetGrid
            mode={
              entryMode === "EMD"
                ? "EMD"
                : entryMode === "BENEFICIARY"
                ? "BENEFICIARY"
                : "STANDARD"
            }
            rows={beneficiaries}
            onChange={setBeneficiaries}
            vendorNames={vendorNames}
            formatAsPba={formatAsPba}
            onNotify={onNotify}
          />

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
