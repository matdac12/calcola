//! The contract between the calculator and the window.

use calcola::{evaluate, DecimalMark};

fn dot(sheet: &str) -> Vec<Option<String>> {
    evaluate(sheet, DecimalMark::Dot)
}

fn some(s: &str) -> Option<String> {
    Some(s.to_string())
}

#[test]
fn a_line_gives_its_result() {
    assert_eq!(dot("2 + 3"), [some("5")]);
}

#[test]
fn one_result_per_line_for_every_line_break() {
    // "\r\n" from files and the clipboard, "\r" from RichEdit, "\x0B" for its Shift+Enter.
    let two = some("2");
    assert_eq!(
        dot("1+1\r\nhello\r1+1\n\x0B1+1\n"),
        [two.clone(), None, two.clone(), None, two, None]
    );
    assert_eq!(dot(""), [None]);
}

#[test]
fn the_caller_chooses_the_decimal_mark() {
    assert_eq!(dot("0.1 + 0.2"), [some("0.3")]);
    assert_eq!(evaluate("0.1 + 0.2", DecimalMark::Comma), [some("0,3")]);
}

#[test]
fn overflow_gives_no_result() {
    let huge = "79228162514264337593543950335";
    assert_eq!(dot(&format!("{huge} + {huge}")), [None]);
}
