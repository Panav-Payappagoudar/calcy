//! Real vector and dense matrix algebra operations.

use crate::errors::EngineError;
use crate::numeric::ensure_finite_f64;

/// Maximum supported dimension for dense matrices to bound memory and runtime.
pub const MAX_MATRIX_DIM: usize = 256;
/// Maximum dimension supported by symmetric Jacobi eigenvalue iteration.
pub const MAX_EIG_DIM: usize = 64;

/// Row-major dense matrix over `f64`.
#[derive(Debug, Clone, PartialEq)]
pub struct MatrixData {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<f64>,
}

impl MatrixData {
    /// Constructs a validated matrix from row-major storage.
    pub fn new(rows: usize, cols: usize, data: Vec<f64>) -> Result<Self, EngineError> {
        if rows == 0 || cols == 0 {
            return Err(EngineError::MatrixError(
                "matrix dimensions must be non-zero".to_string(),
            ));
        }
        if rows > MAX_MATRIX_DIM || cols > MAX_MATRIX_DIM {
            return Err(EngineError::LimitExceeded(format!(
                "matrix dimension exceeds limit ({MAX_MATRIX_DIM}x{MAX_MATRIX_DIM})"
            )));
        }
        if rows.saturating_mul(cols) != data.len() {
            return Err(EngineError::MatrixError(format!(
                "expected {} elements for {rows}x{cols} matrix, got {}",
                rows * cols,
                data.len()
            )));
        }
        for &v in &data {
            ensure_finite_f64(v)?;
        }
        Ok(Self { rows, cols, data })
    }

    /// Creates an `n x n` identity matrix.
    pub fn identity(n: usize) -> Result<Self, EngineError> {
        let mut data = vec![0.0; n.saturating_mul(n)];
        for i in 0..n {
            if i * n + i < data.len() {
                data[i * n + i] = 1.0;
            }
        }
        Self::new(n, n, data)
    }

    /// Gets element `(r, c)`.
    #[must_use]
    pub fn get(&self, r: usize, c: usize) -> f64 {
        self.data[r * self.cols + c]
    }

    /// Sets element `(r, c)`.
    pub fn set(&mut self, r: usize, c: usize, val: f64) {
        self.data[r * self.cols + c] = val;
    }

    /// Returns `true` when `rows == cols`.
    #[must_use]
    pub const fn is_square(&self) -> bool {
        self.rows == self.cols
    }
}

/// Validates a non-empty finite vector.
pub fn validate_vector(v: Vec<f64>) -> Result<Vec<f64>, EngineError> {
    if v.is_empty() {
        return Err(EngineError::MatrixError(
            "vector must not be empty".to_string(),
        ));
    }
    if v.len() > MAX_MATRIX_DIM * MAX_MATRIX_DIM {
        return Err(EngineError::LimitExceeded(
            "vector length exceeds limit".to_string(),
        ));
    }
    for &x in &v {
        ensure_finite_f64(x)?;
    }
    Ok(v)
}

pub fn vec_add(a: &[f64], b: &[f64]) -> Result<Vec<f64>, EngineError> {
    if a.len() != b.len() {
        return Err(EngineError::DimensionMismatch(format!(
            "cannot add vectors of lengths {} and {}",
            a.len(),
            b.len()
        )));
    }
    a.iter()
        .zip(b)
        .map(|(x, y)| ensure_finite_f64(x + y))
        .collect()
}

pub fn vec_sub(a: &[f64], b: &[f64]) -> Result<Vec<f64>, EngineError> {
    if a.len() != b.len() {
        return Err(EngineError::DimensionMismatch(format!(
            "cannot subtract vectors of lengths {} and {}",
            a.len(),
            b.len()
        )));
    }
    a.iter()
        .zip(b)
        .map(|(x, y)| ensure_finite_f64(x - y))
        .collect()
}

pub fn vec_scale(v: &[f64], scalar: f64) -> Result<Vec<f64>, EngineError> {
    ensure_finite_f64(scalar)?;
    v.iter().map(|x| ensure_finite_f64(x * scalar)).collect()
}

pub fn vec_dot(a: &[f64], b: &[f64]) -> Result<f64, EngineError> {
    if a.len() != b.len() {
        return Err(EngineError::DimensionMismatch(format!(
            "dot product requires equal vector lengths, got {} and {}",
            a.len(),
            b.len()
        )));
    }
    let sum: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    ensure_finite_f64(sum)
}

pub fn vec_cross(a: &[f64], b: &[f64]) -> Result<Vec<f64>, EngineError> {
    if a.len() != 3 || b.len() != 3 {
        return Err(EngineError::DimensionMismatch(format!(
            "cross product requires 3D vectors, got lengths {} and {}",
            a.len(),
            b.len()
        )));
    }
    Ok(vec![
        ensure_finite_f64(a[1] * b[2] - a[2] * b[1])?,
        ensure_finite_f64(a[2] * b[0] - a[0] * b[2])?,
        ensure_finite_f64(a[0] * b[1] - a[1] * b[0])?,
    ])
}

pub fn vec_norm(v: &[f64]) -> Result<f64, EngineError> {
    let sq: f64 = v.iter().map(|x| x * x).sum();
    ensure_finite_f64(sq.sqrt())
}

pub fn mat_add(a: &MatrixData, b: &MatrixData) -> Result<MatrixData, EngineError> {
    if a.rows != b.rows || a.cols != b.cols {
        return Err(EngineError::DimensionMismatch(format!(
            "cannot add {}x{} and {}x{} matrices",
            a.rows, a.cols, b.rows, b.cols
        )));
    }
    let data: Result<Vec<f64>, EngineError> = a
        .data
        .iter()
        .zip(&b.data)
        .map(|(x, y)| ensure_finite_f64(x + y))
        .collect();
    MatrixData::new(a.rows, a.cols, data?)
}

pub fn mat_sub(a: &MatrixData, b: &MatrixData) -> Result<MatrixData, EngineError> {
    if a.rows != b.rows || a.cols != b.cols {
        return Err(EngineError::DimensionMismatch(format!(
            "cannot subtract {}x{} and {}x{} matrices",
            a.rows, a.cols, b.rows, b.cols
        )));
    }
    let data: Result<Vec<f64>, EngineError> = a
        .data
        .iter()
        .zip(&b.data)
        .map(|(x, y)| ensure_finite_f64(x - y))
        .collect();
    MatrixData::new(a.rows, a.cols, data?)
}

pub fn mat_scale(a: &MatrixData, scalar: f64) -> Result<MatrixData, EngineError> {
    ensure_finite_f64(scalar)?;
    let data: Result<Vec<f64>, EngineError> = a
        .data
        .iter()
        .map(|x| ensure_finite_f64(x * scalar))
        .collect();
    MatrixData::new(a.rows, a.cols, data?)
}

pub fn mat_mul(a: &MatrixData, b: &MatrixData) -> Result<MatrixData, EngineError> {
    if a.cols != b.rows {
        return Err(EngineError::DimensionMismatch(format!(
            "cannot multiply {}x{} matrix by {}x{} matrix",
            a.rows, a.cols, b.rows, b.cols
        )));
    }
    let mut data = vec![0.0; a.rows * b.cols];
    for i in 0..a.rows {
        for k in 0..a.cols {
            let aik = a.get(i, k);
            for j in 0..b.cols {
                data[i * b.cols + j] += aik * b.get(k, j);
            }
        }
    }
    MatrixData::new(a.rows, b.cols, data)
}

pub fn mat_vec_mul(m: &MatrixData, v: &[f64]) -> Result<Vec<f64>, EngineError> {
    if m.cols != v.len() {
        return Err(EngineError::DimensionMismatch(format!(
            "cannot multiply {}x{} matrix by vector of length {}",
            m.rows,
            m.cols,
            v.len()
        )));
    }
    let mut out = Vec::with_capacity(m.rows);
    for r in 0..m.rows {
        let sum: f64 = (0..m.cols).map(|c| m.get(r, c) * v[c]).sum();
        out.push(ensure_finite_f64(sum)?);
    }
    Ok(out)
}

pub fn mat_pow(a: &MatrixData, exp: i64) -> Result<MatrixData, EngineError> {
    if !a.is_square() {
        return Err(EngineError::DimensionMismatch(format!(
            "matrix exponentiation requires a square matrix, got {}x{}",
            a.rows, a.cols
        )));
    }
    if exp == 0 {
        return MatrixData::identity(a.rows);
    }
    let (mut base, mut power) = if exp < 0 {
        (mat_inv(a)?, exp.unsigned_abs())
    } else {
        (a.clone(), exp as u64)
    };
    if power > 1_000_000 {
        return Err(EngineError::LimitExceeded(
            "matrix exponent exceeds limit".to_string(),
        ));
    }
    let mut result = MatrixData::identity(a.rows)?;
    while power > 0 {
        if power & 1 == 1 {
            result = mat_mul(&result, &base)?;
        }
        power >>= 1;
        if power > 0 {
            base = mat_mul(&base, &base)?;
        }
    }
    Ok(result)
}

#[must_use]
pub fn mat_transpose(a: &MatrixData) -> MatrixData {
    let mut data = vec![0.0; a.rows * a.cols];
    for r in 0..a.rows {
        for c in 0..a.cols {
            data[c * a.rows + r] = a.get(r, c);
        }
    }
    MatrixData {
        rows: a.cols,
        cols: a.rows,
        data,
    }
}

pub fn mat_trace(a: &MatrixData) -> Result<f64, EngineError> {
    if !a.is_square() {
        return Err(EngineError::DimensionMismatch(format!(
            "trace requires a square matrix, got {}x{}",
            a.rows, a.cols
        )));
    }
    let sum: f64 = (0..a.rows).map(|i| a.get(i, i)).sum();
    ensure_finite_f64(sum)
}

pub fn mat_norm(a: &MatrixData) -> Result<f64, EngineError> {
    let sq: f64 = a.data.iter().map(|x| x * x).sum();
    ensure_finite_f64(sq.sqrt())
}

/// Computes the determinant via Gaussian elimination with partial pivoting.
pub fn mat_det(a: &MatrixData) -> Result<f64, EngineError> {
    if !a.is_square() {
        return Err(EngineError::DimensionMismatch(format!(
            "determinant requires a square matrix, got {}x{}",
            a.rows, a.cols
        )));
    }
    let n = a.rows;
    let mut work = a.clone();
    let mut det_sign = 1.0_f64;

    for col in 0..n {
        let mut pivot_row = col;
        let mut max_val = work.get(col, col).abs();
        for r in (col + 1)..n {
            let v = work.get(r, col).abs();
            if v > max_val {
                max_val = v;
                pivot_row = r;
            }
        }
        if max_val < 1e-14 {
            return Ok(0.0);
        }
        if pivot_row != col {
            for c in col..n {
                let tmp = work.get(col, c);
                work.set(col, c, work.get(pivot_row, c));
                work.set(pivot_row, c, tmp);
            }
            det_sign = -det_sign;
        }
        let pivot = work.get(col, col);
        for r in (col + 1)..n {
            let factor = work.get(r, col) / pivot;
            for c in col..n {
                let updated = work.get(r, c) - factor * work.get(col, c);
                work.set(r, c, updated);
            }
        }
    }

    let mut det = det_sign;
    for i in 0..n {
        det *= work.get(i, i);
    }
    ensure_finite_f64(det)
}

/// Computes the matrix inverse via Gauss-Jordan elimination with partial pivoting.
pub fn mat_inv(a: &MatrixData) -> Result<MatrixData, EngineError> {
    if !a.is_square() {
        return Err(EngineError::DimensionMismatch(format!(
            "inverse requires a square matrix, got {}x{}",
            a.rows, a.cols
        )));
    }
    let n = a.rows;
    let mut left = a.clone();
    let mut right = MatrixData::identity(n)?;

    for col in 0..n {
        let mut pivot_row = col;
        let mut max_val = left.get(col, col).abs();
        for r in (col + 1)..n {
            let v = left.get(r, col).abs();
            if v > max_val {
                max_val = v;
                pivot_row = r;
            }
        }
        if max_val < 1e-13 {
            return Err(EngineError::MatrixError(
                "matrix is singular and cannot be inverted".to_string(),
            ));
        }
        if pivot_row != col {
            for c in 0..n {
                let l_tmp = left.get(col, c);
                left.set(col, c, left.get(pivot_row, c));
                left.set(pivot_row, c, l_tmp);

                let r_tmp = right.get(col, c);
                right.set(col, c, right.get(pivot_row, c));
                right.set(pivot_row, c, r_tmp);
            }
        }

        let pivot = left.get(col, col);
        for c in 0..n {
            left.set(col, c, left.get(col, c) / pivot);
            right.set(col, c, right.get(col, c) / pivot);
        }

        for r in 0..n {
            if r == col {
                continue;
            }
            let factor = left.get(r, col);
            if factor == 0.0 {
                continue;
            }
            for c in 0..n {
                left.set(r, c, left.get(r, c) - factor * left.get(col, c));
                right.set(r, c, right.get(r, c) - factor * right.get(col, c));
            }
        }
    }

    for &v in &right.data {
        ensure_finite_f64(v)?;
    }
    Ok(right)
}

/// Computes real eigenvalues for `2x2` matrices or larger real symmetric matrices via Jacobi rotation.
pub fn mat_eigenvalues(a: &MatrixData) -> Result<Vec<f64>, EngineError> {
    if !a.is_square() {
        return Err(EngineError::DimensionMismatch(format!(
            "eigenvalues require a square matrix, got {}x{}",
            a.rows, a.cols
        )));
    }
    let n = a.rows;
    if n == 1 {
        return Ok(vec![a.get(0, 0)]);
    }
    if n == 2 {
        let tr = a.get(0, 0) + a.get(1, 1);
        let det = a.get(0, 0) * a.get(1, 1) - a.get(0, 1) * a.get(1, 0);
        let disc = tr * tr - 4.0 * det;
        if disc < -1e-12 {
            return Err(EngineError::MatrixError(
                "matrix has complex eigenvalues; only real eigenvalues are returned by eig()"
                    .to_string(),
            ));
        }
        let s = disc.max(0.0).sqrt();
        let mut eigs = vec![0.5 * (tr + s), 0.5 * (tr - s)];
        eigs.sort_by(|x, y| y.total_cmp(x));
        return Ok(eigs);
    }
    if n > MAX_EIG_DIM {
        return Err(EngineError::LimitExceeded(format!(
            "eigenvalue computation exceeds dimension limit ({MAX_EIG_DIM})"
        )));
    }

    for i in 0..n {
        for j in (i + 1)..n {
            if (a.get(i, j) - a.get(j, i)).abs() > 1e-10 {
                return Err(EngineError::MatrixError(
                    "for matrices larger than 2x2, eig() requires a real symmetric matrix"
                        .to_string(),
                ));
            }
        }
    }

    let mut work = a.clone();
    for _sweep in 0..100 {
        let mut max_off = 0.0_f64;
        let mut p = 0;
        let mut q = 1;
        for i in 0..n {
            for j in (i + 1)..n {
                let val = work.get(i, j).abs();
                if val > max_off {
                    max_off = val;
                    p = i;
                    q = j;
                }
            }
        }
        if max_off < 1e-13 {
            break;
        }
        let app = work.get(p, p);
        let aqq = work.get(q, q);
        let apq = work.get(p, q);
        let tau = (aqq - app) / (2.0 * apq);
        let t = if tau >= 0.0 {
            1.0 / (tau + (1.0 + tau * tau).sqrt())
        } else {
            -1.0 / (-tau + (1.0 + tau * tau).sqrt())
        };
        let c = 1.0 / (1.0 + t * t).sqrt();
        let s = t * c;

        work.set(p, p, app - t * apq);
        work.set(q, q, aqq + t * apq);
        work.set(p, q, 0.0);
        work.set(q, p, 0.0);

        for r in 0..n {
            if r != p && r != q {
                let arp = work.get(r, p);
                let arq = work.get(r, q);
                let new_rp = c * arp - s * arq;
                let new_rq = s * arp + c * arq;
                work.set(r, p, new_rp);
                work.set(p, r, new_rp);
                work.set(r, q, new_rq);
                work.set(q, r, new_rq);
            }
        }
    }

    let mut eigs: Vec<f64> = (0..n).map(|i| work.get(i, i)).collect();
    eigs.sort_by(|x, y| y.total_cmp(x));
    Ok(eigs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn det_and_inv_round_trip() {
        let m = MatrixData::new(2, 2, vec![4.0, 7.0, 2.0, 6.0]).expect("2x2");
        assert!((mat_det(&m).expect("det") - 10.0).abs() < 1e-12);
        let inv = mat_inv(&m).expect("inv");
        let prod = mat_mul(&m, &inv).expect("mul");
        assert!((prod.get(0, 0) - 1.0).abs() < 1e-12);
        assert!(prod.get(0, 1).abs() < 1e-12);
        assert!(prod.get(1, 0).abs() < 1e-12);
        assert!((prod.get(1, 1) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn symmetric_3x3_eigenvalues() {
        let m =
            MatrixData::new(3, 3, vec![2.0, 1.0, 0.0, 1.0, 2.0, 0.0, 0.0, 0.0, 5.0]).expect("3x3");
        let eigs = mat_eigenvalues(&m).expect("eigs");
        assert!((eigs[0] - 5.0).abs() < 1e-12);
        assert!((eigs[1] - 3.0).abs() < 1e-12);
        assert!((eigs[2] - 1.0).abs() < 1e-12);
    }

    #[test]
    fn cross_and_dot_products() {
        let a = [1.0, 0.0, 0.0];
        let b = [0.0, 1.0, 0.0];
        assert_eq!(vec_cross(&a, &b).expect("cross"), vec![0.0, 0.0, 1.0]);
        assert_eq!(vec_dot(&a, &b).expect("dot"), 0.0);
    }
}
