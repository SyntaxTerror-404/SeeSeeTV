use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::media::MediaManager;
use crate::storage::{CredentialStore, Database};

pub struct AppState {
    pub db: Arc<Database>,
    pub credentials: Arc<dyn CredentialStore>,
    pub host_hevc_supported: Arc<AtomicBool>,
    pub media: MediaManager,
}

impl AppState {
    pub fn new(db: Arc<Database>, credentials: Arc<dyn CredentialStore>) -> Self {
        let host_hevc_supported = Arc::new(AtomicBool::new(true));
        let media = MediaManager::new(
            Arc::clone(&db),
            Arc::clone(&credentials),
            Arc::clone(&host_hevc_supported),
        );
        Self {
            db,
            credentials,
            host_hevc_supported,
            media,
        }
    }
}
