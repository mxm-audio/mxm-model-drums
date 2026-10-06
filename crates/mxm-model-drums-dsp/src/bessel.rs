//! Integer-order Bessel functions of the first kind, and their zeros.
//!
//! Used only when a membrane is built, never per sample. `J_m(x)` comes from Bessel's integral
//! `J_m(x) = (1/2π) ∫_{−π}^{π} cos(mτ − x sin τ) dτ`, evaluated with the trapezoid rule over the full
//! period. The integrand is analytic and periodic, so the rule converges geometrically once the point
//! count exceeds `x + m` comfortably (Trefethen & Weideman, "The exponentially convergent trapezoidal
//! rule", SIAM Review 56(3), 2014). Zeros are bracketed by a sign change and refined by bisection.
//! The derivative `J_m'` (for a cavity with rigid walls, whose modes have zero radial gradient there)
//! comes from the recurrence `J_m' = (J_{m−1} − J_{m+1})/2`, `J_0' = −J_1`.

use std::f64::consts::PI;

/// `J_m(x)` for integer order `m ≥ 0` and `x ≥ 0`.
pub fn bessel_j(m: u32, x: f64) -> f64 {
    let points = 64 + 2 * (x.abs().ceil() as usize + m as usize);
    let step = 2.0 * PI / points as f64;
    let order = f64::from(m);
    let sum: f64 = (0..points)
        .map(|i| {
            let tau = -PI + i as f64 * step;
            (order * tau - x * tau.sin()).cos()
        })
        .sum();
    sum * step / (2.0 * PI)
}

/// `J_m'(x)`, the derivative of [`bessel_j`].
pub fn bessel_jp(m: u32, x: f64) -> f64 {
    if m == 0 {
        -bessel_j(1, x)
    } else {
        0.5 * (bessel_j(m - 1, x) - bessel_j(m + 1, x))
    }
}

/// The first `count` positive zeros of `J_m`, ascending.
pub fn bessel_zeros(m: u32, count: usize) -> Vec<f64> {
    scan_zeros(m, |x| bessel_j(m, x), |zeros, _| zeros.len() >= count)
}

/// Every positive zero of `J_m` up to `limit`, ascending.
pub fn bessel_zeros_below(m: u32, limit: f64) -> Vec<f64> {
    scan_zeros(m, |x| bessel_j(m, x), |_, x| x > limit)
        .into_iter()
        .filter(|&z| z <= limit)
        .collect()
}

/// Every positive zero of `J_m'` up to `limit`, ascending (for `m = 0` the zero at the origin, the
/// uniform shape, is not listed).
pub fn bessel_jp_zeros_below(m: u32, limit: f64) -> Vec<f64> {
    scan_zeros(m, |x| bessel_jp(m, x), |_, x| x > limit)
        .into_iter()
        .filter(|&z| z <= limit)
        .collect()
}

/// Scan `f` for sign changes until `done(zeros so far, x)`, refining each by bisection.
///
/// Neither `J_m` nor `J_m'` has a positive zero below `m`, so the scan starts just above it (and
/// above the origin, where both may vanish).
fn scan_zeros(m: u32, f: impl Fn(f64) -> f64, done: impl Fn(&[f64], f64) -> bool) -> Vec<f64> {
    const SCAN_STEP: f64 = 0.05;
    const BISECTIONS: usize = 60;
    let mut zeros = Vec::new();
    let mut a = f64::from(m) + 0.25;
    let mut fa = f(a);
    while !done(&zeros, a) {
        let b = a + SCAN_STEP;
        let fb = f(b);
        if fa == 0.0 {
            zeros.push(a);
        } else if fa.signum() != fb.signum() {
            let (mut lo, mut hi, mut flo) = (a, b, fa);
            for _ in 0..BISECTIONS {
                let mid = 0.5 * (lo + hi);
                let fmid = f(mid);
                if fmid.signum() == flo.signum() {
                    lo = mid;
                    flo = fmid;
                } else {
                    hi = mid;
                }
            }
            zeros.push(0.5 * (lo + hi));
        }
        a = b;
        fa = fb;
    }
    zeros
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values_and_zeros() {
        // Abramowitz & Stegun, Table 9.1 and Table 9.5.
        assert!((bessel_j(0, 1.0) - 0.765_197_686_557_966_6).abs() < 1e-12);
        assert!((bessel_j(1, 1.0) - 0.440_050_585_744_933_5).abs() < 1e-12);
        assert!((bessel_j(3, 10.0) - 0.058_379_379_305_186_8).abs() < 1e-12);
        let j0 = bessel_zeros(0, 3);
        assert!((j0[0] - 2.404_825_557_695_773).abs() < 1e-10);
        assert!((j0[1] - 5.520_078_110_286_311).abs() < 1e-10);
        assert!((j0[2] - 8.653_727_912_911_013).abs() < 1e-10);
        let j1 = bessel_zeros(1, 1);
        assert!((j1[0] - 3.831_705_970_207_512).abs() < 1e-10);
        // Abramowitz & Stegun, Table 9.5: zeros of J_m'.
        let d1 = bessel_jp_zeros_below(1, 6.0);
        assert!((d1[0] - 1.841_183_781).abs() < 1e-8 && (d1[1] - 5.331_442_774).abs() < 1e-8);
        let d0 = bessel_jp_zeros_below(0, 4.0);
        assert!(d0.len() == 1 && (d0[0] - 3.831_705_970).abs() < 1e-8);
        assert!((bessel_jp_zeros_below(2, 3.5)[0] - 3.054_236_928).abs() < 1e-8);
    }
}
