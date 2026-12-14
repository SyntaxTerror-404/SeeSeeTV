pub mod commands;
pub mod error;
pub mod media;
pub mod models;
pub mod onvif;
pub mod state;
pub mod storage;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{Manager, RunEvent};

use state::AppState;
use storage::{Database, KeyringCredentialStore};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            let db_path = app_data_dir.join("seeseetv.db");
            let db = Arc::new(Database::open(&db_path)?);
            let credentials = Arc::new(KeyringCredentialStore::new());
            app.manage(AppState::new(db, credentials));
            Ok(())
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
            RunEvent::Exit => {
                if !cleanup_started.swap(true, Ordering::SeqCst) {
                    let state = app_handle.state::<AppState>();
                    tauri::async_runtime::block_on(async {
                        state.recorder.finalize_all().await;
                        state.replay.shutdown_all().await;
                        state.backchannel.shutdown_all().await;
                        state.ptz.shutdown_all().await;
                        state.media.shutdown_all().await;
                    });
                }
            }
            _ => {}
        }
    });
}
