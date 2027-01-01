//! Text to tokens. Anything unknown makes the whole line give nothing, except
//! quoted text, a `//` comment and words after the calculation.
//!
//! A word is either one of the calculator's own, read as its letters alone so
//! that `10x3` works, or a name, which may go on with digits and `_`. `x` and
//! `a` are both, and where they stand says which.

use std::{iter::Peekable, str::Chars};

use rust_decimal::{prelude::FromPrimitive, Decimal};

use super::{math::Function, Notation, Value};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Token {
    Number(Decimal),
    /// A name, already replaced by what it stands for.
    Name(Value),
    /// `pi` or `e`, unless a line above set the name.
    Constant(Value),
    Function(Function),
    /// `in hex` and the like, which end a line. Conversions to units and
    /// currencies belong here.
    Convert(Notation),
    Degree,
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
            let after_value = matches!(
                tokens.last(),
                Some(
                    Token::Number(_)
                        | Token::Name(_)
                        | Token::Constant(_)
                        | Token::Close
                        | Token::Percent
                        | Token::Degree
                )
            );
            // `x` and `a` are names where a value may stand, and the words
            // `times` and `a` after a value or, for `a`, after `as`.
            let named = !after_value && tokens.last() != Some(&Token::As);
            match word(&mut input, named)? {
                Word::Own(token) => token,
                Word::Name(name) => {
                    // `2k`, `3 million`: right after a number, even if a line
                    // above set the name.
                    if let (Some(Token::Number(number)), Some(scale)) =
                        (tokens.last_mut(), scale(&name, c))
                    {
                        *number = number.checked_mul(scale)?;
                        spaced = false;
                        continue;
                    }
                    if name == "in" && spaced && after_value {
                        if let Some((notation, rest)) = conversion(input.clone()) {
                            input = rest;
                            tokens.push(Token::Convert(notation));
                            continue;
                        }
                    }
                    let builtin = || (!after_value).then(|| builtin(&name)).flatten();
                    match lookup(&name) {
                        Some(value) => Token::Name(value?),
                        None => match builtin() {
                            Some(token) => token,
                            // Words to ignore, if a calculation comes before
                            // them and nothing but text from here on. `e basta`
                            // is not a calculation.
                            None if spaced
                                && tokens
                                    .iter()
                                    .any(|t| matches!(t, Token::Number(_) | Token::Name(_)))
                                && only_text(from_here, lookup) =>
                            {
                                break
                            }
                            None => return None,
                        },
                    }
                }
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
                '°' => Token::Degree,
                _ => return None,
            }
        };
        tokens.push(token);
        spaced = false;
    }
    Some(tokens)
}

/// A constant or a function.
fn builtin(name: &str) -> Option<Token> {
    let constant =
        |mantissa| Token::Constant(Value::number(Decimal::from_i128_with_scale(mantissa, 27)));
    Some(match name {
        "pi" | "π" => constant(3_141_592_653_589_793_238_462_643_383),
        "e" => constant(2_718_281_828_459_045_235_360_287_471),
        _ => Token::Function(Function::named(name)?),
    })
}

/// What a scale word multiplies by. `first` is its first letter as typed: `M`
/// is a million, `m` is kept for metres.
fn scale(name: &str, first: char) -> Option<Decimal> {
    Some(match name {
        "k" | "thousand" => Decimal::ONE_THOUSAND,
        "m" if first == 'M' => Decimal::from(1_000_000),
        "million" => Decimal::from(1_000_000),
        "billion" => Decimal::from(1_000_000_000),
        _ => return None,
    })
}

/// The `hex`, `binary` or `sci` after an `in`, if nothing but punctuation
/// follows it, and the input after that.
fn conversion(mut input: Input) -> Option<(Notation, Input)> {
    while input.next_if(|c| c.is_whitespace()).is_some() {}
    let notation = match next_word(&mut input).as_str() {
        "hex" => Notation::Hex,
        "binary" => Notation::Binary,
        "sci" => Notation::Scientific,
        _ => return None,
    };
    while input.next_if(|&c| is_punctuation(c)).is_some() {}
    input.peek().is_none().then_some((notation, input))
}

fn is_punctuation(c: char) -> bool {
    c.is_whitespace() || matches!(c, '"' | '.' | ',' | ';' | '!' | '?' | '\'' | '’')
}

/// Words that change what the number before them means, so that ignoring them
/// would show a wrong result.
const SCALES: &[&str] = &[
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
        if is_punctuation(c) {
            input.next();
        } else if is_letter(c) {
            let ignorable = match word(&mut input, false) {
                // "800 euro a testa".
                Some(Word::Own(token)) => token == Token::A,
                Some(Word::Name(name)) => {
                    name.chars().all(is_letter)
                        && !SCALES.contains(&name.as_str())
                        && scale(&name, c).is_none()
                        && name != "pi"
                        && name != "π"
                        && !(name == "in" && conversion(input.clone()).is_some())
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
    if let Some(token) = prefixed(input) {
        return token;
    }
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

/// `0x8F2`, `0b101`, `0o17`: `None` if the input starts with no such prefix
/// and digit, `Some(None)` if what follows is not a number of that base.
fn prefixed(input: &mut Input) -> Option<Option<Token>> {
    let mut ahead = input.clone();
    ahead.next_if_eq(&'0')?;
    let radix = match ahead.next()? {
        'x' | 'X' => 16,
        'b' | 'B' => 2,
        'o' | 'O' => 8,
        _ => return None,
    };
    ahead.peek()?.is_digit(radix).then_some(())?;
    let mut text = String::new();
    while let Some(c) = ahead.next_if(|&c| c.is_alphanumeric() || c == '_') {
        text.push(c);
    }
    *input = ahead;
    let number = u128::from_str_radix(&text, radix).ok();
    Some(number.and_then(Decimal::from_u128).map(Token::Number))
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
    match word(&mut input, true)? {
        Word::Name(name) => input.peek().is_none().then_some(name),
        Word::Own(_) => None,
    }
}

/// The next word. `named`: are `x` and `a`, with any digits, names here?
fn word(input: &mut Input, named: bool) -> Option<Word> {
    let mut letters = next_word(input);
    // `x_rate` is a name, not `x` and then `_rate`.
    let own = if input.peek() == Some(&'_') || (named && matches!(letters.as_str(), "x" | "a")) {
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
