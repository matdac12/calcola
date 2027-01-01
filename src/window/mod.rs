//! The Win32 window: a RichEdit on the left, and the results painted beside it
//! by the window itself, each on its line's row.

mod edit;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use calcola::layout::{self, Layout};
use calcola::{evaluate, DecimalMark};
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SDECIMAL};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush,
    DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetDC, GetTextExtentPoint32W,
    GetTextMetricsW, IntersectClipRect, InvalidateRect, ReleaseDC, SelectClipRgn, SelectObject,
    SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DT_CENTER,
    DT_END_ELLIPSIS, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, FF_MODERN, FIXED_PITCH,
    FW_NORMAL, HDC, HFONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY, TEXTMETRICW, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::EM_LINESCROLL;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_CONTROL, VK_MENU};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW,
    GetWindowLongPtrW, LoadCursorW, PostQuitMessage, RegisterClassW, SendMessageW,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, CW_USEDEFAULT, EN_CHANGE,
    GWLP_USERDATA, IDC_ARROW, MSG, SIZE_MINIMIZED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER,
    SW_SHOWDEFAULT, WINDOW_EX_STYLE, WM_CHAR, WM_COMMAND, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND,
    WM_IME_COMPOSITION, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT,
    WM_SETFOCUS, WM_SETTINGCHANGE, WM_SIZE, WM_TIMER, WNDCLASSW, WS_CLIPCHILDREN,
    WS_OVERLAPPEDWINDOW,
};

const CLASS: PCWSTR = w!("calcola");

const BACKGROUND: COLORREF = rgb(0x27, 0x28, 0x2d);
const TEXT: COLORREF = rgb(0xec, 0xf2, 0xf2);
const RESULT: COLORREF = rgb(0x91, 0xda, 0x2d);
const DIM: COLORREF = rgb(0x5f, 0x5f, 0x64);

/// The window's first size at 100% scaling.
const WIDTH_96: i32 = 560;
const HEIGHT_96: i32 = 520;

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

/// The font at one DPI, with the sizes that depend on it.
#[derive(Clone, Copy)]
struct Font {
    handle: HFONT,
    char_px: i32,
    line_px: i32,
}

/// Everything the window remembers. Cells, because Windows calls back into the
/// window procedure while we are still inside it.
struct State {
    edit: Cell<HWND>,
    dpi: Cell<u32>,
    /// The DPI the text box's format was set at.
    edit_dpi: Cell<u32>,
    font: Cell<Font>,
    mark: Cell<DecimalMark>,
    results: RefCell<Vec<Option<String>>>,
    /// Where the first character was when the results were last painted.
    scroll: Cell<i32>,
    wheel: Cell<i32>,
}

pub fn run() -> Result<()> {
    // SAFETY: plain window setup on this thread; the class name and procedure
    // are static.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(windows::core::Error::from_thread());
        }
        // Hidden until set up, so that it never flashes empty or white.
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            w!("calcola"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        darken_title_bar(window);

        let dpi = GetDpiForWindow(window);
        let font = create_font(window, dpi);
        let edit = edit::create(window, instance.into(), font.handle, font.line_px, dpi)?;
        // Never freed: it lives as long as the only window, which is as long
        // as the process.
        let state: &'static State = Box::leak(Box::new(State {
            edit: Cell::new(edit),
            dpi: Cell::new(dpi),
            edit_dpi: Cell::new(dpi),
            font: Cell::new(font),
            mark: Cell::new(decimal_mark()),
            results: RefCell::new(Vec::new()),
            scroll: Cell::new(0),
            wheel: Cell::new(0),
        }));
        let pointer = state as *const State;
        SetWindowLongPtrW(window, GWLP_USERDATA, pointer as isize);
        SetWindowSubclass(edit, Some(edit_proc), 1, pointer as usize).ok()?;

        SetWindowPos(
            window,
            None,
            0,
            0,
            layout::scale(WIDTH_96, dpi),
            layout::scale(HEIGHT_96, dpi),
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )?;
        recalculate(window, state);
        let _ = ShowWindow(window, SW_SHOWDEFAULT);
        let _ = SetFocus(Some(edit));

        let mut message = MSG::default();
        // GetMessageW returns -1 on failure, which must end the loop too.
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

/// Best effort: older Windows keeps its own title bar colour.
fn darken_title_bar(window: HWND) {
    let dark = 1u32;
    let caption = BACKGROUND;
    // SAFETY: both attributes take a 4-byte value that outlives the call.
    unsafe {
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark).cast::<c_void>(),
            4,
        );
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_CAPTION_COLOR,
            (&raw const caption).cast::<c_void>(),
            4,
        );
    }
}

fn create_font(window: HWND, dpi: u32) -> Font {
    // SAFETY: the DC is released and the previous font selected back before return.
    unsafe {
        let handle = CreateFontW(
            -layout::font_px(dpi),
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            u32::from(FIXED_PITCH.0 | FF_MODERN.0),
            w!("Consolas"),
        );
        let dc = GetDC(Some(window));
        let previous = SelectObject(dc, handle.into());
        let mut metrics = TEXTMETRICW::default();
        let _ = GetTextMetricsW(dc, &mut metrics);
        let mut size = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &[u16::from(b'0')], &mut size);
        SelectObject(dc, previous);
        ReleaseDC(Some(window), dc);
        Font {
            handle,
            char_px: size.cx,
            line_px: metrics.tmHeight,
        }
    }
}

/// The decimal mark of the user's regional settings.
fn decimal_mark() -> DecimalMark {
    let mut buffer = [0u16; 8];
    // SAFETY: a null locale name means the user's default.
    let written = unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_SDECIMAL, Some(&mut buffer)) };
    if written > 0 && buffer[0] == u16::from(b',') {
        DecimalMark::Comma
    } else {
        DecimalMark::Dot
    }
}

fn current_layout(window: HWND, state: &State) -> Layout {
    let mut client = RECT::default();
    // SAFETY: our window, and a RECT to fill.
    let _ = unsafe { GetClientRect(window, &mut client) };
    let widest = state
        .results
        .borrow()
        .iter()
        .flatten()
        .map(|result| result.chars().count())
        .max()
        .unwrap_or(0);
    layout::layout(
        client.right,
        client.bottom,
        state.dpi.get(),
        widest,
        state.font.get().char_px,
    )
}

/// Moves the text box to its place and repaints the rest.
fn arrange(window: HWND, state: &State) {
    let place = current_layout(window, state).edit;
    // SAFETY: our own windows. Neither call erases, and the paint is buffered.
    unsafe {
        // Does nothing when the text box is already there.
        let _ = SetWindowPos(
            state.edit.get(),
            None,
            place.x,
            place.y,
            place.w,
            place.h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let _ = InvalidateRect(Some(window), None, false);
    }
}

fn recalculate(window: HWND, state: &State) {
    let results = evaluate(&edit::text(state.edit.get()), state.mark.get());
    state.results.replace(results);
    arrange(window, state);
}

/// Repaints the results if the text has scrolled since they were painted.
fn follow_scroll(state: &State) {
    let top = edit::char_top(state.edit.get(), 0);
    if state.scroll.replace(top) != top {
        // SAFETY: our own text box's parent.
        unsafe {
            if let Ok(window) = windows::Win32::UI::WindowsAndMessaging::GetParent(state.edit.get())
            {
                let _ = InvalidateRect(Some(window), None, false);
            }
        }
    }
}

/// Scrolls the text box, which has no scroll bar of its own to do it.
fn scroll_by_wheel(state: &State, wparam: WPARAM) {
    const MK_CONTROL: usize = 0x8;
    // Ctrl+wheel would zoom the text away from the results.
    if wparam.0 & MK_CONTROL != 0 {
        return;
    }
    let delta = i32::from((wparam.0 >> 16) as u16 as i16);
    let mut rest = state.wheel.get();
    let lines = layout::wheel_lines(&mut rest, delta);
    state.wheel.set(rest);
    // SAFETY: a message to our own text box.
    unsafe {
        SendMessageW(
            state.edit.get(),
            EM_LINESCROLL,
            Some(WPARAM(0)),
            Some(LPARAM(lines as isize)),
        );
    }
    follow_scroll(state);
}

fn paint(window: HWND, state: &State) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: a WM_PAINT for our window. Everything is drawn into a bitmap and
    // copied over at once, and the GDI objects made here are deleted here.
    unsafe {
        let screen = BeginPaint(window, &mut ps);
        let mut client = RECT::default();
        let _ = GetClientRect(window, &mut client);
        let dc = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, client.right, client.bottom);
        let old_bitmap = SelectObject(dc, bitmap.into());

        draw(dc, client, window, state);

        let dirty = ps.rcPaint;
        let _ = BitBlt(
            screen,
            dirty.left,
            dirty.top,
            dirty.right - dirty.left,
            dirty.bottom - dirty.top,
            Some(dc),
            dirty.left,
            dirty.top,
            SRCCOPY,
        );
        SelectObject(dc, old_bitmap);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        let _ = EndPaint(window, &ps);
    }
}

/// # Safety
/// `dc` must be a valid device context.
unsafe fn draw(dc: HDC, client: RECT, window: HWND, state: &State) {
    let brush = CreateSolidBrush(BACKGROUND);
    FillRect(dc, &client, brush);
    let _ = DeleteObject(brush.into());

    let font = state.font.get();
    let old_font = SelectObject(dc, font.handle.into());
    SetBkMode(dc, TRANSPARENT);

    let place = current_layout(window, state);
    let column = place.results;
    let edit = state.edit.get();
    state.scroll.set(edit::char_top(edit, 0));
    let results = state.results.borrow();
    let rows = layout::visible_rows(edit::first_visible_line(edit), column.h, |line| {
        (line < results.len())
            .then(|| edit::line_top(edit, line))
            .flatten()
    });

    SetTextColor(dc, RESULT);
    IntersectClipRect(
        dc,
        column.x,
        column.y,
        column.x + column.w,
        column.y + column.h,
    );
    for (line, top) in rows {
        let Some(Some(result)) = results.get(line) else {
            continue;
        };
        let mut wide: Vec<u16> = result.encode_utf16().collect();
        let mut row = RECT {
            left: column.x,
            top: column.y + top,
            right: column.x + column.w,
            bottom: column.y + top + font.line_px,
        };
        DrawTextW(
            dc,
            &mut wide,
            &mut row,
            DT_RIGHT | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
    }
    SelectClipRgn(dc, None);

    let footer = place.footer;
    let mut area = RECT {
        left: footer.x,
        top: footer.y,
        right: footer.x + footer.w,
        bottom: footer.y + footer.h,
    };
    SetTextColor(dc, DIM);
    let mut label: Vec<u16> = "calcola".encode_utf16().collect();
    DrawTextW(
        dc,
        &mut label,
        &mut area,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    SelectObject(dc, old_font);
}

/// # Safety
/// `window` must be the window being told of the change, and `lparam` that
/// message's.
unsafe fn dpi_changed(window: HWND, state: &State, dpi: u32, lparam: LPARAM) {
    let old = state.font.get();
    state.dpi.set(dpi);
    state.font.set(create_font(window, dpi));
    // The text box copied the old font's description and does not hold it.
    let _ = DeleteObject(old.handle.into());
    edit::zoom(state.edit.get(), dpi, state.edit_dpi.get());

    // The rectangle Windows suggests for the new scaling.
    let to = *(lparam.0 as *const RECT);
    let _ = SetWindowPos(
        window,
        None,
        to.left,
        to.top,
        to.right - to.left,
        to.bottom - to.top,
        SWP_NOZORDER | SWP_NOACTIVATE,
    );
    arrange(window, state);
}

/// # Safety
/// The window's user data is either zero or the leaked `State`.
unsafe fn state_of(window: HWND) -> Option<&'static State> {
    (GetWindowLongPtrW(window, GWLP_USERDATA) as *const State).as_ref()
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_DESTROY {
        PostQuitMessage(0);
        return LRESULT(0);
    }
    // Messages from before the window is set up get the default handling.
    let Some(state) = state_of(window) else {
        return DefWindowProcW(window, message, wparam, lparam);
    };
    match message {
        WM_PAINT => paint(window, state),
        // The paint covers everything, so erasing first would only flicker.
        WM_ERASEBKGND => return LRESULT(1),
        // Not when minimized: a text box of no size would lose its scroll position.
        WM_SIZE if wparam.0 != SIZE_MINIMIZED as usize => arrange(window, state),
        WM_COMMAND if (wparam.0 >> 16) as u32 == EN_CHANGE => recalculate(window, state),
        WM_SETFOCUS => {
            let _ = SetFocus(Some(state.edit.get()));
        }
        // The wheel over the results or the margins.
        WM_MOUSEWHEEL => scroll_by_wheel(state, wparam),
        WM_DPICHANGED => dpi_changed(window, state, (wparam.0 & 0xffff) as u32, lparam),
        WM_SETTINGCHANGE => {
            let mark = decimal_mark();
            if state.mark.replace(mark) != mark {
                recalculate(window, state);
            }
        }
        _ => return DefWindowProcW(window, message, wparam, lparam),
    }
    LRESULT(0)
}

/// RichEdit's shortcuts for alignment and line spacing, which would move the
/// text away from its results.
fn is_format_shortcut(key: usize) -> bool {
    // SAFETY: reads this thread's keyboard state.
    let down = |k: u16| unsafe { GetKeyState(i32::from(k)) } < 0;
    // Not with Alt: AltGr arrives as Ctrl+Alt and types characters.
    down(VK_CONTROL.0) && !down(VK_MENU.0) && b"ELRJ125".iter().any(|&c| key == usize::from(c))
}

unsafe extern "system" fn edit_proc(
    edit: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    state: usize,
) -> LRESULT {
    // SAFETY: the reference data is the leaked `State`.
    let state = &*(state as *const State);
    match message {
        WM_MOUSEWHEEL => {
            scroll_by_wheel(state, wparam);
            return LRESULT(0);
        }
        WM_KEYDOWN if is_format_shortcut(wparam.0) => return LRESULT(0),
        _ => {}
    }
    let result = DefSubclassProc(edit, message, wparam, lparam);
    // The messages that can scroll: typing, keys, drag selection and its timer,
    // smooth scrolling, resizing and composing.
    if matches!(
        message,
        WM_PAINT
            | WM_KEYDOWN
            | WM_CHAR
            | WM_MOUSEMOVE
            | WM_LBUTTONUP
            | WM_TIMER
            | WM_SIZE
            | WM_IME_COMPOSITION
    ) {
        follow_scroll(state);
    }
    result
}
