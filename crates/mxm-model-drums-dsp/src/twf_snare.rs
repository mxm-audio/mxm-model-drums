//! The TWF snare, `mxm-model-drums`' model 4 (`docs/briefs/mxm-model-drums.md`, Appendix A): four
//! wavetables of a snare's heads, its animated filter with the snare wires' buzz, played by a slot's
//! twenty general controls. Built from Virtuosity's wired snare by the fit tool's `build`, no hand
//! step (`plans/plan-synth-snare.md` §3), the owner's verdict on the listening page "good enough"
//! (2026-10-09).
//!
//! **Its reference.** `reference()` is the built patch, written by the fit tool's `export`, rounded to
//! six figures, and checked against the patch by its `reference` mode (`--model snare`); nothing else
//! from a recording ships. Each strike plays new noise (`fresh_noise`): a snare is mostly noise, and
//! a roll must not replay one.
//!
//! **Its controls**: the seven every model shares, then its four tables' levels and decays (by their
//! lives: the strike's crack, the batter head, the shell, the ring), the animated filter's noise and
//! the snares — the wires' level, their fall and how late they return. Each is bipolar, −1…1, zero
//! the reference, reaching as far as the kick's (`model`).

pub use crate::model::{CONTROLS, Reading};
use crate::model::{
    DROP_ABOVE, REACH_ABOVE, TUNE_SEMITONES, at, db, level_db, ms, overtone, stretch, times,
};
use crate::synth_kick::{
    BANK_OFF_DB as OFF, Bank, Body, Broad, Contact, Controls, Noise, Ring, SynthKickSpec, Table,
    Wires,
};

/// The reference's output trim: its hardest strike, alone at 48 kHz with every control at zero, peaks
/// at −1 dBFS, as the kick's does. **Measured** by the fit tool's `reference` mode.
pub const OUTPUT_TRIM: f64 = 1.2010;

/// A slot's general controls as the snare's `Controls`, and how far velocity's own controls reach
/// (the voice's `strike_with`). Every control at zero is the reference exactly.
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
        wires_db: level_db(c(18)),
        wires_decay: decay * times(c(19)),
        wires_delay: times(c(20)),
        ..Controls::default()
    };
    (controls, stretch(c(5), REACH_ABOVE))
}

/// Control `k`'s (1-based) reading at `c`, the others at zero: taken from [`controls`] itself, so
/// what the panel says cannot drift from what the snare plays.
#[must_use]
pub fn reading(k: usize, c: f32) -> Reading {
    if !(1..=CONTROLS).contains(&k) {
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
        17 => Reading::Times(m.noise_decay),
        18 => Reading::Decibels(m.wires_db),
        19 => Reading::Times(m.wires_decay),
        _ => Reading::Times(m.wires_delay),
    }
}

/// The TWF snare's reference, **built** (see the module's note); written by the fit tool's
/// `export`. Its tables by their lives: the strike's crack (340 Hz, 30 ms), the batter head (230 and
/// 306 Hz, swelling), the shell (546 and 391 Hz) and the ring (208–1339 Hz, a quarter second).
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
            level: db(0.0),
            broad: Broad {
                level_db: -41.462879,
                slope_db: 4.9176968,
                curve_db: -2.0687104,
                rise_s: ms(0.63095734),
                t60_s: 0.46710745,
                tail: 0.001427115,
                tail_s: 3.0949979,
                tilt_db: -26.24616,
                tilt_s: ms(2455.8013),
            },
            contact: Contact {
                level_db: [
                    OFF, OFF, OFF, OFF, OFF, OFF, OFF, OFF, OFF, -58.591092, -73.423339, -58.27856,
                    -83.159971, -57.010311, -87.41034, -77.810486, 0.0, 0.0, -5.0, 0.0, 0.0, 0.0,
                    0.0, -20.0, -20.0, 0.0, -10.0, 0.0, -20.0, 0.0, OFF, OFF,
                ],
                t60_s: [
                    10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 7.0151156, 5.9201427,
                    7.0197548, 4.2156126, 4.2166033, 4.2174792, 4.9995357, 1.4051158, 1.4051158,
                    1.1636244, 6.7266991, 4.0907575, 4.9118235, 5.1599615, 2.2139648, 1.9836534,
                    2.2614679, 2.8187318, 1.7199111, 1.2238188, 1.9686784, 10.0, 10.0,
                ]
                .map(ms),
                rise_s: ms(7.1604436),
            },
            rings: [
                Ring {
                    level_db: -46.262021,
                    from_hz: 741.01725,
                    to_hz: 23.070282,
                    move_s: 0.041014712,
                    q: 8.5891444,
                    rise_s: ms(1.2589254),
                    t60_s: 0.38721637,
                    tail: 0.099452482,
                    tail_s: 0.68830767,
                },
                Ring {
                    level_db: OFF,
                    from_hz: 500.0,
                    to_hz: 500.0,
                    move_s: 0.1,
                    q: 10.0,
                    rise_s: ms(0.01),
                    t60_s: 0.3,
                    tail: 1.9105266e-15,
                    tail_s: 1.0,
                },
                Ring {
                    level_db: OFF,
                    from_hz: 500.0,
                    to_hz: 500.0,
                    move_s: 0.1,
                    q: 10.0,
                    rise_s: ms(0.01),
                    t60_s: 0.3,
                    tail: 8.3293283e-16,
                    tail_s: 1.0,
                },
                Ring {
                    level_db: OFF,
                    from_hz: 500.0,
                    to_hz: 500.0,
                    move_s: 0.1,
                    q: 10.0,
                    rise_s: ms(0.01),
                    t60_s: 0.3,
                    tail: 1.9251092e-17,
                    tail_s: 1.0,
                },
            ],
            wires: Wires {
                band: Broad {
                    level_db: -100.74204,
                    slope_db: 40.0,
                    curve_db: -6.3228648,
                    rise_s: ms(2.9791667),
                    t60_s: 0.58809136,
                    tail: 0.0,
                    tail_s: 1.0,
                    tilt_db: -3.6243774,
                    tilt_s: ms(111.34793),
                },
                delay_s: ms(15.0),
            },
            vel_level: 0.0,
        },
        tables: [
            Table {
                level: db(-3.1202922),
                hz: 340.2302,
                overtones: [
                    overtone(1.0, 0.0, 0.72406023),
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
                attack_s: ms(1.8616456),
                swell: 0.0,
                t60_s: 0.028737745,
                tail: 0.1,
                tail_s: 0.083058102,
                lp_from_hz: 20_000.0,
                lp_to_hz: 14_158.916,
                lp_s: ms(100.0),
                q: 0.70710678,
                vel_level: 0.0,
            },
            Table {
                level: db(4.6),
                hz: 230.18895,
                overtones: [
                    overtone(1.0, 0.0, -1.4331681),
                    overtone(1.3309594, -9.5497764, -0.41128699),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                    overtone(1.0, -80.0, 0.0),
                ],
                step: 1.0 / 256.0,
                drop: 0.0125,
                drop_s: ms(42.069757),
                drop2: 0.0,
                drop2_s: ms(4.0),
                attack_s: ms(42.805123),
                swell: 0.40449944,
                t60_s: 0.065152767,
                tail: 0.048354743,
                tail_s: 0.082149204,
                lp_from_hz: 612.74432,
                lp_to_hz: 20_000.0,
                lp_s: ms(34.671592),
                q: 0.70710678,
                vel_level: 0.0,
            },
            Table {
                level: db(-9.836734),
                hz: 545.5009,
                overtones: [
                    overtone(1.0, 0.0, 2.9450063),
                    overtone(0.71711513, -10.505683, 2.2576024),
                    overtone(0.1875653, -48.423217, -2.6233514),
                    overtone(0.1, -51.168941, -1.3618918),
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
                attack_s: ms(0.73291144),
                swell: 0.0,
                t60_s: 0.12844301,
                tail: 0.17492212,
                tail_s: 0.097514868,
                lp_from_hz: 5777.0161,
                lp_to_hz: 924.64861,
                lp_s: ms(26.368529),
                q: 0.70710678,
                vel_level: 0.0,
            },
            Table {
                level: db(-31.340983),
                hz: 208.39638,
                overtones: [
                    overtone(1.0, -4.0, -3.7663583),
                    overtone(1.1906179, 0.0, 1.6053558),
                    overtone(1.0855533, -2.5306287, 0.50506206),
                    overtone(4.0180861, 0.0, -0.079660142),
                    overtone(6.4263905, -9.4662366, -1.2801271),
                    overtone(0.96463943, -9.5805647, -1.9263496),
                    overtone(1.6241124, -8.7577344, 0.093947702),
                    overtone(0.86760224, -9.342339, -0.082178508),
                ],
                step: 1.0 / 256.0,
                drop: 0.025,
                drop_s: ms(70.626877),
                drop2: 0.0,
                drop2_s: ms(4.0),
                attack_s: ms(0.3936901),
                swell: 0.0,
                t60_s: 0.25764778,
                tail: 0.27441995,
                tail_s: 1.0752994,
                lp_from_hz: 2678.473,
                lp_to_hz: 20_000.0,
                lp_s: ms(1.0155307),
                q: 0.70710678,
                vel_level: 0.0,
            },
        ],
        velocity: Controls {
            tune: 0.0,
            mix_db: [-3.0, -1.5, -4.5, 4.5],
            decay: [1.3335214, 1.0, 1.0592537, 0.89125094],
            pitch_depth: 0.9875,
            pitch_time: 1.0,
            attack: 0.7672705,
            click_db: 0.0,
            noise_db: 0.0,
            noise_decay: 1.2589254,
            tone: 1.0,
            wires_db: 5.7488569,
            wires_decay: 0.56631176,
            wires_delay: 0.61730963,
        },
        fresh_noise: true,
        low_cut_hz: 0.0,
        seed: 1,
        output_gain: OUTPUT_TRIM,
        ..off
    }
}
