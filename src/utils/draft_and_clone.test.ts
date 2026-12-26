import { describe, expect, it } from "vitest";

function bumpBillNo(raw: string): string {
  const bumped = raw.replace(/(\d+)$/, (m) => String(Number(m) + 1).padStart(m.length, "0"));
  return bumped === raw ? `${raw}-COPY` : bumped;
}

describe("Clone Bill numbering", () => {
  it("increments numeric suffixes preserving zero padding", () => {
    expect(bumpBillNo("105")).toBe("106");
    expect(bumpBillNo("009")).toBe("010");
    expect(bumpBillNo("PNRDIOSMS420")).toBe("PNRDIOSMS421");
    expect(bumpBillNo("BILL-MISC")).toBe("BILL-MISC-COPY");
  });
});

describe("Multi-row By Transfer sum", () => {
  it("sums multiple transfer rows cleanly", () => {
    const rows = [
      { amount: 1500, transfer_to: "PF" },
      { amount: 250.5, transfer_to: "Holding A/c" },
      { amount: 0, transfer_to: "" },
    ];
    const total = rows.reduce((s, r) => s + (Number(r.amount) || 0), 0);
    expect(total).toBeCloseTo(1750.5, 2);
  });
});
