# AGENTS.md

Rules for anyone (human or agent) changing this repo.

- **Goal:** the smallest exe, memory use and start-up. Every dependency must
  justify its weight.
- **Pure Rust on plain Win32.** No web view, no UI framework.
- **Two halves.** The calculator (`src/lib.rs`, `tests/`) has no Windows code.
  The window (`src/main.rs`, `src/window/`, `build.rs`, `calcola.manifest`)
  uses it only through `evaluate` and `DecimalMark`.
- **Window logic that does not need Windows** goes in modules without
  `cfg(windows)`, so it can be tested anywhere.
- **The calculator never panics on user text** (the release build aborts on
  panic): use `checked_*` arithmetic and bound any recursion.
- **Borrowed code** must be MIT or similarly permissive, and gets an entry in
  `THIRD_PARTY_NOTICES.md`. Numi's licence forbids reverse engineering: work
  from its public docs and our own tests.

- **The icon** is drawn in `assets/calcola.svg` and `assets/calcola-small.svg`
  (16 to 24 px); after editing them, rebuild `assets/calcola.ico` with
  `pwsh -File scripts/make-icon.ps1` (needs PowerShell 7 and Chrome or Edge).

## Checks

On Windows, before every commit (CI runs the same):

```
cargo fmt --check
cargo build --release
cargo clippy --all-targets -- -D warnings
cargo test
powershell -ExecutionPolicy Bypass -File scripts\install.tests.ps1
pwsh -File scripts\install.tests.ps1
```

On Linux the exe cannot be linked, so the window is only type-checked and linted:

```
cargo fmt --check
cargo test
cargo clippy --lib --tests -- -D warnings
cargo clippy --all-targets --target x86_64-pc-windows-msvc -- -D warnings
```

## Releasing

1. Set `version` in `Cargo.toml` (and `Cargo.lock`).
2. Move the `Unreleased` notes in `CHANGELOG.md` under
   `## [x.y.z] - YYYY-MM-DD`.
3. Commit on `main`, then `git tag vx.y.z` and push `main` and the tag.

`.github/workflows/release.yml` checks that the three agree, runs the CI checks
and publishes the exe, a zip and `SHA256SUMS.txt`.
