//! Recursive descent that computes as it goes. From loosest to tightest:
//! `as a % of/on/off`, then `+ -`, then `* / mod` and implicit multiplication,
//! then `of`, `on`, `off` and `of what is` (right to left), then a leading
//! sign, then `^` (right to left), then `%`, numbers, brackets and functions.
//! `in hex` and the like apply to the whole line.

use rust_decimal::{prelude::ToPrimitive, Decimal};

use super::{
    lex::Token,
    math::{self, Function},
    value::{divide, multiply, Kind, Relation, Value},
    Notation,
};

/// How far brackets, signs and powers may nest, so that no line can overflow
/// the stack.
const MAX_DEPTH: u32 = 100;

pub(super) fn parse(tokens: &[Token]) -> Option<(Value, Notation)> {
    let mut parser = Parser {
        tokens,
        last: None,
        depth: 0,
    };
    let value = parser.expression()?;
    let notation = match parser.peek() {
        Some(Token::Convert(notation)) => {
            parser.next();
            notation
        }
        _ => Notation::Plain,
    };
    parser.tokens.is_empty().then_some((value, notation))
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
            Token::Name(value) | Token::Constant(value) => value,
            Token::Open => self.closed(false)?,
            Token::Function(function) => self.call(function)?,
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

    /// The inside of a pair of brackets, the opening one already read.
    /// An angle may have its `°` inside: `sin (45°)`.
    fn closed(&mut self, angle: bool) -> Option<Value> {
        let inside = self.expression()?;
        if angle {
            self.take(Token::Degree);
        }
        (self.next()? == Token::Close).then_some(inside)
    }

    /// A function's argument. A bracket is all of it, so that in `fact (3)^2`
    /// the power is of the result; without one, `sqrt 16^2` is of 256.
    fn argument(&mut self, angle: bool) -> Option<Value> {
        if self.take(Token::Open) {
            self.closed(angle)
        } else {
            self.signed()
        }
    }

    /// `log 2 (10)` and `root 2 (8)` have two arguments, the second in brackets.
    fn call(&mut self, function: Function) -> Option<Value> {
        let first = self.argument(function.takes_angle())?;
        match function {
            Function::Log if self.peek() == Some(Token::Open) => {
                self.next();
                math::log(self.closed(false)?, first)
            }
            Function::Root => {
                self.take(Token::Open).then_some(())?;
                math::root(self.closed(false)?, first)
            }
            _ => {
                if function.takes_angle() {
                    self.take(Token::Degree);
                }
                math::apply(function, first)
            }
        }
    }
}

/// Exact for whole exponents; fractional ones go through `f64`.
fn power(base: Decimal, exponent: Decimal) -> Option<Decimal> {
    if !exponent.fract().is_zero() {
        return math::approximate(base.to_f64()?.powf(exponent.to_f64()?));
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
