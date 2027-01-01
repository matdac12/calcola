//! The calculator: the whole sheet's text in, one optional result per line out.
//! No Windows code here; it builds and tests anywhere.
//!
//! It must never panic on user text, because the release build aborts on panic.
#![cfg_attr(
    not(test),
    deny(
        clippy::arithmetic_side_effects,
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic,
        clippy::string_slice,
        clippy::unwrap_used
    )
)]

mod calc;
pub mod layout;
pub mod saved;

/// The decimal mark used in results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecimalMark {
    Dot,
    Comma,
}

/// Evaluates a sheet, returning one entry per line, in order. `None` means the
/// line shows nothing; `Some` is the text to show, and to copy, as it is.
///
/// `\r\n`, `\r`, `\n` and `\x0B` (RichEdit's Shift+Enter) each end a line, and
/// the text after the last one is a line too, even when empty.
pub fn evaluate(sheet: &str, mark: DecimalMark) -> Vec<Option<String>> {
    let mut above = calc::Sheet::default();
    sheet
        .replace("\r\n", "\n")
        .split(['\n', '\r', '\x0B'])
        .map(|line| above.line(line).map(|value| calc::format(value, mark)))
        .collect()
}
