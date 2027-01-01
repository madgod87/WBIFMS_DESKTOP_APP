# WBIFMS Bill & Allotment Manager — v1.7.4

Cross-platform (**Windows Browser App, Windows/Linux Tauri Desktop App, and Android APK**), offline-first application for West Bengal IFMS (`ddoWiseAllotment.pdf` / WBJIT Excel) allotment tracking, Head of Account (HOA) closing balances, Standard / Beneficiary (PBA) / EMD Refund / WBJIT / VB-G RAM-G / custom bill entry, Treasury EB-02 reconciliation, Rejected Bills database, Security Deposit (SD) surrender tracking, Vendor Payment Ledgers with TDS/GST threshold alerts, Head-Wise HOA Ledger Reports, A4 Sanction Order PDFs, **Modern Color & Classic B&W PDF** exports, and PDF-grade **1-page-wide printable Excel** reports.

Now with:
- **Cross-OS Google Drive Auto-Backup & Sync** (Windows, Linux, Browser, Android) with optional **WBENC2 AES-256-GCM encryption** and **Read-Only Viewer Mode** (`drive.readonly`).
- **Centralized Supabase Login & RBAC** (`admin`, `operator`, `viewer`) with **Email ID or User ID** sign-in, **Admin-configurable F1–F10 module permissions**, **Admin-only OAuth credentials** (hidden from Viewers & Operators), and **offline SQLite cache** fallback.
- **In-Window Multi-Tab Workspace** on **both** Tauri Desktop and Android (all tabs & local PDF previews stay in one window; `Ctrl+T` / `Ctrl+W` / `Ctrl+Tab` / `Ctrl+1..9`).
- **Multi-Step Undo Menu** (inspect and undo up to the last 5 actions one by one).

> Built with **Rust (`axum` + `tokio` + `rusqlite` + `rust_xlsxwriter`)**, **React + TypeScript + Tailwind CSS**, and **Tauri v2**, with the web UI, Typst templates, footer logo, and Govt. of India emblem embedded directly into the binaries.

---

## Downloads — Latest Release (`v1.7.4`)

All builds are published automatically by GitHub Actions on the [Releases page](https://github.com/madgod87/WBIFMS_DESKTOP_APP/releases/latest):

| Platform / Package | Filename Pattern | Best For |
| :--- | :--- | :--- |
| **Windows Tauri Desktop (Setup)** | `WBIFMS_Tauri_Setup_v1.7.4.exe` | **Recommended for Windows** — dedicated app window with in-window multi-tabs, folder picker, bundled `typst.exe` |
| **Windows Tauri Desktop (Update)** | `WBIFMS_Tauri_Update_v1.7.4.exe` | Upgrading existing Browser or Tauri Windows installation while keeping all data & PDFs untouched |
| **Windows Browser App (Setup)** | `WBIFMS_Desktop_Setup_v1.7.4.exe` | Standalone server + system tray + opens in your default browser |
| **Windows Browser App (Update)** | `WBIFMS_Desktop_Update_v1.7.4.exe` | Upgrading existing browser-based Windows install safely |
| **Windows Portable EXEs** | `wbifms-tauri-windows-x64.exe` / `wbifms-desktop-windows-x64.exe` | No-installer single executables |
| **Linux** | `.AppImage` / `.deb` / `.rpm` / `wbifms-desktop-linux-x64` | Ubuntu, Debian, Fedora, and portable Linux desktops |
| **Android APK (Full / Update)** | `WBIFMS_Android_v1.7.4.apk` / `WBIFMS_Android_Update_v1.7.4.apk` | Mobile-responsive Android app with permanent signing key for seamless in-place updates |

> On Windows Defender SmartScreen (unsigned local binaries), click **More info → Run anyway**. Upgrading always takes an automatic safety backup of `wbifms.db` before replacing executables.

---

## Table of Contents
1. [What's New (v1.5.0 – v1.7.4)](#whats-new-v150--v174)
2. [Google Cloud Console & Google Drive Setup Guide](#google-cloud-console--google-drive-setup-guide)
   - [Step 1: Create a Free Google Cloud Project & Enable Drive API](#step-1-create-a-free-google-cloud-project--enable-drive-api)
   - [Step 2: Configure OAuth Consent Screen & Test Users](#step-2-configure-oauth-consent-screen--test-users)
   - [Step 3: Create OAuth 2.0 Client ID (Desktop & Android)](#step-3-create-oauth-20-client-id-desktop--android)
   - [Step 4: Connect in WBIFMS (Admin / Operator / Viewer)](#step-4-connect-in-wbifms-admin--operator--viewer)
   - [Step 5: Sharing the Backup Folder (Full Power vs. Read-Only Viewer)](#step-5-sharing-the-backup-folder-full-power-vs-read-only-viewer)
   - [Step 6: Connecting on Android (Chrome Callback Flow)](#step-6-connecting-on-android-chrome-callback-flow)
   - [Step 7: Optional WBENC2 Cloud Backup Encryption](#step-7-optional-wbenc2-cloud-backup-encryption)
   - [Google Drive Troubleshooting](#google-drive-troubleshooting)
3. [Supabase Setup Guide (Centralized Login & Config)](#supabase-setup-guide-centralized-login--config)
4. [Roles & F1–F10 Module Permissions](#roles--f1f10-module-permissions)
5. [Core Features Overview](#core-features-overview)
6. [Report Headers, Footers & Export Formats](#report-headers-footers--export-formats)
7. [Keyboard Shortcuts](#keyboard-shortcuts)
8. [Data Storage, Backups & Security](#data-storage-backups--security)
9. [Building from Source & Testing](#building-from-source--testing)
10. [Author & Support](#author--support)

---

## What's New (v1.5.0 – v1.7.4)

- **`v1.7.4`**:
  - Added **Check for Updates** across **Android APK, Tauri Desktop (Windows/Linux), and Browser (Windows/Linux)** in **Settings & Backup (`F9`)** plus a subtle top-bar **`vX.Y.Z Update`** badge when a newer GitHub Release exists.
  - Automatically matches and links the exact update package (`WBIFMS_Android_Update_*.apk`, `WBIFMS_Tauri_Update_*.exe`, `WBIFMS_Desktop_Update_*.exe`, `.AppImage`, or `wbifms-desktop-linux-x64`) with a **Copy Download Link** button for Android.
- **`v1.7.3`**:
  - Unified **office header** (`OFFICE NAME, OFFICE ADDRESS, OFFICE EMAIL ID`) across **all** report PDFs (Modern Color & Classic B&W, single- & multi-section, Typst & pure-Rust/Android) and **all** Excel exports (including Audit Pack and filtered exports).
  - Updated Classic B&W Typst report footers to include `REPORT GENERATED BY <USER FULL NAME>`.
  - Fixed **Tauri Desktop multi-tab opening** so internal links, `target="_blank"`, middle-clicks, and local PDF previews open as **tabs inside the same window** (matching Android) instead of spawning separate OS windows. (The hover pop-out icon on the tab strip remains available if you intentionally want a second monitor window.)
  - Completely refreshed `README.md` with step-by-step Google Cloud Console, Google Drive sharing, and Supabase setup documentation.
- **`v1.7.2`**:
  - Modern Designer PDF hero banner shows `OFFICE NAME, OFFICE ADDRESS, OFFICE EMAIL ID`.
  - Removed `"DESIGNER REPORT"` and `"DESIGNER EDITION"` labels from all generated PDFs.
  - Replaced `"WBIFMS Bill & Allotment Manager"` beside the footer logo with `REPORT GENERATED BY <USER FULL NAME>`.
- **`v1.7.1`**:
  - Pruned stale local-only pre-Supabase users during live list sync; improved duplicate-email signup detection; allowed deleting orphaned local-only rows cleanly.
- **`v1.7.0`**:
  - Integrated **Supabase** centralized authentication, user management, password resets (`pgcrypto` RPC), and automatic Google Drive OAuth config sync (**zero Edge Functions**, offline SQLite cache fallback).
  - Added 1-click post-login **Connect Google Drive & Download Backup** onboarding screen for new devices.
- **`v1.6.2`**:
  - Added **Email ID** support on user accounts, login by **User ID or Email ID**, dedicated New-Device Sign-In screen, and **strictly hid/locked Google OAuth Client ID & Client Secret** from Viewers and Operators (both UI and HTTP `403`).
- **`v1.6.1`**:
  - Full-color **Modern Designer** pure-Rust PDF theme (works identically on Android without Typst!).
  - Admin-overrideable **F1–F10** module access for both **Viewers** and **Operators**.
- **`v1.6.0`**:
  - Offline-first User ID/Password login (`admin` / `operator` / `viewer`), RBAC, F1–F10 permissions, **Google Drive Read-Only Viewer Mode** (`drive.readonly`), and built-in Setup & Share Guide inside Settings.
- **`v1.5.x`**:
  - Cross-OS **Google Drive API v3** backup & auto-fetch on open, **Tauri v2** Desktop + **Android APK** with permanent signing key, responsive mobile UI with safe-area padding, pure-Rust PDF engine with embedded footer logo, Bill Register dropdown readability fixes, **5-step Undo menu**, and native download-folder picker.

---

## Google Cloud Console & Google Drive Setup Guide

Google Cloud's **Google Drive API** is **free** for normal office backup usage (no billing card required for personal/small-office OAuth apps in Testing mode with up to 100 test users).

### Step 1: Create a Free Google Cloud Project & Enable Drive API
1. Open [Google Cloud Console](https://console.cloud.google.com/) and sign in with the **Admin Gmail account** that will own your `WBIFMS Backups` folder.
2. Click the project selector at the top → **New Project** → name it e.g. `WBIFMS Backup` → **Create**.
3. Make sure the new project is selected at the top.
4. Go to **APIs & Services → Library**.
5. Search for **`Google Drive API`** → click it → click **Enable**.

### Step 2: Configure OAuth Consent Screen & Test Users
*(Note: Google renamed some menus in 2025/2026 under **Google Auth Platform** — both menu names are listed below.)*

1. Go to **APIs & Services → OAuth consent screen** (or **Google Auth Platform → Overview** → **Get Started**).
2. **App information**:
   - **App name**: `WBIFMS Backup`
   - **User support email**: your Gmail address
3. **Audience**: choose **External** → click **Next**.
4. **Contact Information**: enter your Gmail address → **Next** → agree to policy → **Create**.
5. **Data Access (Scopes)**:
   - Open **Google Auth Platform → Data Access** (or **OAuth consent screen → Edit App → Scopes**) → click **Add or remove scopes**.
   - In the **"Manually add scopes"** box at the bottom, paste these **two scopes** (one per line or comma-separated) and click **Add to table → Update → Save**:
     ```text
     https://www.googleapis.com/auth/drive.file
     https://www.googleapis.com/auth/drive.readonly
     https://www.googleapis.com/auth/userinfo.email
     ```
     *(If you also want to use hidden private App Data storage for single-owner use, optionally add `https://www.googleapis.com/auth/drive.appdata`.)*
6. **Test Users (CRITICAL!)**:
   - Open **Google Auth Platform → Audience** (or **OAuth consent screen → Test users**).
   - Under **Test users**, click **+ Add users**.
   - Add **your Admin Gmail** AND the **Gmail address of every Operator and Viewer** who will connect Google Drive.
   - Click **Save**. *(Without this, other users will see Google's `"Access blocked: app has not completed Google verification"` error!)*

### Step 3: Create OAuth 2.0 Client ID (Desktop & Android)
1. Go to **Google Auth Platform → Clients** (or **APIs & Services → Credentials**) → **+ Create Credentials → OAuth client ID**.
2. **Application type**: select **`Desktop app`** *(recommended — works for Windows Browser App, Tauri Desktop, Linux, AND Android via copy-link callback!)*
3. **Name**: `WBIFMS Desktop & Mobile` → click **Create**.
4. Copy the generated **Client ID** (`xxxx.apps.googleusercontent.com`) and **Client Secret** (`GOCSPX-...`).
   - **Never commit Client Secret to a public GitHub repo!**

> **Important Note on Redirect URIs for Desktop clients:**
> Google's **`Desktop app`** OAuth client type automatically allows loopback redirect URIs like `http://127.0.0.1:<port>/api/gdrive/oauth/callback` — you don't need to register every random port manually.
> If you use a **`Web application`** client type instead, you would have to add exact redirect URIs under **Authorized redirect URIs**. **Use `Desktop app`!**

### Step 4: Connect in WBIFMS (Admin / Operator / Viewer)
1. Open **Settings & Backup (`F9`) → Google Drive Auto-Backup & Cross-OS Sync**.
2. **As Admin (one-time setup)**:
   - Paste your **Google OAuth Client ID** and **Client Secret**.
   - Choose **Drive Storage Mode**:
     - **`Visible "WBIFMS Backups" Folder (drive.file)`** — **Recommended** (full power + shareable with Operators and Viewers!).
     - **`App Data Folder (drive.appdata)`** — hidden private folder (single owner only; cannot be shared).
     - **`Read-Only Viewer Mode (drive.readonly)`** — download only (used automatically by Viewers).
   - Click **Save Drive Settings** → click **Connect Google Drive** → sign in with your Admin Gmail and click **Allow**.
   - Click **Backup Now** once. This creates the **`WBIFMS Backups`** folder in Google Drive and automatically syncs the **Folder ID**, Client ID, and Client Secret to **Supabase** (when configured).
3. **As Operator / Viewer (zero manual OAuth typing when Supabase is configured!)**:
   - Sign in with your **User ID or Email ID + Password**.
   - If Drive isn't connected yet on that device, click **Connect Google Drive & Download Backup** — Client ID & Secret stay completely hidden from Viewers and Operators.
   - Viewers are **always locked to `drive.readonly`** and `auto_backup_on_change = false` (uploads are blocked both by the app HTTP `403` and by Google Drive itself!).

### Step 5: Sharing the Backup Folder (Full Power vs. Read-Only Viewer)
1. Open [Google Drive](https://drive.google.com/) signed in as the **Admin Gmail**.
2. Locate the **`WBIFMS Backups`** folder → right-click → **Share → Share**.
3. Add each user's **Gmail address**:
   - **For Operators (Full Power)**: set permission to **`Editor`**. They can upload and download backups.
   - **For Viewers (Download Only)**: set permission to **`Viewer`** (or **`Commenter`**). Google Drive itself prevents them from uploading, editing, or deleting backups!
4. Click **Send** (or **Save**).
5. Copy the **Folder ID** (shown inside WBIFMS under Settings → Google Drive, or the last part of the folder URL `https://drive.google.com/drive/folders/<FOLDER_ID>`).
   - With Supabase connected, the Admin's `drive_folder_id` is shared automatically with all signed-in users.
   - Without Supabase, paste that Folder ID into **Shared Folder ID** in Viewer Settings once.

> **Important Google Drive `drive.file` quirk for Operators:**
> With `drive.file`, an Operator can only edit files they created or opened. If you want an Operator to overwrite/read the same backups created by Admin on a **different Gmail account**, either:
> - Share the folder with **Editor** and use `drive.file` (for backups they create) + `WBIFMS` pulls the latest `wbifms_sync_meta.json`, **OR**
> - Have trusted office PCs that need full shared overwrite sign into the **same office Admin Gmail** in Google Drive (each staff member still signs into **WBIFMS** with their own individual User ID/Email + Password so audit logs & permissions stay separate!).

### Step 6: Connecting on Android (Chrome Callback Flow)
Because Android apps run an embedded local server on `127.0.0.1` inside the APK:
1. Tap **Connect Google Drive** (or **Connect Read-Only Drive**).
2. Tap **Copy Sign-In Link (Android)**.
3. Open **Chrome** on your phone, paste the link, and complete Google sign-in → click **Allow**.
4. Chrome will redirect to `http://127.0.0.1:<port>/api/gdrive/oauth/callback?code=...&state=...` (if Chrome shows a page-connected confirmation OR "site can't be reached", **copy the full URL from Chrome's address bar**).
5. Switch back to WBIFMS, paste that callback URL into the box, and tap **Verify & Sync** (or **Complete Connection**).

### Step 7: Optional WBENC2 Cloud Backup Encryption
To protect backup files so nobody can open raw `.zip` / `.db` files directly from Google Drive:
1. In **Settings → Google Drive**, check **Encrypt cloud backups (`WBENC2 · AES-256-GCM`)**.
2. Enter a strong **Backup Encryption Password** (min 6 characters — never stored on disk).
3. Click **Backup Now**. Cloud snapshots are uploaded as `.wbenc` files encrypted with PBKDF2-HMAC-SHA256 + AES-256-GCM.
4. On another device, enter the same backup password when restoring. *(Auto-backup 45s after changes runs only in unencrypted mode since the password isn't stored on disk.)*

### Google Drive Troubleshooting
| Problem | Fix |
| :--- | :--- |
| **`Error 403: access_denied` ("app has not completed verification")** | Add that user's Gmail under **Google Cloud Console → Audience / OAuth consent screen → Test users** and click Save. |
| **`insufficient_scope` / Cannot list snapshots** | Disconnect Drive in Settings, make sure `drive.file` & `drive.readonly` are enabled in Google Cloud **Data Access / Scopes**, then reconnect. |
| **Viewer cannot find any backup files** | Verify the `WBIFMS Backups` folder is shared with the Viewer's Gmail (`Viewer` access) AND the **Shared Folder ID** matches the folder containing `wbifms_sync_meta.json`. |
| **No internet connection** | WBIFMS works 100% offline using your local SQLite database and cached user profile; it checks Drive again next time you open the app online. |

---

## Supabase Setup Guide (Centralized Login & Config)

Supabase lets Admins manage users, roles, passwords, and Google Drive OAuth config in one free cloud database (**no Edge Functions** and **no `service_role` key** in the app or repo).

1. Create a free project at [supabase.com](https://supabase.com/).
2. Open **SQL Editor → New query**, paste the entire [`supabase/schema.sql`](supabase/schema.sql), and click **Run**.
   - Creates `public.wbifms_users` and `public.wbifms_drive_config` with strict **Row Level Security (RLS)**.
   - Installs `SECURITY DEFINER` RPCs for initial Admin setup, Email-or-UserID login lookup, user CRUD, Admin password resets (`pgcrypto` bcrypt), and Drive config sync.
3. Open **Authentication → Sign In / Providers → Email** (expand the **Email** row):
   - Keep **Enable Email provider** ON.
   - Turn **OFF "Confirm email"** → click **Save** (prevents `Email not confirmed` errors & Supabase's 2-emails/hour free-plan rate limit).
4. Optional: pre-seed `public.wbifms_drive_config` (`id = 1`) in SQL Editor, or simply enter your Google OAuth Client ID & Secret once inside the app as Admin (it pushes automatically to Supabase).
5. **First Run**: Create your primary **Admin** account once inside WBIFMS. Every new Windows, Linux, Browser, or Android device will then go straight to **Sign In (`User ID or Email ID` + `Password`)**!

> **Using your own Supabase project?** Override the default project URL & Publishable key via environment variables `WBIFMS_SUPABASE_URL` and `WBIFMS_SUPABASE_PUBLISHABLE_KEY`, or update the defaults in `server/src/supabase.rs`. Never embed a `service_role` / `sb_secret_` key in client builds or public repositories.

---

## Roles & F1–F10 Module Permissions

| Role | Capabilities | Google Drive Mode | Client ID / Secret |
| :--- | :--- | :--- | :--- |
| **Admin** | Full access + create/edit/delete users, reset passwords, switch roles, override **any F1–F10 module** for any user | `drive.file` (or `drive.appdata`) — Full Backup & Restore | **Visible & Editable** |
| **Operator** | Full data entry & editing within Admin-assigned **F1–F10** modules (no user management) | `drive.file` — Full Backup & Restore | **Hidden & Locked (`403`)** |
| **Viewer** | Read-only view & PDF/Excel download. **F4 / F5 / F7 / F8 / F10** are OFF by default, **but Admin can grant or revoke ANY F1–F10 module** (edits, deletes & Drive uploads stay blocked `403`) | **Locked to `drive.readonly`** (Download Only) | **Hidden & Locked (`403`)** |

Canonical module codes:
- `F1`: Dashboard (`overview`) · `F2`: Closing Balance (`dashboard`) · `F3`: Allotment Importer (`allotments`)
- `F4`: New Bill Entry (`bill-entry`) · `F5`: Bills Register (`bills`) · `F6`: Reports Center (`reports`)
- `F7`: HOA Master (`hoa-master`) · `F8`: EB-02 Scanner (`eb02-scanner`) · `F9`: Settings & Backup (`settings`) · `F10`: Vendors Directory (`vendors`)

---

## Core Features Overview

- **`F1` Executive Dashboard**: KPI strip, First-Run Checklist, 10-card Needs Attention queue, Monthly Trend chart, Top Unspent HOAs, Global Quick Search (`Ctrl+K`), 5-step Undo menu, and 1-click **FY Audit Pack (`.zip` with SHA-256 manifest)**.
- **`F2` Closing Balance & HOA Drilldown**: Real-time `Net Allotted − Expenditure = Closing Balance` (excluding rejected bills) with expandable Allotments/Bills drilldowns and exports.
- **`F3` Allotment Importer & Smart PDF Auto-Attach**: Parses `ddoWiseAllotment.pdf` & WBJIT Excel; insert-only daily updates; 8-column responsive register; multi-PDF/ZIP/folder Smart Auto-Attach with ±5-day window, mandatory DDO match, and editable **New Entry** cards for unmatched rows.
- **`F4` Bill Entry & Spreadsheet Grids**: `STANDARD`, `BENEFICIARY` (PBA), `EMD`, `WBJIT_BILLS`, `MGNREGA` (VB-G RAM-G), and custom bill types. Excel copy/paste grids, real-time GRN/Challan/FTO duplicate guards, optional multi-row By Transfer, Draft Auto-Save, Clone Bill, and FTO-wise / Bill-wise deductions.
- **`F5` Bills Register & Rejected Bills**: Multi-select Bill Type filter, customizable export columns, Manual Treasury entry, Reject/Restore workflow, File Movement ZIP, Batch Sanction PDF, VB-G RAM-G `BILL DATA` Excel sync, and full JSON audit history.
- **`F6` Reports Center**: 11 lazy-loaded reports including Head-Wise HOA Report, VB-G RAM-G GP Allotment/Exp, GP Status Tracker, Pending Aging (`>3d` adjustable), EMD Released, PBA Beneficiaries, Bill-Wise Deductions, WBJIT MGNREGA, Unspent Allotments, Quarterly Challans, Allotment Surrender Planning, and SD Deduction & Surrender Ledger (strictly separated from EMD).
- **`F7` HOA Master** · **`F8` EB-02 Processed Bills Scanner** · **`F9` Settings, Multi-DDO Profiles, Users & Backups** · **`F10` Vendors Directory, Payment Ledger & Sec 194C / GST TDS Alerts**.

---

## Report Headers, Footers & Export Formats

- **Modern Color PDF & Classic B&W PDF** (both Typst desktop & pure-Rust Android/fallback):
  - Header line displays **`OFFICE NAME, OFFICE ADDRESS, OFFICE EMAIL ID`** from Settings (auto-omitting blank fields and wrapping long lines cleanly).
  - Footer displays your embedded **`SM` / `madgod` logo**, **`REPORT GENERATED BY <USER FULL NAME>`**, timestamp, and **`Page X of Y`**.
  - Free of `"DESIGNER REPORT"` / `"DESIGNER EDITION"` watermarks or labels.
- **All Excel Exports** (Full, Filtered, Dynamic, Multi-Sheet & Audit Pack):
  - Sheet banner & print footer use the same **`OFFICE NAME, OFFICE ADDRESS, OFFICE EMAIL ID`** header line.
  - Navy wrapped headers, Indian number grouping, live `=SUM(...)` totals, scoped AutoFilter, dynamic row heights, and **A4 Fit-to-1-Page-Wide** print setup.

---

## Keyboard Shortcuts

| Key | Action |
| --- | --- |
| `F1` – `F10` | Switch directly between modules |
| `Ctrl+T` / `Ctrl+W` | Open new in-window tab / Close active tab |
| `Ctrl+Tab` / `Ctrl+1..9` | Cycle tabs / Jump to tab # |
| `Ctrl+K` | Global Quick Search / Command Palette |
| `Ctrl+B` | Hide / Show Sidebar |
| `Alt+B` / `Alt+A` | Add Beneficiary row / Split Allotment charge (Bill Entry) |

---

## Data Storage, Backups & Security

- **Local Database**:
  - Windows: `%LOCALAPPDATA%\gov.wb\wbifms-desktop\data\wbifms.db`
  - Linux: `~/.local/share/wbifms-desktop/wbifms.db`
  - Android: App-private local data directory (`wbifms.db`)
- **Local-only credential files** (`gdrive_config.json`, `supabase_config.json`) are **never** included inside ZIP or Google Drive backups.
- **Security**: Localhost `127.0.0.1` origin guard, HttpOnly `SameSite=Lax` cookie sessions, PBKDF2-HMAC-SHA256 password hashing (100,000 rounds), strict RBAC enforcement, optional `WBENC2` AES-256-GCM cloud encryption, and versioned SQLite migrations (`PRAGMA user_version = 7`) with automatic pre-migration safety backups.

---

## Building from Source & Testing

```bash
# 1. Frontend deps, unit tests (Vitest) & production build (must run before cargo build!)
npm install
npm test
npm run build

# 2. Backend Rust tests & standalone desktop server
cargo test --manifest-path server/Cargo.toml
cargo build --release --bin wbifms-desktop --manifest-path server/Cargo.toml

# 3. Tauri v2 Desktop check
cargo check --manifest-path src-tauri/Cargo.toml
```

Tagging and pushing a version (`git tag -a vX.Y.Z -m "..." && git push origin vX.Y.Z`) automatically triggers [`.github/workflows/release.yml`](.github/workflows/release.yml) to build and publish Windows Browser Setup/Update, Windows Tauri Setup/Update, Linux (`.AppImage`, `.deb`, `.rpm`, binary), and permanently signed Android APK (Full + Update) release assets.

---

## Author & Support

- **Created by**: `madgod87`
- **GitHub**: https://github.com/madgod87/WBIFMS_DESKTOP_APP
- **WhatsApp**: `+91 7908181474`
