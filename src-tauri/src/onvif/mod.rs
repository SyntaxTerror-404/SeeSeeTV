pub mod auth;
pub mod device;
pub mod discovery;
pub mod imaging;
pub mod media;
pub mod ptz;
pub mod replay;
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
use crate::media::snapshot::validate_allowed_host_url;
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

#[derive(Debug, Clone)]
pub struct CameraAuthParams {
    username: String,
    password: String,
    clock_offset: Duration,
}

impl CameraAuthParams {
    pub fn next_header(&self) -> String {
        auth::build_wsse_header(&self.username, &self.password, self.clock_offset)
    }
}

#[derive(Debug, Clone)]
pub struct ProfileGTargets {
    pub search_xaddr: String,
    pub replay_xaddr: String,
    pub auth: Option<CameraAuthParams>,
}

pub struct OnvifClientContext {
    pub db: Arc<Database>,
    pub credentials: Arc<dyn CredentialStore>,
    pub soap: soap::SoapClient,
    clock_offsets: Mutex<HashMap<String, Duration>>,
    video_source_tokens: Mutex<HashMap<String, String>>,
    imaging_options: Mutex<HashMap<String, imaging::ImagingOptions>>,
}

impl OnvifClientContext {
    pub fn new(db: Arc<Database>, credentials: Arc<dyn CredentialStore>) -> Self {
        Self {
            db,
            credentials,
            soap: soap::SoapClient::new(),
            clock_offsets: Mutex::new(HashMap::new()),
            video_source_tokens: Mutex::new(HashMap::new()),
            imaging_options: Mutex::new(HashMap::new()),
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

    pub async fn evict_camera_cache(&self, camera_id: &str) {
        self.clock_offsets.lock().await.remove(camera_id);
        self.video_source_tokens.lock().await.remove(camera_id);
        self.imaging_options.lock().await.remove(camera_id);
    }

    pub async fn resolve_camera_auth_params(
        &self,
        camera: &CameraRecordDto,
    ) -> Result<Option<CameraAuthParams>, AppError> {
        let password = self.credentials.get_password(&camera.id)?.unwrap_or_default();
        let username = camera.username.trim();
        if username.is_empty() && password.is_empty() {
            return Ok(None);
        }

        let cached_offset = {
            let guard = self.clock_offsets.lock().await;
            guard.get(&camera.id).copied()
        };
        let clock_offset = if let Some(cached) = cached_offset {
            cached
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

        Ok(Some(CameraAuthParams {
            username: username.to_string(),
            password,
            clock_offset,
        }))
    }

    pub async fn auth_header_for_camera(
        &self,
        camera: &CameraRecordDto,
    ) -> Result<Option<String>, AppError> {
        Ok(self
            .resolve_camera_auth_params(camera)
            .await?
            .map(|p| p.next_header()))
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

    pub async fn resolve_imaging_target(
        &self,
        camera_id: &str,
    ) -> Result<(String, Option<CameraAuthParams>, String), AppError> {
        let camera = self.get_camera(camera_id)?;
        let imaging_xaddr = camera
            .capabilities
            .imaging_xaddr
            .clone()
            .or_else(|| camera.xaddr.clone())
            .ok_or_else(|| {
                AppError::Onvif("Camera does not advertise an ONVIF Imaging service".into())
            })?;
        let auth_params = self.resolve_camera_auth_params(&camera).await?;

        if let Some(tok) = self
            .video_source_tokens
            .lock()
            .await
            .get(camera_id)
            .cloned()
            .or_else(|| camera.capabilities.video_source_token.clone())
        {
            return Ok((imaging_xaddr, auth_params, tok));
        }

        let media_xaddr = camera
            .capabilities
            .media_xaddr
            .clone()
            .or_else(|| camera.xaddr.clone())
            .ok_or_else(|| {
                AppError::Onvif("Camera does not advertise an ONVIF Media service".into())
            })?;

        let mut resolved = None;
        let auth_vs = auth_params.as_ref().map(CameraAuthParams::next_header);
        if let Ok(sources) =
            media::get_video_sources(&self.soap, &media_xaddr, auth_vs.as_deref()).await
        {
            resolved = sources.into_iter().next();
        }
        if resolved.is_none() {
            let auth_prof = auth_params.as_ref().map(CameraAuthParams::next_header);
            if let Ok(parsed) = media::get_profiles(
                &self.soap,
                &media_xaddr,
                auth_prof.as_deref(),
                camera.capabilities.is_media2,
            )
            .await
            {
                resolved = parsed.video_source_token;
            }
        }

        let token = resolved.ok_or_else(|| {
            AppError::Onvif("Unable to resolve ONVIF VideoSourceToken for Imaging".into())
        })?;
        self.video_source_tokens
            .lock()
            .await
            .insert(camera_id.to_string(), token.clone());
        Ok((imaging_xaddr, auth_params, token))
    }

    async fn ensure_imaging_options(
        &self,
        camera_id: &str,
        imaging_xaddr: &str,
        auth_params: Option<&CameraAuthParams>,
        video_source_token: &str,
    ) -> imaging::ImagingOptions {
        if let Some(cached) = self.imaging_options.lock().await.get(camera_id).cloned() {
            return cached;
        }
        let auth_opts = auth_params.map(CameraAuthParams::next_header);
        let options = imaging::get_options(
            &self.soap,
            imaging_xaddr,
            auth_opts.as_deref(),
            video_source_token,
        )
        .await
        .unwrap_or_default();
        self.imaging_options
            .lock()
            .await
            .insert(camera_id.to_string(), options.clone());
        options
    }

    pub async fn get_imaging_state(
        &self,
        camera_id: &str,
    ) -> Result<imaging::ImagingStateDto, AppError> {
        let (xaddr, auth_params, vst) = self.resolve_imaging_target(camera_id).await?;
        let options = self
            .ensure_imaging_options(camera_id, &xaddr, auth_params.as_ref(), &vst)
            .await;
        let auth_get = auth_params.as_ref().map(CameraAuthParams::next_header);
        let settings = imaging::get_imaging_settings(
            &self.soap,
            &xaddr,
            auth_get.as_deref(),
            &vst,
            &options,
        )
        .await?;
        Ok(imaging::ImagingStateDto {
            camera_id: camera_id.to_string(),
            settings,
            defaults: imaging::ImagingSettingsDto::default(),
        })
    }

    pub async fn set_imaging(
        &self,
        camera_id: &str,
        patch: imaging::ImagingPatchDto,
    ) -> Result<imaging::ImagingSettingsDto, AppError> {
        let (xaddr, auth_params, vst) = self.resolve_imaging_target(camera_id).await?;
        let options = self
            .ensure_imaging_options(camera_id, &xaddr, auth_params.as_ref(), &vst)
            .await;
        let auth_set = auth_params.as_ref().map(CameraAuthParams::next_header);
        imaging::set_imaging_settings(
            &self.soap,
            &xaddr,
            auth_set.as_deref(),
            &vst,
            &patch,
            &options,
        )
        .await?;
        let auth_get = auth_params.as_ref().map(CameraAuthParams::next_header);
        imaging::get_imaging_settings(
            &self.soap,
            &xaddr,
            auth_get.as_deref(),
            &vst,
            &options,
        )
        .await
    }

    pub async fn reset_imaging(
        &self,
        camera_id: &str,
    ) -> Result<imaging::ImagingSettingsDto, AppError> {
        let (xaddr, auth_params, vst) = self.resolve_imaging_target(camera_id).await?;
        let options = self
            .ensure_imaging_options(camera_id, &xaddr, auth_params.as_ref(), &vst)
            .await;
        let defaults = imaging::ImagingSettingsDto::default();
        let patch = imaging::ImagingPatchDto {
            ir: Some(defaults.ir),
            brightness: Some(defaults.brightness),
            contrast: Some(defaults.contrast),
            saturation: Some(defaults.saturation),
            sharpness: Some(defaults.sharpness),
        };
        let auth_set = auth_params.as_ref().map(CameraAuthParams::next_header);
        imaging::set_imaging_settings(
            &self.soap,
            &xaddr,
            auth_set.as_deref(),
            &vst,
            &patch,
            &options,
        )
        .await?;
        let auth_get = auth_params.as_ref().map(CameraAuthParams::next_header);
        Ok(
            imaging::get_imaging_settings(&self.soap, &xaddr, auth_get.as_deref(), &vst, &options)
                .await
                .unwrap_or(defaults),
        )
    }

    pub async fn get_device_info(
        &self,
        camera_id: &str,
    ) -> Result<device::DeviceInformationDto, AppError> {
        let target = self.resolve_device_target(camera_id).await?;
        device::get_device_information(&self.soap, &target.xaddr, target.auth.as_deref()).await
    }

    pub async fn sync_device_time(&self, camera_id: &str) -> Result<(), AppError> {
        let target = self.resolve_device_target(camera_id).await?;
        device::set_system_date_and_time(
            &self.soap,
            &target.xaddr,
            target.auth.as_deref(),
            Utc::now(),
        )
        .await?;
        self.invalidate_clock_offset(camera_id).await;
        Ok(())
    }

    pub async fn reboot_device(&self, camera_id: &str) -> Result<String, AppError> {
        let target = self.resolve_device_target(camera_id).await?;
        device::system_reboot(&self.soap, &target.xaddr, target.auth.as_deref()).await
    }

    pub async fn resolve_profile_g_targets(
        &self,
        camera_id: &str,
    ) -> Result<ProfileGTargets, AppError> {
        let camera = self.get_camera(camera_id)?;
        let search_xaddr = camera
            .capabilities
            .search_xaddr
            .clone()
            .or_else(|| camera.capabilities.replay_xaddr.clone())
            .ok_or_else(|| {
                AppError::Onvif("Camera does not support ONVIF Profile G playback".into())
            })?;
        let replay_xaddr = camera
            .capabilities
            .replay_xaddr
            .clone()
            .or_else(|| camera.capabilities.search_xaddr.clone())
            .ok_or_else(|| {
                AppError::Onvif("Camera does not support ONVIF Profile G playback".into())
            })?;
        let auth = self.resolve_camera_auth_params(&camera).await?;
        Ok(ProfileGTargets {
            search_xaddr,
            replay_xaddr,
            auth,
        })
    }

    pub async fn list_replay_segments(
        &self,
        camera_id: &str,
        date_iso: &str,
        tz_offset_mins: Option<i32>,
    ) -> Result<replay::ReplaySegmentsResponseDto, AppError> {
        let (win_start, win_end) = replay::parse_date_window_with_offset(date_iso, tz_offset_mins)?;
        let targets = self.resolve_profile_g_targets(camera_id).await?;

        let auth_summary = targets.auth.as_ref().map(CameraAuthParams::next_header);
        let summary = replay::get_recording_summary(
            &self.soap,
            &targets.search_xaddr,
            auth_summary.as_deref(),
        )
        .await
        .ok();

        let auth_find = targets.auth.as_ref().map(CameraAuthParams::next_header);
        let search_token = replay::find_recordings(
            &self.soap,
            &targets.search_xaddr,
            auth_find.as_deref(),
            128,
        )
        .await?;

        let mut recordings: Vec<replay::RecordingInfo> = Vec::new();
        let mut seen_tokens: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut last_err: Option<AppError> = None;

        for _ in 0..3 {
            let remaining = 128u32.saturating_sub(recordings.len() as u32);
            if remaining == 0 {
                break;
            }
            let auth_results = targets.auth.as_ref().map(CameraAuthParams::next_header);
            match replay::get_recording_search_results(
                &self.soap,
                &targets.search_xaddr,
                auth_results.as_deref(),
                &search_token,
                1,
                remaining,
            )
            .await
            {
                Ok(page) => {
                    for rec in page.recordings {
                        if seen_tokens.insert(rec.recording_token.clone()) {
                            recordings.push(rec);
                        }
                    }
                    if page.completed {
                        break;
                    }
                }
                Err(e) => {
                    last_err = Some(e);
                    break;
                }
            }
        }

        let auth_end = targets.auth.as_ref().map(CameraAuthParams::next_header);
        replay::end_search(
            &self.soap,
            &targets.search_xaddr,
            auth_end.as_deref(),
            &search_token,
        )
        .await;

        if recordings.is_empty() {
            if let Some(err) = last_err {
                return Err(err);
            }
        }
        let segments =
            replay::build_segments_for_window(&recordings, summary.as_ref(), win_start, win_end);

        Ok(replay::ReplaySegmentsResponseDto {
            date_iso: date_iso.trim().to_string(),
            data_from_iso: summary.as_ref().map(|s| s.data_from.to_rfc3339()),
            data_until_iso: summary.as_ref().map(|s| s.data_until.to_rfc3339()),
            segments,
        })
    }

    pub async fn get_replay_rtsp_uri(
        &self,
        camera_id: &str,
        recording_token: &str,
    ) -> Result<String, AppError> {
        let targets = self.resolve_profile_g_targets(camera_id).await?;
        let auth_replay = targets.auth.as_ref().map(CameraAuthParams::next_header);
        replay::get_replay_uri(
            &self.soap,
            &targets.replay_xaddr,
            auth_replay.as_deref(),
            recording_token,
        )
        .await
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
            search_xaddr: None,
            video_source_token: None,
            is_media2: false,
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

    let endpoints =
        device::get_services_or_capabilities(&soap, &xaddr, &make_auth).await?;

    let mut allowed_hosts = vec![ip.to_ascii_lowercase()];
    if let Ok(u) = Url::parse(&xaddr) {
        if let Some(h) = u.host_str() {
            let hl = h.to_ascii_lowercase();
            if !allowed_hosts.contains(&hl) {
                allowed_hosts.push(hl);
            }
        }
    }

    let validate_opt_xaddr = |opt: Option<String>| -> Option<String> {
        opt.and_then(|u| {
            validate_allowed_host_url(&u, &allowed_hosts, &["http", "https"])
                .ok()
                .map(|parsed| parsed.to_string())
        })
    };

    let (raw_media_xaddr, is_media2) = endpoints
        .preferred_media()
        .ok_or_else(|| AppError::Onvif("Camera did not advertise an ONVIF Media service".into()))?;
    let media_xaddr = validate_allowed_host_url(raw_media_xaddr, &allowed_hosts, &["http", "https"])?
        .to_string();

    let ptz_xaddr = validate_opt_xaddr(endpoints.ptz_xaddr);
    let imaging_xaddr = validate_opt_xaddr(endpoints.imaging_xaddr);
    let replay_xaddr = validate_opt_xaddr(endpoints.replay_xaddr);
    let search_xaddr = validate_opt_xaddr(endpoints.search_xaddr);

    let auth_header = make_auth();
    let mut parsed_profiles =
        media::get_profiles(&soap, &media_xaddr, auth_header.as_deref(), is_media2).await?;

    if parsed_profiles.profiles.is_empty() {
        return Err(AppError::Onvif("Camera returned zero media profiles".into()));
    }

    for profile in &mut parsed_profiles.profiles {
        let auth_header = make_auth();
        if let Ok(raw_uri) = media::get_stream_uri(
            &soap,
            &media_xaddr,
            auth_header.as_deref(),
            &profile.token,
            is_media2,
        )
        .await
        {
            if let Ok(clean_url) =
                validate_allowed_host_url(&raw_uri, &allowed_hosts, &["rtsp", "rtsps"])
            {
                profile.rtsp_uri = clean_url.to_string();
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

    let auth_header = make_auth();
    let device_info =
        device::get_device_information(&soap, &xaddr, auth_header.as_deref())
            .await
            .ok();
    let model = device_info
        .as_ref()
        .map(|d| d.model.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("ONVIF Camera")
        .to_string();

    Ok(ProbeCameraResult {
        ip: ip.clone(),
        onvif_port: resolved_port,
        xaddr: Some(xaddr),
        rtsp_url: None,
        name: ip,
        model,
        capabilities: CameraCapabilitiesDto {
            has_ptz: ptz_xaddr.is_some() || parsed_profiles.has_ptz,
            has_audio: parsed_profiles.has_audio,
            has_profile_g: replay_xaddr.is_some() || search_xaddr.is_some(),
            media_xaddr: Some(media_xaddr),
            ptz_xaddr,
            imaging_xaddr,
            replay_xaddr,
            search_xaddr,
            video_source_token: parsed_profiles.video_source_token,
            is_media2,
        },
        profiles: parsed_profiles.profiles,
        preferred_profile_token: preferred,
        substream_profile_token: substream,
    })
}

#[cfg(test)]
mod tests {
    use super::build_xaddr_from_target;
    use crate::media::snapshot::validate_allowed_host_url;

    #[test]
    fn builds_xaddr_for_ip_host_port_and_full_url() {
        let (x1, ip1, p1) = build_xaddr_from_target("192.168.1.50", 80).unwrap();
        assert_eq!(x1, "http://192.168.1.50/onvif/device_service");
        assert_eq!(ip1, "192.168.1.50");
        assert_eq!(p1, 80);

        let (x2, ip2, p2) = build_xaddr_from_target("192.168.1.50:2020", 80).unwrap();
        assert_eq!(x2, "http://192.168.1.50:2020/onvif/device_service");
        assert_eq!(ip2, "192.168.1.50");
        assert_eq!(p2, 2020);

        let (x3, ip3, p3) =
            build_xaddr_from_target("http://admin:pw@192.168.1.51:8080/onvif/device_service", 80)
                .unwrap();
        assert_eq!(x3, "http://192.168.1.51:8080/onvif/device_service");
        assert_eq!(ip3, "192.168.1.51");
        assert_eq!(p3, 8080);

        assert!(build_xaddr_from_target("", 80).is_err());
    }

    #[test]
    fn host_validator_pins_onvif_and_rtsp_uris_to_probed_host() {
        let allowed = vec!["192.168.1.50".to_string()];
        assert!(validate_allowed_host_url(
            "http://192.168.1.50:8080/onvif/media2",
            &allowed,
            &["http", "https"]
        )
        .is_ok());
        assert!(validate_allowed_host_url(
            "http://192.168.1.99/onvif/media",
            &allowed,
            &["http", "https"]
        )
        .is_err());
        assert!(validate_allowed_host_url(
            "rtsp://user:pass@192.168.1.50:554/stream1",
            &allowed,
            &["rtsp", "rtsps"]
        )
        .is_ok());
        assert!(validate_allowed_host_url(
            "rtsp://10.0.0.1:554/stream1",
            &allowed,
            &["rtsp", "rtsps"]
        )
        .is_err());
    }
}
