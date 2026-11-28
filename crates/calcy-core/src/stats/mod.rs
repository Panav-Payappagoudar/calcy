//! Descriptive statistics and probability distributions.

use crate::errors::EngineError;
use crate::numeric::ensure_finite_f64;
use std::f64::consts::{FRAC_1_SQRT_2, PI};

fn ensure_non_empty(data: &[f64], fn_name: &str) -> Result<(), EngineError> {
    if data.is_empty() {
        return Err(EngineError::DomainError(format!(
            "{fn_name} requires at least one numeric value"
        )));
    }
    for &x in data {
        ensure_finite_f64(x)?;
    }
    Ok(())
}

/// Arithmetic mean of a non-empty sample.
pub fn mean(data: &[f64]) -> Result<f64, EngineError> {
    ensure_non_empty(data, "mean")?;
    let sum: f64 = data.iter().sum();
    ensure_finite_f64(sum / (data.len() as f64))
}

/// Median (50th percentile) of a non-empty sample.
pub fn median(data: &[f64]) -> Result<f64, EngineError> {
    percentile(data, 50.0)
}

/// Statistical mode (most frequently occurring value; smallest on ties).
pub fn mode(data: &[f64]) -> Result<f64, EngineError> {
    ensure_non_empty(data, "mode")?;
    let mut sorted = data.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));

    let mut best_val = sorted[0];
    let mut best_count = 1usize;
    let mut cur_val = sorted[0];
    let mut cur_count = 1usize;

    for &val in sorted.iter().skip(1) {
        if (val - cur_val).abs() <= 1e-12 {
            cur_count += 1;
        } else {
            if cur_count > best_count {
                best_count = cur_count;
                best_val = cur_val;
            }
            cur_val = val;
            cur_count = 1;
        }
    }
    if cur_count > best_count {
        best_val = cur_val;
    }
    Ok(best_val)
}

/// Sample variance (`N - 1` Bessel correction).
pub fn sample_variance(data: &[f64]) -> Result<f64, EngineError> {
    ensure_non_empty(data, "variance")?;
    if data.len() < 2 {
        return Err(EngineError::DomainError(
            "sample variance requires at least 2 observations".to_string(),
        ));
    }
    let m = mean(data)?;
    let ss: f64 = data.iter().map(|x| (x - m) * (x - m)).sum();
    ensure_finite_f64(ss / ((data.len() - 1) as f64))
}

/// Population variance (`N` denominator).
pub fn population_variance(data: &[f64]) -> Result<f64, EngineError> {
    ensure_non_empty(data, "pvariance")?;
    let m = mean(data)?;
    let ss: f64 = data.iter().map(|x| (x - m) * (x - m)).sum();
    ensure_finite_f64(ss / (data.len() as f64))
}

/// Sample standard deviation.
pub fn sample_stddev(data: &[f64]) -> Result<f64, EngineError> {
    ensure_finite_f64(sample_variance(data)?.sqrt())
}

/// Population standard deviation.
pub fn population_stddev(data: &[f64]) -> Result<f64, EngineError> {
    ensure_finite_f64(population_variance(data)?.sqrt())
}

/// Linear-interpolated `p`-th percentile (`0 <= p <= 100`).
pub fn percentile(data: &[f64], p: f64) -> Result<f64, EngineError> {
    ensure_non_empty(data, "percentile")?;
    if !p.is_finite() || !(0.0..=100.0).contains(&p) {
        return Err(EngineError::DomainError(
            "percentile must be between 0 and 100".to_string(),
        ));
    }
    let mut sorted = data.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    if sorted.len() == 1 {
        return Ok(sorted[0]);
    }
    let pos = (p / 100.0) * ((sorted.len() - 1) as f64);
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - (lo as f64);
    ensure_finite_f64(sorted[lo] + frac * (sorted[hi] - sorted[lo]))
}

/// Five-number summary `[min, Q1, median, Q3, max]`.
pub fn five_number_summary(data: &[f64]) -> Result<Vec<f64>, EngineError> {
    ensure_non_empty(data, "summary")?;
    Ok(vec![
        percentile(data, 0.0)?,
        percentile(data, 25.0)?,
        percentile(data, 50.0)?,
        percentile(data, 75.0)?,
        percentile(data, 100.0)?,
    ])
}

/// Normal distribution probability density function evaluated at `x`.
pub fn normal_pdf(x: f64, mu: f64, sigma: f64) -> Result<f64, EngineError> {
    ensure_finite_f64(x)?;
    ensure_finite_f64(mu)?;
    ensure_finite_f64(sigma)?;
    if sigma <= 0.0 {
        return Err(EngineError::DomainError(
            "normal_pdf requires stddev > 0".to_string(),
        ));
    }
    let z = (x - mu) / sigma;
    let coeff = 1.0 / (sigma * (2.0 * PI).sqrt());
    ensure_finite_f64(coeff * (-0.5 * z * z).exp())
}

/// Normal distribution cumulative distribution function evaluated at `x`.
pub fn normal_cdf(x: f64, mu: f64, sigma: f64) -> Result<f64, EngineError> {
    ensure_finite_f64(x)?;
    ensure_finite_f64(mu)?;
    ensure_finite_f64(sigma)?;
    if sigma <= 0.0 {
        return Err(EngineError::DomainError(
            "normal_cdf requires stddev > 0".to_string(),
        ));
    }
    let z = (x - mu) * FRAC_1_SQRT_2 / sigma;
    let cdf = 0.5 * erfc(-z);
    ensure_finite_f64(cdf.clamp(0.0, 1.0))
}

/// Complementary error function using Cody's rational Chebyshev approximation.
#[allow(clippy::excessive_precision)]
fn erfc(x: f64) -> f64 {
    let ax = x.abs();
    if ax < 0.46875 {
        const A: [f64; 5] = [
            3.16112374387056560e00,
            1.13864154151050156e02,
            3.77485237685302021e02,
            3.20937758913846947e03,
            1.85777706184603153e-1,
        ];
        const B: [f64; 4] = [
            2.36012909523441209e01,
            2.44024637934444173e02,
            1.28261652607737228e03,
            2.84423683343917062e03,
        ];
        let xsq = ax * ax;
        let num = (((A[4] * xsq + A[0]) * xsq + A[1]) * xsq + A[2]) * xsq + A[3];
        let den = (((xsq + B[0]) * xsq + B[1]) * xsq + B[2]) * xsq + B[3];
        1.0 - x * num / den
    } else if ax <= 4.0 {
        const C: [f64; 9] = [
            5.64188496988670089e-1,
            8.88314979438837594e00,
            6.61191906371416295e01,
            2.98635138197400131e02,
            8.81952221241769090e02,
            1.71204761263407058e03,
            2.05107837782607147e03,
            1.23033935479799725e03,
            2.15311535474403846e-8,
        ];
        const D: [f64; 8] = [
            1.57449261107098347e01,
            1.17693950891312499e02,
            5.37181101862009858e02,
            1.62138957456669019e03,
            3.29079923573345963e03,
            4.36261909014324716e03,
            3.43936767414372164e03,
            1.23033935480374942e03,
        ];
        let mut xnum = C[8] * ax;
        let mut xden = ax;
        for i in 0..7 {
            xnum = (xnum + C[i]) * ax;
            xden = (xden + D[i]) * ax;
        }
        let temp = (xnum + C[7]) / (xden + D[7]);
        let del = (ax * 16.0).floor() / 16.0;
        let res = (-del * del).exp() * (-(ax - del) * (ax + del)).exp() * temp;
        if x < 0.0 { 2.0 - res } else { res }
    } else if ax < 27.0 {
        const P: [f64; 6] = [
            3.05326634961232344e-1,
            3.60344899949804439e-1,
            1.25781726111229246e-1,
            1.60837851487422766e-2,
            6.58749161529837803e-4,
            1.63153871373020978e-2,
        ];
        const Q: [f64; 5] = [
            2.56852019228982232e00,
            1.87295284992346047e00,
            5.27905102951428412e-1,
            6.05183413124413191e-2,
            2.33520497626869185e-3,
        ];
        let xsq = 1.0 / (ax * ax);
        let mut xnum = P[5] * xsq;
        let mut xden = xsq;
        for i in 0..4 {
            xnum = (xnum + P[i]) * xsq;
            xden = (xden + Q[i]) * xsq;
        }
        let res_part = (xsq * (xnum + P[4]) / (xden + Q[4])) / ax;
        let inv_sqrt_pi = 0.5641895835477563_f64;
        let val = (inv_sqrt_pi - res_part) / ax;
        let del = (ax * 16.0).floor() / 16.0;
        let res = (-del * del).exp() * (-(ax - del) * (ax + del)).exp() * val;
        if x < 0.0 { 2.0 - res } else { res }
    } else if x < 0.0 {
        2.0
    } else {
        0.0
    }
}

/// Binomial probability mass function.
pub fn binomial_pmf(k: f64, n: f64, p: f64) -> Result<f64, EngineError> {
    let (ki, ni) = validate_binomial_args(k, n, p, "binomial_pmf")?;
    if p == 0.0 {
        return Ok(if ki == 0 { 1.0 } else { 0.0 });
    }
    if p == 1.0 {
        return Ok(if ki == ni { 1.0 } else { 0.0 });
    }
    let log_comb = log_factorial(ni) - log_factorial(ki) - log_factorial(ni - ki);
    let log_prob = log_comb + (ki as f64) * p.ln() + ((ni - ki) as f64) * (1.0 - p).ln();
    ensure_finite_f64(log_prob.exp().clamp(0.0, 1.0))
}

/// Binomial cumulative distribution function.
pub fn binomial_cdf(k: f64, n: f64, p: f64) -> Result<f64, EngineError> {
    let (ki, ni) = validate_binomial_args(k, n, p, "binomial_cdf")?;
    let mut sum = 0.0;
    for i in 0..=ki {
        sum += binomial_pmf(i as f64, ni as f64, p)?;
    }
    ensure_finite_f64(sum.min(1.0))
}

fn validate_binomial_args(
    k: f64,
    n: f64,
    p: f64,
    fn_name: &str,
) -> Result<(u64, u64), EngineError> {
    ensure_finite_f64(k)?;
    ensure_finite_f64(n)?;
    ensure_finite_f64(p)?;
    if !(0.0..=1.0).contains(&p) {
        return Err(EngineError::DomainError(format!(
            "{fn_name} probability p must be in [0, 1]"
        )));
    }
    if n < 0.0 || n.fract() != 0.0 || k < 0.0 || k.fract() != 0.0 {
        return Err(EngineError::DomainError(format!(
            "{fn_name} requires non-negative integer k and n"
        )));
    }
    let ni = n as u64;
    let ki = k as u64;
    if ki > ni {
        return Err(EngineError::DomainError(format!(
            "{fn_name} requires 0 <= k <= n"
        )));
    }
    if ni > 10_000 {
        return Err(EngineError::LimitExceeded(format!(
            "{fn_name} trial count {ni} exceeds limit (10000)"
        )));
    }
    Ok((ki, ni))
}

fn log_factorial(n: u64) -> f64 {
    (2..=n).map(|k| (k as f64).ln()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptive_stats_match_known_values() {
        let data = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        assert!((mean(&data).expect("mean") - 5.0).abs() < 1e-12);
        assert!((median(&data).expect("median") - 4.5).abs() < 1e-12);
        assert!((mode(&data).expect("mode") - 4.0).abs() < 1e-12);
        assert!((population_stddev(&data).expect("pstddev") - 2.0).abs() < 1e-12);
    }

    #[test]
    fn normal_and_binomial_match_reference() {
        assert!((normal_cdf(0.0, 0.0, 1.0).expect("cdf") - 0.5).abs() < 1e-12);
        assert!((normal_cdf(1.96, 0.0, 1.0).expect("cdf") - 0.9750021048517796).abs() < 1e-7);
        assert!((binomial_pmf(2.0, 4.0, 0.5).expect("pmf") - 0.375).abs() < 1e-12);
        assert!((binomial_cdf(2.0, 4.0, 0.5).expect("cdf") - 0.6875).abs() < 1e-12);
    }
}
