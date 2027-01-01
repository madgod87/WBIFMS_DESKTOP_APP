import React, { useCallback, useEffect, useRef, useState } from "react";
import { Plus, X, ExternalLink, Layers } from "lucide-react";
import { isTauriRuntime, openNativeWindow } from "../utils/tauri";

interface WorkspaceTab {
  id: string;
  title: string;
  url: string; // relative path + search, always includes embedded=1
}

function makeEmbeddedUrl(rawUrl: string): string {
  try {
    const parsed = new URL(rawUrl, window.location.origin);
    if (parsed.pathname.startsWith("/api/")) {
      return parsed.pathname + parsed.search;
    }
    parsed.searchParams.delete("shell");
    parsed.searchParams.set("embedded", "1");
    return parsed.pathname + parsed.search;
  } catch {
    return "/?embedded=1&tab=overview";
  }
}

function labelFromUrl(rawUrl: string): string {
  try {
    const parsed = new URL(rawUrl, window.location.origin);
    if (parsed.pathname.startsWith("/api/allotments/pdf")) {
      return "Allotment PDF";
    }
    if (parsed.pathname.startsWith("/api/bills/sanction-pdf")) {
      return "Sanction Order PDF";
    }
    if (parsed.pathname.startsWith("/api/")) {
      return "Document Preview";
    }
    const tab = parsed.searchParams.get("tab") || "overview";
    const fy = parsed.searchParams.get("fy");
    const report = parsed.searchParams.get("report");
    const names: Record<string, string> = {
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
    const base = report ? `Report: ${report}` : names[tab] || "WBIFMS";
    return fy && fy !== "ALL" ? `${base} (${fy})` : base;
  } catch {
    return "Dashboard";
  }
}

let tabCounter = 1;

export const TabShell: React.FC = () => {
  const initialUrl = makeEmbeddedUrl(window.location.href);
  const [tabs, setTabs] = useState<WorkspaceTab[]>([
    {
      id: `tab-${tabCounter++}`,
      title: labelFromUrl(initialUrl),
      url: initialUrl,
    },
  ]);
  const [activeId, setActiveId] = useState<string>(tabs[0].id);
  const tabsRef = useRef<WorkspaceTab[]>(tabs);
  const activeIdRef = useRef<string>(activeId);
  const iframeRefs = useRef<Record<string, HTMLIFrameElement | null>>({});

  useEffect(() => {
    tabsRef.current = tabs;
  }, [tabs]);

  useEffect(() => {
    activeIdRef.current = activeId;
  }, [activeId]);

  const addTab = useCallback((rawUrl = "/?tab=overview", title?: string) => {
    const url = makeEmbeddedUrl(rawUrl);
    const id = `tab-${tabCounter++}`;
    const newTab: WorkspaceTab = {
      id,
      title: title?.trim() || labelFromUrl(url),
      url,
    };
    setTabs((prev) => [...prev, newTab]);
    setActiveId(id);
  }, []);

  const closeTab = useCallback((id: string) => {
    setTabs((prev) => {
      if (prev.length <= 1) return prev;
      const idx = prev.findIndex((t) => t.id === id);
      const next = prev.filter((t) => t.id !== id);
      if (activeIdRef.current === id) {
        const fallback = next[Math.min(idx, next.length - 1)] || next[0];
        if (fallback) setActiveId(fallback.id);
      }
      delete iframeRefs.current[id];
      return next;
    });
  }, []);

  const popOutTab = useCallback(async (tab: WorkspaceTab) => {
    try {
      const full = new URL(tab.url, window.location.origin);
      full.searchParams.delete("embedded");
      full.searchParams.set("shell", "1");
      if (isTauriRuntime()) {
        const ok = await openNativeWindow(full.toString(), tab.title);
        if (ok) return;
      }
      window.open(full.toString(), "_blank", "noopener,noreferrer");
    } catch {
      // ignore
    }
  }, []);

  // Listen to messages from embedded tab iframes & Tauri on_new_window redirects
  useEffect(() => {
    const handler = (event: MessageEvent) => {
      if (event.origin !== window.location.origin) return;
      const data = event.data as
        | { type?: string; url?: string; title?: string }
        | null;
      if (!data || typeof data !== "object") return;

      if (data.type === "wbifms:open-tab" && data.url) {
        addTab(data.url, data.title);
        return;
      }

      if (data.type === "wbifms:tab-title" && data.title) {
        const matchEntry = Object.entries(iframeRefs.current).find(
          ([, el]) => el && el.contentWindow === event.source
        );
        if (matchEntry) {
          const [matchedId] = matchEntry;
          setTabs((prev) =>
            prev.map((t) =>
              t.id === matchedId && t.title !== data.title
                ? { ...t, title: data.title as string }
                : t
            )
          );
        }
      }
    };
    const customHandler = (event: Event) => {
      const detail = (event as CustomEvent<{ url?: string; title?: string }>).detail;
      if (detail?.url) {
        addTab(detail.url, detail.title);
      }
    };
    window.addEventListener("message", handler);
    window.addEventListener("wbifms:open-tab", customHandler);
    return () => {
      window.removeEventListener("message", handler);
      window.removeEventListener("wbifms:open-tab", customHandler);
    };
  }, [addTab]);

  // Tab keyboard shortcuts: Ctrl+T (new), Ctrl+W (close), Ctrl+Tab (cycle), Ctrl+1..9
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey)) return;
      const key = e.key.toLowerCase();
      if (key === "t") {
        e.preventDefault();
        addTab("/?tab=overview");
      } else if (key === "w" && tabsRef.current.length > 1) {
        e.preventDefault();
        closeTab(activeIdRef.current);
      } else if (key === "tab") {
        e.preventDefault();
        const cur = tabsRef.current;
        const idx = cur.findIndex((t) => t.id === activeIdRef.current);
        const step = e.shiftKey ? -1 : 1;
        const nextIdx = (idx + step + cur.length) % cur.length;
        setActiveId(cur[nextIdx].id);
      } else if (/^[1-9]$/.test(key)) {
        const idx = Number(key) - 1;
        if (tabsRef.current[idx]) {
          e.preventDefault();
          setActiveId(tabsRef.current[idx].id);
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [addTab, closeTab]);

  return (
    <div className="h-[100dvh] w-screen flex flex-col overflow-hidden bg-[#06131A]">
      {/* Multi-Tab Bar */}
      <header
        className="shrink-0 bg-gradient-to-r from-[#06131A] via-[#0B222D] to-[#081A24] border-b border-teal-900/60 select-none print:hidden"
        style={{
          paddingTop: "env(safe-area-inset-top, 0px)",
          paddingLeft: "env(safe-area-inset-left, 0px)",
          paddingRight: "env(safe-area-inset-right, 0px)",
        }}
      >
        <div className="h-11 sm:h-10 flex items-center px-1.5 sm:px-2 gap-1">
          <div className="hidden md:flex items-center gap-1.5 pl-1 pr-2 mr-1 border-r border-white/10 shrink-0">
            <img src="/app_icon.png" alt="WBIFMS" className="w-5 h-5 rounded-sm" />
            <span className="text-[11px] font-bold tracking-wide text-teal-200">
              WBIFMS
            </span>
          </div>

          <div className="flex-1 flex items-center gap-1 overflow-x-auto no-scrollbar min-w-0">
            {tabs.map((tab) => {
              const isActive = tab.id === activeId;
              return (
                <div
                  key={tab.id}
                  onClick={() => setActiveId(tab.id)}
                  onAuxClick={(e) => {
                    if (e.button === 1 && tabs.length > 1) {
                      e.preventDefault();
                      closeTab(tab.id);
                    }
                  }}
                  title={tab.title}
                  className={`group flex items-center gap-1.5 h-9 sm:h-8 px-2.5 sm:px-3 rounded-t-lg text-xs cursor-pointer transition-colors shrink-0 max-w-[180px] sm:max-w-[240px] border-t border-x ${
                    isActive
                      ? "bg-[#F2F6F8] text-slate-900 border-teal-400/50 font-semibold shadow-sm"
                      : "bg-white/5 text-slate-300 border-transparent hover:bg-white/10 hover:text-white"
                  }`}
                >
                  <Layers
                    className={`w-3 h-3 shrink-0 ${
                      isActive ? "text-teal-700" : "text-teal-400/70"
                    }`}
                  />
                  <span className="truncate flex-1">{tab.title}</span>
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      popOutTab(tab);
                    }}
                    title="Open tab in separate window"
                    className={`compact-control hidden sm:inline-flex p-0.5 rounded opacity-0 group-hover:opacity-100 transition-opacity ${
                      isActive
                        ? "hover:bg-slate-200 text-slate-500"
                        : "hover:bg-white/20 text-slate-300"
                    }`}
                  >
                    <ExternalLink className="w-2.5 h-2.5" />
                  </button>
                  {tabs.length > 1 && (
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        closeTab(tab.id);
                      }}
                      aria-label={`Close ${tab.title}`}
                      title="Close tab (Ctrl+W)"
                      className={`compact-control p-1 sm:p-0.5 rounded transition-colors ${
                        isActive
                          ? "hover:bg-red-100 text-slate-500 hover:text-red-700"
                          : "hover:bg-white/20 text-slate-400 hover:text-white"
                      }`}
                    >
                      <X className="w-3.5 h-3.5 sm:w-3 sm:h-3" />
                    </button>
                  )}
                </div>
              );
            })}
          </div>

          <button
            type="button"
            onClick={() => addTab("/?tab=overview")}
            aria-label="Open new tab"
            title="Open new tab (Ctrl+T)"
            className="compact-control h-8 w-8 sm:h-7 sm:w-7 rounded-lg bg-teal-600/25 hover:bg-teal-500/40 text-teal-100 border border-teal-500/40 flex items-center justify-center shrink-0 transition-colors"
          >
            <Plus className="w-4 h-4" />
          </button>
        </div>
      </header>

      {/* Independent state-preserving tab panes */}
      <div className="relative flex-1 min-h-0 bg-[#F2F6F8]">
        {tabs.map((tab) => {
          const isActive = tab.id === activeId;
          return (
            <iframe
              key={tab.id}
              ref={(el) => {
                iframeRefs.current[tab.id] = el;
              }}
              src={tab.url}
              title={tab.title}
              className="w-full h-full border-0 bg-[#F2F6F8]"
              style={{ display: isActive ? "block" : "none" }}
            />
          );
        })}
      </div>
    </div>
  );
};
