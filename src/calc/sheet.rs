//! What a line can use from the lines above it: variables, the previous line's
//! result, and the sum and average of the block.

use std::collections::HashMap;

use rust_decimal::Decimal;

use super::{format, lex, parse, value::Kind, Value};
use crate::DecimalMark;

/// The lines read so far.
#[derive(Default)]
pub(crate) struct Sheet {
    /// `None`: the line that last set the name has no value.
    variables: HashMap<String, Option<Value>>,
    previous: Option<Value>,
    /// The results since the last empty line, by kind.
    numbers: Total,
    percentages: Total,
}

/// A running total, so that `sum` never reads the block again.
#[derive(Clone, Copy)]
struct Total {
    /// `None` once it is too large to hold.
    sum: Option<Decimal>,
    count: u64,
}

impl Default for Total {
    fn default() -> Total {
        Total {
            sum: Some(Decimal::ZERO),
            count: 0,
        }
    }
}

impl Total {
    fn add(&mut self, number: Decimal) {
        self.sum = self.sum.and_then(|sum| sum.checked_add(number));
        self.count = self.count.saturating_add(1);
    }
}

impl Sheet {
    /// What the next line shows, or `None` if it shows nothing.
    pub(crate) fn line(&mut self, line: &str, mark: DecimalMark) -> Option<String> {
        if line.trim().is_empty() {
            self.numbers = Total::default();
            self.percentages = Total::default();
            self.previous = None;
            return None;
        }
        // A heading, comment or text shows nothing, but is not an empty line:
        // the block goes on.
        let text = match lex::strip(line) {
            Some(text) if !line.trim_start().starts_with('#') => text,
            _ => {
                self.previous = None;
                return None;
            }
        };
        let text = lex::unlabelled(&text);
        let (name, expression) = match text.split_once('=') {
            Some((left, right)) => match variable_name(left) {
                Some(name) => (Some(name), right),
                None => {
                    self.previous = None;
                    return None;
                }
            },
            None => (None, text),
        };
        let mut aggregate = false;
        let result = lex::lex(expression, &mut |word| self.lookup(word, &mut aggregate))
            .and_then(|tokens| parse::parse(&tokens))
            .and_then(|(value, notation)| Some((value, format(value, mark, notation)?)));
        let (value, shown) = result.unzip();
        if let Some(name) = name {
            self.variables.insert(name, value);
        }
        self.previous = value;
        // A line that uses `sum` or `average` is not counted again by them.
        if let Some(value) = value.filter(|_| !aggregate) {
            match value.kind {
                Kind::Number => self.numbers.add(value.number),
                Kind::Percent => self.percentages.add(value.number),
            }
        }
        shown
    }

    /// What a name stands for, as `lex::Lookup` says. Sets `aggregate` for
    /// `sum` and `average`.
    fn lookup(&self, name: &str, aggregate: &mut bool) -> Option<Option<Value>> {
        let average = match name {
            "prev" => return Some(self.previous),
            "sum" => false,
            "average" | "avg" => true,
            _ => match self.variables.get(name) {
                Some(&value) => return Some(value),
                None if name == "total" => false,
                None => return None,
            },
        };
        *aggregate = true;
        Some(self.total(average))
    }

    /// The sum or average of the block.
    fn total(&self, average: bool) -> Option<Value> {
        // Percentages count only in a block that has nothing else.
        let (total, kind) = if self.numbers.count > 0 {
            (self.numbers, Kind::Number)
        } else {
            (self.percentages, Kind::Percent)
        };
        if total.count == 0 {
            return None;
        }
        let mut number = total.sum?;
        if average {
            number = number.checked_div(Decimal::from(total.count))?;
        }
        Some(Value { number, kind })
    }
}

/// The name on the left of `=`, if a line may set it.
fn variable_name(left: &str) -> Option<String> {
    // Quoted text beside the name is ignored, as anywhere else.
    lex::name(left.replace('"', " ").trim())
        .filter(|name| !["prev", "sum", "average", "avg"].contains(&&**name))
}
