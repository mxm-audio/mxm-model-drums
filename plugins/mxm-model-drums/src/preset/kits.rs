//! **The fifty factory kits** (the owner, 2026-10-25: "we need 50 presets base on the models that
//! are in the plugin at this time"): their design, the generator that writes their files, and the
//! checks that hold them. After `mxm-drum-machine`'s creative kits (its `src/preset/creative.rs`).
//!
//! **Every kit is on General MIDI's drum map**, the Kit notes 36–51: 36 kick, 37 side stick, 38
//! snare, 39 an accent (the map's clap, which no model is), 40 a second snare, 41 and 43 the floor
//! toms, 45, 47, 48 and 50 the rack toms, 42, 44 and 46 the closed, pedal and open hi-hat, 49 crash,
//! 51 ride; so one beat plays across the bank. A kit may put another sound on a key (a cymbal on a
//! tom's), never another kind on the kick's, the snare's or the hats' keys
//! ([`the_kick_snare_and_hats_keep_their_keys`]). The toms are four toms on six keys, or one drum
//! tuned to six notes. Each kit stores models, levels, pans, choke groups, the controls each key
//! moves, its routes and its LFOs; never outputs or MIDI channels (`Instrument::is_instance_setting`).
//!
//! **Each kit is its own** (the owner, 2026-10-25: "there is not much difference in the drum
//! sounds. They should be much more varied"): its kick and its snare are a model and settings no
//! other kit's come near ([`every_kit_has_its_own_kick_and_snare`]).
//!
//! **The design is written as the panel reads**: a key names its model, its level, its pan, and
//! only the controls it moves, by the panel's own name and in its own unit — semitones for Tune,
//! decibels for a level, times the reference for the rest. [`plain`] finds the stored value from
//! the model's own mapping, so a name the model does not have, a control it ignores or a value past
//! its reach is an error, not a silent slip. [`generated`] lays a kit over Init, and the ignored
//! [`write_the_factory_kits`] writes the files, complete, so a shipped kit never leans on a
//! default; the runs-by-default [`the_shipped_kits_are_their_designs`] builds every file in memory
//! and compares.
//!
//! **The levels are the automix's** ([`level_the_kits`]): each key at its place in its kit's mix,
//! read on a loudness meter ([`loudness`]) — the kick and the snare in front, the toms, hats and
//! cymbals under them as mixing guides place them ([`role_lu`]), as the kit leans ([`Mix`]) — and
//! no key's hardest hit past −1 dBFS.
//!
//! **They choke as a real kit would**: every hi-hat in one group, so the closed hat and the pedal
//! close the open one (`Model::close`), and a cymbal with its own choke beside it shares a group
//! with it.
//!
//! **The bank is rendered on purpose, not by default** (a model's build takes a while in a debug
//! build): the checks named `every_…` render every kit from one shared model library,
//! `cargo test --release -p mxm-model-drums --lib preset::kits::every_ -- --ignored`.

use mxm_model_drums_dsp::SLOT_COUNT;
use mxm_model_drums_dsp::engine::{
    Engine, ModelId, ModelLibrary, ModulationPatch, ROUTES, Route, RouteTarget, SlotPatch,
    TriggerGroup,
};
use mxm_model_drums_dsp::model::{CONTROLS, Reading};
use mxm_part_routing::Destination;
use mxm_preset::{Category, Preset, Value};
use nice_plug::params::Param;
use nice_plug::prelude::util;

use super::FACTORY_FILES;
use crate::editor::{control_name, control_number, model_reading};
use crate::params::{
    AVAILABLE_MODELS, LfoShapeChoice, MxmModelDrumsParams, SourceChoice, at, available, slot_ids,
};

/// Choke groups, the same in every kit: every hi-hat; each cymbal that has a choke beside it, with
/// its choke.
const HATS: u8 = 1;
const CRASH: u8 = 2;
const SIZZLE: u8 = 3;
const CHINA: u8 = 4;

/// One key of a kit. Whatever it does not name stays at Init.
#[derive(Clone, Copy)]
struct Key {
    model: ModelId,
    /// Level, dB: **measured**, where [`level_the_kits`] puts the key, at its place in the kit's
    /// mix ([`places`]); nothing else writes it.
    db: f32,
    pan: f32,
    /// `(control, value)`: the control by its name on the model's panel, the value in the panel's
    /// unit (semitones for Tune, decibels for a level, times the reference for the rest).
    moves: &'static [(&'static str, f32)],
    choke: u8,
    /// `(source, target, amount)`, route slots 1… in order; the target a control's panel name,
    /// `Level` or `Pan`, the amount the route's own (−1…1 of the control's travel).
    routes: &'static [(SourceChoice, &'static str, f32)],
}

const fn k(model: ModelId, db: f32, pan: f32, moves: &'static [(&'static str, f32)]) -> Key {
    Key {
        model,
        db,
        pan,
        moves,
        choke: 0,
        routes: &[],
    }
}

/// A hi-hat: in the hats' choke group.
const fn hat(model: ModelId, db: f32, pan: f32, moves: &'static [(&'static str, f32)]) -> Key {
    k(model, db, pan, moves).choke(HATS)
}

impl Key {
    const fn choke(self, group: u8) -> Self {
        Self {
            choke: group,
            ..self
        }
    }

    const fn routes(self, routes: &'static [(SourceChoice, &'static str, f32)]) -> Self {
        Self { routes, ..self }
    }
}

/// A kit-wide LFO the kit sets, free-running; the others stay at Init.
struct Lfo {
    lfo: usize,
    shape: LfoShapeChoice,
    hz: f32,
}

struct Kit {
    name: &'static str,
    /// How it leans from the usual balance ([`role_lu`]).
    mix: Mix,
    keys: [Key; SLOT_COUNT],
    lfos: &'static [Lfo],
}

/// **A kit's lean from the usual balance**, LU, by group: a rock kit's snare in front, a jazz kit's
/// kick back and its ride and pedal hat up.
#[derive(Clone, Copy)]
struct Mix {
    kick: f32,
    snare: f32,
    toms: f32,
    hats: f32,
    cymbals: f32,
}

/// The usual balance, as it is.
const EVEN: Mix = Mix {
    kick: 0.0,
    snare: 0.0,
    toms: 0.0,
    hats: 0.0,
    cymbals: 0.0,
};

/// What a key plays in its kit, which sets its place in the mix ([`role_lu`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    Kick,
    Snare,
    SecondSnare,
    Rim,
    Tom,
    ClosedHat,
    OpenHat,
    Pedal,
    Crash,
    China,
    Ride,
}

/// A key's role: the kick's key a kick and the snare's a snare, whatever plays them; any other key
/// by its model's kind, a kick there a tom and a snare a second snare.
fn role(slot: usize, model: ModelId) -> Role {
    match slot {
        0 => return Role::Kick,
        2 => return Role::Snare,
        _ => {}
    }
    match model {
        _ if is_snare(model) => Role::SecondSnare,
        M::SNARE_14_SIDESTICK
        | M::SNARE_14_RIM_CLICK
        | M::TOM_14_RIM_CLICK
        | M::TOM_15_RIM_CLICK
        | M::TOM_18_RIM_CLICK
        | M::TOM_22_RIM_CLICK => Role::Rim,
        M::HIHAT_CLOSED | M::HIHAT_CLOSED_BRUSH | M::HIHAT_QUARTER_OPEN => Role::ClosedHat,
        M::HIHAT_OPEN | M::HIHAT_HALF_OPEN | M::HIHAT_OPEN_BRUSH => Role::OpenHat,
        M::HIHAT_FOOT_CHICK | M::HIHAT_FOOT_SPLASH => Role::Pedal,
        M::CRASH_17
        | M::CRASH_17_SIZZLE
        | M::CRASH_17_CHOKE
        | M::CRASH_17_SIZZLE_CHOKE
        | M::CRASH_17_MALLET
        | M::CRASH_17_SIZZLE_MALLET
        | M::CRASH_17_BRUSH
        | M::CRASH_17_SIZZLE_BRUSH => Role::Crash,
        M::CHINA_18 | M::CHINA_18_CHOKE | M::CHINA_18_MALLET | M::CHINA_18_BRUSH | M::STACK => {
            Role::China
        }
        M::RIDE_22
        | M::RIDE_22_BELL
        | M::RIDE_22_EDGE
        | M::RIDE_22_MALLET
        | M::RIDE_22_BRUSH
        | M::RIDE_19_SIZZLE
        | M::RIDE_19_SIZZLE_EDGE
        | M::RIDE_19_SIZZLE_MALLET
        | M::RIDE_19_SIZZLE_BRUSH => Role::Ride,
        // The kicks and the toms.
        _ => Role::Tom,
    }
}

/// **The usual balance**, LU under the kick and the snare, read on [`loudness`]. Mixing guides
/// agree on the order (the owner, 2026-10-25: "how are drums usually mixed"; the sources in
/// `NOTES.md`): the kick and the snare loudest, within a few decibels of each other; the hi-hats
/// next, 6–10 dB under them; the toms, the crashes, the rides and the rest lower still, never over
/// them.
fn role_lu(role: Role) -> f32 {
    match role {
        Role::Kick | Role::Snare => 0.0,
        Role::SecondSnare => -2.0,
        Role::Tom => -3.0,
        Role::Rim => -6.0,
        // The owner, 2026-10-25, of the cymbals 8–10 under and the hats 8 and 12: "The cymbals
        // are still way too loud"; then, of them 14–16 under: "another 4 dB for them"; then,
        // 18–20 under: "cymbals are generally still 6 db too loud in the presets", and "when i
        // say cymbals I also meant the hihats sounds": every cut the hats' too.
        Role::ClosedHat | Role::OpenHat => -24.0,
        Role::Pedal => -28.0,
        Role::Crash => -24.0,
        Role::China => -25.0,
        Role::Ride => -26.0,
    }
}

/// A role's lean in `mix`, LU.
fn lean(mix: &Mix, role: Role) -> f32 {
    match role {
        Role::Kick => mix.kick,
        Role::Snare | Role::SecondSnare | Role::Rim => mix.snare,
        Role::Tom => mix.toms,
        Role::ClosedHat | Role::OpenHat | Role::Pedal => mix.hats,
        Role::Crash | Role::China | Role::Ride => mix.cymbals,
    }
}

/// Where a kit's kick and snare sit, LUFS at [`VELOCITY`]: about as loud as the recorded kick and
/// snare play with their hardest hits at −1 dBFS ([`print_the_models`]).
const ANCHOR_LUFS: f64 = -26.0;

type M = ModelId;

/// Where each key sits, from the drummer's seat: the hats and the crash to the left, the ride and
/// the floor toms to the right, the rack toms between.
const P_MID: f32 = 0.0;
const P_STICK: f32 = -0.08;
const P_SNARE2: f32 = 0.08;
const P_HAT: f32 = -0.35;
const P_T50: f32 = -0.35;
const P_T48: f32 = -0.2;
const P_T47: f32 = -0.05;
const P_T45: f32 = 0.12;
const P_T43: f32 = 0.3;
const P_T41: f32 = 0.45;
const P_CRASH: f32 = -0.45;
const P_RIDE: f32 = 0.45;
/// A second cymbal on the ride's side, and on the crash's.
const P_RIGHT: f32 = 0.6;
const P_LEFT: f32 = -0.6;

/// **The fifty**, in the browser's order: studio kits, grooves, brushes and mallets, then far past
/// the drum.
static KITS: &[Kit] = &[
    // ---- The studio -----------------------------------------------------------------------------
    // The recorded kit at its reference, every key on its General MIDI note.
    Kit {
        name: "Open Studio",
        mix: EVEN,
        keys: [
            k(M::KICK_24_OPEN, -1.9, P_MID, &[]),
            k(M::SNARE_14_SIDESTICK, -6.8, P_STICK, &[]),
            k(M::SNARE_14_A, -0.2, P_MID, &[]),
            k(M::RIDE_22_BELL, -30.5, P_RIGHT, &[]),
            k(M::SNARE_14_B, -1.0, P_SNARE2, &[]),
            k(M::TOM_22, -8.7, P_T41, &[]),
            hat(M::HIHAT_CLOSED, -19.3, P_HAT, &[]),
            k(M::TOM_18, -7.9, P_T43, &[]),
            hat(M::HIHAT_FOOT_CHICK, -33.2, P_HAT, &[]),
            k(M::TOM_15, -9.7, P_T45, &[("Tune", -3.0)]),
            hat(M::HIHAT_OPEN, -27.0, P_HAT, &[]),
            k(M::TOM_15, -9.9, P_T47, &[]),
            k(M::TOM_14, -6.9, P_T48, &[("Tune", 2.0)]),
            k(M::CRASH_17, -22.4, P_CRASH, &[]),
            k(M::TOM_14, -6.7, P_T50, &[("Tune", 5.0)]),
            k(M::RIDE_22, -29.2, P_RIDE, &[]),
        ],
        lfos: &[],
    },
    // Everything short and dry: the pillowed kick, a snare tuned up and choked off, toms that stop.
    Kit {
        name: "Tight Session",
        mix: EVEN,
        keys: [
            k(
                M::DAMPED_KICK,
                3.0,
                P_MID,
                &[("Decay", 0.45), ("Tone", 1.6), ("Attack", 1.8)],
            ),
            k(M::SNARE_14_RIM_CLICK, 0.0, P_STICK, &[("Decay", 0.6)]),
            k(
                M::SNARE_14_B,
                1.9,
                P_MID,
                &[
                    ("Tune", 3.0),
                    ("Decay", 0.35),
                    ("Tone", 1.5),
                    ("Lows", -6.0),
                ],
            ),
            k(M::CRASH_17_CHOKE, -34.3, P_LEFT, &[("Tune", 2.0)]).choke(CRASH),
            k(M::SNARE_14_RIMSHOT, 0.0, P_SNARE2, &[("Decay", 0.4)]),
            k(
                M::TOM_22,
                -5.9,
                P_T41,
                &[("Tune", 2.0), ("Decay", 0.35), ("Tone", 1.4)],
            ),
            hat(M::HIHAT_CLOSED, -19.0, P_HAT, &[("Decay", 0.5)]),
            k(
                M::TOM_18,
                -3.3,
                P_T43,
                &[("Tune", 2.0), ("Decay", 0.35), ("Tone", 1.4)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -35.8, P_HAT, &[]),
            k(
                M::TOM_15,
                -6.6,
                P_T45,
                &[("Tune", -1.0), ("Decay", 0.35), ("Tone", 1.4)],
            ),
            hat(M::HIHAT_HALF_OPEN, -27.1, P_HAT, &[("Decay", 0.5)]),
            k(
                M::TOM_15,
                -7.1,
                P_T47,
                &[("Tune", 2.0), ("Decay", 0.35), ("Tone", 1.4)],
            ),
            k(
                M::TOM_14,
                -5.5,
                P_T48,
                &[("Tune", 4.0), ("Decay", 0.35), ("Tone", 1.4)],
            ),
            k(M::CRASH_17, -22.6, P_CRASH, &[("Decay", 0.45)]).choke(CRASH),
            k(
                M::TOM_14,
                -5.4,
                P_T50,
                &[("Tune", 7.0), ("Decay", 0.35), ("Tone", 1.4)],
            ),
            k(M::RIDE_22, -30.9, P_RIDE, &[("Decay", 0.5), ("Tone", 1.2)]),
        ],
        lfos: &[],
    },
    // Big and long: the open kick tuned down with its lows up, a fat snare, toms a third down and ringing, a china.
    Kit {
        name: "Arena Rock",
        mix: Mix {
            snare: 1.0,
            toms: 1.0,
            ..EVEN
        },
        keys: [
            k(
                M::KICK_24_OPEN,
                -5.0,
                P_MID,
                &[
                    ("Tune", -3.0),
                    ("Decay", 2.2),
                    ("Lows", 6.0),
                    ("Attack", 1.6),
                ],
            ),
            k(M::SNARE_14_SIDESTICK, -7.8, P_STICK, &[("Decay", 1.5)]),
            k(
                M::SNARE_14_A,
                -4.7,
                P_MID,
                &[
                    ("Tune", -2.0),
                    ("Decay", 2.5),
                    ("Lows", 6.0),
                    ("Low mids", 3.0),
                ],
            ),
            k(M::CHINA_18, -36.1, P_RIGHT, &[("Decay", 1.3)]),
            k(
                M::SNARE_14_RIMSHOT,
                -1.9,
                P_SNARE2,
                &[("Tune", -2.0), ("Decay", 2.0)],
            ),
            k(
                M::TOM_22,
                -13.2,
                P_T41,
                &[("Tune", -4.0), ("Decay", 2.5), ("Lows", 6.0)],
            ),
            hat(M::HIHAT_CLOSED, -21.5, P_HAT, &[("Tone", 1.2)]),
            k(
                M::TOM_18,
                -12.1,
                P_T43,
                &[("Tune", -4.0), ("Decay", 2.5), ("Lows", 6.0)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -33.2, P_HAT, &[]),
            k(
                M::TOM_15,
                -13.9,
                P_T45,
                &[("Tune", -7.0), ("Decay", 2.5), ("Lows", 6.0)],
            ),
            hat(M::HIHAT_OPEN, -27.8, P_HAT, &[("Decay", 1.3)]),
            k(
                M::TOM_15,
                -14.2,
                P_T47,
                &[("Tune", -4.0), ("Decay", 2.5), ("Lows", 6.0)],
            ),
            k(
                M::TOM_14,
                -10.4,
                P_T48,
                &[("Tune", -2.0), ("Decay", 2.5), ("Lows", 6.0)],
            ),
            k(M::CRASH_17_SIZZLE, -35.7, P_CRASH, &[("Decay", 1.5)]),
            k(
                M::TOM_14,
                -10.2,
                P_T50,
                &[("Tune", 1.0), ("Decay", 2.5), ("Lows", 6.0)],
            ),
            k(M::RIDE_22, -30.1, P_RIDE, &[("Decay", 1.3)]),
        ],
        lfos: &[],
    },
    // A boxy room: every drum's low mids pushed and its lows pulled, a short second crash.
    Kit {
        name: "Rehearsal Room",
        mix: EVEN,
        keys: [
            k(
                M::KICK_24_OPEN,
                0.0,
                P_MID,
                &[
                    ("Decay", 0.6),
                    ("Low mids", 7.0),
                    ("Lows", -4.0),
                    ("Tone", 1.3),
                ],
            ),
            k(M::SNARE_14_RIM_CLICK, -0.1, P_STICK, &[]),
            k(
                M::SNARE_14_B,
                -3.6,
                P_MID,
                &[
                    ("Tune", -1.0),
                    ("Low mids", 6.0),
                    ("Tone", 0.7),
                    ("Decay", 1.4),
                ],
            ),
            k(
                M::CRASH_17,
                -21.0,
                P_RIGHT,
                &[("Tune", 3.0), ("Decay", 0.6)],
            ),
            k(M::SNARE_14_EDGE, -2.2, P_SNARE2, &[("Low mids", 4.0)]),
            k(
                M::TOM_22,
                -10.7,
                P_T41,
                &[("Low mids", 6.0), ("Decay", 0.8), ("Lows", -3.0)],
            ),
            hat(M::HIHAT_CLOSED, -17.0, P_HAT, &[("Tone", 0.8)]),
            k(
                M::TOM_18,
                -11.0,
                P_T43,
                &[("Low mids", 6.0), ("Decay", 0.8), ("Lows", -3.0)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -33.2, P_HAT, &[]),
            k(
                M::TOM_15,
                -11.5,
                P_T45,
                &[
                    ("Tune", -3.0),
                    ("Low mids", 6.0),
                    ("Decay", 0.8),
                    ("Lows", -3.0),
                ],
            ),
            hat(M::HIHAT_HALF_OPEN, -25.6, P_HAT, &[("Tone", 0.8)]),
            k(
                M::TOM_15,
                -11.8,
                P_T47,
                &[("Low mids", 6.0), ("Decay", 0.8), ("Lows", -3.0)],
            ),
            k(
                M::TOM_14,
                -6.7,
                P_T48,
                &[
                    ("Tune", 2.0),
                    ("Low mids", 6.0),
                    ("Decay", 0.8),
                    ("Lows", -3.0),
                ],
            ),
            k(M::CRASH_17, -22.1, P_CRASH, &[("Tone", 0.8)]),
            k(
                M::TOM_14,
                -6.7,
                P_T50,
                &[
                    ("Tune", 5.0),
                    ("Low mids", 6.0),
                    ("Decay", 0.8),
                    ("Lows", -3.0),
                ],
            ),
            k(M::RIDE_22_EDGE, -34.3, P_RIDE, &[("Tone", 0.8)]),
        ],
        lfos: &[],
    },
    // Tuned up and tight: a short punchy kick, a high cracking snare, quarter-open hats up front.
    Kit {
        name: "Funk Pocket",
        mix: Mix { hats: 1.0, ..EVEN },
        keys: [
            k(
                M::DAMPED_KICK,
                2.6,
                P_MID,
                &[
                    ("Tune", 5.0),
                    ("Decay", 0.35),
                    ("Attack", 3.0),
                    ("Overtone", 6.0),
                ],
            ),
            k(M::SNARE_14_SIDESTICK, -8.7, P_STICK, &[("Tune", 2.0)]),
            k(
                M::TWF_SNARE,
                -1.5,
                P_MID,
                &[
                    ("Tune", 5.0),
                    ("Decay", 0.6),
                    ("Crack", 6.0),
                    ("Snares", 3.0),
                ],
            ),
            k(M::SNARE_14_RIM_CLICK, -1.7, P_SNARE2, &[("Tune", 5.0)]),
            k(
                M::SNARE_14_RIMSHOT,
                0.3,
                P_SNARE2,
                &[("Tune", 4.0), ("Decay", 0.5)],
            ),
            k(
                M::TOM_22,
                -7.3,
                P_T41,
                &[("Tune", 4.0), ("Decay", 0.5), ("Tone", 1.3)],
            ),
            hat(M::HIHAT_QUARTER_OPEN, -29.2, P_HAT, &[("Tone", 1.3)]),
            k(
                M::TOM_18,
                -5.7,
                P_T43,
                &[("Tune", 4.0), ("Decay", 0.5), ("Tone", 1.3)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -34.0, P_HAT, &[]),
            k(
                M::TOM_15,
                -7.9,
                P_T45,
                &[("Tune", 1.0), ("Decay", 0.5), ("Tone", 1.3)],
            ),
            hat(
                M::HIHAT_HALF_OPEN,
                -28.1,
                P_HAT,
                &[("Tone", 1.3), ("Decay", 0.6)],
            ),
            k(
                M::TOM_15,
                -8.2,
                P_T47,
                &[("Tune", 4.0), ("Decay", 0.5), ("Tone", 1.3)],
            ),
            k(
                M::TOM_14,
                -6.0,
                P_T48,
                &[("Tune", 6.0), ("Decay", 0.5), ("Tone", 1.3)],
            ),
            k(
                M::CRASH_17,
                -22.7,
                P_CRASH,
                &[("Decay", 0.6), ("Tune", 2.0)],
            ),
            k(
                M::TOM_14,
                -5.8,
                P_T50,
                &[("Tune", 9.0), ("Decay", 0.5), ("Tone", 1.3)],
            ),
            k(M::RIDE_19_SIZZLE, -29.8, P_RIDE, &[("Decay", 0.6)]),
        ],
        lfos: &[],
    },
    // Dark and round: every drum's tone taken down, the snare a third lower with its highs off.
    Kit {
        name: "Warm Soul",
        mix: EVEN,
        keys: [
            k(
                M::KICK_24_OPEN,
                -4.6,
                P_MID,
                &[
                    ("Tone", 0.45),
                    ("Decay", 1.3),
                    ("Tune", -2.0),
                    ("Attack", 0.5),
                ],
            ),
            k(M::SNARE_14_SIDESTICK, -6.7, P_STICK, &[("Tone", 0.6)]),
            k(
                M::SNARE_14_A,
                -2.9,
                P_MID,
                &[
                    ("Tone", 0.45),
                    ("Tune", -4.0),
                    ("Highs", -8.0),
                    ("Decay", 1.4),
                ],
            ),
            k(M::RIDE_22_BELL, -25.8, P_RIGHT, &[("Tone", 0.6)]),
            k(M::SNARE_14_MALLET, -2.5, P_SNARE2, &[("Tune", -2.0)]),
            k(
                M::TOM_22,
                -10.8,
                P_T41,
                &[("Tune", -2.0), ("Tone", 0.5), ("Decay", 1.3)],
            ),
            hat(M::HIHAT_CLOSED, -15.1, P_HAT, &[("Tone", 0.6)]),
            k(
                M::TOM_18,
                -14.0,
                P_T43,
                &[("Tune", -2.0), ("Tone", 0.5), ("Decay", 1.3)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -28.8, P_HAT, &[("Tone", 0.6)]),
            k(
                M::TOM_15,
                -15.7,
                P_T45,
                &[("Tune", -5.0), ("Tone", 0.5), ("Decay", 1.3)],
            ),
            hat(M::HIHAT_OPEN, -25.5, P_HAT, &[("Tone", 0.6)]),
            k(
                M::TOM_15,
                -16.0,
                P_T47,
                &[("Tune", -2.0), ("Tone", 0.5), ("Decay", 1.3)],
            ),
            k(M::TOM_14, -8.3, P_T48, &[("Tone", 0.5), ("Decay", 1.3)]),
            k(M::CRASH_17, -22.7, P_CRASH, &[("Tone", 0.55)]),
            k(
                M::TOM_14,
                -8.2,
                P_T50,
                &[("Tune", 3.0), ("Tone", 0.5), ("Decay", 1.3)],
            ),
            k(M::RIDE_22, -25.7, P_RIDE, &[("Tone", 0.6)]),
        ],
        lfos: &[],
    },
    // Towels on every head: the pillowed kick short and dark, a dead snare, toms that thud.
    Kit {
        name: "Muffled Seventies",
        mix: EVEN,
        keys: [
            k(
                M::KICK_24_OPEN,
                -1.4,
                P_MID,
                &[
                    ("Decay", 0.25),
                    ("Tone", 0.4),
                    ("Highs", -12.0),
                    ("High mids", -8.0),
                ],
            ),
            k(
                M::SNARE_14_SIDESTICK,
                -8.1,
                P_STICK,
                &[("Decay", 0.5), ("Tone", 0.7)],
            ),
            k(
                M::SNARE_14_B,
                0.5,
                P_MID,
                &[
                    ("Decay", 0.3),
                    ("Tone", 0.6),
                    ("Highs", -10.0),
                    ("High mids", -6.0),
                ],
            ),
            k(
                M::TOM_14,
                -7.0,
                P_RIGHT,
                &[("Tune", 9.0), ("Decay", 0.3), ("Tone", 0.6)],
            ),
            k(
                M::SNARE_14_A,
                -3.7,
                P_SNARE2,
                &[("Decay", 0.35), ("Tone", 0.6)],
            ),
            k(
                M::TOM_22,
                -7.6,
                P_T41,
                &[("Tune", -3.0), ("Decay", 0.3), ("Tone", 0.6)],
            ),
            hat(
                M::HIHAT_CLOSED,
                -18.2,
                P_HAT,
                &[("Tone", 0.6), ("Decay", 0.7)],
            ),
            k(
                M::TOM_18,
                -7.4,
                P_T43,
                &[("Tune", -3.0), ("Decay", 0.3), ("Tone", 0.6)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -37.8, P_HAT, &[]),
            k(
                M::TOM_15,
                -13.1,
                P_T45,
                &[("Tune", -6.0), ("Decay", 0.3), ("Tone", 0.6)],
            ),
            hat(
                M::HIHAT_OPEN,
                -28.7,
                P_HAT,
                &[("Tone", 0.6), ("Decay", 0.6)],
            ),
            k(
                M::TOM_15,
                -13.3,
                P_T47,
                &[("Tune", -3.0), ("Decay", 0.3), ("Tone", 0.6)],
            ),
            k(
                M::TOM_14,
                -7.4,
                P_T48,
                &[("Tune", -1.0), ("Decay", 0.3), ("Tone", 0.6)],
            ),
            k(
                M::CRASH_17,
                -25.0,
                P_CRASH,
                &[("Decay", 0.5), ("Tone", 0.6)],
            ),
            k(
                M::TOM_14,
                -7.2,
                P_T50,
                &[("Tune", 2.0), ("Decay", 0.3), ("Tone", 0.6)],
            ),
            k(M::RIDE_22, -28.9, P_RIDE, &[("Tone", 0.6), ("Decay", 0.6)]),
        ],
        lfos: &[],
    },
    // Huge and bright: a clicking kick, a long noisy snare, power toms that drop in pitch.
    Kit {
        name: "Big Eighties",
        mix: Mix {
            snare: 1.0,
            toms: 2.0,
            ..EVEN
        },
        keys: [
            k(
                M::KICK_24_OPEN,
                -2.9,
                P_MID,
                &[
                    ("Attack", 2.5),
                    ("Decay", 0.6),
                    ("Lows", 8.0),
                    ("Tone", 1.5),
                ],
            ),
            k(M::SNARE_14_RIM_CLICK, -1.3, P_STICK, &[("Decay", 2.0)]),
            k(
                M::TWF_SNARE,
                -10.0,
                P_MID,
                &[
                    ("Decay", 3.0),
                    ("Noise", 8.0),
                    ("Noise decay", 2.5),
                    ("Tune", -2.0),
                ],
            ),
            k(M::CRASH_17_SIZZLE_CHOKE, -30.0, P_LEFT, &[]).choke(SIZZLE),
            k(
                M::SNARE_14_RIMSHOT,
                -5.4,
                P_SNARE2,
                &[("Decay", 2.5), ("Lows", 5.0)],
            ),
            k(
                M::TOM_15,
                -12.0,
                P_T41,
                &[
                    ("Tune", -10.0),
                    ("Decay", 2.5),
                    ("Pitch drop", 4.0),
                    ("Attack", 2.0),
                ],
            ),
            hat(M::HIHAT_CLOSED, -25.7, P_HAT, &[("Tone", 1.5)]),
            k(
                M::TOM_15,
                -12.5,
                P_T43,
                &[
                    ("Tune", -6.0),
                    ("Decay", 2.5),
                    ("Pitch drop", 4.0),
                    ("Attack", 2.0),
                ],
            ),
            hat(M::HIHAT_FOOT_CHICK, -34.5, P_HAT, &[]),
            k(
                M::TOM_15,
                -12.8,
                P_T45,
                &[
                    ("Tune", -3.0),
                    ("Decay", 2.5),
                    ("Pitch drop", 4.0),
                    ("Attack", 2.0),
                ],
            ),
            hat(M::HIHAT_OPEN, -31.3, P_HAT, &[("Tone", 1.5)]),
            k(
                M::TOM_15,
                -12.9,
                P_T47,
                &[("Decay", 2.5), ("Pitch drop", 4.0), ("Attack", 2.0)],
            ),
            k(
                M::TOM_15,
                -12.8,
                P_T48,
                &[
                    ("Tune", 3.0),
                    ("Decay", 2.5),
                    ("Pitch drop", 4.0),
                    ("Attack", 2.0),
                ],
            ),
            k(M::CRASH_17_SIZZLE, -37.3, P_CRASH, &[("Decay", 2.0)]).choke(SIZZLE),
            k(
                M::TOM_15,
                -12.7,
                P_T50,
                &[
                    ("Tune", 6.0),
                    ("Decay", 2.5),
                    ("Pitch drop", 4.0),
                    ("Attack", 2.0),
                ],
            ),
            k(M::RIDE_22, -33.8, P_RIDE, &[("Tone", 1.4)]),
        ],
        lfos: &[],
    },
    // Bright and thin: everything tuned up, its tone and highs up, the snare in front.
    Kit {
        name: "Fast Punk",
        mix: Mix { snare: 2.0, ..EVEN },
        keys: [
            k(
                M::KICK_24_OPEN,
                -1.3,
                P_MID,
                &[
                    ("Tune", 3.0),
                    ("Decay", 0.5),
                    ("Tone", 2.2),
                    ("High mids", 6.0),
                ],
            ),
            k(M::SNARE_14_SIDESTICK, -7.8, P_STICK, &[("Tone", 1.6)]),
            k(
                M::SNARE_14_B,
                -0.7,
                P_MID,
                &[("Tune", 4.0), ("Tone", 2.0), ("Decay", 0.7), ("Highs", 6.0)],
            ),
            k(
                M::CHINA_18,
                -37.7,
                P_RIGHT,
                &[("Tone", 1.4), ("Decay", 0.7)],
            ),
            k(
                M::SNARE_14_RIMSHOT,
                -0.5,
                P_SNARE2,
                &[("Tune", 4.0), ("Tone", 1.8)],
            ),
            k(
                M::TOM_22,
                -8.9,
                P_T41,
                &[("Tune", 3.0), ("Tone", 1.8), ("Decay", 0.7)],
            ),
            hat(M::HIHAT_CLOSED, -27.1, P_HAT, &[("Tone", 1.6)]),
            k(
                M::TOM_18,
                -6.5,
                P_T43,
                &[("Tune", 3.0), ("Tone", 1.8), ("Decay", 0.7)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -35.0, P_HAT, &[]),
            k(M::TOM_15, -8.5, P_T45, &[("Tone", 1.8), ("Decay", 0.7)]),
            hat(
                M::HIHAT_OPEN,
                -31.2,
                P_HAT,
                &[("Tone", 1.6), ("Decay", 0.7)],
            ),
            k(
                M::TOM_15,
                -8.8,
                P_T47,
                &[("Tune", 3.0), ("Tone", 1.8), ("Decay", 0.7)],
            ),
            k(
                M::TOM_14,
                -7.4,
                P_T48,
                &[("Tune", 5.0), ("Tone", 1.8), ("Decay", 0.7)],
            ),
            k(M::CRASH_17, -27.3, P_CRASH, &[("Tone", 1.6)]),
            k(
                M::TOM_14,
                -7.3,
                P_T50,
                &[("Tune", 8.0), ("Tone", 1.8), ("Decay", 0.7)],
            ),
            k(M::RIDE_22_EDGE, -36.2, P_RIDE, &[("Tone", 1.5)]),
        ],
        lfos: &[],
    },
    // Metal: a kick that is all beater click, a hard snare, toms tuned a fourth down, a china and its choke.
    Kit {
        name: "Heavy Steel",
        mix: Mix {
            snare: 1.0,
            toms: 1.0,
            ..EVEN
        },
        keys: [
            k(
                M::KICK_24_OPEN,
                -10.6,
                P_MID,
                &[
                    ("Attack", 4.0),
                    ("Tone", 2.5),
                    ("Decay", 0.4),
                    ("Highs", 9.0),
                    ("Lows", 4.0),
                ],
            ),
            k(M::SNARE_14_RIM_CLICK, -2.0, P_STICK, &[("Tone", 1.5)]),
            k(
                M::SNARE_14_A,
                -2.4,
                P_MID,
                &[
                    ("Attack", 3.0),
                    ("Tone", 1.8),
                    ("Tune", 1.0),
                    ("Decay", 1.2),
                ],
            ),
            k(M::CHINA_18_CHOKE, -35.0, P_RIGHT, &[]).choke(CHINA),
            k(
                M::TWF_SNARE,
                -5.5,
                P_SNARE2,
                &[("Crack", 9.0), ("Tune", 2.0), ("Decay", 0.8)],
            ),
            k(
                M::TOM_22,
                -13.2,
                P_T41,
                &[
                    ("Tune", -5.0),
                    ("Decay", 1.8),
                    ("Attack", 2.5),
                    ("Lows", 4.0),
                ],
            ),
            hat(M::HIHAT_CLOSED, -26.5, P_HAT, &[("Tone", 1.5)]),
            k(
                M::TOM_18,
                -12.2,
                P_T43,
                &[
                    ("Tune", -5.0),
                    ("Decay", 1.8),
                    ("Attack", 2.5),
                    ("Lows", 4.0),
                ],
            ),
            hat(M::HIHAT_FOOT_SPLASH, -37.6, P_HAT, &[]),
            k(
                M::TOM_15,
                -14.4,
                P_T45,
                &[
                    ("Tune", -8.0),
                    ("Decay", 1.8),
                    ("Attack", 2.5),
                    ("Lows", 4.0),
                ],
            ),
            hat(M::HIHAT_OPEN, -32.1, P_HAT, &[("Tone", 1.5)]),
            k(
                M::TOM_15,
                -14.8,
                P_T47,
                &[
                    ("Tune", -5.0),
                    ("Decay", 1.8),
                    ("Attack", 2.5),
                    ("Lows", 4.0),
                ],
            ),
            k(
                M::TOM_14,
                -11.9,
                P_T48,
                &[
                    ("Tune", -3.0),
                    ("Decay", 1.8),
                    ("Attack", 2.5),
                    ("Lows", 4.0),
                ],
            ),
            k(M::CHINA_18, -38.0, P_CRASH, &[("Decay", 1.2)]).choke(CHINA),
            k(
                M::TOM_14,
                -11.8,
                P_T50,
                &[("Decay", 1.8), ("Attack", 2.5), ("Lows", 4.0)],
            ),
            k(M::RIDE_22_BELL, -35.4, P_RIDE, &[("Tone", 1.3)]),
        ],
        lfos: &[],
    },
    // Papery and close: low mids up and lows down on everything, the snare struck at its edge.
    Kit {
        name: "Dry Indie",
        mix: EVEN,
        keys: [
            k(
                M::KICK_24_OPEN,
                0.7,
                P_MID,
                &[
                    ("Low mids", -8.0),
                    ("High mids", 6.0),
                    ("Decay", 0.4),
                    ("Tune", -2.0),
                    ("Lows", 3.0),
                ],
            ),
            k(M::TOM_14_RIM_CLICK, -1.9, P_STICK, &[]),
            k(
                M::SNARE_14_EDGE,
                -0.3,
                P_MID,
                &[("Tune", -3.0), ("Decay", 0.8), ("Low mids", 4.0)],
            ),
            k(M::RIDE_19_SIZZLE_EDGE, -36.4, P_RIGHT, &[]),
            k(
                M::SNARE_14_B,
                -0.3,
                P_SNARE2,
                &[("Tune", -3.0), ("Decay", 0.6)],
            ),
            k(
                M::TOM_22,
                -9.6,
                P_T41,
                &[
                    ("Tune", -1.0),
                    ("Low mids", 5.0),
                    ("Lows", -4.0),
                    ("Decay", 0.6),
                ],
            ),
            hat(
                M::HIHAT_CLOSED,
                -16.7,
                P_HAT,
                &[("Tone", 0.8), ("Decay", 0.7)],
            ),
            k(
                M::TOM_18,
                -9.3,
                P_T43,
                &[
                    ("Tune", -1.0),
                    ("Low mids", 5.0),
                    ("Lows", -4.0),
                    ("Decay", 0.6),
                ],
            ),
            hat(M::HIHAT_FOOT_CHICK, -34.4, P_HAT, &[]),
            k(
                M::TOM_15,
                -10.3,
                P_T45,
                &[
                    ("Tune", -4.0),
                    ("Low mids", 5.0),
                    ("Lows", -4.0),
                    ("Decay", 0.6),
                ],
            ),
            hat(M::HIHAT_HALF_OPEN, -26.8, P_HAT, &[("Tone", 0.8)]),
            k(
                M::TOM_15,
                -10.8,
                P_T47,
                &[
                    ("Tune", -1.0),
                    ("Low mids", 5.0),
                    ("Lows", -4.0),
                    ("Decay", 0.6),
                ],
            ),
            k(
                M::TOM_14,
                -6.4,
                P_T48,
                &[
                    ("Tune", 1.0),
                    ("Low mids", 5.0),
                    ("Lows", -4.0),
                    ("Decay", 0.6),
                ],
            ),
            k(
                M::CRASH_17,
                -22.2,
                P_CRASH,
                &[("Decay", 0.7), ("Tone", 0.8)],
            ),
            k(
                M::TOM_14,
                -6.5,
                P_T50,
                &[
                    ("Tune", 4.0),
                    ("Low mids", 5.0),
                    ("Lows", -4.0),
                    ("Decay", 0.6),
                ],
            ),
            k(M::RIDE_19_SIZZLE, -30.3, P_RIDE, &[("Decay", 0.8)]),
        ],
        lfos: &[],
    },
    // Modern and bright: a punchy synthesized kick with its click up, a crisp snare, everything clear.
    Kit {
        name: "Polished Pop",
        mix: EVEN,
        keys: [
            k(
                M::RINGING_KICK,
                -8.9,
                P_MID,
                &[("Decay", 0.6), ("Click", 4.0), ("Tune", 2.0)],
            ),
            k(M::SNARE_14_SIDESTICK, -8.1, P_STICK, &[("Tone", 1.3)]),
            k(
                M::SNARE_14_A,
                -4.2,
                P_MID,
                &[("Tone", 1.6), ("Highs", 5.0), ("Decay", 1.2), ("Tune", 2.0)],
            ),
            k(
                M::RIDE_22_BELL,
                -34.9,
                P_RIGHT,
                &[("Tone", 1.4), ("Tune", 2.0)],
            ),
            k(
                M::TWF_SNARE,
                -2.7,
                P_SNARE2,
                &[("Tune", 4.0), ("Decay", 0.7), ("Crack", 4.0)],
            ),
            k(
                M::TOM_22,
                -9.0,
                P_T41,
                &[("Tune", 1.0), ("Tone", 1.4), ("Decay", 0.9)],
            ),
            hat(M::HIHAT_CLOSED, -24.3, P_HAT, &[("Tone", 1.4)]),
            k(
                M::TOM_18,
                -6.9,
                P_T43,
                &[("Tune", 1.0), ("Tone", 1.4), ("Decay", 0.9)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -34.0, P_HAT, &[]),
            k(
                M::TOM_15,
                -8.9,
                P_T45,
                &[("Tune", -2.0), ("Tone", 1.4), ("Decay", 0.9)],
            ),
            hat(M::HIHAT_OPEN, -30.2, P_HAT, &[("Tone", 1.4)]),
            k(
                M::TOM_15,
                -9.1,
                P_T47,
                &[("Tune", 1.0), ("Tone", 1.4), ("Decay", 0.9)],
            ),
            k(
                M::TOM_14,
                -7.2,
                P_T48,
                &[("Tune", 3.0), ("Tone", 1.4), ("Decay", 0.9)],
            ),
            k(M::CRASH_17, -24.5, P_CRASH, &[("Tone", 1.3)]),
            k(
                M::TOM_14,
                -7.1,
                P_T50,
                &[("Tune", 6.0), ("Tone", 1.4), ("Decay", 0.9)],
            ),
            k(M::RIDE_22, -32.5, P_RIDE, &[("Tone", 1.3)]),
        ],
        lfos: &[],
    },
    // ---- Grooves --------------------------------------------------------------------------------
    // A long booming kick that drops in pitch under a dark rimshot snare; the cymbals back.
    Kit {
        name: "Dusty Hip-Hop",
        mix: Mix {
            snare: -1.0,
            cymbals: -2.0,
            ..EVEN
        },
        keys: [
            k(
                M::RINGING_KICK,
                -13.4,
                P_MID,
                &[
                    ("Decay", 2.5),
                    ("Tune", -5.0),
                    ("Pitch drop", 2.5),
                    ("Tone", 0.5),
                ],
            ),
            k(M::SNARE_14_SIDESTICK, -8.1, P_STICK, &[("Tone", 0.5)]),
            k(
                M::SNARE_14_RIMSHOT,
                0.2,
                P_MID,
                &[("Tone", 0.5), ("Tune", -3.0), ("Decay", 0.6)],
            ),
            k(
                M::SNARE_14_RIM_CLICK,
                -1.0,
                P_SNARE2,
                &[("Tone", 0.5), ("Tune", -2.0)],
            ),
            k(
                M::SNARE_14_A,
                -2.1,
                P_SNARE2,
                &[("Tone", 0.5), ("Decay", 0.5)],
            ),
            k(
                M::TOM_22,
                -9.1,
                P_T41,
                &[("Tune", -2.0), ("Tone", 0.5), ("Decay", 0.8)],
            ),
            hat(
                M::HIHAT_CLOSED,
                -12.6,
                P_HAT,
                &[("Tone", 0.5), ("Decay", 0.6)],
            ),
            k(
                M::TOM_18,
                -11.4,
                P_T43,
                &[("Tune", -2.0), ("Tone", 0.5), ("Decay", 0.8)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -29.1, P_HAT, &[("Tone", 0.5)]),
            k(
                M::TOM_15,
                -13.9,
                P_T45,
                &[("Tune", -5.0), ("Tone", 0.5), ("Decay", 0.8)],
            ),
            hat(
                M::HIHAT_OPEN,
                -23.7,
                P_HAT,
                &[("Tone", 0.5), ("Decay", 0.5)],
            ),
            k(
                M::TOM_15,
                -14.4,
                P_T47,
                &[("Tune", -2.0), ("Tone", 0.5), ("Decay", 0.8)],
            ),
            k(M::TOM_14, -6.5, P_T48, &[("Tone", 0.5), ("Decay", 0.8)]),
            k(
                M::CRASH_17,
                -23.4,
                P_CRASH,
                &[("Tone", 0.5), ("Decay", 0.6)],
            ),
            k(
                M::TOM_14,
                -6.5,
                P_T50,
                &[("Tune", 3.0), ("Tone", 0.5), ("Decay", 0.8)],
            ),
            k(M::RIDE_22, -27.0, P_RIDE, &[("Tone", 0.5)]),
        ],
        lfos: &[],
    },
    // Thin and dusty, as off an old record: a short dark kick, a snare tuned way up.
    Kit {
        name: "Crate Digger",
        mix: Mix {
            cymbals: -2.0,
            ..EVEN
        },
        keys: [
            k(
                M::KICK_24_OPEN,
                -4.6,
                P_MID,
                &[
                    ("Decay", 0.35),
                    ("Tone", 0.35),
                    ("Tune", 3.0),
                    ("Lows", -6.0),
                ],
            ),
            k(M::SNARE_14_SIDESTICK, -12.2, P_STICK, &[("Tune", 3.0)]),
            k(
                M::SNARE_14_B,
                -4.6,
                P_MID,
                &[("Tone", 0.4), ("Decay", 0.5), ("Tune", 6.0)],
            ),
            k(M::RIDE_22_EDGE, -42.2, P_RIGHT, &[("Tone", 0.5)]),
            k(
                M::SNARE_14_EDGE,
                -6.3,
                P_SNARE2,
                &[("Tone", 0.5), ("Tune", 4.0)],
            ),
            k(
                M::TOM_22,
                -14.4,
                P_T41,
                &[("Tune", 2.0), ("Tone", 0.45), ("Decay", 0.5)],
            ),
            hat(M::HIHAT_QUARTER_OPEN, -24.7, P_HAT, &[("Tone", 0.5)]),
            k(
                M::TOM_18,
                -15.8,
                P_T43,
                &[("Tune", 2.0), ("Tone", 0.45), ("Decay", 0.5)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -38.4, P_HAT, &[]),
            k(
                M::TOM_15,
                -19.2,
                P_T45,
                &[("Tune", -1.0), ("Tone", 0.45), ("Decay", 0.5)],
            ),
            hat(M::HIHAT_HALF_OPEN, -29.2, P_HAT, &[("Tone", 0.5)]),
            k(
                M::TOM_15,
                -19.2,
                P_T47,
                &[("Tune", 2.0), ("Tone", 0.45), ("Decay", 0.5)],
            ),
            k(
                M::TOM_14,
                -10.2,
                P_T48,
                &[("Tune", 4.0), ("Tone", 0.45), ("Decay", 0.5)],
            ),
            k(
                M::CRASH_17_SIZZLE,
                -40.3,
                P_CRASH,
                &[("Tone", 0.5), ("Decay", 0.6)],
            ),
            k(
                M::TOM_14,
                -10.2,
                P_T50,
                &[("Tune", 7.0), ("Tone", 0.45), ("Decay", 0.5)],
            ),
            k(M::RIDE_19_SIZZLE, -30.3, P_RIDE, &[("Tone", 0.5)]),
        ],
        lfos: &[],
    },
    // Reggae: a high dry kick with no sub, a rimshot tuned up a fifth, rims and a bell.
    Kit {
        name: "One Drop",
        mix: Mix { snare: 1.0, ..EVEN },
        keys: [
            k(
                M::DAMPED_KICK,
                -7.2,
                P_MID,
                &[("Tune", 9.0), ("Decay", 0.8), ("Tone", 0.7), ("Sub", -12.0)],
            ),
            k(M::SNARE_14_RIM_CLICK, -2.1, P_STICK, &[("Tune", 3.0)]),
            k(
                M::SNARE_14_RIMSHOT,
                0.7,
                P_MID,
                &[("Tune", 7.0), ("Decay", 0.4)],
            ),
            k(M::TOM_14_RIM_CLICK, -5.4, P_SNARE2, &[("Tune", 5.0)]),
            k(
                M::SNARE_14_EDGE,
                -2.2,
                P_SNARE2,
                &[("Tune", 5.0), ("Decay", 0.5)],
            ),
            k(
                M::TOM_22,
                -10.7,
                P_T41,
                &[("Tune", 5.0), ("Decay", 0.5), ("Tone", 1.3)],
            ),
            hat(
                M::HIHAT_CLOSED,
                -21.5,
                P_HAT,
                &[("Decay", 0.5), ("Tune", 2.0)],
            ),
            k(
                M::TOM_18,
                -9.2,
                P_T43,
                &[("Tune", 5.0), ("Decay", 0.5), ("Tone", 1.3)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -38.2, P_HAT, &[]),
            k(
                M::TOM_15,
                -11.3,
                P_T45,
                &[("Tune", 2.0), ("Decay", 0.5), ("Tone", 1.3)],
            ),
            hat(M::HIHAT_HALF_OPEN, -29.4, P_HAT, &[("Decay", 0.5)]),
            k(
                M::TOM_15,
                -11.5,
                P_T47,
                &[("Tune", 5.0), ("Decay", 0.5), ("Tone", 1.3)],
            ),
            k(
                M::TOM_14,
                -9.1,
                P_T48,
                &[("Tune", 7.0), ("Decay", 0.5), ("Tone", 1.3)],
            ),
            k(M::CRASH_17_SIZZLE, -39.0, P_CRASH, &[("Decay", 0.8)]),
            k(
                M::TOM_14,
                -9.0,
                P_T50,
                &[("Tune", 10.0), ("Decay", 0.5), ("Tone", 1.3)],
            ),
            k(M::RIDE_22_BELL, -35.5, P_RIDE, &[("Tune", 2.0)]),
        ],
        lfos: &[],
    },
    // Latin: the synthesized snare tuned up with its wires off as a timbale, six high toms, a bell for a cowbell.
    Kit {
        name: "Timbale Rims",
        mix: Mix { toms: 2.0, ..EVEN },
        keys: [
            k(
                M::DAMPED_KICK,
                2.4,
                P_MID,
                &[("Tune", 2.0), ("Decay", 0.5), ("Tone", 1.2)],
            ),
            k(M::TOM_15_RIM_CLICK, -4.1, P_STICK, &[("Tune", 7.0)]),
            k(
                M::TWF_SNARE,
                -1.8,
                P_MID,
                &[
                    ("Tune", 9.0),
                    ("Snares", f32::NEG_INFINITY),
                    ("Ring", 6.0),
                    ("Decay", 0.8),
                ],
            ),
            k(
                M::RIDE_22_BELL,
                -27.7,
                P_RIGHT,
                &[("Tune", 5.0), ("Decay", 0.4)],
            ),
            k(
                M::TWF_SNARE,
                -3.2,
                P_SNARE2,
                &[
                    ("Tune", 12.0),
                    ("Snares", f32::NEG_INFINITY),
                    ("Ring", 6.0),
                    ("Decay", 0.7),
                ],
            ),
            k(
                M::TOM_14,
                -4.6,
                P_T41,
                &[("Tune", 7.0), ("Decay", 0.7), ("Tone", 1.5)],
            ),
            hat(
                M::HIHAT_CLOSED,
                -18.4,
                P_HAT,
                &[("Tune", 3.0), ("Decay", 0.6)],
            ),
            k(
                M::TOM_14,
                -4.5,
                P_T43,
                &[("Tune", 9.0), ("Decay", 0.7), ("Tone", 1.5)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -34.3, P_HAT, &[]),
            k(
                M::TOM_14,
                -4.4,
                P_T45,
                &[("Tune", 11.0), ("Decay", 0.7), ("Tone", 1.5)],
            ),
            hat(
                M::HIHAT_OPEN,
                -26.7,
                P_HAT,
                &[("Tune", 3.0), ("Decay", 0.6)],
            ),
            k(
                M::TOM_14,
                -4.3,
                P_T47,
                &[("Tune", 12.0), ("Decay", 0.7), ("Tone", 1.5)],
            ),
            k(
                M::TOM_14,
                -4.2,
                P_T48,
                &[("Tune", 14.0), ("Decay", 0.7), ("Tone", 1.5)],
            ),
            k(
                M::CRASH_17,
                -22.6,
                P_CRASH,
                &[("Tune", 3.0), ("Decay", 0.7)],
            ),
            k(
                M::TOM_14,
                -4.0,
                P_T50,
                &[("Tune", 16.0), ("Decay", 0.7), ("Tone", 1.5)],
            ),
            k(M::RIDE_22_EDGE, -35.3, P_RIDE, &[("Tune", 2.0)]),
        ],
        lfos: &[],
    },
    // Brushes on everything, the kick soft and short under them.
    Kit {
        name: "Brush Train",
        mix: Mix { kick: -4.0, ..EVEN },
        keys: [
            k(
                M::KICK_24_OPEN,
                -8.4,
                P_MID,
                &[("Decay", 0.5), ("Tone", 0.6), ("Attack", 0.4)],
            ),
            k(M::SNARE_14_SIDESTICK, -13.0, P_STICK, &[("Tone", 0.7)]),
            k(M::SNARE_14_BRUSH, -0.3, P_MID, &[("Decay", 1.5)]),
            k(M::RIDE_19_SIZZLE_BRUSH, -38.8, P_RIGHT, &[]),
            k(
                M::SNARE_14_BRUSH,
                1.7,
                P_SNARE2,
                &[("Tune", 3.0), ("Decay", 0.7)],
            ),
            k(M::TOM_22_BRUSH, -14.3, P_T41, &[]),
            hat(M::HIHAT_CLOSED_BRUSH, -37.6, P_HAT, &[]),
            k(M::TOM_18_BRUSH, -8.1, P_T43, &[]),
            hat(M::HIHAT_FOOT_CHICK, -35.9, P_HAT, &[("Tone", 0.7)]),
            k(M::TOM_15_BRUSH, -14.8, P_T45, &[]),
            hat(M::HIHAT_OPEN_BRUSH, -37.3, P_HAT, &[]),
            k(M::TOM_15_BRUSH, -15.1, P_T47, &[("Tune", 2.0)]),
            k(M::TOM_14_BRUSH, -13.5, P_T48, &[("Tune", 2.0)]),
            k(M::CRASH_17_BRUSH, -40.3, P_CRASH, &[]),
            k(M::TOM_14_BRUSH, -13.8, P_T50, &[("Tune", 5.0)]),
            k(M::RIDE_22_BRUSH, -37.2, P_RIDE, &[]),
        ],
        lfos: &[],
    },
    // A small bright kick, a deep ringing snare, a sizzle crash and ride.
    Kit {
        name: "Sixties Pop",
        mix: EVEN,
        keys: [
            k(
                M::KICK_24_OPEN,
                -1.8,
                P_MID,
                &[
                    ("Tune", 4.0),
                    ("Decay", 0.8),
                    ("Lows", -4.0),
                    ("High mids", 4.0),
                    ("Tone", 1.3),
                ],
            ),
            k(M::SNARE_14_SIDESTICK, -6.8, P_STICK, &[]),
            k(
                M::SNARE_14_B,
                -2.0,
                P_MID,
                &[("Tune", -2.0), ("Decay", 1.8), ("Low mids", 3.0)],
            ),
            k(M::RIDE_22_BELL, -30.5, P_RIGHT, &[("Tune", -1.0)]),
            k(
                M::SNARE_14_A,
                -3.5,
                P_SNARE2,
                &[("Tune", -3.0), ("Decay", 1.5)],
            ),
            k(M::TOM_22, -10.8, P_T41, &[("Tune", 2.0), ("Decay", 1.5)]),
            hat(M::HIHAT_CLOSED, -20.0, P_HAT, &[("Decay", 1.2)]),
            k(M::TOM_18, -10.1, P_T43, &[("Tune", 2.0), ("Decay", 1.5)]),
            hat(M::HIHAT_FOOT_SPLASH, -35.5, P_HAT, &[]),
            k(M::TOM_15, -11.1, P_T45, &[("Tune", -1.0), ("Decay", 1.5)]),
            hat(M::HIHAT_OPEN, -27.5, P_HAT, &[("Decay", 1.2)]),
            k(M::TOM_15, -11.1, P_T47, &[("Tune", 2.0), ("Decay", 1.5)]),
            k(M::TOM_14, -8.1, P_T48, &[("Tune", 4.0), ("Decay", 1.5)]),
            k(M::CRASH_17_SIZZLE, -34.7, P_CRASH, &[]),
            k(M::TOM_14, -7.9, P_T50, &[("Tune", 7.0), ("Decay", 1.5)]),
            k(M::RIDE_19_SIZZLE, -30.0, P_RIDE, &[]),
        ],
        lfos: &[],
    },
    // A marching band: a pitched bass drum, a tight snare with its wires up, mallet toms, a clash.
    Kit {
        name: "Street Parade",
        mix: Mix {
            snare: 2.0,
            toms: 1.0,
            ..EVEN
        },
        keys: [
            k(
                M::KICK_24_OPEN,
                -6.5,
                P_MID,
                &[
                    ("Tune", 2.0),
                    ("Decay", 2.2),
                    ("Attack", 0.5),
                    ("Low mids", 4.0),
                ],
            ),
            k(M::SNARE_14_RIM_CLICK, -0.5, P_STICK, &[("Tune", 2.0)]),
            k(
                M::TWF_SNARE,
                -2.5,
                P_MID,
                &[
                    ("Tune", 4.0),
                    ("Snares", 6.0),
                    ("Snare decay", 2.0),
                    ("Crack", 4.0),
                ],
            ),
            k(M::CRASH_17_MALLET, -34.5, P_LEFT, &[]),
            k(M::SNARE_14_RIMSHOT, -0.1, P_SNARE2, &[("Tune", 3.0)]),
            k(
                M::TOM_22_MALLET,
                -9.0,
                P_T41,
                &[("Tune", 2.0), ("Decay", 1.3)],
            ),
            hat(M::HIHAT_CLOSED, -20.7, P_HAT, &[]),
            k(
                M::TOM_18_MALLET,
                -15.2,
                P_T43,
                &[("Tune", 2.0), ("Decay", 1.3)],
            ),
            hat(M::HIHAT_FOOT_SPLASH, -37.8, P_HAT, &[("Decay", 1.3)]),
            k(
                M::TOM_15_MALLET,
                -10.7,
                P_T45,
                &[("Tune", -1.0), ("Decay", 1.3)],
            ),
            hat(M::HIHAT_OPEN, -28.5, P_HAT, &[]),
            k(
                M::TOM_15_MALLET,
                -11.0,
                P_T47,
                &[("Tune", 2.0), ("Decay", 1.3)],
            ),
            k(
                M::TOM_14_MALLET,
                -5.0,
                P_T48,
                &[("Tune", 4.0), ("Decay", 1.3)],
            ),
            k(M::CRASH_17, -25.8, P_CRASH, &[("Decay", 2.0)]),
            k(
                M::TOM_14_MALLET,
                -5.2,
                P_T50,
                &[("Tune", 7.0), ("Decay", 1.3)],
            ),
            k(M::RIDE_22_MALLET, -36.9, P_RIDE, &[]),
        ],
        lfos: &[],
    },
    // A round scooped kick, a snare with its upper mids up, the ride's edge and a splash on the pedal.
    Kit {
        name: "Shuffle Club",
        mix: Mix {
            kick: -1.0,
            cymbals: 1.0,
            ..EVEN
        },
        keys: [
            k(
                M::KICK_24_OPEN,
                -7.9,
                P_MID,
                &[
                    ("Decay", 3.0),
                    ("Tone", 0.6),
                    ("Tune", 1.0),
                    ("Low mids", -8.0),
                ],
            ),
            k(M::SNARE_14_SIDESTICK, -6.8, P_STICK, &[]),
            k(
                M::SNARE_14_A,
                -1.7,
                P_MID,
                &[("Tune", 1.0), ("Decay", 1.3), ("High mids", 4.0)],
            ),
            k(M::RIDE_22_BELL, -29.5, P_RIGHT, &[]),
            k(M::SNARE_14_EDGE, -1.9, P_SNARE2, &[]),
            k(M::TOM_22, -9.7, P_T41, &[("Tune", 1.0), ("Decay", 1.2)]),
            hat(M::HIHAT_CLOSED, -19.3, P_HAT, &[]),
            k(M::TOM_18, -9.0, P_T43, &[("Tune", 1.0), ("Decay", 1.2)]),
            hat(M::HIHAT_FOOT_SPLASH, -35.5, P_HAT, &[]),
            k(M::TOM_15, -10.4, P_T45, &[("Tune", -2.0), ("Decay", 1.2)]),
            hat(M::HIHAT_HALF_OPEN, -26.9, P_HAT, &[]),
            k(M::TOM_15, -10.5, P_T47, &[("Tune", 1.0), ("Decay", 1.2)]),
            k(M::TOM_14, -7.4, P_T48, &[("Tune", 3.0), ("Decay", 1.2)]),
            k(M::CRASH_17_SIZZLE, -34.2, P_CRASH, &[("Decay", 1.2)]),
            k(M::TOM_14, -7.2, P_T50, &[("Tune", 6.0), ("Decay", 1.2)]),
            k(M::RIDE_22_EDGE, -33.6, P_RIDE, &[("Decay", 1.3)]),
        ],
        lfos: &[],
    },
    // Four on the floor: a sub-heavy kick, a bright snare, synthesized toms that fall, hats up front.
    Kit {
        name: "Disco Floor",
        mix: Mix { hats: 2.0, ..EVEN },
        keys: [
            k(
                M::DAMPED_KICK,
                -1.9,
                P_MID,
                &[
                    ("Decay", 0.8),
                    ("Attack", 2.5),
                    ("Tune", -2.0),
                    ("Sub", 6.0),
                ],
            ),
            k(M::SNARE_14_SIDESTICK, -8.4, P_STICK, &[("Tone", 1.3)]),
            k(
                M::SNARE_14_A,
                -2.6,
                P_MID,
                &[("Tune", 3.0), ("Decay", 0.8), ("Highs", 4.0)],
            ),
            k(
                M::SNARE_14_RIMSHOT,
                0.6,
                P_SNARE2,
                &[("Tune", 6.0), ("Decay", 0.3)],
            ),
            k(
                M::TWF_SNARE,
                -2.9,
                P_SNARE2,
                &[
                    ("Tune", 2.0),
                    ("Noise", 6.0),
                    ("Snares", -6.0),
                    ("Decay", 0.7),
                ],
            ),
            k(
                M::RINGING_KICK,
                -12.9,
                P_T41,
                &[
                    ("Tune", 10.0),
                    ("Pitch drop", 4.0),
                    ("Decay", 0.6),
                    ("Click", -6.0),
                ],
            ),
            hat(M::HIHAT_CLOSED, -21.6, P_HAT, &[("Tone", 1.3)]),
            k(
                M::RINGING_KICK,
                -13.0,
                P_T43,
                &[
                    ("Tune", 13.0),
                    ("Pitch drop", 4.0),
                    ("Decay", 0.6),
                    ("Click", -6.0),
                ],
            ),
            hat(M::HIHAT_FOOT_CHICK, -32.3, P_HAT, &[]),
            k(
                M::RINGING_KICK,
                -13.1,
                P_T45,
                &[
                    ("Tune", 15.0),
                    ("Pitch drop", 4.0),
                    ("Decay", 0.6),
                    ("Click", -6.0),
                ],
            ),
            hat(
                M::HIHAT_OPEN,
                -26.2,
                P_HAT,
                &[("Tone", 1.3), ("Decay", 0.6)],
            ),
            k(
                M::RINGING_KICK,
                -13.0,
                P_T47,
                &[
                    ("Tune", 17.0),
                    ("Pitch drop", 4.0),
                    ("Decay", 0.6),
                    ("Click", -6.0),
                ],
            ),
            k(
                M::RINGING_KICK,
                -13.1,
                P_T48,
                &[
                    ("Tune", 19.0),
                    ("Pitch drop", 4.0),
                    ("Decay", 0.6),
                    ("Click", -6.0),
                ],
            ),
            k(M::CRASH_17, -24.3, P_CRASH, &[("Tone", 1.2)]),
            k(
                M::RINGING_KICK,
                -13.1,
                P_T50,
                &[
                    ("Tune", 22.0),
                    ("Pitch drop", 4.0),
                    ("Decay", 0.6),
                    ("Click", -6.0),
                ],
            ),
            k(M::RIDE_19_SIZZLE, -33.5, P_RIDE, &[("Tone", 1.2)]),
        ],
        lfos: &[],
    },
    // A sampled break: boxy, a little dark, the kick tuned down and short.
    Kit {
        name: "Break Loop",
        mix: EVEN,
        keys: [
            k(
                M::KICK_24_OPEN,
                0.2,
                P_MID,
                &[
                    ("Tone", 0.7),
                    ("Decay", 0.5),
                    ("Low mids", 5.0),
                    ("Tune", -2.0),
                ],
            ),
            k(M::SNARE_14_SIDESTICK, -6.7, P_STICK, &[("Tone", 0.8)]),
            k(
                M::SNARE_14_A,
                -1.9,
                P_MID,
                &[
                    ("Tone", 0.8),
                    ("Low mids", 5.0),
                    ("Decay", 0.8),
                    ("Tune", 2.0),
                ],
            ),
            k(
                M::SNARE_14_B,
                -0.5,
                P_SNARE2,
                &[("Tune", 5.0), ("Decay", 0.4), ("Tone", 0.8)],
            ),
            k(M::SNARE_14_RIMSHOT, -1.4, P_SNARE2, &[("Tone", 0.8)]),
            k(M::TOM_22, -7.5, P_T41, &[("Tone", 0.7), ("Decay", 0.7)]),
            hat(M::HIHAT_CLOSED, -17.1, P_HAT, &[("Tone", 0.8)]),
            k(M::TOM_18, -8.3, P_T43, &[("Tone", 0.7), ("Decay", 0.7)]),
            hat(M::HIHAT_FOOT_CHICK, -33.4, P_HAT, &[]),
            k(
                M::TOM_15,
                -10.6,
                P_T45,
                &[("Tune", -3.0), ("Tone", 0.7), ("Decay", 0.7)],
            ),
            hat(M::HIHAT_HALF_OPEN, -25.7, P_HAT, &[("Tone", 0.8)]),
            k(M::TOM_15, -11.0, P_T47, &[("Tone", 0.7), ("Decay", 0.7)]),
            k(
                M::TOM_14,
                -5.7,
                P_T48,
                &[("Tune", 2.0), ("Tone", 0.7), ("Decay", 0.7)],
            ),
            k(
                M::CRASH_17,
                -21.2,
                P_CRASH,
                &[("Tone", 0.8), ("Decay", 0.7)],
            ),
            k(
                M::TOM_14,
                -5.6,
                P_T50,
                &[("Tune", 5.0), ("Tone", 0.7), ("Decay", 0.7)],
            ),
            k(M::RIDE_22, -27.5, P_RIDE, &[("Tone", 0.8)]),
        ],
        lfos: &[],
    },
    // A sub kick under a tight snare tuned a fifth up, hats short and bright.
    Kit {
        name: "Jungle Speed",
        mix: Mix {
            snare: -1.0,
            ..EVEN
        },
        keys: [
            k(
                M::RINGING_KICK,
                -12.9,
                P_MID,
                &[
                    ("Tune", -7.0),
                    ("Decay", 1.6),
                    ("Click", -6.0),
                    ("Pitch drop", 1.5),
                ],
            ),
            k(M::SNARE_14_RIM_CLICK, -1.2, P_STICK, &[("Tune", 4.0)]),
            k(
                M::TWF_SNARE,
                -2.0,
                P_MID,
                &[
                    ("Tune", 7.0),
                    ("Decay", 0.5),
                    ("Crack", 6.0),
                    ("Snares", 2.0),
                ],
            ),
            k(
                M::SNARE_14_RIMSHOT,
                -1.0,
                P_SNARE2,
                &[("Tune", 5.0), ("Decay", 0.5)],
            ),
            k(
                M::SNARE_14_B,
                -0.7,
                P_SNARE2,
                &[("Tune", 7.0), ("Decay", 0.4), ("Tone", 1.5)],
            ),
            k(M::TOM_22, -8.5, P_T41, &[("Tune", 3.0), ("Decay", 0.6)]),
            hat(
                M::HIHAT_CLOSED,
                -23.5,
                P_HAT,
                &[("Tone", 1.5), ("Decay", 0.5), ("Tune", 3.0)],
            ),
            k(M::TOM_18, -7.8, P_T43, &[("Tune", 3.0), ("Decay", 0.6)]),
            hat(M::HIHAT_FOOT_CHICK, -35.2, P_HAT, &[]),
            k(M::TOM_15, -9.9, P_T45, &[("Decay", 0.6)]),
            hat(
                M::HIHAT_OPEN,
                -29.6,
                P_HAT,
                &[("Tone", 1.5), ("Decay", 0.5)],
            ),
            k(M::TOM_15, -10.2, P_T47, &[("Tune", 3.0), ("Decay", 0.6)]),
            k(M::TOM_14, -6.8, P_T48, &[("Tune", 5.0), ("Decay", 0.6)]),
            k(
                M::CRASH_17,
                -24.1,
                P_CRASH,
                &[("Tone", 1.3), ("Decay", 0.6)],
            ),
            k(M::TOM_14, -6.6, P_T50, &[("Tune", 8.0), ("Decay", 0.6)]),
            k(M::RIDE_19_SIZZLE, -35.4, P_RIDE, &[("Tone", 1.3)]),
        ],
        lfos: &[],
    },
    // Everything dark: a soft synthesized thump, the snare's edge, the cymbals well back.
    Kit {
        name: "Lo-Fi Den",
        mix: Mix {
            cymbals: -3.0,
            ..EVEN
        },
        keys: [
            k(
                M::RINGING_KICK,
                -9.5,
                P_MID,
                &[
                    ("Tone", 0.3),
                    ("Decay", 0.9),
                    ("Tune", -2.0),
                    ("Click", -12.0),
                ],
            ),
            k(M::SNARE_14_SIDESTICK, -8.0, P_STICK, &[("Tone", 0.4)]),
            k(
                M::SNARE_14_EDGE,
                -0.1,
                P_MID,
                &[("Tone", 0.35), ("Tune", -2.0)],
            ),
            k(M::CRASH_17_SIZZLE_CHOKE, -29.0, P_LEFT, &[("Tone", 0.4)]).choke(SIZZLE),
            k(M::SNARE_14_MALLET, -6.7, P_SNARE2, &[("Tone", 0.4)]),
            k(M::TOM_22, -13.6, P_T41, &[("Tune", -1.0), ("Tone", 0.35)]),
            hat(M::HIHAT_CLOSED, -15.1, P_HAT, &[("Tone", 0.4)]),
            k(M::TOM_18, -17.2, P_T43, &[("Tune", -1.0), ("Tone", 0.35)]),
            hat(M::HIHAT_FOOT_CHICK, -30.9, P_HAT, &[("Tone", 0.4)]),
            k(M::TOM_15, -19.1, P_T45, &[("Tune", -4.0), ("Tone", 0.35)]),
            hat(M::HIHAT_HALF_OPEN, -23.7, P_HAT, &[("Tone", 0.4)]),
            k(M::TOM_15, -19.5, P_T47, &[("Tune", -1.0), ("Tone", 0.35)]),
            k(M::TOM_14, -8.6, P_T48, &[("Tune", 1.0), ("Tone", 0.35)]),
            k(M::CRASH_17_SIZZLE, -38.8, P_CRASH, &[("Tone", 0.4)]).choke(SIZZLE),
            k(M::TOM_14, -8.6, P_T50, &[("Tune", 4.0), ("Tone", 0.35)]),
            k(M::RIDE_22, -27.5, P_RIDE, &[("Tone", 0.4)]),
        ],
        lfos: &[],
    },
    // ---- Brushes and mallets --------------------------------------------------------------------
    // A small kick tuned way up with its lows off, toms tuned high, the ride and the pedal hat in front.
    Kit {
        name: "Jazz Cellar",
        mix: Mix {
            kick: -4.0,
            cymbals: 2.0,
            hats: 2.0,
            ..EVEN
        },
        keys: [
            k(
                M::KICK_24_OPEN,
                -9.9,
                P_MID,
                &[
                    ("Tune", 9.0),
                    ("Decay", 2.0),
                    ("Lows", -9.0),
                    ("Attack", 0.5),
                ],
            ),
            k(M::SNARE_14_SIDESTICK, -6.8, P_STICK, &[]),
            k(M::SNARE_14_B, 0.0, P_MID, &[("Tune", 3.0), ("Decay", 1.2)]),
            k(M::RIDE_22_BELL, -28.5, P_RIGHT, &[]),
            k(M::SNARE_14_MALLET, -2.8, P_SNARE2, &[("Tune", 2.0)]),
            k(M::TOM_22, -11.2, P_T41, &[("Tune", 5.0), ("Decay", 1.6)]),
            hat(M::HIHAT_CLOSED, -17.3, P_HAT, &[]),
            k(M::TOM_18, -10.8, P_T43, &[("Tune", 5.0), ("Decay", 1.6)]),
            hat(M::HIHAT_FOOT_CHICK, -31.2, P_HAT, &[]),
            k(M::TOM_15, -11.2, P_T45, &[("Tune", 2.0), ("Decay", 1.6)]),
            hat(M::HIHAT_HALF_OPEN, -24.9, P_HAT, &[]),
            k(M::TOM_15, -11.1, P_T47, &[("Tune", 5.0), ("Decay", 1.6)]),
            k(M::TOM_14, -8.1, P_T48, &[("Tune", 7.0), ("Decay", 1.6)]),
            k(M::CRASH_17_SIZZLE, -32.7, P_CRASH, &[]),
            k(M::TOM_14, -7.9, P_T50, &[("Tune", 10.0), ("Decay", 1.6)]),
            k(M::RIDE_22, -28.5, P_RIDE, &[("Decay", 1.5)]),
        ],
        lfos: &[],
    },
    // The pillowed kick an octave up, a ringing snare with its wires low, six toms tuned high.
    Kit {
        name: "Bebop Small",
        mix: Mix {
            kick: -5.0,
            cymbals: 2.0,
            ..EVEN
        },
        keys: [
            k(
                M::DAMPED_KICK,
                -11.4,
                P_MID,
                &[("Tune", 12.0), ("Decay", 1.4)],
            ),
            k(M::SNARE_14_SIDESTICK, -6.9, P_STICK, &[("Tune", 2.0)]),
            k(
                M::TWF_SNARE,
                -4.1,
                P_MID,
                &[
                    ("Tune", 6.0),
                    ("Snares", -3.0),
                    ("Ring", 4.0),
                    ("Decay", 1.4),
                ],
            ),
            k(M::RIDE_19_SIZZLE_EDGE, -33.2, P_RIGHT, &[]),
            k(M::SNARE_14_B, -1.4, P_SNARE2, &[("Tune", 5.0)]),
            k(M::TOM_14, -8.2, P_T41, &[("Tune", 3.0), ("Decay", 1.5)]),
            hat(M::HIHAT_CLOSED, -19.3, P_HAT, &[("Tune", 2.0)]),
            k(M::TOM_14, -8.1, P_T43, &[("Tune", 5.0), ("Decay", 1.5)]),
            hat(M::HIHAT_FOOT_CHICK, -33.2, P_HAT, &[]),
            k(M::TOM_14, -7.9, P_T45, &[("Tune", 7.0), ("Decay", 1.5)]),
            hat(M::HIHAT_OPEN, -27.1, P_HAT, &[("Tune", 2.0)]),
            k(M::TOM_14, -7.7, P_T47, &[("Tune", 9.0), ("Decay", 1.5)]),
            k(M::TOM_14, -7.6, P_T48, &[("Tune", 10.0), ("Decay", 1.5)]),
            k(M::CRASH_17_SIZZLE, -32.8, P_CRASH, &[("Tune", 2.0)]),
            k(M::TOM_14, -7.5, P_T50, &[("Tune", 12.0), ("Decay", 1.5)]),
            k(M::RIDE_19_SIZZLE, -28.0, P_RIDE, &[]),
        ],
        lfos: &[],
    },
    // Slow brushes: a soft pillowed kick, the brushed snare long, brushed cymbals.
    Kit {
        name: "Brush Ballad",
        mix: Mix { kick: -5.0, ..EVEN },
        keys: [
            k(
                M::DAMPED_KICK,
                -9.0,
                P_MID,
                &[
                    ("Tone", 0.5),
                    ("Decay", 0.7),
                    ("Attack", 0.3),
                    ("Tune", 2.0),
                ],
            ),
            k(
                M::SNARE_14_SIDESTICK,
                -12.8,
                P_STICK,
                &[("Tone", 0.6), ("Decay", 1.3)],
            ),
            k(
                M::SNARE_14_BRUSH,
                -0.9,
                P_MID,
                &[("Decay", 2.0), ("Tone", 0.8)],
            ),
            k(M::CRASH_17_SIZZLE_BRUSH, -36.2, P_LEFT, &[]),
            k(M::SNARE_14_MALLET, -9.1, P_SNARE2, &[("Tone", 0.6)]),
            k(
                M::TOM_22_BRUSH,
                -14.2,
                P_T41,
                &[("Tune", -2.0), ("Decay", 1.6)],
            ),
            hat(M::HIHAT_CLOSED_BRUSH, -37.1, P_HAT, &[("Decay", 1.3)]),
            k(
                M::TOM_18_BRUSH,
                -8.5,
                P_T43,
                &[("Tune", -2.0), ("Decay", 1.6)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -33.6, P_HAT, &[("Tone", 0.6)]),
            k(
                M::TOM_15_BRUSH,
                -15.0,
                P_T45,
                &[("Tune", -2.0), ("Decay", 1.6)],
            ),
            hat(M::HIHAT_OPEN_BRUSH, -36.6, P_HAT, &[("Decay", 1.3)]),
            k(M::TOM_15_BRUSH, -15.3, P_T47, &[("Decay", 1.6)]),
            k(M::TOM_14_BRUSH, -13.7, P_T48, &[("Decay", 1.6)]),
            k(M::CRASH_17_BRUSH, -39.5, P_CRASH, &[("Decay", 1.3)]),
            k(
                M::TOM_14_BRUSH,
                -14.0,
                P_T50,
                &[("Tune", 3.0), ("Decay", 1.6)],
            ),
            k(M::RIDE_22_BRUSH, -36.6, P_RIDE, &[("Decay", 1.3)]),
        ],
        lfos: &[],
    },
    // Bright brushes: a long dark kick, the brushed snare tuned up, toms up a third.
    Kit {
        name: "Brush Swing",
        mix: Mix { kick: -4.0, ..EVEN },
        keys: [
            k(
                M::DAMPED_KICK,
                -19.9,
                P_MID,
                &[
                    ("Tune", 4.0),
                    ("Decay", 1.6),
                    ("Tone", 0.5),
                    ("Attack", 0.4),
                ],
            ),
            k(M::TOM_14_RIM_CLICK, -7.9, P_STICK, &[]),
            k(
                M::SNARE_14_BRUSH,
                1.3,
                P_MID,
                &[("Tone", 1.6), ("Tune", 3.0), ("Decay", 0.8)],
            ),
            k(M::RIDE_19_SIZZLE_BRUSH, -43.0, P_RIGHT, &[("Tone", 1.3)]),
            k(
                M::SNARE_14_EDGE,
                -8.8,
                P_SNARE2,
                &[("Tune", 2.0), ("Tone", 0.8)],
            ),
            k(
                M::TOM_22_BRUSH,
                -15.5,
                P_T41,
                &[("Tune", 4.0), ("Tone", 1.3)],
            ),
            hat(M::HIHAT_CLOSED_BRUSH, -42.6, P_HAT, &[("Tone", 1.4)]),
            k(
                M::TOM_18_BRUSH,
                -9.3,
                P_T43,
                &[("Tune", 4.0), ("Tone", 1.3)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -40.3, P_HAT, &[]),
            k(
                M::TOM_15_BRUSH,
                -16.1,
                P_T45,
                &[("Tune", 4.0), ("Tone", 1.3)],
            ),
            hat(M::HIHAT_OPEN_BRUSH, -41.9, P_HAT, &[("Tone", 1.4)]),
            k(
                M::TOM_15_BRUSH,
                -16.2,
                P_T47,
                &[("Tune", 6.0), ("Tone", 1.3)],
            ),
            k(
                M::TOM_14_BRUSH,
                -14.7,
                P_T48,
                &[("Tune", 6.0), ("Tone", 1.3)],
            ),
            k(M::CRASH_17_SIZZLE_BRUSH, -38.5, P_CRASH, &[]),
            k(
                M::TOM_14_BRUSH,
                -14.9,
                P_T50,
                &[("Tune", 9.0), ("Tone", 1.3)],
            ),
            k(M::RIDE_19_SIZZLE_BRUSH, -39.5, P_RIDE, &[]),
        ],
        lfos: &[],
    },
    // Soft mallets on everything, a deep slow kick, the toms in front for rolls.
    Kit {
        name: "Mallet Rolls",
        mix: Mix { toms: 2.0, ..EVEN },
        keys: [
            k(
                M::KICK_24_OPEN,
                -3.2,
                P_MID,
                &[
                    ("Attack", 0.3),
                    ("Decay", 2.5),
                    ("Tune", -4.0),
                    ("Lows", 6.0),
                ],
            ),
            k(M::TOM_22_RIM_CLICK, -6.2, P_STICK, &[]),
            k(M::SNARE_14_MALLET, -3.0, P_MID, &[("Decay", 1.6)]),
            k(M::CHINA_18_MALLET, -36.6, P_RIGHT, &[]),
            k(
                M::SNARE_14_MALLET,
                -3.9,
                P_SNARE2,
                &[("Tune", 4.0), ("Decay", 1.2)],
            ),
            k(M::TOM_22_MALLET, -6.4, P_T41, &[("Decay", 1.4)]),
            hat(M::HIHAT_CLOSED, -15.9, P_HAT, &[("Tone", 0.7)]),
            k(M::TOM_18_MALLET, -12.6, P_T43, &[("Decay", 1.4)]),
            hat(M::HIHAT_FOOT_SPLASH, -32.6, P_HAT, &[("Tone", 0.7)]),
            k(
                M::TOM_15_MALLET,
                -8.3,
                P_T45,
                &[("Tune", -3.0), ("Decay", 1.4)],
            ),
            hat(M::HIHAT_OPEN, -25.7, P_HAT, &[("Tone", 0.7)]),
            k(M::TOM_15_MALLET, -8.7, P_T47, &[("Decay", 1.4)]),
            k(
                M::TOM_14_MALLET,
                -2.8,
                P_T48,
                &[("Tune", 2.0), ("Decay", 1.4)],
            ),
            k(M::CRASH_17_SIZZLE_MALLET, -34.1, P_CRASH, &[]),
            k(
                M::TOM_14_MALLET,
                -2.9,
                P_T50,
                &[("Tune", 5.0), ("Decay", 1.4)],
            ),
            k(M::RIDE_19_SIZZLE_MALLET, -32.0, P_RIDE, &[]),
        ],
        lfos: &[],
    },
    // The orchestra: a long soft bass drum, a concert snare, mallet toms tuned as timpani, a gong.
    Kit {
        name: "Concert Hall",
        mix: Mix {
            toms: 3.0,
            kick: -2.0,
            ..EVEN
        },
        keys: [
            k(
                M::KICK_24_OPEN,
                -4.7,
                P_MID,
                &[
                    ("Tune", -6.0),
                    ("Decay", 5.0),
                    ("Attack", 0.25),
                    ("Low mids", -6.0),
                ],
            ),
            k(M::SNARE_14_RIM_CLICK, -0.1, P_STICK, &[]),
            k(
                M::TWF_SNARE,
                -4.8,
                P_MID,
                &[
                    ("Tune", 3.0),
                    ("Snares", 6.0),
                    ("Decay", 1.6),
                    ("Crack", -3.0),
                ],
            ),
            k(
                M::CHINA_18_MALLET,
                -35.7,
                P_RIGHT,
                &[("Tune", -12.0), ("Decay", 3.0)],
            ),
            k(M::SNARE_14_MALLET, -4.4, P_SNARE2, &[("Decay", 1.4)]),
            k(M::TOM_22_MALLET, -9.4, P_T41, &[("Decay", 3.0)]),
            hat(M::HIHAT_CLOSED, -19.3, P_HAT, &[]),
            k(
                M::TOM_22_MALLET,
                -10.1,
                P_T43,
                &[("Tune", 3.0), ("Decay", 3.0)],
            ),
            hat(M::HIHAT_FOOT_SPLASH, -36.9, P_HAT, &[("Decay", 1.5)]),
            k(
                M::TOM_22_MALLET,
                -10.4,
                P_T45,
                &[("Tune", 5.0), ("Decay", 3.0)],
            ),
            hat(M::HIHAT_OPEN, -28.2, P_HAT, &[("Decay", 1.5)]),
            k(
                M::TOM_22_MALLET,
                -10.3,
                P_T47,
                &[("Tune", 7.0), ("Decay", 3.0)],
            ),
            k(
                M::TOM_22_MALLET,
                -10.1,
                P_T48,
                &[("Tune", 10.0), ("Decay", 3.0)],
            ),
            k(M::CRASH_17, -25.0, P_CRASH, &[("Decay", 2.5)]),
            k(
                M::TOM_22_MALLET,
                -9.8,
                P_T50,
                &[("Tune", 12.0), ("Decay", 3.0)],
            ),
            k(M::RIDE_22_MALLET, -37.2, P_RIDE, &[("Decay", 2.0)]),
        ],
        lfos: &[],
    },
    // Cymbals on the toms' keys too: a china, a ride's edge, a sizzle, a mallet crash, a bell.
    Kit {
        name: "Cymbal Garden",
        mix: Mix {
            cymbals: 3.0,
            ..EVEN
        },
        keys: [
            k(
                M::DAMPED_KICK,
                -8.1,
                P_MID,
                &[
                    ("Tune", -6.0),
                    ("Decay", 2.0),
                    ("Sub", 8.0),
                    ("Attack", 0.5),
                ],
            ),
            k(M::SNARE_14_RIM_CLICK, -0.1, P_STICK, &[]),
            k(
                M::SNARE_14_A,
                0.3,
                P_MID,
                &[("Tune", -5.0), ("Decay", 0.6), ("High mids", 5.0)],
            ),
            k(M::STACK, -35.0, P_LEFT, &[]),
            k(M::SNARE_14_EDGE, -3.6, P_SNARE2, &[]),
            k(M::CHINA_18, -34.6, P_T41, &[("Decay", 1.2)]),
            hat(M::HIHAT_QUARTER_OPEN, -27.1, P_HAT, &[]),
            k(M::RIDE_22_EDGE, -32.9, P_T43, &[]),
            hat(M::HIHAT_FOOT_SPLASH, -37.2, P_HAT, &[]),
            k(M::CRASH_17_SIZZLE, -33.4, P_T45, &[]),
            hat(M::HIHAT_OPEN, -28.8, P_HAT, &[]),
            k(M::RIDE_19_SIZZLE_EDGE, -33.9, P_T47, &[]),
            k(M::CRASH_17_MALLET, -31.9, P_T48, &[("Tune", 3.0)]),
            k(M::CRASH_17, -21.2, P_CRASH, &[]),
            k(M::RIDE_22_BELL, -29.2, P_T50, &[("Tune", 3.0)]),
            k(M::RIDE_19_SIZZLE, -28.8, P_RIDE, &[]),
        ],
        lfos: &[],
    },
    // Rims: a rimshot snare, the snare's edge, the toms' rim clicks, a short punchy kick.
    Kit {
        name: "Rim Shop",
        mix: Mix { toms: 1.0, ..EVEN },
        keys: [
            k(
                M::DAMPED_KICK,
                0.9,
                P_MID,
                &[
                    ("Decay", 0.4),
                    ("Tune", 3.0),
                    ("Attack", 2.0),
                    ("Overtone", 6.0),
                ],
            ),
            k(M::SNARE_14_SIDESTICK, -10.2, P_STICK, &[("Tune", 2.0)]),
            k(
                M::SNARE_14_RIMSHOT,
                0.2,
                P_MID,
                &[("Tune", 2.0), ("Decay", 0.6)],
            ),
            k(M::SNARE_14_RIM_CLICK, -1.5, P_SNARE2, &[("Tune", 4.0)]),
            k(
                M::SNARE_14_EDGE,
                -2.6,
                P_SNARE2,
                &[("Tune", 3.0), ("Decay", 0.6)],
            ),
            k(M::TOM_22_RIM_CLICK, -9.5, P_T41, &[]),
            hat(M::HIHAT_CLOSED, -20.5, P_HAT, &[("Decay", 0.6)]),
            k(M::TOM_18_RIM_CLICK, -10.4, P_T43, &[]),
            hat(M::HIHAT_FOOT_CHICK, -36.5, P_HAT, &[]),
            k(M::TOM_15_RIM_CLICK, -5.7, P_T45, &[("Tune", -3.0)]),
            hat(M::HIHAT_HALF_OPEN, -28.5, P_HAT, &[("Decay", 0.6)]),
            k(M::TOM_15_RIM_CLICK, -5.8, P_T47, &[]),
            k(M::TOM_14_RIM_CLICK, -4.3, P_T48, &[("Tune", 2.0)]),
            k(M::CRASH_17, -24.2, P_CRASH, &[("Decay", 0.6)]),
            k(M::TOM_14_RIM_CLICK, -4.7, P_T50, &[("Tune", 5.0)]),
            k(M::RIDE_22_EDGE, -36.9, P_RIDE, &[("Decay", 0.7)]),
        ],
        lfos: &[],
    },
    // Quiet and gentle: a soft pillowed kick, a mallet snare, mallet toms, brushed cymbals well back.
    Kit {
        name: "Soft Touch",
        mix: Mix {
            cymbals: -2.0,
            ..EVEN
        },
        keys: [
            k(
                M::DAMPED_KICK,
                -1.2,
                P_MID,
                &[
                    ("Attack", 0.25),
                    ("Tone", 0.6),
                    ("Decay", 1.2),
                    ("Body", -4.0),
                ],
            ),
            k(M::SNARE_14_SIDESTICK, -5.7, P_STICK, &[("Attack", 0.4)]),
            k(M::SNARE_14_MALLET, -2.3, P_MID, &[("Tone", 0.6)]),
            k(M::RIDE_22_BRUSH, -30.5, P_RIGHT, &[("Tone", 0.7)]),
            k(M::SNARE_14_BRUSH, 0.0, P_SNARE2, &[]),
            k(
                M::TOM_22_MALLET,
                -9.5,
                P_T41,
                &[("Tune", -2.0), ("Tone", 0.6)],
            ),
            hat(M::HIHAT_CLOSED_BRUSH, -28.0, P_HAT, &[("Tone", 0.7)]),
            k(
                M::TOM_18_MALLET,
                -12.6,
                P_T43,
                &[("Tune", -2.0), ("Tone", 0.6)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -28.8, P_HAT, &[("Tone", 0.6)]),
            k(
                M::TOM_15_MALLET,
                -9.6,
                P_T45,
                &[("Tune", -5.0), ("Tone", 0.6)],
            ),
            hat(M::HIHAT_OPEN_BRUSH, -27.8, P_HAT, &[("Tone", 0.7)]),
            k(
                M::TOM_15_MALLET,
                -10.1,
                P_T47,
                &[("Tune", -2.0), ("Tone", 0.6)],
            ),
            k(M::TOM_14_MALLET, -4.5, P_T48, &[("Tone", 0.6)]),
            k(M::CRASH_17_SIZZLE_BRUSH, -30.2, P_CRASH, &[("Tone", 0.7)]),
            k(
                M::TOM_14_MALLET,
                -4.7,
                P_T50,
                &[("Tune", 3.0), ("Tone", 0.6)],
            ),
            k(M::RIDE_22_BRUSH, -32.8, P_RIDE, &[]),
        ],
        lfos: &[],
    },
    // ---- Far past the drum ----------------------------------------------------------------------
    // One tom on six notes of a scale, and a seventh on 39; a long open kick under them.
    Kit {
        name: "Tuned Toms",
        mix: Mix { toms: 2.0, ..EVEN },
        keys: [
            k(
                M::RINGING_KICK,
                -14.0,
                P_MID,
                &[
                    ("Tune", 3.0),
                    ("Decay", 1.5),
                    ("Ring", 8.0),
                    ("Ring decay", 2.0),
                ],
            ),
            k(M::SNARE_14_SIDESTICK, -7.4, P_STICK, &[]),
            k(
                M::SNARE_14_RIMSHOT,
                -0.2,
                P_MID,
                &[("Tune", -2.0), ("Decay", 1.4)],
            ),
            k(M::TOM_14, -6.1, P_RIGHT, &[("Tune", 14.0), ("Decay", 1.6)]),
            k(M::SNARE_14_B, -1.7, P_SNARE2, &[("Tune", 2.0)]),
            k(
                M::TOM_14,
                -7.1,
                P_T41,
                &[("Tune", -5.0), ("Decay", 1.6), ("Tone", 1.2)],
            ),
            hat(M::HIHAT_CLOSED, -19.9, P_HAT, &[]),
            k(
                M::TOM_14,
                -7.2,
                P_T43,
                &[("Tune", -3.0), ("Decay", 1.6), ("Tone", 1.2)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -33.8, P_HAT, &[]),
            k(M::TOM_14, -7.2, P_T45, &[("Decay", 1.6), ("Tone", 1.2)]),
            hat(M::HIHAT_OPEN, -27.6, P_HAT, &[]),
            k(
                M::TOM_14,
                -7.1,
                P_T47,
                &[("Tune", 2.0), ("Decay", 1.6), ("Tone", 1.2)],
            ),
            k(
                M::TOM_14,
                -7.0,
                P_T48,
                &[("Tune", 4.0), ("Decay", 1.6), ("Tone", 1.2)],
            ),
            k(M::CRASH_17, -23.0, P_CRASH, &[]),
            k(
                M::TOM_14,
                -6.9,
                P_T50,
                &[("Tune", 7.0), ("Decay", 1.6), ("Tone", 1.2)],
            ),
            k(M::RIDE_22, -29.8, P_RIDE, &[]),
        ],
        lfos: &[],
    },
    // A long synthesized boom far down that falls in pitch, a noisy snare, synthesized toms, hats tuned up.
    Kit {
        name: "Sub Boom",
        mix: Mix {
            snare: -2.0,
            cymbals: -3.0,
            ..EVEN
        },
        keys: [
            k(
                M::RINGING_KICK,
                -14.2,
                P_MID,
                &[
                    ("Tune", -9.0),
                    ("Decay", 4.0),
                    ("Pitch drop", 3.0),
                    ("Pitch decay", 2.0),
                    ("Click", 3.0),
                ],
            ),
            k(
                M::SNARE_14_RIM_CLICK,
                -1.6,
                P_STICK,
                &[("Tune", 5.0), ("Decay", 0.5)],
            ),
            k(
                M::TWF_SNARE,
                -2.2,
                P_MID,
                &[
                    ("Tune", 3.0),
                    ("Noise", 6.0),
                    ("Head", -3.0),
                    ("Decay", 0.8),
                ],
            ),
            k(
                M::SNARE_14_RIMSHOT,
                0.8,
                P_SNARE2,
                &[("Tune", 8.0), ("Decay", 0.3)],
            ),
            k(
                M::TWF_SNARE,
                -4.1,
                P_SNARE2,
                &[
                    ("Tune", 6.0),
                    ("Noise", 8.0),
                    ("Snares", f32::NEG_INFINITY),
                    ("Decay", 0.6),
                ],
            ),
            k(
                M::RINGING_KICK,
                -15.0,
                P_T41,
                &[("Tune", -2.0), ("Decay", 1.5), ("Pitch drop", 2.0)],
            ),
            hat(
                M::HIHAT_CLOSED,
                -20.6,
                P_HAT,
                &[("Tune", 5.0), ("Tone", 1.5), ("Decay", 0.4)],
            ),
            k(
                M::RINGING_KICK,
                -15.4,
                P_T43,
                &[("Tune", 1.0), ("Decay", 1.5), ("Pitch drop", 2.0)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -33.3, P_HAT, &[("Tune", 5.0)]),
            k(
                M::RINGING_KICK,
                -15.7,
                P_T45,
                &[("Tune", 4.0), ("Decay", 1.5), ("Pitch drop", 2.0)],
            ),
            hat(
                M::HIHAT_OPEN,
                -27.8,
                P_HAT,
                &[("Tune", 5.0), ("Tone", 1.5), ("Decay", 0.5)],
            ),
            k(
                M::RINGING_KICK,
                -15.9,
                P_T47,
                &[("Tune", 7.0), ("Decay", 1.5), ("Pitch drop", 2.0)],
            ),
            k(
                M::RINGING_KICK,
                -16.0,
                P_T48,
                &[("Tune", 10.0), ("Decay", 1.5), ("Pitch drop", 2.0)],
            ),
            k(
                M::CRASH_17,
                -24.5,
                P_CRASH,
                &[("Tune", 4.0), ("Decay", 0.7)],
            ),
            k(
                M::RINGING_KICK,
                -16.0,
                P_T50,
                &[("Tune", 13.0), ("Decay", 1.5), ("Pitch drop", 2.0)],
            ),
            k(
                M::RIDE_22_BELL,
                -30.6,
                P_RIDE,
                &[("Tune", 7.0), ("Decay", 0.5)],
            ),
        ],
        lfos: &[],
    },
    // Everything an octave and more up and short: a toy kit.
    Kit {
        name: "Toy Box",
        mix: EVEN,
        keys: [
            k(
                M::DAMPED_KICK,
                -2.2,
                P_MID,
                &[("Tune", 14.0), ("Decay", 0.4)],
            ),
            k(M::SNARE_14_SIDESTICK, -10.8, P_STICK, &[("Tune", 12.0)]),
            k(M::TWF_SNARE, 0.4, P_MID, &[("Tune", 12.0), ("Decay", 0.4)]),
            k(
                M::RIDE_22_BELL,
                -30.7,
                P_RIGHT,
                &[("Tune", 12.0), ("Decay", 0.5)],
            ),
            k(
                M::SNARE_14_RIMSHOT,
                -0.6,
                P_SNARE2,
                &[("Tune", 12.0), ("Decay", 0.4)],
            ),
            k(M::TOM_14, -6.9, P_T41, &[("Tune", 12.0), ("Decay", 0.5)]),
            hat(
                M::HIHAT_CLOSED,
                -19.6,
                P_HAT,
                &[("Tune", 7.0), ("Decay", 0.5)],
            ),
            k(M::TOM_14, -6.8, P_T43, &[("Tune", 14.0), ("Decay", 0.5)]),
            hat(M::HIHAT_FOOT_CHICK, -36.4, P_HAT, &[("Tune", 7.0)]),
            k(M::TOM_14, -6.8, P_T45, &[("Tune", 16.0), ("Decay", 0.5)]),
            hat(
                M::HIHAT_OPEN,
                -28.3,
                P_HAT,
                &[("Tune", 7.0), ("Decay", 0.5)],
            ),
            k(M::TOM_14, -6.8, P_T47, &[("Tune", 17.0), ("Decay", 0.5)]),
            k(M::TOM_14, -6.8, P_T48, &[("Tune", 19.0), ("Decay", 0.5)]),
            k(
                M::CRASH_17,
                -23.3,
                P_CRASH,
                &[("Tune", 12.0), ("Decay", 0.4)],
            ),
            k(M::TOM_14, -6.7, P_T50, &[("Tune", 21.0), ("Decay", 0.5)]),
            k(
                M::RIDE_19_SIZZLE,
                -29.7,
                P_RIDE,
                &[("Tune", 12.0), ("Decay", 0.4)],
            ),
        ],
        lfos: &[],
    },
    // Everything an octave down and long, the kick's lows up: a kit for giants.
    Kit {
        name: "Giant Kit",
        mix: EVEN,
        keys: [
            k(
                M::KICK_24_OPEN,
                -1.7,
                P_MID,
                &[("Tune", -12.0), ("Decay", 2.5), ("Lows", 6.0)],
            ),
            k(M::SNARE_14_SIDESTICK, -6.2, P_STICK, &[("Tune", -9.0)]),
            k(
                M::SNARE_14_A,
                -3.3,
                P_MID,
                &[("Tune", -9.0), ("Decay", 2.5)],
            ),
            k(
                M::CHINA_18,
                -36.2,
                P_RIGHT,
                &[("Tune", -9.0), ("Decay", 2.0)],
            ),
            k(
                M::SNARE_14_B,
                -4.2,
                P_SNARE2,
                &[("Tune", -10.0), ("Decay", 2.5)],
            ),
            k(M::TOM_22, -11.5, P_T41, &[("Tune", -10.0), ("Decay", 2.5)]),
            hat(M::HIHAT_CLOSED, -19.5, P_HAT, &[("Tune", -9.0)]),
            k(M::TOM_18, -9.3, P_T43, &[("Tune", -10.0), ("Decay", 2.5)]),
            hat(M::HIHAT_FOOT_CHICK, -33.9, P_HAT, &[("Tune", -9.0)]),
            k(M::TOM_15, -11.5, P_T45, &[("Tune", -13.0), ("Decay", 2.5)]),
            hat(M::HIHAT_OPEN, -27.4, P_HAT, &[("Tune", -9.0)]),
            k(M::TOM_15, -12.1, P_T47, &[("Tune", -10.0), ("Decay", 2.5)]),
            k(M::TOM_14, -10.3, P_T48, &[("Tune", -8.0), ("Decay", 2.5)]),
            k(
                M::CRASH_17,
                -24.5,
                P_CRASH,
                &[("Tune", -9.0), ("Decay", 2.0)],
            ),
            k(M::TOM_14, -10.5, P_T50, &[("Tune", -5.0), ("Decay", 2.5)]),
            k(M::RIDE_22, -31.5, P_RIDE, &[("Tune", -9.0), ("Decay", 2.0)]),
        ],
        lfos: &[],
    },
    // Zaps: a kick and toms that fall from high in pitch, the wires off a noisy snare.
    Kit {
        name: "Laser Toms",
        mix: Mix { toms: 2.0, ..EVEN },
        keys: [
            k(
                M::RINGING_KICK,
                -7.7,
                P_MID,
                &[
                    ("Pitch drop", 4.0),
                    ("Pitch decay", 0.5),
                    ("Tune", 5.0),
                    ("Decay", 0.5),
                ],
            ),
            k(M::SNARE_14_RIM_CLICK, -2.4, P_STICK, &[("Tune", 7.0)]),
            k(
                M::TWF_SNARE,
                -1.6,
                P_MID,
                &[("Tune", -1.0), ("Noise", 6.0), ("Snares", -6.0)],
            ),
            k(
                M::TWF_SNARE,
                -3.6,
                P_SNARE2,
                &[
                    ("Tune", 10.0),
                    ("Pitch drop", 4.0),
                    ("Snares", f32::NEG_INFINITY),
                ],
            ),
            k(M::SNARE_14_RIMSHOT, -0.7, P_SNARE2, &[("Tune", 3.0)]),
            k(
                M::RINGING_KICK,
                -11.2,
                P_T41,
                &[
                    ("Tune", 7.0),
                    ("Pitch drop", 4.0),
                    ("Pitch decay", 0.6),
                    ("Decay", 0.8),
                ],
            ),
            hat(M::HIHAT_CLOSED, -28.5, P_HAT, &[("Tone", 2.0)]),
            k(
                M::RINGING_KICK,
                -11.2,
                P_T43,
                &[
                    ("Tune", 10.0),
                    ("Pitch drop", 4.0),
                    ("Pitch decay", 0.6),
                    ("Decay", 0.8),
                ],
            ),
            hat(M::HIHAT_FOOT_CHICK, -33.2, P_HAT, &[]),
            k(
                M::RINGING_KICK,
                -11.2,
                P_T45,
                &[
                    ("Tune", 12.0),
                    ("Pitch drop", 4.0),
                    ("Pitch decay", 0.6),
                    ("Decay", 0.8),
                ],
            ),
            hat(
                M::HIHAT_OPEN,
                -31.2,
                P_HAT,
                &[("Tone", 2.0), ("Decay", 0.6)],
            ),
            k(
                M::RINGING_KICK,
                -11.2,
                P_T47,
                &[
                    ("Tune", 15.0),
                    ("Pitch drop", 4.0),
                    ("Pitch decay", 0.6),
                    ("Decay", 0.8),
                ],
            ),
            k(
                M::RINGING_KICK,
                -11.2,
                P_T48,
                &[
                    ("Tune", 17.0),
                    ("Pitch drop", 4.0),
                    ("Pitch decay", 0.6),
                    ("Decay", 0.8),
                ],
            ),
            k(M::CRASH_17, -27.9, P_CRASH, &[("Tone", 2.0)]),
            k(
                M::RINGING_KICK,
                -11.2,
                P_T50,
                &[
                    ("Tune", 19.0),
                    ("Pitch drop", 4.0),
                    ("Pitch decay", 0.6),
                    ("Decay", 0.8),
                ],
            ),
            k(M::RIDE_19_SIZZLE, -39.7, P_RIDE, &[("Tone", 2.0)]),
        ],
        lfos: &[],
    },
    // Ticks and clicks: everything tuned up and cut off almost at once.
    Kit {
        name: "Clockwork",
        mix: EVEN,
        keys: [
            k(
                M::DAMPED_KICK,
                6.0,
                P_MID,
                &[
                    ("Decay", 0.15),
                    ("Tune", 8.0),
                    ("Attack", 4.0),
                    ("Tone", 2.0),
                ],
            ),
            k(
                M::SNARE_14_SIDESTICK,
                -7.4,
                P_STICK,
                &[("Decay", 0.3), ("Tune", 5.0)],
            ),
            k(
                M::SNARE_14_EDGE,
                1.9,
                P_MID,
                &[("Decay", 0.25), ("Tune", 6.0), ("Tone", 2.0)],
            ),
            k(
                M::RIDE_22_BELL,
                -31.1,
                P_RIGHT,
                &[("Tune", 7.0), ("Decay", 0.3)],
            ),
            k(
                M::SNARE_14_RIM_CLICK,
                -2.6,
                P_SNARE2,
                &[("Tune", 9.0), ("Decay", 0.3)],
            ),
            k(
                M::TOM_22_RIM_CLICK,
                -8.4,
                P_T41,
                &[("Tune", 4.0), ("Decay", 0.4)],
            ),
            hat(
                M::HIHAT_CLOSED,
                -20.2,
                P_HAT,
                &[("Decay", 0.3), ("Tune", 4.0)],
            ),
            k(
                M::TOM_18_RIM_CLICK,
                -10.2,
                P_T43,
                &[("Tune", 4.0), ("Decay", 0.4)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -39.0, P_HAT, &[("Tune", 4.0)]),
            k(
                M::TOM_15_RIM_CLICK,
                -4.7,
                P_T45,
                &[("Tune", 1.0), ("Decay", 0.4)],
            ),
            hat(
                M::HIHAT_HALF_OPEN,
                -28.3,
                P_HAT,
                &[("Decay", 0.3), ("Tune", 4.0)],
            ),
            k(
                M::TOM_15_RIM_CLICK,
                -4.7,
                P_T47,
                &[("Tune", 4.0), ("Decay", 0.4)],
            ),
            k(
                M::TOM_14_RIM_CLICK,
                -3.7,
                P_T48,
                &[("Tune", 6.0), ("Decay", 0.4)],
            ),
            k(M::CRASH_17_CHOKE, -37.5, P_CRASH, &[("Tune", 5.0)]),
            k(
                M::TOM_14_RIM_CLICK,
                -3.8,
                P_T50,
                &[("Tune", 9.0), ("Decay", 0.4)],
            ),
            k(
                M::RIDE_22_EDGE,
                -37.0,
                P_RIDE,
                &[("Decay", 0.3), ("Tune", 5.0)],
            ),
        ],
        lfos: &[],
    },
    // Clanks: a ringing kick, a metallic snare with its wires off, cymbal chokes tuned on the toms' keys.
    Kit {
        name: "Metal Shop",
        mix: EVEN,
        keys: [
            k(
                M::DAMPED_KICK,
                -3.9,
                P_MID,
                &[
                    ("Tone", 2.5),
                    ("Ring", 9.0),
                    ("Ring decay", 2.0),
                    ("Tune", -2.0),
                ],
            ),
            k(M::TOM_18_RIM_CLICK, -8.4, P_STICK, &[("Tune", 7.0)]),
            k(
                M::TWF_SNARE,
                -2.5,
                P_MID,
                &[
                    ("Ring", 9.0),
                    ("Ring decay", 2.0),
                    ("Snares", -10.0),
                    ("Tune", 4.0),
                ],
            ),
            k(M::STACK, -36.1, P_LEFT, &[("Tune", -3.0)]),
            k(
                M::SNARE_14_RIMSHOT,
                -3.1,
                P_SNARE2,
                &[("Highs", 6.0), ("Tone", 2.0)],
            ),
            k(M::CHINA_18_CHOKE, -32.2, P_T41, &[("Tune", -5.0)]).choke(CHINA),
            hat(M::HIHAT_CLOSED, -28.5, P_HAT, &[("Tone", 2.0)]),
            k(M::CRASH_17_CHOKE, -31.5, P_T43, &[("Tune", -3.0)]),
            hat(M::HIHAT_FOOT_SPLASH, -35.5, P_HAT, &[]),
            k(M::CRASH_17_SIZZLE_CHOKE, -28.8, P_T45, &[]),
            hat(M::HIHAT_OPEN, -33.0, P_HAT, &[("Tone", 2.0)]),
            k(M::CHINA_18_CHOKE, -33.3, P_T47, &[("Tune", 3.0)]).choke(CHINA),
            k(M::CRASH_17_CHOKE, -31.8, P_T48, &[("Tune", 5.0)]),
            k(M::CHINA_18, -35.4, P_CRASH, &[]).choke(CHINA),
            k(M::CRASH_17_SIZZLE_CHOKE, -29.0, P_T50, &[("Tune", 7.0)]),
            k(M::RIDE_22_BELL, -35.6, P_RIDE, &[("Tone", 1.6)]),
        ],
        lfos: &[],
    },
    // Cymbals tuned down as gongs and a bell on six notes, a deep slow kick under them.
    Kit {
        name: "Gongs and Bells",
        mix: Mix {
            cymbals: 2.0,
            ..EVEN
        },
        keys: [
            k(
                M::KICK_24_OPEN,
                -10.2,
                P_MID,
                &[
                    ("Tune", -5.0),
                    ("Decay", 4.0),
                    ("Attack", 0.2),
                    ("Tone", 0.35),
                ],
            ),
            k(M::RIDE_22_BELL, -28.5, P_STICK, &[("Tune", 12.0)]),
            k(
                M::SNARE_14_MALLET,
                -3.7,
                P_MID,
                &[("Tune", -4.0), ("Decay", 2.0)],
            ),
            k(
                M::CHINA_18_MALLET,
                -33.3,
                P_RIGHT,
                &[("Tune", -12.0), ("Decay", 4.0)],
            ),
            k(
                M::SNARE_14_MALLET,
                -4.6,
                P_SNARE2,
                &[("Tune", -1.0), ("Decay", 1.5)],
            ),
            k(
                M::CHINA_18_MALLET,
                -34.3,
                P_T41,
                &[("Tune", -7.0), ("Decay", 3.0)],
            ),
            hat(M::HIHAT_CLOSED, -19.2, P_HAT, &[("Tune", -5.0)]),
            k(
                M::RIDE_22_MALLET,
                -35.2,
                P_T43,
                &[("Tune", -5.0), ("Decay", 2.0)],
            ),
            hat(M::HIHAT_FOOT_SPLASH, -35.4, P_HAT, &[("Tune", -5.0)]),
            k(M::RIDE_22_BELL, -28.5, P_T45, &[("Tune", -2.0)]),
            hat(
                M::HIHAT_OPEN,
                -28.8,
                P_HAT,
                &[("Tune", -5.0), ("Decay", 2.0)],
            ),
            k(M::RIDE_22_BELL, -28.5, P_T47, &[]),
            k(M::RIDE_22_BELL, -28.5, P_T48, &[("Tune", 3.0)]),
            k(
                M::CRASH_17_MALLET,
                -32.1,
                P_CRASH,
                &[("Tune", -7.0), ("Decay", 2.0)],
            ),
            k(M::RIDE_22_BELL, -28.5, P_T50, &[("Tune", 7.0)]),
            k(
                M::RIDE_22_MALLET,
                -35.1,
                P_RIDE,
                &[("Tune", -3.0), ("Decay", 2.0)],
            ),
        ],
        lfos: &[],
    },
    // Slow LFOs on the kit: the kick's and the toms' pitch drifting from hit to hit, the snare's tone pulsing, the crash moving across.
    Kit {
        name: "Wobble Room",
        mix: EVEN,
        keys: [
            k(
                M::DAMPED_KICK,
                -5.8,
                P_MID,
                &[
                    ("Decay", 1.4),
                    ("Tune", 3.0),
                    ("Overtone", 6.0),
                    ("Ring", 6.0),
                ],
            )
            .routes(&[(SourceChoice::Lfo1, "Tune", 0.15)]),
            k(M::SNARE_14_SIDESTICK, -6.8, P_STICK, &[]),
            k(M::TWF_SNARE, -2.2, P_MID, &[("Decay", 1.2), ("Tune", -2.0)]).routes(&[(
                SourceChoice::Lfo2,
                "Tone",
                0.4,
            )]),
            k(M::RIDE_22_BELL, -30.5, P_RIGHT, &[]).routes(&[(SourceChoice::Lfo3, "Pan", 0.6)]),
            k(M::SNARE_14_B, -0.9, P_SNARE2, &[]).routes(&[(SourceChoice::Lfo2, "Tune", 0.1)]),
            k(M::TOM_22, -10.6, P_T41, &[("Decay", 1.5)]).routes(&[(
                SourceChoice::Lfo1,
                "Tune",
                0.15,
            )]),
            hat(M::HIHAT_CLOSED, -19.3, P_HAT, &[]),
            k(M::TOM_18, -9.7, P_T43, &[("Decay", 1.5)]).routes(&[(
                SourceChoice::Lfo1,
                "Tune",
                0.15,
            )]),
            hat(M::HIHAT_FOOT_CHICK, -33.2, P_HAT, &[]),
            k(M::TOM_15, -11.0, P_T45, &[("Tune", -3.0), ("Decay", 1.5)]).routes(&[(
                SourceChoice::Lfo1,
                "Tune",
                0.15,
            )]),
            hat(M::HIHAT_OPEN, -27.8, P_HAT, &[("Decay", 1.5)]).routes(&[(
                SourceChoice::Lfo2,
                "Level",
                0.4,
            )]),
            k(M::TOM_15, -11.1, P_T47, &[("Decay", 1.5)]).routes(&[(
                SourceChoice::Lfo1,
                "Tune",
                0.15,
            )]),
            k(M::TOM_14, -8.3, P_T48, &[("Tune", 2.0), ("Decay", 1.5)]).routes(&[(
                SourceChoice::Lfo1,
                "Tune",
                0.15,
            )]),
            k(M::CRASH_17, -23.6, P_CRASH, &[("Decay", 1.5)]).routes(&[(
                SourceChoice::Lfo3,
                "Pan",
                0.8,
            )]),
            k(M::TOM_14, -8.1, P_T50, &[("Tune", 5.0), ("Decay", 1.5)]).routes(&[(
                SourceChoice::Lfo1,
                "Tune",
                0.15,
            )]),
            k(M::RIDE_22, -30.3, P_RIDE, &[("Decay", 1.5)]).routes(&[(
                SourceChoice::Lfo2,
                "Level",
                0.3,
            )]),
        ],
        lfos: &[
            Lfo {
                lfo: 1,
                shape: LfoShapeChoice::Sine,
                hz: 0.2,
            },
            Lfo {
                lfo: 2,
                shape: LfoShapeChoice::Triangle,
                hz: 6.0,
            },
            Lfo {
                lfo: 3,
                shape: LfoShapeChoice::Sine,
                hz: 0.4,
            },
        ],
    },
    // A drummer's hand: every hit a hair off in pitch and tone, the snare darker when played softly.
    Kit {
        name: "Living Kit",
        mix: EVEN,
        keys: [
            k(
                M::KICK_24_OPEN,
                -1.2,
                P_MID,
                &[
                    ("Tune", 1.0),
                    ("Decay", 0.7),
                    ("High mids", -8.0),
                    ("Lows", 4.0),
                ],
            )
            .routes(&[
                (SourceChoice::Random, "Tune", 0.02),
                (SourceChoice::Random, "Decay", 0.15),
            ]),
            k(M::SNARE_14_SIDESTICK, -6.8, P_STICK, &[]).routes(&[(
                SourceChoice::Random,
                "Tune",
                0.03,
            )]),
            k(
                M::SNARE_14_EDGE,
                -1.6,
                P_MID,
                &[("Tune", -2.0), ("Decay", 1.5)],
            )
            .routes(&[
                (SourceChoice::Random, "Tone", 0.12),
                (SourceChoice::Velocity, "Tone", 0.3),
                (SourceChoice::Random, "Tune", 0.02),
            ]),
            k(M::RIDE_22_BELL, -30.5, P_RIGHT, &[]).routes(&[(SourceChoice::Random, "Tune", 0.02)]),
            k(M::SNARE_14_B, -1.5, P_SNARE2, &[]).routes(&[(SourceChoice::Random, "Tone", 0.12)]),
            k(M::TOM_22, -9.5, P_T41, &[("Decay", 1.2)]).routes(&[(
                SourceChoice::Random,
                "Tune",
                0.03,
            )]),
            hat(M::HIHAT_CLOSED, -20.6, P_HAT, &[]).routes(&[
                (SourceChoice::Random, "Tone", 0.15),
                (SourceChoice::Random, "Decay", 0.2),
            ]),
            k(M::TOM_18, -8.8, P_T43, &[("Decay", 1.2)]).routes(&[(
                SourceChoice::Random,
                "Tune",
                0.03,
            )]),
            hat(M::HIHAT_FOOT_CHICK, -33.2, P_HAT, &[]),
            k(M::TOM_15, -10.3, P_T45, &[("Tune", -3.0), ("Decay", 1.2)]).routes(&[(
                SourceChoice::Random,
                "Tune",
                0.03,
            )]),
            hat(M::HIHAT_OPEN, -27.5, P_HAT, &[]).routes(&[(SourceChoice::Random, "Decay", 0.2)]),
            k(M::TOM_15, -10.5, P_T47, &[("Decay", 1.2)]).routes(&[(
                SourceChoice::Random,
                "Tune",
                0.03,
            )]),
            k(M::TOM_14, -7.5, P_T48, &[("Tune", 2.0), ("Decay", 1.2)]).routes(&[(
                SourceChoice::Random,
                "Tune",
                0.03,
            )]),
            k(M::CRASH_17, -22.3, P_CRASH, &[]).routes(&[(SourceChoice::Random, "Tone", 0.1)]),
            k(M::TOM_14, -7.3, P_T50, &[("Tune", 5.0), ("Decay", 1.2)]).routes(&[(
                SourceChoice::Random,
                "Tune",
                0.03,
            )]),
            k(M::RIDE_22, -27.6, P_RIDE, &[]).routes(&[
                (SourceChoice::Random, "Tone", 0.1),
                (SourceChoice::Random, "Level", 0.1),
            ]),
        ],
        lfos: &[],
    },
    // Everything far down and dark: a low synthesized kick, a snare a fifth down with its lows up.
    Kit {
        name: "Dark Matter",
        mix: EVEN,
        keys: [
            k(
                M::RINGING_KICK,
                -15.1,
                P_MID,
                &[
                    ("Tune", -2.0),
                    ("Tone", 0.25),
                    ("Decay", 3.0),
                    ("Pitch drop", 0.0),
                ],
            ),
            k(
                M::SNARE_14_SIDESTICK,
                -7.8,
                P_STICK,
                &[("Tune", -6.0), ("Tone", 0.4)],
            ),
            k(
                M::SNARE_14_A,
                -12.5,
                P_MID,
                &[("Tune", -7.0), ("Tone", 0.3), ("Decay", 2.0), ("Lows", 6.0)],
            ),
            k(
                M::CHINA_18,
                -32.1,
                P_RIGHT,
                &[("Tune", -8.0), ("Tone", 0.35), ("Decay", 2.0)],
            ),
            k(
                M::SNARE_14_RIMSHOT,
                -4.5,
                P_SNARE2,
                &[("Tune", -7.0), ("Tone", 0.4)],
            ),
            k(
                M::TOM_22,
                -13.5,
                P_T41,
                &[("Tune", -7.0), ("Tone", 0.35), ("Decay", 1.8)],
            ),
            hat(
                M::HIHAT_CLOSED,
                -14.8,
                P_HAT,
                &[("Tune", -5.0), ("Tone", 0.4)],
            ),
            k(
                M::TOM_18,
                -18.2,
                P_T43,
                &[("Tune", -7.0), ("Tone", 0.35), ("Decay", 1.8)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -33.4, P_HAT, &[("Tune", -5.0)]),
            k(
                M::TOM_15,
                -20.1,
                P_T45,
                &[("Tune", -10.0), ("Tone", 0.35), ("Decay", 1.8)],
            ),
            hat(
                M::HIHAT_OPEN,
                -25.5,
                P_HAT,
                &[("Tune", -5.0), ("Tone", 0.4)],
            ),
            k(
                M::TOM_15,
                -20.8,
                P_T47,
                &[("Tune", -7.0), ("Tone", 0.35), ("Decay", 1.8)],
            ),
            k(
                M::TOM_14,
                -10.6,
                P_T48,
                &[("Tune", -5.0), ("Tone", 0.35), ("Decay", 1.8)],
            ),
            k(
                M::CRASH_17_SIZZLE,
                -35.7,
                P_CRASH,
                &[("Tune", -5.0), ("Tone", 0.4)],
            ),
            k(
                M::TOM_14,
                -10.6,
                P_T50,
                &[("Tune", -2.0), ("Tone", 0.35), ("Decay", 1.8)],
            ),
            k(M::RIDE_22, -24.5, P_RIDE, &[("Tune", -5.0), ("Tone", 0.4)]),
        ],
        lfos: &[],
    },
    // Everything bright, high and short.
    Kit {
        name: "Glass House",
        mix: EVEN,
        keys: [
            k(
                M::RINGING_KICK,
                -0.7,
                P_MID,
                &[
                    ("Tune", 7.0),
                    ("Tone", 3.0),
                    ("Decay", 0.35),
                    ("Click", 6.0),
                    ("Body", -6.0),
                ],
            ),
            k(
                M::SNARE_14_RIM_CLICK,
                -5.4,
                P_STICK,
                &[("Tone", 2.5), ("Tune", 5.0)],
            ),
            k(
                M::TWF_SNARE,
                -3.5,
                P_MID,
                &[("Tone", 3.0), ("Tune", 8.0), ("Decay", 0.5), ("Crack", 6.0)],
            ),
            k(
                M::RIDE_22_BELL,
                -40.8,
                P_RIGHT,
                &[("Tone", 2.5), ("Tune", 9.0)],
            ),
            k(
                M::SNARE_14_EDGE,
                -2.4,
                P_SNARE2,
                &[("Tone", 3.0), ("Tune", 7.0)],
            ),
            k(
                M::TOM_14,
                -5.7,
                P_T41,
                &[("Tune", 6.0), ("Tone", 3.0), ("Decay", 0.7)],
            ),
            hat(
                M::HIHAT_CLOSED,
                -31.7,
                P_HAT,
                &[("Tone", 2.5), ("Tune", 3.0)],
            ),
            k(
                M::TOM_14,
                -5.6,
                P_T43,
                &[("Tune", 8.0), ("Tone", 3.0), ("Decay", 0.7)],
            ),
            hat(M::HIHAT_FOOT_CHICK, -46.9, P_HAT, &[("Tone", 2.5)]),
            k(
                M::TOM_14,
                -5.6,
                P_T45,
                &[("Tune", 10.0), ("Tone", 3.0), ("Decay", 0.7)],
            ),
            hat(M::HIHAT_OPEN, -35.6, P_HAT, &[("Tone", 2.5), ("Tune", 3.0)]),
            k(
                M::TOM_14,
                -5.6,
                P_T47,
                &[("Tune", 12.0), ("Tone", 3.0), ("Decay", 0.7)],
            ),
            k(
                M::TOM_14,
                -5.5,
                P_T48,
                &[("Tune", 14.0), ("Tone", 3.0), ("Decay", 0.7)],
            ),
            k(M::CRASH_17, -30.6, P_CRASH, &[("Tone", 2.5), ("Tune", 5.0)]),
            k(
                M::TOM_14,
                -5.4,
                P_T50,
                &[("Tune", 17.0), ("Tone", 3.0), ("Decay", 0.7)],
            ),
            k(
                M::RIDE_19_SIZZLE,
                -43.1,
                P_RIDE,
                &[("Tone", 2.5), ("Tune", 5.0)],
            ),
        ],
        lfos: &[],
    },
    // Every attack softened to a swell and every ring long.
    Kit {
        name: "Swells",
        mix: EVEN,
        keys: [
            k(
                M::KICK_24_OPEN,
                -3.4,
                P_MID,
                &[("Attack", 0.15), ("Decay", 3.0)],
            ),
            k(
                M::SNARE_14_SIDESTICK,
                -8.9,
                P_STICK,
                &[("Attack", 0.2), ("Decay", 2.0)],
            ),
            k(
                M::SNARE_14_A,
                -3.5,
                P_MID,
                &[("Attack", 0.15), ("Decay", 3.5)],
            ),
            k(
                M::RIDE_19_SIZZLE,
                -32.2,
                P_RIGHT,
                &[("Attack", 0.15), ("Decay", 2.5)],
            ),
            k(
                M::SNARE_14_B,
                -3.7,
                P_SNARE2,
                &[("Attack", 0.15), ("Decay", 3.0)],
            ),
            k(
                M::TOM_22,
                -11.1,
                P_T41,
                &[("Tune", -2.0), ("Attack", 0.15), ("Decay", 3.0)],
            ),
            hat(M::HIHAT_CLOSED, -18.3, P_HAT, &[("Attack", 0.2)]),
            k(
                M::TOM_18,
                -11.6,
                P_T43,
                &[("Tune", -2.0), ("Attack", 0.15), ("Decay", 3.0)],
            ),
            hat(M::HIHAT_FOOT_SPLASH, -35.3, P_HAT, &[("Attack", 0.2)]),
            k(
                M::TOM_15,
                -12.2,
                P_T45,
                &[("Tune", -5.0), ("Attack", 0.15), ("Decay", 3.0)],
            ),
            hat(
                M::HIHAT_OPEN,
                -28.4,
                P_HAT,
                &[("Attack", 0.2), ("Decay", 2.0)],
            ),
            k(
                M::TOM_15,
                -12.3,
                P_T47,
                &[("Tune", -2.0), ("Attack", 0.15), ("Decay", 3.0)],
            ),
            k(M::TOM_14, -10.1, P_T48, &[("Attack", 0.15), ("Decay", 3.0)]),
            k(
                M::CRASH_17,
                -24.4,
                P_CRASH,
                &[("Attack", 0.15), ("Decay", 2.5)],
            ),
            k(
                M::TOM_14,
                -9.9,
                P_T50,
                &[("Tune", 3.0), ("Attack", 0.15), ("Decay", 3.0)],
            ),
            k(
                M::RIDE_22,
                -30.5,
                P_RIDE,
                &[("Attack", 0.2), ("Decay", 2.0)],
            ),
        ],
        lfos: &[],
    },
    // Industrial: a clicking noisy kick tuned down, a snare of noise and crack, a china, its choke and the stack.
    Kit {
        name: "Iron Works",
        mix: EVEN,
        keys: [
            k(
                M::RINGING_KICK,
                -6.0,
                P_MID,
                &[
                    ("Tune", -4.0),
                    ("Attack", 4.0),
                    ("Click", 9.0),
                    ("Decay", 0.4),
                    ("Noise", 6.0),
                ],
            ),
            k(M::TOM_22_RIM_CLICK, -5.8, P_STICK, &[("Tune", -5.0)]),
            k(
                M::TWF_SNARE,
                -6.5,
                P_MID,
                &[
                    ("Noise", 10.0),
                    ("Noise decay", 0.5),
                    ("Crack", 8.0),
                    ("Tune", -3.0),
                    ("Snares", 6.0),
                ],
            ),
            k(M::CHINA_18_CHOKE, -32.2, P_RIGHT, &[("Tune", -5.0)]).choke(CHINA),
            k(
                M::SNARE_14_RIMSHOT,
                -9.9,
                P_SNARE2,
                &[("Tune", -4.0), ("Attack", 3.0)],
            ),
            k(
                M::TOM_22,
                -6.9,
                P_T41,
                &[
                    ("Tune", -6.0),
                    ("Attack", 3.0),
                    ("Tone", 1.6),
                    ("Decay", 0.7),
                ],
            ),
            hat(
                M::HIHAT_CLOSED,
                -26.1,
                P_HAT,
                &[("Tune", -3.0), ("Tone", 1.7)],
            ),
            k(
                M::TOM_18,
                -6.3,
                P_T43,
                &[
                    ("Tune", -6.0),
                    ("Attack", 3.0),
                    ("Tone", 1.6),
                    ("Decay", 0.7),
                ],
            ),
            hat(M::HIHAT_FOOT_SPLASH, -35.4, P_HAT, &[("Tune", -3.0)]),
            k(
                M::TOM_15,
                -6.4,
                P_T45,
                &[
                    ("Tune", -9.0),
                    ("Attack", 3.0),
                    ("Tone", 1.6),
                    ("Decay", 0.7),
                ],
            ),
            hat(
                M::HIHAT_OPEN,
                -31.2,
                P_HAT,
                &[("Tune", -3.0), ("Tone", 1.7)],
            ),
            k(
                M::TOM_15,
                -7.0,
                P_T47,
                &[
                    ("Tune", -6.0),
                    ("Attack", 3.0),
                    ("Tone", 1.6),
                    ("Decay", 0.7),
                ],
            ),
            k(
                M::TOM_14,
                -9.2,
                P_T48,
                &[
                    ("Tune", -4.0),
                    ("Attack", 3.0),
                    ("Tone", 1.6),
                    ("Decay", 0.7),
                ],
            ),
            k(M::CHINA_18, -34.9, P_CRASH, &[("Tune", -3.0)]).choke(CHINA),
            k(
                M::TOM_14,
                -9.1,
                P_T50,
                &[
                    ("Tune", -1.0),
                    ("Attack", 3.0),
                    ("Tone", 1.6),
                    ("Decay", 0.7),
                ],
            ),
            k(M::STACK, -36.1, P_RIDE, &[("Tune", -2.0)]),
        ],
        lfos: &[],
    },
    // Trashy: honking low mids on the kick, a high snare all upper mids, a stack and a brushed china.
    Kit {
        name: "Trash Can",
        mix: EVEN,
        keys: [
            k(
                M::KICK_24_OPEN,
                -2.1,
                P_MID,
                &[
                    ("Low mids", 9.0),
                    ("Tone", 1.5),
                    ("Decay", 0.5),
                    ("Tune", 2.0),
                ],
            ),
            k(M::SNARE_14_RIM_CLICK, -4.4, P_STICK, &[("High mids", 6.0)]),
            k(
                M::SNARE_14_B,
                -0.1,
                P_MID,
                &[("Tune", 6.0), ("High mids", 8.0), ("Decay", 0.5)],
            ),
            k(M::CHINA_18_BRUSH, -36.5, P_RIGHT, &[("Tune", 2.0)]),
            k(
                M::SNARE_14_EDGE,
                -11.2,
                P_SNARE2,
                &[("High mids", 8.0), ("Tune", 5.0)],
            ),
            k(
                M::TOM_22,
                -9.4,
                P_T41,
                &[
                    ("Tune", 3.0),
                    ("High mids", 6.0),
                    ("Decay", 0.6),
                    ("Lows", -4.0),
                ],
            ),
            hat(M::HIHAT_QUARTER_OPEN, -29.3, P_HAT, &[("High mids", 5.0)]),
            k(
                M::TOM_18,
                -7.6,
                P_T43,
                &[
                    ("Tune", 3.0),
                    ("High mids", 6.0),
                    ("Decay", 0.6),
                    ("Lows", -4.0),
                ],
            ),
            hat(M::HIHAT_FOOT_SPLASH, -37.6, P_HAT, &[]),
            k(
                M::TOM_15,
                -9.4,
                P_T45,
                &[("High mids", 6.0), ("Decay", 0.6), ("Lows", -4.0)],
            ),
            hat(M::HIHAT_HALF_OPEN, -30.8, P_HAT, &[("High mids", 5.0)]),
            k(
                M::TOM_15,
                -9.7,
                P_T47,
                &[
                    ("Tune", 3.0),
                    ("High mids", 6.0),
                    ("Decay", 0.6),
                    ("Lows", -4.0),
                ],
            ),
            k(
                M::TOM_14,
                -7.0,
                P_T48,
                &[
                    ("Tune", 5.0),
                    ("High mids", 6.0),
                    ("Decay", 0.6),
                    ("Lows", -4.0),
                ],
            ),
            k(M::STACK, -38.4, P_CRASH, &[]),
            k(
                M::TOM_14,
                -6.9,
                P_T50,
                &[
                    ("Tune", 8.0),
                    ("High mids", 6.0),
                    ("Decay", 0.6),
                    ("Lows", -4.0),
                ],
            ),
            k(M::RIDE_19_SIZZLE_EDGE, -38.4, P_RIDE, &[("High mids", 5.0)]),
        ],
        lfos: &[],
    },
    // Every cymbal beside its choke: a crash, the sizzle crash and the china, each grabbed on the key beside it.
    Kit {
        name: "Choke Kit",
        mix: Mix {
            cymbals: 1.0,
            ..EVEN
        },
        keys: [
            k(
                M::KICK_24_OPEN,
                -0.1,
                P_MID,
                &[("Decay", 0.8), ("Tune", -4.0), ("High mids", -6.0)],
            ),
            k(M::SNARE_14_SIDESTICK, -6.9, P_STICK, &[]),
            k(M::SNARE_14_EDGE, 0.0, P_MID, &[("Tune", 1.0)]),
            k(M::CRASH_17_CHOKE, -30.8, P_LEFT, &[]).choke(CRASH),
            k(M::SNARE_14_RIMSHOT, -0.7, P_SNARE2, &[]),
            k(M::TOM_22, -8.9, P_T41, &[]),
            hat(M::HIHAT_CLOSED, -19.5, P_HAT, &[]),
            k(M::TOM_18, -8.1, P_T43, &[]),
            hat(M::HIHAT_FOOT_CHICK, -33.4, P_HAT, &[]),
            k(M::TOM_15, -10.1, P_T45, &[]),
            hat(M::HIHAT_OPEN, -27.2, P_HAT, &[]),
            k(M::CHINA_18_CHOKE, -32.2, P_T47, &[]).choke(CHINA),
            k(M::CHINA_18, -34.6, P_T48, &[]).choke(CHINA),
            k(M::CRASH_17, -21.6, P_CRASH, &[]).choke(CRASH),
            k(M::CRASH_17_SIZZLE_CHOKE, -27.9, P_T50, &[]).choke(SIZZLE),
            k(M::CRASH_17_SIZZLE, -33.9, P_RIDE, &[]).choke(SIZZLE),
        ],
        lfos: &[],
    },
    // Velocity reaching four times as far: soft hits darker, shorter and softer, hard ones open.
    Kit {
        name: "Dynamic Range",
        mix: EVEN,
        keys: [
            k(
                M::DAMPED_KICK,
                -2.8,
                P_MID,
                &[("Velocity", 4.0), ("Decay", 1.5)],
            )
            .routes(&[(SourceChoice::Velocity, "Decay", 0.2)]),
            k(M::SNARE_14_SIDESTICK, -7.6, P_STICK, &[]),
            k(M::TWF_SNARE, -0.1, P_MID, &[("Velocity", 4.0)]).routes(&[
                (SourceChoice::Velocity, "Tone", 0.3),
                (SourceChoice::Velocity, "Decay", 0.2),
            ]),
            k(M::SNARE_14_RIMSHOT, -1.4, P_SNARE2, &[]),
            k(M::SNARE_14_A, -3.3, P_SNARE2, &[]).routes(&[(SourceChoice::Velocity, "Tone", 0.3)]),
            k(M::TOM_22, -9.2, P_T41, &[("Velocity", 3.5)]),
            hat(M::HIHAT_CLOSED, -20.0, P_HAT, &[("Velocity", 4.0)]),
            k(M::TOM_18, -8.4, P_T43, &[("Velocity", 3.5)]),
            hat(M::HIHAT_FOOT_CHICK, -34.0, P_HAT, &[]),
            k(
                M::TOM_15,
                -10.5,
                P_T45,
                &[("Tune", -3.0), ("Velocity", 3.5)],
            ),
            hat(M::HIHAT_OPEN, -27.7, P_HAT, &[("Velocity", 4.0)]),
            k(M::TOM_15, -10.6, P_T47, &[("Velocity", 3.5)]),
            k(M::TOM_14, -7.8, P_T48, &[("Tune", 2.0), ("Velocity", 3.5)]),
            k(M::CRASH_17, -23.2, P_CRASH, &[("Velocity", 3.0)]),
            k(M::TOM_14, -7.6, P_T50, &[("Tune", 5.0), ("Velocity", 3.5)]),
            k(M::RIDE_22, -30.0, P_RIDE, &[("Velocity", 3.0)]),
        ],
        lfos: &[],
    },
];

/// A kit's file name: its name in lower case, each run of anything else one hyphen.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

/// A reading as a number that grows with the control: semitones, decibels, or the logarithm of a
/// ratio. `None` where the model does not use the control.
fn scalar(reading: Reading) -> Option<f64> {
    match reading {
        Reading::Semitones(s) | Reading::Decibels(s) => Some(s),
        Reading::Times(t) => Some(t.ln()),
        Reading::Unused => None,
    }
}

/// **The stored value that makes control `name` of `model` read `value`** on the panel, found from
/// the model's own mapping (every control's reading grows with it), to four decimals.
fn plain(model: ModelId, name: &str, value: f32) -> Result<(usize, f32), String> {
    let k =
        control_number(model, name).ok_or_else(|| format!("its model has no control {name:?}"))?;
    let read = |c: f64| scalar(model_reading(model, k, c as f32));
    let goal = match model_reading(model, k, 0.0) {
        Reading::Times(_) => f64::from(value).ln(),
        Reading::Unused => return Err(format!("its model does not read {name:?}")),
        _ => f64::from(value),
    };
    let (Some(bottom), Some(top)) = (read(-1.0), read(1.0)) else {
        return Err(format!("its model does not read {name:?}"));
    };
    if goal.is_nan() || goal > top + 1e-6 {
        return Err(format!("{name} {value} is past its reach"));
    }
    if goal <= bottom {
        return Ok((k, -1.0));
    }
    let (mut low, mut high) = (-1.0_f64, 1.0_f64);
    for _ in 0..80 {
        let middle = 0.5 * (low + high);
        if read(middle).is_some_and(|r| r < goal) {
            low = middle;
        } else {
            high = middle;
        }
    }
    Ok((k, ((high * 1e4).round() / 1e4) as f32))
}

/// A key's moves as `(control, stored value)`.
fn moves(key: &Key) -> Result<Vec<(usize, f32)>, String> {
    key.moves
        .iter()
        .map(|&(name, value)| plain(key.model, name, value))
        .collect()
}

/// A route's target by its panel name, `Level` or `Pan`.
fn target(model: ModelId, name: &str) -> Result<RouteTarget, String> {
    match name {
        "Level" => Ok(RouteTarget::Level),
        "Pan" => Ok(RouteTarget::Pan),
        _ => control_number(model, name)
            .map(|k| RouteTarget::Control(k as u8))
            .ok_or_else(|| format!("a route to {name:?}, which its model does not have")),
    }
}

/// A key's routes as `(source, target, amount)`.
fn routes(key: &Key) -> Result<Vec<(SourceChoice, RouteTarget, f32)>, String> {
    key.routes
        .iter()
        .map(|&(source, name, amount)| Ok((source, target(key.model, name)?, amount)))
        .collect()
}

/// **`kit` laid over Init, as its file holds it**: every parameter a kit stores, the kit's values in
/// place of Init's, each `text` the parameter's own reading.
fn generated(params: &MxmModelDrumsParams, kit: &Kit) -> Preset {
    let mut preset = Preset::capture("", Category::Percussion, params);
    preset.name = kit.name.to_owned();
    preset.category = Category::Percussion;
    let mut put = |id: &str, param: &dyn mxm_params::ErasedParam, v: f32| {
        preset.params.insert(
            id.to_owned(),
            Value {
                v,
                text: param.format(v),
            },
        );
    };
    for (slot, key) in kit.keys.iter().enumerate() {
        let (p, ids) = (&params.slots[slot], slot_ids(slot));
        let here = |e: String| format!("{} key {}: {e}", kit.name, 36 + slot);
        put(
            ids[at::MODEL],
            &p.model,
            p.model.preview_normalized(i32::from(key.model.0)),
        );
        put(
            ids[at::LEVEL],
            &p.level,
            p.level.preview_normalized(util::db_to_gain(key.db)),
        );
        put(ids[at::PAN], &p.pan, p.pan.preview_normalized(key.pan));
        put(
            ids[at::CHOKE_GROUP],
            &p.choke_group,
            p.choke_group.preview_normalized(i32::from(key.choke)),
        );
        let controls = p.controls.all();
        for (k, value) in moves(key).unwrap_or_else(|e| panic!("{}", here(e))) {
            let control = controls[k - 1];
            put(
                ids[at::control(k)],
                control,
                control.preview_normalized(value),
            );
        }
        let slots = p.routes.all();
        for (r, (source, target, amount)) in routes(key)
            .unwrap_or_else(|e| panic!("{}", here(e)))
            .into_iter()
            .enumerate()
        {
            let route = slots[r];
            put(
                ids[at::source(r)],
                &route.source,
                route.source.preview_normalized(source),
            );
            put(
                ids[at::target(r)],
                &route.target,
                route.target.preview_normalized(target.index() as i32),
            );
            put(
                ids[at::amount(r)],
                &route.amount,
                route.amount.preview_normalized(amount),
            );
        }
    }
    for lfo in kit.lfos {
        let (rate, shape) = match lfo.lfo {
            1 => (&params.lfo1_rate, &params.lfo1_shape),
            2 => (&params.lfo2_rate, &params.lfo2_shape),
            3 => (&params.lfo3_rate, &params.lfo3_shape),
            n => panic!("there is no LFO {n}"),
        };
        let n = lfo.lfo;
        put(
            &format!("lfo{n}_rate"),
            rate,
            rate.preview_normalized(lfo.hz),
        );
        put(
            &format!("lfo{n}_shape"),
            shape,
            shape.preview_normalized(lfo.shape),
        );
    }
    preset
}

/// Writes the fifty files. The only thing that writes them: the design above is the readable
/// statement of each kit, and the JSON is its output.
///
/// `cargo test -p mxm-model-drums --lib write_the_factory_kits -- --ignored --nocapture`
#[test]
#[ignore = "writes the factory kits' preset files"]
fn write_the_factory_kits() {
    let params = MxmModelDrumsParams::default();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("presets");
    std::fs::create_dir_all(&dir).expect("the presets folder");
    for kit in KITS {
        let path = dir.join(format!("{}.json", slug(kit.name)));
        std::fs::write(&path, generated(&params, kit).to_json()).expect("write a kit");
        eprintln!("wrote {}", path.display());
    }
}

/// **The files are their design**, built in memory and compared, changing nothing in the checkout.
/// The generator is ignored, so nothing else says a file has fallen behind the design, a retuned
/// default or a renamed reading.
#[test]
fn the_shipped_kits_are_their_designs() {
    let params = MxmModelDrumsParams::default();
    assert_eq!(KITS.len(), 50, "fifty kits, every instrument's floor");
    assert_eq!(FACTORY_FILES.len(), KITS.len(), "every kit is listed");
    for (&(name, text), kit) in FACTORY_FILES.iter().zip(KITS) {
        assert_eq!(name, kit.name, "the list follows the design's order");
        let preset = Preset::parse(text, crate::CLAP_ID).expect("a kit parses");
        assert!(
            preset == generated(&params, kit),
            "{name} is not its design: run write_the_factory_kits"
        );
    }
}

/// Every file in `presets/` is a factory kit the plugin compiles in, and every kit has its file.
#[test]
fn every_preset_file_is_a_listed_kit() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("presets");
    let mut files: Vec<String> = std::fs::read_dir(dir)
        .expect("the presets folder")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    let mut listed: Vec<String> = FACTORY_FILES.iter().map(|(name, _)| slug(name)).collect();
    files.sort();
    listed.sort();
    assert_eq!(files, listed);
}

/// **A shipped kit never leans on a default**: its file holds every parameter a kit stores, all but
/// the instance settings, so a later change to a default cannot reach a kit already shipped.
#[test]
fn a_shipped_kit_never_leans_on_a_default() {
    use mxm_preset::Instrument;
    let params = MxmModelDrumsParams::default();
    let stored: Vec<&str> = params
        .parameters()
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| !params.is_instance_setting(id))
        .collect();
    for &(name, text) in FACTORY_FILES.iter() {
        let preset = Preset::parse(text, crate::CLAP_ID).expect("a kit parses");
        for id in &stored {
            assert!(
                preset.params.contains_key(*id),
                "{name} leaves {id} to its default"
            );
        }
    }
}

/// **A key moves only what its model reads**, by the panel's own names and within each control's
/// reach; a move is never written at the reference; routes aim at what the model reads, four at
/// most, each with a depth; levels, pans and choke groups in range.
#[test]
fn every_key_moves_only_what_its_model_reads() {
    let mut problems = Vec::new();
    for kit in KITS {
        for (slot, key) in kit.keys.iter().enumerate() {
            let here = format!("{} key {} ({:?})", kit.name, 36 + slot, key.model);
            if available(key.model).is_none() {
                problems.push(format!("{here}: not an available model"));
                continue;
            }
            if let Err(e) = moves(key) {
                problems.push(format!("{here}: {e}"));
            }
            for (i, &(name, value)) in key.moves.iter().enumerate() {
                let at_reference = match control_number(key.model, name)
                    .map(|k| model_reading(key.model, k, 0.0))
                {
                    Some(Reading::Times(_)) => value == 1.0,
                    _ => value == 0.0,
                };
                if at_reference {
                    problems.push(format!("{here}: {name} written at its reference"));
                }
                if key.moves[..i].iter().any(|(other, _)| *other == name) {
                    problems.push(format!("{here}: {name} twice"));
                }
            }
            if key.routes.len() > ROUTES {
                problems.push(format!("{here}: more than {ROUTES} routes"));
            }
            if let Err(e) = routes(key) {
                problems.push(format!("{here}: {e}"));
            }
            for &(source, _, amount) in key.routes {
                if source == SourceChoice::Off || amount == 0.0 || !(-1.0..=1.0).contains(&amount) {
                    problems.push(format!("{here}: a route from {source:?} at {amount}"));
                }
            }
            if !(-60.0..=6.0).contains(&key.db) || !(-1.0..=1.0).contains(&key.pan) {
                problems.push(format!("{here}: level or pan out of range"));
            }
            if key.choke > 16 {
                problems.push(format!("{here}: no choke group {}", key.choke));
            }
        }
        for lfo in kit.lfos {
            if !(1..=3).contains(&lfo.lfo) || !(0.05..=20.0).contains(&lfo.hz) {
                problems.push(format!("{}: LFO {} at {} Hz", kit.name, lfo.lfo, lfo.hz));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The bank uses the whole pool: every available model sounds in some kit.
#[test]
fn every_model_sounds_in_some_kit() {
    for spec in AVAILABLE_MODELS {
        assert!(
            KITS.iter()
                .any(|kit| kit.keys.iter().any(|key| key.model == spec.id)),
            "{} sounds in no kit",
            spec.label
        );
    }
}

/// The kinds, by model: what may sit on the kick's, the snare's and the hats' keys.
fn is_kick(model: ModelId) -> bool {
    matches!(
        model,
        ModelId::RINGING_KICK | ModelId::DAMPED_KICK | ModelId::KICK_24_OPEN
    )
}

fn is_snare(model: ModelId) -> bool {
    matches!(
        model,
        ModelId::TWF_SNARE
            | ModelId::SNARE_14_A
            | ModelId::SNARE_14_B
            | ModelId::SNARE_14_RIMSHOT
            | ModelId::SNARE_14_MALLET
            | ModelId::SNARE_14_BRUSH
            | ModelId::SNARE_14_EDGE
    )
}

fn is_hat(model: ModelId) -> bool {
    matches!(
        model,
        ModelId::HIHAT_CLOSED
            | ModelId::HIHAT_OPEN
            | ModelId::HIHAT_HALF_OPEN
            | ModelId::HIHAT_QUARTER_OPEN
            | ModelId::HIHAT_FOOT_CHICK
            | ModelId::HIHAT_FOOT_SPLASH
            | ModelId::HIHAT_CLOSED_BRUSH
            | ModelId::HIHAT_OPEN_BRUSH
    )
}

/// **One beat plays across the bank**: 36 is a kick, 38 a snare, 42, 44 and 46 hi-hats, in every
/// kit.
#[test]
fn the_kick_snare_and_hats_keep_their_keys() {
    for kit in KITS {
        assert!(is_kick(kit.keys[0].model), "{}: 36 is no kick", kit.name);
        assert!(is_snare(kit.keys[2].model), "{}: 38 is no snare", kit.name);
        for slot in [6, 8, 10] {
            assert!(
                is_hat(kit.keys[slot].model),
                "{}: {} is no hi-hat",
                kit.name,
                36 + slot
            );
        }
    }
}

/// **They choke as a real kit would**: every hi-hat of a kit in the hats' group, and nothing else
/// in it; a cymbal's choke shares its cymbal's group when the kit holds both.
#[test]
fn every_kit_chokes_as_a_real_kit() {
    let pairs = [
        (ModelId::CRASH_17, ModelId::CRASH_17_CHOKE, CRASH),
        (
            ModelId::CRASH_17_SIZZLE,
            ModelId::CRASH_17_SIZZLE_CHOKE,
            SIZZLE,
        ),
        (ModelId::CHINA_18, ModelId::CHINA_18_CHOKE, CHINA),
    ];
    for kit in KITS {
        for (slot, key) in kit.keys.iter().enumerate() {
            assert_eq!(
                key.choke == HATS,
                is_hat(key.model),
                "{} key {}: hats, and only hats, in group {HATS}",
                kit.name,
                36 + slot
            );
        }
        for (cymbal, choke, group) in pairs {
            let has = |m: ModelId| kit.keys.iter().any(|key| key.model == m);
            if has(cymbal) && has(choke) {
                for key in kit
                    .keys
                    .iter()
                    .filter(|key| [cymbal, choke].contains(&key.model))
                {
                    assert_eq!(key.choke, group, "{}: {:?}", kit.name, key.model);
                }
            }
        }
    }
}

/// Factory names are original words (the collection's naming rule): no maker, library or model
/// names and no numbers, none Init's, and each its own.
#[test]
fn the_names_are_original_and_their_own() {
    const FORBIDDEN: [&str; 6] = ["big red", "rusty", "karoryfer", "virtuosity", "init", "mxm"];
    for (i, kit) in KITS.iter().enumerate() {
        let lower = kit.name.to_ascii_lowercase();
        assert!(
            !lower.chars().any(|c| c.is_ascii_digit()),
            "{}: a number",
            kit.name
        );
        for word in FORBIDDEN {
            assert!(!lower.contains(word), "{}: {word:?}", kit.name);
        }
        assert!(
            KITS[..i]
                .iter()
                .all(|other| slug(other.name) != slug(kit.name)),
            "{} twice",
            kit.name
        );
    }
}

// ---- The bank, rendered ----------------------------------------------------------------------

const SAMPLE_RATE: f32 = 48_000.0;
/// The velocity the bank strikes at: a firm hit, below the hardest, as the drum machine's.
const VELOCITY: f32 = 0.8;
/// The hardest hit, which the peaks are read at.
const HARDEST: f32 = 1.0;
/// What the bank renders of each hit, samples: every attack and the start of every ring.
const FRAMES: usize = 10_000;
/// What a key's loudness is read from, samples: two seconds, a cymbal's ring at its loudest.
const LISTEN: usize = 96_000;

/// A key as the engine plays it.
fn slot_patch(key: &Key) -> SlotPatch {
    let mut controls = [0.0; CONTROLS];
    for (k, value) in moves(key).expect("a key's moves") {
        controls[k - 1] = value;
    }
    let mut slots = [Route::default(); ROUTES];
    for (slot, (source, target, amount)) in
        slots.iter_mut().zip(routes(key).expect("a key's routes"))
    {
        *slot = Route {
            source: source.dsp(),
            target,
            amount,
        };
    }
    SlotPatch {
        model: key.model,
        controls,
        pitch: 0.0,
        level: util::db_to_gain(key.db),
        pan: key.pan,
        choke_group: key.choke,
        routes: slots,
    }
}

/// Every available model, built once at the bank's rate and shared by every render.
fn library() -> ModelLibrary {
    let mut library = ModelLibrary::new(SAMPLE_RATE);
    let models: Vec<ModelId> = AVAILABLE_MODELS.iter().map(|spec| spec.id).collect();
    library.build(&models);
    library
}

/// Each slot's output, `frames` samples from all sixteen struck together at `velocity` in a fresh
/// engine, each on an output of its own.
fn render(
    library: &mut ModelLibrary,
    patches: &[SlotPatch; SLOT_COUNT],
    lfos: &[Lfo],
    frames: usize,
    velocity: f32,
) -> Vec<Vec<f32>> {
    let mut engine = Engine::new();
    drop(engine.take_library());
    engine.prepare(library, &patches.map(|patch| patch.model));
    let destinations: [Destination; SLOT_COUNT] = std::array::from_fn(Destination::Auxiliary);
    engine.reset_output_destinations(&destinations);
    let mut modulation = ModulationPatch::default();
    for lfo in lfos {
        modulation.lfo_rate_hz[lfo.lfo - 1] = lfo.hz;
        modulation.lfo_shape[lfo.lfo - 1] = lfo.shape.dsp();
    }
    let mut group = TriggerGroup::new();
    for (slot, patch) in patches.iter().enumerate() {
        if patch.model != ModelId::OFF {
            group.push(slot, velocity);
        }
    }
    engine.trigger_group(patches, &modulation, group);
    let mut keys: Vec<Vec<f32>> = (0..SLOT_COUNT)
        .map(|_| Vec::with_capacity(frames))
        .collect();
    for _ in 0..frames {
        let frame = engine.process_routed(patches, &modulation, &destinations);
        for (key, sample) in keys.iter_mut().zip(frame.individual) {
            key.push(sample);
        }
    }
    keys
}

fn db(x: f64) -> f64 {
    10.0 * x.max(1e-30).log10()
}

/// A sound's peak, dBFS.
fn peak_db(samples: &[f32]) -> f32 {
    20.0 * samples
        .iter()
        .fold(1e-30_f32, |m, s| m.max(s.abs()))
        .log10()
}

/// **A sound's loudness as a mixing engineer's meter reads it**: ITU-R BS.1770's momentary
/// loudness, LUFS — the signal K-weighted (the recommendation's high shelf, then its high-pass),
/// its mean square over 400 ms — at its loudest, read every 10 ms. Mixing guides balance a kit on
/// loudness, not on peaks ([`role_lu`]); a cymbal's long ring counts in it, as a listener hears it.
fn loudness(samples: &[f32]) -> f64 {
    // The recommendation's two stages at 48 kHz, as it tabulates them: (b, a).
    const STAGES: [([f64; 3], [f64; 3]); 2] = [
        (
            [
                1.535_124_859_586_97,
                -2.691_696_189_406_38,
                1.198_392_810_852_85,
            ],
            [1.0, -1.690_659_293_182_41, 0.732_480_774_215_85],
        ),
        (
            [1.0, -2.0, 1.0],
            [1.0, -1.990_047_454_833_98, 0.990_072_250_366_21],
        ),
    ];
    const WINDOW: usize = 19_200;
    const HOP: usize = 480;
    let mut x: Vec<f64> = samples.iter().map(|s| f64::from(*s)).collect();
    x.resize(x.len().max(WINDOW), 0.0);
    for (b, a) in STAGES {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        for s in &mut x {
            let y = b[0] * *s + b[1] * x1 + b[2] * x2 - a[1] * y1 - a[2] * y2;
            (x2, x1, y2, y1) = (x1, *s, y1, y);
            *s = y;
        }
    }
    let mut sums = vec![0.0; x.len() + 1];
    for (i, s) in x.iter().enumerate() {
        sums[i + 1] = sums[i] + s * s;
    }
    let loudest = (0..=x.len() - WINDOW)
        .step_by(HOP)
        .map(|start| (sums[start + WINDOW] - sums[start]) / WINDOW as f64)
        .fold(0.0, f64::max);
    -0.691 + db(loudest)
}

/// The strongest frequency, 30–1000 Hz, of a sound's ring from 50 to 350 ms, Hann-windowed: a
/// drum's rest pitch, for tuning a tom onto another key.
fn rest_hz(samples: &[f32]) -> f64 {
    let (from, to) = (2_400, 16_800.min(samples.len()));
    let n = to - from;
    let hann = |i: usize| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
    let power = |hz: f64| {
        let w = std::f64::consts::TAU * hz / f64::from(SAMPLE_RATE);
        let (mut re, mut im) = (0.0, 0.0);
        for (i, s) in samples[from..to].iter().enumerate() {
            let x = f64::from(*s) * hann(i);
            re += x * (w * i as f64).cos();
            im -= x * (w * i as f64).sin();
        }
        re * re + im * im
    };
    let mut best = (0.0, 0.0);
    let mut hz = 30.0;
    while hz <= 1000.0 {
        let p = power(hz);
        if p > best.1 {
            best = (hz, p);
        }
        hz *= 2.0_f64.powf(1.0 / 96.0);
    }
    best.0
}

/// Prints, for every model alone with every control at zero, struck at [`VELOCITY`]: its peak, its
/// loudness ([`loudness`]) and its rest pitch. The toms' tunings come from it.
///
/// `cargo test --release -p mxm-model-drums --lib print_the_models -- --ignored --nocapture`
#[test]
#[ignore = "a measurement tool, not a check"]
fn print_the_models() {
    let mut library = library();
    for spec in AVAILABLE_MODELS {
        let mut patches = [SlotPatch {
            model: ModelId::OFF,
            ..SlotPatch::default()
        }; SLOT_COUNT];
        patches[0].model = spec.id;
        let sound = &render(&mut library, &patches, &[], LISTEN, VELOCITY)[0];
        let hz = rest_hz(sound);
        let note = 69.0 + 12.0 * (hz / 440.0).log2();
        println!(
            "{:3} {:32} peak {:6.1} dBFS  loudness {:6.1} LUFS  rest {:6.1} Hz (note {:5.1})",
            spec.id.0,
            spec.label,
            peak_db(sound),
            loudness(sound),
            hz,
            note
        );
    }
}

/// A key's print, in four windows (0–10, 10–40, 40–100 and 100–208 ms): its energy in three bands
/// (below 200 Hz, 200 Hz–2 kHz, above) in dB against the key's own energy, floored at −60 dB, and
/// its RMS frequency in dB (`20 log10` of hertz: two semitones read 1 dB). Against its own energy,
/// so a print is the sound and not the mix: a level alone moves none of it. The drum machine's.
const WINDOWS: [usize; 5] = [0, 480, 1_920, 4_800, FRAMES];
const BANDS: usize = 3;
const PER_WINDOW: usize = BANDS + 1;
const CELLS: usize = (WINDOWS.len() - 1) * PER_WINDOW;
const FLOOR_DB: f32 = -60.0;

/// What one kit sounds like.
struct Print {
    name: String,
    /// Each key's peak, dBFS.
    peak: [f32; SLOT_COUNT],
    /// Each key's cells; a silent key's are all at the floor.
    cells: [[f32; CELLS]; SLOT_COUNT],
}

fn fingerprint(name: &str, keys: &[Vec<f32>]) -> Print {
    let pole = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / SAMPLE_RATE).exp();
    let (low_pole, high_pole) = (pole(200.0), pole(2_000.0));
    let mut peak = [0.0; SLOT_COUNT];
    let mut cells = [[FLOOR_DB; CELLS]; SLOT_COUNT];
    for (slot, samples) in keys.iter().enumerate() {
        peak[slot] = peak_db(samples);
        let total: f64 = samples.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
        if total == 0.0 {
            continue;
        }
        let (mut low, mut below, mut last) = (0.0_f32, 0.0_f32, 0.0_f32);
        // Per window: the three bands' energy, the whole key's, then its first difference's.
        let mut energy = [[0.0_f64; PER_WINDOW + 1]; WINDOWS.len() - 1];
        for (i, &x) in samples.iter().enumerate() {
            low += low_pole * (x - low);
            below += high_pole * (x - below);
            let w = WINDOWS.windows(2).position(|w| i < w[1]).expect("a window");
            for (b, band) in [low, below - low, x - below, x, x - last]
                .into_iter()
                .enumerate()
            {
                energy[w][b] += f64::from(band) * f64::from(band);
            }
            last = x;
        }
        for (w, e) in energy.iter().enumerate() {
            let cell = &mut cells[slot][w * PER_WINDOW..(w + 1) * PER_WINDOW];
            for b in 0..BANDS {
                cell[b] = (db(e[b] / total) as f32).max(FLOOR_DB);
            }
            // A sinusoid at f has a first difference 2 sin(πf/fs) its own size; a window the key
            // has all but left reads no frequency.
            cell[BANDS] = if db(e[BANDS] / total) > f64::from(FLOOR_DB) {
                let ratio = ((e[BANDS + 1] / e[BANDS]).sqrt() / 2.0).min(1.0);
                let hz = f64::from(SAMPLE_RATE) / std::f64::consts::PI * ratio.asin();
                20.0 * hz.max(1.0).log10() as f32
            } else {
                0.0
            };
        }
    }
    Print {
        name: name.to_owned(),
        peak,
        cells,
    }
}

/// How far apart two keys sound: the mean of their cells' differences, dB.
fn key_distance(a: &[f32; CELLS], b: &[f32; CELLS]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>() / CELLS as f32
}

/// How far apart two kits sound: their keys' distances, averaged.
fn distance(a: &Print, b: &Print) -> f32 {
    a.cells
        .iter()
        .zip(&b.cells)
        .map(|(x, y)| key_distance(x, y))
        .sum::<f32>()
        / SLOT_COUNT as f32
}

/// Each slot's largest sample difference between two renders, dB against the first one's peak.
fn moved_db(a: &[f32], b: &[f32]) -> f32 {
    let peak = a.iter().fold(1e-30_f32, |m, s| m.max(s.abs()));
    let most = a
        .iter()
        .zip(b)
        .fold(1e-30_f32, |m, (x, y)| m.max((x - y).abs()));
    20.0 * (most / peak).log10()
}

/// The velocities a setting is listened for at: a soft hit and the hardest, so a move that only
/// reaches a soft strike (Velocity) or only a hard one is heard.
const LISTENED: [f32; 2] = [0.5, HARDEST];

/// **The settings of `kit` that change nothing**: each key's moves one at a time, then its routes,
/// each played alone on its key, against the key with every control at Init (same model, level,
/// pan and choke group) at both of [`LISTENED`]. A setting heard at neither is named.
fn unheard(library: &mut ModelLibrary, kit: &Kit) -> Vec<String> {
    let mut found = Vec::new();
    for (slot, key) in kit.keys.iter().enumerate() {
        let alone = |key: &Key| {
            let mut played = [SlotPatch {
                model: ModelId::OFF,
                ..SlotPatch::default()
            }; SLOT_COUNT];
            played[slot] = slot_patch(key);
            played
        };
        let plain = alone(&Key {
            moves: &[],
            routes: &[],
            ..*key
        });
        let reference = LISTENED.map(|v| render(library, &plain, &[], FRAMES, v).swap_remove(slot));
        let settings: Vec<(String, Key)> = key
            .moves
            .iter()
            .map(|one| {
                let only = Key {
                    moves: std::slice::from_ref(one),
                    routes: &[],
                    ..*key
                };
                (one.0.to_owned(), only)
            })
            .collect();
        for (what, only) in settings {
            let played = alone(&only);
            let heard = LISTENED.iter().zip(&reference).any(|(&v, reference)| {
                let sound = render(library, &played, kit.lfos, FRAMES, v).swap_remove(slot);
                moved_db(&sound, reference) > UNHEARD_DB
            });
            if !heard {
                found.push(format!("{} key {}: {what}", kit.name, 36 + slot));
            }
        }
        // A route is heard on the main mix, where Pan acts, struck once its LFO has moved.
        if !key.routes.is_empty() {
            let heard = LISTENED.iter().any(|&v| {
                let routed = mixed(library, &alone(&Key { moves: &[], ..*key }), kit.lfos, v);
                moved_db(&routed, &mixed(library, &plain, kit.lfos, v)) > UNHEARD_DB
            });
            if !heard {
                found.push(format!("{} key {}: its routes", kit.name, 36 + slot));
            }
        }
    }
    found
}

/// How long the kit runs before [`mixed`] strikes: half a second, so an LFO a route reads at the
/// strike has left where it starts.
const ROUTE_DELAY: usize = 24_000;

/// The main stereo mix, left and right interleaved, of every slot struck at `velocity` after
/// [`ROUTE_DELAY`] samples of the kit running.
fn mixed(
    library: &mut ModelLibrary,
    patches: &[SlotPatch; SLOT_COUNT],
    lfos: &[Lfo],
    velocity: f32,
) -> Vec<f32> {
    let mut engine = Engine::new();
    drop(engine.take_library());
    engine.prepare(library, &patches.map(|patch| patch.model));
    let destinations = [Destination::Main; SLOT_COUNT];
    engine.reset_output_destinations(&destinations);
    let mut modulation = ModulationPatch::default();
    for lfo in lfos {
        modulation.lfo_rate_hz[lfo.lfo - 1] = lfo.hz;
        modulation.lfo_shape[lfo.lfo - 1] = lfo.shape.dsp();
    }
    for _ in 0..ROUTE_DELAY {
        let _ = engine.process_routed(patches, &modulation, &destinations);
    }
    let mut group = TriggerGroup::new();
    for (slot, patch) in patches.iter().enumerate() {
        if patch.model != ModelId::OFF {
            group.push(slot, velocity);
        }
    }
    engine.trigger_group(patches, &modulation, group);
    let mut out = Vec::with_capacity(2 * FRAMES);
    for _ in 0..FRAMES {
        out.extend(
            engine
                .process_routed(patches, &modulation, &destinations)
                .main,
        );
    }
    out
}

/// Init's kit as the engine plays it.
fn init_patches() -> [SlotPatch; SLOT_COUNT] {
    std::array::from_fn(|slot| SlotPatch {
        model: crate::params::INIT_KIT[slot],
        level: util::db_to_gain(crate::params::INIT_DB[slot]),
        choke_group: crate::params::INIT_CHOKE[slot],
        ..SlotPatch::default()
    })
}

/// A kit's keys as the engine plays them.
fn patches(kit: &Kit) -> [SlotPatch; SLOT_COUNT] {
    kit.keys.map(|key| slot_patch(&key))
}

/// `each` run on every kit, in the browser's order, spread over the machine's threads, each thread
/// with its own copy of one model library.
fn per_kit<T: Send>(each: impl Fn(&mut ModelLibrary, &Kit) -> T + Sync) -> Vec<T> {
    let library = library();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = KITS.len().div_ceil(threads).max(1);
    let each = &each;
    std::thread::scope(|scope| {
        let workers: Vec<_> = KITS
            .chunks(chunk)
            .map(|kits| {
                let mut library = library.clone();
                scope.spawn(move || {
                    kits.iter()
                        .map(|kit| each(&mut library, kit))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("a render"))
            .collect()
    })
}

/// **Each key of `kit` alone at a level of 0 dB**, its choke group off: its loudness at
/// [`VELOCITY`] and its hardest hit's peak, dBFS. What the levels are set from.
fn unleveled(library: &mut ModelLibrary, kit: &Kit) -> [(f64, f32); SLOT_COUNT] {
    let patches = kit.keys.map(|key| SlotPatch {
        level: 1.0,
        choke_group: 0,
        ..slot_patch(&key)
    });
    let soft = render(library, &patches, kit.lfos, LISTEN, VELOCITY);
    let hard = render(library, &patches, kit.lfos, LISTEN, HARDEST);
    std::array::from_fn(|slot| (loudness(&soft[slot]), peak_db(&hard[slot])))
}

/// The most a key's level may be, dB: its hardest hit alone at −1 dBFS, as a model's trim holds
/// it, within the parameter's reach.
fn headroom_db(hardest_peak: f32) -> f32 {
    (-1.0 - hardest_peak).min(6.0)
}

/// **Where each key of `kit` sits in its mix**, LUFS at [`VELOCITY`]: [`ANCHOR_LUFS`], less its
/// role's place ([`role_lu`]), plus the kit's lean ([`Mix`]); the whole kit lower when its kick or
/// its snare cannot reach its place within its headroom, so they stay in front.
fn places(kit: &Kit, unleveled: &[(f64, f32); SLOT_COUNT]) -> [f64; SLOT_COUNT] {
    let offset = |slot: usize| {
        let role = role(slot, kit.keys[slot].model);
        f64::from(role_lu(role) + lean(&kit.mix, role))
    };
    let anchor = [0, 2].into_iter().fold(ANCHOR_LUFS, |anchor, slot| {
        let (loud, peak) = unleveled[slot];
        anchor.min(loud + f64::from(headroom_db(peak)) - offset(slot))
    });
    std::array::from_fn(|slot| anchor + offset(slot))
}

/// **Each key's level**, dB, a tenth under its place at most: its place, or as near as its headroom
/// lets it.
fn levels(kit: &Kit, unleveled: &[(f64, f32); SLOT_COUNT]) -> [f32; SLOT_COUNT] {
    let places = places(kit, unleveled);
    std::array::from_fn(|slot| {
        let (loud, peak) = unleveled[slot];
        let level = ((places[slot] - loud) as f32)
            .min(headroom_db(peak))
            .max(-60.0);
        (level * 10.0).floor() / 10.0 + 0.0
    })
}

/// **The automix: sets every key's level in the design** (the owner, 2026-10-25: "An automix
/// function is useful"). It measures each key alone ([`unleveled`]), puts it at its place in its
/// kit's mix ([`levels`]) and writes the level into this file, the second argument of each key's
/// `k(`/`hat(` call. Run it after changing a kit, then [`write_the_factory_kits`].
///
/// `cargo test --release -p mxm-model-drums --lib level_the_kits -- --ignored --nocapture`
#[test]
#[ignore = "rewrites the kits' levels in this file"]
fn level_the_kits() {
    let all = per_kit(|library, kit| levels(kit, &unleveled(library, kit)));
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/preset/kits.rs");
    let mut text = std::fs::read_to_string(&path).expect("the design");
    for (kit, levels) in KITS.iter().zip(&all) {
        text = with_levels(&text, kit.name, levels);
    }
    std::fs::write(&path, text).expect("write the design");
    eprintln!("levelled {} kits in {}", all.len(), path.display());
}

/// `text`, the design, with the sixteen keys of the kit named `name` at `levels`: the second
/// argument of each of its `k(`/`hat(` calls, in order.
fn with_levels(text: &str, name: &str, levels: &[f32; SLOT_COUNT]) -> String {
    let kit = text
        .find(&format!("name: \"{name}\","))
        .unwrap_or_else(|| panic!("no kit {name}"));
    let mut at = kit + text[kit..].find("keys: [").expect("its keys");
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for level in levels {
        let call = (at..text.len())
            .find(|&i| {
                text.is_char_boundary(i)
                    && (text[i..].starts_with("k(") || text[i..].starts_with("hat("))
                    && !text[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_')
            })
            .expect("a key");
        let model = call + text[call..].find('(').expect("its arguments") + 1;
        let after = model + text[model..].find(',').expect("its model") + 1;
        let start = after + (text[after..].len() - text[after..].trim_start().len());
        let end = start + text[start..].find(',').expect("its level");
        out.push_str(&text[copied..start]);
        out.push_str(&format!("{level:.1}"));
        copied = end;
        at = end;
    }
    out.push_str(&text[copied..]);
    out
}

/// Every render the checks below read, made once for all of them: Init and the fifty at
/// [`VELOCITY`] and at the hardest, each kit's settings alone ([`unheard`]), its keys alone for
/// their levels ([`unleveled`]), and Init again.
struct Bank {
    /// Init, then the fifty, in the browser's order.
    kits: Vec<Print>,
    /// Each key's peak at the hardest hit, dBFS, in the same order.
    hardest: Vec<[f32; SLOT_COUNT]>,
    /// Every setting of the fifty that changes nothing.
    unheard: Vec<String>,
    /// Every key of the fifty whose level is not where its place puts it.
    misplaced: Vec<String>,
    init_again: Print,
}

/// Each key's peak, dBFS.
fn peaks(keys: &[Vec<f32>]) -> [f32; SLOT_COUNT] {
    std::array::from_fn(|slot| peak_db(&keys[slot]))
}

/// The keys of `kit` whose level is not the one [`levels`] gives them.
fn misplaced(library: &mut ModelLibrary, kit: &Kit) -> Vec<String> {
    let want = levels(kit, &unleveled(library, kit));
    kit.keys
        .iter()
        .zip(want)
        .enumerate()
        .filter(|(_, (key, want))| (key.db - want).abs() > 0.15)
        .map(|(slot, (key, want))| {
            format!(
                "{} key {}: at {:.1} dB, its place {want:.1}",
                kit.name,
                36 + slot,
                key.db
            )
        })
        .collect()
}

fn bank() -> &'static Bank {
    static BANK: std::sync::OnceLock<Bank> = std::sync::OnceLock::new();
    BANK.get_or_init(|| {
        let done = per_kit(|library, kit| {
            let played = patches(kit);
            let keys = render(library, &played, kit.lfos, FRAMES, VELOCITY);
            let hard = render(library, &played, kit.lfos, FRAMES, HARDEST);
            (
                fingerprint(kit.name, &keys),
                peaks(&hard),
                unheard(library, kit),
                misplaced(library, kit),
            )
        });
        let init = init_patches();
        let library = library();
        let print = |velocity| render(&mut library.clone(), &init, &[], FRAMES, velocity);
        let (first, hard, again) = (print(VELOCITY), print(HARDEST), print(VELOCITY));
        let mut bank = Bank {
            kits: vec![fingerprint("Init", &first)],
            hardest: vec![peaks(&hard)],
            unheard: Vec::new(),
            misplaced: Vec::new(),
            init_again: fingerprint("Init", &again),
        };
        for (print, peak, unheard, misplaced) in done {
            bank.kits.push(print);
            bank.hardest.push(peak);
            bank.unheard.extend(unheard);
            bank.misplaced.extend(misplaced);
        }
        bank
    })
}

/// Two kits closer than this, in [`distance`], sound alike: one key of sixteen moved by 3.2 dB of
/// its print, and no more. The drum machine's; two kits that differ only in level or pan read zero.
const ALIKE_DB: f32 = 0.2;
/// Two kits' kicks, or two kits' snares, closer than this in [`key_distance`] sound alike (the
/// owner, 2026-10-25: "there is not much difference in the drum sounds. They should be much more
/// varied").
const KEY_APART_DB: f32 = 1.0;
/// A setting that moves its key's output by less than this, against the key's peak, is not heard.
const UNHEARD_DB: f32 = -60.0;
/// The quietest a key may peak in the render, dBFS.
const SOUNDING_DBFS: f32 = -50.0;
/// The loudest a key may peak alone at the hardest hit, dBFS: no key clips on its own. Each key's
/// level holds its hardest hit at −1 dBFS at most, as a model's trim does ([`headroom_db`]).
const CLIPPING_DBFS: f32 = -0.1;

/// **Every kit sounds, and sounds like itself.** Every key sounds at [`VELOCITY`] and none clips
/// alone at the hardest; no two kits of the bank, Init and the fifty, are closer than
/// [`ALIKE_DB`]; and the render is a function of the kit alone (Init twice is one print).
#[test]
#[ignore = "renders the bank: run in release, on purpose"]
fn every_kit_sounds_and_no_two_sound_alike() {
    let bank = bank();
    let mut problems = Vec::new();
    for (print, hardest) in bank.kits.iter().zip(&bank.hardest) {
        for (slot, (&peak, &hard)) in print.peak.iter().zip(hardest).enumerate() {
            if peak < SOUNDING_DBFS || hard > CLIPPING_DBFS {
                problems.push(format!(
                    "{} key {} peaks at {peak:.1} dBFS, {hard:.1} at the hardest",
                    print.name,
                    36 + slot
                ));
            }
        }
    }
    assert_eq!(
        bank.init_again.cells, bank.kits[0].cells,
        "a fresh engine renders alike"
    );
    for (i, a) in bank.kits.iter().enumerate() {
        for b in &bank.kits[i + 1..] {
            let d = distance(a, b);
            if d < ALIKE_DB {
                problems.push(format!("{} and {} sound alike: {d:.2} dB", a.name, b.name));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Every pair of the fifty by how far apart their keys in `slot` sound, closest first.
fn pairs_on(bank: &Bank, slot: usize) -> Vec<(f32, &str, &str)> {
    let fifty = &bank.kits[1..];
    let mut pairs: Vec<(f32, &str, &str)> = fifty
        .iter()
        .enumerate()
        .flat_map(|(i, a)| {
            fifty[i + 1..].iter().map(move |b| {
                (
                    key_distance(&a.cells[slot], &b.cells[slot]),
                    a.name.as_str(),
                    b.name.as_str(),
                )
            })
        })
        .collect();
    pairs.sort_by(|x, y| x.0.total_cmp(&y.0));
    pairs
}

/// **Every kit has its own kick and its own snare**: no two of the fifty kicks, and no two of the
/// fifty snares, closer than [`KEY_APART_DB`].
#[test]
#[ignore = "renders the bank: run in release, on purpose"]
fn every_kit_has_its_own_kick_and_snare() {
    let bank = bank();
    let problems: Vec<String> = [(0, "kicks"), (2, "snares")]
        .into_iter()
        .flat_map(|(slot, what)| {
            pairs_on(bank, slot)
                .into_iter()
                .take_while(|(d, _, _)| *d < KEY_APART_DB)
                .map(move |(d, a, b)| format!("{a} and {b}: their {what} {d:.2} dB apart"))
        })
        .collect();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// **Every key sits at its place in its kit's mix** ([`places`]): its level is the one
/// [`level_the_kits`] gives it.
#[test]
#[ignore = "renders the bank: run in release, on purpose"]
fn every_key_sits_at_its_place_in_the_mix() {
    let bank = bank();
    assert!(
        bank.misplaced.is_empty(),
        "run level_the_kits:\n{}",
        bank.misplaced.join("\n")
    );
}

/// **Every setting a kit makes is heard, each on its own**: a move a model ignores is never
/// written into a kit. A control its model ignores (`Model::ignores`) is hidden from its panel, and
/// [`plain`] refuses it.
#[test]
#[ignore = "renders the bank: run in release, on purpose"]
fn every_setting_a_kit_makes_is_heard() {
    let bank = bank();
    assert!(
        bank.unheard.is_empty(),
        "settings nobody hears:\n{}",
        bank.unheard.join("\n")
    );
}

/// Prints the closest pairs of kits, key by key, and the closest pairs of kicks and of snares: what
/// [`ALIKE_DB`] and [`KEY_APART_DB`] are read against.
///
/// `cargo test --release -p mxm-model-drums --lib print_the_bank -- --ignored --nocapture`
#[test]
#[ignore = "a measurement tool, not a check"]
fn print_the_bank() {
    let bank = bank();
    let mut pairs = Vec::new();
    for (i, a) in bank.kits.iter().enumerate() {
        for b in &bank.kits[i + 1..] {
            pairs.push((distance(a, b), a, b));
        }
    }
    pairs.sort_by(|x, y| x.0.total_cmp(&y.0));
    for (d, a, b) in pairs.iter().take(12) {
        let keys: Vec<String> = a
            .cells
            .iter()
            .zip(&b.cells)
            .map(|(x, y)| format!("{:.1}", key_distance(x, y)))
            .collect();
        println!("{d:6.2} dB  {} / {}: {}", a.name, b.name, keys.join(" "));
    }
    for (slot, what) in [(0, "kick"), (2, "snare")] {
        for (d, a, b) in pairs_on(bank, slot).into_iter().take(25) {
            println!("{what} {d:5.2} dB  {a} / {b}");
        }
    }
}

// ---- The tonal balance -----------------------------------------------------------------------

/// The groove a kit's tonal balance is read on: eight bars of sixteenths, a step's keys each, at
/// 100 BPM; hats on eighths, the ride in the second half, a crash a phrase, tom fills at the
/// phrase ends.
const GROOVE: [&[u8]; 128] = [
    &[36, 42, 49],
    &[],
    &[42],
    &[],
    &[38, 42],
    &[],
    &[42],
    &[],
    &[36, 42],
    &[],
    &[36, 42],
    &[],
    &[38, 42],
    &[],
    &[46],
    &[],
    &[36, 42],
    &[],
    &[42],
    &[],
    &[38, 42],
    &[],
    &[42],
    &[46],
    &[36, 42],
    &[36],
    &[42],
    &[],
    &[38, 42],
    &[],
    &[42],
    &[38],
    &[36, 42],
    &[],
    &[42],
    &[],
    &[38, 42],
    &[],
    &[42],
    &[],
    &[36, 42],
    &[],
    &[36, 42],
    &[37],
    &[38, 42],
    &[],
    &[46],
    &[],
    &[36, 42],
    &[],
    &[42],
    &[],
    &[38, 42],
    &[],
    &[42],
    &[],
    &[36, 42],
    &[],
    &[38],
    &[40],
    &[50],
    &[48],
    &[45],
    &[36, 41],
    &[36, 49, 51],
    &[],
    &[51],
    &[],
    &[38, 44, 51],
    &[],
    &[51],
    &[],
    &[36, 51],
    &[],
    &[36, 51],
    &[],
    &[38, 44, 51],
    &[],
    &[51],
    &[],
    &[36, 51],
    &[],
    &[51],
    &[],
    &[38, 44, 51],
    &[],
    &[36, 51],
    &[],
    &[36, 51],
    &[],
    &[51],
    &[],
    &[38, 44, 51],
    &[],
    &[39, 51],
    &[],
    &[36, 51],
    &[],
    &[51],
    &[],
    &[38, 44, 51],
    &[],
    &[51],
    &[],
    &[36, 51],
    &[],
    &[36, 51],
    &[37],
    &[38, 44, 51],
    &[],
    &[51],
    &[40],
    &[36, 51],
    &[],
    &[51],
    &[],
    &[38, 51],
    &[],
    &[50],
    &[50],
    &[48],
    &[48],
    &[47],
    &[45],
    &[43],
    &[43],
    &[36, 41],
    &[38],
];
/// A sixteenth at 100 BPM, samples.
const GROOVE_STEP: usize = 7_200;

/// `kit` playing [`GROOVE`] at [`VELOCITY`], its chokes and levels as it plays: each key's output,
/// before its pan, to two seconds past the last step.
fn play_groove(library: &mut ModelLibrary, kit: &Kit) -> Vec<Vec<f32>> {
    let patches = patches(kit);
    let mut engine = Engine::new();
    drop(engine.take_library());
    engine.prepare(library, &patches.map(|patch| patch.model));
    let destinations: [Destination; SLOT_COUNT] = std::array::from_fn(Destination::Auxiliary);
    engine.reset_output_destinations(&destinations);
    let mut modulation = ModulationPatch::default();
    for lfo in kit.lfos {
        modulation.lfo_rate_hz[lfo.lfo - 1] = lfo.hz;
        modulation.lfo_shape[lfo.lfo - 1] = lfo.shape.dsp();
    }
    let frames = GROOVE.len() * GROOVE_STEP + LISTEN;
    let mut keys: Vec<Vec<f32>> = (0..SLOT_COUNT)
        .map(|_| Vec::with_capacity(frames))
        .collect();
    for i in 0..frames {
        if i % GROOVE_STEP == 0 && i / GROOVE_STEP < GROOVE.len() {
            let mut group = TriggerGroup::new();
            for &note in GROOVE[i / GROOVE_STEP] {
                group.push(usize::from(note) - 36, VELOCITY);
            }
            engine.trigger_group(&patches, &modulation, group);
        }
        let frame = engine.process_routed(&patches, &modulation, &destinations);
        for (key, sample) in keys.iter_mut().zip(frame.individual) {
            key.push(sample);
        }
    }
    keys
}

/// The octave bands a tonal balance is read in, by their centres, Hz.
const OCTAVES: [f64; 10] = [
    31.5, 63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];

/// A sound's energy in each octave band of [`OCTAVES`]: two band-passes an octave wide in a row
/// (Bristow-Johnson's *Audio EQ Cookbook*, constant 0 dB peak), squared and summed.
fn octave_energy(samples: &[f32]) -> [f64; OCTAVES.len()] {
    OCTAVES.map(|hz| {
        let w = std::f64::consts::TAU * hz / f64::from(SAMPLE_RATE);
        let alpha = w.sin() * (std::f64::consts::LN_2 / 2.0 * w / w.sin()).sinh();
        let a0 = 1.0 + alpha;
        let (b0, b2, a1, a2) = (
            alpha / a0,
            -alpha / a0,
            -2.0 * w.cos() / a0,
            (1.0 - alpha) / a0,
        );
        let mut x: Vec<f64> = samples.iter().map(|s| f64::from(*s)).collect();
        for _ in 0..2 {
            let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
            for s in &mut x {
                let y = b0 * *s + b2 * x2 - a1 * y1 - a2 * y2;
                (x2, x1, y2, y1) = (x1, *s, y1, y);
                *s = y;
            }
        }
        x.iter().map(|s| s * s).sum()
    })
}

/// Prints each kit's tonal balance on [`GROOVE`]: its mix's energy in each octave band, dB against
/// an even spread over the ten (pink noise reads zero in every band); then what each group of keys
/// gives the 250 Hz–1 kHz octaves, as a share of them.
///
/// `cargo test --release -p mxm-model-drums --lib print_the_tonal_balance -- --ignored --nocapture`
#[test]
#[ignore = "a measurement tool, not a check"]
fn print_the_tonal_balance() {
    let all = per_kit(|library, kit| {
        let keys = play_groove(library, kit);
        keys.iter()
            .map(|key| octave_energy(key))
            .collect::<Vec<_>>()
    });
    println!(
        "{:22} {}   mids from: kick snare toms hats cymbals",
        "",
        OCTAVES
            .map(|hz| format!(
                "{:>5}",
                if hz < 1_000.0 {
                    format!("{hz:.0}")
                } else {
                    format!("{:.0}k", hz / 1_000.0)
                }
            ))
            .join("")
    );
    for (kit, keys) in KITS.iter().zip(&all) {
        let mut mix = [0.0; OCTAVES.len()];
        for key in keys {
            for (band, energy) in mix.iter_mut().zip(key) {
                *band += energy;
            }
        }
        let even = mix.iter().sum::<f64>() / OCTAVES.len() as f64;
        let bands: String = mix
            .iter()
            .map(|e| format!("{:5.0}", db(e / even)))
            .collect();
        let mut groups = [0.0; 5];
        for (slot, key) in keys.iter().enumerate() {
            let group = match role(slot, kit.keys[slot].model) {
                Role::Kick => 0,
                Role::Snare | Role::SecondSnare | Role::Rim => 1,
                Role::Tom => 2,
                Role::ClosedHat | Role::OpenHat | Role::Pedal => 3,
                Role::Crash | Role::China | Role::Ride => 4,
            };
            groups[group] += key[3..6].iter().sum::<f64>();
        }
        let mids: f64 = groups.iter().sum();
        let shares: String = groups
            .iter()
            .map(|g| format!("{:5.0}%", 100.0 * g / mids))
            .collect();
        println!("{:22} {bands}   {shares}", kit.name);
    }
}

/// Prints, for every model alone struck at [`VELOCITY`]: its octave spectrum ([`OCTAVES`], dB
/// against an even spread), then for each level control its panel shows, what +6 dB of it does to
/// each octave: which control reaches which part of the sound.
///
/// `cargo test --release -p mxm-model-drums --lib print_the_registers -- --ignored --nocapture`
#[test]
#[ignore = "a measurement tool, not a check"]
fn print_the_registers() {
    let mut library = library();
    for spec in AVAILABLE_MODELS {
        let play = |library: &mut ModelLibrary, controls: [f32; CONTROLS]| {
            let mut patches = [SlotPatch {
                model: ModelId::OFF,
                ..SlotPatch::default()
            }; SLOT_COUNT];
            patches[0] = SlotPatch {
                model: spec.id,
                controls,
                ..SlotPatch::default()
            };
            octave_energy(&render(library, &patches, &[], 48_000, VELOCITY)[0])
        };
        let base = play(&mut library, [0.0; CONTROLS]);
        let even = base.iter().sum::<f64>() / OCTAVES.len() as f64;
        let row: String = base
            .iter()
            .map(|e| format!("{:5.0}", db(e / even)))
            .collect();
        println!("{:3} {:32}{row}", spec.id.0, spec.label);
        for k in 1..=CONTROLS {
            let Reading::Decibels(_) = model_reading(spec.id, k, 0.0) else {
                continue;
            };
            let Ok((_, c)) = plain(spec.id, control_name(spec.id, k).unwrap_or(""), 6.0) else {
                continue;
            };
            let mut controls = [0.0; CONTROLS];
            controls[k - 1] = c;
            let moved = play(&mut library, controls);
            let row: String = moved
                .iter()
                .zip(&base)
                .map(|(m, b)| format!("{:5.1}", db(m / b)))
                .collect();
            println!("      {:30}{row}", control_name(spec.id, k).unwrap_or("?"));
        }
    }
}
