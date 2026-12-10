//! The permanent CLAP parameter surface (`docs/briefs/mxm-model-drums.md`, frozen at D0).
//!
//! nice-plug's nested arrays make the IDs `<suffix>_<one-based slot>`: `model_1` through
//! `route4_amount_16`. A slot's sound controls are general, `c01`…`c20`, named `Control k` for the
//! host and by the model on the panel (the owner, 2026-09-30); with Resample (2026-10-26), 651
//! parameters in all.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, LazyLock, RwLock};

use mxm_model_drums_dsp::SLOT_COUNT;
use mxm_model_drums_dsp::engine::{ModelId, ROUTES, RouteSource, RouteTarget};
use mxm_model_drums_dsp::ringing_kick::CONTROLS;
use nice_plug::prelude::*;

/// The model selector's fixed plain domain (the brief): 0…255, append-only.
pub const MODEL_ID_MAX: u8 = u8::MAX;

/// An available model: its permanent ID, its label and its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelSpec {
    pub id: ModelId,
    pub label: &'static str,
    pub kind: Kind,
}

/// What a model is, as a slot's made-up name says it (`made_up_names`): the drum machine's kinds and
/// codes, so a host's drum lanes read alike across the two instruments. Written by the label's
/// drum word (`each_model_is_the_kind_its_label_names`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Kick,
    Snare,
    /// A sidestick, or a rim click on a snare or a tom.
    Rim,
    Tom,
    /// A hi-hat closed, closed with brushes, or the foot's chick.
    ClosedHat,
    /// Every other hi-hat: open, half or a quarter open, the foot's splash.
    OpenHat,
    Crash,
    Ride,
    /// A china or a stack.
    Cymbal,
}

impl Kind {
    /// The two letters a slot's made-up name starts with: the drum machine's.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Kick => "bd",
            Self::Snare => "sn",
            Self::Rim => "rs",
            Self::Tom => "tm",
            Self::ClosedHat => "ch",
            Self::OpenHat => "oh",
            Self::Crash => "cr",
            Self::Ride => "rd",
            Self::Cymbal => "cy",
        }
    }
}

/// Each slot's made-up name (the owner, 2026-10-26, for model drums as the drum machine's): its
/// model's kind and how many slots before it play that kind, plus one, `bd1`, `sn1`, `ch1`; none for
/// a slot whose model is Off or unavailable.
#[must_use]
pub fn made_up_names(models: &[ModelId; SLOT_COUNT]) -> [Option<String>; SLOT_COUNT] {
    let mut seen: Vec<(Kind, usize)> = Vec::new();
    models.map(|id| {
        let kind = available(id)?.kind;
        let number = match seen.iter_mut().find(|(each, _)| *each == kind) {
            Some((_, count)) => {
                *count += 1;
                *count
            }
            None => {
                seen.push((kind, 1));
                1
            }
        };
        Some(format!("{}{number}", kind.code()))
    })
}

/// The models this build plays, in ID order (the brief's Appendix A).
pub const AVAILABLE_MODELS: &[ModelSpec] = &[
    ModelSpec {
        id: ModelId::RINGING_KICK,
        label: "Ringing kick",
        kind: Kind::Kick,
    },
    ModelSpec {
        id: ModelId::TWF_SNARE,
        label: "Snare",
        kind: Kind::Snare,
    },
    ModelSpec {
        id: ModelId::DAMPED_KICK,
        label: "Damped kick",
        kind: Kind::Kick,
    },
    ModelSpec {
        id: ModelId::KICK_24_OPEN,
        label: "Big Red Kick 24 open",
        kind: Kind::Kick,
    },
    ModelSpec {
        id: ModelId::SNARE_14_A,
        label: "Big Red Snare 14 A",
        kind: Kind::Snare,
    },
    ModelSpec {
        id: ModelId::SNARE_14_B,
        label: "Big Red Snare 14 B",
        kind: Kind::Snare,
    },
    ModelSpec {
        id: ModelId::TOM_14,
        label: "Big Red Tom 14",
        kind: Kind::Tom,
    },
    ModelSpec {
        id: ModelId::TOM_15,
        label: "Big Red Tom 15",
        kind: Kind::Tom,
    },
    ModelSpec {
        id: ModelId::TOM_18,
        label: "Big Red Tom 18",
        kind: Kind::Tom,
    },
    ModelSpec {
        id: ModelId::TOM_22,
        label: "Big Red Tom 22",
        kind: Kind::Tom,
    },
    ModelSpec {
        id: ModelId::HIHAT_CLOSED,
        label: "Big Red Hi-hat closed",
        kind: Kind::ClosedHat,
    },
    ModelSpec {
        id: ModelId::HIHAT_OPEN,
        label: "Big Red Hi-hat open",
        kind: Kind::OpenHat,
    },
    ModelSpec {
        id: ModelId::CRASH_17,
        label: "Big Red Crash 17",
        kind: Kind::Crash,
    },
    ModelSpec {
        id: ModelId::CRASH_17_SIZZLE,
        label: "Big Red Crash 17 sizzle",
        kind: Kind::Crash,
    },
    ModelSpec {
        id: ModelId::RIDE_22,
        label: "Big Red Ride 22",
        kind: Kind::Ride,
    },
    ModelSpec {
        id: ModelId::RIDE_22_BELL,
        label: "Big Red Ride 22 bell",
        kind: Kind::Ride,
    },
    ModelSpec {
        id: ModelId::RIDE_19_SIZZLE,
        label: "Big Red Ride 19 sizzle",
        kind: Kind::Ride,
    },
    ModelSpec {
        id: ModelId::CHINA_18,
        label: "Big Red China 18",
        kind: Kind::Cymbal,
    },
    ModelSpec {
        id: ModelId::STACK,
        label: "Big Red Stack",
        kind: Kind::Cymbal,
    },
    ModelSpec {
        id: ModelId::CRASH_17_CHOKE,
        label: "Big Red Crash 17 choke",
        kind: Kind::Crash,
    },
    ModelSpec {
        id: ModelId::CRASH_17_SIZZLE_CHOKE,
        label: "Big Red Crash 17 sizzle choke",
        kind: Kind::Crash,
    },
    ModelSpec {
        id: ModelId::CHINA_18_CHOKE,
        label: "Big Red China 18 choke",
        kind: Kind::Cymbal,
    },
    ModelSpec {
        id: ModelId::SNARE_14_SIDESTICK,
        label: "Big Red Snare 14 sidestick",
        kind: Kind::Rim,
    },
    ModelSpec {
        id: ModelId::TOM_14_MALLET,
        label: "Big Red Tom 14 mallet",
        kind: Kind::Tom,
    },
    ModelSpec {
        id: ModelId::TOM_14_RIM_CLICK,
        label: "Big Red Tom 14 rim click",
        kind: Kind::Rim,
    },
    ModelSpec {
        id: ModelId::TOM_14_BRUSH,
        label: "Big Red Tom 14 brush",
        kind: Kind::Tom,
    },
    ModelSpec {
        id: ModelId::SNARE_14_RIMSHOT,
        label: "Big Red Snare 14 rimshot",
        kind: Kind::Snare,
    },
    ModelSpec {
        id: ModelId::SNARE_14_RIM_CLICK,
        label: "Big Red Snare 14 rim click",
        kind: Kind::Rim,
    },
    ModelSpec {
        id: ModelId::HIHAT_HALF_OPEN,
        label: "Big Red Hi-hat half-open",
        kind: Kind::OpenHat,
    },
    ModelSpec {
        id: ModelId::TOM_15_RIM_CLICK,
        label: "Big Red Tom 15 rim click",
        kind: Kind::Rim,
    },
    ModelSpec {
        id: ModelId::TOM_22_RIM_CLICK,
        label: "Big Red Tom 22 rim click",
        kind: Kind::Rim,
    },
    ModelSpec {
        id: ModelId::RIDE_22_EDGE,
        label: "Big Red Ride 22 edge",
        kind: Kind::Ride,
    },
    ModelSpec {
        id: ModelId::CHINA_18_MALLET,
        label: "Big Red China 18 mallet",
        kind: Kind::Cymbal,
    },
    ModelSpec {
        id: ModelId::CHINA_18_BRUSH,
        label: "Big Red China 18 brush",
        kind: Kind::Cymbal,
    },
    ModelSpec {
        id: ModelId::HIHAT_FOOT_CHICK,
        label: "Big Red Hi-hat foot chick",
        kind: Kind::ClosedHat,
    },
    ModelSpec {
        id: ModelId::HIHAT_FOOT_SPLASH,
        label: "Big Red Hi-hat foot splash",
        kind: Kind::OpenHat,
    },
    ModelSpec {
        id: ModelId::RIDE_19_SIZZLE_EDGE,
        label: "Big Red Ride 19 sizzle edge",
        kind: Kind::Ride,
    },
    ModelSpec {
        id: ModelId::SNARE_14_MALLET,
        label: "Big Red Snare 14 mallet",
        kind: Kind::Snare,
    },
    ModelSpec {
        id: ModelId::TOM_15_MALLET,
        label: "Big Red Tom 15 mallet",
        kind: Kind::Tom,
    },
    ModelSpec {
        id: ModelId::TOM_18_MALLET,
        label: "Big Red Tom 18 mallet",
        kind: Kind::Tom,
    },
    ModelSpec {
        id: ModelId::CRASH_17_MALLET,
        label: "Big Red Crash 17 mallet",
        kind: Kind::Crash,
    },
    ModelSpec {
        id: ModelId::RIDE_22_MALLET,
        label: "Big Red Ride 22 mallet",
        kind: Kind::Ride,
    },
    ModelSpec {
        id: ModelId::RIDE_22_BRUSH,
        label: "Big Red Ride 22 brush",
        kind: Kind::Ride,
    },
    ModelSpec {
        id: ModelId::RIDE_19_SIZZLE_BRUSH,
        label: "Big Red Ride 19 sizzle brush",
        kind: Kind::Ride,
    },
    ModelSpec {
        id: ModelId::HIHAT_CLOSED_BRUSH,
        label: "Big Red Hi-hat closed brush",
        kind: Kind::ClosedHat,
    },
    ModelSpec {
        id: ModelId::HIHAT_OPEN_BRUSH,
        label: "Big Red Hi-hat open brush",
        kind: Kind::OpenHat,
    },
    ModelSpec {
        id: ModelId::TOM_22_MALLET,
        label: "Big Red Tom 22 mallet",
        kind: Kind::Tom,
    },
    ModelSpec {
        id: ModelId::CRASH_17_SIZZLE_MALLET,
        label: "Big Red Crash 17 sizzle mallet",
        kind: Kind::Crash,
    },
    ModelSpec {
        id: ModelId::RIDE_19_SIZZLE_MALLET,
        label: "Big Red Ride 19 sizzle mallet",
        kind: Kind::Ride,
    },
    ModelSpec {
        id: ModelId::SNARE_14_BRUSH,
        label: "Big Red Snare 14 brush",
        kind: Kind::Snare,
    },
    ModelSpec {
        id: ModelId::TOM_22_BRUSH,
        label: "Big Red Tom 22 brush",
        kind: Kind::Tom,
    },
    ModelSpec {
        id: ModelId::CRASH_17_BRUSH,
        label: "Big Red Crash 17 brush",
        kind: Kind::Crash,
    },
    ModelSpec {
        id: ModelId::CRASH_17_SIZZLE_BRUSH,
        label: "Big Red Crash 17 sizzle brush",
        kind: Kind::Crash,
    },
    ModelSpec {
        id: ModelId::SNARE_14_EDGE,
        label: "Big Red Snare 14 edge",
        kind: Kind::Snare,
    },
    ModelSpec {
        id: ModelId::TOM_18_BRUSH,
        label: "Big Red Tom 18 brush",
        kind: Kind::Tom,
    },
    ModelSpec {
        id: ModelId::HIHAT_QUARTER_OPEN,
        label: "Big Red Hi-hat quarter-open",
        kind: Kind::OpenHat,
    },
    ModelSpec {
        id: ModelId::TOM_18_RIM_CLICK,
        label: "Big Red Tom 18 rim click",
        kind: Kind::Rim,
    },
    ModelSpec {
        id: ModelId::TOM_15_BRUSH,
        label: "Big Red Tom 15 brush",
        kind: Kind::Tom,
    },
];

/// Init's kit (the owner, 2026-10-16: "please add the drums to the init", "so I dont have to do it
/// manually"): Big Rusty's kit, one model a slot, each where General MIDI's drum map puts its kind —
/// the Kit notes 36–51 are slots 1–16 — and the cymbals that map has no note for on the notes of
/// drums the kit lacks (side stick, clap, pedal hi-hat, the low-mid and high toms).
pub const INIT_KIT: [ModelId; SLOT_COUNT] = [
    ModelId::KICK_24_OPEN,    // 36 bass drum
    ModelId::RIDE_22_BELL,    // 37 (side stick)
    ModelId::SNARE_14_A,      // 38 snare
    ModelId::CHINA_18,        // 39 (hand clap)
    ModelId::SNARE_14_B,      // 40 second snare
    ModelId::TOM_22,          // 41 low floor tom
    ModelId::HIHAT_CLOSED,    // 42 closed hi-hat
    ModelId::TOM_18,          // 43 high floor tom
    ModelId::STACK,           // 44 (pedal hi-hat)
    ModelId::TOM_15,          // 45 low tom
    ModelId::HIHAT_OPEN,      // 46 open hi-hat
    ModelId::CRASH_17_SIZZLE, // 47 (low-mid tom)
    ModelId::TOM_14,          // 48 high-mid tom
    ModelId::CRASH_17,        // 49 crash
    ModelId::RIDE_19_SIZZLE,  // 50 (high tom)
    ModelId::RIDE_22,         // 51 ride
];

/// Init's choke groups: the hi-hats choke each other, as the pedal closing an open hat does.
pub const INIT_CHOKE: [u8; SLOT_COUNT] = [0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0];

/// Init's levels, dB: each model's in the factory kits that play it untouched, so Init sits in the
/// kits' balance, its cymbals and hats under its kick and snare (the owner, 2026-10-25: "dont use
/// automix, you already have the values"; how each was read is in `NOTES.md`).
pub const INIT_DB: [f32; SLOT_COUNT] = [
    -1.9, -30.5, -0.2, -35.4, -1.0, -8.7, -19.3, -7.9, -36.3, -9.9, -27.0, -34.7, -7.0, -22.4,
    -30.0, -29.2,
];

/// The available model with this ID, if any.
#[must_use]
pub fn available(id: ModelId) -> Option<&'static ModelSpec> {
    AVAILABLE_MODELS.iter().find(|spec| spec.id == id)
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoShapeChoice {
    #[id = "sine"]
    #[name = "Sine"]
    Sine,
    #[id = "triangle"]
    #[name = "Triangle"]
    Triangle,
    #[id = "rampup"]
    #[name = "Ramp up"]
    RampUp,
    #[id = "rampdown"]
    #[name = "Ramp down"]
    RampDown,
    #[id = "square"]
    #[name = "Square"]
    Square,
    #[id = "samplehold"]
    #[name = "Sample & hold"]
    SampleHold,
}

impl LfoShapeChoice {
    #[must_use]
    pub const fn dsp(self) -> mxm_model_drums_dsp::engine::LfoShape {
        use mxm_model_drums_dsp::engine::LfoShape;
        match self {
            Self::Sine => LfoShape::Sine,
            Self::Triangle => LfoShape::Triangle,
            Self::RampUp => LfoShape::RampUp,
            Self::RampDown => LfoShape::RampDown,
            Self::Square => LfoShape::Square,
            Self::SampleHold => LfoShape::SampleHold,
        }
    }
}

/// A route's source, in the brief's order.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceChoice {
    #[id = "off"]
    #[name = "Off"]
    Off,
    #[id = "lfo1"]
    #[name = "LFO 1"]
    Lfo1,
    #[id = "lfo2"]
    #[name = "LFO 2"]
    Lfo2,
    #[id = "lfo3"]
    #[name = "LFO 3"]
    Lfo3,
    #[id = "wheel"]
    #[name = "Wheel"]
    Wheel,
    #[id = "pressure"]
    #[name = "Pressure"]
    Pressure,
    #[id = "velocity"]
    #[name = "Velocity"]
    Velocity,
    #[id = "random"]
    #[name = "Random"]
    Random,
}

impl SourceChoice {
    #[must_use]
    pub const fn dsp(self) -> RouteSource {
        match self {
            Self::Off => RouteSource::Off,
            Self::Lfo1 => RouteSource::Lfo1,
            Self::Lfo2 => RouteSource::Lfo2,
            Self::Lfo3 => RouteSource::Lfo3,
            Self::Wheel => RouteSource::Wheel,
            Self::Pressure => RouteSource::Pressure,
            Self::Velocity => RouteSource::Velocity,
            Self::Random => RouteSource::Random,
        }
    }
}

/// Every LFO's tempo sync: the collection's LFO ladder, as `mxm-drum-machine`'s.
pub const LFO_SYNC: mxm_tempo::Ladder =
    mxm_tempo::Ladder::new(mxm_tempo::Span::LFO, mxm_tempo::Direction::Rate);

/// One route slot: a source, a target and an amount (the brief: `route<r>_{source,target,amount}`).
#[derive(Params)]
pub struct RouteParams {
    #[id = "source"]
    pub source: EnumParam<SourceChoice>,
    #[id = "target"]
    pub target: IntParam,
    #[id = "amount"]
    pub amount: FloatParam,
}

impl RouteParams {
    fn new(r: usize) -> Self {
        Self {
            source: EnumParam::new(format!("Route {r} source"), SourceChoice::Off),
            target: target_param(r),
            amount: FloatParam::new(
                format!("Route {r} amount"),
                0.0,
                FloatRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(15.0))
            .with_value_to_string(mxm_params::text::whole_percentage())
            .with_string_to_value(formatters::s2v_f32_percentage()),
        }
    }

    /// The route as the engine reads it, its amount smoothed.
    pub fn next(&self) -> mxm_model_drums_dsp::engine::Route {
        mxm_model_drums_dsp::engine::Route {
            source: self.source.value().dsp(),
            target: RouteTarget::from_index(self.target.value().max(0) as usize),
            amount: self.amount.smoothed.next(),
        }
    }
}

/// The four route slots, nested so their IDs are `route<r>_<field>` inside a slot.
#[derive(Params)]
pub struct Routes {
    #[nested(id_prefix = "route1")]
    pub route1: RouteParams,
    #[nested(id_prefix = "route2")]
    pub route2: RouteParams,
    #[nested(id_prefix = "route3")]
    pub route3: RouteParams,
    #[nested(id_prefix = "route4")]
    pub route4: RouteParams,
}

impl Default for Routes {
    fn default() -> Self {
        Self {
            route1: RouteParams::new(1),
            route2: RouteParams::new(2),
            route3: RouteParams::new(3),
            route4: RouteParams::new(4),
        }
    }
}

impl Routes {
    /// The four in order.
    #[must_use]
    pub fn all(&self) -> [&RouteParams; ROUTES] {
        [&self.route1, &self.route2, &self.route3, &self.route4]
    }
}

/// The general controls, nested so their IDs are `c01`…`c20` inside a slot.
#[derive(Params)]
pub struct ControlParams {
    #[id = "c01"]
    pub c01: FloatParam,
    #[id = "c02"]
    pub c02: FloatParam,
    #[id = "c03"]
    pub c03: FloatParam,
    #[id = "c04"]
    pub c04: FloatParam,
    #[id = "c05"]
    pub c05: FloatParam,
    #[id = "c06"]
    pub c06: FloatParam,
    #[id = "c07"]
    pub c07: FloatParam,
    #[id = "c08"]
    pub c08: FloatParam,
    #[id = "c09"]
    pub c09: FloatParam,
    #[id = "c10"]
    pub c10: FloatParam,
    #[id = "c11"]
    pub c11: FloatParam,
    #[id = "c12"]
    pub c12: FloatParam,
    #[id = "c13"]
    pub c13: FloatParam,
    #[id = "c14"]
    pub c14: FloatParam,
    #[id = "c15"]
    pub c15: FloatParam,
    #[id = "c16"]
    pub c16: FloatParam,
    #[id = "c17"]
    pub c17: FloatParam,
    #[id = "c18"]
    pub c18: FloatParam,
    #[id = "c19"]
    pub c19: FloatParam,
    #[id = "c20"]
    pub c20: FloatParam,
}

impl Default for ControlParams {
    fn default() -> Self {
        let c = |k: usize| control(&format!("Control {k}"));
        Self {
            c01: c(1),
            c02: c(2),
            c03: c(3),
            c04: c(4),
            c05: c(5),
            c06: c(6),
            c07: c(7),
            c08: c(8),
            c09: c(9),
            c10: c(10),
            c11: c(11),
            c12: c(12),
            c13: c(13),
            c14: c(14),
            c15: c(15),
            c16: c(16),
            c17: c(17),
            c18: c(18),
            c19: c(19),
            c20: c(20),
        }
    }
}

impl ControlParams {
    /// The twenty in order.
    #[must_use]
    pub fn all(&self) -> [&FloatParam; CONTROLS] {
        [
            &self.c01, &self.c02, &self.c03, &self.c04, &self.c05, &self.c06, &self.c07, &self.c08,
            &self.c09, &self.c10, &self.c11, &self.c12, &self.c13, &self.c14, &self.c15, &self.c16,
            &self.c17, &self.c18, &self.c19, &self.c20,
        ]
    }
}

#[derive(Params)]
pub struct SlotParams {
    #[id = "model"]
    pub model: IntParam,
    #[nested]
    pub controls: ControlParams,
    #[id = "level"]
    pub level: FloatParam,
    #[id = "pan"]
    pub pan: FloatParam,
    /// Post-voice silence; the model and its ring are kept.
    #[id = "mute"]
    pub mute: BoolParam,
    /// Post-voice isolation. Mute wins when both are on.
    #[id = "solo"]
    pub solo: BoolParam,
    /// 0 none, 1…16: a struck slot cuts every other slot in its group.
    #[id = "choke_group"]
    pub choke_group: IntParam,
    /// Instance routing: 0 main L+R, 1…16 the mono slot outputs.
    #[id = "output"]
    pub output: IntParam,
    /// Instance note mapping: 0 Kit, 1…16 claim that channel chromatically.
    #[id = "midi_channel"]
    pub midi_channel: IntParam,
    #[nested]
    pub routes: Routes,
}

impl SlotParams {
    fn new(index: usize) -> Self {
        Self {
            // Init: the kit, a model a slot (`INIT_KIT`).
            model: model_param(INIT_KIT[index].0),
            controls: ControlParams::default(),
            level: gain("Level", INIT_DB[index]),
            pan: pan_param(),
            mute: BoolParam::new("Mute", false),
            solo: BoolParam::new("Solo", false),
            choke_group: choke_group_param(INIT_CHOKE[index]),
            output: output_param(),
            midi_channel: midi_channel_param(),
            routes: Routes::default(),
        }
    }

    /// The slot's parameters in declaration order, beside `slot_ids`.
    #[must_use]
    pub fn parameters(&self) -> [&dyn mxm_params::ErasedParam; SLOT_PARAMETERS] {
        let c = self.controls.all();
        let r = self.routes.all();
        [
            &self.model,
            c[0],
            c[1],
            c[2],
            c[3],
            c[4],
            c[5],
            c[6],
            c[7],
            c[8],
            c[9],
            c[10],
            c[11],
            c[12],
            c[13],
            c[14],
            c[15],
            c[16],
            c[17],
            c[18],
            c[19],
            &self.level,
            &self.pan,
            &self.mute,
            &self.solo,
            &self.choke_group,
            &self.output,
            &self.midi_channel,
            &r[0].source,
            &r[0].target,
            &r[0].amount,
            &r[1].source,
            &r[1].target,
            &r[1].amount,
            &r[2].source,
            &r[2].target,
            &r[2].amount,
            &r[3].source,
            &r[3].target,
            &r[3].amount,
        ]
    }

    #[must_use]
    pub fn model_id(&self) -> ModelId {
        ModelId(self.model.value().clamp(0, i32::from(MODEL_ID_MAX)) as u8)
    }
}

#[derive(Params)]
pub struct MxmModelDrumsParams {
    #[nested(array, group = "Slot")]
    pub slots: [SlotParams; SLOT_COUNT],
    #[id = "master"]
    pub master: FloatParam,
    #[id = "lfo1_rate"]
    pub lfo1_rate: FloatParam,
    #[id = "lfo1_shape"]
    pub lfo1_shape: EnumParam<LfoShapeChoice>,
    #[id = "lfo1_sync"]
    pub lfo1_sync: BoolParam,
    #[id = "lfo2_rate"]
    pub lfo2_rate: FloatParam,
    #[id = "lfo2_shape"]
    pub lfo2_shape: EnumParam<LfoShapeChoice>,
    #[id = "lfo2_sync"]
    pub lfo2_sync: BoolParam,
    #[id = "lfo3_rate"]
    pub lfo3_rate: FloatParam,
    #[id = "lfo3_shape"]
    pub lfo3_shape: EnumParam<LfoShapeChoice>,
    #[id = "lfo3_sync"]
    pub lfo3_sync: BoolParam,
    /// Resample (the owner, 2026-10-26, as the drum machine's): each slot plays a recording of
    /// itself instead of its model. An **instance setting** (`preset.rs`'s `is_instance_setting`):
    /// host and project state remember it, no kit engages it.
    #[id = "resample"]
    pub resample: BoolParam,
    #[persist = "preset"]
    pub preset: RwLock<mxm_preset::PresetIdentity>,
    /// The names typed over the slots' made-up ones, one a slot, empty where none is
    /// (`crate::slot_names`). The song's, never a kit's: an instance's state.
    #[persist = "slot-names"]
    pub slot_names: RwLock<Vec<String>>,
    /// Raised by every write of `slot_names`; the editor lowers it and tells the host
    /// (`slot_names::announce`). Not saved.
    pub names_written: AtomicBool,
}

impl Default for MxmModelDrumsParams {
    fn default() -> Self {
        Self {
            slots: std::array::from_fn(SlotParams::new),
            master: gain("Master", 0.0),
            lfo1_rate: lfo_rate("LFO 1 rate", 0.7),
            lfo1_shape: EnumParam::new("LFO 1 shape", LfoShapeChoice::Sine),
            lfo1_sync: BoolParam::new("LFO 1 sync", false),
            lfo2_rate: lfo_rate("LFO 2 rate", 1.3),
            lfo2_shape: EnumParam::new("LFO 2 shape", LfoShapeChoice::Triangle),
            lfo2_sync: BoolParam::new("LFO 2 sync", false),
            lfo3_rate: lfo_rate("LFO 3 rate", 4.0),
            lfo3_shape: EnumParam::new("LFO 3 shape", LfoShapeChoice::Sine),
            lfo3_sync: BoolParam::new("LFO 3 sync", false),
            resample: BoolParam::new("Resample", false),
            preset: RwLock::new(mxm_preset::PresetIdentity::default()),
            slot_names: RwLock::new(crate::slot_names::empty()),
            names_written: AtomicBool::new(false),
        }
    }
}

fn lfo_rate_range() -> FloatRange {
    FloatRange::Skewed {
        min: 0.05,
        max: 20.0,
        factor: FloatRange::skew_factor(-1.4),
    }
}

fn lfo_rate(name: &str, default: f32) -> FloatParam {
    let free_parser = formatters::s2v_f32_hz_then_khz();
    FloatParam::new(name, default, lfo_rate_range())
        .with_smoother(SmoothingStyle::Logarithmic(15.0))
        .with_unit(" Hz")
        .with_value_to_string(formatters::v2s_f32_rounded(2))
        .with_string_to_value(Arc::new(move |text| {
            // A typed division selects the position that picks it on the LFO ladder.
            match mxm_tempo::Division::parse(text).filter(|d| LFO_SYNC.span.contains(*d)) {
                Some(division) => Some(lfo_rate_range().unnormalize(LFO_SYNC.position(division))),
                None => free_parser(text),
            }
        }))
}

/// A general control: bipolar, zero the model's reference, shown as a percentage to the host (the
/// panel reads it in the model's own units).
fn control(name: &str) -> FloatParam {
    FloatParam::new(
        name,
        0.0,
        FloatRange::Linear {
            min: -1.0,
            max: 1.0,
        },
    )
    .with_smoother(SmoothingStyle::Linear(15.0))
    .with_value_to_string(mxm_params::text::whole_percentage())
    .with_string_to_value(formatters::s2v_f32_percentage())
}

fn model_param(default: u8) -> IntParam {
    IntParam::new(
        "Model",
        i32::from(default),
        IntRange::Linear {
            min: 0,
            max: i32::from(MODEL_ID_MAX),
        },
    )
    .with_value_to_string(Arc::new(|plain| {
        let id = ModelId(plain.clamp(0, i32::from(MODEL_ID_MAX)) as u8);
        available(id).map_or_else(
            || {
                if id == ModelId::OFF {
                    "Off".to_owned()
                } else {
                    format!("Unavailable {}", id.0)
                }
            },
            |spec| spec.label.to_owned(),
        )
    }))
    .with_string_to_value(Arc::new(|text| {
        let text = text.trim();
        if let Some(spec) = AVAILABLE_MODELS
            .iter()
            .find(|spec| spec.label.eq_ignore_ascii_case(text))
        {
            return Some(i32::from(spec.id.0));
        }
        if text.eq_ignore_ascii_case("Off") {
            return Some(0);
        }
        text.strip_prefix("Unavailable ")
            .unwrap_or(text)
            .parse::<u8>()
            .ok()
            .map(i32::from)
    }))
}

/// A route's target: Off, Control 1…20, Level, Pan.
fn target_param(r: usize) -> IntParam {
    IntParam::new(
        format!("Route {r} target"),
        0,
        IntRange::Linear {
            min: 0,
            max: RouteTarget::COUNT as i32 - 1,
        },
    )
    .with_value_to_string(Arc::new(|value| {
        match RouteTarget::from_index(value.max(0) as usize) {
            RouteTarget::Off => "Off".to_owned(),
            RouteTarget::Control(k) => format!("Control {k}"),
            RouteTarget::Level => "Level".to_owned(),
            RouteTarget::Pan => "Pan".to_owned(),
        }
    }))
    .with_string_to_value(Arc::new(|text| {
        let text = text.trim();
        if text.eq_ignore_ascii_case("off") {
            Some(0)
        } else if text.eq_ignore_ascii_case("level") {
            Some(CONTROLS as i32 + 1)
        } else if text.eq_ignore_ascii_case("pan") {
            Some(CONTROLS as i32 + 2)
        } else {
            text.strip_prefix("Control ")
                .unwrap_or(text)
                .trim()
                .parse::<i32>()
                .ok()
                .filter(|k| (1..=CONTROLS as i32).contains(k))
        }
    }))
}

fn pan_param() -> FloatParam {
    FloatParam::new(
        "Pan",
        0.0,
        FloatRange::Linear {
            min: -1.0,
            max: 1.0,
        },
    )
    .with_smoother(SmoothingStyle::Linear(15.0))
    .with_value_to_string(Arc::new(|value| {
        if value.abs() < 0.005 {
            "Centre".to_owned()
        } else if value < 0.0 {
            format!("L {:.0}%", -100.0 * value)
        } else {
            format!("R {:.0}%", 100.0 * value)
        }
    }))
    .with_string_to_value(Arc::new(|text| {
        let text = text.trim().to_ascii_lowercase();
        if text == "centre" || text == "center" || text == "c" {
            return Some(0.0);
        }
        let (number, sign) = if let Some(number) = text.strip_prefix('l') {
            (number, -1.0)
        } else if let Some(number) = text.strip_prefix('r') {
            (number, 1.0)
        } else {
            (text.as_str(), 1.0)
        };
        number
            .trim()
            .trim_end_matches('%')
            .trim()
            .parse::<f32>()
            .ok()
            .map(|value| sign * value / 100.0)
    }))
}

fn output_param() -> IntParam {
    IntParam::new("Output", 0, IntRange::Linear { min: 0, max: 16 })
        .with_value_to_string(Arc::new(|value| {
            if value == 0 {
                "L+R".to_owned()
            } else {
                value.to_string()
            }
        }))
        .with_string_to_value(Arc::new(|text| {
            let text = text.trim();
            if text.eq_ignore_ascii_case("L+R") || text.eq_ignore_ascii_case("main") {
                Some(0)
            } else {
                text.strip_prefix("Output ")
                    .or_else(|| text.strip_prefix("Out "))
                    .or_else(|| text.strip_prefix("Slot "))
                    .unwrap_or(text)
                    .parse::<i32>()
                    .ok()
            }
        }))
}

fn choke_group_param(default: u8) -> IntParam {
    IntParam::new(
        "Choke group",
        i32::from(default),
        IntRange::Linear { min: 0, max: 16 },
    )
    .with_value_to_string(Arc::new(|value| {
        if value == 0 {
            "Off".to_owned()
        } else {
            value.to_string()
        }
    }))
    .with_string_to_value(Arc::new(|text| {
        let text = text.trim();
        if text.eq_ignore_ascii_case("off") || text.eq_ignore_ascii_case("none") {
            Some(0)
        } else {
            text.strip_prefix("Group ")
                .or_else(|| text.strip_prefix("Choke "))
                .unwrap_or(text)
                .parse::<i32>()
                .ok()
        }
    }))
}

fn midi_channel_param() -> IntParam {
    IntParam::new("MIDI channel", 0, IntRange::Linear { min: 0, max: 16 })
        .with_value_to_string(Arc::new(|value| {
            if value == 0 {
                "Kit".to_owned()
            } else {
                format!("Ch {value}")
            }
        }))
        .with_string_to_value(Arc::new(|text| {
            let text = text.trim();
            if text.eq_ignore_ascii_case("Kit") {
                Some(0)
            } else {
                text.strip_prefix("Ch ").unwrap_or(text).parse::<i32>().ok()
            }
        }))
}

fn gain(name: &str, default_db: f32) -> FloatParam {
    FloatParam::new(
        name,
        util::db_to_gain(default_db),
        FloatRange::Skewed {
            min: util::db_to_gain(-60.0),
            max: util::db_to_gain(6.0),
            factor: FloatRange::gain_skew_factor(-60.0, 6.0),
        },
    )
    .with_smoother(SmoothingStyle::Logarithmic(15.0))
    .with_unit(" dB")
    .with_value_to_string(formatters::v2s_f32_gain_to_db(1))
    .with_string_to_value(formatters::s2v_f32_gain_to_db())
}

/// Parameters a slot holds: the model, twenty controls, seven slot settings, four routes of three.
pub const SLOT_PARAMETERS: usize = 1 + CONTROLS + 7 + 3 * ROUTES;

/// Every slot's permanent IDs, in declaration order: what presets write and the tests hold. Made once
/// and kept for the process, because presets take `&'static str`.
static SLOT_IDS: LazyLock<Vec<[&'static str; SLOT_PARAMETERS]>> = LazyLock::new(|| {
    (1..=SLOT_COUNT)
        .map(|n| {
            let mut ids = vec![format!("model_{n}")];
            ids.extend((1..=CONTROLS).map(|k| format!("c{k:02}_{n}")));
            for suffix in [
                "level",
                "pan",
                "mute",
                "solo",
                "choke_group",
                "output",
                "midi_channel",
            ] {
                ids.push(format!("{suffix}_{n}"));
            }
            for r in 1..=ROUTES {
                for field in ["source", "target", "amount"] {
                    ids.push(format!("route{r}_{field}_{n}"));
                }
            }
            let ids: Vec<&'static str> = ids
                .into_iter()
                .map(|id| &*Box::leak(id.into_boxed_str()))
                .collect();
            ids.try_into().expect("a slot's parameter count")
        })
        .collect()
});

/// Where each of a slot's parameters sits in [`slot_ids`] and [`SlotParams::parameters`].
pub mod at {
    pub const MODEL: usize = 0;
    pub const LEVEL: usize = 21;
    pub const PAN: usize = 22;
    pub const MUTE: usize = 23;
    pub const SOLO: usize = 24;
    pub const CHOKE_GROUP: usize = 25;
    pub const OUTPUT: usize = 26;
    pub const MIDI_CHANNEL: usize = 27;

    /// Control `k`, 1…20.
    #[must_use]
    pub const fn control(k: usize) -> usize {
        k
    }

    /// Route `r`'s (0-based) source, target and amount.
    #[must_use]
    pub const fn source(r: usize) -> usize {
        28 + 3 * r
    }

    #[must_use]
    pub const fn target(r: usize) -> usize {
        29 + 3 * r
    }

    #[must_use]
    pub const fn amount(r: usize) -> usize {
        30 + 3 * r
    }
}

/// Slot `slot`'s (0-based) permanent IDs, in declaration order.
#[must_use]
pub fn slot_ids(slot: usize) -> &'static [&'static str; SLOT_PARAMETERS] {
    &SLOT_IDS[slot]
}

/// The kit-wide IDs, in declaration order.
pub const GLOBAL_IDS: [&str; 11] = [
    "master",
    "lfo1_rate",
    "lfo1_shape",
    "lfo1_sync",
    "lfo2_rate",
    "lfo2_shape",
    "lfo2_sync",
    "lfo3_rate",
    "lfo3_shape",
    "lfo3_sync",
    "resample",
];

#[cfg(test)]
mod tests {
    use super::*;
    use nice_plug::params::Param;

    /// The rule each model's kind was written by, so a new model can't ship with one its label
    /// contradicts: a sidestick or rim click is a rim; otherwise the drum its label names, a hi-hat
    /// closed (or the foot's chick) or not.
    #[test]
    fn each_model_is_the_kind_its_label_names() {
        for spec in AVAILABLE_MODELS {
            let label = spec.label.to_lowercase();
            let has = |word: &str| label.contains(word);
            let kind = if has("rim click") || has("sidestick") {
                Kind::Rim
            } else if has("kick") {
                Kind::Kick
            } else if has("snare") {
                Kind::Snare
            } else if has("tom") {
                Kind::Tom
            } else if has("hi-hat") {
                if has("closed") || has("foot chick") {
                    Kind::ClosedHat
                } else {
                    Kind::OpenHat
                }
            } else if has("crash") {
                Kind::Crash
            } else if has("ride") {
                Kind::Ride
            } else if has("china") || has("stack") {
                Kind::Cymbal
            } else {
                panic!("{} names no drum this rule knows", spec.label)
            };
            assert_eq!(spec.kind, kind, "{}", spec.label);
        }
    }

    /// **Every parameter's text survives the host's round trip**, with the unit on, across the
    /// collection's grids and switch points (`mxm_plugin_test::text_checks`).
    #[test]
    fn every_parameter_text_survives_the_hosts_round_trip() {
        mxm_plugin_test::text_checks::every_text_round_trips(&MxmModelDrumsParams::default(), &[]);
    }

    /// The brief's IDs, every one, unique, with Resample's: 40 a slot and eleven kit-wide, 651 in
    /// all.
    #[test]
    fn the_ids_are_the_briefs_complete_unique_and_651() {
        let params = MxmModelDrumsParams::default();
        let ids: Vec<String> = params
            .param_map()
            .into_iter()
            .map(|(id, _, _)| id)
            .collect();
        assert_eq!(ids.len(), 651);
        let mut want: Vec<&str> = (0..SLOT_COUNT).flat_map(|s| *slot_ids(s)).collect();
        want.extend(GLOBAL_IDS);
        assert_eq!(want.len(), 651);
        for id in want {
            assert!(ids.iter().any(|i| i == id), "missing {id}");
        }
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(
                ids.iter().position(|other| other == id),
                Some(index),
                "duplicate {id}"
            );
        }
    }

    /// Init: the kit, a model a slot at zero at its level, routes Off, the hi-hats choking each
    /// other, nothing muted or reassigned.
    #[test]
    fn init_is_the_kit_at_its_reference() {
        let params = MxmModelDrumsParams::default();
        for (i, slot) in params.slots.iter().enumerate() {
            assert_eq!(slot.model_id(), INIT_KIT[i]);
            assert!(available(INIT_KIT[i]).is_some(), "slot {}", i + 1);
            assert_eq!(
                slot.level.default_plain_value(),
                util::db_to_gain(INIT_DB[i])
            );
            for c in slot.controls.all() {
                assert_eq!(c.default_plain_value(), 0.0);
            }
            for route in slot.routes.all() {
                assert_eq!(route.source.value(), SourceChoice::Off);
                assert_eq!(route.target.value(), 0);
                assert_eq!(route.amount.default_plain_value(), 0.0);
            }
            assert!(!slot.mute.value() && !slot.solo.value());
            assert_eq!(slot.choke_group.value(), i32::from(INIT_CHOKE[i]));
            assert_eq!(slot.output.value(), 0);
            assert_eq!(slot.midi_channel.value(), 0);
        }
    }

    #[test]
    fn the_positions_name_their_parameters() {
        let ids = slot_ids(4);
        assert_eq!(ids[at::MODEL], "model_5");
        assert_eq!(ids[at::control(1)], "c01_5");
        assert_eq!(ids[at::control(20)], "c20_5");
        assert_eq!(ids[at::LEVEL], "level_5");
        assert_eq!(ids[at::PAN], "pan_5");
        assert_eq!(ids[at::MUTE], "mute_5");
        assert_eq!(ids[at::SOLO], "solo_5");
        assert_eq!(ids[at::CHOKE_GROUP], "choke_group_5");
        assert_eq!(ids[at::OUTPUT], "output_5");
        assert_eq!(ids[at::MIDI_CHANNEL], "midi_channel_5");
        assert_eq!(ids[at::source(3)], "route4_source_5");
        assert_eq!(ids[at::target(3)], "route4_target_5");
        assert_eq!(ids[at::amount(3)], "route4_amount_5");
    }

    #[test]
    fn model_and_target_text_round_trip() {
        let param = model_param(1);
        for id in [0, 1, 2, 3, 255] {
            let text = param.normalized_value_to_string(param.preview_normalized(id), true);
            let parsed = param
                .string_to_normalized_value(&text)
                .unwrap_or_else(|| panic!("could not parse {text:?}"));
            assert_eq!(param.preview_plain(parsed), id, "{text}");
        }
        let target = target_param(1);
        for index in 0..RouteTarget::COUNT as i32 {
            let text = target.normalized_value_to_string(target.preview_normalized(index), true);
            let parsed = target
                .string_to_normalized_value(&text)
                .unwrap_or_else(|| panic!("could not parse {text:?}"));
            assert_eq!(target.preview_plain(parsed), index, "{text}");
        }
    }
}
