import React, { useState } from "react";
import { Printer, Sparkles } from "lucide-react";
import type { ReportPdfStyle } from "../types/wbifms";

const STORAGE_KEY = "wbifms_pdf_style";

export function usePdfStyle(): [ReportPdfStyle, (next: ReportPdfStyle) => void] {
  const [style, setStyleState] = useState<ReportPdfStyle>(() => {
    try {
      const saved = localStorage.getItem(STORAGE_KEY);
      return saved === "classic" || saved === "modern" ? saved : "modern";
    } catch {
      return "modern";
    }
  });

  const setStyle = (next: ReportPdfStyle) => {
    setStyleState(next);
    try {
      localStorage.setItem(STORAGE_KEY, next);
    } catch {
      // ignore storage errors
    }
  };

  return [style, setStyle];
}

interface PdfStyleToggleProps {
  value: ReportPdfStyle;
  onChange: (next: ReportPdfStyle) => void;
  darkBg?: boolean;
}

export const PdfStyleToggle: React.FC<PdfStyleToggleProps> = ({
  value,
  onChange,
  darkBg = false,
}) => {
  const containerClass = darkBg
    ? "inline-flex items-center rounded-lg bg-white/15 border border-white/25 p-0.5 gap-0.5"
    : "inline-flex items-center rounded-lg bg-slate-100 border border-slate-300 p-0.5 gap-0.5";

  const activeModern = darkBg
    ? "bg-teal-400 text-slate-950 shadow-xs"
    : "bg-navy-900 text-white shadow-xs";
  const activeClassic = darkBg
    ? "bg-white text-slate-900 shadow-xs"
    : "bg-white text-slate-900 border border-slate-300 shadow-xs";
  const inactiveClass = darkBg
    ? "text-white/80 hover:text-white hover:bg-white/10"
    : "text-slate-600 hover:text-slate-900";

  return (
    <div
      className={containerClass}
      role="group"
      aria-label="PDF Export Style"
      title="Choose Modern Sleek PDF or Classic B&W Low-Ink Printer-Friendly PDF"
    >
      <button
        type="button"
        onClick={() => onChange("modern")}
        className={`inline-flex items-center gap-1 px-2 py-1 rounded-md text-[11px] font-semibold transition-all whitespace-nowrap ${
          value === "modern" ? activeModern : inactiveClass
        }`}
      >
        <Sparkles className="w-3 h-3" />
        Modern PDF
      </button>
      <button
        type="button"
        onClick={() => onChange("classic")}
        className={`inline-flex items-center gap-1 px-2 py-1 rounded-md text-[11px] font-semibold transition-all whitespace-nowrap ${
          value === "classic" ? activeClassic : inactiveClass
        }`}
      >
        <Printer className="w-3 h-3" />
        B&amp;W Low-Ink
      </button>
    </div>
  );
};
