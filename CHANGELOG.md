# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.0.0] - 2026-11-28

### Added
- Converted the repository into a multi-crate Rust Cargo workspace cleanly separating the shared pure-Rust engine (`calcy-core`), portable persistence (`calcy-common`), terminal application (`calcy-cli`), native Slint desktop GUI (`calcy-desktop`), and native Slint Android mobile crate (`calcy-android`).
- Extended `calcy-core` beyond IEEE-754 `f64` (`Standard`):
  - **Arbitrary-Precision Arithmetic** (`BigFloat` mode backed by `astro-float`, 1–200 decimal digits).
  - **Exact Rational Fractions** (`Rational` mode backed by `num-rational`, keeping `0.1 + 0.2 = 3/10` exact and rejecting non-exact irrationals cleanly).
  - **Complex Numbers** (`Complex` mode backed by `num-complex`, imaginary unit `i`, `complex(a, b)`, `re`, `im`, `conj`, `arg`, `modulus`, complex trig/log/exp/roots).
  - **Matrices & Vectors** (`[1, 2, 3]`, `[1, 2; 3, 4]`, arithmetic, `det`, `inv`, `transpose`, `trace`, Jacobi symmetric/2x2 `eig`, `dot`, `cross`, `norm`, `eye`, `zeros`, `ones`).
  - **Statistics & Probability** (`mean`, `median`, `mode`, `variance`, `pvariance`, `stddev`, `pstddev`, `percentile`, 5-number `summary`, `normal_pdf`, `normal_cdf`, `binomial_pmf`, `binomial_cdf`).
  - **Numerical Calculus & Solvers** (`diff`, `integrate`, `bisect`, `newton`, `solve`, `limit` with lexical variable scoping and bounded evaluation budgets).
  - Expanded physical unit conversions from 8 to **12 categories** (adding `Pressure`, `Energy`, `Power`, `Frequency`).
- Added Criterion benchmark suite in `crates/calcy-core/benches/engine_bench.rs` and cross-product consistency verification in `crates/calcy-desktop/tests/ecosystem_consistency.rs`.
- Added native Slint 1.19 desktop application (`crates/calcy-desktop`) featuring dark/light themes, scientific keypad, live exact/approx badges, 12-category unit converter, matrix studio, statistics calculator, searchable function reference, settings editor, and clickable history/variables inspector.
- Added native Slint Android application crate (`crates/calcy-android`) with `NativeActivity` entry point, touch-first mobile UI, Gradle build configuration, and `docs/ANDROID.md`.
- Kept `calcy` terminal REPL, Ratatui `--tui` dashboard (now with `F3` numeric mode cycler), `--numeric` CLI flag, `.calc` script execution, and SHA-256 verified `calcy update` self-updater.

### Changed
- Migrated all legacy single-crate source under `src/` and `tests/` into workspace crates; zero C runtime dependencies anywhere in the core engine or frontends.
