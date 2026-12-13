use serde::Serialize;

#[derive(Debug, thiserror::Error, Serialize, Clone, PartialEq, Eq)]
#[serde(tag = "code", content = "message", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AppError {
    #[error("validation error: {0}")]
    Validation(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("authentication failed: {0}")]
    Auth(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("ONVIF error: {0}")]
    Onvif(String),
    #[error("RTSP error: {0}")]
    Rtsp(String),
    #[error("WebRTC error: {0}")]
    WebRtc(String),
    #[error("storage error: {0}")]
    Storage(String),
    #[error("credential store error: {0}")]
    Credential(String),
    #[error("unsupported codec: {0}")]
    UnsupportedCodec(String),
    #[error("internal error: {0}")]
    Internal(String),
}

#[cfg(test)]
mod tests {
    use super::AppError;

    #[test]
    fn serializes_with_tagged_code_and_message() {
        let err = AppError::Auth("invalid digest".into());
        let json = serde_json::to_value(&err).expect("serialize AppError");
        assert_eq!(json["code"], "AUTH");
        assert_eq!(json["message"], "invalid digest");
    }

    #[test]
    fn serializes_unsupported_codec_in_screaming_snake_case() {
        let err = AppError::UnsupportedCodec("HEVC decoder missing".into());
        let json = serde_json::to_value(&err).expect("serialize AppError");
        assert_eq!(json["code"], "UNSUPPORTED_CODEC");
        assert_eq!(json["message"], "HEVC decoder missing");
    }
}
