import React from "react";
import { ChevronLeft, ChevronRight, X } from "lucide-react";

export type PageSizeOption = 50 | 100 | "ALL";

/**
 * Matches a cell value against a column filter string.
 * Supports text substring matching AND numeric comparisons like `>5000`, `>=0`, `<0`, `<=1000`, `=0`.
 */
export function matchesColumnFilter(
  value: string | number | null | undefined,
  rawQuery: string | undefined
): boolean {
  const query = (rawQuery ?? "").trim();
  if (!query) return true;

  if (typeof value === "number") {
    const opMatch = query.match(/^(>=|<=|>|<|=)\s*(-?\d+(?:\.\d+)?)$/);
    if (opMatch) {
      const op = opMatch[1];
      const target = parseFloat(opMatch[2]);
      if (Number.isFinite(target)) {
        if (op === ">") return value > target;
        if (op === ">=") return value >= target;
        if (op === "<") return value < target;
        if (op === "<=") return value <= target;
        if (op === "=") return Math.abs(value - target) < 0.005;
      }
    }
    const text = String(value);
    const fixed = value.toFixed(2);
    const lower = query.toLowerCase();
    return text.toLowerCase().includes(lower) || fixed.toLowerCase().includes(lower);
  }

  const str = String(value ?? "").toLowerCase();
  return str.includes(query.toLowerCase());
}

export function paginateRows<T>(
  rows: T[],
  page: number,
  pageSize: PageSizeOption
): { visibleRows: T[]; totalPages: number; safePage: number; startIndex: number; endIndex: number } {
  const total = rows.length;
  if (pageSize === "ALL") {
    return {
      visibleRows: rows,
      totalPages: 1,
      safePage: 1,
      startIndex: total === 0 ? 0 : 1,
      endIndex: total,
    };
  }
  const totalPages = Math.max(1, Math.ceil(total / pageSize));
  const safePage = Math.min(Math.max(1, page), totalPages);
  const offset = (safePage - 1) * pageSize;
  const visibleRows = rows.slice(offset, offset + pageSize);
  return {
    visibleRows,
    totalPages,
    safePage,
    startIndex: total === 0 ? 0 : offset + 1,
    endIndex: Math.min(total, offset + pageSize),
  };
}

interface ColumnFilterInputProps {
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  alignRight?: boolean;
}

export const ColumnFilterInput: React.FC<ColumnFilterInputProps> = ({
  value,
  onChange,
  placeholder = "Filter...",
  alignRight = false,
}) => (
  <div className="relative flex items-center">
    <input
      type="text"
      value={value}
      onChange={(e) => onChange(e.target.value)}
      placeholder={placeholder}
      className={`w-full px-2 py-1 text-[11px] font-normal normal-case bg-white border border-slate-200 rounded-md text-slate-800 placeholder:text-slate-400 ${
        alignRight ? "text-right pr-5" : "pr-5"
      }`}
    />
    {value && (
      <button
        type="button"
        onClick={() => onChange("")}
        title="Clear column filter"
        className="absolute right-1 text-slate-400 hover:text-slate-700"
      >
        <X className="w-3 h-3" />
      </button>
    )}
  </div>
);

interface TablePaginationProps {
  totalRows: number;
  page: number;
  pageSize: PageSizeOption;
  onPageChange: (page: number) => void;
  onPageSizeChange: (size: PageSizeOption) => void;
  activeFilterCount?: number;
  onClearFilters?: () => void;
}

export const TablePagination: React.FC<TablePaginationProps> = ({
  totalRows,
  page,
  pageSize,
  onPageChange,
  onPageSizeChange,
  activeFilterCount = 0,
  onClearFilters,
}) => {
  const { totalPages, safePage, startIndex, endIndex } = paginateRows(
    new Array(totalRows),
    page,
    pageSize
  );

  return (
    <div className="px-4 py-2.5 bg-slate-50/90 border-t border-slate-200 flex flex-wrap items-center justify-between gap-3 text-xs text-slate-600">
      <div className="flex flex-wrap items-center gap-3">
        <span>
          Showing <strong className="text-slate-900">{startIndex}</strong>–
          <strong className="text-slate-900">{endIndex}</strong> of{" "}
          <strong className="text-slate-900">{totalRows}</strong> row(s)
        </span>
        {activeFilterCount > 0 && onClearFilters && (
          <button
            type="button"
            onClick={onClearFilters}
            className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md bg-indigo-50 text-indigo-700 border border-indigo-200 hover:bg-indigo-100 font-medium"
          >
            <X className="w-3 h-3" />
            Clear {activeFilterCount} filter{activeFilterCount > 1 ? "s" : ""}
          </button>
        )}
      </div>

      <div className="flex flex-wrap items-center gap-3">
        <div className="inline-flex items-center gap-1 rounded-lg border border-slate-200 bg-white p-0.5">
          <span className="px-1.5 text-[11px] text-slate-500">Rows:</span>
          {([50, 100, "ALL"] as PageSizeOption[]).map((opt) => (
            <button
              key={String(opt)}
              type="button"
              onClick={() => {
                onPageSizeChange(opt);
                onPageChange(1);
              }}
              className={`px-2 py-0.5 rounded-md text-[11px] font-semibold transition-colors ${
                pageSize === opt
                  ? "bg-indigo-600 text-white"
                  : "text-slate-600 hover:bg-slate-100"
              }`}
            >
              {opt === "ALL" ? "All" : opt}
            </button>
          ))}
        </div>

        {pageSize !== "ALL" && totalPages > 1 && (
          <div className="inline-flex items-center gap-1">
            <button
              type="button"
              disabled={safePage <= 1}
              onClick={() => onPageChange(safePage - 1)}
              className="p-1 rounded border border-slate-200 bg-white hover:bg-slate-100 disabled:opacity-40"
              title="Previous page"
            >
              <ChevronLeft className="w-3.5 h-3.5" />
            </button>
            <span className="px-2 font-mono text-[11px] text-slate-700">
              Page {safePage} / {totalPages}
            </span>
            <button
              type="button"
              disabled={safePage >= totalPages}
              onClick={() => onPageChange(safePage + 1)}
              className="p-1 rounded border border-slate-200 bg-white hover:bg-slate-100 disabled:opacity-40"
              title="Next page"
            >
              <ChevronRight className="w-3.5 h-3.5" />
            </button>
          </div>
        )}
      </div>
    </div>
  );
};
