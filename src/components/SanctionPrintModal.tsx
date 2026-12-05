import React from "react";
import { Printer, X, FileText } from "lucide-react";
import type { AppSettings, BillDetail } from "../types/wbifms";
import { formatINR } from "../utils/format";

interface SanctionPrintModalProps {
  bill: BillDetail;
  settings: AppSettings;
  onClose: () => void;
  onCompileTypst: (billNo: string) => void;
}

export const SanctionPrintModal: React.FC<SanctionPrintModalProps> = ({
  bill,
  settings,
  onClose,
  onCompileTypst,
}) => {
  const isEmd = bill.bill_type === "EMD";

  return (
    <div className="fixed inset-0 z-50 bg-slate-900/60 flex items-center justify-center p-4 overflow-y-auto">
      <div className="bg-slate-100 rounded-xl shadow-2xl max-w-4xl w-full max-h-[92vh] flex flex-col overflow-hidden">
        <div className="no-print px-5 py-3 bg-navy-900 text-white flex items-center justify-between">
          <span className="font-semibold text-sm">
            Sanction Order A4 Preview — {bill.bill_no} ({bill.bill_type})
          </span>
          <div className="flex items-center gap-2">
            <button
              onClick={() => onCompileTypst(bill.bill_no)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium bg-teal-600 hover:bg-teal-700 rounded-md"
            >
              <FileText className="w-3.5 h-3.5" />
              Compile Typst PDF
            </button>
            <button
              onClick={() => window.print()}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium bg-white text-navy-900 hover:bg-slate-100 rounded-md"
            >
              <Printer className="w-3.5 h-3.5" />
              Print / Save PDF
            </button>
            <button
              onClick={onClose}
              className="p-1.5 rounded-md hover:bg-white/10"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        <div className="p-6 overflow-y-auto flex justify-center">
          <div
            id="sanction-print-sheet"
            className="bg-white text-black w-[210mm] min-h-[275mm] p-10 shadow-md border border-slate-300 font-serif text-[13px] leading-relaxed"
          >
            <div className="text-center border-b-2 border-black pb-2">
              <div className="font-bold text-sm tracking-wide">
                GOVERNMENT OF WEST BENGAL
              </div>
              <div className="font-bold text-base uppercase">
                {settings.office_name}
              </div>
              <div className="text-xs">{settings.office_address}</div>
            </div>

            <div className="flex justify-between mt-3 text-xs">
              <div>
                <strong>Sanction Order No:</strong> {bill.sanction_order_no || "—"}
              </div>
              <div>
                <strong>Date:</strong> {bill.sanction_date || bill.bill_date}
              </div>
            </div>

            <h2 className="text-center font-bold underline tracking-wide my-4 text-sm">
              {isEmd
                ? "ORDER FOR REFUND OF EARNEST MONEY DEPOSIT (EMD)"
                : "SANCTION ORDER"}
            </h2>

            <p className="text-justify mb-4">
              {isEmd ? (
                <>
                  Sanction is hereby accorded by the undersigned for refund of Earnest Money
                  Deposit (EMD) amounting to <strong>{formatINR(bill.total_amount)}</strong> (
                  <strong>{bill.total_amount_words}</strong>) in favour of the contractor(s) /
                  agency(ies) listed below against the original GRN / Challan deposit(s) duly
                  verified with Treasury records
                  {bill.purpose_text ? ` towards ${bill.purpose_text}` : ""}.
                </>
              ) : (
                <>
                  Sanction is hereby accorded by the undersigned for drawal and disbursement of an
                  amount of <strong>{formatINR(bill.total_amount)}</strong> (
                  <strong>{bill.total_amount_words}</strong>) towards{" "}
                  <strong>
                    {bill.purpose_text ||
                      "official expenditure as per approved vouchers and office records"}
                  </strong>{" "}
                  in favour of the payee(s) / beneficiary(ies) detailed below during the Financial
                  Year <strong>{bill.financial_year}</strong>.
                </>
              )}
            </p>

            <div className="border border-slate-400 p-2.5 text-xs mb-4 space-y-1">
              <div>
                <strong>Head of Account:</strong> {bill.hoa_accounting}
                {bill.hoa_description ? ` — ${bill.hoa_description}` : ""}
              </div>
              <div>
                <strong>Bill No & Date:</strong> {bill.bill_no} dated {bill.bill_date}
              </div>
              <div>
                <strong>DDO Code / Treasury:</strong> {settings.ddo_code} /{" "}
                {settings.treasury_name}
              </div>
            </div>

            <div className="font-bold text-xs mb-1.5">
              1. Details of Payee / Beneficiary:
            </div>
            <table className="w-full border-collapse border border-black text-xs mb-2">
              <thead>
                <tr className="bg-slate-100">
                  <th className="border border-black px-2 py-1 w-10">Sl.</th>
                  <th className="border border-black px-2 py-1 text-left">
                    Name of Beneficiary / Payee
                  </th>
                  {isEmd && (
                    <>
                      <th className="border border-black px-2 py-1 text-left">GRN No.</th>
                      <th className="border border-black px-2 py-1 text-left">Challan No.</th>
                      <th className="border border-black px-2 py-1">Date</th>
                    </>
                  )}
                  <th className="border border-black px-2 py-1 text-right w-32">
                    Amount (₹)
                  </th>
                </tr>
              </thead>
              <tbody>
                {bill.beneficiaries.map((b, i) => (
                  <tr key={b.id}>
                    <td className="border border-black px-2 py-1 text-center">{i + 1}</td>
                    <td className="border border-black px-2 py-1">{b.beneficiary_name}</td>
                    {isEmd && (
                      <>
                        <td className="border border-black px-2 py-1 font-mono">
                          {b.grn_number || "—"}
                        </td>
                        <td className="border border-black px-2 py-1 font-mono">
                          {b.challan_no || "—"}
                        </td>
                        <td className="border border-black px-2 py-1 text-center">
                          {b.challan_date || "—"}
                        </td>
                      </>
                    )}
                    <td className="border border-black px-2 py-1 text-right font-mono">
                      {formatINR(b.amount)}
                    </td>
                  </tr>
                ))}
                <tr className="font-bold">
                  <td
                    colSpan={isEmd ? 5 : 2}
                    className="border border-black px-2 py-1 text-right"
                  >
                    TOTAL SANCTIONED AMOUNT
                  </td>
                  <td className="border border-black px-2 py-1 text-right font-mono">
                    {formatINR(bill.total_amount)}
                  </td>
                </tr>
              </tbody>
            </table>
            <div className="text-xs mb-4">
              <strong>In Words:</strong> {bill.total_amount_words}.
            </div>

            <div className="font-bold text-xs mb-1.5">
              2. Allotment / Sanction ID Charged:
            </div>
            <table className="w-full border-collapse border border-black text-xs mb-4">
              <thead>
                <tr className="bg-slate-100">
                  <th className="border border-black px-2 py-1 text-left">
                    WBIFMS Allotment ID
                  </th>
                  <th className="border border-black px-2 py-1 text-left">Memo / GO No.</th>
                  <th className="border border-black px-2 py-1">Allotment Date</th>
                  <th className="border border-black px-2 py-1 text-right">
                    Amount Charged
                  </th>
                </tr>
              </thead>
              <tbody>
                {bill.allotment_charges.map((a) => (
                  <tr key={a.id}>
                    <td className="border border-black px-2 py-1 font-mono">
                      {a.wbifms_allotment_id}
                    </td>
                    <td className="border border-black px-2 py-1">{a.memo_no || "—"}</td>
                    <td className="border border-black px-2 py-1 text-center">
                      {a.allotment_date || "—"}
                    </td>
                    <td className="border border-black px-2 py-1 text-right font-mono">
                      {formatINR(a.amount_charged)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>

            <div className="mt-14 break-inside-avoid">
              <div className="flex justify-end">
                <div className="text-center w-64 text-xs">
                  <div className="h-10" />
                  <div className="font-bold">{settings.ddo_designation}</div>
                  <div>{settings.office_name}</div>
                  <div>{settings.office_address}</div>
                </div>
              </div>

              <div className="flex justify-between mt-8 text-xs">
                <div>
                  <strong>Memo No:</strong> {bill.sanction_order_no || "—"} / 1(3)
                </div>
                <div>
                  <strong>Date:</strong> {bill.sanction_date || bill.bill_date}
                </div>
              </div>
              <div className="text-xs mt-2">
                <strong>Copy forwarded for information and necessary action to:</strong>
                <ol className="list-decimal ml-5 mt-1 space-y-0.5">
                  <li>The Treasury Officer, {settings.treasury_name}.</li>
                  <li>The Accounts Section / Cashier of this office.</li>
                  <li>Office Copy / Guard File.</li>
                </ol>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
