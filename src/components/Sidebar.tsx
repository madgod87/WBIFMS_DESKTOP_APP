import React from "react";
import {
  LayoutDashboard,
  FileUp,
  FilePlus2,
  ReceiptText,
  BarChart3,
  BookOpen,
  Settings,
  Landmark,
  DatabaseBackup,
  CheckCircle2,
} from "lucide-react";
import type { NavTab } from "../types/wbifms";

interface SidebarProps {
  activeTab: NavTab;
  onSelect: (tab: NavTab) => void;
  financialYear: string;
  availableFYs: string[];
  onChangeFY: (fy: string) => void;
  backedUpToday?: boolean;
  onQuickBackup?: () => void;
}

const NAV_ITEMS: { id: NavTab; label: string; icon: React.ReactNode; shortcut: string }[] = [
  { id: "dashboard", label: "Closing Balance", icon: <LayoutDashboard className="w-4 h-4" />, shortcut: "F1" },
  { id: "allotments", label: "Allotment Importer", icon: <FileUp className="w-4 h-4" />, shortcut: "F2" },
  { id: "bill-entry", label: "New Bill Entry", icon: <FilePlus2 className="w-4 h-4" />, shortcut: "F3" },
  { id: "bills", label: "Bills Register", icon: <ReceiptText className="w-4 h-4" />, shortcut: "F4" },
  { id: "reports", label: "Reports Center", icon: <BarChart3 className="w-4 h-4" />, shortcut: "F5" },
  { id: "hoa-master", label: "HOA Master", icon: <BookOpen className="w-4 h-4" />, shortcut: "F6" },
  { id: "settings", label: "Settings & Backup", icon: <Settings className="w-4 h-4" />, shortcut: "F7" },
];

export const Sidebar: React.FC<SidebarProps> = ({
  activeTab,
  onSelect,
  financialYear,
  availableFYs,
  onChangeFY,
  backedUpToday,
  onQuickBackup,
}) => {
  return (
    <aside className="w-64 bg-navy-900 text-slate-100 flex flex-col shrink-0 select-none border-r border-navy-950">
      <div className="px-5 py-4 border-b border-white/10 flex items-center gap-3">
        <div className="w-9 h-9 rounded-lg bg-teal-600/20 border border-teal-400/40 flex items-center justify-center text-teal-300">
          <Landmark className="w-5 h-5" />
        </div>
        <div>
          <h1 className="font-bold text-sm tracking-wide text-white leading-tight">
            WBIFMS Desktop
          </h1>
          <p className="text-[11px] text-teal-300/80">Offline Browser + Tray</p>
        </div>
      </div>

      <div className="px-4 py-3 border-b border-white/10">
        <label className="block text-[11px] uppercase tracking-wider text-slate-400 mb-1">
          Financial Year
        </label>
        <select
          value={financialYear}
          onChange={(e) => onChangeFY(e.target.value)}
          className="w-full bg-navy-950 border border-white/15 rounded-md px-2.5 py-1.5 text-sm text-white"
        >
          <option value="ALL">All Financial Years</option>
          {availableFYs.map((fy) => (
            <option key={fy} value={fy}>
              FY {fy}
            </option>
          ))}
        </select>
      </div>

      <nav className="flex-1 px-3 py-3 space-y-1">
        {NAV_ITEMS.map((item) => {
          const active = activeTab === item.id;
          return (
            <button
              key={item.id}
              onClick={() => onSelect(item.id)}
              className={`w-full flex items-center justify-between px-3 py-2.5 rounded-lg text-sm transition-colors ${
                active
                  ? "bg-teal-600 text-white font-medium shadow-sm"
                  : "text-slate-300 hover:bg-white/5 hover:text-white"
              }`}
            >
              <span className="flex items-center gap-2.5">
                {item.icon}
                {item.label}
              </span>
              <span
                className={`text-[10px] px-1.5 py-0.5 rounded ${
                  active ? "bg-teal-700/80 text-teal-100" : "bg-white/5 text-slate-400"
                }`}
              >
                {item.shortcut}
              </span>
            </button>
          );
        })}
      </nav>

      <div className="px-4 py-3 border-t border-white/10 space-y-2 text-[11px] text-slate-400">
        {onQuickBackup && (
          <button
            type="button"
            onClick={onQuickBackup}
            className={`w-full flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-md text-xs font-medium transition-colors ${
              backedUpToday
                ? "bg-emerald-900/50 text-emerald-300 border border-emerald-700/50 hover:bg-emerald-900"
                : "bg-amber-600/20 text-amber-200 border border-amber-500/40 hover:bg-amber-600/30"
            }`}
          >
            {backedUpToday ? (
              <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400" />
            ) : (
              <DatabaseBackup className="w-3.5 h-3.5 text-amber-300" />
            )}
            {backedUpToday ? "Backed up today (.db)" : "Download Daily Backup"}
          </button>
        )}
        <div className="flex items-center justify-between">
          <span>Engine</span>
          <span className="text-teal-300 font-mono">Axum · SQLite WAL</span>
        </div>
      </div>
    </aside>
  );
};
