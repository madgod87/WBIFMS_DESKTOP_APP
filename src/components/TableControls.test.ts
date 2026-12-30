import { describe, expect, it } from "vitest";
import {
  matchesAnyColumnFilter,
  matchesColumnFilter,
  paginateRows,
  sortRowsMultiLayer,
  type SortColumnOption,
} from "./TableControls";

describe("matchesColumnFilter", () => {
  it("matches case-insensitive substrings for text columns", () => {
    expect(matchesColumnFilter("40-2215-02-789-028-00-31-02-V", "789")).toBe(true);
    expect(matchesColumnFilter("GPO JOANIA", "joania")).toBe(true);
    expect(matchesColumnFilter("GPO JOANIA", "ruipukur")).toBe(false);
    expect(matchesColumnFilter(null, "")).toBe(true);
    expect(matchesColumnFilter(null, "abc")).toBe(false);
  });

  it("supports numeric comparison operators and formatted substrings", () => {
    expect(matchesColumnFilter(5000, ">4999")).toBe(true);
    expect(matchesColumnFilter(5000, ">5000")).toBe(false);
    expect(matchesColumnFilter(5000, ">=5000")).toBe(true);
    expect(matchesColumnFilter(-120.5, "<0")).toBe(true);
    expect(matchesColumnFilter(1500, "<=1500")).toBe(true);
    expect(matchesColumnFilter(2500.001, "=2500")).toBe(true);
    expect(matchesColumnFilter(1234.5, "1234.50")).toBe(true);
  });
});

describe("matchesAnyColumnFilter", () => {
  it("matches across allotment ID and memo number", () => {
    expect(matchesAnyColumnFilter(["202600123", "732/ICD(N)"], "")).toBe(true);
    expect(matchesAnyColumnFilter(["202600123", "732/ICD(N)"], "00123")).toBe(true);
    expect(matchesAnyColumnFilter(["202600123", "732/ICD(N)"], "732/icd")).toBe(true);
    expect(matchesAnyColumnFilter(["202600123", "70 (9)"], "(9)")).toBe(true);
    expect(matchesAnyColumnFilter(["202600123", ""], "732")).toBe(false);
    expect(matchesAnyColumnFilter(["202600123", null], "memo")).toBe(false);
  });
});

describe("paginateRows", () => {
  const rows = Array.from({ length: 120 }, (_, i) => i + 1);

  it("paginates 50 and 100 rows cleanly and clamps out-of-range pages", () => {
    const p1 = paginateRows(rows, 1, 50);
    expect(p1.visibleRows).toHaveLength(50);
    expect(p1.totalPages).toBe(3);
    expect(p1.startIndex).toBe(1);
    expect(p1.endIndex).toBe(50);

    const p3 = paginateRows(rows, 99, 50);
    expect(p3.safePage).toBe(3);
    expect(p3.visibleRows).toHaveLength(20);
    expect(p3.startIndex).toBe(101);
    expect(p3.endIndex).toBe(120);

    const p100 = paginateRows(rows, 2, 100);
    expect(p100.visibleRows).toHaveLength(20);
    expect(p100.totalPages).toBe(2);
  });

  it("returns all rows when pageSize is ALL or dataset is empty", () => {
    const all = paginateRows(rows, 1, "ALL");
    expect(all.visibleRows).toHaveLength(120);
    expect(all.totalPages).toBe(1);

    const empty = paginateRows([], 1, 50);
    expect(empty.visibleRows).toEqual([]);
    expect(empty.startIndex).toBe(0);
    expect(empty.endIndex).toBe(0);
  });
});

describe("sortRowsMultiLayer", () => {
  interface SampleRow {
    gp: string;
    date: string;
    amount: number;
  }

  const rows: SampleRow[] = [
    { gp: "JOANIA", date: "15/02/2026", amount: 500 },
    { gp: "DOGACHHI", date: "02/01/2026", amount: 1200 },
    { gp: "JOANIA", date: "05/03/2026", amount: 900 },
    { gp: "JOANIA", date: "15/02/2026", amount: 1500 },
  ];

  const cols: SortColumnOption<SampleRow>[] = [
    { key: "gp", label: "GP", type: "string", getValue: (r) => r.gp },
    { key: "date", label: "Date", type: "date", getValue: (r) => r.date },
    { key: "amount", label: "Amount", type: "number", getValue: (r) => r.amount },
  ];

  it("sorts across multiple layers (GP asc -> Date asc -> Amount desc)", () => {
    const sorted = sortRowsMultiLayer(
      rows,
      [
        { key: "gp", dir: "asc" },
        { key: "date", dir: "asc" },
        { key: "amount", dir: "desc" },
      ],
      cols
    );
    expect(sorted).toEqual([
      { gp: "DOGACHHI", date: "02/01/2026", amount: 1200 },
      { gp: "JOANIA", date: "15/02/2026", amount: 1500 },
      { gp: "JOANIA", date: "15/02/2026", amount: 500 },
      { gp: "JOANIA", date: "05/03/2026", amount: 900 },
    ]);
  });
});
