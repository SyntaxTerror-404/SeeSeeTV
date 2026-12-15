use tauri::State;

use crate::error::AppError;
use crate::media::fmp4_ws::ReplaySessionDto;
use crate::onvif::replay::ReplaySegmentsResponseDto;
use crate::state::AppState;

#[tauri::command]
pub async fn replay_list_segments(
    state: State<'_, AppState>,
    camera_id: String,
    date_iso: String,
    tz_offset_mins: Option<i32>,
) -> Result<ReplaySegmentsResponseDto, AppError> {
    state
        .onvif
        .list_replay_segments(&camera_id, &date_iso, tz_offset_mins)
        .await
}

#[tauri::command]
pub async fn replay_start(
    state: State<'_, AppState>,
    camera_id: String,
    recording_token: String,
    start_iso: String,
    speed: f32,
) -> Result<ReplaySessionDto, AppError> {
    state
        .replay
        .start(&camera_id, &recording_token, &start_iso, speed)
        .await
}

#[tauri::command]
pub async fn replay_seek(
    state: State<'_, AppState>,
    camera_id: String,
    start_iso: String,
    speed: f32,
) -> Result<(), AppError> {
    state.replay.seek(&camera_id, &start_iso, speed).await
}

#[tauri::command]
pub async fn replay_set_speed(
    state: State<'_, AppState>,
    camera_id: String,
    speed: f32,
) -> Result<(), AppError> {
    state.replay.set_speed(&camera_id, speed).await
}

#[tauri::command]
pub async fn replay_set_paused(
    state: State<'_, AppState>,
    camera_id: String,
    paused: bool,
) -> Result<(), AppError> {
    state.replay.set_paused(&camera_id, paused).await
}

#[tauri::command]
pub async fn replay_stop(state: State<'_, AppState>, camera_id: String) -> Result<(), AppError> {
    state.replay.stop(&camera_id).await
}
