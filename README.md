<div align="center">

```text
   ██████╗ █████╗ ██╗      ██████╗██╗   ██╗
  ██╔════╝██╔══██╗██║     ██╔════╝╚██╗ ██╔╝
  ██║     ███████║██║     ██║      ╚████╔╝ 
  ██║     ██╔══██║██║     ██║       ╚██╔╝  
  ╚██████╗██║  ██║███████╗╚██████╗   ██║   
   ╚═════╝╚═╝  ╚═╝╚══════╝ ╚═════╝   ╚═╝   
```

# Calcy 2.0

**A pure-Rust, multi-platform scientific calculator ecosystem for Terminal, Desktop, and Android.**

[![CI](https://github.com/Panav-Payappagoudar/calcy/actions/workflows/ci.yml/badge.svg)](https://github.com/Panav-Payappagoudar/calcy/actions/workflows/ci.yml)
[![Rust 1.95+](https://img.shields.io/badge/rust-1.88%2B%20(%20desktop%2Fandroid%201.95%2B%20)-orange?style=flat-square&logo=rust)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](LICENSE)
[![Zero Core C Deps](https://img.shields.io/badge/core%20engine-pure%20Rust-brightgreen?style=flat-square)](#architecture)

[Products](#products) • [Capabilities](#capabilities) • [Installation](#installation) • [CLI & REPL](#cli--repl) • [Benchmarks](#benchmarks) • [Architecture](#architecture) • [Contributing](#contributing)

</div>

---

## Products

Every Calcy interface consumes one shared mathematical crate ([`calcy-core`](crates/calcy-core)) with zero C runtime dependencies and identical evaluation semantics:

| Product | Crate | Target Platforms | Stack |
| :--- | :--- | :--- | :--- |
| **Calcy CLI / REPL / TUI** (`calcy`) | [`crates/calcy-cli`](crates/calcy-cli) | Linux, macOS, Windows | `clap`, `rustyline`, `ratatui`, `crossterm` |
| **Calcy Desktop** (`calcy-desktop`) | [`crates/calcy-desktop`](crates/calcy-desktop) | Windows, macOS, Linux | [Slint](https://slint.rs/) `1.19` native GUI |
| **Calcy Android** (`calcy-android`) | [`crates/calcy-android`](crates/calcy-android) | Android phones & tablets | Slint `NativeActivity` + Gradle (`docs/ANDROID.md`) |

---

## Capabilities

- **Four Numeric Modes**:
  - `standard` — fast hardware IEEE-754 `f64` evaluation
  - `bigfloat` — arbitrary-precision decimals (`1..=200` digits via `astro-float`)
  - `rational` — exact arbitrary-size fractions (`0.1 + 0.2 = 3/10` via `num-rational`, rejecting irrational irrationals explicitly)
  - `complex` — full complex-plane math (`a + bi`, Euler's identity `exp(i * pi) + 1 = 0`, `re`, `im`, `conj`, `arg`, `modulus`)
- **Matrices & Vectors**:
  - Inline `[1, 2, 3]` vectors and `[1, 2; 3, 4]` matrices
  - `A + B`, `A - B`, `A * B`, `A^n`, `A * v`, `det`, `inv`, `transpose`, `trace`, `eig` (2x2 real and symmetric Jacobi), `dot`, `cross`, `norm`, `eye`, `zeros`, `ones`
- **Statistics & Probability**:
  - `mean`, `median`, `mode`, `variance`, `pvariance`, `stddev`, `pstddev`, `percentile`, five-number `summary`, `normal_pdf`, `normal_cdf`, `binomial_pmf`, `binomial_cdf`
- **Numerical Calculus & Solvers** *(floating-point approximations, scoped without mutating outer variables)*:
  - 5-point `diff(expr, var, x)`, adaptive Simpson `integrate(expr, var, a, b)`, `bisect(expr, var, a, b)`, `newton(expr, var, x0)`, `solve(expr, var, x0 [, b])`, and cancellation-aware `limit(expr, var, x0)`
- **12 Physical Unit Categories**:
  - `Length`, `Mass`, `Temperature`, `Time`, `Data`, `Area`, `Volume`, `Speed`, `Pressure`, `Energy`, `Power`, and `Frequency` (`100 C to F`, `1 atm to kPa`, `1 kWh to MJ`, `2.4 GHz to MHz`)
- **Developer Comfort**:
  - Unambiguous implicit multiplication (`2pi`, `2(3+4)`), radix literals (`0xff`, `0b1010`, `0o755`), `RAD` / `DEG` exact cardinal reduction, persistent `rustyline` history & variables, `.calc` script execution, and SHA-256 verified `calcy update`.

```text
$ calcy
Calcy 2.0.0 [RAD | standard] — type 'help' for commands, 'quit' to exit
calcy(rad/standard)> numeric rational
Numeric mode set to rational
calcy(rad/rational)> 0.1 + 0.2
= 3/10 (~ 0.3)  [exact]
calcy(rad/rational)> numeric complex
Numeric mode set to complex
calcy(rad/complex)> exp(i * pi)
= -1
calcy(rad/complex)> det([4, 7; 2, 6])
= 10
calcy(rad/complex)> integrate(sin(x), x, 0, pi)
= 2
calcy(rad/complex)> 1 atm to kPa
= 101.325 kPa
```

---

## Installation

### Calcy Terminal CLI (`calcy`)

```bash
cargo install --git https://github.com/Panav-Payappagoudar/calcy.git
```

Or update an existing prebuilt release in place without rebuilding:

```bash
calcy update --check
calcy update
```

### Calcy Desktop GUI (`calcy-desktop`)

On Linux, ensure Slint's desktop development libraries are installed (`libfontconfig1-dev`, `libfreetype-dev`, `libxkbcommon-dev`, `libx11-dev`, `libwayland-dev`, `libxcb-shape0-dev`, `libxcb-xfixes0-dev`).

```bash
git clone https://github.com/Panav-Payappagoudar/calcy.git
cd calcy
cargo run --release -p calcy-desktop
# or install binary:
cargo install --path crates/calcy-desktop
```

### Calcy Android (`calcy-android`)

See the full step-by-step NDK & Gradle build guide in [docs/ANDROID.md](docs/ANDROID.md).

---

## CLI & REPL

```text
Usage: calcy [OPTIONS] [EXPR_OR_SCRIPT]... [COMMAND]

Commands:
  update  Check for and install prebuilt updates from GitHub Releases
  help    Print help information

Options:
  -s, --script <FILE>         Execute a .calc script file
  -p, --precision <N>         Display precision (1..=200)
  -f, --format <FORMAT>       Number format: auto, fixed, scientific
  -m, --mode <MODE>           Angle mode: rad, deg
  -n, --numeric <NUMERIC>     Numeric mode: standard, bigfloat, rational, complex
      --tui                   Launch the optional Ratatui TUI dashboard
      --config <FILE>         Custom TOML configuration path
      --no-config             Ignore persistent configuration files
  -q, --quiet                 Suppress the REPL welcome banner
  -i, --interactive           Force interactive REPL mode
```

**Examples:**

```bash
calcy "25 * 4 + sqrt(144)"
calcy --mode deg "sin(30)"
calcy --numeric rational "1/3 + 1/6"
calcy --numeric bigfloat --precision 50 "pi"
calcy --numeric complex "sqrt(-16) + 2"
calcy "integrate(x^3, x, 0, 2)"
calcy --tui
```

**Ratatui `--tui` Shortcuts:** `F2` Angle (`RAD`/`DEG`) • `F3` Numeric Mode • `F4` Format • `F5` Theme • `Up`/`Down` History • `Esc` / `Ctrl+C` Exit.

---

## Benchmarks

Measured locally with Criterion (`cargo bench -p calcy-core --bench engine_bench`) on `x86_64-pc-windows-msvc`:

| Benchmark | Median Time | Scope |
| :--- | :---: | :--- |
| `lex_scientific_expr` | ~2.03 µs | Tokenizing `x = 2 * sin(pi / 4)^2 + sqrt(144) - (3 + 4) * 5! / 6` |
| `parse_scientific_expr` | ~4.82 µs | Pratt recursive-descent AST construction |
| `eval_standard_trig` | ~5.45 µs | Full parse + `sin(1.2)^2 + cos(1.2)^2` in `f64` |
| `eval_complex_trig` | ~5.51 µs | `sin(1 + 2i) * exp(0.5 - i)` via `Complex64` |
| `eval_matrix_3x3_inv_and_det` | ~7.41 µs | `det(inv([4, 7, 2; 2, 6, 1; 1, 3, 5]))` |
| `eval_rational_series` | ~19.72 µs | Exact arbitrary-precision `BigRational` arithmetic |
| `eval_bigfloat_50_digits_pi_sin` | ~165.58 µs | 50-digit decimal `sin(pi / 6) + sqrt(2)` via `astro-float` |
| `eval_calculus_adaptive_simpson` | ~177.03 µs | Adaptive Simpson quadrature `integrate(sin(x), x, 0, pi)` |

---

## Architecture

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [SECURITY.md](SECURITY.md) for module layout, dependency isolation, Slint Android trade-offs, and resource bounds.

```text
calcy/
├── Cargo.toml
├── crates/
│   ├── calcy-core/      # Pure mathematical engine (no UI, CLI, HTTP, or FS deps)
│   ├── calcy-common/    # Cross-platform TOML settings, themes, and bounded history
│   ├── calcy-cli/       # Product A: CLI, REPL, TUI dashboard, and SHA-256 updater
│   ├── calcy-desktop/   # Product B: Native Slint desktop scientific workstation
│   └── calcy-android/   # Product C: Native Slint Android touch calculator + Gradle project
└── docs/                # Architecture & Android packaging guides
```

### Verification Scope

- Locally verified on `x86_64-pc-windows-msvc`: full workspace formatting (`rustfmt`), strict Clippy (`-D warnings`), workspace unit/integration/consistency/doc tests across `calcy-core`, `calcy-common`, `calcy-cli`, `calcy-desktop`, and `calcy-android` host controller/UI compilation, plus `aarch64-linux-android` NDK release cross-compilation of `libcalcy_android.so`.
- Linux/macOS CI workflows and Android CI NDK cross-compile live in [`.github/workflows/ci.yml`](.github/workflows/ci.yml); APK packaging via Gradle and on-device Android emulator execution require running the Gradle build documented in [docs/ANDROID.md](docs/ANDROID.md).

---

## Contributing

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test --workspace --doc
```

See [CONTRIBUTING.md](CONTRIBUTING.md) and [CHANGELOG.md](CHANGELOG.md). Released under the [MIT License](LICENSE).
