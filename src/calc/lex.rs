//! Text to tokens. Anything unknown makes the whole line give nothing, except
//! quoted text, a `//` comment and words after the calculation.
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

/// What a name stands for: `None` if nothing above knows it, `Some(None)` if it
/// is known but has no value.
pub(super) type Lookup<'a> = dyn FnMut(&str) -> Option<Option<Value>> + 'a;

/// The line without its `//` comment, each piece of quoted text cut down to a
/// single `"`. `None` if a quote is left open.
pub(super) fn strip(line: &str) -> Option<String> {
    let mut input = line.chars().peekable();
    let mut text = String::new();
    while let Some(c) = input.next() {
        match c {
            '"' => {
                input.find(|&c| c == '"')?;
            }
            '/' if input.peek() == Some(&'/') => break,
            _ => {}
        }
        text.push(c);
    }
    Some(text)
}

/// The line without its label, if it has one: `Rent: 800`. The colon follows
/// the label with no space, the label is more than a number or a sum, and
/// `12:30` is not a label.
pub(super) fn unlabelled(line: &str) -> &str {
    let Some((label, rest)) = line.split_once(':') else {
        return line;
    };
    // Emoji are from U+1F000 up; `−` and `÷` are far below.
    let named = label
        .chars()
        .any(|c| c == '"' || c >= '\u{1f000}' || is_letter(c));
    let time = label.ends_with(|c: char| c.is_ascii_digit())
        && rest.starts_with(|c: char| c.is_ascii_digit());
    if named && !time && !label.contains('=') && !label.ends_with(char::is_whitespace) {
        rest
    } else {
        line
    }
}

pub(super) fn lex(line: &str, lookup: &mut Lookup) -> Option<Vec<Token>> {
    let mut input = line.chars().peekable();
    let mut tokens = Vec::new();
    // Is there a space, or quoted text, just before?
    let mut spaced = false;
    while let Some(&c) = input.peek() {
        let token = if c.is_whitespace() || c == '"' {
            input.next();
            spaced = true;
            continue;
        } else if c.is_ascii_digit() || c == '.' || c == ',' {
            number(&mut input)?
        } else if is_letter(c) || c == '_' {
            let from_here = input.clone();
            match word(&mut input)? {
                Word::Own(token) => token,
                Word::Name(name) => match lookup(&name) {
                    Some(value) => Token::Name(value?),
                    // Words to ignore, if a calculation comes before them and
                    // nothing but text from here on. `5k` is not such a word.
                    None if spaced && !tokens.is_empty() && only_text(from_here, lookup) => break,
                    None => return None,
                },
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
        spaced = false;
    }
    Some(tokens)
}

/// Words that change what the number before them means, so that ignoring them
/// would show a wrong result.
const SCALES: &[&str] = &[
    "k",
    "thousand",
    "million",
    "billion",
    "mila",
    "milione",
    "milioni",
    "miliardo",
    "miliardi",
    "percent",
    "per cento",
    "percento",
    "cento",
    "mln",
    "mio",
    "mld",
    "mrd",
    "bn",
];

/// Is the rest of the line words and punctuation, with no number, operator or
/// bracket, and no name the calculator knows? If not, the words may well be
/// part of the calculation, and the line gives nothing.
fn only_text(mut input: Input, lookup: &mut Lookup) -> bool {
    while let Some(&c) = input.peek() {
        if c.is_whitespace() || matches!(c, '"' | '.' | ',' | ';' | '!' | '?' | '\'' | '’') {
            input.next();
        } else if is_letter(c) {
            let ignorable = match word(&mut input) {
                // "800 euro a testa".
                Some(Word::Own(token)) => token == Token::A,
                Some(Word::Name(name)) => {
                    name.chars().all(is_letter)
                        && !SCALES.contains(&name.as_str())
                        && lookup(&name).is_none()
                }
                None => false,
            };
            if !ignorable {
                return false;
            }
        } else {
            return false;
        }
    }
    true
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
