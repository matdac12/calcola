# calcola

A very light notepad calculator for Windows: type lines of plain text, see the
results on the right. Inspired by [Numi](https://numi.app), written in Rust on
plain Win32.

## The window

Type on the left; each line's result appears on the same row, on the right.
Lines do not wrap. Undo and input methods work as in any Windows text box, the
mouse wheel scrolls (there is no scroll bar), and results use the decimal mark
of your regional settings. Closing the window quits. Nothing is saved yet.

## Calculator

Each line with a calculation shows its result; a line that is empty, unfinished
or not understood shows nothing.

- `+ - * / ^`, brackets and negative numbers. `×` and `x` multiply, as in `10x3`.
- Words: `plus`, `and`, `with`; `minus`, `subtract`, `without`; `times`,
  `multiplied by`, `mul`; `divide`, `divide by`; `mod`.
- Multiplication can be left out next to a bracket: `6 (3)` is 18.
- `^` goes first and reads right to left, so `-2^2` is -4. Then `* / mod`, then
  `+ -`. An implicit multiplication counts like `*`: `6 / 2(3)` is 9.
- A comma or a dot is always the decimal mark: `1,000` is one, not a thousand.
- A single space separates thousands when 1 to 3 digits are followed by groups
  of exactly 3: `5 300`. Otherwise two numbers in a row give nothing.
- Results have at most 2 decimals, halves rounded away from zero, and a space
  between thousands. A result too small for that keeps 2 significant digits.
- Numbers are exact decimals of up to 28 digits; fractional powers such as
  `2^0.5` are approximate. Too large, too small or impossible gives nothing, and
  so do more than 100 nested brackets, signs or powers.

## Build

On Windows, with [rustup](https://rustup.rs) and the Visual Studio C++ build
tools:

```
cargo build --release
```

The toolchain version is pinned in `rust-toolchain.toml`.

## Licence

[MIT](LICENSE)
