use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::storage::{CredentialStore, Database};

pub struct AppState {
    pub db: Arc<Database>,
    pub credentials: Arc<dyn CredentialStore>,
    pub host_hevc_supported: AtomicBool,
}

impl AppState {
    pub fn new(db: Arc<Database>, credentials: Arc<dyn CredentialStore>) -> Self {
        Self {
            db,
            credentials,
            host_hevc_supported: AtomicBool::new(true),
        }
    }
}
