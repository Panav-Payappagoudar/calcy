//! Numerical calculus and root-finding approximations with explicit iteration budgets.
//!
//! All routines in this module compute floating-point numerical approximations, not
//! exact symbolic forms.

use crate::errors::EngineError;
use crate::numeric::ensure_finite_f64;

const MAX_ADAPTIVE_DEPTH: usize = 16;
const MAX_INTEGRATION_EVALS: usize = 50_000;
const INTEGRATION_TOL: f64 = 1e-10;
const MAX_ROOT_ITERATIONS: usize = 200;
const ROOT_TOL: f64 = 1e-12;

/// Approximates $f'(x)$ using a 5-point central finite-difference stencil.
pub fn differentiate<F>(mut f: F, x: f64) -> Result<f64, EngineError>
where
    F: FnMut(f64) -> Result<f64, EngineError>,
{
    ensure_finite_f64(x)?;
    let h = 1e-4 * x.abs().max(1.0);
    let f_p2 = f(x + 2.0 * h)?;
    let f_p1 = f(x + h)?;
    let f_m1 = f(x - h)?;
    let f_m2 = f(x - 2.0 * h)?;
    let deriv = (-f_p2 + 8.0 * f_p1 - 8.0 * f_m1 + f_m2) / (12.0 * h);
    ensure_finite_f64(deriv)
}

/// Approximates the definite integral over `[a, b]` using adaptive Simpson quadrature.
pub fn integrate<F>(mut f: F, a: f64, b: f64) -> Result<f64, EngineError>
where
    F: FnMut(f64) -> Result<f64, EngineError>,
{
    ensure_finite_f64(a)?;
    ensure_finite_f64(b)?;
    if (a - b).abs() == 0.0 {
        return Ok(0.0);
    }
    let (lo, hi, sign) = if a <= b { (a, b, 1.0) } else { (b, a, -1.0) };
    let mut evals = 3usize;
    let fa = f(lo)?;
    let fm = f(0.5 * (lo + hi))?;
    let fb = f(hi)?;
    let whole = (hi - lo) / 6.0 * (fa + 4.0 * fm + fb);
    let total = adaptive_simpson(
        &mut f,
        lo,
        hi,
        fa,
        fm,
        fb,
        whole,
        INTEGRATION_TOL,
        MAX_ADAPTIVE_DEPTH,
        &mut evals,
    )?;
    ensure_finite_f64(sign * total)
}

#[allow(clippy::too_many_arguments)]
fn adaptive_simpson<F>(
    f: &mut F,
    a: f64,
    b: f64,
    fa: f64,
    fm: f64,
    fb: f64,
    whole: f64,
    tol: f64,
    depth: usize,
    evals: &mut usize,
) -> Result<f64, EngineError>
where
    F: FnMut(f64) -> Result<f64, EngineError>,
{
    *evals += 2;
    if *evals > MAX_INTEGRATION_EVALS {
        return Err(EngineError::LimitExceeded(
            "numerical integration exceeded evaluation budget".to_string(),
        ));
    }
    let m = 0.5 * (a + b);
    let lm = 0.5 * (a + m);
    let rm = 0.5 * (m + b);
    let flm = f(lm)?;
    let frm = f(rm)?;
    let left = (m - a) / 6.0 * (fa + 4.0 * flm + fm);
    let right = (b - m) / 6.0 * (fm + 4.0 * frm + fb);
    let delta = left + right - whole;
    if depth == 0 || delta.abs() <= 15.0 * tol {
        return Ok(left + right + delta / 15.0);
    }
    let l_val = adaptive_simpson(f, a, m, fa, flm, fm, left, 0.5 * tol, depth - 1, evals)?;
    let r_val = adaptive_simpson(f, m, b, fm, frm, fb, right, 0.5 * tol, depth - 1, evals)?;
    Ok(l_val + r_val)
}

/// Finds a root of `f(x) = 0` on `[a, b]` using the bisection method.
pub fn bisect<F>(mut f: F, a: f64, b: f64) -> Result<f64, EngineError>
where
    F: FnMut(f64) -> Result<f64, EngineError>,
{
    ensure_finite_f64(a)?;
    ensure_finite_f64(b)?;
    let (mut lo, mut hi) = if a <= b { (a, b) } else { (b, a) };
    let mut flo = f(lo)?;
    let fhi = f(hi)?;
    if flo.abs() <= ROOT_TOL {
        return Ok(lo);
    }
    if fhi.abs() <= ROOT_TOL {
        return Ok(hi);
    }
    if flo * fhi > 0.0 {
        return Err(EngineError::DomainError(
            "bisect requires f(a) and f(b) to have opposite signs".to_string(),
        ));
    }

    for _ in 0..MAX_ROOT_ITERATIONS {
        let mid = 0.5 * (lo + hi);
        let fmid = f(mid)?;
        if fmid.abs() <= ROOT_TOL || 0.5 * (hi - lo) <= ROOT_TOL * (1.0 + mid.abs()) {
            return ensure_finite_f64(mid);
        }
        if flo * fmid <= 0.0 {
            hi = mid;
        } else {
            lo = mid;
            flo = fmid;
        }
    }
    ensure_finite_f64(0.5 * (lo + hi))
}

/// Finds a root of `f(x) = 0` starting from initial guess `x0` using Newton-Raphson.
pub fn newton<F>(mut f: F, x0: f64) -> Result<f64, EngineError>
where
    F: FnMut(f64) -> Result<f64, EngineError>,
{
    ensure_finite_f64(x0)?;
    let mut x = x0;
    for _ in 0..MAX_ROOT_ITERATIONS {
        let fx = f(x)?;
        if fx.abs() <= ROOT_TOL {
            return ensure_finite_f64(x);
        }
        let dfx = differentiate(&mut f, x)?;
        if dfx.abs() < 1e-14 {
            return Err(EngineError::DomainError(
                "Newton-Raphson encountered zero derivative; try bisect() with a bracket"
                    .to_string(),
            ));
        }
        let step = fx / dfx;
        let next = x - step;
        ensure_finite_f64(next)?;
        if step.abs() <= ROOT_TOL * (1.0 + next.abs()) && f(next)?.abs() <= 1e-9 {
            return ensure_finite_f64(next);
        }
        x = next;
    }
    Err(EngineError::LimitExceeded(
        "Newton-Raphson did not converge within iteration budget".to_string(),
    ))
}

/// Approximates a two-sided numerical limit as `x -> x0`.
///
/// Stops before floating-point cancellation noise degrades accuracy.
pub fn numerical_limit<F>(mut f: F, x0: f64) -> Result<f64, EngineError>
where
    F: FnMut(f64) -> Result<f64, EngineError>,
{
    ensure_finite_f64(x0)?;
    let steps = [1e-2, 5e-3, 1e-3, 5e-4, 1e-4];
    let mut pairs: Vec<(f64, f64)> = Vec::with_capacity(steps.len());

    for &h in &steps {
        let dl = f(x0 - h)?;
        let dr = f(x0 + h)?;
        if dl.abs() > 1e12 || dr.abs() > 1e12 {
            return Err(EngineError::DomainError(
                "numerical limit appears to diverge".to_string(),
            ));
        }
        pairs.push((dl, dr));
    }

    let mut best_idx = pairs.len() - 1;
    let mut best_spread = f64::INFINITY;
    for i in 1..pairs.len() {
        let dl_diff = (pairs[i].0 - pairs[i - 1].0).abs();
        let dr_diff = (pairs[i].1 - pairs[i - 1].1).abs();
        let lr_diff = (pairs[i].0 - pairs[i].1).abs();
        let score = dl_diff.max(dr_diff) + lr_diff;
        if score < best_spread {
            best_spread = score;
            best_idx = i;
        }
    }

    let (l_best, r_best) = pairs[best_idx];
    let (l_prev, r_prev) = pairs[best_idx - 1];

    if (l_best - r_best).abs() > 1e-4 * (1.0 + l_best.abs().max(r_best.abs())) {
        return Err(EngineError::DomainError(
            "left and right limits do not agree".to_string(),
        ));
    }
    if (l_best - l_prev).abs() > 1e-2 * (1.0 + l_best.abs())
        || (r_best - r_prev).abs() > 1e-2 * (1.0 + r_best.abs())
    {
        return Err(EngineError::DomainError(
            "numerical limit did not converge".to_string(),
        ));
    }
    ensure_finite_f64(0.5 * (l_best + r_best))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn numerical_diff_and_integral() {
        let d = differentiate(|x| Ok(x * x * x), 2.0).expect("d/dx x^3 at 2");
        assert!((d - 12.0).abs() < 1e-8);

        let area = integrate(|x| Ok(x.sin()), 0.0, PI).expect("int sin(x) 0..pi");
        assert!((area - 2.0).abs() < 1e-10);
    }

    #[test]
    fn root_finding_and_sinc_limit() {
        let r_bis = bisect(|x| Ok(x * x - 2.0), 0.0, 2.0).expect("bisect");
        assert!((r_bis - std::f64::consts::SQRT_2).abs() < 1e-11);

        let r_newt = newton(|x| Ok(x * x - 2.0), 1.5).expect("newton");
        assert!((r_newt - std::f64::consts::SQRT_2).abs() < 1e-11);

        let lim = numerical_limit(|x| Ok(x.sin() / x), 0.0).expect("sinc limit");
        assert!((lim - 1.0).abs() < 1e-8);
    }
}
