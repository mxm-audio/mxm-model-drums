//! What every model of the catalogue shares (`docs/briefs/mxm-model-drums.md`, Appendix A): a slot's
//! twenty general controls, the curves that turn them into a model's `Controls`, and the reading the
//! panel shows. Each model maps the controls onto its own sound (`ringing_kick`, `twf_snare`). The
//! curves are **chosen**; they became compatibility surface with the first bundle.

use crate::synth_kick::Overtone;

/// The general controls a slot holds (`c01`…`c20`).
pub const CONTROLS: usize = 20;

/// A time's reach either way: eight times the reference and an eighth.
pub(crate) const TIME_RANGE: f64 = 8.0;
/// A level's reach above the reference, dB. Below zero the level falls in a line to off at −1.
pub(crate) const LEVEL_ABOVE_DB: f64 = 12.0;
/// Tune's reach, semitones: two octaves either way.
pub(crate) const TUNE_SEMITONES: f64 = 24.0;
/// Pitch drop at +1: the glide four times as deep (at −1, none).
pub(crate) const DROP_ABOVE: f64 = 3.0;
/// Velocity at +1: the softest strike's controls reach four times as far (at −1, velocity moves the
/// level alone).
pub(crate) const REACH_ABOVE: f64 = 3.0;

/// A control's value, zero if it is not a number.
pub(crate) fn at(c: &[f32; CONTROLS], k: usize) -> f64 {
    let x = f64::from(c[k - 1]);
    if x.is_finite() {
        x.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// A time control as a ratio, `8^c`.
pub(crate) fn times(c: f64) -> f64 {
    TIME_RANGE.powf(c)
}

/// A level control as dB: up to +12 at +1; below zero the level itself falls in a line to off.
pub(crate) fn level_db(c: f64) -> f64 {
    if c >= 0.0 {
        LEVEL_ABOVE_DB * c
    } else if c > -1.0 {
        20.0 * (1.0 + c).log10()
    } else {
        f64::NEG_INFINITY
    }
}

/// Above zero `1 + above·c`, below it `1 + c`: none at −1.
pub(crate) fn stretch(c: f64, above: f64) -> f64 {
    if c >= 0.0 { 1.0 + above * c } else { 1.0 + c }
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
    /// The model does not use the control.
    Unused,
}

/// A level from decibels, as the fit's settings read one: −80 dB and below is off.
pub(crate) fn db(x: f64) -> f64 {
    if x <= -80.0 {
        0.0
    } else {
        10f64.powf(x / 20.0)
    }
}

/// Seconds from milliseconds.
pub(crate) fn ms(x: f64) -> f64 {
    x / 1000.0
}

/// One of a table's overtones: its ratio, its level in dB and its phase.
pub(crate) fn overtone(ratio: f64, level_db: f64, phase: f64) -> Overtone {
    Overtone {
        ratio,
        level: db(level_db),
        phase,
    }
}
