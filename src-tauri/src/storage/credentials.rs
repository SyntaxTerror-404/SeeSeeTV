use keyring::Entry;
use url::Url;

use crate::error::AppError;

const SERVICE_NAME: &str = "SeeSeeTV";

pub trait CredentialStore: Send + Sync {
    fn set_password(&self, camera_id: &str, password: &str) -> Result<(), AppError>;
    fn get_password(&self, camera_id: &str) -> Result<Option<String>, AppError>;
    fn delete_password(&self, camera_id: &str) -> Result<(), AppError>;
}

#[derive(Debug, Default)]
pub struct KeyringCredentialStore;

impl KeyringCredentialStore {
    pub fn new() -> Self {
        Self
    }

    fn entry(camera_id: &str) -> Result<Entry, AppError> {
        let account = format!("camera:{camera_id}");
        Entry::new(SERVICE_NAME, &account).map_err(|e| AppError::Credential(e.to_string()))
    }
}

impl CredentialStore for KeyringCredentialStore {
    fn set_password(&self, camera_id: &str, password: &str) -> Result<(), AppError> {
        let entry = Self::entry(camera_id)?;
        entry
            .set_password(password)
            .map_err(|e| AppError::Credential(e.to_string()))
    }

    fn get_password(&self, camera_id: &str) -> Result<Option<String>, AppError> {
        let entry = Self::entry(camera_id)?;
        match entry.get_password() {
            Ok(pw) => Ok(Some(pw)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AppError::Credential(e.to_string())),
        }
    }

    fn delete_password(&self, camera_id: &str) -> Result<(), AppError> {
        let entry = Self::entry(camera_id)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::Credential(e.to_string())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizedUrl {
    pub sanitized: String,
    pub username: Option<String>,
    pub password: Option<String>,
}

pub(crate) fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn strip_url_credentials(raw: &str) -> Result<SanitizedUrl, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("URL cannot be empty".into()));
    }

    let mut parsed =
        Url::parse(trimmed).map_err(|e| AppError::Validation(format!("Invalid URL: {e}")))?;

    match parsed.scheme() {
        "rtsp" | "rtsps" | "http" | "https" => {}
        other => {
            return Err(AppError::Validation(format!(
                "Unsupported URL scheme: {other}"
            )))
        }
    }

    if parsed.host_str().is_none() {
        return Err(AppError::Validation("URL must include a host".into()));
    }

    let username = if parsed.username().is_empty() {
        None
    } else {
        Some(percent_decode(parsed.username()))
    };
    let password = parsed.password().map(percent_decode);

    parsed
        .set_username("")
        .map_err(|()| AppError::Validation("Failed to sanitize URL username".into()))?;
    parsed
        .set_password(None)
        .map_err(|()| AppError::Validation("Failed to sanitize URL password".into()))?;

    Ok(SanitizedUrl {
        sanitized: parsed.to_string(),
        username,
        password,
    })
}

#[cfg(test)]
pub mod test_support {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::CredentialStore;
    use crate::error::AppError;

    #[derive(Default)]
    pub struct MemoryCredentialStore {
        entries: Mutex<HashMap<String, String>>,
    }

    impl CredentialStore for MemoryCredentialStore {
        fn set_password(&self, camera_id: &str, password: &str) -> Result<(), AppError> {
            self.entries
                .lock()
                .map_err(|_| AppError::Credential("lock poisoned".into()))?
                .insert(format!("camera:{camera_id}"), password.to_string());
            Ok(())
        }

        fn get_password(&self, camera_id: &str) -> Result<Option<String>, AppError> {
            Ok(self
                .entries
                .lock()
                .map_err(|_| AppError::Credential("lock poisoned".into()))?
                .get(&format!("camera:{camera_id}"))
                .cloned())
        }

        fn delete_password(&self, camera_id: &str) -> Result<(), AppError> {
            self.entries
                .lock()
                .map_err(|_| AppError::Credential("lock poisoned".into()))?
                .remove(&format!("camera:{camera_id}"));
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::MemoryCredentialStore;
    use super::{strip_url_credentials, CredentialStore};

    #[test]
    fn memory_store_round_trip_and_missing_entry() {
        let store = MemoryCredentialStore::default();
        assert_eq!(store.get_password("cam-1").unwrap(), None);

        store.set_password("cam-1", "s3cr3t!").unwrap();
        assert_eq!(
            store.get_password("cam-1").unwrap().as_deref(),
            Some("s3cr3t!")
        );

        store.delete_password("cam-1").unwrap();
        assert_eq!(store.get_password("cam-1").unwrap(), None);
        // Deleting missing entry is idempotent
        store.delete_password("cam-1").unwrap();
    }

    #[test]
    fn strips_rtsp_credentials_and_decodes_password() {
        let out = strip_url_credentials("rtsp://admin:p%40ss%21@192.168.1.50:554/h264Preview_01_main")
            .unwrap();
        assert_eq!(
            out.sanitized,
            "rtsp://192.168.1.50:554/h264Preview_01_main"
        );
        assert_eq!(out.username.as_deref(), Some("admin"));
        assert_eq!(out.password.as_deref(), Some("p@ss!"));
    }

    #[test]
    fn preserves_credential_free_rtsp_url() {
        let out = strip_url_credentials("rtsp://192.168.1.50/stream1").unwrap();
        assert_eq!(out.sanitized, "rtsp://192.168.1.50/stream1");
        assert_eq!(out.username, None);
        assert_eq!(out.password, None);
    }

    #[test]
    fn rejects_unsupported_url_scheme() {
        assert!(strip_url_credentials("ftp://192.168.1.50/file").is_err());
        assert!(strip_url_credentials("rtsp://").is_err());
    }
}
