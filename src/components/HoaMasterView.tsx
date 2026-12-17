import React, { useEffect, useState } from "react";
import { Trash2, Save } from "lucide-react";
import { api } from "../api/client";
import type { HoaMaster } from "../types/wbifms";
import { sanitizeHoaClient } from "../utils/format";
import { ColumnFilterInput, matchesColumnFilter } from "./TableControls";

interface HoaMasterViewProps {
  onNotify: (msg: string, type?: "success" | "error" | "info") => void;
}

export const HoaMasterView: React.FC<HoaMasterViewProps> = ({ onNotify }) => {
  const [hoas, setHoas] = useState<HoaMaster[]>([]);
  const [hoaAccounting, setHoaAccounting] = useState("");
  const [hoaRaw, setHoaRaw] = useState("");
  const [description, setDescription] = useState("");
  const [colFilters, setColFilters] = useState({ acc: "", raw: "", desc: "" });

  const load = async () => {
    try {
      setHoas(await api.listHoas());
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  useEffect(() => {
    load();
  }, []);

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await api.upsertHoa({
        hoa_accounting: sanitizeHoaClient(hoaAccounting),
        hoa_wbifms_raw: hoaRaw.trim() || sanitizeHoaClient(hoaAccounting),
        description: description.trim(),
      });
      onNotify("HOA Master updated.", "success");
      setHoaAccounting("");
      setHoaRaw("");
      setDescription("");
      await load();
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const handleEdit = (h: HoaMaster) => {
    setHoaAccounting(h.hoa_accounting);
    setHoaRaw(h.hoa_wbifms_raw);
    setDescription(h.description);
  };

  const handleDelete = async (acc: string) => {
    try {
      await api.deleteHoa(acc);
      onNotify(`Deleted HOA ${acc}`, "success");
      await load();
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const filteredHoas = hoas.filter(
    (h) =>
      matchesColumnFilter(h.hoa_accounting, colFilters.acc) &&
      matchesColumnFilter(h.hoa_wbifms_raw, colFilters.raw) &&
      matchesColumnFilter(h.description, colFilters.desc)
  );

  return (
    <div className="space-y-6">
      <div>
        <h2 className="text-xl font-bold text-navy-900">Head of Account Master</h2>
        <p className="text-sm text-slate-500">
          Map raw WBIFMS HOA strings to standardized accounting HOAs and friendly office descriptions.
        </p>
      </div>

      <form
        onSubmit={handleSave}
        className="bg-white rounded-xl border border-slate-200 p-5 shadow-sm grid grid-cols-1 md:grid-cols-12 gap-3 items-end"
      >
        <div className="md:col-span-4">
          <label className="block text-xs font-medium text-slate-600 mb-1">
            Accounting HOA *
          </label>
          <input
            required
            value={hoaAccounting}
            onChange={(e) => setHoaAccounting(e.target.value)}
            onBlur={() => setHoaAccounting(sanitizeHoaClient(hoaAccounting))}
            placeholder="2053-00-093-00-001-13-02-V"
            className="w-full px-3 py-2 text-sm font-mono border border-slate-300 rounded-lg"
          />
        </div>
        <div className="md:col-span-3">
          <label className="block text-xs font-medium text-slate-600 mb-1">
            Raw WBIFMS HOA (Optional)
          </label>
          <input
            value={hoaRaw}
            onChange={(e) => setHoaRaw(e.target.value)}
            placeholder="205300093000011302V"
            className="w-full px-3 py-2 text-sm font-mono border border-slate-300 rounded-lg"
          />
        </div>
        <div className="md:col-span-3">
          <label className="block text-xs font-medium text-slate-600 mb-1">
            Description
          </label>
          <input
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            placeholder="Office Expenses / Contingency"
            className="w-full px-3 py-2 text-sm border border-slate-300 rounded-lg"
          />
        </div>
        <div className="md:col-span-2">
          <button
            type="submit"
            className="w-full inline-flex items-center justify-center gap-1.5 px-3 py-2 text-sm font-medium bg-teal-600 text-white rounded-lg hover:bg-teal-700"
          >
            <Save className="w-4 h-4" />
            Save HOA
          </button>
        </div>
      </form>

      <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
        <table className="w-full text-sm">
          <thead className="bg-slate-50 text-slate-600 text-xs uppercase border-b">
            <tr>
              <th className="py-2.5 px-4 text-left">Accounting HOA</th>
              <th className="py-2.5 px-4 text-left">WBIFMS Raw Mapping</th>
              <th className="py-2.5 px-4 text-left">Description</th>
              <th className="py-2.5 px-4 text-right">Actions</th>
            </tr>
            <tr className="bg-slate-100/80 border-t border-slate-200">
              <th className="py-1.5 px-3">
                <ColumnFilterInput
                  value={colFilters.acc}
                  onChange={(v) => setColFilters((c) => ({ ...c, acc: v }))}
                  placeholder="Filter HOA..."
                />
              </th>
              <th className="py-1.5 px-3">
                <ColumnFilterInput
                  value={colFilters.raw}
                  onChange={(v) => setColFilters((c) => ({ ...c, raw: v }))}
                  placeholder="Filter raw..."
                />
              </th>
              <th className="py-1.5 px-3">
                <ColumnFilterInput
                  value={colFilters.desc}
                  onChange={(v) => setColFilters((c) => ({ ...c, desc: v }))}
                  placeholder="Filter description..."
                />
              </th>
              <th className="py-1.5 px-4"></th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {filteredHoas.length === 0 ? (
              <tr>
                <td colSpan={4} className="py-8 text-center text-slate-400">
                  {hoas.length === 0
                    ? "No HOAs registered yet. They are auto-created on PDF import or can be added above."
                    : "No HOA rows match your column filters."}
                </td>
              </tr>
            ) : (
              filteredHoas.map((h) => (
                <tr key={h.hoa_accounting} className="hover:bg-slate-50">
                  <td className="py-2.5 px-4 font-mono font-semibold text-navy-900">
                    {h.hoa_accounting}
                  </td>
                  <td className="py-2.5 px-4 font-mono text-xs text-slate-500">
                    {h.hoa_wbifms_raw}
                  </td>
                  <td className="py-2.5 px-4 text-slate-700">
                    {h.description || <span className="italic text-slate-400">—</span>}
                  </td>
                  <td className="py-2.5 px-4 text-right space-x-2">
                    <button
                      onClick={() => handleEdit(h)}
                      className="text-xs px-2.5 py-1 rounded border border-slate-300 hover:bg-slate-100"
                    >
                      Edit
                    </button>
                    <button
                      onClick={() => handleDelete(h.hoa_accounting)}
                      className="p-1 rounded border border-red-200 text-red-600 hover:bg-red-50 align-middle"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
};
