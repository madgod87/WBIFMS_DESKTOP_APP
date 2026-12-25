import type { BillFtoInput, BillStatus, FilePrepStatus, VbgramgBillType } from "../types/wbifms";

export const VBGRAMG_BILL_TYPES: VbgramgBillType[] = [
  "Wage Bill",
  "SSK Bill",
  "Skilled Labour Bill",
  "Materials Bill",
  "Admin Bill",
];

export const VBGRAMG_GP_NAMES: string[] = [
  "ASANNAGAR",
  "BHALUKA",
  "BHANDERKHOLA",
  "BHATJUNGLA",
  "BHIMPUR",
  "CHAKDIGNAGAR",
  "DEYPARA",
  "DIGNAGAR",
  "DOGACHHI",
  "JOANIA",
  "PORAGACHHA",
  "RUIPUKUR",
  "Krishnagar-I BDO Office",
];

export const BILL_STATUS_OPTIONS: BillStatus[] = [
  "Prepared",
  "Submitted",
  "Passed",
];

export const FILE_PREP_STATUS_OPTIONS: FilePrepStatus[] = [
  "Pending",
  "Send Today",
  "Done",
];

export function supportsBillAndFileStatus(billType: string): boolean {
  const upper = billType.trim().toUpperCase();
  return (
    upper === "MGNREGA" ||
    upper === "WBJIT_BILLS" ||
    upper === "WBJIT" ||
    upper === "VBGRAMG"
  );
}

export function parseSearchTokens(raw: string): string[] {
  return [...new Set(raw.split(/[\s,;]+/).map((s) => s.trim()).filter(Boolean))];
}

export function splitFtoCsv(csv?: string): string[] {
  if (!csv) return [];
  return csv
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
}

export function billMatchesFtoTokens(
  ftoNumbersCsv: string | undefined,
  rawQuery: string
): boolean {
  const tokens = parseSearchTokens(rawQuery).map((t) => t.toLowerCase());
  if (tokens.length === 0) return true;
  const ftos = splitFtoCsv(ftoNumbersCsv).map((f) => f.toLowerCase());
  if (ftos.length === 0) return false;
  return tokens.some((tok) => ftos.some((fto) => fto.includes(tok)));
}

export function billMatchesGlobalSearch(
  bill: {
    bill_no: string;
    bill_type: string;
    sanction_order_no: string;
    hoa_accounting: string;
    purpose_text: string;
    gp_name?: string;
    fto_numbers_csv?: string;
    bill_status?: string;
    file_prep_status?: string;
    allotment_keys_csv: string;
  },
  rawQuery: string,
  statusEnabled: boolean
): boolean {
  const q = rawQuery.trim().toLowerCase();
  if (!q) return true;

  const tokens = parseSearchTokens(rawQuery);
  if (tokens.length > 1) {
    const lowerTokens = tokens.map((t) => t.toLowerCase());
    const ftos = splitFtoCsv(bill.fto_numbers_csv).map((f) => f.toLowerCase());
    const billNoLower = bill.bill_no.toLowerCase();
    const sancLower = bill.sanction_order_no.toLowerCase();
    if (
      lowerTokens.some(
        (tok) =>
          ftos.some((f) => f.includes(tok)) ||
          billNoLower.includes(tok) ||
          sancLower.includes(tok)
      )
    ) {
      return true;
    }
  }

  return (
    bill.bill_no.toLowerCase().includes(q) ||
    bill.bill_type.toLowerCase().includes(q) ||
    bill.sanction_order_no.toLowerCase().includes(q) ||
    bill.hoa_accounting.toLowerCase().includes(q) ||
    bill.purpose_text.toLowerCase().includes(q) ||
    (bill.gp_name || "").toLowerCase().includes(q) ||
    (bill.fto_numbers_csv || "").toLowerCase().includes(q) ||
    (statusEnabled &&
      ((bill.bill_status || "").toLowerCase().includes(q) ||
        (bill.file_prep_status || "").toLowerCase().includes(q))) ||
    bill.allotment_keys_csv.toLowerCase().includes(q)
  );
}

export function matchBillsByFtoNumbers(
  bills: { bill_id: number; fto_numbers_csv?: string }[],
  rawInput: string
): { matchedBillIds: number[]; unmatchedTokens: string[] } {
  const tokens = parseSearchTokens(rawInput);
  const matchedSet = new Set<number>();
  const unmatchedTokens: string[] = [];

  for (const tok of tokens) {
    const lower = tok.toLowerCase();
    const exactMatches = bills.filter((b) =>
      splitFtoCsv(b.fto_numbers_csv).some((f) => f.toLowerCase() === lower)
    );
    const hits =
      exactMatches.length > 0
        ? exactMatches
        : bills.filter((b) =>
            splitFtoCsv(b.fto_numbers_csv).some((f) => f.toLowerCase().includes(lower))
          );
    if (hits.length === 0) {
      unmatchedTokens.push(tok);
    } else {
      hits.forEach((b) => matchedSet.add(b.bill_id));
    }
  }

  return { matchedBillIds: [...matchedSet], unmatchedTokens };
}

export function billMatchesStatusFilters(
  bill: {
    bill_type: string;
    bill_status?: string;
    file_prep_status?: string;
  },
  billStatusFilter: string,
  filePrepFilter: string
): boolean {
  const wantBill = billStatusFilter.trim().toLowerCase();
  const wantFile = filePrepFilter.trim().toLowerCase();
  if (!wantBill && !wantFile) return true;
  if (!supportsBillAndFileStatus(bill.bill_type)) return false;

  const actualBill = (bill.bill_status?.trim() || "Prepared").toLowerCase();
  const actualFile = (bill.file_prep_status?.trim() || "Pending").toLowerCase();

  if (wantBill && actualBill !== wantBill) return false;
  if (wantFile && actualFile !== wantFile) return false;
  return true;
}

export function purposeForVbgramgType(billType: string): string {
  const t = billType.trim();
  if (!t) return "";
  return `VB-G RAM-G ${t} Payment`;
}

export function descriptionForVbgramgBill(purpose: string, gpName: string): string {
  const p = purpose.trim();
  const gp = gpName.trim();
  if (!p && !gp) return "";
  if (!gp) return p;
  const suffix =
    gp.toLowerCase() === "krishnagar-i bdo office"
      ? gp
      : `${gp} Gram Panchayat`;
  return p ? `${p} of ${suffix}` : suffix;
}

export function isMaterialOrAdminVbgramg(vbgramgBillType?: string): boolean {
  const norm = (vbgramgBillType || "").trim().toLowerCase();
  return norm === "materials bill" || norm === "admin bill";
}

export function computeFtoNetAmount(f: BillFtoInput): number {
  const gross = Number(f.fto_amount) || 0;
  const ded =
    (Number(f.it_deduction) || 0) +
    (Number(f.cess_deduction) || 0) +
    (Number(f.cgst_deduction) || 0) +
    (Number(f.sgst_deduction) || 0) +
    (Number(f.sd_deduction) || 0);
  return Math.round(Math.max(0, gross - ded) * 100) / 100;
}

export function sumFtoDeductions(ftos: BillFtoInput[]) {
  const r2 = (n: number) => Math.round(n * 100) / 100;
  const totalGross = r2(ftos.reduce((s, f) => s + (Number(f.fto_amount) || 0), 0));
  const it = r2(ftos.reduce((s, f) => s + (Number(f.it_deduction) || 0), 0));
  const cess = r2(ftos.reduce((s, f) => s + (Number(f.cess_deduction) || 0), 0));
  const cgst = r2(ftos.reduce((s, f) => s + (Number(f.cgst_deduction) || 0), 0));
  const sgst = r2(ftos.reduce((s, f) => s + (Number(f.sgst_deduction) || 0), 0));
  const sd = r2(ftos.reduce((s, f) => s + (Number(f.sd_deduction) || 0), 0));
  const totalDed = r2(it + cess + cgst + sgst + sd);
  const totalNet = r2(Math.max(0, totalGross - totalDed));
  return { it, cess, cgst, sgst, sd, totalDed, totalGross, totalNet };
}

export function makeDefaultFtoRows(count = 10): BillFtoInput[] {
  return Array.from({ length: count }, () => ({
    fto_no: "",
    fto_amount: 0,
    it_deduction: 0,
    cess_deduction: 0,
    cgst_deduction: 0,
    sgst_deduction: 0,
    sd_deduction: 0,
  }));
}

export function sumFtoAmounts(ftos: BillFtoInput[]): number {
  return (
    Math.round(
      ftos.reduce((sum, f) => sum + (Number(f.fto_amount) || 0), 0) * 100
    ) / 100
  );
}

export function parsePastedNumber(raw: string): number {
  const cleaned = raw.replace(/[₹,\s]/g, "");
  const n = Number.parseFloat(cleaned);
  return Number.isFinite(n) ? Math.round(n * 100) / 100 : 0;
}

export function normalizeDisplayFtoRows(
  existing: BillFtoInput[],
  minRows = 10
): BillFtoInput[] {
  const copy = existing.map((f) => ({
    fto_no: f.fto_no || "",
    fto_amount: Number(f.fto_amount) || 0,
    it_deduction: Number(f.it_deduction) || 0,
    cess_deduction: Number(f.cess_deduction) || 0,
    cgst_deduction: Number(f.cgst_deduction) || 0,
    sgst_deduction: Number(f.sgst_deduction) || 0,
    sd_deduction: Number(f.sd_deduction) || 0,
  }));
  while (copy.length < minRows) {
    copy.push({
      fto_no: "",
      fto_amount: 0,
      it_deduction: 0,
      cess_deduction: 0,
      cgst_deduction: 0,
      sgst_deduction: 0,
      sd_deduction: 0,
    });
  }
  return copy;
}
