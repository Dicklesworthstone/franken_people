//! Small dense symmetric systems. Sizes stay below a dozen.

pub(crate) type Matrix = Vec<Vec<f64>>;

/// Eigenvalues in ascending order, each with its unit eigenvector. Cyclic Jacobi.
pub(crate) fn eigen(input: &[Vec<f64>]) -> Vec<(f64, Vec<f64>)> {
    let n = input.len();
    let mut a: Matrix = input.to_vec();
    let mut v: Matrix = (0..n)
        .map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect())
        .collect();
    for _ in 0..64 {
        let mut off = 0.;
        let mut scale = 0.;
        for (i, row) in a.iter().enumerate() {
            for (j, x) in row.iter().enumerate() {
                if i == j {
                    scale += x * x;
                } else {
                    off += x * x;
                }
            }
        }
        if off <= 1e-30 * scale {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                if a[p][q] == 0. {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2. * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.).sqrt());
                let t = if theta == 0. { 1. } else { t };
                let c = 1. / (t * t + 1.).sqrt();
                let s = t * c;
                for row in &mut a {
                    let (x, y) = (row[p], row[q]);
                    row[p] = c * x - s * y;
                    row[q] = s * x + c * y;
                }
                for k in 0..n {
                    let (x, y) = (a[p][k], a[q][k]);
                    a[p][k] = c * x - s * y;
                    a[q][k] = s * x + c * y;
                }
                for row in &mut v {
                    let (x, y) = (row[p], row[q]);
                    row[p] = c * x - s * y;
                    row[q] = s * x + c * y;
                }
            }
        }
    }
    let mut out: Vec<(f64, Vec<f64>)> = (0..n)
        .map(|i| (a[i][i], v.iter().map(|row| row[i]).collect()))
        .collect();
    out.sort_by(|x, y| x.0.total_cmp(&y.0));
    out
}

/// Solve a symmetric positive definite system by Cholesky factorization.
/// None reports a matrix without a positive pivot.
pub(crate) fn solve(a: &[Vec<f64>], rhs: &[f64]) -> Option<Vec<f64>> {
    let n = rhs.len();
    let mut l = vec![vec![0.; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let s: f64 = (0..j).map(|k| l[i][k] * l[j][k]).sum();
            if i == j {
                let d = a[i][i] - s;
                if d.is_nan() || d <= 0. {
                    return None;
                }
                l[i][i] = d.sqrt();
            } else {
                l[i][j] = (a[i][j] - s) / l[j][j];
            }
        }
    }
    let mut y = vec![0.; n];
    for i in 0..n {
        let s: f64 = (0..i).map(|k| l[i][k] * y[k]).sum();
        y[i] = (rhs[i] - s) / l[i][i];
    }
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|k| l[k][i] * y[k]).sum();
        y[i] = (y[i] - s) / l[i][i];
    }
    Some(y)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn symmetric_systems() {
        let a = vec![vec![4., 1., -2.], vec![1., 3., 0.5], vec![-2., 0.5, 6.]];
        let pairs = eigen(&a);
        assert!(pairs.windows(2).all(|w| w[0].0 <= w[1].0));
        assert!((pairs.iter().map(|p| p.0).sum::<f64>() - 13.).abs() < 1e-12);
        for (value, vector) in &pairs {
            for i in 0..3 {
                let product: f64 = (0..3).map(|j| a[i][j] * vector[j]).sum();
                assert!((product - value * vector[i]).abs() < 1e-12);
            }
        }
        let x = solve(&a, &[1., -2., 3.]).unwrap();
        for (i, want) in [1., -2., 3.].into_iter().enumerate() {
            assert!(((0..3).map(|j| a[i][j] * x[j]).sum::<f64>() - want).abs() < 1e-12);
        }
        assert!(solve(&[vec![1., 2.], vec![2., 1.]], &[1., 1.]).is_none());
        assert_eq!(eigen(&[vec![2., 0.], vec![0., 2.]])[0].0, 2.);
    }
}
