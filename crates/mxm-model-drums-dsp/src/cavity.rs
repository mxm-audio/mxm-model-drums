//! The air inside a two-headed drum's shell beyond its uniform compression: the rigid-walled
//! cylinder's own acoustic modes, driven by both heads and pushing back on them.
//!
//! The uniform compression is the air spring of `drum.rs`, the only coupling
//! `research:physical-modelling/drum-membranes.md` §4 models. The rest of the enclosed air does not
//! compress; on the modes with nodal diameters "it acts as an inertive load" (§3.2). It also
//! carries motion from one head to the other at any shape the two share. That is how a snare's
//! batter, ringing on its (1,1) long after the strike, keeps the resonant head and the wires on it
//! moving at the ring's period (the plan's revision 21).
//!
//! **Derived: the cavity's modal expansion.** A cylinder of radius `a` and length `L` with rigid
//! walls has pressure modes `Φ = J_m(β r)·cos(mφ)·cos(qπz/L)`, `β a` a zero of `J_m'`, at
//! `ω² = c²(β² + (qπ/L)²)`, with `Λ = ∫Φ² dV`. With the pressure written as `p = Σ P·Φ`, each
//! amplitude obeys `P̈ + ω²P = (ρ₀c²/Λ)·S̈`, where `S = ∫ Φ·w dA` is the heads' inward displacement
//! projected on the mode over both ends. `Φ` is 1 on the batter and `cos qπ` on the resonant head.
//! Writing `U = P − (ρ₀c²/Λ)·S` removes the acceleration: `Ü + ω²U = −ω²(ρ₀c²/Λ)·S`. Each mode is
//! then an oscillator driven by the heads' positions, read between their free motion and their
//! kick as the air spring is (`drum.rs`), and every head mode `k` feels `−∫ p Ψ_k dA`. The overlap of
//! a head mode `J_m(j r/a)` with a cavity shape has Lommel's closed form,
//! `∫₀ᵃ J_m(j r/a) J_m(β r) r dr = a·(j/a)·J_{m+1}(j)·J_m(βa) / ((j/a)² − β²)`, times the angular
//! integral. The uniform mode (`β = 0`, `q = 0`) is the air spring and is left to it.
//!
//! **Chosen:** each cavity mode loses energy at a damping ratio of 0.2 % (the walls' boundary
//! layers; at 1 % the batter's (1,1) ring died two to three times faster than any recording's), and
//! modes up to 3 kHz are kept.

use crate::bessel::{bessel_j, bessel_jp_zeros_below};
use crate::head::{AIR_DENSITY, Head};
use std::f64::consts::{PI, TAU};

/// Cavity modes above this frequency are left out, Hz, before the sample-rate limit.
const CAVITY_TOP_HZ: f64 = 3000.0;
/// Each cavity mode's damping ratio (**chosen**).
const CAVITY_DAMPING: f64 = 0.002;
/// Overlaps smaller than this share of the largest are dropped.
const OVERLAP_FLOOR: f64 = 1e-6;

/// The cavity modes of one angular order `m` and the head modes they couple to. Every cavity mode of
/// an order meets the same head modes (those of the same order), so the overlaps form a dense table,
/// and a sample walks it in whole rows and columns.
#[derive(Debug, Clone)]
struct Block {
    /// This block's cavity modes: `first..first + count` in the cavity's per-mode arrays.
    first: usize,
    count: usize,
    /// The head modes of this order, the batter's and then the resonant head's, each in mode order:
    /// the order every sum was built in.
    batter_modes: Vec<usize>,
    resonant_modes: Vec<usize>,
    /// `by_head[j·count + c]`: head mode `j`'s overlap with the block's cavity mode `c`, m² per unit
    /// modal coordinate, carrying the shape's sign at that end (0 where it was dropped).
    by_head: Vec<f64>,
    /// `by_cavity[c·heads + j]`: the same table, cavity mode by cavity mode.
    by_cavity: Vec<f64>,
}

#[derive(Debug, Clone)]
pub(crate) struct Cavity {
    blocks: Vec<Block>,
    /// Per cavity mode: `ω²`, the damping term `2ζω`, `ρ₀c²/Λ` times the calibration, and `U`, `U̇`.
    omega_sq: Vec<f64>,
    damping: Vec<f64>,
    stiffness: Vec<f64>,
    state: Vec<f64>,
    rate: Vec<f64>,
    /// One sample's working space, sized for the largest block.
    displacements: Vec<f64>,
    projected: Vec<f64>,
    pressures: Vec<f64>,
    block_forces: Vec<f64>,
    /// The generalised force on each batter and resonant mode this sample, N.
    pub(crate) batter_forces: Vec<f64>,
    pub(crate) resonant_forces: Vec<f64>,
    dt: f64,
}

/// `∫ J_m(j r/a)·cos(mφ) · J_m(β r)·cos(mφ) dA` over a head of radius `a`, m² (Lommel).
fn overlap(m: u32, zero: f64, beta: f64, radius: f64) -> f64 {
    let alpha = zero / radius;
    let angular = if m == 0 { TAU } else { PI };
    let gap = alpha * alpha - beta * beta;
    let radial = if gap.abs() > 1e-9 * alpha * alpha {
        radius * alpha * bessel_j(m + 1, zero) * bessel_j(m, beta * radius) / gap
    } else {
        // A cavity shape that matches the head's own: ∫ J_m(αr)² r dr at a zero of J_m.
        radius * radius * bessel_j(m + 1, zero).powi(2) / 2.0
    };
    angular * radial
}

impl Cavity {
    /// Build for a shell of `radius` and `depth`, metres, between two heads. Allocates and
    /// evaluates Bessel functions: never on the audio thread. `scale` multiplies the derived
    /// coupling (1 is the law, 0 leaves the air spring alone).
    pub(crate) fn new(
        radius: f64,
        depth: f64,
        batter: &Head,
        resonant: &Head,
        scale: f64,
        sound_speed: f64,
        sample_rate: f64,
    ) -> Self {
        let depth = depth.max(1e-3);
        let top = CAVITY_TOP_HZ.min(0.45 * sample_rate);
        let limit = TAU * top / sound_speed * radius;
        let (mut omega_sq, mut damping, mut stiffness) = (Vec::new(), Vec::new(), Vec::new());
        let mut blocks = Vec::new();
        if scale > 0.0 {
            for m in 0u32.. {
                if f64::from(m) > limit {
                    break;
                }
                let batter_modes: Vec<usize> = (0..batter.mode_count())
                    .filter(|&k| batter.shape_params()[k].0 == m)
                    .collect();
                let resonant_modes: Vec<usize> = (0..resonant.mode_count())
                    .filter(|&k| resonant.shape_params()[k].0 == m)
                    .collect();
                let heads = batter_modes.len() + resonant_modes.len();
                let first = omega_sq.len();
                let mut by_cavity = Vec::new();
                let mut radial: Vec<f64> = bessel_jp_zeros_below(m, limit);
                if m == 0 {
                    // The uniform radial shape, carried only by the axial modes below.
                    radial.insert(0, 0.0);
                }
                for &zero in &radial {
                    let beta = zero / radius;
                    for q in 0u32.. {
                        if m == 0 && zero == 0.0 && q == 0 {
                            continue;
                        }
                        let k_axial = f64::from(q) * PI / depth;
                        let omega = sound_speed * (beta * beta + k_axial * k_axial).sqrt();
                        if omega > TAU * top {
                            break;
                        }
                        // Λ = ∫Φ² dV: the axial integral, the angular one, and
                        // ∫₀ᵃ J_m(βr)² r dr = (a²/2)(1 − m²/(βa)²)·J_m(βa)² at a zero of J_m'.
                        let axial = if q == 0 { depth } else { depth / 2.0 };
                        let angular = if m == 0 { TAU } else { PI };
                        let shape = if zero == 0.0 {
                            1.0
                        } else {
                            1.0 - (f64::from(m) / zero).powi(2)
                        };
                        let norm = axial
                            * angular
                            * radius
                            * radius
                            * 0.5
                            * shape
                            * bessel_j(m, zero).powi(2);
                        let far_end = if q % 2 == 0 { 1.0 } else { -1.0 };
                        let mut row: Vec<f64> = batter_modes
                            .iter()
                            .map(|&k| overlap(m, batter.shape_params()[k].1, beta, radius))
                            .chain(resonant_modes.iter().map(|&k| {
                                far_end * overlap(m, resonant.shape_params()[k].1, beta, radius)
                            }))
                            .collect();
                        let largest = row.iter().fold(0.0f64, |x, w| x.max(w.abs()));
                        row.iter_mut()
                            .filter(|w| w.abs() <= OVERLAP_FLOOR * largest)
                            .for_each(|w| *w = 0.0);
                        if row.iter().all(|&w| w == 0.0) {
                            continue;
                        }
                        by_cavity.extend(row);
                        omega_sq.push(omega * omega);
                        damping.push(2.0 * CAVITY_DAMPING * omega);
                        stiffness.push(scale * AIR_DENSITY * sound_speed * sound_speed / norm);
                    }
                }
                let count = omega_sq.len() - first;
                if count == 0 {
                    continue;
                }
                let by_head = (0..heads)
                    .flat_map(|j| (0..count).map(move |c| (j, c)))
                    .map(|(j, c)| by_cavity[c * heads + j])
                    .collect();
                blocks.push(Block {
                    first,
                    count,
                    batter_modes,
                    resonant_modes,
                    by_head,
                    by_cavity,
                });
            }
        }
        let modes = omega_sq.len();
        let heads = blocks
            .iter()
            .map(|b| b.batter_modes.len() + b.resonant_modes.len())
            .max()
            .unwrap_or(0);
        let widest = blocks.iter().map(|b| b.count).max().unwrap_or(0);
        Self {
            blocks,
            omega_sq,
            damping,
            stiffness,
            state: vec![0.0; modes],
            rate: vec![0.0; modes],
            displacements: vec![0.0; heads],
            projected: vec![0.0; widest],
            pressures: vec![0.0; widest],
            block_forces: vec![0.0; heads],
            batter_forces: vec![0.0; batter.mode_count()],
            resonant_forces: vec![0.0; resonant.mode_count()],
            dt: 1.0 / sample_rate,
        }
    }

    /// Cavity modes kept.
    pub(crate) fn mode_count(&self) -> usize {
        self.omega_sq.len()
    }

    /// One sample, from the heads' positions after their free motion: advance every cavity mode and
    /// leave the generalised forces on both heads' modes in `batter_forces` and `resonant_forces`.
    /// Block by block, each sum runs in the order the couplings were built (the batter's head modes,
    /// then the resonant head's; the cavity modes in order), a whole row or column at a time.
    pub(crate) fn step(&mut self, batter: &Head, resonant: &Head) {
        self.batter_forces.iter_mut().for_each(|f| *f = 0.0);
        self.resonant_forces.iter_mut().for_each(|f| *f = 0.0);
        let dt = self.dt;
        for block in &self.blocks {
            let split = block.batter_modes.len();
            let heads = split + block.resonant_modes.len();
            let modes = block.first..block.first + block.count;
            let displacements = &mut self.displacements[..heads];
            for (d, &k) in displacements.iter_mut().zip(&block.batter_modes) {
                *d = batter.displacement(k);
            }
            for (d, &k) in displacements[split..].iter_mut().zip(&block.resonant_modes) {
                *d = resonant.displacement(k);
            }
            let projected = &mut self.projected[..block.count];
            projected.iter_mut().for_each(|p| *p = 0.0);
            for (column, &displacement) in
                block.by_head.chunks_exact(block.count).zip(&*displacements)
            {
                for (p, &w) in projected.iter_mut().zip(column) {
                    *p += w * displacement;
                }
            }
            // Drift, then one pressure for everyone, then kick, as the heads move (`Head::kick`):
            // `Ü = −ω²·P − 2ζωU̇` with `P = U + (ρ₀c²/Λ)·S`. P is a small difference of two large
            // terms, so a cavity kicked with one pressure while the heads feel another lags by a
            // sample, and the lag is negative damping.
            let pressures = &mut self.pressures[..block.count];
            for (((((state, rate), &omega_sq), &damping), &stiffness), (pressure, &projected)) in
                self.state[modes.clone()]
                    .iter_mut()
                    .zip(&mut self.rate[modes.clone()])
                    .zip(&self.omega_sq[modes.clone()])
                    .zip(&self.damping[modes.clone()])
                    .zip(&self.stiffness[modes])
                    .zip(pressures.iter_mut().zip(&*projected))
            {
                *state += *rate * dt;
                *pressure = *state + stiffness * projected;
                *rate += (-omega_sq * *pressure - damping * *rate) * dt;
            }
            // Pressure pushes each head outward: a negative inward force.
            let forces = &mut self.block_forces[..heads];
            forces.iter_mut().for_each(|f| *f = 0.0);
            for (row, &pressure) in block.by_cavity.chunks_exact(heads).zip(&*pressures) {
                for (f, &w) in forces.iter_mut().zip(row) {
                    *f += -pressure * w;
                }
            }
            for (&k, &f) in block.batter_modes.iter().zip(&*forces) {
                self.batter_forces[k] = f;
            }
            for (&k, &f) in block.resonant_modes.iter().zip(&forces[split..]) {
                self.resonant_forces[k] = f;
            }
        }
    }

    pub(crate) fn park(&mut self) {
        self.state.iter_mut().for_each(|u| *u = 0.0);
        self.rate.iter_mut().for_each(|u| *u = 0.0);
        self.batter_forces.iter_mut().for_each(|f| *f = 0.0);
        self.resonant_forces.iter_mut().for_each(|f| *f = 0.0);
    }
}
