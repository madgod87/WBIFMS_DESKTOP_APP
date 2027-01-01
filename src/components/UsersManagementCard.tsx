import React, { useCallback, useEffect, useState } from "react";
import {
  CheckCircle2,
  Cloud,
  KeyRound,
  Loader2,
  Lock,
  Pencil,
  Plus,
  Shield,
  Trash2,
  UserCheck,
  UserX,
  Users,
  X,
} from "lucide-react";
import { api } from "../api/client";
import type { AuthUser, ModuleCode, UserRole } from "../types/wbifms";
import {
  ALL_MODULE_CODES,
  MODULE_DEFINITIONS,
  VIEWER_FORBIDDEN_MODULES,
  defaultModulesForRole,
} from "../utils/modules";

interface UsersManagementCardProps {
  currentUser: AuthUser;
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onCurrentUserChanged: () => Promise<void>;
}

const ROLE_META: Record<UserRole, { label: string; badge: string; desc: string }> = {
  admin: {
    label: "Admin",
    badge: "bg-indigo-100 text-indigo-900 border-indigo-300",
    desc: "Full access + manage users, passwords, roles, Drive OAuth seeds & F1–F10 modules.",
  },
  operator: {
    label: "Operator",
    badge: "bg-teal-100 text-teal-900 border-teal-300",
    desc: "Full app data & Google Drive backup power for assigned F1–F10 modules (no user management).",
  },
  viewer: {
    label: "Viewer",
    badge: "bg-amber-100 text-amber-900 border-amber-300",
    desc: "Read-only view & PDF/Excel download. F4/F5/F7/F8/F10 are OFF by default, but Admin can grant or revoke ANY F1–F10 module (edits & Drive uploads stay blocked).",
  },
};

export const UsersManagementCard: React.FC<UsersManagementCardProps> = ({
  currentUser,
  onNotify,
  onCurrentUserChanged,
}) => {
  const [users, setUsers] = useState<AuthUser[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);

  // Create form state
  const [newUserId, setNewUserId] = useState("");
  const [newDisplayName, setNewDisplayName] = useState("");
  const [newEmail, setNewEmail] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [newRole, setNewRole] = useState<UserRole>("viewer");
  const [newModules, setNewModules] = useState<ModuleCode[]>(defaultModulesForRole("viewer"));
  const [newGdClientId, setNewGdClientId] = useState("");
  const [newGdSecret, setNewGdSecret] = useState("");
  const [newGdFolder, setNewGdFolder] = useState("");

  // Edit modal state
  const [editing, setEditing] = useState<AuthUser | null>(null);
  const [editDisplayName, setEditDisplayName] = useState("");
  const [editEmail, setEditEmail] = useState("");
  const [editRole, setEditRole] = useState<UserRole>("viewer");
  const [editModules, setEditModules] = useState<ModuleCode[]>([]);
  const [editActive, setEditActive] = useState(true);
  const [editGdClientId, setEditGdClientId] = useState("");
  const [editGdSecret, setEditGdSecret] = useState("");
  const [editGdFolder, setEditGdFolder] = useState("");

  // Password reset modal state
  const [pwdTarget, setPwdTarget] = useState<AuthUser | null>(null);
  const [pwdValue, setPwdValue] = useState("");

  const loadUsers = useCallback(async () => {
    setLoading(true);
    try {
      const list = await api.listUsers();
      setUsers(list);
    } catch (err) {
      onNotify(`Failed loading users: ${String(err)}`, "error");
    } finally {
      setLoading(false);
    }
  }, [onNotify]);

  useEffect(() => {
    void loadUsers();
  }, [loadUsers]);

  const copyFromCurrentDriveSettings = async (
    setCid: (v: string) => void,
    setFolder: (v: string) => void
  ) => {
    try {
      const st = await api.gdriveStatus();
      if (st.client_id) setCid(st.client_id);
      const fid = st.drive_folder_id || st.shared_folder_id;
      if (fid) setFolder(fid);
      onNotify(
        "Copied Client ID & Folder ID from current Drive settings (re-enter Client Secret only if needed).",
        "info"
      );
    } catch (err) {
      onNotify(`Could not read Drive settings: ${String(err)}`, "error");
    }
  };

  const toggleModule = (
    list: ModuleCode[],
    setter: (next: ModuleCode[]) => void,
    code: ModuleCode
  ) => {
    if (list.includes(code)) {
      setter(list.filter((c) => c !== code));
    } else {
      const next = ALL_MODULE_CODES.filter((m) => m === code || list.includes(m));
      setter(next);
    }
  };

  const handleNewRoleChange = (role: UserRole) => {
    setNewRole(role);
    setNewModules(defaultModulesForRole(role));
  };

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (newUserId.trim().length < 3) {
      onNotify("User ID must be at least 3 characters.", "error");
      return;
    }
    if (newPassword.length < 6) {
      onNotify("Password must be at least 6 characters.", "error");
      return;
    }
    setBusy(true);
    try {
      await api.createUser({
        user_id: newUserId.trim(),
        display_name: newDisplayName.trim() || newUserId.trim(),
        email: newEmail.trim() || undefined,
        password: newPassword,
        role: newRole,
        allowed_modules: newModules,
        gdrive_client_id: newGdClientId.trim() || undefined,
        gdrive_client_secret: newGdSecret.trim() || undefined,
        gdrive_shared_folder_id: newGdFolder.trim() || undefined,
      });
      onNotify(`Created user '${newUserId.trim()}' (${ROLE_META[newRole].label}).`, "success");
      setNewUserId("");
      setNewDisplayName("");
      setNewEmail("");
      setNewPassword("");
      setNewRole("viewer");
      setNewModules(defaultModulesForRole("viewer"));
      setNewGdClientId("");
      setNewGdSecret("");
      setNewGdFolder("");
      await loadUsers();
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setBusy(false);
    }
  };

  const openEdit = (u: AuthUser) => {
    setEditing(u);
    setEditDisplayName(u.display_name);
    setEditEmail(u.email || "");
    setEditRole(u.role);
    setEditModules(u.effective_modules ?? u.allowed_modules);
    setEditActive(u.active);
    setEditGdClientId(u.gdrive_client_id || "");
    setEditGdSecret("");
    setEditGdFolder(u.gdrive_shared_folder_id || "");
  };

  const handleSaveEdit = async () => {
    if (!editing) return;
    setBusy(true);
    try {
      await api.updateUser(editing.user_id, {
        display_name: editDisplayName.trim() || editing.user_id,
        email: editEmail.trim(),
        role: editRole,
        allowed_modules: editModules,
        active: editActive,
        gdrive_client_id: editGdClientId.trim(),
        gdrive_client_secret: editGdSecret.trim() ? editGdSecret.trim() : undefined,
        gdrive_shared_folder_id: editGdFolder.trim(),
      });
      onNotify(`Updated user '${editing.user_id}'.`, "success");
      const editedSelf = editing.user_id.toLowerCase() === currentUser.user_id.toLowerCase();
      setEditing(null);
      await loadUsers();
      if (editedSelf) {
        await onCurrentUserChanged();
      }
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setBusy(false);
    }
  };

  const handleResetPassword = async () => {
    if (!pwdTarget) return;
    if (pwdValue.length < 6) {
      onNotify("New password must be at least 6 characters.", "error");
      return;
    }
    setBusy(true);
    try {
      await api.changeUserPassword(pwdTarget.user_id, pwdValue);
      onNotify(`Password updated for '${pwdTarget.user_id}'. Existing sessions were signed out.`, "success");
      setPwdTarget(null);
      setPwdValue("");
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setBusy(false);
    }
  };

  const handleDelete = async (u: AuthUser) => {
    if (
      !window.confirm(
        `Delete user '${u.user_id}' (${ROLE_META[u.role].label})?\n\nThey will be signed out immediately.`
      )
    ) {
      return;
    }
    setBusy(true);
    try {
      await api.deleteUser(u.user_id);
      onNotify(`Deleted user '${u.user_id}'.`, "info");
      await loadUsers();
    } catch (err) {
      onNotify(String(err), "error");
    } finally {
      setBusy(false);
    }
  };

  const renderModuleCheckboxes = (
    role: UserRole,
    selected: ModuleCode[],
    setter: (next: ModuleCode[]) => void
  ) => (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-[11px] font-semibold text-slate-700">
          Allowed Modules (F1–F10) — Admin can override any module
        </span>
        <div className="flex flex-wrap gap-1.5">
          <button
            type="button"
            onClick={() => setter([...ALL_MODULE_CODES])}
            className="compact-control px-2 py-0.5 text-[10px] font-semibold rounded border border-slate-300 bg-white text-slate-700 hover:bg-slate-50"
          >
            Grant All
          </button>
          <button
            type="button"
            onClick={() => setter(defaultModulesForRole(role))}
            className="compact-control px-2 py-0.5 text-[10px] font-semibold rounded border border-slate-300 bg-white text-slate-700 hover:bg-slate-50"
          >
            Role Default
          </button>
          <button
            type="button"
            onClick={() => setter([])}
            className="compact-control px-2 py-0.5 text-[10px] font-semibold rounded border border-slate-300 bg-white text-red-700 hover:bg-red-50"
          >
            Clear All
          </button>
        </div>
      </div>
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-5 gap-1.5">
        {MODULE_DEFINITIONS.map((m) => {
          const defaultOffForViewer =
            role === "viewer" && VIEWER_FORBIDDEN_MODULES.includes(m.code);
          const checked = selected.includes(m.code);
          return (
            <label
              key={m.code}
              className={`flex items-start gap-2 rounded-lg border px-2 py-1.5 text-[11px] transition-colors cursor-pointer ${
                checked
                  ? defaultOffForViewer
                    ? "bg-amber-50 border-amber-400 text-amber-950 font-medium"
                    : "bg-teal-50 border-teal-400 text-teal-950 font-medium"
                  : "bg-white border-slate-200 text-slate-700 hover:bg-slate-50"
              }`}
              title={`${m.code}: ${m.label}`}
            >
              <input
                type="checkbox"
                checked={checked}
                onChange={() => toggleModule(selected, setter, m.code)}
                className="mt-0.5 rounded border-slate-300 text-teal-700 shrink-0"
              />
              <span className="min-w-0 leading-tight">
                <strong className="font-mono">{m.code}</strong> {m.shortLabel}
                {defaultOffForViewer && (
                  <span className="block text-[9px] text-amber-700 font-semibold">
                    {checked ? "Admin override (RO)" : "Off by default"}
                  </span>
                )}
              </span>
            </label>
          );
        })}
      </div>
    </div>
  );

  return (
    <div className="bg-white rounded-xl border border-slate-200 shadow-xs p-5 space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2.5">
          <Users className="w-5 h-5 text-indigo-700" />
          <div>
            <h3 className="text-sm font-bold text-slate-900">
              Users, Roles &amp; F1–F10 Module Access (Admin Only)
            </h3>
            <p className="text-[11px] text-slate-500">
              Create accounts, change passwords, switch roles, delete users, override any F1–F10 module, and pre-fill Google Drive OAuth credentials. Syncs inside Google Drive backups.
            </p>
          </div>
        </div>
        <span className="inline-flex items-center gap-1 text-[11px] font-semibold px-2.5 py-1 rounded-full bg-indigo-50 text-indigo-900 border border-indigo-200">
          <Shield className="w-3.5 h-3.5" />
          {users.length} Account{users.length === 1 ? "" : "s"}
        </span>
      </div>

      {/* Create New User Form */}
      <form
        onSubmit={handleCreate}
        className="rounded-xl border border-slate-200 bg-slate-50/70 p-4 space-y-3"
      >
        <div className="flex items-center gap-1.5 text-xs font-bold text-slate-800">
          <Plus className="w-4 h-4 text-teal-700" />
          Add New User
        </div>
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-5 gap-3">
          <div>
            <label className="block text-[11px] font-medium text-slate-700 mb-1">
              User ID *
            </label>
            <input
              value={newUserId}
              onChange={(e) => setNewUserId(e.target.value)}
              placeholder="e.g., viewer1"
              className="w-full px-3 py-2 text-xs bg-white text-slate-900 border border-slate-300 rounded-lg"
            />
          </div>
          <div>
            <label className="block text-[11px] font-medium text-slate-700 mb-1">
              Display Name
            </label>
            <input
              value={newDisplayName}
              onChange={(e) => setNewDisplayName(e.target.value)}
              placeholder="e.g., Accounts Viewer"
              className="w-full px-3 py-2 text-xs bg-white text-slate-900 border border-slate-300 rounded-lg"
            />
          </div>
          <div>
            <label className="block text-[11px] font-medium text-slate-700 mb-1">
              Email ID (for sign-in &amp; Drive)
            </label>
            <input
              type="email"
              value={newEmail}
              onChange={(e) => setNewEmail(e.target.value)}
              placeholder="e.g., name@gmail.com"
              className="w-full px-3 py-2 text-xs bg-white text-slate-900 border border-slate-300 rounded-lg"
            />
          </div>
          <div>
            <label className="block text-[11px] font-medium text-slate-700 mb-1">
              Password (min 6 chars) *
            </label>
            <input
              type="password"
              value={newPassword}
              onChange={(e) => setNewPassword(e.target.value)}
              placeholder="Set password"
              className="w-full px-3 py-2 text-xs bg-white text-slate-900 border border-slate-300 rounded-lg"
            />
          </div>
          <div>
            <label className="block text-[11px] font-medium text-slate-700 mb-1">
              Role *
            </label>
            <select
              value={newRole}
              onChange={(e) => handleNewRoleChange(e.target.value as UserRole)}
              className="w-full px-3 py-2 text-xs bg-white text-slate-900 border border-slate-300 rounded-lg"
            >
              <option value="viewer">Viewer (Read-Only, Download Allowed)</option>
              <option value="operator">Operator (Full Data &amp; Drive Power)</option>
              <option value="admin">Admin (Full Power + Manage Users)</option>
            </select>
          </div>
        </div>
        <p className="text-[11px] text-slate-600">
          {ROLE_META[newRole].desc} Remember to also add the user&apos;s Gmail to Google Cloud{" "}
          <strong>Test Users</strong> and share your <strong>WBIFMS Backups</strong> folder with them.
        </p>

        {renderModuleCheckboxes(newRole, newModules, setNewModules)}

        {/* Optional Google Drive OAuth pre-fill */}
        <div className="rounded-lg border border-slate-200 bg-white p-3 space-y-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold text-slate-700">
              <Cloud className="w-3.5 h-3.5 text-teal-700" />
              Optional: Pre-fill Google Drive OAuth for this User (auto-applied on sign-in)
            </span>
            <button
              type="button"
              onClick={() => void copyFromCurrentDriveSettings(setNewGdClientId, setNewGdFolder)}
              className="compact-control px-2 py-0.5 text-[10px] font-semibold rounded border border-teal-300 bg-teal-50 text-teal-900 hover:bg-teal-100"
            >
              Copy from current Drive Settings
            </button>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-2.5">
            <input
              value={newGdClientId}
              onChange={(e) => setNewGdClientId(e.target.value)}
              placeholder="Google OAuth Client ID (optional)"
              className="w-full px-2.5 py-1.5 text-[11px] font-mono bg-white text-slate-900 border border-slate-300 rounded-lg"
            />
            <input
              type="password"
              value={newGdSecret}
              onChange={(e) => setNewGdSecret(e.target.value)}
              placeholder="Client Secret (optional)"
              className="w-full px-2.5 py-1.5 text-[11px] font-mono bg-white text-slate-900 border border-slate-300 rounded-lg"
            />
            <input
              value={newGdFolder}
              onChange={(e) => setNewGdFolder(e.target.value)}
              placeholder="Shared Folder ID / Drive URL (optional)"
              className="w-full px-2.5 py-1.5 text-[11px] font-mono bg-white text-slate-900 border border-slate-300 rounded-lg"
            />
          </div>
        </div>

        <button
          type="submit"
          disabled={busy}
          className="inline-flex items-center gap-1.5 px-4 py-2 text-xs font-semibold rounded-lg bg-teal-700 hover:bg-teal-800 text-white disabled:opacity-60"
        >
          {busy ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Plus className="w-3.5 h-3.5" />}
          Create User
        </button>
      </form>

      {/* Existing Users List */}
      <div className="space-y-2">
        {loading ? (
          <div className="text-xs text-slate-500 py-4 text-center">Loading users...</div>
        ) : (
          users.map((u) => {
            const isSelf = u.user_id.toLowerCase() === currentUser.user_id.toLowerCase();
            const meta = ROLE_META[u.role] ?? ROLE_META.viewer;
            return (
              <div
                key={u.user_id}
                className={`rounded-xl border p-3.5 flex flex-col gap-2.5 ${
                  u.active ? "bg-white border-slate-200" : "bg-slate-50 border-slate-200 opacity-75"
                }`}
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex flex-wrap items-center gap-2 min-w-0">
                    <span className="font-mono text-xs font-bold text-slate-900">
                      {u.user_id}
                    </span>
                    {u.display_name && u.display_name !== u.user_id && (
                      <span className="text-xs text-slate-600">({u.display_name})</span>
                    )}
                    {u.email && (
                      <span className="text-[11px] font-mono text-slate-600 bg-slate-100 border border-slate-200 px-1.5 py-0.5 rounded">
                        {u.email}
                      </span>
                    )}
                    <span
                      className={`text-[10px] font-bold uppercase px-2 py-0.5 rounded-full border ${meta.badge}`}
                    >
                      {meta.label}
                    </span>
                    {u.gdrive_client_id && (
                      <span className="inline-flex items-center gap-1 text-[10px] font-semibold px-2 py-0.5 rounded-full bg-sky-50 text-sky-900 border border-sky-200">
                        <Cloud className="w-3 h-3" />
                        OAuth Pre-filled
                      </span>
                    )}
                    {isSelf && (
                      <span className="text-[10px] font-semibold px-2 py-0.5 rounded-full bg-emerald-50 text-emerald-800 border border-emerald-200">
                        You
                      </span>
                    )}
                    {!u.active && (
                      <span className="inline-flex items-center gap-1 text-[10px] font-semibold px-2 py-0.5 rounded-full bg-rose-50 text-rose-800 border border-rose-200">
                        <UserX className="w-3 h-3" />
                        Disabled
                      </span>
                    )}
                  </div>
                  <div className="flex flex-wrap items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => openEdit(u)}
                      className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] font-medium rounded-md border border-slate-300 bg-white text-slate-800 hover:bg-slate-50"
                    >
                      <Pencil className="w-3 h-3" />
                      Role / Modules
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setPwdTarget(u);
                        setPwdValue("");
                      }}
                      className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] font-medium rounded-md border border-slate-300 bg-white text-slate-800 hover:bg-amber-50 hover:border-amber-300"
                    >
                      <KeyRound className="w-3 h-3" />
                      Password
                    </button>
                    {!isSelf && (
                      <button
                        type="button"
                        onClick={() => void handleDelete(u)}
                        disabled={busy}
                        className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] font-medium rounded-md border border-red-200 bg-white text-red-700 hover:bg-red-50 disabled:opacity-50"
                      >
                        <Trash2 className="w-3 h-3" />
                        Delete
                      </button>
                    )}
                  </div>
                </div>
                <div className="flex flex-wrap items-center gap-1">
                  {ALL_MODULE_CODES.map((code) => {
                    const granted = (u.effective_modules ?? []).includes(code);
                    const def = MODULE_DEFINITIONS.find((d) => d.code === code);
                    return (
                      <span
                        key={code}
                        title={`${code}: ${def?.label || code}`}
                        className={`text-[10px] font-mono px-1.5 py-0.5 rounded border ${
                          granted
                            ? "bg-teal-50 text-teal-900 border-teal-200 font-semibold"
                            : "bg-slate-100 text-slate-400 border-slate-200 line-through"
                        }`}
                      >
                        {code}
                      </span>
                    );
                  })}
                </div>
              </div>
            );
          })
        )}
      </div>

      {/* Edit User Modal */}
      {editing && (
        <div className="fixed inset-0 z-50 bg-slate-900/50 flex items-center justify-center p-3">
          <div className="bg-white rounded-2xl shadow-2xl border border-slate-200 max-w-2xl w-full max-h-[92dvh] overflow-y-auto p-5 space-y-4">
            <div className="flex items-center justify-between gap-2 border-b border-slate-100 pb-3">
              <div>
                <h4 className="text-sm font-bold text-slate-900">
                  Edit User: <span className="font-mono text-indigo-800">{editing.user_id}</span>
                </h4>
                <p className="text-[11px] text-slate-500">
                  Changes take effect immediately on this user&apos;s next action.
                </p>
              </div>
              <button
                type="button"
                onClick={() => setEditing(null)}
                className="p-1.5 rounded-lg hover:bg-slate-100 text-slate-500"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
              <div>
                <label className="block text-[11px] font-medium text-slate-700 mb-1">
                  Display Name
                </label>
                <input
                  value={editDisplayName}
                  onChange={(e) => setEditDisplayName(e.target.value)}
                  className="w-full px-3 py-2 text-xs bg-white text-slate-900 border border-slate-300 rounded-lg"
                />
              </div>
              <div>
                <label className="block text-[11px] font-medium text-slate-700 mb-1">
                  Email ID (for sign-in &amp; Drive)
                </label>
                <input
                  type="email"
                  value={editEmail}
                  onChange={(e) => setEditEmail(e.target.value)}
                  placeholder="name@gmail.com"
                  className="w-full px-3 py-2 text-xs bg-white text-slate-900 border border-slate-300 rounded-lg"
                />
              </div>
              <div>
                <label className="block text-[11px] font-medium text-slate-700 mb-1">
                  Role
                </label>
                <select
                  value={editRole}
                  onChange={(e) => setEditRole(e.target.value as UserRole)}
                  className="w-full px-3 py-2 text-xs bg-white text-slate-900 border border-slate-300 rounded-lg"
                >
                  <option value="viewer">Viewer (Read-Only, Download Allowed)</option>
                  <option value="operator">Operator (Full Data &amp; Drive Power)</option>
                  <option value="admin">Admin (Full Power + Manage Users)</option>
                </select>
              </div>
            </div>

            <label className="inline-flex items-center gap-2 text-xs text-slate-800 cursor-pointer">
              <input
                type="checkbox"
                checked={editActive}
                onChange={(e) => setEditActive(e.target.checked)}
                className="rounded border-slate-300 text-teal-700"
              />
              <UserCheck className="w-3.5 h-3.5 text-emerald-700" />
              <span>Account Active (unchecking disables login and signs user out immediately)</span>
            </label>

            {renderModuleCheckboxes(editRole, editModules, setEditModules)}

            <div className="rounded-lg border border-slate-200 bg-slate-50 p-3 space-y-2">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold text-slate-700">
                  <Cloud className="w-3.5 h-3.5 text-teal-700" />
                  Pre-filled Google Drive OAuth (auto-applied on sign-in)
                </span>
                <button
                  type="button"
                  onClick={() => void copyFromCurrentDriveSettings(setEditGdClientId, setEditGdFolder)}
                  className="compact-control px-2 py-0.5 text-[10px] font-semibold rounded border border-teal-300 bg-teal-50 text-teal-900 hover:bg-teal-100"
                >
                  Copy from current Drive Settings
                </button>
              </div>
              <div className="grid grid-cols-1 md:grid-cols-3 gap-2.5">
                <input
                  value={editGdClientId}
                  onChange={(e) => setEditGdClientId(e.target.value)}
                  placeholder="Google OAuth Client ID"
                  className="w-full px-2.5 py-1.5 text-[11px] font-mono bg-white text-slate-900 border border-slate-300 rounded-lg"
                />
                <input
                  type="password"
                  value={editGdSecret}
                  onChange={(e) => setEditGdSecret(e.target.value)}
                  placeholder={
                    editing.has_gdrive_client_secret
                      ? "Stored (leave blank to keep)"
                      : "Client Secret (optional)"
                  }
                  className="w-full px-2.5 py-1.5 text-[11px] font-mono bg-white text-slate-900 border border-slate-300 rounded-lg"
                />
                <input
                  value={editGdFolder}
                  onChange={(e) => setEditGdFolder(e.target.value)}
                  placeholder="Shared Folder ID / Drive URL"
                  className="w-full px-2.5 py-1.5 text-[11px] font-mono bg-white text-slate-900 border border-slate-300 rounded-lg"
                />
              </div>
            </div>

            <div className="flex justify-end gap-2 pt-2 border-t border-slate-100">
              <button
                type="button"
                onClick={() => setEditing(null)}
                className="px-3.5 py-2 text-xs font-medium rounded-lg border border-slate-300 text-slate-700 hover:bg-slate-50"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() => void handleSaveEdit()}
                className="inline-flex items-center gap-1.5 px-4 py-2 text-xs font-semibold rounded-lg bg-teal-700 hover:bg-teal-800 text-white disabled:opacity-60"
              >
                <CheckCircle2 className="w-3.5 h-3.5" />
                Save Changes
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Reset Password Modal */}
      {pwdTarget && (
        <div className="fixed inset-0 z-50 bg-slate-900/50 flex items-center justify-center p-3">
          <div className="bg-white rounded-2xl shadow-2xl border border-slate-200 max-w-sm w-full p-5 space-y-4">
            <div className="flex items-center justify-between gap-2">
              <h4 className="text-sm font-bold text-slate-900 flex items-center gap-1.5">
                <Lock className="w-4 h-4 text-amber-700" />
                Change Password: <span className="font-mono">{pwdTarget.user_id}</span>
              </h4>
              <button
                type="button"
                onClick={() => setPwdTarget(null)}
                className="p-1 rounded hover:bg-slate-100 text-slate-500"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <div>
              <label className="block text-[11px] font-medium text-slate-700 mb-1">
                New Password (min 6 characters)
              </label>
              <input
                type="password"
                autoFocus
                value={pwdValue}
                onChange={(e) => setPwdValue(e.target.value)}
                placeholder="Enter new password"
                className="w-full px-3 py-2 text-xs bg-white text-slate-900 border border-slate-300 rounded-lg"
              />
            </div>
            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setPwdTarget(null)}
                className="px-3 py-1.5 text-xs font-medium rounded-lg border border-slate-300 text-slate-700 hover:bg-slate-50"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={busy || pwdValue.length < 6}
                onClick={() => void handleResetPassword()}
                className="px-3.5 py-1.5 text-xs font-semibold rounded-lg bg-amber-700 hover:bg-amber-800 text-white disabled:opacity-50"
              >
                Update Password
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
