//! The sheet, line by line: `sheet` remembers what the lines above gave, `lex`
//! splits a line into tokens, `parse` works out their value (with `math` for the
//! functions), `format` writes it.

mod format;
mod lex;
mod math;
mod parse;
mod sheet;
mod value;

use format::{format, Notation};
pub(crate) use sheet::Sheet;
pub(crate) use value::Value;
