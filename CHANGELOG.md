# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.0.0] - 2026-11-28

### Added
- Complete Rust rewrite (`calcy` library + CLI binary) replacing the initial Calcy 1.0 C design.
- Custom mathematical expression engine in `src/engine/`:
  - Span-tracked lexer supporting integers, floats, scientific notation, digit separators, and `0x`/`0b`/`0o` integer literals.
  - Bounded-depth Pratt recursive-descent parser with operator precedence, right-associative exponentiation (`^`), unary `+`/`-` below `^`, postfix `!`, function calls, variable assignments, and unambiguous implicit multiplication.
  - AST evaluator with `NumericBackend` abstraction (`F64Backend` IEEE-754 implementation), division-by-zero detection, domain validation, and overflow detection.
  - 37 scientific functions (`sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `deg`, `rad`, `sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `atanh`, `ln`, `log10`, `log2`, `log`, `exp`, `pow`, `sqrt`, `cbrt`, `hypot`, `abs`, `sign`, `floor`, `ceil`, `round`, `trunc`, `min`, `max`, `factorial`, `ncr`, `npr`, `gcd`, `lcm`).
  - Constants (`pi`, `e`, `tau`, `phi`, `inf`, `nan`), session variables, `ans` tracking, and `RAD`/`DEG` angle modes with exact quadrant reduction in degree mode.
- Interactive `rustyline` REPL with persistent history, tab completion, history hinting, bracket highlighting, trailing-`\` multiline continuation, and built-in commands (`help`, `history`, `clear`, `reset`, `vars`, `unset`, `constants`, `functions`, `mode`, `precision`, `format`, `units`, `base`, `config`, `theme`, `tui`, `version`, `quit`, `exit`).
- Number formatting engine (`auto`, `fixed`, `scientific`) with configurable precision (`1..=17`), trailing-zero trimming, and `-0` normalization.
- Explicit unit conversion subsystem across 8 categories (Length, Weight, Temperature, Time, Speed, Area, Volume, Data Storage) with ambiguity guards (`ton`, `b`).
- Cross-platform TOML configuration and history storage via OS-specific user directories (`dirs`).
- CLI modes via `clap`: interactive REPL, one-shot expression evaluation, piped `stdin`, `.calc` script execution, `--tui` optional full-screen `ratatui` dashboard (with `F1` help overlay), and `calcy update` (`--check`, `--force`, `--tag`) for SHA-256 verified binary self-updates from GitHub Releases without rebuilding.
- `[package.metadata.binstall]` metadata in `Cargo.toml` for prebuilt binary installation via `cargo binstall`.
- Unit, integration, property-based (`proptest`), and doc-test suites alongside GitHub Actions CI and tag-triggered release workflows.
