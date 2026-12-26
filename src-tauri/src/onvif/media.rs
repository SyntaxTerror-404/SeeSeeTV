use roxmltree::Document;

use crate::error::AppError;
use crate::models::CameraProfileDto;
use crate::onvif::auth::xml_escape;
use crate::onvif::soap::{
    attr_ignore_ns, child_text, child_text_recursive, find_all, find_descendant, SoapClient,
};

const SOAP_GET_PROFILES_ACTION: &str = "http://www.onvif.org/ver10/media/wsdl/GetProfiles";
const SOAP_MEDIA2_GET_PROFILES_ACTION: &str = "http://www.onvif.org/ver20/media/wsdl/GetProfiles";
const SOAP_GET_STREAM_URI_ACTION: &str = "http://www.onvif.org/ver10/media/wsdl/GetStreamUri";
const SOAP_MEDIA2_GET_STREAM_URI_ACTION: &str =
    "http://www.onvif.org/ver20/media/wsdl/GetStreamUri";
const SOAP_GET_SNAPSHOT_URI_ACTION: &str =
    "http://www.onvif.org/ver10/media/wsdl/GetSnapshotUri";
const SOAP_MEDIA2_GET_SNAPSHOT_URI_ACTION: &str =
    "http://www.onvif.org/ver20/media/wsdl/GetSnapshotUri";
const SOAP_GET_VIDEO_SOURCES_ACTION: &str =
    "http://www.onvif.org/ver10/media/wsdl/GetVideoSources";

#[derive(Debug, Clone)]
pub struct ParsedProfiles {
    pub profiles: Vec<CameraProfileDto>,
    pub has_ptz: bool,
    pub has_audio: bool,
    pub video_source_token: Option<String>,
}

fn normalize_codec(raw: &str) -> String {
    let upper = raw.trim().to_ascii_uppercase();
    if upper.contains("265") || upper.contains("HEVC") {
        "H265".into()
    } else if upper.contains("264") || upper.contains("AVC") {
        "H264".into()
    } else if upper.contains("JPEG") || upper.contains("MJPG") {
        "MJPEG".into()
    } else if upper.is_empty() {
        "H264".into()
    } else {
        upper
    }
}

pub async fn get_profiles(
    soap: &SoapClient,
    media_xaddr: &str,
    security_header: Option<&str>,
    is_media2: bool,
) -> Result<ParsedProfiles, AppError> {
    let (action, body) = if is_media2 {
        (
            SOAP_MEDIA2_GET_PROFILES_ACTION,
            "<tr2:GetProfiles><tr2:Type>All</tr2:Type></tr2:GetProfiles>",
        )
    } else {
        (SOAP_GET_PROFILES_ACTION, "<trt:GetProfiles/>")
    };
    let xml = soap
        .post_soap(media_xaddr, action, body, security_header)
        .await?;
    parse_get_profiles(&xml)
}

pub fn parse_get_profiles(xml: &str) -> Result<ParsedProfiles, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid GetProfiles XML: {e}")))?;

    let mut profiles = Vec::new();
    let mut has_ptz = false;
    let mut has_audio = false;
    let mut video_source_token: Option<String> = None;

    for profile in find_all(doc.root_element(), "Profiles") {
        let Some(token) = attr_ignore_ns(profile, "token") else {
            continue;
        };
        let name = child_text(profile, "Name").unwrap_or(token).to_string();

        if video_source_token.is_none() {
            if let Some(vsc) = find_descendant(profile, "VideoSourceConfiguration")
                .or_else(|| find_descendant(profile, "VideoSource"))
            {
                if let Some(src_tok) = child_text(vsc, "SourceToken").filter(|s| !s.is_empty()) {
                    video_source_token = Some(src_tok.to_string());
                }
            }
        }

        if find_descendant(profile, "PTZConfiguration").is_some()
            || find_descendant(profile, "PTZ").is_some()
        {
            has_ptz = true;
        }
        if find_descendant(profile, "AudioEncoderConfiguration").is_some()
            || find_descendant(profile, "AudioEncoder").is_some()
            || find_descendant(profile, "AudioSourceConfiguration").is_some()
            || find_descendant(profile, "AudioSource").is_some()
        {
            has_audio = true;
        }

        let mut codec = "H264".to_string();
        let mut width = 0u32;
        let mut height = 0u32;
        let mut fps = 0.0f32;

        if let Some(video_cfg) = find_descendant(profile, "VideoEncoderConfiguration")
            .or_else(|| find_descendant(profile, "VideoEncoder"))
        {
            if let Some(enc) = child_text(video_cfg, "Encoding") {
                codec = normalize_codec(enc);
            }
            if let Some(res) = find_descendant(video_cfg, "Resolution") {
                width = child_text(res, "Width")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                height = child_text(res, "Height")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
            }
            if let Some(rate) = find_descendant(video_cfg, "RateControl") {
                fps = child_text(rate, "FrameRateLimit")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0.0);
            }
        }

        profiles.push(CameraProfileDto {
            token: token.to_string(),
            name,
            codec,
            width,
            height,
            fps,
            rtsp_uri: String::new(),
        });
    }

    Ok(ParsedProfiles {
        profiles,
        has_ptz,
        has_audio,
        video_source_token,
    })
}

pub async fn get_video_sources(
    soap: &SoapClient,
    media_xaddr: &str,
    security_header: Option<&str>,
) -> Result<Vec<String>, AppError> {
    let xml = soap
        .post_soap(
            media_xaddr,
            SOAP_GET_VIDEO_SOURCES_ACTION,
            "<trt:GetVideoSources/>",
            security_header,
        )
        .await?;
    parse_video_sources(&xml)
}

pub fn parse_video_sources(xml: &str) -> Result<Vec<String>, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid GetVideoSources XML: {e}")))?;

    let mut tokens = Vec::new();
    for vs in find_all(doc.root_element(), "VideoSources") {
        if let Some(token) = attr_ignore_ns(vs, "token")
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            tokens.push(token.to_string());
        }
    }
    Ok(tokens)
}

pub(crate) fn build_stream_uri_body(profile_token: &str, is_media2: bool) -> String {
    let escaped = xml_escape(profile_token);
    if is_media2 {
        format!(
            r#"<tr2:GetStreamUri><tr2:Protocol>RTSP</tr2:Protocol><tr2:ProfileToken>{escaped}</tr2:ProfileToken></tr2:GetStreamUri>"#
        )
    } else {
        format!(
            r#"<trt:GetStreamUri><trt:StreamSetup><tt:Stream>RTP-Unicast</tt:Stream><tt:Transport><tt:Protocol>RTSP</tt:Protocol></tt:Transport></trt:StreamSetup><trt:ProfileToken>{escaped}</trt:ProfileToken></trt:GetStreamUri>"#
        )
    }
}

pub async fn get_stream_uri(
    soap: &SoapClient,
    media_xaddr: &str,
    security_header: Option<&str>,
    profile_token: &str,
    is_media2: bool,
) -> Result<String, AppError> {
    let action = if is_media2 {
        SOAP_MEDIA2_GET_STREAM_URI_ACTION
    } else {
        SOAP_GET_STREAM_URI_ACTION
    };
    let body = build_stream_uri_body(profile_token, is_media2);
    let xml = soap
        .post_soap(media_xaddr, action, &body, security_header)
        .await?;
    parse_stream_uri(&xml)
}

pub fn parse_stream_uri(xml: &str) -> Result<String, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid GetStreamUri XML: {e}")))?;
    child_text_recursive(doc.root_element(), "Uri")
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .ok_or_else(|| AppError::Onvif("Missing RTSP Uri in GetStreamUri response".into()))
}

pub async fn get_snapshot_uri(
    soap: &SoapClient,
    media_xaddr: &str,
    security_header: Option<&str>,
    profile_token: &str,
    is_media2: bool,
) -> Result<String, AppError> {
    let escaped = xml_escape(profile_token);
    let (action, body) = if is_media2 {
        (
            SOAP_MEDIA2_GET_SNAPSHOT_URI_ACTION,
            format!(r#"<tr2:GetSnapshotUri><tr2:ProfileToken>{escaped}</tr2:ProfileToken></tr2:GetSnapshotUri>"#),
        )
    } else {
        (
            SOAP_GET_SNAPSHOT_URI_ACTION,
            format!(r#"<trt:GetSnapshotUri><trt:ProfileToken>{escaped}</trt:ProfileToken></trt:GetSnapshotUri>"#),
        )
    };
    let xml = soap
        .post_soap(media_xaddr, action, &body, security_header)
        .await?;
    parse_snapshot_uri(&xml)
}

pub fn parse_snapshot_uri(xml: &str) -> Result<String, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid GetSnapshotUri XML: {e}")))?;
    child_text_recursive(doc.root_element(), "Uri")
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .ok_or_else(|| AppError::Onvif("Missing Snapshot Uri in GetSnapshotUri response".into()))
}

pub fn select_preferred_profiles(
    profiles: &[CameraProfileDto],
) -> (Option<String>, Option<String>) {
    if profiles.is_empty() {
        return (None, None);
    }

    let mut ranked: Vec<&CameraProfileDto> = profiles.iter().collect();
    ranked.sort_by(|a, b| {
        let area_a = u64::from(a.width) * u64::from(a.height);
        let area_b = u64::from(b.width) * u64::from(b.height);
        area_b
            .cmp(&area_a)
            .then_with(|| (b.codec == "H264").cmp(&(a.codec == "H264")))
    });

    let preferred = ranked.first().map(|p| p.token.clone());

    let substream = ranked
        .iter()
        .rev()
        .find(|p| Some(&p.token) != preferred.as_ref() && p.codec == "H264")
        .or_else(|| {
            ranked
                .iter()
                .rev()
                .find(|p| Some(&p.token) != preferred.as_ref())
        })
        .map(|p| p.token.clone());

    (preferred, substream)
}

#[cfg(test)]
mod tests {
    use super::{
        parse_get_profiles, parse_snapshot_uri, parse_stream_uri, parse_video_sources,
        select_preferred_profiles,
    };

    #[test]
    fn parses_profiles_and_selects_main_and_h264_substream() {
        let xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><trt:GetProfilesResponse xmlns:trt="http://www.onvif.org/ver10/media/wsdl" xmlns:tt="http://www.onvif.org/ver10/schema">
            <trt:Profiles token="profile_1" fixed="true">
              <tt:Name>mainStream</tt:Name>
              <tt:VideoSourceConfiguration token="vsc_1">
                <tt:SourceToken>VideoSource_1</tt:SourceToken>
              </tt:VideoSourceConfiguration>
              <tt:VideoEncoderConfiguration>
                <tt:Encoding>H265</tt:Encoding>
                <tt:Resolution><tt:Width>2560</tt:Width><tt:Height>1440</tt:Height></tt:Resolution>
                <tt:RateControl><tt:FrameRateLimit>25</tt:FrameRateLimit></tt:RateControl>
              </tt:VideoEncoderConfiguration>
              <tt:AudioEncoderConfiguration/>
              <tt:PTZConfiguration/>
            </trt:Profiles>
            <trt:Profiles token="profile_2" fixed="true">
              <tt:Name>subStream</tt:Name>
              <tt:VideoEncoderConfiguration>
                <tt:Encoding>H264</tt:Encoding>
                <tt:Resolution><tt:Width>640</tt:Width><tt:Height>360</tt:Height></tt:Resolution>
                <tt:RateControl><tt:FrameRateLimit>15</tt:FrameRateLimit></tt:RateControl>
              </tt:VideoEncoderConfiguration>
            </trt:Profiles>
          </trt:GetProfilesResponse></s:Body>
        </s:Envelope>"#;

        let parsed = parse_get_profiles(xml).unwrap();
        assert!(parsed.has_ptz);
        assert!(parsed.has_audio);
        assert_eq!(parsed.video_source_token.as_deref(), Some("VideoSource_1"));
        assert_eq!(parsed.profiles.len(), 2);
        assert_eq!(parsed.profiles[0].codec, "H265");
        assert_eq!(parsed.profiles[1].codec, "H264");

        let (pref, sub) = select_preferred_profiles(&parsed.profiles);
        assert_eq!(pref.as_deref(), Some("profile_1"));
        assert_eq!(sub.as_deref(), Some("profile_2"));
    }

    #[test]
    fn parses_video_sources_tokens() {
        let xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><trt:GetVideoSourcesResponse xmlns:trt="http://www.onvif.org/ver10/media/wsdl">
            <trt:VideoSources token="vs_0"/>
          </trt:GetVideoSourcesResponse></s:Body>
        </s:Envelope>"#;
        assert_eq!(parse_video_sources(xml).unwrap(), vec!["vs_0".to_string()]);
    }

    #[test]
    fn parses_get_stream_uri() {
        let xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><trt:GetStreamUriResponse xmlns:trt="http://www.onvif.org/ver10/media/wsdl" xmlns:tt="http://www.onvif.org/ver10/schema">
            <trt:MediaUri><tt:Uri>rtsp://192.168.1.42:554/Streaming/Channels/101</tt:Uri></trt:MediaUri>
          </trt:GetStreamUriResponse></s:Body>
        </s:Envelope>"#;
        let uri = parse_stream_uri(xml).unwrap();
        assert_eq!(uri, "rtsp://192.168.1.42:554/Streaming/Channels/101");
    }

    #[test]
    fn parses_get_snapshot_uri() {
        let xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><trt:GetSnapshotUriResponse xmlns:trt="http://www.onvif.org/ver10/media/wsdl" xmlns:tt="http://www.onvif.org/ver10/schema">
            <trt:MediaUri><tt:Uri>http://192.168.1.42/onvif-http/snapshot?Profile_1</tt:Uri></trt:MediaUri>
          </trt:GetSnapshotUriResponse></s:Body>
        </s:Envelope>"#;
        let uri = parse_snapshot_uri(xml).unwrap();
        assert_eq!(uri, "http://192.168.1.42/onvif-http/snapshot?Profile_1");
    }

    #[test]
    fn parses_media2_profiles_and_builds_media2_stream_uri_body() {
        use super::build_stream_uri_body;

        let xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><tr2:GetProfilesResponse xmlns:tr2="http://www.onvif.org/ver20/media/wsdl" xmlns:tt="http://www.onvif.org/ver10/schema">
            <tr2:Profiles token="m2_main">
              <tr2:Name>Main</tr2:Name>
              <tr2:Configurations>
                <tr2:VideoSource token="vsc_1"><tt:SourceToken>vs_1</tt:SourceToken></tr2:VideoSource>
                <tr2:VideoEncoder>
                  <tt:Encoding>H265</tt:Encoding>
                  <tt:Resolution><tt:Width>1920</tt:Width><tt:Height>1080</tt:Height></tt:Resolution>
                  <tt:RateControl><tt:FrameRateLimit>20</tt:FrameRateLimit></tt:RateControl>
                </tr2:VideoEncoder>
                <tr2:AudioEncoder/>
                <tr2:PTZ/>
              </tr2:Configurations>
            </tr2:Profiles>
          </tr2:GetProfilesResponse></s:Body>
        </s:Envelope>"#;

        let parsed = parse_get_profiles(xml).unwrap();
        assert!(parsed.has_ptz);
        assert!(parsed.has_audio);
        assert_eq!(parsed.video_source_token.as_deref(), Some("vs_1"));
        assert_eq!(parsed.profiles.len(), 1);
        assert_eq!(parsed.profiles[0].codec, "H265");

        let body = build_stream_uri_body("m2_main", true);
        assert!(body.contains("<tr2:GetStreamUri>"));
        assert!(body.contains("<tr2:Protocol>RTSP</tr2:Protocol>"));
        assert!(body.contains("<tr2:ProfileToken>m2_main</tr2:ProfileToken>"));
    }
}
