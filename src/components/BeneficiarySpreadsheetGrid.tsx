import React from "react";
import { Copy, Plus, Trash2 } from "lucide-react";
import type { BeneficiaryInput } from "../types/wbifms";
import { formatINR } from "../utils/format";
import { parsePastedNumber } from "../utils/vbgramg";

interface BeneficiarySpreadsheetGridProps {
  mode: "EMD" | "BENEFICIARY" | "STANDARD";
  rows: BeneficiaryInput[];
  onChange: (next: BeneficiaryInput[]) => void;
  vendorNames?: string[];
  formatAsPba?: boolean;
  onNotify?: (msg: string, type?: "success" | "error" | "info") => void;
  compact?: boolean;
}

export function emptyBeneficiaryRow(): BeneficiaryInput {
  return {
    beneficiary_name: "",
    amount: 0,
    grn_number: "",
    challan_no: "",
    challan_date: "",
  };
}

export function defaultRowCountForMode(mode: string): number {
  const m = mode.toUpperCase();
  if (m === "EMD") return 10;
  if (m === "BENEFICIARY") return 100;
  return 1;
}

export function makeDefaultBeneficiaryRows(mode: string, minRows?: number): BeneficiaryInput[] {
  const count = minRows ?? defaultRowCountForMode(mode);
  return Array.from({ length: count }, () => emptyBeneficiaryRow());
}

type FieldKey = "beneficiary_name" | "grn_number" | "challan_no" | "challan_date" | "amount";

export const BeneficiarySpreadsheetGrid: React.FC<BeneficiarySpreadsheetGridProps> = ({
  mode,
  rows,
  onChange,
  vendorNames = [],
  formatAsPba = true,
  onNotify,
  compact = false,
}) => {
  const isEmd = mode === "EMD";
  const allowVendorSuggest = mode !== "BENEFICIARY";
  const fields: FieldKey[] = isEmd
    ? ["beneficiary_name", "grn_number", "challan_no", "challan_date", "amount"]
    : ["beneficiary_name", "amount"];

  const filledRows = rows.filter(
    (r) =>
      r.beneficiary_name.trim() !== "" ||
      (Number(r.amount) || 0) > 0 ||
      (isEmd && (r.grn_number.trim() !== "" || r.challan_no.trim() !== ""))
  );
  const totalAmount =
    Math.round(rows.reduce((sum, r) => sum + (Number(r.amount) || 0), 0) * 100) / 100;

  const ensureLength = (list: BeneficiaryInput[], targetLen: number): BeneficiaryInput[] => {
    const next = list.map((r) => ({ ...emptyBeneficiaryRow(), ...r }));
    while (next.length < targetLen) {
      next.push(emptyBeneficiaryRow());
    }
    return next;
  };

  const handlePaste = (
    e: React.ClipboardEvent<HTMLInputElement>,
    startRow: number,
    startField: FieldKey
  ) => {
    const text = e.clipboardData.getData("text/plain");
    if (!text.includes("\n") && !text.includes("\t")) return;
    e.preventDefault();
    const lines = text.replace(/\r\n/g, "\n").replace(/\n+$/, "").split("\n");
    const next = ensureLength(rows, startRow + lines.length);
    const startCol = fields.indexOf(startField);

    lines.forEach((line, offset) => {
      const idx = startRow + offset;
      const cols = line.includes("\t") ? line.split("\t") : [line];

      // Special 3-column PBA paste: ID \t Name \t Amount
      if (
        !isEmd &&
        mode === "BENEFICIARY" &&
        startField === "beneficiary_name" &&
        cols.length >= 3
      ) {
        const id = (cols[0] ?? "").trim();
        const nm = (cols[1] ?? "").trim();
        const amt = parsePastedNumber(cols[2] ?? "");
        next[idx].beneficiary_name = formatAsPba
          ? `PBA BENEFICIARY ID- ${id} NAME- ${nm}`
          : `${id} - ${nm}`;
        next[idx].amount = amt;
        return;
      }

      cols.forEach((raw, colOffset) => {
        const target = fields[startCol + colOffset];
        if (!target) return;
        if (target === "amount") {
          if (raw.trim() !== "") {
            next[idx].amount = parsePastedNumber(raw);
          }
        } else {
          next[idx][target] = raw.trim();
        }
      });
    });
    onChange(next);
    onNotify?.(`Pasted ${lines.length} row(s) from clipboard.`, "success");
  };

  const handleCopyToExcel = async () => {
    const exportRows = filledRows;
    if (exportRows.length === 0) {
      onNotify?.("No filled rows to copy.", "info");
      return;
    }
    const header = isEmd
      ? ["Agency Name", "GRN No.", "Challan No.", "Challan Date", "Amount"].join("\t")
      : [mode === "BENEFICIARY" ? "Beneficiary / Description" : "Description / Payee", "Amount"].join("\t");
    const body = exportRows.map((r) =>
      isEmd
        ? [
            r.beneficiary_name,
            r.grn_number,
            r.challan_no,
            r.challan_date,
            (Number(r.amount) || 0).toFixed(2),
          ].join("\t")
        : [r.beneficiary_name, (Number(r.amount) || 0).toFixed(2)].join("\t")
    );
    const tsv = [header, ...body].join("\n");
    try {
      await navigator.clipboard.writeText(tsv);
      onNotify?.(`Copied ${exportRows.length} row(s) for Excel paste.`, "success");
    } catch {
      onNotify?.("Clipboard copy failed. Allow clipboard access in browser.", "error");
    }
  };

  const updateCell = (idx: number, key: FieldKey, val: string | number) => {
    const next = rows.map((r, i) => (i === idx ? { ...r, [key]: val } : r));
    onChange(next);
  };

  const addRows = (count: number) => {
    onChange([...rows, ...Array.from({ length: count }, () => emptyBeneficiaryRow())]);
  };

  return (
    <div className="space-y-2">
      {allowVendorSuggest && (
        <datalist id="wbifms-vendors">
          {vendorNames.map((n) => (
            <option key={n} value={n} />
          ))}
        </datalist>
      )}

      <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
        <span className="text-slate-500">
          Excel copy/paste ready:{" "}
          {isEmd
            ? "paste Agency · GRN · Challan No · Challan Date · Amount columns directly."
            : mode === "BENEFICIARY"
            ? "paste ID · Name · Amount (3 cols) or Description · Amount (2 cols)."
            : "paste Description · Amount columns directly."}
        </span>
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="font-mono font-semibold text-teal-800 bg-teal-50 border border-teal-200 px-2 py-0.5 rounded">
            {filledRows.length} filled / {rows.length} rows · {formatINR(totalAmount)}
          </span>
          <button
            type="button"
            onClick={() => void handleCopyToExcel()}
            className="inline-flex items-center gap-1 px-2 py-1 text-[11px] font-medium bg-white hover:bg-slate-100 text-slate-700 rounded border border-slate-300"
            title="Copy filled rows to clipboard as TSV for Excel"
          >
            <Copy className="w-3 h-3" />
            Copy Excel
          </button>
          {[1, 5, 10, 50, 100].map((n) => (
            <button
              key={n}
              type="button"
              onClick={() => addRows(n)}
              className="inline-flex items-center gap-0.5 px-1.5 py-1 text-[11px] font-medium bg-slate-100 hover:bg-slate-200 text-slate-700 rounded border border-slate-300"
              title={`Add ${n} blank row(s)`}
            >
              <Plus className="w-2.5 h-2.5" />
              {n}
            </button>
          ))}
        </div>
      </div>

      <div className="border border-slate-300 rounded-lg overflow-hidden bg-white">
        <div className={`${compact ? "max-h-72" : "max-h-96"} overflow-y-auto overflow-x-auto`}>
          <table className="w-full text-xs border-collapse">
            <thead className="bg-slate-100 text-slate-600 sticky top-0 z-10 border-b border-slate-300">
              <tr>
                <th className="w-10 py-1.5 px-2 text-center border-r border-slate-200">#</th>
                <th className="min-w-[260px] py-1.5 px-2 text-left border-r border-slate-200">
                  {isEmd
                    ? "Agency Name"
                    : mode === "BENEFICIARY"
                    ? "Beneficiary / Description"
                    : "Description / Payee"}
                </th>
                {isEmd && (
                  <>
                    <th className="w-36 py-1.5 px-2 text-left border-r border-slate-200">GRN No.</th>
                    <th className="w-32 py-1.5 px-2 text-left border-r border-slate-200">Challan No.</th>
                    <th className="w-28 py-1.5 px-2 text-left border-r border-slate-200">Challan Date</th>
                  </>
                )}
                <th className="w-32 py-1.5 px-2 text-right border-r border-slate-200">Amount (₹)</th>
                <th className="w-10 py-1.5 px-1 text-center"></th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row, idx) => (
                <tr key={idx} className="border-b border-slate-200 last:border-b-0 hover:bg-teal-50/20">
                  <td className="py-1 px-2 text-center font-mono text-[11px] text-slate-400 bg-slate-50 border-r border-slate-200">
                    {idx + 1}
                  </td>
                  <td className="p-0 border-r border-slate-200">
                    <input
                      type="text"
                      list={allowVendorSuggest ? "wbifms-vendors" : undefined}
                      value={row.beneficiary_name}
                      onPaste={(e) => handlePaste(e, idx, "beneficiary_name")}
                      onChange={(e) => updateCell(idx, "beneficiary_name", e.target.value)}
                      placeholder={
                        idx === 0
                          ? isEmd
                            ? "Agency name (or paste from Excel)..."
                            : mode === "BENEFICIARY"
                            ? "PBA BENEFICIARY ID- ... NAME- ... (or paste from Excel)"
                            : "Description (e.g. SD & CESS transfer, or paste from Excel)"
                          : ""
                      }
                      className="w-full px-2 py-1.5 text-xs bg-transparent focus:bg-teal-50/50 focus:outline-none"
                    />
                  </td>
                  {isEmd && (
                    <>
                      <td className="p-0 border-r border-slate-200">
                        <input
                          type="text"
                          value={row.grn_number}
                          onPaste={(e) => handlePaste(e, idx, "grn_number")}
                          onChange={(e) => updateCell(idx, "grn_number", e.target.value)}
                          className="w-full px-2 py-1.5 text-xs font-mono bg-transparent focus:bg-teal-50/50 focus:outline-none"
                        />
                      </td>
                      <td className="p-0 border-r border-slate-200">
                        <input
                          type="text"
                          value={row.challan_no}
                          onPaste={(e) => handlePaste(e, idx, "challan_no")}
                          onChange={(e) => updateCell(idx, "challan_no", e.target.value)}
                          className="w-full px-2 py-1.5 text-xs font-mono bg-transparent focus:bg-teal-50/50 focus:outline-none"
                        />
                      </td>
                      <td className="p-0 border-r border-slate-200">
                        <input
                          type="text"
                          value={row.challan_date}
                          onPaste={(e) => handlePaste(e, idx, "challan_date")}
                          onChange={(e) => updateCell(idx, "challan_date", e.target.value)}
                          placeholder={idx === 0 ? "DD/MM/YYYY" : ""}
                          className="w-full px-2 py-1.5 text-xs font-mono bg-transparent focus:bg-teal-50/50 focus:outline-none"
                        />
                      </td>
                    </>
                  )}
                  <td className="p-0 border-r border-slate-200">
                    <input
                      type="number"
                      step="0.01"
                      min="0"
                      value={row.amount || ""}
                      onPaste={(e) => handlePaste(e, idx, "amount")}
                      onChange={(e) =>
                        updateCell(idx, "amount", Number.parseFloat(e.target.value) || 0)
                      }
                      placeholder={idx === 0 ? "0.00" : ""}
                      className="w-full px-2 py-1.5 text-xs font-mono text-right bg-transparent focus:bg-teal-50/50 focus:outline-none"
                    />
                  </td>
                  <td className="p-0 text-center">
                    <button
                      type="button"
                      title={rows.length > 1 ? "Clear row" : "Clear"}
                      onClick={() => {
                        const next = rows.map((r, i) =>
                          i === idx ? emptyBeneficiaryRow() : r
                        );
                        onChange(next);
                      }}
                      className="p-1 text-slate-400 hover:text-red-600"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
            <tfoot className="bg-slate-100 border-t border-slate-300 font-mono font-semibold text-slate-800">
              <tr>
                <td className="py-1.5 px-2 text-center border-r border-slate-200"></td>
                <td
                  colSpan={isEmd ? 4 : 1}
                  className="py-1.5 px-2 text-left border-r border-slate-200"
                >
                  TOTAL ({filledRows.length} filled row{filledRows.length === 1 ? "" : "s"})
                </td>
                <td className="py-1.5 px-2 text-right border-r border-slate-200 text-emerald-800">
                  {formatINR(totalAmount)}
                </td>
                <td></td>
              </tr>
            </tfoot>
          </table>
        </div>
      </div>
    </div>
  );
};
