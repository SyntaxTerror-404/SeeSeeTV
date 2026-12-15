pub mod pip;
pub mod tray;
pub mod windows_frame;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use pip::PipController;
use windows_frame::FrameHitState;

pub struct DesktopManager {
    pub hit_state: Arc<FrameHitState>,
    pub pip: PipController,
    pub quitting: AtomicBool,
}

impl Default for DesktopManager {
    fn default() -> Self {
        Self {
            hit_state: Arc::new(FrameHitState::default()),
            pip: PipController::default(),
            quitting: AtomicBool::new(false),
        }
    }
}
