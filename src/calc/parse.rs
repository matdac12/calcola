//! Recursive descent that computes as it goes. From loosest to tightest:
//! `+ -`, then `* / mod` and implicit multiplication, then a leading sign,
//! then `^` (right to left), then numbers and brackets.

use rust_decimal::{
    prelude::{FromPrimitive, ToPrimitive},
    Decimal,
};

use super::lex::Token;

/// How far brackets, signs and powers may nest, so that no line can overflow
/// the stack.
const MAX_DEPTH: u32 = 100;

pub(super) fn parse(tokens: &[Token]) -> Option<Decimal> {
    let mut parser = Parser {
        tokens,
        last: None,
        depth: 0,
    };
    let value = parser.sum()?;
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

    fn sum(&mut self) -> Option<Decimal> {
        let mut total = self.product()?;
        loop {
            let operation = match self.peek() {
                Some(Token::Plus) => Decimal::checked_add,
                Some(Token::Minus) => Decimal::checked_sub,
                _ => return Some(total),
            };
            self.next();
            total = operation(total, self.product()?)?;
        }
    }

    fn product(&mut self) -> Option<Decimal> {
        let mut total = self.signed()?;
        loop {
            let operation = match self.peek() {
                Some(Token::Times) => multiply,
                Some(Token::Divide) => divide,
                Some(Token::Mod) => Decimal::checked_rem,
                // Implicit: `6 (3)` and `(2 + 1) 4`, but not `2 3`.
                Some(Token::Open) => multiply,
                Some(Token::Number(_)) if self.last == Some(Token::Close) => multiply,
                _ => return Some(total),
            };
            if !matches!(self.peek(), Some(Token::Open | Token::Number(_))) {
                self.next();
            }
            total = operation(total, self.signed()?)?;
        }
    }

    /// Every recursion goes through here, so this is where depth is bounded.
    fn signed(&mut self) -> Option<Decimal> {
        if self.depth >= MAX_DEPTH {
            return None;
        }
        self.depth = self.depth.saturating_add(1);
        let value = match self.peek() {
            Some(Token::Minus) => {
                self.next();
                Decimal::ZERO.checked_sub(self.signed()?)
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

    fn power(&mut self) -> Option<Decimal> {
        let base = match self.next()? {
            Token::Number(number) => number,
            Token::Open => {
                let inside = self.sum()?;
                (self.next()? == Token::Close).then_some(inside)?
            }
            _ => return None,
        };
        if self.peek() != Some(Token::Power) {
            return Some(base);
        }
        self.next();
        power(base, self.signed()?)
    }
}

/// A result too small to hold comes out of `rust_decimal` as 0: give nothing
/// instead.
fn multiply(a: Decimal, b: Decimal) -> Option<Decimal> {
    let product = a.checked_mul(b)?;
    (!product.is_zero() || a.is_zero() || b.is_zero()).then_some(product)
}

fn divide(a: Decimal, b: Decimal) -> Option<Decimal> {
    let quotient = a.checked_div(b)?;
    (!quotient.is_zero() || a.is_zero()).then_some(quotient)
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
