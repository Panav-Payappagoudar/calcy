# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in **Calcy**, please report it responsibly by opening a private security advisory on GitHub (`https://github.com/Panav-Payappagoudar/calcy/security/advisories/new`) or emailing the maintainer directly rather than posting public exploit details in an issue.

## Security Guarantees & Design Boundaries

- **No arbitrary code or shell execution**: Mathematical expressions, unit conversions, and `.calc` scripts are parsed and evaluated solely by `calcy-core` without `eval`, scripting interpreters, or shell subprocesses.
- **Offline-first computation**: All mathematical calculations, desktop rendering, and Android execution run completely offline with zero telemetry. The only optional network feature is `calcy update` (CLI only), which communicates exclusively over HTTPS with GitHub Releases and verifies SHA-256 checksums before replacing the executable.
- **Untrusted input bounds**:
  - Input length capped at `64 KiB`
  - AST / evaluator nesting capped at `256` levels
  - Factorial capped at `170` in `f64` and `5_000` in `BigFloat`/`Rational`
  - Matrix size capped at `256 × 256` (`eig()` capped at `64 × 64`)
  - Arbitrary-precision decimal digits capped at `200`
  - Numerical integration evaluations (`50_000`) and root-solver iterations (`200`) strictly bounded
- **Memory safety**: `calcy-core`, `calcy-common`, `calcy-cli`, and `calcy-desktop` avoid `unsafe` Rust; the only `unsafe` attribute in the workspace is the mandatory Android `NativeActivity` C ABI symbol marker (`#[unsafe(no_mangle)]` on `android_main`) in `calcy-android`, required by `android-activity`.
