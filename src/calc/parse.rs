//! Recursive descent that computes as it goes. From loosest to tightest:
//! `as a % of/on/off`, then `+ -`, then `* / mod` and implicit multiplication,
//! then `of`, `on`, `off` and `of what is` (right to left), then a leading
//! sign, then `^` (right to left), then `%`, numbers and brackets.

use rust_decimal::{
    prelude::{FromPrimitive, ToPrimitive},
    Decimal,
};

use super::{
    lex::Token,
    value::{divide, multiply, Kind, Relation, Value},
};

/// How far brackets, signs and powers may nest, so that no line can overflow
/// the stack.
const MAX_DEPTH: u32 = 100;

pub(super) fn parse(tokens: &[Token]) -> Option<Value> {
    let mut parser = Parser {
        tokens,
        last: None,
        depth: 0,
    };
    let value = parser.expression()?;
    parser.tokens.is_empty().then_some(value)
}

struct Parser<'a> {
    /// The tokens still to read.
    tokens: &'a [Token],
    /// The token just read.
    last: Option<Token>,
    depth: u32,
}

impl Parser<'_> {
    fn peek(&self) -> Option<Token> {
        self.tokens.first().copied()
    }

    fn next(&mut self) -> Option<Token> {
        let (&first, rest) = self.tokens.split_first()?;
        self.tokens = rest;
        self.last = Some(first);
        Some(first)
    }

    /// Reads the next token only if it is this one.
    fn take(&mut self, token: Token) -> bool {
        let found = self.peek() == Some(token);
        if found {
            self.next();
        }
        found
    }

    fn relation(&mut self) -> Option<Relation> {
        let relation = match self.peek()? {
            Token::Of => Relation::Of,
            Token::On => Relation::On,
            Token::Off => Relation::Off,
            _ => return None,
        };
        self.next();
        Some(relation)
    }

    /// A whole line, or the inside of a pair of brackets.
    fn expression(&mut self) -> Option<Value> {
        let value = self.sum()?;
        if !self.take(Token::As) {
            return Some(value);
        }
        if !(self.take(Token::A) && self.take(Token::Percent)) {
            return None;
        }
        let relation = self.relation()?;
        value.as_percent(relation, self.sum()?)
    }

    fn sum(&mut self) -> Option<Value> {
        let mut total = self.product()?;
        loop {
            let operation = match self.peek() {
                Some(Token::Plus) => Value::add,
                Some(Token::Minus) => Value::subtract,
                _ => return Some(total),
            };
            self.next();
            total = operation(total, self.product()?)?;
        }
    }

    fn product(&mut self) -> Option<Value> {
        let mut total = self.term()?;
        loop {
            let operation = match self.peek() {
                Some(Token::Times) => Value::multiply,
                Some(Token::Divide) => Value::divide,
                Some(Token::Mod) => Value::remainder,
                // Implicit: `6 (3)` and `(2 + 1) 4`, but not `2 3`.
                Some(Token::Open) => Value::multiply,
                Some(Token::Number(_) | Token::Name(_)) if self.last == Some(Token::Close) => {
                    Value::multiply
                }
                _ => return Some(total),
            };
            let implicit = matches!(
                self.peek(),
                Some(Token::Open | Token::Number(_) | Token::Name(_))
            );
            if !implicit {
                self.next();
            }
            total = operation(total, self.term()?)?;
        }
    }

    /// `P of`, `P on`, `P off` and `P of what is`, any number of them in front
    /// of a value. A loop, not recursion: a line may hold any number.
    fn term(&mut self) -> Option<Value> {
        let mut pending = Vec::new();
        let mut value = self.signed()?;
        while let Some(relation) = self.relation() {
            let inverse = self.take(Token::What);
            if inverse && !self.take(Token::Is) {
                return None;
            }
            pending.push((value, relation, inverse));
            value = self.signed()?;
        }
        for (percent, relation, inverse) in pending.into_iter().rev() {
            value = if inverse {
                percent.base_of(relation, value)?
            } else {
                percent.apply(relation, value)?
            };
        }
        Some(value)
    }

    /// Every recursion goes through here, so this is where depth is bounded.
    fn signed(&mut self) -> Option<Value> {
        if self.depth >= MAX_DEPTH {
            return None;
        }
        self.depth = self.depth.saturating_add(1);
        let value = match self.peek() {
            Some(Token::Minus) => {
                self.next();
                self.signed()?.negate()
            }
            Some(Token::Plus) => {
                self.next();
                self.signed()
            }
            _ => self.power(),
        };
        self.depth = self.depth.saturating_sub(1);
        value
    }

    fn power(&mut self) -> Option<Value> {
        let mut base = match self.next()? {
            Token::Number(number) => Value::number(number),
            Token::Name(value) => value,
            Token::Open => {
                let inside = self.expression()?;
                (self.next()? == Token::Close).then_some(inside)?
            }
            _ => return None,
        };
        if self.take(Token::Percent) {
            base = base.into_percent()?;
        }
        if !self.take(Token::Power) {
            return Some(base);
        }
        let exponent = self.signed()?;
        // No powers of or to a percentage.
        match (base.kind, exponent.kind) {
            (Kind::Number, Kind::Number) => power(base.number, exponent.number).map(Value::number),
            _ => None,
        }
    }
}

/// Exact for whole exponents; fractional ones go through `f64`.
fn power(base: Decimal, exponent: Decimal) -> Option<Decimal> {
    if !exponent.fract().is_zero() {
        let result = Decimal::from_f64(base.to_f64()?.powf(exponent.to_f64()?))?;
        return (!result.is_zero() || base.is_zero()).then_some(result);
    }
    let mut left = exponent.abs().to_u128()?;
    let mut square = base;
    let mut invert = exponent.is_sign_negative();
    // Below 1, invert first: a tiny power keeps too few digits to invert.
    if invert && base.abs() < Decimal::ONE {
        square = divide(Decimal::ONE, base)?;
        invert = false;
    }
    let mut result = Decimal::ONE;
    while left > 0 {
        if left & 1 == 1 {
            result = multiply(result, square)?;
        }
        left >>= 1;
        if left > 0 {
            square = multiply(square, square)?;
        }
    }
    if invert {
        divide(Decimal::ONE, result)
    } else {
        Some(result)
    }
}
