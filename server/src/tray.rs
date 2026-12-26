use crate::server_ctrl::ServerController;
use std::sync::Arc;

const ICON_PNG: &[u8] = include_bytes!("../icons/32x32.png");

fn copy_url_to_clipboard(url: &str) {
    match arboard::Clipboard::new() {
        Ok(mut cb) => {
            if let Err(err) = cb.set_text(url.to_string()) {
                eprintln!("Clipboard copy failed: {}", err);
            }
        }
        Err(err) => eprintln!("Failed accessing clipboard: {}", err),
    }
}

fn open_in_browser(url: &str) {
    if let Err(err) = open::that_detached(url) {
        eprintln!("Failed opening browser at {}: {}", url, err);
    }
}

fn decode_rgba_icon() -> (u32, u32, Vec<u8>) {
    let img = image::load_from_memory(ICON_PNG)
        .expect("Embedded 32x32.png icon is valid")
        .into_rgba8();
    let (w, h) = img.dimensions();
    (w, h, img.into_raw())
}

#[cfg(target_os = "windows")]
pub fn run_tray_loop(ctrl: Arc<ServerController>, _rt: &tokio::runtime::Runtime) {
    use std::ptr;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, TRUE, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIcon, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
        DestroyMenu, DispatchMessageW, GetCursorPos, GetMessageW, GetWindowLongPtrW,
        PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow,
        SetWindowLongPtrW, TrackPopupMenu, TranslateMessage, CREATESTRUCTW, CW_USEDEFAULT,
        GWLP_USERDATA, HICON, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, TPM_BOTTOMALIGN,
        TPM_LEFTALIGN, TPM_RETURNCMD, WM_CREATE, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP,
        WM_NCCREATE, WM_NULL, WM_RBUTTONUP, WNDCLASSW, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
    };

    const WM_TRAY_CALLBACK: u32 = 0x8000 + 42;
    const TRAY_UID: u32 = 1;
    const CMD_STATUS: usize = 1001;
    const CMD_OPEN: usize = 1002;
    const CMD_COPY: usize = 1003;
    const CMD_TOGGLE: usize = 1004;
    const CMD_RESTART: usize = 1005;
    const CMD_QUIT: usize = 1006;

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn create_hicon_from_png() -> HICON {
        let (w, h, mut rgba) = decode_rgba_icon();
        let row_bytes = ((w + 31) / 32) * 4;
        let mut and_mask = vec![0u8; (row_bytes * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                let a = rgba[idx + 3];
                if a == 0 {
                    let byte_idx = (y * row_bytes + x / 8) as usize;
                    let bit = 7 - (x % 8);
                    and_mask[byte_idx] |= 1 << bit;
                }
                rgba.swap(idx, idx + 2); // RGBA -> BGRA
            }
        }
        unsafe {
            CreateIcon(
                ptr::null_mut(),
                w as i32,
                h as i32,
                1,
                32,
                and_mask.as_ptr(),
                rgba.as_ptr(),
            )
        }
    }

    struct WinTrayState {
        ctrl: Arc<ServerController>,
        hicon: HICON,
        taskbar_created_msg: u32,
    }

    unsafe fn fill_nid(hwnd: HWND, hicon: HICON, tip: &str) -> NOTIFYICONDATAW {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_UID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_CALLBACK;
        nid.hIcon = hicon;
        let wide_tip = to_wide(tip);
        let max_len = nid.szTip.len().saturating_sub(1);
        for (dst, src) in nid.szTip.iter_mut().zip(wide_tip.iter().take(max_len)) {
            *dst = *src;
        }
        nid
    }

    unsafe fn add_or_update_tray(hwnd: HWND, state: &WinTrayState, add: bool) {
        let st = state.ctrl.status();
        let tip = format!(
            "WBIFMS Server ({}) — {}",
            if st.running { "Running" } else { "Stopped" },
            st.url
        );
        let mut nid = fill_nid(hwnd, state.hicon, &tip);
        let op = if add { NIM_ADD } else { NIM_MODIFY };
        if Shell_NotifyIconW(op, &mut nid) != TRUE && !add {
            let _ = Shell_NotifyIconW(NIM_ADD, &mut nid);
        }
    }

    unsafe fn show_context_menu(hwnd: HWND, state: &WinTrayState) {
        let st = state.ctrl.status();
        let hmenu = CreatePopupMenu();
        if hmenu.is_null() {
            return;
        }

        let status_lbl = to_wide(&format!(
            "Status: {} ({})",
            if st.running { "Running" } else { "Stopped" },
            st.url
        ));
        let open_lbl = to_wide("Open in Browser");
        let copy_lbl = to_wide(&format!("Copy URL ({})", st.url));
        let toggle_lbl = to_wide(if st.running { "Stop Server" } else { "Start Server" });
        let restart_lbl = to_wide("Restart Server");
        let quit_lbl = to_wide("Quit WBIFMS");

        AppendMenuW(hmenu, MF_STRING | MF_GRAYED, CMD_STATUS, status_lbl.as_ptr());
        AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(
            hmenu,
            if st.running { MF_STRING } else { MF_STRING | MF_GRAYED },
            CMD_OPEN,
            open_lbl.as_ptr(),
        );
        AppendMenuW(hmenu, MF_STRING, CMD_COPY, copy_lbl.as_ptr());
        AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(hmenu, MF_STRING, CMD_TOGGLE, toggle_lbl.as_ptr());
        AppendMenuW(hmenu, MF_STRING, CMD_RESTART, restart_lbl.as_ptr());
        AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(hmenu, MF_STRING, CMD_QUIT, quit_lbl.as_ptr());

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            hmenu,
            TPM_RETURNCMD | TPM_BOTTOMALIGN | TPM_LEFTALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            ptr::null(),
        ) as usize;
        // Required per Win32 docs so menu dismisses cleanly
        windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(hmenu);

        match cmd {
            CMD_OPEN => {
                let s = state.ctrl.status();
                if s.running {
                    open_in_browser(&s.url);
                }
            }
            CMD_COPY => {
                let s = state.ctrl.status();
                copy_url_to_clipboard(&s.url);
            }
            CMD_TOGGLE => {
                if state.ctrl.status().running {
                    state.ctrl.stop();
                } else if let Err(err) = state.ctrl.start() {
                    eprintln!("Failed starting server: {}", err);
                }
                add_or_update_tray(hwnd, state, false);
            }
            CMD_RESTART => {
                match state.ctrl.restart() {
                    Ok(s) => open_in_browser(&s.url),
                    Err(err) => eprintln!("Failed restarting server: {}", err),
                }
                add_or_update_tray(hwnd, state, false);
            }
            CMD_QUIT => {
                state.ctrl.stop();
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd;
                nid.uID = TRAY_UID;
                let _ = Shell_NotifyIconW(NIM_DELETE, &mut nid);
                PostQuitMessage(0);
            }
            _ => {}
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_NCCREATE {
            let cs = &*(lparam as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            return 1;
        }

        let ptr_val = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        if ptr_val == 0 {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let state = &*(ptr_val as *const WinTrayState);

        if msg == WM_CREATE {
            add_or_update_tray(hwnd, state, true);
            return 0;
        }

        if msg == state.taskbar_created_msg && state.taskbar_created_msg != 0 {
            add_or_update_tray(hwnd, state, true);
            return 0;
        }

        if msg == WM_TRAY_CALLBACK {
            let ev = (lparam as u32) & 0xFFFF;
            if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                let s = state.ctrl.status();
                if s.running {
                    open_in_browser(&s.url);
                }
            } else if ev == WM_RBUTTONUP {
                show_context_menu(hwnd, state);
            }
            return 0;
        }

        if msg == WM_DESTROY {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = TRAY_UID;
            let _ = Shell_NotifyIconW(NIM_DELETE, &mut nid);
            PostQuitMessage(0);
            return 0;
        }

        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    unsafe {
        let hinstance = GetModuleHandleW(ptr::null());
        let class_name = to_wide("WBIFMSTrayWindowClass");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance,
            lpszClassName: class_name.as_ptr(),
            ..std::mem::zeroed()
        };
        let reg = RegisterClassW(&wc);
        if reg == 0 {
            eprintln!("RegisterClassW failed: {}", std::io::Error::last_os_error());
        }

        let taskbar_msg_name = to_wide("TaskbarCreated");
        let taskbar_created_msg = RegisterWindowMessageW(taskbar_msg_name.as_ptr());
        let hicon = create_hicon_from_png();
        if hicon.is_null() {
            eprintln!("create_hicon_from_png failed: {}", std::io::Error::last_os_error());
        }

        let state = Box::new(WinTrayState {
            ctrl,
            hicon,
            taskbar_created_msg,
        });
        let state_ptr = Box::into_raw(state);

        let title = to_wide("WBIFMS Tray");
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            state_ptr as *const _,
        );

        if hwnd.is_null() {
            eprintln!("CreateWindowExW failed: {}", std::io::Error::last_os_error());
        } else {
            let mut msg: MSG = std::mem::zeroed();
            loop {
                let ret = GetMessageW(&mut msg, ptr::null_mut(), 0, 0);
                if ret <= 0 {
                    eprintln!("GetMessageW exited with {}: {}", ret, std::io::Error::last_os_error());
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        if !hicon.is_null() {
            DestroyIcon(hicon);
        }
        drop(Box::from_raw(state_ptr));
    }
}

#[cfg(target_os = "linux")]
pub fn run_tray_loop(ctrl: Arc<ServerController>, rt: &tokio::runtime::Runtime) {
    use ksni::menu::StandardItem;
    use ksni::{Icon as KsniIcon, MenuItem, Tray, TrayMethods};
    use tokio::sync::mpsc;

    enum TrayCmd {
        Toggle,
        Restart,
        Quit,
    }

    struct WbifmsTray {
        ctrl: Arc<ServerController>,
        tx: mpsc::UnboundedSender<TrayCmd>,
        argb_icon: KsniIcon,
    }

    impl Tray for WbifmsTray {
        fn id(&self) -> String {
            "in.gov.wb.wbifms-desktop".into()
        }

        fn title(&self) -> String {
            let st = self.ctrl.status();
            format!(
                "WBIFMS Server ({}) — {}",
                if st.running { "Running" } else { "Stopped" },
                st.url
            )
        }

        fn icon_pixmap(&self) -> Vec<KsniIcon> {
            vec![self.argb_icon.clone()]
        }

        fn activate(&mut self, _x: i32, _y: i32) {
            let st = self.ctrl.status();
            if st.running {
                open_in_browser(&st.url);
            }
        }

        fn menu(&self) -> Vec<MenuItem<Self>> {
            let st = self.ctrl.status();
            let toggle_label = if st.running {
                "Stop Server"
            } else {
                "Start Server"
            };
            vec![
                StandardItem {
                    label: format!(
                        "Status: {} ({})",
                        if st.running { "Running" } else { "Stopped" },
                        st.url
                    ),
                    enabled: false,
                    ..Default::default()
                }
                .into(),
                MenuItem::Separator,
                StandardItem {
                    label: "Open in Browser".into(),
                    enabled: st.running,
                    activate: Box::new(|this: &mut Self| {
                        let st = this.ctrl.status();
                        if st.running {
                            open_in_browser(&st.url);
                        }
                    }),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: format!("Copy Local IP ({})", st.url),
                    activate: Box::new(|this: &mut Self| {
                        let st = this.ctrl.status();
                        copy_url_to_clipboard(&st.url);
                    }),
                    ..Default::default()
                }
                .into(),
                MenuItem::Separator,
                StandardItem {
                    label: toggle_label.into(),
                    activate: Box::new(|this: &mut Self| {
                        let _ = this.tx.send(TrayCmd::Toggle);
                    }),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: "Restart Server".into(),
                    activate: Box::new(|this: &mut Self| {
                        let _ = this.tx.send(TrayCmd::Restart);
                    }),
                    ..Default::default()
                }
                .into(),
                MenuItem::Separator,
                StandardItem {
                    label: "Quit".into(),
                    activate: Box::new(|this: &mut Self| {
                        let _ = this.tx.send(TrayCmd::Quit);
                    }),
                    ..Default::default()
                }
                .into(),
            ]
        }
    }

    let (w, h, rgba) = decode_rgba_icon();
    // StatusNotifierItem expects ARGB32 network byte order (A, R, G, B)
    let mut argb = Vec::with_capacity(rgba.len());
    for px in rgba.as_chunks::<4>().0 {
        argb.push(px[3]);
        argb.push(px[0]);
        argb.push(px[1]);
        argb.push(px[2]);
    }

    let (tx, mut rx) = mpsc::unbounded_channel();
    let tray = WbifmsTray {
        ctrl: ctrl.clone(),
        tx,
        argb_icon: KsniIcon {
            width: w as i32,
            height: h as i32,
            data: argb,
        },
    };

    rt.block_on(async move {
        let handle = match tray.spawn().await {
            Ok(h) => Some(h),
            Err(err) => {
                eprintln!(
                    "System tray unavailable on this Linux session ({}). Running headless; press Ctrl+C to stop.",
                    err
                );
                None
            }
        };

        loop {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {
                    ctrl.stop_async().await;
                    break;
                }
                cmd = rx.recv() => {
                    match cmd {
                        Some(TrayCmd::Toggle) => {
                            if ctrl.status().running {
                                ctrl.stop_async().await;
                            } else if let Err(err) = ctrl.start_async().await {
                                eprintln!("Failed starting server: {}", err);
                            }
                            if let Some(h) = &handle {
                                let _ = h.update(|_| {}).await;
                            }
                        }
                        Some(TrayCmd::Restart) => {
                            match ctrl.restart_async().await {
                                Ok(st) => open_in_browser(&st.url),
                                Err(err) => eprintln!("Failed restarting server: {}", err),
                            }
                            if let Some(h) = &handle {
                                let _ = h.update(|_| {}).await;
                            }
                        }
                        Some(TrayCmd::Quit) | None => {
                            ctrl.stop_async().await;
                            break;
                        }
                    }
                }
            }
        }
    });
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn run_tray_loop(ctrl: Arc<ServerController>, rt: &tokio::runtime::Runtime) {
    rt.block_on(async {
        let _ = tokio::signal::ctrl_c().await;
        ctrl.stop();
    });
}
