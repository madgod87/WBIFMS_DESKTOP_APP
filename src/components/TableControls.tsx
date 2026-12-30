import React from "react";
import { ArrowUpDown, ChevronLeft, ChevronRight, Plus, Trash2, X } from "lucide-react";

export type PageSizeOption = 50 | 100 | "ALL";
export type SortDirection = "asc" | "desc";

export interface SortRule {
  key: string;
  dir: SortDirection;
}

export interface SortColumnOption<T> {
  key: string;
  label: string;
  type?: "string" | "number" | "date";
  getValue: (row: T) => string | number | null | undefined;
}

function parseSortableDate(raw: string): number | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  const dmy = trimmed.match(/^(\d{1,2})[/.-](\d{1,2})[/.-](\d{4})$/);
  if (dmy) {
    return Date.UTC(Number(dmy[3]), Number(dmy[2]) - 1, Number(dmy[1]));
  }
  const ymd = trimmed.match(/^(\d{4})[/.-](\d{1,2})[/.-](\d{1,2})/);
  if (ymd) {
    return Date.UTC(Number(ymd[1]), Number(ymd[2]) - 1, Number(ymd[3]));
  }
  const ts = Date.parse(trimmed);
  return Number.isNaN(ts) ? null : ts;
}

function compareValues(
  a: string | number | null | undefined,
  b: string | number | null | undefined,
  type: "string" | "number" | "date" = "string"
): number {
  if (type === "number" || (typeof a === "number" && typeof b === "number")) {
    const na = typeof a === "number" ? a : Number(a ?? 0);
    const nb = typeof b === "number" ? b : Number(b ?? 0);
    const fa = Number.isFinite(na) ? na : 0;
    const fb = Number.isFinite(nb) ? nb : 0;
    return fa === fb ? 0 : fa < fb ? -1 : 1;
  }
  if (type === "date") {
    const sa = String(a ?? "");
    const sb = String(b ?? "");
    const da = parseSortableDate(sa);
    const db = parseSortableDate(sb);
    if (da !== null && db !== null && da !== db) {
      return da < db ? -1 : 1;
    }
    return sa.localeCompare(sb, undefined, { numeric: true, sensitivity: "base" });
  }
  return String(a ?? "").localeCompare(String(b ?? ""), undefined, {
    numeric: true,
    sensitivity: "base",
  });
}

/**
 * Applies multi-layer sorting rules in priority order (first rule -> second rule -> ...).
 * Preserves original array order for ties.
 */
export function sortRowsMultiLayer<T>(
  rows: readonly T[],
  rules: readonly SortRule[],
  columns: readonly SortColumnOption<T>[]
): T[] {
  if (!rules.length) return [...rows];
  const colMap = new Map(columns.map((c) => [c.key, c]));
  const activeRules = rules
    .map((rule) => ({ rule, col: colMap.get(rule.key) }))
    .filter((entry): entry is { rule: SortRule; col: SortColumnOption<T> } => Boolean(entry.col));
  if (!activeRules.length) return [...rows];

  return rows
    .map((row, idx) => ({ row, idx }))
    .sort((left, right) => {
      for (const { rule, col } of activeRules) {
        const cmp = compareValues(
          col.getValue(left.row),
          col.getValue(right.row),
          col.type
        );
        if (cmp !== 0) {
          return rule.dir === "desc" ? -cmp : cmp;
        }
      }
      return left.idx - right.idx;
    })
    .map((entry) => entry.row);
}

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

/**
 * Matches if any of the provided cell values match the column filter query.
 */
export function matchesAnyColumnFilter(
  values: readonly (string | number | null | undefined)[],
  rawQuery: string | undefined
): boolean {
  const query = (rawQuery ?? "").trim();
  if (!query) return true;
  return values.some((value) => matchesColumnFilter(value, query));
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

interface MultiSortBarProps<T> {
  columns: readonly SortColumnOption<T>[];
  rules: SortRule[];
  onChange: (rules: SortRule[]) => void;
  maxLayers?: number;
}

export function MultiSortBar<T>({
  columns,
  rules,
  onChange,
  maxLayers = 4,
}: MultiSortBarProps<T>) {
  if (!columns.length) return null;

  const addLayer = () => {
    const usedKeys = new Set(rules.map((r) => r.key));
    const nextCol = columns.find((c) => !usedKeys.has(c.key)) || columns[0];
    onChange([...rules, { key: nextCol.key, dir: "asc" }]);
  };

  const updateRule = (idx: number, patch: Partial<SortRule>) => {
    onChange(rules.map((r, i) => (i === idx ? { ...r, ...patch } : r)));
  };

  const removeRule = (idx: number) => {
    onChange(rules.filter((_, i) => i !== idx));
  };

  return (
    <div className="px-3 py-2 bg-slate-50 border border-slate-200 rounded-xl flex flex-wrap items-center gap-2 text-xs">
      <span className="inline-flex items-center gap-1.5 font-semibold text-slate-700 mr-1">
        <ArrowUpDown className="w-3.5 h-3.5 text-indigo-600" />
        Multi-Layer Sort:
      </span>

      {rules.length === 0 && (
        <span className="text-slate-400 italic">Default order (click + Add Sort Layer)</span>
      )}

      {rules.map((rule, idx) => (
        <div
          key={`${idx}-${rule.key}`}
          className="inline-flex items-center gap-1 bg-white border border-slate-300 rounded-lg px-2 py-1 shadow-xs"
        >
          <span className="text-[10px] font-bold uppercase text-indigo-600">
            {idx === 0 ? "By" : "Then"}
          </span>
          <select
            value={rule.key}
            onChange={(e) => updateRule(idx, { key: e.target.value })}
            className="text-xs font-medium text-slate-800 bg-transparent focus:outline-none"
          >
            {columns.map((col) => (
              <option key={col.key} value={col.key}>
                {col.label}
              </option>
            ))}
          </select>
          <select
            value={rule.dir}
            onChange={(e) => updateRule(idx, { dir: e.target.value as SortDirection })}
            className="text-[11px] font-semibold text-slate-700 bg-slate-100 rounded px-1.5 py-0.5 focus:outline-none"
          >
            <option value="asc">Asc ↑</option>
            <option value="desc">Desc ↓</option>
          </select>
          <button
            type="button"
            onClick={() => removeRule(idx)}
            title="Remove sort layer"
            className="p-0.5 text-slate-400 hover:text-rose-600"
          >
            <Trash2 className="w-3 h-3" />
          </button>
        </div>
      ))}

      {rules.length < maxLayers && (
        <button
          type="button"
          onClick={addLayer}
          className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-white border border-slate-300 hover:bg-indigo-50 hover:border-indigo-300 text-slate-700 font-medium"
        >
          <Plus className="w-3 h-3" />
          {rules.length === 0 ? "Add Sort Layer" : "Then By"}
        </button>
      )}

      {rules.length > 0 && (
        <button
          type="button"
          onClick={() => onChange([])}
          className="inline-flex items-center gap-1 px-2 py-1 rounded-lg text-slate-500 hover:text-slate-800 hover:bg-slate-200/60"
        >
          <X className="w-3 h-3" />
          Reset
        </button>
      )}
    </div>
  );
}
