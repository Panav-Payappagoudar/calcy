# Contributing to Calcy

Thank you for considering contributing to **Calcy**!

## Engineering Principles

1. **No external expression evaluation engines** — the lexer, Pratt parser, AST, and evaluator in `src/engine/` are core to the project and maintained in-house.
2. **Engine/UI decoupling** — keep `src/engine/` independent of CLI flags, `rustyline`, `ratatui`, and filesystem configuration so `calcy` remains reusable as a library.
3. **Correctness and diagnostics** — never panic on untrusted user input, validate recursion/input bounds, and surface actionable errors with source spans where possible.
4. **Cross-platform portability** — avoid Unix-only or Windows-only assumptions in core modules; use standard portable Rust APIs (`dirs`, `crossterm`, `std::path::Path`).
5. **No suppressed warnings** — code must pass `cargo fmt --all -- --check` and `cargo clippy --all-targets -- -D warnings`.

## Local Development Setup

Requirements:
- Rust stable toolchain (`>= 1.88`) with `rustfmt` and `clippy`

Clone and verify:

```bash
git clone https://github.com/Panav-Payappagoudar/calcy.git
cd calcy
cargo test --all-targets
cargo test --doc
```

Before opening a pull request, run:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo test --doc
```

## Adding Features or Bug Fixes

- **Bug fixes**: Always add a regression test in `tests/` reproducing the bug before fixing it.
- **Mathematical functions**: Register metadata in `src/engine/functions.rs`, verify domain/overflow checks, and add unit tests covering valid inputs, `RAD`/`DEG` behavior (if trigonometric), and domain errors.
- **Unit conversions**: Define explicit conversion factors in `src/units/conversion.rs`, avoid silently guessing ambiguous abbreviations, and add round-trip tests.
- **Pull requests**: Keep commits focused, reference related issues, and update `README.md` or `CHANGELOG.md` when behavior or CLI flags change.
