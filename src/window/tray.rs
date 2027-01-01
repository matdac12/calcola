//! The notification-area icon and its menu.

use std::mem::size_of;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW, NOTIFY_ICON_MESSAGE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyIcon, DestroyMenu, FindWindowW, GetCursorPos,
    PostMessageW, RegisterWindowMessageW, SetForegroundWindow, TrackPopupMenu, MF_CHECKED,
    MF_SEPARATOR, MF_STRING, SM_CXSMICON, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_NULL,
};

use super::icon;

/// What was picked from the menu.
pub enum Choice {
    Open,
    OnTop,
    Quit,
}

/// The message Explorer broadcasts when it starts, and when the primary
/// display's scaling changes: the icon has to be added again.
pub fn taskbar_created() -> u32 {
    // SAFETY: registers a static string; the same number every time.
    unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
}

fn notify(action: NOTIFY_ICON_MESSAGE, data: &NOTIFYICONDATAW) -> bool {
    // SAFETY: a structure with its size set.
    unsafe { Shell_NotifyIconW(action, data) }.as_bool()
}

fn data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        ..Default::default()
    }
}

/// Adds the icon, or redraws it if it is there. It reports the mouse to
/// `window` as `message`. Best effort: Explorer may not be running yet, and
/// says so with `taskbar_created` when it is.
pub fn add(window: HWND, message: u32) {
    // The size the taskbar draws at, which is not the window's monitor's.
    // SAFETY: looks the taskbar up by its class, and asks for its DPI.
    let dpi = unsafe {
        let taskbar = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).unwrap_or(window);
        GetDpiForWindow(taskbar)
    };
    let mut data = data(window);
    data.uFlags = NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = message;
    for (to, from) in data.szTip.iter_mut().zip("calcola".encode_utf16()) {
        *to = from;
    }
    let icon = icon::load(SM_CXSMICON, dpi);
    if let Some(icon) = icon {
        data.uFlags |= NIF_ICON;
        data.hIcon = icon;
    }
    if !notify(NIM_ADD, &data) {
        notify(NIM_MODIFY, &data);
    }
    // The shell keeps its own copy.
    if let Some(icon) = icon {
        // SAFETY: loaded above and no longer used.
        let _ = unsafe { DestroyIcon(icon) };
    }
}

pub fn remove(window: HWND) {
    notify(NIM_DELETE, &data(window));
}

/// Shows the menu at the mouse and waits for the choice.
pub fn menu(window: HWND, on_top: bool) -> Option<Choice> {
    const OPEN: usize = 1;
    const ON_TOP: usize = 2;
    const QUIT: usize = 3;
    // SAFETY: a menu made, shown and destroyed here, owned by our window.
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let checked = if on_top {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        let _ = AppendMenuW(menu, MF_STRING, OPEN, w!("Open"));
        let _ = AppendMenuW(menu, checked, ON_TOP, w!("Always on top"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, QUIT, w!("Quit"));
        let mut point = POINT::default();
        let _ = GetCursorPos(&mut point);
        // Without these two the menu does not close on a click elsewhere.
        let _ = SetForegroundWindow(window);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            point.x,
            point.y,
            None,
            window,
            None,
        );
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        match chosen.0 as usize {
            OPEN => Some(Choice::Open),
            ON_TOP => Some(Choice::OnTop),
            QUIT => Some(Choice::Quit),
            _ => None,
        }
    }
}
