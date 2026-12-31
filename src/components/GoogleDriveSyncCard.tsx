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
} from "lucide-react";
import { api } from "../api/client";
import type { GdrivePublicStatus, GdriveSnapshotInfo } from "../types/wbifms";

interface GoogleDriveSyncCardProps {
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onDataChanged: () => void;
}

export const GoogleDriveSyncCard: React.FC<GoogleDriveSyncCardProps> = ({
  onNotify,
  onDataChanged,
}) => {
  const [status, setStatus] = useState<GdrivePublicStatus | null>(null);
  const [clientId, setClientId] = useState("");
  const [clientSecret, setClientSecret] = useState("");
  const [scope, setScope] = useState<"drive.appdata" | "drive.file">("drive.appdata");
  const [autoFetch, setAutoFetch] = useState(true);
  const [autoBackup, setAutoBackup] = useState(true);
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

  const handleCopyAuthUrl = async () => {
    if (!lastAuthUrl) return;
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(lastAuthUrl);
      } else {
        const ta = document.createElement("textarea");
        ta.value = lastAuthUrl;
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.focus();
        ta.select();
        document.execCommand("copy");
        document.body.removeChild(ta);
      }
      setCopiedAuthUrl(true);
      onNotify("Google sign-in link copied. Paste it into Chrome to sign in.", "success");
      setTimeout(() => setCopiedAuthUrl(false), 3000);
    } catch {
      onNotify("Could not copy automatically. Long-press the link to copy or open in Chrome.", "info");
    }
  };

  const applyStatus = useCallback((st: GdrivePublicStatus) => {
    setStatus(st);
    setClientId(st.client_id || "");
    setScope(st.scope === "drive.file" ? "drive.file" : "drive.appdata");
    setAutoFetch(st.auto_fetch_on_open);
    setAutoBackup(st.auto_backup_on_change);
    setEncryptBackup(st.encrypt_cloud_backup);
    setKeepSnapshots(st.keep_snapshots || 5);
  }, []);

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

  const handleSaveConfig = async (e?: React.FormEvent) => {
    e?.preventDefault();
    setSaving(true);
    try {
      const payload = {
        client_id: clientId.trim(),
        client_secret: clientSecret.trim() ? clientSecret.trim() : undefined,
        scope,
        auto_fetch_on_open: autoFetch,
        auto_backup_on_change: autoBackup,
        encrypt_cloud_backup: encryptBackup,
        keep_snapshots: keepSnapshots,
      };
      const st = await api.gdriveSaveConfig(payload);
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
      if (!clientId.trim()) {
        onNotify("Enter and save your Google OAuth Client ID first.", "error");
        return;
      }
      // Save current form fields before initiating OAuth
      const saved = await api.gdriveSaveConfig({
        client_id: clientId.trim(),
        client_secret: clientSecret.trim() ? clientSecret.trim() : undefined,
        scope,
        auto_fetch_on_open: autoFetch,
        auto_backup_on_change: autoBackup,
        encrypt_cloud_backup: encryptBackup,
        keep_snapshots: keepSnapshots,
      });
      applyStatus(saved);
      setClientSecret("");

      const redirectUri = `${window.location.origin}/api/gdrive/oauth/callback`;
      const started = await api.gdriveAuthStart(redirectUri);
      setLastAuthUrl(started.auth_url);
      setShowManualAuth(true);
      onNotify(
        "Browser opened for Google sign-in. After approving, click Refresh Status (or paste the callback URL below if redirected manually).",
        "info"
      );
      // Poll status briefly so desktop loopback auto-updates the card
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
    if (!window.confirm("Disconnect Google Drive from this device? (Your existing backups on Google Drive are NOT deleted.)")) {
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
    if (encryptBackup && backupPassword.trim().length < 6) {
      onNotify("Enter your backup password (min 6 characters) before uploading an encrypted cloud backup.", "error");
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
              Free offline-first backup using your own Google Drive (works across Windows, Linux &amp; Android).
            </p>
          </div>
        </div>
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

      <form onSubmit={handleSaveConfig} className="space-y-3">
        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Google OAuth Client ID
            </label>
            <input
              value={clientId}
              onChange={(e) => setClientId(e.target.value)}
              placeholder="xxxxxxxxxxxx-xxxxxxxx.apps.googleusercontent.com"
              className="w-full px-3 py-2 text-xs font-mono border border-slate-300 rounded-lg"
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
              className="w-full px-3 py-2 text-xs font-mono border border-slate-300 rounded-lg"
            />
          </div>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Drive Storage Scope
            </label>
            <select
              value={scope}
              onChange={(e) =>
                setScope(e.target.value === "drive.file" ? "drive.file" : "drive.appdata")
              }
              className="w-full px-3 py-2 text-xs bg-white border border-slate-300 rounded-lg"
            >
              <option value="drive.appdata">App Data Folder (Hidden &amp; Private — Recommended)</option>
              <option value="drive.file">Visible &quot;WBIFMS Backups&quot; Folder in Google Drive</option>
            </select>
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Keep Latest Cloud Snapshots
            </label>
            <input
              type="number"
              min={1}
              max={20}
              value={keepSnapshots}
              onChange={(e) => setKeepSnapshots(Math.max(1, Math.min(20, Number(e.target.value) || 5)))}
              className="w-full px-3 py-2 text-xs border border-slate-300 rounded-lg"
            />
          </div>
        </div>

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
          <label className="inline-flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={autoBackup}
              onChange={(e) => setAutoBackup(e.target.checked)}
              className="rounded border-slate-300 text-teal-700"
            />
            <span>Auto-backup 45s after changes</span>
          </label>
          <label className="inline-flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={encryptBackup}
              onChange={(e) => setEncryptBackup(e.target.checked)}
              className="rounded border-slate-300 text-teal-700"
            />
            <span className="inline-flex items-center gap-1">
              <Lock className="w-3 h-3 text-teal-700" />
              Encrypt cloud backups (.wbenc)
            </span>
          </label>
        </div>

        {(encryptBackup || snapshots.some((s) => s.encrypted)) && (
          <div className="max-w-sm">
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Backup Password (used for encrypted upload/restore only, not stored on disk)
            </label>
            <input
              type="password"
              value={backupPassword}
              onChange={(e) => setBackupPassword(e.target.value)}
              placeholder="Min 6 characters"
              className="w-full px-3 py-2 text-xs border border-slate-300 rounded-lg"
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
              Connect Google Drive
            </button>
          ) : (
            <>
              <button
                type="button"
                onClick={handleBackupNow}
                disabled={busy !== null}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg bg-teal-700 hover:bg-teal-800 text-white disabled:opacity-60"
              >
                {busy === "backup" ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Upload className="w-3.5 h-3.5" />}
                Backup Now
              </button>
              <button
                type="button"
                onClick={() => handleRestore()}
                disabled={busy !== null}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-lg bg-white hover:bg-slate-50 text-slate-800 border border-slate-300 disabled:opacity-60"
              >
                {busy === "restore" ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Download className="w-3.5 h-3.5" />}
                Fetch Latest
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
                onClick={handleCopyAuthUrl}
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
              className="flex-1 min-w-0 px-2.5 py-1.5 bg-white border border-amber-300 rounded-md font-mono text-[11px]"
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
                Recent Cloud Snapshots ({snapshots.length})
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

      <div className="text-[11px] text-slate-500 bg-slate-50 border border-slate-200 rounded-lg px-3 py-2">
        <strong>Redirect URI for Google Cloud Console (Desktop OAuth):</strong>{" "}
        <code className="font-mono text-slate-800 select-all">
          {`${window.location.origin}/api/gdrive/oauth/callback`}
        </code>
      </div>
    </div>
  );
};
