# WBIFMS Bill & Allotment Manager (Offline Local Server + Browser + System Tray)

Cross-platform (**Windows & Linux**), zero-runtime-dependency offline application for managing West Bengal IFMS (`ddoWiseAllotment.pdf`) allotments, Head of Account closing balances, Standard & EMD Refund bills, Typst A4 Sanction Order PDFs, and styled Excel reports.

When launched, the executable starts a local HTTP server on `127.0.0.1:18475`, automatically opens your default web browser, and sits in the system tray with:
- **Status** (`Running` / `Stopped` + URL)
- **Open in Browser**
- **Copy Local IP** (`http://127.0.0.1:18475` copied to clipboard)
- **Stop Server / Start Server**
- **Restart Server**
- **Quit**

## Architecture Overview
- **Backend & Embedded Web Server**: Pure Rust (`axum` 0.8 + `tokio` + `rust-embed`) compiling the React frontend directly into a single standalone binary (`wbifms-desktop` / `wbifms-desktop.exe`).
- **Cross-Platform System Tray**:
  - **Windows**: `tray-icon` + native Win32 message loop (`windows-sys`), zero external DLLs.
  - **Linux**: `ksni` pure-Rust D-Bus StatusNotifierItem (zero GTK/AppIndicator C library dependencies; gracefully falls back to terminal Ctrl+C on headless sessions).
- **Database**: Embedded SQLite (`rusqlite` with `bundled` feature, WAL mode, strict `PRAGMA foreign_keys = ON`).
  - Core tables: `hoa_master`, `allotments`, `bills`, `beneficiaries` (`ON DELETE CASCADE`), `bill_allotment_map` (`ON DELETE CASCADE`), `bill_types`, `bill_audit_history`, `audit_events`, and `app_settings`.
  - Live SQL views: `v_allotment_balances`, `v_hoa_closing_balance`.
- **WBIFMS PDF Parser**: Native Rust (`pdf-extract` + `regex`) with layout-aware column extraction, line-wrap repair for split HOAs & dates, multipart browser upload, CSV fallback, and a standalone CLI tester (`server/src/bin/test_pdf_parser.rs`).
- **Sanction Order PDFs**: Typst A4 templates (`templates/sanction_standard.typ`, `templates/sanction_emd.typ`) with Indian `RupeesToWords`, Indian comma formatting, non-splitting DDO signature block, and auto-created bill folders (`~/Documents/WBIFMS_Bills/[FY]/[SafeBillNo]/` by default). Includes browser Print-to-PDF preview fallback if `typst` is not installed.
- **Excel Reports**: `rust_xlsxwriter` styled `.xlsx` downloads for Closing Balance (with `SUM` formulas and Indian `₹` formatting) and Bill Register.

## Bill Types, Templates, and Bill Corrections

The **Settings → Bill Types & Sanction Templates** section lets users create and rename bill types, choose a Standard / Beneficiary / EMD-style entry form, and assign a `.typ` file (up to 2 MB). Template source is stored in SQLite and included in database backups. When Typst is available, saving a custom template compiles it against sample data and rejects compilation errors; the **Preview PDF** action renders the saved template (or the matching built-in layout) with sample bill data. If Typst is unavailable, the source can still be saved, but it cannot be validated or previewed until Typst is installed and configured. Leave the template source blank to use a built-in template.

Install Typst from the [official instructions](https://github.com/typst/typst#installation) (for example, `winget install --id Typst.Typst` on Windows), then set its executable path in **Settings** or ensure it is available in `PATH`. Custom Typst templates require the compiler; the browser Print / Save PDF fallback uses the built-in HTML layout.

Bill types can be deactivated only by selecting another active type. The replacement choice applies only to the source type on that row; deactivation reassigns all bills of that source type. A deactivated type remains archived and cannot be reactivated. Use **Create New From** on an inactive type to create a fresh active type with a new code, carrying over its entry mode and template; archived bills remain assigned to the replacement type. To change only specific bills, use **Bills Register**: paste bill numbers to match them in the selected financial year, select the target type, then confirm **Change Type**. The app requires every pasted number to match, checks the current source type, and records each change in bill history without deactivating either bill type. The register also supports editing bill details, beneficiary rows, allotment charges, and bill numbers; allotment balances are recomputed transactionally. Bill edits and type reassignments keep before/after snapshots and the local OS username in `bill_audit_history`; use **History** to review changes or restore a bill to the previous snapshot. Restore changes are rejected if the bill has newer edits or the restored allotment charges would overdraw a balance.

Bill numbers are unique within a financial year and may be reused in another financial year. Bill details, edits, deletions, imports, and PDF operations use an internal bill ID so matching bill numbers do not collide.

All bill entry types include optional IT, CESS, CGST, SGST, and SD deduction amounts. Net payable is calculated as gross less the deductions, and deduction totals cannot exceed the gross bill amount. Custom Typst templates can read the generated `sanction_data.json`, including `it_deduction_inr`, `cess_deduction_inr`, `cgst_deduction_inr`, `sgst_deduction_inr`, `sd_deduction_inr`, and `net_amount_inr`.

## Quick Start (Development)
1. Build or run the frontend:
   ```bash
   npm install
   npm run build
   ```
2. Run the Rust server + tray app:
   ```bash
   cd server
   cargo run
   ```
   For live frontend hot-reload during development, run `npm run dev` (port `1420`, which proxies `/api` to `127.0.0.1:18475`) alongside `cargo run` in `server/`.

## Test Your Real WBIFMS PDF First
Before importing production PDFs, test the Rust extractor directly on one real `ddoWiseAllotment.pdf`:
```bash
cd server
cargo run --bin test_pdf_parser -- "/path/to/ddoWiseAllotment.pdf"
```

## Migrating Existing MS Access Data
1. Launch the app once so it creates `wbifms.db` (check exact path in **Settings & Backup**).
2. Export your Access tables to CSV (`hoa_master.csv`, `allotments.csv`, `bills.csv`, `beneficiaries.csv`, `bill_allotment_map.csv`).
3. Run:
   ```bash
   python3 scripts/migrate_access_to_sqlite.py --sqlite "<path-to-wbifms.db>" --csv-dir "./access_exports"
   ```

See **`BUILD_TO_EXE_GUIDE.md`** for step-by-step Windows and Linux standalone binary build instructions.
