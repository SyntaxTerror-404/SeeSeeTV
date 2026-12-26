use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::desktop::DesktopManager;
use crate::media::{BackchannelManager, MediaManager, RecorderManager, ReplayManager};
use crate::onvif::ptz::{OnvifPtzTransport, PtzController, PtzTransport};
use crate::onvif::OnvifClientContext;
use crate::storage::{CredentialStore, Database};

pub struct AppState {
    pub db: Arc<Database>,
    pub credentials: Arc<dyn CredentialStore>,
    pub host_hevc_supported: Arc<AtomicBool>,
    pub media: Arc<MediaManager>,
    pub backchannel: BackchannelManager,
    pub recorder: RecorderManager,
    pub replay: ReplayManager,
    pub onvif: Arc<OnvifClientContext>,
    pub ptz: Arc<PtzController>,
    pub desktop: DesktopManager,
}

impl AppState {
    pub fn new(db: Arc<Database>, credentials: Arc<dyn CredentialStore>) -> Self {
        let host_hevc_supported = Arc::new(AtomicBool::new(true));
        let media = Arc::new(MediaManager::new(
            Arc::clone(&db),
            Arc::clone(&credentials),
            Arc::clone(&host_hevc_supported),
        ));
        let backchannel = BackchannelManager::new(Arc::clone(&db), Arc::clone(&credentials));
        let recorder = RecorderManager::new(Arc::clone(&db));
        let onvif = Arc::new(OnvifClientContext::new(
            Arc::clone(&db),
            Arc::clone(&credentials),
        ));
        let replay = ReplayManager::new(
            Arc::clone(&db),
            Arc::clone(&credentials),
            Arc::clone(&onvif),
        );
        let ptz_transport: Arc<dyn PtzTransport> =
            Arc::new(OnvifPtzTransport::new(Arc::clone(&onvif)));
        let ptz = Arc::new(PtzController::new(ptz_transport));
        Self {
            db,
            credentials,
            host_hevc_supported,
            media,
            backchannel,
            recorder,
            replay,
            onvif,
            ptz,
            desktop: DesktopManager::default(),
        }
    }
}
