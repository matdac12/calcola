//! One line of the sheet: `lex` splits it into tokens, `parse` works out their
//! value, `format` writes it.

mod format;
mod lex;
mod parse;

pub(crate) use format::format;

use rust_decimal::Decimal;

/// What a calculation gives: a number, for now. Units and currencies belong
/// here, next to it.
#[derive(Clone, Copy)]
pub(crate) struct Value {
    number: Decimal,
}

/// The value of a line, or `None` if it is not a complete calculation.
pub(crate) fn value(line: &str) -> Option<Value> {
    let number = parse::parse(&lex::lex(line)?)?;
    Some(Value { number })
}
