//! Showing and hiding the window, and handing the focus on.

use std::ffi::c_void;
use std::mem::size_of;

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetForegroundWindow, GetLastActivePopup, GetTopWindow, GetWindow,
    GetWindowLongPtrW, GetWindowTextLengthW, IsIconic, IsWindowVisible, SetForegroundWindow,
    SetWindowPos, ShowWindow, GA_ROOTOWNER, GWL_EXSTYLE, GW_HWNDNEXT, HWND_NOTOPMOST, HWND_TOPMOST,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_RESTORE, SW_SHOW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

/// Whether the window, or a dialog of its own, is the one in use.
pub fn is_foreground(window: HWND) -> bool {
    // SAFETY: plain queries; a null handle gives a null answer.
    unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) == window }
}

fn ex_style(window: HWND) -> u32 {
    // SAFETY: reads a style bit set.
    unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 }
}

pub fn is_on_top(window: HWND) -> bool {
    ex_style(window) & WS_EX_TOPMOST.0 != 0
}

pub fn set_on_top(window: HWND, on_top: bool) {
    let after = if on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
    // SAFETY: our window, moved in the z-order only.
    let _ = unsafe {
        SetWindowPos(
            window,
            Some(after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    };
}

/// The highest ordinary application window other than `except`: the one in use,
/// or the one used before the taskbar was clicked. Windows that are always on top are
/// passed over: they are above the others whether used or not.
fn top_app(except: HWND) -> Option<HWND> {
    // SAFETY: walks the top-level windows; each call only reads.
    unsafe {
        let mut next = GetTopWindow(None).ok();
        while let Some(window) = next {
            let skip = WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOPMOST.0;
            if window != except
                && IsWindowVisible(window).as_bool()
                && !IsIconic(window).as_bool()
                && ex_style(window) & skip == 0
                && GetWindowTextLengthW(window) > 0
                && !cloaked(window)
            {
                return Some(window);
            }
            next = GetWindow(window, GW_HWNDNEXT).ok();
        }
    }
    None
}

/// Shown nowhere although visible: on another virtual desktop, or a suspended
/// app.
fn cloaked(window: HWND) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: the attribute is 4 bytes, and `cloaked` outlives the call.
    unsafe {
        let _ = DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast::<c_void>(),
            size_of::<u32>() as u32,
        );
    }
    cloaked != 0
}

/// Whether the user saw the window in front when they clicked the tray icon,
/// by which time the taskbar has the focus.
pub fn was_in_front(window: HWND) -> bool {
    is_foreground(window) || is_on_top(window) || top_app(HWND::default()) == Some(window)
}

/// Brings the window, or the question it is asking, to the front.
pub fn show(window: HWND) {
    // SAFETY: our own windows.
    unsafe {
        let how = if IsIconic(window).as_bool() {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        let _ = ShowWindow(window, how);
        // Activating it puts the focus in the text box (WM_SETFOCUS).
        let _ = SetForegroundWindow(GetLastActivePopup(window));
    }
}

/// Hides the window, first giving the focus back to the app used before.
/// Windows would pick the next window itself, but from an always-on-top window
/// that can be the taskbar.
pub fn hide(window: HWND) {
    let had_focus = is_foreground(window);
    // SAFETY: our window, and another application's only brought forward.
    unsafe {
        if had_focus {
            if let Some(previous) = top_app(window) {
                let _ = SetForegroundWindow(previous);
            }
        }
        let _ = ShowWindow(window, SW_HIDE);
    }
}
