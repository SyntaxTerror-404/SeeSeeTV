use tauri::State;

use crate::error::AppError;
use crate::models::{DiscoveredCameraDto, ProbeCameraInput, ProbeCameraResult};
use crate::onvif;
use crate::state::AppState;

#[tauri::command]
pub async fn discover_onvif_cameras(
    _state: State<'_, AppState>,
    timeout_ms: Option<u64>,
) -> Result<Vec<DiscoveredCameraDto>, AppError> {
    onvif::discover_onvif_cameras(timeout_ms.unwrap_or(2500)).await
}

#[tauri::command]
pub async fn probe_camera_connection(
    _state: State<'_, AppState>,
    input: ProbeCameraInput,
) -> Result<ProbeCameraResult, AppError> {
    onvif::probe_camera(input).await
}
