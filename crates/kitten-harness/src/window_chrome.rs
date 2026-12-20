//! Window chrome that egui cannot provide: rounded corners on a frameless
//! window.
//!
//! Windows 11 rounds top-level windows through DWM, which keeps the drop shadow
//! and antialiases the corners. Windows 10 rejects the attribute, so there the
//! window is clipped with a rounded region instead — harder edges, no shadow,
//! but visibly rounded rather than square.

#![cfg(windows)]

use eframe::egui::Vec2;
use std::ffi::c_void;

#[derive(Clone, Copy)]
pub(super) enum Corners {
    Maximized,
    Native,
    // Unlike DWM, a GDI clipping region does not resize with the window.
    Region(Vec2),
}

impl Corners {
    pub(super) fn matches(self, maximized: bool, size: Vec2) -> bool {
        match self {
            Self::Maximized => maximized,
            Self::Native => !maximized,
            Self::Region(previous) => !maximized && previous == size,
        }
    }
}

/// `DWMWA_WINDOW_CORNER_PREFERENCE` — no friendly constant in windows-sys 0.59.
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
/// `DWMWCP_ROUND`
const DWMWCP_ROUND: i32 = 2;
/// Corner radius used by the Windows 10 fallback, in physical pixels.
const REGION_RADIUS: i32 = 26;

/// Rounds the corners of `hwnd`, or squares them again when maximised.
pub(super) fn apply_rounded_corners(
    hwnd: *mut c_void,
    maximized: bool,
    size: Vec2,
) -> Option<Corners> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;

    // Safety: `hwnd` is this application's own window, every call happens on the
    // thread that owns it, and the region created below is handed to the system.
    unsafe {
        if maximized {
            // A maximised window keeps square corners: drop any region.
            SetWindowRgn(hwnd, std::ptr::null_mut(), 1);
            return Some(Corners::Maximized);
        }

        let preference = DWMWCP_ROUND;
        let status = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &preference as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );
        if status == 0 {
            // DWM took care of it; make sure no stale region is left behind.
            SetWindowRgn(hwnd, std::ptr::null_mut(), 1);
            return Some(Corners::Native);
        }

        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return None;
        }
        let width = rect.right - rect.left + 1;
        let height = rect.bottom - rect.top + 1;
        if width <= REGION_RADIUS || height <= REGION_RADIUS {
            return None;
        }
        let region = CreateRoundRectRgn(0, 0, width, height, REGION_RADIUS, REGION_RADIUS);
        if region.is_null() {
            return None;
        }
        if SetWindowRgn(hwnd, region, 1) == 0 {
            DeleteObject(region);
            return None;
        }
        Some(Corners::Region(size))
    }
}

#[test]
fn clipping_region_tracks_resize_and_maximize() {
    let size = Vec2::new(900.0, 620.0);
    assert!(Corners::Region(size).matches(false, size));
    assert!(!Corners::Region(size).matches(false, size * 1.5));
    assert!(Corners::Native.matches(false, size * 1.5));
    assert!(!Corners::Native.matches(true, size));
    assert!(!Corners::Maximized.matches(false, size));
}
