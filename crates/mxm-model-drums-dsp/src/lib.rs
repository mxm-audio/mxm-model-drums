//! Framework-free DSP for `mxm-model-drums`: realistic acoustic drums and percussion. Realism is the
//! goal and physical modelling one of the tools (the owner, 2026-09-29): beside the physically
//! modelled drum below, `synth_kick` is a synthesized kick, tuned against a recording.
//!
//! **The plugin's engine.** `engine` is the sixteen-slot engine the plugin plays; its models are the
//! Ringing kick (`ringing_kick`), the synthesized kick at its tuned reference, the TWF snare
//! (`twf_snare`), built from a recorded snare, and the Damped kick (`damped_kick`), built from a
//! pillowed one; what they share is `model`.
//!
//! **Spike status (plan P1a).** Beside it, this crate holds the impact spike of
//! `plans/plan-mxm-model-drums.md`: one membrane drum voice — a live Hunt–Crossley striker, a batter
//! and an optional resonant head with the air's mass, radiation and internal loss, coupled through the
//! shell's air and its cavity modes, a calibrated tension-modulation glide, a dense residual above
//! the explicit modes, snare wires, and a close microphone — and two reference instruments, a kick and a snare body, reserved in
//! the catalogue until their controls are mapped.
//!
//! Methods come from `research:physical-modelling/physical-modelling-synthesis.md`; no existing
//! physical-modelling implementation was opened.

pub mod bessel;
pub mod capture;
mod cavity;
pub mod damped_kick;
pub mod drum;
pub mod engine;
mod head;
pub mod kit;
pub mod membrane;
pub mod model;
pub mod reference;
mod residual;
pub mod ringing_kick;
mod striker;
/// The TWF voice (the synthesized kick, the TWF snare, the kit's tables and metal), a library of
/// its own since 2026-11-09, `mxm-twf-voice`, shared with mxm-twf-synth: every patch here renders
/// bit-identical through it (`tests/voice_fingerprint.rs`), at no more CPU.
pub mod synth_kick {
    pub use mxm_twf_voice::*;
}
pub mod twf_snare;
pub mod wires;

pub use drum::{DrumSpec, MembraneDrum, ModeTable, StrikeReport};
pub use head::HeadSetup;
pub use membrane::HeadSpec;
pub use striker::StrikerSpec;
pub use synth_kick::{Controls, Metal, MetalBand, Middle, Rattle, SynthKick, SynthKickSpec};
pub use wires::{WIRE_GROUPS, WireGroupSpec, WireReport, WireSetSpec};

/// Slots the instrument holds.
pub const SLOT_COUNT: usize = mxm_drum_engine::SLOT_COUNT;
/// The MIDI note of slot 0 in Kit mode.
pub const FIRST_NOTE: u8 = 36;
/// The MIDI note of slot 15.
pub const LAST_NOTE: u8 = FIRST_NOTE + SLOT_COUNT as u8 - 1;

/// The slot a Kit note strikes.
#[inline]
#[must_use]
pub const fn slot_for_note(note: u8) -> Option<usize> {
    if note >= FIRST_NOTE && note <= LAST_NOTE {
        Some((note - FIRST_NOTE) as usize)
    } else {
        None
    }
}

/// A slot's Kit note.
#[inline]
#[must_use]
pub const fn note_for_slot(slot: usize) -> Option<u8> {
    if slot < SLOT_COUNT {
        Some(FIRST_NOTE + slot as u8)
    } else {
        None
    }
}
