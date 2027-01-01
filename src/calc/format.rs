//! A value to the text shown and copied.

use rust_decimal::{prelude::ToPrimitive, Decimal, RoundingStrategy::MidpointAwayFromZero};

use super::{value::Kind, Value};
use crate::DecimalMark;

/// How a line asks for its result to be written.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Notation {
    Plain,
    Hex,
    Binary,
    Scientific,
}

/// The text shown, or `None` if the value can't be written that way: only whole
/// numbers have hex and binary, and a percentage has neither those nor `sci`.
pub(super) fn format(value: Value, mark: DecimalMark, notation: Notation) -> Option<String> {
    if notation == Notation::Plain {
        let mut text = decimal(value.number, mark);
        if value.kind == Kind::Percent {
            text.push_str(" %");
        }
        return Some(text);
    }
    if value.kind != Kind::Number {
        return None;
    }
    if notation == Notation::Scientific {
        return scientific(value.number, mark);
    }
    // 0.1 * 30 is whole; a third times three, in 28 digits, is too.
    let number = value.number.round_dp(20);
    if !number.fract().is_zero() {
        return None;
    }
    let sign = if number < Decimal::ZERO { "-" } else { "" };
    let magnitude = number.abs().to_u128()?;
    Some(if notation == Notation::Hex {
        format!("{sign}0x{magnitude:X}")
    } else {
        format!("{sign}0b{magnitude:b}")
    })
}

/// `1.23e3`: one digit before the decimal mark, at most 2 after it.
fn scientific(number: Decimal, mark: DecimalMark) -> Option<String> {
    let mut mantissa = number;
    let mut exponent = 0_i32;
    while mantissa.abs() >= Decimal::TEN {
        mantissa = mantissa.checked_div(Decimal::TEN)?;
        exponent = exponent.checked_add(1)?;
    }
    while !mantissa.is_zero() && mantissa.abs() < Decimal::ONE {
        mantissa = mantissa.checked_mul(Decimal::TEN)?;
        exponent = exponent.checked_sub(1)?;
    }
    mantissa = mantissa.round_dp_with_strategy(2, MidpointAwayFromZero);
    if mantissa.abs() >= Decimal::TEN {
        mantissa = mantissa.checked_div(Decimal::TEN)?;
        exponent = exponent.checked_add(1)?;
    }
    Some(format!("{}e{exponent}", decimal(mantissa, mark)))
}

/// At most 2 decimals, or 2 significant digits for a number too small for
/// that.
fn decimal(number: Decimal, mark: DecimalMark) -> String {
    let mut rounded = number.round_dp_with_strategy(2, MidpointAwayFromZero);
    if rounded.is_zero() {
        rounded = number
            .round_sf_with_strategy(2, MidpointAwayFromZero)
            .unwrap_or(number);
    }
    if rounded.is_zero() {
        rounded = Decimal::ZERO; // never "-0"
    }
    let text = rounded.normalize().to_string();
    match mark {
        DecimalMark::Dot => text,
        DecimalMark::Comma => text.replace('.', ","),
    }
}
