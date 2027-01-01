//! Text to tokens. Anything unknown makes the whole line give nothing.
//!
//! A word is either one of the calculator's own, read as its letters alone so
//! that `10x3` works, or a name, which may go on with digits and `_`.

use std::{iter::Peekable, str::Chars};

use rust_decimal::Decimal;

use super::Value;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Token {
    Number(Decimal),
    /// A name, already replaced by what it stands for.
    Name(Value),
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

pub(super) fn lex(line: &str, lookup: &mut dyn FnMut(&str) -> Option<Value>) -> Option<Vec<Token>> {
    let mut input = line.chars().peekable();
    let mut tokens = Vec::new();
    while let Some(&c) = input.peek() {
        let token = if c.is_whitespace() {
            input.next();
            continue;
        } else if c.is_ascii_digit() || c == '.' || c == ',' {
            number(&mut input)?
        } else if is_letter(c) || c == '_' {
            match word(&mut input)? {
                Word::Own(token) => token,
                Word::Name(name) => Token::Name(lookup(&name)?),
            }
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

enum Word {
    Own(Token),
    /// In lower case: names ignore it, like the calculator's own words.
    Name(String),
}

/// `text` as a name, if the whole of it is one.
pub(super) fn name(text: &str) -> Option<String> {
    let mut input = text.chars().peekable();
    if !input.peek().is_some_and(|&c| is_letter(c) || c == '_') {
        return None;
    }
    match word(&mut input)? {
        Word::Name(name) => input.peek().is_none().then_some(name),
        Word::Own(_) => None,
    }
}

fn word(input: &mut Input) -> Option<Word> {
    let mut letters = next_word(input);
    // `x_rate` is a name, not `x` and then `_rate`.
    let own = if input.peek() == Some(&'_') {
        ""
    } else {
        letters.as_str()
    };
    Some(Word::Own(match own {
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
        // Only ever part of `multiplied by` and `divide by`.
        "by" => return None,
        _ => {
            while let Some(c) = input.next_if(|&c| is_letter(c) || c.is_ascii_digit() || c == '_') {
                letters.extend(c.to_lowercase());
            }
            return Some(Word::Name(letters));
        }
    }))
}

/// `×` is not a letter, whatever Unicode says about it.
fn is_letter(c: char) -> bool {
    c.is_alphabetic() && c != '×'
}

/// The letters at the front of the input, in lower case.
fn next_word(input: &mut Input) -> String {
    let mut word = String::new();
    while let Some(c) = input.next_if(|&c| is_letter(c)) {
        word.extend(c.to_lowercase());
    }
    word
}
