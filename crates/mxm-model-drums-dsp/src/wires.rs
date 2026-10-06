//! Snare wires: a few wire groups under the resonant head, each a single string mode touching the
//! head at one point, and the buzz their collisions make above the head's explicit modes.
//!
//! The method is `research:physical-modelling/snare-wires.md` §7 in its lean form (§7.9): groups of
//! wires, each reduced to its first mode — Avanzini and Marogna's lumped wire (§7.3) — touching the
//! resonant head through a one-sided power law with a Hunt–Crossley loss (§2.2, §7.4). What the
//! evidence says such a model must keep (§5) is kept by construction:
//!
//! - **The head drives the wires, intermittently.** A group touches only while the head, moving out of
//!   the shell, presses into it; the head throws the wires off and they fly back (§2.3).
//! - **The onset gap** comes from the wires' own flight: the first return after the head launches them
//!   is about half a wire period later (§2.4), not from the air, which crosses the shell in half a
//!   millisecond.
//! - **Groups out of step, and an asymmetric path.** The groups differ in tuning and touch the head
//!   at points off its centre and off its diameter, so each also drives the head's modes with nodal
//!   diameters; with only symmetric drive the wires move together and slap instead of buzzing (§2.8).
//! - **Energy taken from the head**: the contact is lossy, and its force pushes back on the head's
//!   modes (§2.6).
//! - **A bright late band.** The head cannot carry the buzz mode by mode at realtime cost (§2.8); the
//!   collisions' force drives band energies above the head's explicit modes, the energy-storage form
//!   of §7.6 (**derived**; `residual.rs` is the same mechanism for the stick). Only a group's
//!   *re*-contacts drive it: the head's first push, which launches the wires, is one coherent shove
//!   (§2.3, "fairly coherent" until the wires return), and the rattle is the collisions after they fly.
//!   The noise also grows over a group's first returns: the wires strike "almost coherently" at first
//!   and randomise only after a few collisions (§2.3, about 14 ms on Torin's snare), so a return's
//!   share of the drive rises with the returns before it (**chosen**, calibrated with the buzz level).
//!   A group counts again from its first push once it has come to rest.
//!
//! **The buzz, from impacts (chosen stand-in, revision 21).** The contact force's high frequencies drive
//! the buzz bands, and while the wires fly hard that is the rattle. Late in a hit the contacts turn
//! gentle and long and their high frequencies fall faster than the ring, so a snare's buzz fell about
//! 130 dB/s where a recording's falls about 70 and its ring about 60, and it came as steady hiss where
//! the recording's comes in clusters. A real wire's landing is a short, hard impact whatever the ring's
//! size, and what it radiates goes as the impact's energy. So each return from a flight also adds
//! one impulse to the drive, in proportion to its impact speed: its energy follows the ring's, and
//! the returns' irregular timing is the clustering.
//!
//! **Preload (derived).** Wires under the strainer's tension lie on the head, pressed with a force the
//! contact carries at rest. Such a wire leaves the head only when the head moves away faster than the
//! preload can accelerate the wire after it, so it keeps slapping while the head rings with any
//! acceleration above `F_p/m`: at 261 Hz, a ring of a few tens of nanometres. Wires held off by a
//! gap stop once the head moves less than the gap, and a snare's buzz then ended at about 400 ms
//! where recordings' carry on, 2-15 dB louder at 450-600 ms and in clusters (the plan's revision 21).
//! A negative gap is that preload: the contact's compression at rest. The wire, the head and the
//! buzz all take the contact force less its value at rest, so the drum at rest is exactly still, as
//! the static balance of wires and head is, and parks as before.
//!
//! **Deviation from §7.5, stated:** the published update is an explicit scalar-auxiliary-variable
//! scheme. This one is explicit too, with the contact read between the free motion and the kick
//! (`Wires::drift`, `Wires::step`), as the shell's air is, and the contact stiffness chosen so a
//! collision spans several samples. Until revision 21 it closed the loop one sample late, as the
//! stick's contact does; that held while the wires only collided, and fed a limit cycle once they
//! rested on the head. A stability test asked in revision 20 (a slack resonant head): the contact
//! is held inside the loop's limit (`Group::clamp`, `LOSS_FACTOR_MAX`). The SAV scheme remains the
//! full answer.
//!
//! Every constant is **chosen** in the reference instrument: no document measured a snare wire's
//! tension, mass, preload or contact (§6, *Missing*). The Virtuosity snare, recorded with its wires
//! on and off, is the calibration reference.

use crate::head::Head;
use crate::residual::Residual;
use std::f64::consts::{LN_10, TAU};

/// How many wire groups a snare has: §7.9's lean configuration.
pub const WIRE_GROUPS: usize = 4;

/// One group of wires, reduced to its first mode, touching the resonant head at one point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WireGroupSpec {
    /// Where the group touches the resonant head: normalised radius and angle.
    pub radius: f64,
    pub angle: f64,
    /// The group's first mode, Hz, and its effective moving mass at the contact, kg.
    pub frequency_hz: f64,
    pub modal_mass_kg: f64,
    /// The mode's own decay, seconds.
    pub t60_s: f64,
    /// The rest gap between the head and the wires, metres. Negative presses them on: the
    /// strainer's preload, the contact's compression at rest (see *Preload* in the module doc).
    pub gap_m: f64,
}

/// The wire set: its groups, their contact with the head, and the buzz band.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WireSetSpec {
    pub groups: [WireGroupSpec; WIRE_GROUPS],
    /// Contact stiffness `K`, N/m^α, exponent `α`, and Hunt–Crossley loss `μ`, s/m.
    pub contact_stiffness: f64,
    pub contact_exponent: f64,
    pub contact_loss: f64,
    /// The buzz band: its lowest band's floor, its level against the heads, and its slope, dB per
    /// octave (a real snare-on hit's late spectrum centres near 1.4–2 kHz; §2.9 measured about 3 kHz on
    /// another snare).
    pub buzz_low_hz: f64,
    pub buzz_gain: f64,
    pub buzz_tilt_db_per_octave: f64,
    /// How long the buzz band's energy takes to fall 60 dB once the collisions stop, up to 2 kHz;
    /// above it the time shortens as `2 kHz / f`, as a real snare-on hit's upper octaves decay faster
    /// (0.41 s at 1.6–3.2 kHz, 0.27 s at 3.2–6.4 kHz; the plan's revision table).
    pub buzz_t60_s: f64,
    /// The buzz's drive from each landing, N·s per m/s of impact speed (**chosen**; 0 for none): a
    /// wire group returning from a flight adds one sample of `impact_gain · v` to the buzz's drive,
    /// `v` its speed into the head. See *The buzz* in the module doc.
    pub impact_gain: f64,
    /// The impact speed above which a landing adds no more to the buzz, m/s (**chosen**; 0 for no
    /// limit). A wire's slap does not grow without bound with its speed; the first landings off a
    /// freshly struck head are fast, the late ones slow, and only the late ones must follow the ring.
    pub impact_saturation_mps: f64,
    /// Returns after which a group's collisions drive the buzz in full (**chosen**): the first ones
    /// strike almost coherently and randomise only after a few (§2.3), so each return's share of the
    /// drive, force and impact alike, rises with the returns before it.
    pub randomised_after_returns: f64,
}

#[derive(Debug, Clone, Copy)]
struct Group {
    /// Displacement away from the head (out of the shell) and its velocity.
    position: f64,
    velocity: f64,
    /// In contact now, and for how many samples it has been apart from the head.
    touching: bool,
    apart: u32,
    /// Returns from a flight since the group was last at rest.
    returns: u32,
    stiffness: f64,
    damping: f64,
    mass: f64,
    gap: f64,
    /// The compression beyond which the contact law continues as a straight line at its stiffness
    /// there (see `Wires::new`).
    clamp: f64,
    /// The contact force at rest, newtons: the preload of a negative gap, zero for a positive one.
    preload: f64,
}

/// The largest contact stiffness the explicit loop is allowed, as a share of its stability limit
/// `4 m_eff / dt²` (**chosen**: half, for margin against the loss term).
const STIFFNESS_MARGIN: f64 = 0.5;
/// The most the Hunt–Crossley loss may multiply the contact force (**chosen**: with STIFFNESS_MARGIN a
/// quarter of the limit, the multiplied slope stays inside it).
const LOSS_FACTOR_MAX: f64 = 2.0;

/// Energy below which a group is at rest, joules: the park threshold.
const REST_ENERGY: f64 = 1e-18;
/// The shortest separation that counts as a flight, seconds (**chosen**). A real flight lasts
/// milliseconds (§2.4: the first return comes 7–10 ms after the push); the contact loop chatters for
/// a sample or two while the head pushes, and counted as flights those chatters ran the buzz's ramp
/// to full within the push, 10 dB too bright in the first 5 ms (the plan's revision 21).
const MIN_FLIGHT_S: f64 = 0.0005;
/// Top of the buzz band, Hz, before the sample-rate limit.
const BUZZ_TOP_HZ: f64 = 16_000.0;

/// The contact force at a compression: `k·δ^α`, continued as a straight line past the clamp.
fn contact_law(k: f64, a: f64, clamp: f64, compression: f64) -> f64 {
    if compression <= 0.0 {
        0.0
    } else if compression <= clamp {
        k * compression.powf(a)
    } else {
        k * clamp.powf(a) + k * a * clamp.powf(a - 1.0) * (compression - clamp)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Wires {
    spec: WireSetSpec,
    groups: [Group; WIRE_GROUPS],
    /// Head-mode weights at each group's contact point: `weights[g][k]`.
    weights: Vec<Vec<f64>>,
    /// The same weights mode by mode, `contact_weights[k][g]`, so one pass over the head's modes
    /// reads every group's contact point (`Head::motions_at`).
    contact_weights: Vec<[f64; WIRE_GROUPS]>,
    /// The generalised force each head mode feels from the wires this sample.
    generalized: Vec<f64>,
    buzz: Residual,
    /// `MIN_FLIGHT_S` in samples.
    min_flight: u32,
    dt: f64,
    /// Samples with any contact, the largest contact force, and the first contact after the strike's
    /// first separation — for measurement.
    pub(crate) report: WireReport,
}

/// What the wires did since the drum was last struck, for tests and measurement.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WireReport {
    pub contact_samples: u32,
    pub peak_force: f64,
    pub samples: u32,
}

impl Wires {
    /// Build against the resonant head the wires lie under. Allocates; never on the audio thread.
    pub(crate) fn new(spec: WireSetSpec, head: &Head, sample_rate: f64) -> Self {
        let dt = 1.0 / sample_rate;
        let weights: Vec<Vec<f64>> = spec
            .groups
            .iter()
            .map(|g| head.weights_at(g.radius, g.angle))
            .collect();
        let contact_weights = (0..head.mode_count())
            .map(|k| std::array::from_fn(|g| weights[g][k]))
            .collect();
        let mut index = 0;
        let groups = spec.groups.map(|g| {
            let omega = TAU * g.frequency_hz;
            // Amplitude falls 60 dB (a factor 10⁻³) in T60: σ = 3 ln 10 / T60, damping = 2σm.
            let sigma = 3.0 * LN_10 / g.t60_s.max(1e-3);
            // **Derived:** the contact loop is explicit, so it is stable only while
            // the contact's stiffness k·α·δ^(α−1) stays under 4·m_eff/dt², m_eff being the wire
            // group and the head at the contact in series. A slack resonant head lets the wires
            // sink deep enough to pass it (the corpus fit found snares that blew up within 90 ms).
            // Past the compression where the law reaches a safe share of that limit, the force
            // rises in a straight line at that stiffness: unchanged in ordinary playing.
            let inverse = 1.0 / g.modal_mass_kg + head.inverse_mass_at(&weights[index]);
            index += 1;
            let limit = STIFFNESS_MARGIN * 4.0 / (inverse * dt * dt);
            let (k, a) = (spec.contact_stiffness, spec.contact_exponent);
            let clamp = if a > 1.0 {
                (limit / (k * a)).powf(1.0 / (a - 1.0))
            } else {
                f64::INFINITY
            };
            let preload = contact_law(k, a, clamp, (-g.gap_m).max(0.0));
            Group {
                position: 0.0,
                velocity: 0.0,
                touching: false,
                apart: 0,
                returns: 0,
                stiffness: g.modal_mass_kg * omega * omega,
                damping: 2.0 * sigma * g.modal_mass_kg,
                mass: g.modal_mass_kg,
                gap: g.gap_m,
                clamp,
                preload,
            }
        });
        let buzz_t60 = spec.buzz_t60_s;
        let buzz = Residual::new(
            spec.buzz_low_hz,
            BUZZ_TOP_HZ.min(0.45 * sample_rate),
            sample_rate,
            spec.buzz_gain,
            spec.buzz_tilt_db_per_octave,
            false,
            move |hz: f64| buzz_t60 * (2_000.0 / hz).min(1.0),
        );
        Self {
            spec,
            groups,
            weights,
            contact_weights,
            generalized: vec![0.0; head.mode_count()],
            buzz,
            min_flight: (MIN_FLIGHT_S * sample_rate).ceil() as u32,
            dt: 1.0 / sample_rate,
            report: WireReport::default(),
        }
    }

    /// Every group's free flight for one sample. The head's free motion and this come first; then
    /// [`Wires::step`] reads the contact from where both have moved and kicks both with it.
    pub(crate) fn drift(&mut self) {
        let dt = self.dt;
        for group in &mut self.groups {
            group.position += group.velocity * dt;
        }
    }

    /// One sample's contact, after [`Wires::drift`] and the head's own free motion: every group's
    /// contact force from where the head and the group now stand, the groups' velocities kicked, and
    /// the generalised forces on the head's modes returned, with the summed force of the re-contacts,
    /// which drives the buzz.
    ///
    /// **Derived:** a force that depends on both the head's and the wire's positions is read after
    /// their free motion and applied to both (drift, then kick), as the shell's air is (`drum.rs`).
    /// Read before the head moved, the contact lagged a sample: harmless for brief, lossy collisions
    /// across a gap, but wires pressed on by a preload stay in contact, and the lag fed a limit cycle
    /// that held a snare at −33 dB indefinitely (the plan's revision 21).
    pub(crate) fn step(&mut self, head: &Head) -> (&[f64], f64) {
        let dt = self.dt;
        self.generalized.iter_mut().for_each(|f| *f = 0.0);
        let mut total = 0.0;
        let motions = head.motions_at(&self.contact_weights);
        for ((group, weights), (inward, inward_velocity)) in
            self.groups.iter_mut().zip(&self.weights).zip(motions)
        {
            // Out of the shell is positive for both: the head presses into the wires when it moves out.
            let (head_out, head_out_velocity) = (-inward, -inward_velocity);
            let compression = head_out - group.position - group.gap;
            let force = if compression > 0.0 {
                let rate = head_out_velocity - group.velocity;
                let (k, a) = (self.spec.contact_stiffness, self.spec.contact_exponent);
                let elastic = contact_law(k, a, group.clamp, compression);
                // The Hunt–Crossley loss at most doubles the force: past that, the late loop turns
                // the loss into gain (with STIFFNESS_MARGIN's half of the limit, the doubled force's
                // slope still stays inside it).
                (elastic * (1.0 + self.spec.contact_loss * rate).min(LOSS_FACTOR_MAX)).max(0.0)
            } else {
                0.0
            };
            // The wires are pushed out; the head is pushed back in (inward positive). Both take the
            // force less its value at rest, so the preloaded drum at rest is still.
            let moving = force - group.preload;
            let acceleration =
                (moving - group.damping * group.velocity - group.stiffness * group.position)
                    / group.mass;
            group.velocity += acceleration * dt;
            if moving != 0.0 {
                for (f, w) in self.generalized.iter_mut().zip(weights) {
                    *f += moving * w;
                }
            }
            if force > 0.0 {
                let share = |returns: u32| {
                    (f64::from(returns) / self.spec.randomised_after_returns.max(1.0)).min(1.0)
                };
                if !group.touching && group.apart >= self.min_flight {
                    group.returns += 1;
                    // A landing: one impulse in proportion to the speed into the head.
                    let mut impact = (head_out_velocity - group.velocity).max(0.0);
                    let limit = self.spec.impact_saturation_mps;
                    if limit > 0.0 {
                        impact = impact * limit / (impact + limit);
                    }
                    total += self.spec.impact_gain * impact / dt * share(group.returns);
                }
                group.apart = 0;
                if group.returns > 0 {
                    total += moving * share(group.returns);
                }
            } else {
                group.apart = group.apart.saturating_add(1);
            }
            group.touching = force > 0.0;
            let energy = 0.5 * group.mass * group.velocity * group.velocity
                + 0.5 * group.stiffness * group.position * group.position;
            if energy < REST_ENERGY && moving.abs() <= 1e-9 * (1.0 + group.preload) {
                group.returns = 0;
            }
        }
        self.report.samples += 1;
        if total != 0.0 {
            self.report.contact_samples += 1;
            self.report.peak_force = self.report.peak_force.max(total.abs());
        }
        (&self.generalized, total)
    }

    /// The buzz band's sample, driven by the collisions' total force.
    pub(crate) fn buzz(&mut self, total_force: f64) -> f64 {
        self.buzz.tick(total_force)
    }

    /// Every group at rest and the buzz silent.
    pub(crate) fn is_quiet(&self) -> bool {
        self.buzz.is_quiet()
            && self.groups.iter().all(|g| {
                0.5 * g.mass * g.velocity * g.velocity + 0.5 * g.stiffness * g.position * g.position
                    < REST_ENERGY
            })
    }

    pub(crate) fn park(&mut self) {
        for g in &mut self.groups {
            g.position = 0.0;
            g.velocity = 0.0;
            g.touching = false;
            g.apart = 0;
            g.returns = 0;
        }
        self.buzz.clear();
    }
}
