//! Synso desktop app: the Tauri v2 shell over the [`synso_core`] engine.
//!
//! Assembly (see `state.rs` for the engine options and the dev fixture
//! override): `run` opens the engine at `<app_data_dir>/synso.db`, starts
//! the explicit filesystem watcher, subscribes to the engine's event
//! channel and spawns the forwarder thread that re-emits engine events to
//! the webview (`events.rs`). The webview talks to the engine only through
//! the IPC commands in `commands.rs` — the app depends on the engine; the
//! engine never depends on Tauri.
//!
//! Desktop shell (Task 19): a file logger (`logging.rs`) captures every
//! `log` line — the engine's errors included — under
//! `<app_data_dir>/logs/`; the built-in tray (`tray.rs`) owns the
//! open/quick/rescan/settings/quit menu, and closing the main window
//! hides to the tray instead of exiting; OS autostart mirrors
//! `Settings.autostart` at startup; a second launch hands over to the
//! running instance (single-instance plugin) instead of starting a second
//! engine.

mod commands;
mod doublectrl;
mod events;
mod logging;
mod memlog;
mod quick;
mod state;
mod tray;

use tauri::Manager;
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        // Single instance FIRST (plugin docs): the second process must be
        // waved off before any other plugin does work. The existing app
        // shows + focuses its main window (visible again if hidden).
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main(app);
        }))
        // Open/reveal (Task 15) goes through the official opener plugin —
        // default-app open and Explorer select, cross-platform.
        .plugin(tauri_plugin_opener::init())
        // OS launch-at-startup registration (Task 19); the value comes
        // from settings in `setup` below (and the settings panel's live
        // switch through the `autostart_set` command).
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        // Native dialogs (Task 19): the mid-scan quit confirmation.
        .plugin(tauri_plugin_dialog::init())
        // Clipboard writes (capacity map's copy-path button).
        .plugin(tauri_plugin_clipboard_manager::init())
        // Global shortcut for the quick window; registration itself
        // happens in `quick::init` from the user's settings spelling,
        // and live re-registration in `quick::set_shortcut`.
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            // Logging FIRST, so every later line — engine open included —
            // lands in the file. Never fatal: an unopenable log degrades
            // to the stdout mirror (debug builds).
            let data_dir = app.path().app_data_dir()?;
            logging::init(&data_dir.join("logs"));

            // DB path = app_data_dir/synso.db, directory created on demand.
            std::fs::create_dir_all(&data_dir)?;
            let db_path = data_dir.join("synso.db");

            let app_state = state::AppState::open(&db_path)?;
            // Subscribe BEFORE anything can fire, so no event is missed.
            let engine_events = app_state.engine.subscribe();
            // The watcher is EXPLICIT in the engine: the app wants live
            // updates, so start it right away. Failure is logged, not
            // fatal — Synso stays usable without FsChanged refreshes.
            if let Err(err) = app_state.engine.start_watcher() {
                log::warn!("synso: failed to start the filesystem watcher: {err}");
            }
            app.manage(app_state);
            events::spawn_forwarder(app.handle().clone(), engine_events);
            // Memory sampler (v1.1 Task 6): one log line per minute,
            // working set + commit next to engine stats.
            memlog::spawn(std::sync::Arc::clone(
                &app.state::<state::AppState>().engine,
            ));

            // Quick window: placement, focus-loss hide, global shortcut
            // (reads settings, so after `app.manage`).
            quick::init(app.handle());
            // Double-Ctrl summon (v1.2 user request), always on; the
            // configured combo stays registered as the fallback.
            // Windows-only (see doublectrl::spawn docs: rdev macOS
            // event tap trips a GCD queue assertion on first key press).
            #[cfg(windows)]
            doublectrl::spawn(app.handle().clone());

            // Tray: icon + the five-item menu (best-effort — a failed
            // tray leaves the app running window-only, logged loudly).
            if let Err(err) = tray::init(app.handle()) {
                log::error!("synso: tray init failed (app continues without it): {err}");
            }

            // Closing the main window hides to the tray — never exits
            // (the brief: 关闭主窗 = 隐藏至托盘). The only real exit is the
            // tray menu's 退出 (`tray::quit`, with the mid-scan confirm).
            if let Some(win) = app.get_webview_window(tray::MAIN_WINDOW_LABEL) {
                let hide_target = win.clone();
                win.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = hide_target.hide();
                    }
                });
            }

            // Frameless main window (v1 UI Task 2): native hit-testing so
            // drag / double-click maximize / Win11 Snap Layouts survive
            // `decorations: false` (geometry mirrors TitleBar.svelte).
            #[cfg(windows)]
            if let Some(win) = app.get_webview_window(tray::MAIN_WINDOW_LABEL) {
                if let Ok(hwnd) = win.hwnd() {
                    win_hittest::install(hwnd);
                    // WebView2's Chromium child windows are created
                    // asynchronously, often AFTER setup returns — the
                    // first EnumChildWindows can find none of them. A
                    // delayed re-install reaches them; same SUBCLASS_ID
                    // per hwnd makes the second pass a replace, not a
                    // stack. (HWND is a raw pointer: cross the thread
                    // boundary as an integer — the window outlives us.)
                    let raw = hwnd.0 as usize;
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(1500));
                        win_hittest::install(windows::Win32::Foundation::HWND(
                            raw as *mut core::ffi::c_void,
                        ));
                    });
                }
            }

            // Autostart reflection (ruling 3): align the OS registration
            // with the persisted setting (default on since the wizard).
            // Best-effort: a registry failure logs and moves on.
            {
                let want = app.state::<state::AppState>().engine.settings().autostart;
                let launcher = app.autolaunch();
                let have = launcher.is_enabled().unwrap_or(false);
                if want != have {
                    let outcome = if want {
                        launcher.enable()
                    } else {
                        launcher.disable()
                    };
                    if let Err(err) = outcome {
                        log::warn!("synso: aligning OS autostart to {want} failed: {err}");
                    } else {
                        log::info!("synso: OS autostart aligned to {want}");
                    }
                }
            }

            #[cfg(debug_assertions)]
            dev_autoscan(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::engine_stats,
            commands::start_full_scan,
            commands::settings_get,
            commands::tier_stats,
            commands::file_detail,
            commands::settings_set,
            commands::set_shortcut,
            commands::autostart_set,
            commands::list_volumes,
            commands::search,
            commands::browse,
            commands::browse_total,
            commands::rail_counts,
            commands::library_stats,
            commands::parse_preview,
            commands::open_path,
            commands::reveal_path,
            commands::quick_show,
            commands::quick_hide,
            commands::quick_info,
            commands::quick_show_query,
            commands::dedup_start,
            commands::dedup_state,
            commands::dedup_groups,
            commands::dedup_cancel,
            commands::delete_to_trash,
            commands::size_tree,
            commands::volume_overlay,
            commands::reveal_index_path,
            commands::pick_folder
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application");
    // Heat persistence (热度跨重启) — flush the heat table on the way out.
    // `build` + `app.run` (instead of the builder's `.run`) exposes the run
    // event stream; `persist_heat_on_exit` try-locks the store, so a busy
    // engine skips the flush rather than block shutdown.
    app.run(|app, event| {
        if let tauri::RunEvent::ExitRequested { .. } = event {
            if let Some(state) = app.try_state::<state::AppState>() {
                state.engine.persist_heat_on_exit();
            }
        }
    });
}

/// Dev convenience (debug builds only): with `SYNSO_DEV_ROOT` set, run one
/// full scan right after launch so `tauri dev` immediately shows real
/// numbers for the fixture directory. Release builds never auto-scan.
#[cfg(debug_assertions)]
fn dev_autoscan(app: &tauri::App) {
    let fixture = std::env::var("SYNSO_DEV_ROOT").is_ok_and(|v| !v.trim().is_empty());
    if fixture {
        if let Some(state) = app.try_state::<state::AppState>() {
            state.engine.start_full_scan();
        }
    }
}

// ── Frameless title bar hit-testing (v1 UI plan 1 · Task 2, spec §4) ──
// With `decorations: false` Windows sees no caption: no native drag, no
// double-click maximize, no Win11 Snap Layouts. The `data-tauri-drag-region`
// fallback covers drag on every platform, but Snap needs REAL non-client
// hit codes — so the webview window (and the top-level window, whichever
// the cursor message lands on first) get a subclass answering WM_NCHITTEST
// from TitleBar's geometry.

/// TitleBar band height in CSS px — keep in sync with
/// `ui/src/shell/TitleBar.svelte` (`TITLEBAR_H`).
#[cfg(windows)]
pub const TITLEBAR_H: f32 = 40.0;
/// Reserved band LEFT of the three window buttons for trailing TitleBar
/// controls (the quick-search button): the hit-test leaves it to the
/// webview so clicks there don't turn into window drags (final review
/// #2). Keep in sync with TitleBar's trailing slot width budget.
#[cfg(windows)]
pub const TITLEBAR_TRAILING_W: f32 = 160.0;
/// One title-bar window button width in CSS px — sync with
/// `ui/src/shell/TitleBar.svelte` (`TITLEBAR_BTN_W`).
#[cfg(windows)]
pub const TITLEBAR_BTN_W: f32 = 46.0;

#[cfg(windows)]
mod win_hittest {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumChildWindows, GetAncestor, GetClassNameW, GetWindowRect, GA_ROOT, HTCAPTION, HTCLIENT,
        HTMAXBUTTON, WM_NCHITTEST, WNDENUMPROC,
    };

    const SUBCLASS_ID: usize = 0x5359_4E53; // "SYNS"

    /// Installs the hit-test subclass on the window AND its WebView2 child
    /// (the mouse message often lands on the child first — the webview
    /// covers the whole client area). Geometry is always computed against
    /// the ROOT window, so it is identical whichever hwnd asks.
    pub fn install(root: HWND) {
        unsafe {
            let mut ok = SetWindowSubclass(root, Some(subclass_proc), SUBCLASS_ID, 0).as_bool();
            // Subclass every Chromium-widget descendant: the WebView2 host
            // is `Chrome_WidgetWin_*`, and the exact level the cursor
            // message reaches varies by WebView2 version.
            let mut targets: Vec<HWND> = Vec::new();
            let lparam = LPARAM(&mut targets as *mut _ as isize);
            let proc: WNDENUMPROC = Some(enum_proc);
            let _ = EnumChildWindows(Some(root), proc, lparam);
            for hwnd in targets {
                ok |= SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, 0).as_bool();
            }
            if ok {
                log::info!("synso: titlebar hit-test subclass installed");
            } else {
                log::warn!(
                    "synso: SetWindowSubclass failed — drag falls back to the JS drag region"
                );
            }
        }
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
        let mut name = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut name);
        let name = String::from_utf16_lossy(&name[..len.max(0) as usize]);
        if name.starts_with("Chrome_WidgetWin_") {
            let targets = &mut *(lparam.0 as *mut Vec<HWND>);
            targets.push(hwnd);
        }
        windows::core::BOOL(1) // keep enumerating
    }

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        if msg == WM_NCHITTEST {
            // Screen coords packed as two signed 16-bit values.
            let x = (lparam.0 & 0xFFFF) as u16 as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
            // Geometry against the ROOT window regardless of which
            // descendant received the message.
            let root = GetAncestor(hwnd, GA_ROOT);
            let base = if root.0.is_null() { hwnd } else { root };
            let mut rect = RECT::default();
            if GetWindowRect(base, &mut rect).is_ok() {
                let dpi = GetDpiForWindow(base);
                let scale = dpi as f32 / 96.0;
                let bar_h = (super::TITLEBAR_H * scale) as i32;
                let btn_w = (super::TITLEBAR_BTN_W * scale) as i32;
                let trail_w = (super::TITLEBAR_TRAILING_W * scale) as i32;
                if let Some(hit) = classify(
                    x - rect.left,
                    y - rect.top,
                    rect.right - rect.left,
                    bar_h,
                    btn_w,
                    trail_w,
                ) {
                    return LRESULT(hit as isize);
                }            }
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }

    /// Pure geometry → hit code. `None` = not ours (below the title bar or
    /// outside the window): fall through to the default handler so the
    /// webview keeps normal mouse behavior. `trail_w` is the reserved
    /// control band left of the window buttons (quick-search et al.) —
    /// the webview owns it, or its clicks become drags.
    fn classify(
        local_x: i32,
        local_y: i32,
        width: i32,
        bar_h: i32,
        btn_w: i32,
        trail_w: i32,
    ) -> Option<u32> {
        if local_x < 0 || local_y < 0 || local_y >= bar_h {
            return None;
        }
        // Three buttons flush right: [min][max][close].
        let in_max = local_x >= width - 2 * btn_w && local_x < width - btn_w;
        if in_max {
            return Some(HTMAXBUTTON);
        }
        if local_x >= width - 3 * btn_w {
            return Some(HTCLIENT); // min/close: the webview owns them
        }
        if local_x >= width - 3 * btn_w - trail_w {
            return Some(HTCLIENT); // trailing controls: the webview owns them
        }
        Some(HTCAPTION)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        // 1000px window, 40px bar, 46px buttons → bands:
        // [0,862) caption · [862,908) min · [908,954) max · [954,1000) close
        #[test]
        fn caption_in_bar_left_of_buttons() {
            assert_eq!(classify(10, 10, 1000, 40, 46, 160), Some(HTCAPTION));
            assert_eq!(classify(500, 39, 1000, 40, 46, 160), Some(HTCAPTION));
        }

        #[test]
        fn max_button_band_is_htmaxbutton() {
            assert_eq!(classify(908, 10, 1000, 40, 46, 160), Some(HTMAXBUTTON));
            assert_eq!(classify(920, 5, 1000, 40, 46, 160), Some(HTMAXBUTTON));
            assert_eq!(classify(953, 39, 1000, 40, 46, 160), Some(HTMAXBUTTON));
        }

        #[test]
        fn min_and_close_buttons_stay_client() {
            assert_eq!(classify(870, 10, 1000, 40, 46, 160), Some(HTCLIENT));
            assert_eq!(classify(980, 10, 1000, 40, 46, 160), Some(HTCLIENT));
        }

        #[test]
        fn trailing_controls_band_stays_client() {
            // The trailing slot (quick-search button) sits left of the
            // three window buttons; the native hit-test must NOT claim
            // it as caption or the click becomes a window drag.
            assert_eq!(classify(1000 - 3 * 46 - 10, 10, 1000, 40, 46, 160), Some(HTCLIENT));
            assert_eq!(classify(1000 - 3 * 46 - 155, 20, 1000, 40, 46, 160), Some(HTCLIENT));
            // Just left of the trailing band is still caption.
            assert_eq!(classify(1000 - 3 * 46 - 165, 10, 1000, 40, 46, 160), Some(HTCAPTION));
        }

        #[test]
        fn below_bar_and_outside_fall_through() {
            assert_eq!(classify(500, 40, 1000, 40, 46, 160), None);
            assert_eq!(classify(500, 400, 1000, 40, 46, 160), None);
            assert_eq!(classify(-5, 10, 1000, 40, 46, 160), None);
        }
    }
}
