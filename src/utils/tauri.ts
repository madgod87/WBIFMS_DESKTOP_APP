/**
 * Lightweight runtime bridge for Tauri v2 desktop features, cross-tab sync,
 * and custom download directory persistence.
 */

export const DOWNLOAD_DIR_STORAGE_KEY = "wbifms_download_dir_v1";
const SYNC_CHANNEL_NAME = "wbifms_sync";

interface TauriInternals {
  invoke: <T = unknown>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
}

function getTauriInternals(): TauriInternals | null {
  if (typeof window === "undefined") return null;
  const w = window as unknown as { __TAURI_INTERNALS__?: TauriInternals };
  return w.__TAURI_INTERNALS__ && typeof w.__TAURI_INTERNALS__.invoke === "function"
    ? w.__TAURI_INTERNALS__
    : null;
}

export function isTauriRuntime(): boolean {
  return getTauriInternals() !== null;
}

export function isEmbeddedInTabShell(): boolean {
  if (typeof window === "undefined") return false;
  try {
    const params = new URLSearchParams(window.location.search);
    return params.get("embedded") === "1" && window.parent !== window;
  } catch {
    return false;
  }
}

export function shouldRenderTabShell(): boolean {
  if (typeof window === "undefined") return false;
  try {
    const params = new URLSearchParams(window.location.search);
    if (params.get("embedded") === "1") return false;
    return params.get("shell") === "1" || isTauriRuntime();
  } catch {
    return false;
  }
}

export function getCachedDownloadDir(): string {
  try {
    return (localStorage.getItem(DOWNLOAD_DIR_STORAGE_KEY) || "").trim();
  } catch {
    return "";
  }
}

export function setCachedDownloadDir(dir: string): void {
  try {
    const clean = (dir || "").trim();
    if (clean) {
      localStorage.setItem(DOWNLOAD_DIR_STORAGE_KEY, clean);
    } else {
      localStorage.removeItem(DOWNLOAD_DIR_STORAGE_KEY);
    }
  } catch {
    // ignore storage errors
  }
}

/**
 * Opens the native OS folder picker when running inside Tauri v2.
 * Returns null if cancelled or not running in Tauri.
 */
export async function pickNativeFolder(initialDir?: string): Promise<string | null> {
  const tauri = getTauriInternals();
  if (!tauri) return null;
  try {
    const selected = await tauri.invoke<string | null>("pick_download_folder", {
      initialDir: initialDir?.trim() || null,
    });
    return selected && selected.trim() ? selected.trim() : null;
  } catch (err) {
    console.warn("Native folder picker error:", err);
    return null;
  }
}

/**
 * Opens a WBIFMS URL in a new native Tauri window (for multi-monitor workflows).
 */
export async function openNativeWindow(url: string, title?: string): Promise<boolean> {
  const tauri = getTauriInternals();
  if (!tauri) return false;
  try {
    await tauri.invoke("open_new_window", { url, title: title || "WBIFMS Bill & Allotment Manager" });
    return true;
  } catch (err) {
    console.warn("open_new_window failed:", err);
    return false;
  }
}

/**
 * Requests the parent TabShell (if running inside a multi-tab iframe) to open an internal URL as a new tab.
 * Returns true if handled by the shell.
 */
export function requestOpenInAppTab(url: string, title?: string): boolean {
  if (!isEmbeddedInTabShell()) return false;
  try {
    const parsed = new URL(url, window.location.origin);
    if (parsed.origin !== window.location.origin) return false;
    window.parent.postMessage(
      {
        type: "wbifms:open-tab",
        url: parsed.pathname + parsed.search,
        title: title || "",
      },
      window.location.origin
    );
    return true;
  } catch {
    return false;
  }
}

/**
 * Updates the tab title shown in the parent TabShell.
 */
export function notifyShellTabTitle(title: string): void {
  if (!isEmbeddedInTabShell()) return;
  try {
    window.parent.postMessage(
      { type: "wbifms:tab-title", title },
      window.location.origin
    );
  } catch {
    // ignore
  }
}

/**
 * Broadcasts a lightweight sync ping across all open tabs (both TabShell iframes and browser tabs).
 */
export function broadcastDataChanged(source?: string): void {
  try {
    if (typeof BroadcastChannel !== "undefined") {
      const ch = new BroadcastChannel(SYNC_CHANNEL_NAME);
      ch.postMessage({ type: "data-changed", source: source || "app", ts: Date.now() });
      ch.close();
    }
  } catch {
    // ignore
  }
}

export function subscribeDataChanged(cb: () => void): () => void {
  if (typeof BroadcastChannel === "undefined") return () => {};
  try {
    const ch = new BroadcastChannel(SYNC_CHANNEL_NAME);
    ch.onmessage = (ev) => {
      if (ev.data && ev.data.type === "data-changed") cb();
    };
    return () => {
      try {
        ch.close();
      } catch {
        // ignore
      }
    };
  } catch {
    return () => {};
  }
}
