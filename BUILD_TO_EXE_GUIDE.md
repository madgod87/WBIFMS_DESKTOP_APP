# Cross-Platform Build Guide (Windows `.exe` & Linux Binary)

This guide explains how to compile `wbifms-desktop` into a single, self-contained, offline executable for **Windows** and **Linux** (no WebView2, no GTK dev packages, and no runtime dependencies required).

---

## Prerequisites

1. **Rust Toolchain (`rustup` + `cargo`)**: https://rustup.rs/
   - **Windows**: Also install **Microsoft Visual Studio C++ Build Tools** (*Desktop development with C++*).
   - **Linux**: Standard C compiler (`gcc` / `build-essential`) for building bundled SQLite (`rusqlite`). No GTK, WebKit, or AppIndicator dev libraries are required.
2. **Node.js (20 LTS or 22 LTS)**: https://nodejs.org/
3. **(Optional) Typst Binary for instant PDF compilation**: https://github.com/typst/typst/releases
   - Place `typst.exe` (Windows) or `typst` (Linux) beside the compiled binary, add it to `PATH`, or configure its path in **Settings & Backup**.
   - Even without `typst`, the browser's **Print / Save PDF** preview works out of the box.

---

## Build Steps (Windows & Linux)

### 1. Build the React Frontend (`dist/`)
From the project root:
```bash
npm install
npm run build
```
The compiled static assets in `dist/` are embedded directly into the Rust binary at compile time via `rust-embed`.

### 2. Compile the Single Release Binary
```bash
cd server
cargo build --release
```

### 3. Output Binaries
- **Windows**: `server\target\release\wbifms-desktop.exe`
- **Linux**: `server/target/release/wbifms-desktop`

Copy that single executable (plus optionally `typst.exe` / `typst` in the same directory) to any Windows 10/11 or Linux machine and run it.

---

## Runtime Behavior
1. Starts an offline local HTTP server on `http://127.0.0.1:18475` (automatically picking `18476..18495` if `18475` is busy).
2. Opens the application automatically in your default web browser.
3. Places an icon in the **System Tray** with:
   - **Status** (`Running` / `Stopped` + URL)
   - **Open in Browser**
   - **Copy Local IP** (copies `http://127.0.0.1:<port>` to clipboard)
   - **Stop Server** / **Start Server**
   - **Restart Server**
   - **Quit**
4. Database & Bill Output Locations:
   - **SQLite Database (`wbifms.db`)**:
     - Windows: `%LOCALAPPDATA%\gov.wb\wbifms-desktop\data\wbifms.db`
     - Linux: `~/.local/share/wbifms-desktop/wbifms.db`
   - **Default Bill Output Directory**: `~/Documents/WBIFMS_Bills` (configurable in **Settings & Backup**).

---

## Customizing Sanction Order Templates Without Recompiling
Create a `_templates` folder inside your configured Bill Output Base Directory (e.g. `~/Documents/WBIFMS_Bills/_templates/`), copy `templates/sanction_standard.typ` and/or `templates/sanction_emd.typ` into it, and edit them directly.
