import React, { useEffect, useState } from "react";
import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";
import { api } from "./api/client";
import type { AppSettings, BillDetail, NavTab } from "./types/wbifms";
import { currentIndianFY } from "./utils/format";
import { Sidebar } from "./components/Sidebar";
import { DashboardView } from "./components/DashboardView";
import { AllotmentImportView } from "./components/AllotmentImportView";
import { BillEntryView } from "./components/BillEntryView";
import { BillsRegisterView } from "./components/BillsRegisterView";
import { ReportsView } from "./components/ReportsView";
import { HoaMasterView } from "./components/HoaMasterView";
import { Eb02ScannerView } from "./components/Eb02ScannerView";
import { SettingsView } from "./components/SettingsView";
import { SanctionPrintModal } from "./components/SanctionPrintModal";

interface Toast {
  id: number;
  message: string;
  type: "success" | "error" | "info";
}

const VALID_TABS: NavTab[] = [
  "dashboard",
  "allotments",
  "bill-entry",
  "bills",
  "reports",
  "hoa-master",
  "eb02-scanner",
  "settings",
];

function readInitialUrlState(): { tab: NavTab; fy: string | null; report: string | null } {
  const params = new URLSearchParams(window.location.search);
  const rawTab = params.get("tab") as NavTab | null;
  const tab = rawTab && VALID_TABS.includes(rawTab) ? rawTab : "dashboard";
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

  const notify = (message: string, type: "success" | "error" | "info" = "info") => {
    setToast({ id: Date.now(), message, type });
  };

  useEffect(() => {
    if (!toast) return;
    const t = setTimeout(() => setToast(null), 5500);
    return () => clearTimeout(t);
  }, [toast]);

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
      if (dbStatus) setBackedUpToday(dbStatus.is_backed_up_today);
      setFinancialYear((prev) => (prev === "ALL" || mergedFys.includes(prev) ? prev : sysFy));
    } catch (err) {
      setServerOnline(false);
      notify(`Server connection error: ${String(err)}`, "error");
    }
  };

  useEffect(() => {
    loadGlobalMeta();
  }, []);

  useEffect(() => {
    const nextUrl = buildAppTabUrl(activeTab, financialYear, activeTab === "reports" ? initialReportKey : null);
    window.history.replaceState(null, "", nextUrl);
  }, [activeTab, financialYear, initialReportKey]);

  // F1-F6 keyboard navigation for fast office usage
  useEffect(() => {
    const map: Record<string, NavTab> = {
      F1: "dashboard",
      F2: "allotments",
      F3: "bill-entry",
      F4: "bills",
      F5: "reports",
      F6: "hoa-master",
      F7: "settings",
      F8: "eb02-scanner",
    };
    const handler = (e: KeyboardEvent) => {
      if (map[e.key]) {
        e.preventDefault();
        setActiveTab(map[e.key]);
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, []);

  const handleDataChanged = () => {
    setRefreshTick((v) => v + 1);
    api
      .listFinancialYears()
      .then((fys) => {
        if (fys.length > 0) setAvailableFYs(fys);
      })
      .catch(() => {});
  };

  const handleCompileTypstFromModal = async (billId: number) => {
    try {
      const res = await api.generateSanctionPdf(billId);
      notify(res.message, res.typst_used ? "success" : "info");
      if (res.typst_used) {
        await api.downloadSanctionPdf(billId);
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

  return (
    <div className="h-screen w-screen flex overflow-hidden bg-gradient-to-br from-slate-100 via-indigo-50/35 to-emerald-50/30 print:block print:h-auto print:w-auto print:overflow-visible print:bg-white">
      <div className="app-shell flex flex-1 min-w-0 h-full overflow-hidden">
        <Sidebar
        activeTab={activeTab}
        onSelect={(tab) => {
          if (tab !== "bill-entry") setQuickBillHoa(undefined);
          setActiveTab(tab);
        }}
        financialYear={financialYear}
        availableFYs={availableFYs}
        onChangeFY={setFinancialYear}
        onCreateFY={handleCreateFinancialYear}
        onUpdateFY={handleUpdateFinancialYear}
        onDeleteFY={handleDeleteFinancialYear}
        backedUpToday={backedUpToday}
        onQuickBackup={handleQuickBackup}
      />

      <main className="flex-1 flex flex-col min-w-0 overflow-hidden">
        {!serverOnline && (
          <div className="bg-amber-100 border-b border-amber-300 px-6 py-2 text-xs text-amber-900 flex items-center justify-between">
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

        <div className="flex-1 overflow-y-auto p-6">
          {activeTab === "dashboard" && (
            <DashboardView
              key={`dash-${refreshTick}`}
              financialYear={financialYear}
              onNotify={notify}
              onQuickBill={(hoa) => {
                setQuickBillHoa(hoa);
                setActiveTab("bill-entry");
              }}
            />
          )}

          {activeTab === "allotments" && (
            <AllotmentImportView
              financialYear={financialYear}
              onNotify={notify}
              onDataChanged={handleDataChanged}
            />
          )}

          {activeTab === "bill-entry" && (
            <BillEntryView
              financialYear={financialYear}
              initialHoa={quickBillHoa}
              onNotify={notify}
              onBillCreated={handleDataChanged}
              onOpenPrintPreview={(bill) => setPrintBills([bill])}
            />
          )}

          {activeTab === "bills" && (
            <BillsRegisterView
              key={`bills-${refreshTick}`}
              financialYear={financialYear}
              onNotify={notify}
              onDataChanged={handleDataChanged}
              onOpenPrintPreview={(bill) => setPrintBills([bill])}
              onOpenBatchPrintPreview={(bills) => setPrintBills(bills)}
            />
          )}

          {activeTab === "reports" && (
            <ReportsView
              key={`reports-${refreshTick}`}
              financialYear={financialYear}
              initialReportId={initialReportKey}
              onReportChange={(id) => setInitialReportKey(id)}
              onNotify={notify}
            />
          )}

          {activeTab === "hoa-master" && <HoaMasterView onNotify={notify} />}

          {activeTab === "eb02-scanner" && (
            <Eb02ScannerView
              financialYear={financialYear}
              onNotify={notify}
              onDataChanged={handleDataChanged}
            />
          )}

          {activeTab === "settings" && (
            <SettingsView
              onNotify={notify}
              onSettingsSaved={(cfg) => setSettings(cfg)}
              onDataChanged={handleDataChanged}
            />
          )}
        </div>
      </main>
      </div>

      {/* Toast Notification */}
      {toast && (
        <div
          className={`fixed bottom-5 right-5 z-50 max-w-md rounded-xl shadow-lg border px-4 py-3 flex items-start gap-2.5 text-sm ${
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
