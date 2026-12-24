import React from "react";
import { Plus, Trash2 } from "lucide-react";
import type { BillFtoInput } from "../types/wbifms";
import { formatINR } from "../utils/format";
import { parsePastedNumber, sumFtoAmounts } from "../utils/vbgramg";

interface FtoSpreadsheetGridProps {
  rows: BillFtoInput[];
  onChange: (next: BillFtoInput[]) => void;
  compact?: boolean;
}

export const FtoSpreadsheetGrid: React.FC<FtoSpreadsheetGridProps> = ({
  rows,
  onChange,
  compact = false,
}) => {
  const totalFtoAmount = sumFtoAmounts(rows);
  const filledCount = rows.filter(
    (r) => r.fto_no.trim() !== "" || (Number(r.fto_amount) || 0) > 0
  ).length;

  const ensureLength = (list: BillFtoInput[], targetLen: number): BillFtoInput[] => {
    const next = list.map((item) => ({ ...item }));
    while (next.length < targetLen) {
      next.push({ fto_no: "", fto_amount: 0 });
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
        if (cols[1] !== undefined && cols[1].trim() !== "") {
          next[idx].fto_amount = parsePastedNumber(cols[1]);
        }
      } else {
        next[idx].fto_no = line.trim();
      }
    });
    onChange(next);
  };

  const handlePasteFtoAmount = (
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
      const cell = line.includes("\t") ? line.split("\t")[0] ?? "" : line;
      next[idx].fto_amount = parsePastedNumber(cell);
    });
    onChange(next);
  };

  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
        <span className="font-medium text-slate-700">
          FTO Spreadsheet Cells{" "}
          <span className="font-normal text-slate-500">
            (paste multiple FTO numbers or amounts directly from Excel into any cell)
          </span>
        </span>
        <div className="flex items-center gap-2">
          <span className="font-mono font-semibold text-emerald-800 bg-emerald-50 border border-emerald-200 px-2 py-0.5 rounded">
            {filledCount} FTO(s) · Total: {formatINR(totalFtoAmount)}
          </span>
          <button
            type="button"
            onClick={() =>
              onChange([...rows, ...Array.from({ length: 5 }, () => ({ fto_no: "", fto_amount: 0 }))])
            }
            className="inline-flex items-center gap-1 px-2 py-1 text-[11px] font-medium bg-slate-100 hover:bg-slate-200 text-slate-700 rounded border border-slate-300"
          >
            <Plus className="w-3 h-3" />
            +5 Rows
          </button>
        </div>
      </div>

      <div className="border border-slate-300 rounded-lg overflow-hidden bg-white">
        <div className={compact ? "max-h-64 overflow-y-auto" : "max-h-80 overflow-y-auto"}>
          <table className="w-full text-xs border-collapse">
            <thead className="bg-slate-100 text-slate-600 sticky top-0 z-10 border-b border-slate-300">
              <tr>
                <th className="w-10 py-1.5 px-2 text-center border-r border-slate-200">#</th>
                <th className="py-1.5 px-2 text-left border-r border-slate-200">FTO Number</th>
                <th className="w-40 py-1.5 px-2 text-right border-r border-slate-200">
                  FTO Amount (₹)
                </th>
                <th className="w-9 py-1.5 px-1 text-center"></th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row, idx) => (
                <tr key={idx} className="border-b border-slate-200 last:border-b-0 hover:bg-slate-50/70">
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
                      onPaste={(e) => handlePasteFtoAmount(e, idx)}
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
                  <td className="p-0 text-center">
                    <button
                      type="button"
                      title="Clear row"
                      onClick={() => {
                        const next = rows.map((item, i) =>
                          i === idx ? { fto_no: "", fto_amount: 0 } : item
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
          </table>
        </div>
      </div>
    </div>
  );
};
