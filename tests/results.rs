//! What each line shows: the product's contract, one input -> result table.

use calcola::{evaluate, DecimalMark};

/// `""` means the line shows nothing.
const RESULTS: &[(&str, &str)] = &[
    // Operators, brackets, negative numbers.
    ("2 + 3", "5"),
    ("10 - 4", "6"),
    ("6 * 7", "42"),
    ("20 / 8", "2.5"),
    ("2 ^ 10", "1 024"),
    ("10 × 3", "30"),
    ("10x3", "30"),
    ("10 X 3", "30"),
    ("(2 + 3) * 4", "20"),
    ("-5 + 2", "-3"),
    ("4 * -2", "-8"),
    ("- -3", "3"),
    ("+3", "3"),
    ("42", "42"),
    // Implicit multiplication.
    ("6 (3)", "18"),
    ("6(3)", "18"),
    ("(2)(3)", "6"),
    ("(2 + 1) 4", "12"),
    ("2(3)^2", "18"),
    // Words.
    ("8 plus 2", "10"),
    ("8 and 2", "10"),
    ("8 with 2", "10"),
    ("8 minus 2", "6"),
    ("8 subtract 2", "6"),
    ("8 without 2", "6"),
    ("8 times 2", "16"),
    ("8 multiplied by 2", "16"),
    ("8 mul 2", "16"),
    ("8 divide 2", "4"),
    ("8 divide by 2", "4"),
    ("8 mod 3", "2"),
    ("8 Plus 2", "10"),
    ("8plus2", "10"),
    // Precedence.
    ("2 + 3 * 4", "14"),
    ("2 * 3 ^ 2", "18"),
    ("2 ^ 3 ^ 2", "512"),
    ("-2 ^ 2", "-4"),
    ("(-2) ^ 2", "4"),
    ("2 ^ -1", "0.5"),
    ("10 - 2 - 3", "5"),
    ("1 + 7 mod 4", "4"),
    // Powers.
    ("9 ^ 0.5", "3"),
    ("5 ^ 0", "1"),
    ("0.3 ^ -40", "822 526 333 996 995 908 128.21"),
    ("10 ^ -2", "0.01"),
    ("1 ^ 1000000000000000000", "1"),
    // Exact decimals, at most two shown.
    ("0.1 + 0.2", "0.3"),
    ("1.50 + 1", "2.5"),
    ("1 / 3", "0.33"),
    ("2 / 3", "0.67"),
    ("1 / 3 * 3", "1"),
    ("2.345 + 0", "2.35"),
    ("-2.345", "-2.35"),
    ("1.999", "2"),
    // Very small results keep two significant digits.
    ("1 / 1000", "0.001"),
    ("-0.0012345", "-0.0012"),
    ("1 / 300000", "0.0000033"),
    ("0 * -1", "0"),
    ("-0", "0"),
    // Decimal marks and thousands.
    ("1,5 + 1.5", "3"),
    (".5 + ,5", "1"),
    ("1,000", "1"),
    ("5 300", "5 300"),
    ("5 300 + 1 000 000", "1 005 300"),
    ("5\u{a0}300,5", "5 300.5"),
    ("5\u{202f}300", "5 300"),
    ("-1234567", "-1 234 567"),
    // Nothing: empty, incomplete, nonsense.
    ("", ""),
    ("   ", ""),
    ("8 times", ""),
    ("8 +", ""),
    ("* 8", ""),
    ("(2 + 3", ""),
    ("2 + 3)", ""),
    ("()", ""),
    ("hello", ""),
    ("Here is how it works", ""),
    ("8 multiplied 2", ""),
    ("2 3", ""),
    ("5 30", ""),
    ("1234 567", ""),
    ("1 234 5678", ""),
    ("5  300", ""),
    ("1.000,5", ""),
    ("1.2.3", ""),
    ("5.", ""),
    ("2 + é", ""),
    ("🙂", ""),
    // Nothing: no such number.
    ("1 / 0", ""),
    ("1 mod 0", ""),
    ("0 ^ -1", ""),
    ("(-8) ^ 0.5", ""),
    ("10 ^ 100", ""),
    ("2 ^ 1000000000000000000", ""),
    ("10 ^ 99.5", ""),
    ("79228162514264337593543950335 + 1", ""),
    ("99999999999999999999999999999999", ""),
    // Too small to hold: nothing rather than a wrong 0.
    ("0.1 ^ 40", ""),
    ("10 ^ -40", ""),
    ("0.000000000000001 * 0.000000000000001", ""),
    ("0.000000000000001 / 1000000000000000", ""),
];

fn shown(line: &str, mark: DecimalMark) -> String {
    let mut results = evaluate(line, mark);
    assert_eq!(results.len(), 1, "{line:?}");
    results.pop().flatten().unwrap_or_default()
}

#[test]
fn every_line_gives_its_result() {
    let wrong: Vec<String> = RESULTS
        .iter()
        .filter_map(|&(input, expected)| {
            let got = shown(input, DecimalMark::Dot);
            (got != expected).then(|| format!("{input:?}: expected {expected:?}, got {got:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    assert_eq!(shown("10000 / 3", DecimalMark::Comma), "3 333,33");
}

#[test]
fn huge_and_deep_lines_give_no_result_without_crashing() {
    let deep = 100_000;
    for line in [
        "(".repeat(deep),
        format!("{}1{}", "(".repeat(deep), ")".repeat(deep)),
        format!("{}1", "-".repeat(deep)),
        format!("1{}", "^1".repeat(deep)),
        "9".repeat(deep),
    ] {
        assert_eq!(shown(&line, DecimalMark::Dot), "");
    }
    let long = format!("1{}", " + 1".repeat(deep));
    assert_eq!(shown(&long, DecimalMark::Dot), "100 001");
}
