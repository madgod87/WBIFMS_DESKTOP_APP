import React, { useEffect, useState } from "react";
import { Save, FolderOpen, DatabaseBackup, FileCode } from "lucide-react";
import { api } from "../api/tauri";
import type { AppSettings } from "../types/wbifms";

interface SettingsViewProps {
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onSettingsSaved: (s: AppSettings) => void;
}

export const SettingsView: React.FC<SettingsViewProps> = ({
  onNotify,
  onSettingsSaved,
}) => {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [dbPath, setDbPath] = useState("");

  useEffect(() => {
    api.getSettings().then(setSettings).catch((e) => onNotify(String(e), "error"));
    api.getDatabasePath().then(setDbPath).catch(() => {});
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
      onNotify("Office settings saved.", "success");
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const handleBackupDb = async () => {
    try {
      const stamp = new Date().toISOString().slice(0, 10);
      const dest = await api.pickSaveDbPath(`wbifms_backup_${stamp}.db`);
      if (!dest) return;
      const saved = await api.backupDatabase(dest);
      onNotify(`SQLite database backed up to ${saved}`, "success");
    } catch (err) {
      onNotify(`Backup failed: ${String(err)}`, "error");
    }
  };

  return (
    <div className="space-y-6 max-w-4xl">
      <div>
        <h2 className="text-xl font-bold text-navy-900">Office Settings & Backup</h2>
        <p className="text-sm text-slate-500">
          Configure Sanction Order letterhead, bill output directory, Typst PDF compiler, and SQLite backups.
        </p>
      </div>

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
              className="w-full px-3 py-2 text-sm border border-slate-300 rounded-lg"
            />
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Office Address
            </label>
            <input
              value={settings.office_address}
              onChange={(e) => update("office_address", e.target.value)}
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
              className="w-full px-3 py-2 text-sm font-mono border border-slate-300 rounded-lg"
            />
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Treasury Name
            </label>
            <input
              value={settings.treasury_name}
              onChange={(e) => update("treasury_name", e.target.value)}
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

        <div className="pt-2 border-t border-slate-100 space-y-3">
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Bill Output Base Directory (auto-creates [FY]\[SafeBillNo]\)
            </label>
            <div className="flex gap-2">
              <input
                value={settings.output_base_dir}
                onChange={(e) => update("output_base_dir", e.target.value)}
                className="flex-1 px-3 py-2 text-sm font-mono border border-slate-300 rounded-lg"
              />
              <button
                type="button"
                onClick={async () => {
                  const dir = await api.pickFolder("Select Bill Output Base Folder");
                  if (dir) update("output_base_dir", dir);
                }}
                className="inline-flex items-center gap-1.5 px-3 py-2 text-sm border border-slate-300 rounded-lg hover:bg-slate-50"
              >
                <FolderOpen className="w-4 h-4" />
                Browse
              </button>
            </div>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Typst Executable Path (optional — leave blank to auto-detect sidecar or PATH)
            </label>
            <div className="flex gap-2">
              <input
                value={settings.typst_binary_path}
                onChange={(e) => update("typst_binary_path", e.target.value)}
                placeholder="Auto-detect typst.exe beside app or in Windows PATH"
                className="flex-1 px-3 py-2 text-sm font-mono border border-slate-300 rounded-lg"
              />
              <button
                type="button"
                onClick={async () => {
                  const exe = await api.pickExecutable("Locate typst.exe");
                  if (exe) update("typst_binary_path", exe);
                }}
                className="inline-flex items-center gap-1.5 px-3 py-2 text-sm border border-slate-300 rounded-lg hover:bg-slate-50"
              >
                <FileCode className="w-4 h-4" />
                Locate typst.exe
              </button>
            </div>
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

      {/* SQLite Database Card */}
      <div className="bg-white rounded-xl border border-slate-200 p-5 shadow-sm flex flex-wrap items-center justify-between gap-4">
        <div>
          <h3 className="font-semibold text-slate-800 text-sm">
            Local SQLite Database (WAL Mode)
          </h3>
          <p className="text-xs font-mono text-slate-500 mt-1 break-all">
            {dbPath || "Not connected"}
          </p>
        </div>
        <button
          onClick={handleBackupDb}
          className="inline-flex items-center gap-1.5 px-4 py-2 text-sm font-medium bg-navy-900 text-white rounded-lg hover:bg-navy-800"
        >
          <DatabaseBackup className="w-4 h-4" />
          Backup .db File
        </button>
      </div>
    </div>
  );
};
