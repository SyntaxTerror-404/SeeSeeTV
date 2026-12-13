use tauri::State;

use crate::error::AppError;
use crate::models::{AppSettingDto, CameraRecordDto, SaveCameraInput};
use crate::state::AppState;

#[tauri::command]
pub async fn list_cameras(_state: State<'_, AppState>) -> Result<Vec<CameraRecordDto>, AppError> {
    Ok(Vec::new())
}

#[tauri::command]
pub async fn save_camera(
    _state: State<'_, AppState>,
    input: SaveCameraInput,
) -> Result<CameraRecordDto, AppError> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::Validation("Camera name is required".into()));
    }
    Err(AppError::Storage(
        "Storage backend is not initialized yet".into(),
    ))
}

#[tauri::command]
pub async fn delete_camera(_state: State<'_, AppState>, _id: String) -> Result<(), AppError> {
    Ok(())
}

#[tauri::command]
pub async fn get_settings(_state: State<'_, AppState>) -> Result<Vec<AppSettingDto>, AppError> {
    Ok(Vec::new())
}

#[tauri::command]
pub async fn set_setting(
    _state: State<'_, AppState>,
    key: String,
    _value: String,
) -> Result<(), AppError> {
    if key.trim().is_empty() {
        return Err(AppError::Validation("Setting key is required".into()));
    }
    Ok(())
}
