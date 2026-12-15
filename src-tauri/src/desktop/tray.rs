use std::sync::atomic::Ordering;

use serde::Serialize;
use tauri::menu::{MenuBuilder, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, CloseRequestApi, Emitter, Manager, WebviewWindow, Window};

use crate::desktop::windows_frame::set_webview_low_memory;
use crate::state::AppState;

const TRAY_ID: &str = "seeseetv-tray";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayActionEvent {
    pub action: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayVisibilityEvent {
    pub hidden: bool,
}

fn reveal_main_window(app: &AppHandle) -> Option<WebviewWindow> {
    let win = app.get_webview_window("main")?;
    set_webview_low_memory(&win, false);
    let _ = win.unminimize();
    let _ = win.show();
    let _ = win.set_focus();
    let _ = app.emit("window:tray_state", TrayVisibilityEvent { hidden: false });
    Some(win)
}

fn hide_main_window(app: &AppHandle, window: &WebviewWindow) {
    let _ = app.emit("window:tray_state", TrayVisibilityEvent { hidden: true });
    let _ = window.hide();
    set_webview_low_memory(window, true);
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = handle.state::<AppState>();
        state.ptz.shutdown_all().await;
        state.backchannel.shutdown_all().await;
    });
}

pub fn setup_tray(app: &App) -> tauri::Result<()> {
    let show_hide = MenuItem::with_id(app, "show_hide", "Show / Hide", true, None::<&str>)?;
    let toggle_pip =
        MenuItem::with_id(app, "toggle_pip", "Toggle Mini-Player", true, None::<&str>)?;
    let mute_all = MenuItem::with_id(app, "mute_all", "Mute All", true, None::<&str>)?;
    let snapshot_active = MenuItem::with_id(
        app,
        "snapshot_active",
        "Snapshot Active Camera",
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

    let menu = MenuBuilder::new(app)
        .item(&show_hide)
        .item(&toggle_pip)
        .separator()
        .item(&mute_all)
        .item(&snapshot_active)
        .separator()
        .item(&quit)
        .build()?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("SeeSeeTV")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = reveal_main_window(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show_hide" => {
                if let Some(win) = app.get_webview_window("main") {
                    let visible = win.is_visible().unwrap_or(false);
                    let minimized = win.is_minimized().unwrap_or(false);
                    if visible && !minimized {
                        hide_main_window(app, &win);
                    } else {
                        let _ = reveal_main_window(app);
                    }
                }
            }
            "toggle_pip" => {
                let _ = reveal_main_window(app);
                let _ = app.emit(
                    "tray:action",
                    TrayActionEvent {
                        action: "toggle_pip",
                    },
                );
            }
            "mute_all" => {
                let _ = app.emit(
                    "tray:action",
                    TrayActionEvent { action: "mute_all" },
                );
            }
            "snapshot_active" => {
                let _ = app.emit(
                    "tray:action",
                    TrayActionEvent {
                        action: "snapshot_active",
                    },
                );
            }
            "quit" => {
                let state = app.state::<AppState>();
                state.desktop.quitting.store(true, Ordering::SeqCst);
                if let Some(win) = app.get_webview_window("main") {
                    state
                        .desktop
                        .pip
                        .restore_if_active(&win, &state.desktop.hit_state);
                }
                app.exit(0);
            }
            _ => {}
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

pub fn handle_close_requested(window: &Window, api: &CloseRequestApi) {
    if window.label() != "main" {
        return;
    }
    let app = window.app_handle();
    let state = app.state::<AppState>();
    if state.desktop.quitting.load(Ordering::SeqCst) {
        return;
    }

    let close_to_tray = state
        .db
        .get_setting("close_to_tray")
        .ok()
        .flatten()
        .map(|v| v.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    if close_to_tray {
        api.prevent_close();
        if let Some(web_win) = app.get_webview_window("main") {
            hide_main_window(app, &web_win);
        }
    } else if let Some(web_win) = app.get_webview_window("main") {
        state
            .desktop
            .pip
            .restore_if_active(&web_win, &state.desktop.hit_state);
    }
}
