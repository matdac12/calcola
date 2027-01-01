# calcola

A calculator that works like a notepad, for Windows. You type lines of plain
text, and the result of each line appears on its right as you type:

```
# Holiday for two
flights = 2 * 180                  360
hotel = 95 * 4 // four nights      380
food: 40 * 5 euro a day            200
sum                                940
10% on prev                        1034
prev / 2                           517
```

It is very small and light: one exe, written in Rust on plain Win32.
Inspired by [Numi](https://numi.app).

## Install

### From a release

1. Download `calcola-<version>-windows-x64.zip` from the
   [Releases](https://github.com/matdac12/calcola/releases) page and unzip it.
2. In the unzipped folder, run:

   ```
   powershell -ExecutionPolicy Bypass -File install.ps1
   ```

### From source

You need [rustup](https://rustup.rs) and the Visual Studio C++ build tools.

```
git clone https://github.com/matdac12/calcola
cd calcola
powershell -ExecutionPolicy Bypass -File scripts\install.ps1
```

### What the script does

It copies calcola to `%LOCALAPPDATA%\Programs\calcola` and adds it to the
Start menu, for you only, with no admin rights. It does not start calcola with
Windows.

- **Update:** run the script of the newer version.
- **Uninstall:** add `-Uninstall` to the command. Your sheet stays in
  `%APPDATA%\calcola`.

A running calcola is ended first, also when it is hidden in the tray, so that it
saves your text.

The release is not signed, so Windows SmartScreen may warn you the first time
you start it. `SHA256SUMS.txt` on the Releases page lets you check the download.

## Using it

Type on the left; each line's result appears on the same row, on the right.
Lines do not wrap. Undo and input methods work as in any Windows text box, the
mouse wheel scrolls (there is no scroll bar), and results use the decimal mark
of your regional settings.

Closing the window hides calcola in the notification area (tray); quit from the
menu of its icon there. A click on the icon shows or hides calcola, and the menu
has Open, Always on top and Quit.

Two commands work with a shortcut or a script:

- `calcola.exe toggle` shows calcola, or hides it if it is the window in use. It
  starts calcola if it is not running.
- `calcola.exe quit` saves and ends it. The exit code is 1 if it did not go.

Click a result to copy it, or press Ctrl+Shift+C to copy the current line's.
What is copied is exactly what is shown.

The sheet and the window's position come back at the next start. Changes are
saved within a couple of seconds, in `%APPDATA%\calcola`; the footer says "Not
saved" if that fails, and the window then does not hide. A damaged `sheet.txt` is kept as `sheet.damaged-1.txt`
(then 2, and so on). Starting calcola while it is running shows its window.

## What you can type

Each line with a calculation shows its result; a line that is empty, unfinished
or not understood shows nothing. Labels, comments and some text are allowed, see
below.

- `+ - * / ^`, brackets and negative numbers. `×` and `x` multiply, as in `10x3`.
- Words: `plus`, `and`, `with`; `minus`, `subtract`, `without`; `times`,
  `multiplied by`, `mul`; `divide`, `divide by`; `mod`.
- Multiplication can be left out next to a bracket: `6 (3)` is 18.
- `^` goes first and reads right to left, so `-2^2` is -4. Then `* / mod`, then
  `+ -`. An implicit multiplication counts like `*`: `6 / 2(3)` is 9.
- A comma or a dot is always the decimal mark: `1,000` is one, not a thousand.
- A single space separates thousands when 1 to 3 digits are followed by groups
  of exactly 3: `5 300`. Otherwise two numbers in a row give nothing.
- Results have at most 2 decimals, halves rounded away from zero, and no
  thousands separator. A result too small for that keeps 2 significant digits.
- Numbers are exact decimals of up to 28 digits; fractional powers such as
  `2^0.5`, roots, logs and trigonometry are good to 15. Too large, too small or impossible gives nothing, and
  so do more than 100 nested brackets, signs or powers.

### Functions and constants

| Input | Result | |
|---|---|---|
| `sqrt 16` | 4 | `cbrt` too |
| `root 3 (8)` | 2 | the 3rd root of 8 |
| `abs -5` | 5 | |
| `log 100` | 2 | base 10; `ln` is the natural one |
| `log 2 (8)` | 3 | base 2 |
| `fact 5` | 120 | up to 27 |
| `round 2.5` | 3 | `ceil` and `floor` too |
| `sin 30` | 0.5 | degrees; `sin 45°` too; `cos`, `tan` |
| `asin 0.5` | 30 | `acos`, `atan`, or `arcsin` and so on |
| `2 * pi` | 6.28 | `pi`, `π` and `e` |

- A function takes what follows it, or a bracket: `sqrt 16 + 9` is 13,
  `sqrt (16 + 9)` is 5. A power after a bracket is of the result, as in
  `fact (3)^2`; without one it is of the argument, as in `sqrt 16^2`.
- After a number, a function name is a word like any other: `3 round tables` is
  3 and `10 e lode` is 10. `2 pi` gives nothing: write `2 * pi`. At the start
  of a line it is a function: `Floor 3` is 3; write `Floor: 3` for a label.
- A variable named `e`, `pi`, `log`, `round` and so on replaces the constant or
  function from its line down. A label of that name is only a label.

### Number formats and scales

| Input | Result | |
|---|---|---|
| `0x8F2` | 2290 | `0b101` and `0o17` too |
| `255 in hex` | 0xFF | |
| `0x8F2 in binary` | 0b100011110010 | |
| `1234 in sci` | 1.23e3 | |
| `2k` | 2000 | `thousand` too |
| `3M` | 3000000 | `million` too; `m` is not a million |
| `2 billion` | 2000000000 | |

- `in hex`, `in binary` and `in sci` end the line and apply to the whole of it.
  They change only what is shown: `prev` and `sum` use the number.
- Hex and binary are for whole numbers, and none of the three takes a
  percentage.
- A scale goes right after a number. `mila`, `mln`, `bn`, `percent` and the
  like are not supported: the line gives nothing.

### Variables, previous result, sum and average

Lines are read from the top: each can use what the lines above it gave.

| Input | Result | |
|---|---|---|
| `price = 20` | 20 | sets a variable, for the lines below |
| `price + 10` | 30 | |
| `prev * 2` | 60 | `prev` is the result of the line just above |
| `sum` | 110 | of the lines above, up to an empty one |
| `average` | 36.67 | `avg` too |

- A name starts with a letter or `_` and goes on with letters, digits and `_`.
  Upper and lower case are the same. Setting a name again replaces it from that
  line down.
- A name can't be `plus`, `and`, `with`, `minus`, `subtract`, `without`,
  `times`, `mul`, `multiplied`, `divide`, `mod`, `of`, `on`, `off`, `what`,
  `is`, `as` or `by`, which make up calculations and phrases, or `prev`, `sum`,
  `average`, `avg`. Nor one of those words, up to `by`, followed by digits: `mod3` is
  `mod 3`.
- `x` and `a` are names where a value may stand, `x2` and `a1` too. After a
  value, `x` multiplies: with `x = 9`, `3 x 4` is 12, `x x x` is 81, and `2 x`
  gives nothing. `a` after a value is only the word, so `800 euro a testa`
  stays 800.
- A variable holds any value: after `fee = 8%`, `200 + fee` is 216.
- A line that uses an unknown name, or one whose line shows nothing, shows
  nothing too.
- `prev` is nothing when the line just above shows nothing, empty or not.
- `total` is the same as `sum`, until a line such as `total = sum` sets a
  variable of that name: from there down `total` is the variable.
- `sum` and `average` read every result since the last empty line, variable
  lines included. Lines that use `sum`, `total` (as the sum) or `average` are
  left out, so nothing counts twice. Lines without a result don't end the block.
- Percentage lines are left out of `sum` and `average`, unless the block has
  only percentages: `5%` and `10%` add up to 15 %.

### Labels, comments, headings and text

| Input | Result | |
|---|---|---|
| `Rent: 800` | 800 | a label is ignored, and the line counts in `sum` |
| `800 euro al mese` | 800 | words after the calculation are ignored |
| `800 "2 months" + 1` | 801 | so is `"text"`, wherever it is |
| `2 + 3 // later` | 5 | `//` starts a comment |
| `# Expenses` | | a heading |

- A label is the text before the first `:`, with no space before the colon. It
  needs a letter, an emoji or quoted text, so `12:30` and `10 + 5 : 3` give
  nothing. Before `price = 20` a label is only a label: the variable is set.
- Comments, headings and text lines don't end the block for `sum`; only an empty
  line does. `prev` is nothing just after them.

When in doubt a line shows nothing rather than a number that may be wrong.
Words are ignored only after a complete calculation, with a space before them,
and only if nothing but words and `. , ; ! ? '` follows:

- `Room 12`, `Spent 20` and a misspelt `prcie + 10` give nothing: words before
  or inside a calculation are never ignored. Use a label or quotes.
- `3 apples and 4 pears`, `5 km + 300 m` and `10 euro times two` give nothing:
  no numbers or operator words (`plus`, `and`, `with`, `of`, `on`, …) after
  ignored words. `a` is allowed: `800 euro a testa`.
- `2 3` and `5 "x" 300` give nothing: two numbers side by side.
- A variable, `prev`, `sum` or `average` is never an ignored word.
- `5 mln`, `20 percent` and `10km` give nothing.
- A misspelt name after a number is taken for a word: `10 prcie` is 10.

### Percentages

`8%` is a value of its own kind and shows as `8 %`.

| Input | Result | |
|---|---|---|
| `20% of 10` | 2 | a share of 10 |
| `20% on 10` | 12 | 10 plus 20% |
| `6% off 40` | 37.6 | 40 less 6% |
| `50 as a % of 100` | 50 % | |
| `70 as a % on 20` | 250 % | how much 70 is above 20 |
| `20 as a % off 70` | 71.43 % | how much 20 is below 70 |
| `20% of what is 30` | 150 | |
| `5% on what is 6` | 5.71 | |
| `5% off what is 6` | 6.32 | |
| `107.20 + 20%` | 128.64 | |
| `10 - 40%` | 6 | |
| `1500 * 25%` | 375 | `25% * 1500` too |

- After a number, `+ 10%` and `- 10%` are a share of everything to their left,
  one step at a time: `100 + 10% - 10%` is 99.
- Between percentages, `+ -` add the figures: `5% + 3%` is 8 %. A percentage
  followed by `+` or `-` and a plain number gives nothing.
- `of`, `on` and `off` keep the kind of what follows: `10% of 20%` is 2 %,
  `10% on 20%` is 22 %. `10% * 20%` is 2 % too.
- `50% / 2` is 25 %, `10% / 5%` is 2, `10 / 50%` is 20.
- `of`, `on`, `off` and `of what is` go before `* /` and read right to left:
  `20% of 10 + 5` is 7. Use brackets for `20% of (10 + 5)`.
- `as a %` takes the whole calculation on each side: `20 + 30 as a % of 100` is
  50 %. Both sides must be numbers, or both percentages.
- `mod` and `^` give nothing with a percentage.

## Build

```
cargo build --release
```

The exe is `target\release\calcola.exe`. The toolchain version is pinned in
`rust-toolchain.toml`. The rules for changing the code are in
[AGENTS.md](AGENTS.md).

## Licence

[MIT](LICENSE). The code built into the exe from others is listed in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
