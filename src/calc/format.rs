//! A value to the text shown and copied.

use rust_decimal::{Decimal, RoundingStrategy::MidpointAwayFromZero};

use super::{value::Kind, Value};
use crate::DecimalMark;

/// At most 2 decimals, or 2 significant digits for a number too small for
/// that, with a space between thousands.
pub(crate) fn format(value: Value, mark: DecimalMark) -> String {
    let number = value.number;
    let mut rounded = number.round_dp_with_strategy(2, MidpointAwayFromZero);
    if rounded.is_zero() {
        rounded = number
            .round_sf_with_strategy(2, MidpointAwayFromZero)
            .unwrap_or(number);
    }
    if rounded.is_zero() {
        rounded = Decimal::ZERO; // never "-0"
    }
    let plain = rounded.normalize().to_string();
    let (sign, unsigned) = match plain.strip_prefix('-') {
        Some(unsigned) => ("-", unsigned),
        None => ("", plain.as_str()),
    };
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));

    let mut text = String::from(sign);
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && whole.len().saturating_sub(i) % 3 == 0 {
            text.push(' ');
        }
        text.push(digit);
    }
    if !fraction.is_empty() {
        text.push(match mark {
            DecimalMark::Dot => '.',
            DecimalMark::Comma => ',',
        });
        text.push_str(fraction);
    }
    if value.kind == Kind::Percent {
        text.push_str(" %");
    }
    text
}
