//! The exe's icon on the window, at the sizes the screen's scaling asks for.

use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetSystemMetricsForDpi;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, LoadImageW, SetClassLongPtrW, GCLP_HICON, GCLP_HICONSM, HICON, IMAGE_ICON,
    LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON, SYSTEM_METRICS_INDEX,
};

/// The icon's number in `assets/calcola.rc`.
const ICON: PCWSTR = PCWSTR(1 as _);

/// Gives the window's class the big and small icon for a DPI. Best effort: on
/// failure Windows keeps the icon it had.
pub fn set(window: HWND, dpi: u32) {
    for (slot, metric) in [(GCLP_HICON, SM_CXICON), (GCLP_HICONSM, SM_CXSMICON)] {
        let Some(icon) = load(metric, dpi) else {
            continue;
        };
        // SAFETY: the icon that is replaced is ours to destroy.
        unsafe {
            let old = SetClassLongPtrW(window, slot, icon.0 as isize);
            if old != 0 {
                let _ = DestroyIcon(HICON(old as _));
            }
        }
    }
}

/// The exe's icon at the size `metric` asks for at a DPI, for the caller to
/// destroy.
pub fn load(metric: SYSTEM_METRICS_INDEX, dpi: u32) -> Option<HICON> {
    // SAFETY: the resource is in our own exe. Not LR_SHARED, which would return
    // the first size loaded whatever size is asked for.
    unsafe {
        let size = GetSystemMetricsForDpi(metric, dpi);
        let instance = GetModuleHandleW(None).ok()?;
        LoadImageW(
            Some(instance.into()),
            ICON,
            IMAGE_ICON,
            size,
            size,
            LR_DEFAULTCOLOR,
        )
        .ok()
        .map(|icon| HICON(icon.0))
    }
}
