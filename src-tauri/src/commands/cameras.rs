use chrono::Utc;
use tauri::{AppHandle, State};
use uuid::Uuid;

use crate::error::AppError;
use crate::models::{
    AppSettingDto, CameraProfileDto, CameraRecordDto, SaveCameraInput, TransportProtocol,
};
use crate::state::AppState;
use crate::storage::{strip_url_credentials, CredentialStore, Database};

pub fn save_camera_with_stores(
    db: &Database,
    credentials: &dyn CredentialStore,
    input: SaveCameraInput,
) -> Result<CameraRecordDto, AppError> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::Validation("Camera name is required".into()));
    }
    let ip = input.ip.trim();
    if ip.is_empty() {
        return Err(AppError::Validation("Camera host or IP is required".into()));
    }

    let id = input
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let existing = db.get_camera(&id)?;

    let mut effective_username = input.username.unwrap_or_default().trim().to_string();
    let mut effective_password = input.password.filter(|p| !p.is_empty());

    let sanitized_rtsp = match input.rtsp_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => {
            let clean = strip_url_credentials(raw)?;
            if effective_username.is_empty() {
                if let Some(u) = clean.username {
                    effective_username = u;
                }
            }
            if effective_password.is_none() {
                effective_password = clean.password;
            }
            Some(clean.sanitized)
        }
        None => None,
    };

    let sanitized_xaddr = match input.xaddr.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => Some(strip_url_credentials(raw)?.sanitized),
        None => None,
    };

    let mut sanitized_profiles: Vec<CameraProfileDto> = Vec::new();
    for mut profile in input.profiles.unwrap_or_default() {
        if !profile.rtsp_uri.trim().is_empty() {
            let clean = strip_url_credentials(&profile.rtsp_uri)?;
            if effective_username.is_empty() {
                if let Some(u) = clean.username {
                    effective_username = u;
                }
            }
            if effective_password.is_none() {
                effective_password = clean.password;
            }
            profile.rtsp_uri = clean.sanitized;
        }
        sanitized_profiles.push(profile);
    }

    let sort_order = match input.sort_order {
        Some(order) => order,
        None => match existing.as_ref() {
            Some(c) => c.sort_order,
            None => db.next_camera_sort_order()?,
        },
    };

    let is_new = existing.is_none();
    let created_at = existing
        .map(|c| c.created_at)
        .unwrap_or_else(|| Utc::now().to_rfc3339());

    let record = CameraRecordDto {
        id: id.clone(),
        name: name.to_string(),
        ip: ip.to_string(),
        onvif_port: input.onvif_port.unwrap_or(80),
        xaddr: sanitized_xaddr,
        rtsp_url: sanitized_rtsp,
        username: effective_username,
        transport: input.transport.unwrap_or(TransportProtocol::Tcp),
        preferred_profile_token: input.preferred_profile_token,
        substream_profile_token: input.substream_profile_token,
        capabilities: input.capabilities.unwrap_or_default(),
        profiles: sanitized_profiles,
        sort_order,
        created_at,
    };

    // Write password before DB insert for new cameras so keyring failures leave no orphan DB row.
    if is_new {
        if let Some(ref pw) = effective_password {
            credentials.set_password(&record.id, pw)?;
        }
        match db.upsert_camera(&record) {
            Ok(saved) => Ok(saved),
            Err(err) => {
                if effective_password.is_some() {
                    let _ = credentials.delete_password(&record.id);
                }
                Err(err)
            }
        }
    } else {
        let saved = db.upsert_camera(&record)?;
        if let Some(pw) = effective_password {
            credentials.set_password(&saved.id, &pw)?;
        }
        Ok(saved)
    }
}

pub fn delete_camera_with_stores(
    db: &Database,
    credentials: &dyn CredentialStore,
    id: &str,
) -> Result<(), AppError> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Camera ID is required".into()));
    }
    db.delete_camera(trimmed)?;
    credentials.delete_password(trimmed)?;
    Ok(())
}

#[tauri::command]
pub async fn list_cameras(state: State<'_, AppState>) -> Result<Vec<CameraRecordDto>, AppError> {
    state.db.list_cameras()
}

#[tauri::command]
pub async fn save_camera(
    state: State<'_, AppState>,
    input: SaveCameraInput,
) -> Result<CameraRecordDto, AppError> {
    let saved = save_camera_with_stores(&state.db, state.credentials.as_ref(), input)?;
    state.onvif.evict_camera_cache(&saved.id).await;
    Ok(saved)
}

#[tauri::command]
pub async fn delete_camera(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), AppError> {
    let _ = state.recorder.stop(&id).await;
    let _ = state.replay.stop(&id).await;
    let _ = state.backchannel.stop(&id).await;
    state.ptz.stop_camera(&id).await;
    let _ = state.media.stop_stream(&app, &id).await;
    state.onvif.evict_camera_cache(&id).await;
    delete_camera_with_stores(&state.db, state.credentials.as_ref(), &id)
}

#[tauri::command]
pub async fn reorder_cameras(
    state: State<'_, AppState>,
    ordered_ids: Vec<String>,
) -> Result<(), AppError> {
    state.db.reorder_cameras(&ordered_ids)
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<Vec<AppSettingDto>, AppError> {
    state.db.list_settings()
}

#[tauri::command]
pub async fn set_setting(
    state: State<'_, AppState>,
    key: String,
    value: String,
) -> Result<(), AppError> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Setting key is required".into()));
    }
    state.db.set_setting(trimmed, &value)
}

#[cfg(test)]
mod tests {
    use super::{delete_camera_with_stores, save_camera_with_stores};
    use crate::models::{CameraProfileDto, SaveCameraInput, TransportProtocol};
    use crate::storage::credentials::test_support::MemoryCredentialStore;
    use crate::storage::{CredentialStore, Database};

    #[test]
    fn saves_sanitized_urls_to_db_and_password_only_to_credential_store() {
        let db = Database::open_in_memory().unwrap();
        let creds = MemoryCredentialStore::default();

        let input = SaveCameraInput {
            id: Some("cam-sec".into()),
            name: "Driveway".into(),
            ip: "192.168.1.90".into(),
            onvif_port: Some(80),
            xaddr: Some("http://admin:topsecret@192.168.1.90/onvif/device_service".into()),
            rtsp_url: Some("rtsp://admin:topsecret@192.168.1.90:554/stream1".into()),
            username: None,
            password: None,
            transport: Some(TransportProtocol::Tcp),
            preferred_profile_token: Some("main".into()),
            substream_profile_token: None,
            capabilities: None,
            profiles: Some(vec![CameraProfileDto {
                token: "main".into(),
                name: "Main".into(),
                codec: "H264".into(),
                width: 1920,
                height: 1080,
                fps: 30.0,
                rtsp_uri: "rtsp://admin:topsecret@192.168.1.90:554/stream1".into(),
            }]),
            sort_order: Some(0),
        };

        let saved = save_camera_with_stores(&db, &creds, input).unwrap();
        assert_eq!(saved.username, "admin");
        assert_eq!(
            saved.rtsp_url.as_deref(),
            Some("rtsp://192.168.1.90:554/stream1")
        );
        assert_eq!(
            saved.xaddr.as_deref(),
            Some("http://192.168.1.90/onvif/device_service")
        );
        assert_eq!(
            saved.profiles[0].rtsp_uri,
            "rtsp://192.168.1.90:554/stream1"
        );
        assert_eq!(
            creds.get_password("cam-sec").unwrap().as_deref(),
            Some("topsecret")
        );

        delete_camera_with_stores(&db, &creds, "cam-sec").unwrap();
        assert!(db.get_camera("cam-sec").unwrap().is_none());
        assert_eq!(creds.get_password("cam-sec").unwrap(), None);
    }

    #[test]
    fn failing_credential_store_leaves_no_orphan_camera_in_db() {
        use crate::error::AppError;

        struct FailingCredentialStore;
        impl CredentialStore for FailingCredentialStore {
            fn set_password(&self, _camera_id: &str, _password: &str) -> Result<(), AppError> {
                Err(AppError::Credential("keyring locked".into()))
            }
            fn get_password(&self, _camera_id: &str) -> Result<Option<String>, AppError> {
                Ok(None)
            }
            fn delete_password(&self, _camera_id: &str) -> Result<(), AppError> {
                Ok(())
            }
        }

        let db = Database::open_in_memory().unwrap();
        let creds = FailingCredentialStore;
        let input = SaveCameraInput {
            id: Some("cam-fail".into()),
            name: "Garage".into(),
            ip: "192.168.1.91".into(),
            onvif_port: Some(80),
            xaddr: None,
            rtsp_url: Some("rtsp://192.168.1.91:554/stream1".into()),
            username: Some("admin".into()),
            password: Some("secret".into()),
            transport: Some(TransportProtocol::Tcp),
            preferred_profile_token: None,
            substream_profile_token: None,
            capabilities: None,
            profiles: None,
            sort_order: None,
        };

        let err = save_camera_with_stores(&db, &creds, input).unwrap_err();
        assert!(matches!(err, AppError::Credential(_)));
        assert!(db.get_camera("cam-fail").unwrap().is_none());
    }
}
