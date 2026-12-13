pub mod commands;
pub mod error;
pub mod models;
pub mod state;

use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::new())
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
        .run(tauri::generate_context!())
        .expect("error while running SeeSeeTV");
}
