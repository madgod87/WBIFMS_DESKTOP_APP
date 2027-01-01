import React, { useEffect, useRef, useState } from "react";
import {
  ArrowLeft,
  Check,
  Cloud,
  Copy,
  Download,
  Eye,
  EyeOff,
  Loader2,
  Lock,
  LogIn,
  ShieldCheck,
  Smartphone,
  UserPlus,
} from "lucide-react";
import { api } from "../api/client";
import type { AuthUser, GdrivePublicStatus } from "../types/wbifms";

interface AuthGateProps {
  needsSetup: boolean;
  onAuthenticated: (user: AuthUser) => void;
  onRefreshAuthStatus: () => Promise<void>;
}

type DeviceStep = "credentials" | "drive";
type DriveScope = "drive.readonly" | "drive.file";

export const AuthGate: React.FC<AuthGateProps> = ({
  needsSetup,
  onAuthenticated,
  onRefreshAuthStatus,
}) => {
  // Primary form state (Admin setup OR standard login)
  const [userId, setUserId] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [showPwd, setShowPwd] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [info, setInfo] = useState("");

  // New-Device Sign-In flow (Viewer / Operator / Existing User — no offline file sharing)
  const [deviceStep, setDeviceStep] = useState<DeviceStep>("credentials");
  const [deviceIdentifier, setDeviceIdentifier] = useState("");
  const [devicePassword, setDevicePassword] = useState("");
  const [showDevicePwd, setShowDevicePwd] = useState(false);
  const [deviceBusy, setDeviceBusy] = useState(false);
  const [deviceError, setDeviceError] = useState("");
  const [deviceInfo, setDeviceInfo] = useState("");

  const [gdStatus, setGdStatus] = useState<GdrivePublicStatus | null>(null);
  const [gdClientId, setGdClientId] = useState("");
  const [gdClientSecret, setGdClientSecret] = useState("");
  const [gdScope, setGdScope] = useState<DriveScope>("drive.readonly");
  const [gdSharedFolderId, setGdSharedFolderId] = useState("");
  const [backupPassword, setBackupPassword] = useState("");

  const [authUrl, setAuthUrl] = useState("");
  const [manualCode, setManualCode] = useState("");
  const [copiedUrl, setCopiedUrl] = useState(false);
  const [waitingOAuth, setWaitingOAuth] = useState(false);
  const pollTimerRef = useRef<number | null>(null);

  // Post-login 1-click Drive connect (when Supabase auto-configured Drive on a new device)
  const [pendingUser, setPendingUser] = useState<AuthUser | null>(null);
  const [postLoginStatus, setPostLoginStatus] = useState<GdrivePublicStatus | null>(null);

  const stopPolling = () => {
    if (pollTimerRef.current !== null) {
      window.clearInterval(pollTimerRef.current);
      pollTimerRef.current = null;
    }
    setWaitingOAuth(false);
  };

  useEffect(() => {
    if (!needsSetup) {
      stopPolling();
      return;
    }
    api
      .gdriveStatus()
      .then((st) => {
        setGdStatus(st);
        if (st.scope === "drive.file" || st.scope === "drive.readonly") {
          setGdScope(st.scope);
        }
        if (st.shared_folder_id) {
          setGdSharedFolderId(st.shared_folder_id);
        }
      })
      .catch(() => {});
    return () => stopPolling();
  }, [needsSetup]);

  const copyAuthLink = async () => {
    if (!authUrl) return;
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(authUrl);
      } else {
        const ta = document.createElement("textarea");
        ta.value = authUrl;
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.focus();
        ta.select();
        document.execCommand("copy");
        document.body.removeChild(ta);
      }
      setCopiedUrl(true);
      setDeviceInfo("Google sign-in link copied. Open it in Chrome/browser, then paste the callback URL or code below.");
      window.setTimeout(() => setCopiedUrl(false), 3000);
    } catch {
      setDeviceInfo("Long-press the link box below to copy it manually.");
    }
  };

  const finishPostLoginRestore = async (userObj: AuthUser) => {
    setDeviceBusy(true);
    setDeviceError("");
    setDeviceInfo("Downloading latest backup from Google Drive...");
    try {
      await api.gdriveRestore({
        password: backupPassword.trim() || undefined,
      });
      stopPolling();
      setBackupPassword("");
      onAuthenticated(userObj);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setDeviceInfo("");
      setDeviceError(
        msg.toLowerCase().includes("password") || msg.toLowerCase().includes("decrypt") || msg.toLowerCase().includes("encrypted")
          ? `${msg} — Enter the .wbenc Backup Password and click "Download Backup & Enter App".`
          : `Could not download backup: ${msg} — You can also click "Skip & Enter Offline".`
      );
    } finally {
      setDeviceBusy(false);
    }
  };

  const handleStartPostLoginOAuth = async () => {
    if (!pendingUser) return;
    setDeviceBusy(true);
    setDeviceError("");
    setDeviceInfo("");
    try {
      if (postLoginStatus?.connected) {
        await finishPostLoginRestore(pendingUser);
        return;
      }
      const redirectUri = `${window.location.origin}/api/gdrive/oauth/callback`;
      const started = await api.gdriveAuthStart(redirectUri);
      setAuthUrl(started.auth_url);
      setWaitingOAuth(true);
      setDeviceInfo(
        "Browser opened for Google Sign-In. On Android, copy the link, open it in Chrome, then paste the callback URL or code below."
      );
      stopPolling();
      setWaitingOAuth(true);
      let attempts = 0;
      pollTimerRef.current = window.setInterval(async () => {
        attempts += 1;
        try {
          const cur = await api.gdriveStatus();
          if (cur.connected) {
            stopPolling();
            setPostLoginStatus(cur);
            await finishPostLoginRestore(pendingUser);
          }
        } catch {
          // ignore
        }
        if (attempts >= 60) stopPolling();
      }, 2000);
    } catch (err) {
      setDeviceError(err instanceof Error ? err.message : String(err));
    } finally {
      setDeviceBusy(false);
    }
  };

  const handleCompletePostLoginManual = async () => {
    if (!pendingUser || !manualCode.trim()) return;
    setDeviceBusy(true);
    setDeviceError("");
    setDeviceInfo("Connecting to Google Drive...");
    try {
      const st = await api.gdriveAuthComplete(manualCode.trim());
      stopPolling();
      setPostLoginStatus(st);
      setManualCode("");
      await finishPostLoginRestore(pendingUser);
    } catch (err) {
      setDeviceError(err instanceof Error ? err.message : String(err));
      setDeviceInfo("");
      setDeviceBusy(false);
    }
  };

  const handleLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    setError("");
    setInfo("");
    if (!userId.trim() || !password) {
      setError("Enter both User ID / Email ID and password.");
      return;
    }
    setBusy(true);
    try {
      const res = await api.authLogin({ user_id: userId.trim(), password });
      const gd = await api.gdriveStatus().catch(() => null);
      if (gd && gd.configured && !gd.connected) {
        setPostLoginStatus(gd);
        setPendingUser(res.user);
        setDeviceError("");
        setDeviceInfo("Account verified! Connect Google Drive once on this device to fetch the latest team backup.");
        return;
      }
      onAuthenticated(res.user);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleSetup = async (e: React.FormEvent) => {
    e.preventDefault();
    setError("");
    setInfo("");
    if (userId.trim().length < 3) {
      setError("User ID must be at least 3 characters.");
      return;
    }
    if (password.length < 6) {
      setError("Password must be at least 6 characters.");
      return;
    }
    if (password !== confirmPassword) {
      setError("Passwords do not match.");
      return;
    }
    setBusy(true);
    try {
      const res = await api.authSetup({
        user_id: userId.trim(),
        display_name: displayName.trim() || userId.trim(),
        email: email.trim() || undefined,
        password,
      });
      onAuthenticated(res.user);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const restoreAndAutoLogin = async (identifier: string, pwd: string) => {
    setDeviceBusy(true);
    setDeviceError("");
    setDeviceInfo("Downloading latest backup from Google Drive...");
    try {
      await api.gdriveRestore({
        password: backupPassword.trim() || undefined,
      });
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setDeviceInfo("");
      setDeviceError(
        msg.toLowerCase().includes("password") || msg.toLowerCase().includes("decrypt") || msg.toLowerCase().includes("encrypted")
          ? `${msg} — Enter the .wbenc Backup Password below and click "Download Backup & Sign In".`
          : `Could not download backup from Google Drive: ${msg}`
      );
      setDeviceBusy(false);
      return;
    }

    setDeviceInfo("Backup restored! Verifying your account...");
    try {
      const res = await api.authLogin({ user_id: identifier.trim(), password: pwd });
      stopPolling();
      setDevicePassword("");
      setBackupPassword("");
      onAuthenticated(res.user);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      stopPolling();
      // Team DB is now restored locally — switch to normal Sign In screen with error shown.
      setUserId(identifier.trim());
      setPassword("");
      setError(`Team backup downloaded from Google Drive, but sign-in failed: ${msg}`);
      setInfo("");
      await onRefreshAuthStatus();
    } finally {
      setDeviceBusy(false);
    }
  };

  const handleDeviceCredentialsNext = async (e: React.FormEvent) => {
    e.preventDefault();
    setDeviceError("");
    setDeviceInfo("");
    if (!deviceIdentifier.trim() || !devicePassword) {
      setDeviceError("Enter your User ID (or Email ID) and password first.");
      return;
    }
    setDeviceBusy(true);
    try {
      const st = await api.gdriveStatus();
      setGdStatus(st);
      if (st.scope === "drive.file" || st.scope === "drive.readonly") {
        setGdScope(st.scope);
      }
      if (st.shared_folder_id) {
        setGdSharedFolderId(st.shared_folder_id);
      }
      setDeviceStep("drive");
      if (st.connected) {
        setDeviceInfo("Google Drive is already connected. Click below to fetch the latest backup and sign in.");
      } else {
        setDeviceInfo("Now connect your Google Drive account to automatically download the latest backup and sign in.");
      }
    } catch (err) {
      setDeviceError(err instanceof Error ? err.message : String(err));
    } finally {
      setDeviceBusy(false);
    }
  };

  const handleStartDeviceOAuth = async (e: React.FormEvent) => {
    e.preventDefault();
    setDeviceError("");
    setDeviceInfo("");

    if (gdStatus?.connected) {
      await restoreAndAutoLogin(deviceIdentifier, devicePassword);
      return;
    }

    const alreadyConfigured = Boolean(gdStatus?.configured);
    if (!alreadyConfigured && !gdClientId.trim()) {
      setDeviceError("Enter the Google OAuth Client ID provided by your Admin.");
      return;
    }
    if (gdScope === "drive.readonly" && !gdSharedFolderId.trim()) {
      setDeviceError("Paste the Shared Folder ID (or Google Drive folder link) for Read-Only Viewer access.");
      return;
    }

    setDeviceBusy(true);
    try {
      const saved = await api.gdriveSaveConfig({
        client_id: alreadyConfigured ? "" : gdClientId.trim(),
        client_secret:
          !alreadyConfigured && gdClientSecret.trim()
            ? gdClientSecret.trim()
            : undefined,
        scope: gdScope,
        auto_fetch_on_open: true,
        auto_backup_on_change: gdScope === "drive.file",
        encrypt_cloud_backup: false,
        keep_snapshots: 5,
        shared_folder_id: gdSharedFolderId.trim(),
      });
      setGdStatus(saved);
      setGdClientSecret("");

      const redirectUri = `${window.location.origin}/api/gdrive/oauth/callback`;
      const started = await api.gdriveAuthStart(redirectUri);
      setAuthUrl(started.auth_url);
      setWaitingOAuth(true);
      setDeviceInfo(
        "Browser opened for Google Sign-In. On Android, copy the sign-in link and open it in Chrome, then paste the callback URL or code below."
      );

      stopPolling();
      setWaitingOAuth(true);
      let attempts = 0;
      pollTimerRef.current = window.setInterval(async () => {
        attempts += 1;
        try {
          const cur = await api.gdriveStatus();
          if (cur.connected) {
            stopPolling();
            setGdStatus(cur);
            await restoreAndAutoLogin(deviceIdentifier, devicePassword);
          }
        } catch {
          // ignore transient poll failures
        }
        if (attempts >= 60) {
          stopPolling();
        }
      }, 2000);
    } catch (err) {
      setDeviceError(err instanceof Error ? err.message : String(err));
    } finally {
      setDeviceBusy(false);
    }
  };

  const handleCompleteDeviceManual = async () => {
    if (!manualCode.trim()) return;
    setDeviceBusy(true);
    setDeviceError("");
    setDeviceInfo("Connecting to Google Drive...");
    try {
      const st = await api.gdriveAuthComplete(manualCode.trim());
      stopPolling();
      setGdStatus(st);
      setManualCode("");
      await restoreAndAutoLogin(deviceIdentifier, devicePassword);
    } catch (err) {
      setDeviceError(err instanceof Error ? err.message : String(err));
      setDeviceInfo("");
      setDeviceBusy(false);
    }
  };

  if (pendingUser) {
    return (
      <div className="min-h-[100dvh] w-full bg-gradient-to-br from-[#07171F] via-[#0B222D] to-[#11424F] flex items-center justify-center p-4 safe-top safe-bottom">
        <div className="w-full max-w-md bg-white rounded-2xl shadow-2xl border border-white/20 overflow-hidden text-slate-900">
          <div className="bg-gradient-to-r from-[#0B3B48] to-[#0F766E] px-6 py-5 text-white flex items-center gap-3">
            <Cloud className="w-8 h-8 text-emerald-200 shrink-0" />
            <div className="min-w-0">
              <h1 className="text-base font-bold leading-tight">
                Connect Google Drive
              </h1>
              <p className="text-xs text-emerald-100/90 mt-0.5 truncate">
                Welcome, <strong>{pendingUser.display_name || pendingUser.user_id}</strong> ({pendingUser.role.toUpperCase()})
              </p>
            </div>
          </div>
          <div className="p-5 sm:p-6 space-y-3.5">
            <div className="rounded-lg bg-emerald-50 border border-emerald-200 px-3 py-2.5 text-xs text-emerald-950 leading-relaxed flex items-start gap-2">
              <Lock className="w-3.5 h-3.5 text-emerald-700 shrink-0 mt-0.5" />
              <span>
                Your Google Drive settings were synced automatically from Supabase (credentials hidden for security). Connect once to download the latest team backup.
              </span>
            </div>

            {deviceError && (
              <div className="rounded-lg bg-red-50 border border-red-200 px-3 py-2 text-xs text-red-900 font-medium">
                {deviceError}
              </div>
            )}
            {deviceInfo && (
              <div className="rounded-lg bg-sky-50 border border-sky-200 px-3 py-2 text-xs text-sky-950 font-medium">
                {deviceInfo}
              </div>
            )}

            <div>
              <label className="block text-[11px] font-semibold text-slate-700 mb-1">
                Backup Password (only if cloud backup is encrypted)
              </label>
              <input
                type="password"
                value={backupPassword}
                onChange={(e) => setBackupPassword(e.target.value)}
                placeholder="Leave blank if backup is unencrypted"
                className="w-full px-3 py-2 text-xs bg-white text-slate-900 border border-slate-300 rounded-lg"
              />
            </div>

            <button
              type="button"
              disabled={deviceBusy}
              onClick={() => void handleStartPostLoginOAuth()}
              className="w-full inline-flex items-center justify-center gap-2 px-4 py-2.5 rounded-lg bg-teal-700 hover:bg-teal-800 text-white text-sm font-semibold disabled:opacity-60"
            >
              {deviceBusy ? (
                <Loader2 className="w-4 h-4 animate-spin" />
              ) : postLoginStatus?.connected ? (
                <Download className="w-4 h-4" />
              ) : (
                <Cloud className="w-4 h-4" />
              )}
              {postLoginStatus?.connected
                ? "Download Backup & Enter App"
                : waitingOAuth
                ? "Waiting for Google Sign-In..."
                : "Connect Google Drive & Download Backup"}
            </button>

            {authUrl && !postLoginStatus?.connected && (
              <div className="rounded-lg border border-amber-200 bg-amber-50 p-3 space-y-2 text-[11px]">
                <button
                  type="button"
                  onClick={() => void copyAuthLink()}
                  className="compact-control inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-white border border-amber-300 text-amber-950 font-semibold hover:bg-amber-100"
                >
                  {copiedUrl ? (
                    <>
                      <Check className="w-3.5 h-3.5 text-emerald-700" />
                      Copied Link
                    </>
                  ) : (
                    <>
                      <Copy className="w-3.5 h-3.5" />
                      Copy Sign-In Link (Android)
                    </>
                  )}
                </button>
                <p className="text-amber-900 leading-relaxed">
                  On Android, open the copied link in Chrome, allow Drive access, then paste the callback URL or code here:
                </p>
                <div className="flex flex-col sm:flex-row gap-2">
                  <input
                    value={manualCode}
                    onChange={(e) => setManualCode(e.target.value)}
                    placeholder="Paste callback URL or code..."
                    className="flex-1 min-w-0 px-2.5 py-1.5 text-xs font-mono bg-white text-slate-900 border border-amber-300 rounded-lg"
                  />
                  <button
                    type="button"
                    disabled={deviceBusy || !manualCode.trim()}
                    onClick={() => void handleCompletePostLoginManual()}
                    className="px-3 py-1.5 rounded-lg bg-amber-700 hover:bg-amber-800 text-white text-xs font-semibold disabled:opacity-50 shrink-0"
                  >
                    Verify &amp; Sync
                  </button>
                </div>
              </div>
            )}

            <button
              type="button"
              onClick={() => {
                stopPolling();
                onAuthenticated(pendingUser);
              }}
              className="w-full py-2 text-xs font-medium text-slate-600 hover:text-slate-900 hover:underline"
            >
              Skip for now &amp; enter app offline
            </button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="min-h-[100dvh] w-full bg-gradient-to-br from-[#07171F] via-[#0B222D] to-[#11424F] flex items-center justify-center p-4 safe-top safe-bottom">
      <div className="w-full max-w-md space-y-4 my-4">
        {/* Primary Card: First-Time Admin Setup OR Standard Sign In */}
        <div className="bg-white rounded-2xl shadow-2xl border border-white/20 overflow-hidden">
          <div className="bg-gradient-to-r from-[#07171F] to-[#0D3443] px-6 py-5 text-white flex items-center gap-3">
            <img
              src="/app_icon.png"
              alt="WBIFMS"
              className="w-11 h-11 rounded-xl bg-white p-1 object-contain shrink-0"
            />
            <div className="min-w-0">
              <h1 className="text-base font-bold leading-tight">
                WBIFMS Bill &amp; Allotment Manager
              </h1>
              <p className="text-xs text-emerald-300/90 mt-0.5 flex items-center gap-1">
                <ShieldCheck className="w-3.5 h-3.5 shrink-0" />
                {needsSetup ? "First-Time Admin Account Setup" : "Secure Sign In"}
              </p>
            </div>
          </div>

          <form
            onSubmit={needsSetup ? handleSetup : handleLogin}
            className="p-5 sm:p-6 space-y-3.5 text-slate-900"
          >
            {needsSetup && (
              <div className="rounded-lg bg-teal-50 border border-teal-200 px-3 py-2.5 text-xs text-teal-950 leading-relaxed">
                <strong>New Office Setup?</strong> Create your primary <strong>Admin</strong> account below. Existing local data stays untouched.
              </div>
            )}

            {error && (
              <div className="rounded-lg bg-red-50 border border-red-200 px-3 py-2 text-xs text-red-900 font-medium">
                {error}
              </div>
            )}

            {info && (
              <div className="rounded-lg bg-emerald-50 border border-emerald-200 px-3 py-2 text-xs text-emerald-900 font-medium">
                {info}
              </div>
            )}

            <div>
              <label className="block text-xs font-semibold text-slate-700 mb-1">
                {needsSetup ? "User ID *" : "User ID or Email ID"}
              </label>
              <input
                type="text"
                autoComplete="username"
                autoFocus
                value={userId}
                onChange={(e) => setUserId(e.target.value)}
                placeholder={needsSetup ? "e.g., admin" : "Enter User ID or Email ID"}
                className="w-full px-3 py-2.5 text-sm bg-white text-slate-900 border border-slate-300 rounded-lg"
              />
            </div>

            {needsSetup && (
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-semibold text-slate-700 mb-1">
                    Display Name (optional)
                  </label>
                  <input
                    type="text"
                    value={displayName}
                    onChange={(e) => setDisplayName(e.target.value)}
                    placeholder="e.g., Head Clerk / BDO"
                    className="w-full px-3 py-2 text-sm bg-white text-slate-900 border border-slate-300 rounded-lg"
                  />
                </div>
                <div>
                  <label className="block text-xs font-semibold text-slate-700 mb-1">
                    Email ID (optional)
                  </label>
                  <input
                    type="email"
                    autoComplete="email"
                    value={email}
                    onChange={(e) => setEmail(e.target.value)}
                    placeholder="e.g., admin@gmail.com"
                    className="w-full px-3 py-2 text-sm bg-white text-slate-900 border border-slate-300 rounded-lg"
                  />
                </div>
              </div>
            )}

            <div>
              <label className="block text-xs font-semibold text-slate-700 mb-1">
                Password
              </label>
              <div className="relative">
                <input
                  type={showPwd ? "text" : "password"}
                  autoComplete={needsSetup ? "new-password" : "current-password"}
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder={needsSetup ? "Min 6 characters" : "Enter your password"}
                  className="w-full pl-3 pr-10 py-2.5 text-sm bg-white text-slate-900 border border-slate-300 rounded-lg"
                />
                <button
                  type="button"
                  onClick={() => setShowPwd((v) => !v)}
                  aria-label={showPwd ? "Hide password" : "Show password"}
                  className="compact-control absolute right-2 top-1/2 -translate-y-1/2 p-1 text-slate-500 hover:text-slate-800"
                >
                  {showPwd ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
                </button>
              </div>
            </div>

            {needsSetup && (
              <div>
                <label className="block text-xs font-semibold text-slate-700 mb-1">
                  Confirm Password
                </label>
                <input
                  type={showPwd ? "text" : "password"}
                  autoComplete="new-password"
                  value={confirmPassword}
                  onChange={(e) => setConfirmPassword(e.target.value)}
                  placeholder="Re-enter password"
                  className="w-full px-3 py-2.5 text-sm bg-white text-slate-900 border border-slate-300 rounded-lg"
                />
              </div>
            )}

            <button
              type="submit"
              disabled={busy}
              className="w-full inline-flex items-center justify-center gap-2 px-4 py-2.5 rounded-lg bg-teal-700 hover:bg-teal-800 text-white text-sm font-semibold shadow-sm disabled:opacity-60"
            >
              {busy ? (
                <Loader2 className="w-4 h-4 animate-spin" />
              ) : needsSetup ? (
                <UserPlus className="w-4 h-4" />
              ) : (
                <LogIn className="w-4 h-4" />
              )}
              {needsSetup ? "Create Admin & Enter App" : "Sign In"}
            </button>

            <div className="flex items-center gap-1.5 text-[11px] text-slate-500 pt-0.5">
              <Lock className="w-3 h-3 shrink-0 text-teal-700" />
              <span>
                Offline-first PBKDF2-SHA256 login. User accounts sync automatically via Google Drive backups.
              </span>
            </div>
          </form>
        </div>

        {/* Below Admin Creation Card: Dedicated New-Device Sign-In Flow (No Offline File Sharing) */}
        {needsSetup && (
          <div className="bg-white rounded-2xl shadow-2xl border border-emerald-200/60 overflow-hidden text-slate-900">
            <div className="bg-gradient-to-r from-[#0B3B48] to-[#0F766E] px-5 py-3.5 text-white flex items-center gap-2.5">
              <Smartphone className="w-5 h-5 shrink-0 text-emerald-200" />
              <div className="min-w-0">
                <h2 className="text-sm font-bold leading-tight">
                  Sign In on a New Device (Viewer / Operator / Existing User)
                </h2>
                <p className="text-[11px] text-emerald-100/90 mt-0.5">
                  Sign in, connect Google Drive, and automatically download the latest backup — no offline files needed.
                </p>
              </div>
            </div>

            <div className="p-5 space-y-3.5">
              {deviceError && (
                <div className="rounded-lg bg-red-50 border border-red-200 px-3 py-2 text-xs text-red-900 font-medium">
                  {deviceError}
                </div>
              )}
              {deviceInfo && (
                <div className="rounded-lg bg-sky-50 border border-sky-200 px-3 py-2 text-xs text-sky-950 font-medium">
                  {deviceInfo}
                </div>
              )}

              {deviceStep === "credentials" ? (
                <form onSubmit={handleDeviceCredentialsNext} className="space-y-3">
                  <div>
                    <label className="block text-xs font-semibold text-slate-700 mb-1">
                      User ID or Email ID
                    </label>
                    <input
                      type="text"
                      autoComplete="username"
                      value={deviceIdentifier}
                      onChange={(e) => setDeviceIdentifier(e.target.value)}
                      placeholder="e.g., viewer1 or viewer@gmail.com"
                      className="w-full px-3 py-2 text-sm bg-white text-slate-900 border border-slate-300 rounded-lg"
                    />
                  </div>
                  <div>
                    <label className="block text-xs font-semibold text-slate-700 mb-1">
                      Password
                    </label>
                    <div className="relative">
                      <input
                        type={showDevicePwd ? "text" : "password"}
                        autoComplete="current-password"
                        value={devicePassword}
                        onChange={(e) => setDevicePassword(e.target.value)}
                        placeholder="Password given by Admin"
                        className="w-full pl-3 pr-10 py-2 text-sm bg-white text-slate-900 border border-slate-300 rounded-lg"
                      />
                      <button
                        type="button"
                        onClick={() => setShowDevicePwd((v) => !v)}
                        aria-label={showDevicePwd ? "Hide password" : "Show password"}
                        className="compact-control absolute right-2 top-1/2 -translate-y-1/2 p-1 text-slate-500 hover:text-slate-800"
                      >
                        {showDevicePwd ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
                      </button>
                    </div>
                  </div>
                  <button
                    type="submit"
                    disabled={deviceBusy}
                    className="w-full inline-flex items-center justify-center gap-2 px-4 py-2.5 rounded-lg bg-slate-900 hover:bg-slate-800 text-white text-sm font-semibold disabled:opacity-60"
                  >
                    {deviceBusy ? (
                      <Loader2 className="w-4 h-4 animate-spin" />
                    ) : (
                      <Cloud className="w-4 h-4 text-emerald-300" />
                    )}
                    Continue &amp; Connect Google Drive
                  </button>
                </form>
              ) : (
                <form onSubmit={handleStartDeviceOAuth} className="space-y-3">
                  <div className="flex items-center justify-between gap-2 text-[11px] bg-slate-50 border border-slate-200 rounded-lg px-2.5 py-2">
                    <span className="truncate text-slate-700">
                      Account: <strong className="font-mono text-slate-900">{deviceIdentifier}</strong>
                    </span>
                    <button
                      type="button"
                      onClick={() => {
                        stopPolling();
                        setDeviceStep("credentials");
                        setDeviceError("");
                        setDeviceInfo("");
                      }}
                      className="compact-control inline-flex items-center gap-1 text-teal-800 font-semibold hover:underline shrink-0"
                    >
                      <ArrowLeft className="w-3 h-3" />
                      Back
                    </button>
                  </div>

                  {!gdStatus?.connected && !gdStatus?.configured && (
                    <div className="space-y-2.5 rounded-lg border border-slate-200 bg-slate-50/70 p-3">
                      <div className="text-[11px] font-semibold text-slate-700">
                        One-Time Device Google Drive Setup (hidden after sign-in for Viewers &amp; Operators)
                      </div>
                      <input
                        value={gdClientId}
                        onChange={(e) => setGdClientId(e.target.value)}
                        placeholder="Google OAuth Client ID *"
                        className="w-full px-2.5 py-2 text-xs font-mono bg-white text-slate-900 border border-slate-300 rounded-lg"
                      />
                      <input
                        type="password"
                        value={gdClientSecret}
                        onChange={(e) => setGdClientSecret(e.target.value)}
                        placeholder="Client Secret (optional — for Desktop OAuth)"
                        className="w-full px-2.5 py-2 text-xs font-mono bg-white text-slate-900 border border-slate-300 rounded-lg"
                      />
                    </div>
                  )}

                  {!gdStatus?.connected && gdStatus?.configured && (
                    <div className="rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-[11px] text-emerald-900 flex items-center gap-1.5">
                      <Lock className="w-3.5 h-3.5 shrink-0" />
                      <span>
                        Google OAuth is already configured on this device (credentials hidden for security).
                      </span>
                    </div>
                  )}

                  {!gdStatus?.connected && (
                    <div className="grid grid-cols-1 gap-2.5">
                      <div>
                        <label className="block text-[11px] font-semibold text-slate-700 mb-1">
                          Drive Access Mode
                        </label>
                        <select
                          value={gdScope}
                          onChange={(e) => setGdScope(e.target.value as DriveScope)}
                          className="w-full px-2.5 py-2 text-xs bg-white text-slate-900 border border-slate-300 rounded-lg"
                        >
                          <option value="drive.readonly">
                            Viewer / Read-Only (drive.readonly — Download Only)
                          </option>
                          <option value="drive.file">
                            Operator / Admin (drive.file — Full Sync)
                          </option>
                        </select>
                      </div>
                      {gdScope === "drive.readonly" && (
                        <div>
                          <label className="block text-[11px] font-semibold text-slate-700 mb-1">
                            Shared Folder ID or Google Drive Link *
                          </label>
                          <input
                            value={gdSharedFolderId}
                            onChange={(e) => setGdSharedFolderId(e.target.value)}
                            placeholder="Paste Folder ID or https://drive.google.com/drive/folders/..."
                            className="w-full px-2.5 py-2 text-xs font-mono bg-white text-slate-900 border border-slate-300 rounded-lg"
                          />
                        </div>
                      )}
                    </div>
                  )}

                  <div>
                    <label className="block text-[11px] font-semibold text-slate-700 mb-1">
                      Backup Password (only if cloud backup is encrypted)
                    </label>
                    <input
                      type="password"
                      value={backupPassword}
                      onChange={(e) => setBackupPassword(e.target.value)}
                      placeholder="Leave blank if backup is unencrypted"
                      className="w-full px-2.5 py-2 text-xs bg-white text-slate-900 border border-slate-300 rounded-lg"
                    />
                  </div>

                  <button
                    type="submit"
                    disabled={deviceBusy}
                    className="w-full inline-flex items-center justify-center gap-2 px-4 py-2.5 rounded-lg bg-teal-700 hover:bg-teal-800 text-white text-sm font-semibold disabled:opacity-60"
                  >
                    {deviceBusy ? (
                      <Loader2 className="w-4 h-4 animate-spin" />
                    ) : gdStatus?.connected ? (
                      <Download className="w-4 h-4" />
                    ) : (
                      <Cloud className="w-4 h-4" />
                    )}
                    {gdStatus?.connected
                      ? "Download Backup & Sign In"
                      : waitingOAuth
                      ? "Waiting for Google Sign-In..."
                      : "Connect Google Drive & Sign In"}
                  </button>

                  {authUrl && !gdStatus?.connected && (
                    <div className="rounded-lg border border-amber-200 bg-amber-50 p-3 space-y-2 text-[11px]">
                      <div className="flex flex-wrap items-center gap-2">
                        <button
                          type="button"
                          onClick={() => void copyAuthLink()}
                          className="compact-control inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-white border border-amber-300 text-amber-950 font-semibold hover:bg-amber-100"
                        >
                          {copiedUrl ? (
                            <>
                              <Check className="w-3.5 h-3.5 text-emerald-700" />
                              Copied Link
                            </>
                          ) : (
                            <>
                              <Copy className="w-3.5 h-3.5" />
                              Copy Sign-In Link (Android)
                            </>
                          )}
                        </button>
                      </div>
                      <p className="text-amber-900 leading-relaxed">
                        On Android, open the copied link in Chrome, allow Drive access, then copy the callback URL (or code) and paste it here:
                      </p>
                      <div className="flex flex-col sm:flex-row gap-2">
                        <input
                          value={manualCode}
                          onChange={(e) => setManualCode(e.target.value)}
                          placeholder="Paste callback URL or code..."
                          className="flex-1 min-w-0 px-2.5 py-1.5 text-xs font-mono bg-white text-slate-900 border border-amber-300 rounded-lg"
                        />
                        <button
                          type="button"
                          disabled={deviceBusy || !manualCode.trim()}
                          onClick={() => void handleCompleteDeviceManual()}
                          className="px-3 py-1.5 rounded-lg bg-amber-700 hover:bg-amber-800 text-white text-xs font-semibold disabled:opacity-50 shrink-0"
                        >
                          Verify, Download &amp; Sign In
                        </button>
                      </div>
                    </div>
                  )}
                </form>
              )}
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
