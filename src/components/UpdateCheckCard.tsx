import React, { useState } from "react";
import {
  ArrowDownToLine,
  Check,
  CheckCircle2,
  Copy,
  ExternalLink,
  Loader2,
  RefreshCw,
  Smartphone,
  Monitor,
  Globe,
} from "lucide-react";
import { api } from "../api/client";
import type { UpdateCheckResponse } from "../types/wbifms";
import { detectAppVariant } from "../utils/tauri";

interface UpdateCheckCardProps {
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}

function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "";
  const mb = bytes / (1024 * 1024);
  if (mb >= 1) return `${mb.toFixed(1)} MB`;
  const kb = bytes / 1024;
  return `${Math.round(kb)} KB`;
}

function variantLabel(variant: string, platform?: string): string {
  if (variant === "android" || platform === "android") return "Android App (APK)";
  if (variant === "tauri") {
    return platform === "linux" ? "Tauri Desktop (Linux)" : "Tauri Desktop (Windows)";
  }
  return platform === "linux" ? "Browser App (Linux)" : "Browser App (Windows)";
}

export const UpdateCheckCard: React.FC<UpdateCheckCardProps> = ({ onNotify }) => {
  const variant = detectAppVariant();
  const [checking, setChecking] = useState(false);
  const [result, setResult] = useState<UpdateCheckResponse | null>(null);
  const [error, setError] = useState("");
  const [copied, setCopied] = useState(false);

  const handleCheck = async () => {
    setChecking(true);
    setError("");
    try {
      const res = await api.checkForUpdate(variant);
      setResult(res);
      if (res.update_available) {
        onNotify(
          `Update v${res.latest_version} is available for ${variantLabel(res.variant, res.platform)}!`,
          "info"
        );
      } else {
        onNotify(`You are already on the latest version (v${res.current_version}).`, "success");
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setError(msg);
      onNotify(msg, "error");
    } finally {
      setChecking(false);
    }
  };

  const handleCopyUrl = async (url: string) => {
    if (!url) return;
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(url);
      } else {
        const ta = document.createElement("textarea");
        ta.value = url;
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.focus();
        ta.select();
        document.execCommand("copy");
        document.body.removeChild(ta);
      }
      setCopied(true);
      onNotify("Download link copied.", "success");
      window.setTimeout(() => setCopied(false), 3000);
    } catch {
      onNotify("Could not copy automatically. Long-press the Download Update link.", "info");
    }
  };

  const VariantIcon =
    variant === "android" ? Smartphone : variant === "tauri" ? Monitor : Globe;

  return (
    <div className="bg-white rounded-xl border border-slate-200 shadow-xs p-5 space-y-3.5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2.5 min-w-0">
          <div className="w-9 h-9 rounded-lg bg-teal-50 border border-teal-200 flex items-center justify-center shrink-0">
            <VariantIcon className="w-4.5 h-4.5 text-teal-700" />
          </div>
          <div className="min-w-0">
            <h3 className="text-sm font-bold text-slate-900">
              App Updates ({variantLabel(variant, result?.platform)})
            </h3>
            <p className="text-[11px] text-slate-500">
              {result
                ? `Installed: v${result.current_version} · Latest: v${result.latest_version}`
                : "Checks GitHub Releases for the matching update file for this device (Windows, Linux, Browser & Android)."}
            </p>
          </div>
        </div>
        <button
          type="button"
          disabled={checking}
          onClick={() => void handleCheck()}
          className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-slate-900 hover:bg-slate-800 text-white text-xs font-semibold disabled:opacity-60 shrink-0"
        >
          {checking ? (
            <Loader2 className="w-3.5 h-3.5 animate-spin" />
          ) : (
            <RefreshCw className="w-3.5 h-3.5" />
          )}
          {checking ? "Checking..." : "Check for Updates"}
        </button>
      </div>

      {error && (
        <div className="rounded-lg bg-red-50 border border-red-200 px-3 py-2 text-xs text-red-900">
          {error}
        </div>
      )}

      {result && !result.update_available && (
        <div className="rounded-lg bg-emerald-50 border border-emerald-200 px-3.5 py-2.5 text-xs text-emerald-950 flex flex-wrap items-center justify-between gap-2">
          <span className="inline-flex items-center gap-1.5 font-semibold">
            <CheckCircle2 className="w-4 h-4 text-emerald-700 shrink-0" />
            You are up to date on v{result.current_version}!
          </span>
          <a
            href={result.release_url}
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1 text-[11px] font-semibold text-emerald-800 hover:underline"
          >
            Release Notes
            <ExternalLink className="w-3 h-3" />
          </a>
        </div>
      )}

      {result && result.update_available && (
        <div className="rounded-xl bg-gradient-to-r from-amber-50 to-emerald-50 border border-emerald-300 p-4 space-y-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <div className="text-xs font-bold text-slate-900">
                New Update Available: <span className="text-teal-800">v{result.latest_version}</span>{" "}
                <span className="text-slate-500 font-normal">(current: v{result.current_version})</span>
              </div>
              {result.asset_name && (
                <div className="text-[11px] font-mono text-slate-700 mt-0.5 break-all">
                  {result.asset_name}
                  {result.asset_size_bytes > 0 ? ` · ${formatBytes(result.asset_size_bytes)}` : ""}
                </div>
              )}
            </div>
            <a
              href={result.release_url}
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1 text-[11px] font-semibold text-slate-700 hover:text-slate-900 underline"
            >
              View Release
              <ExternalLink className="w-3 h-3" />
            </a>
          </div>

          {result.release_notes && (
            <p className="text-[11px] text-slate-700 leading-relaxed whitespace-pre-line bg-white/70 border border-slate-200/80 rounded-lg p-2.5 max-h-28 overflow-y-auto">
              {result.release_notes}
            </p>
          )}

          <div className="flex flex-wrap items-center gap-2 pt-0.5">
            <a
              href={result.download_url}
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-teal-700 hover:bg-teal-800 text-white text-xs font-semibold shadow-sm"
            >
              <ArrowDownToLine className="w-3.5 h-3.5" />
              Download Update ({variant === "android" ? "APK" : result.platform === "linux" ? "Linux" : "EXE"})
            </a>
            <button
              type="button"
              onClick={() => void handleCopyUrl(result.download_url)}
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg bg-white hover:bg-slate-50 text-slate-800 border border-slate-300 text-xs font-medium"
            >
              {copied ? (
                <>
                  <Check className="w-3.5 h-3.5 text-emerald-700" />
                  Link Copied
                </>
              ) : (
                <>
                  <Copy className="w-3.5 h-3.5" />
                  Copy Download Link
                </>
              )}
            </button>
          </div>
          {variant === "android" && (
            <p className="text-[10.5px] text-slate-600">
              Tip: If Android does not start the APK download directly, tap <strong>Copy Download Link</strong> and open it in Chrome to download and install in-place without losing data.
            </p>
          )}
        </div>
      )}
    </div>
  );
};
