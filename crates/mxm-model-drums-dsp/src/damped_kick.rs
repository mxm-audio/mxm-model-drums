//! The Damped kick, `mxm-model-drums`' model 5 (`docs/briefs/mxm-model-drums.md`, Appendix A): a
//! pillow-damped 24-inch kick in four wavetables and its animated filter's noise, played by a slot's
//! twenty general controls. Built from Big Rusty's damped kick by the fit tool's `build`; its soft
//! and middle strikes then set by ear (2026-10-09): a softer beater on a soft hit (a rounder, duller
//! start, its long ring and noise no longer lengthened), and a middle strike damped as the
//! recording's is, with the voice's `Middle`. The owner's verdict on the listening page: "good
//! enough".
//!
//! **Its reference.** `reference()` is that patch, written by the fit tool's `export` at eight
//! figures, and checked against the patch by its `reference` mode (`--model damped`); nothing else
//! from a recording ships.
//!
//! **Its controls**: the seven every model shares, then its four tables' levels and decays (the
//! body, its octave overtone, the beater's low push and the shell's ring) and the animated filter's
//! noise. Each is bipolar, −1…1, zero the reference, reaching as far as the Ringing kick's (`model`);
//! 18–20 are unused.

pub use crate::model::{CONTROLS, Reading};
use crate::model::{
    DROP_ABOVE, REACH_ABOVE, TUNE_SEMITONES, at, db, level_db, ms, overtone, stretch, times,
};
use crate::synth_kick::{
    BANK_OFF_DB as OFF, Bank, Body, Broad, Contact, Controls, Middle, Noise, Ring, SynthKickSpec,
    Table,
};

/// The reference's output trim: its hardest strike, alone at 48 kHz with every control at zero, peaks
/// at −1 dBFS, as the other models' do. **Measured** by the fit tool's `reference` mode.
pub const OUTPUT_TRIM: f64 = 1.3107;

/// A slot's general controls as the Damped kick's `Controls`, and how far velocity's own controls
/// reach (the voice's `strike_with`). Every control at zero is the reference exactly.
#[must_use]
pub fn controls(c: &[f32; CONTROLS]) -> (Controls, f64) {
    let c = |k: usize| at(c, k);
    let decay = times(c(2));
    let controls = Controls {
        tune: TUNE_SEMITONES * c(1),
        mix_db: [
            level_db(c(8)),
            level_db(c(10)),
            level_db(c(12)),
            level_db(c(14)),
        ],
        decay: [
            decay * times(c(9)),
            decay * times(c(11)),
            decay * times(c(13)),
            decay * times(c(15)),
        ],
        pitch_depth: stretch(c(6), DROP_ABOVE),
        pitch_time: times(c(7)),
        attack: times(c(4)),
        noise_db: level_db(c(16)),
        noise_decay: decay * times(c(17)),
        tone: times(c(3)),
        ..Controls::default()
    };
    (controls, stretch(c(5), REACH_ABOVE))
}

/// Control `k`'s (1-based) reading at `c`, the others at zero: taken from [`controls`] itself, so
/// what the panel says cannot drift from what the kick plays.
#[must_use]
pub fn reading(k: usize, c: f32) -> Reading {
    if !(1..=17).contains(&k) {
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
        14 => Reading::Decibels(m.mix_db[3]),
        15 => Reading::Times(m.decay[3]),
        16 => Reading::Decibels(m.noise_db),
        _ => Reading::Times(m.noise_decay),
    }
}

/// The Damped kick's reference (see the module's note); written by the fit tool's `export`. Its
/// tables by their lives: the body (70 Hz, 80 ms), its octave (140 Hz), the beater's low push
/// (39 Hz, 130 ms) and the shell's ring (87–186 Hz, 0.3 s); a middle strike at velocity 0.5.
#[must_use]
// The tables' Q is the patch's 0.7071, not 1/√2: built values stay as the patch holds them.
#[allow(clippy::approx_constant)]
pub fn reference() -> SynthKickSpec {
    let off = SynthKickSpec::default();
    SynthKickSpec {
        body: Body {
            level: 0.0,
            ..off.body
        },
        click: Noise {
            level: db(-80.0),
            hz: 1000.0,
            q: 0.70710678,
            attack_s: 0.0,
            t60_s: ms(10.0),
            tail: 0.0,
            tail_s: 1.0,
            vel_level: 0.0,
            vel_hz: 0.0,
        },
        bank: Bank {
            level: db(-5.0),
            broad: Broad {
                level_db: -65.541836,
                slope_db: -14.168687,
                curve_db: -3.8234769,
                rise_s: ms(22.050305),
                t60_s: 0.20222027,
                tail: 0.0,
                tail_s: 1.592685,
                tilt_db: -17.892031,
                tilt_s: ms(42.668485),
            },
            contact: Contact {
                level_db: [
                    OFF, OFF, OFF, OFF, OFF, OFF, OFF, OFF, OFF, -90.124101, -69.874459,
                    -89.626271, -89.396094, -89.271932, -88.950726, -72.834567, -20.0, -20.0,
                    -8.2298708, -41.384365, -6.4724792, 0.0, -5.3575296, -20.0, -5.0, -20.0, -20.0,
                    -20.0, -20.0, 0.0, OFF, OFF,
                ],
                t60_s: [
                    10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 4.9905557, 5.4363453,
                    4.9958503, 4.9983691, 4.9996869, 4.9960536, 4.9848394, 1.0, 1.0, 30.0,
                    21.350553, 17.164286, 3.0548294, 9.2886815, 2.2511718, 2.7868792, 1.6615523,
                    1.3574093, 1.2589684, 1.178843, 2.450713, 10.0, 10.0,
                ]
                .map(ms),
                rise_s: ms(20.0),
            },
            rings: [
                Ring {
                    level_db: -37.812177,
                    from_hz: 550.55613,
                    to_hz: 40.081186,
                    move_s: 0.067976777,
                    q: 5.6030186,
                    rise_s: ms(0.63095734),
                    t60_s: 0.27162674,
                    tail: 0.05,
                    tail_s: 1.0324863,
                },
                Ring {
                    level_db: -64.057044,
                    from_hz: 3148.7357,
                    to_hz: 2506.5147,
                    move_s: 1.1822279,
                    q: 1.9272839,
                    rise_s: ms(1.0),
                    t60_s: 1.2321058,
                    tail: 0.0,
                    tail_s: 8.0,
                },
                Ring {
                    level_db: -46.476606,
                    from_hz: 8508.7852,
                    to_hz: 100.60277,
                    move_s: 0.064344178,
                    q: 2.0012206,
                    rise_s: ms(2.5118864),
                    t60_s: 0.003,
                    tail: 0.054882249,
                    tail_s: 2.6842412,
                },
                Ring {
                    level_db: OFF,
                    from_hz: 500.0,
                    to_hz: 500.0,
                    move_s: 0.1,
                    q: 10.0,
                    rise_s: ms(0.01),
                    t60_s: 0.3,
                    tail: 3.020075e-14,
                    tail_s: 1.0,
                },
            ],
            vel_level: 0.0,
            ..Bank::default()
        },
        tables: [
            Table {
                level: db(0.0),
                hz: 70.365595,
                overtones: [
                    overtone(1.0, 0.0, -2.9813577),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                ],
                step: 1.0 / 256.0,
                drop: 0.05,
                drop_s: ms(42.069757),
                drop2: 0.0,
                drop2_s: ms(4.0),
                attack_s: ms(1.1680845),
                swell: 0.0,
                t60_s: 0.079552607,
                tail: 0.1,
                tail_s: 0.056764002,
                lp_from_hz: 20_000.0,
                lp_to_hz: 20_000.0,
                lp_s: ms(65.320801),
                q: 0.70710678,
                vel_level: 0.0,
            },
            Table {
                level: db(-16.25469),
                hz: 139.77602,
                overtones: [
                    overtone(1.0, 0.0, 0.86051813),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                ],
                step: 1.0 / 256.0,
                drop: 0.0,
                drop_s: ms(50.0),
                drop2: 0.0,
                drop2_s: ms(4.0),
                attack_s: ms(0.85610247),
                swell: 0.0,
                t60_s: 0.093657329,
                tail: 0.0,
                tail_s: 0.072666756,
                lp_from_hz: 16_827.903,
                lp_to_hz: 14_158.916,
                lp_s: ms(80.821285),
                q: 0.70710678,
                vel_level: 0.0,
            },
            Table {
                level: db(-3.8579554),
                hz: 38.8,
                overtones: [
                    overtone(1.0, 0.0, 0.74049306),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                ],
                step: 1.0 / 256.0,
                drop: 0.0,
                drop_s: ms(50.0),
                drop2: 0.0,
                drop2_s: ms(4.0),
                attack_s: ms(1.3644213),
                swell: 0.0,
                t60_s: 0.13392591,
                tail: 0.0,
                tail_s: 0.13392591,
                lp_from_hz: 16_827.903,
                lp_to_hz: 7096.2678,
                lp_s: ms(42.66807),
                q: 0.70710678,
                vel_level: 0.0,
            },
            Table {
                level: db(-21.017388),
                hz: 86.825024,
                overtones: [
                    overtone(1.0, 0.0, 3.01945),
                    overtone(1.2951284, -16.915424, -1.0805766),
                    overtone(1.630691, -21.54142, 2.0679018),
                    overtone(2.1405689, -16.483864, -1.5100026),
                    overtone(1.6608723, -20.38564, 1.3913325),
                    overtone(0.58180848, -30.022838, 1.6340088),
                    overtone(0.65716333, -30.384461, 1.1101404),
                    overtone(1.827701, -38.171112, -0.33721727),
                ],
                step: 1.0 / 256.0,
                drop: 0.0,
                drop_s: ms(50.0),
                drop2: 0.0,
                drop2_s: ms(4.0),
                attack_s: ms(0.73291144),
                swell: 0.0,
                t60_s: 0.29074746,
                tail: 0.089173443,
                tail_s: 1.7002013,
                lp_from_hz: 20_000.0,
                lp_to_hz: 207.88644,
                lp_s: ms(30.499958),
                q: 0.70710678,
                vel_level: 0.0,
            },
        ],
        velocity: Controls {
            tune: 0.0,
            mix_db: [-1.125, -3.0, 0.75, 0.0],
            decay: [1.8568527, 0.66834392, 1.9912904, 1.0],
            pitch_depth: 0.6,
            pitch_time: 0.44668359,
            attack: 0.12,
            click_db: 0.0,
            noise_db: -6.0,
            noise_decay: 1.0,
            tone: 0.58870402,
            ..Controls::default()
        },
        middle: Middle {
            velocity: 0.5,
            controls: Controls {
                tune: 0.0,
                mix_db: [-0.5625, -1.5, 0.375, 0.0],
                decay: [0.87, 0.81752304, 0.87, 1.0],
                pitch_depth: 0.8,
                pitch_time: 0.66834392,
                attack: 0.34641016,
                click_db: 0.0,
                noise_db: -3.0,
                noise_decay: 1.0,
                tone: 0.7672705,
                ..Controls::default()
            },
        },
        low_cut_hz: 0.0,
        seed: 1,
        output_gain: OUTPUT_TRIM,
        ..off
    }
}
