import React, { Suspense, lazy, useEffect, useRef, useState } from "react";
import {
  AlertCircle,
  AlertTriangle,
  ArrowDownToLine,
  BarChart3,
  BookOpen,
  CheckCircle2,
  Cloud,
  CloudOff,
  FilePlus2,
  FileUp,
  Info,
  LayoutDashboard,
  LogOut,
  Menu,
  PanelLeftOpen,
  ReceiptText,
  Search,
  X,
} from "lucide-react";
import { api } from "./api/client";
import type {
  AppSettings,
  AuthUser,
  BillDetail,
  NavTab,
  UpdateCheckResponse,
} from "./types/wbifms";
import { currentIndianFY } from "./utils/format";
import { canAccessTab, firstAllowedTab } from "./utils/modules";
import { Sidebar } from "./components/Sidebar";
import { AuthGate } from "./components/AuthGate";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { CommandPalette } from "./components/CommandPalette";
import { SanctionPrintModal } from "./components/SanctionPrintModal";
import { UndoMenu } from "./components/UndoMenu";
import {
  broadcastDataChanged,
  detectAppVariant,
  isEmbeddedInTabShell,
  notifyShellTabTitle,
  requestOpenInAppTab,
  setCachedDownloadDir,
  subscribeDataChanged,
} from "./utils/tauri";

const OverviewDashboardView = lazy(() =>
  import("./components/OverviewDashboardView").then((m) => ({ default: m.OverviewDashboardView }))
);
const DashboardView = lazy(() =>
  import("./components/DashboardView").then((m) => ({ default: m.DashboardView }))
);
const AllotmentImportView = lazy(() =>
  import("./components/AllotmentImportView").then((m) => ({ default: m.AllotmentImportView }))
);
const BillEntryView = lazy(() =>
  import("./components/BillEntryView").then((m) => ({ default: m.BillEntryView }))
);
const BillsRegisterView = lazy(() =>
  import("./components/BillsRegisterView").then((m) => ({ default: m.BillsRegisterView }))
);
const ReportsView = lazy(() =>
  import("./components/ReportsView").then((m) => ({ default: m.ReportsView }))
);
const HoaMasterView = lazy(() =>
  import("./components/HoaMasterView").then((m) => ({ default: m.HoaMasterView }))
);
const Eb02ScannerView = lazy(() =>
  import("./components/Eb02ScannerView").then((m) => ({ default: m.Eb02ScannerView }))
);
const VendorsView = lazy(() =>
  import("./components/VendorsView").then((m) => ({ default: m.VendorsView }))
);
const SettingsView = lazy(() =>
  import("./components/SettingsView").then((m) => ({ default: m.SettingsView }))
);

interface Toast {
  id: number;
  message: string;
  type: "success" | "error" | "info";
}

const VALID_TABS: NavTab[] = [
  "overview",
  "dashboard",
  "allotments",
  "bill-entry",
  "bills",
  "reports",
  "hoa-master",
  "eb02-scanner",
  "vendors",
  "settings",
];

function readInitialUrlState(): { tab: NavTab; fy: string | null; report: string | null } {
  const params = new URLSearchParams(window.location.search);
  const rawTab = params.get("tab") as NavTab | null;
  const tab = rawTab && VALID_TABS.includes(rawTab) ? rawTab : "overview";
  const fy = params.get("fy")?.trim() || null;
  const report = params.get("report")?.trim() || null;
  return { tab, fy, report };
}

export function buildAppTabUrl(tab: NavTab, fy: string, report?: string | null): string {
  const url = new URL(window.location.href);
  url.search = "";
  url.searchParams.set("tab", tab);
  if (fy) url.searchParams.set("fy", fy);
  if (tab === "reports" && report) url.searchParams.set("report", report);
  return url.toString();
}

export default function App() {
  const initialUrl = readInitialUrlState();
  const [activeTab, setActiveTab] = useState<NavTab>(initialUrl.tab);
  const [financialYear, setFinancialYear] = useState<string>(initialUrl.fy || currentIndianFY());
  const [initialReportKey, setInitialReportKey] = useState<string | null>(
    initialUrl.tab === "reports" ? initialUrl.report : null
  );
  const [availableFYs, setAvailableFYs] = useState<string[]>([currentIndianFY()]);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [quickBillHoa, setQuickBillHoa] = useState<string | undefined>(undefined);
  const [printBills, setPrintBills] = useState<BillDetail[] | null>(null);
  const [toast, setToast] = useState<Toast | null>(null);
  const [refreshTick, setRefreshTick] = useState(0);
  const [serverOnline, setServerOnline] = useState(true);
  const [backedUpToday, setBackedUpToday] = useState(false);
  const [authChecking, setAuthChecking] = useState(true);
  const [needsSetup, setNeedsSetup] = useState(false);
  const [currentUser, setCurrentUser] = useState<AuthUser | null>(null);
  const [driveBadge, setDriveBadge] = useState<{
    kind: "idle" | "syncing" | "synced" | "offline" | "conflict";
    label: string;
  }>({ kind: "idle", label: "" });
  const [availableUpdate, setAvailableUpdate] = useState<UpdateCheckResponse | null>(null);
  const autoBackupTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [attentionFilter, setAttentionFilter] = useState<{
    tab: NavTab;
    key: string;
    label: string;
    ids: string[];
  } | null>(null);
  const [openBillId, setOpenBillId] = useState<number | null>(null);
  const [focusAllotmentKey, setFocusAllotmentKey] = useState<string | null>(null);
  const [focusHoa, setFocusHoa] = useState<string | null>(null);
  const [sidebarHidden, setSidebarHidden] = useState<boolean>(() => {
    try {
      const saved = localStorage.getItem("wbifms_sidebar_hidden_v1");
      if (saved === "1") return true;
      if (saved === "0") return typeof window !== "undefined" && window.innerWidth < 1024;
      return typeof window !== "undefined" && window.innerWidth < 1024;
    } catch {
      return typeof window !== "undefined" && window.innerWidth < 1024;
    }
  });

  const toggleSidebar = (next?: boolean) => {
    setSidebarHidden((prev) => {
      const value = typeof next === "boolean" ? next : !prev;
      try {
        localStorage.setItem("wbifms_sidebar_hidden_v1", value ? "1" : "0");
      } catch {
        // ignore storage errors
      }
      return value;
    });
  };

  const notify = (message: string, type: "success" | "error" | "info" = "info") => {
    setToast({ id: Date.now(), message, type });
  };

  useEffect(() => {
    if (!toast) return;
    const t = setTimeout(() => setToast(null), 5500);
    return () => clearTimeout(t);
  }, [toast]);

  const refreshAuthStatus = async () => {
    try {
      const st = await api.authStatus();
      setServerOnline(true);
      setNeedsSetup(st.needs_setup);
      setCurrentUser(st.authenticated && st.user ? st.user : null);
    } catch {
      setServerOnline(false);
    } finally {
      setAuthChecking(false);
    }
  };

  const handleLogout = async () => {
    try {
      await api.authLogout();
    } catch {
      // ignore network error
    }
    setCurrentUser(null);
    setDriveBadge({ kind: "idle", label: "" });
    setPrintBills(null);
    setPaletteOpen(false);
    await refreshAuthStatus();
  };

  useEffect(() => {
    void refreshAuthStatus();
    const onUnauthorized = () => {
      setCurrentUser(null);
      void refreshAuthStatus();
    };
    window.addEventListener("wbifms:unauthorized", onUnauthorized);
    return () => window.removeEventListener("wbifms:unauthorized", onUnauthorized);
  }, []);

  const loadGlobalMeta = async () => {
    try {
      const [fys, cfg, dbStatus] = await Promise.all([
        api.listFinancialYears(),
        api.getSettings(),
        api.getDatabaseStatus().catch(() => null),
      ]);
      const sysFy = currentIndianFY();
      setServerOnline(true);
      const mergedFys = fys.includes(sysFy) ? fys : [sysFy, ...fys];
      if (mergedFys.length > 0) setAvailableFYs(mergedFys);
      setSettings(cfg);
      setCachedDownloadDir(cfg.download_dir || "");
      if (dbStatus) setBackedUpToday(dbStatus.is_backed_up_today);
      setFinancialYear((prev) => (prev === "ALL" || mergedFys.includes(prev) ? prev : sysFy));
    } catch (err) {
      setServerOnline(false);
      notify(`Server connection error: ${String(err)}`, "error");
    }
  };

  useEffect(() => {
    if (!currentUser) return;
    void loadGlobalMeta();
  }, [currentUser?.user_id]);

  // Ensure activeTab is permitted whenever user logs in or Admin updates modules
  useEffect(() => {
    if (!currentUser) return;
    if (!canAccessTab(currentUser, activeTab)) {
      const fallback = firstAllowedTab(currentUser);
      if (fallback) setActiveTab(fallback);
    }
  }, [currentUser, activeTab]);

  // Non-blocking Google Drive fetch-on-open (silently falls back to local data if offline)
  useEffect(() => {
    if (!currentUser) return;
    let cancelled = false;
    api
      .gdriveCheckOnOpen()
      .then((res) => {
        if (cancelled || res.state === "disabled") return;
        if (res.state === "fetched") {
          setDriveBadge({ kind: "synced", label: "Drive Synced" });
          setRefreshTick((v) => v + 1);
          broadcastDataChanged("gdrive-fetch");
          notify(res.message, "success");
        } else if (res.state === "up_to_date") {
          setDriveBadge({ kind: "synced", label: "Drive Synced" });
        } else if (res.state === "offline") {
          setDriveBadge({ kind: "offline", label: "Drive Offline" });
        } else if (res.state === "conflict" || res.state === "needs_password") {
          setDriveBadge({ kind: "conflict", label: "Drive Action" });
          notify(res.message, "info");
        }
      })
      .catch(() => {
        // Never interrupt offline startup
      });
    api
      .checkForUpdate(detectAppVariant())
      .then((res) => {
        if (!cancelled && res.update_available) {
          setAvailableUpdate(res);
        }
      })
      .catch(() => {
        // Silently ignore offline / rate-limited checks
      });
    return () => {
      cancelled = true;
    };
  }, [currentUser?.user_id]);

  // Cross-tab live refresh (when another tab creates/edits/deletes or runs Undo)
  useEffect(() => {
    return subscribeDataChanged(() => {
      setRefreshTick((v) => v + 1);
    });
  }, []);

  // Toast notification when a file is saved directly to the configured download folder
  useEffect(() => {
    const handler = (ev: Event) => {
      const detail = (ev as CustomEvent<{ saved_path?: string; filename?: string }>).detail;
      if (detail?.saved_path) {
        notify(`Saved to: ${detail.saved_path}`, "success");
      }
    };
    window.addEventListener("wbifms:download-saved", handler);
    return () => window.removeEventListener("wbifms:download-saved", handler);
  }, []);

  // Intercept internal target="_blank" / Ctrl+Click links inside TabShell so they open in-app tabs
  useEffect(() => {
    if (!isEmbeddedInTabShell()) return;
    const onClick = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      const anchor = target?.closest?.("a[href]") as HTMLAnchorElement | null;
      if (!anchor) return;
      const wantsNewTab =
        anchor.target === "_blank" || e.ctrlKey || e.metaKey || e.button === 1;
      if (!wantsNewTab) return;
      const rawHref = anchor.getAttribute("href") || "";
      if (!rawHref || rawHref.startsWith("http://") && !rawHref.startsWith(window.location.origin)) {
        return;
      }
      if (rawHref.startsWith("https://") && !rawHref.startsWith(window.location.origin)) {
        return;
      }
      if (rawHref.startsWith("/api/")) return; // let PDF/file endpoints open normally
      if (requestOpenInAppTab(anchor.href)) {
        e.preventDefault();
        e.stopPropagation();
      }
    };
    document.addEventListener("click", onClick, true);
    document.addEventListener("auxclick", onClick, true);
    return () => {
      document.removeEventListener("click", onClick, true);
      document.removeEventListener("auxclick", onClick, true);
    };
  }, []);

  useEffect(() => {
    const nextUrl = buildAppTabUrl(activeTab, financialYear, activeTab === "reports" ? initialReportKey : null);
    window.history.replaceState(null, "", nextUrl);
    const tabLabels: Record<NavTab, string> = {
      overview: "Dashboard",
      dashboard: "Closing Balance",
      allotments: "Allotment Importer",
      "bill-entry": "New Bill Entry",
      bills: "Bills Register",
      reports: "Reports Center",
      "hoa-master": "HOA Master",
      "eb02-scanner": "EB-02 Scanner",
      vendors: "Vendors Directory",
      settings: "Settings & Backup",
    };
    const baseLabel =
      activeTab === "reports" && initialReportKey
        ? `Report: ${initialReportKey}`
        : tabLabels[activeTab] || "WBIFMS";
    notifyShellTabTitle(
      financialYear && financialYear !== "ALL"
        ? `${baseLabel} (${financialYear})`
        : baseLabel
    );
  }, [activeTab, financialYear, initialReportKey]);

  // F1-F10 keyboard navigation for fast office usage
  useEffect(() => {
    const map: Record<string, NavTab> = {
      F1: "overview",
      F2: "dashboard",
      F3: "allotments",
      F4: "bill-entry",
      F5: "bills",
      F6: "reports",
      F7: "hoa-master",
      F8: "eb02-scanner",
      F9: "settings",
      F10: "vendors",
    };
    const handler = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPaletteOpen((prev) => !prev);
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") {
        e.preventDefault();
        toggleSidebar();
        return;
      }
      if (map[e.key]) {
        e.preventDefault();
        if (currentUser && canAccessTab(currentUser, map[e.key])) {
          setActiveTab(map[e.key]);
        }
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [currentUser]);

  const handleDataChanged = () => {
    setRefreshTick((v) => v + 1);
    broadcastDataChanged("mutation");
    api
      .listFinancialYears()
      .then((fys) => {
        if (fys.length > 0) setAvailableFYs(fys);
      })
      .catch(() => {});

    if (!currentUser || currentUser.role === "viewer") return;

    // Debounced auto-backup to Google Drive (45s after last change)
    if (autoBackupTimerRef.current) clearTimeout(autoBackupTimerRef.current);
    autoBackupTimerRef.current = setTimeout(async () => {
      try {
        const st = await api.gdriveStatus();
        if (
          !st.connected ||
          !st.auto_backup_on_change ||
          st.encrypt_cloud_backup ||
          st.scope === "drive.readonly"
        ) {
          return;
        }
        setDriveBadge({ kind: "syncing", label: "Syncing..." });
        await api.gdriveBackup();
        setDriveBadge({ kind: "synced", label: "Drive Synced" });
      } catch {
        setDriveBadge({ kind: "offline", label: "Drive Offline" });
      }
    }, 45_000);
  };

  const handleCompileTypstFromModal = async (billId: number) => {
    try {
      const res = await api.generateSanctionPdf(billId);
      if (res.typst_used) {
        notify(res.message, "success");
        await api.downloadSanctionPdf(billId);
      } else {
        await api.downloadSanctionPdf(billId);
        notify("Offline A4 PDF generated and ready.", "success");
      }
    } catch (err) {
      notify(String(err), "error");
    }
  };

  const handleQuickBackup = async () => {
    try {
      const saved = await api.downloadDatabaseBackup();
      setBackedUpToday(true);
      notify(`Portable daily backup downloaded: ${saved}`, "success");
    } catch (err) {
      notify(`Backup failed: ${String(err)}`, "error");
    }
  };

  const handleCreateFinancialYear = async (newFy: string) => {
    try {
      const created = await api.createFinancialYear(newFy);
      const fys = await api.listFinancialYears();
      if (fys.length > 0) setAvailableFYs(fys);
      setFinancialYear(created);
      notify(`Financial Year ${created} added and selected.`, "success");
    } catch (err) {
      notify(String(err), "error");
    }
  };

  const handleUpdateFinancialYear = async (oldFy: string, newFy: string) => {
    try {
      const updated = await api.updateFinancialYear(oldFy, newFy);
      const [fys, cfg] = await Promise.all([
        api.listFinancialYears(),
        api.getSettings().catch(() => null),
      ]);
      if (fys.length > 0) setAvailableFYs(fys);
      if (cfg) setSettings(cfg);
      setFinancialYear(updated);
      setRefreshTick((v) => v + 1);
      notify(`Financial Year ${oldFy} updated to ${updated}.`, "success");
    } catch (err) {
      notify(String(err), "error");
    }
  };

  const handleDeleteFinancialYear = async (targetFy: string) => {
    try {
      await api.deleteFinancialYear(targetFy);
      const fys = await api.listFinancialYears();
      const sysFy = currentIndianFY();
      const mergedFys = fys.includes(sysFy) ? fys : [sysFy, ...fys];
      setAvailableFYs(mergedFys);
      setFinancialYear((prev) => (prev === targetFy ? sysFy : prev));
      setRefreshTick((v) => v + 1);
      notify(`Financial Year ${targetFy} deleted.`, "success");
    } catch (err) {
      notify(String(err), "error");
    }
  };

  if (authChecking) {
    return (
      <div className="min-h-[100dvh] w-full bg-[#07171F] text-white flex items-center justify-center p-6 text-sm">
        Checking session...
      </div>
    );
  }

  if (!currentUser) {
    return (
      <AuthGate
        needsSetup={needsSetup}
        onAuthenticated={(user) => {
          setNeedsSetup(false);
          setCurrentUser(user);
          const fallback = firstAllowedTab(user);
          if (fallback && !canAccessTab(user, activeTab)) {
            setActiveTab(fallback);
          }
        }}
        onRefreshAuthStatus={refreshAuthStatus}
      />
    );
  }

  const isViewer = currentUser.role === "viewer";
  const navigateIfAllowed = (tab: NavTab) => {
    if (canAccessTab(currentUser, tab)) {
      setActiveTab(tab);
    } else {
      notify("This module is not enabled for your account.", "error");
    }
  };
  const noModulesAssigned = !firstAllowedTab(currentUser);
  const mobilePrimaryCandidates: { id: NavTab; label: string; icon: React.ReactNode }[] = [
    { id: "overview", label: "Home", icon: <LayoutDashboard className="w-5 h-5" /> },
    { id: "dashboard", label: "Balance", icon: <BookOpen className="w-5 h-5" /> },
    { id: "allotments", label: "Allotment", icon: <FileUp className="w-5 h-5" /> },
    { id: "bill-entry", label: "New Bill", icon: <FilePlus2 className="w-5 h-5" /> },
    { id: "bills", label: "Bills", icon: <ReceiptText className="w-5 h-5" /> },
    { id: "reports", label: "Reports", icon: <BarChart3 className="w-5 h-5" /> },
  ];
  const mobilePrimaryTabs = mobilePrimaryCandidates
    .filter((item) => canAccessTab(currentUser, item.id))
    .slice(0, 4);

  return (
    <div className="h-[100dvh] w-screen flex overflow-hidden bg-gradient-to-br from-[#F2F6F8] via-[#F7FAFB] to-[#ECF4F3] print:block print:h-auto print:w-auto print:overflow-visible print:bg-white">
      <div className="app-shell flex flex-1 min-w-0 h-full overflow-hidden relative">
        {!sidebarHidden && (
          <>
            <div
              className="fixed inset-0 bg-slate-900/40 z-30 lg:hidden print:hidden"
              onClick={() => toggleSidebar(true)}
            />
            <div className="fixed inset-y-0 left-0 z-40 flex h-full lg:static lg:z-auto shrink-0">
              <Sidebar
                activeTab={activeTab}
                onSelect={(tab) => {
                  if (tab !== "bill-entry") setQuickBillHoa(undefined);
                  navigateIfAllowed(tab);
                  if (window.innerWidth < 1024) toggleSidebar(true);
                }}
                financialYear={financialYear}
                availableFYs={availableFYs}
                onChangeFY={setFinancialYear}
                onCreateFY={handleCreateFinancialYear}
                onUpdateFY={handleUpdateFinancialYear}
                onDeleteFY={handleDeleteFinancialYear}
                backedUpToday={backedUpToday}
                onQuickBackup={isViewer ? undefined : handleQuickBackup}
                onHideSidebar={() => toggleSidebar(true)}
                currentUser={currentUser}
                onLogout={() => void handleLogout()}
              />
            </div>
          </>
        )}

      <main className="flex-1 flex flex-col min-w-0 overflow-hidden">
        {!serverOnline && (
          <div className="bg-amber-100 border-b border-amber-300 px-3 sm:px-6 py-2 text-xs text-amber-900 flex flex-wrap items-center justify-between gap-2">
            <span>
              Local WBIFMS server is unreachable or stopped. Start or restart it from the system tray icon, then click Retry.
            </span>
            <button
              onClick={loadGlobalMeta}
              className="px-2.5 py-1 bg-amber-900 text-white rounded font-medium hover:bg-amber-800"
            >
              Retry
            </button>
          </div>
        )}

        <div className="flex-1 overflow-y-auto p-3 sm:p-4 lg:p-6 pb-24 md:pb-6 scroll-pb-24 md:scroll-pb-6">
          <div className="flex flex-wrap items-center justify-between gap-2 mb-3 -mt-1 print:hidden">
            <div className="flex items-center gap-2">
              {sidebarHidden && (
                <button
                  type="button"
                  onClick={() => toggleSidebar(false)}
                  title="Show and pin side menu (Ctrl+B)"
                  className="inline-flex items-center gap-1.5 px-2.5 sm:px-3 py-1.5 text-xs font-semibold text-navy-900 bg-white/95 hover:bg-white border border-slate-300 rounded-lg shadow-xs hover:border-teal-500 transition-colors"
                >
                  <PanelLeftOpen className="w-4 h-4 text-teal-700" />
                  <span className="hidden sm:inline">Show Menu</span>
                  <kbd className="hidden md:inline px-1.5 py-0.5 text-[10px] font-mono bg-slate-100 border border-slate-200 rounded">
                    Ctrl+B
                  </kbd>
                </button>
              )}
              {isViewer && (
                <span className="inline-flex items-center px-2 py-0.5 rounded-full text-[10px] font-bold uppercase bg-amber-100 text-amber-900 border border-amber-300">
                  Viewer · Read-Only
                </span>
              )}
            </div>
            <div className="flex items-center gap-2 ml-auto">
              {availableUpdate && (
                <a
                  href={availableUpdate.download_url}
                  target="_blank"
                  rel="noreferrer"
                  title={`Download ${availableUpdate.asset_name || `v${availableUpdate.latest_version}`}`}
                  className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] font-semibold rounded-lg border bg-emerald-600 text-white border-emerald-700 hover:bg-emerald-700 transition-colors shadow-xs shrink-0"
                >
                  <ArrowDownToLine className="w-3 h-3" />
                  <span>v{availableUpdate.latest_version}</span>
                  <span className="hidden md:inline">Update</span>
                </a>
              )}
              {driveBadge.kind !== "idle" && canAccessTab(currentUser, "settings") && (
                <button
                  type="button"
                  onClick={() => navigateIfAllowed("settings")}
                  title="Open Google Drive Sync settings"
                  className={`inline-flex items-center gap-1 px-2 py-1 text-[11px] font-medium rounded-lg border transition-colors ${
                    driveBadge.kind === "synced"
                      ? "bg-emerald-50 text-emerald-800 border-emerald-200 hover:bg-emerald-100"
                      : driveBadge.kind === "offline"
                      ? "bg-slate-100 text-slate-600 border-slate-300 hover:bg-slate-200"
                      : driveBadge.kind === "conflict"
                      ? "bg-amber-50 text-amber-900 border-amber-300 hover:bg-amber-100"
                      : "bg-sky-50 text-sky-800 border-sky-200"
                  }`}
                >
                  {driveBadge.kind === "offline" ? (
                    <CloudOff className="w-3 h-3" />
                  ) : driveBadge.kind === "conflict" ? (
                    <AlertTriangle className="w-3 h-3" />
                  ) : (
                    <Cloud className="w-3 h-3" />
                  )}
                  <span className="hidden sm:inline">{driveBadge.label}</span>
                </button>
              )}
              {!isViewer && (
                <UndoMenu
                  refreshTick={refreshTick}
                  onNotify={notify}
                  onDataChanged={handleDataChanged}
                />
              )}
              <button
                type="button"
                onClick={() => setPaletteOpen(true)}
                className="inline-flex items-center gap-1.5 sm:gap-2 px-2.5 sm:px-3 py-1.5 text-xs text-slate-500 bg-white/90 hover:bg-white border border-slate-200 rounded-lg shadow-xs hover:border-indigo-300 transition-colors"
                title="Quick Search across permitted modules (Ctrl+K)"
              >
                <Search className="w-3.5 h-3.5 text-slate-400" />
                <span className="hidden sm:inline">Quick Search...</span>
                <kbd className="hidden md:inline px-1.5 py-0.5 text-[10px] font-mono bg-slate-100 border border-slate-200 rounded">
                  Ctrl+K
                </kbd>
              </button>
              <button
                type="button"
                onClick={() => void handleLogout()}
                title={`Sign out (${currentUser.user_id})`}
                className="inline-flex items-center gap-1 px-2 sm:px-2.5 py-1.5 text-xs font-medium text-rose-700 bg-white/90 hover:bg-rose-50 border border-rose-200 rounded-lg shadow-xs transition-colors"
              >
                <LogOut className="w-3.5 h-3.5" />
                <span className="hidden sm:inline">Sign Out</span>
              </button>
            </div>
          </div>

          {noModulesAssigned ? (
            <div className="max-w-lg mx-auto my-12 bg-white rounded-2xl border border-slate-200 shadow-sm p-6 text-center space-y-3">
              <h2 className="text-base font-bold text-slate-900">No Modules Assigned</h2>
              <p className="text-xs text-slate-600 leading-relaxed">
                Your account (<strong>{currentUser.user_id}</strong>) currently has no F1–F10 modules enabled. Ask your Admin to grant access in Settings → Users.
              </p>
              <button
                type="button"
                onClick={() => void handleLogout()}
                className="inline-flex items-center gap-1.5 px-4 py-2 text-xs font-semibold rounded-lg bg-slate-800 text-white hover:bg-slate-900"
              >
                <LogOut className="w-3.5 h-3.5" />
                Sign Out
              </button>
            </div>
          ) : (
          <ErrorBoundary scope={activeTab}>
            <Suspense
              fallback={
                <div className="p-10 text-center text-sm text-slate-500">
                  Loading view...
                </div>
              }
            >
          {activeTab === "overview" && canAccessTab(currentUser, "overview") && (
            <OverviewDashboardView
              key={`overview-${refreshTick}`}
              financialYear={financialYear}
              settings={settings}
              backedUpToday={backedUpToday}
              onNotify={notify}
              onNavigateTab={navigateIfAllowed}
              onOpenAttentionItem={(item) => {
                if (!canAccessTab(currentUser, item.target_tab)) {
                  notify("That module is restricted for your account.", "info");
                  return;
                }
                setAttentionFilter({
                  tab: item.target_tab,
                  key: item.key,
                  label: item.label,
                  ids: item.filter_ids,
                });
                setActiveTab(item.target_tab);
              }}
              onOpenBillId={(billId) => {
                if (!canAccessTab(currentUser, "bills")) {
                  notify("Bills Register is restricted for your account.", "error");
                  return;
                }
                setOpenBillId(billId);
                setActiveTab("bills");
              }}
            />
          )}

          {activeTab === "dashboard" && canAccessTab(currentUser, "dashboard") && (
            <DashboardView
              key={`dash-${refreshTick}`}
              financialYear={financialYear}
              onNotify={notify}
              onQuickBill={(hoa) => {
                if (!canAccessTab(currentUser, "bill-entry")) {
                  notify("New Bill Entry is restricted for your account.", "error");
                  return;
                }
                setQuickBillHoa(hoa);
                setActiveTab("bill-entry");
              }}
              onNavigateTab={navigateIfAllowed}
              onOpenAttentionItem={(item) => {
                if (!canAccessTab(currentUser, item.target_tab)) {
                  notify("That module is restricted for your account.", "info");
                  return;
                }
                setAttentionFilter({
                  tab: item.target_tab,
                  key: item.key,
                  label: item.label,
                  ids: item.filter_ids,
                });
                setActiveTab(item.target_tab);
              }}
              focusHoa={focusHoa}
              onClearFocusHoa={() => setFocusHoa(null)}
            />
          )}

          {activeTab === "allotments" && canAccessTab(currentUser, "allotments") && (
            <AllotmentImportView
              financialYear={financialYear}
              onNotify={notify}
              onDataChanged={handleDataChanged}
              attentionFilter={
                attentionFilter && attentionFilter.tab === "allotments" ? attentionFilter : null
              }
              onClearAttentionFilter={() => setAttentionFilter(null)}
              focusAllotmentKey={focusAllotmentKey}
              onClearFocusAllotment={() => setFocusAllotmentKey(null)}
            />
          )}

          {activeTab === "bill-entry" && canAccessTab(currentUser, "bill-entry") && (
            <BillEntryView
              financialYear={financialYear}
              initialHoa={quickBillHoa}
              onNotify={notify}
              onBillCreated={handleDataChanged}
              onOpenPrintPreview={(bill) => setPrintBills([bill])}
            />
          )}

          {activeTab === "bills" && canAccessTab(currentUser, "bills") && (
            <BillsRegisterView
              key={`bills-${refreshTick}`}
              financialYear={financialYear}
              onNotify={notify}
              onDataChanged={handleDataChanged}
              onOpenPrintPreview={(bill) => setPrintBills([bill])}
              onOpenBatchPrintPreview={(bills) => setPrintBills(bills)}
              attentionFilter={
                attentionFilter && attentionFilter.tab === "bills" ? attentionFilter : null
              }
              onClearAttentionFilter={() => setAttentionFilter(null)}
              onResolveAttentionItem={(category, billId) => {
                setAttentionFilter((prev) => {
                  if (!prev || prev.key !== category) return prev;
                  const nextIds = prev.ids.filter((id) => id !== String(billId));
                  return { ...prev, ids: nextIds };
                });
              }}
              openBillId={openBillId}
              onClearOpenBill={() => setOpenBillId(null)}
            />
          )}

          {activeTab === "reports" && canAccessTab(currentUser, "reports") && (
            <ReportsView
              key={`reports-${refreshTick}`}
              financialYear={financialYear}
              initialReportId={initialReportKey}
              onReportChange={(id) => setInitialReportKey(id)}
              onNotify={notify}
            />
          )}

          {activeTab === "hoa-master" && canAccessTab(currentUser, "hoa-master") && (
            <HoaMasterView onNotify={notify} />
          )}

          {activeTab === "eb02-scanner" && canAccessTab(currentUser, "eb02-scanner") && (
            <Eb02ScannerView
              financialYear={financialYear}
              onNotify={notify}
              onDataChanged={handleDataChanged}
            />
          )}

          {activeTab === "vendors" && canAccessTab(currentUser, "vendors") && (
            <VendorsView financialYear={financialYear} onNotify={notify} />
          )}

          {activeTab === "settings" && canAccessTab(currentUser, "settings") && (
            <SettingsView
              onNotify={notify}
              onSettingsSaved={(cfg) => {
                setSettings(cfg);
                setCachedDownloadDir(cfg.download_dir || "");
              }}
              onDataChanged={handleDataChanged}
              currentUser={currentUser}
              onCurrentUserChanged={refreshAuthStatus}
            />
          )}
            </Suspense>
          </ErrorBoundary>
          )}
        </div>
      </main>
      </div>

      <CommandPalette
        open={paletteOpen}
        financialYear={financialYear}
        currentUser={currentUser}
        onClose={() => setPaletteOpen(false)}
        onSelectResult={(result) => {
          setAttentionFilter(null);
          if (
            result.financial_year &&
            result.financial_year !== "ALL" &&
            availableFYs.includes(result.financial_year)
          ) {
            setFinancialYear(result.financial_year);
          }
          if (
            (result.kind === "bill" || result.kind === "fto" || result.kind === "beneficiary") &&
            result.target_id
          ) {
            if (!canAccessTab(currentUser, "bills")) {
              notify("Bills Register is restricted for your account.", "error");
              return;
            }
            const id = Number(result.target_id);
            if (Number.isFinite(id) && id > 0) {
              setOpenBillId(id);
            }
            setActiveTab("bills");
            return;
          }
          if (result.kind === "allotment" && result.target_id && canAccessTab(currentUser, "allotments")) {
            setFocusAllotmentKey(result.target_id);
            setActiveTab("allotments");
            return;
          }
          if (result.kind === "hoa" && result.target_id && canAccessTab(currentUser, "dashboard")) {
            setFocusHoa(result.target_id);
            setActiveTab("dashboard");
            return;
          }
          navigateIfAllowed(result.target_tab as NavTab);
        }}
      />

      {/* Mobile Bottom Navigation Bar (phones & compact tablets) */}
      <nav
        aria-label="Primary mobile navigation"
        className="md:hidden print:hidden fixed bottom-0 inset-x-0 z-30 bg-[#06131A] border-t border-teal-900/60 shadow-[0_-4px_16px_rgba(0,0,0,0.22)]"
        style={{
          paddingBottom: "env(safe-area-inset-bottom, 0px)",
          paddingLeft: "env(safe-area-inset-left, 0px)",
          paddingRight: "env(safe-area-inset-right, 0px)",
        }}
      >
        <div
          className="grid h-[58px]"
          style={{ gridTemplateColumns: `repeat(${mobilePrimaryTabs.length + 1}, minmax(0, 1fr))` }}
        >
          {mobilePrimaryTabs.map((item) => {
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => {
                  if (item.id !== "bill-entry") setQuickBillHoa(undefined);
                  navigateIfAllowed(item.id);
                  if (!sidebarHidden) toggleSidebar(true);
                }}
                aria-current={active ? "page" : undefined}
                className={`flex flex-col items-center justify-center gap-0.5 text-[10px] font-medium transition-colors ${
                  active
                    ? "text-emerald-300 bg-white/10"
                    : "text-slate-300 hover:text-white active:bg-white/10"
                }`}
              >
                {item.icon}
                <span className="truncate max-w-full px-1">{item.label}</span>
              </button>
            );
          })}
          <button
            type="button"
            onClick={() => toggleSidebar()}
            aria-label="Open full menu"
            className={`flex flex-col items-center justify-center gap-0.5 text-[10px] font-medium transition-colors ${
              !sidebarHidden
                ? "text-emerald-300 bg-white/10"
                : "text-slate-300 hover:text-white active:bg-white/10"
            }`}
          >
            <Menu className="w-5 h-5" />
            <span>Menu</span>
          </button>
        </div>
      </nav>

      {/* Toast Notification */}
      {toast && (
        <div
          className={`fixed bottom-20 md:bottom-5 left-3 right-3 md:left-auto md:right-5 z-50 md:max-w-md rounded-xl shadow-lg border px-4 py-3 flex items-start gap-2.5 text-sm ${
            toast.type === "success"
              ? "bg-emerald-900 text-white border-emerald-700"
              : toast.type === "error"
              ? "bg-red-900 text-white border-red-700"
              : "bg-navy-900 text-white border-navy-800"
          }`}
        >
          {toast.type === "success" && (
            <CheckCircle2 className="w-4 h-4 text-emerald-300 shrink-0 mt-0.5" />
          )}
          {toast.type === "error" && (
            <AlertCircle className="w-4 h-4 text-red-300 shrink-0 mt-0.5" />
          )}
          {toast.type === "info" && (
            <Info className="w-4 h-4 text-teal-300 shrink-0 mt-0.5" />
          )}
          <span className="flex-1 text-xs leading-relaxed">{toast.message}</span>
          <button onClick={() => setToast(null)} className="opacity-70 hover:opacity-100">
            <X className="w-4 h-4" />
          </button>
        </div>
      )}

      {/* Printable A4 Sanction Order Modal */}
      {printBills && printBills.length > 0 && settings && (
        <SanctionPrintModal
          bills={printBills}
          settings={settings}
          onClose={() => setPrintBills(null)}
          onCompileTypst={handleCompileTypstFromModal}
        />
      )}
    </div>
  );
}
