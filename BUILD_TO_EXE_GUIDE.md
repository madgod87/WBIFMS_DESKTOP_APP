# Step-by-Step Guide: Converting `wbifms-desktop` to a Windows `.exe`

Follow these steps on a Windows 10 or Windows 11 PC to compile the source code into a standalone `.exe` and Windows installer (`.exe` NSIS Setup & `.msi`).

---

## Step 1: Install Build Prerequisites (One-Time Setup)

1. **Microsoft Visual Studio C++ Build Tools** (required by Rust on Windows)
   - Download **Build Tools for Visual Studio** from: https://visualstudio.microsoft.com/visual-cpp-build-tools/
   - Run the installer and check **"Desktop development with C++"** (make sure MSVC v143+ and Windows 10/11 SDK are selected).
   - Restart your PC if prompted.

2. **Rust Toolchain (`rustup` + `cargo`)**
   - Download and run `rustup-init.exe` from: https://rustup.rs/
   - Choose option `1` (default installation, `x86_64-pc-windows-msvc`).
   - Open a new PowerShell window and verify:
     ```powershell
     rustc --version
     cargo --version
     ```

3. **Node.js (LTS)**
   - Download Node.js 20 LTS or 22 LTS from: https://nodejs.org/
   - Verify in PowerShell:
     ```powershell
     node --version
     npm --version
     ```

4. **WebView2 Runtime**
   - Already pre-installed on Windows 11 and updated Windows 10 PCs. Nothing to install unless targeting older Windows 10 machines (Tauri automatically embeds the tiny WebView2 bootstrapper in the installer).

5. **(Optional, Recommended) Typst Binary for <50ms Sanction Order PDFs**
   - Download `typst-x86_64-pc-windows-msvc.zip` from: https://github.com/typst/typst/releases
   - Extract `typst.exe`. You can either:
     - Place `typst.exe` in the same folder as the compiled `wbifms-desktop.exe` (auto-detected!), OR
     - Add its folder to Windows `PATH`, OR
     - Select it inside the app under **Settings & Backup -> Typst Executable Path**.
   - Even without `typst.exe`, the app's built-in **Print Preview -> Print / Save PDF** works immediately via WebView2.

---

## Step 2: Extract the Project & Install Frontend Packages

Unzip `wbifms-desktop.zip` to a short path with no spaces (for example `C:\Projects\wbifms-desktop`), then open PowerShell inside that folder:

```powershell
cd C:\Projects\wbifms-desktop
npm install
```

---

## Step 3: Run & Test in Development Mode

```powershell
npm run tauri dev
```
- The first compile downloads Rust crates and compiles bundled SQLite (takes ~2–4 minutes). Subsequent builds take just a few seconds.
- Test importing `scripts\sample_allotments.csv` from **Allotment Importer (F2)** to verify Closing Balances, Bill Entry, Sanction PDF preview, and Excel exports right away.

---

## Step 4: Compile the Production `.exe` & Installer

Run:
```powershell
npm run tauri build
```

When compilation finishes, Tauri outputs **three ready-to-use Windows binaries**:

1. **Standalone Portable `.exe`** (single ~10–15 MB executable, zero installer needed):
   ```
   src-tauri\target\release\wbifms-desktop.exe
   ```
   Copy `wbifms-desktop.exe` (and optionally `typst.exe` beside it) to any office Windows 10/11 PC and double-click to run.

2. **Windows NSIS Setup Installer (`.exe`)** (creates Start Menu & Desktop shortcuts):
   ```
   src-tauri\target\release\bundle\nsis\WBIFMS Bill & Allotment Manager_1.0.0_x64-setup.exe
   ```

3. **Windows MSI Installer (`.msi`)** (for IT/office deployment):
   ```
   src-tauri\target\release\bundle\msi\WBIFMS Bill & Allotment Manager_1.0.0_x64_en-US.msi
   ```

---

## Step 5: Customizing Sanction Order Templates Without Recompiling

If your office changes letterhead or wording later, you don't need to recompile the `.exe`:
1. Create a folder named `_templates` inside your configured Bill Output Base Directory (default: `D:\WBIFMS_Bills\_templates\`).
2. Copy `templates\sanction_standard.typ` and/or `templates\sanction_emd.typ` into `D:\WBIFMS_Bills\_templates\`.
3. Edit the `.typ` files in Notepad/VS Code — the app automatically picks up your custom templates at runtime.

---

## Troubleshooting Common Build Errors

| Issue | Fix |
|---|---|
| `link.exe not found` | Install Visual Studio C++ Build Tools with **Desktop development with C++** and reopen PowerShell. |
| `npm run tauri` fails with TypeScript errors | Ensure Node.js >= 18 and run `npm install` cleanly. |
| Windows Defender SmartScreen warning on another PC | Click **More info -> Run anyway** (unsigned locally-built `.exe`). For internal office rollouts, you can sign the `.exe` with a code-signing certificate or add an exclusion. |
| WBIFMS PDF rows didn't parse automatically | Run `cd src-tauri && cargo run --bin test_pdf_parser -- "path\to\ddoWiseAllotment.pdf"` to inspect the raw text extraction order and adjust regex patterns in `src-tauri/src/pdf_parser.rs`. |
