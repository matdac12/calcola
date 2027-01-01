//! Talking to the calcola that is already running, from a short-lived
//! `calcola.exe`. It reads no file and makes no window.

use std::thread::sleep;
use std::time::Duration;

use calcola::command::Command;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, PostMessageW, SendMessageW,
};

use super::{keep, show, BUSY, GONE, REFUSED, WM_QUIT_ASKED, WM_SHOW, WM_TOGGLE};

const RETRY: Duration = Duration::from_millis(50);
/// How long `quit` waits for a copy that has the sheet but no window yet, or
/// whose window gives no answer (one from before `quit` existed never does).
const STARTING_TRIES: u32 = 200;

fn running(class: PCWSTR) -> Option<HWND> {
    // SAFETY: looks a window up by our static class name.
    unsafe { FindWindowW(class, None) }.ok()
}

fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    // SAFETY: a number to fill.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process
}

/// Lets the running copy come to the front: only a process that may do so can
/// hand that on, and this one was just started by the user.
fn allow_foreground(window: HWND) {
    // SAFETY: a process id. It fails if we may not either, and then Windows
    // flashes the taskbar button instead.
    let _ = unsafe { AllowSetForegroundWindow(process_of(window)) };
}

/// Passes a show or a toggle on, if a copy is running.
pub fn tell(class: PCWSTR, command: Command) -> bool {
    let message = match command {
        Command::Show => WM_SHOW,
        Command::Toggle => WM_TOGGLE,
        Command::Quit => return false,
    };
    let Some(window) = running(class) else {
        return false;
    };
    // As it is now, at the key press.
    let in_front = show::is_foreground(window);
    allow_foreground(window);
    // SAFETY: a message with no pointers to another window.
    let _ = unsafe {
        PostMessageW(
            Some(window),
            message,
            WPARAM(usize::from(in_front)),
            LPARAM(0),
        )
    };
    true
}

/// Ends the running copy, and returns once its process is gone or it has
/// refused to go. The exit code is 1 if it is still there.
pub fn quit(class: PCWSTR) {
    let mut starting = 0;
    loop {
        if let Some(window) = running(class) {
            // Opened first, so that it cannot be gone before we look.
            // SAFETY: the handle is closed below.
            let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, process_of(window)) };
            allow_foreground(window);
            // SAFETY: waits for the answer, which may take the user's.
            let answer = unsafe { SendMessageW(window, WM_QUIT_ASKED, None, None) }.0;
            if let Ok(process) = process {
                // SAFETY: the handle opened above.
                unsafe {
                    if answer == GONE {
                        WaitForSingleObject(process, INFINITE);
                    }
                    let _ = CloseHandle(process);
                }
                if answer == GONE {
                    return;
                }
            }
            if answer == REFUSED {
                std::process::exit(1);
            }
            if answer == BUSY {
                starting = 0;
            }
            // Otherwise not set up yet, or closed meanwhile.
        } else if keep::open().is_some() {
            return;
        }
        starting += 1;
        if starting > STARTING_TRIES {
            std::process::exit(1);
        }
        sleep(RETRY);
    }
}
