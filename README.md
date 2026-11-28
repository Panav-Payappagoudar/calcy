<div align="center">

```text
┌─────────────────────────────────────────────────────────┐
│                                                         │
│   ██████╗ █████╗ ██╗      ██████╗██╗   ██╗              │
│  ██╔════╝██╔══██╗██║     ██╔════╝╚██╗ ██╔╝              │
│  ██║     ███████║██║     ██║      ╚████╔╝               │
│  ██║     ██╔══██║██║     ██║       ╚██╔╝                │
│  ╚██████╗██║  ██║███████╗╚██████╗   ██║                 │
│   ╚═════╝╚═╝  ╚═╝╚══════╝ ╚═════╝   ╚═╝                 │
│                                                         │
│             terminal mathematics, in Rust               │
└─────────────────────────────────────────────────────────┘
```

### A fast, cross-platform terminal scientific calculator with a custom expression engine

[![CI](https://github.com/Panav-Payappagoudar/calcy/actions/workflows/ci.yml/badge.svg)](https://github.com/Panav-Payappagoudar/calcy/actions/workflows/ci.yml)
[![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange?style=flat-square&logo=rust)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](LICENSE)
[![Platforms](https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows-lightgrey?style=flat-square)](#supported-platforms--ci)

**Type an expression. Press Enter. Get the answer. Repeat.**

</div>

---

## Contents

- [Why Calcy?](#why-calcy)
- [Quick Start & Installation](#quick-start--installation)
- [Usage Instructions](#usage-instructions)
- [How the Engine Works](#how-the-engine-works)
- [CLI Reference](#cli-reference)
- [Mathematical Syntax & Functions](#mathematical-syntax--functions)
- [Unit Conversions](#unit-conversions)
- [REPL Commands & Shortcuts](#repl-commands--shortcuts)
- [Configuration & History](#configuration--history)
- [Numerical Precision & Safety](#numerical-precision--safety)
- [Architecture](#architecture)
- [Supported Platforms & CI](#supported-platforms--ci)
- [Development & Testing](#development--testing)
- [Roadmap](#roadmap)
- [Contributing & License](#contributing--license)

---

## Why Calcy?

`calcy` is a lightweight, Unix-friendly scientific calculator written from scratch in **Rust**—without outsourcing expression evaluation to an external parser or scripting runtime.

- **Independent mathematical engine (`calcy` library crate)** — custom lexer, bounded-depth Pratt parser, AST, and backend-abstracted evaluator (`NumericBackend`).
- **Complete scientific arithmetic** — `+`, `-`, `*`, `/`, `%`, `^`, `!`, 37 functions, 6 constants (`pi`, `e`, `tau`, `phi`, `inf`, `nan`), persistent session variables, `ans`, and `RAD` / `DEG` angle modes.
- **Developer-friendly input** — scientific notation (`1.5e-6`), digit separators (`1_000_000`), hex/binary/octal integer literals (`0xff`, `0b1010`, `0o755`), and unambiguous implicit multiplication (`2pi`, `2(3 + 4)`).
- **Explicit unit conversions** — 8 categories (Length, Weight, Temperature, Time, Speed, Area, Volume, Data Storage) with explicit ambiguity guards (`ton`, `b`).
- **Flexible interfaces** — interactive `rustyline` REPL, one-shot CLI evaluation, piped `stdin`, `.calc` scripts, and an optional full-screen `ratatui` TUI dashboard (`--tui`).
- **Safe & predictable** — zero `unsafe` code, 64 KiB input limit, 256-level nesting limit, $O(1)$ factorial overflow checks (`> 170`), clean `stdout`, and caret diagnostics on `stderr`.

---

## Quick Start & Installation

### Option 1: Install Directly with Cargo

Requires **Rust 1.88+** (`rustup` / `cargo`):

```bash
cargo install --git https://github.com/Panav-Payappagoudar/calcy.git
```

Verify the installation:

```bash
calcy --version
```

### Option 2: Build from Source

```bash
git clone https://github.com/Panav-Payappagoudar/calcy.git
cd calcy
cargo build --release
```

The release binary is produced at:
- **Linux / macOS**: `target/release/calcy`
- **Windows**: `target\release\calcy.exe`

#### Add `calcy` to Your `PATH`

**Linux / macOS:**

```bash
mkdir -p ~/.local/bin
cp target/release/calcy ~/.local/bin/
# Ensure ~/.local/bin is in your shell PATH (~/.bashrc or ~/.zshrc)
```

**Windows (PowerShell):**

```powershell
New-Item -ItemType Directory -Path "$env:USERPROFILE\bin" -Force | Out-Null
Copy-Item .\target\release\calcy.exe "$env:USERPROFILE\bin\"
# Add "$env:USERPROFILE\bin" to your User PATH via Environment Variables, or run:
[Environment]::SetEnvironmentVariable("Path", $env:Path + ";$env:USERPROFILE\bin", "User")
```

### Option 3: Prebuilt Release Binaries

Tagged releases (`v*.*.*`) publish archives and `SHA256SUMS.txt` on the [GitHub Releases](https://github.com/Panav-Payappagoudar/calcy/releases) page.

Verify checksums before extracting:

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
tar -xzf calcy-v2.0.0-<target>.tar.gz
```

```powershell
# Windows (PowerShell)
Get-FileHash .\calcy-v2.0.0-x86_64-pc-windows-msvc.zip -Algorithm SHA256
Expand-Archive .\calcy-v2.0.0-x86_64-pc-windows-msvc.zip -DestinationPath .
```

### Updating an Existing Installation (Without Rebuilding)

Once a release tag is published on GitHub, update `calcy` in place with a single command—your `config.toml` and history are preserved:

```bash
# Check if a newer release is available
calcy update --check

# Download, verify SHA-256 checksum, and update in place
calcy update
```

You can also install/update prebuilt binaries with [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall):

```bash
cargo binstall calcy
```

*(Until a GitHub Release tag is published, update directly from source with `cargo install --git https://github.com/Panav-Payappagoudar/calcy.git --force`.)*

---

## Usage Instructions

### 1. Interactive Calculator (REPL)

Run `calcy` with no arguments to launch a persistent interactive session:

```text
$ calcy
calcy v2.0.0 (RAD, precision 12) — type 'help' or 'exit'
calcy> 25 * 4 + sqrt(144)
112
calcy> sin(30)
-0.988031624093
calcy> mode DEG
Angle mode changed to DEG
calcy> sin(30)
0.5
calcy> x = 100
100
calcy> x / 4
25
calcy> ans + 75
100
calcy> 10 km to miles
6.21371192237 mi
calcy> exit
```

**REPL Editing & Navigation:**
- `Tab`: Autocomplete commands, functions, constants, session variables, and unit names.
- `Up` / `Down`: Navigate command history (persisted across sessions).
- `Right`: Accept inline history suggestion.
- `\`: End a line with a backslash to continue an expression onto the next line.
- `Ctrl+C`: Cancel the current line without exiting.
- `Ctrl+D` or `quit` / `exit`: Save history and exit.

### 2. Optional TUI Dashboard

Launch the full-screen terminal UI anytime with `--tui` (or type `tui` inside the REPL):

```bash
calcy --tui
```

```text
 calcy v2.0.0 │ mode: DEG [F2] │ fmt: auto [F3] │ prec: 12 [F4] │ theme: minimal [F5] │ F1: help  Esc: exit
┌ History ────────────────────────────────────────────────────┬ Variables ──────────────────────────┐
│ sin(30) = 0.5                                               │ ans = 6.21371192237                 │
│ x = 100 = 100                                               │ x = 100                             │
│ 10 km to miles = 6.21371192237 mi                           ├ Shortcuts ──────────────────────────┤
│                                                             │ F1 Help overlay │ F2 Mode │ Esc Quit│
└─────────────────────────────────────────────────────────────┴─────────────────────────────────────┘
 = 6.21371192237 mi
┌ Expression ───────────────────────────────────────────────────────────────────────────────────────┐
│ calcy> _                                                                                          │
└───────────────────────────────────────────────────────────────────────────────────────────────────┘
```

**TUI Keyboard Shortcuts:**
- `Enter`: Evaluate expression or REPL command (`help`, `functions`, `base 255`, `clear`, `mode deg`, etc.)
- `Up` / `Down`: Recall previous input (or scroll when an output/help overlay is open)
- `PgUp` / `PgDn`: Scroll the history tape (or overlay)
- `F1`: Open scrollable Help overlay (multi-line commands like `help`, `functions`, `vars`, `units`, `base` also open cleanly in this overlay)
- `F2`: Toggle `RAD` / `DEG` angle mode
- `F3`: Cycle number format (`auto` → `fixed` → `scientific`)
- `F4` (or `Alt++` / `Alt+-`): Adjust output precision (`1..=17`)
- `F5`: Cycle theme (`minimal` → `ocean` → `amber` → `mono`)
- `Ctrl+L`: Clear history tape
- `Esc`, `Ctrl+Q`, or `Ctrl+D`: Close active overlay, or restore terminal and exit TUI

### 3. One-Shot CLI Calculations

Evaluate single expressions directly from your shell (stdout prints only the result for easy scripting):

```bash
calcy "2^3^2"
# 512

calcy "-5 + 10"
# 5

calcy --mode deg "sin(30)"
# 0.5

calcy --precision 4 --format fixed "sqrt(2)"
# 1.4142

calcy "25 celsius to fahrenheit"
# 77
```

Capture results in shell scripts:

```bash
# Bash / Zsh
area=$(calcy "pi * 5^2")
echo "Area: $area"
```

```powershell
# PowerShell
$area = calcy "pi * 5^2"
"Area: $area"
```

### 4. Piped Standard Input

`calcy` automatically detects non-TTY `stdin`, evaluates lines sequentially in a shared session, and suppresses interactive prompts:

```bash
# Bash / Zsh
echo "25 * 4" | calcy
# 100

printf "mode deg\nx = 30\nsin(x) * 10\n" | calcy
# 30
# 5
```

```powershell
# PowerShell (UTF-8 BOMs emitted by Windows PowerShell are handled automatically)
"x = 10`n2x + 5" | calcy
# 10
# 25
```

### 5. Running `.calc` Scripts

Save multi-step calculations in a `.calc` file (plain UTF-8 text supporting `#` comments, `\` continuations, variables, unit conversions, and `mode`/`precision`/`format` directives):

`projectile.calc`:

```text
# Range of a projectile launched at 45 degrees
mode deg
precision 6

v = 25          # m/s
theta = 45      # degrees
g = 9.80665     # m/s^2

range = (v^2 * sin(2 * theta)) / g
range
range m to ft
```

Run it:

```bash
calcy projectile.calc
```

### 6. Using `calcy` as a Rust Library

Add `calcy` to your project's `Cargo.toml` to reuse the parser, AST, evaluator, formatter, or unit converter independently of the terminal UI:

```rust
use calcy::{AngleMode, Environment, FormatOptions, NumberFormat, convert_value, evaluate, format_number};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut env = Environment::new(AngleMode::Deg);
    evaluate("r = 10", &mut env)?;
    let val = evaluate("2 * pi * r * sin(30)", &mut env)?;

    let fmt = FormatOptions { precision: 6, format: NumberFormat::Auto };
    println!("Result: {}", format_number(val, fmt));

    let miles = convert_value(10.0, "km", "miles")?;
    println!("10 km = {} {}", format_number(miles.value, fmt), miles.to_unit);
    Ok(())
}
```

---

## How the Engine Works

```text
  input text ──▶ Lexer ──▶ Tokens (+ Byte Spans)
                                │
                                ▼
                           Pratt Parser ──▶ AST (Expr)
                                                │
                                                ▼
                                            Evaluator ──▶ Result / Caret Error
                                                │
                                                ▼
                                            Formatter ──▶ stdout
```

A naive left-to-right evaluator miscalculates `2 + 3 * 4` as `20` and `-2^2` as `4`. Calcy's Pratt recursive-descent parser encodes exact algebraic binding powers:
- `2 + 3 * 4` parses as `2 + (3 * 4)` = `14`
- `2^3^2` parses right-associatively as `2^(3^2)` = `512`
- `-2^2` binds unary `-` (`25`) below `^` (`31, 30`), yielding `-(2^2)` = `-4`
- `2^-3` binds unary `-` on the right of `^`, yielding `2^(-3)` = `0.125`
- `-3!` binds postfix `!` (`35`) tighter than unary `-`, yielding `-(3!)` = `-6`

---

## CLI Reference

```text
Usage: calcy [OPTIONS] [EXPR_OR_SCRIPT]... [COMMAND]

Commands:
  update  Check for and install prebuilt updates from GitHub Releases without rebuilding
  help    Print this message or the help of the given subcommand(s)

Arguments:
  [EXPR_OR_SCRIPT]...  Expression to evaluate or `.calc` script path to execute

Options:
  -s, --script <FILE>      Execute a `.calc` script file explicitly
  -p, --precision <N>      Display precision (1..=17)
  -f, --format <FORMAT>    Output number format (`auto`, `fixed`, or `scientific`)
  -m, --mode <MODE>        Trigonometric angle mode (`rad` or `deg`)
      --tui                Launch the optional full-screen terminal UI dashboard
      --config <FILE>      Path to a custom TOML configuration file
      --no-config          Ignore user configuration files and use built-in defaults
  -q, --quiet              Suppress the welcome banner in interactive REPL mode
  -i, --interactive        Force interactive REPL mode
  -h, --help               Print help
  -V, --version            Print version
```

### Exit Codes

| Code | Meaning |
| :---: | :--- |
| `0` | Success |
| `1` | Runtime evaluation error (division by zero, domain error, overflow, undefined variable, invalid unit conversion) |
| `2` | Lexical, syntax, or invalid CLI argument error |
| `3` | I/O failure (missing/unreadable `.calc` script or terminal initialization failure) |

---

## Mathematical Syntax & Functions

### Precedence & Associativity (lowest to highest)

| Precedence | Operators | Associativity | Example |
| :---: | :--- | :--- | :--- |
| 1 | `=` | Right | `x = y = 5` |
| 2 | `+`, `-` | Left | `10 - 3 + 2` → `9` |
| 3 | `*`, `/`, `%`, implicit `*` | Left | `2x`, `6 / 2(1 + 2)` → `9` |
| 4 | unary `+`, `-` | Prefix | `-2^2` → `-4` |
| 5 | `^` | Right | `2^3^2` → `512` |
| 6 | `!` | Postfix | `5!` → `120`, `2^3!` → `64` |
| 7 | `(...)`, literals, constants, calls | Primary | `sin(pi / 2)` → `1` |

### Built-in Constants

| Constant | Approximate Value | Description |
| :--- | :--- | :--- |
| `pi` | `3.14159265359` | Ratio of circle circumference to diameter |
| `e` | `2.71828182846` | Euler's number |
| `tau` | `6.28318530718` | `2 * pi` |
| `phi` | `1.61803398875` | Golden ratio `(1 + sqrt(5)) / 2` |
| `inf` | `inf` | IEEE-754 positive infinity |
| `nan` | `nan` | IEEE-754 Not-a-Number sentinel |

Built-in constants and functions match case-insensitively (`pi` or `PI`, `sin` or `SIN`). User variables are case-sensitive (`x` ≠ `X`).

### Supported Functions

| Category | Functions |
| :--- | :--- |
| **Trigonometry** | `sin(x)`, `cos(x)`, `tan(x)`, `asin(x)`, `acos(x)`, `atan(x)`, `atan2(y, x)`, `deg(rad)`, `rad(deg)` |
| **Hyperbolic** | `sinh(x)`, `cosh(x)`, `tanh(x)`, `asinh(x)`, `acosh(x)`, `atanh(x)` |
| **Logarithms** | `ln(x)`, `log10(x)`, `log2(x)`, `log(x)`, `log(x, base)` |
| **Powers & Roots** | `exp(x)`, `pow(base, exp)`, `sqrt(x)`, `cbrt(x)`, `hypot(x, y)` |
| **Rounding & Utility** | `abs(x)`, `sign(x)`, `floor(x)`, `ceil(x)`, `round(x)`, `trunc(x)` |
| **Aggregation & Combinatorics** | `min(a, ...)`, `max(a, ...)`, `factorial(n)`, `ncr(n, r)`, `npr(n, r)` |
| **Number Theory** | `gcd(a, b)`, `lcm(a, b)` |

---

## Unit Conversions

Syntax: `<expression> <from_unit> to <to_unit>` (or `->` instead of `to`). Attached unit suffixes (`10km`, `1e3m`, `10m2`) and expression prefixes (`(2 + 3) km to miles`) are supported.

| Category | Supported Units |
| :--- | :--- |
| **Length** | `nm`, `um`, `mm`, `cm`, `m`, `km`, `in`, `ft`, `yd`, `mi`, `nmi` |
| **Weight** | `ug`, `mg`, `g`, `kg`, `tonne` (`t`), `oz`, `lb` (`lbs`), `st`, `short_ton`, `long_ton` |
| **Temperature** | `celsius` (`c`), `fahrenheit` (`f`), `kelvin` (`k`) |
| **Time** | `ns`, `us`, `ms`, `s`, `min`, `h`, `d`, `wk`, `yr` (365 days) |
| **Speed** | `m/s` (`mps`), `km/h` (`kmh`), `mph` (`mi/h`), `knot` (`kn`), `ft/s` (`fps`) |
| **Area** | `mm2`, `cm2`, `m2` (`sqm`), `km2`, `ha`, `acre`, `in2`, `ft2` (`sqft`), `yd2`, `mi2` |
| **Volume** | `ml`, `l`, `cm3` (`cc`), `m3`, `tsp`, `tbsp`, `floz`, `cup`, `pt`, `qt`, `gal` (US), `imp_gal` |
| **Data Storage** | `bit`, `kbit`–`tbit`, `byte`, `kb`–`pb` ($1000^n$), `kib`–`pib` ($1024^n$) |

Ambiguous units (`ton`, `b`) return explicit disambiguation errors instead of silently guessing.

---

## REPL Commands & Shortcuts

| Command | Action |
| :--- | :--- |
| `help [topic]` | General help or details on `syntax`, `commands`, `functions`, `units`, `<cmd>`, or `<fn>` |
| `mode [deg\|rad]` | Inspect or switch trigonometric angle mode |
| `precision [1..17]` | Inspect or change display precision |
| `format [auto\|fixed\|scientific]` | Inspect or switch number display formatting |
| `vars` | List `ans` and all session variables |
| `unset <var>` | Remove a defined session variable |
| `constants` | List built-in mathematical constants |
| `functions [filter]` | List supported functions (optionally filtered) |
| `units [category]` | List supported unit conversion categories |
| `base <expr>` | Display an integer expression in decimal, hex, octal, and binary |
| `history [clear]` | Display session history or clear saved input history |
| `config [show\|save\|path]` | Inspect active configuration, save current settings, or print config path |
| `theme [minimal\|ocean\|amber\|mono]` | Inspect or switch TUI/display theme |
| `clear` | Clear the terminal screen |
| `reset [vars\|config\|all]` | Reset session variables, saved config file, or both |
| `tui` | Launch the full-screen TUI dashboard and return to the REPL when finished |
| `version` | Show Calcy version |
| `quit` / `exit` | Exit interactive mode |

---

## Configuration & History

Calcy stores configuration and REPL input history in standard OS user directories:

| Platform | Configuration File | History File |
| :--- | :--- | :--- |
| **Linux** | `~/.config/calcy/config.toml` | `~/.local/share/calcy/history.txt` |
| **macOS** | `~/Library/Application Support/calcy/config.toml` | `~/Library/Application Support/calcy/history.txt` |
| **Windows** | `%APPDATA%\calcy\config.toml` | `%LOCALAPPDATA%\calcy\history.txt` |

Example `config.toml`:

```toml
angle_mode = "rad"
precision = 12
number_format = "auto"
theme = "minimal"
history_size = 1000
show_banner = true
startup_expressions = []
```

Run `reset config` inside the REPL to write a default `config.toml`, or `history clear` to delete persistent REPL history. Malformed config files emit a warning to `stderr` and fall back safely to defaults.

---

## Numerical Precision & Safety

- **Floating-point backend**: Calculations currently execute in IEEE-754 double precision (`f64`, ~15–17 significant decimal digits), abstracted behind [`NumericBackend`](src/engine/value.rs) so arbitrary-precision backends can be added without changing the lexer or parser.
- **Factorials & domain bounds**: Factorials support non-negative integers up to `170` (`171!` reports overflow in $O(1)$); temperatures below absolute zero (`< 0 K`) are rejected with a domain error.
- **Untrusted-input bounds**: Input length is capped at `64 KiB`, AST/evaluator nesting is capped at `256` levels, history capacity is capped at `100,000` entries, and `src/` contains zero `unsafe` code.

---

## Architecture

```text
src/
├── main.rs                 # CLI entrypoint, pipe/script execution, exit codes
├── lib.rs                  # Public Rust library API
├── engine/                 # Independent mathematical expression engine
│   ├── token.rs            # Token types and byte spans
│   ├── lexer.rs            # Tokenizer (numbers, radix literals, operators)
│   ├── ast.rs              # Expression AST nodes
│   ├── parser.rs           # Bounded-depth Pratt parser
│   ├── value.rs            # NumericBackend trait, F64Backend, AngleMode
│   ├── constants.rs        # Built-in mathematical constants
│   ├── functions.rs        # Scientific functions and DEG quadrant reduction
│   ├── evaluator.rs        # Recursive AST evaluation and Environment
│   └── errors.rs           # Structured diagnostics with caret rendering
├── repl/                   # Interactive session, commands, history, variables
├── terminal/               # Number formatting, themes, and Ratatui TUI
├── units/                  # Explicit unit conversion engine
├── config/                 # TOML settings and cross-platform paths
├── cli/                    # Clap CLI argument definitions
└── updater.rs              # SHA-256 verified self-updater from GitHub Releases
```

---

## Supported Platforms & CI

GitHub Actions workflows automate verification and release packaging:

- **CI ([`.github/workflows/ci.yml`](.github/workflows/ci.yml))**: Runs `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `cargo test --doc` across `ubuntu-latest`, `windows-latest`, and `macos-latest`.
- **Releases ([`.github/workflows/release.yml`](.github/workflows/release.yml))**: Builds tagged binaries (`v*.*.*`) and `SHA256SUMS.txt` for `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`, `x86_64-apple-darwin`, and `aarch64-apple-darwin`.

*(Local testing during development was executed on `x86_64-pc-windows-msvc`; Linux and macOS targets run on GitHub Actions CI runners.)*

---

## Development & Testing

```bash
# Format code
cargo fmt

# Lint with strict warnings
cargo clippy --all-targets -- -D warnings

# Run all unit, integration, and property-based tests
cargo test --all-targets

# Run documentation tests
cargo test --doc
```

---

## Roadmap

### Completed in v2.0.0
- [x] Custom lexer, Pratt parser, AST, and evaluator library
- [x] Arithmetic, scientific functions, constants, variables, `ans`, `RAD`/`DEG` modes
- [x] Persistent `rustyline` REPL with completion, multiline `\` input, and built-in commands
- [x] Configurable precision and `auto` / `fixed` / `scientific` formatting
- [x] Explicit unit conversions across 8 categories
- [x] CLI one-shot, piped `stdin`, `.calc` script execution, and optional Ratatui TUI
- [x] Unit, integration, property-based (`proptest`), and CI/release workflows

### Planned Future Directions
- [ ] Arbitrary-precision numerical backend (implementing `NumericBackend`)
- [ ] Complex numbers and rational/fraction arithmetic
- [ ] Vectors, matrices, statistics, probability, and permutations/combinations
- [ ] Numerical differentiation, integration, and equation solving
- [ ] Interactive base conversion output modes (`hex`, `bin`, `oct`)

---

## Contributing & License

Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines and [CHANGELOG.md](CHANGELOG.md) for release history.

Licensed under the [MIT License](LICENSE).
