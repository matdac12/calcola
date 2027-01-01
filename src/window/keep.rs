//! The Windows side of what calcola keeps: its folder, the other copy that
//! may hold it, and where the window is. The files are `calcola::saved`'s.

use std::mem::size_of;
use std::path::PathBuf;

use calcola::layout::{self, Rect};
use calcola::saved::{self, Opened, Place, Store};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MonitorFromRect, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowPlacement, IsIconic, SetForegroundWindow, SetWindowPlacement, ShowWindow,
    SHOW_WINDOW_CMD, SW_HIDE, SW_RESTORE, SW_SHOWDEFAULT, SW_SHOWMAXIMIZED, WINDOWPLACEMENT,
    WPF_RESTORETOMAXIMIZED,
};

/// How much of the title bar must show for a saved position to be kept.
const GRIP_96: i32 = 64;

/// The saved sheet, in the user's roaming application data. `None` means that
/// another copy of calcola is running.
pub fn open() -> Option<(Option<Store>, String)> {
    let Some(data) = std::env::var_os("APPDATA") else {
        return Some((None, String::new()));
    };
    match saved::open(&PathBuf::from(data).join("calcola")) {
        Opened::Ready(store, text) => Some((Some(store), text)),
        Opened::Busy => None,
    }
}

/// Brings the copy that has the sheet to the front.
pub fn show_other_copy(class: PCWSTR) {
    // SAFETY: looks a window up by our static class name; the handle is only
    // used for these calls.
    unsafe {
        if let Ok(window) = FindWindowW(class, None) {
            if IsIconic(window).as_bool() {
                let _ = ShowWindow(window, SW_RESTORE);
            }
            let _ = SetForegroundWindow(window);
        }
    }
}

fn placement(window: HWND) -> Option<WINDOWPLACEMENT> {
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    // SAFETY: our window, and a structure with its length set.
    unsafe { GetWindowPlacement(window, &mut placement) }.ok()?;
    Some(placement)
}

pub fn place(window: HWND) -> Option<Place> {
    let placement = placement(window)?;
    let r = placement.rcNormalPosition;
    // Closed while minimized from maximized counts as maximized.
    let maximized = placement.showCmd == SW_SHOWMAXIMIZED.0 as u32
        || placement.flags.contains(WPF_RESTORETOMAXIMIZED);
    Some(Place {
        rect: Rect {
            x: r.left,
            y: r.top,
            w: r.right - r.left,
            h: r.bottom - r.top,
        },
        maximized,
    })
}

fn monitor_info(monitor: HMONITOR) -> Option<MONITORINFO> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: a structure with its size set.
    unsafe { GetMonitorInfoW(monitor, &mut info) }
        .as_bool()
        .then_some(info)
}

fn to_rect(r: RECT) -> Rect {
    Rect {
        x: r.left,
        y: r.top,
        w: r.right.saturating_sub(r.left),
        h: r.bottom.saturating_sub(r.top),
    }
}

fn to_win(r: Rect) -> RECT {
    RECT {
        left: r.x,
        top: r.y,
        right: r.x.saturating_add(r.w),
        bottom: r.y.saturating_add(r.h),
    }
}

/// Puts the still hidden window where it was, on a monitor that exists, and
/// returns how to show it.
pub fn restore(window: HWND, place: Place) -> SHOW_WINDOW_CMD {
    let show = if place.maximized {
        SW_SHOWMAXIMIZED
    } else {
        SW_SHOWDEFAULT
    };
    let Some(mut to) = placement(window) else {
        return show;
    };
    // A placement is in workspace coordinates, which differ from the screen's
    // by the taskbar of the primary monitor when it is at the top or left.
    // SAFETY: plain monitor lookups.
    let primary =
        monitor_info(unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) });
    let (dx, dy) = primary.map_or((0, 0), |m| {
        (
            m.rcWork.left - m.rcMonitor.left,
            m.rcWork.top - m.rcMonitor.top,
        )
    });
    let mut rect = place.rect;
    rect.x = rect.x.saturating_add(dx);
    rect.y = rect.y.saturating_add(dy);
    // SAFETY: a RECT that lives through the call.
    let nearest = unsafe { MonitorFromRect(&to_win(rect), MONITOR_DEFAULTTONEAREST) };
    if let Some(monitor) = monitor_info(nearest) {
        // SAFETY: our window.
        let dpi = unsafe { GetDpiForWindow(window) };
        let work = to_rect(monitor.rcWork);
        rect = saved::on_screen(rect, work, layout::scale(GRIP_96, dpi));
    }
    rect.x = rect.x.saturating_sub(dx);
    rect.y = rect.y.saturating_sub(dy);
    to.rcNormalPosition = to_win(rect);
    to.showCmd = SW_HIDE.0 as u32;
    // Twice: moving to a monitor of another scaling resizes the window
    // (WM_DPICHANGED), and the second call sets the saved size again.
    // SAFETY: our window, and a placement read from it.
    unsafe {
        let _ = SetWindowPlacement(window, &to);
        let _ = SetWindowPlacement(window, &to);
    }
    show
}
