use std::sync::atomic::Ordering;
use tauri::{AppHandle, State};

use crate::error::AppError;
use crate::models::StreamStartResponse;
use crate::state::AppState;

#[tauri::command]
pub async fn stream_start(
    app: AppHandle,
    state: State<'_, AppState>,
    camera_id: String,
    profile_token: Option<String>,
    sdp_offer: String,
) -> Result<StreamStartResponse, AppError> {
    state
        .media
        .start_stream(&app, &camera_id, profile_token.as_deref(), &sdp_offer)
        .await
}

#[tauri::command]
pub async fn stream_stop(
    app: AppHandle,
    state: State<'_, AppState>,
    camera_id: String,
) -> Result<(), AppError> {
    state.media.stop_stream(&app, &camera_id).await
}

#[tauri::command]
pub async fn stream_switch_profile(
    state: State<'_, AppState>,
    camera_id: String,
    profile_token: String,
) -> Result<(), AppError> {
    state.media.switch_profile(&camera_id, &profile_token).await
}

#[tauri::command]
pub async fn set_host_hevc_support(
    state: State<'_, AppState>,
    supported: bool,
) -> Result<(), AppError> {
    state.host_hevc_supported.store(supported, Ordering::Relaxed);
    Ok(())
}
