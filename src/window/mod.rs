//! The Win32 window: a RichEdit on the left, and the results painted beside it
//! by the window itself, each on its line's row.

mod clipboard;
mod edit;
mod icon;
mod keep;
mod other;
mod show;
mod tray;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::size_of;

use calcola::command::{self, Command, Seen};
use calcola::layout::{self, Layout, Rect};
use calcola::saved::Store;
use calcola::{evaluate, DecimalMark};
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SDECIMAL};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush,
    DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetDC, GetStockObject,
    GetTextExtentPoint32W, GetTextMetricsW, IntersectClipRect, InvalidateRect, ReleaseDC,
    RoundRect, SelectClipRgn, SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX, DT_RIGHT,
    DT_SINGLELINE, DT_VCENTER, FF_MODERN, FIXED_PITCH, FW_NORMAL, HDC, HFONT, NULL_PEN,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY, TEXTMETRICW, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{EM_LINESCROLL, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL, VK_MENU,
    VK_SHIFT,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetParent, GetWindowLongPtrW, IsIconic, IsWindowVisible, KillTimer, LoadCursorW, MessageBoxW,
    PostQuitMessage, RegisterClassW, SendMessageW, SetTimer, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, TranslateMessage, CW_USEDEFAULT, EN_CHANGE, GWLP_USERDATA, IDC_ARROW, IDYES,
    MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO, MSG, SIZE_MINIMIZED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOZORDER, SW_SHOWDEFAULT, WINDOW_EX_STYLE, WM_APP, WM_CHAR, WM_CLOSE, WM_COMMAND,
    WM_CONTEXTMENU, WM_DESTROY, WM_DPICHANGED, WM_ENDSESSION, WM_ERASEBKGND, WM_IME_COMPOSITION,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONUP,
    WM_SETFOCUS, WM_SETTINGCHANGE, WM_SIZE, WM_TIMER, WNDCLASSW, WS_CLIPCHILDREN,
    WS_OVERLAPPEDWINDOW,
};

const CLASS: PCWSTR = w!("calcola");

/// What another `calcola.exe` asks this one. The first says in `wparam`
/// whether the window was in front when it was started.
const WM_TOGGLE: u32 = WM_APP + 1;
const WM_SHOW: u32 = WM_APP + 2;
/// Answered with `GONE`, `REFUSED` or `BUSY`.
const WM_QUIT_ASKED: u32 = WM_APP + 3;
/// The mouse on the tray icon; `lparam` is its message.
const WM_TRAY: u32 = WM_APP + 4;
const GONE: isize = 1;
const REFUSED: isize = 2;
/// The question about the unsaved text is still open.
const BUSY: isize = 3;

const BACKGROUND: COLORREF = rgb(0x27, 0x28, 0x2d);
const TEXT: COLORREF = rgb(0xec, 0xf2, 0xf2);
const RESULT: COLORREF = rgb(0x91, 0xda, 0x2d);
const DIM: COLORREF = rgb(0x5f, 0x5f, 0x64);

/// A change is written this long after the first unsaved one, so typing costs
/// at most one write in that time and a crash loses no more than it.
const SAVE_TIMER: usize = 1;
const SAVE_AFTER_MS: u32 = 2000;

/// How far outside the column the highlight may paint, at 100% scaling.
const HIGHLIGHT_OVERHANG_96: i32 = 12;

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
    /// None without a folder to save in.
    store: Option<Store>,
    /// The text has changed since it was last saved, and a save is due.
    unsaved: Cell<bool>,
    save_failed: Cell<bool>,
    /// Where the mouse is, while it is over the window itself.
    mouse: Cell<Option<(i32, i32)>>,
    /// The line whose result the mouse is over, and the one it was pressed on.
    hovered: Cell<Option<usize>>,
    pressed: Cell<Option<usize>>,
    copied: Cell<bool>,
    /// The question about quitting without saving is open.
    asking: Cell<bool>,
    /// The left button went down on the tray icon and has not come up.
    tray_pressed: Cell<bool>,
    taskbar_created: u32,
}

pub fn run() -> Result<()> {
    let argument = std::env::args_os().nth(1);
    let command = command::parse(argument.as_ref().and_then(|a| a.to_str()));
    // Before any file is read: a toggle has to feel instant.
    if other::tell(CLASS, command) {
        return Ok(());
    }
    if command == Command::Quit {
        other::quit(CLASS);
        return Ok(());
    }
    // None: another copy is starting, and will show itself.
    let Some((store, text)) = keep::open() else {
        return Ok(());
    };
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
        icon::set(window, dpi);
        let font = create_font(window, dpi);
        let edit = edit::create(
            window,
            instance.into(),
            font.handle,
            font.line_px,
            dpi,
            &text,
        )?;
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
            store,
            unsaved: Cell::new(false),
            save_failed: Cell::new(false),
            mouse: Cell::new(None),
            hovered: Cell::new(None),
            pressed: Cell::new(None),
            copied: Cell::new(false),
            asking: Cell::new(false),
            tray_pressed: Cell::new(false),
            taskbar_created: tray::taskbar_created(),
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
        let how = match state.store.as_ref().and_then(Store::load_place) {
            Some(place) => {
                let how = keep::restore(window, place);
                show::set_on_top(window, place.on_top);
                how
            }
            None => SW_SHOWDEFAULT,
        };
        recalculate(window, state);
        let _ = ShowWindow(window, how);
        tray::add(window, WM_TRAY);
        edit::scroll_to_caret(edit);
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
            if let Ok(window) = GetParent(state.edit.get()) {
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
    state.scroll.set(edit::char_top(state.edit.get(), 0));
    let rows = result_rows(window, state);
    // Found again at each paint: the results move under a still mouse.
    let hovered = state
        .mouse
        .get()
        .and_then(|point| result_at(window, state, point));
    state.hovered.set(hovered);
    let results = state.results.borrow();

    // The highlight may reach a little outside the column.
    let overhang = layout::scale(HIGHLIGHT_OVERHANG_96, state.dpi.get());
    IntersectClipRect(
        dc,
        column.x - overhang,
        column.y - overhang,
        column.x + column.w + overhang,
        column.y + column.h,
    );
    let highlight = CreateSolidBrush(RESULT);
    let old_brush = SelectObject(dc, highlight.into());
    let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
    for (line, top, pill) in rows {
        let Some(Some(result)) = results.get(line) else {
            continue;
        };
        if hovered == Some(line) {
            let _ = RoundRect(
                dc,
                pill.x,
                pill.y,
                pill.x + pill.w,
                pill.y + pill.h,
                pill.h * 2 / 3,
                pill.h * 2 / 3,
            );
            SetTextColor(dc, BACKGROUND);
        } else {
            SetTextColor(dc, RESULT);
        }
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
    SelectObject(dc, old_pen);
    SelectObject(dc, old_brush);
    let _ = DeleteObject(highlight.into());
    SelectClipRgn(dc, None);

    let footer = place.footer;
    let mut area = RECT {
        left: footer.x,
        top: footer.y,
        right: footer.x + footer.w,
        bottom: footer.y + footer.h,
    };
    SetTextColor(dc, DIM);
    let label = if state.copied.get() {
        "Copied"
    } else if hovered.is_some() {
        "Click to copy"
    } else if state.save_failed.get() {
        "Not saved"
    } else {
        "calcola"
    };
    let mut label: Vec<u16> = label.encode_utf16().collect();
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
    icon::set(window, dpi);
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
        tray::remove(window);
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
        WM_COMMAND if (wparam.0 >> 16) as u32 == EN_CHANGE => {
            changed(window, state);
            recalculate(window, state);
        }
        WM_TIMER if wparam.0 == SAVE_TIMER => {
            save(window, state);
        }
        // Closing only hides; quitting is in the tray menu. Not passing it on
        // keeps the window.
        WM_CLOSE => hide(window, state),
        WM_TOGGLE => toggle(window, state, wparam.0 != 0),
        WM_SHOW => show::show(window),
        WM_QUIT_ASKED => {
            // Asked again while the question is open: no answer yet.
            if state.asking.get() {
                return LRESULT(BUSY);
            }
            return LRESULT(if quit(window, state) { GONE } else { REFUSED });
        }
        WM_TRAY => match lparam.0 as u32 {
            WM_LBUTTONDOWN => state.tray_pressed.set(true),
            // Not the second release of a double click, which would undo the first.
            WM_LBUTTONUP if state.tray_pressed.take() => {
                toggle(window, state, show::was_in_front(window));
            }
            WM_RBUTTONUP | WM_CONTEXTMENU => tray_menu(window, state),
            _ => {}
        },
        _ if message == state.taskbar_created => tray::add(window, WM_TRAY),
        // Windows is shutting down or signing out: no WM_CLOSE will come.
        WM_ENDSESSION if wparam.0 != 0 => {
            save(window, state);
            save_place(window, state);
        }
        WM_MOUSEMOVE => mouse_moved(window, state, Some(point_of(lparam))),
        WM_MOUSELEAVE => mouse_moved(window, state, None),
        WM_LBUTTONDOWN => state
            .pressed
            .set(result_at(window, state, point_of(lparam))),
        WM_LBUTTONUP => {
            let line = result_at(window, state, point_of(lparam));
            if let (Some(line), true) = (line, state.pressed.take() == line) {
                copy_result(window, state, line);
            }
        }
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

/// Notes that the text has to be saved. The timer is not put off by further
/// typing.
fn changed(window: HWND, state: &State) {
    state.copied.set(false);
    if !state.unsaved.replace(true) {
        // SAFETY: a timer on our own window.
        unsafe { SetTimer(Some(window), SAVE_TIMER, SAVE_AFTER_MS, None) };
    }
}

/// Saves the text if it has changed. On failure the timer goes on and tries again.
fn save(window: HWND, state: &State) -> bool {
    if !state.unsaved.get() {
        return true;
    }
    let saved = state
        .store
        .as_ref()
        .is_some_and(|store| store.save_text(&edit::text(state.edit.get())).is_ok());
    if saved {
        state.unsaved.set(false);
        // SAFETY: our own window's timer.
        let _ = unsafe { KillTimer(Some(window), SAVE_TIMER) };
    }
    if state.save_failed.replace(!saved) == saved {
        repaint(window);
    }
    saved
}

fn save_place(window: HWND, state: &State) {
    if let (Some(store), Some(place)) = (&state.store, keep::place(window)) {
        // Losing the position is not worth a word.
        let _ = store.save_place(place);
    }
}

/// Saves before quitting, and asks first if the text would be lost.
fn may_quit(window: HWND, state: &State) -> bool {
    if save(window, state) {
        return true;
    }
    // Shown, so that the question is not about something out of sight.
    show::show(window);
    state.asking.set(true);
    // SAFETY: a message box owned by our window, with static strings.
    let answer = unsafe {
        MessageBoxW(
            Some(window),
            w!("The text could not be saved. Close anyway and lose the changes?"),
            w!("calcola"),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        )
    };
    state.asking.set(false);
    answer == IDYES
}

/// Ends calcola, unless the user keeps it for the unsaved text.
fn quit(window: HWND, state: &State) -> bool {
    if state.asking.get() || !may_quit(window, state) {
        return false;
    }
    save_place(window, state);
    // SAFETY: our own window, on its thread.
    let _ = unsafe { DestroyWindow(window) };
    true
}

/// Saves and hides. The window stays if the text could not be saved, so that
/// the footer's "Not saved" is not hidden away.
fn hide(window: HWND, state: &State) {
    if save(window, state) {
        save_place(window, state);
        show::hide(window);
    }
}

fn toggle(window: HWND, state: &State, in_front: bool) {
    // SAFETY: plain queries on our own window.
    let (visible, minimized) = unsafe {
        (
            IsWindowVisible(window).as_bool(),
            IsIconic(window).as_bool(),
        )
    };
    let seen = Seen {
        visible,
        minimized,
        in_front,
        asking: state.asking.get(),
    };
    if command::toggle_hides(seen) {
        hide(window, state);
    } else {
        show::show(window);
    }
}

fn tray_menu(window: HWND, state: &State) {
    match tray::menu(window, show::is_on_top(window)) {
        Some(tray::Choice::Open) => show::show(window),
        Some(tray::Choice::OnTop) => {
            show::set_on_top(window, !show::is_on_top(window));
            save_place(window, state);
        }
        Some(tray::Choice::Quit) => {
            quit(window, state);
        }
        None => {}
    }
}

fn repaint(window: HWND) {
    // SAFETY: our own window, painted without erasing.
    let _ = unsafe { InvalidateRect(Some(window), None, false) };
}

/// The results in view, each with its line and its highlight.
fn result_rows(window: HWND, state: &State) -> Vec<(usize, i32, Rect)> {
    let column = current_layout(window, state).results;
    let edit = state.edit.get();
    let font = state.font.get();
    let results = state.results.borrow();
    layout::visible_rows(edit::first_visible_line(edit), column.h, |line| {
        (line < results.len())
            .then(|| edit::line_top(edit, line))
            .flatten()
    })
    .into_iter()
    .filter_map(|(line, top)| {
        let chars = results.get(line)?.as_ref()?.chars().count();
        let pill = layout::pill(
            column,
            top,
            font.line_px,
            chars,
            font.char_px,
            state.dpi.get(),
        );
        Some((line, top, pill))
    })
    .collect()
}

/// The line whose result is at a point of the window.
fn result_at(window: HWND, state: &State, (x, y): (i32, i32)) -> Option<usize> {
    let column = current_layout(window, state).results;
    // Not on a row scrolled out above the column or cut off below it.
    if y < column.y || y >= column.y + column.h {
        return None;
    }
    result_rows(window, state)
        .into_iter()
        .find(|(_, _, pill)| pill.contains(x, y))
        .map(|(line, _, _)| line)
}

fn point_of(lparam: LPARAM) -> (i32, i32) {
    let low = |v: isize| i32::from(v as u16 as i16);
    (low(lparam.0), low(lparam.0 >> 16))
}

fn mouse_moved(window: HWND, state: &State, mouse: Option<(i32, i32)>) {
    if state.mouse.replace(mouse).is_none() && mouse.is_some() {
        let mut track = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: window,
            dwHoverTime: 0,
        };
        // SAFETY: asks for WM_MOUSELEAVE on our own window.
        let _ = unsafe { TrackMouseEvent(&mut track) };
    }
    let hovered = mouse.and_then(|point| result_at(window, state, point));
    if state.hovered.replace(hovered) != hovered {
        state.copied.set(false);
        repaint(window);
    }
}

/// Puts a line's result on the clipboard, exactly as shown.
fn copy_result(window: HWND, state: &State, line: usize) {
    let result = state.results.borrow().get(line).cloned().flatten();
    if let Some(result) = result {
        state.copied.set(clipboard::set_text(window, &result));
        repaint(window);
    }
}

fn key_down(key: u16) -> bool {
    // SAFETY: reads this thread's keyboard state.
    unsafe { GetKeyState(i32::from(key)) < 0 }
}

/// Ctrl and Shift without Alt: AltGr arrives as Ctrl+Alt and types characters.
fn is_ctrl_shift() -> bool {
    key_down(VK_CONTROL.0) && key_down(VK_SHIFT.0) && !key_down(VK_MENU.0)
}

/// RichEdit's shortcuts for alignment and line spacing, which would move the
/// text away from its results.
fn is_format_shortcut(key: usize) -> bool {
    // Not with Alt: AltGr arrives as Ctrl+Alt and types characters.
    key_down(VK_CONTROL.0)
        && !key_down(VK_MENU.0)
        && b"ELRJ125".iter().any(|&c| key == usize::from(c))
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
        // Ctrl+Shift+C copies the current line's result. RichEdit has no
        // shortcut of its own there.
        WM_KEYDOWN if wparam.0 == usize::from(b'C') && is_ctrl_shift() => {
            if let Ok(window) = GetParent(edit) {
                copy_result(window, state, edit::caret_line(edit));
            }
            return LRESULT(0);
        }
        // The character that key makes, which must not reach the text box.
        WM_CHAR if wparam.0 == 3 && is_ctrl_shift() => return LRESULT(0),
        // The mouse has left the results for the text.
        WM_MOUSEMOVE => {
            if let Ok(window) = GetParent(edit) {
                mouse_moved(window, state, None);
            }
        }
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
