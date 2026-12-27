export interface DuplicateCheckHit {
  kind: "GRN" | "CHALLAN" | "FTO" | string;
  value: string;
  bill_id: number;
  bill_no: string;
  bill_date: string;
  financial_year: string;
  amount: number;
}

/**
 * Checks active (non-rejected) bills for duplicate GRN, Challan No, or FTO No.
 * Shows a clear confirmation dialog when duplicates are found; returns `true` to proceed.
 */
export async function checkAndConfirmDuplicates(params: {
  excludeBillId?: number;
  grnNumbers?: string[];
  challanNos?: string[];
  ftoNos?: string[];
}): Promise<boolean> {
  const grn_numbers = [...new Set((params.grnNumbers || []).map((s) => s.trim()).filter(Boolean))];
  const challan_nos = [...new Set((params.challanNos || []).map((s) => s.trim()).filter(Boolean))];
  const fto_nos = [...new Set((params.ftoNos || []).map((s) => s.trim()).filter(Boolean))];
  if (grn_numbers.length === 0 && challan_nos.length === 0 && fto_nos.length === 0) {
    return true;
  }

  try {
    const res = await fetch("/api/bills/check-duplicates", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        exclude_bill_id: params.excludeBillId,
        grn_numbers,
        challan_nos,
        fto_nos,
      }),
    });
    if (!res.ok) return true;
    const hits: DuplicateCheckHit[] = await res.json();
    if (!Array.isArray(hits) || hits.length === 0) return true;

    const preview = hits
      .slice(0, 8)
      .map(
        (h) =>
          `• ${h.kind} '${h.value}' already in Bill '${h.bill_no}' (${h.bill_date}, FY ${h.financial_year}, ₹${h.amount.toFixed(2)})`
      )
      .join("\n");
    const extra = hits.length > 8 ? `\n...and ${hits.length - 8} more match(es).` : "";
    return window.confirm(
      `DUPLICATE WARNING!\n\nThe following GRN / Challan / FTO number(s) already exist in active bills:\n\n${preview}${extra}\n\nDo you still want to save this bill?`
    );
  } catch {
    return true;
  }
}
