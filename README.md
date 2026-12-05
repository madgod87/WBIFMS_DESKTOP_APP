# WBIFMS Bill & Allotment Manager (Tauri v2 + Rust + SQLite + React)

Lightweight, zero-dependency Windows desktop application for managing West Bengal IFMS (`ddoWiseAllotment.pdf`) allotments, Head of Account closing balances, Standard & EMD Refund bills, Typst A4 Sanction Order PDFs, and styled Excel reports.

## Architecture Overview
- **Desktop Shell & Backend**: Tauri v2 (Rust) — compiles to a ~10–15 MB native `.exe` using Windows WebView2 (~30–50 MB idle RAM).
- **Database**: Embedded SQLite (`rusqlite` with `bundled` feature, WAL mode, strict `PRAGMA foreign_keys = ON`).
  - Core tables: `hoa_master`, `allotments`, `bills`, `beneficiaries` (`ON DELETE CASCADE`), `bill_allotment_map` (`ON DELETE CASCADE`), `app_settings`.
  - Live SQL views: `v_allotment_balances`, `v_hoa_closing_balance`.
- **WBIFMS PDF Parser**: Native Rust (`pdf-extract` + `regex`) with line-wrap repair for split HOAs & dates, plus CSV fallback and a standalone CLI tester (`src-tauri/src/bin/test_pdf_parser.rs`).
- **Sanction Order PDFs**: Typst A4 templates (`templates/sanction_standard.typ`, `templates/sanction_emd.typ`) with Indian `RupeesToWords`, Indian comma formatting, non-splitting DDO signature block, and auto-created bill folders (`D:\WBIFMS_Bills\[FY]\[SafeBillNo]\`). Includes a built-in WebView2 Print-to-PDF preview fallback if `typst.exe` is not installed yet.
- **Excel Reports**: `rust_xlsxwriter` styled `.xlsx` exports for Closing Balance (with `SUM` formulas and Indian `₹` formatting) and Bill Register.

## Quick Start (Development)
```powershell
npm install
npm run tauri dev
```

## Test Your Real WBIFMS PDF First
Before importing production PDFs, test the Rust extractor directly on one real `ddoWiseAllotment.pdf`:
```powershell
cd src-tauri
cargo run --bin test_pdf_parser -- "C:\Path\To\ddoWiseAllotment.pdf"
```
This prints the detected Financial Year, parsed rows, and the first 1,500 characters of raw extracted text so you can verify column order immediately.

## Migrating Existing MS Access Data
1. Launch the app once so it creates `wbifms.db` (check exact path in **Settings & Backup**).
2. Export your Access tables to CSV (`hoa_master.csv`, `allotments.csv`, `bills.csv`, `beneficiaries.csv`, `bill_allotment_map.csv`) or pass `--accdb`.
3. Run:
```powershell
python scripts/migrate_access_to_sqlite.py --sqlite "C:\Users\<You>\AppData\Roaming\in.gov.wb.wbifms-desktop\wbifms.db" --csv-dir ".\access_exports"
```

See **`BUILD_TO_EXE_GUIDE.md`** for full step-by-step instructions to compile the standalone Windows `.exe` and installer.
