//! Text to tokens. Anything unknown makes the whole line give nothing.

use std::{iter::Peekable, str::Chars};

use rust_decimal::Decimal;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Token {
    Number(Decimal),
    Plus,
    Minus,
    Times,
    Divide,
    Mod,
    Power,
    Open,
    Close,
    Percent,
    Of,
    On,
    Off,
    What,
    Is,
    As,
    A,
}

type Input<'a> = Peekable<Chars<'a>>;

pub(super) fn lex(line: &str) -> Option<Vec<Token>> {
    let mut input = line.chars().peekable();
    let mut tokens = Vec::new();
    while let Some(&c) = input.peek() {
        let token = if c.is_whitespace() {
            input.next();
            continue;
        } else if c.is_ascii_digit() || c == '.' || c == ',' {
            number(&mut input)?
        } else if c.is_alphabetic() && c != '×' {
            word(&mut input)?
        } else {
            input.next();
            match c {
                '+' => Token::Plus,
                '-' => Token::Minus,
                '*' | '×' => Token::Times,
                '/' => Token::Divide,
                '^' => Token::Power,
                '(' => Token::Open,
                ')' => Token::Close,
                '%' => Token::Percent,
                _ => return None,
            }
        };
        tokens.push(token);
    }
    Some(tokens)
}

/// A dot or a comma is always the decimal mark. A single space separates
/// thousands when 1 to 3 digits are followed by groups of exactly 3.
fn number(input: &mut Input) -> Option<Token> {
    let mut text = String::new();
    digits(input, &mut text);
    if (1..=3).contains(&text.len()) {
        while thousands_follow(input.clone()) {
            input.next();
            digits(input, &mut text);
        }
    }
    if input.next_if(|&c| c == '.' || c == ',').is_some() {
        text.push('.');
        if !input.peek()?.is_ascii_digit() {
            return None;
        }
        digits(input, &mut text);
    }
    // Fails on more digits than a Decimal holds, instead of rounding them.
    Decimal::from_str_exact(&text).ok().map(Token::Number)
}

fn digits(input: &mut Input, text: &mut String) {
    while let Some(c) = input.next_if(char::is_ascii_digit) {
        text.push(c);
    }
}

/// Is the input a space and then exactly three digits?
fn thousands_follow(mut input: Input) -> bool {
    matches!(input.next(), Some(' ' | '\u{a0}' | '\u{202f}'))
        && (0..3).all(|_| input.next().is_some_and(|c| c.is_ascii_digit()))
        && !input.next().is_some_and(|c| c.is_ascii_digit())
}

fn word(input: &mut Input) -> Option<Token> {
    Some(match next_word(input).as_str() {
        "plus" | "and" | "with" => Token::Plus,
        "minus" | "subtract" | "without" => Token::Minus,
        "x" | "times" | "mul" => Token::Times,
        "multiplied" => {
            while input.next_if(|c| c.is_whitespace()).is_some() {}
            (next_word(input) == "by").then_some(Token::Times)?
        }
        "divide" => {
            // "by" is optional.
            let mut ahead = input.clone();
            while ahead.next_if(|c| c.is_whitespace()).is_some() {}
            if next_word(&mut ahead) == "by" {
                *input = ahead;
            }
            Token::Divide
        }
        "mod" => Token::Mod,
        "of" => Token::Of,
        "on" => Token::On,
        "off" => Token::Off,
        "what" => Token::What,
        "is" => Token::Is,
        "as" => Token::As,
        "a" => Token::A,
        _ => return None,
    })
}

/// The letters at the front of the input, in lower case.
fn next_word(input: &mut Input) -> String {
    let mut word = String::new();
    while let Some(c) = input.next_if(|&c| c.is_alphabetic() && c != '×') {
        word.extend(c.to_lowercase());
    }
    word
}
