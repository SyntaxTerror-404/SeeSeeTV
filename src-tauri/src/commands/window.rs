use std::sync::atomic::Ordering;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::UpdaterExt;

use std::sync::Arc;

use crate::desktop::windows_frame::{ensure_child_subclasses, sync_window_theme, PhysicalRect};
use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckDto {
    pub status: String,
    pub current_version: String,
    pub available_version: Option<String>,
    pub notes: Option<String>,
    pub message: Option<String>,
}

fn configured_updater_pubkey(app: &AppHandle) -> Option<String> {
    if let Some(pk) = option_env!("SEESEETV_UPDATER_PUBKEY")
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(pk.to_string());
    }
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|v| v.get("pubkey"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

#[tauri::command]
pub async fn window_toggle_pip(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<bool, AppError> {
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| AppError::NotFound("Main window not found".into()))?;
    state
        .desktop
        .pip
        .set_pip(&win, &state.desktop.hit_state, enabled)
}

#[tauri::command]
pub async fn window_set_theme(app: AppHandle, theme: String) -> Result<(), AppError> {
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| AppError::NotFound("Main window not found".into()))?;
    sync_window_theme(&win, &theme)
}

#[tauri::command]
pub async fn window_set_max_button_rect(
    app: AppHandle,
    state: State<'_, AppState>,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> Result<(), AppError> {
    let rect = if width > 0 && height > 0 {
        Some(PhysicalRect {
            x,
            y,
            width,
            height,
        })
    } else {
        None
    };
    state.desktop.hit_state.set_max_button_rect(rect);
    if rect.is_some() {
        if let Some(win) = app.get_webview_window("main") {
            ensure_child_subclasses(&win, Arc::clone(&state.desktop.hit_state));
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn window_set_fullscreen_state(
    app: AppHandle,
    state: State<'_, AppState>,
    fullscreen: bool,
) -> Result<(), AppError> {
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| AppError::NotFound("Main window not found".into()))?;
    if fullscreen && state.desktop.pip.is_active() {
        let _ = state
            .desktop
            .pip
            .set_pip(&win, &state.desktop.hit_state, false);
    }
    state.desktop.hit_state.set_fullscreen(fullscreen);
    win.set_fullscreen(fullscreen)
        .map_err(|e| AppError::Internal(format!("Failed toggling fullscreen: {e}")))
}

#[tauri::command]
pub async fn window_get_app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub async fn updater_check(app: AppHandle) -> Result<UpdateCheckDto, AppError> {
    let current_version = app.package_info().version.to_string();

    let Some(pubkey) = configured_updater_pubkey(&app) else {
        return Ok(UpdateCheckDto {
            status: "unconfigured".into(),
            current_version,
            available_version: None,
            notes: None,
            message: Some("Signed updater key not configured in this build".into()),
        });
    };

    let updater = match app
        .updater_builder()
        .timeout(Duration::from_secs(6))
        .pubkey(pubkey)
        .build()
    {
        Ok(u) => u,
        Err(err) => {
            return Ok(UpdateCheckDto {
                status: "error".into(),
                current_version,
                available_version: None,
                notes: None,
                message: Some(err.to_string()),
            });
        }
    };

    match updater.check().await {
        Ok(Some(update)) => Ok(UpdateCheckDto {
            status: "available".into(),
            current_version,
            available_version: Some(update.version),
            notes: update.body,
            message: None,
        }),
        Ok(None) => Ok(UpdateCheckDto {
            status: "up_to_date".into(),
            current_version,
            available_version: None,
            notes: None,
            message: None,
        }),
        Err(err) => {
            let msg = err.to_string();
            let status = if msg.to_ascii_lowercase().contains("pubkey") {
                "unconfigured"
            } else {
                "offline"
            };
            Ok(UpdateCheckDto {
                status: status.into(),
                current_version,
                available_version: None,
                notes: None,
                message: Some(msg),
            })
        }
    }
}

#[tauri::command]
pub async fn updater_install(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let pubkey = configured_updater_pubkey(&app).ok_or_else(|| {
        AppError::Validation("Signed updater key not configured in this build".into())
    })?;

    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(15))
        .pubkey(pubkey)
        .build()
        .map_err(|e| AppError::Internal(format!("Updater unavailable: {e}")))?;

    let update = updater
        .check()
        .await
        .map_err(|e| AppError::Network(format!("Update check failed: {e}")))?
        .ok_or_else(|| AppError::NotFound("No update available".into()))?;

    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|e| AppError::Network(format!("Update download failed: {e}")))?;

    state.recorder.finalize_all().await;
    state.replay.shutdown_all().await;
    state.backchannel.shutdown_all().await;
    state.ptz.shutdown_all().await;
    state.media.shutdown_all().await;
    state.desktop.quitting.store(true, Ordering::SeqCst);

    if let Some(win) = app.get_webview_window("main") {
        state
            .desktop
            .pip
            .restore_if_active(&win, &state.desktop.hit_state);
    }

    if let Err(err) = update.install(bytes) {
        state.desktop.quitting.store(false, Ordering::SeqCst);
        return Err(AppError::Internal(format!("Update install failed: {err}")));
    }

    app.restart();
}
