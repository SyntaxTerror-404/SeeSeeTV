pub mod commands;
pub mod desktop;
pub mod error;
pub mod media;
pub mod models;
pub mod onvif;
pub mod state;
pub mod storage;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{Manager, RunEvent, WindowEvent};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

use desktop::tray::{handle_close_requested, setup_tray};
use desktop::windows_frame::{
    harden_webview, install_windows_frame, set_app_user_model_id, sync_window_theme,
};
use state::AppState;
use storage::{Database, KeyringCredentialStore};

const WINDOW_STATE_FLAGS: StateFlags = StateFlags::from_bits_truncate(
    StateFlags::SIZE.bits() | StateFlags::POSITION.bits() | StateFlags::MAXIMIZED.bits(),
);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    set_app_user_model_id();

    let app = tauri::Builder::default()
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(WINDOW_STATE_FLAGS)
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            let db_path = app_data_dir.join("seeseetv.db");
            let db = Arc::new(Database::open(&db_path)?);
            let credentials = Arc::new(KeyringCredentialStore::new());
            let app_state = AppState::new(Arc::clone(&db), credentials);
            let hit_state = Arc::clone(&app_state.desktop.hit_state);
            app.manage(app_state);

            if let Some(main_win) = app.get_webview_window("main") {
                install_windows_frame(&main_win, hit_state);
                harden_webview(&main_win);
                let saved_theme = db
                    .get_setting("theme")
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| "dark".to_string());
                let _ = sync_window_theme(&main_win, &saved_theme);
            }

            setup_tray(app)?;
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                handle_close_requested(window, api);
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } if window.label() == "main" => {
                let border = (6.0 * scale_factor).round().clamp(4.0, 16.0) as i32;
                window
                    .app_handle()
                    .state::<AppState>()
                    .desktop
                    .hit_state
                    .resize_border_px
                    .store(border, Ordering::SeqCst);
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            commands::cameras::list_cameras,
            commands::cameras::save_camera,
            commands::cameras::delete_camera,
            commands::cameras::reorder_cameras,
            commands::cameras::get_settings,
            commands::cameras::set_setting,
            commands::discovery::discover_onvif_cameras,
            commands::discovery::probe_camera_connection,
            commands::stream::stream_start,
            commands::stream::stream_stop,
            commands::stream::stream_switch_profile,
            commands::stream::set_host_hevc_support,
            commands::stream::talkback_start,
            commands::stream::talkback_send_audio,
            commands::stream::talkback_stop,
            commands::ptz::ptz_move,
            commands::ptz::ptz_stop,
            commands::ptz::ptz_list_presets,
            commands::ptz::ptz_save_preset,
            commands::ptz::ptz_goto_preset,
            commands::ptz::ptz_remove_preset,
            commands::ptz::ptz_list_tours,
            commands::ptz::ptz_save_tour,
            commands::ptz::ptz_delete_tour,
            commands::ptz::ptz_tour_start,
            commands::ptz::ptz_tour_stop,
            commands::imaging::imaging_get,
            commands::imaging::imaging_set,
            commands::imaging::imaging_reset,
            commands::imaging::device_get_info,
            commands::imaging::device_sync_time,
            commands::imaging::device_reboot,
            commands::capture::capture_snapshot,
            commands::capture::capture_read_snapshot,
            commands::capture::capture_open_folder,
            commands::capture::recording_start,
            commands::capture::recording_stop,
            commands::playback::replay_list_segments,
            commands::playback::replay_start,
            commands::playback::replay_seek,
            commands::playback::replay_set_speed,
            commands::playback::replay_set_paused,
            commands::playback::replay_stop,
            commands::window::window_toggle_pip,
            commands::window::window_set_theme,
            commands::window::window_set_max_button_rect,
            commands::window::window_set_fullscreen_state,
            commands::window::window_get_app_version,
            commands::window::updater_check,
            commands::window::updater_install,
        ])
        .build(tauri::generate_context!())
        .expect("error while building SeeSeeTV");

    let exit_ready = Arc::new(AtomicBool::new(false));
    let cleanup_started = Arc::new(AtomicBool::new(false));

    app.run(move |app_handle, event| {
        match event {
            RunEvent::ExitRequested { api, .. } => {
                if !exit_ready.load(Ordering::SeqCst) {
                    api.prevent_exit();
                    if !cleanup_started.swap(true, Ordering::SeqCst) {
                        let handle = app_handle.clone();
                        let exit_ready_flag = Arc::clone(&exit_ready);
                        let state = handle.state::<AppState>();
                        if let Some(win) = handle.get_webview_window("main") {
                            state
                                .desktop
                                .pip
                                .restore_if_active(&win, &state.desktop.hit_state);
                        }
                        let _ = handle.save_window_state(WINDOW_STATE_FLAGS);
                        tauri::async_runtime::spawn(async move {
                            let state = handle.state::<AppState>();
                            state.recorder.finalize_all().await;
                            state.replay.shutdown_all().await;
                            state.backchannel.shutdown_all().await;
                            state.ptz.shutdown_all().await;
                            state.media.shutdown_all().await;
                            exit_ready_flag.store(true, Ordering::SeqCst);
                            handle.exit(0);
                        });
                    }
                }
            }
            RunEvent::Exit if !cleanup_started.swap(true, Ordering::SeqCst) => {
                let state = app_handle.state::<AppState>();
                if let Some(win) = app_handle.get_webview_window("main") {
                    state
                        .desktop
                        .pip
                        .restore_if_active(&win, &state.desktop.hit_state);
                }
                let _ = app_handle.save_window_state(WINDOW_STATE_FLAGS);
                tauri::async_runtime::block_on(async {
                    state.recorder.finalize_all().await;
                    state.replay.shutdown_all().await;
                    state.backchannel.shutdown_all().await;
                    state.ptz.shutdown_all().await;
                    state.media.shutdown_all().await;
                });
            }
            _ => {}
        }
    });
}
