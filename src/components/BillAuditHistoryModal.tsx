import React, { useEffect, useState } from "react";
import { api } from "../api/client";
import type { BillAuditEvent, BillDetail } from "../types/wbifms";
import { formatINR } from "../utils/format";
import { supportsBillAndFileStatus } from "../utils/vbgramg";

interface BillAuditHistoryModalProps {
  billId: number;
  billNo: string;
  onClose: () => void;
  onNotify: (message: string, type?: "success" | "error" | "info") => void;
  onRestored: (bill: BillDetail) => void;
}

function Snapshot({ bill }: { bill: BillDetail | null }) {
  if (!bill) {
    return <p className="text-xs text-slate-400">No snapshot</p>;
  }
  return (
    <div className="space-y-1 text-xs text-slate-700">
      <p>
        <strong>{bill.bill_no}</strong> · {bill.financial_year} · {bill.bill_type}
        {bill.vbgramg_bill_type ? ` (${bill.vbgramg_bill_type})` : ""}
      </p>
      <p>
        Bill date: {bill.bill_date} · HOA: {bill.hoa_accounting}
        {bill.gp_name ? ` · GP: ${bill.gp_name}` : ""}
      </p>
      {supportsBillAndFileStatus(bill.bill_type) && (
        <p>
          Bill Status: <strong>{bill.bill_status || "Prepared"}</strong>
          {bill.bill_status_updated_at ? ` (changed ${bill.bill_status_updated_at})` : ""} ·{" "}
          File Prep: <strong>{bill.file_prep_status || "Pending"}</strong>
          {bill.file_prep_status_updated_at ? ` (changed ${bill.file_prep_status_updated_at})` : ""}
        </p>
      )}
      <p>Gross: {formatINR(bill.total_amount)} · Net: {formatINR(bill.net_amount)}</p>
      <p>
        Deductions: IT {formatINR(bill.it_deduction)}, CESS {formatINR(bill.cess_deduction)},
        CGST {formatINR(bill.cgst_deduction)}, SGST {formatINR(bill.sgst_deduction)},
        SD {formatINR(bill.sd_deduction)}
      </p>
      {bill.ftos && bill.ftos.length > 0 && (
        <p className="font-mono text-[11px] text-emerald-800">
          FTOs ({bill.ftos.length}): {bill.ftos.map((f) => `${f.fto_no} (${formatINR(f.fto_amount)})`).join(", ")}
        </p>
      )}
      <ul className="max-h-24 overflow-y-auto list-disc pl-4">
        {bill.beneficiaries.map((item, index) => (
          <li key={`${item.id}-${index}`}>{item.beneficiary_name}: {formatINR(item.amount)}</li>
        ))}
      </ul>
    </div>
  );
}

export const BillAuditHistoryModal: React.FC<BillAuditHistoryModalProps> = ({
  billId,
  billNo,
  onClose,
  onNotify,
  onRestored,
}) => {
  const [events, setEvents] = useState<BillAuditEvent[]>([]);
  const [loading, setLoading] = useState(true);
  const [busyEvent, setBusyEvent] = useState<number | null>(null);

  const loadHistory = async () => {
    setLoading(true);
    try {
      setEvents(await api.getBillAuditHistory(billId));
    } catch (error) {
      onNotify(`Failed loading bill history: ${String(error)}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadHistory();
  }, [billId]);

  const undo = async (event: BillAuditEvent) => {
    if (!window.confirm(`Restore bill ${billNo} to the values before this change?`)) return;
    setBusyEvent(event.id);
    try {
      const restored = await api.undoBillAuditEvent(billId, event.id);
      onRestored(restored);
      onNotify(`Restored bill '${restored.bill_no}' to its previous values.`, "success");
      await loadHistory();
    } catch (error) {
      onNotify(`Could not restore bill change: ${String(error)}`, "error");
    } finally {
      setBusyEvent(null);
    }
  };

  return (
    <div className="fixed inset-0 z-[60] overflow-y-auto bg-slate-950/60 p-4" role="dialog" aria-modal="true" aria-label="Bill change history">
      <div className="mx-auto my-6 max-w-5xl rounded-xl bg-white shadow-2xl">
        <div className="flex items-center justify-between border-b px-5 py-4">
          <div>
            <h2 className="font-bold text-navy-900">Bill Change History</h2>
            <p className="text-xs text-slate-500">{billNo}</p>
          </div>
          <button type="button" onClick={onClose} className="text-sm text-slate-600 hover:text-slate-900">Close</button>
        </div>
        <div className="space-y-4 p-5">
          {loading && <p className="text-sm text-slate-500">Loading history…</p>}
          {!loading && events.length === 0 && (
            <p className="text-sm text-slate-500">No recorded changes for this bill.</p>
          )}
          {events.map((event) => {
            const typeArchived = event.action === "bill_type_deactivation_reassigned";
            return (
            <article key={event.id} className="rounded-lg border border-slate-200 p-4">
              <div className="mb-3 flex flex-wrap items-start justify-between gap-2">
                <div>
                  <p className="text-sm font-semibold text-slate-800">
                    {event.action.replace(/_/g, " ")}
                    {event.undone_at && <span className="ml-2 text-xs font-normal text-amber-700">Undone</span>}
                  </p>
                  <p className="text-xs text-slate-500">{event.created_at} · {event.actor}</p>
                  {typeArchived && (
                    <p className="mt-1 text-xs text-amber-800">
                      This change archived the bill type. Create a new type with a new code to use it again.
                    </p>
                  )}
                </div>
                <button
                  type="button"
                  disabled={typeArchived || Boolean(event.undone_at) || !event.before || !event.after || busyEvent !== null}
                  onClick={() => void undo(event)}
                  className="rounded border border-amber-300 px-3 py-1.5 text-xs font-medium text-amber-800 hover:bg-amber-50 disabled:opacity-40"
                >
                  {busyEvent === event.id
                    ? "Restoring…"
                    : typeArchived
                    ? "Archived type"
                    : "Restore previous values"}
                </button>
              </div>
              <div className="grid gap-3 md:grid-cols-2">
                <section className="rounded bg-slate-50 p-3">
                  <h3 className="mb-2 text-xs font-semibold uppercase text-slate-500">Before</h3>
                  <Snapshot bill={event.before} />
                </section>
                <section className="rounded bg-slate-50 p-3">
                  <h3 className="mb-2 text-xs font-semibold uppercase text-slate-500">After</h3>
                  <Snapshot bill={event.after} />
                </section>
              </div>
            </article>
          );
          })}
        </div>
      </div>
    </div>
  );
};
