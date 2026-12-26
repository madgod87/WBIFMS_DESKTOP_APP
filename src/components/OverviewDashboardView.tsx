import React, { useEffect, useState } from "react";
import {
  AlertTriangle,
  ArrowDownCircle,
  CheckCircle2,
  Circle,
  FilePlus2,
  FileSearch,
  FileUp,
  FolderArchive,
  IndianRupee,
  ReceiptText,
  RefreshCw,
  TrendingUp,
  Wallet,
} from "lucide-react";
import { api } from "../api/client";
import type {
  AllotmentRecord,
  AppSettings,
  BillSummary,
  DashboardInsightsResponse,
  DashboardStats,
  NavTab,
} from "../types/wbifms";
import { formatINR } from "../utils/format";

interface OverviewDashboardViewProps {
  financialYear: string;
  settings: AppSettings | null;
  backedUpToday: boolean;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onNavigateTab: (tab: NavTab) => void;
  onOpenAttentionItem: (item: {
    key: string;
    label: string;
    target_tab: NavTab;
    filter_ids: string[];
  }) => void;
  onOpenBillId: (billId: number) => void;
}

export const OverviewDashboardView: React.FC<OverviewDashboardViewProps> = ({
  financialYear,
  settings,
  backedUpToday,
  onNotify,
  onNavigateTab,
  onOpenAttentionItem,
  onOpenBillId,
}) => {
  const [stats, setStats] = useState<DashboardStats | null>(null);
  const [insights, setInsights] = useState<DashboardInsightsResponse | null>(null);
  const [recentBills, setRecentBills] = useState<BillSummary[]>([]);
  const [recentAllotments, setRecentAllotments] = useState<AllotmentRecord[]>([]);
  const [loading, setLoading] = useState(false);

  const loadAll = async () => {
    setLoading(true);
    try {
      const [s, ins, bills, allots] = await Promise.all([
        api.getDashboardStats(financialYear),
        api.getDashboardInsights(financialYear).catch(() => null),
        api.listBills(financialYear).catch(() => []),
        api.listAllotments(financialYear).catch(() => []),
      ]);
      setStats(s);
      setInsights(ins);
      setRecentBills(bills.slice(0, 6));
      setRecentAllotments(allots.slice(0, 6));
    } catch (err) {
      onNotify(`Failed loading dashboard: ${String(err)}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadAll();
  }, [financialYear]);

  const utilPct =
    stats && stats.total_net_allotted > 0
      ? (stats.total_expenditure / stats.total_net_allotted) * 100
      : 0;

  const topUnspentHoas = (stats?.hoa_balances ?? [])
    .filter((h) => h.closing_balance > 0)
    .sort((a, b) => b.closing_balance - a.closing_balance)
    .slice(0, 6);
  const maxUnspent = Math.max(1, ...topUnspentHoas.map((h) => h.closing_balance));

  const onboardingSteps = [
    {
      done: !!settings?.ddo_code && settings.ddo_code !== "NADBDO001",
      label: "Set your Office Name & DDO Code",
      tab: "settings" as NavTab,
    },
    {
      done: (stats?.total_allotments ?? 0) > 0,
      label: "Import WBIFMS / WBJIT Allotments",
      tab: "allotments" as NavTab,
    },
    {
      done: (stats?.total_bills ?? 0) > 0,
      label: "Enter or scan your first bill (F4 / F8)",
      tab: "bill-entry" as NavTab,
    },
    {
      done: backedUpToday || !!settings?.auto_backup_dir,
      label: "Configure daily backup folder or take backup",
      tab: "settings" as NavTab,
    },
  ];
  const showOnboarding = onboardingSteps.some((s) => !s.done);

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-navy-900">
            Executive Dashboard
          </h2>
          <p className="text-sm text-slate-500">
            {settings?.office_name || "WBIFMS Office Overview"} ·{" "}
            {financialYear === "ALL" ? "All Financial Years" : `FY ${financialYear}`}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => void loadAll()}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium bg-white border border-slate-300 rounded-lg hover:bg-slate-50"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </button>
          <button
            type="button"
            onClick={async () => {
              try {
                const saved = await api.downloadAuditPack(financialYear);
                onNotify(`Downloaded Audit Pack: ${saved}`, "success");
              } catch (err) {
                onNotify(`Audit Pack failed: ${String(err)}`, "error");
              }
            }}
            className="inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-semibold bg-navy-900 text-white rounded-lg hover:bg-navy-800 shadow-xs"
          >
            <FolderArchive className="w-3.5 h-3.5 text-emerald-300" />
            Download FY Audit Pack (.zip)
          </button>
        </div>
      </div>

      {/* Onboarding Checklist (shown when setup incomplete) */}
      {showOnboarding && (
        <div className="rounded-xl border border-teal-200 bg-gradient-to-r from-teal-50 via-white to-emerald-50 p-4 shadow-xs">
          <div className="flex flex-wrap items-center justify-between gap-2 mb-2.5">
            <h3 className="text-xs font-bold uppercase tracking-wider text-teal-900">
              Setup Checklist ({onboardingSteps.filter((s) => s.done).length}/{onboardingSteps.length} Complete)
            </h3>
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-2">
            {onboardingSteps.map((s) => (
              <button
                key={s.label}
                type="button"
                onClick={() => onNavigateTab(s.tab)}
                className={`flex items-center gap-2 px-3 py-2 rounded-lg border text-left text-xs transition-colors ${
                  s.done
                    ? "bg-emerald-50/70 border-emerald-200 text-emerald-900"
                    : "bg-white border-teal-200 text-slate-700 hover:border-teal-500"
                }`}
              >
                {s.done ? (
                  <CheckCircle2 className="w-4 h-4 text-emerald-600 shrink-0" />
                ) : (
                  <Circle className="w-4 h-4 text-teal-500 shrink-0" />
                )}
                <span className={s.done ? "line-through opacity-80" : "font-medium"}>
                  {s.label}
                </span>
              </button>
            ))}
          </div>
        </div>
      )}

      {/* Hero KPI Row */}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-xs border-l-4 border-l-sky-600">
          <div className="flex items-center justify-between text-[11px] font-semibold uppercase text-slate-500">
            <span>Net Allotted</span>
            <ArrowDownCircle className="w-4 h-4 text-sky-600" />
          </div>
          <div className="mt-2 text-xl font-bold font-mono text-slate-900">
            {formatINR(stats?.total_net_allotted ?? 0)}
          </div>
          <div className="mt-1 text-xs text-slate-500">
            {stats?.total_allotments ?? 0} allotment orders
          </div>
        </div>

        <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-xs border-l-4 border-l-amber-500">
          <div className="flex items-center justify-between text-[11px] font-semibold uppercase text-slate-500">
            <span>Total Expenditure</span>
            <IndianRupee className="w-4 h-4 text-amber-600" />
          </div>
          <div className="mt-2 text-xl font-bold font-mono text-slate-900">
            {formatINR(stats?.total_expenditure ?? 0)}
          </div>
          <div className="mt-1 text-xs text-slate-500">
            {stats?.total_bills ?? 0} bills recorded
          </div>
        </div>

        <div className="bg-gradient-to-br from-teal-900 to-navy-900 text-white rounded-xl p-4 shadow-sm">
          <div className="flex items-center justify-between text-[11px] font-semibold uppercase text-teal-200">
            <span>Closing Balance</span>
            <Wallet className="w-4 h-4 text-emerald-300" />
          </div>
          <div className="mt-2 text-xl font-bold font-mono">
            {formatINR(stats?.total_closing_balance ?? 0)}
          </div>
          <div className="mt-1 text-xs text-teal-200/90">
            Across {stats?.hoa_balances.length ?? 0} active HOAs
          </div>
        </div>

        <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-xs border-l-4 border-l-emerald-600">
          <div className="flex items-center justify-between text-[11px] font-semibold uppercase text-slate-500">
            <span>Utilization</span>
            <TrendingUp className="w-4 h-4 text-emerald-600" />
          </div>
          <div className="mt-2 text-xl font-bold font-mono text-emerald-800">
            {utilPct.toFixed(1)}%
          </div>
          <div className="mt-2 w-full h-2 bg-slate-100 rounded-full overflow-hidden">
            <div
              className="h-full bg-gradient-to-r from-teal-600 to-emerald-500 rounded-full"
              style={{ width: `${Math.min(100, utilPct)}%` }}
            />
          </div>
        </div>
      </div>

      {/* Quick Actions Strip */}
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5">
        {[
          { label: "New Bill Entry", sub: "F4", tab: "bill-entry" as NavTab, icon: <FilePlus2 className="w-4 h-4 text-teal-700" /> },
          { label: "Import Allotment", sub: "F3 · PDF/XLSX", tab: "allotments" as NavTab, icon: <FileUp className="w-4 h-4 text-sky-700" /> },
          { label: "EB-02 Scanner", sub: "F8 · Reconcile", tab: "eb02-scanner" as NavTab, icon: <FileSearch className="w-4 h-4 text-amber-700" /> },
          { label: "Closing Balance", sub: "F2 · Full Table", tab: "dashboard" as NavTab, icon: <ReceiptText className="w-4 h-4 text-emerald-700" /> },
        ].map((q) => (
          <button
            key={q.label}
            type="button"
            onClick={() => onNavigateTab(q.tab)}
            className="flex items-center gap-3 p-3 rounded-xl bg-white border border-slate-200 hover:border-teal-400 hover:shadow-xs transition-all text-left"
          >
            <div className="w-9 h-9 rounded-lg bg-slate-50 border border-slate-200 flex items-center justify-center shrink-0">
              {q.icon}
            </div>
            <div>
              <div className="text-xs font-bold text-slate-800">{q.label}</div>
              <div className="text-[10px] font-mono text-slate-400">{q.sub}</div>
            </div>
          </button>
        ))}
      </div>

      {/* Needs Attention Action Queue (all 10 cards with exact filtered drilldown) */}
      {insights && (
        <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-xs space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-700 flex items-center gap-1.5">
              <AlertTriangle className="w-4 h-4 text-amber-600" />
              Needs Attention Queue (Click to Open Filtered Records)
            </h3>
          </div>
          <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-2.5">
            {insights.attention.map((item) => (
              <button
                key={item.key}
                type="button"
                onClick={() =>
                  onOpenAttentionItem({
                    key: item.key,
                    label: item.label,
                    target_tab: item.target_tab as NavTab,
                    filter_ids: item.filter_ids ?? [],
                  })
                }
                title={item.hint}
                className={`text-left p-3 rounded-lg border transition-all ${
                  item.count === 0
                    ? "bg-slate-50/70 border-slate-200 opacity-70"
                    : item.severity === "danger"
                    ? "bg-rose-50/70 border-rose-200 hover:border-rose-400"
                    : item.severity === "warning"
                    ? "bg-amber-50/70 border-amber-200 hover:border-amber-400"
                    : "bg-teal-50/40 border-teal-200 hover:border-teal-400"
                }`}
              >
                <div className="text-lg font-mono font-bold text-slate-900 leading-none">
                  {item.count}
                </div>
                <p className="text-[11px] font-semibold text-slate-700 leading-tight mt-1.5">
                  {item.label}
                </p>
                {item.amount > 0 && (
                  <p className="text-[10px] font-mono text-slate-500 mt-1 truncate">
                    {formatINR(item.amount)}
                  </p>
                )}
              </button>
            ))}
          </div>
        </div>
      )}

      {/* Charts Row: Monthly Trend + Top Unspent HOAs */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-xs flex flex-col">
          <div className="flex items-center justify-between mb-3">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-700">
              Monthly Allotted vs. Billed
            </h3>
            <div className="flex items-center gap-3 text-[10px] text-slate-500">
              <span className="inline-flex items-center gap-1">
                <span className="w-2.5 h-2.5 rounded-xs bg-sky-500 inline-block" /> Allotted
              </span>
              <span className="inline-flex items-center gap-1">
                <span className="w-2.5 h-2.5 rounded-xs bg-teal-600 inline-block" /> Billed
              </span>
            </div>
          </div>
          {!insights || insights.monthly_trend.length === 0 ? (
            <div className="h-44 flex items-center justify-center text-xs text-slate-400">
              No monthly activity yet
            </div>
          ) : (
            <div className="flex items-end gap-2 h-44 pt-2 overflow-x-auto">
              {(() => {
                const maxVal = Math.max(
                  1,
                  ...insights.monthly_trend.map((p) => Math.max(p.allotted, p.billed))
                );
                return insights.monthly_trend.map((p) => (
                  <div
                    key={p.ym}
                    className="flex-1 min-w-[36px] flex flex-col items-center gap-1.5"
                    title={`${p.month}\nAllotted: ${formatINR(p.allotted)}\nBilled: ${formatINR(p.billed)}`}
                  >
                    <div className="w-full h-36 flex items-end justify-center gap-1">
                      <div
                        className="w-3 bg-sky-500 rounded-t-sm transition-all"
                        style={{ height: `${Math.max(p.allotted > 0 ? 3 : 0, (p.allotted / maxVal) * 100)}%` }}
                      />
                      <div
                        className="w-3 bg-teal-600 rounded-t-sm transition-all"
                        style={{ height: `${Math.max(p.billed > 0 ? 3 : 0, (p.billed / maxVal) * 100)}%` }}
                      />
                    </div>
                    <span className="text-[10px] text-slate-500 whitespace-nowrap">
                      {p.month.split(" ")[0]}
                    </span>
                  </div>
                ));
              })()}
            </div>
          )}
        </div>

        <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-xs space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-700">
              Top Unspent Heads of Account
            </h3>
            <button
              type="button"
              onClick={() => onNavigateTab("dashboard")}
              className="text-[11px] font-semibold text-teal-700 hover:underline"
            >
              View All →
            </button>
          </div>
          {topUnspentHoas.length === 0 ? (
            <div className="h-40 flex items-center justify-center text-xs text-slate-400">
              No unspent balances
            </div>
          ) : (
            <div className="space-y-2.5">
              {topUnspentHoas.map((h) => (
                <div key={h.hoa_accounting} className="space-y-1">
                  <div className="flex items-center justify-between text-[11px] gap-2">
                    <span className="font-mono font-semibold text-slate-700 truncate">
                      {h.hoa_accounting}
                    </span>
                    <span className="font-mono font-bold text-teal-800 shrink-0">
                      {formatINR(h.closing_balance)}
                    </span>
                  </div>
                  <div className="w-full h-2 bg-slate-100 rounded-full overflow-hidden">
                    <div
                      className="h-full bg-gradient-to-r from-teal-600 to-emerald-500 rounded-full"
                      style={{ width: `${(h.closing_balance / maxUnspent) * 100}%` }}
                    />
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* Recent Activity Row */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-xs space-y-2.5">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-700">
              Recent Bills
            </h3>
            <button
              type="button"
              onClick={() => onNavigateTab("bills")}
              className="text-[11px] font-semibold text-teal-700 hover:underline"
            >
              Open Register →
            </button>
          </div>
          <div className="divide-y divide-slate-100 text-xs">
            {recentBills.length === 0 ? (
              <p className="py-4 text-center text-slate-400">No bills yet</p>
            ) : (
              recentBills.map((b) => (
                <button
                  key={b.bill_id}
                  type="button"
                  onClick={() => onOpenBillId(b.bill_id)}
                  className="w-full py-2 flex items-center justify-between gap-2 hover:bg-slate-50 rounded px-1 text-left"
                >
                  <div className="min-w-0">
                    <span className="font-mono font-bold text-navy-900">{b.bill_no}</span>
                    <span className="ml-2 text-slate-400">{b.bill_date}</span>
                    <p className="text-[10px] font-mono text-slate-500 truncate">{b.hoa_accounting}</p>
                  </div>
                  <span className="font-mono font-semibold text-emerald-700 shrink-0">
                    {formatINR(b.total_amount)}
                  </span>
                </button>
              ))
            )}
          </div>
        </div>

        <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-xs space-y-2.5">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-700">
              Recent Allotments
            </h3>
            <button
              type="button"
              onClick={() => onNavigateTab("allotments")}
              className="text-[11px] font-semibold text-teal-700 hover:underline"
            >
              Open Importer →
            </button>
          </div>
          <div className="divide-y divide-slate-100 text-xs">
            {recentAllotments.length === 0 ? (
              <p className="py-4 text-center text-slate-400">No allotments yet</p>
            ) : (
              recentAllotments.map((a) => (
                <div
                  key={a.allotment_key}
                  className="py-2 flex items-center justify-between gap-2 px-1"
                >
                  <div className="min-w-0">
                    <span className="font-mono font-bold text-navy-900">
                      {a.wbifms_allotment_id}
                    </span>
                    <span className="ml-2 text-slate-400">{a.allotment_date}</span>
                    <p className="text-[10px] font-mono text-slate-500 truncate">
                      {a.hoa_accounting} {a.memo_no ? `· Memo ${a.memo_no}` : ""}
                    </p>
                  </div>
                  <span className="font-mono font-semibold text-sky-700 shrink-0">
                    {formatINR(a.net_allotted)}
                  </span>
                </div>
              ))
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
