//! The sixteen-slot engine (`plans/plan-mxm-model-drums-plugin-v1.md` §4 step 2), after
//! `mxm-drum-machine-dsp`'s: slots struck by trigger groups, choke groups and a bounded fade for every
//! ring a hit cuts, three kit LFOs and four routes a slot, and every slot's output through the shared
//! destination router.
//!
//! **A slot's sound is set at its strike.** A hit reads the slot's twenty general controls, adds its
//! routes to them (an LFO as it stands at that sample, the hit's own velocity and random draw) and
//! the keyboard's pitch, and strikes the model with the result; Level and Pan follow their routes at
//! every sample. A bend or a note's tuning that arrives while a drum rings reaches the next hit. The kick's
//! controls are the whole patch under them, worked out once a hit, not a filter a sample.
//!
//! **A model restarts or rings on** ([`Model::rings_on`]). The Ringing kick, the Snare and the
//! Damped kick restart: two voices a slot, and a retrigger restarts the drum while the ring it cuts
//! fades over `RETIRE_SECONDS` in the other voice, the choke's de-click (the owner, revision 2: "ok");
//! a third hit inside that fade takes the fading voice at once. The kit's drums and cymbals ring on
//! (the owner, 2026-10-16: "The quiet hit would come on top of the loud one"): a hit quieter than
//! the ring is added to it, each in a voice of its own; **once a newer ring, past its first 0.1 s,
//! is 3 dB louder than all the older ones together, they fade** over the same 5 ms ("at some point
//! in the tail, a new sound will be louder. When that happens all sounds should just change to the
//! new sound"; "a quick and dirty way to calculate the current loudness of all combined hits"):
//! each voice's loudness the mean square of what it plays over 50 ms, theirs together the sum.
//! Twelve voices a slot; a slot whose voices all ring lets its quietest go. The hits do not
//! interact. **A choke is its own build, or a grab** ([`Grab`]): the crashes' chokes are built from
//! their own takes (the owner, 2026-10-16: the grab's "soft and generic washy"), the china's is its
//! cymbal's own patch, each voice falling from the moment the hand lands, measured from its chokes.
//! **A choke group closes a hi-hat** ([`Close`]): a hat ringing open (open, half open, its foot
//! splash, brushed open) falls from the cut as the closed hat damps its own (the owner, 2026-10-17:
//! "the choke on the open hihat is very sudden"); any other ring a group cuts ends through the
//! de-click.
//!
//! **A silent slot costs nothing but a check.** It is not rendered, routed or metered, and the
//! kit LFOs' values are worked out only when a sounding slot's Level or Pan, or a hit, reads them;
//! their phases move every sample (idle, 1.0 % of a core before, measured by
//! `examples/model_drums_engine_cost.rs`).
//!
//! **A model is built when a slot asks for it** (`plans/plan-synth-snare.md` §5). A [`ModelLibrary`]
//! builds each model once, its tables then shared by every slot that plays it, and lets go of one
//! no slot plays. A slot holds its model's voices, and the old model's while they fade. Offline
//! the engine holds the library and builds where a slot first asks; a realtime host takes it
//! ([`Engine::take_library`]), and the engine then asks for what it lacks ([`Engine::wanting`]),
//! installs what it is handed ([`Engine::install`]) and gives back what it no longer needs
//! ([`Engine::spare`]): nothing is built, allocated or freed in `process_routed` or
//! `trigger_group`. Until a slot's new model arrives, it plays the one it has.

use crate::SLOT_COUNT;
use crate::model::CONTROLS;
use crate::synth_kick::{Controls, SynthKick, SynthKickSpec};
use crate::{damped_kick, kit, ringing_kick, twf_snare};
pub use mxm_drum_engine::{CHOKE_GROUP_MAX, LfoShape, ModulationPatch, OutputFrame, TriggerGroup};
use mxm_drum_engine::{LFO_SEEDS, Lfo, OUTPUT_TRANSFER_SECONDS, RANDOM_SEED, hash_bipolar};
use mxm_dsp::guard::finite_or;
use mxm_modulation::standard;
use mxm_part_routing::{Destination, DestinationRouter};
use mxm_rng::Xorshift64;

/// Route slots a drum holds (the brief: `route1`…`route4`).
pub const ROUTES: usize = 4;
/// **Chosen**, `mxm-drum-machine`'s: the fade that ends a ring a retrigger, a choke or a model change
/// cuts. Short enough to feel immediate, long enough to bury the step.
const RETIRE_SECONDS: f32 = 0.005;
/// A slot's voices of a model that restarts: the one that plays and the one whose cut ring fades.
const RESTART_VOICES: usize = 2;
/// A slot's voices of a model that rings on: eight loud hits too close for one to take over and a
/// few soft ones on them, with room for the next (a host-test probe, 2026-10-16: at eight voices
/// the soft hits pushed loud rings out, 0.3–1.6 dB). A kit voice ringing costs about 2 % of a core
/// (`examples/model_drums_engine_cost.rs`), a silent one nothing.
pub const RING_VOICES: usize = 12;
/// The time a voice's loudness is averaged over, its output's mean square: whether a newer ring has
/// overtaken the older ones together, and which a full slot lets go. Power, not peak: a soft hit's
/// stick spikes above a loud ring's peaks while it sounds far quieter, and read by peak it cut the
/// ring (the owner, 2026-10-16: "If I press 8+ loud notes and the a few soft ones, the loud stops
/// ringing out").
const LOUDNESS_SECONDS: f32 = 0.05;
/// How long a new ring sounds before it may take over: its attack is louder than the ring it
/// settles into, and a soft hit's attack over a loud ring's tail, compared, cut a tail that would
/// have outlasted it (a host-test probe, 2026-10-16). A louder hit's takeover waits as long,
/// masked by it.
const TAKEOVER_HOLD_SECONDS: f32 = 0.1;
/// How much louder than the older rings together a new one must be to take over, in power: 3 dB.
/// Summing rings is never wrong, cutting one is heard, so a close call keeps them.
const TAKEOVER_MARGIN: f32 = 2.0;

/// How far under its recorded strength a sound recorded at one (`Model::struck_at`) plays at the
/// softest hit, dB: the built chokes' softest layer, their takes 16 dB down (2026-10-16).
const STRUCK_RANGE_DB: f32 = 16.0;

/// A grabbed ring's gain where its voice stops: −100 dB.
const GRAB_SILENT: f32 = 1e-5;

/// Where a grab parts the lows from the highs, Hz: the fits' one-pole split (2026-10-16).
const GRAB_CROSS_HZ: f32 = 500.0;

/// A [`Grab`] at a sample rate: after how many samples, the split's coefficient, and each band's
/// fall a sample.
#[derive(Debug, Clone, Copy)]
struct GrabPace {
    after: u32,
    cross: f32,
    lows: FallPace,
    highs: FallPace,
}

/// A [`Fall`] a sample: the gain's fall to the knee's gain, and after it.
#[derive(Debug, Clone, Copy)]
struct FallPace {
    fast: f32,
    knee: f32,
    slow: f32,
}

impl FallPace {
    fn new(fall: Fall, rate: f32) -> Self {
        let per = |db_per_s: f32| 10f32.powf(-db_per_s / (20.0 * rate));
        Self {
            fast: per(fall.db_per_s),
            knee: 10f32.powf(-fall.knee_db / 20.0),
            slow: per(fall.then_db_per_s),
        }
    }

    /// `held` a sample on.
    fn step(self, held: f32) -> f32 {
        held * if held > self.knee {
            self.fast
        } else {
            self.slow
        }
    }
}

/// `model`'s grab at `rate`.
fn grab_at(model: ModelId, rate: f64) -> Option<GrabPace> {
    let grab = MODELS[model.index()?].grab?;
    let rate = rate as f32;
    Some(GrabPace {
        after: (grab.after_s * rate).round() as u32,
        cross: cross_at(rate),
        lows: FallPace::new(grab.lows, rate),
        highs: FallPace::new(grab.highs, rate),
    })
}

/// `model`'s close at `rate`: a grab from the cut on.
fn close_at(model: ModelId, rate: f64) -> Option<GrabPace> {
    let close = MODELS[model.index()?].close?;
    let rate = rate as f32;
    Some(GrabPace {
        after: 0,
        cross: cross_at(rate),
        lows: FallPace::new(close.lows, rate),
        highs: FallPace::new(close.highs, rate),
    })
}

/// The split's one-pole coefficient at `rate`.
fn cross_at(rate: f32) -> f32 {
    1.0 - (-std::f32::consts::TAU * GRAB_CROSS_HZ / rate).exp()
}

/// A slot's voices' pace a sample: the retire fade's step, the loudness average's step, and how
/// many samples a new ring sounds before it may take over.
#[derive(Debug, Clone, Copy)]
struct Pace {
    retire_step: f32,
    loudness_step: f32,
    hold: u32,
}
/// A slot's model: the catalogue's stepped id (the brief, Appendix A), append-only. An id without a
/// model in this build — reserved or unassigned — is silence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ModelId(pub u8);

impl ModelId {
    pub const OFF: Self = Self(0);
    pub const RINGING_KICK: Self = Self(1);
    /// Reserved: the physical kick, available when its controls are mapped.
    pub const MEMBRANE_KICK: Self = Self(2);
    /// Reserved: the physical snare, available when its controls are mapped.
    pub const MEMBRANE_SNARE: Self = Self(3);
    pub const TWF_SNARE: Self = Self(4);
    pub const DAMPED_KICK: Self = Self(5);
    /// A kit's drums and cymbals (`kit`), in the order they rendered.
    pub const KICK_24_OPEN: Self = Self(6);
    pub const SNARE_14_A: Self = Self(7);
    pub const SNARE_14_B: Self = Self(8);
    pub const TOM_14: Self = Self(9);
    pub const TOM_15: Self = Self(10);
    pub const TOM_18: Self = Self(11);
    pub const TOM_22: Self = Self(12);
    pub const HIHAT_CLOSED: Self = Self(13);
    pub const HIHAT_OPEN: Self = Self(14);
    pub const CRASH_17: Self = Self(15);
    pub const CRASH_17_SIZZLE: Self = Self(16);
    pub const RIDE_22: Self = Self(17);
    pub const RIDE_22_BELL: Self = Self(18);
    pub const RIDE_19_SIZZLE: Self = Self(19);
    pub const CHINA_18: Self = Self(20);
    pub const STACK: Self = Self(21);
    /// The kit's cymbals struck and grabbed: the crashes' each built from its own chokes, the
    /// china's its cymbal's patch under a hand ([`Grab`]).
    pub const CRASH_17_CHOKE: Self = Self(22);
    pub const CRASH_17_SIZZLE_CHOKE: Self = Self(23);
    pub const CHINA_18_CHOKE: Self = Self(24);
    /// The kit's articulations, each its own approved patch.
    pub const SNARE_14_SIDESTICK: Self = Self(25);
    pub const TOM_14_MALLET: Self = Self(26);
    pub const TOM_14_RIM_CLICK: Self = Self(27);
    pub const TOM_14_BRUSH: Self = Self(28);
    pub const SNARE_14_RIMSHOT: Self = Self(29);
    pub const SNARE_14_RIM_CLICK: Self = Self(30);
    pub const HIHAT_HALF_OPEN: Self = Self(31);
    pub const TOM_15_RIM_CLICK: Self = Self(32);
    pub const TOM_22_RIM_CLICK: Self = Self(33);
    pub const RIDE_22_EDGE: Self = Self(34);
    pub const CHINA_18_MALLET: Self = Self(35);
    pub const CHINA_18_BRUSH: Self = Self(36);
    pub const HIHAT_FOOT_CHICK: Self = Self(37);
    pub const HIHAT_FOOT_SPLASH: Self = Self(38);
    pub const RIDE_19_SIZZLE_EDGE: Self = Self(39);
    pub const SNARE_14_MALLET: Self = Self(40);
    pub const TOM_15_MALLET: Self = Self(41);
    pub const TOM_18_MALLET: Self = Self(42);
    pub const CRASH_17_MALLET: Self = Self(43);
    pub const RIDE_22_MALLET: Self = Self(44);
    pub const RIDE_22_BRUSH: Self = Self(45);
    pub const RIDE_19_SIZZLE_BRUSH: Self = Self(46);
    pub const HIHAT_CLOSED_BRUSH: Self = Self(47);
    pub const HIHAT_OPEN_BRUSH: Self = Self(48);
    pub const TOM_22_MALLET: Self = Self(49);
    pub const CRASH_17_SIZZLE_MALLET: Self = Self(50);
    pub const RIDE_19_SIZZLE_MALLET: Self = Self(51);
    pub const SNARE_14_BRUSH: Self = Self(52);
    pub const TOM_22_BRUSH: Self = Self(53);
    pub const CRASH_17_BRUSH: Self = Self(54);
    pub const CRASH_17_SIZZLE_BRUSH: Self = Self(55);
    pub const SNARE_14_EDGE: Self = Self(56);
    pub const TOM_18_BRUSH: Self = Self(57);
    pub const HIHAT_QUARTER_OPEN: Self = Self(58);
    pub const TOM_18_RIM_CLICK: Self = Self(59);
    pub const TOM_15_BRUSH: Self = Self(60);

    /// Whether this build plays the model.
    #[must_use]
    pub const fn is_available(self) -> bool {
        self.index().is_some()
    }

    /// The model's place in `MODELS`, if this build plays it.
    #[must_use]
    pub const fn index(self) -> Option<usize> {
        let mut i = 0;
        while i < MODELS.len() {
            if MODELS[i].id.0 == self.0 {
                return Some(i);
            }
            i += 1;
        }
        None
    }
}

/// A model this build plays: its id, its reference, and how a slot's general controls play it.
#[derive(Clone, Copy)]
pub struct Model {
    pub id: ModelId,
    pub reference: fn() -> SynthKickSpec,
    /// The general controls as the voice's `Controls`, and the velocity morph's reach.
    pub controls: fn(&[f32; CONTROLS]) -> (Controls, f64),
    /// A new hit rings on top of the ring (`RING_VOICES` a slot) rather than restarting the drum.
    pub rings_on: bool,
    /// A hand that grabs the ring, a choke; `None` lets it ring out.
    pub grab: Option<Grab>,
    /// A sound recorded at one strength: every hit plays the voice struck at this velocity, its own
    /// velocity setting only its level, `STRUCK_RANGE_DB` down at the softest. `None` plays each hit
    /// at its velocity.
    pub struck_at: Option<f32>,
    /// How its ring falls when its choke group cuts it ([`Close`]); `None` ends it through the
    /// de-click, over `RETIRE_SECONDS`.
    pub close: Option<Close>,
    /// The controls its panel shows that change nothing it plays, by number: the panel hides
    /// them. **Measured**: each moved alone renders sample for sample as the model at zero
    /// (`tests/engine.rs`, `a_model_ignores_exactly_the_controls_it_lists`).
    pub ignores: &'static [usize],
}

/// A hand on a struck cymbal: `after_s` past the hit the ring under `GRAB_CROSS_HZ` and the ring over
/// it each fall ([`Fall`]), the hand taking the lows harder, until the voice is silent. Fitted to
/// Big Rusty's china chokes (2026-10-16): each the cymbal's own hit, then the grab; the free cymbal
/// through the engine under the grab misses the takes' level by 1–3 dB in each band over their first
/// 1.2 s, and the slow falls are ring, 10 dB and more over the recordings' floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grab {
    pub after_s: f32,
    pub lows: Fall,
    pub highs: Fall,
}

/// A ring its choke group cuts as a hi-hat's pedal closes it: from the cut, the ring under
/// `GRAB_CROSS_HZ` and the ring over it each fall ([`Fall`]) until the voice is silent. The open
/// hi-hat's is the closed hat's own damping, fitted to Big Rusty's closed takes from 12 dB under
/// their peak, past the stick's attack (2026-10-17): 5–14 ms rms in time to 36 dB further down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Close {
    pub lows: Fall,
    pub highs: Fall,
}

/// A hi-hat's pedal closing it: the closed hat's own damping ([`Close`]), for every hat that rings
/// open.
const HIHAT_PEDAL: Close = Close {
    lows: Fall {
        db_per_s: 120.0,
        knee_db: 28.0,
        then_db_per_s: 25.0,
    },
    highs: Fall {
        db_per_s: 125.0,
        knee_db: 22.0,
        then_db_per_s: 45.0,
    },
};

/// One band's fall under a hand: `db_per_s` to `knee_db` below itself, then `then_db_per_s`, the
/// faint ring left under the hand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fall {
    pub db_per_s: f32,
    pub knee_db: f32,
    pub then_db_per_s: f32,
}

/// The models this build plays, in ID order (the brief, Appendix A).
pub const MODELS: [Model; 58] = [
    Model {
        id: ModelId::RINGING_KICK,
        reference: ringing_kick::reference,
        controls: ringing_kick::controls,
        rings_on: false,
        grab: None,
        struck_at: None,
        ignores: &[],
        close: None,
    },
    Model {
        id: ModelId::TWF_SNARE,
        reference: twf_snare::reference,
        controls: twf_snare::controls,
        rings_on: false,
        grab: None,
        struck_at: None,
        ignores: &[],
        close: None,
    },
    Model {
        id: ModelId::DAMPED_KICK,
        reference: damped_kick::reference,
        controls: damped_kick::controls,
        rings_on: false,
        grab: None,
        struck_at: None,
        ignores: &[],
        close: None,
    },
    Model {
        id: ModelId::KICK_24_OPEN,
        reference: kit::kick_24_open::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::SNARE_14_A,
        reference: kit::snare_14_a::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::SNARE_14_B,
        reference: kit::snare_14_b::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::TOM_14,
        reference: kit::tom_14::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::TOM_15,
        reference: kit::tom_15::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::TOM_18,
        reference: kit::tom_18::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::TOM_22,
        reference: kit::tom_22::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::HIHAT_CLOSED,
        reference: kit::hihat_closed::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::HIHAT_OPEN,
        reference: kit::hihat_open::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::NOISE],
        close: Some(HIHAT_PEDAL),
    },
    Model {
        id: ModelId::CRASH_17,
        reference: kit::crash_17::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::CRASH_17_SIZZLE,
        reference: kit::crash_17_sizzle::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::RIDE_22,
        reference: kit::ride_22::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::RIDE_22_BELL,
        reference: kit::ride_22_bell::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::RIDE_19_SIZZLE,
        reference: kit::ride_19_sizzle::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::CHINA_18,
        reference: kit::china_18::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::STACK,
        reference: kit::stack::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::CRASH_17_CHOKE,
        reference: kit::crash_17_choke::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: Some(1.0),
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::CRASH_17_SIZZLE_CHOKE,
        reference: kit::crash_17_sizzle_choke::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: Some(1.0),
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::CHINA_18_CHOKE,
        reference: kit::china_18::reference,
        controls: kit::controls,
        rings_on: true,
        grab: Some(Grab {
            after_s: 0.15,
            lows: Fall {
                db_per_s: 120.0,
                knee_db: 30.0,
                then_db_per_s: 70.0,
            },
            highs: Fall {
                db_per_s: 120.0,
                knee_db: 30.0,
                then_db_per_s: 45.0,
            },
        }),
        struck_at: Some(0.9),
        ignores: &[kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::SNARE_14_SIDESTICK,
        reference: kit::snare_14_sidestick::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::TOM_14_MALLET,
        reference: kit::tom_14_mallet::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::TOM_14_RIM_CLICK,
        reference: kit::tom_14_rim_click::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::TOM_14_BRUSH,
        reference: kit::tom_14_brush::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::SNARE_14_RIMSHOT,
        reference: kit::snare_14_rimshot::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::SNARE_14_RIM_CLICK,
        reference: kit::snare_14_rim_click::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::HIHAT_HALF_OPEN,
        reference: kit::hihat_half_open::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::NOISE],
        close: Some(HIHAT_PEDAL),
    },
    Model {
        id: ModelId::TOM_15_RIM_CLICK,
        reference: kit::tom_15_rim_click::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::TOM_22_RIM_CLICK,
        reference: kit::tom_22_rim_click::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::RIDE_22_EDGE,
        reference: kit::ride_22_edge::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::CHINA_18_MALLET,
        reference: kit::china_18_mallet::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::CHINA_18_BRUSH,
        reference: kit::china_18_brush::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::HIHAT_FOOT_CHICK,
        reference: kit::hihat_foot_chick::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::HIHAT_FOOT_SPLASH,
        reference: kit::hihat_foot_splash::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: Some(HIHAT_PEDAL),
    },
    Model {
        id: ModelId::RIDE_19_SIZZLE_EDGE,
        reference: kit::ride_19_sizzle_edge::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::SNARE_14_MALLET,
        reference: kit::snare_14_mallet::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::TOM_15_MALLET,
        reference: kit::tom_15_mallet::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::TOM_18_MALLET,
        reference: kit::tom_18_mallet::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::CRASH_17_MALLET,
        reference: kit::crash_17_mallet::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::RIDE_22_MALLET,
        reference: kit::ride_22_mallet::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::RIDE_22_BRUSH,
        reference: kit::ride_22_brush::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::RIDE_19_SIZZLE_BRUSH,
        reference: kit::ride_19_sizzle_brush::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::HIHAT_CLOSED_BRUSH,
        reference: kit::hihat_closed_brush::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::HIHAT_OPEN_BRUSH,
        reference: kit::hihat_open_brush::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: Some(HIHAT_PEDAL),
    },
    Model {
        id: ModelId::TOM_22_MALLET,
        reference: kit::tom_22_mallet::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::CRASH_17_SIZZLE_MALLET,
        reference: kit::crash_17_sizzle_mallet::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::RIDE_19_SIZZLE_MALLET,
        reference: kit::ride_19_sizzle_mallet::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::SNARE_14_BRUSH,
        reference: kit::snare_14_brush::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::TOM_22_BRUSH,
        reference: kit::tom_22_brush::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::CRASH_17_BRUSH,
        reference: kit::crash_17_brush::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::CRASH_17_SIZZLE_BRUSH,
        reference: kit::crash_17_sizzle_brush::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::SNARE_14_EDGE,
        reference: kit::snare_14_edge::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::TOM_18_BRUSH,
        reference: kit::tom_18_brush::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::HIHAT_QUARTER_OPEN,
        reference: kit::hihat_quarter_open::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: Some(HIHAT_PEDAL),
    },
    Model {
        id: ModelId::TOM_18_RIM_CLICK,
        reference: kit::tom_18_rim_click::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
    Model {
        id: ModelId::TOM_15_BRUSH,
        reference: kit::tom_15_brush::reference,
        controls: kit::controls,
        rings_on: true,
        grab: None,
        struck_at: None,
        ignores: &[kit::VELOCITY, kit::PITCH_DROP, kit::PITCH_DECAY, kit::NOISE],
        close: None,
    },
];

/// What a route reads, in the brief's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RouteSource {
    #[default]
    Off,
    Lfo1,
    Lfo2,
    Lfo3,
    Wheel,
    Pressure,
    Velocity,
    Random,
}

impl RouteSource {
    /// Every source, in the parameter's order.
    pub const ALL: [Self; 8] = [
        Self::Off,
        Self::Lfo1,
        Self::Lfo2,
        Self::Lfo3,
        Self::Wheel,
        Self::Pressure,
        Self::Velocity,
        Self::Random,
    ];

    /// The source at a parameter's index; out of range is Off.
    #[must_use]
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::Off)
    }
}

/// What a route moves, in the brief's order: Off, Control 1…20, Level, Pan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RouteTarget {
    #[default]
    Off,
    /// One of the slot's general controls, 1…20.
    Control(u8),
    Level,
    Pan,
}

impl RouteTarget {
    /// Targets a route parameter holds: Off, twenty controls, Level and Pan.
    pub const COUNT: usize = CONTROLS + 3;

    /// The target at a parameter's index; out of range is Off.
    #[must_use]
    pub fn from_index(index: usize) -> Self {
        match index {
            1..=CONTROLS => Self::Control(index as u8),
            i if i == CONTROLS + 1 => Self::Level,
            i if i == CONTROLS + 2 => Self::Pan,
            _ => Self::Off,
        }
    }

    /// The target's parameter index, `from_index`'s inverse.
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::Off => 0,
            Self::Control(k) => usize::from(k),
            Self::Level => CONTROLS + 1,
            Self::Pan => CONTROLS + 2,
        }
    }
}

/// One route: a source, a target and an amount. One full route reaches one whole bipolar unit of
/// its target (a control from zero to its end, Pan from centre to a side); on Level it is the
/// collection's amplitude law, silence to double.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Route {
    pub source: RouteSource,
    pub target: RouteTarget,
    pub amount: f32,
}

/// One slot's plain values. Mute and Solo are the shell's, as a Level of zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlotPatch {
    pub model: ModelId,
    /// The general controls, −1…1, zero the model's reference. Read at a strike.
    pub controls: [f32; CONTROLS],
    /// Semitones added to Tune at a strike: the keyboard on a claimed channel, the bend, a note's
    /// own tuning. Read at a strike, as the controls are.
    pub pitch: f32,
    /// Linear gain, 0…4.
    pub level: f32,
    /// −1…1, centre 0.
    pub pan: f32,
    /// 0 none, 1…16.
    pub choke_group: u8,
    pub routes: [Route; ROUTES],
}

impl Default for SlotPatch {
    /// Init's slot: the Ringing kick at its reference, centred, in no choke group, no routes.
    fn default() -> Self {
        Self {
            model: ModelId::RINGING_KICK,
            controls: [0.0; CONTROLS],
            pitch: 0.0,
            level: 1.0,
            pan: 0.0,
            choke_group: 0,
            routes: [Route::default(); ROUTES],
        }
    }
}

/// The sources a route reads, as they stand for one slot.
#[derive(Debug, Clone, Copy)]
struct Sources {
    lfo: [f32; 3],
    wheel: f32,
    pressure: f32,
    velocity: f32,
    random: f32,
}

impl Sources {
    /// Each through the collection's standard, zero at its rest: Velocity at the hardest hit.
    fn read(&self, source: RouteSource) -> f32 {
        match source {
            RouteSource::Off => 0.0,
            RouteSource::Lfo1 => self.lfo[0],
            RouteSource::Lfo2 => self.lfo[1],
            RouteSource::Lfo3 => self.lfo[2],
            RouteSource::Wheel => standard::wheel(finite_or(self.wheel, 0.0)),
            RouteSource::Pressure => standard::pressure(finite_or(self.pressure, 0.0)),
            RouteSource::Velocity => standard::velocity(self.velocity),
            RouteSource::Random => self.random,
        }
    }

    /// The routes' sum on one target.
    fn sum(&self, routes: &[Route; ROUTES], target: RouteTarget) -> f32 {
        routes
            .iter()
            .filter(|r| r.target == target && r.source != RouteSource::Off)
            .map(|r| self.read(r.source) * finite_or(r.amount, 0.0))
            .sum()
    }
}

/// One slot's voices of one model: two of a model that restarts, so the ring a retrigger cuts fades
/// in one while the other plays the hit; `RING_VOICES` of one that rings on; none for a model this
/// build does not play. Built off the audio thread by a [`ModelLibrary`] and handed to the engine
/// whole ([`Engine::install`]).
#[derive(Debug, Clone)]
pub struct SlotVoices {
    model: ModelId,
    voices: Box<[SynthKick]>,
    /// Each voice's gain while its ring is retired, falling by the retire step a sample; `None`
    /// playing.
    retiring: [Option<f32>; RING_VOICES],
    /// Each voice's loudness, its output's mean square over `LOUDNESS_SECONDS`.
    level: [f32; RING_VOICES],
    /// Each voice's hit in the order struck, the latest the highest; and the next.
    struck: [u64; RING_VOICES],
    /// Samples each voice has sounded since its hit.
    age: [u32; RING_VOICES],
    /// The model's grab ([`GrabPace`]) and its close (`Model::close`, a grab from the cut); each
    /// voice's lows as split, its lows' and highs' gains under them, and whether its choke group
    /// has closed it.
    grab: Option<GrabPace>,
    close: Option<GrabPace>,
    split: [f32; RING_VOICES],
    held: [[f32; 2]; RING_VOICES],
    closing: [bool; RING_VOICES],
    /// Each voice's gain for its hit's velocity, where the model is struck at one strength
    /// (`Model::struck_at`); 1 elsewhere.
    gain: [f32; RING_VOICES],
    strikes: u64,
    /// The model rings on (`Model::rings_on`): rings a newer one overtakes fade.
    rings_on: bool,
    /// Whether any voice sounds: set by a strike, kept by every sample, cleared by a reset, so a
    /// silent slot is known without asking its voices, each a voice's worth of memory away.
    sounding: bool,
}

impl SlotVoices {
    /// The model these voices play.
    #[must_use]
    pub fn model(&self) -> ModelId {
        self.model
    }

    fn is_active(&self) -> bool {
        self.sounding
    }

    /// Fades every sounding voice out.
    fn retire(&mut self) {
        for (voice, retiring) in self.voices.iter().zip(&mut self.retiring) {
            if voice.is_active() && retiring.is_none() {
                *retiring = Some(1.0);
            }
        }
    }

    /// Its choke group cuts the ring: each sounding voice falls under the model's close
    /// (`Model::close`), or fades over the de-click where it has none.
    fn close(&mut self) {
        if self.close.is_none() {
            self.retire();
            return;
        }
        for ((voice, retiring), closing) in self
            .voices
            .iter()
            .zip(&self.retiring)
            .zip(&mut self.closing)
        {
            if voice.is_active() && retiring.is_none() {
                *closing = true;
            }
        }
    }

    /// The voices' next sample, each retiring one on its fade.
    fn tick(&mut self, pace: Pace) -> f32 {
        let mut out = 0.0;
        let mut sounding = false;
        for (((((((voice, retiring), level), age), held), split), gain), closing) in self
            .voices
            .iter_mut()
            .zip(&mut self.retiring)
            .zip(&mut self.level)
            .zip(&mut self.age)
            .zip(&mut self.held)
            .zip(&mut self.split)
            .zip(&self.gain)
            .zip(&mut self.closing)
        {
            if !voice.is_active() {
                *retiring = None;
                *level = 0.0;
                *closing = false;
                continue;
            }
            let mut sample = voice.tick() * gain;
            *age = age.saturating_add(1);
            if let Some(cross) = self.grab.or(self.close).map(|pace| pace.cross) {
                *split += cross * (sample - *split);
            }
            // A closed voice falls from its cut, a grabbed one once the hand lands.
            let falls = if *closing {
                self.close
            } else {
                self.grab.filter(|grab| *age > grab.after)
            };
            if let Some(falls) = falls {
                let [lows, highs] = held;
                *lows = falls.lows.step(*lows);
                *highs = falls.highs.step(*highs);
                if lows.max(*highs) < GRAB_SILENT {
                    voice.reset();
                    *retiring = None;
                    *level = 0.0;
                    *closing = false;
                    continue;
                }
                sample = *split * *lows + (sample - *split) * *highs;
            }
            *level += (sample * sample - *level) * pace.loudness_step;
            match retiring {
                None => out += sample,
                Some(gain) => {
                    out += sample * *gain;
                    *gain -= pace.retire_step;
                    if *gain <= 0.0 {
                        voice.reset();
                        *retiring = None;
                    }
                }
            }
            sounding |= voice.is_active();
        }
        self.sounding = sounding;
        if self.rings_on {
            self.retire_overtaken(pace.hold);
        }
        out
    }

    /// Fades the rings struck before one that, past its attack, is now clearly louder than all of
    /// them together: their loudness the sum of their mean squares, quick and dirty, as the owner
    /// asked for.
    fn retire_overtaken(&mut self, hold: u32) {
        let n = self.voices.len();
        let playing = |v: &Self, i: usize| v.voices[i].is_active() && v.retiring[i].is_none();
        for j in 0..n {
            if !playing(self, j) || self.age[j] < hold {
                continue;
            }
            let older = |v: &Self, i: usize| playing(v, i) && v.struck[i] < v.struck[j];
            let together: f32 = (0..n)
                .filter(|&i| older(self, i))
                .map(|i| self.level[i])
                .sum();
            if together > 0.0 && self.level[j] > TAKEOVER_MARGIN * together {
                for i in 0..n {
                    if older(self, i) {
                        self.retiring[i] = Some(1.0);
                    }
                }
            }
        }
    }

    fn reset(&mut self) {
        for voice in self.voices.iter_mut() {
            voice.reset();
        }
        self.retiring = [None; RING_VOICES];
        self.level = [0.0; RING_VOICES];
        self.struck = [0; RING_VOICES];
        self.age = [0; RING_VOICES];
        self.split = [0.0; RING_VOICES];
        self.held = [[1.0; 2]; RING_VOICES];
        self.closing = [false; RING_VOICES];
        self.gain = [1.0; RING_VOICES];
        self.strikes = 0;
        self.sounding = false;
    }

    /// The same voices at another sample rate, silent, their tables shared. Allocates.
    fn at_rate(&self, rate: f64) -> Box<Self> {
        Box::new(Self {
            model: self.model,
            voices: self.voices.iter().map(|v| v.at_rate(rate)).collect(),
            retiring: [None; RING_VOICES],
            level: [0.0; RING_VOICES],
            struck: [0; RING_VOICES],
            age: [0; RING_VOICES],
            grab: grab_at(self.model, rate),
            close: close_at(self.model, rate),
            split: [0.0; RING_VOICES],
            held: [[1.0; 2]; RING_VOICES],
            closing: [false; RING_VOICES],
            gain: [1.0; RING_VOICES],
            strikes: 0,
            rings_on: self.rings_on,
            sounding: false,
        })
    }

    /// The voice a hit that rings on plays in: a silent one; else the retiring one nearest its
    /// end, taken at once; else the quietest.
    fn ring_on(&self) -> usize {
        if let Some(free) = self.voices.iter().position(|v| !v.is_active()) {
            return free;
        }
        let ending = self
            .retiring
            .iter()
            .enumerate()
            .filter_map(|(i, gain)| gain.map(|g| (i, g)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        ending.map_or_else(|| self.quietest(usize::MAX).unwrap_or(0), |(i, _)| i)
    }

    /// A slot whose voices all ring lets its quietest go but `struck`, so the next hit finds a
    /// voice; one already fading is room enough.
    fn make_room(&mut self, struck: usize) {
        let full = self.voices.iter().all(SynthKick::is_active);
        if full && self.retiring.iter().all(Option::is_none) {
            if let Some(i) = self.quietest(struck) {
                self.retiring[i] = Some(1.0);
            }
        }
    }

    /// The quietest voice ringing and not fading, but `except`.
    fn quietest(&self, except: usize) -> Option<usize> {
        (0..self.voices.len())
            .filter(|&i| i != except && self.voices[i].is_active() && self.retiring[i].is_none())
            .min_by(|&a, &b| self.level[a].total_cmp(&self.level[b]))
    }
}

/// The models a kit plays, each built once — its tables, the costly part, then shared by every slot
/// that plays it — when a slot first asks for it, and let go when none does: a catalogue of
/// hundreds is not built at the plugin's load (`plans/plan-synth-snare.md` §5; the owner,
/// 2026-09-30: "will the startup time and memory not suffer when they are all pre calculated on
/// plugin load, instead of on model load?"). Builds and allocates: never on the audio thread.
#[derive(Debug, Clone)]
pub struct ModelLibrary {
    rate: f64,
    built: Vec<(ModelId, SynthKick)>,
}

impl ModelLibrary {
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            rate: f64::from(finite_or(sample_rate, 48_000.0).max(1_000.0)),
            built: Vec::new(),
        }
    }

    /// The models held, at another rate, their tables shared.
    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let rate = f64::from(finite_or(sample_rate, 48_000.0).max(1_000.0));
        if rate != self.rate {
            self.rate = rate;
            for (_, prototype) in &mut self.built {
                *prototype = prototype.at_rate(rate);
            }
        }
    }

    /// Two silent voices of `model` for one slot, the model built first if no slot plays it yet;
    /// none for a model this build does not play.
    pub fn voices(&mut self, model: ModelId) -> Box<SlotVoices> {
        let voices: Box<[SynthKick]> = match model.index() {
            None => Box::new([]),
            Some(m) => {
                let i = match self.built.iter().position(|(id, _)| *id == model) {
                    Some(i) => i,
                    None => {
                        let built = SynthKick::new((MODELS[m].reference)(), self.rate);
                        self.built.push((model, built));
                        self.built.len() - 1
                    }
                };
                let prototype = &self.built[i].1;
                let count = if MODELS[m].rings_on {
                    RING_VOICES
                } else {
                    RESTART_VOICES
                };
                vec![prototype.clone(); count].into_boxed_slice()
            }
        };
        Box::new(SlotVoices {
            model,
            voices,
            retiring: [None; RING_VOICES],
            level: [0.0; RING_VOICES],
            struck: [0; RING_VOICES],
            age: [0; RING_VOICES],
            grab: grab_at(model, self.rate),
            close: close_at(model, self.rate),
            split: [0.0; RING_VOICES],
            held: [[1.0; 2]; RING_VOICES],
            closing: [false; RING_VOICES],
            gain: [1.0; RING_VOICES],
            strikes: 0,
            rings_on: model.index().is_some_and(|m| MODELS[m].rings_on),
            sounding: false,
        })
    }

    /// Builds every one of `models` not held yet, side by side on as many threads as the machine
    /// has, each with room for a build: a kit's sixteen at once take about as long as the slowest
    /// one, where one after another took four seconds.
    pub fn build(&mut self, models: &[ModelId]) {
        let mut missing: Vec<ModelId> = Vec::new();
        for &model in models {
            if model.index().is_some()
                && !missing.contains(&model)
                && !self.built.iter().any(|(id, _)| *id == model)
            {
                missing.push(model);
            }
        }
        if missing.is_empty() {
            return;
        }
        let rate = self.rate;
        let threads = std::thread::available_parallelism()
            .map_or(1, std::num::NonZeroUsize::get)
            .clamp(1, missing.len());
        let chunks: Vec<&[ModelId]> = missing.chunks(missing.len().div_ceil(threads)).collect();
        let built: Vec<(ModelId, SynthKick)> = std::thread::scope(|scope| {
            let handles: Vec<_> = chunks
                .iter()
                .filter_map(|chunk| {
                    std::thread::Builder::new()
                        .stack_size(BUILD_STACK)
                        .spawn_scoped(scope, move || {
                            chunk
                                .iter()
                                .filter_map(|&id| {
                                    let m = id.index()?;
                                    Some((id, SynthKick::new((MODELS[m].reference)(), rate)))
                                })
                                .collect::<Vec<_>>()
                        })
                        .ok()
                })
                .collect();
            handles
                .into_iter()
                .filter_map(|h| h.join().ok())
                .flatten()
                .collect()
        });
        self.built.extend(built);
    }

    /// Lets go of every model but `models`; a slot still ringing one keeps its tables until its
    /// voices are freed.
    pub fn keep(&mut self, models: &[ModelId]) {
        self.built.retain(|(id, _)| models.contains(id));
    }

    /// The models held.
    #[must_use]
    pub fn held(&self) -> Vec<ModelId> {
        self.built.iter().map(|(id, _)| *id).collect()
    }
}

/// The stack a model is built on, bytes: a voice is about 55 kB and its patch 11 kB, and a build
/// holds several of each.
const BUILD_STACK: usize = 16 << 20;

/// What installing a slot's new voices displaced: voices to free off the audio thread.
pub type Displaced = [Option<Box<SlotVoices>>; 2];

#[derive(Debug, Clone)]
struct Slot {
    /// The model the patch selects. Until its voices are installed the slot plays the ones it has.
    wanted: ModelId,
    /// The model last asked of the library for this slot, so a realtime engine asks once.
    asked: ModelId,
    /// The model's voices; the voices a model change replaced, fading out.
    voices: Option<Box<SlotVoices>>,
    outgoing: Option<Box<SlotVoices>>,
    /// The voice the latest hit struck.
    current: usize,
    output: DestinationRouter,
    /// Whether the last sample carried audio: a voice sounding at a non-zero level.
    sounding: bool,
    velocity: f32,
    random: f32,
    peak: f32,
    /// Plays the slot's frozen one-shot while the engine holds a kit (`Engine::set_captures`).
    capture: crate::capture::CaptureVoice,
}

impl Slot {
    fn new() -> Self {
        Self {
            wanted: ModelId::OFF,
            asked: ModelId::OFF,
            voices: None,
            outgoing: None,
            current: 0,
            output: DestinationRouter::new(Destination::Main, 96),
            sounding: false,
            // Full before any hit, so the Velocity source rests at zero.
            velocity: 1.0,
            random: 0.0,
            peak: 0.0,
            capture: crate::capture::CaptureVoice::new(),
        }
    }

    fn installed(&self) -> ModelId {
        self.voices.as_ref().map_or(ModelId::OFF, |v| v.model)
    }

    fn is_active(&self) -> bool {
        self.voices.as_ref().is_some_and(|v| v.is_active())
            || self.outgoing.as_ref().is_some_and(|v| v.is_active())
            || self.capture.is_active()
    }

    /// Fades every sounding voice out.
    fn retire(&mut self) {
        for v in [&mut self.voices, &mut self.outgoing].into_iter().flatten() {
            v.retire();
        }
    }

    /// Its choke group cuts its ring: the model's voices close (`SlotVoices::close`), a replaced
    /// model's fade on.
    fn close(&mut self) {
        if let Some(v) = self.voices.as_mut() {
            v.close();
        }
        if let Some(v) = self.outgoing.as_mut() {
            v.retire();
        }
    }

    /// The model the patch selects. An engine that holds its library builds it at once
    /// (allocating, for offline renders); what installing displaced is returned.
    fn set_model(&mut self, model: ModelId, library: Option<&mut ModelLibrary>) -> Displaced {
        self.wanted = model;
        match library {
            Some(library) if self.installed() != model => {
                self.asked = model;
                self.install(library.voices(model))
            }
            _ => [None, None],
        }
    }

    /// The new model's voices in place; the old ones fade as `outgoing` if they ring. Voices for a
    /// model the patch no longer selects come straight back. Allocates nothing.
    fn install(&mut self, voices: Box<SlotVoices>) -> Displaced {
        if voices.model != self.wanted {
            if self.asked == voices.model {
                self.asked = self.installed();
            }
            return [Some(voices), None];
        }
        let mut displaced = [self.outgoing.take(), None];
        if let Some(mut old) = self.voices.replace(voices) {
            if old.is_active() {
                old.retire();
                self.outgoing = Some(old);
            } else {
                displaced[1] = Some(old);
            }
        }
        self.current = 0;
        displaced
    }

    /// The outgoing voices once silent, to free off the audio thread.
    fn spare(&mut self) -> Option<Box<SlotVoices>> {
        if self.outgoing.as_ref().is_some_and(|v| !v.is_active()) {
            self.outgoing.take()
        } else {
            None
        }
    }

    /// Strikes the model under `patch`'s controls and routes.
    fn strike(&mut self, patch: &SlotPatch, sources: &Sources, velocity: f32) {
        let Some(v) = self.voices.as_mut() else {
            return;
        };
        let Some(m) = v.model.index() else {
            return;
        };
        if v.voices.len() < RESTART_VOICES {
            return;
        }
        let mut controls = patch.controls;
        for (k, c) in controls.iter_mut().enumerate() {
            let routed = sources.sum(&patch.routes, RouteTarget::Control(k as u8 + 1));
            *c = (finite_or(*c, 0.0) + routed).clamp(-1.0, 1.0);
        }
        let (mut controls, reach) = (MODELS[m].controls)(&controls);
        if patch.pitch != 0.0 {
            controls.tune =
                (controls.tune + f64::from(finite_or(patch.pitch, 0.0))).clamp(-48.0, 48.0);
        }
        let rings_on = MODELS[m].rings_on;
        let new = if rings_on {
            v.ring_on()
        } else {
            // The ring this hit cuts fades in the voice it plays in; the model's other voice takes
            // the hit.
            let old = self.current;
            if v.voices[old].is_active() {
                if v.retiring[old].is_none() {
                    v.retiring[old] = Some(1.0);
                }
                1 - old
            } else {
                old
            }
        };
        v.voices[new].reset();
        v.retiring[new] = None;
        v.level[new] = 0.0;
        v.strikes += 1;
        v.struck[new] = v.strikes;
        v.age[new] = 0;
        v.split[new] = 0.0;
        v.held[new] = [1.0; 2];
        v.closing[new] = false;
        let (velocity, gain) = match MODELS[m].struck_at {
            Some(at) => (at, struck_gain(velocity, at)),
            None => (velocity, 1.0),
        };
        v.gain[new] = gain;
        v.voices[new].strike_with(&controls, reach, f64::from(velocity));
        v.sounding = true;
        self.current = new;
        if rings_on {
            v.make_room(new);
        }
    }

    /// Strikes the slot's frozen one-shot: Tune (control 1) as a playback rate and Decay (control 2)
    /// shortening it, each routed as a live strike's controls are, and velocity its level by the
    /// captured model's law (the `capture` module's documentation).
    fn strike_capture(
        &mut self,
        capture: &crate::capture::SlotCapture,
        patch: &SlotPatch,
        sources: &Sources,
        velocity: f32,
        retire_step: f32,
    ) {
        use crate::capture::{DECAY, Retrigger, TUNE, playback_semitones, velocity_gain};
        let Some(m) = capture.model().index() else {
            return;
        };
        let routed = |k: usize| {
            let route = sources.sum(&patch.routes, RouteTarget::Control(k as u8 + 1));
            (finite_or(patch.controls[k], 0.0) + route).clamp(-1.0, 1.0)
        };
        let retrigger = if MODELS[m].rings_on {
            Retrigger::Overlap
        } else {
            Retrigger::Restart
        };
        self.capture.trigger(
            capture,
            velocity_gain(capture.model(), velocity),
            routed(DECAY),
            playback_semitones(capture.model(), routed(TUNE), patch.pitch),
            retrigger,
            retire_step,
        );
    }

    /// Silence at once, the frozen hits too: a kit installed or taken away cuts what sounds.
    fn cut(&mut self) {
        for v in [&mut self.voices, &mut self.outgoing].into_iter().flatten() {
            v.reset();
        }
        self.capture.reset();
        self.sounding = false;
    }

    /// The voices' next sample.
    fn tick(&mut self, pace: Pace) -> f32 {
        let mut out = 0.0;
        for v in [&mut self.voices, &mut self.outgoing].into_iter().flatten() {
            out += v.tick(pace);
        }
        out
    }

    /// A slot that carried audio at its last sample moves to a new destination through the
    /// router's transfer; a silent one takes it at once.
    fn route_output(&mut self, destination: Destination) {
        let destination = destination.clamped(SLOT_COUNT);
        if self.sounding {
            self.output.request(destination);
        } else {
            self.output.reset(destination);
        }
    }

    fn reset(&mut self) {
        for v in [&mut self.voices, &mut self.outgoing].into_iter().flatten() {
            v.reset();
        }
        self.capture.reset();
        self.sounding = false;
        self.velocity = 1.0;
        self.random = 0.0;
        self.peak = 0.0;
    }
}

/// A sound recorded at one strength, `at`, struck at `velocity`: its level, `STRUCK_RANGE_DB` down at
/// the softest (`Model::struck_at`). Live and frozen hits read this one law (`capture::velocity_gain`).
pub(crate) fn struck_gain(velocity: f32, at: f32) -> f32 {
    let db = STRUCK_RANGE_DB * ((velocity / at).min(1.0 / at) - 1.0);
    10f32.powf(db / 20.0)
}

/// The sixteen slots, the kit LFOs and the outputs.
#[derive(Debug, Clone)]
pub struct Engine {
    /// The models' library while the engine builds them itself, offline; a realtime host takes it
    /// ([`Engine::take_library`]) and hands voices over ([`Engine::wanting`], [`Engine::install`]).
    library: Option<ModelLibrary>,
    /// Sixteen, on the heap: each slot its model's voices, and the old model's while they fade.
    slots: Box<[Slot]>,
    lfos: [Lfo; 3],
    random_state: Xorshift64,
    sample_rate: f32,
    /// A voice's loudness average's step a sample (`LOUDNESS_SECONDS`).
    loudness_step: f32,
    /// The frozen kit, while Resample is engaged: each slot plays its one-shot instead of its model.
    /// `None` is the live instrument.
    captures: Option<Box<crate::capture::KitCapture>>,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    /// Sixteen slots at 48 kHz, no model built yet. It holds its library: a slot's model is built
    /// where the slot first asks for it, allocating (offline renders, tests), until a host takes the
    /// library. Allocates: not on the audio thread.
    #[must_use]
    pub fn new() -> Self {
        let rate = 48_000.0;
        let mut engine = Self {
            library: Some(ModelLibrary::new(rate)),
            slots: (0..SLOT_COUNT).map(|_| Slot::new()).collect(),
            lfos: std::array::from_fn(|i| Lfo::new(LFO_SEEDS[i])),
            random_state: Xorshift64::from_state(RANDOM_SEED),
            sample_rate: rate,
            loudness_step: 0.0,
            captures: None,
        };
        engine.set_transfer();
        engine
    }

    /// Installs the frozen kit, or `None` to play the models again, and gives back the one it
    /// replaced. The kit is built off the audio thread (`capture::capture_kit`) and handed over in its
    /// box, so this allocates and frees nothing; the caller frees what comes back elsewhere.
    /// Installing or taking a kit away cuts every slot's sound.
    pub fn set_captures(
        &mut self,
        captures: Option<Box<crate::capture::KitCapture>>,
    ) -> Option<Box<crate::capture::KitCapture>> {
        for slot in &mut self.slots {
            slot.cut();
        }
        std::mem::replace(&mut self.captures, captures)
    }

    /// Whether a frozen kit plays.
    #[must_use]
    pub const fn is_frozen(&self) -> bool {
        self.captures.is_some()
    }

    /// The frames until every frozen hit has read its capture out, or `None` with no kit
    /// installed: a hit read slowly (Tune down) can outlast the live tail.
    #[must_use]
    pub fn frozen_tail_frames(&self) -> Option<u64> {
        let kit = self.captures.as_deref()?;
        Some(
            self.slots
                .iter()
                .enumerate()
                .map(|(index, slot)| slot.capture.remaining_frames(kit.slot(index)))
                .max()
                .unwrap_or(0),
        )
    }

    /// The library, for a realtime host to build models off the audio thread with: after this the
    /// engine never builds, allocates or frees, and asks for what it lacks ([`Engine::wanting`]).
    pub fn take_library(&mut self) -> Option<ModelLibrary> {
        self.library.take()
    }

    /// Every slot's installed voices rebuilt at `sample_rate`, the tables shared, and silenced; so is
    /// a held library. Allocates: call it where the host allows (activation), not from `process`.
    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let rate = finite_or(sample_rate, 48_000.0).max(1_000.0);
        if rate != self.sample_rate {
            self.sample_rate = rate;
            if let Some(library) = &mut self.library {
                library.set_sample_rate(rate);
            }
            for slot in &mut self.slots {
                slot.voices = slot.voices.as_ref().map(|v| v.at_rate(f64::from(rate)));
                slot.outgoing = None;
            }
        }
        self.set_transfer();
    }

    /// Each slot's model installed at once from `library`, which must be at the engine's rate, what
    /// it replaces freed. Allocates and frees: activation and state restore, not `process`.
    pub fn prepare(&mut self, library: &mut ModelLibrary, models: &[ModelId; SLOT_COUNT]) {
        library.build(models);
        for (slot, &model) in self.slots.iter_mut().zip(models) {
            slot.wanted = model;
            slot.asked = model;
            if slot.installed() != model {
                drop(slot.install(library.voices(model)));
            }
            slot.outgoing = None;
        }
    }

    /// Each slot's model selected before the sample that would read it from its patch, so a caller
    /// that can wait ([`Engine::awaits_models`]) has its voices in for a hit on that sample.
    pub fn select_models(&mut self, models: &[ModelId; SLOT_COUNT]) {
        for (slot, &model) in self.slots.iter_mut().zip(models) {
            slot.wanted = model;
        }
    }

    /// Whether a slot still plays another model than the one selected.
    pub fn awaits_models(&self) -> bool {
        self.slots.iter().any(|s| s.wanted != s.installed())
    }

    /// A slot whose selected model is neither installed nor asked for yet, and that model: ask a
    /// library for its voices off the audio thread and [`Engine::install`] them. Each is asked once.
    pub fn wanting(&mut self) -> Option<(usize, ModelId)> {
        let (index, slot) = self
            .slots
            .iter_mut()
            .enumerate()
            .find(|(_, s)| s.wanted != s.installed() && s.asked != s.wanted)?;
        slot.asked = slot.wanted;
        Some((index, slot.wanted))
    }

    /// Lets a slot ask again, its request not sent.
    pub fn unask(&mut self, slot: usize) {
        if let Some(slot) = self.slots.get_mut(slot) {
            slot.asked = slot.installed();
        }
    }

    /// A slot's new voices in place; the old ones fade out. What it displaced comes back, to be
    /// freed off the audio thread; so do voices for a model the slot no longer selects. Allocates
    /// and frees nothing.
    pub fn install(&mut self, slot: usize, voices: Box<SlotVoices>) -> Displaced {
        match self.slots.get_mut(slot) {
            Some(slot) => slot.install(voices),
            None => [Some(voices), None],
        }
    }

    /// Voices a model change left that have gone silent, to free off the audio thread.
    pub fn spare(&mut self) -> Option<Box<SlotVoices>> {
        self.slots.iter_mut().find_map(Slot::spare)
    }

    fn set_transfer(&mut self) {
        let samples = (self.sample_rate * OUTPUT_TRANSFER_SECONDS)
            .round()
            .max(2.0) as u32;
        for slot in &mut self.slots {
            slot.output.set_transition_samples(samples);
        }
        self.loudness_step = 1.0 - (-1.0 / (self.sample_rate * LOUDNESS_SECONDS)).exp();
    }

    fn retire_step(&self) -> f32 {
        1.0 / (self.sample_rate * RETIRE_SECONDS).max(1.0)
    }

    /// Installs destinations without a transfer, for activation and state restore.
    pub fn reset_output_destinations(&mut self, destinations: &[Destination; SLOT_COUNT]) {
        for (slot, destination) in self.slots.iter_mut().zip(destinations) {
            slot.output.reset(destination.clamped(SLOT_COUNT));
        }
    }

    /// Applies the destination selectors: a sounding slot transfers, a silent one moves at once. Call
    /// before an event group's triggers so a hit on a silent slot starts where it is sent.
    pub fn route_outputs(&mut self, destinations: &[Destination; SLOT_COUNT]) {
        for (slot, &destination) in self.slots.iter_mut().zip(destinations) {
            slot.route_output(destination);
        }
    }

    /// Resolves one same-offset trigger group. Choke groups first: a struck slot cuts every other
    /// slot in its group, its ring closing (`Model::close`) or fading, slots struck together exempt,
    /// so host event order cannot reach the result.
    pub fn trigger_group(
        &mut self,
        patches: &[SlotPatch; SLOT_COUNT],
        modulation: &ModulationPatch,
        triggers: TriggerGroup,
    ) {
        for (slot, patch) in self.slots.iter_mut().zip(patches) {
            drop(slot.set_model(patch.model, self.library.as_mut()));
        }
        let mut struck_groups: u32 = 0;
        for (index, patch) in patches.iter().enumerate() {
            if triggers.mask() & (1 << index) != 0 && patch.choke_group != 0 {
                struck_groups |= 1 << patch.choke_group.min(CHOKE_GROUP_MAX);
            }
        }
        let retire_step = self.retire_step();
        for (index, (slot, patch)) in self.slots.iter_mut().zip(patches).enumerate() {
            let struck = triggers.mask() & (1 << index) != 0;
            if !struck
                && patch.choke_group != 0
                && struck_groups & (1 << patch.choke_group.min(CHOKE_GROUP_MAX)) != 0
            {
                slot.close();
                slot.capture.retire(retire_step);
            }
        }
        let frozen = self.captures.as_deref();
        for (index, (slot, patch)) in self.slots.iter_mut().zip(patches).enumerate() {
            if triggers.mask() & (1 << index) == 0 {
                continue;
            }
            // A hit is its own velocity, whatever else is struck on the same sample.
            slot.velocity = triggers.velocity(index);
            slot.random = hash_bipolar(self.random_state.next_u64());
            let sources = Sources {
                // As they stand at this sample, which `process_routed` renders next.
                lfo: std::array::from_fn(|i| self.lfos[i].value(modulation.lfo_shape[i])),
                wheel: modulation.wheel[index],
                pressure: modulation.pressure[index],
                velocity: slot.velocity,
                random: slot.random,
            };
            let velocity = slot.velocity;
            match frozen {
                Some(kit) => {
                    slot.strike_capture(kit.slot(index), patch, &sources, velocity, retire_step);
                }
                None => slot.strike(patch, &sources, velocity),
            }
        }
    }

    /// Ends a slot's ring through the de-click fade (a NoteChoke).
    pub fn choke(&mut self, slot: usize) {
        let retire_step = self.retire_step();
        if let Some(slot) = self.slots.get_mut(slot) {
            slot.retire();
            slot.capture.retire(retire_step);
        }
    }

    /// Renders main stereo and the sixteen mono slot outputs. `Destination::Main` is stereo; the
    /// auxiliaries are `individual[0]`…`individual[15]`. The router takes the post-Level, pre-Pan mono
    /// signal, so Pan applies only to main.
    #[must_use]
    pub fn process_routed(
        &mut self,
        patches: &[SlotPatch; SLOT_COUNT],
        modulation: &ModulationPatch,
        destinations: &[Destination; SLOT_COUNT],
    ) -> OutputFrame {
        // Worked out only where a sounding slot's Level or Pan reads one; free-running, the phase
        // moves every sample whether or not anything reads it.
        let mut read = [false; 3];
        for (slot, patch) in self.slots.iter().zip(patches) {
            if slot.is_active() {
                for route in &patch.routes {
                    if matches!(route.target, RouteTarget::Level | RouteTarget::Pan) {
                        match route.source {
                            RouteSource::Lfo1 => read[0] = true,
                            RouteSource::Lfo2 => read[1] = true,
                            RouteSource::Lfo3 => read[2] = true,
                            _ => {}
                        }
                    }
                }
            }
        }
        let lfo: [f32; 3] = std::array::from_fn(|i| {
            let value = if read[i] {
                self.lfos[i].value(modulation.lfo_shape[i])
            } else {
                0.0
            };
            self.lfos[i].advance(modulation.lfo_rate_hz[i], self.sample_rate);
            value
        });
        let pace = Pace {
            retire_step: self.retire_step(),
            loudness_step: self.loudness_step,
            hold: (self.sample_rate * TAKEOVER_HOLD_SECONDS) as u32,
        };
        let mut output = OutputFrame::default();
        let frozen = self.captures.as_deref();
        for (index, (slot, patch)) in self.slots.iter_mut().zip(patches).enumerate() {
            drop(slot.set_model(patch.model, self.library.as_mut()));
            if !slot.is_active() {
                // Silent: nothing to render, route or meter. It takes its destination at once when
                // it next sounds (`route_output` moves a slot that carried nothing without a
                // transfer), so a transfer left part way here is never heard.
                slot.sounding = false;
                continue;
            }
            slot.route_output(destinations[index]);
            // Frozen, the capture replaces the voices and nothing after them: Level, Pan, their
            // routes and the outputs are as live.
            let mono = match frozen {
                Some(kit) => slot.capture.process(kit.slot(index)),
                None => slot.tick(pace),
            };
            slot.peak = slot.peak.max(mono.abs());
            let sources = Sources {
                lfo,
                wheel: modulation.wheel[index],
                pressure: modulation.pressure[index],
                velocity: slot.velocity,
                random: slot.random,
            };
            // Amplitude: the collection's one law, a factor on the level, silence to double.
            let level = finite_or(patch.level, 0.0).clamp(0.0, 4.0)
                * standard::amplitude_factor(sources.sum(&patch.routes, RouteTarget::Level));
            let pan = (finite_or(patch.pan, 0.0) + sources.sum(&patch.routes, RouteTarget::Pan))
                .clamp(-1.0, 1.0);
            let angle = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
            let signal = mono * level;
            slot.sounding = level > 0.0 && slot.is_active();
            for route in slot.output.next_partition().into_iter().flatten() {
                let routed = signal * route.gain;
                match route.destination {
                    Destination::Main => {
                        // A silent slot adds nothing at any angle: skip the pan law's cost.
                        if routed != 0.0 {
                            output.main[0] += routed * angle.cos();
                            output.main[1] += routed * angle.sin();
                        }
                    }
                    Destination::Auxiliary(i) => output.individual[i] += routed,
                }
            }
        }
        output
    }

    /// Renders `samples` of silence at once, as [`Engine::process_routed`] would one by one under
    /// the same `patches` and `modulation` while no slot sounds ([`Engine::is_active`] is false):
    /// each slot takes its patch's model, and the LFOs free-run sample by sample, as rendering moves
    /// them (an `f64` phase does not jump exactly). A silent slot is not rendered, routed or
    /// metered, so nothing else moves: the state is what rendering would have left, and every output
    /// is zero.
    pub fn rest(
        &mut self,
        samples: usize,
        patches: &[SlotPatch; SLOT_COUNT],
        modulation: &ModulationPatch,
    ) {
        debug_assert!(!self.is_active(), "only a silent engine rests");
        if samples == 0 {
            return;
        }
        for (slot, patch) in self.slots.iter_mut().zip(patches) {
            drop(slot.set_model(patch.model, self.library.as_mut()));
            slot.sounding = false;
        }
        for (lfo, &rate) in self.lfos.iter_mut().zip(&modulation.lfo_rate_hz) {
            for _ in 0..samples {
                lfo.advance(rate, self.sample_rate);
            }
        }
    }

    /// Each slot's loudest sample since the last read.
    pub fn take_slot_peaks(&mut self) -> [f32; SLOT_COUNT] {
        std::array::from_fn(|i| std::mem::take(&mut self.slots[i].peak))
    }

    /// Whether any slot is sounding.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.slots.iter().any(Slot::is_active)
    }

    /// Silence at once, the LFOs and the random draw back to their start; the parameters and the
    /// destinations stay.
    pub fn reset(&mut self) {
        for slot in &mut self.slots {
            slot.reset();
        }
        for lfo in &mut self.lfos {
            lfo.reset();
        }
        self.random_state = Xorshift64::from_state(RANDOM_SEED);
    }
}
