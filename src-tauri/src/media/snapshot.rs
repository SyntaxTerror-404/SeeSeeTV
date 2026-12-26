use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use reqwest::header::{AUTHORIZATION, WWW_AUTHENTICATE};
use reqwest::StatusCode;
use serde::Serialize;
use tauri::AppHandle;
use url::Url;

use crate::error::AppError;
use crate::media::http_digest::{build_digest_auth_header, parse_www_authenticate_digest};
use crate::media::paths::{
    allocate_unique_file_with_template, resolve_output_dir, validate_file_within_roots,
};
use crate::models::CameraRecordDto;
use crate::onvif::{media as onvif_media, OnvifClientContext};
use crate::storage::{strip_url_credentials, CredentialStore, Database};

const MAX_SNAPSHOT_BYTES: usize = 25 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotResultDto {
    pub file_path: String,
    pub filename: String,
    pub source: String,
    pub bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotBytesDto {
    pub base64: String,
    pub mime_type: String,
}

fn detect_image_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("png")
    } else {
        None
    }
}

pub(crate) fn validate_allowed_host_url(
    raw_uri: &str,
    allowed_hosts: &[String],
    allowed_schemes: &[&str],
) -> Result<Url, AppError> {
    let clean = strip_url_credentials(raw_uri)?;
    let url = Url::parse(&clean.sanitized)
        .map_err(|e| AppError::Validation(format!("Invalid camera URI: {e}")))?;

    if !allowed_schemes.contains(&url.scheme()) {
        return Err(AppError::Validation(format!(
            "Unsupported camera URI scheme '{}'",
            url.scheme()
        )));
    }

    let target_host = url
        .host_str()
        .ok_or_else(|| AppError::Validation("Camera URI missing host".into()))?;

    let host_lower = target_host.to_ascii_lowercase();
    if !allowed_hosts.iter().any(|h| h == &host_lower) {
        return Err(AppError::Validation(format!(
            "Camera URI host '{target_host}' does not match configured camera host"
        )));
    }

    Ok(url)
}

pub(crate) fn validate_camera_host_url(
    raw_uri: &str,
    camera: &CameraRecordDto,
    allowed_schemes: &[&str],
) -> Result<Url, AppError> {
    let mut allowed_hosts: Vec<String> = Vec::new();
    if !camera.ip.trim().is_empty() {
        allowed_hosts.push(camera.ip.trim().to_ascii_lowercase());
    }
    if let Some(ref xaddr) = camera.xaddr {
        if let Ok(u) = Url::parse(xaddr) {
            if let Some(h) = u.host_str() {
                allowed_hosts.push(h.to_ascii_lowercase());
            }
        }
    }
    validate_allowed_host_url(raw_uri, &allowed_hosts, allowed_schemes)
}

fn validate_snapshot_url_for_camera(raw_uri: &str, camera: &CameraRecordDto) -> Result<Url, AppError> {
    validate_camera_host_url(raw_uri, camera, &["http", "https"])
}

async fn fetch_onvif_snapshot_bytes(
    onvif: &OnvifClientContext,
    credentials: &dyn CredentialStore,
    camera: &CameraRecordDto,
) -> Result<Vec<u8>, AppError> {
    let media_xaddr = camera
        .capabilities
        .media_xaddr
        .as_deref()
        .or(camera.xaddr.as_deref())
        .ok_or_else(|| AppError::Onvif("Camera lacks ONVIF Media service".into()))?;

    let profile_token = camera
        .preferred_profile_token
        .as_deref()
        .or_else(|| camera.profiles.first().map(|p| p.token.as_str()))
        .ok_or_else(|| AppError::Onvif("Camera has no media profile for snapshot".into()))?;

    let auth = onvif.auth_header_for_camera(camera).await?;
    let snap_uri = onvif_media::get_snapshot_uri(
        &onvif.soap,
        media_xaddr,
        auth.as_deref(),
        profile_token,
        camera.capabilities.is_media2,
    )
    .await?;
    let clean = strip_url_credentials(&snap_uri)?;
    let url = validate_snapshot_url_for_camera(&clean.sanitized, camera)?;

    let username = if !camera.username.trim().is_empty() {
        camera.username.trim().to_string()
    } else {
        clean.username.unwrap_or_default()
    };
    let password = credentials
        .get_password(&camera.id)?
        .or(clean.password)
        .unwrap_or_default();

    let client = onvif.soap.http_client();

    let mut resp = client
        .get(url.clone())
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Snapshot fetch failed: {e}")))?;

    if resp.status() == StatusCode::UNAUTHORIZED && (!username.is_empty() || !password.is_empty()) {
        let digest_challenge = resp
            .headers()
            .get_all(WWW_AUTHENTICATE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find_map(parse_www_authenticate_digest);

        let auth_header = if let Some(challenge) = digest_challenge {
            let uri_path = match url.query() {
                Some(q) => format!("{}?{}", url.path(), q),
                None => url.path().to_string(),
            };
            build_digest_auth_header(&challenge, "GET", &uri_path, &username, &password)
        } else {
            let basic = BASE64.encode(format!("{username}:{password}"));
            format!("Basic {basic}")
        };

        resp = client
            .get(url)
            .header(AUTHORIZATION, auth_header)
            .send()
            .await
            .map_err(|e| AppError::Network(format!("Snapshot authenticated fetch failed: {e}")))?;
    }

    if !resp.status().is_success() {
        return Err(AppError::Network(format!(
            "Camera snapshot HTTP status {}",
            resp.status()
        )));
    }

    let mut bytes = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| AppError::Network(format!("Failed reading snapshot body: {e}")))?
    {
        if bytes.len().saturating_add(chunk.len()) > MAX_SNAPSHOT_BYTES {
            return Err(AppError::Validation("Snapshot image size out of bounds".into()));
        }
        bytes.extend_from_slice(&chunk);
    }

    if bytes.is_empty() {
        return Err(AppError::Validation("Snapshot image size out of bounds".into()));
    }
    if detect_image_ext(&bytes).is_none() {
        return Err(AppError::Validation(
            "Camera snapshot response was not a valid JPEG or PNG".into(),
        ));
    }

    Ok(bytes)
}

fn decode_data_url_or_base64(raw: &str) -> Result<Vec<u8>, AppError> {
    let trimmed = raw.trim();
    let payload = if let Some((_, b64)) = trimmed.split_once(";base64,") {
        b64
    } else {
        trimmed
    };
    let bytes = BASE64
        .decode(payload)
        .map_err(|e| AppError::Validation(format!("Invalid fallback image encoding: {e}")))?;
    if bytes.is_empty() || bytes.len() > MAX_SNAPSHOT_BYTES {
        return Err(AppError::Validation("Fallback snapshot image size out of bounds".into()));
    }
    if detect_image_ext(&bytes).is_none() {
        return Err(AppError::Validation(
            "Fallback snapshot must be valid PNG or JPEG".into(),
        ));
    }
    Ok(bytes)
}

pub async fn capture_snapshot(
    app: &AppHandle,
    db: &Database,
    credentials: &dyn CredentialStore,
    onvif: &OnvifClientContext,
    camera_id: &str,
    fallback_image_b64: Option<&str>,
    prefer_fallback: bool,
) -> Result<SnapshotResultDto, AppError> {
    let camera = db
        .get_camera(camera_id)?
        .ok_or_else(|| AppError::NotFound(format!("Camera {camera_id} not found")))?;

    let (bytes, source) = if prefer_fallback {
        let raw = fallback_image_b64
            .ok_or_else(|| AppError::Validation("No video frame available to capture".into()))?;
        (decode_data_url_or_base64(raw)?, "frame")
    } else {
        match fetch_onvif_snapshot_bytes(onvif, credentials, &camera).await {
            Ok(onvif_bytes) => (onvif_bytes, "onvif"),
            Err(onvif_err) => {
                if let Some(raw) = fallback_image_b64 {
                    (decode_data_url_or_base64(raw)?, "frame")
                } else {
                    return Err(onvif_err);
                }
            }
        }
    };

    let ext = detect_image_ext(&bytes).unwrap_or("png");
    let root = resolve_output_dir(app, db, "snapshot_dir", "pictures")?;
    let template = db.get_setting("filename_template").ok().flatten();
    let (path, mut file) =
        allocate_unique_file_with_template(&root, &camera.name, ext, template.as_deref())?;
    let write_res = file
        .write_all(&bytes)
        .and_then(|()| file.flush());
    if let Err(e) = write_res {
        drop(file);
        let _ = std::fs::remove_file(&path);
        return Err(AppError::Storage(format!(
            "Failed writing snapshot file: {e}"
        )));
    }

    let filename = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    Ok(SnapshotResultDto {
        file_path: path.to_string_lossy().into_owned(),
        filename,
        source: source.into(),
        bytes: bytes.len(),
    })
}

pub fn read_snapshot_bytes(
    app: &AppHandle,
    db: &Database,
    file_path: &str,
) -> Result<SnapshotBytesDto, AppError> {
    let snap_root = resolve_output_dir(app, db, "snapshot_dir", "pictures")?;
    let canonical = validate_file_within_roots(PathBuf::from(file_path).as_path(), &[snap_root])?;
    let meta = std::fs::metadata(&canonical)
        .map_err(|e| AppError::Storage(format!("Failed inspecting snapshot file: {e}")))?;
    if meta.len() > MAX_SNAPSHOT_BYTES as u64 {
        return Err(AppError::Validation("Snapshot exceeds maximum size".into()));
    }
    let bytes = std::fs::read(&canonical)
        .map_err(|e| AppError::Storage(format!("Failed reading snapshot file: {e}")))?;
    if bytes.len() > MAX_SNAPSHOT_BYTES {
        return Err(AppError::Validation("Snapshot exceeds maximum size".into()));
    }
    let mime_type = match detect_image_ext(&bytes) {
        Some("jpg") => "image/jpeg",
        Some("png") => "image/png",
        _ => {
            return Err(AppError::Validation(
                "Target file is not a supported image".into(),
            ))
        }
    };
    Ok(SnapshotBytesDto {
        base64: BASE64.encode(bytes),
        mime_type: mime_type.into(),
    })
}

pub fn open_capture_folder(
    app: &AppHandle,
    db: &Database,
    file_path: &str,
) -> Result<(), AppError> {
    let snap_root = resolve_output_dir(app, db, "snapshot_dir", "pictures")?;
    let rec_root = resolve_output_dir(app, db, "recording_dir", "videos")?;
    let canonical =
        validate_file_within_roots(PathBuf::from(file_path).as_path(), &[snap_root, rec_root])?;

    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe")
            .arg(format!("/select,{}", canonical.display()))
            .spawn()
            .map_err(|e| AppError::Internal(format!("Failed opening Explorer: {e}")))?;
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Some(parent) = canonical.parent() {
            let _ = Command::new("xdg-open").arg(parent).spawn();
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{detect_image_ext, validate_snapshot_url_for_camera};
    use crate::models::{CameraCapabilitiesDto, CameraRecordDto, TransportProtocol};

    fn sample_cam(ip: &str) -> CameraRecordDto {
        CameraRecordDto {
            id: "cam-1".into(),
            name: "Cam".into(),
            ip: ip.into(),
            onvif_port: 80,
            xaddr: Some(format!("http://{ip}/onvif/device_service")),
            rtsp_url: None,
            username: "admin".into(),
            transport: TransportProtocol::Tcp,
            preferred_profile_token: None,
            substream_profile_token: None,
            capabilities: CameraCapabilitiesDto::default(),
            profiles: vec![],
            sort_order: 0,
            created_at: "2026-12-14T00:00:00Z".into(),
        }
    }

    #[test]
    fn snapshot_ssrf_guard_rejects_mismatched_hosts_and_schemes() {
        let cam = sample_cam("192.168.1.42");
        assert!(validate_snapshot_url_for_camera(
            "http://192.168.1.42/onvif-http/snapshot?Profile_1",
            &cam
        )
        .is_ok());

        assert!(validate_snapshot_url_for_camera("http://169.254.169.254/latest", &cam).is_err());
        assert!(validate_snapshot_url_for_camera("file:///C:/Windows/win.ini", &cam).is_err());
    }

    #[test]
    fn verifies_jpeg_and_png_magic_bytes() {
        assert_eq!(detect_image_ext(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(
            detect_image_ext(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
            Some("png")
        );
        assert_eq!(detect_image_ext(b"<html>not an image</html>"), None);
    }
}
