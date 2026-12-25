# WBIFMS Bill & Allotment Manager (`wbifms-desktop`)

Cross-platform (**Windows & Linux**), offline desktop application for West Bengal IFMS (`ddoWiseAllotment.pdf` / WBJIT Excel) allotment tracking, Head of Account (HOA) closing balances, Standard / Beneficiary (PBA) / EMD Refund / WBJIT / VB-G RAM-G / custom bill entry, A4 Sanction Order PDF generation, and styled Excel reporting.

> Built with **Rust (`axum` + `tokio` + `rusqlite`)** and **React + TypeScript + Tailwind CSS**, compiled into a single standalone executable (`wbifms-desktop.exe` on Windows, `wbifms-desktop` on Linux) with the entire web UI and built-in Govt. of India emblem embedded directly inside the binary.

---

## Table of Contents
1. [Key Features](#key-features)
2. [How to Install or Run the `.exe` (End Users)](#how-to-install-or-run-the-exe-end-users)
3. [How to Build the `.exe` from Source (Developers)](#how-to-build-the-exe-from-source-developers)
4. [Step-by-Step Guide for New Users (From Start)](#step-by-step-guide-for-new-users-from-start)
5. [Data Storage, Security & Backups](#data-storage-security--backups)
6. [Keyboard Shortcuts](#keyboard-shortcuts)
7. [Architecture & Tech Stack](#architecture--tech-stack)
8. [Testing & Verification](#testing--verification)
9. [Author & Support](#author--support)

---

## Key Features

### Allotment & Closing Balance Tracking
- **WBIFMS Allotment PDF & Excel Parser**: Upload official `ddoWiseAllotment.pdf`, WBJIT `AllotmentList.xlsx` / `.xls` / `.csv` files directly in the browser. Automatically normalizes split HOAs and `DD/MM/YYYY` dates.
- **Insert-Only Daily Uploads**: Re-uploading daily WBIFMS/WBJIT allotment files adds only new sanctions without overwriting your manually edited amounts or remarks.
- **Allotment Types (`WBJIT` & `E-BILLING`)**: Classify allotments cleanly as `WBJIT` or `E-BILLING` during import, manual entry, or editing (no forced prefix rules), with full support in filtering, multi-layer sorting, Excel exports, and A4 PDF reports.
- **Editable Allotments & Remarks**: Add manual allotments or edit existing allotments (sanction ID, allotment type, HOA, agency name, allotted amount, withdrawal, memo no, remarks) with a live projected **Remaining Balance** warning if reducing net allotment below already-billed expenditure.
- **Allotment Register Excel & PDF Exports**: Export either the **full** or **filtered** Allotment Register directly to `.xlsx` or formatted low-ink A4 `.pdf` with balanced column widths (keeping IDs, HOAs, and totals crisp on single lines).
- **Allotment-Wise WBIFMS PDF Storage & Direct Printing**: Attach downloaded WBIFMS allotment PDF orders directly to each allotment row (`allotment_pdfs/` folder alongside `wbifms.db`), search any allotment in the Allotment Register, and view, print, download, or open its original PDF in a new tab.
- **Live SQLite Closing Balance & HOA Drilldown (`F1`)**: Real-time HOA closing balance dashboard (`Net Allotted − Expenditure = Closing Balance`) with **View Bills** and expandable **Allotments / Bills** drilldown tabs featuring filtering, multi-layer sorting, pagination, and full/filtered **Export Excel (.xlsx)** and **Export PDF (A4)** (VB-G RAM-G columns such as `Subtype`, `GP Name`, `FTO No(s)`, `Bill Status`, and `File Prep` automatically hide when no VB-G RAM-G bill exists in the list).

### Bill Entry, Bulk Excel Upload & Deductions
- **5 Built-In Bill Types + Custom Bill Types**:
  - `STANDARD` (**Standard**)
  - `BENEFICIARY` (**Beneficiary (PBA)**)
  - `EMD` (**EMD Refund**)
  - `WBJIT_BILLS` (**WBJIT**)
  - `MGNREGA` (**VB-G RAM-G**)
  - Create additional custom bill types in **Settings → Bill Types & Sanction Templates**, choosing Standard, Beneficiary, or EMD entry forms and optional custom Typst templates.
- **Dedicated VB-G RAM-G Bill Entry & FTO Tracking (`MGNREGA`)**:
  - Streamlined single or multi-bill entry for VB-G RAM-G with Bill Subtype (`Wage Bill`, `SSK Bill`, `Skilled Labour Bill`, `Materials Bill`, `Admin Bill`), GP dropdown (12 GPs + `Krishnagar-I BDO Office`), default current date for Bill & Sanction Date, automatic `Purpose` (`VB-G RAM-G <Subtype> Payment`), and auto-generated editable `Description` (`<Purpose> of <GP Name> Gram Panchayat` or `Krishnagar-I BDO Office`).
  - **Pasteable 10-Row FTO Spreadsheet Grid**: Paste columns of FTO numbers or FTO amounts directly from Excel into any cell (`+5 Rows` as needed); Gross Bill Amount calculates automatically as the sum of FTO amounts.
  - **Wage Bill Zero-Deduction Rule**: Selecting `Wage Bill` disables statutory deductions automatically (`IT`, `CESS`, `CGST`, `SGST`, `SD` stay `₹0`).
  - **Sync VB-G RAM-G FTO Excel (`BILL DATA`)**: Reconciles uploaded VB-G RAM-G Excel sheets against existing database bills (matching exact or `/FY` bill numbers), attaches 1 or more FTO rows per bill, updates GP Name and statuses, and adds any missing bills automatically.
- **No Forced Prefixes**: Bill numbers (including `0100*` / `01000*`) strictly preserve the bill type selected by the user.
- **Optional Statutory Deductions & By Transfer**: Enter `IT`, `CESS`, `CGST`, `SGST`, and `SD` (Security Deposit). Every bill type (entry & edit forms) also includes an optional **Enable By Transfer (Optional)** toggle (turned **OFF** by default) to record Treasury `By Transfer` deductions when needed. Gross Amount, Total Deductions, and **Net Payable** (`Gross − Deductions − By Transfer`) update automatically and reflect across closing balances, drilldowns, and sanction orders.
- **EB-02 Processed Bills Scanner (`F8`, Multi-PDF)**:
  - Drop or select **one or multiple** WBIFMS Treasury `EB-02` PDFs (*Report Showing Bills Processed by P.A.O/Treasury*) together, with automatic cross-file de-duplication, source-file filtering, raw extracted text preview (`>_`), and visible warnings if any PDF yields `0 parsed` rows.
  - Matches against existing FY bills using **1-to-4 digit numeric-only bill numbers** (ignoring prefixes/suffixes such as `PBA/KGR-I`, `PBG/KGR-I`, `PNRDIOSMS`, `/26-27`, and ignoring 5+ digit WBJIT / VB-G RAM-G IDs).
  - Auto-classifies missing bills (`PBA`/`PBG` → `BENEFICIARY` without beneficiary rows for later entry; `PNRDIOSMS` → `STANDARD` *GP Staff Salary Bill*; `HRMS` → `STANDARD` *Salary / Arrear / Bonus Bill*; `e-Billing` → `STANDARD` *UNKNOWN*) and lets you edit bill numbers, types, and purposes inline before one-click import.
  - Decodes `pdf-extract`'s real compact right-to-left row stream using exact integer paise math (`Gross − By Transfer = Net`) and verifies parsed counts and totals directly against the PDF `Total:` footer.
- **Bulk Excel Upload & Ready-Made `.xlsx` Templates**:
  - Download sample Excel templates directly from **New Bill Entry (`F3`)** for Standard, WBJIT, VB-G RAM-G, Beneficiary (PBA), or any custom bill type.
  - Templates include `PURPOSE (Optional)`, `ALLOTMENT ID (Optional)`, `IT`, `CESS`, `CGST`, `SGST`, `SD`, and formula-driven `NET AMOUNT`.
  - Filling `ALLOTMENT ID` links uploaded bills automatically to matching allotments; leaving it blank creates unlinked bills safely.
- **Per-FY Bill Uniqueness & Overdraft Protection**: Bill numbers are unique per Financial Year (`UNIQUE(bill_no, financial_year)`). Linking allotments checks live remaining balances unless overdraft override is explicitly confirmed.

### Bills Register, FTO Search, Status Tracking & Audit History
- **Sorted by Bill Date by Default**: Bills Register sorts by `Bill Date` (with instant Newest/Oldest toggle) rather than creation order, and displays all linked FTO numbers inline per bill.
- **Multi-Select Register (`F4`) & FTO Search / Marking**:
  - **Multi-Layer Sorting & Search**: Multi-layer sort (`By` -> `Then By`) across Bill Date, Bill No, GP Name, HOA, Bill Type, Sanction No, Status, File Prep, Gross & Net amounts, plus search by **FTO Number** (single or multi-row pasted lists from Excel using `+ Mark & Next FTO` / `Mark Shown`).
  - **Two-Status Filtering**: Filter the **Bill & File Status** column independently by **Bill Status** (`Prepared`, `Submitted`, `Passed`) and **File Prep Status** (`Pending`, `Send Today`, `Done`) simultaneously (e.g. `Bill: Submitted` + `File: Send Today`).
  - **VB-G RAM-G & WBJIT Status Tracking**: Bill Status (`Prepared` default) and File Preparation Status (`Pending` default) apply exclusively to VB-G RAM-G (`MGNREGA`) and WBJIT (`WBJIT_BILLS`) bills, with bulk status updates and date-stamped status change logs recorded in `bill_audit_history` and `audit_events`.
  - **VB-G RAM-G Excel Export**: Export selected bills via **VB-G RAM-G Excel** in the `BILL DATA` layout (`dd-mm-yyyy` Excel dates, Indian `₹` currency formatting on `FTO AMOUNT` & `BILL AMOUNT`, and `@` text mode on all other columns).
  - Print multiple selected bills together, download a single **Combined Batch Sanction Order PDF**, **Bulk Change Bill Type**, or **Bulk Link Allotment** (with overdraft guard/confirmation).
- **Bill Edit, History & Atomic Deletion**:
  - Edit bill headers, FTOs, beneficiaries, deductions, statuses, and allotment charges at any time.
  - Every bill creation, edit, status change, type reassignment, allotment link, and **deletion** records before/after JSON snapshots and the local OS username in `bill_audit_history` (plus `audit_events`), with **Undo / Restore** for edits.
  - Deleting a bill automatically releases its charged allotment balances via `ON DELETE CASCADE`.

### Sanction Order PDF Generation (Typst + Browser HTML Fallback)
- High-contrast **Typst A4 Sanction Orders** (`templates/sanction_standard.typ`, `templates/sanction_beneficiary.typ`, `templates/sanction_emd.typ`, `templates/sanction_VBGRAMG.typ`) featuring the Govt. of India National Emblem (`templates/emblem.png`), Indian comma formatting, amount in words (`RupeesToWords`), FTO details + optional FTO-wise or Bill-wise deductions table, keep-together DDO signature block, **full black cell borders across all tables**, **no black background fills**, **repeating multi-page headers**, and **`Page X of Y` pagination** in the footer.
- **Auto-Detection + Fallback**: Detects `typst.exe` beside the app, in system `PATH`, WinGet packages, or a custom configured path (shown live in **Settings**). If Typst is not installed, the built-in browser **Print / Save PDF** modal works immediately.

### Reports Center, Multi-Layer Sorting, PDF Exports & Multi-Tab Support
- **Lazy Reports Center (`F5`)**: Opening Reports Center displays selectable report cards **without loading any report automatically**, saving RAM and CPU until you click a report. Every sidebar section and report card also supports **Open in New Tab** (`?tab=...&fy=...&report=...`).
- **7 Built-In Reports**:
  1. **Allotment Received — No Expenditure HOAs** — Shows HOA-wise allotments with zero expenditure incurred, derived **HOA Type** (`WBJIT`, `E-BILLING`, or `WBJIT + E-BILLING`), filtering, multi-layer sorting, a **View Allotments** drilldown modal, and full/filtered Excel & A4 PDF exports.
  2. **VB-G RAM-G GP Allotment & Expenditure (`OTHERS / SC / ST`)** — Strictly scoped to VB-G RAM-G bills (`MGNREGA`) and `-2505-` Heads of Account (`40-2505-02-101-011-00-31-02-V` OTHERS, `40-2505-02-789-011-00-31-02-V` SC, `40-2505-02-796-011-00-31-02-V` ST), and Total, with column selection, drilldown to Bills/Allotments, and Excel/PDF exports.
  3. **VB-G RAM-G GP FTO & Bill Status Tracker** — Strictly scoped to VB-G RAM-G bills (`MGNREGA`), showing GP-wise counts and amounts for Total FTOs, Total Bills, Submitted Bills, Passed Bills, FTO Hard Copy Pending (`Pending`), Bill Hard Copy Pending (`Pending`), Bill Ready (`Submitted` + `Done`), and Bill Send Today (`Send Today`), with **custom column selection before Excel/PDF export** and interactive **Bills List / FTO List drilldown modals** (exportable to Excel & PDF).
  4. **EMD Released Beneficiaries** (with GRN, Challan No, Challan Date)
  5. **PBA Beneficiaries** (with Purpose & Beneficiary details)
  6. **Bill-Wise Deductions** (Gross, IT, CESS, CGST, SGST, SD, Net totals)
  7. **WBJIT MGNREGA** (GP-wise, HOA Head-wise, and Bill-wise breakdown)
- **Low-Ink A4 PDF Exports Across Every Report & Register**: Export Full or Filtered A4 PDFs from Closing Balance, HOA Drilldowns, Allotment Register, Bills Register, and all 7 Reports (including drilldown lists). All report PDFs use **white backgrounds (zero ink waste)**, **bold headers & totals**, **full cell borders**, **automatic cell wrapping** for long HOAs & 22-digit FTO numbers, **repeating headers on multi-page tables**, the **`SM` monogram footer emblem (`templates/madgod_logo.png`) + `Page X of Y` footer** (while Sanction Orders show `Page X of Y` only).
- **Full-Database Filtering, Multi-Layer Sorting & Pagination**:
  - Multi-layer sorting (`By` -> `Then By`) across Closing Balance, Allotment Register, Bills Register, all Reports Center views, and Drilldown Modals, alongside search boxes, per-column filters (`>5000`, `<0`, `=0`), and `50` / `100` / `All` pagination.
  - Both full and filtered datasets export cleanly to Excel (`.xlsx`) and A4 PDF (`.pdf`).

### Financial Year Lifecycle & Database Safety
- **Auto-Detected Active FY**: Opens on the current Indian Financial Year (`April–March`, e.g. `2026-2027`) by default.
- **Create, Edit & Safe Delete FYs**: Create new Financial Years (`+ New FY`), rename/edit existing Financial Years across all bills/allotments/audit logs, and delete unused Financial Years. **Financial years containing bill data cannot be deleted—only edited.**
- **Dual Backup (`DB Only` & `Full Bundle with Allotment PDFs`), Restore, Access Import & Safe Reset**:
  - Blank office database out of the box (no pre-filled office details; each office sets its own profile locally).
  - **Two backup formats**: Download **Database Only (`.db`)** or **Full Backup with Allotment PDFs (`.zip`)** containing `wbifms.db`, `allotment_pdfs/`, `manifest.json`, and `RESTORE_INSTRUCTIONS.txt` for moving to another computer cleanly.
  - Configurable **Auto-Backup Folder** (runs daily on startup), one-click `.db` / `.zip` restore in Settings (with automatic pre-restore safety snapshot), MS Access (`.accdb` / `.mdb` / CSV) importer, and **Delete All Data**.

---

## How to Install or Run the `.exe` (End Users — No Coding Required)

Pre-compiled Windows executables — **both [`wbifms-desktop.exe`](portable/windows/wbifms-desktop.exe) and [`typst.exe`](portable/windows/typst.exe)** — are included directly in this repository inside [`portable/windows/`](portable/windows/). No Rust, Node.js, Python, or database installers are required.

### Option 1: Ready-to-Run Portable Package (Recommended)
1. **Download from GitHub**:
   - Click the green **`<> Code` button → `Download ZIP`** on GitHub (or run `git clone https://github.com/madgod87/WBIFMS_DESKTOP_APP.git`), and extract the ZIP file.
   - *(Or download [`wbifms-desktop.exe`](portable/windows/wbifms-desktop.exe) and [`typst.exe`](portable/windows/typst.exe) directly from [`portable/windows/`](portable/windows/) into the same folder.)*
2. **Keep Both `.exe` Files Together**:
   Copy the **`portable\windows\`** folder to a permanent location such as:
   ```text
   C:\WBIFMS_Desktop\
     ├── wbifms-desktop.exe
     ├── typst.exe
     ├── TYPST_LICENSE.txt
     └── TYPST_NOTICE.txt
   ```
   > Keeping `typst.exe` right beside `wbifms-desktop.exe` allows the app to auto-detect Typst automatically for one-click single and batch Sanction Order PDF generation—even on PCs where Typst is not installed system-wide.
3. *(Optional Desktop Shortcut)*: Right-click `wbifms-desktop.exe` → **Send to → Desktop (create shortcut)**.

### Option 2: Launch & First-Run Setup
1. Double-click **`wbifms-desktop.exe`**.
   - On Windows Defender SmartScreen (first run of a local unsigned binary), click **More info → Run anyway**.
2. The app automatically:
   - Initializes a blank personal SQLite database (`%LOCALAPPDATA%\gov.wb\wbifms-desktop\data\wbifms.db`),
   - Starts the local offline server on `http://127.0.0.1:18475` (automatically selecting `18476..18495` if busy),
   - Opens the interface in your default web browser,
   - Adds a **System Tray** icon near the Windows clock with **Status**, **Open in Browser**, **Copy Local IP**, **Stop/Start/Restart Server**, and **Quit**.

*(Even if `typst.exe` is removed, the built-in browser **Print / Save PDF** preview works out of the box. Alternatively, Windows users can install Typst system-wide via `winget install --id Typst.Typst`.)*

---

## How to Build the `.exe` from Source (Developers)

For detailed cross-platform notes, also see [`BUILD_TO_EXE_GUIDE.md`](BUILD_TO_EXE_GUIDE.md).

### Prerequisites
1. **Git**: https://git-scm.com/
2. **Node.js (v20 LTS or v22 LTS)**: https://nodejs.org/
3. **Rust Toolchain (`rustup` + `cargo`)**: https://rustup.rs/
   - **Windows**: Install **Microsoft Visual Studio C++ Build Tools** (*Desktop development with C++* workload).
   - **Linux**: Install C build essentials (`sudo apt install build-essential` or equivalent). No GTK/WebKit dev libraries are required.

### Build Steps (Windows PowerShell / CMD)
```powershell
git clone https://github.com/madgod87/WBIFMS_DESKTOP_APP.git
cd WBIFMS_DESKTOP_APP

# 1. Install frontend dependencies and build embedded dist/ assets
npm install
npm run build

# 2. Compile the standalone release executable
cd server
cargo build --release
```

### Compiled Executable Locations
- **Windows**: `server\target\release\wbifms-desktop.exe`
- **Linux**: `server/target/release/wbifms-desktop`

> Note: Every time you modify React/TypeScript files in `src/` or `templates/`, run `npm run build` in the project root **before** running `cargo build --release` in `server/`, because `dist/` and `templates/` are embedded into the Rust executable at compile time.

### Development Mode (Hot Reload)
Run the backend and Vite dev server in two terminals:
- Terminal 1: `cd server; cargo run`
- Terminal 2: `npm run dev` (opens `http://localhost:1420` and proxies `/api` requests to `127.0.0.1:18475`)

---

## Step-by-Step Guide for New Users (From Start)

### 1. Configure Your Office Profile First (`F7` → Settings & Backup)
When you open the app on a fresh installation, the database is completely blank so every office starts clean:
1. Press **`F7`** (or click **Settings & Backup** in the sidebar).
2. Fill in your **Office Details**:
   - **Office Name**, **Office Address**, **Official Email**
   - **DDO Designation**, **Signature Block Office Name**, **DDO Code**
   - **Treasury Name** & **Treasury Address**
   - **Bill Output Base Directory** (defaults to `Documents\WBIFMS_Bills`)
   - **Auto-Backup Folder** *(recommended)*: choose a separate drive or synced folder (e.g. `D:\WBIFMS_Backups`) for automatic daily `.db` backups.
3. *(Optional)* Upload a custom **National Emblem** (`.png` / `.svg` / `.jpg`), or keep the built-in Govt. of India emblem.
4. Check the green/amber **Typst detection badge** below *Typst Executable Path*.
5. Click **Save Settings**.

### 2. Verify or Manage Financial Years (Left Sidebar)
- The sidebar opens on the **current Indian Financial Year** automatically.
- Use **`+ New FY`** to add a future/past year (`YYYY-YYYY`).
- When a specific FY is selected (not `All Financial Years`), use the **Pencil icon** to rename/edit the FY across all records, or the **Trash icon** to delete an unused FY *(blocked automatically if any bills exist in that FY)*.

### 3. Import Your Allotments (`F2` → Allotment Importer)
1. Download `ddoWiseAllotment.pdf` from the WBIFMS portal (or export WBJIT `AllotmentList.xlsx`).
2. Open **Allotment Importer (`F2`)**, drop or choose the file, and review the parsed rows.
3. Choose **Insert New Only** (safe for daily re-uploads) or **Upsert** and click **Commit Allotments**.
   - HOA entries missing from `HOA Master` are registered automatically.
   - To enter a manual allotment, use **Add Manual Allotment**.
   - To adjust allotment/withdrawal amounts or add **Remarks**, click **Edit** on any row in the Allotment Register.

### 4. Enter Bills Single or in Bulk (`F3` → New Bill Entry)
1. Select the **Bill Type** (`Standard`, `Beneficiary (PBA)`, `EMD Refund`, `WBJIT`, `VB-G RAM-G`, or any custom type you created).
2. **Option A — VB-G RAM-G Bill Entry & FTO Paste**:
   - Choose `VB-G RAM-G` to enter 1 bill or click **Add Another Bill** for bulk entry.
   - Select the VB-G RAM-G subtype and GP Name, paste columns of FTO numbers and FTO amounts directly from Excel into the 10-row spreadsheet grid, and click **Save Bill** / **Save All Bills** (or use **Sync VB-G RAM-G FTO Excel** to reconcile an existing `BILL DATA` spreadsheet).
3. **Option B — Standard / Beneficiary (PBA) / EMD / WBJIT Single Bill Form**:
   - Enter Bill No, Bill Date (`DD/MM/YYYY`), Sanction Order No & Date, Head of Account (HOA), optional Purpose, and optional Deductions (`IT`, `CESS`, `CGST`, `SGST`, `SD`).
   - Add beneficiary/payee rows (or upload EMD/PBA row spreadsheets for that bill), optionally link WBIFMS Allotments, and click **Save & Generate Sanction Order PDF**.
4. **Option C — Bulk Excel Upload**:
   - Click **Download Sample Excel** under the Batch Excel panel to get the exact `.xlsx` template for the selected bill type.
   - Fill your rows in Excel (multiple rows sharing the same `BILL NO` automatically group under one bill; `PURPOSE`, `ALLOTMENT ID`, and `IT`/`CESS`/`CGST`/`SGST`/`SD` are optional; `NET AMOUNT` updates automatically) and upload the `.xlsx` / `.csv` file.

### 5. Search, Filter Statuses, Print & Export (`F4` → Bills Register)
- Filter any column cleanly (type text, numeric filters such as `>10000`, `<=5000`, `<0`, or use the combined **Bill Status** + **File Prep Status** dropdowns).
- Use **Search / Mark by FTO No** (or paste FTO lists) to mark multiple VB-G RAM-G bills across searches, then update **Bill Status** / **File Prep Status** in bulk or click **VB-G RAM-G Excel** to export selected bills in `BILL DATA` format.
- Use checkboxes to select one or multiple bills to:
  - **Print Selected** or **Download Combined PDF**,
  - **Change Type** (move selected bills to another active bill type),
  - **Link Allotment** (charge selected bills' gross amounts against an allotment).
- Use **Edit**, **History** (inspect/undo edits and view status-change dates), or **Delete** (records a permanent audit snapshot before deleting and frees the linked allotment balance).

### 6. Review Closing Balances & Reports (`F1` & `F5`)
- **`F1` Closing Balance**: Inspect net allotted, total expenditure, and closing balance per HOA; click any HOA row to inspect its sanction-level balances.
- **`F5` Reports Center**: Switch across **EMD Beneficiaries**, **PBA Beneficiaries**, **Bill Deductions**, and **WBJIT MGNREGA**.
- Click **Export Full Report (.xlsx)** for the complete register, or **Export Filtered** when search/column filters are active.

### 7. Create Custom Bill Types or Restore Backups (`F7` → Settings & Backup)
- **Bill Types & Sanction Templates**: Add custom bill types, edit or copy existing `.typ` templates, click **Preview PDF**, **Deactivate & Reassign**, or delete inactive unused types.
- **MS Access Migration**: Import legacy `.accdb` / `.mdb` files (via Windows Access ODBC driver) or exported CSVs (`tblBills.csv`, `tblBeneficiaries.csv`, `tblHOA.csv`).
- **Backup & Safe Reset**: Click **Download Daily Backup** in the sidebar at close of work. Before wiping records with **Delete All Data**, the app saves a validated backup `.db` copy automatically.

---

## Data Storage, Security & Backups

- **SQLite Database Path**:
  - **Windows**: `%LOCALAPPDATA%\gov.wb\wbifms-desktop\data\wbifms.db`
  - **Linux**: `~/.local/share/wbifms-desktop/wbifms.db`
- **Bill Output Folders** *(default)*: `Documents\WBIFMS_Bills\<FY>\<SafeBillNo>\` (`sanction_data.json` + compiled `.pdf`).
- **Localhost Protection**: The Axum server binds strictly to `127.0.0.1` and enforces `local_origin_guard` middleware rejecting non-local `Host` headers (DNS rebinding protection) and cross-site mutations (`Origin` / `Sec-Fetch-Site: cross-site`).
- **Non-Blocking Async Worker Pool**: Synchronous SQLite, PDF parsing, Excel read/write, ODBC import, and Typst calls execute inside `tokio::task::spawn_blocking`.

---

## Keyboard Shortcuts

| Key | Screen |
| --- | --- |
| `F1` | Closing Balance Dashboard |
| `F2` | Allotment Importer & Register |
| `F3` | New Bill Entry |
| `F4` | Bills Register |
| `F5` | Reports Center |
| `F6` | HOA Master |
| `F7` | Settings & Backup |
| `F8` | EB-02 Processed Bills Scanner (Multi-PDF) |

---

## Architecture & Tech Stack

- **Backend**: Rust 2021, `axum` 0.8 (`multipart`), `tokio`, `rust-embed` 8.5, `rusqlite` 0.32 (`bundled` SQLite in WAL mode with foreign keys enforced).
- **Document & Spreadsheet Engines**: `pdf-extract`, `calamine` 0.40 (`dates`), `rust_xlsxwriter` 0.89, `typst` CLI.
- **Desktop Integration**: `windows-sys` native Win32 system tray (Windows) / `ksni` StatusNotifierItem (Linux), `open`, `arboard`.
- **Frontend**: React 18, TypeScript 5.7, Vite 6, Tailwind CSS 3.4, `lucide-react`.

---

## Testing & Verification

Shared Rust/TypeScript parity test cases for HOA canonicalization (`sanitize_hoa`) and `rupees_to_words` live in [`scripts/parity_fixtures.json`](scripts/parity_fixtures.json).

```powershell
# Frontend unit tests (Vitest) + TypeScript & Vite production build
npm test
npm run build

# Backend Rust unit tests & Axum HTTP integration tests
cd server
cargo test

# Optional CLI check on a real WBIFMS PDF
cargo run --bin test_pdf_parser -- "C:\path\to\ddoWiseAllotment.pdf"
```

---

## Author & Support

- **Created by**: `madgod87`
- **GitHub Profile**: https://github.com/madgod87
- **Repository**: https://github.com/madgod87/WBIFMS_DESKTOP_APP
- **WhatsApp**: `+91 7908181474`
- **Facebook**: https://www.facebook.com/
