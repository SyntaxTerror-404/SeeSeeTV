use tauri::State;

use crate::error::AppError;
use crate::onvif::device::DeviceInformationDto;
use crate::onvif::imaging::{ImagingPatchDto, ImagingSettingsDto, ImagingStateDto};
use crate::state::AppState;

#[tauri::command]
pub async fn imaging_get(
    state: State<'_, AppState>,
    camera_id: String,
) -> Result<ImagingStateDto, AppError> {
    state.onvif.get_imaging_state(&camera_id).await
}

#[tauri::command]
pub async fn imaging_set(
    state: State<'_, AppState>,
    camera_id: String,
    patch: ImagingPatchDto,
) -> Result<ImagingSettingsDto, AppError> {
    state.onvif.set_imaging(&camera_id, patch).await
}

#[tauri::command]
pub async fn imaging_reset(
    state: State<'_, AppState>,
    camera_id: String,
) -> Result<ImagingSettingsDto, AppError> {
    state.onvif.reset_imaging(&camera_id).await
}

#[tauri::command]
pub async fn device_get_info(
    state: State<'_, AppState>,
    camera_id: String,
) -> Result<DeviceInformationDto, AppError> {
    state.onvif.get_device_info(&camera_id).await
}

#[tauri::command]
pub async fn device_sync_time(
    state: State<'_, AppState>,
    camera_id: String,
) -> Result<(), AppError> {
    state.onvif.sync_device_time(&camera_id).await
}

#[tauri::command]
pub async fn device_reboot(
    state: State<'_, AppState>,
    camera_id: String,
) -> Result<String, AppError> {
    state.onvif.reboot_device(&camera_id).await
}
