import React from "react";
import { Copy, Plus, Trash2 } from "lucide-react";
import type { BillFtoInput } from "../types/wbifms";
import { formatINR } from "../utils/format";
import {
  computeFtoNetAmount,
  parsePastedNumber,
  sumFtoAmounts,
  sumFtoDeductions,
} from "../utils/vbgramg";

interface FtoSpreadsheetGridProps {
  rows: BillFtoInput[];
  onChange: (next: BillFtoInput[]) => void;
  compact?: boolean;
  showDeductionColumns?: boolean;
}

type NumericFtoField =
  | "fto_amount"
  | "it_deduction"
  | "cess_deduction"
  | "cgst_deduction"
  | "sgst_deduction"
  | "sd_deduction";

const DEDUCTION_FIELDS: { key: Exclude<NumericFtoField, "fto_amount">; label: string }[] = [
  { key: "it_deduction", label: "IT" },
  { key: "cess_deduction", label: "CESS" },
  { key: "cgst_deduction", label: "CGST" },
  { key: "sgst_deduction", label: "SGST" },
  { key: "sd_deduction", label: "SD" },
];

const ALL_NUMERIC_FIELDS: NumericFtoField[] = [
  "fto_amount",
  "it_deduction",
  "cess_deduction",
  "cgst_deduction",
  "sgst_deduction",
  "sd_deduction",
];

function emptyFtoRow(): BillFtoInput {
  return {
    fto_no: "",
    fto_amount: 0,
    it_deduction: 0,
    cess_deduction: 0,
    cgst_deduction: 0,
    sgst_deduction: 0,
    sd_deduction: 0,
  };
}

export const FtoSpreadsheetGrid: React.FC<FtoSpreadsheetGridProps> = ({
  rows,
  onChange,
  compact = false,
  showDeductionColumns = false,
}) => {
  const totalFtoAmount = sumFtoAmounts(rows);
  const ftoSummary = sumFtoDeductions(rows);
  const filledCount = rows.filter(
    (r) => r.fto_no.trim() !== "" || (Number(r.fto_amount) || 0) > 0
  ).length;

  const ensureLength = (list: BillFtoInput[], targetLen: number): BillFtoInput[] => {
    const next = list.map((item) => ({ ...emptyFtoRow(), ...item }));
    while (next.length < targetLen) {
      next.push(emptyFtoRow());
    }
    return next;
  };

  const handlePasteFtoNo = (
    e: React.ClipboardEvent<HTMLInputElement>,
    startIdx: number
  ) => {
    const text = e.clipboardData.getData("text/plain");
    if (!text.includes("\n") && !text.includes("\t")) return;
    e.preventDefault();
    const lines = text.replace(/\r\n/g, "\n").replace(/\n+$/, "").split("\n");
    const next = ensureLength(rows, startIdx + lines.length);
    lines.forEach((line, offset) => {
      const idx = startIdx + offset;
      if (line.includes("\t")) {
        const cols = line.split("\t");
        next[idx].fto_no = (cols[0] ?? "").trim();
        ALL_NUMERIC_FIELDS.forEach((field, colOffset) => {
          if (!showDeductionColumns && colOffset > 0) return;
          const raw = cols[1 + colOffset];
          if (raw !== undefined && raw.trim() !== "") {
            next[idx][field] = parsePastedNumber(raw);
          }
        });
      } else {
        next[idx].fto_no = line.trim();
      }
    });
    onChange(next);
  };

  const handlePasteNumericField = (
    e: React.ClipboardEvent<HTMLInputElement>,
    startIdx: number,
    startField: NumericFtoField
  ) => {
    const text = e.clipboardData.getData("text/plain");
    if (!text.includes("\n") && !text.includes("\t")) return;
    e.preventDefault();
    const lines = text.replace(/\r\n/g, "\n").replace(/\n+$/, "").split("\n");
    const next = ensureLength(rows, startIdx + lines.length);
    const startFieldIndex = ALL_NUMERIC_FIELDS.indexOf(startField);
    lines.forEach((line, offset) => {
      const idx = startIdx + offset;
      if (line.includes("\t")) {
        const cols = line.split("\t");
        cols.forEach((raw, colOffset) => {
          const targetField = ALL_NUMERIC_FIELDS[startFieldIndex + colOffset];
          if (!targetField) return;
          if (!showDeductionColumns && targetField !== "fto_amount") return;
          if (raw.trim() !== "") {
            next[idx][targetField] = parsePastedNumber(raw);
          }
        });
      } else {
        next[idx][startField] = parsePastedNumber(line);
      }
    });
    onChange(next);
  };

  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
        <span className="font-medium text-slate-700">
          FTO Spreadsheet Cells{" "}
          <span className="font-normal text-slate-500">
            (paste columns of FTO numbers, gross amounts
            {showDeductionColumns ? ", or FTO deductions" : ""} directly from Excel)
          </span>
        </span>
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="font-mono font-semibold text-emerald-800 bg-emerald-50 border border-emerald-200 px-2 py-0.5 rounded">
            {filledCount} FTO(s) · Gross: {formatINR(totalFtoAmount)}
            {showDeductionColumns && ftoSummary.totalDed > 0
              ? ` · Ded: ${formatINR(ftoSummary.totalDed)} · Net: ${formatINR(ftoSummary.totalNet)}`
              : ""}
          </span>
          <button
            type="button"
            onClick={() => {
              const nonEmpty = rows.filter(
                (r) => r.fto_no.trim() !== "" || (Number(r.fto_amount) || 0) > 0
              );
              const tsv = nonEmpty
                .map((r) =>
                  showDeductionColumns
                    ? [
                        r.fto_no,
                        r.fto_amount || 0,
                        r.it_deduction || 0,
                        r.cess_deduction || 0,
                        r.cgst_deduction || 0,
                        r.sgst_deduction || 0,
                        r.sd_deduction || 0,
                      ].join("\t")
                    : [r.fto_no, r.fto_amount || 0].join("\t")
                )
                .join("\n");
              navigator.clipboard?.writeText(tsv).catch(() => {});
            }}
            title="Copy filled FTO rows as tab-separated values for Excel"
            className="inline-flex items-center gap-1 px-2 py-1 text-[11px] font-medium bg-white hover:bg-slate-100 text-slate-700 rounded border border-slate-300"
          >
            <Copy className="w-3 h-3" />
            Copy Excel
          </button>
          {[1, 5, 10, 50, 100].map((n) => (
            <button
              key={n}
              type="button"
              onClick={() =>
                onChange([...rows, ...Array.from({ length: n }, () => emptyFtoRow())])
              }
              className="inline-flex items-center gap-0.5 px-1.5 py-1 text-[11px] font-medium bg-slate-100 hover:bg-slate-200 text-slate-700 rounded border border-slate-300"
            >
              <Plus className="w-2.5 h-2.5" />
              {n}
            </button>
          ))}
        </div>
      </div>

      <div className="border border-slate-300 rounded-lg overflow-hidden bg-white">
        <div
          className={`${
            compact ? "max-h-64" : "max-h-80"
          } overflow-y-auto overflow-x-auto`}
        >
          <table className="w-full text-xs border-collapse">
            <thead className="bg-slate-100 text-slate-600 sticky top-0 z-10 border-b border-slate-300">
              <tr>
                <th className="w-10 py-1.5 px-2 text-center border-r border-slate-200">#</th>
                <th className="min-w-[185px] py-1.5 px-2 text-left border-r border-slate-200">
                  FTO Number
                </th>
                <th className="w-32 py-1.5 px-2 text-right border-r border-slate-200">
                  {showDeductionColumns ? "Gross Amount (₹)" : "FTO Amount (₹)"}
                </th>
                {showDeductionColumns && (
                  <>
                    {DEDUCTION_FIELDS.map((d) => (
                      <th
                        key={d.key}
                        className="w-24 py-1.5 px-2 text-right border-r border-slate-200"
                      >
                        {d.label}
                      </th>
                    ))}
                    <th className="w-32 py-1.5 px-2 text-right border-r border-slate-200">
                      Net Amount (₹)
                    </th>
                  </>
                )}
                <th className="w-9 py-1.5 px-1 text-center"></th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row, idx) => {
                const netAmt = computeFtoNetAmount(row);
                const overDed =
                  showDeductionColumns &&
                  (Number(row.it_deduction) || 0) +
                    (Number(row.cess_deduction) || 0) +
                    (Number(row.cgst_deduction) || 0) +
                    (Number(row.sgst_deduction) || 0) +
                    (Number(row.sd_deduction) || 0) >
                    (Number(row.fto_amount) || 0) + 0.004;
                return (
                  <tr
                    key={idx}
                    className={`border-b border-slate-200 last:border-b-0 ${
                      overDed ? "bg-red-50/70" : "hover:bg-slate-50/70"
                    }`}
                  >
                    <td className="py-1 px-2 text-center text-slate-400 font-mono border-r border-slate-200 bg-slate-50">
                      {idx + 1}
                    </td>
                    <td className="p-0 border-r border-slate-200">
                      <input
                        type="text"
                        value={row.fto_no}
                        onPaste={(e) => handlePasteFtoNo(e, idx)}
                        onChange={(e) => {
                          const next = rows.map((item, i) =>
                            i === idx ? { ...item, fto_no: e.target.value } : item
                          );
                          onChange(next);
                        }}
                        placeholder={idx === 0 ? "Paste FTO number(s) here..." : ""}
                        className="w-full px-2 py-1.5 text-xs font-mono bg-transparent focus:bg-teal-50/50 focus:outline-none"
                      />
                    </td>
                    <td className="p-0 border-r border-slate-200">
                      <input
                        type="number"
                        step="0.01"
                        min="0"
                        value={row.fto_amount || ""}
                        onPaste={(e) => handlePasteNumericField(e, idx, "fto_amount")}
                        onChange={(e) => {
                          const val = Number.parseFloat(e.target.value) || 0;
                          const next = rows.map((item, i) =>
                            i === idx ? { ...item, fto_amount: val } : item
                          );
                          onChange(next);
                        }}
                        placeholder={idx === 0 ? "0.00" : ""}
                        className="w-full px-2 py-1.5 text-xs font-mono text-right bg-transparent focus:bg-teal-50/50 focus:outline-none"
                      />
                    </td>
                    {showDeductionColumns && (
                      <>
                        {DEDUCTION_FIELDS.map((d) => (
                          <td key={d.key} className="p-0 border-r border-slate-200">
                            <input
                              type="number"
                              step="0.01"
                              min="0"
                              value={row[d.key] || ""}
                              onPaste={(e) => handlePasteNumericField(e, idx, d.key)}
                              onChange={(e) => {
                                const val = Number.parseFloat(e.target.value) || 0;
                                const next = rows.map((item, i) =>
                                  i === idx ? { ...item, [d.key]: val } : item
                                );
                                onChange(next);
                              }}
                              placeholder="0"
                              className="w-full px-1.5 py-1.5 text-xs font-mono text-right bg-transparent focus:bg-teal-50/50 focus:outline-none"
                            />
                          </td>
                        ))}
                        <td
                          className={`py-1 px-2 text-right font-mono font-semibold border-r border-slate-200 ${
                            overDed ? "text-red-700" : "text-slate-700"
                          }`}
                        >
                          {row.fto_no.trim() || (Number(row.fto_amount) || 0) > 0
                            ? formatINR(netAmt)
                            : "—"}
                        </td>
                      </>
                    )}
                    <td className="p-0 text-center">
                      <button
                        type="button"
                        title="Clear row"
                        onClick={() => {
                          const next = rows.map((item, i) =>
                            i === idx ? emptyFtoRow() : item
                          );
                          onChange(next);
                        }}
                        className="p-1 text-slate-400 hover:text-red-600"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
            {showDeductionColumns && (
              <tfoot className="bg-slate-100 border-t border-slate-300 font-mono font-semibold text-slate-800">
                <tr>
                  <td className="py-1.5 px-2 text-center border-r border-slate-200"></td>
                  <td className="py-1.5 px-2 text-left border-r border-slate-200">TOTAL</td>
                  <td className="py-1.5 px-2 text-right border-r border-slate-200">
                    {formatINR(ftoSummary.totalGross)}
                  </td>
                  <td className="py-1.5 px-1.5 text-right border-r border-slate-200">
                    {formatINR(ftoSummary.it)}
                  </td>
                  <td className="py-1.5 px-1.5 text-right border-r border-slate-200">
                    {formatINR(ftoSummary.cess)}
                  </td>
                  <td className="py-1.5 px-1.5 text-right border-r border-slate-200">
                    {formatINR(ftoSummary.cgst)}
                  </td>
                  <td className="py-1.5 px-1.5 text-right border-r border-slate-200">
                    {formatINR(ftoSummary.sgst)}
                  </td>
                  <td className="py-1.5 px-1.5 text-right border-r border-slate-200">
                    {formatINR(ftoSummary.sd)}
                  </td>
                  <td className="py-1.5 px-2 text-right border-r border-slate-200 text-emerald-800">
                    {formatINR(ftoSummary.totalNet)}
                  </td>
                  <td></td>
                </tr>
              </tfoot>
            )}
          </table>
        </div>
      </div>
    </div>
  );
};
