import React, { useEffect, useState } from "react";
import { History, X } from "lucide-react";

interface AllotmentAuditEvent {
  id: number;
  allotment_key: string;
  wbifms_allotment_id: string;
  action: string;
  summary: string;
  actor: string;
  before_json?: string | null;
  after_json?: string | null;
  created_at: string;
}

export const AllotmentAuditHistoryModal: React.FC<{
  allotmentKey: string;
  allotmentId: string;
  onClose: () => void;
}> = ({ allotmentKey, allotmentId, onClose }) => {
  const [events, setEvents] = useState<AllotmentAuditEvent[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    setLoading(true);
    fetch(`/api/allotments/audit-history?allotment_key=${encodeURIComponent(allotmentKey)}`)
      .then((r) => r.json())
      .then((data) => setEvents(Array.isArray(data) ? data : []))
      .catch(() => setEvents([]))
      .finally(() => setLoading(false));
  }, [allotmentKey]);

  return (
    <div className="fixed inset-0 z-50 bg-slate-900/55 flex items-center justify-center p-4">
      <div className="bg-white rounded-2xl shadow-2xl border border-slate-200 w-full max-w-3xl max-h-[85vh] flex flex-col overflow-hidden">
        <div className="px-5 py-3.5 bg-navy-900 text-white flex items-center justify-between">
          <h3 className="text-sm font-bold flex items-center gap-2">
            <History className="w-4 h-4 text-emerald-300" />
            Allotment Audit History — ID {allotmentId}
          </h3>
          <button type="button" onClick={onClose} className="p-1 rounded hover:bg-white/10">
            <X className="w-4 h-4" />
          </button>
        </div>
        <div className="p-5 overflow-y-auto space-y-3 flex-1">
          {loading ? (
            <p className="text-sm text-slate-500 text-center py-6">Loading history...</p>
          ) : events.length === 0 ? (
            <p className="text-sm text-slate-500 text-center py-6">
              No audit events recorded yet for this allotment. Future edits and PDF changes will appear here.
            </p>
          ) : (
            events.map((ev) => (
              <div key={ev.id} className="rounded-xl border border-slate-200 bg-slate-50 p-3 space-y-1.5 text-xs">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="px-2 py-0.5 rounded-full bg-teal-100 text-teal-900 font-bold text-[10px]">
                    {ev.action}
                  </span>
                  <span className="text-slate-500 font-mono text-[11px]">
                    {ev.actor} · {ev.created_at}
                  </span>
                </div>
                <p className="text-slate-800 font-medium">{ev.summary}</p>
                {(ev.before_json || ev.after_json) && (
                  <details className="text-[11px] text-slate-600">
                    <summary className="cursor-pointer text-teal-700 font-semibold">
                      Inspect Before / After Snapshot
                    </summary>
                    <div className="grid grid-cols-1 md:grid-cols-2 gap-2 mt-2">
                      {ev.before_json && (
                        <pre className="p-2 rounded bg-white border border-slate-200 overflow-x-auto text-[10px]">
                          {JSON.stringify(JSON.parse(ev.before_json), null, 2)}
                        </pre>
                      )}
                      {ev.after_json && (
                        <pre className="p-2 rounded bg-white border border-slate-200 overflow-x-auto text-[10px]">
                          {JSON.stringify(JSON.parse(ev.after_json), null, 2)}
                        </pre>
                      )}
                    </div>
                  </details>
                )}
              </div>
            ))
          )}
        </div>
        <div className="px-5 py-3 bg-slate-50 border-t flex justify-end">
          <button
            type="button"
            onClick={onClose}
            className="px-4 py-1.5 text-xs font-semibold bg-white border border-slate-300 rounded-lg"
          >
            Close
          </button>
        </div>
      </div>
    </div>
  );
};
