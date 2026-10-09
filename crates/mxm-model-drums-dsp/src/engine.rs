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
//! **Two voices a slot.** A retrigger restarts the drum while the ring it cuts fades over
//! `RETIRE_SECONDS` in the other voice, the choke's de-click (the owner, revision 2: "ok"). A third hit
//! inside that fade takes the fading voice at once.
//!
//! **A silent slot costs nothing but a check.** It is not rendered, routed or metered, and the
//! kit LFOs' values are worked out only when a sounding slot's Level or Pan, or a hit, reads them;
//! their phases move every sample (idle, 1.0 % of a core before, measured by
//! `examples/model_drums_engine_cost.rs`).
//!
//! **The tables are built once.** The engine holds one prototype voice a model (`MODELS`); setting the
//! sample rate rebuilds them at the new rate, their tables shared, and clones them into every slot:
//! two voices a model, so changing a slot's model allocates nothing. Nothing is built or freed in
//! `process_routed` or `trigger_group`.

use crate::SLOT_COUNT;
use crate::model::CONTROLS;
use crate::synth_kick::{Controls, SynthKick, SynthKickSpec};
use crate::{damped_kick, ringing_kick, twf_snare};
use mxm_modulation::standard;
use mxm_part_routing::{Destination, DestinationRouter};

/// Highest assignable choke group; 0 means the slot is in none.
pub const CHOKE_GROUP_MAX: u8 = 16;
/// Route slots a drum holds (the brief: `route1`…`route4`).
pub const ROUTES: usize = 4;
const OUTPUT_TRANSFER_SECONDS: f32 = 0.002;
/// **Chosen**, `mxm-drum-machine`'s: the fade that ends a ring a retrigger, a choke or a model change
/// cuts. Short enough to feel immediate, long enough to bury the step.
const RETIRE_SECONDS: f32 = 0.005;
const RANDOM_SEED: u64 = 0x243f_6a88_85a3_08d3;
/// Distinct, because three LFOs sharing a seed would step together for ever on sample and hold.
const LFO_SEEDS: [u64; 3] = [
    0x2545_F491_4F6C_DD1D,
    0x1319_8A2E_0370_7344,
    0x5851_F42D_4C95_7F2D,
];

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
}

/// The models this build plays, in ID order (the brief, Appendix A).
pub const MODELS: [Model; 3] = [
    Model {
        id: ModelId::RINGING_KICK,
        reference: ringing_kick::reference,
        controls: ringing_kick::controls,
    },
    Model {
        id: ModelId::TWF_SNARE,
        reference: twf_snare::reference,
        controls: twf_snare::controls,
    },
    Model {
        id: ModelId::DAMPED_KICK,
        reference: damped_kick::reference,
        controls: damped_kick::controls,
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

/// Shapes of the three kit LFOs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LfoShape {
    #[default]
    Sine,
    Triangle,
    RampUp,
    RampDown,
    Square,
    SampleHold,
}

/// The kit's performed sources for one sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModulationPatch {
    pub lfo_rate_hz: [f32; 3],
    pub lfo_shape: [LfoShape; 3],
    pub wheel: [f32; SLOT_COUNT],
    pub pressure: [f32; SLOT_COUNT],
}

impl Default for ModulationPatch {
    /// The brief's defaults: 0.70, 1.30 and 4.00 Hz; Sine, Triangle, Sine.
    fn default() -> Self {
        Self {
            lfo_rate_hz: [0.7, 1.3, 4.0],
            lfo_shape: [LfoShape::Sine, LfoShape::Triangle, LfoShape::Sine],
            wheel: [0.0; SLOT_COUNT],
            pressure: [0.0; SLOT_COUNT],
        }
    }
}

/// Main stereo and the sixteen mono slot outputs for one sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutputFrame {
    pub main: [f32; 2],
    pub individual: [f32; SLOT_COUNT],
}

impl Default for OutputFrame {
    fn default() -> Self {
        Self {
            main: [0.0; 2],
            individual: [0.0; SLOT_COUNT],
        }
    }
}

/// Trigger assertions at one sample offset: one velocity a slot, no allocation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriggerGroup {
    velocities: [f32; SLOT_COUNT],
    mask: u16,
}

impl Default for TriggerGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl TriggerGroup {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            velocities: [0.0; SLOT_COUNT],
            mask: 0,
        }
    }

    /// A hit on `slot` at `velocity` (0–1); two on one slot keep the harder.
    pub fn push(&mut self, slot: usize, velocity: f32) {
        if slot < SLOT_COUNT && velocity.is_finite() && velocity > 0.0 {
            self.mask |= 1 << slot;
            self.velocities[slot] = self.velocities[slot].max(velocity.clamp(0.0, 1.0));
        }
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.mask == 0
    }
}

/// A free-running kit LFO, `mxm-drum-machine`'s.
#[derive(Debug, Clone, Copy)]
struct Lfo {
    phase: f64,
    held: f32,
    noise: u64,
    seed: u64,
}

impl Lfo {
    fn new(seed: u64) -> Self {
        let mut lfo = Self {
            phase: 0.0,
            held: 0.0,
            noise: seed,
            seed,
        };
        lfo.draw();
        lfo
    }

    /// The sample-and-hold sequence's next value: its own generator, drawn once a cycle.
    fn draw(&mut self) {
        self.noise = xorshift64(self.noise);
        self.held = hash_bipolar(self.noise);
    }

    /// The value at the current phase.
    fn value(&self, shape: LfoShape) -> f32 {
        let phase = self.phase as f32;
        match shape {
            LfoShape::Sine => (std::f32::consts::TAU * phase).sin(),
            LfoShape::Triangle => 4.0 * (phase - (phase + 0.5).floor()).abs() - 1.0,
            LfoShape::RampUp => 2.0 * phase - 1.0,
            LfoShape::RampDown => 1.0 - 2.0 * phase,
            LfoShape::Square => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoShape::SampleHold => self.held,
        }
    }

    /// One sample on: the phase moves, and sample and hold draws at each wrap, whether or not
    /// anything reads the value.
    fn advance(&mut self, rate_hz: f32, sample_rate: f32) {
        let rate = f64::from(finite_or(rate_hz, 1.0).clamp(0.01, 40.0));
        let previous = self.phase;
        self.phase = (self.phase + rate / f64::from(sample_rate)).fract();
        if self.phase < previous {
            self.draw();
        }
    }

    fn reset(&mut self) {
        self.phase = 0.0;
        self.noise = self.seed;
        self.draw();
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

#[derive(Debug, Clone)]
struct Slot {
    model: ModelId,
    /// Two voices a model, in `MODELS`' order: model `m`'s are `2m` and `2m + 1`.
    voices: Box<[SynthKick]>,
    /// The voice the latest hit struck.
    current: usize,
    /// Each voice's gain while its ring is retired, falling by `retire_step` a sample; `None` playing.
    retiring: Box<[Option<f32>]>,
    output: DestinationRouter,
    /// Whether the last sample carried audio: a voice sounding at a non-zero level.
    sounding: bool,
    velocity: f32,
    random: f32,
    peak: f32,
}

impl Slot {
    fn new(prototypes: &[SynthKick]) -> Self {
        let voices = Self::voices_of(prototypes);
        Self {
            model: ModelId::OFF,
            retiring: vec![None; voices.len()].into(),
            voices,
            current: 0,
            output: DestinationRouter::new(Destination::Main, 96),
            sounding: false,
            // Full before any hit, so the Velocity source rests at zero.
            velocity: 1.0,
            random: 0.0,
            peak: 0.0,
        }
    }

    /// Two silent voices of every model. Allocates: not on the audio thread.
    fn voices_of(prototypes: &[SynthKick]) -> Box<[SynthKick]> {
        prototypes
            .iter()
            .flat_map(|p| [p.clone(), p.clone()])
            .collect()
    }

    fn is_active(&self) -> bool {
        self.voices.iter().any(SynthKick::is_active)
    }

    /// Fades every sounding voice out.
    fn retire(&mut self) {
        for (voice, retiring) in self.voices.iter().zip(&mut self.retiring) {
            if voice.is_active() && retiring.is_none() {
                *retiring = Some(1.0);
            }
        }
    }

    /// The model the patch selects. A ring of the outgoing one fades; an idle slot changes at once.
    fn set_model(&mut self, model: ModelId) {
        if model != self.model {
            self.retire();
            self.model = model;
        }
    }

    /// Strikes the model under `patch`'s controls and routes.
    fn strike(&mut self, patch: &SlotPatch, sources: &Sources, velocity: f32) {
        let Some(m) = self.model.index() else {
            return;
        };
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
        // The ring this hit cuts fades in the voice it plays in; the model's other voice takes the hit.
        let pair = 2 * m;
        let new = if self.current / 2 == m {
            let old = self.current;
            if self.voices[old].is_active() && self.retiring[old].is_none() {
                self.retiring[old] = Some(1.0);
            }
            pair + 1 - (old - pair)
        } else {
            pair
        };
        self.voices[new].reset();
        self.retiring[new] = None;
        self.voices[new].strike_with(&controls, reach, f64::from(velocity));
        self.current = new;
    }

    /// The voices' next sample, each retiring one on its fade.
    fn tick(&mut self, retire_step: f32) -> f32 {
        let mut out = 0.0;
        for (voice, retiring) in self.voices.iter_mut().zip(&mut self.retiring) {
            if !voice.is_active() {
                *retiring = None;
                continue;
            }
            let sample = voice.tick();
            match retiring {
                None => out += sample,
                Some(gain) => {
                    out += sample * *gain;
                    *gain -= retire_step;
                    if *gain <= 0.0 {
                        voice.reset();
                        *retiring = None;
                    }
                }
            }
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
        for voice in &mut self.voices {
            voice.reset();
        }
        self.retiring.fill(None);
        self.sounding = false;
        self.velocity = 1.0;
        self.random = 0.0;
        self.peak = 0.0;
    }
}

/// The sixteen slots, the kit LFOs and the outputs.
#[derive(Debug, Clone)]
pub struct Engine {
    /// Each of `MODELS` at the current rate, silent: every slot's voices are clones of them.
    prototypes: Box<[SynthKick]>,
    /// Sixteen, on the heap: two voices a model a slot, about half a megabyte a model in all.
    slots: Box<[Slot]>,
    lfos: [Lfo; 3],
    random_state: u64,
    sample_rate: f32,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    /// Builds every model's tables and every slot at 48 kHz. Allocates: not on the audio thread.
    #[must_use]
    pub fn new() -> Self {
        let rate = 48_000.0;
        let prototypes: Box<[SynthKick]> = MODELS
            .iter()
            .map(|m| SynthKick::new((m.reference)(), f64::from(rate)))
            .collect();
        let slots = (0..SLOT_COUNT).map(|_| Slot::new(&prototypes)).collect();
        let mut engine = Self {
            prototypes,
            slots,
            lfos: std::array::from_fn(|i| Lfo::new(LFO_SEEDS[i])),
            random_state: RANDOM_SEED,
            sample_rate: rate,
        };
        engine.set_transfer();
        engine
    }

    /// Rebuilds every voice at `sample_rate`, the tables shared, and silences them. Allocates: call it
    /// where the host allows (activation), not from `process`.
    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let rate = finite_or(sample_rate, 48_000.0).max(1_000.0);
        if rate != self.sample_rate {
            self.sample_rate = rate;
            self.prototypes = self
                .prototypes
                .iter()
                .map(|p| p.at_rate(f64::from(rate)))
                .collect();
            for slot in &mut self.slots {
                slot.voices = Slot::voices_of(&self.prototypes);
                slot.retiring.fill(None);
            }
        }
        self.set_transfer();
    }

    fn set_transfer(&mut self) {
        let samples = (self.sample_rate * OUTPUT_TRANSFER_SECONDS)
            .round()
            .max(2.0) as u32;
        for slot in &mut self.slots {
            slot.output.set_transition_samples(samples);
        }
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

    /// Resolves one same-offset trigger group. Choke groups first: a struck slot fades every other
    /// slot in its group, slots struck together exempt, so host event order cannot reach the result.
    pub fn trigger_group(
        &mut self,
        patches: &[SlotPatch; SLOT_COUNT],
        modulation: &ModulationPatch,
        triggers: TriggerGroup,
    ) {
        for (slot, patch) in self.slots.iter_mut().zip(patches) {
            slot.set_model(patch.model);
        }
        let mut struck_groups: u32 = 0;
        for (index, patch) in patches.iter().enumerate() {
            if triggers.mask & (1 << index) != 0 && patch.choke_group != 0 {
                struck_groups |= 1 << patch.choke_group.min(CHOKE_GROUP_MAX);
            }
        }
        for (index, (slot, patch)) in self.slots.iter_mut().zip(patches).enumerate() {
            let struck = triggers.mask & (1 << index) != 0;
            if !struck
                && patch.choke_group != 0
                && struck_groups & (1 << patch.choke_group.min(CHOKE_GROUP_MAX)) != 0
            {
                slot.retire();
            }
        }
        for (index, (slot, patch)) in self.slots.iter_mut().zip(patches).enumerate() {
            if triggers.mask & (1 << index) == 0 {
                continue;
            }
            // A hit is its own velocity, whatever else is struck on the same sample.
            slot.velocity = triggers.velocities[index];
            self.random_state = xorshift64(self.random_state);
            slot.random = hash_bipolar(self.random_state);
            let sources = Sources {
                // As they stand at this sample, which `process_routed` renders next.
                lfo: std::array::from_fn(|i| self.lfos[i].value(modulation.lfo_shape[i])),
                wheel: modulation.wheel[index],
                pressure: modulation.pressure[index],
                velocity: slot.velocity,
                random: slot.random,
            };
            let velocity = slot.velocity;
            slot.strike(patch, &sources, velocity);
        }
    }

    /// Ends a slot's ring through the de-click fade (a NoteChoke).
    pub fn choke(&mut self, slot: usize) {
        if let Some(slot) = self.slots.get_mut(slot) {
            slot.retire();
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
        let retire_step = self.retire_step();
        let mut output = OutputFrame::default();
        for (index, (slot, patch)) in self.slots.iter_mut().zip(patches).enumerate() {
            slot.set_model(patch.model);
            if !slot.is_active() {
                // Silent: nothing to render, route or meter. It takes its destination at once when
                // it next sounds (`route_output` moves a slot that carried nothing without a
                // transfer), so a transfer left part way here is never heard.
                slot.sounding = false;
                continue;
            }
            slot.route_output(destinations[index]);
            let mono = slot.tick(retire_step);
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
        self.random_state = RANDOM_SEED;
    }
}

#[inline]
fn xorshift64(mut value: u64) -> u64 {
    value ^= value << 13;
    value ^= value >> 7;
    value ^= value << 17;
    value
}

/// One Random draw: `standard::random` of a uniform draw.
#[inline]
fn hash_bipolar(bits: u64) -> f32 {
    let unit = ((bits >> 40) as u32) as f32 / ((1_u32 << 24) - 1) as f32;
    standard::random(unit)
}

#[inline]
fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}
