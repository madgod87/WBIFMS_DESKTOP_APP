import React, { useState } from "react";
import {
  Cloud,
  Eye,
  EyeOff,
  Loader2,
  Lock,
  ShieldCheck,
  UserPlus,
  LogIn,
} from "lucide-react";
import { api } from "../api/client";
import type { AuthUser } from "../types/wbifms";
import { GoogleDriveSyncCard } from "./GoogleDriveSyncCard";

interface AuthGateProps {
  needsSetup: boolean;
  onAuthenticated: (user: AuthUser) => void;
  onRefreshAuthStatus: () => Promise<void>;
}

export const AuthGate: React.FC<AuthGateProps> = ({
  needsSetup,
  onAuthenticated,
  onRefreshAuthStatus,
}) => {
  const [userId, setUserId] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [password, setPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [showPwd, setShowPwd] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [info, setInfo] = useState("");
  const [showDriveBootstrap, setShowDriveBootstrap] = useState(false);

  const handleLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    setError("");
    setInfo("");
    if (!userId.trim() || !password) {
      setError("Enter both User ID and password.");
      return;
    }
    setBusy(true);
    try {
      const res = await api.authLogin({ user_id: userId.trim(), password });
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
        password,
      });
      onAuthenticated(res.user);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="min-h-[100dvh] w-full bg-gradient-to-br from-[#07171F] via-[#0B222D] to-[#11424F] flex items-center justify-center p-4 safe-top safe-bottom">
      <div className="w-full max-w-md space-y-4">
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
            className="p-5 sm:p-6 space-y-4 text-slate-900"
          >
            {needsSetup && (
              <div className="rounded-lg bg-teal-50 border border-teal-200 px-3 py-2.5 text-xs text-teal-950 leading-relaxed">
                <strong>Welcome!</strong> Create your primary <strong>Admin</strong> account to
                protect this app. All existing bills, allotments, and settings stay completely untouched.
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
                User ID
              </label>
              <input
                type="text"
                autoComplete="username"
                autoFocus
                value={userId}
                onChange={(e) => setUserId(e.target.value)}
                placeholder={needsSetup ? "e.g., admin" : "Enter your User ID"}
                className="w-full px-3 py-2.5 text-sm bg-white text-slate-900 border border-slate-300 rounded-lg"
              />
            </div>

            {needsSetup && (
              <div>
                <label className="block text-xs font-semibold text-slate-700 mb-1">
                  Display Name (optional)
                </label>
                <input
                  type="text"
                  value={displayName}
                  onChange={(e) => setDisplayName(e.target.value)}
                  placeholder="e.g., Head Clerk / BDO"
                  className="w-full px-3 py-2.5 text-sm bg-white text-slate-900 border border-slate-300 rounded-lg"
                />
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

            <div className="flex items-center gap-1.5 text-[11px] text-slate-500 pt-1">
              <Lock className="w-3 h-3 shrink-0 text-teal-700" />
              <span>
                Offline-first PBKDF2-SHA256 login. User accounts sync automatically via Google Drive backups.
              </span>
            </div>
          </form>
        </div>

        {needsSetup && (
          <div className="text-center">
            <button
              type="button"
              onClick={() => setShowDriveBootstrap((v) => !v)}
              className="inline-flex items-center gap-1.5 text-xs font-medium text-emerald-200 hover:text-white underline underline-offset-2"
            >
              <Cloud className="w-3.5 h-3.5" />
              {showDriveBootstrap
                ? "Hide Google Drive Restore"
                : "New Viewer / Second Device? Fetch Team Backup from Google Drive First"}
            </button>
          </div>
        )}

        {needsSetup && showDriveBootstrap && (
          <div className="max-w-2xl mx-auto">
            <GoogleDriveSyncCard
              onNotify={(msg, type) => {
                if (type === "error") {
                  setError(msg);
                  setInfo("");
                } else {
                  setInfo(msg);
                  setError("");
                }
              }}
              onDataChanged={() => {
                void onRefreshAuthStatus();
              }}
              currentUserRole={null}
            />
          </div>
        )}
      </div>
    </div>
  );
};
