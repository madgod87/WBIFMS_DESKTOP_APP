# WBIFMS Bill & Allotment Manager (`wbifms-desktop`) — v1.4.14

Cross-platform (**Windows & Linux**), offline-first desktop application for West Bengal IFMS (`ddoWiseAllotment.pdf` / WBJIT Excel) allotment tracking, Head of Account (HOA) closing balances, Standard / Beneficiary (PBA) / EMD Refund / WBJIT / VB-G RAM-G / custom bill entry, Treasury EB-02 reconciliation, Rejected Bills database, Security Deposit (SD) surrender tracking, Vendor Payment Ledgers with TDS/GST threshold alerts, Head-Wise HOA Ledger Reports, A4 Sanction Order PDF generation, and PDF-grade, 1-page-wide printable Excel & PDF reporting.

> Built with **Rust (`axum` + `tokio` + `rusqlite` + `rust_xlsxwriter`)** and **React + TypeScript + Tailwind CSS**, compiled into a single standalone executable (`wbifms-desktop.exe` on Windows, `wbifms-desktop` on Linux) with the entire web UI, custom app icon, Typst templates, and built-in Govt. of India emblem embedded directly inside the binary.

---

## Direct Download — Latest Release (`v1.4.14`)

| Package | Best For | Size | Download |
| :--- | :--- | ---: | :--- |
| **`WBIFMS_Desktop_Setup_v1.4.14.exe`** | **Fresh Windows Installation** (includes `wbifms-desktop.exe` + `typst.exe`, Start Menu, Windows Search, optional Desktop icon & Startup) | ~19.9 MB | [Download Setup `.exe`](https://github.com/madgod87/WBIFMS_DESKTOP_APP/raw/main/releases/WBIFMS_Desktop_Setup_v1.4.14.exe) |
| **`WBIFMS_Desktop_Update_v1.4.14.exe`** | **Updating Existing Installation** (auto-backs up `wbifms.db` before updating, keeps all data & PDFs untouched) | ~5.1 MB | [Download Update `.exe`](https://github.com/madgod87/WBIFMS_DESKTOP_APP/raw/main/releases/WBIFMS_Desktop_Update_v1.4.14.exe) |

> On Windows Defender SmartScreen (for unsigned local binaries), click **More info → Run anyway**. Both files are also committed directly inside [`releases/`](releases/).

---

## Table of Contents
1. [Complete Changelog (v1.1.0 – v1.4.14)](#complete-changelog-v110--v1414)
2. [Key Features](#key-features)
   - [Executive Dashboard & Needs Attention Queue (`F1`)](#executive-dashboard--needs-attention-queue-f1)
   - [Closing Balance & HOA Drilldown (`F2`)](#closing-balance--hoa-drilldown-f2)
   - [Allotment Importer, Responsive Register & Smart PDF Auto-Attach (`F3`)](#allotment-importer-responsive-register--smart-pdf-auto-attach-f3)
   - [Bill Entry, Excel Copy/Paste Grids, Duplicate Guards & WBJIT FTOs (`F4`)](#bill-entry-excel-copypaste-grids-duplicate-guards--wbjit-ftos-f4)
   - [Bills Register, Multi-Select Types, Rejected Bills & Audit History (`F5`)](#bills-register-multi-select-types-rejected-bills--audit-history-f5)
   - [Reports Center — All 11 Reports (`F6`)](#reports-center--all-11-reports-f6)
   - [HOA Master (`F7`)](#hoa-master-f7)
   - [EB-02 Processed Bills Scanner & Treasury Reconciliation (`F8`)](#eb-02-processed-bills-scanner--treasury-reconciliation-f8)
   - [Settings, Multi-DDO Profiles & Backups (`F9`)](#settings-multi-ddo-profiles--backups-f9)
   - [Vendors Directory, Payment Ledger & Statutory Threshold Alerts (`F10`)](#vendors-directory-payment-ledger--statutory-threshold-alerts-f10)
   - [PDF-Grade Excel Exports (1-Page-Wide Printable)](#pdf-grade-excel-exports-1-page-wide-printable)
   - [Sanction Order PDFs & Low-Ink Reports](#sanction-order-pdfs--low-ink-reports)
3. [How to Install, Update, or Run (End Users)](#how-to-install-update-or-run-end-users)
4. [Building from Source & Creating Installers (Developers)](#building-from-source--creating-installers-developers)
5. [Step-by-Step Workflow Guide for Office Staff](#step-by-step-workflow-guide-for-office-staff)
6. [Data Storage, Schema Migrations, Audit Logging & Security](#data-storage-schema-migrations-audit-logging--security)
7. [Keyboard Shortcuts](#keyboard-shortcuts)
8. [Architecture & Repository Layout](#architecture--repository-layout)
9. [REST API Highlights](#rest-api-highlights)
10. [Testing & CI](#testing--ci)
11. [Author & Support](#author--support)

---

## Complete Changelog (v1.1.0 – v1.4.14)

### v1.4.14 — Allotment Register Memo No Search Fix & Installers
- **Allotment Register (`AllotmentImportView.tsx`)**: Fixed the `ID / Type / Date` column search box (`ID / memo...`) so it filters by both Allotment ID (`wbifms_allotment_id`) and Memo No (`memo_no`), using the new `matchesAnyColumnFilter` helper in `TableControls.tsx`.

### v1.4.13 — Head-Wise HOA Report (Allotments & Bills) & Multi-Section Exports
- **New Report: Head-Wise HOA Report (`HeadWiseHoaReport.tsx`, Reports Center `F6`)**:
  - Searchable HOA selector covering every Head of Account from HOA Master, Allotments, and Bills for the selected Financial Year (showing live allotment count, bill count, and closing balance preview).
  - Opens a full Head-Wise Ledger with **5 KPI cards** (Net Allotted, Gross Expenditure, Closing/Unspent Balance with overdraft warning, Utilization %, Deductions & Net Paid), `Both Tables` / `Allotments Only` / `Bills Only` toggle, inline **Switch HOA** selector, column filters, multi-layer sorting, pagination, and totals rows.
  - Conditional **GP Name & FTO No(s)** columns appear on the Bills table only when VB-G RAM-G bills exist under the selected HOA.
- **Reusable Multi-Section Excel & PDF Exports**:
  - Added `POST /api/export/multi-sheet-excel` (exports **3 formatted A4 sheets**: `Summary`, `Allotments`, `Bills`) and `POST /api/export/multi-section-pdf` (1 combined A4 PDF with KPI strip + Allotments + Bills tables, supporting **`Modern PDF`** & **`B&W Low-Ink`** toggle).

### v1.4.12 — Multi-Allotment PDF Fix, ID-as-Amount Guard, Memo & Remarks Cleanup
- **Never mistakes an Allotment ID for an Amount**: Pre-collects every 5–8 digit ID adjacent to any HOA (including glued `<ID><Demand>-<Major>` and `<HOA><ID>`) into `all_seen_id_paise` / `id_numbers_to_skip`, and prevents row spans from crossing into neighboring HOAs.
- **Multiple Allotments per PDF for Same DDO**: Added `suggested_new_allotments: Vec<AllotmentPdfNewAllotmentDraft>` and updated `AllotmentPdfAutoAttachModal.tsx` to display every unmatched DDO row (including mixed orders where some rows already exist in the DB and others are new) as individually checkable/editable cards with per-PDF **Select all X in PDF**.
- **Memo No & Remarks Fixes**: Preserves parenthesized suffixes like `70 (9)` and filters boilerplate remarks such as `Date :Memo No :`.

### v1.4.11 — Project-Based Annexures, Multi-Row `A_`/`S_`/`G_`/`P_` Parser & ±5-Day Window
- Added Strategy 0 (`Annexure To Project Based Sanction Cum Allotment of Funds` scoped strictly to `SAO/DDO CODE <target_ddo>`), Strategy 1b (`<HOA><ID> <Amount>` column order for `A_`/`S_`/`G_` orders), Strategy 1c (HOA-anchored row slicer), and `normalize_hoa_match_key` unifying 8-part, 9-part (`-00-` at pos 4/5), and demand-less HOAs.
- Widened date-shift matching tolerance from `±2` to **`±5` calendar days** (ranking ID-exact & exact-date matches first).
- Verified 100% parsing accuracy against 16 real WBIFMS allotment PDFs (`A_` and `P_` formats, including 4-row `732/ICD(N)` and multi-DDO `281(21)/Dev`).

### v1.4.10 — Auto-Attach Remarks Fix
- Defaulted **Fill blank Remarks** to `true` in `AllotmentPdfAutoAttachModal.tsx` and prioritized explicit `Purpose / Remarks` labels over incidental sub-allotment box text.

### v1.4.9 — Designer Multi-Color Modern PDF Template & Bulk Select All
- Upgraded `REPORT_TYPST_MODERN_TEMPLATE` to a pure-vector multi-color designer layout (gradient hero banner, geometric vector rings/dots, rainbow accent bar, semantic KPI cards, jewel-tone headers, dark-gradient `Page X of Y` pill).
- Added **Select All New / Deselect All New / Select all shown / Select All Matched** buttons in `AllotmentPdfAutoAttachModal.tsx`.

### v1.4.8 — Deduction Point-View Default, Readable Headers & Modern / B&W PDF Toggle
- Restored **Bills with Deductions** as the default view in `ChallanTrackerReport.tsx` (with `Quarterly Summary & Challans` as secondary tab).
- Added **`PdfStyleToggle.tsx`** (`Modern PDF` | `B&W Low-Ink`) persisted in `localStorage` and replaced cramped shorthand headers with clear 2-tier grouped headers across the 3 VB-G RAM-G reports.

### v1.4.7 — VB-G RAM-G Pending Aging Report & Multi-Select Bill Types
- **New Report: VB-G RAM-G Submitted & File Prep Pending Aging** (`VbgramgPendingAgingReport.tsx`, **Reports Center `F6`**):
  - Tracks active VB-G RAM-G bills (`MGNREGA` / `VBGRAMG`, excluding rejected bills) in **`Submitted`** status with **`File Prep = Pending`** for **more than 3 days** from Bill Date.
  - **Dynamic Age Threshold Filter**: Defaults to **`> 3 days`** (`4+ days old`). Supports **steppers (`−` / `+`)**, a **dropdown** listing every day from **`3, 4, 5, 6, ...` up to the oldest pending bill's age**, a **range slider**, quick preset pills (`> 3d`, `> 4d`, `> 5d`, `> 6d`, `> 7d`, `> 10d`, `> 14d`, `> 21d`, `> 30d`), and a **`Show All (0+ d)`** toggle.
  - **GP-Wise Count & Amount Table**: Includes Pending Bills, FTO Count, Gross Amount, Net Amount, Oldest Age badge (color-coded amber/orange/rose), and Oldest Bill Date.
  - **Per-GP & Combined View/Download**: Every GP row has **`View (N)`** plus one-click **Excel** & **PDF** buttons for that GP's bills; the **TOTAL** row includes **`View All (N)`** plus **All Bills Excel** & **All Bills PDF** containing all matching bills together; top toolbar exports the **GP Summary** to Excel & A4 PDF.
  - Includes VB-G RAM-G sub-type filter, global search, GP column filter, multi-layer sorting, and a live KPI strip.
- **Bill Register Multi-Select Bill Types** (`BillsRegisterView.tsx`):
  - Replaced the single `<select>` with a **checkbox multi-select dropdown** showing live bill counts per bill type in the current FY, an **All / Clear** toggle, outside-click & `Escape` dismissal, removable **Filtered Bill Types** chips above the table, and selected types printed in Excel/PDF export subtitles.
- **Bug Fixes**:
  - Excluded rejected bills (`COALESCE(b.is_rejected, 0) = 0`) from `report_vbgramg_gp_status` in `server/src/db.rs`.
  - Fixed active tab highlight typo in `ReportsView.tsx` where `VB-G RAM-G GP Status Tracker` remained highlighted when viewing `No Expenditure HOAs`.

### v1.4.6 — PDF-Grade Excel Formatting Across All Exports (Full, Filtered & Audit Pack)
- Unified all **8 Excel export functions** (10 sheets total) in `server/src/excel_export.rs` through shared `ExcelReportStyles`, `write_banner_and_headers`, `set_auto_row_height`, `finalize_report_sheet`, and `apply_sheet_print_setup` helpers:
  - **Closing Balance** (`HOA Closing Balance` & `Allotment Ledger` — full, filtered & Audit Pack)
  - **EMD Beneficiaries Report** (full & filtered)
  - **PBA Beneficiaries Report** (full & filtered)
  - **Bill-Wise Deductions Report** (full, filtered & Audit Pack)
  - **WBJIT MGNREGS / MGNREGA Report** (`GP & Head Balance`, `Head-Wise Summary`, `Bill Details` — full & filtered)
  - **Bill Register** (both dedicated full/filtered/Audit Pack export and customizable column Excel export)
  - **Dynamic Report Excel** (Allotment Register, HOA Drilldown, No-Expenditure HOAs, SD Deduction & Surrender Ledger, Surrender Planning, Vendors Directory, Vendor Ledger, VB-G RAM-G GP reports, VB-G RAM-G Pending Aging, Rejected Bills — full & filtered)
  - **VB-G RAM-G `BILL DATA` Excel** (preserves exact row-0 header, `dd-mm-yyyy` date cells, `0.00` numeric format, and `@` text mode for `sync_vbgramg_fto_excel` roundtrip compatibility while adding navy header, zebra striping, wrap text, dynamic row heights, AutoFilter, and 1-page-wide A4 print setup).

### v1.4.5 — Dynamic Excel Formatting & 1-Page-Wide Print Engine
- Upgraded `export_dynamic_report_excel_bytes` with wrap text, vertical center, Indian number grouping, content-aware column widths (handles both PDF ratio hints and Excel char-width hints), dynamic row heights (`19–409pt`) including long comma-separated FTO lists, AutoFilter excluding totals, and A4 fit-to-1-page-wide print setup.
- Added backward-compatible `#[serde(default)] pub landscape: bool` to `ReportExcelRequest`.

### v1.4.4 — Allotment Surrender Planning HOA-Wise Drilldown
- Upgraded `SurrenderPlanningReport.tsx` to display **HOA-wise totals** by default with a **`View Allotments (N)`** drilldown modal and **Excel & A4 PDF** export for both the HOA summary and individual HOA allotment drilldowns.

### v1.4.3 — Complete Reports Center Landing Tiles
- Added the 3 missing landing tiles to `ReportsView.tsx`: **`6. Quarterly TDS / GST Challans`**, **`7. Allotment Surrender Planning`**, and **`8. SD Deduction & Surrender Ledger`**.

### v1.4.2 — Explicit SD Surrender / Release Tracking (Schema `v7`)
- Added **`sd_releases`** table + `POST /api/sd-releases` and `DELETE /api/sd-releases/{id}`.
- Upgraded **`SdLedgerReport.tsx`** with **`Pending to Surrender`**, **`By Vendor / Party`**, and **`All SD Bills`** tabs plus full/partial **Release / Surrender** modal and Undo — **strictly separated from EMD** (zero EMD mixing!).
- Fixed audit log integrity by routing partial metadata events (`BILL_REJECTED`, `BILL_RESTORED_FROM_REJECTED`, `SD_RELEASED`, `SD_RELEASE_DELETED`) to `audit_events` so `bill_audit_history` exclusively stores full `BillDetail` JSON snapshots.

### v1.4.1 — Responsive Allotment Register & EMD/SD Separation
- Redesigned **Allotment Register** (`AllotmentImportView.tsx`) from 12 horizontal-scrolling columns into **8 responsive `table-fixed` columns** with zero horizontal scrollbar so **History** and **Edit** buttons are always immediately visible.
- Strictly separated **Security Deposit (SD)** from **Earnest Money Deposit (EMD)** — removed all `EMD` bill rows from `report_sd_ledger`.

### v1.4.0 — Accounting Controls, Rejected Bills, Vendor Ledger & Complete Audit Logs (Schema `v6`)
- Added `server/src/accounting.rs` and `src/utils/duplicateGuard.ts`.
- **Rejected Bills Database**: Added `is_rejected`, `rejected_reason`, and `rejected_at` on `bills`. Rejected bills are excluded from `v_allotment_balances`, `v_hoa_closing_balance`, Dashboard KPIs/insights, GP Status reports, duplicate checks, and the active Bill Register. Added **Reject** (with reason) & **Restore to Active** actions plus a dedicated **Rejected Bills** view with Excel & PDF export.
- **Duplicate GRN / Challan / FTO Guards**: Real-time `POST /api/bills/check-duplicates` wired into Bill Entry, VB-G RAM-G Bulk Entry, and Bill Edit (ignores rejected bills). Warns immediately with the conflicting Bill No, Date, FY, and Amount.
- **Vendor Payment Ledger & Statutory Threshold Alerts**: Click any vendor in **Vendors Directory (`F10`)** to inspect every payment bill in the FY with Excel & A4 PDF export. Auto-flags **Sec 194C IT TDS** thresholds (`> ₹30,000` single / `> ₹1,00,000` yearly) and **GST TDS @ 2%** (`> ₹2,50,000` yearly).
- **Complete Audit Log Coverage**: Added `allotment_audit_history` table + `AllotmentAuditHistoryModal.tsx` (`History` button on every allotment row logging `MANUAL_UPSERT`, `UPDATED`, `PDF_ATTACHED`, `PDF_DELETED`) and logged `TREASURY_UPDATED` (before/after JSON snapshots) in `bill_audit_history`.

### v1.3.2 — Multi-PDF Smart Allotment Import, Vendors Directory (`F10`) & PBA Fix
- Upgraded **Smart Allotment PDF Auto-Attach** (`AllotmentPdfAutoAttachModal.tsx`, `allotment_pdf_matcher.rs`, `api.rs`):
  - Primary **`Select Multiple PDFs`** button alongside ZIP & Folder selection.
  - When a same-DDO PDF has no matching allotment row in the DB (HOA + exact amount + ±2 day date window), the parser extracts Allotment ID, HOA, Amount, Date, FY, Memo, Agency, and Remarks into an editable **New Entry** review card that creates the allotment and attaches its PDF after user review.
- Disabled vendor `<datalist>` autocomplete on **PBA (`BENEFICIARY`)** mode inside `BeneficiarySpreadsheetGrid.tsx` (PBA entries are individual beneficiaries, not commercial vendors).
- Created dedicated **Vendors Directory (`F10`, `VendorsView.tsx`)** with search, column filters, quick chips, multi-sort, Add/Edit/Delete, Excel & A4 PDF exports, and Vendor Ledger.

### v1.3.1 — EMD Sanction Order PDF Fix
- Fixed **EMD Sanction Order PDF** column widths (`sanction_emd.typ` & `SanctionPrintModal.tsx` HTML preview) so 18–20 digit GRN numbers never overlap the `AMOUNT` column.

### v1.3.0 — Treasury Entry, Resolutions, Hideable Sidebar & Spreadsheet Grids
- Excluded `WBJIT` allotments from the **Allotments Without Order PDF** Needs Attention queue.
- Added **Manual Treasury / EB-02 Entry** (`Reference No`, `TR Form`, `Module`, `Token No/Date`, `TV No/Date`, `Cheque No`, `Passed Date`, `Mark as Passed`) inside Bill Edit (`Save Treasury Only`) and via one-click **Enter Treasury**.
- Added **Duplicate / Not Duplicate** and **Mark Resolved** actions persisted in `attention_resolutions` (schema `v5`).
- Added **Hideable / Stayable Sidebar** (`Ctrl+B`, persisted in `localStorage`).
- Upgraded **EMD** (10 rows default), **PBA** (100 rows default), and **Standard** (1 row default) grids to Excel copy/paste spreadsheets (`+1 / +5 / +10 / +50 / +100` rows + **Copy Excel**).
- Enabled **FTO Number, FTO Amount & FTO-Wise / Bill-Wise Deductions** on **WBJIT** bills.

### v1.2.0 — Custom Logo & Full Windows Integration
- Embedded custom **WBIFMS app logo** across `wbifms-desktop.exe`, Windows shortcuts, system tray (with fixed 1-bpp AND mask), browser favicon, and sidebar header.
- Full Windows integration in Setup & Update installers: Start Menu & Windows Search (`AppUserModelID` + `App Paths`), optional Desktop shortcut, optional **Start at Windows Startup**, and Taskbar pinning steps.

### v1.1.0 — Platform Architecture Upgrade
- Executive Dashboard (`F1`), Closing Balance moved to `F2`, Global Quick Search (`Ctrl+K`), Smart Allotment PDF Auto-Attach, Full EB-02 Reconciliation, Multi-Row By Transfer (`Transfer To`), Bill Register Custom Columns, Quarterly Challans, Surrender Planning, Multi-DDO Profiles, File Movement ZIP, FY Audit Pack ZIP (SHA-256 manifest), Encrypted `.wbenc` Backups, Draft Auto-Save, Clone Bill, `PRAGMA user_version` migrations, Read-Only SQLite WAL connection, Rotating File Logger, Single-Instance Lock, `ErrorBoundary`, Route Code Splitting, and GitHub Actions CI.

---

## Key Features

### Executive Dashboard & Needs Attention Queue (`F1`)
- **KPI Overview**: Live Net Allotted, Total Expenditure, Closing Balance, and Utilization % across the selected FY (or `All Financial Years`).
- **First-Run Onboarding Checklist**: Guides new offices through Office Profile & DDO Code, importing allotments, entering/scanning the first bill, and configuring backups.
- **Needs Attention Action Queue (10 Live Drilldown Cards)** — clicking any card opens the **exact matching rows**:
  1. PBA Bills Missing Beneficiaries
  2. Bills with Blank / `UNKNOWN` Purpose
  3. Bills Not Linked to Allotment
  4. Allotments Without Order PDF *(automatically excludes `WBJIT` allotments)*
  5. Bills Pending EB-02 Reconciliation *(includes quick **Enter Treasury** button)*
  6. Possible Duplicate Bills *(same HOA + Date + Gross — mark **Duplicate** or **Not Duplicate**)*
  7. FY vs Bill Date Mismatches *(mark **Resolved**)*
  8. Unspent Allotments **> 90 Days**
  9. Unspent Allotments **61–90 Days**
  10. Unspent Allotments **31–60 Days**
- **Monthly Trend Chart & Top Unspent HOAs**: Allotted vs. Billed bars and top unspent HOA progress bars.
- **One-Click FY Audit Pack (`.zip`)**: Generates a complete inspection archive with Closing Balance, Allotment Register, Bills Register, Deductions Summary, No-Expenditure HOAs, full audit history CSV, and SHA-256 `manifest.json`.
- **Global Quick Search (`Ctrl+K`)**: Instant search across Bill No, FTO No, Reference No, Beneficiary/Payee, Memo No, Allotment ID, and HOA — clicking jumps directly to the exact bill modal, allotment, or HOA row.

### Closing Balance & HOA Drilldown (`F2`)
- Real-time SQLite closing balance (`Net Allotted − Expenditure = Closing Balance`) per Head of Account (automatically excludes rejected bills).
- Expandable **Allotments / Bills** drilldown panel with **View Bills**, filtering, multi-layer sorting, pagination, and full/filtered **Excel (.xlsx)** & **A4 PDF** exports.
- Conditional VB-G RAM-G columns (`Subtype`, `GP Name`, `FTO No(s)`, `Bill Status`, `File Prep`) automatically hide when no VB-G RAM-G bill exists in that HOA.

### Allotment Importer, Responsive Register & Smart PDF Auto-Attach (`F3`)
- **PDF & Excel Import**: Parses `ddoWiseAllotment.pdf` and WBJIT `AllotmentList.xlsx` / `.xls` / `.csv`; auto-normalizes split HOAs and `DD/MM/YYYY` dates.
- **Insert-Only Daily Uploads**: Re-uploads add only new sanctions without overwriting edited amounts or remarks.
- **Allotment Types (`WBJIT` & `E-BILLING`)**: Selectable manually or during import (no rigid ID-prefix rule); integrated into filters, sorting, Excel, and A4 PDF exports.
- **Responsive Zero-Scroll Register**: 8 `table-fixed` responsive columns keep **`History`**, **`Edit`**, and PDF actions always visible on standard screens with zero horizontal scrolling.
- **Smart PDF Auto-Attach (`Select Multiple PDFs` / ZIP / Folder)**:
  - Verifies **mandatory DDO Code match**, **canonical HOA match**, **exact amount (integer paise)**, and **±2 day date tolerance**.
  - **Unmatched same-DDO PDFs** automatically extract Allotment ID, HOA, Amount, Date, FY, Memo, Agency, and Remarks into editable **New Entry** review cards to create the allotment and attach the PDF after user verification.
  - Row-level manual **Attach / Replace / View / Print / Download / Delete PDF** controls always remain available.
- **Complete Allotment Audit History**: Click **`History`** on any row to inspect `MANUAL_UPSERT`, `UPDATED`, `PDF_ATTACHED`, and `PDF_DELETED` events with timestamps and actor names.

### Bill Entry, Excel Copy/Paste Grids, Duplicate Guards & WBJIT FTOs (`F4`)
- **5 Built-In Bill Types + Custom Types**: `STANDARD`, `BENEFICIARY` (PBA), `EMD` (Earnest Money Refund), `WBJIT_BILLS`, `MGNREGA` (VB-G RAM-G), plus custom bill types in Settings.
- **Excel Copy/Paste Spreadsheet Grids** (`+1 / +5 / +10 / +50 / +100` row buttons + **Copy Excel** TSV export):
  - **EMD**: 10 rows default (`Agency Name`, `GRN No.`, `Challan No.`, `Challan Date`, `Amount`).
  - **PBA**: 100 rows default (2-col `Description \t Amount` or 3-col `ID \t Name \t Amount` auto-formatted; vendor autocomplete intentionally disabled).
  - **Standard**: 1 row default (vendor autocomplete enabled).
  - **VB-G RAM-G & WBJIT (`FtoSpreadsheetGrid`)**: 10 rows default with FTO Number, Gross Amount, and optional **FTO-Wise / Bill-Wise** statutory deductions.
- **Real-Time Duplicate Guards**: Warns immediately via `POST /api/bills/check-duplicates` if an entered **GRN No**, **Challan No**, or **FTO No** already exists on any active bill (ignoring rejected bills), showing exact Bill No, Date, FY, and Amount.
- **Dedicated VB-G RAM-G Entry**: Subtypes (`Wage Bill`, `SSK Bill`, `Skilled Labour Bill`, `Materials Bill`, `Admin Bill`), GP selector, Wage Bill zero-deduction guard, and **Sync VB-G RAM-G FTO Excel (`BILL DATA`)**.
- **Optional Multi-Row By Transfer**: Toggleable section (default OFF) supporting multiple By Transfer rows per bill, each with `Amount` and optional `Transfer To / Where` destination (`bill_by_transfers`).
- **Draft Auto-Save (`localStorage`)** & **Bulk Excel Templates** with optional `PURPOSE`, `ALLOTMENT ID`, deductions, and formula-driven `NET AMOUNT`.

### Bills Register, Multi-Select Types, Rejected Bills & Audit History (`F5`)
- **Multi-Select Bill Type Filter**: Checkbox dropdown with live bill counts per type, `All / Clear`, outside-click / `Escape` dismissal, removable filter chips, and filtered type names printed on Excel/PDF export subtitles.
- **Customize Export Columns**: Choose exact columns (including Treasury fields and `By Transfer Details`) for both **Excel** and **A4 PDF** (All & Filtered).
- **Rejected Bills Database**: Mark bills as **Rejected** with a reason so their amount is immediately restored to the HOA / allotment balance and isolated inside the **Rejected Bills** tab — with **Restore to Active** (in case of wrong marking) and dedicated Excel/PDF exports.
- **Manual Treasury / EB-02 Entry**: Edit `Reference No`, `TR Form`, `Module`, `Token No/Date`, `TV No/Date`, `Cheque No`, `Passed Date`, and `Mark as Passed` via Bill Edit (**Save Treasury Only**) or inline **Enter Treasury**.
- **Duplicate & FY Mismatch Resolution**, **Clone Bill**, **Multi-Token FTO Search & Marking**, **Dual Status Workflow (`Prepared`/`Submitted`/`Passed` × `Pending`/`Send Today`/`Done`)**, **Combined Batch Sanction PDF**, **File Movement ZIP** (Sanction Order + linked Allotment PDFs), **VB-G RAM-G Excel (`BILL DATA`)**, and **Full Audit History (`Undo / Restore`)** including `TREASURY_UPDATED` snapshots.

### Reports Center — All 11 Reports (`F6`)
Lazy-loaded cards with **Open in New Tab** support (`?tab=reports&fy=...&report=...`), filtering, multi-layer sorting, and full/filtered **PDF-grade Excel & low-ink A4 PDF** exports:

| # | Report | Highlights |
| - | --- | --- |
| — | **VB-G RAM-G GP Allotment & Expenditure** | GP-wise split by `OTHERS (101)`, `SC (789)`, `ST (796)` & Total with column customization & drilldowns |
| — | **VB-G RAM-G GP FTO & Bill Status Tracker** | GP-wise FTO/Bill counts, Submitted/Passed, Hard Copy Pending/Ready/Send Today + drilldowns (excludes rejected bills) |
| — | **VB-G RAM-G Submitted & File Pending Aging** *(NEW v1.4.7)* | GP-wise count & amount of `Submitted` + `File Prep = Pending` bills older than `> 3` days (adjustable `3, 4, 5, ... max` days via dropdown, steppers, slider & presets), per-GP & **All Bills** viewable modals + Excel/PDF downloads |
| 1 | **EMD Released Beneficiaries** | Agency-wise Earnest Money Deposit refund register with Challan No, Challan Date, GRN numbers *(strictly separate from SD)* |
| 2 | **PBA Beneficiaries** | Payee-by-Account disbursement list across HOAs & sanctions |
| 3 | **Bill-Wise Deductions** | Complete IT, Labour CESS, CGST, SGST, SD & By Transfer summary |
| 4 | **WBJIT MGNREGA (Head & GP Wise)** | GP-wise, Head-wise & matched Bill-wise ledger (3-sheet Excel export) |
| 5 | **Unspent Allotments (No Expenditure)** | HOA-wise zero-expenditure allotments with derived HOA Type (`WBJIT` / `E-BILLING`) & View Allotments drilldown |
| 6 | **Quarterly TDS / GST Challans** | Quarterly IT, CESS, CGST, SGST, SD & By Transfer vs. Treasury GRN/Challan deposits (`24Q / 26Q / GSTR-7`) |
| 7 | **Allotment Surrender Planning** | **HOA-wise totals** + **`View Allotments (N)`** drilldown modal, % utilization & aging (`30 / 60 / 90+ days`) |
| 8 | **SD Deduction & Surrender Ledger** | **SD only (excludes EMD!)** — `Pending to Surrender`, `By Vendor / Party`, and `All SD Bills` views with full/partial **Release / Surrender** modal & Undo (`sd_releases`) |

### HOA Master (`F7`)
- Searchable master directory with automatic HOA canonicalization/sanitization and guarded add/edit/delete.

### EB-02 Processed Bills Scanner & Treasury Reconciliation (`F8`)
- Multi-PDF batch scanning with cross-file de-duplication, source filtering, and raw text preview (`>_`).
- Compact-stream right-to-left parser using integer paise math and `OnceLock<Regex>` caching.
- Matches existing FY bills by **1–4 digit numeric-only** bill number (ignoring prefixes/suffixes like `PBA/KGR-I`, `PNRDIOSMS`, `/26-27`).
- Auto-classifies missing bills (`PBA`/`PBG` → `BENEFICIARY`, `PNRDIOSMS` → `STANDARD` *GP Staff Salary Bill*, `HRMS` → `STANDARD` *Salary / Arrear / Bonus Bill*, `e-Billing` → `STANDARD` *UNKNOWN*).
- Flags mismatches (`Gross`, `By Transfer`, `HOA`, `Date`) and reconciles Treasury voucher references (`Reference No`, `TR Form`, `Module`, `Token No/Date`, `TV No/Date`, `Cheque No`, `Passed Date`) into SQLite via `POST /api/bills/eb02/reconcile`.

### Settings, Multi-DDO Profiles & Backups (`F9`)
- **Office Profile**: Office Name, Address, Email, DDO Designation, Signature Block Name, **DDO Code** *(required for Smart PDF Auto-Attach)*, Treasury details, Output Directory, Auto-Backup Folder, Custom National Emblem, and live **Typst detection badge**.
- **Multi-DDO / Multi-Office Profiles**: Isolated `.db` office profiles (`profiles.json`) switchable live without reinstalling.
- **Bill Types & Sanction Templates**: Manage built-in/custom bill types and edit Typst `.typ` templates with live preview.
- **Backups & Migration**: Database Only (`.db`), Full Bundle with Allotment PDFs (`.zip`), opt-in **Encrypted Backup (`.wbenc`)** (PBKDF2-HMAC-SHA256 + CTR encrypt-then-MAC), automatic daily backups, pre-migration / pre-update safety snapshots, MS Access import, and guarded Delete All Data.

### Vendors Directory, Payment Ledger & Statutory Threshold Alerts (`F10`)
- Dedicated **Vendors Directory** (`VendorsView.tsx`) with search, column filters, quick chips, multi-layer sorting, Add/Edit/Delete, and Excel / A4 PDF exports.
- **Vendor-Wise Payment Ledger**: Click any vendor to view every active bill paid in the FY (`Bill No`, `Date`, `HOA`, `Gross`, `IT`, `CGST`, `SGST`, `CESS`, `SD`, `Net`, `TV No/Date`) with **Excel & A4 PDF export** for Form 16A / GSTR-7 reconciliation.
- **Automatic Statutory Threshold Alerts**: Flags vendors crossing **Sec 194C IT TDS** (`> ₹30,000` single bill or `> ₹1,00,000` annual) and **GST TDS @ 2%** (`> ₹2,50,000` annual).

### PDF-Grade Excel Exports (1-Page-Wide Printable)
Every single full, filtered, and Audit Pack Excel workbook generated by the app now features:
- Merged title & subtitle, navy `#0F2A44` wrapped headers, and frozen header rows.
- Calibri 9.5pt typography, alternating zebra striping (`#FFFFFF` / `#F8FAFC`), crisp `#CBD5E1` borders, **text wrap**, and **vertical center** alignment.
- **Indian number grouping** (`₹##,##,##0.00` / `##,##,##0.00`) and live `=SUM(...)` totals with double bottom borders (classic accounting underline).
- **AutoFilter** scoped strictly to data rows (never scrambles the Totals row when sorting/filtering in Excel).
- **Content-aware column widths** (prevents `###`, keeps 30-char HOAs & 22-digit FTO IDs unbroken, wraps long comma-separated FTO lists ~2 per line) and **dynamic row heights** (`19–409pt`).
- **Print-Ready A4 Setup**: Auto **Landscape** for wide tables, **Fit to 1 page wide × auto pages tall**, narrow margins, horizontally centered, **header row repeated on every printed page**, print gridlines off (explicit cell borders shown), and `Page X of Y` footer.

### Sanction Order PDFs & Low-Ink Reports
- High-contrast **Typst A4 Sanction Orders** (`sanction_standard.typ`, `sanction_beneficiary.typ`, `sanction_emd.typ`, `sanction_VBGRAMG.typ`) with Govt. of India emblem, Indian number formatting, amount in words, repeating multi-page headers, keep-together signature blocks, and `Page X of Y` footers.
- **EMD Layout (v1.3.1+)**: Fits 18–20 digit GRN numbers and long agency names cleanly with zero column overlap.
- **Low-Ink A4 Report PDFs**: White background, bold headers & totals, wrapped long HOAs/FTOs, repeating headers, and `SM` footer emblem.
- Automatic `typst.exe` detection with built-in browser **Print / Save PDF** HTML fallback.

---

## How to Install, Update, or Run (End Users)

### Option A: Windows Installer & Update Package (Recommended)
1. **Fresh PC Installation**: Download and run **[`WBIFMS_Desktop_Setup_v1.4.14.exe`](https://github.com/madgod87/WBIFMS_DESKTOP_APP/raw/main/releases/WBIFMS_Desktop_Setup_v1.4.14.exe)** (~19.9 MB — bundles `wbifms-desktop.exe` + `typst.exe`, Start Menu & Windows Search entry, optional Desktop shortcut, optional **Start at Windows Startup**, and Taskbar pinning steps).
2. **Updating an Existing Installation**: Download and run **[`WBIFMS_Desktop_Update_v1.4.14.exe`](https://github.com/madgod87/WBIFMS_DESKTOP_APP/raw/main/releases/WBIFMS_Desktop_Update_v1.4.14.exe)** (~5.1 MB). It automatically:
   - Closes the running app,
   - Creates a timestamped safety copy of `wbifms.db` inside `pre_update_backups\`,
   - Replaces only `wbifms-desktop.exe` and refreshes shortcuts/icons,
   - Leaves your database, profiles, and attached PDFs **100% untouched**.
3. **Pinning to Taskbar (Windows 10/11)**: Press the Windows key → type **`WBIFMS`** → right-click **WBIFMS Bill & Allotment Manager** → **Pin to taskbar**.

### Option B: Portable Package (No Installer)
Keep **`wbifms-desktop.exe`**, **`typst.exe`**, `TYPST_LICENSE.txt`, and `TYPST_NOTICE.txt` from [`portable/windows/`](portable/windows/) together in one folder (e.g. `C:\WBIFMS_Desktop\`) and double-click `wbifms-desktop.exe`.

> On first run of an unsigned local binary, Windows Defender SmartScreen may prompt — click **More info → Run anyway**.

---

## Building from Source & Creating Installers (Developers)

### Prerequisites
- **Git**, **Node.js (v20/v22 LTS)**, **Rust (`rustup` + `cargo`)**
- **Windows**: Visual Studio C++ Build Tools + Windows 10/11 SDK (`rc.exe` is used automatically by `server/build.rs` to embed `app_icon.ico` and `VERSIONINFO`)
- **Inno Setup 6** *(optional, for `.exe` installers)*: `winget install --id JRSoftware.InnoSetup`
- **Linux**: `sudo apt install build-essential`

### Build Commands
```powershell
git clone https://github.com/madgod87/WBIFMS_DESKTOP_APP.git
cd WBIFMS_DESKTOP_APP

# 1. Install frontend deps, test & build dist/ FIRST (rust-embed embeds ../dist at compile time!)
npm install
npm test
npm run build

# 2. Build standalone release executable
cargo build --release --bin wbifms-desktop --manifest-path server\Cargo.toml
```

### Build Windows Setup + Lightweight Update Package
```powershell
powershell -ExecutionPolicy Bypass -File .\installer\build_installer.ps1
```
Outputs are written inside `installer\output\` (ignored by Git):
- `WBIFMS_Desktop_Setup_v1.4.7.exe` (~19.83 MB, full setup with `typst.exe`)
- `WBIFMS_Desktop_Update_v1.4.7.exe` (~5.04 MB, lightweight app-only update)

### Development Mode (Hot Reload)
- Terminal 1: `cd server; cargo run`
- Terminal 2: `npm run dev` (`http://localhost:1420` proxies `/api` to `127.0.0.1:18475`)

---

## Step-by-Step Workflow Guide for Office Staff

1. **Settings & Backup (`F9`)**: Enter Office Name, Address, Treasury details, **DDO Code** *(required for Smart PDF Auto-Attach)*, and choose an **Auto-Backup Folder** (e.g. `D:\WBIFMS_Backups`).
2. **Financial Year (Sidebar)**: Defaults to the current Indian FY (`April–March`). Add, edit, or delete unused FYs; hide/show the sidebar with **`Ctrl+B`**.
3. **Import Allotments (`F3`)**: Upload `ddoWiseAllotment.pdf` or WBJIT Excel. For `E-BILLING` orders, click **Auto-Attach PDFs / ZIP**, pick multiple PDFs (or a folder/ZIP), verify matches or review **New Entry** cards for unmatched same-DDO PDFs, and commit.
4. **Maintain Vendors (`F10`)**: Keep recurring contractor/supplier PAN, GSTIN, and bank details centralized for autocomplete, Payment Ledgers, and Sec 194C / GST TDS threshold monitoring.
5. **Enter Bills (`F4`)**: Select bill type (`Standard`, `PBA`, `EMD`, `WBJIT`, `VB-G RAM-G`, or custom). Paste straight from Excel; duplicate GRN / Challan / FTO guards warn automatically; add `+1/+5/+10/+50/+100` rows; enable optional multi-row **By Transfer** when needed; save & print Sanction Order PDF.
6. **Manage Register (`F5`) & Reconcile (`F8`)**: Use **multi-select Bill Types**, FTO token search, custom export columns, manual Treasury entry, **Reject / Restore**, Clone Bill, **File Movement ZIP**, and monthly **EB-02 PDF reconciliation**.
7. **Reports & Aging Follow-Up (`F6`)**: Track **VB-G RAM-G Submitted & File Prep Pending (> 3 days, adjustable)**, **SD Deduction & Surrender Ledger**, **Allotment Surrender Planning (HOA-wise)**, **Quarterly Challans**, **No-Expenditure HOAs**, and download **1-page-wide printable Excel & A4 PDF** reports.

---

## Data Storage, Schema Migrations, Audit Logging & Security

- **Database Path**:
  - **Windows**: `%LOCALAPPDATA%\gov.wb\wbifms-desktop\data\wbifms.db`
  - **Linux**: `~/.local/share/wbifms-desktop/wbifms.db`
- **Rotating Log File**: `%LOCALAPPDATA%\gov.wb\wbifms-desktop\logs\app.log` (plus native Win32 `MessageBoxW` dialog on fatal startup errors).
- **Single-Instance Lock**: Prevents duplicate servers/tray icons (`wbifms-server.lock`); double-clicking again opens the existing browser tab.
- **WAL Read-Only Pool**: Dedicated read-only SQLite connection (`read_db`) keeps dashboards fast during writes and safely closes/reopens on DB restore or profile switch.
- **Versioned Migrations (`PRAGMA user_version = 7`)**: Transactional additive migrations with automatic pre-migration `.db` backups inside `pre_migration_backups\`:
  - `v2`: Treasury columns on `bills`
  - `v3`: `bill_by_transfers` multi-row destination tracking
  - `v4`: `deduction_challans` & `vendors`
  - `v5`: `attention_resolutions` (Duplicate / FY Mismatch resolutions)
  - `v6`: `allotment_audit_history` & `bills.is_rejected / rejected_reason / rejected_at`
  - `v7`: `sd_releases` (explicit SD surrender/release ledger separate from EMD)
- **Audit Invariants**:
  - `bill_audit_history` strictly stores full serialized `BillDetail` JSON snapshots (create/edit/delete/`TREASURY_UPDATED`).
  - `allotment_audit_history` logs `MANUAL_UPSERT`, `UPDATED`, `PDF_ATTACHED`, and `PDF_DELETED`.
  - `audit_events` logs action-level metadata events (`BILL_REJECTED`, `BILL_RESTORED_FROM_REJECTED`, `SD_RELEASED`, `SD_RELEASE_DELETED`).
- **Localhost Origin Guard**: Binds strictly to `127.0.0.1`, blocks untrusted `Host` headers and cross-site mutations, and scopes large body limits (`256 MB`) strictly to backup/PDF upload endpoints.

---

## Keyboard Shortcuts

| Key | Action / Screen |
| --- | --- |
| `F1` | Executive Dashboard & Needs Attention Queue |
| `F2` | Closing Balance & HOA Drilldown |
| `F3` | Allotment Importer & Register |
| `F4` | New Bill Entry |
| `F5` | Bills Register |
| `F6` | Reports Center |
| `F7` | HOA Master |
| `F8` | EB-02 Processed Bills Scanner & Reconciliation |
| `F9` | Settings, Multi-DDO Profiles & Backup |
| `F10` | Vendors Directory & Payment Ledger |
| `Ctrl+K` | Global Quick Search / Command Palette |
| `Ctrl+B` | Hide / Show Side Menu Bar |
| `Alt+B` | Add Beneficiary Row (Bill Entry) |
| `Alt+A` | Split Allotment Charge (Bill Entry) |

---

## Architecture & Repository Layout

```text
WBIFMS_DESKTOP_APP/
├── server/                     # Rust backend (axum 0.8 + tokio + rusqlite 0.32 WAL)
│   ├── build.rs                # Generates bundled_emblem.rs & embeds Windows icon/VERSIONINFO
│   ├── icons/                  # Multi-res app_icon.ico, 32x32.png (tray), 128x128.png, .rc
│   └── src/
│       ├── api.rs              # HTTP router, origin guard, per-route body limits
│       ├── db.rs               # Core SQLite CRUD, reports, attention queue, audit history
│       ├── accounting.rs       # Rejected bills, duplicate guards, SD ledger, vendor ledger & audit
│       ├── migrations.rs       # Versioned PRAGMA user_version (v7) runner + backups
│       ├── allotment_pdf_matcher.rs  # Multi-PDF/ZIP/folder matcher + new-entry field extraction
│       ├── eb02_parser.rs      # Multi-PDF EB-02 parser & Treasury field extractor
│       ├── excel_export.rs     # Unified PDF-grade .xlsx generator (all 8 exports, 1-page-wide print)
│       ├── bill_excel.rs       # Batch bill & WBJIT allotment Excel parser/templates
│       ├── sanction_pdf.rs     # Typst Sanction Order compiler + template resolution
│       ├── report_pdf.rs       # Low-ink A4 Typst report PDF generator
│       ├── zip_bundle.rs       # STORE + DEFLATE ZIP reader/writer
│       ├── audit_pack.rs       # FY Audit Pack (.zip + SHA-256 manifest)
│       ├── file_movement.rs    # Per-bill Sanction + Allotment PDF ZIP bundler
│       ├── challans.rs         # Quarterly statutory deduction & challan tracker
│       ├── vendors.rs          # Vendor / Payee Master CRUD
│       ├── profiles.rs         # Multi-DDO office profile switcher
│       ├── encrypted_backup.rs # Opt-in .wbenc PBKDF2-HMAC-SHA256 encrypted backups
│       ├── logging.rs          # Rotating file logger + Win32 MessageBoxW
│       ├── single_instance.rs  # PID/port lockfile preventing duplicate tray instances
│       └── tray.rs             # Native Win32 / Linux ksni system tray integration
├── src/                        # React 18 + TypeScript 5.7 + Vite 6 + Tailwind CSS 3.4
│   ├── components/
│   │   ├── OverviewDashboardView.tsx      # F1 Dashboard & Needs Attention Queue
│   │   ├── DashboardView.tsx              # F2 Closing Balance & HOA Drilldown
│   │   ├── AllotmentImportView.tsx        # F3 Responsive Allotment Register & Importer
│   │   ├── AllotmentPdfAutoAttachModal.tsx# Multi-PDF / ZIP / Folder Smart Auto-Attach + New Entry
│   │   ├── AllotmentAuditHistoryModal.tsx # Allotment Audit Log Viewer
│   │   ├── BillEntryView.tsx              # F4 Bill Entry & Batch Excel Import
│   │   ├── BeneficiarySpreadsheetGrid.tsx # Excel copy/paste grid (EMD / PBA / Standard)
│   │   ├── FtoSpreadsheetGrid.tsx         # Excel copy/paste grid (VB-G RAM-G / WBJIT FTOs)
│   │   ├── BillsRegisterView.tsx          # F5 Register, Multi-Select Types & Rejected Bills
│   │   ├── ReportsView.tsx                # F6 Lazy-Loaded Reports Center (11 reports)
│   │   ├── VbgramgPendingAgingReport.tsx  # Submitted & File Prep Pending Aging Report
│   │   ├── SdLedgerReport.tsx             # Dedicated SD Deduction & Surrender Ledger
│   │   ├── SurrenderPlanningReport.tsx    # HOA-Wise Allotment Surrender Planning
│   │   ├── HoaNoExpenditureReport.tsx     # Unspent Allotments (No Expenditure)
│   │   ├── ChallanTrackerReport.tsx       # Quarterly TDS / GST / CESS / SD Challans
│   │   ├── VbgramgGpReports.tsx           # GP Allotment/Exp & Status Trackers
│   │   ├── VendorsView.tsx                # F10 Vendors Directory, Payment Ledger & TDS Alerts
│   │   ├── Eb02ScannerView.tsx            # F8 Multi-PDF EB-02 Scanner & Reconciliation
│   │   └── SettingsView.tsx               # F9 Settings, Multi-DDO Profiles & Backups
│   └── utils/
│       └── duplicateGuard.ts              # Shared GRN / Challan / FTO duplicate warning helper
├── templates/                  # Embedded Typst A4 sanction templates & emblems
├── installer/                  # Inno Setup 6 scripts (wbifms_setup.iss, wbifms_update.iss)
├── portable/windows/           # Prebuilt wbifms-desktop.exe + typst.exe
├── scripts/                    # Parity test fixtures & archived legacy scripts
└── .github/workflows/ci.yml    # Automated npm test/build + cargo test CI
```

---

## REST API Highlights

| Endpoint | Purpose |
| --- | --- |
| `POST /api/bills/check-duplicates` | Check GRN, Challan No, or FTO No against active (non-rejected) bills |
| `POST /api/bills/{id}/reject` / `POST /api/bills/{id}/restore` | Move bill to Rejected Bills DB or restore back to Active |
| `GET /api/bills/rejected?fy=...` | List rejected bills with reason & timestamp |
| `PUT /api/bills/{id}/treasury` | Save manual Treasury / EB-02 voucher details (logs `TREASURY_UPDATED`) |
| `POST /api/bills/eb02/reconcile` | Reconcile parsed EB-02 PDF rows against existing bills |
| `GET /api/reports/sd-ledger?fy=...` | Dedicated SD Held vs. Surrendered ledger (excludes EMD) |
| `POST /api/sd-releases` / `DELETE /api/sd-releases/{id}` | Record or undo full/partial SD release / surrender |
| `GET /api/vendors/{id}/ledger?fy=...` | Vendor-wise payment ledger with Sec 194C & GST TDS alerts |
| `GET /api/allotments/audit-history?allotment_key=...` | Allotment audit log events |
| `POST /api/export/report-excel` / `POST /api/export/report-pdf` | PDF-grade 1-page-wide `.xlsx` & low-ink A4 `.pdf` exports |

---

## Testing & CI

Shared Rust/TypeScript parity cases for HOA canonicalization (`sanitize_hoa`) and `rupees_to_words` live in [`scripts/parity_fixtures.json`](scripts/parity_fixtures.json). Automated CI runs via [`.github/workflows/ci.yml`](.github/workflows/ci.yml).

```powershell
# Frontend unit tests (Vitest — 5 files, 18 tests) + TypeScript & Vite production build
npm test
npm run build

# Backend Rust unit tests & Axum HTTP integration tests (42 tests)
cargo test --manifest-path server\Cargo.toml

# Optional real-PDF test directories (env vars avoid hardcoded local paths)
$env:WBIFMS_EB02_TEST_DIR = "C:\path\to\eb02_pdfs"
$env:WBIFMS_ALLOTMENT_PDF_TEST_DIR = "C:\path\to\allotment_pdfs"
cargo test --manifest-path server\Cargo.toml
```

---

## Author & Support

- **Created by**: `madgod87`
- **GitHub Profile**: https://github.com/madgod87
- **Repository**: https://github.com/madgod87/WBIFMS_DESKTOP_APP
- **WhatsApp**: `+91 7908181474`
- **Facebook**: https://www.facebook.com/
