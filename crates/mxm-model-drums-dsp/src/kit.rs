//! A kit's drums and cymbals, models 6 to 21, and their articulations from 22 on
//! (`docs/briefs/mxm-model-drums.md`, Appendix A): each a TWF voice whose ring is a cymbal route's
//! metal — fourteen bands of partials over their noise, each band's level its own curve, a set for
//! each strike read — with four wavetables under it. Built from Big Rusty's kit by the fit tool's
//! cymbal route, some then tuned by hand (`docs/hand-tuning-a-drum.md`); every hit approved by the
//! owner on the listening page (the cymbals 2026-10-12, the drums 2026-10-16, the articulations
//! 2026-10-16, 2026-10-19 and 2026-10-21). Each module's `reference()` is its approved patch exactly, written by
//! the fit's `export-spec`; nothing of a recording ships.
//!
//! **Their controls** are one set: the seven every model shares, then four registers' levels and
//! decays — each a table and a quarter of the metal's bands, lowest first (`Controls::apply`) — and
//! the noise between the metal's partials. Each is bipolar, −1…1, zero the reference, reaching as
//! far as the kick's (`model`).

pub use crate::model::{CONTROLS, Reading};
use crate::model::{DROP_ABOVE, REACH_ABOVE, TUNE_SEMITONES, at, level_db, stretch, times};
use crate::synth_kick::Controls;

/// The controls of theirs that some of them do not play, by number: the hit at one strength, the
/// glide and the noise ([`crate::engine::Model::ignores`]).
pub const VELOCITY: usize = 5;
pub const PITCH_DROP: usize = 6;
pub const PITCH_DECAY: usize = 7;
pub const NOISE: usize = 16;

pub mod china_18;
pub mod china_18_brush;
pub mod china_18_mallet;
pub mod crash_17;
pub mod crash_17_brush;
pub mod crash_17_choke;
pub mod crash_17_mallet;
pub mod crash_17_sizzle;
pub mod crash_17_sizzle_brush;
pub mod crash_17_sizzle_choke;
pub mod crash_17_sizzle_mallet;
pub mod hihat_closed;
pub mod hihat_closed_brush;
pub mod hihat_foot_chick;
pub mod hihat_foot_splash;
pub mod hihat_half_open;
pub mod hihat_open;
pub mod hihat_open_brush;
pub mod hihat_quarter_open;
pub mod kick_24_open;
pub mod ride_19_sizzle;
pub mod ride_19_sizzle_brush;
pub mod ride_19_sizzle_edge;
pub mod ride_19_sizzle_mallet;
pub mod ride_22;
pub mod ride_22_bell;
pub mod ride_22_brush;
pub mod ride_22_edge;
pub mod ride_22_mallet;
pub mod snare_14_a;
pub mod snare_14_b;
pub mod snare_14_brush;
pub mod snare_14_edge;
pub mod snare_14_mallet;
pub mod snare_14_rim_click;
pub mod snare_14_rimshot;
pub mod snare_14_sidestick;
pub mod stack;
pub mod tom_14;
pub mod tom_14_brush;
pub mod tom_14_mallet;
pub mod tom_14_rim_click;
pub mod tom_15;
pub mod tom_15_brush;
pub mod tom_15_mallet;
pub mod tom_15_rim_click;
pub mod tom_18;
pub mod tom_18_brush;
pub mod tom_18_mallet;
pub mod tom_18_rim_click;
pub mod tom_22;
pub mod tom_22_brush;
pub mod tom_22_mallet;
pub mod tom_22_rim_click;

/// A slot's general controls as a kit model's `Controls`, and how far velocity's own controls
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
        tone: times(c(3)),
        ..Controls::default()
    };
    (controls, stretch(c(5), REACH_ABOVE))
}

/// Control `k`'s (1-based) reading at `c`, the others at zero: taken from [`controls`] itself, so
/// what the panel says cannot drift from what the drum plays.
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
        14 => Reading::Decibels(m.mix_db[3]),
        15 => Reading::Times(m.decay[3]),
        _ => Reading::Decibels(m.noise_db),
    }
}
