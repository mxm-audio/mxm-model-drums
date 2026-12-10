//! The ideal circular membrane as a set of modes, built off the audio thread.
//!
//! Mode `(m, n)` of a membrane of radius `a` fixed at its rim has shape
//! `Ψ(r, φ) = J_m(j_mn · r/a) · cos(mφ)` and frequency `f_mn = f₀₁ · j_mn / j₀₁`, the Bessel-zero
//! table of `research:physical-modelling/physical-modelling-synthesis.md` §6.2. Only the cosine
//! orientation of each degenerate pair is kept: a strike at `φ = 0` does not excite the sine one.
//!
//! This module is the ideal membrane only. Air loading, loss and the coupling of two heads are
//! `head.rs`'s, from `research:physical-modelling/drum-membranes.md` §3–§5.

use crate::bessel::{bessel_j, bessel_zeros, bessel_zeros_below};
use std::f64::consts::PI;

/// The head as a material sheet. Every value is a chosen reference, not a measured drum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadSpec {
    /// Radius to the bearing edge, metres.
    pub radius_m: f64,
    /// Mass per unit area, kg/m².
    pub surface_density: f64,
    /// Young's modulus of the film, Pa.
    pub youngs_modulus: f64,
    /// Film thickness, metres.
    pub thickness_m: f64,
    /// Poisson's ratio of the film.
    pub poisson: f64,
}

/// One mode, in physical units for a head of radius `a`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MembraneMode {
    /// Angular order: nodal diameters.
    pub m: u32,
    /// Radial order: nodal circles including the rim.
    pub n: u32,
    /// `j_mn`, the Bessel zero that sets the mode.
    pub zero: f64,
    /// `f_mn / f₀₁` on the ideal membrane.
    pub ratio: f64,
    /// `∫ Ψ² dA`, m². The modal mass is this times the surface density.
    pub norm: f64,
    /// `λ² = (j_mn / a)²`, 1/m²; `∫ |∇Ψ|² dA = λ² · norm`.
    pub lambda_sq: f64,
    /// The mode's mean displacement over the head per unit modal coordinate: `2 J₁(j)/j` for an
    /// axisymmetric mode, zero for one with nodal diameters. It is how a uniform pressure reaches
    /// the mode, and how the mode moves air (`research:physical-modelling/drum-membranes.md` §4.1).
    pub mean: f64,
}

impl MembraneMode {
    /// The shape at normalised radius `r ∈ [0, 1]` and angle `phi`.
    pub fn shape(&self, r: f64, phi: f64) -> f64 {
        bessel_j(self.m, self.zero * r.clamp(0.0, 1.0)) * (f64::from(self.m) * phi).cos()
    }
}

/// The lowest modes of an ideal membrane up to `ratio_limit · f₀₁`, ascending in frequency.
pub fn membrane_modes(head: &HeadSpec, ratio_limit: f64) -> Vec<MembraneMode> {
    let j01 = bessel_zeros(0, 1)[0];
    let zero_limit = j01 * ratio_limit.max(1.0);
    let a = head.radius_m;
    let mut modes = Vec::new();
    for m in 0.. {
        // J_m's first zero exceeds m, so once m passes the limit no order contributes.
        if f64::from(m) > zero_limit {
            break;
        }
        for (index, zero) in bessel_zeros_below(m, zero_limit).into_iter().enumerate() {
            let n = index as u32 + 1;
            // ∫_0^a J_m(j r/a)² r dr = a² J_{m+1}(j)² / 2; the angular integral of cos²(mφ) is 2π
            // for m = 0 and π otherwise.
            let radial = a * a * bessel_j(m + 1, zero).powi(2) / 2.0;
            let angular = if m == 0 { 2.0 * PI } else { PI };
            modes.push(MembraneMode {
                m,
                n,
                zero,
                ratio: zero / j01,
                norm: radial * angular,
                lambda_sq: (zero / a).powi(2),
                mean: if m == 0 {
                    2.0 * bessel_j(1, zero) / zero
                } else {
                    0.0
                },
            });
        }
    }
    modes.sort_by(|x, y| x.ratio.total_cmp(&y.ratio));
    modes
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: HeadSpec = HeadSpec {
        radius_m: 0.1778,
        surface_density: 0.35,
        youngs_modulus: 4.5e9,
        thickness_m: 0.254e-3,
        poisson: 0.38,
    };

    #[test]
    fn ratios_match_the_research_table() {
        // research:physical-modelling/physical-modelling-synthesis.md §6.2, circular membrane row.
        let expected = [
            1.0, 1.593, 2.136, 2.295, 2.653, 2.917, 3.155, 3.500, 3.598, 3.647,
        ];
        let modes = membrane_modes(&HEAD, 3.7);
        assert!(modes.len() >= expected.len());
        for (mode, want) in modes.iter().zip(expected) {
            assert!((mode.ratio - want).abs() < 1e-3, "{} vs {want}", mode.ratio);
        }
    }

    #[test]
    fn the_norm_is_the_integral_of_the_shape_squared() {
        let modes = membrane_modes(&HEAD, 2.5);
        for mode in &modes {
            // Midpoint rule over the disc; coarse but independent of the closed form.
            let (nr, nphi) = (400, 256);
            let a = HEAD.radius_m;
            let mut integral = 0.0;
            for i in 0..nr {
                let r = (i as f64 + 0.5) / nr as f64;
                for k in 0..nphi {
                    let phi = (k as f64 + 0.5) / nphi as f64 * 2.0 * PI;
                    integral += mode.shape(r, phi).powi(2) * r;
                }
            }
            integral *= a * a * (1.0 / nr as f64) * (2.0 * PI / nphi as f64);
            assert!(
                (integral - mode.norm).abs() / mode.norm < 1e-3,
                "mode ({}, {})",
                mode.m,
                mode.n
            );
        }
    }
}
