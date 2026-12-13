use std::sync::atomic::Ordering;
use tauri::State;

use crate::error::AppError;
use crate::models::StreamStartResponse;
use crate::state::AppState;

#[tauri::command]
pub async fn stream_start(
    _state: State<'_, AppState>,
    _camera_id: String,
    _profile_token: Option<String>,
    _sdp_offer: String,
) -> Result<StreamStartResponse, AppError> {
    Err(AppError::Rtsp("Media engine is not initialized yet".into()))
}

#[tauri::command]
pub async fn stream_stop(_state: State<'_, AppState>, _camera_id: String) -> Result<(), AppError> {
    Ok(())
}

#[tauri::command]
pub async fn stream_switch_profile(
    _state: State<'_, AppState>,
    _camera_id: String,
    _profile_token: String,
) -> Result<(), AppError> {
    Ok(())
}

#[tauri::command]
pub async fn set_host_hevc_support(
    state: State<'_, AppState>,
    supported: bool,
) -> Result<(), AppError> {
    state.host_hevc_supported.store(supported, Ordering::Relaxed);
    Ok(())
}
