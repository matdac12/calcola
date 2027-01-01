//! calcola: a very light notepad calculator for Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    window::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("calcola runs on Windows only.");
}
