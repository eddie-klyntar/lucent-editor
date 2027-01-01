//! Windows native integration: acrylic backdrop + rounded corners.
//! Small, isolated FFI surface; everything degrades gracefully.

use tauri::WebviewWindow;

/// Apply or clear the native backdrop. Returns Ok(true) when a native
/// effect is active; Ok(false) means the frontend should use its CSS fallback.
pub fn apply_glass(window: &WebviewWindow, mode: &str, tint: Option<[u8; 4]>) -> Result<bool, String> {
    #[cfg(windows)]
    {
        let t = tint.map(|[r, g, b, a]| (r, g, b, a));
        match mode {
            "acrylic" => window_vibrancy::apply_acrylic(window, t)
                .map(|_| true)
                .map_err(|e| e.to_string()),
            "mica" => window_vibrancy::apply_mica(window, None)
                .map(|_| true)
                .map_err(|e| e.to_string()),
            _ => {
                let _ = window_vibrancy::clear_acrylic(window);
                let _ = window_vibrancy::clear_mica(window);
                Ok(false)
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, mode, tint);
        Ok(false)
    }
}

/// Best-effort Windows 11 rounded corners for the undecorated window.
pub fn init_window(window: &WebviewWindow) {
    let _ = apply_glass(window, "acrylic", Some([10, 14, 19, 96]));
    #[cfg(windows)]
    round_corners(window);
}

#[cfg(windows)]
fn round_corners(window: &WebviewWindow) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::c_void;

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attribute: u32,
            value: *const c_void,
            size: u32,
        ) -> i32;
    }

    if let Ok(handle) = window.window_handle() {
        if let RawWindowHandle::Win32(h) = handle.as_raw() {
            const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
            const DWMWCP_ROUND: i32 = 2;
            unsafe {
                DwmSetWindowAttribute(
                    h.hwnd.get() as *mut c_void,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    &DWMWCP_ROUND as *const i32 as *const c_void,
                    std::mem::size_of::<i32>() as u32,
                );
            }
        }
    }
}
