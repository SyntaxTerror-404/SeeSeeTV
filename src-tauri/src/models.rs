use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TransportProtocol {
    #[default]
    Tcp,
    Udp,
}

impl TransportProtocol {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tcp => "tcp",
            Self::Udp => "udp",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "udp" => Self::Udp,
            _ => Self::Tcp,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CameraCapabilitiesDto {
    pub has_ptz: bool,
    pub has_audio: bool,
    pub has_profile_g: bool,
    pub media_xaddr: Option<String>,
    pub ptz_xaddr: Option<String>,
    pub imaging_xaddr: Option<String>,
    pub replay_xaddr: Option<String>,
    #[serde(default)]
    pub search_xaddr: Option<String>,
    #[serde(default)]
    pub video_source_token: Option<String>,
    #[serde(default)]
    pub is_media2: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraProfileDto {
    pub token: String,
    pub name: String,
    pub codec: String,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub rtsp_uri: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraRecordDto {
    pub id: String,
    pub name: String,
    pub ip: String,
    pub onvif_port: u16,
    pub xaddr: Option<String>,
    pub rtsp_url: Option<String>,
    pub username: String,
    pub transport: TransportProtocol,
    pub preferred_profile_token: Option<String>,
    pub substream_profile_token: Option<String>,
    pub capabilities: CameraCapabilitiesDto,
    pub profiles: Vec<CameraProfileDto>,
    pub sort_order: i32,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveCameraInput {
    pub id: Option<String>,
    pub name: String,
    pub ip: String,
    pub onvif_port: Option<u16>,
    pub xaddr: Option<String>,
    pub rtsp_url: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub transport: Option<TransportProtocol>,
    pub preferred_profile_token: Option<String>,
    pub substream_profile_token: Option<String>,
    pub capabilities: Option<CameraCapabilitiesDto>,
    pub profiles: Option<Vec<CameraProfileDto>>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredCameraDto {
    pub id: String,
    pub name: String,
    pub ip: String,
    pub port: u16,
    pub xaddr: String,
    pub model: String,
    pub location: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeCameraInput {
    pub target: String,
    pub onvif_port: Option<u16>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub transport: Option<TransportProtocol>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeCameraResult {
    pub ip: String,
    pub onvif_port: u16,
    pub xaddr: Option<String>,
    pub rtsp_url: Option<String>,
    pub name: String,
    pub model: String,
    pub capabilities: CameraCapabilitiesDto,
    pub profiles: Vec<CameraProfileDto>,
    pub preferred_profile_token: Option<String>,
    pub substream_profile_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamStartResponse {
    pub camera_id: String,
    pub profile_token: String,
    pub sdp_answer: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamState {
    Disconnected,
    Connecting,
    Streaming,
    Reconnecting,
    AuthError,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraStatusEvent {
    pub camera_id: String,
    pub state: StreamState,
    pub profile_token: Option<String>,
    pub bitrate_kbps: u32,
    pub fps: f32,
    pub codec: Option<String>,
    pub resolution: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HevcUnsupportedEvent {
    pub camera_id: String,
    pub active_profile: String,
    pub suggested_h264_profile: Option<CameraProfileDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingDto {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtzPresetDto {
    pub id: String,
    pub camera_id: String,
    pub onvif_token: String,
    pub name: String,
    pub hotkey: Option<u8>,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavePtzPresetInput {
    pub id: Option<String>,
    pub camera_id: String,
    pub onvif_token: Option<String>,
    pub name: String,
    pub hotkey: Option<u8>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtzTourStepDto {
    pub preset_id: String,
    pub dwell_secs: u64,
    #[serde(default = "default_tour_speed")]
    pub speed: f32,
}

fn default_tour_speed() -> f32 {
    0.6
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtzTourDto {
    pub id: String,
    pub camera_id: String,
    pub name: String,
    pub steps: Vec<PtzTourStepDto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavePtzTourInput {
    pub id: Option<String>,
    pub camera_id: String,
    pub name: String,
    pub steps: Vec<PtzTourStepDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtzTourStateEvent {
    pub camera_id: String,
    pub tour_id: Option<String>,
    pub active: bool,
    pub current_preset_id: Option<String>,
}
