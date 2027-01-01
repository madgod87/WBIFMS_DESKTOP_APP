import React, { useCallback, useEffect, useState } from "react";
import {
  Cloud,
  CloudOff,
  RefreshCw,
  Upload,
  Download,
  CheckCircle2,
  AlertTriangle,
  Link2,
  Unlink,
  Lock,
  Loader2,
  Save,
  History,
  Copy,
  Check,
  Shield,
  BookOpen,
  ChevronDown,
  ChevronUp,
} from "lucide-react";
import { api } from "../api/client";
import type { GdrivePublicStatus, GdriveSnapshotInfo, UserRole } from "../types/wbifms";

interface GoogleDriveSyncCardProps {
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onDataChanged: () => void;
  currentUserRole?: UserRole | null;
}

type DriveScope = "drive.appdata" | "drive.file" | "drive.readonly";

export const GoogleDriveSyncCard: React.FC<GoogleDriveSyncCardProps> = ({
  onNotify,
  onDataChanged,
  currentUserRole,
}) => {
  const isViewer = currentUserRole === "viewer";
  const canManageOAuth = currentUserRole === "admin" || currentUserRole === null;
  const [status, setStatus] = useState<GdrivePublicStatus | null>(null);
  const [clientId, setClientId] = useState("");
  const [clientSecret, setClientSecret] = useState("");
  const [scope, setScope] = useState<DriveScope>(isViewer ? "drive.readonly" : "drive.file");
  const [sharedFolderId, setSharedFolderId] = useState("");
  const [autoFetch, setAutoFetch] = useState(true);
  const [autoBackup, setAutoBackup] = useState(!isViewer);
  const [encryptBackup, setEncryptBackup] = useState(false);
  const [keepSnapshots, setKeepSnapshots] = useState(5);
  const [backupPassword, setBackupPassword] = useState("");
  const [manualCode, setManualCode] = useState("");
  const [showManualAuth, setShowManualAuth] = useState(false);
  const [snapshots, setSnapshots] = useState<GdriveSnapshotInfo[]>([]);
  const [saving, setSaving] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [lastAuthUrl, setLastAuthUrl] = useState("");
  const [copiedAuthUrl, setCopiedAuthUrl] = useState(false);
  const [copiedFolderId, setCopiedFolderId] = useState(false);
  const [showGuide, setShowGuide] = useState(false);
  const [guideTab, setGuideTab] = useState<"full" | "viewer" | "encryption">(
    isViewer ? "viewer" : "full"
  );

  const isReadOnlyMode = isViewer || scope === "drive.readonly";

  const copyText = async (text: string, label: string, onDone: (v: boolean) => void) => {
    if (!text) return;
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(text);
      } else {
        const ta = document.createElement("textarea");
        ta.value = text;
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.focus();
        ta.select();
        document.execCommand("copy");
        document.body.removeChild(ta);
      }
      onDone(true);
      onNotify(`${label} copied.`, "success");
      setTimeout(() => onDone(false), 3000);
    } catch {
      onNotify(`Could not copy automatically. Long-press to copy ${label}.`, "info");
    }
  };

  const applyStatus = useCallback(
    (st: GdrivePublicStatus) => {
      setStatus(st);
      setClientId(canManageOAuth ? st.client_id || "" : "");
      const normScope: DriveScope =
        isViewer || st.scope === "drive.readonly"
          ? "drive.readonly"
          : st.scope === "drive.file"
          ? "drive.file"
          : "drive.appdata";
      setScope(normScope);
      setSharedFolderId(st.shared_folder_id || "");
      setAutoFetch(st.auto_fetch_on_open);
      setAutoBackup(normScope === "drive.readonly" ? false : st.auto_backup_on_change);
      setEncryptBackup(st.encrypt_cloud_backup);
      setKeepSnapshots(st.keep_snapshots || 5);
    },
    [isViewer, canManageOAuth]
  );

  const loadStatus = useCallback(async () => {
    try {
      const st = await api.gdriveStatus();
      applyStatus(st);
      if (st.connected) {
        api.gdriveListSnapshots().then(setSnapshots).catch(() => {});
      } else {
        setSnapshots([]);
      }
    } catch {
      // ignore if unreachable
    }
  }, [applyStatus]);

  useEffect(() => {
    loadStatus();
  }, [loadStatus]);

  const buildPayload = () => {
    const effectiveScope: DriveScope = isViewer ? "drive.readonly" : scope;
    return {
      client_id: canManageOAuth ? clientId.trim() : "",
      client_secret:
        canManageOAuth && clientSecret.trim() ? clientSecret.trim() : undefined,
      scope: effectiveScope,
      auto_fetch_on_open: autoFetch,
      auto_backup_on_change: effectiveScope === "drive.readonly" ? false : autoBackup,
      encrypt_cloud_backup: encryptBackup,
      keep_snapshots: keepSnapshots,
      shared_folder_id: sharedFolderId.trim(),
    };
  };

  const handleSaveConfig = async (e?: React.FormEvent) => {
    e?.preventDefault();
    setSaving(true);
    try {
      const st = await api.gdriveSaveConfig(buildPayload());
      applyStatus(st);
      setClientSecret("");
      onNotify("Google Drive sync settings saved.", "success");
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setSaving(false);
    }
  };

  const handleConnect = async () => {
    setBusy("connect");
    try {
      if (canManageOAuth && !clientId.trim()) {
        onNotify("Enter and save your Google OAuth Client ID first.", "error");
        return;
      }
      if (!canManageOAuth && !status?.configured) {
        onNotify(
          "Google OAuth credentials have not been configured yet. Please contact your Administrator.",
          "error"
        );
        return;
      }
      if (isReadOnlyMode && !sharedFolderId.trim()) {
        onNotify("Enter the Shared Folder ID (or Google Drive folder link) for Read-Only Viewer Mode.", "error");
        return;
      }
      const saved = await api.gdriveSaveConfig(buildPayload());
      applyStatus(saved);
      setClientSecret("");

      const redirectUri = `${window.location.origin}/api/gdrive/oauth/callback`;
      const started = await api.gdriveAuthStart(redirectUri);
      setLastAuthUrl(started.auth_url);
      setShowManualAuth(true);
      onNotify(
        "Browser opened for Google sign-in. On Android, copy the sign-in link and open it in Chrome, then paste the callback URL or code below.",
        "info"
      );
      let attempts = 0;
      const timer = setInterval(async () => {
        attempts += 1;
        try {
          const cur = await api.gdriveStatus();
          if (cur.connected) {
            clearInterval(timer);
            applyStatus(cur);
            onNotify(
              `Connected to Google Drive${cur.account_email ? ` (${cur.account_email})` : ""}!`,
              "success"
            );
            api.gdriveListSnapshots().then(setSnapshots).catch(() => {});
          }
        } catch {
          // ignore
        }
        if (attempts >= 30) clearInterval(timer);
      }, 2000);
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setBusy(null);
    }
  };

  const handleCompleteManual = async () => {
    if (!manualCode.trim()) return;
    setBusy("complete");
    try {
      const st = await api.gdriveAuthComplete(manualCode.trim());
      applyStatus(st);
      setManualCode("");
      setShowManualAuth(false);
      onNotify("Google Drive connected successfully!", "success");
      api.gdriveListSnapshots().then(setSnapshots).catch(() => {});
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setBusy(null);
    }
  };

  const handleDisconnect = async () => {
    if (
      !window.confirm(
        "Disconnect Google Drive from this device? (Your existing backups on Google Drive are NOT deleted.)"
      )
    ) {
      return;
    }
    setBusy("disconnect");
    try {
      const st = await api.gdriveDisconnect();
      applyStatus(st);
      setSnapshots([]);
      onNotify("Google Drive disconnected.", "info");
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setBusy(null);
    }
  };

  const handleBackupNow = async () => {
    if (isReadOnlyMode) {
      onNotify("Upload is disabled in Read-Only Viewer Mode.", "error");
      return;
    }
    if (encryptBackup && backupPassword.trim().length < 6) {
      onNotify(
        "Enter your backup password (min 6 characters) before uploading an encrypted cloud backup.",
        "error"
      );
      return;
    }
    setBusy("backup");
    try {
      const res = await api.gdriveBackup(encryptBackup ? backupPassword.trim() : undefined);
      onNotify(res.message, "success");
      await loadStatus();
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setBusy(null);
    }
  };

  const handleRestore = async (snap?: GdriveSnapshotInfo) => {
    const label = snap ? snap.name : "the latest Google Drive backup";
    if (
      !window.confirm(
        `Restore ${label}?\n\nA local safety backup of your current database will be saved automatically before restoring.`
      )
    ) {
      return;
    }
    const needsPw = snap ? snap.encrypted : encryptBackup;
    if (needsPw && !backupPassword.trim()) {
      onNotify("Enter the backup password to decrypt this Google Drive backup.", "error");
      return;
    }
    setBusy(snap ? `restore-${snap.file_id}` : "restore");
    try {
      const res = await api.gdriveRestore({
        file_id: snap?.file_id,
        encrypted: snap?.encrypted,
        password: backupPassword.trim() || undefined,
      });
      onNotify(res.message, "success");
      onDataChanged();
      await loadStatus();
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setBusy(null);
    }
  };

  const handleCheckSync = async () => {
    setBusy("check");
    try {
      const res = await api.gdriveCheckOnOpen();
      if (res.state === "fetched") {
        onNotify(res.message, "success");
        onDataChanged();
      } else if (res.state === "conflict" || res.state === "needs_password") {
        onNotify(res.message, "info");
      } else if (res.state === "offline" || res.state === "error") {
        onNotify(res.message, "error");
      } else {
        onNotify(res.message || "Sync check complete.", "success");
      }
      await loadStatus();
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setBusy(null);
    }
  };

  const connected = Boolean(status?.connected);

  return (
    <div className="bg-white rounded-xl border border-slate-200 shadow-xs p-5 space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2.5">
          {connected ? (
            <Cloud className="w-5 h-5 text-teal-700" />
          ) : (
            <CloudOff className="w-5 h-5 text-slate-400" />
          )}
          <div>
            <h3 className="text-sm font-bold text-slate-900">
              Google Drive Auto-Backup &amp; Cross-OS Sync
            </h3>
            <p className="text-[11px] text-slate-500">
              {isReadOnlyMode
                ? "Read-Only Viewer Mode: download latest backups from a shared Drive folder (uploads strictly blocked)."
                : "Free offline-first backup across Windows, Linux, Browser & Android with optional WBENC2 encryption."}
            </p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          {isReadOnlyMode && (
            <span className="inline-flex items-center gap-1 text-[11px] font-semibold px-2.5 py-1 rounded-full border bg-amber-50 text-amber-900 border-amber-300">
              <Shield className="w-3.5 h-3.5" />
              View-Only (Download Only)
            </span>
          )}
          <span
            className={`inline-flex items-center gap-1.5 text-xs font-semibold px-2.5 py-1 rounded-full border ${
              connected
                ? "bg-emerald-50 text-emerald-800 border-emerald-200"
                : "bg-slate-100 text-slate-600 border-slate-200"
            }`}
          >
            {connected ? (
              <>
                <CheckCircle2 className="w-3.5 h-3.5" />
                Connected{status?.account_email ? ` (${status.account_email})` : ""}
              </>
            ) : (
              "Not connected"
            )}
          </span>
        </div>
      </div>

      <form onSubmit={handleSaveConfig} className="space-y-3">
        {canManageOAuth ? (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Google OAuth Client ID
              </label>
              <input
                value={clientId}
                onChange={(e) => setClientId(e.target.value)}
                placeholder="xxxxxxxxxxxx-xxxxxxxx.apps.googleusercontent.com"
                className="w-full px-3 py-2 text-xs font-mono bg-white text-slate-900 border border-slate-300 rounded-lg"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Client Secret (optional — for Desktop OAuth credentials)
              </label>
              <input
                type="password"
                value={clientSecret}
                onChange={(e) => setClientSecret(e.target.value)}
                placeholder={
                  status?.has_client_secret
                    ? "Stored securely (leave blank to keep)"
                    : "Leave blank for PKCE-only / Android clients"
                }
                className="w-full px-3 py-2 text-xs font-mono bg-white text-slate-900 border border-slate-300 rounded-lg"
              />
            </div>
          </div>
        ) : (
          <div className="rounded-lg border border-slate-200 bg-slate-50 px-3 py-2.5 flex flex-wrap items-center justify-between gap-2 text-xs">
            <div className="flex items-center gap-2 text-slate-700">
              <Lock className="w-3.5 h-3.5 text-slate-500 shrink-0" />
              <span>
                Google OAuth <strong>Client ID &amp; Client Secret</strong> are managed by the Administrator and hidden for {currentUserRole === "operator" ? "Operators" : "Viewers"}.
              </span>
            </div>
            <span
              className={`text-[10px] font-bold uppercase px-2 py-0.5 rounded-full border shrink-0 ${
                status?.configured
                  ? "bg-emerald-50 text-emerald-800 border-emerald-200"
                  : "bg-amber-50 text-amber-800 border-amber-200"
              }`}
            >
              {status?.configured ? "Configured" : "Not configured"}
            </span>
          </div>
        )}

        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Drive Storage Mode / Scope
            </label>
            <select
              value={isViewer ? "drive.readonly" : scope}
              disabled={isViewer}
              onChange={(e) => {
                const next = e.target.value as DriveScope;
                setScope(next);
                if (next === "drive.readonly") setAutoBackup(false);
              }}
              className="w-full px-3 py-2 text-xs bg-white text-slate-900 border border-slate-300 rounded-lg disabled:bg-slate-100"
            >
              <option value="drive.file">
                Visible &quot;WBIFMS Backups&quot; Folder (Full Power + Shareable)
              </option>
              <option value="drive.appdata">
                App Data Folder (Hidden &amp; Private — Single Owner Only)
              </option>
              <option value="drive.readonly">
                Read-Only Viewer Mode (drive.readonly — Download Only)
              </option>
            </select>
          </div>

          {isReadOnlyMode ? (
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Shared Folder ID (or Google Drive Folder Link) *
              </label>
              <input
                value={sharedFolderId}
                onChange={(e) => setSharedFolderId(e.target.value)}
                placeholder="Paste Folder ID or https://drive.google.com/drive/folders/..."
                className="w-full px-3 py-2 text-xs font-mono bg-white text-slate-900 border border-slate-300 rounded-lg"
              />
            </div>
          ) : (
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Keep Latest Cloud Snapshots
              </label>
              <input
                type="number"
                min={1}
                max={20}
                value={keepSnapshots}
                onChange={(e) =>
                  setKeepSnapshots(Math.max(1, Math.min(20, Number(e.target.value) || 5)))
                }
                className="w-full px-3 py-2 text-xs bg-white text-slate-900 border border-slate-300 rounded-lg"
              />
            </div>
          )}
        </div>

        {/* Admin/Operator: Show Copyable Folder ID when using drive.file */}
        {!isReadOnlyMode && scope === "drive.file" && status?.drive_folder_id && (
          <div className="rounded-lg border border-teal-200 bg-teal-50/70 px-3 py-2 flex flex-wrap items-center justify-between gap-2 text-xs">
            <div className="min-w-0">
              <span className="font-semibold text-teal-950">
                Your Shareable &quot;WBIFMS Backups&quot; Folder ID:
              </span>{" "}
              <code className="font-mono text-[11px] text-teal-900 break-all select-all">
                {status.drive_folder_id}
              </code>
            </div>
            <button
              type="button"
              onClick={() =>
                void copyText(status.drive_folder_id, "Folder ID", setCopiedFolderId)
              }
              className="compact-control inline-flex items-center gap-1 px-2.5 py-1 rounded-md bg-white border border-teal-300 text-teal-900 hover:bg-teal-100 text-[11px] font-semibold shrink-0"
            >
              {copiedFolderId ? (
                <>
                  <Check className="w-3.5 h-3.5 text-emerald-700" />
                  Copied
                </>
              ) : (
                <>
                  <Copy className="w-3.5 h-3.5" />
                  Copy Folder ID
                </>
              )}
            </button>
          </div>
        )}

        <div className="flex flex-wrap gap-x-5 gap-y-2 pt-1 text-xs text-slate-700">
          <label className="inline-flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={autoFetch}
              onChange={(e) => setAutoFetch(e.target.checked)}
              className="rounded border-slate-300 text-teal-700"
            />
            <span>Auto-fetch latest backup when app opens (offline safe)</span>
          </label>
          {!isReadOnlyMode && (
            <label className="inline-flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={autoBackup}
                onChange={(e) => setAutoBackup(e.target.checked)}
                className="rounded border-slate-300 text-teal-700"
              />
              <span>Auto-backup 45s after changes (unencrypted mode)</span>
            </label>
          )}
          <label className="inline-flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={encryptBackup}
              onChange={(e) => setEncryptBackup(e.target.checked)}
              className="rounded border-slate-300 text-teal-700"
            />
            <span className="inline-flex items-center gap-1 font-medium text-slate-900">
              <Lock className="w-3 h-3 text-teal-700" />
              Encrypt cloud backups (WBENC2 · AES-256-GCM)
            </span>
          </label>
        </div>

        {(encryptBackup || snapshots.some((s) => s.encrypted) || isReadOnlyMode) && (
          <div className="max-w-md space-y-1">
            <label className="block text-xs font-medium text-slate-700">
              Backup Encryption Password (used for .wbenc upload/restore, never stored on disk)
            </label>
            <input
              type="password"
              value={backupPassword}
              onChange={(e) => setBackupPassword(e.target.value)}
              placeholder="Min 6 characters (required if backup is encrypted)"
              className="w-full px-3 py-2 text-xs bg-white text-slate-900 border border-slate-300 rounded-lg"
            />
          </div>
        )}

        <div className="flex flex-wrap items-center gap-2 pt-1">
          <button
            type="submit"
            disabled={saving}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg bg-slate-800 hover:bg-slate-900 text-white disabled:opacity-60"
          >
            {saving ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Save className="w-3.5 h-3.5" />}
            Save Drive Settings
          </button>

          {!connected ? (
            <button
              type="button"
              onClick={handleConnect}
              disabled={busy !== null}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg bg-teal-700 hover:bg-teal-800 text-white disabled:opacity-60"
            >
              {busy === "connect" ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Link2 className="w-3.5 h-3.5" />}
              {isReadOnlyMode ? "Connect Read-Only Drive" : "Connect Google Drive"}
            </button>
          ) : (
            <>
              {!isReadOnlyMode && (
                <button
                  type="button"
                  onClick={handleBackupNow}
                  disabled={busy !== null}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg bg-teal-700 hover:bg-teal-800 text-white disabled:opacity-60"
                >
                  {busy === "backup" ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Upload className="w-3.5 h-3.5" />}
                  Backup Now
                </button>
              )}
              <button
                type="button"
                onClick={() => handleRestore()}
                disabled={busy !== null}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-lg bg-white hover:bg-slate-50 text-slate-800 border border-slate-300 disabled:opacity-60"
              >
                {busy === "restore" ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Download className="w-3.5 h-3.5" />}
                Fetch Latest Backup
              </button>
              <button
                type="button"
                onClick={handleCheckSync}
                disabled={busy !== null}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-lg bg-white hover:bg-slate-50 text-slate-700 border border-slate-300 disabled:opacity-60"
              >
                {busy === "check" ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <RefreshCw className="w-3.5 h-3.5" />}
                Check Sync
              </button>
              <button
                type="button"
                onClick={handleDisconnect}
                disabled={busy !== null}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-lg bg-white hover:bg-red-50 text-red-700 border border-red-200 ml-auto disabled:opacity-60"
              >
                <Unlink className="w-3.5 h-3.5" />
                Disconnect
              </button>
            </>
          )}
        </div>
      </form>

      {showManualAuth && !connected && (
        <div className="rounded-lg border border-amber-200 bg-amber-50 p-3 space-y-2 text-xs">
          <div className="flex items-start gap-2 text-amber-900">
            <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5" />
            <span>
              Complete Google sign-in in your browser (on Android, copy the link and open it in Chrome). Then paste the callback URL or code below:
            </span>
          </div>
          {lastAuthUrl && (
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() => void copyText(lastAuthUrl, "Google sign-in link", setCopiedAuthUrl)}
                className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-white hover:bg-amber-100 text-amber-950 border border-amber-300 font-medium text-[11px]"
              >
                {copiedAuthUrl ? (
                  <>
                    <Check className="w-3.5 h-3.5 text-emerald-700" />
                    Copied Link
                  </>
                ) : (
                  <>
                    <Copy className="w-3.5 h-3.5" />
                    Copy Sign-In Link
                  </>
                )}
              </button>
              <a
                href={lastAuthUrl}
                target="_blank"
                rel="noreferrer"
                className="inline-block underline text-teal-800 text-[11px]"
              >
                Re-open Google Sign-In Link
              </a>
            </div>
          )}
          <div className="flex flex-col sm:flex-row gap-2">
            <input
              value={manualCode}
              onChange={(e) => setManualCode(e.target.value)}
              placeholder="Paste full callback URL or authorization code..."
              className="flex-1 min-w-0 px-2.5 py-1.5 bg-white text-slate-900 border border-amber-300 rounded-md font-mono text-[11px]"
            />
            <button
              type="button"
              onClick={handleCompleteManual}
              disabled={busy !== null || !manualCode.trim()}
              className="px-3 py-1.5 rounded-md bg-amber-800 hover:bg-amber-900 text-white font-semibold disabled:opacity-60 shrink-0"
            >
              Verify Code
            </button>
          </div>
        </div>
      )}

      {connected && (
        <div className="pt-2 border-t border-slate-100 space-y-2">
          <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-slate-500">
            <span>
              Last synced:{" "}
              <strong className="text-slate-700">
                {status?.last_synced_at
                  ? new Date(status.last_synced_at).toLocaleString()
                  : "Never"}
              </strong>
            </span>
            <span className="font-mono text-[10px]">Device: {status?.device_id}</span>
          </div>

          {snapshots.length > 0 && (
            <div className="rounded-lg border border-slate-200 overflow-hidden">
              <div className="px-3 py-1.5 bg-slate-50 border-b border-slate-200 flex items-center gap-1.5 text-[11px] font-semibold text-slate-700">
                <History className="w-3.5 h-3.5 text-teal-700" />
                Available Cloud Snapshots ({snapshots.length})
              </div>
              <div className="divide-y divide-slate-100 max-h-48 overflow-y-auto">
                {snapshots.map((snap) => (
                  <div
                    key={snap.file_id}
                    className="px-3 py-2 flex items-center justify-between gap-2 text-xs hover:bg-slate-50"
                  >
                    <div className="min-w-0">
                      <div className="font-mono text-[11px] text-slate-800 truncate flex items-center gap-1.5">
                        {snap.encrypted && <Lock className="w-3 h-3 text-amber-600 shrink-0" />}
                        {snap.name}
                      </div>
                      <div className="text-[10px] text-slate-400">
                        {snap.modified_time ? new Date(snap.modified_time).toLocaleString() : ""} ·{" "}
                        {(snap.size_bytes / 1024).toFixed(1)} KB
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => handleRestore(snap)}
                      disabled={busy !== null}
                      className="px-2.5 py-1 text-[11px] font-medium rounded border border-slate-300 bg-white hover:bg-teal-50 hover:border-teal-400 hover:text-teal-900 shrink-0 disabled:opacity-60"
                    >
                      {busy === `restore-${snap.file_id}` ? "Restoring..." : "Restore"}
                    </button>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      )}

      {/* Built-in Setup & Sharing Guide */}
      <div className="rounded-xl border border-slate-200 bg-slate-50 overflow-hidden">
        <button
          type="button"
          onClick={() => setShowGuide((v) => !v)}
          className="w-full px-3.5 py-2.5 flex items-center justify-between gap-2 text-xs font-semibold text-slate-800 hover:bg-slate-100"
        >
          <span className="inline-flex items-center gap-1.5">
            <BookOpen className="w-4 h-4 text-teal-700" />
            Google Drive Setup &amp; Share Guide (Full Power, View-Only &amp; Encryption)
          </span>
          {showGuide ? <ChevronUp className="w-4 h-4" /> : <ChevronDown className="w-4 h-4" />}
        </button>

        {showGuide && (
          <div className="px-3.5 pb-3.5 pt-1 border-t border-slate-200 space-y-3 text-xs text-slate-700">
            <div className="flex flex-wrap gap-1.5 pt-1">
              <button
                type="button"
                onClick={() => setGuideTab("full")}
                className={`compact-control px-2.5 py-1 rounded-md text-[11px] font-semibold border ${
                  guideTab === "full"
                    ? "bg-teal-700 text-white border-teal-700"
                    : "bg-white text-slate-700 border-slate-300"
                }`}
              >
                Full Power (Admin / Operator)
              </button>
              <button
                type="button"
                onClick={() => setGuideTab("viewer")}
                className={`compact-control px-2.5 py-1 rounded-md text-[11px] font-semibold border ${
                  guideTab === "viewer"
                    ? "bg-amber-700 text-white border-amber-700"
                    : "bg-white text-slate-700 border-slate-300"
                }`}
              >
                View-Only (Viewer Devices)
              </button>
              <button
                type="button"
                onClick={() => setGuideTab("encryption")}
                className={`compact-control px-2.5 py-1 rounded-md text-[11px] font-semibold border ${
                  guideTab === "encryption"
                    ? "bg-indigo-700 text-white border-indigo-700"
                    : "bg-white text-slate-700 border-slate-300"
                }`}
              >
                WBENC2 Encryption
              </button>
            </div>

            {guideTab === "full" && (
              <ol className="list-decimal list-inside space-y-1.5 leading-relaxed">
                <li>
                  Open <strong>Google Cloud Console</strong> (free) → create a project → enable <strong>Google Drive API</strong>.
                </li>
                <li>
                  Go to <strong>Google Auth Platform → Audience</strong> → keep status <strong>Testing</strong> → add your Admin/Operator Gmail addresses under <strong>Test Users</strong>.
                </li>
                <li>
                  Go to <strong>Data Access → Add or remove scopes</strong> → add{" "}
                  <code className="font-mono text-[10px] bg-white px-1 py-0.5 rounded border">
                    https://www.googleapis.com/auth/drive.file
                  </code>{" "}
                  (and{" "}
                  <code className="font-mono text-[10px] bg-white px-1 py-0.5 rounded border">
                    drive.readonly
                  </code>{" "}
                  if you will also share with Viewer accounts).
                </li>
                <li>
                  Under <strong>Clients</strong>, create an <strong>OAuth Client ID (Desktop app)</strong>. Copy the Client ID (and Client Secret if shown).
                </li>
                <li>
                  Here in WBIFMS, select <strong>Visible &quot;WBIFMS Backups&quot; Folder</strong> (<code>drive.file</code>), paste the Client ID/Secret, save, and click <strong>Connect Google Drive</strong>.
                </li>
                <li>
                  Click <strong>Backup Now</strong> once. The app creates <code>WBIFMS Backups</code> in your Drive and displays its <strong>Folder ID</strong> above with a <strong>Copy Folder ID</strong> button.
                </li>
              </ol>
            )}

            {guideTab === "viewer" && (
              <ol className="list-decimal list-inside space-y-1.5 leading-relaxed">
                <li>
                  <strong>On Owner&apos;s Google Drive:</strong> right-click the <code>WBIFMS Backups</code> folder → <strong>Share</strong> → add each Viewer&apos;s Gmail address with role <strong>Viewer</strong> (NOT Editor!).
                </li>
                <li>
                  <strong>On Google Cloud Console (same project):</strong> add each Viewer&apos;s Gmail under <strong>Audience → Test Users</strong> (up to 100 free users in Testing mode) and ensure{" "}
                  <code className="font-mono text-[10px] bg-white px-1 py-0.5 rounded border">
                    https://www.googleapis.com/auth/drive.readonly
                  </code>{" "}
                  is enabled in <strong>Data Access</strong>.
                </li>
                <li>
                  <strong>On the Viewer&apos;s device (Windows / Linux / Android):</strong> select <strong>Read-Only Viewer Mode (drive.readonly)</strong>, paste the same OAuth Client ID, and paste the Owner&apos;s <strong>Folder ID</strong> (or full Google Drive folder URL).
                </li>
                <li>
                  Click <strong>Connect Read-Only Drive</strong>. On Android, tap <strong>Copy Sign-In Link</strong> → open in Chrome → approve → paste the redirected URL/code back.
                </li>
                <li>
                  <strong>Double protection:</strong> both WBIFMS (Viewer role + disabled Backup button) and Google Drive itself (<code>Viewer</code> share + <code>drive.readonly</code> OAuth scope) block any upload, overwrite, or deletion.
                </li>
                <li>
                  On a brand-new Viewer device with no users yet, use <strong>Fetch Team Backup from Google Drive First</strong> on the Setup screen to pull the Admin&apos;s database (including user accounts), then sign in with the Viewer User ID &amp; password.
                </li>
              </ol>
            )}

            {guideTab === "encryption" && (
              <div className="space-y-1.5 leading-relaxed">
                <p>
                  Turn on <strong>Encrypt cloud backups (WBENC2 · AES-256-GCM)</strong> before uploading so Google Drive only stores an encrypted <code>.wbenc</code> file.
                </p>
                <ul className="list-disc list-inside space-y-1">
                  <li>Uses <strong>PBKDF2-HMAC-SHA256 (600,000 rounds)</strong> + <strong>AES-256-GCM</strong> authentication tag.</li>
                  <li>Even if someone downloads the raw file from Google Drive, they <strong>cannot</strong> open <code>wbifms.db</code> in any SQLite tool without the backup password.</li>
                  <li>Your backup password is <strong>never stored on disk</strong> — share it separately with trusted Operators/Viewers who need to decrypt backups.</li>
                  <li><strong>Important:</strong> If you forget the backup password, encrypted <code>.wbenc</code> files cannot be recovered. Keep it written down safely offline.</li>
                </ul>
              </div>
            )}

            <div className="text-[11px] text-slate-600 bg-white border border-slate-200 rounded-lg px-3 py-2 break-all">
              <strong>Redirect URI (if requested):</strong>{" "}
              <code className="font-mono text-slate-900 select-all">
                {`${window.location.origin}/api/gdrive/oauth/callback`}
              </code>
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
