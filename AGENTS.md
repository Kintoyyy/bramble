# Bramble, for AI coding assistants

An on-screen touch keyboard with a trackpad for Windows 11 on ARM64. Rust, Direct2D, no UI framework.
`README.md` describes every feature; its section "Where things are in the code" says what each file does.

## Build and test

- Target: `aarch64-pc-windows-gnullvm`, linked with llvm-mingw (its `bin` folder on `PATH`).
- `cargo build --release` makes `target\release\bramble.exe`.
- `cargo test --lib --bins` runs the unit tests. They need no screen.
- `cargo run --example snapshot -- <folder>` draws every page to PNG files. Look at them after changing anything visible.
- `cargo run --example e2e -- <bramble.exe> <folder>` drives the real keyboard. It takes over the screen for a few minutes, so ask first.

## Rules

- Controls follow Google's Material Design 3.
- No network code. Nothing typed in terminals, remote sessions, code editors or password boxes may be corrected or stored.
- A new setting goes into `SPECS` in `src/settings.rs`, a new action bar button into `TOOLS` in `src/layout.rs`.
- After changing keys, themes or the action bar, run `cargo run --example website -- docs/data.js`.
- `docs/` is the website, published by GitHub Pages as it is. It has no build step. Keep `docs/google*.html`: it proves to Google Search Console who owns the site.
