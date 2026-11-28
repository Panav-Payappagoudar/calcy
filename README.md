<div align="center">

```text
   ██████╗ █████╗ ██╗      ██████╗██╗   ██╗
  ██╔════╝██╔══██╗██║     ██╔════╝╚██╗ ██╔╝
  ██║     ███████║██║     ██║      ╚████╔╝ 
  ██║     ██╔══██║██║     ██║       ╚██╔╝  
  ╚██████╗██║  ██║███████╗╚██████╗   ██║   
   ╚═════╝╚═╝  ╚═╝╚══════╝ ╚═════╝   ╚═╝   
```

# Calcy

**A fast, cross-platform scientific calculator for the terminal, written in Rust.**

[![CI](https://github.com/Panav-Payappagoudar/calcy/actions/workflows/ci.yml/badge.svg)](https://github.com/Panav-Payappagoudar/calcy/actions/workflows/ci.yml)
[![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange?style=flat-square&logo=rust)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](LICENSE)
[![Platforms](https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows-lightgrey?style=flat-square)](#supported-platforms)

[Installation](#installation) • [Usage](#usage) • [Reference](#reference) • [Configuration](#configuration) • [Library API](#library-api) • [Contributing](#contributing)

</div>

---

## Highlights

- **Independent math engine** — custom lexer, Pratt parser, AST, and backend-abstracted evaluator with zero external expression-evaluation dependencies.
- **Scientific math** — `+ - * / % ^ !`, 37 built-in functions, 6 constants (`pi`, `e`, `tau`, `phi`, `inf`, `nan`), `RAD` / `DEG` angle modes, session variables, and `ans`.
- **Developer syntax** — scientific notation (`1.5e-6`), digit separators (`1_000_000`), radix literals (`0xff`, `0b1010`, `0o755`), and unambiguous implicit multiplication (`2pi`, `2(3 + 4)`).
- **Unit conversions** — 8 categories (`Length`, `Weight`, `Temperature`, `Time`, `Speed`, `Area`, `Volume`, `Data Storage`) with explicit ambiguity guards (`ton`, `b`).
- **Interactive & scriptable** — persistent `rustyline` REPL with tab completion, optional full-screen `ratatui` TUI (`--tui`), one-shot expressions, piped `stdin`, and `.calc` scripts.
- **Self-updating & safe** — `calcy update` verifies SHA-256 checksums against GitHub Releases; bounded input/nesting limits and zero `unsafe` code.

```text
$ calcy
calcy v2.0.0 (RAD, precision 12) — type 'help' or 'exit'
calcy> 25 * 4 + sqrt(144)
112
calcy> mode deg
Angle mode changed to DEG
calcy> sin(30)
0.5
calcy> 10 km to miles
6.21371192237 mi
calcy> base 255
dec: 255
hex: 0xff
oct: 0o377
bin: 0b11111111
```

---

## Installation

### Cargo (Rust 1.88+)

```bash
cargo install --git https://github.com/Panav-Payappagoudar/calcy.git
```

### Prebuilt Binaries

Download archives and `SHA256SUMS.txt` from [GitHub Releases](https://github.com/Panav-Payappagoudar/calcy/releases), or install with [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall):

```bash
cargo binstall calcy
```

### Build from Source

```bash
git clone https://github.com/Panav-Payappagoudar/calcy.git
cd calcy
cargo build --release
# Binary: target/release/calcy (or target\release\calcy.exe on Windows)
```

### Updating

Once a release tag is published on GitHub, update in place without rebuilding (user config and history are preserved):

```bash
calcy update --check   # check for a newer release
calcy update           # download, verify SHA-256, and replace binary
```

Or update directly from git with Cargo:

```bash
cargo install --git https://github.com/Panav-Payappagoudar/calcy.git --force
```

---

## Usage

```bash
calcy                                         # Launch interactive REPL
calcy --tui                                   # Launch full-screen TUI dashboard
calcy "2^3^2"                                 # One-shot evaluation (512)
calcy --mode deg "sin(30)"                    # Degree mode (0.5)
calcy --precision 4 --format fixed "sqrt(2)"  # Fixed precision (1.4142)
calcy "25 celsius to fahrenheit"              # Unit conversion (77)
echo "25 * 4" | calcy                         # Piped stdin (100)
calcy script.calc                             # Execute a .calc script
```

**`.calc` script example:**

```text
# Projectile range
mode deg
precision 6
v = 25
theta = 45
(v^2 * sin(2 * theta)) / 9.80665
```

---

## Reference

### CLI Options & Exit Codes

```text
Usage: calcy [OPTIONS] [EXPR_OR_SCRIPT]... [COMMAND]

Commands:
  update  Check for and install prebuilt updates from GitHub Releases
  help    Print help information

Options:
  -s, --script <FILE>      Execute a .calc script file
  -p, --precision <N>      Display precision (1..=17)
  -f, --format <FORMAT>    Number format: auto, fixed, scientific
  -m, --mode <MODE>        Angle mode: rad, deg
      --tui                Launch the optional TUI dashboard
      --config <FILE>      Custom TOML configuration path
      --no-config          Ignore persistent configuration files
  -q, --quiet              Suppress the REPL welcome banner
  -i, --interactive        Force interactive REPL mode
  -h, --help               Print help
  -V, --version            Print version
```

Exit codes: `0` success • `1` runtime/math/unit error • `2` syntax/CLI error • `3` I/O failure.

<details>
<summary><strong>Operators, Precedence & Constants</strong></summary>

| Precedence | Operators | Associativity | Notes |
| :---: | :--- | :--- | :--- |
| 1 | `=` | Right | Variable assignment (`x = y = 5`) |
| 2 | `+`, `-` | Left | Addition, subtraction |
| 3 | `*`, `/`, `%`, implicit `*` | Left | `2x`, `2pi`, `2(3 + 4)`, `(2 + 3)(4 + 5)` |
| 4 | unary `+`, `-` | Prefix | `-2^2` → `-(2^2) = -4` |
| 5 | `^` | Right | `2^3^2` → `2^(3^2) = 512` |
| 6 | `!` | Postfix | `5!` → `120`, `2^3!` → `64` |

Constants (case-insensitive): `pi`, `e`, `tau`, `phi`, `inf`, `nan`. User variables are case-sensitive.

</details>

<details>
<summary><strong>Supported Functions (37)</strong></summary>

| Category | Functions |
| :--- | :--- |
| **Trigonometry** | `sin(x)`, `cos(x)`, `tan(x)`, `asin(x)`, `acos(x)`, `atan(x)`, `atan2(y, x)`, `deg(rad)`, `rad(deg)` |
| **Hyperbolic** | `sinh(x)`, `cosh(x)`, `tanh(x)`, `asinh(x)`, `acosh(x)`, `atanh(x)` |
| **Logarithms** | `ln(x)`, `log10(x)`, `log2(x)`, `log(x)`, `log(x, base)` |
| **Powers & Roots** | `exp(x)`, `pow(base, exp)`, `sqrt(x)`, `cbrt(x)`, `hypot(x, y)` |
| **Rounding & Utility** | `abs(x)`, `sign(x)`, `floor(x)`, `ceil(x)`, `round(x)`, `trunc(x)` |
| **Combinatorics & Aggregation** | `min(a, ...)`, `max(a, ...)`, `factorial(n)`, `ncr(n, r)`, `npr(n, r)` |
| **Number Theory** | `gcd(a, b)`, `lcm(a, b)` |

</details>

<details>
<summary><strong>Unit Conversions (8 Categories)</strong></summary>

Syntax: `<expression> <from_unit> to <to_unit>` (or `->`).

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

Ambiguous units (`ton`, `b`) produce explicit disambiguation errors.

</details>

<details>
<summary><strong>REPL Commands & TUI Shortcuts</strong></summary>

| Command | Action |
| :--- | :--- |
| `help [topic]` | General help or topic details (`syntax`, `functions`, `units`, `<cmd>`, `<fn>`) |
| `mode [deg\|rad]` | Inspect or switch angle mode |
| `precision [1..17]` | Inspect or set output precision |
| `format [auto\|fixed\|scientific]` | Inspect or set number display format |
| `vars` / `unset <var>` | List variables and `ans`, or remove a variable |
| `constants` / `functions` / `units` | Browse constants, functions, or unit categories |
| `base <expr>` | Print integer value in `dec`, `hex`, `oct`, and `bin` |
| `history [clear]` | Show session tape or clear persistent history |
| `config [show\|save\|path]` | Inspect active settings, save to `config.toml`, or print config path |
| `theme [minimal\|ocean\|amber\|mono]` | Inspect or switch color theme |
| `clear` / `reset [vars\|config\|all]` | Clear screen or reset state/configuration |
| `tui` | Switch to the full-screen TUI dashboard |
| `version` / `quit` / `exit` | Show version or exit |

**TUI shortcuts:** `F1` help overlay • `F2` `RAD`/`DEG` • `F3` format • `F4` (`Alt+`/`Alt-`) precision • `F5` theme • `Up`/`Down` recall • `PgUp`/`PgDn` scroll • `Ctrl+L` clear • `Esc` exit.

</details>

---

## Configuration

| Platform | Config Path | History Path |
| :--- | :--- | :--- |
| **Linux** | `~/.config/calcy/config.toml` | `~/.local/share/calcy/history.txt` |
| **macOS** | `~/Library/Application Support/calcy/config.toml` | `~/Library/Application Support/calcy/history.txt` |
| **Windows** | `%APPDATA%\calcy\config.toml` | `%LOCALAPPDATA%\calcy\history.txt` |

```toml
angle_mode = "rad"
precision = 12
number_format = "auto"
theme = "minimal"
history_size = 1000
show_banner = true
startup_expressions = []
```

Run `config save` in the REPL to write active settings, or `reset config` to restore defaults.

---

## Library API

```rust
use calcy::{AngleMode, Environment, convert_value, evaluate};

let mut env = Environment::new(AngleMode::Deg);
let result = evaluate("2 * sin(30) + sqrt(144)", &mut env)?;
let miles = convert_value(10.0, "km", "miles")?;
```

---

## Supported Platforms

| Target | CI Status |
| :--- | :--- |
| `x86_64-unknown-linux-gnu` / `aarch64-unknown-linux-gnu` | [CI & Release](.github/workflows/ci.yml) |
| `x86_64-pc-windows-msvc` / `aarch64-pc-windows-msvc` | [CI & Release](.github/workflows/ci.yml) |
| `x86_64-apple-darwin` / `aarch64-apple-darwin` | [CI & Release](.github/workflows/ci.yml) |

*(Local verification in this repository ran on `x86_64-pc-windows-msvc`; Linux and macOS runners execute in GitHub Actions.)*

---

## Numerical Scope & Limits

- Arithmetic uses IEEE-754 `f64` (~15–17 significant decimal digits), decoupled from the parser via [`NumericBackend`](src/engine/value.rs).
- Factorials support non-negative integers up to `170` (`171!` reports overflow); temperatures below `0 K` are rejected.
- Inputs are bounded at `64 KiB` and `256` AST nesting levels; `src/` contains zero `unsafe` code.

---

## Roadmap

- [x] Core expression engine (`lexer`, `parser`, `AST`, `evaluator`) & `NumericBackend` trait
- [x] 37 scientific functions, constants, variables, `ans`, `RAD`/`DEG` modes
- [x] Persistent `rustyline` REPL, unit conversions, TOML config, `.calc` scripts, `--tui`
- [x] SHA-256 verified `calcy update` self-updater & cross-platform GitHub Actions CI/Release
- [ ] Arbitrary-precision, complex, and rational backends
- [ ] Matrices, vectors, statistics, numerical calculus, and equation solving

---

## Contributing

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo test --doc
```

See [CONTRIBUTING.md](CONTRIBUTING.md) and [CHANGELOG.md](CHANGELOG.md). Released under the [MIT License](LICENSE).
