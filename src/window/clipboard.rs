//! Putting text on the clipboard.

use windows::Win32::Foundation::{GlobalFree, HANDLE, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::CF_UNICODETEXT;

/// False if the clipboard could not be had, as when another program holds it.
pub fn set_text(window: HWND, text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: the block holds all of `wide`. The clipboard owns it once
    // SetClipboardData succeeds; until then it is ours to free.
    unsafe {
        let Ok(block) = GlobalAlloc(GMEM_MOVEABLE, size_of_val(wide.as_slice())) else {
            return false;
        };
        let to = GlobalLock(block).cast::<u16>();
        if !to.is_null() {
            to.copy_from_nonoverlapping(wide.as_ptr(), wide.len());
            // Reports an "error" when the lock count reaches zero, as it does here.
            let _ = GlobalUnlock(block);
            if OpenClipboard(Some(window)).is_ok() {
                let set = EmptyClipboard().is_ok()
                    && SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(block.0))).is_ok();
                let _ = CloseClipboard();
                if set {
                    return true;
                }
            }
        }
        let _ = GlobalFree(Some(block));
    }
    false
}
