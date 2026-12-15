use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use tauri::{LogicalSize, PhysicalPosition, PhysicalSize, WebviewWindow};

use crate::desktop::windows_frame::FrameHitState;
use crate::error::AppError;

pub const PIP_LOGICAL_WIDTH: f64 = 420.0;
pub const PIP_LOGICAL_HEIGHT: f64 = 236.0;
pub const PIP_MIN_LOGICAL_WIDTH: f64 = 320.0;
pub const PIP_MIN_LOGICAL_HEIGHT: f64 = 180.0;
pub const NORMAL_MIN_LOGICAL_WIDTH: f64 = 480.0;
pub const NORMAL_MIN_LOGICAL_HEIGHT: f64 = 360.0;
const PIP_MARGIN_LOGICAL: f64 = 24.0;

#[derive(Debug, Clone, Copy)]
struct SavedGeometry {
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    was_maximized: bool,
}

#[derive(Default)]
pub struct PipController {
    active: AtomicBool,
    saved_geometry: Mutex<Option<SavedGeometry>>,
}

pub fn compute_bottom_right_origin(
    work_x: i32,
    work_y: i32,
    work_width: u32,
    work_height: u32,
    pip_width: u32,
    pip_height: u32,
    margin: i32,
) -> (i32, i32) {
    let avail_w = i64::from(work_width);
    let avail_h = i64::from(work_height);
    let pw = i64::from(pip_width);
    let ph = i64::from(pip_height);
    let m = i64::from(margin.max(0));

    let x = i64::from(work_x) + (avail_w - pw - m).max(0);
    let y = i64::from(work_y) + (avail_h - ph - m).max(0);
    (x as i32, y as i32)
}

impl PipController {
    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    pub fn set_pip(
        &self,
        window: &WebviewWindow,
        hit_state: &FrameHitState,
        enabled: bool,
    ) -> Result<bool, AppError> {
        let currently_active = self.is_active();
        if currently_active == enabled {
            return Ok(enabled);
        }

        if enabled {
            let was_maximized = window.is_maximized().unwrap_or(false);
            if was_maximized {
                let _ = window.unmaximize();
            }

            let position = window
                .outer_position()
                .unwrap_or(PhysicalPosition::new(100, 100));
            let size = window.outer_size().unwrap_or(PhysicalSize::new(1280, 760));

            if let Ok(mut guard) = self.saved_geometry.lock() {
                *guard = Some(SavedGeometry {
                    position,
                    size,
                    was_maximized,
                });
            }

            let _ = window.set_fullscreen(false);
            hit_state.set_fullscreen(false);
            hit_state.set_pip_active(true);

            window
                .set_min_size(Some(LogicalSize::new(
                    PIP_MIN_LOGICAL_WIDTH,
                    PIP_MIN_LOGICAL_HEIGHT,
                )))
                .map_err(|e| AppError::Internal(format!("Failed updating PiP min size: {e}")))?;
            window
                .set_size(LogicalSize::new(PIP_LOGICAL_WIDTH, PIP_LOGICAL_HEIGHT))
                .map_err(|e| AppError::Internal(format!("Failed setting PiP size: {e}")))?;

            if let Ok(Some(monitor)) = window.current_monitor() {
                let scale = monitor.scale_factor();
                let work = monitor.work_area();
                let pip_phys_w = (PIP_LOGICAL_WIDTH * scale).round() as u32;
                let pip_phys_h = (PIP_LOGICAL_HEIGHT * scale).round() as u32;
                let margin_phys = (PIP_MARGIN_LOGICAL * scale).round() as i32;
                let (x, y) = compute_bottom_right_origin(
                    work.position.x,
                    work.position.y,
                    work.size.width,
                    work.size.height,
                    pip_phys_w,
                    pip_phys_h,
                    margin_phys,
                );
                let _ = window.set_position(PhysicalPosition::new(x, y));
            }

            window
                .set_always_on_top(true)
                .map_err(|e| AppError::Internal(format!("Failed enabling always-on-top: {e}")))?;

            self.active.store(true, Ordering::SeqCst);
            Ok(true)
        } else {
            hit_state.set_pip_active(false);
            let _ = window.set_always_on_top(false);
            let _ = window.set_min_size(Some(LogicalSize::new(
                NORMAL_MIN_LOGICAL_WIDTH,
                NORMAL_MIN_LOGICAL_HEIGHT,
            )));

            let saved = self.saved_geometry.lock().ok().and_then(|mut g| g.take());
            if let Some(prev) = saved {
                let _ = window.set_size(prev.size);
                let _ = window.set_position(prev.position);
                if prev.was_maximized {
                    let _ = window.maximize();
                }
            }

            self.active.store(false, Ordering::SeqCst);
            Ok(false)
        }
    }

    pub fn restore_if_active(&self, window: &WebviewWindow, hit_state: &FrameHitState) {
        if self.is_active() {
            let _ = self.set_pip(window, hit_state, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::compute_bottom_right_origin;

    #[test]
    fn places_pip_in_bottom_right_with_margin() {
        let (x, y) = compute_bottom_right_origin(0, 0, 1920, 1032, 420, 236, 24);
        assert_eq!(x, 1920 - 420 - 24);
        assert_eq!(y, 1032 - 236 - 24);
    }

    #[test]
    fn handles_secondary_monitor_negative_origin_and_tight_work_area() {
        let (x, y) = compute_bottom_right_origin(-1920, 0, 1920, 1080, 420, 236, 24);
        assert_eq!(x, -1920 + (1920 - 420 - 24));
        assert_eq!(y, 1080 - 236 - 24);

        let (cx, cy) = compute_bottom_right_origin(10, 20, 300, 200, 420, 236, 24);
        assert_eq!((cx, cy), (10, 20));
    }
}
