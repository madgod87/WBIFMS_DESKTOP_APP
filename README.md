# WBIFMS Bill & Allotment Manager (`wbifms-desktop`) — v1.3.1

Cross-platform (**Windows & Linux**), offline-first desktop application for West Bengal IFMS (`ddoWiseAllotment.pdf` / WBJIT Excel) allotment tracking, Head of Account (HOA) closing balances, Standard / Beneficiary (PBA) / EMD Refund / WBJIT / VB-G RAM-G / custom bill entry, Treasury EB-02 reconciliation, A4 Sanction Order PDF generation, statutory challan tracking, and styled Excel/PDF reporting.

> Built with **Rust (`axum` + `tokio` + `rusqlite`)** and **React + TypeScript + Tailwind CSS**, compiled into a single standalone executable (`wbifms-desktop.exe` on Windows, `wbifms-desktop` on Linux) with the entire web UI, custom app icon, Typst templates, and built-in Govt. of India emblem embedded directly inside the binary.

---

## Table of Contents
1. [What's New in v1.2 – v1.3.1](#whats-new-in-v12--v131)
2. [Key Features](#key-features)
   - [Executive Dashboard & Needs Attention Queue (`F1`)](#executive-dashboard--needs-attention-queue-f1)
   - [Closing Balance & HOA Drilldown (`F2`)](#closing-balance--hoa-drilldown-f2)
   - [Allotment Importer, Types & Smart PDF Auto-Attach (`F3`)](#allotment-importer-types--smart-pdf-auto-attach-f3)
   - [Bill Entry, Excel Copy/Paste Grids & WBJIT FTOs (`F4`)](#bill-entry-excel-copypaste-grids--wbjit-ftos-f4)
   - [Bills Register, Custom Columns, Treasury Entry & Audit History (`F5`)](#bills-register-custom-columns-treasury-entry--audit-history-f5)
   - [Reports Center & Statutory / Audit Exports (`F6`)](#reports-center--statutory--audit-exports-f6)
   - [HOA Master (`F7`)](#hoa-master-f7)
   - [EB-02 Processed Bills Scanner & Treasury Reconciliation (`F8`)](#eb-02-processed-bills-scanner--treasury-reconciliation-f8)
   - [Settings, Vendors, Multi-DDO Profiles & Backups (`F9`)](#settings-vendors-multi-ddo-profiles--backups-f9)
   - [Sanction Order PDFs & Low-Ink Reports](#sanction-order-pdfs--low-ink-reports)
3. [How to Install, Update, or Run (End Users)](#how-to-install-update-or-run-end-users)
4. [Building from Source & Creating Installers (Developers)](#building-from-source--creating-installers-developers)
5. [Step-by-Step Guide for New Users](#step-by-step-guide-for-new-users)
6. [Data Storage, Migrations, Security & Reliability](#data-storage-migrations-security--reliability)
7. [Keyboard Shortcuts](#keyboard-shortcuts)
8. [Architecture & Repository Layout](#architecture--repository-layout)
9. [Testing & CI](#testing--ci)
10. [Author & Support](#author--support)

---

## What's New in v1.2 – v1.3.1

- **v1.3.1**: Fixed **EMD Sanction Order PDF** column widths (`sanction_emd.typ` & HTML fallback preview) so 18–20 digit GRN numbers never overlap the `AMOUNT` column.
- **v1.3.0**:
  - Excluded **`WBJIT`** allotments from the **Allotments Without Order PDF** Needs Attention queue (WBJIT orders have no PDFs).
  - Added **Manual Treasury / EB-02 Entry** (`Reference No`, `TR Form No`, `Treasury Module`, `Token No/Date`, `TV No/Date`, `Cheque No`, `Passed Date`, `Mark as Passed`) directly inside Bill Edit and via a one-click **Enter Treasury** button on pending bills.
  - Added **Duplicate / Not Duplicate** and **Mark Resolved** workflow actions persisted in SQLite (`attention_resolutions`, schema `v5`).
  - Added **Hideable / Stayable Side Menu Bar** (`Ctrl+B`, persisted across sessions).
  - Upgraded **EMD** (default **10 rows**), **PBA** (default **100 rows**), and **Standard** (default **1 row**) grids to full **Excel copy/paste** spreadsheets (`BeneficiarySpreadsheetGrid.tsx`) with **`+1 / +5 / +10 / +50 / +100`** row-addition buttons and **Copy Excel** TSV export.
  - Added **`+1 / +5 / +10 / +50 / +100`** row-addition buttons and **Copy Excel** to **`FtoSpreadsheetGrid.tsx`** (VB-G RAM-G & WBJIT).
  - Enabled **FTO Number, FTO Amount & FTO-Wise / Bill-Wise Deductions** on **WBJIT** bills (just like VB-G RAM-G Materials Bill).
- **v1.2.0**:
  - Embedded custom **WBIFMS app logo** across `wbifms-desktop.exe`, Windows shortcuts, system tray (with fixed 1-bpp alpha mask), browser favicon, and sidebar header.
  - Full **Windows Integration** in both Setup & Update installers: Start Menu & Windows Search shortcut (`AppUserModelID` + `App Paths` registry), optional Desktop shortcut, optional **Start at Windows Startup**, and Taskbar pinning guidance.
- **v1.1.0** (Major Platform Upgrade):
  - New **Executive Dashboard (`F1`)**; moved Closing Balance to **`F2`** and remapped **`F1–F9`**.
  - **Global Command Palette (`Ctrl+K`)** with deep links straight to individual Bills, Allotments, and HOAs.
  - **Smart Allotment PDF Folder / ZIP Auto-Attach** (enforces mandatory DDO code + canonical HOA + exact amount in paise + ±2 day date tolerance, supporting DEFLATE & STORE ZIPs).
  - **Full EB-02 Treasury Reconciliation** (extracts TV No/Date, Token No/Date, Cheque No, Reference No; flags Gross/BT/HOA/Date mismatches).
  - **Multi-Row By Transfer** with optional `Transfer To` destination per row.
  - **Bill Register Customize Columns** for Excel & PDF (All & Filtered).
  - **Quarterly TDS/GST/CESS/SD/By-Transfer Challan Tracker**, **Allotment Surrender Planning Report**, **Vendor / Payee Master** (Add/Edit/Delete + autocomplete), **Multi-DDO Office Profiles**, **File Movement ZIP Bundle**, **FY Audit Pack ZIP (SHA-256 manifest)**, **Encrypted `.wbenc` Backups**, **Draft Auto-Save (`localStorage`)**, **Clone Bill**, **Versioned Migrations (`PRAGMA user_version`)**, **Read-Only SQLite WAL Connection**, **Rotating File Logger**, **Single-Instance Lock**, **ErrorBoundary**, **Route Code Splitting**, and **GitHub Actions CI**.

---

## Key Features

### Executive Dashboard & Needs Attention Queue (`F1`)
- **KPI Overview**: Live cards for Net Allotted, Total Expenditure, Closing Balance, and Utilization % across the selected Financial Year (or `All Financial Years`).
- **First-Run Onboarding Checklist**: Guides new offices through setting Office Name & DDO Code, importing allotments, entering/scanning the first bill, and configuring backups.
- **Needs Attention Action Queue (10 Live Drilldown Cards)**:
  Clicking any card opens the **exact matching filtered rows** (not the whole register!):
  1. PBA Bills Missing Beneficiaries
  2. Bills with Blank / `UNKNOWN` Purpose
  3. Bills Not Linked to Allotment
  4. Allotments Without Order PDF *(automatically excludes `WBJIT` allotments)*
  5. Bills Pending EB-02 Reconciliation *(includes quick **Enter Treasury** button)*
  6. Possible Duplicate Bills *(same HOA + Date + Gross across bill numbers — mark **Duplicate** or **Not Duplicate** to resolve!)*
  7. FY vs Bill Date Mismatches *(mark **Resolved** to dismiss once verified!)*
  8. Unspent Allotments **> 90 Days**
  9. Unspent Allotments **61–90 Days**
  10. Unspent Allotments **31–60 Days**
- **Monthly Trend Chart & Top Unspent HOAs**: Side-by-side Allotted vs. Billed bars and top unspent HOA progress bars.
- **One-Click FY Audit Pack (`.zip`)**: Generates a complete inspection archive containing Closing Balance, Allotment Register, Bills Register, Deductions Summary, No-Expenditure HOAs, audit history CSV, and a SHA-256 `manifest.json`.
- **Global Quick Search (`Ctrl+K`)**: Instant search across Bill No, FTO No, Reference No, Beneficiary/Payee, Memo No, Allotment ID, and HOA — clicking a result opens that exact bill modal, allotment editor, or HOA balance row.

### Closing Balance & HOA Drilldown (`F2`)
- Real-time SQLite closing balance (`Net Allotted − Expenditure = Closing Balance`) per Head of Account.
- Expandable **Allotments / Bills** drilldown panel with **View Bills**, filtering, multi-layer sorting, pagination, and full/filtered **Export Excel (.xlsx)** and **Export PDF (A4)**.
- Conditional VB-G RAM-G columns (`Subtype`, `GP Name`, `FTO No(s)`, `Bill Status`, `File Prep`) automatically hide when no VB-G RAM-G bill exists in the HOA's bill list.

### Allotment Importer, Types & Smart PDF Auto-Attach (`F3`)
- **PDF & Excel Import**: Parses official `ddoWiseAllotment.pdf` and WBJIT `AllotmentList.xlsx` / `.xls` / `.csv` files; auto-normalizes split HOAs and `DD/MM/YYYY` dates.
- **Insert-Only Daily Uploads**: Daily re-uploads add only new sanctions without overwriting manually edited amounts or remarks.
- **Allotment Types (`WBJIT` & `E-BILLING`)**: Select `WBJIT` or `E-BILLING` during import, manual entry, or editing (no hardcoded ID prefix rules). Supported across filters, sorting, Excel, and A4 PDF exports.
- **Smart PDF Folder / ZIP Auto-Attach**:
  - Drop a **whole folder** of downloaded allotment PDFs or a **single `.zip` archive** (supports both DEFLATE and STORE compression) to link dozens of PDFs in seconds.
  - Strict verification rules before matching: **mandatory DDO Code match** (against `Settings → DDO Code`), **canonical HOA match**, **exact amount match (integer paise)**, and **date tolerance within ±2 calendar days**.
  - Row-level manual **Attach / Replace / View / Print / Download / Delete PDF** controls remain available on every allotment.
- **Editable Allotments & Exports**: Live projected Remaining Balance warning on edits; full and filtered **Excel (`.xlsx`)** and **low-ink A4 PDF (`.pdf`)** Allotment Register exports.

### Bill Entry, Excel Copy/Paste Grids & WBJIT FTOs (`F4`)
- **5 Built-In Bill Types + Custom Bill Types**:
  - `STANDARD` (**Standard**)
  - `BENEFICIARY` (**Beneficiary (PBA)**)
  - `EMD` (**EMD Refund**)
  - `WBJIT_BILLS` (**WBJIT**)
  - `MGNREGA` (**VB-G RAM-G**)
  - Create additional custom bill types in **Settings → Bill Types & Sanction Templates** with custom Typst templates.
- **Excel Copy/Paste-Friendly Spreadsheet Grids** (all bill types!):
  - **EMD (`Agencies / Challan Details`)**: **10 rows by default** (`Agency Name`, `GRN No.`, `Challan No.`, `Challan Date`, `Amount`).
  - **PBA (`Description / Payees`)**: **100 rows by default** (supports 2-col `Description \t Amount` or 3-col `ID \t Name \t Amount` auto-formatted as `PBA BENEFICIARY ID- ... NAME- ...`).
  - **Standard (`Description / Payees`)**: **1 row by default**.
  - **VB-G RAM-G & WBJIT (`FTO Spreadsheet Grid`)**: **10 rows by default** with FTO Number, Gross Amount, and optional FTO-wise deductions (`IT`, `CESS`, `CGST`, `SGST`, `SD`, Net).
  - Every grid supports **multi-row/multi-column Paste from Excel**, **Copy Excel** (TSV to clipboard), vendor autocomplete (`<datalist>`), and **`+1 / +5 / +10 / +50 / +100` row-addition buttons**.
- **WBJIT FTO Tracking & Deductions**: Full **FTO Wise / Total Bill Wise** deduction mode on WBJIT bills during both entry and editing, matching VB-G RAM-G Materials Bill.
- **Dedicated VB-G RAM-G Bill Entry (`MGNREGA`)**: Subtypes (`Wage Bill`, `SSK Bill`, `Skilled Labour Bill`, `Materials Bill`, `Admin Bill`), GP selector, auto-purpose/description, Wage Bill zero-deduction guard, and **Sync VB-G RAM-G FTO Excel (`BILL DATA`)**.
- **Multi-Row By Transfer (Optional)**: Toggleable **Enable By Transfer (Optional)** section (default OFF) supporting **multiple By Transfer entries per bill**, each with `Amount` and optional `Transfer To / Where` destination (stored in `bill_by_transfers`).
- **Draft Auto-Save (`localStorage`)**: Protects in-progress Bill Entry forms from accidental refreshes or power cuts.
- **Bulk Excel Upload & Ready-Made Templates**: Download `.xlsx` templates directly from `F4` with optional `PURPOSE`, `ALLOTMENT ID`, statutory deductions, and formula-driven `NET AMOUNT`.

### Bills Register, Custom Columns, Treasury Entry & Audit History (`F5`)
- **Custom Export Columns**: Click **Customize Columns** to pick exact columns (including Treasury columns and `By Transfer Details`) for **Excel** and **A4 PDF** exports — works for both **All** and **Filtered** rows.
- **Manual Treasury / EB-02 Entry**: Edit `Reference No`, `TR Form No`, `Treasury Module`, `Token No/Date`, `TV No/Date`, `Cheque No`, `Passed Date`, and `Mark as Passed` directly inside **Bill Edit Modal** (with a dedicated **Save Treasury Only** button) or via the inline **Enter Treasury** button in the pending queue.
- **Duplicate & FY Mismatch Resolution**: Resolve items directly from queue rows with **Duplicate / Not Duplicate** or **Mark Resolved** buttons.
- **Clone Bill**: One-click **Copy** button clones recurring monthly bills (auto-incrementing trailing digits in the Bill No).
- **FTO Search, Bulk Actions & File Movement ZIP**:
  - Multi-token FTO search & marking (`+ Mark & Next FTO` / `Mark Shown`).
  - Dual status filters (**Bill Status**: `Prepared` / `Submitted` / `Passed`; **File Prep**: `Pending` / `Send Today` / `Done`) for VB-G RAM-G and WBJIT bills.
  - Bulk **Print Selected**, **Combined Batch Sanction PDF**, **File Movement ZIP** (each bill's Sanction Order PDF + its linked Allotment Order PDFs), **Change Type**, **Link Allotment**, **Status Updates**, and **VB-G RAM-G Excel (`BILL DATA`)**.
- **Full Audit History & Atomic Delete**: Before/after JSON snapshots + OS username logged in `bill_audit_history` with **Undo / Restore**. Deleting a bill automatically releases linked allotment balances.

### Reports Center & Statutory / Audit Exports (`F6`)
Lazy-loaded cards (nothing runs until clicked) with **Open in New Tab** support (`?tab=reports&fy=...&report=...`), filtering, multi-layer sorting, and full/filtered **Excel + A4 PDF** exports:
1. **Allotment Received — No Expenditure HOAs** (with derived **HOA Type**: `WBJIT`, `E-BILLING`, or `WBJIT + E-BILLING`, and View Allotments drilldown)
2. **Quarterly Statutory Deduction & Challan Reconciliation** (tracks IT, CESS, CGST, SGST, SD, By Transfer by Quarter with GRN/Challan deposit entries in `deduction_challans`)
3. **Allotment Surrender & Expiry Planning** (highlights unspent balances, % utilized, and aging for Jan–Mar surrender reviews)
4. **VB-G RAM-G GP Allotment & Expenditure (`OTHERS / SC / ST`)** (strictly scoped to `MGNREGA` & `-2505-` HOAs)
5. **VB-G RAM-G GP FTO & Bill Status Tracker** (customizable columns + Bills/FTO drilldown modals)
6. **EMD Released Beneficiaries** (GRN, Challan No, Challan Date)
7. **PBA Beneficiaries**
8. **Bill-Wise Deductions** (including By Transfer details)
9. **WBJIT MGNREGA** (GP-wise, Head-wise, Bill-wise)

### HOA Master (`F7`)
- Searchable master directory with automatic HOA canonicalization/sanitization and quick add/edit/delete (protected against deleting HOAs in use).

### EB-02 Processed Bills Scanner & Treasury Reconciliation (`F8`)
- **Multi-PDF Batch Scanning**: Drop one or multiple WBIFMS Treasury `EB-02` PDFs together with cross-file de-duplication, source filtering, and raw text preview (`>_`).
- **Exact Compact-Stream Parser**: Decodes `pdf-extract`'s right-to-left compact stream using integer paise math and caches compiled regexes via `OnceLock<Regex>`.
- **Auto-Classification & Reconciliation**:
  - Matches existing FY bills by **1–4 digit numeric-only** bill number (ignoring prefixes/suffixes like `PBA/KGR-I`, `PNRDIOSMS`, `/26-27`).
  - Classifies missing bills: `PBA`/`PBG` → `BENEFICIARY` (without beneficiary rows for follow-up), `PNRDIOSMS` → `STANDARD` (*GP Staff Salary Bill*), `HRMS` → `STANDARD` (*Salary / Arrear / Bonus Bill*), `e-Billing` → `STANDARD` (*UNKNOWN*).
  - **Flags mismatches** on already-entered bills (`Gross`, `By Transfer`, `HOA`, `Date`) and **reconciles Treasury fields** (`Reference No`, `TR Form No`, `Module`, `Token No/Date`, `TV No/Date`, `Cheque No`, `Passed Date`) into SQLite via `POST /api/bills/eb02/reconcile`.

### Settings, Vendors, Multi-DDO Profiles & Backups (`F9`)
- **Office Profile**: Office Name, Address, Email, DDO Designation, Signature Block Name, **DDO Code** *(used by Smart PDF Auto-Attach)*, Treasury Name & Address, Output Base Directory, Auto-Backup Folder, Custom National Emblem, and live **Typst detection badge**.
- **Vendor / Payee Master**: Add, **edit**, and delete recurring vendors (Name, GSTIN, PAN, Bank Account, IFSC, Phone, Notes) powering autocomplete in Bill Entry.
- **Multi-DDO / Multi-Office Profiles**: Create and switch between isolated `.db` office profiles (`profiles.json`) live — handy for clerks managing Block + Panchayat Samiti / Scheme accounts.
- **Bill Types & Sanction Templates**: Manage active/custom bill types and edit Typst `.typ` templates with live preview.
- **Backups & Migration**:
  - **Database Only (`.db`)**
  - **Full Bundle with Allotment PDFs (`.zip`)**
  - **Encrypted Backup (`.wbenc`)** — opt-in password-protected PBKDF2-HMAC-SHA256 + CTR encrypt-then-MAC archive
  - Automatic daily backups, pre-restore / pre-migration / pre-update safety snapshots, MS Access (`.accdb` / `.mdb` / CSV) import, and guarded **Delete All Data**.

### Sanction Order PDFs & Low-Ink Reports
- High-contrast **Typst A4 Sanction Orders** (`templates/sanction_standard.typ`, `sanction_beneficiary.typ`, `sanction_emd.typ`, `sanction_VBGRAMG.typ`) with Govt. of India emblem, Indian number formatting, amount in words, repeating multi-page headers, full cell borders, keep-together signature blocks, and `Page X of Y` footers.
- **Updated EMD Layout (v1.3.1)**: Cleanly fits 18–20 digit GRN numbers and long agency names with zero column overlap (`13mm` margins; `SL. NO 34pt`, `CHALLAN NO 66pt`, `CHALLAN DATE 66pt`, `GRN NUMBER 118pt`, `AMOUNT 74pt`).
- **Low-Ink A4 Report PDFs**: White background, bold headers & totals, cell wrapping for long HOAs/FTOs, repeating headers, and `SM` footer emblem.
- Automatic `typst.exe` detection with built-in browser **Print / Save PDF** HTML fallback if Typst is unavailable.

---

## How to Install, Update, or Run (End Users)

### Option A: Windows Installer & Update Package (Recommended)
1. **Fresh PC Installation**: Run **`WBIFMS_Desktop_Setup_v1.3.1.exe`** (bundles `wbifms-desktop.exe` + `typst.exe`, creates Start Menu / Windows Search entry, optional Desktop shortcut, optional **Start at Windows Startup**, and Taskbar pinning steps).
2. **Updating an Existing Installation**: Run **`WBIFMS_Desktop_Update_v1.3.1.exe`** (~5 MB). It automatically:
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
- **Linux**: `sudo apt install build-essential` (no GTK/WebKit dev libraries required)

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
- `WBIFMS_Desktop_Setup_v<version>.exe` (~19.8 MB, full setup with `typst.exe`)
- `WBIFMS_Desktop_Update_v<version>.exe` (~5.0 MB, lightweight app-only update)

### Development Mode (Hot Reload)
- Terminal 1: `cd server; cargo run`
- Terminal 2: `npm run dev` (`http://localhost:1420` proxies `/api` to `127.0.0.1:18475`)

---

## Step-by-Step Guide for New Users

1. **Settings & Backup (`F9`)**: Enter your Office Name, Address, Treasury details, **DDO Code** (required for Smart PDF Auto-Attach), and pick an **Auto-Backup Folder** (e.g. `D:\WBIFMS_Backups`).
2. **Financial Year (Sidebar)**: Defaults to the current Indian FY (`April–March`). Use **`+ New FY`**, edit, or delete unused FYs. Toggle the sidebar anytime with **`Ctrl+B`**.
3. **Import Allotments (`F3`)**: Upload `ddoWiseAllotment.pdf` or WBJIT Excel (`WBJIT` / `E-BILLING`). For `E-BILLING` orders, use **Smart PDF Auto-Attach** with your downloaded PDF folder or `.zip`.
4. **Enter Bills (`F4`)**: Pick a bill type (`Standard`, `PBA`, `EMD`, `WBJIT`, `VB-G RAM-G`, or custom). Paste straight from Excel into any grid; add `+1 / +5 / +10 / +50 / +100` rows as needed; enable optional **By Transfer** rows when required; save & generate Sanction Order PDF.
5. **Reconcile & Manage (`F5` & `F8`)**: Drop monthly Treasury `EB-02` PDFs in **`F8`** to add missing bills and sync TV/Token/Cheque numbers. In **`F5`**, customize Excel/PDF export columns, enter Treasury details manually, clone recurring bills, export **File Movement ZIPs**, and resolve **Duplicate / FY Mismatch** flags from **`F1`**.
6. **Reports & Audit (`F6` & `F1`)**: Review No-Expenditure HOAs, Quarterly Challans, Surrender Planning, GP trackers, and download the **FY Audit Pack (`.zip`)** before inspections.

---

## Data Storage, Migrations, Security & Reliability

- **Database Path**:
  - **Windows**: `%LOCALAPPDATA%\gov.wb\wbifms-desktop\data\wbifms.db`
  - **Linux**: `~/.local/share/wbifms-desktop/wbifms.db`
- **Rotating Log File**: `%LOCALAPPDATA%\gov.wb\wbifms-desktop\logs\app.log` (plus native Win32 `MessageBoxW` dialog on fatal startup errors).
- **Single-Instance Lock**: Prevents duplicate servers/tray icons (`wbifms-server.lock`); launching a second time opens the existing browser tab.
- **WAL Read-Only Pool**: Dedicated read-only SQLite connection (`read_db`) keeps dashboard queries snappy alongside writes, and safely closes/reopens on DB restore or profile switch.
- **Versioned Migrations (`PRAGMA user_version = 5`)**: Runs additive transactional migrations (`deduction_challans`, `vendors`, `attention_resolutions`, Treasury columns, `bill_by_transfers`) with automatic pre-migration `.db` backups inside `pre_migration_backups\`.
- **Localhost Origin Guard**: Binds strictly to `127.0.0.1`, blocks untrusted `Host` headers and cross-site mutations, and scopes large body limits (`256 MB`) exclusively to backup/PDF upload endpoints.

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
| `F9` | Settings, Vendors, Profiles & Backup |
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
│       ├── migrations.rs       # Versioned PRAGMA user_version (v5) runner + backups
│       ├── allotment_pdf_matcher.rs  # Smart folder/ZIP matcher (DDO + HOA + exact paise + ±2d)
│       ├── eb02_parser.rs      # Multi-PDF EB-02 parser & Treasury field extractor
│       ├── sanction_pdf.rs     # Typst Sanction Order compiler + template resolution
│       ├── report_pdf.rs       # Low-ink A4 Typst report PDF generator
│       ├── excel_export.rs     # Styled .xlsx exports (incl. dynamic Treasury/BT/VB-G RAM-G cols)
│       ├── bill_excel.rs       # Batch bill & WBJIT allotment Excel parser/templates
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
│   └── components/             # Lazy-loaded views, spreadsheets, modals & ErrorBoundary
├── templates/                  # Embedded Typst A4 sanction templates & emblems
├── installer/                  # Inno Setup 6 scripts (wbifms_setup.iss, wbifms_update.iss)
├── portable/windows/           # Prebuilt wbifms-desktop.exe + typst.exe
├── scripts/                    # Parity test fixtures & archived legacy scripts
└── .github/workflows/ci.yml    # Automated npm test/build + cargo test CI
```

---

## Testing & CI

Shared Rust/TypeScript parity cases for HOA canonicalization (`sanitize_hoa`) and `rupees_to_words` live in [`scripts/parity_fixtures.json`](scripts/parity_fixtures.json). Automated CI runs via [`.github/workflows/ci.yml`](.github/workflows/ci.yml).

```powershell
# Frontend unit tests (Vitest) + TypeScript & Vite production build
npm test
npm run build

# Backend Rust unit tests & Axum HTTP integration tests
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
