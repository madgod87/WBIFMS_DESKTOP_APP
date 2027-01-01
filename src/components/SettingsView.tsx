import React, { useEffect, useRef, useState } from "react";
import { Save, DatabaseBackup, Upload, FileSpreadsheet, CheckCircle2, RotateCcw, Eye, Trash2, AlertTriangle, FolderOpen, Github, GitBranch, Globe, MessageCircle } from "lucide-react";
import { api } from "../api/client";
import { isTauriRuntime, pickNativeFolder, setCachedDownloadDir } from "../utils/tauri";
import type {
  AccessImportSummary,
  AppSettings,
  AuthUser,
  DatabaseRestoreSummary,
  DatabaseStatus,
  BillTypeConfig,
  DeleteAllDataResult,
  TypstStatus,
} from "../types/wbifms";
import { ProfilesAndExtrasPanel } from "./ProfilesPanel";
import { GoogleDriveSyncCard } from "./GoogleDriveSyncCard";
import { UsersManagementCard } from "./UsersManagementCard";
import { UpdateCheckCard } from "./UpdateCheckCard";

interface SettingsViewProps {
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onSettingsSaved: (s: AppSettings) => void;
  onDataChanged: () => void;
  currentUser: AuthUser;
  onCurrentUserChanged: () => Promise<void>;
}

export const SettingsView: React.FC<SettingsViewProps> = ({
  onNotify,
  onSettingsSaved,
  onDataChanged,
  currentUser,
  onCurrentUserChanged,
}) => {
  const isViewer = currentUser.role === "viewer";
  const isAdmin = currentUser.role === "admin";
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [dbStatus, setDbStatus] = useState<DatabaseStatus | null>(null);
  const [emblemVersion, setEmblemVersion] = useState(0);
  const [emblemMissing, setEmblemMissing] = useState(false);
  const emblemInputRef = useRef<HTMLInputElement | null>(null);
  const restoreInputRef = useRef<HTMLInputElement | null>(null);
  const [restoringDb, setRestoringDb] = useState(false);
  const [restoreSummary, setRestoreSummary] = useState<DatabaseRestoreSummary | null>(null);
  const [deletingAll, setDeletingAll] = useState(false);
  const [deleteAllResult, setDeleteAllResult] = useState<DeleteAllDataResult | null>(null);
  const [billTypes, setBillTypes] = useState<BillTypeConfig[]>([]);
  const [typstStatus, setTypstStatus] = useState<TypstStatus | null>(null);
  const [editingBillTypeCode, setEditingBillTypeCode] = useState<string | null>(null);
  const [copyingBillTypeFrom, setCopyingBillTypeFrom] = useState<string | null>(null);
  const [billTypeForm, setBillTypeForm] = useState<BillTypeConfig>({
    code: "",
    display_name: "",
    entry_mode: "STANDARD",
    active: true,
    template_source: "",
  });
  const [replacementBillTypes, setReplacementBillTypes] = useState<Record<string, string>>({});
  const [previewingBillType, setPreviewingBillType] = useState<string | null>(null);

  // MS Access Importer state
  const [accdbFile, setAccdbFile] = useState<File | null>(null);
  const [showCsvFallback, setShowCsvFallback] = useState(false);
  const [tblBillsFile, setTblBillsFile] = useState<File | null>(null);
  const [tblBenFile, setTblBenFile] = useState<File | null>(null);
  const [tblHoaFile, setTblHoaFile] = useState<File | null>(null);
  const [importingAccess, setImportingAccess] = useState(false);
  const [accessSummary, setAccessSummary] = useState<AccessImportSummary | null>(null);

  const loadStatus = () => {
    api.getDatabaseStatus().then(setDbStatus).catch(() => {});
    api.getTypstStatus().then(setTypstStatus).catch(() => {});
  };

  useEffect(() => {
    api.getSettings().then(setSettings).catch((e) => onNotify(String(e), "error"));
    api.listBillTypes().then(setBillTypes).catch((e) => onNotify(String(e), "error"));
    loadStatus();
  }, []);

  if (!settings) {
    return <div className="text-sm text-slate-500">Loading settings...</div>;
  }

  const update = (key: keyof AppSettings, value: string) => {
    setSettings({ ...settings, [key]: value });
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await api.saveSettings(settings);
      onSettingsSaved(settings);
      setEmblemVersion((v) => v + 1);
      setEmblemMissing(false);
      api.getTypstStatus().then(setTypstStatus).catch(() => {});
      onNotify("Office settings saved.", "success");
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const startNewBillType = () => {
    setEditingBillTypeCode(null);
    setCopyingBillTypeFrom(null);
    setBillTypeForm({
      code: "",
      display_name: "",
      entry_mode: "STANDARD",
      active: true,
      template_source: "",
    });
  };

  const editBillType = (type: BillTypeConfig) => {
    setEditingBillTypeCode(type.code);
    setCopyingBillTypeFrom(null);
    setBillTypeForm({ ...type });
  };

  const startNewBillTypeFrom = (type: BillTypeConfig) => {
    let copyIndex = 1;
    let code = "";
    do {
      const suffix = copyIndex === 1 ? "_NEW" : `_NEW${copyIndex}`;
      code = `${type.code.slice(0, 32 - suffix.length)}${suffix}`;
      copyIndex += 1;
    } while (billTypes.some((existing) => existing.code === code));
    setEditingBillTypeCode(null);
    setCopyingBillTypeFrom(type.display_name);
    setBillTypeForm({
      code,
      display_name: `${type.display_name} (New)`.slice(0, 100),
      entry_mode: type.entry_mode,
      active: true,
      template_source: type.template_source,
    });
    onNotify(
      `Started a new bill type based on archived ${type.display_name}. It will use a new code; the archived type and its bills will remain unchanged.`,
      "info"
    );
  };

  const handleBillTypeSave = async (e: React.FormEvent) => {
    e.preventDefault();
    const archivedSource = copyingBillTypeFrom;
    try {
      const result = await api.saveBillType({
        ...billTypeForm,
        code: editingBillTypeCode ?? billTypeForm.code.toUpperCase().replace(/\s+/g, "_"),
      });
      setBillTypes(result.bill_types);
      setEditingBillTypeCode(billTypeForm.code.toUpperCase());
      setCopyingBillTypeFrom(null);
      onNotify(
        `${archivedSource ? `Created a new bill type based on archived ${archivedSource}.` : "Bill type saved."} ${result.validation_message}`,
        result.validation_message.startsWith("Custom template compiled") ? "success" : "info"
      );
    } catch (err) {
      onNotify(`Bill type save failed: ${String(err)}`, "error");
    }
  };

  const handleBillTypePreview = async (type: BillTypeConfig) => {
    const previewWindow = window.open("about:blank", "_blank");
    if (!previewWindow) {
      onNotify("Allow pop-ups to open the bill type PDF preview.", "error");
      return;
    }
    setPreviewingBillType(type.code);
    try {
      const blob = await api.previewBillType(type.code);
      const previewUrl = URL.createObjectURL(blob);
      previewWindow.location.href = previewUrl;
      window.setTimeout(() => URL.revokeObjectURL(previewUrl), 60_000);
    } catch (error) {
      previewWindow.close();
      onNotify(`Template preview failed: ${String(error)}`, "error");
    } finally {
      setPreviewingBillType(null);
    }
  };

  const handleBillTypeTemplateUpload = async (file?: File) => {
    if (!file) return;
    if (!file.name.toLowerCase().endsWith(".typ")) {
      onNotify("Please choose a .typ Typst template file.", "error");
      return;
    }
    if (file.size > 2 * 1024 * 1024) {
      onNotify("Typst template must be no larger than 2 MB.", "error");
      return;
    }
    try {
      const source = await file.text();
      setBillTypeForm((current) => ({ ...current, template_source: source }));
      onNotify(`Loaded ${file.name}; save the bill type to assign this template.`, "success");
    } catch (err) {
      onNotify(`Template file could not be read: ${String(err)}`, "error");
    }
  };

  const handleBillTypeDeactivate = async (code: string) => {
    const replacementBillType = replacementBillTypes[code] ?? "";
    if (!replacementBillType) {
      onNotify("Select an active replacement type first.", "error");
      return;
    }
    const typeName = billTypes.find((type) => type.code === code)?.display_name ?? code;
    const replacementName = billTypes.find((type) => type.code === replacementBillType)?.display_name ?? replacementBillType;
    if (!window.confirm(`Deactivate ${typeName} and move all its existing bills to ${replacementName}? This cannot be undone from this screen.`)) {
      return;
    }
    try {
      const moved = await api.deactivateBillType(code, replacementBillType);
      setBillTypes(await api.listBillTypes());
      onNotify(`${code} deactivated; ${moved} existing bill(s) reassigned to ${replacementBillType}.`, "success");
    } catch (err) {
      onNotify(`Bill type deactivation failed: ${String(err)}`, "error");
    }
  };

  const handleBillTypeDelete = async (type: BillTypeConfig) => {
    if (
      !window.confirm(
        `Permanently delete inactive bill type '${type.display_name}' (${type.code})? This removes its configuration and custom template from the database.`
      )
    ) {
      return;
    }
    try {
      await api.deleteBillType(type.code);
      setBillTypes(await api.listBillTypes());
      if (editingBillTypeCode === type.code) {
        startNewBillType();
      }
      onNotify(`Deleted inactive bill type '${type.display_name}' (${type.code}).`, "success");
    } catch (err) {
      onNotify(`Could not delete bill type: ${String(err)}`, "error");
    }
  };

  const handleDeleteAllData = async () => {
    if (
      !window.confirm(
        "Delete ALL allotments, bills, beneficiaries, HOAs, and custom financial years?\n\nA full SQLite backup file (.db) will be created automatically before deleting."
      )
    ) {
      return;
    }
    setDeletingAll(true);
    setDeleteAllResult(null);
    try {
      try {
        await api.downloadDatabaseBackup();
      } catch {
        // Backend also saves a pre-delete .db backup file on disk before wiping
      }
      const res = await api.deleteAllData();
      setDeleteAllResult(res);
      loadStatus();
      onDataChanged();
      onNotify(res.message, "success");
    } catch (err) {
      onNotify(`Delete all data failed: ${String(err)}`, "error");
    } finally {
      setDeletingAll(false);
    }
  };

  const handleEmblemUpload = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    e.target.value = "";
    try {
      const savedPath = await api.uploadEmblem(file);
      const next = { ...settings, emblem_path: savedPath };
      setSettings(next);
      onSettingsSaved(next);
      setEmblemMissing(false);
      setEmblemVersion((v) => v + 1);
      onNotify("State Emblem image uploaded and saved.", "success");
    } catch (err) {
      onNotify(`Emblem upload failed: ${String(err)}`, "error");
    }
  };

  const handleBackupDb = async () => {
    try {
      const saved = await api.downloadDatabaseBackup();
      loadStatus();
      onNotify(`Portable SQLite backup downloaded: ${saved}`, "success");
    } catch (err) {
      onNotify(`Backup failed: ${String(err)}`, "error");
    }
  };

  const handleBackupFullBundle = async () => {
    try {
      const saved = await api.downloadFullBackupBundle();
      loadStatus();
      onNotify(
        `Full backup bundle (Database + Allotment PDFs + Restore Instructions) downloaded: ${saved}`,
        "success"
      );
    } catch (err) {
      onNotify(`Full backup bundle failed: ${String(err)}`, "error");
    }
  };

  const handleRunAutoBackupNow = async () => {
    try {
      await api.saveSettings(settings);
      const savedPath = await api.runAutoBackupNow();
      loadStatus();
      onNotify(`Saved daily backup to ${savedPath}`, "success");
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const handleRestoreDb = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    setRestoringDb(true);
    setRestoreSummary(null);
    try {
      const res = await api.restoreDatabase(file);
      setRestoreSummary(res);
      const [freshSettings] = await Promise.all([
        api.getSettings(),
        api.getDatabaseStatus().then(setDbStatus),
      ]);
      setSettings(freshSettings);
      onSettingsSaved(freshSettings);
      onDataChanged();
      onNotify(res.message, "success");
    } catch (err) {
      onNotify(`Restore failed: ${String(err)}`, "error");
    } finally {
      setRestoringDb(false);
    }
  };

  const handleImportAccessFile = async () => {
    if (!accdbFile) {
      onNotify("Please select your .accdb or .mdb file first.", "error");
      return;
    }
    setImportingAccess(true);
    setAccessSummary(null);
    try {
      const res = await api.importAccessFile(accdbFile);
      setAccessSummary(res);
      onDataChanged();
      onNotify(
        `Access import complete: ${res.bills_inserted} bills inserted, ${res.bills_updated} updated, ${res.beneficiaries_inserted} beneficiary rows.`,
        "success"
      );
    } catch (err) {
      onNotify(`Access import failed: ${String(err)}`, "error");
    } finally {
      setImportingAccess(false);
    }
  };

  const handleImportAccess = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!tblBillsFile || !tblBenFile) {
      onNotify("Please select both tblBills and tblBeneficiaries CSV files.", "error");
      return;
    }
    setImportingAccess(true);
    setAccessSummary(null);
    try {
      const res = await api.importAccessCsvs(
        tblBillsFile,
        tblBenFile,
        tblHoaFile ?? undefined
      );
      setAccessSummary(res);
      onDataChanged();
      onNotify(
        `Access import complete: ${res.bills_inserted} bills inserted, ${res.bills_updated} updated, ${res.beneficiaries_inserted} beneficiary rows.`,
        "success"
      );
    } catch (err) {
      onNotify(`Access import failed: ${String(err)}`, "error");
    } finally {
      setImportingAccess(false);
    }
  };

  return (
    <div className="space-y-6 max-w-4xl">
      <div>
        <h2 className="text-xl font-bold text-navy-900">Office Settings & Backup</h2>
        <p className="text-sm text-slate-500">
          Configure Google Drive cross-OS sync, Sanction Order letterhead, State Emblem image, bill output directory, Typst compiler, and SQLite backups.
        </p>
      </div>

      <UpdateCheckCard onNotify={onNotify} />

      <GoogleDriveSyncCard
        onNotify={onNotify}
        onDataChanged={onDataChanged}
        currentUserRole={currentUser.role}
      />

      {isAdmin && (
        <UsersManagementCard
          currentUser={currentUser}
          onNotify={onNotify}
          onCurrentUserChanged={onCurrentUserChanged}
        />
      )}

      {isViewer ? (
        <div className="bg-amber-50 border border-amber-200 rounded-xl p-4 text-xs text-amber-950 space-y-1">
          <div className="font-bold">Read-Only Viewer Account ({currentUser.user_id})</div>
          <p className="leading-relaxed">
            You can view permitted modules, export PDF &amp; Excel reports (except Bill Register), and fetch updated backups from Google Drive in Read-Only mode. Office settings, database restore/wipe, and backup uploads are restricted.
          </p>
        </div>
      ) : (
        <>
      <form
        onSubmit={handleSave}
        className="bg-white rounded-xl border border-slate-200 p-6 shadow-sm space-y-4"
      >
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Office Name (Header on Sanction Order)
            </label>
            <input
              value={settings.office_name}
              onChange={(e) => update("office_name", e.target.value)}
              placeholder="e.g. Office of the Block Development Officer"
              className="w-full px-3 py-2 text-sm border border-slate-300 rounded-lg"
            />
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Office Address (Line below Office Name)
            </label>
            <input
              value={settings.office_address}
              onChange={(e) => update("office_address", e.target.value)}
              placeholder="Enter office address"
              className="w-full px-3 py-2 text-sm border border-slate-300 rounded-lg"
            />
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Office Email-id
            </label>
            <input
              value={settings.office_email}
              onChange={(e) => update("office_email", e.target.value)}
              placeholder="Enter office email-id"
              className="w-full px-3 py-2 text-sm border border-slate-300 rounded-lg"
            />
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              DDO / Signatory Designation
            </label>
            <input
              value={settings.ddo_designation}
              onChange={(e) => update("ddo_designation", e.target.value)}
              placeholder="e.g. Block Development Officer"
              className="w-full px-3 py-2 text-sm border border-slate-300 rounded-lg"
            />
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Signature Office Line (below Signatory)
            </label>
            <input
              value={settings.signature_office_name}
              onChange={(e) => update("signature_office_name", e.target.value)}
              placeholder="Enter office signature line"
              className="w-full px-3 py-2 text-sm border border-slate-300 rounded-lg"
            />
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              DDO Code
            </label>
            <input
              value={settings.ddo_code}
              onChange={(e) => update("ddo_code", e.target.value)}
              placeholder="Enter DDO code"
              className="w-full px-3 py-2 text-sm font-mono border border-slate-300 rounded-lg"
            />
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Treasury Name ("To, The Treasury Officer...")
            </label>
            <input
              value={settings.treasury_name}
              onChange={(e) => update("treasury_name", e.target.value)}
              placeholder="Enter treasury name"
              className="w-full px-3 py-2 text-sm border border-slate-300 rounded-lg"
            />
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Treasury Address
            </label>
            <input
              value={settings.treasury_address}
              onChange={(e) => update("treasury_address", e.target.value)}
              placeholder="Enter treasury address"
              className="w-full px-3 py-2 text-sm border border-slate-300 rounded-lg"
            />
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Default Financial Year
            </label>
            <input
              value={settings.default_fy}
              onChange={(e) => update("default_fy", e.target.value)}
              className="w-full px-3 py-2 text-sm font-mono border border-slate-300 rounded-lg"
            />
          </div>
        </div>

        {/* Emblem Image Section */}
        <div className="pt-3 border-t border-slate-100">
          <label className="block text-xs font-medium text-slate-700 mb-2">
            National Emblem Image (.png / .svg / .jpg for Sanction Order Header)
          </label>
          <div className="flex flex-wrap items-center gap-3">
            <div className="w-12 h-12 rounded-lg border border-slate-200 bg-slate-50 flex items-center justify-center overflow-hidden">
              {!emblemMissing ? (
                <img
                  src={`/api/settings/emblem?v=${emblemVersion}`}
                  alt="Emblem"
                  onError={() => setEmblemMissing(true)}
                  className="max-w-full max-h-full object-contain p-1"
                />
              ) : (
                <span className="text-[10px] text-slate-400 text-center px-1">None</span>
              )}
            </div>
            <input
              ref={emblemInputRef}
              type="file"
              accept=".png,.svg,.jpg,.jpeg,image/png,image/svg+xml,image/jpeg"
              onChange={handleEmblemUpload}
              className="hidden"
            />
            <button
              type="button"
              onClick={() => emblemInputRef.current?.click()}
              className="inline-flex items-center gap-1.5 px-3 py-2 text-xs font-medium bg-slate-100 hover:bg-slate-200 text-slate-800 rounded-lg border border-slate-300"
            >
              <Upload className="w-3.5 h-3.5" />
              Upload Emblem (.png)
            </button>
            <input
              value={settings.emblem_path}
              onChange={(e) => update("emblem_path", e.target.value)}
              placeholder="Or enter path to emblem.png (optional)"
              className="flex-1 min-w-[220px] px-3 py-2 text-xs font-mono border border-slate-300 rounded-lg"
            />
          </div>
        </div>

        <div className="pt-2 border-t border-slate-100 space-y-3">
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Optional Daily Auto-Backup Folder (e.g. D:\WBIFMS_Backups or Google Drive / USB path — auto-saves once per day on launch)
            </label>
            <input
              value={settings.auto_backup_dir}
              onChange={(e) => update("auto_backup_dir", e.target.value)}
              placeholder="Optional: D:\WBIFMS_Backups or /home/user/WBIFMS_Backups"
              className="w-full px-3 py-2 text-sm font-mono border border-slate-300 rounded-lg"
            />
            <div className="grid grid-cols-1 md:grid-cols-3 gap-3 mt-3">
              <div>
                <label className="block text-[11px] font-semibold text-slate-600 mb-1">
                  Auto-Backup Retention (files to keep)
                </label>
                <input
                  type="number"
                  min={1}
                  max={365}
                  value={settings.backup_keep_count ?? 14}
                  onChange={(e) =>
                    setSettings((prev) =>
                      prev
                        ? {
                            ...prev,
                            backup_keep_count: Math.max(1, Number(e.target.value) || 14),
                          }
                        : prev
                    )
                  }
                  className="w-full px-3 py-1.5 text-sm font-mono border border-slate-300 rounded-lg"
                />
              </div>
              <div>
                <label className="block text-[11px] font-semibold text-slate-600 mb-1">
                  Office Unit Name (Multi-Office)
                </label>
                <input
                  value={settings.office_unit_name ?? ""}
                  onChange={(e) => update("office_unit_name", e.target.value)}
                  placeholder="Optional: e.g. Block Office"
                  className="w-full px-3 py-1.5 text-sm border border-slate-300 rounded-lg"
                />
              </div>
              <div>
                <label className="block text-[11px] font-semibold text-slate-600 mb-1">
                  Custom GP List (Comma-Separated)
                </label>
                <input
                  value={settings.gp_names_csv ?? ""}
                  onChange={(e) => update("gp_names_csv", e.target.value)}
                  placeholder="Optional override for VB-G RAM-G GP list"
                  className="w-full px-3 py-1.5 text-sm border border-slate-300 rounded-lg"
                />
              </div>
            </div>
          </div>

          <div className="rounded-lg border border-teal-200 bg-teal-50/40 p-3.5 space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <label className="block text-xs font-semibold text-teal-950">
                Download Folder for Exports (Excel, PDF, ZIP &amp; Backups)
              </label>
              <span className="text-[11px] text-teal-800">
                {settings.download_dir?.trim()
                  ? "Custom folder active"
                  : "Using system default Downloads folder"}
              </span>
            </div>
            <div className="flex flex-col sm:flex-row gap-2">
              <input
                value={settings.download_dir || ""}
                onChange={(e) => update("download_dir", e.target.value)}
                placeholder="Leave blank for default Downloads folder, e.g. D:\\WBIFMS_Exports"
                className="flex-1 min-w-0 px-3 py-2 text-sm font-mono bg-white border border-slate-300 rounded-lg"
              />
              <div className="flex flex-wrap gap-1.5 shrink-0">
                {isTauriRuntime() && (
                  <button
                    type="button"
                    onClick={async () => {
                      const picked = await pickNativeFolder(settings.download_dir);
                      if (picked) {
                        const next = { ...settings, download_dir: picked };
                        setSettings(next);
                        setCachedDownloadDir(picked);
                        await api.saveSettings(next);
                        onSettingsSaved(next);
                        onNotify(`Download folder set to: ${picked}`, "success");
                      }
                    }}
                    className="inline-flex items-center gap-1.5 px-3 py-2 text-xs font-semibold rounded-lg bg-teal-700 hover:bg-teal-800 text-white transition-colors"
                  >
                    <FolderOpen className="w-3.5 h-3.5" />
                    Browse...
                  </button>
                )}
                <button
                  type="button"
                  onClick={async () => {
                    try {
                      const res = await api.openDownloadDir();
                      onNotify(`Opened: ${res.opened}`, "info");
                    } catch (err) {
                      onNotify(String(err), "error");
                    }
                  }}
                  className="inline-flex items-center gap-1.5 px-3 py-2 text-xs font-medium rounded-lg bg-white hover:bg-slate-50 text-slate-700 border border-slate-300 transition-colors"
                >
                  <FolderOpen className="w-3.5 h-3.5" />
                  Open Folder
                </button>
                {settings.download_dir?.trim() && (
                  <button
                    type="button"
                    onClick={() => update("download_dir", "")}
                    className="px-2.5 py-2 text-xs font-medium rounded-lg bg-white hover:bg-slate-50 text-slate-600 border border-slate-300 transition-colors"
                  >
                    Reset
                  </button>
                )}
              </div>
            </div>
            <p className="text-[11px] text-slate-600">
              When configured, every exported Excel, A4 PDF, Sanction Order, Audit Pack, and backup saves straight into this folder automatically (with numbered filenames on collisions). Click Save Settings after typing a path manually.
            </p>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Optional Custom Templates Folder (leave blank to use built-in templates; PDFs download in browser)
            </label>
            <input
              value={settings.output_base_dir}
              onChange={(e) => update("output_base_dir", e.target.value)}
              placeholder="Optional: folder containing _templates/*.typ overrides"
              className="w-full px-3 py-2 text-sm font-mono border border-slate-300 rounded-lg"
            />
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Typst Executable Path (optional — leave blank to auto-detect beside app or in PATH)
            </label>
            <input
              value={settings.typst_binary_path}
              onChange={(e) => update("typst_binary_path", e.target.value)}
              placeholder="Auto-detect typst beside server binary or in system PATH"
              className="w-full px-3 py-2 text-sm font-mono border border-slate-300 rounded-lg"
            />
            {typstStatus && (
              <div
                className={`mt-1.5 inline-flex items-center gap-2 px-2.5 py-1 rounded-md text-xs font-medium border ${
                  typstStatus.installed
                    ? "bg-emerald-50 text-emerald-800 border-emerald-200"
                    : "bg-amber-50 text-amber-800 border-amber-200"
                }`}
              >
                <span
                  className={`w-2 h-2 rounded-full ${
                    typstStatus.installed ? "bg-emerald-600" : "bg-amber-500"
                  }`}
                />
                {typstStatus.installed
                  ? `Typst detected${typstStatus.version ? ` (${typstStatus.version})` : ""}: ${typstStatus.path}`
                  : "Typst not detected — browser HTML Print / Save PDF fallback is active"}
              </div>
            )}
            <p className="mt-1 text-[11px] text-slate-500">
              Install Typst with <code>winget install --id Typst.Typst</code> on Windows, then enter the executable path or restart the app so it can find Typst in PATH. See{" "}
              <a className="underline text-teal-700" href="https://github.com/typst/typst#installation" target="_blank" rel="noreferrer">official installation instructions</a>.
              Custom .typ templates are compiled by Typst; browser Print / Save PDF uses the built-in HTML layout instead.
            </p>
          </div>
        </div>

        <div className="flex justify-end pt-2">
          <button
            type="submit"
            className="inline-flex items-center gap-1.5 px-5 py-2 text-sm font-semibold bg-teal-600 text-white rounded-lg hover:bg-teal-700"
          >
            <Save className="w-4 h-4" />
            Save Settings
          </button>
        </div>
      </form>

      <section className="bg-white rounded-xl border border-slate-200 p-5 shadow-sm space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <h3 className="font-semibold text-slate-800 text-sm">Bill Types & Sanction Templates</h3>
            <p className="text-xs text-slate-500 mt-1">
              Create bill types, select their entry form, and assign a Typst template. Deactivation reassigns all bills to the selected active type.
            </p>
          </div>
          <button
            type="button"
            onClick={startNewBillType}
            className="px-3 py-2 text-xs font-semibold bg-navy-900 text-white rounded-lg hover:bg-navy-800"
          >
            New Bill Type
          </button>
        </div>

        <div className="space-y-2">
          {billTypes.map((type) => (
            <div key={type.code} className="flex flex-wrap items-center justify-between gap-3 border border-slate-200 rounded-lg p-3">
              <div>
                <div className="text-sm font-semibold text-slate-800">
                  {type.display_name}
                  <span className={`ml-2 text-[10px] uppercase ${type.active ? "text-emerald-700" : "text-slate-400"}`}>
                    {type.active ? "Active" : "Inactive"}
                  </span>
                </div>
                <div className="text-xs text-slate-500 font-mono">
                  {type.code} · {type.entry_mode} entry · {type.template_source ? "Custom Typst template" : "Built-in template"}
                </div>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() => editBillType(type)}
                  className="px-3 py-1.5 text-xs border border-slate-300 rounded-lg hover:bg-slate-50"
                >
                  Edit
                </button>
                {!type.active && (
                  <>
                    <button
                      type="button"
                      onClick={() => startNewBillTypeFrom(type)}
                      className="px-3 py-1.5 text-xs font-medium border border-indigo-300 text-indigo-800 rounded-lg hover:bg-indigo-50"
                    >
                      Create New From
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleBillTypeDelete(type)}
                      className="inline-flex items-center gap-1 px-3 py-1.5 text-xs font-medium border border-red-300 text-red-700 rounded-lg hover:bg-red-50"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      Delete
                    </button>
                  </>
                )}
                <button
                  type="button"
                  disabled={previewingBillType !== null}
                  onClick={() => void handleBillTypePreview(type)}
                  className="inline-flex items-center gap-1 px-3 py-1.5 text-xs border border-teal-300 text-teal-800 rounded-lg hover:bg-teal-50 disabled:opacity-50"
                >
                  <Eye className="h-3.5 w-3.5" />
                  {previewingBillType === type.code ? "Compiling..." : "Preview PDF"}
                </button>
                {type.active && (
                  <>
                    <select
                      value={replacementBillTypes[type.code] ?? ""}
                      onChange={(e) => setReplacementBillTypes((current) => ({
                        ...current,
                        [type.code]: e.target.value,
                      }))}
                      aria-label={`Replacement type for ${type.display_name}`}
                      className="max-w-48 px-2 py-1.5 text-xs border border-slate-300 rounded-lg bg-white"
                    >
                      <option value="">Reassign to...</option>
                      {billTypes.filter((candidate) => candidate.active && candidate.code !== type.code).map((candidate) => (
                        <option key={candidate.code} value={candidate.code}>{candidate.display_name}</option>
                      ))}
                    </select>
                    <button
                      type="button"
                      onClick={() => handleBillTypeDeactivate(type.code)}
                      className="px-3 py-1.5 text-xs font-medium text-red-700 border border-red-200 rounded-lg hover:bg-red-50"
                    >
                      Deactivate & Reassign
                    </button>
                  </>
                )}
              </div>
            </div>
          ))}
        </div>

        <form onSubmit={handleBillTypeSave} className="border-t border-slate-100 pt-4 space-y-3">
          <h4 className="text-sm font-semibold text-slate-800">
            {editingBillTypeCode
              ? `Edit ${editingBillTypeCode}`
              : copyingBillTypeFrom
              ? `Create New Type From Archived ${copyingBillTypeFrom}`
              : "Create Bill Type"}
          </h4>
          {copyingBillTypeFrom && (
            <p className="rounded-lg border border-indigo-200 bg-indigo-50 p-3 text-xs text-indigo-900">
              This creates a separate active type with a new code. The archived type stays inactive, and its existing bills are not moved back.
            </p>
          )}
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <label className="text-xs font-medium text-slate-700">
              Code
              <input
                required
                disabled={Boolean(editingBillTypeCode)}
                maxLength={32}
                value={billTypeForm.code}
                onChange={(e) => setBillTypeForm({ ...billTypeForm, code: e.target.value.toUpperCase().replace(/[^A-Z0-9_]/g, "") })}
                placeholder="e.g. WORKS"
                className="mt-1 w-full px-3 py-2 text-sm font-mono border border-slate-300 rounded-lg disabled:bg-slate-100"
              />
            </label>
            <label className="text-xs font-medium text-slate-700">
              Display name
              <input
                required
                maxLength={100}
                value={billTypeForm.display_name}
                onChange={(e) => setBillTypeForm({ ...billTypeForm, display_name: e.target.value })}
                placeholder="e.g. Works Bill"
                className="mt-1 w-full px-3 py-2 text-sm border border-slate-300 rounded-lg"
              />
            </label>
            <label className="text-xs font-medium text-slate-700">
              Entry form
              <select
                value={billTypeForm.entry_mode}
                onChange={(e) => setBillTypeForm({ ...billTypeForm, entry_mode: e.target.value as BillTypeConfig["entry_mode"] })}
                className="mt-1 w-full px-3 py-2 text-sm border border-slate-300 rounded-lg bg-white"
              >
                <option value="STANDARD">Standard / Transfer</option>
                <option value="BENEFICIARY">Beneficiary / PBA</option>
                <option value="EMD">EMD / Challan</option>
              </select>
            </label>
          </div>
          <div className="flex flex-wrap items-center gap-3">
            <label className="text-xs font-medium text-slate-700">
              Assign .typ template
              <input
                type="file"
                accept=".typ,text/plain"
                onChange={(e) => {
                  void handleBillTypeTemplateUpload(e.target.files?.[0]);
                  e.target.value = "";
                }}
                className="mt-1 block max-w-xs text-xs"
              />
            </label>
            {billTypeForm.template_source && (
              <button
                type="button"
                onClick={() => setBillTypeForm({ ...billTypeForm, template_source: "" })}
                className="mt-4 text-xs text-red-700 underline"
              >
                Use built-in template instead
              </button>
            )}
          </div>
          <label className="block text-xs font-medium text-slate-700">
            Template source (stored with the database backup)
            <textarea
              rows={5}
              value={billTypeForm.template_source}
              onChange={(e) => setBillTypeForm({ ...billTypeForm, template_source: e.target.value })}
              placeholder="Upload a .typ file or paste template source. The template can read sanction_data.json."
              className="mt-1 w-full px-3 py-2 text-xs font-mono border border-slate-300 rounded-lg"
            />
          </label>
          <div className="flex justify-end gap-2">
            <button type="button" onClick={startNewBillType} className="px-3 py-2 text-xs border border-slate-300 rounded-lg">
              New / Clear
            </button>
            <button type="submit" className="px-4 py-2 text-xs font-semibold bg-teal-700 text-white rounded-lg hover:bg-teal-800">
              Save Bill Type
            </button>
          </div>
        </form>
      </section>

      {/* Import from MS Access Card */}
      <form
        onSubmit={handleImportAccess}
        className="bg-white rounded-xl border border-slate-200 p-5 shadow-sm space-y-4"
      >
        <div>
          <h3 className="font-semibold text-slate-800 text-sm flex items-center gap-2">
            <FileSpreadsheet className="w-4 h-4 text-teal-600" />
            Import Legacy Data Directly from MS Access (.accdb / .mdb)
          </h3>
          <p className="text-xs text-slate-500 mt-1">
            Select your Access database file directly to import <span className="font-mono">tblBills</span>,{" "}
            <span className="font-mono">tblBeneficiaries</span>, and <span className="font-mono">tblHOA</span>{" "}
            in one click using Windows ODBC.
          </p>
        </div>

        {/* Direct .accdb / .mdb upload */}
        <div className="border border-teal-200 bg-teal-50/50 rounded-lg p-3.5 flex flex-wrap items-center justify-between gap-3">
          <div className="flex-1 min-w-[220px]">
            <label className="block text-xs font-medium text-teal-950 mb-1">
              MS Access File (.accdb or .mdb)
            </label>
            <input
              type="file"
              accept=".accdb,.mdb"
              onChange={(e) => setAccdbFile(e.target.files?.[0] ?? null)}
              className="w-full text-xs text-slate-700"
            />
          </div>
          <button
            type="button"
            disabled={importingAccess || !accdbFile}
            onClick={handleImportAccessFile}
            className="inline-flex items-center gap-1.5 px-4 py-2 text-sm font-medium bg-teal-600 text-white rounded-lg hover:bg-teal-700 disabled:opacity-50"
          >
            <Upload className="w-4 h-4" />
            {importingAccess ? "Importing..." : "Import Access File"}
          </button>
        </div>

        <div>
          <button
            type="button"
            onClick={() => setShowCsvFallback((v) => !v)}
            className="text-xs text-slate-500 hover:text-slate-800 underline"
          >
            {showCsvFallback ? "Hide CSV fallback" : "Or import exported CSVs (tblBills.csv, tblBeneficiaries.csv, tblHOA.csv)"}
          </button>
        </div>

        {showCsvFallback && (
          <div className="space-y-3 pt-1">
            <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
              <div className="border border-slate-200 rounded-lg p-3 bg-slate-50/70">
                <label className="block text-xs font-medium text-slate-700 mb-1">
                  1. tblBills (.csv) *
                </label>
                <input
                  type="file"
                  accept=".csv,.txt,text/csv"
                  onChange={(e) => setTblBillsFile(e.target.files?.[0] ?? null)}
                  className="w-full text-xs text-slate-600"
                />
              </div>
              <div className="border border-slate-200 rounded-lg p-3 bg-slate-50/70">
                <label className="block text-xs font-medium text-slate-700 mb-1">
                  2. tblBeneficiaries (.csv) *
                </label>
                <input
                  type="file"
                  accept=".csv,.txt,text/csv"
                  onChange={(e) => setTblBenFile(e.target.files?.[0] ?? null)}
                  className="w-full text-xs text-slate-600"
                />
              </div>
              <div className="border border-slate-200 rounded-lg p-3 bg-slate-50/70">
                <label className="block text-xs font-medium text-slate-700 mb-1">
                  3. tblHOA (.csv) (Optional)
                </label>
                <input
                  type="file"
                  accept=".csv,.txt,text/csv"
                  onChange={(e) => setTblHoaFile(e.target.files?.[0] ?? null)}
                  className="w-full text-xs text-slate-600"
                />
              </div>
            </div>
            <div className="flex justify-end">
              <button
                type="submit"
                disabled={importingAccess || !tblBillsFile || !tblBenFile}
                className="inline-flex items-center gap-1.5 px-4 py-2 text-xs font-medium bg-navy-900 text-white rounded-lg hover:bg-navy-800 disabled:opacity-50"
              >
                <Upload className="w-3.5 h-3.5" />
                {importingAccess ? "Importing..." : "Import CSV Files"}
              </button>
            </div>
          </div>
        )}

        {accessSummary && (
          <div className="bg-emerald-50 border border-emerald-200 rounded-lg p-3 text-xs text-emerald-900 space-y-1">
            <div className="flex items-center gap-1.5 font-semibold">
              <CheckCircle2 className="w-4 h-4 text-emerald-600" />
              Import Complete: {accessSummary.hoas_added} HOAs added ·{" "}
              {accessSummary.bills_inserted} Bills inserted ·{" "}
              {accessSummary.bills_updated} Bills updated ·{" "}
              {accessSummary.beneficiaries_inserted} Beneficiary rows
            </div>
            {accessSummary.warnings.length > 0 && (
              <ul className="list-disc ml-5 text-amber-800 space-y-0.5">
                {accessSummary.warnings.slice(0, 8).map((w, i) => (
                  <li key={i}>{w}</li>
                ))}
              </ul>
            )}
          </div>
        )}
      </form>

      {/* Portable Daily Backup & Cross-Platform Restore Card */}
      <div className="bg-white rounded-xl border border-slate-200 p-5 shadow-sm space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div>
            <h3 className="font-semibold text-slate-800 text-sm">
              Portable Daily Backup & Cross-Platform Restore (Windows ↔ Linux)
            </h3>
            <p className="text-xs text-slate-500 mt-1">
              The exported <span className="font-mono">.db</span> file is 100% compatible across Windows and Linux desktops. Export daily at close of work and restore on any other PC.
            </p>
            <p className="text-xs font-mono text-slate-500 mt-1 break-all">
              Active DB: {dbStatus?.db_path || "Not connected"}
            </p>
            <p className="text-xs mt-1">
              Last Backup:{" "}
              <span
                className={`font-semibold ${
                  dbStatus?.is_backed_up_today ? "text-emerald-700" : "text-amber-700"
                }`}
              >
                {dbStatus?.last_backup_date || "Never"}
                {dbStatus?.is_backed_up_today ? " (Backed up today)" : " (Backup recommended today)"}
              </span>
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={handleBackupDb}
              className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-semibold bg-navy-900 text-white rounded-lg hover:bg-navy-800"
              title="Download database only (.db)"
            >
              <DatabaseBackup className="w-4 h-4" />
              Database Only (.db)
            </button>
            <button
              type="button"
              onClick={handleBackupFullBundle}
              className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-semibold bg-indigo-700 text-white rounded-lg hover:bg-indigo-800 shadow-xs"
              title="Download database + all attached allotment PDFs + cross-PC restore instructions (.zip)"
            >
              <DatabaseBackup className="w-4 h-4" />
              Full Backup with PDFs (.zip)
            </button>
            <button
              type="button"
              onClick={async () => {
                try {
                  const saved = await api.downloadAuditPack(settings.default_fy || "ALL");
                  onNotify(`Downloaded Audit Pack: ${saved}`, "success");
                } catch (err) {
                  onNotify(`Audit Pack export failed: ${String(err)}`, "error");
                }
              }}
              className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-semibold bg-emerald-700 text-white rounded-lg hover:bg-emerald-800 shadow-xs"
              title="Download FY Audit Pack (.zip) with Excel registers, Audit History CSV, and SHA-256 manifest"
            >
              <DatabaseBackup className="w-4 h-4" />
              FY Audit Pack (.zip)
            </button>
            {settings.auto_backup_dir.trim() !== "" && (
              <button
                type="button"
                onClick={handleRunAutoBackupNow}
                className="inline-flex items-center gap-1.5 px-3 py-2 text-xs font-medium bg-teal-600 text-white rounded-lg hover:bg-teal-700"
              >
                Save to Auto-Backup Folder Now
              </button>
            )}
          </div>
        </div>

        <div className="pt-3 border-t border-slate-100 flex flex-wrap items-center justify-between gap-3">
          <div className="text-xs text-slate-600 max-w-2xl space-y-1">
            <div>
              <strong>Moving to another computer (Windows or Linux)?</strong> Upload either a{" "}
              <span className="font-mono">wbifms_backup_*.db</span> (database only) or{" "}
              <span className="font-mono">wbifms_full_backup_with_pdfs_*.zip</span> (database + all stored allotment PDFs).
              The ZIP bundle includes <span className="font-mono">RESTORE_INSTRUCTIONS.txt</span> with step-by-step instructions.
            </div>
          </div>
          <div>
            <input
              ref={restoreInputRef}
              type="file"
              accept=".db,.sqlite,.sqlite3,.zip"
              onChange={handleRestoreDb}
              className="hidden"
            />
            <button
              type="button"
              disabled={restoringDb}
              onClick={() => restoreInputRef.current?.click()}
              className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-semibold bg-amber-50 border border-amber-300 text-amber-900 rounded-lg hover:bg-amber-100 disabled:opacity-50"
            >
              <RotateCcw className="w-3.5 h-3.5" />
              {restoringDb ? "Restoring..." : "Restore Backup (.db / .zip)"}
            </button>
          </div>
        </div>

        {restoreSummary && (
          <div className="bg-emerald-50 border border-emerald-200 rounded-lg p-3 text-xs text-emerald-900">
            <strong>{restoreSummary.message}</strong>
          </div>
        )}

        <div className="pt-3 border-t border-red-100 flex flex-wrap items-center justify-between gap-3">
          <div className="text-xs text-slate-600 max-w-xl">
            <strong className="text-red-700">Delete All Data (with Automatic Backup):</strong>{" "}
            Saves a full portable <span className="font-mono">.db</span> backup file first, then clears all allotments, bills, beneficiaries, HOAs, and custom financial years while keeping your office settings.
          </div>
          <button
            type="button"
            disabled={deletingAll}
            onClick={() => void handleDeleteAllData()}
            className="inline-flex items-center gap-1.5 px-4 py-2 text-xs font-semibold bg-red-600 text-white rounded-lg hover:bg-red-700 disabled:opacity-50 shadow-sm"
          >
            <AlertTriangle className="w-3.5 h-3.5" />
            {deletingAll ? "Backing up & Deleting..." : "Backup & Delete All Data"}
          </button>
        </div>

        {deleteAllResult && (
          <div className="bg-amber-50 border border-amber-200 rounded-lg p-3 text-xs text-amber-950 break-all">
            <strong>{deleteAllResult.message}</strong>
          </div>
        )}
      </div>

      {/* Developer & Author Signature Card */}
      <div className="bg-gradient-to-r from-slate-900 via-indigo-950 to-slate-900 text-slate-100 rounded-xl p-5 shadow-md border border-indigo-800/60 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3.5">
          <img
            src="/sm-logo.png"
            alt="SM Logo"
            className="w-11 h-11 rounded-lg bg-white p-1 object-contain shadow-sm shrink-0"
          />
          <div>
            <div className="text-xs uppercase tracking-wider text-emerald-300 font-semibold">
              Developer &amp; Maintainer
            </div>
            <h3 className="text-lg font-bold font-mono text-white mt-0.5">madgod87</h3>
            <p className="text-xs text-slate-300 mt-0.5">
              WBIFMS Allotment, Bill &amp; Sanction Order Desktop App
            </p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2 text-xs">
          <a
            href="https://github.com/madgod87"
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white/10 hover:bg-white/20 text-white font-medium transition-colors"
          >
            <Github className="w-3.5 h-3.5" />
            github.com/madgod87
          </a>
          <a
            href="https://github.com/madgod87/WBIFMS_DESKTOP_APP"
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-indigo-500/25 hover:bg-indigo-500/40 border border-indigo-400/30 text-indigo-100 font-medium transition-colors"
          >
            <GitBranch className="w-3.5 h-3.5" />
            Git Repository
          </a>
          <a
            href="https://www.facebook.com/"
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-blue-500/25 hover:bg-blue-500/40 border border-blue-400/30 text-blue-100 font-medium transition-colors"
          >
            <Globe className="w-3.5 h-3.5" />
            Facebook
          </a>
          <a
            href="https://wa.me/917908181474"
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-500/25 hover:bg-emerald-500/40 border border-emerald-400/30 text-emerald-100 font-medium transition-colors"
          >
            <MessageCircle className="w-3.5 h-3.5" />
            WhatsApp: 7908181474
          </a>
        </div>
      </div>

      <ProfilesAndExtrasPanel
        defaultFy={settings?.default_fy || "2026-2027"}
        onNotify={onNotify}
        onProfileSwitched={() => {
          api.getSettings().then(setSettings).catch(() => {});
          api.listBillTypes().then(setBillTypes).catch(() => {});
          loadStatus();
          onDataChanged();
        }}
      />
        </>
      )}
    </div>
  );
};
