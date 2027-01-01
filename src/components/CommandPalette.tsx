import React, { useEffect, useRef, useState } from "react";
import { FileText, Hash, Layers, Receipt, Search, User, X } from "lucide-react";
import { api } from "../api/client";
import type { AuthUser, GlobalSearchResult, NavTab } from "../types/wbifms";
import { formatINR } from "../utils/format";
import { canAccessTab } from "../utils/modules";

interface CommandPaletteProps {
  open: boolean;
  financialYear: string;
  currentUser: AuthUser;
  onClose: () => void;
  onSelectResult: (result: GlobalSearchResult) => void;
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({
  open,
  financialYear,
  currentUser,
  onClose,
  onSelectResult,
}) => {
  const inputRef = useRef<HTMLInputElement | null>(null);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<GlobalSearchResult[]>([]);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!open) return;
    setQuery("");
    setResults([]);
    setTimeout(() => inputRef.current?.focus(), 30);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const trimmed = query.trim();
    if (trimmed.length < 2) {
      setResults([]);
      return;
    }
    const timer = setTimeout(async () => {
      setLoading(true);
      try {
        const res = await api.globalSearch(trimmed, financialYear);
        const filtered = res.filter((item) => {
          if (
            (item.kind === "bill" || item.kind === "fto" || item.kind === "beneficiary") &&
            !canAccessTab(currentUser, "bills")
          ) {
            return false;
          }
          return canAccessTab(currentUser, item.target_tab as NavTab);
        });
        setResults(filtered);
      } catch {
        setResults([]);
      } finally {
        setLoading(false);
      }
    }, 180);
    return () => clearTimeout(timer);
  }, [open, query, financialYear, currentUser]);

  if (!open) return null;

  const iconFor = (kind: string) => {
    switch (kind) {
      case "bill":
        return <Receipt className="w-4 h-4 text-indigo-600" />;
      case "allotment":
        return <Layers className="w-4 h-4 text-emerald-600" />;
      case "fto":
        return <Hash className="w-4 h-4 text-amber-600" />;
      case "beneficiary":
        return <User className="w-4 h-4 text-sky-600" />;
      default:
        return <FileText className="w-4 h-4 text-slate-500" />;
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-slate-900/50 backdrop-blur-xs flex items-start justify-center pt-20 p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-2xl bg-white rounded-2xl shadow-2xl border border-slate-200 overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-3 px-4 py-3 border-b border-slate-200">
          <Search className="w-5 h-5 text-slate-400 shrink-0" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") onClose();
            }}
            placeholder="Quick search Bill No, FTO No, Ref No, TV No, Beneficiary, Memo No, Allotment ID, HOA..."
            className="w-full text-sm outline-none bg-transparent text-slate-800 placeholder:text-slate-400"
          />
          <button
            type="button"
            onClick={onClose}
            className="p-1 text-slate-400 hover:text-slate-700"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="max-h-96 overflow-y-auto divide-y divide-slate-100">
          {loading ? (
            <div className="p-6 text-center text-xs text-slate-500">Searching...</div>
          ) : query.trim().length < 2 ? (
            <div className="p-6 text-center text-xs text-slate-400">
              Type at least 2 characters to search across Bills, Allotments, FTOs, Beneficiaries, Treasury Refs, and HOAs.
            </div>
          ) : results.length === 0 ? (
            <div className="p-6 text-center text-xs text-slate-400">
              No matching records found for “{query}”.
            </div>
          ) : (
            results.map((item, idx) => (
              <button
                key={`${item.kind}-${item.title}-${idx}`}
                type="button"
                onClick={() => {
                  onSelectResult(item);
                  onClose();
                }}
                className="w-full px-4 py-2.5 flex items-center gap-3 text-left hover:bg-indigo-50/70 transition-colors"
              >
                <div className="w-8 h-8 rounded-lg bg-slate-50 border border-slate-200 flex items-center justify-center shrink-0">
                  {iconFor(item.kind)}
                </div>
                <div className="flex-1 min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="text-xs font-bold text-slate-900 truncate">
                      {item.title}
                    </span>
                    <span className="text-[10px] uppercase px-1.5 py-0.5 rounded bg-slate-100 text-slate-600 font-semibold">
                      {item.kind}
                    </span>
                    {item.financial_year && (
                      <span className="text-[10px] font-mono text-slate-400">
                        {item.financial_year}
                      </span>
                    )}
                  </div>
                  <p className="text-[11px] text-slate-500 truncate">{item.subtitle}</p>
                </div>
                {item.amount > 0 && (
                  <div className="text-xs font-mono font-semibold text-emerald-700 shrink-0">
                    {formatINR(item.amount)}
                  </div>
                )}
              </button>
            ))
          )}
        </div>

        <div className="px-4 py-2 bg-slate-50 border-t border-slate-200 flex items-center justify-between text-[11px] text-slate-500">
          <span>Click a result to open its module</span>
          <span className="font-mono">Ctrl+K to toggle · Esc to close</span>
        </div>
      </div>
    </div>
  );
};
