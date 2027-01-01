import React, { useState } from "react";
import {
  LayoutDashboard,
  FileUp,
  FilePlus2,
  ReceiptText,
  BarChart3,
  BookOpen,
  FileSearch,
  Settings,
  DatabaseBackup,
  CheckCircle2,
  Plus,
  Pencil,
  Trash2,
  Github,
  GitBranch,
  MessageCircle,
  Globe,
  ExternalLink,
  PanelLeftClose,
  Store,
  LogOut,
  Shield,
} from "lucide-react";
import type { AuthUser, NavTab } from "../types/wbifms";
import { buildAppTabUrl } from "../App";
import { canAccessTab } from "../utils/modules";

interface SidebarProps {
  activeTab: NavTab;
  onSelect: (tab: NavTab) => void;
  financialYear: string;
  availableFYs: string[];
  onChangeFY: (fy: string) => void;
  onCreateFY: (fy: string) => Promise<void>;
  onUpdateFY: (oldFy: string, newFy: string) => Promise<void>;
  onDeleteFY: (fy: string) => Promise<void>;
  backedUpToday?: boolean;
  onQuickBackup?: () => void;
  onHideSidebar?: () => void;
  currentUser: AuthUser;
  onLogout: () => void;
}

const NAV_ITEMS: { id: NavTab; label: string; icon: React.ReactNode; shortcut: string }[] = [
  { id: "overview", label: "Dashboard", icon: <LayoutDashboard className="w-4 h-4" />, shortcut: "F1" },
  { id: "dashboard", label: "Closing Balance", icon: <BookOpen className="w-4 h-4" />, shortcut: "F2" },
  { id: "allotments", label: "Allotment Importer", icon: <FileUp className="w-4 h-4" />, shortcut: "F3" },
  { id: "bill-entry", label: "New Bill Entry", icon: <FilePlus2 className="w-4 h-4" />, shortcut: "F4" },
  { id: "bills", label: "Bills Register", icon: <ReceiptText className="w-4 h-4" />, shortcut: "F5" },
  { id: "reports", label: "Reports Center", icon: <BarChart3 className="w-4 h-4" />, shortcut: "F6" },
  { id: "hoa-master", label: "HOA Master", icon: <BookOpen className="w-4 h-4" />, shortcut: "F7" },
  { id: "eb02-scanner", label: "EB-02 Bill Scanner", icon: <FileSearch className="w-4 h-4" />, shortcut: "F8" },
  { id: "vendors", label: "Vendors Directory", icon: <Store className="w-4 h-4" />, shortcut: "F10" },
  { id: "settings", label: "Settings & Backup", icon: <Settings className="w-4 h-4" />, shortcut: "F9" },
];

export const Sidebar: React.FC<SidebarProps> = ({
  activeTab,
  onSelect,
  financialYear,
  availableFYs,
  onChangeFY,
  onCreateFY,
  onUpdateFY,
  onDeleteFY,
  backedUpToday,
  onQuickBackup,
  onHideSidebar,
  currentUser,
  onLogout,
}) => {
  const isViewer = currentUser.role === "viewer";
  const visibleNavItems = NAV_ITEMS.filter((item) => canAccessTab(currentUser, item.id));
  const [addingFy, setAddingFy] = useState(false);
  const [newFyInput, setNewFyInput] = useState("");
  const [creatingFy, setCreatingFy] = useState(false);
  const [editingFy, setEditingFy] = useState(false);
  const [editFyInput, setEditFyInput] = useState("");
  const [updatingFy, setUpdatingFy] = useState(false);

  const submitNewFy = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newFyInput.trim()) return;
    setCreatingFy(true);
    try {
      await onCreateFY(newFyInput.trim());
      setNewFyInput("");
      setAddingFy(false);
    } finally {
      setCreatingFy(false);
    }
  };

  const submitEditFy = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!editFyInput.trim() || financialYear === "ALL") return;
    setUpdatingFy(true);
    try {
      await onUpdateFY(financialYear, editFyInput.trim());
      setEditingFy(false);
    } finally {
      setUpdatingFy(false);
    }
  };

  const handleDeleteFyClick = async () => {
    if (financialYear === "ALL") return;
    if (
      !window.confirm(
        `Delete Financial Year ${financialYear}?\n\nNote: Financial years containing bill or allotment records cannot be deleted — only edited.`
      )
    ) {
      return;
    }
    setUpdatingFy(true);
    try {
      await onDeleteFY(financialYear);
    } finally {
      setUpdatingFy(false);
    }
  };

  return (
    <aside className="w-64 h-full max-h-[100dvh] overflow-y-auto bg-gradient-to-b from-[#07171F] via-[#0B222D] to-[#0D2B38] text-slate-100 flex flex-col shrink-0 select-none border-r border-teal-900/50 shadow-xl safe-bottom">
      <div className="px-4 py-4 border-b border-white/10 flex items-center justify-between gap-2">
        <div className="flex items-center gap-2.5 min-w-0">
          <img
            src="/app_icon.png"
            alt="WBIFMS"
            className="w-9 h-9 rounded-xl bg-white object-contain shadow-sm border border-white/20 shrink-0"
          />
          <div className="min-w-0">
            <h1 className="font-bold text-sm tracking-wide text-white leading-tight truncate">
              WBIFMS Desktop
            </h1>
            <p className="text-[11px] text-emerald-300/85 truncate">Offline Browser + Tray</p>
          </div>
        </div>
        {onHideSidebar && (
          <button
            type="button"
            onClick={onHideSidebar}
            title="Hide side menu (Ctrl+B)"
            className="p-1.5 rounded-lg text-slate-300 hover:text-white hover:bg-white/10 transition-colors shrink-0"
          >
            <PanelLeftClose className="w-4 h-4" />
          </button>
        )}
      </div>

      <div className="px-4 py-3 border-b border-white/10 space-y-2">
        <div className="flex items-center justify-between gap-1">
          <label className="block text-[11px] uppercase tracking-wider text-indigo-200/75">
            Financial Year
          </label>
          {!isViewer && (
          <div className="flex items-center gap-1">
            {financialYear !== "ALL" && (
              <>
                <button
                  type="button"
                  disabled={updatingFy}
                  onClick={() => {
                    setEditFyInput(financialYear);
                    setAddingFy(false);
                    setEditingFy((v) => !v);
                  }}
                  className="inline-flex items-center justify-center p-1 rounded bg-white/10 text-indigo-200 border border-indigo-400/25 hover:bg-white/20 disabled:opacity-40"
                  title={`Edit / Rename FY ${financialYear}`}
                >
                  <Pencil className="w-3 h-3" />
                </button>
                <button
                  type="button"
                  disabled={updatingFy}
                  onClick={() => void handleDeleteFyClick()}
                  className="inline-flex items-center justify-center p-1 rounded bg-rose-500/20 text-rose-200 border border-rose-400/30 hover:bg-rose-500/35 disabled:opacity-40"
                  title={`Delete FY ${financialYear} (blocked if it has bills)`}
                >
                  <Trash2 className="w-3 h-3" />
                </button>
              </>
            )}
            <button
              type="button"
              onClick={() => {
                setEditingFy(false);
                setAddingFy((v) => !v);
              }}
              className="inline-flex items-center gap-0.5 text-[10px] font-semibold px-1.5 py-0.5 rounded bg-indigo-500/25 text-indigo-200 border border-indigo-400/30 hover:bg-indigo-500/40"
              title="Create a new Financial Year"
            >
              <Plus className="w-3 h-3" />
              New FY
            </button>
          </div>
          )}
        </div>
        <select
          value={financialYear}
          onChange={(e) => {
            setEditingFy(false);
            onChangeFY(e.target.value);
          }}
          className="w-full bg-slate-950/80 border border-indigo-400/25 rounded-lg px-2.5 py-1.5 text-sm text-white"
        >
          <option value="ALL">All Financial Years</option>
          {availableFYs.map((fy) => (
            <option key={fy} value={fy}>
              FY {fy}
            </option>
          ))}
        </select>
        {addingFy && (
          <form onSubmit={submitNewFy} className="flex items-center gap-1.5 pt-1">
            <input
              value={newFyInput}
              onChange={(e) => setNewFyInput(e.target.value)}
              placeholder="e.g. 2027-2028"
              className="flex-1 min-w-0 bg-slate-950 border border-indigo-400/40 rounded-md px-2 py-1 text-xs font-mono text-white placeholder:text-slate-500"
            />
            <button
              type="submit"
              disabled={creatingFy}
              className="px-2 py-1 rounded-md bg-emerald-600 hover:bg-emerald-500 text-white text-[11px] font-semibold disabled:opacity-50"
            >
              Add
            </button>
          </form>
        )}
        {editingFy && financialYear !== "ALL" && (
          <form onSubmit={submitEditFy} className="flex items-center gap-1.5 pt-1">
            <input
              value={editFyInput}
              onChange={(e) => setEditFyInput(e.target.value)}
              placeholder="YYYY-YYYY"
              className="flex-1 min-w-0 bg-slate-950 border border-amber-400/50 rounded-md px-2 py-1 text-xs font-mono text-white placeholder:text-slate-500"
            />
            <button
              type="submit"
              disabled={updatingFy}
              className="px-2 py-1 rounded-md bg-amber-600 hover:bg-amber-500 text-white text-[11px] font-semibold disabled:opacity-50"
            >
              Save
            </button>
          </form>
        )}
      </div>

      <nav className="flex-1 px-3 py-3 space-y-1 overflow-y-auto">
        {visibleNavItems.map((item) => {
          const active = activeTab === item.id;
          return (
            <div key={item.id} className="group flex items-center gap-1">
              <button
                onClick={() => onSelect(item.id)}
                className={`flex-1 min-w-0 flex items-center justify-between px-3 py-2.5 rounded-xl text-sm transition-all ${
                  active
                    ? "bg-gradient-to-r from-emerald-600 to-teal-600 text-white font-semibold shadow-md shadow-emerald-950/40"
                    : "text-slate-300 hover:bg-white/10 hover:text-white"
                }`}
              >
                <span className="flex items-center gap-2.5 truncate">
                  {item.icon}
                  <span className="truncate">{item.label}</span>
                </span>
                <span
                  className={`text-[10px] px-1.5 py-0.5 rounded shrink-0 ${
                    active ? "bg-black/20 text-emerald-50" : "bg-white/5 text-slate-400"
                  }`}
                >
                  {item.shortcut}
                </span>
              </button>
              <a
                href={buildAppTabUrl(item.id, financialYear)}
                target="_blank"
                rel="noreferrer"
                title={`Open ${item.label} in new browser tab`}
                className="p-2 rounded-lg text-slate-400 hover:text-white hover:bg-white/10 opacity-60 group-hover:opacity-100 transition-opacity shrink-0"
              >
                <ExternalLink className="w-3.5 h-3.5" />
              </a>
            </div>
          );
        })}
      </nav>

      <div className="px-4 py-3 border-t border-white/10 space-y-2.5 text-[11px] text-slate-400">
        <div className="rounded-lg bg-white/5 border border-white/10 px-2.5 py-2 flex items-center justify-between gap-2">
          <div className="min-w-0">
            <div className="text-xs font-semibold text-white truncate">
              {currentUser.display_name || currentUser.user_id}
            </div>
            <div className="flex items-center gap-1 text-[10px] text-emerald-300/90 uppercase font-semibold">
              <Shield className="w-3 h-3 shrink-0" />
              <span>{currentUser.role}</span>
            </div>
          </div>
          <button
            type="button"
            onClick={onLogout}
            title="Sign out"
            className="compact-control inline-flex items-center gap-1 px-2 py-1 rounded-md bg-rose-500/20 hover:bg-rose-500/35 text-rose-200 border border-rose-400/30 text-[10px] font-semibold shrink-0"
          >
            <LogOut className="w-3 h-3" />
            Out
          </button>
        </div>

        {!isViewer && onQuickBackup && (
          <button
            type="button"
            onClick={onQuickBackup}
            className={`w-full flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium transition-colors ${
              backedUpToday
                ? "bg-emerald-900/50 text-emerald-300 border border-emerald-600/40 hover:bg-emerald-900/80"
                : "bg-amber-500/20 text-amber-200 border border-amber-400/40 hover:bg-amber-500/30"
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

        <div className="pt-1.5 border-t border-white/10 space-y-1.5">
          <div className="flex items-center justify-between text-[11px]">
            <span className="text-slate-400">Crafted by</span>
            <span className="inline-flex items-center gap-1.5 font-mono font-semibold text-emerald-300">
              <img src="/sm-logo.png" alt="SM" className="w-4 h-4 rounded-sm bg-white p-0.5 object-contain" />
              madgod87
            </span>
          </div>
          <div className="flex items-center justify-between gap-1 text-[10px]">
            <a
              href="https://github.com/madgod87"
              target="_blank"
              rel="noreferrer"
              title="GitHub Profile (madgod87)"
              className="inline-flex items-center gap-1 px-1.5 py-1 rounded bg-white/5 hover:bg-white/15 text-slate-200 transition-colors"
            >
              <Github className="w-3 h-3" />
              GitHub
            </a>
            <a
              href="https://github.com/madgod87/WBIFMS_DESKTOP_APP"
              target="_blank"
              rel="noreferrer"
              title="Git Repository"
              className="inline-flex items-center gap-1 px-1.5 py-1 rounded bg-white/5 hover:bg-white/15 text-slate-200 transition-colors"
            >
              <GitBranch className="w-3 h-3" />
              Repo
            </a>
            <a
              href="https://www.facebook.com/"
              target="_blank"
              rel="noreferrer"
              title="Facebook Profile"
              className="inline-flex items-center gap-1 px-1.5 py-1 rounded bg-white/5 hover:bg-white/15 text-slate-200 transition-colors"
            >
              <Globe className="w-3 h-3" />
              FB
            </a>
            <a
              href="https://wa.me/917908181474"
              target="_blank"
              rel="noreferrer"
              title="WhatsApp: 7908181474"
              className="inline-flex items-center gap-1 px-1.5 py-1 rounded bg-emerald-500/15 hover:bg-emerald-500/30 text-emerald-300 transition-colors"
            >
              <MessageCircle className="w-3 h-3" />
              WA
            </a>
          </div>
        </div>
      </div>
    </aside>
  );
};
