//! The text box: a plain-text RichEdit, which brings undo and IME input with it.

use std::mem::size_of;

use calcola::layout;
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, POINTL, WPARAM};
use windows::Win32::Graphics::Gdi::HFONT;
use windows::Win32::System::LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::Controls::RichEdit::{
    CFM_COLOR, CFM_SIZE, CHARFORMAT2W, EM_EXLIMITTEXT, EM_GETCHARFORMAT, EM_SETBKGNDCOLOR,
    EM_SETCHARFORMAT, EM_SETEVENTMASK, EM_SETPARAFORMAT, EM_SETTARGETDEVICE, EM_SETTEXTMODE,
    EM_SETZOOM, ENM_CHANGE, MSFTEDIT_CLASS, PARAFORMAT2, PFM_SPACEAFTER, SCF_ALL, SCF_DEFAULT,
    TM_MULTICODEPAGE, TM_MULTILEVELUNDO, TM_PLAINTEXT,
};
use windows::Win32::UI::Controls::{
    EM_EMPTYUNDOBUFFER, EM_GETFIRSTVISIBLELINE, EM_LINEFROMCHAR, EM_LINEINDEX, EM_POSFROMCHAR,
    EM_SCROLLCARET, EM_SETSEL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetWindowTextLengthW, GetWindowTextW, SendMessageW, SetWindowTextW,
    ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_NOHIDESEL, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_SETFONT, WS_CHILD, WS_VISIBLE,
};

use super::{BACKGROUND, TEXT};

/// RichEdit stops at 32K characters unless told otherwise.
const TEXT_LIMIT: isize = 4 << 20;

fn send(edit: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    // SAFETY: a message to our own window on this thread. Callers that pass a
    // pointer keep it alive for the call.
    unsafe { SendMessageW(edit, message, Some(WPARAM(wparam)), Some(LPARAM(lparam))).0 }
}

pub fn create(
    parent: HWND,
    instance: HINSTANCE,
    font: HFONT,
    line_px: i32,
    dpi: u32,
    text: &str,
) -> Result<HWND> {
    let style = WS_CHILD
        | WS_VISIBLE
        | WINDOW_STYLE((ES_MULTILINE | ES_AUTOHSCROLL | ES_AUTOVSCROLL | ES_NOHIDESEL) as u32);
    // SAFETY: the DLL that registers the RichEdit class, from System32 only; it
    // stays loaded for the life of the process.
    let edit = unsafe {
        LoadLibraryExW(w!("Msftedit.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            MSFTEDIT_CLASS,
            PCWSTR::null(),
            style,
            0,
            0,
            0,
            0,
            Some(parent),
            None,
            Some(instance),
            None,
        )?
    };

    // Only works while the control is empty. Plain text gives one format for
    // everything, and pasting brings in text only.
    let mode = TM_PLAINTEXT.0 | TM_MULTILEVELUNDO.0 | TM_MULTICODEPAGE.0;
    send(edit, EM_SETTEXTMODE, mode as usize, 0);
    // No word wrap, so that a line stays on its result's row.
    send(edit, EM_SETTARGETDEVICE, 0, 1);
    send(edit, EM_EXLIMITTEXT, 0, TEXT_LIMIT);
    send(edit, WM_SETFONT, font.0 as usize, 0);
    // Before the formats, so that they cover the saved text too.
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: a zero-terminated string that outlives the call.
    unsafe { SetWindowTextW(edit, PCWSTR(wide.as_ptr()))? };
    send(edit, EM_SETBKGNDCOLOR, 0, BACKGROUND.0 as isize);

    let mut format = CHARFORMAT2W::default();
    format.Base.cbSize = size_of::<CHARFORMAT2W>() as u32;
    format.Base.dwMask = CFM_COLOR;
    format.Base.crTextColor = TEXT;
    let pointer = &raw mut format as isize;
    send(edit, EM_SETCHARFORMAT, SCF_ALL as usize, pointer);

    // Ask what the font became in twips, RichEdit's unit, to convert the row
    // height with the same DPI that RichEdit uses.
    format.Base.dwMask = CFM_SIZE;
    send(edit, EM_GETCHARFORMAT, SCF_DEFAULT as usize, pointer);

    // Extra space goes below each line, so a line's top is its text's top and
    // the results, drawn with the same font, share its baseline.
    let mut paragraph = PARAFORMAT2::default();
    paragraph.Base.cbSize = size_of::<PARAFORMAT2>() as u32;
    paragraph.Base.dwMask = PFM_SPACEAFTER;
    paragraph.dySpaceAfter = layout::twips(
        layout::space_after_px(line_px, dpi),
        layout::font_px(dpi),
        format.Base.yHeight,
    );
    send(edit, EM_SETPARAFORMAT, 0, &raw const paragraph as isize);

    // Opening the sheet is not something to undo.
    send(edit, EM_EMPTYUNDOBUFFER, 0, 0);
    // Typing goes on at the end; the position is clamped to the text's length.
    send(edit, EM_SETSEL, i32::MAX as usize, i32::MAX as isize);
    send(edit, EM_SETEVENTMASK, 0, ENM_CHANGE as isize);
    Ok(edit)
}

/// Follows a DPI change by zooming: setting the format again would put a step
/// in the undo history.
pub fn zoom(edit: HWND, dpi: u32, created_at: u32) {
    if dpi == created_at {
        send(edit, EM_SETZOOM, 0, 0);
    } else {
        send(edit, EM_SETZOOM, dpi as usize, created_at as isize);
    }
}

pub fn text(edit: HWND) -> String {
    // SAFETY: the buffer has room for the reported length and the final zero.
    unsafe {
        let length = GetWindowTextLengthW(edit).max(0) as usize;
        let mut buffer = vec![0u16; length + 1];
        let copied = GetWindowTextW(edit, &mut buffer).max(0) as usize;
        String::from_utf16_lossy(&buffer[..copied])
    }
}

pub fn first_visible_line(edit: HWND) -> usize {
    send(edit, EM_GETFIRSTVISIBLELINE, 0, 0).max(0) as usize
}

/// The line the caret is on, or where the selection starts.
pub fn caret_line(edit: HWND) -> usize {
    send(edit, EM_LINEFROMCHAR, usize::MAX, 0).max(0) as usize
}

pub fn scroll_to_caret(edit: HWND) {
    send(edit, EM_SCROLLCARET, 0, 0);
}

/// The top of a line in the text box's coordinates, `None` past the last line.
pub fn line_top(edit: HWND, line: usize) -> Option<i32> {
    let index = send(edit, EM_LINEINDEX, line, 0);
    (index >= 0).then(|| char_top(edit, index))
}

/// The top of a character; negative when scrolled out above.
pub fn char_top(edit: HWND, index: isize) -> i32 {
    let mut point = POINTL::default();
    // RichEdit's form of the message: a pointer to receive the point, then the index.
    send(edit, EM_POSFROMCHAR, &raw mut point as usize, index);
    point.y
}
