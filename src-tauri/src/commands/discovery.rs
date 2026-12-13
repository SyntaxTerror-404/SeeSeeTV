use tauri::State;

use crate::error::AppError;
use crate::models::{DiscoveredCameraDto, ProbeCameraInput, ProbeCameraResult};
use crate::state::AppState;

#[tauri::command]
pub async fn discover_onvif_cameras(
    _state: State<'_, AppState>,
    _timeout_ms: Option<u64>,
) -> Result<Vec<DiscoveredCameraDto>, AppError> {
    Ok(Vec::new())
}

#[tauri::command]
pub async fn probe_camera_connection(
    _state: State<'_, AppState>,
    input: ProbeCameraInput,
) -> Result<ProbeCameraResult, AppError> {
    if input.target.trim().is_empty() {
        return Err(AppError::Validation("Camera host or RTSP URL is required".into()));
    }
    Err(AppError::Onvif("ONVIF probe is not initialized yet".into()))
}
