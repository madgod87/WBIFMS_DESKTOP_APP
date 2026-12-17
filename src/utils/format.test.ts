import { describe, expect, it } from "vitest";
import fixtures from "../../scripts/parity_fixtures.json";
import {
  formatDateDDMMYYYY,
  formatINR,
  rupeesToWordsClient,
  sanitizeHoaClient,
} from "./format";

describe("Rust/TypeScript shared parity fixtures", () => {
  it("normalizes HOA strings identically to Rust sanitize_hoa", () => {
    for (const c of fixtures.hoa_cases) {
      expect(sanitizeHoaClient(c.input)).toBe(c.expected);
    }
  });

  it("formats rupees_to_words identically to Rust rupees_to_words", () => {
    for (const c of fixtures.rupees_to_words_cases) {
      expect(rupeesToWordsClient(c.amount)).toBe(c.expected);
    }
  });
});

describe("Date & currency format helpers", () => {
  it("normalizes YYYY-MM-DD and validates calendar dates as DD/MM/YYYY", () => {
    expect(formatDateDDMMYYYY("2026-08-11")).toBe("11/08/2026");
    expect(formatDateDDMMYYYY("2026-08-11T10:30:00Z")).toBe("11/08/2026");
    expect(formatDateDDMMYYYY("29/02/2024")).toBe("29/02/2024");
    expect(formatDateDDMMYYYY("31/02/2026")).toBe("31/02/2026");
  });

  it("formats INR values with Indian grouping", () => {
    expect(formatINR(1234567.89)).toContain("12,34,567.89");
    expect(formatINR(Number.NaN)).toContain("0.00");
  });
});
