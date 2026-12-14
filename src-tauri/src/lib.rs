pub mod commands;
pub mod error;
pub mod media;
pub mod models;
pub mod onvif;
pub mod state;
pub mod storage;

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
        ])
        .build(tauri::generate_context!())
        .expect("error while building SeeSeeTV");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            let state = app_handle.state::<AppState>();
            tauri::async_runtime::block_on(async {
                state.backchannel.shutdown_all().await;
                state.ptz.shutdown_all().await;
                state.media.shutdown_all().await;
            });
        }
    });
}
