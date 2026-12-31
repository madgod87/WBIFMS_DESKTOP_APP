import React, { useEffect, useState } from "react";
import { Building2, CheckCircle2, Lock, Pencil, Plus, RefreshCw, Save, Trash2, Users, X } from "lucide-react";

interface OfficeProfile {
  id: string;
  name: string;
  ddo_code: string;
  db_path: string;
  is_active: boolean;
}

interface VendorRecord {
  id: number;
  vendor_name: string;
  gstin: string;
  pan: string;
  bank_account: string;
  ifsc: string;
  phone: string;
  notes?: string;
}

interface Props {
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
  onProfileSwitched: () => void;
  defaultFy: string;
}

export const ProfilesAndExtrasPanel: React.FC<Props> = ({
  onNotify,
  onProfileSwitched,
  defaultFy,
}) => {
  const [profiles, setProfiles] = useState<OfficeProfile[]>([]);
  const [newName, setNewName] = useState("");
  const [newDdo, setNewDdo] = useState("");

  const [vendors, setVendors] = useState<VendorRecord[]>([]);
  const [vName, setVName] = useState("");
  const [vGstin, setVGstin] = useState("");
  const [vPan, setVPan] = useState("");
  const [vBank, setVBank] = useState("");
  const [vIfsc, setVIfsc] = useState("");
  const [vPhone, setVPhone] = useState("");
  const [vNotes, setVNotes] = useState("");
  const [editingVendor, setEditingVendor] = useState<VendorRecord | null>(null);

  const [encPwd, setEncPwd] = useState("");
  const [rolloverFrom, setRolloverFrom] = useState(defaultFy || "2026-2027");
  const [rolloverTo, setRolloverTo] = useState("2027-2028");

  const loadAll = async () => {
    try {
      const [pr, vr] = await Promise.all([
        fetch("/api/profiles").then((r) => r.json()),
        fetch("/api/vendors").then((r) => r.json()),
      ]);
      setProfiles(pr.profiles || []);
      setVendors(Array.isArray(vr) ? vr : []);
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    void loadAll();
  }, []);

  const handleCreateProfile = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await fetch("/api/profiles", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ name: newName, ddo_code: newDdo }),
      });
      if (!res.ok) throw new Error(await res.text());
      setNewName("");
      setNewDdo("");
      onNotify("New DDO profile created cleanly.", "success");
      await loadAll();
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const handleSwitch = async (profileId: string) => {
    try {
      const res = await fetch("/api/profiles/switch", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ profile_id: profileId }),
      });
      if (!res.ok) throw new Error(await res.text());
      onNotify("Switched active DDO profile.", "success");
      await loadAll();
      onProfileSwitched();
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const handleSaveVendor = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await fetch("/api/vendors", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          vendor_name: vName,
          gstin: vGstin,
          pan: vPan,
          bank_account: vBank,
          ifsc: vIfsc,
          phone: vPhone,
          notes: vNotes,
        }),
      });
      if (!res.ok) throw new Error(await res.text());
      setVName("");
      setVGstin("");
      setVPan("");
      setVBank("");
      setVIfsc("");
      setVPhone("");
      setVNotes("");
      onNotify("Vendor saved to directory.", "success");
      await loadAll();
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const handleUpdateVendor = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!editingVendor) return;
    try {
      const res = await fetch(`/api/vendors/${editingVendor.id}`, {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          vendor_name: editingVendor.vendor_name,
          gstin: editingVendor.gstin,
          pan: editingVendor.pan,
          bank_account: editingVendor.bank_account,
          ifsc: editingVendor.ifsc,
          phone: editingVendor.phone,
          notes: editingVendor.notes || "",
        }),
      });
      if (!res.ok) throw new Error(await res.text());
      setEditingVendor(null);
      onNotify("Vendor updated cleanly.", "success");
      await loadAll();
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const handleEncryptedBackup = async () => {
    try {
      const res = await fetch("/api/database/backup-encrypted", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ password: encPwd }),
      });
      if (!res.ok) throw new Error(await res.text());
      const blob = await res.blob();
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `wbifms_encrypted_backup_${new Date().toISOString().slice(0, 10)}.wbenc`;
      a.click();
      URL.revokeObjectURL(url);
      onNotify("Encrypted .wbenc backup downloaded. Keep your password safe!", "success");
      setEncPwd("");
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const handleRollover = async () => {
    try {
      const res = await fetch("/api/financial-years/rollover", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ from_fy: rolloverFrom, to_fy: rolloverTo }),
      });
      if (!res.ok) throw new Error(await res.text());
      const data = await res.json();
      onNotify(data.message, "success");
      onProfileSwitched();
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  return (
    <div className="space-y-5">
      {/* Multi-DDO Profile Switcher */}
      <div className="bg-white rounded-xl border border-slate-200 p-5 shadow-xs space-y-3">
        <h3 className="text-sm font-bold text-navy-900 flex items-center gap-2">
          <Building2 className="w-4 h-4 text-teal-700" />
          Multi-DDO / Multi-Office Profiles
        </h3>
        <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
          {profiles.map((p) => (
            <div
              key={p.id}
              className={`p-3 rounded-lg border flex items-center justify-between gap-2 ${
                p.is_active ? "bg-teal-50 border-teal-400" : "bg-slate-50 border-slate-200"
              }`}
            >
              <div className="min-w-0">
                <div className="text-xs font-bold text-slate-900 flex items-center gap-1.5">
                  {p.is_active && <CheckCircle2 className="w-3.5 h-3.5 text-teal-700" />}
                  {p.name}
                </div>
                <div className="text-[10px] font-mono text-slate-500 truncate">
                  {p.ddo_code ? `DDO: ${p.ddo_code}` : "DDO not set yet"} · {p.id}
                </div>
              </div>
              {!p.is_active && (
                <button
                  type="button"
                  onClick={() => void handleSwitch(p.id)}
                  className="px-2.5 py-1 text-[11px] font-semibold bg-navy-900 text-white rounded-md hover:bg-navy-800 shrink-0"
                >
                  Switch
                </button>
              )}
            </div>
          ))}
        </div>
        <form onSubmit={handleCreateProfile} className="flex flex-wrap gap-2 pt-2 border-t border-slate-100">
          <input required value={newName} onChange={(e) => setNewName(e.target.value)} placeholder="New Office / DDO Name" className="flex-1 w-full sm:w-auto sm:min-w-[200px] px-3 py-1.5 text-xs border rounded-lg" />
          <input value={newDdo} onChange={(e) => setNewDdo(e.target.value)} placeholder="DDO Code (e.g. NAAPRA002)" className="w-48 px-3 py-1.5 text-xs font-mono border rounded-lg" />
          <button type="submit" className="inline-flex items-center gap-1 px-3 py-1.5 text-xs font-semibold bg-teal-700 text-white rounded-lg">
            <Plus className="w-3.5 h-3.5" /> Create Profile
          </button>
        </form>
      </div>

      {/* Year-End FY Rollover Wizard */}
      <div className="bg-white rounded-xl border border-slate-200 p-5 shadow-xs space-y-2.5">
        <h3 className="text-sm font-bold text-navy-900 flex items-center gap-2">
          <RefreshCw className="w-4 h-4 text-sky-700" />
          Year-End Financial Year Rollover (Additive &amp; Safe)
        </h3>
        <div className="flex flex-wrap items-center gap-2 text-xs">
          <input value={rolloverFrom} onChange={(e) => setRolloverFrom(e.target.value)} className="w-32 px-2.5 py-1.5 font-mono border rounded-lg" placeholder="From FY" />
          <span>→</span>
          <input value={rolloverTo} onChange={(e) => setRolloverTo(e.target.value)} className="w-32 px-2.5 py-1.5 font-mono border rounded-lg" placeholder="To FY" />
          <button type="button" onClick={() => void handleRollover()} className="px-3.5 py-1.5 font-semibold bg-sky-700 text-white rounded-lg hover:bg-sky-800">
            Create New FY &amp; Summarize Pending
          </button>
        </div>
      </div>

      {/* Encrypted Backup (Opt-In) */}
      <div className="bg-white rounded-xl border border-amber-200 p-5 shadow-xs space-y-2.5">
        <h3 className="text-sm font-bold text-navy-900 flex items-center gap-2">
          <Lock className="w-4 h-4 text-amber-700" />
          Encrypted Backup (.wbenc — Opt-In)
        </h3>
        <p className="text-[11px] text-amber-900">
          Password-encrypted authenticated backup (PBKDF2-HMAC-SHA256 + SHA-256 CTR). <strong>If you forget the password, this backup cannot be recovered.</strong>
        </p>
        <div className="flex flex-wrap items-center gap-2">
          <input type="password" value={encPwd} onChange={(e) => setEncPwd(e.target.value)} placeholder="Backup password (min 6 chars)" className="w-full sm:w-64 px-3 py-1.5 text-xs border rounded-lg" />
          <button type="button" disabled={encPwd.length < 6} onClick={() => void handleEncryptedBackup()} className="px-3.5 py-1.5 text-xs font-semibold bg-amber-700 text-white rounded-lg hover:bg-amber-800 disabled:opacity-40">
            Download Encrypted Backup
          </button>
        </div>
      </div>

      {/* Vendor / Payee Master */}
      <div className="bg-white rounded-xl border border-slate-200 p-5 shadow-xs space-y-3">
        <h3 className="text-sm font-bold text-navy-900 flex items-center gap-2">
          <Users className="w-4 h-4 text-teal-700" />
          Vendor / Payee Master Directory ({vendors.length})
        </h3>
        <form onSubmit={handleSaveVendor} className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-4 gap-2">
          <input required value={vName} onChange={(e) => setVName(e.target.value)} placeholder="Vendor / Payee Name *" className="sm:col-span-2 px-2.5 py-1.5 text-xs border rounded-lg" />
          <input value={vGstin} onChange={(e) => setVGstin(e.target.value)} placeholder="GSTIN" className="px-2.5 py-1.5 text-xs font-mono border rounded-lg" />
          <input value={vPan} onChange={(e) => setVPan(e.target.value)} placeholder="PAN" className="px-2.5 py-1.5 text-xs font-mono border rounded-lg" />
          <input value={vBank} onChange={(e) => setVBank(e.target.value)} placeholder="Bank Account No" className="px-2.5 py-1.5 text-xs font-mono border rounded-lg" />
          <input value={vIfsc} onChange={(e) => setVIfsc(e.target.value)} placeholder="IFSC" className="px-2.5 py-1.5 text-xs font-mono border rounded-lg" />
          <input value={vPhone} onChange={(e) => setVPhone(e.target.value)} placeholder="Phone" className="px-2.5 py-1.5 text-xs font-mono border rounded-lg" />
          <button type="submit" className="px-3 py-1.5 text-xs font-semibold bg-teal-700 text-white rounded-lg hover:bg-teal-800">
            + Add Vendor
          </button>
          <input value={vNotes} onChange={(e) => setVNotes(e.target.value)} placeholder="Notes (optional)" className="sm:col-span-2 md:col-span-4 px-2.5 py-1.5 text-xs border rounded-lg" />
        </form>

        {editingVendor && (
          <form onSubmit={handleUpdateVendor} className="rounded-lg border border-teal-300 bg-teal-50/50 p-3 space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-xs font-bold text-teal-900">
                Edit Vendor: {editingVendor.vendor_name}
              </span>
              <button type="button" onClick={() => setEditingVendor(null)} className="text-slate-500 hover:text-slate-800">
                <X className="w-4 h-4" />
              </button>
            </div>
            <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-4 gap-2">
              <input required value={editingVendor.vendor_name} onChange={(e) => setEditingVendor({ ...editingVendor, vendor_name: e.target.value })} placeholder="Vendor / Payee Name *" className="sm:col-span-2 px-2.5 py-1.5 text-xs bg-white border rounded-lg" />
              <input value={editingVendor.gstin} onChange={(e) => setEditingVendor({ ...editingVendor, gstin: e.target.value })} placeholder="GSTIN" className="px-2.5 py-1.5 text-xs font-mono bg-white border rounded-lg" />
              <input value={editingVendor.pan} onChange={(e) => setEditingVendor({ ...editingVendor, pan: e.target.value })} placeholder="PAN" className="px-2.5 py-1.5 text-xs font-mono bg-white border rounded-lg" />
              <input value={editingVendor.bank_account} onChange={(e) => setEditingVendor({ ...editingVendor, bank_account: e.target.value })} placeholder="Bank Account No" className="px-2.5 py-1.5 text-xs font-mono bg-white border rounded-lg" />
              <input value={editingVendor.ifsc} onChange={(e) => setEditingVendor({ ...editingVendor, ifsc: e.target.value })} placeholder="IFSC" className="px-2.5 py-1.5 text-xs font-mono bg-white border rounded-lg" />
              <input value={editingVendor.phone} onChange={(e) => setEditingVendor({ ...editingVendor, phone: e.target.value })} placeholder="Phone" className="px-2.5 py-1.5 text-xs font-mono bg-white border rounded-lg" />
              <button type="submit" className="inline-flex items-center justify-center gap-1 px-3 py-1.5 text-xs font-semibold bg-emerald-700 text-white rounded-lg hover:bg-emerald-800">
                <Save className="w-3.5 h-3.5" /> Save Changes
              </button>
              <input value={editingVendor.notes || ""} onChange={(e) => setEditingVendor({ ...editingVendor, notes: e.target.value })} placeholder="Notes (optional)" className="sm:col-span-2 md:col-span-4 px-2.5 py-1.5 text-xs bg-white border rounded-lg" />
            </div>
          </form>
        )}

        {vendors.length > 0 && (
          <div className="max-h-64 overflow-y-auto divide-y divide-slate-100 text-xs border rounded-lg">
            {vendors.map((v) => (
              <div key={v.id} className="px-3 py-2 flex items-center justify-between gap-2 hover:bg-slate-50">
                <div className="min-w-0">
                  <span className="font-semibold text-slate-800">{v.vendor_name}</span>
                  <div className="text-[10px] font-mono text-slate-500 flex flex-wrap gap-x-3">
                    {v.gstin && <span>GSTIN: {v.gstin}</span>}
                    {v.pan && <span>PAN: {v.pan}</span>}
                    {v.bank_account && <span>A/C: {v.bank_account}</span>}
                    {v.ifsc && <span>IFSC: {v.ifsc}</span>}
                    {v.phone && <span>Ph: {v.phone}</span>}
                  </div>
                </div>
                <div className="flex items-center gap-1.5 shrink-0">
                  <button
                    type="button"
                    title="Edit vendor"
                    onClick={() => setEditingVendor({ ...v })}
                    className="p-1 rounded border border-teal-200 text-teal-700 hover:bg-teal-50"
                  >
                    <Pencil className="w-3.5 h-3.5" />
                  </button>
                  <button
                    type="button"
                    title="Delete vendor"
                    onClick={async () => {
                      await fetch(`/api/vendors/${v.id}`, { method: "DELETE" });
                      if (editingVendor?.id === v.id) setEditingVendor(null);
                      await loadAll();
                    }}
                    className="p-1 rounded border border-rose-200 text-rose-500 hover:bg-rose-50"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
};
