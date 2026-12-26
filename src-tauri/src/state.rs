use std::sync::Arc;

use tauri::{AppHandle, Manager};

use crate::desktop::DesktopManager;
use crate::media::{BackchannelManager, MediaManager, RecorderManager, ReplayManager};
use crate::onvif::ptz::{OnvifPtzTransport, PtzController, PtzTransport};
use crate::onvif::OnvifClientContext;
use crate::storage::{CredentialStore, Database};

pub struct AppState {
    pub db: Arc<Database>,
    pub credentials: Arc<dyn CredentialStore>,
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
        let media = Arc::new(MediaManager::new(Arc::clone(&db), Arc::clone(&credentials)));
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
            media,
            backchannel,
            recorder,
            replay,
            onvif,
            ptz,
            desktop: DesktopManager::default(),
        }
    }

    pub fn restore_pip_if_active(&self, app: &AppHandle) {
        if let Some(win) = app.get_webview_window("main") {
            self.desktop
                .pip
                .restore_if_active(&win, &self.desktop.hit_state);
        }
    }

    pub async fn shutdown_all(&self) {
        self.recorder.finalize_all().await;
        self.replay.shutdown_all().await;
        self.backchannel.shutdown_all().await;
        self.ptz.shutdown_all().await;
        self.media.shutdown_all().await;
    }
}
