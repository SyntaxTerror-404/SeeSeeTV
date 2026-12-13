use std::collections::HashMap;
use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use crate::error::AppError;
use crate::models::{PtzPresetDto, PtzTourDto, PtzTourStateEvent, SavePtzPresetInput, SavePtzTourInput};
use crate::onvif::ptz::{self, TourEventCallback};
use crate::state::AppState;

fn tour_emitter(app: AppHandle) -> TourEventCallback {
    Arc::new(move |ev: PtzTourStateEvent| {
        let _ = app.emit("ptz:tour_state", ev);
    })
}

#[tauri::command]
pub async fn ptz_move(
    app: AppHandle,
    state: State<'_, AppState>,
    camera_id: String,
    pan: f32,
    tilt: f32,
    zoom: f32,
) -> Result<(), AppError> {
    state
        .ptz
        .move_continuous(&camera_id, pan, tilt, zoom, tour_emitter(app))
        .await
}

#[tauri::command]
pub async fn ptz_stop(
    app: AppHandle,
    state: State<'_, AppState>,
    camera_id: String,
) -> Result<(), AppError> {
    state.ptz.stop(&camera_id, tour_emitter(app)).await
}

#[tauri::command]
pub async fn ptz_list_presets(
    state: State<'_, AppState>,
    camera_id: String,
    sync_remote: Option<bool>,
) -> Result<Vec<PtzPresetDto>, AppError> {
    if sync_remote.unwrap_or(false) {
        if let Ok(target) = state.onvif.resolve_ptz_target(&camera_id).await {
            let remote = ptz::get_presets(
                &state.onvif.soap,
                &target.xaddr,
                target.auth.as_deref(),
                &target.profile_token,
            )
            .await?;
            return state.db.sync_onvif_presets(&camera_id, &remote);
        }
    }
    state.db.list_ptz_presets(&camera_id)
}

#[tauri::command]
pub async fn ptz_save_preset(
    state: State<'_, AppState>,
    input: SavePtzPresetInput,
) -> Result<PtzPresetDto, AppError> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::Validation("Preset name is required".into()));
    }
    if let Some(hk) = input.hotkey {
        if !(1..=9).contains(&hk) {
            return Err(AppError::Validation(
                "Preset hotkey must be between 1 and 9".into(),
            ));
        }
    }

    let existing = state.db.list_ptz_presets(&input.camera_id)?;
    let target = state.onvif.resolve_ptz_target(&input.camera_id).await?;
    let onvif_token = ptz::set_preset(
        &state.onvif.soap,
        &target.xaddr,
        target.auth.as_deref(),
        &target.profile_token,
        Some(name),
        input.onvif_token.as_deref(),
    )
    .await?;

    let id = input
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| {
            existing
                .iter()
                .find(|p| p.onvif_token == onvif_token)
                .map(|p| p.id.clone())
        })
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let sort_order = input.sort_order.unwrap_or(existing.len() as i32);
    state.db.upsert_ptz_preset(&PtzPresetDto {
        id,
        camera_id: input.camera_id,
        onvif_token,
        name: name.to_string(),
        hotkey: input.hotkey,
        sort_order,
    })
}

#[tauri::command]
pub async fn ptz_goto_preset(
    app: AppHandle,
    state: State<'_, AppState>,
    camera_id: String,
    preset_id: String,
    speed: Option<f32>,
) -> Result<(), AppError> {
    let presets = state.db.list_ptz_presets(&camera_id)?;
    let token = presets
        .iter()
        .find(|p| p.id == preset_id || p.onvif_token == preset_id)
        .map(|p| p.onvif_token.clone())
        .unwrap_or(preset_id);

    state
        .ptz
        .goto_preset(&camera_id, &token, speed, tour_emitter(app))
        .await
}

#[tauri::command]
pub async fn ptz_remove_preset(
    state: State<'_, AppState>,
    camera_id: String,
    preset_id: String,
) -> Result<(), AppError> {
    let presets = state.db.list_ptz_presets(&camera_id)?;
    if let Some(found) = presets.into_iter().find(|p| p.id == preset_id) {
        if let Ok(target) = state.onvif.resolve_ptz_target(&camera_id).await {
            let _ = ptz::remove_preset(
                &state.onvif.soap,
                &target.xaddr,
                target.auth.as_deref(),
                &target.profile_token,
                &found.onvif_token,
            )
            .await;
        }
        state.db.delete_ptz_preset(&camera_id, &found.id)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn ptz_list_tours(
    state: State<'_, AppState>,
    camera_id: String,
) -> Result<Vec<PtzTourDto>, AppError> {
    state.db.list_ptz_tours(&camera_id)
}

#[tauri::command]
pub async fn ptz_save_tour(
    state: State<'_, AppState>,
    input: SavePtzTourInput,
) -> Result<PtzTourDto, AppError> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::Validation("Tour name is required".into()));
    }
    let id = input
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let sanitized_steps = input
        .steps
        .into_iter()
        .map(|mut s| {
            s.dwell_secs = s.dwell_secs.clamp(1, 3600);
            s.speed = if s.speed.is_finite() {
                s.speed.clamp(0.1, 1.0)
            } else {
                0.6
            };
            s
        })
        .collect();

    state.db.upsert_ptz_tour(&PtzTourDto {
        id,
        camera_id: input.camera_id,
        name: name.to_string(),
        steps: sanitized_steps,
    })
}

#[tauri::command]
pub async fn ptz_delete_tour(
    app: AppHandle,
    state: State<'_, AppState>,
    camera_id: String,
    tour_id: String,
) -> Result<(), AppError> {
    state.ptz.stop_tour(&camera_id, tour_emitter(app)).await?;
    state.db.delete_ptz_tour(&camera_id, &tour_id)?;
    Ok(())
}

#[tauri::command]
pub async fn ptz_tour_start(
    app: AppHandle,
    state: State<'_, AppState>,
    camera_id: String,
    tour_id: String,
) -> Result<(), AppError> {
    let tour = state
        .db
        .get_ptz_tour(&tour_id)?
        .ok_or_else(|| AppError::NotFound(format!("Patrol tour {tour_id} not found")))?;
    if tour.camera_id != camera_id {
        return Err(AppError::Validation(
            "Tour does not belong to the specified camera".into(),
        ));
    }

    let presets = state.db.list_ptz_presets(&camera_id)?;
    let by_id: HashMap<String, String> = presets
        .into_iter()
        .map(|p| (p.id, p.onvif_token))
        .collect();

    let resolved_steps: Vec<(String, String, u64, f32)> = tour
        .steps
        .into_iter()
        .filter_map(|step| {
            by_id
                .get(&step.preset_id)
                .map(|tok| (step.preset_id, tok.clone(), step.dwell_secs, step.speed))
        })
        .collect();

    if resolved_steps.is_empty() {
        return Err(AppError::Validation(
            "Patrol tour has no valid saved presets".into(),
        ));
    }

    state
        .ptz
        .start_tour(&camera_id, &tour_id, resolved_steps, tour_emitter(app))
        .await
}

#[tauri::command]
pub async fn ptz_tour_stop(
    app: AppHandle,
    state: State<'_, AppState>,
    camera_id: String,
) -> Result<(), AppError> {
    state.ptz.stop_tour(&camera_id, tour_emitter(app)).await
}
