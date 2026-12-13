use std::sync::atomic::AtomicBool;

#[derive(Default)]
pub struct AppState {
    pub host_hevc_supported: AtomicBool,
}

impl AppState {
    pub fn new() -> Self {
        Self::default()
    }
}
