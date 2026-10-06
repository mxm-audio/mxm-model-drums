//! One membrane drum: a live striker on the batter head, an optional resonant head coupled to it
//! through the shell's air, the dense residual above the explicit modes, and the close microphone.
//!
//! The voice skeleton is the plan's §4.2 (`plans/plan-mxm-model-drums.md`); every head law is
//! `head.rs`'s.
//!
//! **Two heads (`research:physical-modelling/drum-membranes.md` §4, published form).** The enclosed
//! air is a spring on the heads' mean displacements, which only the axisymmetric modes have. With
//! both heads' displacement counted inward, the pressure rises with their sum, and pushes each head
//! outward with the total force `k_air · (ẑ_batter + ẑ_resonant)`. The spring constant is the
//! adiabatic one for a closed cylinder, `k_air = ρ₀c²πR²/L` (§4.1, **derived**, within about 17 % of
//! a measured snare pair), times a calibration and less a port's relief (a port is **unverified**:
//! no document models it). The pair this makes is the one §4 describes: an in-phase member near the
//! heads' own tunings and an anti-phase one well above, from compressing the air.
//!
//! **A pillow that lets go (derived; `pillow_resistance`, `pillow_stiffness`, 0 in the reference
//! instruments).** The loss by mode shape (`head.rs`) is a pillow linearised: a steady share of every
//! mode's energy each cycle. A real pillow rests against the heads, is pressed when a head bulges into
//! the shell and let go as it swings back: a one-sided spring and dashpot on a patch of each head,
//! `f = −(k·w + R·ẇ)` while `w`, the head's inward travel there plus the pillow's pre-press, is
//! positive, and nothing otherwise — it never pulls. Each cycle it takes a different bite, which a
//! linear loss cannot: Big Rusty's damped takes read their body as noise (0 % tonal at 50–100 Hz,
//! 20–200 ms) where a linearly damped model rang a clean line (97 %). The patch's force reaches each
//! mode through its shape averaged over the patch, as the stick's does.
//!
//! **A filled shell (derived; `shell_fill`, `air_loss_s`, 0 in the reference instruments).** In a
//! porous fill the air's compression gives its heat to the fibres, so it tends from adiabatic to
//! isothermal: the stiffness `γ·p₀` falls towards `p₀` and sound slows by `√γ`, the loudspeaker
//! designer's reason to stuff a box (it acts larger). `shell_fill` blends the ratio of specific heats
//! from 1.4 towards 1; the air spring, the port's shell and the cavity's modes all follow. An 18-inch
//! shell's first axial mode moves from 375 Hz towards 317 Hz, where Big Rusty's damped takes hold
//! their strongest resonance above 300 Hz (300–327 Hz, the model 361–378).
//! A pillow filling part
//! of a kick's shell is a porous absorber: when the heads breathe and compress the air, the air is
//! pumped through its fibres and loses, as the stuffing of a loudspeaker box does; when one head
//! moves in as the other moves out, the air is not compressed and the pillow barely acts. So the
//! shell's pressure gains a lossy part in the compression's rate, `K·(x + τ·ẋ)`, a dashpot on the
//! heads' breathing alone — symmetric, so passive. Without it a pillowed kick's breathing member,
//! held up by the full air spring, rang 11–17 dB over Big Rusty's takes at 100–200 Hz.
//!
//! **The microphone's low cut (chosen per recording; `mic_low_cut_hz`, 0 in the reference
//! instruments).** A microphone and its preamplifier pass no steady pressure: every recording rolls
//! off somewhere below its lowest note. Without it a model's output holds the net push of a head
//! driven into the shell, which no take has (Big Rusty's damped kick: the model's mean 31 dB under
//! its RMS, the takes' 60–70 dB), and its first half-cycle stands as high as the swing back where the
//! takes' stands about 7 dB under it. A second-order Butterworth high-pass on the output; the corner
//! is the recording's.
//!
//! **The port (derived; `port_radius_m`, 0 in the reference instruments).** A hole in the resonant
//! head lets the shell's air out. The air in it moves as one plug of mass `ρ·S·L`, `S` the hole's area
//! and `L` its end corrections (a thin head: 0.85 of the radius inside, flanged, and 0.61 outside), so
//! the pressure in the shell is the air spring's less what the plug has let out,
//! `p = (ρ₀c²/V)·(A·(ẑ_batter + ẑ_resonant) − S·ξ)`, and the plug obeys `ρSL·ξ̈ = S·p − R·ξ̇`. With
//! rigid heads it rings at Helmholtz's `c·√(S/(V·L))`, near 50 Hz for a 24 × 18-inch shell and a
//! 4-inch hole; the heads' give lowers it. The pillow does not touch the air in the port, so its ring
//! outlives the heads'. The static relief it replaces was one number for every frequency. A microphone
//! at the opening hears the plug's volume acceleration as a small source, in the heads' units. The
//! damping ratio `R/(2ρSL·ω)` is chosen: the hole's edge and its radiation both lose.
//!
//! **Radiating together (derived; `mutual_radiation`, off in the reference instruments).** Each
//! head's modes lose their own radiation into a half-space (`head.rs`). Two heads a shell's depth `L`
//! apart also feel each other's field: two sources radiate
//! `R_b·Q_b² + R_r·Q_r² + 2·sinc(kL)·√(R_b·R_r)·Q_b·Q_r` (the two-source law), so like axisymmetric
//! modes on the two heads share a mutual resistance, the last term, and each pushes against the
//! other's velocity. It is symmetric and never more than the heads' own, so the pair stays passive.
//! When the heads breathe, moving in and out together, the drum is one source and that member loses
//! about twice one head's radiation; when one head moves in as the other moves out, the member hardly
//! radiates and rings on its internal loss. Revision 21 built the whole drum as one source and
//! removed it for the snare, whose recordings lose both members alike. A kick's heads are tuned
//! alike, and its recordings hold pairs of lines a few hertz apart, one dying in under a second and
//! the other ringing five to seven (the plan's revision 23).
//!
//! **The head above its explicit modes, at the contact (derived form, calibrated values).** A head
//! cut off at its lowest modes looks, at the strike point, like a light springy patch: a stiff tip
//! bounces off it and rattles. A real head also has its dense upper modes, and at a point they act as
//! a continuum that carries a sharp impact away as waves — a resistance (an infinite membrane's
//! driving-point admittance has a real part; any membrane text). So the patch under the tip yields a
//! little more, `ẇ = F/R`, and recovers as the waves leave, with a short time constant, while the
//! modes keep the slow motion. The energy it absorbs is the energy the dense residual sounds. `R`
//! and the recovery are calibrated to the measured stick force and contact (§6.1).
//!
//! **Upward energy (chosen stand-in).** An averaged tension retunes the modes but does not spread
//! energy upwards; the von Kármán head does, and at high amplitude that gives the attack its
//! noise-like burst and a hard strike its brightness (`research:physical-modelling/drum-membranes.md`
//! §2.4); under the stick, loud strikes stiffen the head locally and shorten the contact (§6.2). Until
//! the nonlinear coupling itself is modelled, the local strain under the tip, `(w/ρ)²` — large under
//! a hard strike whatever the head's tuning, which the head's averaged stretch is not on a tight
//! snare — raises how hard the contact drives the dense residual. Its gain is calibrated to a real
//! wires-off snare's change from soft to hard (the plan's revision table records the fit).
//!
//! **What the close microphone hears (derived; §7 of the research page lists it as unverified).**
//! Each head's modes reach the microphone through their complex weights (`head.rs`,
//! `listening_weight`): the retarded Rayleigh integral over the head, with the microphone's
//! pressure-gradient share taken from the same integral, so the proximity effect (Eargle, *The
//! Microphone Book*, ch. 5) is the whole head's, not a point source's. The first form summed static
//! weights through one low-pass at `c/(2πR)` and added a point-source gradient term `g·(c/r)·∫p`;
//! it heard the asymmetric modes of a close microphone's patch 4–23 dB short (the plan's revision
//! 20) and lifted everything below a few hundred hertz as if the head were a point 4 cm away. The
//! dense residual and the wires' buzz lie above the modes and are heard as pressure.

use crate::cavity::Cavity;
use crate::head::{AIR_DENSITY, Head, HeadBuild, HeadSetup, SPEED_OF_SOUND};
use crate::residual::Residual;
use crate::striker::{Striker, StrikerSpec};
use crate::wires::{WireSetSpec, Wires};

/// Samples between glide updates: a third of a millisecond at 48 kHz, finer than the research
/// page's indistinguishable 0.73 ms (§2.2).
const GLIDE_BLOCK: u32 = 16;
/// Output below this, relative to full scale, with nothing striking, parks the drum.
const PARK_LEVEL: f64 = 1e-7;
/// Top of the residual's bands, Hz, before the sample-rate limit.
const RESIDUAL_TOP_HZ: f64 = 18_000.0;

/// A membrane drum's reference instrument. Every value is chosen, measured-from or calibrated, and
/// the reference instrument's doc comment says which.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumSpec {
    pub batter: HeadSetup,
    pub resonant: Option<HeadSetup>,
    /// Snare wires under the resonant head (`wires.rs`); `None` is snares off, or no snare.
    pub wires: Option<WireSetSpec>,
    /// Shell depth, metres: the enclosed air's length.
    pub shell_depth_m: f64,
    /// Scale on the derived air spring (1 is the closed-cylinder law).
    pub air_spring_scale: f64,
    /// How much of the shell a porous fill (a pillow) takes, 0 to 1 (see *A filled shell*; 0 empty, as
    /// every render before the kick fine-tuning plan): its compression tends from adiabatic to
    /// isothermal, so the air spring softens by up to 1/γ and sound in the shell slows by up to √γ.
    pub shell_fill: f64,
    /// The shell's air loses as it is compressed, seconds (see *A filled shell*; 0 lossless, as every
    /// render before the kick fine-tuning plan): the pressure is the air spring's `K·(x + τ·ẋ)`.
    pub air_loss_s: f64,
    /// A port's relief of the air spring, 0 sealed to 1 open: a static stand-in, used while
    /// `port_radius_m` is 0.
    pub port_relief: f64,
    /// A port in the resonant head as a Helmholtz resonator (see *The port*): its radius, metres (0
    /// keeps the static relief above, as every render before the kick fine-tuning plan), the damping
    /// ratio of its air, and how far the microphone is from its opening, metres (0: not heard).
    pub port_radius_m: f64,
    pub port_damping: f64,
    pub port_heard_m: f64,
    /// Scale on the shell cavity's other air modes (`cavity.rs`; 1 is the derived law, 0 leaves only
    /// the air spring).
    pub cavity_scale: f64,
    /// Scale on each head's derived radiation from its axisymmetric modes (1 is the law, one head
    /// into a half-space). Recorded snares lose both members of their (0,1) pair at nearly the same
    /// rate, as independent heads do. The whole drum as one small source would keep the member whose
    /// heads move together ringing for seconds (the plan's revision 21), so a snare's heads radiate
    /// apart, and whatever else damps that member in a real snare is not modelled; a kick's may
    /// radiate together (`mutual_radiation`).
    pub radiation_scale: f64,
    /// How much of the two heads' mutual radiation acts (0 each head radiates alone, 1 the derived
    /// law): see *Radiating together*. Two heads tuned alike, as a kick's are, radiate as one source
    /// when they breathe and hardly at all when one moves in as the other moves out.
    pub mutual_radiation: f64,
    /// How much of the resonant head the microphone hears against the batter, and of the batter.
    /// Signed: a head heard from its other side through the drum pushes the other way. Heard from
    /// inside, both heads count inward towards the microphone and add; from the front, the resonant
    /// head is near and the batter, moving inward, pushes towards the microphone as the resonant head
    /// moves away from it, so `batter_mix` is negative; from the beater side, `resonant_mix` is.
    pub resonant_mix: f64,
    pub batter_mix: f64,
    /// The microphone is inside the shell: a head moving inward moves towards it, so a strike starts
    /// as a compression. Outside (false), a head pushed into the shell starts as a rarefaction.
    pub mic_inside: bool,
    /// Explicit modes up to this multiple of the batter's fundamental; the residual carries the rest.
    pub mode_ratio_limit: f64,
    /// Scale on Berger's glide constant (§2.4 says fit it down to a measured glide; 0 is linear).
    pub glide_calibration: f64,
    /// The upward cascade's rate, per second per unit of stretch, and the frequency below which modes
    /// send (`head.rs`, *Upward cascade*).
    pub cascade_rate: f64,
    pub cascade_top_hz: f64,
    pub striker: StrikerSpec,
    /// Striker speed at full velocity, m/s.
    pub max_strike_speed: f64,
    /// Default strike point, normalised radius, and the stick's footprint radius, normalised.
    pub strike_radius: f64,
    pub contact_radius: f64,
    /// The microphone's foot on the batter's plane, normalised radius and angle; its height is
    /// `mic_distance_m`. The resonant head is heard from `resonant_mic_distance_m` away.
    pub mic_radius: f64,
    pub mic_angle: f64,
    pub resonant_mic_distance_m: f64,
    /// A pillow resting against both heads, heard as it touches (see *A pillow that lets go*; derived,
    /// 0 resistance and stiffness off, as every render before the kick fine-tuning plan): its
    /// resistance, N·s/m, and stiffness, N/m, while pressed; how far it is pressed at rest, metres;
    /// where it touches, as a normalised radius below the centre; and the patch's normalised radius.
    pub pillow_resistance: f64,
    pub pillow_stiffness: f64,
    pub pillow_preload_m: f64,
    pub pillow_at: f64,
    pub pillow_patch: f64,
    /// Solve the contact within the sample (`striker.rs`, derived): the force and the head's and
    /// the tip's response to it agree, instead of the force reading the head from before its push.
    /// `false` keeps the one-sample loop every render before the kick fine-tuning plan used.
    pub implicit_contact: bool,
    /// How much of the force's instantaneous share the microphone hears (see `tick`; 1 is the derived
    /// law every render before the kick fine-tuning plan used).
    pub direct_share: f64,
    /// Level of the dense residual against the modes.
    pub residual_gain: f64,
    /// Band the force into the residual at 12 dB an octave (`residual.rs`, *The input's skirts*;
    /// derived), so a band takes the force's content there; `false` keeps the 6 dB skirts every
    /// render before the kick fine-tuning plan used.
    pub residual_steep_input: bool,
    /// The batter's pillow damps the dense residual too, as it damps the explicit modes with nodal
    /// diameters (derived; `false` leaves the residual its own loss, as every render before the kick
    /// fine-tuning plan).
    pub residual_muffled: bool,
    /// How much harder a head stretched under the tip feeds the dense residual: its drive is the
    /// contact force times `1 + upward_transfer · (w/ρ)²`, `w` the head's deflection at the strike
    /// point and `ρ` the footprint's radius in metres — the local strain under the stick. A chosen
    /// stand-in for the energy a large-amplitude head spreads upwards (§2.4) and for the local
    /// stiffening Wagner measured (§6.2), so a hard strike is brighter than a soft one.
    pub upward_transfer: f64,
    /// The dense head's resistance at the strike point, N·s/m, and how fast the patch it yields
    /// recovers, seconds: see *The head above its explicit modes, at the contact*.
    pub continuum_resistance: f64,
    pub continuum_recovery_s: f64,
    /// Microphone distance from the head, metres, and its gradient share (0 omni, ½ cardioid).
    pub mic_distance_m: f64,
    pub mic_gradient: f64,
    /// The recording chain's low cut, Hz (see *The microphone's low cut*; 0 none, as every render
    /// before the kick fine-tuning plan).
    pub mic_low_cut_hz: f64,
    pub output_gain: f64,
}

/// The air in a port (*The port*): what it does per unit of its outward travel, and where it is.
#[derive(Debug, Clone, Copy)]
struct Port {
    /// The pressure force on the heads' mean per metre of the plug's outward travel, N/m.
    relief: f64,
    /// The plug's area, m², and its mass, kg.
    area: f64,
    mass: f64,
    /// Its loss, N·s/m.
    resistance: f64,
    /// How the microphone hears the plug's volume acceleration: `1/distance`, 0 when it does not.
    heard: f64,
    /// Outward travel, m, and speed, m/s.
    travel: f64,
    speed: f64,
}

/// A second-order Butterworth high-pass (Bristow-Johnson's *Audio EQ Cookbook*), transposed direct
/// form II, `f64` state: the microphone's low cut.
#[derive(Debug, Clone, Copy)]
struct LowCut {
    b0: f64,
    b1: f64,
    a1: f64,
    a2: f64,
    s1: f64,
    s2: f64,
}

impl LowCut {
    fn new(corner_hz: f64, sample_rate: f64) -> Self {
        let w0 = std::f64::consts::TAU * corner_hz / sample_rate;
        let alpha = w0.sin() * std::f64::consts::FRAC_1_SQRT_2;
        let a0 = 1.0 + alpha;
        Self {
            b0: (1.0 + w0.cos()) / 2.0 / a0,
            b1: -(1.0 + w0.cos()) / a0,
            a1: -2.0 * w0.cos() / a0,
            a2: (1.0 - alpha) / a0,
            s1: 0.0,
            s2: 0.0,
        }
    }

    /// `b2` equals `b0`.
    fn tick(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.s1;
        self.s1 = self.b1 * x - self.a1 * y + self.s2;
        self.s2 = self.b0 * x - self.a2 * y;
        y
    }
}

/// Rest frequency (Hz) and T60 (s) of each explicit mode on one head.
pub type ModeTable = Vec<(f64, f64)>;

/// What the last strike did, for tests and measurement.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StrikeReport {
    /// Samples the tip touched the head.
    pub contact_samples: u32,
    /// Peak contact force, N.
    pub peak_force: f64,
    /// Largest deflection of the head under the tip, metres.
    pub peak_deflection: f64,
}

#[derive(Debug, Clone)]
pub struct MembraneDrum {
    spec: DrumSpec,
    dt: f64,
    batter: Head,
    resonant: Option<Head>,
    wires: Option<Wires>,
    cavity: Option<Cavity>,
    air_spring: f64,
    /// The port as a Helmholtz resonator, when it has a radius.
    port: Option<Port>,
    /// The heads' mutual radiation (`DrumSpec::mutual_radiation`): each pair of like axisymmetric
    /// modes, the batter's and the resonant head's, with its mutual resistance; and the forces it
    /// leaves on each head's modes.
    mutual: Vec<(usize, usize, f64)>,
    /// The forces the heads' mutual radiation and the pillow's touch leave on each head's modes.
    mutual_batter: Vec<f64>,
    mutual_resonant: Vec<f64>,
    /// Each head's mode shapes over the pillow's patch (`pillow_resistance`); empty when it is off.
    pillow_batter: Vec<f64>,
    pillow_resonant: Vec<f64>,
    glide_countdown: u32,
    striker: Striker,
    residual: Residual,
    /// The footprint's radius, metres, and the latest strike-point deflection, metres.
    footprint_m: f64,
    strike_deflection: f64,
    peak_deflection: f64,
    /// The patch the continuum yields under the tip: displacement, and its per-sample recovery.
    patch: f64,
    patch_recovery: f64,
    last_force: f64,
    /// The forces' direct share of what the microphone hears, low-passed, and the low-pass's
    /// per-sample coefficient (see `tick`).
    direct: f64,
    direct_coeff: f64,
    /// The modes' pressure scale, seconds: `R/c`, so a mode near the fundamental keeps the level the
    /// first listening form gave it and the reference instruments' output gains stay comparable.
    listen_scale: f64,
    /// The recording chain's low cut, when it has a corner.
    low_cut: Option<LowCut>,
    idle: bool,
    quiet_samples: u32,
}

impl MembraneDrum {
    /// Build the drum at a sample rate. Allocates and evaluates Bessel functions: never on the audio
    /// thread.
    pub fn new(spec: DrumSpec, sample_rate: f64) -> Self {
        let dt = 1.0 / sample_rate;
        // A drum without a resonant head is open behind its batter.
        let open_back = spec.resonant.is_none();
        let build = HeadBuild {
            ratio_limit: spec.mode_ratio_limit,
            glide_calibration: spec.glide_calibration,
            cascade_rate: spec.cascade_rate,
            cascade_top_hz: spec.cascade_top_hz,
            radiation_scale: spec.radiation_scale,
            contact_radius: spec.contact_radius,
            mic_gradient: spec.mic_gradient,
            open_back,
            sample_rate,
        };
        let make = |setup: HeadSetup, mic: (f64, f64, f64)| Head::new(setup, &build, mic);
        let mut batter = make(
            spec.batter,
            (spec.mic_radius, spec.mic_angle, spec.mic_distance_m),
        );
        batter.set_strike_point(spec.strike_radius);
        let resonant = spec.resonant.map(|setup| {
            make(
                setup,
                (
                    spec.mic_radius,
                    -spec.mic_angle,
                    spec.resonant_mic_distance_m,
                ),
            )
        });
        let wires = match (&resonant, spec.wires) {
            (Some(head), Some(set)) => Some(Wires::new(set, head, sample_rate)),
            _ => None,
        };
        // A fill's share blends γ from air's 1.4 towards the isothermal 1 (*A filled shell*); exactly
        // 1 when the shell is empty, so an empty shell's numbers are the same to the bit.
        let stiffening = if spec.shell_fill > 0.0 {
            (1.4 - 0.4 * spec.shell_fill.clamp(0.0, 1.0)) / 1.4
        } else {
            1.0
        };
        let fill_speed = if stiffening < 1.0 {
            SPEED_OF_SOUND * stiffening.sqrt()
        } else {
            SPEED_OF_SOUND
        };
        let cavity = resonant.as_ref().and_then(|head| {
            (spec.cavity_scale > 0.0).then(|| {
                Cavity::new(
                    spec.batter.head.radius_m,
                    spec.shell_depth_m,
                    &batter,
                    head,
                    spec.cavity_scale,
                    fill_speed,
                    sample_rate,
                )
            })
        });
        let port = (resonant.is_some() && spec.port_radius_m > 0.0).then(|| {
            let area = std::f64::consts::PI * spec.port_radius_m * spec.port_radius_m;
            let length = (0.85 + 0.61) * spec.port_radius_m;
            let mass = AIR_DENSITY * area * length;
            let volume = batter.area() * spec.shell_depth_m.max(1e-3);
            let stiffness = AIR_DENSITY * SPEED_OF_SOUND * SPEED_OF_SOUND / volume * stiffening;
            // The rigid shell's Helmholtz frequency, the damping ratio's reference.
            let omega = SPEED_OF_SOUND * (area / (volume * length)).sqrt();
            Port {
                relief: stiffness * spec.air_spring_scale * batter.area() * area,
                area,
                mass,
                resistance: 2.0 * spec.port_damping.max(0.0) * omega * mass,
                heard: if spec.port_heard_m > 0.0 {
                    1.0 / spec.port_heard_m
                } else {
                    0.0
                },
                travel: 0.0,
                speed: 0.0,
            }
        });
        let air_spring = if resonant.is_some() {
            // A port that is a resonator relieves the spring by its own motion, not a fixed share.
            let relief = if port.is_some() {
                0.0
            } else {
                spec.port_relief.clamp(0.0, 1.0)
            };
            AIR_DENSITY * SPEED_OF_SOUND * SPEED_OF_SOUND * batter.area()
                / spec.shell_depth_m.max(1e-3)
                * spec.air_spring_scale
                * (1.0 - relief)
                * stiffening
        } else {
            0.0
        };

        // Like modes of the two heads, paired lowest first, each pair's mutual resistance
        // `sinc(kL)·√(R_b·R_r)` at the pair's frequency, from each mode's own radiation `R = 2σM`.
        let mutual: Vec<(usize, usize, f64)> = match &resonant {
            Some(head) if spec.mutual_radiation > 0.0 => batter
                .radiating_modes()
                .iter()
                .zip(head.radiating_modes())
                .map(|(b, r)| {
                    let kl = (b.1 * r.1).sqrt() / SPEED_OF_SOUND * spec.shell_depth_m;
                    let sinc = if kl > 1e-9 { kl.sin() / kl } else { 1.0 };
                    let own = (2.0 * b.2 * b.3 * 2.0 * r.2 * r.3).sqrt();
                    (
                        b.0,
                        r.0,
                        spec.mutual_radiation * sinc * own * (b.4 * r.4).signum(),
                    )
                })
                .collect(),
            _ => Vec::new(),
        };
        let touching = spec.pillow_resistance > 0.0 || spec.pillow_stiffness > 0.0;
        let (pillow_batter, pillow_resonant) = match &resonant {
            Some(head) if touching => {
                // Below the centre: the strike point lies at angle 0.
                let angle = -std::f64::consts::FRAC_PI_2;
                (
                    batter.patch_gains(spec.pillow_at, angle, spec.pillow_patch),
                    head.patch_gains(spec.pillow_at, angle, spec.pillow_patch),
                )
            }
            _ => (Vec::new(), Vec::new()),
        };
        let (mutual_batter, mutual_resonant) = match &resonant {
            Some(head) if !mutual.is_empty() || touching => {
                (vec![0.0; batter.mode_count()], vec![0.0; head.mode_count()])
            }
            _ => (Vec::new(), Vec::new()),
        };

        let nyquist_limit = 0.45 * sample_rate;
        let t60_high = spec.batter.loss_t60_high_s;
        // The residual's bands lose energy from the high anchor's T60 at 2 kHz, falling as 1/f above
        // it: a real wires-off snare's 1.6–3.2 and 3.2–6.4 kHz octaves decay in about 0.45 and
        // 0.23 s.
        let own_t60 = move |hz: f64| (t60_high * 2_000.0 / hz).min(t60_high * 4.0);
        // The residual stands for the head's dense upper modes, nearly all with nodal diameters: a
        // pillow damps them as it damps the explicit ones (`muffle_spread` of its loss), when
        // `residual_muffled` says so. Loss rates add: 1/T60 = 1/T60_own + spread/T60_pillow.
        let pillow = spec.batter.muffle_t60_s;
        let pillow_rate = if spec.residual_muffled && pillow.is_finite() {
            spec.batter.muffle_spread / pillow
        } else {
            0.0
        };
        let t60_at = move |hz: f64| {
            if pillow_rate > 0.0 {
                1.0 / (1.0 / own_t60(hz) + pillow_rate)
            } else {
                own_t60(hz)
            }
        };
        let direct_coeff = 1.0 - (-std::f64::consts::TAU * batter.top_mode_hz() * dt).exp();
        let residual = Residual::new(
            batter.top_mode_hz().max(spec.batter.fundamental_hz * 2.0),
            RESIDUAL_TOP_HZ.min(nyquist_limit),
            sample_rate,
            spec.residual_gain,
            0.0,
            spec.residual_steep_input,
            t60_at,
        );
        Self {
            spec,
            dt,
            batter,
            resonant,
            wires,
            cavity,
            air_spring,
            port,
            mutual,
            mutual_batter,
            mutual_resonant,
            pillow_batter,
            pillow_resonant,
            glide_countdown: GLIDE_BLOCK,
            striker: Striker::new(spec.striker),
            residual,
            footprint_m: (spec.contact_radius * spec.batter.head.radius_m).max(1e-4),
            strike_deflection: 0.0,
            peak_deflection: 0.0,
            patch: 0.0,
            last_force: 0.0,
            patch_recovery: (-dt / spec.continuum_recovery_s.max(1e-6)).exp(),
            direct: 0.0,
            direct_coeff,
            listen_scale: spec.batter.head.radius_m / SPEED_OF_SOUND,
            low_cut: (spec.mic_low_cut_hz > 0.0)
                .then(|| LowCut::new(spec.mic_low_cut_hz.min(0.45 * sample_rate), sample_rate)),
            idle: true,
            quiet_samples: 0,
        }
    }

    pub fn spec(&self) -> &DrumSpec {
        &self.spec
    }

    /// Explicit modes on the batter and on the resonant head.
    pub fn mode_counts(&self) -> (usize, usize) {
        (
            self.batter.mode_count(),
            self.resonant.as_ref().map_or(0, Head::mode_count),
        )
    }

    /// Air modes of the shell cavity coupled to the heads (`cavity.rs`).
    pub fn cavity_mode_count(&self) -> usize {
        self.cavity.as_ref().map_or(0, Cavity::mode_count)
    }

    /// Bands in the dense residual.
    pub fn residual_band_count(&self) -> usize {
        self.residual.band_count()
    }

    /// Rest frequency and T60 of the batter's explicit modes, and of the resonant head's.
    pub fn mode_tables(&self) -> (ModeTable, ModeTable) {
        (
            self.batter.mode_table(),
            self.resonant
                .as_ref()
                .map_or_else(Vec::new, Head::mode_table),
        )
    }

    /// Rest frequency and glide energy (J) per batter mode now, for measurement.
    pub fn batter_energy_profile(&self) -> ModeTable {
        self.batter.energy_profile()
    }

    pub fn is_idle(&self) -> bool {
        self.idle
    }

    /// Move the strike point (normalised radius). A new point changes only the next strike: the
    /// modes' gains are applied at their inputs.
    pub fn set_strike_point(&mut self, radius: f64) {
        self.batter.set_strike_point(radius);
    }

    /// Strike at `velocity` ∈ [0, 1]. The head may still be moving: the tip meets it where it is.
    pub fn strike(&mut self, velocity: f64) {
        let speed = velocity.clamp(0.0, 1.0) * self.spec.max_strike_speed;
        if speed <= 0.0 {
            return;
        }
        let (position, _) = self.batter.strike_point_motion();
        self.striker.launch(position, speed, self.dt);
        self.peak_deflection = 0.0;
        self.idle = false;
        self.quiet_samples = 0;
    }

    pub fn last_strike(&self) -> StrikeReport {
        StrikeReport {
            contact_samples: self.striker.last_contact_samples,
            peak_force: self.striker.peak_force,
            peak_deflection: self.peak_deflection,
        }
    }

    /// What the snare wires have done since the drum was built or last reset.
    pub fn wire_report(&self) -> Option<crate::wires::WireReport> {
        self.wires.as_ref().map(|w| w.report)
    }

    /// The batter's (0,1) frequency now, Hz: the glide as it stands.
    pub fn fundamental_now_hz(&self) -> f64 {
        self.batter.fundamental_now_hz()
    }

    /// The contact force the last sample applied, N, and what it drove the dense residual with: for
    /// measurement.
    pub fn contact_now(&self) -> (f64, f64) {
        let strain = (self.strike_deflection / self.footprint_m).powi(2);
        (
            self.last_force,
            self.last_force * (1.0 + self.spec.upward_transfer * strain),
        )
    }

    /// Silence everything at once: panic, not a musical gesture.
    pub fn reset(&mut self) {
        self.park();
        self.striker.reset();
    }

    fn park(&mut self) {
        self.batter.park();
        if let Some(head) = &mut self.resonant {
            head.park();
        }
        if let Some(wires) = &mut self.wires {
            wires.park();
        }
        if let Some(cavity) = &mut self.cavity {
            cavity.park();
        }
        if let Some(port) = &mut self.port {
            port.travel = 0.0;
            port.speed = 0.0;
        }
        if let Some(cut) = &mut self.low_cut {
            cut.s1 = 0.0;
            cut.s2 = 0.0;
        }
        self.patch = 0.0;
        self.last_force = 0.0;
        self.direct = 0.0;
        self.residual.clear();
        self.idle = true;
        self.quiet_samples = 0;
    }

    /// Render one sample.
    pub fn tick(&mut self) -> f32 {
        if self.idle {
            return 0.0;
        }
        let dt = self.dt;
        let force = if self.striker.is_active() {
            let (position, velocity) = self.batter.strike_point_motion();
            self.strike_deflection = position + self.patch;
            self.peak_deflection = self.peak_deflection.max(self.strike_deflection);
            let resistance = self.spec.continuum_resistance.max(1e-9);
            let force = if self.spec.implicit_contact {
                // At the end of the sample the patch has recovered and yielded `f·dt/R`, moving at
                // its recovery plus `f/R`, and the modes have taken `f·dt·Σ strike²/M`.
                let recovered = self.patch * self.patch_recovery;
                self.striker.step_implicit(
                    position + recovered,
                    velocity + (recovered - self.patch) / dt,
                    dt / resistance,
                    1.0 / resistance + dt * self.batter.strike_admittance(),
                    dt,
                )
            } else {
                // The patch's velocity is last sample's force over the resistance (the loop's
                // delay).
                let patch_velocity = self.last_force / resistance;
                self.striker
                    .step(position + self.patch, velocity + patch_velocity, dt)
            };
            self.patch = self.patch * self.patch_recovery
                + force / self.spec.continuum_resistance.max(1e-9) * dt;
            force
        } else {
            0.0
        };

        let mut wire_force = 0.0;
        let heard = match &mut self.resonant {
            Some(resonant) => {
                // Both heads' and the wires' free motion first, then the shell's air and the wires'
                // contact from the positions it leaves, then every force (head.rs `kick`, wires.rs
                // `step`: read before the motion, a coupling force lags it by a sample and feeds energy
                // in).
                self.batter.rotate();
                resonant.rotate();
                let (forces, total) = match &mut self.wires {
                    Some(wires) => {
                        wires.drift();
                        wires.step(resonant)
                    }
                    None => (&[][..], 0.0),
                };
                wire_force = total;
                let breathing = self.batter.mean_motion().1 + resonant.mean_motion().1;
                let loss = if self.spec.air_loss_s > 0.0 {
                    self.air_spring * self.spec.air_loss_s * breathing
                } else {
                    0.0
                };
                let pressure_force = loss
                    + match &self.port {
                        Some(port) => {
                            self.air_spring
                                * (self.batter.mean_motion().0 + resonant.mean_motion().0)
                                - port.relief * port.travel
                        }
                        None => {
                            self.air_spring
                                * (self.batter.mean_motion().0 + resonant.mean_motion().0)
                        }
                    };
                // Each head's like mode pushes back on the other's through their shared field,
                // read from the velocities the free motion leaves, as the air's forces are.
                if !self.mutual_batter.is_empty() {
                    self.mutual_batter.iter_mut().for_each(|f| *f = 0.0);
                    self.mutual_resonant.iter_mut().for_each(|f| *f = 0.0);
                    for &(b, r, resistance) in &self.mutual {
                        self.mutual_batter[b] -= resistance * resonant.mode_velocity(r);
                        self.mutual_resonant[r] -= resistance * self.batter.mode_velocity(b);
                    }
                }
                // The pillow pushes a head back only while the head presses into it.
                if !self.pillow_batter.is_empty() {
                    let (k, r, pre) = (
                        self.spec.pillow_stiffness,
                        self.spec.pillow_resistance,
                        self.spec.pillow_preload_m,
                    );
                    let push = |w: f64, v: f64| {
                        let pressed = w + pre;
                        if pressed > 0.0 {
                            (-(k * pressed + r * v)).min(0.0)
                        } else {
                            0.0
                        }
                    };
                    let (w, v) = self.batter.patch_motion(&self.pillow_batter);
                    let f = push(w, v);
                    for (m, g) in self.mutual_batter.iter_mut().zip(&self.pillow_batter) {
                        *m += f * g;
                    }
                    let (w, v) = resonant.patch_motion(&self.pillow_resonant);
                    let f = push(w, v);
                    for (m, g) in self.mutual_resonant.iter_mut().zip(&self.pillow_resonant) {
                        *m += f * g;
                    }
                }
                let (batter, resonant) = match &mut self.cavity {
                    Some(cavity) => {
                        // The cavity's other modes read the same positions; the wires' forces join
                        // its forces on the resonant head, and the mutual radiation both heads'.
                        cavity.step(&self.batter, resonant);
                        for (f, w) in cavity.resonant_forces.iter_mut().zip(forces) {
                            *f += w;
                        }
                        for (f, m) in cavity.batter_forces.iter_mut().zip(&self.mutual_batter) {
                            *f += m;
                        }
                        for (f, m) in cavity.resonant_forces.iter_mut().zip(&self.mutual_resonant) {
                            *f += m;
                        }
                        (
                            self.batter
                                .kick(force, pressure_force, &cavity.batter_forces),
                            resonant.kick(0.0, pressure_force, &cavity.resonant_forces),
                        )
                    }
                    None if !self.mutual_batter.is_empty() => {
                        for (m, w) in self.mutual_resonant.iter_mut().zip(forces) {
                            *m += w;
                        }
                        (
                            self.batter.kick(force, pressure_force, &self.mutual_batter),
                            resonant.kick(0.0, pressure_force, &self.mutual_resonant),
                        )
                    }
                    None => (
                        self.batter.kick(force, pressure_force, &[]),
                        resonant.kick(0.0, pressure_force, forces),
                    ),
                };
                let (mix, own) = (self.spec.resonant_mix, self.spec.batter_mix);
                // The plug, driven by the same pressure (force over the head's area times its own),
                // moves after the heads, as the cavity does; heard as inward volume acceleration.
                let port_heard = match &mut self.port {
                    Some(port) => {
                        let pressure = pressure_force / self.batter.area();
                        let accel =
                            (pressure * port.area - port.resistance * port.speed) / port.mass;
                        port.speed += accel * dt;
                        port.travel += port.speed * dt;
                        -port.area * accel * port.heard
                    }
                    None => 0.0,
                };
                (
                    own * batter.0 + mix * resonant.0 + port_heard,
                    own * batter.1 + mix * resonant.1,
                )
            }
            None => {
                let own = self.spec.batter_mix;
                let batter = self.batter.step(force, 0.0, &[]);
                (own * batter.0, own * batter.1)
            }
        };
        let buzz = self.wires.as_mut().map_or(0.0, |w| w.buzz(wire_force));
        // **Derived, chosen corner.** Each mode's acceleration has an instantaneous share, `F/M`, and
        // summed over the modes it is the early pressure a struck membrane gives while the force
        // acts (an infinite membrane's net acceleration is the force over its surface density). A
        // truncated set of modes cannot say what it does above its top mode, and heard sample by
        // sample it passed the stick's first contact step to the microphone as a click 18 dB over
        // any recording's content above 5 kHz (the plan's revision 21). So it is heard through a
        // one-pole low-pass at the top explicit mode.
        self.direct += self.direct_coeff * (heard.1 - self.direct);
        let heard = heard.0 + self.direct * self.spec.direct_share;

        self.last_force = force;
        let strain = (self.strike_deflection / self.footprint_m).powi(2);
        let drive = force * (1.0 + self.spec.upward_transfer * strain);
        // **Derived:** the Rayleigh integral takes the surface's acceleration along its outward
        // normal, towards the listener; the heads count inward as positive, so a head pushed into
        // the shell sounds as a rarefaction first. 46 of 70 recorded snares start that way (the
        // plan's revision 20); the rest are microphones wired the other way round. Inside the
        // shell the heads' inward motion comes towards the microphone.
        let towards = if self.spec.mic_inside { heard } else { -heard };
        let pressure = towards * self.listen_scale + self.residual.tick(drive) + buzz;
        let out = self.spec.output_gain * pressure;
        let out = match &mut self.low_cut {
            Some(cut) => cut.tick(out),
            None => out,
        };

        self.glide_countdown -= 1;
        if self.glide_countdown == 0 {
            self.glide_countdown = GLIDE_BLOCK;
            let block = f64::from(GLIDE_BLOCK) * dt;
            self.batter.update(block);
            if let Some(resonant) = &mut self.resonant {
                resonant.update(block);
            }
        }

        let wires_quiet = self.wires.as_ref().is_none_or(Wires::is_quiet);
        if !self.striker.is_active()
            && self.residual.is_quiet()
            && wires_quiet
            && out.abs() < PARK_LEVEL
        {
            self.quiet_samples += 1;
            if self.quiet_samples >= GLIDE_BLOCK && self.below_park_level() {
                self.park();
            }
        } else {
            self.quiet_samples = 0;
        }
        out as f32
    }

    fn below_park_level(&self) -> bool {
        let resonant = self.resonant.as_ref().map_or(0.0, Head::heard_bound);
        let bound = self.spec.batter_mix.abs() * self.batter.heard_bound()
            + self.spec.resonant_mix.abs() * resonant;
        self.spec.output_gain * bound * self.listen_scale < PARK_LEVEL
    }

    pub fn render(&mut self, out: &mut [f32]) {
        for sample in out {
            *sample = self.tick();
        }
    }
}
