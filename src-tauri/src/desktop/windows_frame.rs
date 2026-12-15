use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};

use tauri::{Theme, WebviewWindow};

use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl PhysicalRect {
    pub fn contains(&self, px: i32, py: i32) -> bool {
        self.width > 0
            && self.height > 0
            && px >= self.x
            && px < self.x.saturating_add(self.width)
            && py >= self.y
            && py < self.y.saturating_add(self.height)
    }
}

pub struct FrameHitState {
    pub max_button_rect: Mutex<Option<PhysicalRect>>,
    pub subclassed_children: Mutex<HashSet<isize>>,
    pub pip_active: AtomicBool,
    pub fullscreen: AtomicBool,
    pub resize_border_px: AtomicI32,
    pub parent_hwnd: AtomicIsize,
}

impl Default for FrameHitState {
    fn default() -> Self {
        Self {
            max_button_rect: Mutex::new(None),
            subclassed_children: Mutex::new(HashSet::new()),
            pip_active: AtomicBool::new(false),
            fullscreen: AtomicBool::new(false),
            resize_border_px: AtomicI32::new(6),
            parent_hwnd: AtomicIsize::new(0),
        }
    }
}

impl FrameHitState {
    pub fn set_max_button_rect(&self, rect: Option<PhysicalRect>) {
        if let Ok(mut guard) = self.max_button_rect.lock() {
            *guard = rect;
        }
    }

    pub fn max_button_rect(&self) -> Option<PhysicalRect> {
        self.max_button_rect.lock().ok().and_then(|g| *g)
    }

    pub fn set_pip_active(&self, active: bool) {
        self.pip_active.store(active, Ordering::SeqCst);
    }

    pub fn set_fullscreen(&self, fullscreen: bool) {
        self.fullscreen.store(fullscreen, Ordering::SeqCst);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitRegion {
    None,
    MaxButton,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone, Copy)]
pub struct HitTestInput {
    pub window_rect: PhysicalRect,
    pub border_px: i32,
    pub max_button_client_rect: Option<PhysicalRect>,
    pub screen_x: i32,
    pub screen_y: i32,
    pub client_x: i32,
    pub client_y: i32,
    pub is_zoomed: bool,
    pub is_pip: bool,
    pub is_fullscreen: bool,
}

/// Pure hit-test classification for resize borders and custom maximize button.
pub fn classify_hit_test(input: HitTestInput) -> HitRegion {
    if input.is_fullscreen {
        return HitRegion::None;
    }

    if !input.is_zoomed
        && input.border_px > 0
        && input.window_rect.width > 0
        && input.window_rect.height > 0
    {
        let right = input.window_rect.x.saturating_add(input.window_rect.width);
        let bottom = input.window_rect.y.saturating_add(input.window_rect.height);
        let on_left =
            input.screen_x >= input.window_rect.x && input.screen_x < input.window_rect.x + input.border_px;
        let on_right = input.screen_x < right && input.screen_x >= right - input.border_px;
        let on_top =
            input.screen_y >= input.window_rect.y && input.screen_y < input.window_rect.y + input.border_px;
        let on_bottom = input.screen_y < bottom && input.screen_y >= bottom - input.border_px;

        match (on_left, on_top, on_right, on_bottom) {
            (true, true, _, _) => return HitRegion::TopLeft,
            (_, true, true, _) => return HitRegion::TopRight,
            (true, _, _, true) => return HitRegion::BottomLeft,
            (_, _, true, true) => return HitRegion::BottomRight,
            (true, _, _, _) => return HitRegion::Left,
            (_, _, true, _) => return HitRegion::Right,
            (_, true, _, _) => return HitRegion::Top,
            (_, _, _, true) => return HitRegion::Bottom,
            _ => {}
        }
    }

    if !input.is_pip {
        if let Some(btn) = input.max_button_client_rect {
            if btn.contains(input.client_x, input.client_y) {
                return HitRegion::MaxButton;
            }
        }
    }

    HitRegion::None
}

#[cfg(target_os = "windows")]
mod win32 {
    use std::ffi::c_void;
    use std::sync::atomic::Ordering;
    use std::sync::Arc;

    use tauri::WebviewWindow;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Settings3, ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_ROUND,
    };
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumChildWindows, GetWindowLongPtrW, GetWindowRect, IsZoomed, SetWindowLongPtrW,
        ShowWindow, GWL_STYLE, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTLEFT, HTMAXBUTTON,
        HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HTTRANSPARENT, SW_MAXIMIZE, SW_RESTORE,
        WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WS_MAXIMIZEBOX,
        WS_MINIMIZEBOX, WS_THICKFRAME,
    };
    use windows_core::{Interface, BOOL};

    use super::{classify_hit_test, FrameHitState, HitRegion, HitTestInput, PhysicalRect};

    const FRAME_SUBCLASS_ID: usize = 0x5353_5456;
    const CHILD_SUBCLASS_ID: usize = 0x5353_5457;

    fn lparam_screen_point(lparam: LPARAM) -> (i32, i32) {
        let raw = lparam.0 as usize;
        let x = (raw & 0xFFFF) as u16 as i16 as i32;
        let y = ((raw >> 16) & 0xFFFF) as u16 as i16 as i32;
        (x, y)
    }

    fn hit_region_to_lresult(region: HitRegion) -> Option<isize> {
        let code = match region {
            HitRegion::None => return None,
            HitRegion::MaxButton => HTMAXBUTTON,
            HitRegion::Left => HTLEFT,
            HitRegion::Right => HTRIGHT,
            HitRegion::Top => HTTOP,
            HitRegion::Bottom => HTBOTTOM,
            HitRegion::TopLeft => HTTOPLEFT,
            HitRegion::TopRight => HTTOPRIGHT,
            HitRegion::BottomLeft => HTBOTTOMLEFT,
            HitRegion::BottomRight => HTBOTTOMRIGHT,
        };
        Some(code as isize)
    }

    unsafe fn evaluate_hit(hwnd: HWND, state: &FrameHitState, lparam: LPARAM) -> HitRegion {
        let (sx, sy) = lparam_screen_point(lparam);
        let mut rect = RECT::default();
        let has_rect = unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok();
        let win_rect = if has_rect {
            PhysicalRect {
                x: rect.left,
                y: rect.top,
                width: rect.right - rect.left,
                height: rect.bottom - rect.top,
            }
        } else {
            PhysicalRect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            }
        };

        let mut client_pt = POINT { x: sx, y: sy };
        let _ = unsafe { ScreenToClient(hwnd, &mut client_pt) };

        let is_zoomed = unsafe { IsZoomed(hwnd) }.as_bool();
        let is_pip = state.pip_active.load(Ordering::Relaxed);
        let is_fullscreen = state.fullscreen.load(Ordering::Relaxed);
        let border = state.resize_border_px.load(Ordering::Relaxed);
        let max_btn = state.max_button_rect();

        classify_hit_test(HitTestInput {
            window_rect: win_rect,
            border_px: border,
            max_button_client_rect: max_btn,
            screen_x: sx,
            screen_y: sy,
            client_x: client_pt.x,
            client_y: client_pt.y,
            is_zoomed,
            is_pip,
            is_fullscreen,
        })
    }

    unsafe extern "system" fn frame_subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        uid_subclass: usize,
        dw_ref_data: usize,
    ) -> LRESULT {
        if dw_ref_data == 0 {
            return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
        }
        let state = unsafe { &*(dw_ref_data as *const FrameHitState) };

        match msg {
            WM_NCHITTEST => {
                let region = unsafe { evaluate_hit(hwnd, state, lparam) };
                if let Some(code) = hit_region_to_lresult(region) {
                    return LRESULT(code);
                }
            }
            WM_NCLBUTTONDOWN if wparam.0 as u32 == HTMAXBUTTON => {
                return LRESULT(0);
            }
            WM_NCLBUTTONUP if wparam.0 as u32 == HTMAXBUTTON => {
                let zoomed = unsafe { IsZoomed(hwnd) }.as_bool();
                let cmd = if zoomed { SW_RESTORE } else { SW_MAXIMIZE };
                let _ = unsafe { ShowWindow(hwnd, cmd) };
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                let _ = unsafe {
                    RemoveWindowSubclass(hwnd, Some(frame_subclass_proc), uid_subclass)
                };
                unsafe {
                    drop(Arc::from_raw(dw_ref_data as *const FrameHitState));
                }
                return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
            }
            _ => {}
        }

        unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
    }

    unsafe extern "system" fn webview_child_subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        uid_subclass: usize,
        dw_ref_data: usize,
    ) -> LRESULT {
        if dw_ref_data == 0 {
            return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
        }
        let state = unsafe { &*(dw_ref_data as *const FrameHitState) };

        match msg {
            WM_NCHITTEST => {
                let parent_raw = state.parent_hwnd.load(Ordering::Relaxed);
                if parent_raw != 0 {
                    let parent = HWND(parent_raw as *mut c_void);
                    let region = unsafe { evaluate_hit(parent, state, lparam) };
                    if region != HitRegion::None {
                        // Let Windows route hit-testing to the top-level frame subclass.
                        return LRESULT(HTTRANSPARENT as isize);
                    }
                }
            }
            WM_NCDESTROY => {
                let _ = unsafe {
                    RemoveWindowSubclass(hwnd, Some(webview_child_subclass_proc), uid_subclass)
                };
                if let Ok(mut guard) = state.subclassed_children.lock() {
                    guard.remove(&(hwnd.0 as isize));
                }
                unsafe {
                    drop(Arc::from_raw(dw_ref_data as *const FrameHitState));
                }
                return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
            }
            _ => {}
        }

        unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
    }

    unsafe extern "system" fn enum_child_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if lparam.0 == 0 {
            return BOOL(0);
        }
        let state_ptr = lparam.0 as *const FrameHitState;
        let state = unsafe { &*state_ptr };
        let inserted = state
            .subclassed_children
            .lock()
            .map(|mut g| g.insert(hwnd.0 as isize))
            .unwrap_or(false);
        if !inserted {
            return BOOL(1);
        }

        unsafe {
            Arc::increment_strong_count(state_ptr);
        }
        let ok = unsafe {
            SetWindowSubclass(
                hwnd,
                Some(webview_child_subclass_proc),
                CHILD_SUBCLASS_ID,
                state_ptr as usize,
            )
        };
        if !ok.as_bool() {
            if let Ok(mut g) = state.subclassed_children.lock() {
                g.remove(&(hwnd.0 as isize));
            }
            unsafe {
                drop(Arc::from_raw(state_ptr));
            }
        }
        BOOL(1)
    }

    pub fn ensure_child_subclasses(window: &WebviewWindow, hit_state: Arc<FrameHitState>) {
        let _ = window.with_webview(move |_wv| {
            let parent_raw = hit_state.parent_hwnd.load(Ordering::Relaxed);
            if parent_raw == 0 {
                return;
            }
            let parent_hwnd = HWND(parent_raw as *mut c_void);
            let ptr = Arc::as_ptr(&hit_state) as isize;
            unsafe {
                let _ = EnumChildWindows(Some(parent_hwnd), Some(enum_child_proc), LPARAM(ptr));
            }
        });
    }

    pub fn install_windows_frame(window: &WebviewWindow, hit_state: Arc<FrameHitState>) {
        let Ok(raw_hwnd) = window.hwnd() else {
            return;
        };
        let hwnd = HWND(raw_hwnd.0);
        hit_state
            .parent_hwnd
            .store(raw_hwnd.0 as isize, Ordering::SeqCst);

        if let Ok(scale) = window.scale_factor() {
            let border = (6.0 * scale).round().clamp(4.0, 16.0) as i32;
            hit_state.resize_border_px.store(border, Ordering::SeqCst);
        }

        unsafe {
            // Preserve Aero Snap and Windows 11 Snap Layout styles on frameless windows.
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let desired = (WS_THICKFRAME.0 | WS_MAXIMIZEBOX.0 | WS_MINIMIZEBOX.0) as isize;
            if (style & desired) != desired {
                SetWindowLongPtrW(hwnd, GWL_STYLE, style | desired);
            }

            let corner_pref = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner_pref as *const _ as *const c_void,
                std::mem::size_of_val(&corner_pref) as u32,
            );

            let state_raw = Arc::into_raw(Arc::clone(&hit_state));
            if !SetWindowSubclass(hwnd, Some(frame_subclass_proc), FRAME_SUBCLASS_ID, state_raw as usize).as_bool() {
                drop(Arc::from_raw(state_raw));
            }
        }

        ensure_child_subclasses(window, hit_state);
    }

    pub fn harden_webview(window: &WebviewWindow) {
        let _ = window.with_webview(|wv| {
            let controller = wv.controller();
            unsafe {
                let Ok(core) = controller.CoreWebView2() else {
                    return;
                };
                let Ok(settings) = core.Settings() else {
                    return;
                };
                let _ = settings.SetAreDefaultContextMenusEnabled(false);
                if let Ok(settings3) = settings.cast::<ICoreWebView2Settings3>() {
                    let _ = settings3.SetAreBrowserAcceleratorKeysEnabled(false);
                }
                #[cfg(not(debug_assertions))]
                {
                    let _ = settings.SetAreDevToolsEnabled(false);
                }
            }
        });
    }

    pub fn apply_immersive_dark_mode(window: &WebviewWindow, dark: bool) {
        let Ok(raw_hwnd) = window.hwnd() else {
            return;
        };
        let hwnd = HWND(raw_hwnd.0);
        let value: i32 = i32::from(dark);
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &value as *const _ as *const c_void,
                std::mem::size_of_val(&value) as u32,
            );
        }
    }

    pub fn set_webview_low_memory(window: &WebviewWindow, low: bool) {
        let _ = window.with_webview(move |wv| {
            let controller = wv.controller();
            unsafe {
                let Ok(core) = controller.CoreWebView2() else {
                    return;
                };
                if let Ok(core19) = core.cast::<ICoreWebView2_19>() {
                    let level = if low {
                        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                    } else {
                        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                    };
                    let _ = core19.SetMemoryUsageTargetLevel(level);
                }
            }
        });
    }
}

pub fn set_app_user_model_id() {
    #[cfg(target_os = "windows")]
    unsafe {
        let _ = windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(
            windows_core::w!("com.seeseetv.app"),
        );
    }
}

pub fn install_windows_frame(window: &WebviewWindow, hit_state: Arc<FrameHitState>) {
    #[cfg(target_os = "windows")]
    win32::install_windows_frame(window, hit_state);

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, hit_state);
    }
}

pub fn ensure_child_subclasses(window: &WebviewWindow, hit_state: Arc<FrameHitState>) {
    #[cfg(target_os = "windows")]
    win32::ensure_child_subclasses(window, hit_state);

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, hit_state);
    }
}

pub fn harden_webview(window: &WebviewWindow) {
    #[cfg(target_os = "windows")]
    win32::harden_webview(window);

    #[cfg(not(target_os = "windows"))]
    {
        let _ = window;
    }
}

pub fn set_webview_low_memory(window: &WebviewWindow, low: bool) {
    #[cfg(target_os = "windows")]
    win32::set_webview_low_memory(window, low);

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, low);
    }
}

pub fn sync_window_theme(window: &WebviewWindow, theme: &str) -> Result<(), AppError> {
    let trimmed = theme.trim().to_ascii_lowercase();
    let tauri_theme = match trimmed.as_str() {
        "dark" => Some(Theme::Dark),
        "light" => Some(Theme::Light),
        "system" => None,
        _ => {
            return Err(AppError::Validation(format!(
                "Invalid theme '{theme}' (expected dark, light, or system)"
            )))
        }
    };

    window
        .set_theme(tauri_theme)
        .map_err(|e| AppError::Internal(format!("Failed updating window theme: {e}")))?;

    #[cfg(target_os = "windows")]
    {
        let dark = match trimmed.as_str() {
            "light" => false,
            "dark" => true,
            _ => matches!(window.theme(), Ok(Theme::Dark) | Err(_)),
        };
        win32::apply_immersive_dark_mode(window, dark);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{classify_hit_test, HitRegion, HitTestInput, PhysicalRect};

    const WIN: PhysicalRect = PhysicalRect {
        x: 100,
        y: 100,
        width: 1200,
        height: 800,
    };
    const MAX_BTN: PhysicalRect = PhysicalRect {
        x: 1120,
        y: 8,
        width: 32,
        height: 26,
    };

    fn make_input(
        sx: i32,
        sy: i32,
        cx: i32,
        cy: i32,
        is_zoomed: bool,
        is_pip: bool,
        is_fullscreen: bool,
    ) -> HitTestInput {
        HitTestInput {
            window_rect: WIN,
            border_px: 6,
            max_button_client_rect: Some(MAX_BTN),
            screen_x: sx,
            screen_y: sy,
            client_x: cx,
            client_y: cy,
            is_zoomed,
            is_pip,
            is_fullscreen,
        }
    }

    #[test]
    fn classifies_resize_edges_and_corners_when_not_maximized() {
        assert_eq!(
            classify_hit_test(make_input(102, 102, 2, 2, false, false, false)),
            HitRegion::TopLeft
        );
        assert_eq!(
            classify_hit_test(make_input(1298, 102, 1198, 2, false, false, false)),
            HitRegion::TopRight
        );
        assert_eq!(
            classify_hit_test(make_input(102, 898, 2, 798, false, false, false)),
            HitRegion::BottomLeft
        );
        assert_eq!(
            classify_hit_test(make_input(1298, 898, 1198, 798, false, false, false)),
            HitRegion::BottomRight
        );
        assert_eq!(
            classify_hit_test(make_input(103, 400, 3, 300, false, false, false)),
            HitRegion::Left
        );
        assert_eq!(
            classify_hit_test(make_input(700, 897, 600, 797, false, false, false)),
            HitRegion::Bottom
        );
    }

    #[test]
    fn returns_max_button_inside_bounds_unless_pip_or_fullscreen() {
        assert_eq!(
            classify_hit_test(make_input(1230, 118, 1130, 18, false, false, false)),
            HitRegion::MaxButton
        );
        assert_eq!(
            classify_hit_test(make_input(1230, 118, 1130, 18, true, false, false)),
            HitRegion::MaxButton
        );
        assert_eq!(
            classify_hit_test(make_input(1230, 118, 1130, 18, false, true, false)),
            HitRegion::None
        );
        assert_eq!(
            classify_hit_test(make_input(1230, 118, 1130, 18, false, false, true)),
            HitRegion::None
        );
    }

    #[test]
    fn suppresses_resize_borders_when_maximized() {
        assert_eq!(
            classify_hit_test(make_input(102, 102, 2, 2, true, false, false)),
            HitRegion::None
        );
    }
}
