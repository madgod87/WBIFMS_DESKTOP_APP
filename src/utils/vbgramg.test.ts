import { describe, expect, it } from "vitest";
import {
  billMatchesFtoTokens,
  billMatchesGlobalSearch,
  billMatchesStatusFilters,
  computeFtoNetAmount,
  descriptionForVbgramgBill,
  isMaterialOrAdminVbgramg,
  matchBillsByFtoNumbers,
  parsePastedNumber,
  purposeForVbgramgType,
  sumFtoAmounts,
  sumFtoDeductions,
  supportsBillAndFileStatus,
  VBGRAMG_BILL_TYPES,
  VBGRAMG_GP_NAMES,
} from "./vbgramg";

describe("VB-G RAM-G helpers", () => {
  it("generates exact Purpose and Description strings", () => {
    expect(purposeForVbgramgType("Wage Bill")).toBe("VB-G RAM-G Wage Bill Payment");
    expect(purposeForVbgramgType("SSK Bill")).toBe("VB-G RAM-G SSK Bill Payment");
    expect(purposeForVbgramgType("Skilled Labour Bill")).toBe(
      "VB-G RAM-G Skilled Labour Bill Payment"
    );
    expect(purposeForVbgramgType("Materials Bill")).toBe("VB-G RAM-G Materials Bill Payment");
    expect(purposeForVbgramgType("Admin Bill")).toBe("VB-G RAM-G Admin Bill Payment");

    expect(
      descriptionForVbgramgBill("VB-G RAM-G Wage Bill Payment", "ASANNAGAR")
    ).toBe("VB-G RAM-G Wage Bill Payment of ASANNAGAR Gram Panchayat");
    expect(
      descriptionForVbgramgBill("VB-G RAM-G Admin Bill Payment", "Krishnagar-I BDO Office")
    ).toBe("VB-G RAM-G Admin Bill Payment of Krishnagar-I BDO Office");
  });

  it("sums FTO amounts and parses pasted currency strings cleanly", () => {
    expect(parsePastedNumber("₹ 1,500.50")).toBe(1500.5);
    expect(sumFtoAmounts([{ fto_no: "1", fto_amount: 100.1 }, { fto_no: "2", fto_amount: 200.2 }])).toBe(300.3);
    expect(VBGRAMG_BILL_TYPES).toHaveLength(5);
    expect(VBGRAMG_GP_NAMES).toContain("Krishnagar-I BDO Office");
    expect(VBGRAMG_GP_NAMES).toHaveLength(13);
    expect(supportsBillAndFileStatus("MGNREGA")).toBe(true);
    expect(supportsBillAndFileStatus("WBJIT_BILLS")).toBe(true);
    expect(supportsBillAndFileStatus("STANDARD")).toBe(false);
    expect(supportsBillAndFileStatus("EMD")).toBe(false);
    expect(supportsBillAndFileStatus("BENEFICIARY")).toBe(false);
  });

  it("matches bills by single or multiple FTO numbers cleanly", () => {
    const bills = [
      {
        bill_id: 10,
        bill_no: "01000542552",
        bill_type: "MGNREGA",
        sanction_order_no: "6950",
        hoa_accounting: "40-2505-02-101-011-00-31-02-V",
        purpose_text: "",
        gp_name: "RUIPUKUR",
        fto_numbers_csv: "2026121817062814370226",
        allotment_keys_csv: "",
      },
      {
        bill_id: 11,
        bill_no: "01000542328",
        bill_type: "MGNREGA",
        sanction_order_no: "6947",
        hoa_accounting: "40-2505-02-789-011-00-31-02-V",
        purpose_text: "",
        gp_name: "DEYPARA",
        fto_numbers_csv: "2026121817054414369706, 2026121817054714369746",
        allotment_keys_csv: "",
      },
    ];

    expect(
      billMatchesGlobalSearch(bills[0], "2026121817062814370226", true)
    ).toBe(true);
    expect(
      billMatchesGlobalSearch(
        bills[1],
        "2026121817062814370226\n2026121817054714369746",
        true
      )
    ).toBe(true);
    expect(billMatchesFtoTokens(bills[1].fto_numbers_csv, "14369746")).toBe(true);

    const matchRes = matchBillsByFtoNumbers(
      bills,
      "2026121817062814370226, 2026121817054714369746, 99999999"
    );
    expect(matchRes.matchedBillIds).toEqual([10, 11]);
    expect(matchRes.unmatchedTokens).toEqual(["99999999"]);
  });

  it("filters bills by combined bill_status and file_prep_status", () => {
    const subPending = {
      bill_type: "MGNREGA",
      bill_status: "Submitted",
      file_prep_status: "Pending",
    };
    const subSend = {
      bill_type: "WBJIT_BILLS",
      bill_status: "Submitted",
      file_prep_status: "Send Today",
    };
    const std = { bill_type: "STANDARD", bill_status: "", file_prep_status: "" };

    expect(billMatchesStatusFilters(subPending, "", "")).toBe(true);
    expect(billMatchesStatusFilters(std, "", "")).toBe(true);
    expect(billMatchesStatusFilters(subPending, "Submitted", "Pending")).toBe(true);
    expect(billMatchesStatusFilters(subSend, "Submitted", "Pending")).toBe(false);
    expect(billMatchesStatusFilters(subSend, "Submitted", "Send Today")).toBe(true);
    expect(billMatchesStatusFilters(subSend, "Submitted", "")).toBe(true);
    expect(billMatchesStatusFilters(subSend, "", "Send Today")).toBe(true);
    expect(billMatchesStatusFilters(std, "Prepared", "")).toBe(false);
  });

  it("computes FTO-wise deductions and nets cleanly for Material and Admin bills", () => {
    expect(isMaterialOrAdminVbgramg("Materials Bill")).toBe(true);
    expect(isMaterialOrAdminVbgramg("Admin Bill")).toBe(true);
    expect(isMaterialOrAdminVbgramg("Wage Bill")).toBe(false);
    expect(isMaterialOrAdminVbgramg("SSK Bill")).toBe(false);

    const ftos = [
      {
        fto_no: "FTO-1",
        fto_amount: 10000,
        it_deduction: 200,
        cess_deduction: 100,
        cgst_deduction: 50,
        sgst_deduction: 50,
        sd_deduction: 500,
      },
      {
        fto_no: "FTO-2",
        fto_amount: 5000,
        it_deduction: 100,
        cess_deduction: 0,
        cgst_deduction: 0,
        sgst_deduction: 0,
        sd_deduction: 0,
      },
    ];
    expect(computeFtoNetAmount(ftos[0])).toBe(9100);
    expect(computeFtoNetAmount(ftos[1])).toBe(4900);
    const summary = sumFtoDeductions(ftos);
    expect(summary).toEqual({
      it: 300,
      cess: 100,
      cgst: 50,
      sgst: 50,
      sd: 500,
      totalDed: 1000,
      totalGross: 15000,
      totalNet: 14000,
    });
  });
});
