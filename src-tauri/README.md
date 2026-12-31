# WBIFMS Desktop — Tauri v2 Shell

Wraps the existing offline-first **Axum + SQLite** backend (`../server` as `wbifms_desktop_lib`) inside a native desktop window (no external browser needed).

## Features
- **Native desktop window**: Starts at `1320×840` (min `760×540`), resizable, centered, with custom app icon and graceful server shutdown on exit.
- **In-app Multi-Tab Workspace (`?shell=1`)**:
  - Open new tabs with **`+`** or **`Ctrl+T`**, close with **`×`**, middle-click, or **`Ctrl+W`**, cycle with **`Ctrl+Tab` / `Ctrl+Shift+Tab`**, jump with **`Ctrl+1..9`**.
  - Clicking **"Open in New Tab"** links inside Sidebar or Reports opens directly as a new in-app tab instead of launching an external browser.
  - Pop any tab out into a **separate native window** using the pop-out icon on hover.
  - Each tab keeps independent state and auto-syncs mutations/Undo across tabs via `BroadcastChannel`.
- **Custom Download Folder**:
  - Configured in **Settings & Backup (`F9`) → Download Folder for Exports**.
  - Includes a native OS **Browse...** folder picker dialog (via `tauri-plugin-dialog`), **Open Folder**, and **Reset** buttons.
  - When set, all Excel, PDF, Sanction Order, Audit Pack, and backup exports save directly to that folder (auto-numbering filename collisions).
- **Responsive Layout**:
  - On narrow/tablet windows (`< 1024px`), the sidebar behaves as a slide-over drawer with backdrop and top toolbar controls wrap cleanly.

## Prerequisites
- **Rust stable** + Cargo
- **Node.js 20+**
- **Windows**: Microsoft Edge WebView2 Runtime (pre-installed on Windows 10/11)
- **Linux (Ubuntu/Debian)**:
  ```bash
  sudo apt-get update && sudo apt-get install -y \
    libwebkit2gtk-4.1-dev build-essential curl wget file \
    libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
  ```

## Building & Running
First build the frontend so `../dist` is populated (required by `rust-embed` inside `server/`):
```bash
npm ci
npm run build
```

Then build or run the Tauri desktop app:
```bash
cargo install tauri-cli --locked   # one-time setup
cargo tauri dev                    # run desktop window in dev mode
cargo tauri build                  # build native installer / executable
```
