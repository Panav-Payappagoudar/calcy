# Contributing to Calcy

Thank you for contributing to the **Calcy 2.0** multi-platform ecosystem!

## Architecture & Engineering Principles

1. **Zero external math/eval dependencies** — all lexing, parsing, AST representation, evaluation, complex math, matrix algebra, statistics, numerical calculus, and unit conversions live inside `crates/calcy-core` in pure Rust (zero C runtime dependencies).
2. **Strict engine/UI separation** — `crates/calcy-core` never depends on `clap`, `ratatui`, `rustyline`, `slint`, `ureq`, or OS UI libraries. Terminal, Desktop, and Android frontends consume `calcy-core` and `calcy-common`.
3. **Never panic on untrusted input** — enforce bounded recursion depth (`256`), bounded evaluation steps (`1,000,000`), domain checks, and clear diagnostics.
4. **Cross-platform consistency** — expressions must yield identical formatted results across CLI, Desktop, and Android (verified by `crates/calcy-desktop/tests/ecosystem_consistency.rs`).
5. **No suppressed warnings** — all commits must pass `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings`.

## Local Development Setup

Requirements:
- Rust stable toolchain (`>= 1.95` for `calcy-desktop` / `calcy-android` Slint 1.19; `>= 1.88` for `calcy-core` / `calcy-common` / `calcy-cli`) with `rustfmt` and `clippy`.
- On Linux: `libfontconfig1-dev`, `libfreetype-dev`, `libxkbcommon-dev`, `libx11-dev`, `libwayland-dev`, `libxcb-shape0-dev`, `libxcb-xfixes0-dev`, and `pkg-config` for desktop builds.

Before opening a pull request, run:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test --workspace --doc
```

To run micro-benchmarks on the core mathematical engine:

```bash
cargo bench -p calcy-core
```

## Workspace Structure

- `crates/calcy-core` — shared mathematical engine (`lexer`, `parser`, `ast`, `evaluator`, `numeric`, `complex`, `matrix`, `stats`, `calculus`, `functions`, `constants`, `units`, `format`, `errors`).
- `crates/calcy-common` — portable settings, `AppTheme`, bounded `HistoryLog`, and OS config/history paths.
- `crates/calcy-cli` — `calcy` binary: REPL, Ratatui TUI (`--tui`), one-shot CLI, piped stdin, `.calc` scripts, and `calcy update`.
- `crates/calcy-desktop` — native Slint desktop scientific calculator (`calcy-desktop`).
- `crates/calcy-android` — native Slint Android scientific calculator (`cdylib`) and Gradle Android packaging.

## Pull Requests

- Add regression tests in the appropriate crate (`crates/*/tests/`) when fixing bugs or adding mathematical functions/units.
- Update `CHANGELOG.md` and `README.md` (plus `docs/ANDROID.md` when touching Android builds) whenever public behavior changes.
