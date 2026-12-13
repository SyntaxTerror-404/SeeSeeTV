use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::media::MediaManager;
use crate::onvif::ptz::{OnvifPtzTransport, PtzController, PtzTransport};
use crate::onvif::OnvifClientContext;
use crate::storage::{CredentialStore, Database};

pub struct AppState {
    pub db: Arc<Database>,
    pub credentials: Arc<dyn CredentialStore>,
    pub host_hevc_supported: Arc<AtomicBool>,
    pub media: MediaManager,
    pub onvif: Arc<OnvifClientContext>,
    pub ptz: Arc<PtzController>,
}

impl AppState {
    pub fn new(db: Arc<Database>, credentials: Arc<dyn CredentialStore>) -> Self {
        let host_hevc_supported = Arc::new(AtomicBool::new(true));
        let media = MediaManager::new(
            Arc::clone(&db),
            Arc::clone(&credentials),
            Arc::clone(&host_hevc_supported),
        );
        let onvif = Arc::new(OnvifClientContext::new(
            Arc::clone(&db),
            Arc::clone(&credentials),
        ));
        let ptz_transport: Arc<dyn PtzTransport> =
            Arc::new(OnvifPtzTransport::new(Arc::clone(&onvif)));
        let ptz = Arc::new(PtzController::new(ptz_transport));
        Self {
            db,
            credentials,
            host_hevc_supported,
            media,
            onvif,
            ptz,
        }
    }
}
