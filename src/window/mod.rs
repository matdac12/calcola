//! The Win32 window. So far it only shows one calculated line in its title.

use calcola::{evaluate, DecimalMark};
use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetStockObject, HBRUSH, WHITE_BRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, LoadCursorW, PostQuitMessage,
    RegisterClassW, TranslateMessage, CW_USEDEFAULT, IDC_ARROW, MSG, WINDOW_EX_STYLE, WM_DESTROY,
    WNDCLASSW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

const CLASS: PCWSTR = w!("calcola");

pub fn run() -> Result<()> {
    let line = "2 + 3";
    let result = evaluate(line, DecimalMark::Dot)
        .into_iter()
        .next()
        .flatten();
    let title = HSTRING::from(format!("{line} = {}", result.unwrap_or_default()));

    // SAFETY: plain window setup on this thread; the class name and procedure
    // are static, and `title` outlives the call that copies it.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0),
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(windows::core::Error::from_thread());
        }
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            &title,
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            Some(instance.into()),
            None,
        )?;

        let mut message = MSG::default();
        // GetMessageW returns -1 on failure, which must end the loop too.
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(window, message, wparam, lparam),
    }
}
