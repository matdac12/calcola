# Changelog

All notable changes to calcola are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- calcola stays in the tray: its icon shows and hides it, and its menu has Open,
  Always on top (remembered) and Quit.
- `calcola.exe toggle` and `calcola.exe quit`.

### Changed

- Closing the window hides calcola instead of quitting.
- `install.ps1` also ends a calcola hidden in the tray.

## [0.1.0] - 2027-01-01

The first release.

### Added

- A window with your text on the left and each line's result on the right,
  updated as you type.
- Basic calculations with symbols or words, on exact decimals.
- Percentages, variables, the previous result, sum and average.
- Functions, constants, hex, binary and scientific formats, and the `k` and `M`
  scales.
- Labels, comments, headings and free text around calculations.
- Click a result to copy it, or press Ctrl+Shift+C.
- The sheet and the window's position are kept between runs.
- `install.ps1` installs, updates and removes calcola for the current user.
