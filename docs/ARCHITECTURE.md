# Calcy 2.0 Architecture Report

## 1. Repository Audit & Migration Summary

- **Legacy C baseline**: The original repository contained only `README.md` describing a C-based calculator concept (`lexer.c`, `parser.c`, `evaluator.c`, `repl.c`, `Makefile`); no C source files were present in the working tree or git history.
- **Calcy 2.0 Rust evolution**: Calcy is structured as a multi-crate Cargo workspace with zero C dependencies in the mathematical core, shared across terminal, desktop, and Android interfaces.

## 2. Cargo Workspace Layout

```text
calcy/
├── Cargo.toml                  # Workspace manifest
├── crates/
│   ├── calcy-core/             # Pure mathematical engine (no UI, CLI, or OS terminal deps)
│   ├── calcy-common/           # Shared configuration, themes, history, portable paths
│   ├── calcy-cli/              # Product A: Terminal REPL, Ratatui TUI, CLI, self-updater
│   ├── calcy-desktop/          # Product B: Slint desktop application
│   └── calcy-android/          # Product C: Slint Android touch application + Gradle project
├── crates/calcy-desktop/tests/ # Cross-product consistency tests across CLI, Desktop & Android
├── docs/                       # Architecture & Android packaging guides
└── .github/workflows/          # Cross-platform CI and release automation
```

### Strict Dependency Boundaries

- `calcy-core` depends **only** on pure-Rust computation/error crates (`thiserror`, `serde`, `num-complex`, `num-rational`, `num-bigint`, `num-traits`, `astro-float`). It never depends on `ratatui`, `crossterm`, `rustyline`, `clap`, `slint`, `ureq`, or filesystem APIs.
- `calcy-common` handles cross-platform settings serialization (`serde`, `toml`, `dirs`) and bounded history records consumed by CLI, Desktop, and Android.
- `calcy-cli`, `calcy-desktop`, and `calcy-android` all consume `calcy-core` and `calcy-common` with zero duplicated mathematical logic.

## 3. Dependency Selection Rationale

| Crate | Purpose | Rationale |
| :--- | :--- | :--- |
| `thiserror` | Structured errors | Ergonomic typed errors across engine, units, and updater |
| `serde` / `toml` | Settings & serialization | Portable configuration shared by all interfaces |
| `num-complex` | Complex arithmetic | Standard complex number arithmetic and transcendental ops |
| `num-rational` + `num-bigint` | Exact fraction mode | Arbitrary-precision exact rational arithmetic (`p/q`) |
| `astro-float` | Arbitrary-precision floats | Pure-Rust `BigFloat` with `sin/cos/tan/ln/exp/sqrt/pi/e` and configurable bit precision |
| `criterion` | Microbenchmarks | Statistically sound engine performance benchmarking |
| `proptest` | Property testing | Fuzz-like invariant checks for lexer, parser, evaluator, units |
| `clap` / `rustyline` / `ratatui` / `crossterm` | Terminal UI & CLI | Mature cross-platform REPL, TUI dashboard, and argument parsing |
| `slint` / `slint-build` | Desktop & Android GUI | Rust-first compiled declarative UI sharing layouts across desktop and mobile |

## 4. Slint Desktop & Android Evaluation

- **Desktop (Windows, macOS, Linux)**: Slint `1.19` renders natively via FemtoVG (OpenGL) with an automatic software renderer fallback, native keyboard focus/clipboard support, and zero browser/Electron overhead.
- **Android (`backend-android-activity-06`)**:
  - Slint compiles the Rust application into a `cdylib` (`libcalcy_android.so`) exporting `#[unsafe(no_mangle)] fn android_main(app: slint::android::AndroidApp)` packaged into an APK/AAB using `NativeActivity`.
  - **Tooling constraints & trade-offs**:
    1. Building Android APKs/AABs requires `rustup` Android targets (`aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`), Android NDK (NDK `27.0.12077973` detected locally), Android SDK (`platforms/android-35` detected locally), JDK 17/21 (`jbr` detected locally), and Gradle/`cargo-ndk`.
    2. Because Slint uses `NativeActivity` with OpenGL ES (FemtoVG), software-only headless CI runners cannot execute interactive touchscreen UI tests without an emulator with GPU/SwiftShader; therefore, `calcy-android` separates its pure Rust mobile view-model controller (`AndroidController`) from `android_main` so all keypad/state/engine integration tests run natively on desktop CI while `.so` cross-compilation and Gradle packaging target Android NDK.
    3. Clipboard/haptic platform bridges in `NativeActivity` require explicit JNI/Android hooks when extended beyond pure UI state; in this release, copy/result sharing and persistence hooks remain cleanly decoupled in `AndroidController` with documented NDK/Gradle extension points.

## 5. Numerical Modes & Resource Limits

`calcy-core` exposes four explicit calculation modes:

1. **Standard (`f64`)**: Fast IEEE-754 double precision (~15–17 decimal digits). Supports scalars, complex literals (`i`), vectors, matrices, statistics, and numerical calculus.
2. **BigFloat (`astro-float`)**: Arbitrary-precision floating-point configurable up to 200 decimal digits (capped safely at `MAX_PRECISION = 200` to prevent memory/CPU exhaustion).
3. **Rational (`BigRational`)**: Exact fraction arithmetic (`1/3 + 1/6 = 1/2`), rejecting irrational transcendental functions cleanly rather than silently approximating.
4. **Complex (`Complex64`)**: Full complex-plane evaluation (`sqrt(-1) = i`, `e^(i*pi) = -1`, complex trig/log/powers).

All modes enforce:
- `MAX_INPUT_BYTES = 64 KiB`
- `MAX_AST_DEPTH = 256` and `MAX_EVAL_STEPS = 1_000_000`
- Bounded matrix dimension (`256 × 256`, Jacobi `eig()` `64 × 64`), bounded root-solver iterations (`200`), and bounded integration evaluations (`50_000`).
