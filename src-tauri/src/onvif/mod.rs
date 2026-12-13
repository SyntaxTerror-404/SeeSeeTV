pub mod auth;
pub mod device;
pub mod discovery;
pub mod media;
pub mod ptz;
pub mod soap;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration as StdDuration;

use chrono::{Duration, Utc};
use retina::client::{Credentials, Session, SessionOptions};
use retina::codec::ParametersRef;
use tokio::sync::Mutex;
use url::Url;

use crate::error::AppError;
use crate::models::{
    CameraCapabilitiesDto, CameraProfileDto, CameraRecordDto, ProbeCameraInput, ProbeCameraResult,
};
use crate::storage::{strip_url_credentials, CredentialStore, Database};

pub use discovery::discover_onvif_cameras;

#[derive(Debug, Clone)]
pub struct PtzTarget {
    pub xaddr: String,
    pub auth: Option<String>,
    pub profile_token: String,
}

#[derive(Debug, Clone)]
pub struct DeviceTarget {
    pub xaddr: String,
    pub auth: Option<String>,
}

pub struct OnvifClientContext {
    pub db: Arc<Database>,
    pub credentials: Arc<dyn CredentialStore>,
    pub soap: soap::SoapClient,
    clock_offsets: Mutex<HashMap<String, Duration>>,
}

impl OnvifClientContext {
    pub fn new(db: Arc<Database>, credentials: Arc<dyn CredentialStore>) -> Self {
        Self {
            db,
            credentials,
            soap: soap::SoapClient::new(),
            clock_offsets: Mutex::new(HashMap::new()),
        }
    }

    pub fn get_camera(&self, camera_id: &str) -> Result<CameraRecordDto, AppError> {
        self.db
            .get_camera(camera_id)?
            .ok_or_else(|| AppError::NotFound(format!("Camera {camera_id} not found")))
    }

    pub async fn invalidate_clock_offset(&self, camera_id: &str) {
        self.clock_offsets.lock().await.remove(camera_id);
    }

    pub async fn auth_header_for_camera(
        &self,
        camera: &CameraRecordDto,
    ) -> Result<Option<String>, AppError> {
        let password = self.credentials.get_password(&camera.id)?.unwrap_or_default();
        let username = camera.username.trim();
        if username.is_empty() && password.is_empty() {
            return Ok(None);
        }

        let cached_offset = *self.clock_offsets.lock().await.get(&camera.id).unwrap_or(&Duration::zero());
        let has_cached = self.clock_offsets.lock().await.contains_key(&camera.id);
        let offset = if has_cached {
            cached_offset
        } else if let Some(ref device_xaddr) = camera.xaddr {
            let computed = match device::get_system_date_and_time(&self.soap, device_xaddr).await {
                Ok(cam_utc) => auth::compute_clock_offset(cam_utc, Utc::now()),
                Err(_) => Duration::zero(),
            };
            self.clock_offsets
                .lock()
                .await
                .insert(camera.id.clone(), computed);
            computed
        } else {
            Duration::zero()
        };

        Ok(Some(auth::build_wsse_header(username, &password, offset)))
    }

    pub async fn resolve_device_target(&self, camera_id: &str) -> Result<DeviceTarget, AppError> {
        let camera = self.get_camera(camera_id)?;
        let xaddr = camera
            .xaddr
            .clone()
            .ok_or_else(|| AppError::Onvif("Camera does not have an ONVIF device URL".into()))?;
        let auth = self.auth_header_for_camera(&camera).await?;
        Ok(DeviceTarget { xaddr, auth })
    }

    pub async fn resolve_ptz_target(&self, camera_id: &str) -> Result<PtzTarget, AppError> {
        let camera = self.get_camera(camera_id)?;
        let xaddr = camera
            .capabilities
            .ptz_xaddr
            .clone()
            .or_else(|| camera.xaddr.clone())
            .ok_or_else(|| AppError::Onvif("Camera does not advertise an ONVIF PTZ service".into()))?;
        let profile_token = camera
            .preferred_profile_token
            .clone()
            .or_else(|| camera.profiles.first().map(|p| p.token.clone()))
            .ok_or_else(|| AppError::Onvif("Camera has no ONVIF media profile for PTZ".into()))?;
        let auth = self.auth_header_for_camera(&camera).await?;
        Ok(PtzTarget {
            xaddr,
            auth,
            profile_token,
        })
    }
}

fn build_xaddr_from_target(target: &str, port: u16) -> Result<(String, String, u16), AppError> {
    let trimmed = target.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let clean = strip_url_credentials(trimmed)?;
        let url = Url::parse(&clean.sanitized)
            .map_err(|e| AppError::Validation(format!("Invalid ONVIF URL: {e}")))?;
        let ip = url
            .host_str()
            .ok_or_else(|| AppError::Validation("ONVIF URL missing host".into()))?
            .to_string();
        let resolved_port = url.port_or_known_default().unwrap_or(port);
        return Ok((clean.sanitized, ip, resolved_port));
    }

    let (host, parsed_port) = match trimmed.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => match p.parse::<u16>() {
            Ok(port_num) => (h.to_string(), port_num),
            Err(_) => (trimmed.to_string(), port),
        },
        _ => (trimmed.to_string(), port),
    };

    if host.is_empty() {
        return Err(AppError::Validation("Camera host or IP is required".into()));
    }

    let xaddr = if parsed_port == 80 {
        format!("http://{host}/onvif/device_service")
    } else {
        format!("http://{host}:{parsed_port}/onvif/device_service")
    };
    Ok((xaddr, host, parsed_port))
}

fn codec_name_from_rfc6381(rfc: &str) -> String {
    let lower = rfc.to_ascii_lowercase();
    if lower.starts_with("hvc1") || lower.starts_with("hev1") || lower.contains("265") {
        "H265".into()
    } else if lower.starts_with("avc1") || lower.contains("264") {
        "H264".into()
    } else {
        "H264".into()
    }
}

async fn probe_direct_rtsp(
    raw_url: &str,
    username: Option<&str>,
    password: Option<&str>,
) -> Result<ProbeCameraResult, AppError> {
    let clean = strip_url_credentials(raw_url)?;
    let url = Url::parse(&clean.sanitized)
        .map_err(|e| AppError::Validation(format!("Invalid RTSP URL: {e}")))?;
    let host = url
        .host_str()
        .ok_or_else(|| AppError::Validation("RTSP URL missing host".into()))?
        .to_string();

    let effective_user = username
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .or(clean.username);
    let effective_pass = password
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .or(clean.password)
        .unwrap_or_default();

    let mut options = SessionOptions::default();
    if let Some(u) = effective_user {
        options = options.creds(Some(Credentials {
            username: u,
            password: effective_pass,
        }));
    }

    let describe_fut = Session::describe(url, options);
    let session = tokio::time::timeout(StdDuration::from_secs(5), describe_fut)
        .await
        .map_err(|_| AppError::Network("RTSP probe timed out after 5s".into()))?
        .map_err(|e| {
            let msg = e.to_string();
            let lower = msg.to_ascii_lowercase();
            if lower.contains("401") || lower.contains("403") || lower.contains("unauthorized") {
                AppError::Auth("RTSP authentication failed".into())
            } else {
                AppError::Rtsp(format!("RTSP probe failed: {msg}"))
            }
        })?;

    let mut codec = "H264".to_string();
    let mut width = 0u32;
    let mut height = 0u32;
    let mut has_audio = false;

    for stream in session.streams() {
        match stream.media() {
            "video" => {
                if let Some(ParametersRef::Video(v)) = stream.parameters() {
                    codec = codec_name_from_rfc6381(v.rfc6381_codec());
                    let (w, h) = v.pixel_dimensions();
                    width = w;
                    height = h;
                }
            }
            "audio" => {
                has_audio = true;
            }
            _ => {}
        }
    }

    let profile = CameraProfileDto {
        token: "direct".into(),
        name: "Direct RTSP".into(),
        codec,
        width,
        height,
        fps: 0.0,
        rtsp_uri: clean.sanitized.clone(),
    };

    Ok(ProbeCameraResult {
        ip: host.clone(),
        onvif_port: 80,
        xaddr: None,
        rtsp_url: Some(clean.sanitized),
        name: host,
        model: "RTSP Stream".into(),
        capabilities: CameraCapabilitiesDto {
            has_ptz: false,
            has_audio,
            has_profile_g: false,
            media_xaddr: None,
            ptz_xaddr: None,
            imaging_xaddr: None,
            replay_xaddr: None,
            video_source_token: None,
        },
        profiles: vec![profile],
        preferred_profile_token: Some("direct".into()),
        substream_profile_token: None,
    })
}

pub async fn probe_camera(input: ProbeCameraInput) -> Result<ProbeCameraResult, AppError> {
    let target = input.target.trim();
    if target.is_empty() {
        return Err(AppError::Validation("Camera host or RTSP URL is required".into()));
    }

    if target.starts_with("rtsp://") || target.starts_with("rtsps://") {
        return probe_direct_rtsp(
            target,
            input.username.as_deref(),
            input.password.as_deref(),
        )
        .await;
    }

    let port = input.onvif_port.unwrap_or(80);
    let (xaddr, ip, resolved_port) = build_xaddr_from_target(target, port)?;
    let soap = soap::SoapClient::new();

    let clock_offset = match device::get_system_date_and_time(&soap, &xaddr).await {
        Ok(cam_utc) => auth::compute_clock_offset(cam_utc, Utc::now()),
        Err(_) => Duration::zero(),
    };

    let username = input.username.unwrap_or_default();
    let password = input.password.unwrap_or_default();
    let has_creds = !username.trim().is_empty() || !password.is_empty();
    let make_auth = || {
        if has_creds {
            Some(auth::build_wsse_header(username.trim(), &password, clock_offset))
        } else {
            None
        }
    };

    let auth_header = make_auth();
    let endpoints =
        device::get_services_or_capabilities(&soap, &xaddr, auth_header.as_deref()).await?;

    let media_xaddr = endpoints
        .preferred_media_xaddr()
        .ok_or_else(|| AppError::Onvif("Camera did not advertise an ONVIF Media service".into()))?
        .to_string();

    let auth_header = make_auth();
    let mut parsed_profiles =
        media::get_profiles(&soap, &media_xaddr, auth_header.as_deref()).await?;

    if parsed_profiles.profiles.is_empty() {
        return Err(AppError::Onvif("Camera returned zero media profiles".into()));
    }

    for profile in &mut parsed_profiles.profiles {
        let auth_header = make_auth();
        if let Ok(raw_uri) =
            media::get_stream_uri(&soap, &media_xaddr, auth_header.as_deref(), &profile.token)
                .await
        {
            if let Ok(clean) = strip_url_credentials(&raw_uri) {
                profile.rtsp_uri = clean.sanitized;
            }
        }
    }

    parsed_profiles
        .profiles
        .retain(|p| !p.rtsp_uri.is_empty());

    if parsed_profiles.profiles.is_empty() {
        return Err(AppError::Onvif("Unable to resolve RTSP stream URI for camera".into()));
    }

    let (preferred, substream) = media::select_preferred_profiles(&parsed_profiles.profiles);

    Ok(ProbeCameraResult {
        ip: ip.clone(),
        onvif_port: resolved_port,
        xaddr: Some(xaddr),
        rtsp_url: None,
        name: ip,
        model: "ONVIF Camera".into(),
        capabilities: CameraCapabilitiesDto {
            has_ptz: endpoints.has_ptz || parsed_profiles.has_ptz,
            has_audio: parsed_profiles.has_audio,
            has_profile_g: endpoints.has_profile_g,
            media_xaddr: Some(media_xaddr),
            ptz_xaddr: endpoints.ptz_xaddr,
            imaging_xaddr: endpoints.imaging_xaddr,
            replay_xaddr: endpoints.replay_xaddr,
            video_source_token: None,
        },
        profiles: parsed_profiles.profiles,
        preferred_profile_token: preferred,
        substream_profile_token: substream,
    })
}
