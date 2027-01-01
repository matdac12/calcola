//! The kinds of value and the arithmetic between them. `None` is a calculation
//! with no meaning or no such number.

use rust_decimal::Decimal;

/// What a calculation gives. Units and currencies belong here, as more kinds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Value {
    pub(super) number: Decimal,
    pub(super) kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Number,
    /// `number` is the figure shown: 8 for 8%.
    Percent,
}

/// `20% of 10`, `20% on 10`, `20% off 10`.
#[derive(Clone, Copy)]
pub(super) enum Relation {
    Of,
    On,
    Off,
}

use Kind::{Number, Percent};

impl Value {
    pub(super) fn number(number: Decimal) -> Value {
        Value {
            number,
            kind: Number,
        }
    }

    fn percent(number: Decimal) -> Value {
        Value {
            number,
            kind: Percent,
        }
    }

    /// `number%`. There is no percentage of a percentage sign: `8%%`.
    pub(super) fn into_percent(self) -> Option<Value> {
        (self.kind == Number).then(|| Value::percent(self.number))
    }

    /// What a percentage multiplies by: 0.08 for 8%.
    fn fraction(self) -> Option<Decimal> {
        match self.kind {
            Percent => divide(self.number, Decimal::ONE_HUNDRED),
            Number => None,
        }
    }

    /// What `self` (a percentage) multiplies the base by in each relation.
    fn factor(self, relation: Relation) -> Option<Decimal> {
        let fraction = self.fraction()?;
        match relation {
            Relation::Of => Some(fraction),
            Relation::On => Decimal::ONE.checked_add(fraction),
            Relation::Off => Decimal::ONE.checked_sub(fraction),
        }
    }

    /// `self of base`, `self on base`, `self off base`: the base's kind.
    pub(super) fn apply(self, relation: Relation, base: Value) -> Option<Value> {
        Some(Value {
            number: multiply(base.number, self.factor(relation)?)?,
            kind: base.kind,
        })
    }

    /// `self of what is result`: the base that `apply` turns into `result`.
    pub(super) fn base_of(self, relation: Relation, result: Value) -> Option<Value> {
        Some(Value {
            number: divide(result.number, self.factor(relation)?)?,
            kind: result.kind,
        })
    }

    /// `self as a % of base`, `on` or `off`: the percentage that gives `self`.
    pub(super) fn as_percent(self, relation: Relation, base: Value) -> Option<Value> {
        if self.kind != base.kind {
            return None;
        }
        let part = match relation {
            Relation::Of => self.number,
            Relation::On => self.number.checked_sub(base.number)?,
            Relation::Off => base.number.checked_sub(self.number)?,
        };
        let ratio = divide(part, base.number)?;
        Some(Value::percent(multiply(ratio, Decimal::ONE_HUNDRED)?))
    }

    /// `100 + 10%` is 10% on 100; `5% + 3%` is 8%; `5% + 3` is nothing.
    pub(super) fn add(self, other: Value) -> Option<Value> {
        match (self.kind, other.kind) {
            (Number, Percent) => other.apply(Relation::On, self),
            (Percent, Number) => None,
            _ => Some(Value {
                number: self.number.checked_add(other.number)?,
                ..self
            }),
        }
    }

    pub(super) fn subtract(self, other: Value) -> Option<Value> {
        match (self.kind, other.kind) {
            (Number, Percent) => other.apply(Relation::Off, self),
            (Percent, Number) => None,
            _ => Some(Value {
                number: self.number.checked_sub(other.number)?,
                ..self
            }),
        }
    }

    /// With a percentage on either side this is "of": `25% * 1500` and
    /// `1500 * 25%` are a number, `10% * 20%` a percentage.
    pub(super) fn multiply(self, other: Value) -> Option<Value> {
        match (self.kind, other.kind) {
            (Percent, _) => self.apply(Relation::Of, other),
            (Number, Percent) => other.apply(Relation::Of, self),
            (Number, Number) => multiply(self.number, other.number).map(Value::number),
        }
    }

    pub(super) fn divide(self, other: Value) -> Option<Value> {
        match (self.kind, other.kind) {
            (Number, Percent) => divide(self.number, other.fraction()?).map(Value::number),
            (Percent, Number) => divide(self.number, other.number).map(Value::percent),
            _ => divide(self.number, other.number).map(Value::number),
        }
    }

    pub(super) fn remainder(self, other: Value) -> Option<Value> {
        match (self.kind, other.kind) {
            (Number, Number) => self.number.checked_rem(other.number).map(Value::number),
            _ => None,
        }
    }

    pub(super) fn negate(self) -> Option<Value> {
        Some(Value {
            number: Decimal::ZERO.checked_sub(self.number)?,
            ..self
        })
    }
}

/// A result too small to hold comes out of `rust_decimal` as 0: give nothing
/// instead.
pub(super) fn multiply(a: Decimal, b: Decimal) -> Option<Decimal> {
    let product = a.checked_mul(b)?;
    (!product.is_zero() || a.is_zero() || b.is_zero()).then_some(product)
}

pub(super) fn divide(a: Decimal, b: Decimal) -> Option<Decimal> {
    let quotient = a.checked_div(b)?;
    (!quotient.is_zero() || a.is_zero()).then_some(quotient)
}
