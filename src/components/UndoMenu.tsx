import React, { useCallback, useEffect, useRef, useState } from "react";
import { Undo2, RotateCcw, Clock, Lock, Loader2, ChevronDown } from "lucide-react";
import { api } from "../api/client";
import type { UndoStackItem } from "../types/wbifms";
import { broadcastDataChanged } from "../utils/tauri";

interface UndoMenuProps {
  refreshTick: number;
  onNotify: (message: string, type?: "success" | "error" | "info") => void;
  onDataChanged: () => void;
}

const ENTITY_BADGE: Record<string, { label: string; cls: string }> = {
  bill: { label: "Bill", cls: "bg-indigo-100 text-indigo-800 border-indigo-200" },
  allotment: { label: "Allotment", cls: "bg-teal-100 text-teal-800 border-teal-200" },
  hoa: { label: "HOA", cls: "bg-sky-100 text-sky-800 border-sky-200" },
  vendor: { label: "Vendor", cls: "bg-amber-100 text-amber-800 border-amber-200" },
  challan: { label: "Challan", cls: "bg-purple-100 text-purple-800 border-purple-200" },
  sd_release: { label: "SD", cls: "bg-rose-100 text-rose-800 border-rose-200" },
};

function formatShortTime(ts: string): string {
  const clean = (ts || "").trim();
  if (!clean) return "";
  const parts = clean.split(" ");
  if (parts.length === 2) {
    const [d, t] = parts;
    const [y, m, day] = d.split("-");
    if (y && m && day) {
      return `${day}/${m} ${t.slice(0, 5)}`;
    }
  }
  return clean;
}

export const UndoMenu: React.FC<UndoMenuProps> = ({
  refreshTick,
  onNotify,
  onDataChanged,
}) => {
  const [open, setOpen] = useState(false);
  const [items, setItems] = useState<UndoStackItem[]>([]);
  const [loading, setLoading] = useState(false);
  const [undoingId, setUndoingId] = useState<number | null>(null);
  const containerRef = useRef<HTMLDivElement | null>(null);

  const loadUndoList = useCallback(async () => {
    setLoading(true);
    try {
      const res = await api.listUndo();
      setItems(res.items || []);
    } catch {
      // Keep previous list if server is temporarily unavailable
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadUndoList();
  }, [refreshTick, loadUndoList]);

  useEffect(() => {
    if (open) {
      loadUndoList();
    }
  }, [open, loadUndoList]);

  // Close on outside click or Escape
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  const handleUndo = useCallback(
    async (item: UndoStackItem) => {
      if (!item.can_undo || undoingId !== null) return;
      setUndoingId(item.id);
      try {
        const res = await api.executeUndo(item.id);
        setItems(res.remaining || []);
        onNotify(res.message, "success");
        broadcastDataChanged("undo");
        onDataChanged();
      } catch (err) {
        onNotify(String(err), "error");
        await loadUndoList();
      } finally {
        setUndoingId(null);
      }
    },
    [undoingId, onNotify, onDataChanged, loadUndoList]
  );

  // Ctrl+Z shortcut when focus is not inside a text input/editor
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === "z") {
        const el = document.activeElement as HTMLElement | null;
        const tag = el?.tagName.toLowerCase();
        if (tag === "input" || tag === "textarea" || tag === "select" || el?.isContentEditable) {
          return;
        }
        if (items.length > 0 && items[0].can_undo && undoingId === null) {
          e.preventDefault();
          setOpen(true);
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [items, undoingId]);

  const count = items.length;

  return (
    <div ref={containerRef} className="relative">
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        title="View last 5 actions and undo them 1 by 1 (Ctrl+Z)"
        className={`inline-flex items-center gap-1.5 px-2.5 sm:px-3 py-1.5 text-xs font-medium rounded-lg border shadow-xs transition-colors ${
          open
            ? "bg-teal-50 text-teal-900 border-teal-400"
            : count > 0
            ? "bg-white/95 hover:bg-white text-slate-700 border-slate-300 hover:border-teal-400"
            : "bg-white/75 hover:bg-white text-slate-400 border-slate-200"
        }`}
      >
        <Undo2 className={`w-3.5 h-3.5 ${count > 0 ? "text-teal-700" : "text-slate-400"}`} />
        <span className="hidden sm:inline">Undo</span>
        {count > 0 && (
          <span className="inline-flex items-center justify-center min-w-[18px] h-[18px] px-1 text-[10px] font-bold rounded-full bg-teal-700 text-white">
            {count}
          </span>
        )}
        <ChevronDown className="w-3 h-3 opacity-60 hidden sm:inline" />
      </button>

      {open && (
        <div
          role="menu"
          aria-label="Undo History (Last 5 Actions)"
          className="fixed sm:absolute left-3 right-3 sm:left-auto sm:right-0 top-auto mt-2 sm:w-[380px] max-w-none sm:max-w-[92vw] rounded-xl bg-white border border-slate-200 shadow-2xl z-50 overflow-hidden"
        >
          <div className="px-3.5 py-2.5 bg-gradient-to-r from-[#0B222D] to-[#0D3847] text-white flex items-center justify-between gap-2">
            <div className="flex items-center gap-2 min-w-0">
              <RotateCcw className="w-3.5 h-3.5 text-teal-300 shrink-0" />
              <div className="min-w-0">
                <div className="text-xs font-semibold leading-tight">
                  Undo History (Last 5 Actions)
                </div>
                <div className="text-[10px] text-teal-200/90 leading-tight">
                  Undo 1 by 1 starting from #1 (most recent)
                </div>
              </div>
            </div>
            <span className="text-[10px] font-mono bg-white/15 px-1.5 py-0.5 rounded shrink-0">
              {count}/5
            </span>
          </div>

          <div className="max-h-[340px] overflow-y-auto divide-y divide-slate-100">
            {loading && items.length === 0 ? (
              <div className="py-8 text-center text-xs text-slate-400 flex items-center justify-center gap-2">
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
                Loading recent actions...
              </div>
            ) : items.length === 0 ? (
              <div className="py-8 px-4 text-center">
                <Undo2 className="w-6 h-6 text-slate-300 mx-auto mb-1.5" />
                <div className="text-xs font-medium text-slate-600">No recent actions to undo</div>
                <div className="text-[11px] text-slate-400 mt-0.5">
                  Changes to bills, allotments, HOAs, vendors, challans, and SD releases appear here.
                </div>
              </div>
            ) : (
              items.map((item) => {
                const badge = ENTITY_BADGE[item.entity_type] || {
                  label: item.entity_type,
                  cls: "bg-slate-100 text-slate-700 border-slate-200",
                };
                const isBusy = undoingId === item.id;
                return (
                  <div
                    key={item.id}
                    className={`px-3.5 py-2.5 flex items-start gap-2.5 transition-colors ${
                      item.can_undo ? "bg-teal-50/40 hover:bg-teal-50/70" : "bg-white hover:bg-slate-50/70"
                    }`}
                  >
                    <div
                      className={`w-5 h-5 rounded-full text-[10px] font-bold flex items-center justify-center shrink-0 mt-0.5 ${
                        item.can_undo
                          ? "bg-teal-700 text-white"
                          : "bg-slate-200 text-slate-600"
                      }`}
                    >
                      {item.step_number}
                    </div>
                    <div className="flex-1 min-w-0">
                      <div className="flex items-center gap-1.5 flex-wrap">
                        <span
                          className={`text-[10px] font-semibold px-1.5 py-0.5 rounded border ${badge.cls}`}
                        >
                          {badge.label}
                        </span>
                        <span className="text-[10px] text-slate-400 inline-flex items-center gap-1">
                          <Clock className="w-2.5 h-2.5" />
                          {formatShortTime(item.created_at)}
                        </span>
                      </div>
                      <div className="text-xs font-medium text-slate-800 mt-1 break-words leading-snug">
                        {item.summary}
                      </div>
                    </div>
                    <div className="shrink-0 self-center">
                      {item.can_undo ? (
                        <button
                          type="button"
                          onClick={() => handleUndo(item)}
                          disabled={undoingId !== null}
                          className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] font-semibold rounded-md bg-teal-700 hover:bg-teal-800 text-white shadow-xs disabled:opacity-60 transition-colors"
                        >
                          {isBusy ? (
                            <Loader2 className="w-3 h-3 animate-spin" />
                          ) : (
                            <Undo2 className="w-3 h-3" />
                          )}
                          <span>Undo</span>
                        </button>
                      ) : (
                        <span
                          title="Undo action #1 first to keep data consistent"
                          className="inline-flex items-center gap-1 px-2 py-1 text-[10px] font-medium rounded-md bg-slate-100 text-slate-400 border border-slate-200 cursor-not-allowed whitespace-nowrap"
                        >
                          <Lock className="w-2.5 h-2.5" />
                          <span>#{item.step_number - 1} first</span>
                        </span>
                      )}
                    </div>
                  </div>
                );
              })
            )}
          </div>
          {count > 0 && (
            <div className="px-3.5 py-2 bg-slate-50 border-t border-slate-100 flex items-center justify-between text-[10px] text-slate-500">
              <span>Undoing restores saved snapshots safely.</span>
              <span className="font-mono">Ctrl+Z</span>
            </div>
          )}
        </div>
      )}
    </div>
  );
};
