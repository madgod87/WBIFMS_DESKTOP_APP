import React, { useEffect, useMemo, useState } from "react";
import { Printer, X, FileText, Download } from "lucide-react";
import { api } from "../api/client";
import type { AppSettings, BeneficiaryRow, BillDetail, BillTypeConfig } from "../types/wbifms";
import {
  formatDateDDMMYYYY,
  formatINRCompact,
  rupeesToWordsClient,
} from "../utils/format";
import { computeFtoNetAmount, isMaterialOrAdminVbgramg } from "../utils/vbgramg";
import { isAndroidDevice, isAndroidNativeBridge, printHtmlOnAndroid } from "../utils/tauri";

interface SanctionPrintModalProps {
  bills: BillDetail[];
  settings: AppSettings;
  onClose: () => void;
  onCompileTypst: (billId: number) => void;
}

interface PageChunk {
  rows: { item: BeneficiaryRow; slNo: number }[];
  isFirst: boolean;
  isLast: boolean;
  onlyFooter?: boolean;
}

function estimateRowLines(b: BeneficiaryRow, isEmd: boolean): number {
  if (isEmd) {
    const nameLines = Math.max(1, Math.ceil((b.beneficiary_name || "").length / 22));
    const grnLines = Math.max(1, Math.ceil((b.grn_number || "").length / 18));
    return Math.max(nameLines, grnLines);
  }
  return Math.max(1, Math.ceil((b.beneficiary_name || "").length / 56));
}

function paginateBeneficiaries(
  rows: BeneficiaryRow[],
  isEmd: boolean,
  hasPurposeLine: boolean,
  hasDeductions: boolean
): PageChunk[] {
  const firstPageCap = hasPurposeLine ? 20 : 22;
  const nextPageCap = 31;
  const footerLines = hasDeductions ? 14 : 7;

  const pages: PageChunk[] = [];
  let current: { item: BeneficiaryRow; slNo: number }[] = [];
  let usedLines = 0;
  let cap = firstPageCap;

  for (let i = 0; i < rows.length; i++) {
    const b = rows[i];
    const w = estimateRowLines(b, isEmd);
    if (current.length > 0 && usedLines + w > cap) {
      pages.push({
        rows: current,
        isFirst: pages.length === 0,
        isLast: false,
      });
      current = [];
      usedLines = 0;
      cap = nextPageCap;
    }
    current.push({ item: b, slNo: i + 1 });
    usedLines += w;
  }

  // Check whether TOTAL + Words + Signature fit on the last page
  if (current.length > 0 && usedLines + footerLines > cap) {
    pages.push({
      rows: current,
      isFirst: pages.length === 0,
      isLast: false,
    });
    pages.push({
      rows: [],
      isFirst: false,
      isLast: true,
      onlyFooter: true,
    });
  } else {
    pages.push({
      rows: current,
      isFirst: pages.length === 0,
      isLast: true,
    });
  }

  return pages;
}

function buildSelfContainedPrintHtml(container: Element): string {
  const clone = container.cloneNode(true) as HTMLElement;
  clone.querySelectorAll(".no-print").forEach((el) => el.remove());

  const origImgs = Array.from(container.querySelectorAll("img"));
  const cloneImgs = Array.from(clone.querySelectorAll("img"));
  origImgs.forEach((origImg, idx) => {
    const cloneImg = cloneImgs[idx];
    if (!cloneImg || !origImg.complete || origImg.naturalWidth === 0) return;
    try {
      const canvas = document.createElement("canvas");
      canvas.width = origImg.naturalWidth;
      canvas.height = origImg.naturalHeight;
      const ctx = canvas.getContext("2d");
      if (ctx) {
        ctx.drawImage(origImg, 0, 0);
        cloneImg.setAttribute("src", canvas.toDataURL("image/png"));
      }
    } catch {
      // Leave original src if canvas export is unavailable.
    }
  });

  const inlinedCssParts: string[] = [];
  for (const sheet of Array.from(document.styleSheets)) {
    try {
      for (const rule of Array.from(sheet.cssRules)) {
        inlinedCssParts.push(rule.cssText);
      }
    } catch {
      // Ignore stylesheets that disallow rule inspection.
    }
  }
  const fallbackPrintCss = `
    @page { size: A4 portrait; margin: 0; }
    * { box-sizing: border-box; }
    html, body { background: #fff !important; color: #000 !important; margin: 0 !important; padding: 0 !important; width: auto !important; height: auto !important; overflow: visible !important; }
    .no-print { display: none !important; }
    .print-modal-scroll { position: static !important; display: block !important; width: 100% !important; height: auto !important; overflow: visible !important; padding: 0 !important; margin: 0 !important; background: #fff !important; }
    .a4-sheet { width: 210mm !important; min-height: 296mm !important; height: auto !important; margin: 0 !important; padding: 15mm 16mm 16mm 16mm !important; box-shadow: none !important; border: none !important; background: #fff !important; display: flex !important; flex-direction: column !important; break-inside: avoid; }
    .a4-sheet-break { break-after: page; page-break-after: always; }
    .sheet-footer { margin-top: auto !important; padding-top: 6px !important; border-top: 1px solid #000 !important; display: flex !important; align-items: center !important; justify-content: space-between !important; font-family: sans-serif !important; font-size: 10px !important; }
    .sheet-footer-logo { height: 14px !important; width: auto !important; object-fit: contain !important; display: block !important; }
  `;
  return `<!doctype html><html><head><meta charset="utf-8"><meta name="color-scheme" content="light"><style>${inlinedCssParts.join("\n")}\n${fallbackPrintCss}</style></head><body><div class="print-modal-scroll">${clone.innerHTML}</div></body></html>`;
}

export const SanctionPrintModal: React.FC<SanctionPrintModalProps> = ({
  bills,
  settings,
  onClose,
  onCompileTypst,
}) => {
  const [emblemBroken, setEmblemBroken] = useState(false);
  const [viewMode, setViewMode] = useState<"loading" | "pdf" | "html">("loading");
  const [pdfStamp, setPdfStamp] = useState(Date.now());
  const [batchPdfUrl, setBatchPdfUrl] = useState<string | null>(null);
  const [billTypes, setBillTypes] = useState<BillTypeConfig[]>([]);

  const isBatch = bills.length > 1;
  const isAndroid = isAndroidDevice();
  const hasNativePrint = isAndroidNativeBridge();
  const firstBill = bills[0];
  const billIds = useMemo(() => bills.map((b) => b.bill_id), [bills]);
  const hasCustomTypstTemplate = bills.some((bill) =>
    billTypes.find((type) => type.code === bill.bill_type)?.template_source.trim()
  );

  useEffect(() => {
    api.listBillTypes().then(setBillTypes).catch(() => {});
  }, []);

  useEffect(() => {
    let cancelled = false;
    let createdUrl: string | null = null;
    setViewMode("loading");
    setBatchPdfUrl(null);

    // Android WebView cannot render inline PDFs inside <iframe>; show crisp HTML A4 pages instead.
    if (isAndroid) {
      setViewMode("html");
      return;
    }

    if (bills.length === 1) {
      api
        .generateSanctionPdf(firstBill.bill_id)
        .then((res) => {
          if (cancelled) return;
          if (res.typst_used) {
            setPdfStamp(Date.now());
            setViewMode("pdf");
          } else {
            setViewMode("html");
          }
        })
        .catch(() => {
          if (!cancelled) setViewMode("html");
        });
    } else if (bills.length > 1) {
      api
        .fetchBatchSanctionPdfBlob(billIds)
        .then((blob) => {
          if (cancelled) return;
          createdUrl = URL.createObjectURL(blob);
          setBatchPdfUrl(createdUrl);
          setViewMode("pdf");
        })
        .catch(() => {
          if (!cancelled) setViewMode("html");
        });
    }

    return () => {
      cancelled = true;
      if (createdUrl) {
        URL.revokeObjectURL(createdUrl);
      }
    };
  }, [billIds, bills.length, firstBill?.bill_id, isAndroid]);

  const billRenderModels = useMemo(
    () =>
      bills.map((b) => {
        const mode = billTypes.find((type) => type.code === b.bill_type)?.entry_mode ?? "STANDARD";
        const isEmd = mode === "EMD";
        const isBeneficiary = mode === "BENEFICIARY";
        const isVbgramg =
          b.bill_type === "MGNREGA" || b.bill_type === "VBGRAMG";
        const allowFtoDedCols =
          isVbgramg && isMaterialOrAdminVbgramg(b.vbgramg_bill_type);
        const ftos = b.ftos || [];
        const ftoTotals = ftos.reduce(
          (acc, f) => ({
            gross: acc.gross + (Number(f.fto_amount) || 0),
            it: acc.it + (Number(f.it_deduction) || 0),
            cess: acc.cess + (Number(f.cess_deduction) || 0),
            cgst: acc.cgst + (Number(f.cgst_deduction) || 0),
            sgst: acc.sgst + (Number(f.sgst_deduction) || 0),
            sd: acc.sd + (Number(f.sd_deduction) || 0),
            net: acc.net + computeFtoNetAmount(f),
          }),
          { gross: 0, it: 0, cess: 0, cgst: 0, sgst: 0, sd: 0, net: 0 }
        );
        const showFtoIt = allowFtoDedCols && ftoTotals.it > 0.004;
        const showFtoCess = allowFtoDedCols && ftoTotals.cess > 0.004;
        const showFtoCgst = allowFtoDedCols && ftoTotals.cgst > 0.004;
        const showFtoSgst = allowFtoDedCols && ftoTotals.sgst > 0.004;
        const showFtoSd = allowFtoDedCols && ftoTotals.sd > 0.004;
        const showFtoDeductions =
          showFtoIt || showFtoCess || showFtoCgst || showFtoSgst || showFtoSd;

        const deductions = [
          { label: "Income Tax (IT)", amount: b.it_deduction },
          { label: "CESS", amount: b.cess_deduction },
          { label: "CGST", amount: b.cgst_deduction },
          { label: "SGST", amount: b.sgst_deduction },
          { label: "Security Deposit (SD)", amount: b.sd_deduction },
        ].filter((deduction) => deduction.amount > 0);
        const hasDeductions = deductions.length > 0;
        const totalCompact = formatINRCompact(b.total_amount);
        const agencies = new Set(
          b.beneficiaries
            .map((row) => row.beneficiary_name.trim().toUpperCase())
            .filter(Boolean)
        );
        const emdPurposeLine = b.purpose_text.trim()
          ? b.purpose_text.trim()
          : `Release of Earnest Money of ${b.beneficiaries.length} challans in favour of ${Math.max(
              1,
              agencies.size
            )} nos agencies`;
        const hasPurposeLine =
          isEmd || (!isEmd && !isBeneficiary && b.purpose_text.trim() !== "");
        const pages = paginateBeneficiaries(
          b.beneficiaries,
          isEmd,
          hasPurposeLine,
          hasDeductions || ftos.length > 0
        );
        return {
          bill: b,
          isEmd,
          isBeneficiary,
          isVbgramg,
          ftos,
          ftoTotals,
          showFtoIt,
          showFtoCess,
          showFtoCgst,
          showFtoSgst,
          showFtoSd,
          showFtoDeductions,
          deductions,
          hasDeductions,
          totalCompact,
          emdPurposeLine,
          pages,
        };
      }),
    [bills, billTypes]
  );

  const totalHtmlPages = useMemo(
    () => billRenderModels.reduce((acc, m) => acc + m.pages.length, 0),
    [billRenderModels]
  );

  const inlinePdfUrl = isBatch
    ? batchPdfUrl || ""
    : `/api/bills/sanction-pdf?bill_id=${encodeURIComponent(
        firstBill.bill_id
      )}&inline=1&t=${pdfStamp}`;

  return (
    <div className="print-modal-root fixed inset-0 z-50 bg-slate-900/60 flex items-center justify-center p-1 sm:p-4">
      <div className="print-modal-card bg-slate-200 rounded-xl shadow-2xl max-w-5xl w-full h-[96dvh] sm:h-[92vh] flex flex-col overflow-hidden">
        <div className="no-print px-5 py-3 bg-navy-900 text-white flex flex-wrap items-center justify-between gap-2 shrink-0">
          <span className="font-semibold text-sm">
            {isBatch
              ? `Batch Sanction Orders A4 Preview — ${bills.length} Bill(s)`
              : `Sanction Order A4 Preview — ${firstBill.bill_no} (${firstBill.bill_type})`}
          </span>
          <div className="flex flex-wrap items-center gap-2">
            {viewMode !== "loading" && !isAndroid && (
              <div className="inline-flex rounded-md bg-navy-950 p-0.5 border border-white/15">
                <button
                  type="button"
                  onClick={() => setViewMode("pdf")}
                  className={`px-2.5 py-1 text-xs rounded ${
                    viewMode === "pdf"
                      ? "bg-teal-600 text-white font-medium"
                      : "text-slate-300 hover:text-white"
                  }`}
                >
                  A4 PDF View
                </button>
                <button
                  type="button"
                  onClick={() => setViewMode("html")}
                  className={`px-2.5 py-1 text-xs rounded ${
                    viewMode === "html"
                      ? "bg-teal-600 text-white font-medium"
                      : "text-slate-300 hover:text-white"
                  }`}
                >
                  HTML Pages ({totalHtmlPages})
                </button>
              </div>
            )}
            {isAndroid && viewMode !== "loading" && (
              <button
                type="button"
                onClick={() => {
                  if (isBatch) {
                    void api.downloadBatchSanctionPdf(billIds);
                  } else {
                    onCompileTypst(firstBill.bill_id);
                  }
                }}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium bg-emerald-600 hover:bg-emerald-700 rounded-md"
              >
                <Download className="w-3.5 h-3.5" />
                {isBatch ? `Download PDF (${bills.length})` : "Download PDF"}
              </button>
            )}
            <button
              onClick={() => {
                if (viewMode === "html") {
                  if (hasNativePrint) {
                    const container = document.querySelector(".print-modal-scroll");
                    if (container) {
                      const docHtml = buildSelfContainedPrintHtml(container);
                      const jobTitle = isBatch
                        ? `Sanction_Orders_Batch_${bills.length}`
                        : `Sanction_Order_${firstBill.bill_no}`;
                      if (printHtmlOnAndroid(docHtml, jobTitle)) {
                        return;
                      }
                    }
                  }
                  window.print();
                } else if (isBatch) {
                  void api.downloadBatchSanctionPdf(billIds);
                } else if (!isBatch) {
                  onCompileTypst(firstBill.bill_id);
                }
              }}
              disabled={viewMode === "loading" || (!isAndroid && isBatch && viewMode === "pdf" && !batchPdfUrl)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium bg-teal-600 hover:bg-teal-700 rounded-md disabled:opacity-50"
            >
              {viewMode === "html" ? (
                <Printer className="w-3.5 h-3.5" />
              ) : (
                <Download className="w-3.5 h-3.5" />
              )}
              {viewMode === "html"
                ? "Print / Save PDF"
                : isBatch
                ? `Download Combined PDF (${bills.length})`
                : "Download PDF"}
            </button>
            <button
              onClick={onClose}
              aria-label="Close preview"
              className="p-1.5 rounded-md hover:bg-white/10"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {viewMode === "loading" && (
          <div className="flex-1 flex items-center justify-center text-sm text-slate-600 bg-slate-100">
            <FileText className="w-4 h-4 mr-2 animate-pulse text-teal-600" />
            {isBatch
              ? `Generating combined A4 PDF for ${bills.length} Sanction Orders...`
              : "Generating paginated A4 Sanction Order PDF..."}
          </div>
        )}

        {viewMode === "pdf" && (
          <div className="flex-1 bg-slate-700 p-2 overflow-hidden">
            <iframe
              title={
                isBatch
                  ? `Batch Sanction Orders (${bills.length})`
                  : `Sanction Order ${firstBill.bill_no}`
              }
              src={inlinePdfUrl}
              className="w-full h-full rounded bg-white border-0"
            />
          </div>
        )}

        {viewMode === "html" && (
          <div className="print-modal-scroll flex-1 p-2 sm:p-6 overflow-auto block space-y-6">
            {hasCustomTypstTemplate && (
              <div className="no-print mx-auto max-w-[210mm] rounded-lg border border-amber-300 bg-amber-50 p-3 text-xs text-amber-950">
                <strong>Custom Typst template not applied.</strong>{" "}
                This browser print preview uses the built-in HTML layout. Configure the
                Typst executable in Settings to render the assigned .typ template.
              </div>
            )}
            {billRenderModels.map((model, billIdx) => {
              const {
                bill,
                isEmd,
                isBeneficiary,
                isVbgramg,
                ftos,
                ftoTotals,
                showFtoIt,
                showFtoCess,
                showFtoCgst,
                showFtoSgst,
                showFtoSd,
                showFtoDeductions,
                deductions,
                hasDeductions,
                totalCompact,
                emdPurposeLine,
                pages,
              } = model;
              const isLastBill = billIdx === billRenderModels.length - 1;
              return pages.map((page, pageIdx) => {
                const isAbsoluteLast = isLastBill && page.isLast;
                return (
                  <div key={`${bill.bill_no}-${pageIdx}`} className="block">
                    <div className="no-print text-center text-[11px] font-medium text-slate-600 mb-1.5">
                      {isBatch ? `Bill ${bill.bill_no} — ` : ""}Page {pageIdx + 1} of{" "}
                      {pages.length}
                    </div>
                    <div
                      className={`a4-sheet relative flex flex-col mx-auto bg-white text-black font-medium w-[210mm] min-h-[296mm] px-[16mm] py-[15mm] shadow-md border border-slate-300 font-serif text-[13.5px] leading-[1.45] ${
                        !isAbsoluteLast ? "a4-sheet-break" : ""
                      }`}
                    >
                      <div className="flex-1">
                  {page.isFirst && (
                    <>
                      {/* Header: Top-left Bill No + Centered Emblem & Office */}
                      <div className="relative pb-2 border-b border-black">
                        <div className="sm:absolute sm:left-0 sm:top-0 max-w-[145pt] text-[11px] leading-snug mb-2 sm:mb-0">
                          Bill Number: {bill.bill_no}
                        </div>
                        <div className="text-center leading-snug">
                          {!emblemBroken && (
                            <img
                              src={`/api/settings/emblem?t=${encodeURIComponent(
                                settings.emblem_path || "default"
                              )}`}
                              alt="State Emblem"
                              onError={() => setEmblemBroken(true)}
                              className="h-11 mx-auto mb-1 object-contain"
                            />
                          )}
                          <div className="font-bold">Government of West Bengal</div>
                          <div>{settings.office_name}</div>
                          <div>{settings.office_address}</div>
                          {settings.office_email && (
                            <div>Email-id: {settings.office_email}</div>
                          )}
                        </div>
                      </div>

                      {/* Memo & Date */}
                      <div className="flex justify-between mt-1.5 text-[13px]">
                        <div>Memo No.: {bill.sanction_order_no || "—"}</div>
                        <div>Date: {formatDateDDMMYYYY(bill.sanction_date || bill.bill_date)}</div>
                      </div>

                      {/* To Block */}
                      <div className="mt-4 leading-snug">
                        <div>To,</div>
                        <div>The Treasury Officer</div>
                        <div>{settings.treasury_name}</div>
                        {settings.treasury_address && (
                          <div>{settings.treasury_address}</div>
                        )}
                      </div>

                      {/* Subject */}
                      <h2 className="text-center font-bold underline my-3 text-[14px]">
                        {bill.bill_type === "MGNREGA" || bill.bill_type === "VBGRAMG"
                          ? "Subject: SANCTION ORDER OF VB-G RAM-G."
                          : isBeneficiary
                          ? "Subject: SANCTION ORDER FOR PBA BENEFICIARY PAYMENT."
                          : "Subject: SANCTION ORDER."}
                      </h2>

                      {/* Opening Paragraph */}
                      <p className="text-justify indent-8 mb-3">
                        {isBeneficiary ? (
                          <>
                            Sanction of {totalCompact} ({bill.total_amount_words}) is given for
                            the purpose of {bill.purpose_text || "beneficiary disbursement"} in
                            favour of {bill.beneficiaries.length}nos beneficiaries from the Head
                            of Account {bill.hoa_accounting}.
                          </>
                        ) : (
                          <>
                            Sanction of {totalCompact} ({bill.total_amount_words}) is given for
                            the purpose as mentioned below from the Head of Account{" "}
                            {bill.hoa_accounting}.
                          </>
                        )}
                      </p>

                      {isEmd && <div className="mb-2.5">Purpose: {emdPurposeLine}</div>}
                      {!isEmd && !isBeneficiary && bill.purpose_text.trim() !== "" && (
                        <div className="mb-2.5">Purpose: {bill.purpose_text}</div>
                      )}
                    </>
                  )}

                  {!page.onlyFooter && (
                    <table className="w-full border-collapse border border-black text-[12px] mb-2">
                      <colgroup>
                        <col className="w-12" />
                        {isEmd ? (
                          <>
                            <col />
                            <col className="w-24" />
                            <col className="w-24" />
                            <col className="w-44" />
                          </>
                        ) : (
                          <col />
                        )}
                        <col className="w-28" />
                      </colgroup>
                      <thead>
                        <tr className="border border-black">
                          <th className="border border-black py-1.5 px-2 text-right font-bold w-16 whitespace-nowrap">
                            SL. NO
                          </th>
                          {isEmd ? (
                            <>
                              <th className="border border-black py-1.5 px-2 text-left font-bold">
                                AGENCY NAME
                              </th>
                              <th className="border border-black py-1.5 px-2 text-left font-bold whitespace-nowrap">
                                CHALLAN NO
                              </th>
                              <th className="border border-black py-1.5 px-2 text-center font-bold whitespace-nowrap">
                                CHALLAN DATE
                              </th>
                              <th className="border border-black py-1.5 px-2 text-left font-bold whitespace-nowrap">
                                GRN NUMBER
                              </th>
                            </>
                          ) : (
                            <th className="border border-black py-1.5 px-2 text-left font-bold">
                              DESCRIPTION
                            </th>
                          )}
                          <th className="border border-black py-1.5 px-2 text-right font-bold w-28">
                            AMOUNT
                          </th>
                        </tr>
                      </thead>
                      <tbody>
                        {page.rows.map(({ item: b, slNo }) => (
                          <tr key={b.id} className="align-top">
                            <td className="border border-black py-1 px-2 text-right w-16">{slNo}</td>
                            <td className="border border-black py-1 px-2">{b.beneficiary_name}</td>
                            {isEmd && (
                              <>
                                <td className="border border-black py-1 px-2">{b.challan_no || "—"}</td>
                                <td className="border border-black py-1 px-2 text-center whitespace-nowrap">
                                  {b.challan_date ? formatDateDDMMYYYY(b.challan_date) : "—"}
                                </td>
                                <td className="border border-black py-1 px-2 text-[11px] whitespace-nowrap">
                                  {b.grn_number || "—"}
                                </td>
                              </>
                            )}
                            <td className="border border-black py-1 px-2 text-right whitespace-nowrap w-28">
                              {formatINRCompact(b.amount)}
                            </td>
                          </tr>
                        ))}
                        {page.isLast && (
                          <tr className="font-bold">
                            <td className="border border-black py-1.5 px-2"></td>
                            <td className="border border-black py-1.5 px-2 pl-8 font-bold">TOTAL</td>
                            {isEmd && (
                              <>
                                <td className="border border-black"></td>
                                <td className="border border-black"></td>
                                <td className="border border-black"></td>
                              </>
                            )}
                            <td className="border border-black py-1.5 px-2 text-right whitespace-nowrap font-bold">
                              {totalCompact}
                            </td>
                          </tr>
                        )}
                      </tbody>
                    </table>
                  )}

                  {page.isLast && (
                    <>
                      {page.onlyFooter && (
                        <div className="flex justify-between font-bold text-[12.5px] py-1.5 px-2 mb-2">
                          <span className="pl-16">TOTAL</span>
                          <span>{totalCompact}</span>
                        </div>
                      )}
                      {isVbgramg && ftos.length > 0 && (
                        <table
                          className={`w-full border-collapse border border-black my-2 ${
                            showFtoDeductions ? "text-[10.5px]" : "text-[12px]"
                          }`}
                        >
                          <thead>
                            <tr>
                              <th className="border border-black py-1 px-1.5 text-right font-bold w-12">SL NO.</th>
                              <th className="border border-black py-1 px-1.5 text-left font-bold">FTO NO.</th>
                              <th className="border border-black py-1 px-1.5 text-right font-bold">
                                {showFtoDeductions ? "GROSS" : "FTO AMOUNT"}
                              </th>
                              {showFtoIt && <th className="border border-black py-1 px-1.5 text-right font-bold">IT</th>}
                              {showFtoCess && <th className="border border-black py-1 px-1.5 text-right font-bold">CESS</th>}
                              {showFtoCgst && <th className="border border-black py-1 px-1.5 text-right font-bold">CGST</th>}
                              {showFtoSgst && <th className="border border-black py-1 px-1.5 text-right font-bold">SGST</th>}
                              {showFtoSd && <th className="border border-black py-1 px-1.5 text-right font-bold">SD</th>}
                              {showFtoDeductions && (
                                <th className="border border-black py-1 px-1.5 text-right font-bold">NET AMOUNT</th>
                              )}
                            </tr>
                          </thead>
                          <tbody>
                            {ftos.map((f, fIdx) => (
                              <tr key={`${f.fto_no}-${fIdx}`}>
                                <td className="border border-black py-1 px-1.5 text-right">{fIdx + 1}</td>
                                <td className="border border-black py-1 px-1.5 font-mono">{f.fto_no}</td>
                                <td className="border border-black py-1 px-1.5 text-right whitespace-nowrap">
                                  {formatINRCompact(f.fto_amount)}
                                </td>
                                {showFtoIt && (
                                  <td className="border border-black py-1 px-1.5 text-right whitespace-nowrap">
                                    {formatINRCompact(f.it_deduction || 0)}
                                  </td>
                                )}
                                {showFtoCess && (
                                  <td className="border border-black py-1 px-1.5 text-right whitespace-nowrap">
                                    {formatINRCompact(f.cess_deduction || 0)}
                                  </td>
                                )}
                                {showFtoCgst && (
                                  <td className="border border-black py-1 px-1.5 text-right whitespace-nowrap">
                                    {formatINRCompact(f.cgst_deduction || 0)}
                                  </td>
                                )}
                                {showFtoSgst && (
                                  <td className="border border-black py-1 px-1.5 text-right whitespace-nowrap">
                                    {formatINRCompact(f.sgst_deduction || 0)}
                                  </td>
                                )}
                                {showFtoSd && (
                                  <td className="border border-black py-1 px-1.5 text-right whitespace-nowrap">
                                    {formatINRCompact(f.sd_deduction || 0)}
                                  </td>
                                )}
                                {showFtoDeductions && (
                                  <td className="border border-black py-1 px-1.5 text-right whitespace-nowrap">
                                    {formatINRCompact(computeFtoNetAmount(f))}
                                  </td>
                                )}
                              </tr>
                            ))}
                            <tr className="font-bold">
                              <td className="border border-black py-1 px-1.5"></td>
                              <td className="border border-black py-1 px-1.5 font-bold">TOTAL</td>
                              <td className="border border-black py-1 px-1.5 text-right whitespace-nowrap font-bold">
                                {formatINRCompact(ftoTotals.gross)}
                              </td>
                              {showFtoIt && (
                                <td className="border border-black py-1 px-1.5 text-right whitespace-nowrap font-bold">
                                  {formatINRCompact(ftoTotals.it)}
                                </td>
                              )}
                              {showFtoCess && (
                                <td className="border border-black py-1 px-1.5 text-right whitespace-nowrap font-bold">
                                  {formatINRCompact(ftoTotals.cess)}
                                </td>
                              )}
                              {showFtoCgst && (
                                <td className="border border-black py-1 px-1.5 text-right whitespace-nowrap font-bold">
                                  {formatINRCompact(ftoTotals.cgst)}
                                </td>
                              )}
                              {showFtoSgst && (
                                <td className="border border-black py-1 px-1.5 text-right whitespace-nowrap font-bold">
                                  {formatINRCompact(ftoTotals.sgst)}
                                </td>
                              )}
                              {showFtoSd && (
                                <td className="border border-black py-1 px-1.5 text-right whitespace-nowrap font-bold">
                                  {formatINRCompact(ftoTotals.sd)}
                                </td>
                              )}
                              {showFtoDeductions && (
                                <td className="border border-black py-1 px-1.5 text-right whitespace-nowrap font-bold">
                                  {formatINRCompact(ftoTotals.net)}
                                </td>
                              )}
                            </tr>
                          </tbody>
                        </table>
                      )}
                      {hasDeductions && !showFtoDeductions && (
                        <div className="ml-auto mb-3 w-72 text-[11px]">
                          {deductions.map((deduction) => (
                            <div key={deduction.label} className="flex justify-between">
                              <span>{deduction.label}</span>
                              <span>{formatINRCompact(deduction.amount)}</span>
                            </div>
                          ))}
                          <div className="flex justify-between border-t border-black pt-1 font-bold"><span>Net Payable</span><span>{formatINRCompact(bill.net_amount)}</span></div>
                        </div>
                      )}
                      <div className="mb-8">
                        {hasDeductions ? (
                          <>
                            <div>Net Amount: {rupeesToWordsClient(bill.net_amount)}</div>
                            <div>Gross Amount: {bill.total_amount_words}</div>
                          </>
                        ) : (
                          bill.total_amount_words
                        )}
                      </div>

                      {/* Signature Block */}
                      <div className="mt-12 flex justify-end">
                        <div className="text-center w-64 font-bold leading-snug">
                          <div>{settings.ddo_designation}</div>
                          <div>{settings.signature_office_name || settings.office_name}</div>
                        </div>
                      </div>
                    </>
                  )}
                      </div>
                      <div className="sheet-footer pt-2 mt-4 border-t border-black flex items-center justify-between text-[10.5px] font-sans">
                        <img
                          src="/sm-logo.png"
                          alt="Logo"
                          className="sheet-footer-logo h-[14px] w-auto object-contain"
                        />
                        <span>Page {pageIdx + 1} of {pages.length}</span>
                      </div>
                </div>
              </div>
                );
              });
            })}
          </div>
        )}
      </div>
    </div>
  );
};
