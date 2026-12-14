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
    use std::sync::atomic::{AtomicBool, Ordering};
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE, WM_QUIT,
    };

    let (w, h, rgba) = decode_rgba_icon();
    let icon = Icon::from_rgba(rgba, w, h).expect("Valid RGBA tray icon");

    let initial = ctrl.status();
    let status_item = MenuItem::new(
        format!(
            "Status: {} ({})",
            if initial.running { "Running" } else { "Stopped" },
            initial.url
        ),
        false,
        None,
    );
    let open_item = MenuItem::new("Open in Browser", initial.running, None);
    let copy_item = MenuItem::new(format!("Copy Local IP ({})", initial.url), true, None);
    let toggle_item = MenuItem::new(
        if initial.running {
            "Stop Server"
        } else {
            "Start Server"
        },
        true,
        None,
    );
    let restart_item = MenuItem::new("Restart Server", true, None);
    let quit_item = MenuItem::new("Quit", true, None);

    let menu = Menu::new();
    let _ = menu.append_items(&[
        &status_item,
        &PredefinedMenuItem::separator(),
        &open_item,
        &copy_item,
        &PredefinedMenuItem::separator(),
        &toggle_item,
        &restart_item,
        &PredefinedMenuItem::separator(),
        &quit_item,
    ]);

    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip(format!("WBIFMS Server — {}", initial.url))
        .with_icon(icon)
        .build()
        .expect("Failed creating Windows system tray icon");

    let refresh_menu = || {
        let st = ctrl.status();
        status_item.set_text(format!(
            "Status: {} ({})",
            if st.running { "Running" } else { "Stopped" },
            st.url
        ));
        open_item.set_enabled(st.running);
        copy_item.set_text(format!("Copy Local IP ({})", st.url));
        toggle_item.set_text(if st.running {
            "Stop Server"
        } else {
            "Start Server"
        });
        let _ = tray.set_tooltip(Some(format!(
            "WBIFMS Server ({}) — {}",
            if st.running { "Running" } else { "Stopped" },
            st.url
        )));
    };

    let should_quit = AtomicBool::new(false);

    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while !should_quit.load(Ordering::Relaxed) {
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    should_quit.store(true, Ordering::Relaxed);
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = ev
                {
                    let st = ctrl.status();
                    if st.running {
                        open_in_browser(&st.url);
                    }
                }
            }

            while let Ok(ev) = MenuEvent::receiver().try_recv() {
                if ev.id == open_item.id() {
                    let st = ctrl.status();
                    if st.running {
                        open_in_browser(&st.url);
                    }
                } else if ev.id == copy_item.id() {
                    let st = ctrl.status();
                    copy_url_to_clipboard(&st.url);
                } else if ev.id == toggle_item.id() {
                    if ctrl.status().running {
                        ctrl.stop();
                    } else if let Err(err) = ctrl.start() {
                        eprintln!("Failed starting server: {}", err);
                    }
                    refresh_menu();
                } else if ev.id == restart_item.id() {
                    match ctrl.restart() {
                        Ok(st) => open_in_browser(&st.url),
                        Err(err) => eprintln!("Failed restarting server: {}", err),
                    }
                    refresh_menu();
                } else if ev.id == quit_item.id() {
                    ctrl.stop();
                    should_quit.store(true, Ordering::Relaxed);
                    break;
                }
            }

            std::thread::sleep(std::time::Duration::from_millis(25));
        }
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
