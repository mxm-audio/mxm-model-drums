//! One drum head: its modes with the air's mass, internal and radiation loss, the tension-modulation
//! glide, and the two forces that reach it — a stick at a point and air pressure over the whole head.
//!
//! Every law here is `research:physical-modelling/drum-membranes.md`'s, cited per item; the
//! constants a reference instrument sets are chosen or calibrated, and say which.
//!
//! **Modes.** Each is the two-pole resonator of
//! `research:physical-modelling/physical-modelling-synthesis.md` §6.1, run as a rotating phasor
//! `z ← p·z + input`, `p = e^{(−σ + jω)T}`, displacement `q = Im z`. The phasor lets a mode's
//! frequency move each block without a jump in its amplitude, which the glide needs.
//!
//! **The air's mass (§3.1, published law).** A head drags air with it: a piston mass
//! `m_air = (8/3)·ρ₀·R³`, whole below `f_c = c/(4πR)` and falling as `1/f²` above. Each mode's
//! stiffness is the film's, `T₀·λ²·norm`; its mass is `(σ + σ_air(f))·norm`. So the low modes fall
//! and the ratios stretch, and the tension that puts the head's own (0,1) on its target is solved
//! with that mass included.
//!
//! **Loss (§5).** Three parts. Internal loss `a + b·f²` (the quadratic law, §5.1), set by two T60
//! anchors; `b` may be negative, because a real wires-off snare rings *longer* at 0.8–3 kHz than at
//! 200–400 Hz (the plan's revision table records the measurement), and the rototom's measured decays
//! are nearly flat across 0.2–1.8 kHz (§5.1); a floor keeps every decay finite. Radiation from every
//! mode into a baffled half-space (`modal_radiation_resistance`, **derived**, exact for the ideal
//! membrane's shapes): the axisymmetric modes lose most, as pistons do, and of the rest those with
//! few diameters and many circles. That is a closed back: the other face works against enclosed
//! air. A head **open behind** (a single-headed drum) radiates from both faces in
//! opposite phase, a dipole, whose power at low `ka` is about `(ka)²/3` of the monopole's for the
//! same volume velocity (**derived**, the point-dipole to point-monopole ratio); above `ka ≈ √3` the
//! two faces no longer cancel and the closed-back law is used. And an optional muffle standing for a
//! pillow or felt (§5.3 has no measurement; **chosen**), applied **by mode shape (derived)**: a damper
//! touching a head in one place adds loss in proportion to each mode's motion there. The axisymmetric
//! modes have no nodal diameter to put through it, so they take all of it; each pair of modes with
//! diameters settles into one orientation with its antinode on the damper, which dies with the
//! fundamental, and one with its node through it, which rings on. A head here keeps one orientation
//! per pair, so those modes take a share of the loss, `muffle_spread`, between the two. Measured on a
//! pillowed 24-inch kick (the plan's revision 22): its fundamental, near 55 Hz, falls about 30 dB in
//! its first 60 ms while its (1,1) and higher lines ring about a second; a uniform muffle kills them
//! all alike, and a fit then tuned the whole drum to the surviving line. The part of the damper that
//! moves with the head adds its mass the same way (**derived**, the same weighting by each mode's
//! motion at the contact; its size is **chosen** per instrument): `muffle_mass`, a share of the
//! film's own, on the axisymmetric modes and `muffle_spread` of it on the rest. The head's tension is
//! set from its own tuning without the damper, so the damper lowers what it touches.
//!
//! **Upward cascade (chosen stand-in, calibrated).** An averaged tension retunes every mode but
//! moves no energy between them (§2.4); a real head at large amplitude keeps pushing energy from its
//! low modes into higher ones while it rings, and a harder strike pushes more — measured on a real
//! wires-off snare as its 400–1600 Hz bands ringing up to 8 dB stronger, relative to its low modes,
//! after a hard hit than after a soft one. Until the nonlinear coupling itself is modelled, each
//! block moves a fraction `rate · s · Δt` of every mode's energy to the mode nearest twice its
//! frequency, `s` being the head's stretch `T_qs/T₀` under Berger's uncalibrated constant. Energy is
//! conserved by the move; the higher mode then loses it at its own, faster rate. A mode with no
//! partner near its octave keeps its energy, and only modes below a top frequency send: the low
//! modes carry the energy, and a chain that also drained the middle upward emptied the band the
//! measurement says gains. The rate and the top are calibrated per reference instrument.
//!
//! **Listening (derived).** A microphone near a head hears the whole head, each patch weighted by its
//! distance and delayed by it: the retarded Rayleigh integral `p(x) = (ρ₀/2π) ∫ ä(y)·e^{−jkr}/r dA`
//! for a baffled surface, with the microphone's pressure-gradient share taken from the same
//! integral (`listening_weight`). Each mode's weight is complex, computed once when the head is
//! built at the mode's frequency, and applied as a phase turn of the mode's phasor. So the
//! axisymmetric modes, which move air as a piston, are heard in full, modes with nodal diameters
//! partly cancel over the head, and a close microphone keeps hearing its own patch of the head
//! where the far patches have stopped adding up. The first form, without retardation and with one
//! low-pass at `c/R` for the whole head, read a microphone 4 cm over a 14-inch snare's rim 4–12 dB
//! short on the asymmetric modes at 300–800 Hz and 10–23 dB short at 1–1.5 kHz (the plan's
//! revision 20): the stick's crack and the ring's upper partials.
//!
//! **Glide (§2.1–2.4).** Every mode is retuned by `√(1 + T_qs/T₀)` with
//! `T_qs = κ·Q·h·E / (2πR²(1 − ν²)·T₀)` (DAFx-10's constant, §2.2) and `E` the membrane energy
//! estimated from the modal states every block. Berger's averaged tension over-predicts a real drum
//! by about three times (§2.4), so `κ` is a calibration, and a reference instrument says what it was
//! fitted to.

use crate::bessel::bessel_j;
use crate::membrane::{HeadSpec, MembraneMode, membrane_modes};
use std::f64::consts::{LN_10, PI, TAU};

/// Air density, kg/m³, and the speed of sound, m/s, at room temperature.
pub(crate) const AIR_DENSITY: f64 = 1.2;
pub(crate) const SPEED_OF_SOUND: f64 = 343.0;
/// Amplitude falls 60 dB (a factor 10⁻³) in T60 at a decay rate of `3 ln 10 / T60`.
const T60_RATE: f64 = 3.0 * LN_10;
/// The longest internal-loss T60 any mode may have, seconds: the floor under a falling loss law.
const LONGEST_T60_S: f64 = 10.0;
/// The upper internal-loss anchor, Hz.
const HIGH_ANCHOR_HZ: f64 = 2_000.0;
/// Strike points tabulated per mode, centre to rim, so a strike never evaluates a Bessel function.
const STRIKE_TABLE_POINTS: usize = 33;
/// Relative frequency change below which a glide update is skipped: about 0.01 cent.
const GLIDE_EPSILON: f64 = 6e-6;
/// The largest glide, as a frequency ratio (**chosen**: an octave, far past any measured drum's
/// glide of a few semitones). When the glide kept each mode's displacement, a very slack head under
/// a strong strike raised the energy it reads faster than the tension could hold, and with the
/// wires' contact the pitch ran away to the frequency ceiling (the plan's revision 20). The glide
/// now keeps each mode's action (`update`), and the cap stays as a bound on the loop.
const GLIDE_MAX_RATIO: f64 = 2.0;

/// How one head is set up. Every value is a reference instrument's choice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadSetup {
    pub head: HeadSpec,
    /// The head's own (0,1), Hz, with its air mass and without the other head: what a drummer
    /// hears tapping it with the other head damped.
    pub fundamental_hz: f64,
    /// Internal-loss T60 at the head's (1,1) mode and at 2 kHz, seconds.
    pub loss_t60_low_s: f64,
    pub loss_t60_high_s: f64,
    /// An extra loss (pillow, felt) as its own T60 on the axisymmetric modes; `f64::INFINITY` for
    /// none.
    pub muffle_t60_s: f64,
    /// The share of that loss the modes with nodal diameters take (1 a uniform muffle). A pillow
    /// touches a head in one place: see *Loss*.
    pub muffle_spread: f64,
    /// The mass the muffle adds, as a share of the film's own, on the axisymmetric modes; the modes
    /// with nodal diameters take `muffle_spread` of it. 0 for none. It lowers what it touches below
    /// the head's own tuning, `fundamental_hz`.
    pub muffle_mass: f64,
}

/// What every head of one drum is built with: the drum's calibrations and the sample rate.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HeadBuild {
    pub(crate) ratio_limit: f64,
    pub(crate) glide_calibration: f64,
    pub(crate) cascade_rate: f64,
    pub(crate) cascade_top_hz: f64,
    pub(crate) radiation_scale: f64,
    pub(crate) contact_radius: f64,
    /// The microphone's gradient share: 0 hears pressure, ½ is a cardioid.
    pub(crate) mic_gradient: f64,
    pub(crate) open_back: bool,
    pub(crate) sample_rate: f64,
}

#[derive(Debug, Clone, Copy)]
struct Mode {
    rest_omega: f64,
    sigma: f64,
    /// The share of `sigma` that is radiation.
    radiation: f64,
    radius: f64,
    inv_mass: f64,
    /// Film stiffness per unit modal coordinate squared, for the energy estimate: `½·T₀·λ²·norm`.
    energy_weight: f64,
    mean: f64,
    /// The microphone's complex weight (`listening_weight`), real and imaginary parts.
    listen_re: f64,
    listen_im: f64,
    strike: f64,
    omega: f64,
    pole_re: f64,
    pole_im: f64,
    re: f64,
    im: f64,
}

impl Mode {
    fn retune(&mut self, omega: f64, dt: f64) {
        self.omega = omega;
        let (sin, cos) = (omega * dt).sin_cos();
        self.pole_re = self.radius * cos;
        self.pole_im = self.radius * sin;
    }

    fn velocity(&self) -> f64 {
        -self.sigma * self.im + self.omega * self.re
    }
}

/// The microphone's complex weight on one mode at angular frequency `omega`, in metres: its output
/// per unit modal acceleration and air density, `W_r + j·W_i` against the mode's analytic
/// acceleration (`e^{jωt}`). `mic` is the foot's normalised radius and angle on the head's plane
/// and the height above it in metres; `gradient` is the microphone's gradient share.
///
/// **Derived.** The baffled head's pressure is the retarded Rayleigh integral
/// `p = (ρ₀/2π) ∫ a·e^{−jkr}/r dA`; along the head's normal its gradient carries
/// `∂/∂h (e^{−jkr}/r) = −(h/r)(jk + 1/r)·e^{−jkr}/r`, and Euler's equation gives the particle
/// velocity, `ρ₀c·u = −(c/jω)·∂p/∂h`. A microphone of gradient share `g` hears `(1 − g)·p + g·ρ₀c·u`,
/// so each mode's weight is `W = (1/2π) ∫ Ψ·[(1 − g) + g·(h/r)(1 − j·c/(ωr))]·e^{−jkr}/r dA`. For a
/// point source this is the proximity effect `p + g·(c/r)·∫p`. Over a whole head it is much less,
/// because most of the head is far from the microphone; and the retardation keeps a close
/// microphone hearing its own patch of the head where the far patches no longer add up. A midpoint
/// rule on a polar grid fine enough for the mode's circles and diameters; the height keeps the
/// integrand finite.
fn listening_weight(
    shape: &MembraneMode,
    radius: f64,
    mic: (f64, f64, f64),
    omega: f64,
    gradient: f64,
) -> (f64, f64) {
    let rings = 64.max(6 * shape.n as usize + 16);
    let spokes = 96.max(8 * shape.m as usize + 32);
    let (mx, my) = (mic.0 * radius * mic.1.cos(), mic.0 * radius * mic.1.sin());
    let height = mic.2.max(1e-3);
    let k = omega / SPEED_OF_SOUND;
    let (dr, dphi) = (radius / rings as f64, TAU / spokes as f64);
    let (mut re, mut im) = (0.0, 0.0);
    for i in 0..rings {
        let rho = (i as f64 + 0.5) / rings as f64;
        let radial = shape.shape(rho, 0.0);
        let r = rho * radius;
        for j in 0..spokes {
            let phi = (j as f64 + 0.5) * dphi;
            let angular = (f64::from(shape.m) * phi).cos();
            let (x, y) = (r * phi.cos() - mx, r * phi.sin() - my);
            let distance = (x * x + y * y + height * height).sqrt();
            let along = gradient * height / distance;
            // [(1 − g) + g·(h/r)] − j·g·(h/r)·c/(ωr), times e^{−jkr}/r.
            let (a, b) = (
                1.0 - gradient + along,
                -along * SPEED_OF_SOUND / (omega * distance),
            );
            let (sin, cos) = (k * distance).sin_cos();
            let w = radial * angular * r * dr * dphi / distance;
            re += w * (a * cos + b * sin);
            im += w * (b * cos - a * sin);
        }
    }
    (re / TAU, im / TAU)
}

/// The resistance one mode of a baffled head meets from the air it radiates into, N·s/m per unit
/// modal velocity: twice the time-averaged power it radiates at unit peak modal velocity.
///
/// **Derived.** A baffled plane source radiates `P = (ρ₀ck/8π²) ∫_{|κ|<k} |V(κ)|²/√(k² − κ²) d²κ`,
/// only its wavenumbers inside the radiation circle reaching the far field. For
/// `Ψ = J_m(j r/a) cos mφ` the transform is `V = 2π(−i)^m cos(mθ)·H(κ)`, and Lommel's integral gives
/// `H(κ) = ∫₀ᵃ J_m(j r/a) J_m(κr) r dr = j·J_{m+1}(j)·J_m(κa) / ((j/a)² − κ²)`. With `κ = k sin t`
/// the root's singularity goes: `P = (ρ₀ck/2)·c_m·∫₀^{π/2} H(k sin t)²·k sin t dt`, `c_m` being 2π
/// for `m = 0` and π otherwise. Every mode radiates, not only those with a mean displacement: the
/// low-order, many-circled modes lose a snare's ring in about a second, where the diameter-rich
/// ones hardly radiate at all. The first form gave only the axisymmetric modes a piston's
/// resistance (the plan's revision 20).
fn modal_radiation_resistance(shape: &MembraneMode, radius: f64, omega: f64) -> f64 {
    const STEPS: usize = 256;
    let k = omega / SPEED_OF_SOUND;
    let alpha = shape.zero / radius;
    let edge = bessel_j(shape.m + 1, shape.zero);
    let dt = PI / 2.0 / STEPS as f64;
    let mut sum = 0.0;
    for i in 0..STEPS {
        let t = (i as f64 + 0.5) * dt;
        let kappa = k * t.sin();
        let gap = alpha * alpha - kappa * kappa;
        let h = if gap.abs() > 1e-9 * alpha * alpha {
            shape.zero * edge * bessel_j(shape.m, kappa * radius) / gap
        } else {
            radius * radius * edge * edge / 2.0
        };
        sum += h * h * kappa;
    }
    let angular = if shape.m == 0 { TAU } else { PI };
    2.0 * AIR_DENSITY * SPEED_OF_SOUND * k / 2.0 * angular * sum * dt
}

/// The piston air mass per unit area at frequency `hz` for a head of radius `radius` (§3.1).
fn air_surface_density(radius: f64, hz: f64) -> f64 {
    let whole = 8.0 / 3.0 * AIR_DENSITY * radius / PI;
    let corner = SPEED_OF_SOUND / (4.0 * PI * radius);
    if hz <= corner {
        whole
    } else {
        whole * (corner / hz).powi(2)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Head {
    modes: Vec<Mode>,
    /// Indices of the axisymmetric modes: the only ones pressure reaches.
    axisymmetric: Vec<usize>,
    strike_table: Vec<f64>,
    area: f64,
    glide_coeff: f64,
    glide_ratio: f64,
    /// Berger's constant without calibration, for the cascade's measure of stretch, and the rate.
    berger_coeff: f64,
    cascade_rate: f64,
    /// Each mode's cascade partner: the mode nearest twice its frequency, if one is close.
    cascade_targets: Vec<Option<usize>>,
    /// Each mode's angular order and Bessel zero, so a later contact point can be tabulated.
    shape_params: Vec<(u32, f64)>,
    dt: f64,
}

impl Head {
    /// Build a head. Allocates and evaluates Bessel functions: never on the audio thread.
    ///
    /// `mic` is the microphone's position over the head: normalised radius and angle of its foot on
    /// the head's plane, and its height above that plane in metres. `contact_radius` is the stick's
    /// footprint, normalised, over which strike gains are averaged.
    pub(crate) fn new(setup: HeadSetup, build: &HeadBuild, mic: (f64, f64, f64)) -> Self {
        let HeadBuild {
            ratio_limit,
            glide_calibration,
            cascade_rate,
            cascade_top_hz,
            radiation_scale,
            contact_radius,
            mic_gradient,
            open_back,
            sample_rate,
        } = *build;
        let dt = 1.0 / sample_rate;
        let head = setup.head;
        let r = head.radius_m;
        let sigma_film = head.surface_density;
        let area = PI * r * r;
        // More modes than the limit are built, because the air mass pulls them down into it.
        let shapes: Vec<MembraneMode> = membrane_modes(&head, ratio_limit * 1.6);
        let lambda01 = shapes[0].lambda_sq;
        let target = setup.fundamental_hz;
        let rest_tension =
            (TAU * target).powi(2) * (sigma_film + air_surface_density(r, target)) / lambda01;

        // The film's density as a mode feels it, with the muffle's mass where it touches.
        let film = |shape: &MembraneMode| {
            let share = if shape.m == 0 {
                1.0
            } else {
                setup.muffle_spread
            };
            sigma_film * (1.0 + setup.muffle_mass * share)
        };
        // Each mode's frequency with its air mass: ω² = T₀λ²/(σ + σ_air(f)), solved by fixed point.
        let loaded_hz = |shape: &MembraneMode| {
            let sigma = film(shape);
            let mut hz = (rest_tension * shape.lambda_sq / sigma).sqrt() / TAU;
            for _ in 0..40 {
                hz = (rest_tension * shape.lambda_sq / (sigma + air_surface_density(r, hz))).sqrt()
                    / TAU;
            }
            hz
        };
        let hz_11 = shapes
            .iter()
            .find(|s| s.m == 1 && s.n == 1)
            .map_or(target * 1.6, &loaded_hz);
        let (sigma_low, sigma_high) = (
            T60_RATE / setup.loss_t60_low_s,
            T60_RATE / setup.loss_t60_high_s,
        );
        let b = (sigma_high - sigma_low) / (HIGH_ANCHOR_HZ.powi(2) - hz_11.powi(2));
        let a = sigma_low - b * hz_11.powi(2);
        let muffle = if setup.muffle_t60_s.is_finite() {
            T60_RATE / setup.muffle_t60_s
        } else {
            0.0
        };

        let limit_hz = (target * ratio_limit).min(0.45 * sample_rate);
        let mut kept: Vec<(MembraneMode, f64)> = shapes
            .iter()
            .map(|s| (*s, loaded_hz(s)))
            .filter(|(_, hz)| *hz <= limit_hz)
            .collect();
        kept.sort_by(|x, y| x.1.total_cmp(&y.1));

        let modes: Vec<Mode> = kept
            .iter()
            .map(|(shape, hz)| {
                let omega = TAU * hz;
                let mass = (film(shape) + air_surface_density(r, *hz)) * shape.norm;
                let ka = omega / SPEED_OF_SOUND * r;
                let back = if open_back {
                    (ka * ka / 3.0).min(1.0)
                } else {
                    1.0
                };
                // The drum's radiation scale applies to the modes with a mean displacement
                // (`DrumSpec::radiation_scale`); the rest radiate at their own rate.
                let scale = if shape.m == 0 { radiation_scale } else { 1.0 };
                let radiation =
                    scale * back * modal_radiation_resistance(shape, r, omega) / (2.0 * mass);
                let internal = (a + b * hz * hz).max(T60_RATE / LONGEST_T60_S);
                let pillow = if shape.m == 0 {
                    muffle
                } else {
                    muffle * setup.muffle_spread
                };
                let sigma = internal + radiation + pillow;
                let (listen_re, listen_im) = listening_weight(shape, r, mic, omega, mic_gradient);
                let mut mode = Mode {
                    rest_omega: omega,
                    sigma,
                    radiation,
                    radius: (-sigma * dt).exp(),
                    inv_mass: 1.0 / mass,
                    energy_weight: 0.5 * rest_tension * shape.lambda_sq * shape.norm,
                    mean: shape.mean,
                    listen_re,
                    listen_im,
                    strike: 0.0,
                    omega: 0.0,
                    pole_re: 0.0,
                    pole_im: 0.0,
                    re: 0.0,
                    im: 0.0,
                };
                mode.retune(omega, dt);
                mode
            })
            .collect();

        // Strike gains averaged over the stick's footprint: the centre and six points around it.
        let footprint = |shape: &MembraneMode, radius: f64| {
            let mut sum = shape.shape(radius, 0.0);
            for i in 0..6 {
                let angle = i as f64 * PI / 3.0;
                let (x, y) = (
                    radius + contact_radius * angle.cos(),
                    contact_radius * angle.sin(),
                );
                let (rr, phi) = ((x * x + y * y).sqrt(), y.atan2(x));
                sum += if rr < 1.0 { shape.shape(rr, phi) } else { 0.0 };
            }
            sum / 7.0
        };
        let mut strike_table = Vec::with_capacity(STRIKE_TABLE_POINTS * kept.len());
        for point in 0..STRIKE_TABLE_POINTS {
            let radius = point as f64 / (STRIKE_TABLE_POINTS - 1) as f64;
            strike_table.extend(kept.iter().map(|(shape, _)| footprint(shape, radius)));
        }

        let shape_params = kept.iter().map(|(s, _)| (s.m, s.zero)).collect();
        let axisymmetric = modes
            .iter()
            .enumerate()
            .filter(|(_, m)| m.mean != 0.0)
            .map(|(i, _)| i)
            .collect();
        let berger_coeff = head.youngs_modulus * head.thickness_m
            / (TAU * r * r * (1.0 - head.poisson * head.poisson) * rest_tension * rest_tension);
        let glide_coeff = glide_calibration * berger_coeff;
        // A partner within this fraction of the octave takes the cascade; farther, none does.
        const PARTNER_TOLERANCE: f64 = 0.12;
        let cascade_targets = modes
            .iter()
            .map(|source| {
                if source.rest_omega > TAU * cascade_top_hz {
                    return None;
                }
                let octave = 2.0 * source.rest_omega;
                modes
                    .iter()
                    .enumerate()
                    .min_by(|a, b| {
                        (a.1.rest_omega - octave)
                            .abs()
                            .total_cmp(&(b.1.rest_omega - octave).abs())
                    })
                    .filter(|(_, m)| (m.rest_omega / octave - 1.0).abs() < PARTNER_TOLERANCE)
                    .map(|(i, _)| i)
            })
            .collect();

        Self {
            modes,
            axisymmetric,
            strike_table,
            area,
            glide_coeff,
            glide_ratio: 1.0,
            berger_coeff,
            cascade_rate,
            cascade_targets,
            shape_params,
            dt,
        }
    }

    /// Every mode's shape at a point (normalised radius, angle): the weights a contact there uses.
    /// Evaluates Bessel functions; build time only.
    pub(crate) fn weights_at(&self, radius: f64, angle: f64) -> Vec<f64> {
        let r = radius.clamp(0.0, 1.0);
        self.shape_params
            .iter()
            .map(|&(m, zero)| bessel_j(m, zero * r) * (f64::from(m) * angle).cos())
            .collect()
    }

    /// Displacement and velocity (inward positive) at `N` points at once, `weights[k][point]` being
    /// mode `k`'s weight there. One pass over the modes; each point's sums run in mode order, so a
    /// point reads exactly what it would alone.
    pub(crate) fn motions_at<const N: usize>(&self, weights: &[[f64; N]]) -> [(f64, f64); N] {
        let mut motions = [(0.0, 0.0); N];
        for (m, point_weights) in self.modes.iter().zip(weights) {
            let (im, velocity) = (m.im, m.velocity());
            for ((w, v), &k) in motions.iter_mut().zip(point_weights) {
                *w += k * im;
                *v += k * velocity;
            }
        }
        motions
    }

    /// The head's inverse mass at the point whose weights are given: how much velocity a unit
    /// impulse there gives the point, summed over the modes (Σ wₖ² / Mₖ), 1/kg.
    pub(crate) fn inverse_mass_at(&self, weights: &[f64]) -> f64 {
        self.modes
            .iter()
            .zip(weights)
            .map(|(m, &w)| w * w * m.inv_mass)
            .sum()
    }

    pub(crate) fn mode_count(&self) -> usize {
        self.modes.len()
    }

    /// Each explicit mode's angular order and Bessel zero, in mode order.
    /// Each mode's shape averaged over a patch of normalised radius `patch` centred at `(radius,
    /// angle)`: the centre and six points around it, as the stick's footprint is.
    pub(crate) fn patch_gains(&self, radius: f64, angle: f64, patch: f64) -> Vec<f64> {
        let (x0, y0) = (radius * angle.cos(), radius * angle.sin());
        self.shape_params
            .iter()
            .map(|&(m, zero)| {
                let at = |x: f64, y: f64| {
                    let r = x.hypot(y).min(1.0);
                    bessel_j(m, zero * r) * (f64::from(m) * y.atan2(x)).cos()
                };
                let mut sum = at(x0, y0);
                for i in 0..6 {
                    let a = f64::from(i) * PI / 3.0;
                    sum += at(x0 + patch * a.cos(), y0 + patch * a.sin());
                }
                sum / 7.0
            })
            .collect()
    }

    /// The head's inward displacement and velocity through `gains` (`patch_gains`).
    pub(crate) fn patch_motion(&self, gains: &[f64]) -> (f64, f64) {
        self.modes
            .iter()
            .zip(gains)
            .fold((0.0, 0.0), |(w, v), (m, g)| {
                (w + g * m.im, v + g * m.velocity())
            })
    }

    pub(crate) fn shape_params(&self) -> &[(u32, f64)] {
        &self.shape_params
    }

    /// Mode `k`'s displacement now, inward positive, in its modal coordinate.
    pub(crate) fn displacement(&self, k: usize) -> f64 {
        self.modes[k].im
    }

    pub(crate) fn area(&self) -> f64 {
        self.area
    }

    /// The (0,1) mode's current frequency, Hz.
    pub(crate) fn fundamental_now_hz(&self) -> f64 {
        self.modes[0].omega / TAU
    }

    /// The highest explicit mode's rest frequency, Hz.
    pub(crate) fn top_mode_hz(&self) -> f64 {
        self.modes.last().map_or(0.0, |m| m.rest_omega / TAU)
    }

    pub(crate) fn set_strike_point(&mut self, radius: f64) {
        let x = radius.clamp(0.0, 1.0) * (STRIKE_TABLE_POINTS - 1) as f64;
        let lo = (x.floor() as usize).min(STRIKE_TABLE_POINTS - 2);
        let frac = x - lo as f64;
        let n = self.modes.len();
        for (k, mode) in self.modes.iter_mut().enumerate() {
            let a = self.strike_table[lo * n + k];
            let b = self.strike_table[(lo + 1) * n + k];
            mode.strike = a + (b - a) * frac;
        }
    }

    /// Displacement and velocity at the strike point.
    /// How much the strike point's velocity gains per newton-second of force at it: the modes'
    /// `Σ strike²/M`.
    pub(crate) fn strike_admittance(&self) -> f64 {
        self.modes
            .iter()
            .map(|m| m.strike * m.strike * m.inv_mass)
            .sum()
    }

    pub(crate) fn strike_point_motion(&self) -> (f64, f64) {
        self.modes.iter().fold((0.0, 0.0), |(w, v), m| {
            (w + m.strike * m.im, v + m.strike * m.velocity())
        })
    }

    /// Mean displacement and velocity over the head, inward positive.
    /// Each axisymmetric mode, lowest first: its index, rest angular frequency, radiation decay rate,
    /// modal mass and mean displacement per unit coordinate.
    pub(crate) fn radiating_modes(&self) -> Vec<(usize, f64, f64, f64, f64)> {
        self.axisymmetric
            .iter()
            .map(|&i| {
                let m = &self.modes[i];
                (i, m.rest_omega, m.radiation, 1.0 / m.inv_mass, m.mean)
            })
            .collect()
    }

    /// Mode `k`'s velocity per unit coordinate.
    pub(crate) fn mode_velocity(&self, k: usize) -> f64 {
        self.modes[k].velocity()
    }

    pub(crate) fn mean_motion(&self) -> (f64, f64) {
        self.axisymmetric.iter().fold((0.0, 0.0), |(w, v), &i| {
            let m = &self.modes[i];
            (w + m.mean * m.im, v + m.mean * m.velocity())
        })
    }

    /// Advance one sample under a point force at the strike point, a total outward pressure force
    /// over the head, and `extra[k]`, a generalised force on mode k (empty for none), all newtons.
    /// Returns what the microphone hears, as [`Head::kick`] does. A head coupled to another through a force
    /// that depends on both heads' positions (the shell's air) uses [`Head::rotate`] and
    /// [`Head::kick`] instead, so that force can be read between them.
    pub(crate) fn step(
        &mut self,
        point_force: f64,
        pressure_force: f64,
        extra: &[f64],
    ) -> (f64, f64) {
        self.rotate();
        self.kick(point_force, pressure_force, extra)
    }

    /// One sample of every mode's free motion: its own stiffness and loss, no force.
    pub(crate) fn rotate(&mut self) {
        for mode in &mut self.modes {
            let re = mode.pole_re * mode.re - mode.pole_im * mode.im;
            let im = mode.pole_re * mode.im + mode.pole_im * mode.re;
            mode.re = re;
            mode.im = im;
        }
    }

    /// One sample's forces as velocity impulses, after [`Head::rotate`]. Returns what the
    /// microphone hears, in two parts: the modes' motion, and the forces' instantaneous share of the
    /// acceleration (`F/M` through the weights), which the drum smooths (`drum.rs`).
    ///
    /// **Derived:** a position-dependent force must be read from the positions *after* the free
    /// motion (drift, then kick: a symplectic split). Read before it and applied after it, the
    /// force lags the motion by a sample and feeds energy in every cycle. For the shell's air spring
    /// that gain matched an internal loss of 0.7–1 s, so a longer-ringing head grew without bound.
    pub(crate) fn kick(
        &mut self,
        point_force: f64,
        pressure_force: f64,
        extra: &[f64],
    ) -> (f64, f64) {
        let dt = self.dt;
        let (mut heard, mut direct) = (0.0, 0.0);
        for (k, mode) in self.modes.iter_mut().enumerate() {
            let extra = extra.get(k).copied().unwrap_or(0.0);
            // Generalised force over the modal mass; a force impulse F·dt adds F·dt/M of velocity,
            // held as velocity/ω in the phasor's real part (impulse-invariant).
            let push =
                (point_force * mode.strike - pressure_force * mode.mean + extra) * mode.inv_mass;
            mode.re += push * dt / mode.omega;
            // The microphone's complex weight against the analytic acceleration,
            // (σ² − ω² − 2jσω)·(im − j·re); the force's own share, `F/M`, apart.
            let (s, w) = (mode.sigma, mode.omega);
            let (d, e) = (s * s - w * w, 2.0 * s * w);
            heard += mode.listen_re * (d * mode.im - e * mode.re)
                + mode.listen_im * (d * mode.re + e * mode.im);
            direct += mode.listen_re * push;
        }
        (heard, direct)
    }

    /// Once per block of `seconds`: move energy up the cascade, then retune every mode to the tension
    /// the membrane's energy implies (§2.1–2.2).
    pub(crate) fn update(&mut self, seconds: f64) {
        let energy: f64 = self
            .modes
            .iter()
            .map(|m| m.energy_weight * (m.re * m.re + m.im * m.im))
            .sum();
        self.cascade(seconds, self.berger_coeff * energy);
        if self.glide_coeff <= 0.0 {
            return;
        }
        let ratio = (1.0 + self.glide_coeff * energy)
            .sqrt()
            .min(GLIDE_MAX_RATIO);
        if (ratio / self.glide_ratio - 1.0).abs() < GLIDE_EPSILON {
            return;
        }
        self.glide_ratio = ratio;
        let ceiling = 0.45 * TAU / self.dt;
        let dt = self.dt;
        for mode in &mut self.modes {
            // **Derived:** a tension change slow against the mode's period keeps the mode's action
            // E/ω (the adiabatic invariant), so its amplitude goes as ω^(-1/2). Keeping the
            // displacement instead would add energy with every rise, and the energy the glide reads
            // would feed its own rise.
            let omega = (mode.rest_omega * ratio).min(ceiling);
            let scale = (mode.omega / omega).sqrt();
            mode.re *= scale;
            mode.im *= scale;
            mode.retune(omega, dt);
        }
    }

    /// Move `rate · stretch · seconds` of each mode's energy to its octave partner. Energy-conserving:
    /// the source keeps `√(1 − ε)` of its amplitude and the partner's amplitude grows by exactly the
    /// energy moved. A silent partner starts at twice the source's phase, as a second harmonic would.
    fn cascade(&mut self, seconds: f64, stretch: f64) {
        let fraction = (self.cascade_rate * stretch * seconds).min(0.5);
        if fraction <= 1e-12 {
            return;
        }
        let keep = (1.0 - fraction).sqrt();
        for k in 0..self.modes.len() {
            let Some(j) = self.cascade_targets[k] else {
                continue;
            };
            let source = self.modes[k];
            let moved =
                fraction * source.energy_weight * (source.re * source.re + source.im * source.im);
            if moved <= 0.0 {
                continue;
            }
            self.modes[k].re *= keep;
            self.modes[k].im *= keep;
            let target = &mut self.modes[j];
            let power = target.re * target.re + target.im * target.im;
            let added = moved / target.energy_weight;
            if power > 1e-30 {
                let scale = ((power + added) / power).sqrt();
                target.re *= scale;
                target.im *= scale;
            } else {
                let phase = 2.0 * source.im.atan2(source.re);
                let amplitude = added.sqrt();
                target.re = amplitude * phase.cos();
                target.im = amplitude * phase.sin();
            }
        }
    }

    /// An upper bound on what the microphone hears, in the units `kick` returns.
    pub(crate) fn heard_bound(&self) -> f64 {
        self.modes
            .iter()
            .map(|m| {
                m.listen_re.hypot(m.listen_im)
                    * (m.omega * m.omega + m.sigma * m.sigma)
                    * (m.re * m.re + m.im * m.im).sqrt()
            })
            .sum()
    }

    pub(crate) fn park(&mut self) {
        let dt = self.dt;
        for mode in &mut self.modes {
            mode.re = 0.0;
            mode.im = 0.0;
            mode.retune(mode.rest_omega, dt);
        }
        self.glide_ratio = 1.0;
    }

    /// Rest frequency and the film energy the glide reads, per explicit mode, for measurement.
    pub(crate) fn energy_profile(&self) -> Vec<(f64, f64)> {
        self.modes
            .iter()
            .map(|m| {
                (
                    m.rest_omega / TAU,
                    m.energy_weight * (m.re * m.re + m.im * m.im),
                )
            })
            .collect()
    }

    /// Rest frequency and T60 of every explicit mode, for measurement.
    pub(crate) fn mode_table(&self) -> Vec<(f64, f64)> {
        self.modes
            .iter()
            .map(|m| (m.rest_omega / TAU, T60_RATE / m.sigma))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::membrane::membrane_modes;

    const HEAD: HeadSpec = HeadSpec {
        radius_m: 0.1778,
        surface_density: 0.35,
        youngs_modulus: 4.5e9,
        thickness_m: 0.254e-3,
        poisson: 0.38,
    };

    /// At small `ka` an axisymmetric mode radiates as a piston of its own volume velocity,
    /// `ρ₀ω²/(2πc)·(A·mean)²`, and a mode with a diameter, a dipole, radiates far less.
    #[test]
    fn modal_radiation_meets_the_small_piston() {
        let modes = membrane_modes(&HEAD, 2.0);
        let omega = TAU * 40.0;
        let area = PI * HEAD.radius_m * HEAD.radius_m;
        let first = modes.iter().find(|m| m.m == 0 && m.n == 1).unwrap();
        let piston =
            AIR_DENSITY * omega * omega / (TAU * SPEED_OF_SOUND) * (area * first.mean).powi(2);
        let exact = modal_radiation_resistance(first, HEAD.radius_m, omega);
        assert!(
            (exact / piston - 1.0).abs() < 0.02,
            "{exact} against {piston}"
        );
        let dipole = modes.iter().find(|m| m.m == 1 && m.n == 1).unwrap();
        assert!(modal_radiation_resistance(dipole, HEAD.radius_m, omega) < 1e-2 * exact);
    }
}
