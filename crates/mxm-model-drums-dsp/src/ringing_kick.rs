//! The Ringing kick, `mxm-model-drums`' model 1 (`docs/briefs/mxm-model-drums.md`, Appendix A): the
//! synthesized kick's three wavetables, its animated filter and its click, played by a slot's twenty
//! general controls.
//!
//! **Its reference is tuned.** `reference()` is the tables' patch tuned by listening against
//! Virtuosity's hard kick (`plans/plan-mxm-model-drums-synth-kick.md` revisions 8–10): three waveforms
//! of set overtones under three shared envelopes, with no partial followed on its own, so nothing in
//! it is Roland US 11,127,387's per-partial envelopes. The owner made it the kick's reference and
//! Init (2026-09-30, "almost perfect"; `plans/plan-mxm-model-drums-plugin-v1.md` revision 2), and
//! chose its softest strike made again with the tune read from the recordings (2026-10-09, "No change
//! in pitch with velocity"; `plans/plan-synth-snare.md` revision 12). The fit
//! tool's `export` writes the function's body from the local patch, rounded to six figures, and its
//! `reference` mode checks it against that patch
//! (`examples/model_drums_kick_synth_fit.rs`); nothing else from a recording ships.
//!
//! **Its controls** (the brief's table): each bipolar, −1…1, zero the reference, reaching far past the
//! drum (the owner, 2026-09-30: "It is a creative tool, so range should extend way past real drums").
//! The curves are **chosen**; they become compatibility surface at the first bundle.

use crate::synth_kick::{
    BANK_OFF_DB as OFF, Bank, Body, Broad, Contact, Controls, Noise, Overtone, Ring, SynthKickSpec,
    Table,
};

/// The general controls a slot holds (`c01`…`c20`).
pub const CONTROLS: usize = 20;

/// A time's reach either way: eight times the reference and an eighth.
const TIME_RANGE: f64 = 8.0;
/// A level's reach above the reference, dB. Below zero the level falls in a line to off at −1.
const LEVEL_ABOVE_DB: f64 = 12.0;
/// Tune's reach, semitones: two octaves either way.
const TUNE_SEMITONES: f64 = 24.0;
/// Pitch drop at +1: the glide four times as deep (at −1, none).
const DROP_ABOVE: f64 = 3.0;
/// Velocity at +1: the softest strike's controls reach four times as far (at −1, velocity moves the
/// level alone).
const REACH_ABOVE: f64 = 3.0;

/// The reference's output trim: its hardest strike, alone at 48 kHz with every control at zero, peaks
/// at −1 dBFS, the drum machine's plane. **Measured** by the fit tool's `reference` mode.
pub const OUTPUT_TRIM: f64 = 1.3213;

/// A control's value, zero if it is not a number.
fn at(c: &[f32; CONTROLS], k: usize) -> f64 {
    let x = f64::from(c[k - 1]);
    if x.is_finite() {
        x.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// A time control as a ratio, `8^c`.
fn times(c: f64) -> f64 {
    TIME_RANGE.powf(c)
}

/// A level control as dB: up to +12 at +1; below zero the level itself falls in a line to off.
fn level_db(c: f64) -> f64 {
    if c >= 0.0 {
        LEVEL_ABOVE_DB * c
    } else if c > -1.0 {
        20.0 * (1.0 + c).log10()
    } else {
        f64::NEG_INFINITY
    }
}

/// Above zero `1 + above·c`, below it `1 + c`: none at −1.
fn stretch(c: f64, above: f64) -> f64 {
    if c >= 0.0 { 1.0 + above * c } else { 1.0 + c }
}

/// A slot's general controls as the kick's `Controls`, and how far velocity's own controls reach
/// (the voice's `strike_with`). Every control at zero is the reference exactly; 17–20 move nothing.
#[must_use]
pub fn controls(c: &[f32; CONTROLS]) -> (Controls, f64) {
    let c = |k: usize| at(c, k);
    let decay = times(c(2));
    let controls = Controls {
        tune: TUNE_SEMITONES * c(1),
        mix_db: [level_db(c(8)), level_db(c(10)), level_db(c(12)), 0.0],
        decay: [
            decay * times(c(9)),
            decay * times(c(11)),
            decay * times(c(13)),
            decay,
        ],
        pitch_depth: stretch(c(6), DROP_ABOVE),
        pitch_time: times(c(7)),
        attack: times(c(4)),
        click_db: level_db(c(14)),
        noise_db: level_db(c(15)),
        noise_decay: decay * times(c(16)),
        tone: times(c(3)),
        ..Controls::default()
    };
    (controls, stretch(c(5), REACH_ABOVE))
}

/// What one control does to the sound, in its own unit: what the panel reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reading {
    /// Semitones.
    Semitones(f64),
    /// A ratio to the reference: a time, a depth, a brightness, the velocity's reach.
    Times(f64),
    /// Decibels against the reference; negative infinity is off.
    Decibels(f64),
    /// The kick does not use the control.
    Unused,
}

/// Control `k`'s (1-based) reading at `c`, the others at zero: taken from [`controls`] itself, so
/// what the panel says cannot drift from what the kick plays.
#[must_use]
pub fn reading(k: usize, c: f32) -> Reading {
    if !(1..=16).contains(&k) {
        return Reading::Unused;
    }
    let mut all = [0.0f32; CONTROLS];
    all[k - 1] = c;
    let (m, reach) = controls(&all);
    match k {
        1 => Reading::Semitones(m.tune),
        2 | 9 => Reading::Times(m.decay[0]),
        3 => Reading::Times(m.tone),
        4 => Reading::Times(m.attack),
        5 => Reading::Times(reach),
        6 => Reading::Times(m.pitch_depth),
        7 => Reading::Times(m.pitch_time),
        8 => Reading::Decibels(m.mix_db[0]),
        10 => Reading::Decibels(m.mix_db[1]),
        11 => Reading::Times(m.decay[1]),
        12 => Reading::Decibels(m.mix_db[2]),
        13 => Reading::Times(m.decay[2]),
        14 => Reading::Decibels(m.click_db),
        15 => Reading::Decibels(m.noise_db),
        _ => Reading::Times(m.noise_decay),
    }
}

/// A level from decibels, as the fit's settings read one: −80 dB and below is off.
fn db(x: f64) -> f64 {
    if x <= -80.0 {
        0.0
    } else {
        10f64.powf(x / 20.0)
    }
}

/// Seconds from milliseconds.
fn ms(x: f64) -> f64 {
    x / 1000.0
}

/// One of a table's overtones: its ratio, its level in dB and its phase.
fn overtone(ratio: f64, level_db: f64, phase: f64) -> Overtone {
    Overtone {
        ratio,
        level: db(level_db),
        phase,
    }
}

/// The Ringing kick's reference, **tuned** (see the module's note); written by the fit tool's
/// `export`. Its first table is the body, its second the second skin, its third the long ring.
#[must_use]
// The tables' Q is the patch's 0.7071, not 1/√2: tuned values stay as the patch holds them.
#[allow(clippy::approx_constant)]
pub fn reference() -> SynthKickSpec {
    let off = SynthKickSpec::default();
    SynthKickSpec {
        body: Body {
            level: 0.0,
            ..off.body
        },
        click: Noise {
            level: db(-37.0),
            hz: 6000.0,
            q: 0.7,
            attack_s: 0.0,
            t60_s: ms(10.0),
            tail: 0.0,
            tail_s: 1.0,
            vel_level: 0.0,
            vel_hz: 0.0,
        },
        bank: Bank {
            level: db(-6.0),
            broad: Broad {
                level_db: -36.7552,
                slope_db: -0.760003,
                curve_db: -2.09363,
                rise_s: ms(2.55894),
                t60_s: 0.461518,
                tail: 0.000618229,
                tail_s: 1.61388,
                tilt_db: -8.44796,
                tilt_s: ms(43.6712),
            },
            contact: Contact {
                level_db: [
                    OFF, OFF, OFF, OFF, OFF, OFF, OFF, OFF, OFF, -85.684, -85.6824, -85.6817,
                    -85.6842, -85.6843, -85.6852, -85.6864, -85.6899, -85.6963, -85.7052, -78.8656,
                    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, OFF, OFF,
                ],
                t60_s: [
                    5.0, 5.0, 5.0, 5.0, 5.0, 5.0, 5.0, 5.0, 5.0, 4.99989, 4.99992, 4.99993,
                    4.99991, 4.99991, 4.9999, 4.99988, 4.99983, 4.99973, 4.99957, 4.9991, 1.0, 1.0,
                    1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 5.0, 5.0,
                ]
                .map(ms),
                rise_s: ms(20.0),
            },
            rings: [
                Ring {
                    level_db: -33.0284,
                    from_hz: 579.837,
                    to_hz: 447.247,
                    move_s: 0.543984,
                    q: 53.8423,
                    rise_s: ms(11.9857),
                    t60_s: 1.2381,
                    tail: 0.758437,
                    tail_s: 1.23739,
                },
                Ring {
                    level_db: -36.7632,
                    from_hz: 404.946,
                    to_hz: 37.461,
                    move_s: 5.0,
                    q: 2.46245,
                    rise_s: ms(0.465312),
                    t60_s: 0.0188617,
                    tail: 0.000366125,
                    tail_s: 8.0,
                },
                Ring {
                    level_db: -72.442,
                    from_hz: 323.086,
                    to_hz: 35.8704,
                    move_s: 0.0848724,
                    q: 71.1155,
                    rise_s: ms(0.500348),
                    t60_s: 0.0132093,
                    tail: 0.0,
                    tail_s: 0.993361,
                },
                Ring {
                    level_db: OFF,
                    from_hz: 20.0,
                    to_hz: 2277.31,
                    move_s: 5.0,
                    q: 0.5,
                    rise_s: ms(0.5),
                    t60_s: 0.0163115,
                    tail: 0.767396,
                    tail_s: 0.0932788,
                },
            ],
            vel_level: 0.0,
            ..Bank::default()
        },
        tables: [
            Table {
                level: db(-4.6),
                hz: 82.4,
                overtones: [
                    overtone(1.0, 0.0, 0.6125),
                    overtone(1.012, -13.0, 0.0875),
                    overtone(0.881, -21.0, -0.875),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                ],
                step: 1.0 / 256.0,
                drop: 0.09,
                drop_s: ms(141.254),
                drop2: 0.0,
                drop2_s: ms(4.0),
                attack_s: ms(5.0),
                swell: 0.0,
                t60_s: 0.654397,
                tail: 0.225,
                tail_s: 0.8719,
                lp_from_hz: 20_000.0,
                lp_to_hz: 20_000.0,
                lp_s: ms(100.0),
                q: 0.7071,
                vel_level: 0.0,
            },
            Table {
                level: db(-16.75),
                hz: 103.3,
                overtones: [
                    overtone(1.0, 0.0, -1.225),
                    overtone(0.399, -24.2, -0.35),
                    overtone(1.692, -31.2, -0.35),
                    overtone(2.548, -12.4, -0.4375),
                    overtone(5.107, -10.5, -0.0875),
                    overtone(5.439, -5.8, 1.05),
                    overtone(9.93, -19.8, 0.2625),
                    overtone(10.77, -24.1, -1.225),
                ],
                step: 1.0 / 128.0,
                drop: 0.0,
                drop_s: ms(50.0),
                drop2: 0.0,
                drop2_s: ms(4.0),
                attack_s: ms(0.366456),
                swell: 0.0,
                t60_s: 0.0236435,
                tail: 0.3125,
                tail_s: 0.266374,
                lp_from_hz: 12_529.4,
                lp_to_hz: 3557.06,
                lp_s: ms(140.62),
                q: 0.7071,
                vel_level: 0.0,
            },
            Table {
                level: db(-24.8),
                hz: 152.6,
                overtones: [
                    overtone(1.0, 0.0, -0.7875),
                    overtone(0.71, -12.2, 0.0),
                    overtone(0.955, -5.6, 1.925),
                    overtone(1.44, -6.9, 0.9625),
                    overtone(1.922, -29.2, -1.575),
                    overtone(2.531, -19.6, -0.13125),
                    overtone(2.92, -11.9, -0.0875),
                    overtone(4.556, -20.5, -0.7),
                ],
                step: 1.0 / 128.0,
                drop: 0.0,
                drop_s: ms(50.0),
                drop2: 0.0,
                drop2_s: ms(4.0),
                attack_s: ms(3.74568),
                swell: 0.0,
                t60_s: 1.34928,
                tail: 0.4,
                tail_s: 3.86658,
                lp_from_hz: 1298.76,
                lp_to_hz: 238.265,
                lp_s: ms(309.673),
                q: 0.7071,
                vel_level: 0.0,
            },
            Table::default(),
        ],
        velocity: Controls {
            tune: 0.0486137,
            mix_db: [4.5, -3.0, 1.5, 0.0],
            decay: [1.18851, 1.12202, 2.51188, 1.0],
            pitch_depth: 0.9,
            pitch_time: 1.99527,
            attack: 0.76727,
            click_db: -15.0,
            noise_db: -4.5,
            noise_decay: 0.891251,
            tone: 0.550978,
            ..Controls::default()
        },
        low_cut_hz: 0.0,
        seed: 1,
        output_gain: OUTPUT_TRIM,
        ..off
    }
}
