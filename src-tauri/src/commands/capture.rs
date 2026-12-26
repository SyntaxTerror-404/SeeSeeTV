use std::sync::Arc;

use tauri::{AppHandle, State};

use crate::error::AppError;
use crate::media::recorder::RecordingTickEvent;
use crate::media::snapshot::{
    capture_snapshot as do_capture_snapshot, open_capture_folder as do_open_capture_folder,
    read_snapshot_bytes as do_read_snapshot_bytes, SnapshotBytesDto, SnapshotResultDto,
};
use crate::state::AppState;

#[tauri::command]
pub async fn capture_snapshot(
    app: AppHandle,
    state: State<'_, AppState>,
    camera_id: String,
    fallback_image_b64: Option<String>,
    prefer_fallback: Option<bool>,
) -> Result<SnapshotResultDto, AppError> {
    do_capture_snapshot(
        &app,
        &state.db,
        state.credentials.as_ref(),
        &state.onvif,
        &camera_id,
        fallback_image_b64.as_deref(),
        prefer_fallback.unwrap_or(false),
    )
    .await
}

#[tauri::command]
pub async fn capture_read_snapshot(
    app: AppHandle,
    state: State<'_, AppState>,
    file_path: String,
) -> Result<SnapshotBytesDto, AppError> {
    do_read_snapshot_bytes(&app, &state.db, &file_path)
}

#[tauri::command]
pub async fn capture_open_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    file_path: String,
) -> Result<(), AppError> {
    do_open_capture_folder(&app, &state.db, &file_path)
}

#[tauri::command]
pub async fn recording_start(
    app: AppHandle,
    state: State<'_, AppState>,
    camera_id: String,
) -> Result<RecordingTickEvent, AppError> {
    state
        .recorder
        .start(&app, Arc::clone(&state.media), &camera_id)
        .await
}

#[tauri::command]
pub async fn recording_stop(
    app: AppHandle,
    state: State<'_, AppState>,
    camera_id: String,
) -> Result<RecordingTickEvent, AppError> {
    let res = state.recorder.stop(&camera_id).await;
    state.media.stop_if_unused(&app, &camera_id).await;
    res
}
