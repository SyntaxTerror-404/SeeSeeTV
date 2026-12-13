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
            commands::cameras::get_settings,
            commands::cameras::set_setting,
            commands::discovery::discover_onvif_cameras,
            commands::discovery::probe_camera_connection,
            commands::stream::stream_start,
            commands::stream::stream_stop,
            commands::stream::stream_switch_profile,
            commands::stream::set_host_hevc_support,
        ])
        .build(tauri::generate_context!())
        .expect("error while building SeeSeeTV");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            let state = app_handle.state::<AppState>();
            tauri::async_runtime::block_on(state.media.shutdown_all());
        }
    });
}
