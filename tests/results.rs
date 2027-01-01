//! What each line shows: the product's contract, one input -> result table.

use calcola::{evaluate, DecimalMark};

/// `""` means the line shows nothing.
const RESULTS: &[(&str, &str)] = &[
    // Labels: the text before a colon.
    ("Rent: 800", "800"),
    ("Rent:800", "800"),
    ("Day 2: 50 + 5", "55"),
    ("Affitto città: 1 200", "1 200"),
    ("Casa 🏠: 800", "800"),
    ("🏠: 800", "800"),
    ("\"Rent\": 800", "800"),
    ("Rent:", ""),
    ("12:30", ""),
    ("Meeting 12:30", ""),
    ("10 + 5 : 3", ""),
    ("800: 5", ""),
    ("Home: Rent: 800", ""),
    // Comments, headings and quoted text.
    ("// note 5", ""),
    ("# Heading 5", ""),
    ("  # Spese: 5", ""),
    ("2 + 3 // più tardi 🙂", "5"),
    ("2 + 3//4", "5"),
    ("800 \"affitto di città 🏠\"", "800"),
    ("800 \"2 months // x: =\" + 1", "801"),
    ("\"solo testo\"", ""),
    ("5 \"x\" 300", ""),
    ("5\"x\"300", ""),
    ("5 \"open", ""),
    // Words after a calculation are ignored.
    ("800 euro", "800"),
    ("800 euro al mese.", "800"),
    ("800 euro all'anno!", "800"),
    ("800 euro a testa", "800"),
    ("3 apples", "3"),
    ("10 - 4 più IVA", "6"),
    ("20% discount", "20 %"),
    // Anywhere else, or when in doubt, they are not.
    ("Room 12", ""),
    ("Spent 20 + 5", ""),
    ("3 apples and 4 pears", ""),
    ("3 apples + 4", ""),
    ("5 apples 3", ""),
    ("5 km + 300 m", ""),
    ("10 euro times two", ""),
    ("3 apples and pears", ""),
    ("10 + apples", ""),
    ("apples and 4", ""),
    ("6 apples (3)", ""),
    ("800 euro 🙂", ""),
    ("10km", ""),
    ("5 mln", ""),
    ("5 Mld", ""),
    ("5 bn", ""),
    ("10 − 5: 3", ""),
    ("10 ÷ 2: 3", ""),
    ("20 percent", ""),
    ("20 per cento", ""),
    // Roots; brackets are optional for one argument.
    ("sqrt 16", "4"),
    ("sqrt(16)", "4"),
    ("SQRT 2", "1.41"),
    ("sqrt 0.01", "0.1"),
    ("sqrt 16 + 9", "13"),
    ("sqrt (16 + 9)", "5"),
    ("sqrt 16^2", "16"),
    ("sqrt (16)^2", "16"),
    ("sqrt sqrt 16", "2"),
    ("-sqrt 4", "-2"),
    ("2 ^ sqrt 4", "4"),
    ("sqrt 16 euro", "4"),
    ("cbrt 27", "3"),
    ("cbrt -8", "-2"),
    ("root 2 (8)", "2.83"),
    ("root 3 (8)", "2"),
    ("root 3 (-27)", "-3"),
    // Other functions.
    ("abs -5", "5"),
    ("abs (2 - 9)", "7"),
    ("abs -5%", "5 %"),
    ("log 1000", "3"),
    ("log (100)", "2"),
    ("log 2 (8)", "3"),
    ("log 2 (10)", "3.32"),
    ("ln 1", "0"),
    ("ln e", "1"),
    ("ln (e^2)", "2"),
    ("fact 5", "120"),
    ("fact 0", "1"),
    ("fact (3)^2", "36"),
    ("fact 27", "10 888 869 450 418 352 160 768 000 000"),
    ("round 2.5", "3"),
    ("round -2.5", "-3"),
    ("round 2.4 + 1", "3"),
    ("ceil 2.1", "3"),
    ("floor -2.1", "-3"),
    ("floor (1 / 3 * 3)", "1"),
    ("floor (32 ^ 0.2)", "2"),
    // Trigonometry, in degrees.
    ("sin 30", "0.5"),
    ("sin 45°", "0.71"),
    ("sin (15 + 15)°", "0.5"),
    ("sin (45°)", "0.71"),
    ("cos 60", "0.5"),
    ("tan 45", "1"),
    ("sin 180", "0"),
    ("cos 90", "0"),
    ("tan 180", "0"),
    ("sin 390", "0.5"),
    ("floor (sin 30 * 2)", "1"),
    ("asin 0.5", "30"),
    ("arccos 0.5", "60"),
    ("atan 1", "45"),
    // Constants.
    ("pi", "3.14"),
    ("π * 2", "6.28"),
    ("e", "2.72"),
    ("2 * pi", "6.28"),
    // Hex, binary and octal, in and out.
    ("0x8F2", "2 290"),
    ("0XfF + 1", "256"),
    ("0b101", "5"),
    ("0o17", "15"),
    ("0x8F2 in binary", "0b100011110010"),
    ("255 in hex", "0xFF"),
    ("-255 IN HEX", "-0xFF"),
    ("0 in binary", "0b0"),
    ("1 + 2 * 3 in binary // seven", "0b111"),
    ("0.1 * 30 in hex", "0x3"),
    ("1234 in sci", "1.23e3"),
    ("0.000123 in sci", "1.23e-4"),
    ("-5 in sci", "-5e0"),
    ("9.999 in sci", "1e1"),
    ("0 in sci", "0e0"),
    ("800 euro in cash", "800"),
    // Scales.
    ("2k", "2 000"),
    ("5 k", "5 000"),
    ("1,5K", "1 500"),
    ("3M", "3 000 000"),
    ("5 million", "5 000 000"),
    ("5 thousand euro", "5 000"),
    ("2 billion", "2 000 000 000"),
    ("2k + 10%", "2 200"),
    ("5 m", "5"),
    // Nothing: words that are not a calculation.
    ("sqrt", ""),
    ("e basta", ""),
    ("- e poi", ""),
    ("pi greco", ""),
    ("2 pi", ""),
    ("2e", ""),
    ("800 euro e basta", "800"),
    ("10 e lode", "10"),
    ("3 round tables", "3"),
    ("800 euro log", "800"),
    ("log of the day", ""),
    ("5 sqrt 4", ""),
    ("800 euro k", ""),
    ("800 euro M", ""),
    ("800 euro in hex", ""),
    ("5 in hex + 1", ""),
    ("(5 in hex)", ""),
    ("45°", ""),
    // Nothing: no such number.
    ("sqrt -1", ""),
    ("root 0 (8)", ""),
    ("root 2 (-8)", ""),
    ("root 2 8", ""),
    ("log 0", ""),
    ("ln -1", ""),
    ("log 1 (10)", ""),
    ("fact 1000000", ""),
    ("fact 28", ""),
    ("fact -1", ""),
    ("fact 2.5", ""),
    ("tan 90", ""),
    ("tan -270", ""),
    ("asin 2", ""),
    ("sqrt 8%", ""),
    ("1.5 in hex", ""),
    ("5% in sci", ""),
    ("0b12", ""),
    ("0xFFFFFFFFFFFFFFFFFFFFFFFFF", ""),
    ("79228162514264337593543950335k", ""),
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
    // Percentages: a kind of value of their own.
    ("8%", "8 %"),
    ("8 %", "8 %"),
    ("-8%", "-8 %"),
    ("(2 + 3)%", "5 %"),
    ("1500%", "1 500 %"),
    // Numi's documented forms.
    ("10 - 40%", "6"),
    ("107.20 + 20%", "128.64"),
    ("20% of 10", "2"),
    ("20% on 10", "12"),
    ("6% off 40", "37.6"),
    ("50 as a % of 100", "50 %"),
    ("70 as a % on 20", "250 %"),
    ("20 as a % off 70", "71.43 %"),
    ("20% of what is 30", "150"),
    ("5% on what is 6", "5.71"),
    ("5% off what is 6", "6.32"),
    ("1500 * 25%", "375"),
    ("25% * 1500", "375"),
    ("20% OF What Is 30", "150"),
    // Adding and taking away: after a number, a share of that number.
    ("100 + 10% - 10%", "99"),
    ("100 plus 10%", "110"),
    ("100 + -10%", "90"),
    ("10 + 5 + 20%", "18"),
    ("100 + 2 * 5%", "100.1"),
    ("5% + 3%", "8 %"),
    ("5% - 8%", "-3 %"),
    ("5% + 3", ""),
    // Multiplying and dividing.
    ("10% * 20%", "2 %"),
    ("50% / 2", "25 %"),
    ("10% / 5%", "2"),
    ("10 / 50%", "20"),
    ("25%(8)", "2"),
    ("(50%) 4", "2"),
    // of, on and off keep the kind of what follows, and read right to left.
    ("10% of 20%", "2 %"),
    ("10% on 20%", "22 %"),
    ("10% off 20%", "18 %"),
    ("10% off 20% off 100", "72"),
    ("10% of what is 5%", "50 %"),
    ("20% of 10 + 5", "7"),
    ("5 + 20% of 10", "7"),
    ("2 * 50% of 10", "10"),
    ("20% of (10 + 5)", "3"),
    ("(5% + 3%) of 200", "16"),
    ("(20% of 10) + 1", "3"),
    ("1 + 20% of what is 30", "151"),
    ("-10% of 100", "-10"),
    // as a %: takes the whole calculation on each side.
    ("20 + 30 as a % of 40 + 60", "50 %"),
    ("(50 as a % of 100) + 10%", "60 %"),
    ("200 + (50 as a % of 100)", "300"),
    ("5% as a % of 10%", "50 %"),
    // Nothing: incomplete.
    ("%", ""),
    ("20% of", ""),
    ("of 10", ""),
    ("20% of what", ""),
    ("20% of what is", ""),
    ("20% what is 30", ""),
    ("50 as", ""),
    ("50 as a", ""),
    ("50 as a %", ""),
    ("50 as a % of", ""),
    ("50 as % of 100", ""),
    // Nothing: no meaning.
    ("20 of 10", ""),
    ("8%%", ""),
    ("8% 2", ""),
    ("8% ^ 2", ""),
    ("2 ^ 8%", ""),
    ("8% mod 3", ""),
    ("8 mod 3%", ""),
    ("50% as a % of 100", ""),
    // Nothing: division by zero.
    ("10 / 0%", ""),
    ("50 as a % of 0", ""),
    ("50 as a % on 0", ""),
    ("50 as a % off 0", ""),
    ("0% of what is 30", ""),
    ("-100% on what is 6", ""),
    ("100% off what is 6", ""),
];

/// Whole sheets: one result per line, separated by `|`.
const SHEETS: &[(&str, &str)] = &[
    // Labels count in sum; a label before an assignment is only a label.
    ("Rent: 800\nFood: 200 euro\nTotal: sum", "800|200|1 000"),
    ("Home: rent = 800\nrent * 2", "800|1 600"),
    // Comments and headings don't end the block.
    (
        "# Spese\n10\n// note\n\"testo\"\nSpese:\n20\nsum",
        "|10||||20|30",
    ),
    ("prev - 5% discount", ""),
    ("200\nprev - 5% discount", "200|190"),
    ("price = 20 euro\nprice \"each\" * 2", "20|40"),
    ("rent \"monthly\" = 800\nrent", "800|800"),
    // A misspelt name never quietly drops out.
    ("price = 20\nprcie + 10\n10 + prcie", "20||"),
    // A known name is not a word to ignore, with or without a value.
    ("price = 20\n10 price\n10 euro price", "20||"),
    ("n = oops\n10 n\n10 sum\n10 prev", "|||"),
    // Variables, from the line that sets them downwards.
    ("price = 20\nprice + 10", "20|30"),
    ("price + 10\nprice = 20\nprice", "|20|20"),
    ("Price=20\nPRICE * 2", "20|40"),
    ("costo_2 = 3\ncittà = 4\ncosto_2 * città", "3|4|12"),
    ("_n = 2\n_n ^ _n\n(1 + 1) _n\n_n (3)\n2 _n", "2|4|4|6|"),
    ("n = 2\nn = n + 1\nn", "2|3|3"),
    ("fee = 8%\n200 + fee\nfee of 50\nfee", "8 %|216|4|8 %"),
    ("rate = 8\n200 + rate%", "8|216"),
    ("third = 1 / 3\nthird * 3", "0.33|1"),
    // Blank or unknown: nothing, and no older value is left behind.
    ("y = z + 1\ny * 2", "|"),
    ("n = 2\nn = oops\nn", "2||"),
    ("n =\nn", "|"),
    // Names that are not allowed.
    ("2x = 5\nplus = 5\nby = 5\nis = 5\nand = 5", "||||"),
    ("sum = 5\navg = 5\naverage = 5\nprev = 5", "|||"),
    ("my price = 5\n= 5\nn == 5\nn = 5 = 5", "|||"),
    // `x` and `a` are names where a value may stand.
    ("x=9\nx+10", "9|19"),
    ("a=9\na+10", "9|19"),
    ("x2 = 5\na1 = 3\nX2 + a1", "5|3|8"),
    (
        "x = 9\n3 x 4\n10x3\n6 x (3)\nx * 2\n2 * x\nx x x\nx x 3",
        "9|12|30|18|18|18|81|27",
    ),
    ("x = 9\n2 x\nx x\nx 3\n800 euro x", "9||||"),
    ("x2 = 5\n10x2\n10 x x2\nx2x3", "5|20|50|"),
    (
        "a = 9\n50 as a % of 100\na as a % of 100\n800 euro a testa\n800 a testa",
        "9|50 %|9 %|800|",
    ),
    ("x + 1\na\n5 + a", "||"),
    ("10x3\n8plus2plus1", "30|11"),
    // prev: the line just above.
    ("prev", ""),
    ("5\nprev * 2\nprev + 1", "5|10|11"),
    ("5\n\nprev", "5||"),
    ("5\nsum = 3\nprev", "5||"),
    ("x_rate = 5\nof_total = x_rate\nof_total", "5|5|5"),
    ("5\nhello\nprev", "5||"),
    ("8%\n100 + prev", "8 %|108"),
    // sum and average: the lines above, up to an empty one.
    ("1\n2\n6\nsum\ntotal\naverage\navg", "1|2|6|9|9|3|3"),
    ("100\n  \n1\nTitle\n2\nSum", "100||1||2|3"),
    ("1\n2\nsum * 10\n3\nsum", "1|2|30|3|6"),
    ("10\nhalf = sum\n20\naverage", "10|10|20|15"),
    ("sum\n1\n\naverage", "|1||"),
    // Percentage lines are left out, unless there is nothing else.
    ("fee = 8%\n100\n200\nsum\naverage", "8 %|100|200|300|150"),
    ("5%\n10%\nsum\naverage", "5 %|10 %|15 %|7.5 %"),
    (
        "79228162514264337593543950335\n1\nsum",
        "79 228 162 514 264 337 593 543 950 335|1|",
    ),
    // A variable or label of the same name wins over a constant or function.
    ("e = 5\ne * 2\npi = 3\npi", "5|10|3|3"),
    ("log = 5\nlog * 2\nround = log\nround 2", "5|10|5|"),
    ("k = 5\nk * 2\n2k", "5|10|2 000"),
    ("Round 2: 50\nlog: 5\ne: 1", "50|5|1"),
    // A conversion changes what is shown, not the value.
    ("255 in hex\nprev + 1\nsum", "0xFF|256|511"),
    ("1.5 in hex\nprev", "|"),
    // total is the sum until a line sets a variable of that name.
    ("1\n2\ntotal = sum\ntotal * 2\nsum", "1|2|3|6|9"),
    ("total = 50\n1\ntotal\nsum", "50|1|50|101"),
    ("1\ntotal = oops\ntotal", "1||"),
];

#[test]
fn every_sheet_gives_its_results() {
    let wrong: Vec<String> = SHEETS
        .iter()
        .filter_map(|&(input, expected)| {
            let got: Vec<String> = evaluate(input, DecimalMark::Dot)
                .into_iter()
                .map(Option::unwrap_or_default)
                .collect();
            let got = got.join("|");
            (got != expected).then(|| format!("{input:?}: expected {expected:?}, got {got:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn a_long_sheet_full_of_sums_stays_instant() {
    let sheet = "n = 1\nn + prev\nsum\naverage\n".repeat(5_000);
    let start = std::time::Instant::now();
    assert_eq!(evaluate(&sheet, DecimalMark::Dot).len(), 20_001);
    assert!(start.elapsed().as_secs() < 2);
}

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
        format!("1{}", "%".repeat(deep)),
        format!("{}1", "1% of ".repeat(deep)),
        format!("{}1", "1% of what is ".repeat(deep)),
        format!("1{} 2", " a".repeat(deep)),
        "\"".repeat(deep.saturating_add(1)),
        format!("{}1", "sqrt ".repeat(deep)),
        format!("{}1", "log 2 (".repeat(deep)),
        format!("1{} 2", " in hex".repeat(deep)),
    ] {
        assert_eq!(shown(&line, DecimalMark::Dot), "");
    }
    let long = format!("1{}", " + 1".repeat(deep));
    assert_eq!(shown(&long, DecimalMark::Dot), "100 001");
}
