//! The functions. Roots, logs and trigonometry go through `f64`, kept to 15
//! digits so that its noise never shows; angles are in degrees.

use rust_decimal::{
    prelude::{FromPrimitive, ToPrimitive},
    Decimal,
    RoundingStrategy::{MidpointAwayFromZero, MidpointNearestEven},
};

use super::value::{Kind, Value};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Function {
    Sqrt,
    Cbrt,
    Root,
    Abs,
    Log,
    Ln,
    Fact,
    Round,
    Ceil,
    Floor,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
}

impl Function {
    pub(super) fn named(name: &str) -> Option<Function> {
        Some(match name {
            "sqrt" => Function::Sqrt,
            "cbrt" => Function::Cbrt,
            "root" => Function::Root,
            "abs" => Function::Abs,
            "log" => Function::Log,
            "ln" => Function::Ln,
            "fact" => Function::Fact,
            "round" => Function::Round,
            "ceil" => Function::Ceil,
            "floor" => Function::Floor,
            "sin" => Function::Sin,
            "cos" => Function::Cos,
            "tan" => Function::Tan,
            "asin" | "arcsin" => Function::Asin,
            "acos" | "arccos" => Function::Acos,
            "atan" | "arctan" => Function::Atan,
            _ => return None,
        })
    }

    /// May its argument be written `45°`?
    pub(super) fn takes_angle(self) -> bool {
        matches!(self, Function::Sin | Function::Cos | Function::Tan)
    }
}

/// A function of one argument. `root` has no meaning without its degree.
pub(super) fn apply(function: Function, value: Value) -> Option<Value> {
    let x = value.number;
    // These keep a percentage a percentage.
    let kept = match function {
        Function::Abs => Some(x.abs()),
        Function::Round => Some(x.round_dp_with_strategy(0, MidpointAwayFromZero)),
        // A third times three, in 28 digits, is 1 and not just below it.
        Function::Ceil => Some(x.round_dp(20).ceil()),
        Function::Floor => Some(x.round_dp(20).floor()),
        _ => None,
    };
    if let Some(number) = kept {
        return Some(Value { number, ..value });
    }
    if value.kind != Kind::Number {
        return None;
    }
    let number = match function {
        Function::Sqrt => nth_root(x, Decimal::TWO),
        Function::Cbrt => nth_root(x, Decimal::from(3)),
        Function::Log => approximate(positive(x)?.log10()),
        Function::Ln => approximate(positive(x)?.ln()),
        Function::Fact => factorial(x),
        Function::Sin | Function::Cos | Function::Tan => trigonometry(function, x),
        Function::Asin => approximate(x.to_f64()?.asin().to_degrees()),
        Function::Acos => approximate(x.to_f64()?.acos().to_degrees()),
        Function::Atan => approximate(x.to_f64()?.atan().to_degrees()),
        Function::Root | Function::Abs | Function::Round | Function::Ceil | Function::Floor => None,
    }?;
    Some(Value::number(number))
}

/// `log base (x)`.
pub(super) fn log(x: Value, base: Value) -> Option<Value> {
    if x.kind != Kind::Number || base.kind != Kind::Number || base.number == Decimal::ONE {
        return None;
    }
    approximate(positive(x.number)?.ln() / positive(base.number)?.ln()).map(Value::number)
}

/// `root degree (x)`.
pub(super) fn root(x: Value, degree: Value) -> Option<Value> {
    if x.kind != Kind::Number || degree.kind != Kind::Number {
        return None;
    }
    nth_root(x.number, degree.number).map(Value::number)
}

/// An `f64` result as a number: `None` if there is no such number, or it is too
/// large or too small to hold.
pub(super) fn approximate(result: f64) -> Option<Decimal> {
    let number = Decimal::from_f64(result)?
        .round_sf_with_strategy(15, MidpointNearestEven)?
        .normalize();
    (!number.is_zero() || result == 0.0).then_some(number)
}

fn positive(x: Decimal) -> Option<f64> {
    (x > Decimal::ZERO).then(|| x.to_f64()).flatten()
}

/// A negative number has only odd roots.
fn nth_root(x: Decimal, degree: Decimal) -> Option<Decimal> {
    if degree.is_zero() {
        return None;
    }
    let negative = x < Decimal::ZERO;
    let odd = degree.fract().is_zero() && !degree.checked_rem(Decimal::TWO)?.is_zero();
    if negative && !odd {
        return None;
    }
    let magnitude = x.abs().to_f64()?;
    let root = if degree == Decimal::TWO {
        magnitude.sqrt()
    } else if degree == Decimal::from(3) {
        magnitude.cbrt()
    } else {
        magnitude.powf(degree.to_f64()?.recip())
    };
    approximate(if negative { -root } else { root })
}

/// Stops at the first product too large to hold, so any argument is quick.
fn factorial(x: Decimal) -> Option<Decimal> {
    if !x.fract().is_zero() || x < Decimal::ZERO {
        return None;
    }
    let mut result = Decimal::ONE;
    for factor in 2..=x.to_u128()? {
        result = result.checked_mul(Decimal::from_u128(factor)?)?;
    }
    Some(result)
}

/// The angle is reduced exactly, and the zeros and the poles are exact.
fn trigonometry(function: Function, degrees: Decimal) -> Option<Decimal> {
    let turn = degrees.checked_rem(Decimal::from(360))?;
    let half = turn.checked_rem(Decimal::from(180))?.abs();
    let quarter = half == Decimal::from(90);
    let radians = turn.to_f64()?.to_radians();
    match function {
        Function::Sin if half.is_zero() => Some(Decimal::ZERO),
        Function::Sin => approximate(radians.sin()),
        Function::Cos if quarter => Some(Decimal::ZERO),
        Function::Cos => approximate(radians.cos()),
        _ if quarter => None,
        _ if half.is_zero() => Some(Decimal::ZERO),
        _ => approximate(radians.tan()),
    }
}
