//! One line of the sheet: `lex` splits it into tokens, `parse` works out their
//! value, `format` writes it.

mod format;
mod lex;
mod parse;
mod value;

pub(crate) use format::format;

pub(crate) use value::Value;

/// The value of a line, or `None` if it is not a complete calculation.
pub(crate) fn value(line: &str) -> Option<Value> {
    parse::parse(&lex::lex(line)?)
}
