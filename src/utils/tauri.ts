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

interface WbifmsAndroidBridge {
  saveBase64File: (base64Data: string, filename: string, mimeType: string) => string;
  saveAndOpenBase64File: (base64Data: string, filename: string, mimeType: string) => string;
  printHtml: (html: string, jobName: string) => string;
  printCurrentPage: (jobName: string) => string;
}

function getAndroidBridge(): WbifmsAndroidBridge | null {
  if (typeof window === "undefined") return null;
  try {
    const w = window as unknown as { WbifmsAndroid?: WbifmsAndroidBridge };
    if (w.WbifmsAndroid && typeof w.WbifmsAndroid.saveBase64File === "function") {
      return w.WbifmsAndroid;
    }
    if (window.parent && window.parent !== window) {
      const p = window.parent as unknown as { WbifmsAndroid?: WbifmsAndroidBridge };
      if (p.WbifmsAndroid && typeof p.WbifmsAndroid.saveBase64File === "function") {
        return p.WbifmsAndroid;
      }
    }
  } catch {
    // ignore cross-origin access errors
  }
  return null;
}

export function isAndroidNativeBridge(): boolean {
  return getAndroidBridge() !== null;
}

export function isAndroidDevice(): boolean {
  if (typeof navigator === "undefined") return false;
  return isAndroidNativeBridge() || /Android/i.test(navigator.userAgent || "");
}

export type AppVariant = "android" | "tauri" | "desktop";

export function detectAppVariant(): AppVariant {
  if (isAndroidDevice()) return "android";
  if (isTauriRuntime()) return "tauri";
  return "desktop";
}

function blobToBase64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onloadend = () => {
      const result = typeof reader.result === "string" ? reader.result : "";
      const commaIdx = result.indexOf(",");
      resolve(commaIdx >= 0 ? result.slice(commaIdx + 1) : result);
    };
    reader.onerror = () => reject(new Error("Failed encoding file for Android download."));
    reader.readAsDataURL(blob);
  });
}

/**
 * Saves a Blob directly to Android's Downloads/WBIFMS/ folder via MediaStore
 * (and optionally opens it immediately in the device's viewer app).
 * Returns the saved display path if handled, or null if not running in the Android APK.
 */
export async function saveFileOnAndroid(
  blob: Blob,
  filename: string,
  openAfter = false
): Promise<string | null> {
  const bridge = getAndroidBridge();
  if (!bridge) return null;
  const mime = blob.type || "application/octet-stream";
  const b64 = await blobToBase64(blob);
  const rawRes = openAfter
    ? bridge.saveAndOpenBase64File(b64, filename, mime)
    : bridge.saveBase64File(b64, filename, mime);
  try {
    const parsed = JSON.parse(rawRes) as { ok?: boolean; saved?: string; error?: string };
    if (parsed.ok) {
      const savedPath = parsed.saved || filename;
      window.dispatchEvent(
        new CustomEvent("wbifms:download-saved", {
          detail: { saved_path: savedPath, filename },
        })
      );
      return savedPath;
    }
    throw new Error(parsed.error || "Android file save failed.");
  } catch (err) {
    if (err instanceof SyntaxError) return filename;
    throw err;
  }
}

/**
 * Opens Android's native Print / Save-as-PDF sheet for standalone HTML content.
 */
export function printHtmlOnAndroid(html: string, jobName: string): boolean {
  const bridge = getAndroidBridge();
  if (!bridge || typeof bridge.printHtml !== "function") return false;
  try {
    const raw = bridge.printHtml(html, jobName || "WBIFMS Document");
    const parsed = JSON.parse(raw) as { ok?: boolean };
    return Boolean(parsed.ok);
  } catch {
    return false;
  }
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
