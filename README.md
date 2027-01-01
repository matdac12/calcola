# calcola

A very light notepad calculator for Windows: type lines of plain text, see the
results on the right. Inspired by [Numi](https://numi.app), written in Rust on
plain Win32.

Work in progress: so far the calculator only adds, and the window only shows one
calculated line in its title.

## Build

On Windows, with [rustup](https://rustup.rs) and the Visual Studio C++ build
tools:

```
cargo build --release
```

The toolchain version is pinned in `rust-toolchain.toml`.

## Licence

[MIT](LICENSE)
