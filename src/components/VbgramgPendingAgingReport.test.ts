import { describe, expect, it } from "vitest";
import { daysElapsedFromBillDate, parseBillDateLocal } from "./VbgramgPendingAgingReport";

describe("VbgramgPendingAgingReport date aging helpers", () => {
  it("parses DD/MM/YYYY, DD-MM-YYYY, and YYYY-MM-DD reliably", () => {
    expect(parseBillDateLocal("23/12/2026")?.getFullYear()).toBe(2026);
    expect(parseBillDateLocal("23-12-2026")?.getMonth()).toBe(11);
    expect(parseBillDateLocal("2026-12-23")?.getDate()).toBe(23);
    expect(parseBillDateLocal("31/02/2026")).toBeNull();
    expect(parseBillDateLocal("")).toBeNull();
  });

  it("computes elapsed days accurately against a reference date", () => {
    const today = new Date(2026, 11, 27); // 27 Dec 2026
    expect(daysElapsedFromBillDate("27/12/2026", today)).toBe(0);
    expect(daysElapsedFromBillDate("24/12/2026", today)).toBe(3);
    expect(daysElapsedFromBillDate("23/12/2026", today)).toBe(4);
    expect(daysElapsedFromBillDate("2026-12-17", today)).toBe(10);
    expect(daysElapsedFromBillDate("29/12/2026", today)).toBe(-2);
  });
});
