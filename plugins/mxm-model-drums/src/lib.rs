//! `mxm-model-drums` — sixteen retriggerable slots of realistic drums that go far past them.
//!
//! The thin nice-plug shell, after `mxm-drum-machine`'s. The drums, the slot engine and the model
//! catalogue live in `mxm-model-drums-dsp`; the first model is the Ringing kick. The frozen surfaces
//! are `docs/briefs/mxm-model-drums.md`'s; the version's plan is
//! `plans/plan-mxm-model-drums-plugin-v1.md`.

macro_rules! plugin_name {
    () => {
        "mxm-model-drums"
    };
}

pub const NAME: &str = plugin_name!();
pub const CLAP_ID: &str = concat!("dk.mxm.", plugin_name!());

pub mod capture;
pub mod editor;
pub mod outputs;
pub mod pack;
pub mod params;
pub mod preset;
pub mod slot_names;
pub mod telemetry;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use mxm_model_drums_dsp::SLOT_COUNT;
use mxm_model_drums_dsp::engine::{
    CHOKE_GROUP_MAX, Engine, ModelId, ModelLibrary, ModulationPatch, RouteTarget, SlotPatch,
    SlotVoices, TriggerGroup,
};
use mxm_part_routing::{
    ArbitrationResult, Destination, FixedChannelCollision, NoteAddress, NoteCandidate, NoteOwner,
    PartAssignment, PartPolicy, PartState, ResolveFlags, assignment_matches, claimed_channels,
};
use nice_plug::midi::{Channel, Key, VoiceID};
use nice_plug::prelude::*;

use params::MxmModelDrumsParams;

/// What the editor asks of the plugin beyond its parameters, as the drum machine's: a sample pack,
/// written on the plugin's own capture thread, or nothing but a woken host.
#[derive(Debug, Clone, PartialEq)]
pub enum CaptureTask {
    /// Render the current patch and write it out as a sample pack (`pack`): `destination` `None`
    /// for the default pack folder, `Some` for one the person chose, resolved before the capture
    /// thread sees it.
    ExportPack {
        sample_rate: f32,
        destination: Option<std::path::PathBuf>,
    },
    /// Nothing to do: a GUI task scheduled only to wake a host that has let the plugin sleep, so a
    /// slot the editor asks to hear sounds now (`Signals::request_audition`; nice-plug's MXM
    /// patch, the GUI-task process wake).
    Wake,
}

/// What to call an exported pack: the loaded kit's name, or a plain default.
pub(crate) fn kit_name(params: &MxmModelDrumsParams) -> String {
    let identity = params
        .preset
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match identity.loaded.as_ref() {
        Some(loaded) if !loaded.name.trim().is_empty() => loaded.name.trim().to_owned(),
        _ => "drum kit".to_owned(),
    }
}

/// The patch every capture is rendered from: each slot's model, controls and choke group, read
/// **unsmoothed** (a smoother's steps are the audio thread's, and a capture is a function of the
/// patch alone), with no keyboard pitch. `capture::capture_patch` neutralises the mix and the routes
/// on top, so they are not read here.
pub(crate) fn capture_patches(params: &MxmModelDrumsParams) -> [SlotPatch; SLOT_COUNT] {
    std::array::from_fn(|index| {
        let slot = &params.slots[index];
        let mut patch = SlotPatch {
            model: slot.model_id(),
            pitch: 0.0,
            level: 1.0,
            pan: 0.0,
            choke_group: slot
                .choke_group
                .value()
                .clamp(0, i32::from(CHOKE_GROUP_MAX)) as u8,
            ..SlotPatch::default()
        };
        for (control, param) in patch.controls.iter_mut().zip(slot.controls.all()) {
            *control = param.value();
        }
        patch
    })
}

/// A note's identity in the shape the voice logic was written for. nice-plug 0.4 types it
/// (`VoiceID`, `Channel`, `Key`, each with a wildcard); 0.3 handed over a host's wildcard (-1) as
/// 255 and a missing voice id as `None`. Converting here keeps every note decision, and every
/// recorded render, exactly what it was before the upgrade.
fn legacy_note(voice_id: VoiceID, channel: Channel, key: Key) -> (Option<i32>, u8, u8) {
    (
        voice_id.id(),
        channel.number().unwrap_or(u8::MAX),
        key.number().unwrap_or(u8::MAX),
    )
}

const INTERNAL_BLOCK: usize = 64;
/// The Kit key slot 0 answers on; slot `n` answers on `FIRST_KEY + n`.
pub(crate) const FIRST_KEY: u8 = mxm_model_drums_dsp::FIRST_NOTE;
const NUM_CHANNELS: usize = 16;
const MAX_GROUP_NOTE_EVENTS: usize = 256;
const DEV_VIEW_CC: u8 = 119;
const DEV_BROWSER_CC: u8 = 117;
const DEV_THEME_CC: u8 = 116;
const DEV_CC_ENV: &str = "MXM_DEV_CC";
/// The lowest rate the plugin runs at, the drum machine's and the engine's floor. The kick's filters
/// are prewarped and clamped below Nyquist, so it plays at any rate a host uses (clap-validator
/// activates it down to 1 kHz).
const MIN_SAMPLE_RATE: f32 = 1_000.0;
/// How hard a slot is struck when the editor asks to hear it (`Signals::request_audition`): 100 of
/// MIDI's 127, a DAW's usual note (the owner, 2026-10-26: "an easy way to test the sound when
/// editing").
pub const AUDITION_VELOCITY: f32 = 100.0 / 127.0;
/// The key a claimed channel plays a model's reference at. The Ringing kick has no note to be in tune
/// with, so, as the drum machine's unpitched models, it is reached at note 60.
const CHROMATIC_REFERENCE_KEY: f32 = 60.0;
const INDIVIDUAL_OUTPUT_PORTS: [std::num::NonZeroU32; SLOT_COUNT] =
    [new_nonzero_u32(1); SLOT_COUNT];
/// Named by slot number only, as the drum machine's: a host names a multi-out chain from the port
/// name when the chain is created and keeps it, so a name from the slot's model would go stale.
const INDIVIDUAL_OUTPUT_NAMES: [&str; SLOT_COUNT] = [
    "Slot 01", "Slot 02", "Slot 03", "Slot 04", "Slot 05", "Slot 06", "Slot 07", "Slot 08",
    "Slot 09", "Slot 10", "Slot 11", "Slot 12", "Slot 13", "Slot 14", "Slot 15", "Slot 16",
];

pub struct MxmModelDrums {
    params: Arc<MxmModelDrumsParams>,
    engine: Box<Engine>,
    sample_rate: f32,
    /// Who owns each slot's current hit, and the expression it reads. An owner addresses its hit
    /// until choke, retrigger or panic, so a NoteChoke still finds a one-shot tail after its note
    /// was released; NoteOff and CC123 end its expression, not the hit.
    parts: PartState<SLOT_COUNT, NUM_CHANNELS>,
    multi_output: bool,
    /// The engine's view of every slot: the discrete settings refreshed once an internal block, the
    /// controls and the keyboard's pitch at every event offset, Level, Pan and the route amounts
    /// every sample.
    patches: [SlotPatch; SLOT_COUNT],
    /// Mute and Solo, once an internal block.
    audible: [bool; SLOT_COUNT],
    /// Where each slot plays, once an internal block: the host's values do not move inside a
    /// callback (no sample-accurate automation).
    destinations: [Destination; SLOT_COUNT],
    telemetry: Arc<telemetry::Telemetry>,
    /// Each LFO's rate its sync resolved for this block, or `None` for its free rate.
    synced_lfo_hz: [Option<f32>; 3],
    dev_cc: bool,
    /// The audio thread's ends of the models' handover; the builder holds the other ends, run on the
    /// builder thread.
    handover: Handover,
    builder: Arc<Mutex<Builder>>,
    /// Held for its drop, which stops and joins the thread.
    _builder_thread: BuilderThread,
    /// Resample: the engage count, the capture thread, its bank and its gate, model drums'
    /// capture behind them (`mxm_drum_shell::capture::Resample`, `capture::Capture`).
    resample: mxm_drum_shell::capture::Resample<capture::Capture>,
    /// An export ([`ProcessMode::Offline`]): it outruns the builder, so it waits for it.
    export: Export,
}

/// Whether this activation renders an export, and whether the builder has kept up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Export {
    /// Live: nothing waits.
    No,
    Waiting,
    /// A wait ran out, to be reported: the render plays the models it has, and waits no more.
    RanOut,
    Reported,
}

/// How long an export waits for the models its slots select, a quarter of a second each to build,
/// before it goes on with those it has and says so.
const EXPORT_WAIT: Duration = Duration::from_secs(20);

/// How many requests, voices or spent voices each handover queue holds: a request a slot, and room
/// to spare.
const HANDOVER: usize = 4 * SLOT_COUNT;

/// The builder thread's stack, bytes: a voice is about 55 kB and its patch 11 kB, and a build holds
/// several of each.
const BUILD_STACK: usize = 16 << 20;

/// How often the builder looks for requests: the audio thread never wakes it, so it asks nothing of
/// the host or the system from `process`.
const BUILD_POLL: Duration = Duration::from_millis(5);

/// The audio thread's ends of the models' handover (`plans/plan-synth-snare.md` §5): it asks for a
/// slot's new model, takes the voices built for it, and gives back the voices it no longer plays,
/// all without allocating or freeing.
struct Handover {
    asks: rtrb::Producer<(usize, ModelId)>,
    arrived: rtrb::Consumer<(usize, Box<SlotVoices>)>,
    spent: rtrb::Producer<Box<SlotVoices>>,
}

/// The builder's side, run on the plugin's own thread (`BuilderThread`): it builds what the slots
/// ask for — each model once, its tables shared by every slot that plays it — frees what they give
/// back, and lets go of a model no slot plays.
struct Builder {
    library: ModelLibrary,
    asks: rtrb::Consumer<(usize, ModelId)>,
    arrived: rtrb::Producer<(usize, Box<SlotVoices>)>,
    spent: rtrb::Consumer<Box<SlotVoices>>,
    wanted: [ModelId; SLOT_COUNT],
}

impl Builder {
    /// One round: free what came back, build what is asked, stopping between builds when `stop`
    /// is set.
    fn run(&mut self, stop: &AtomicBool) {
        while let Ok(voices) = self.spent.pop() {
            drop(voices);
        }
        while self.arrived.slots() > 0 && !stop.load(Ordering::Relaxed) {
            let Ok((slot, model)) = self.asks.pop() else {
                break;
            };
            if let Some(wanted) = self.wanted.get_mut(slot) {
                *wanted = model;
            }
            let voices = self.library.voices(model);
            if self.arrived.push((slot, voices)).is_err() {
                break;
            }
        }
        self.library.keep(&self.wanted);
    }
}

/// The plugin's own builder thread. A model takes a quarter of a second to build and a kit's change
/// asks for several, too long for the host's shared background thread: a host unloads the plugin
/// once its instances are destroyed, and a task still running in it then crashes the host
/// (`clap-validator`'s parameter fuzz, 2026-10-16). This thread is stopped and joined when the
/// plugin is dropped, so nothing of the plugin runs after it.
struct BuilderThread {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl BuilderThread {
    fn spawn(builder: Arc<Mutex<Builder>>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let handle = std::thread::Builder::new()
            .name("mxm-model-drums builder".into())
            .stack_size(BUILD_STACK)
            .spawn(move || {
                while !stopped.load(Ordering::Relaxed) {
                    if let Ok(mut builder) = builder.lock() {
                        builder.run(&stopped);
                    }
                    std::thread::park_timeout(BUILD_POLL);
                }
            })
            .ok();
        Self { stop, handle }
    }
}

impl Drop for BuilderThread {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            handle.thread().unpark();
            let _ = handle.join();
        }
    }
}

impl Default for MxmModelDrums {
    fn default() -> Self {
        // The engine builds nothing itself: its library goes to the builder.
        let mut engine = Box::new(Engine::new());
        let library = engine
            .take_library()
            .unwrap_or_else(|| ModelLibrary::new(48_000.0));
        let (asks, asked) = rtrb::RingBuffer::new(HANDOVER);
        let (built, arrived) = rtrb::RingBuffer::new(HANDOVER);
        let (spent, freed) = rtrb::RingBuffer::new(HANDOVER);
        let handover = Handover {
            asks,
            arrived,
            spent,
        };
        let builder = Arc::new(Mutex::new(Builder {
            library,
            asks: asked,
            arrived: built,
            spent: freed,
            wanted: [ModelId::OFF; SLOT_COUNT],
        }));
        let params = Arc::new(MxmModelDrumsParams::default());
        let library: capture::Library = {
            let builder = builder.clone();
            Arc::new(move |cancelled: &dyn Fn() -> bool| {
                // The builder holds its lock while it builds a model: waited for in short steps,
                // so a teardown asking the capture thread to stop is not held for the build.
                loop {
                    match builder.try_lock() {
                        Ok(builder) => return Some(builder.library.clone()),
                        Err(std::sync::TryLockError::Poisoned(_)) => {
                            return Some(ModelLibrary::new(48_000.0));
                        }
                        Err(std::sync::TryLockError::WouldBlock) => {}
                    }
                    if cancelled() {
                        return None;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
            })
        };
        Self {
            resample: mxm_drum_shell::capture::Resample::new(capture::Capture {
                params: Arc::clone(&params),
                library,
            }),
            params,
            engine,
            sample_rate: 48_000.0,
            parts: PartState::new(),
            multi_output: false,
            patches: [SlotPatch::default(); SLOT_COUNT],
            audible: [true; SLOT_COUNT],
            destinations: [Destination::Main; SLOT_COUNT],
            telemetry: telemetry::Telemetry::shared(),
            synced_lfo_hz: [None; 3],
            dev_cc: std::env::var_os(DEV_CC_ENV).is_some(),
            handover,
            _builder_thread: BuilderThread::spawn(builder.clone()),
            builder,
            export: Export::No,
        }
    }
}

/// One sample offset's events: `mxm_part_routing`'s group, sized for this plugin.
type EventGroup = mxm_part_routing::EventGroup<MAX_GROUP_NOTE_EVENTS, NUM_CHANNELS>;

/// Translates a host event into the group. The finite checks and the ranges (velocity 0–1, tuning
/// ±48 semitones, bend scaled to ±1) are this plugin's; the group stores what it is given.
trait Collect {
    fn collect(&mut self, event: NoteEvent<()>);
}

impl Collect for EventGroup {
    fn collect(&mut self, event: NoteEvent<()>) {
        match event {
            NoteEvent::NoteOn {
                voice_id,
                channel,
                key,
                velocity,
                ..
            } if velocity.is_finite() && velocity > 0.0 => {
                let (voice_id, channel, note) = legacy_note(voice_id, channel, key);
                // Refuse an adversarial same-sample NoteOn flood as panic rather than install a
                // partially collected chord whose winner depends on which event crossed the bound.
                if !self.note_on(NoteCandidate {
                    owner: NoteOwner {
                        channel,
                        key: note,
                        note_id: voice_id,
                    },
                    strike: velocity.clamp(0.0, 1.0),
                }) {
                    self.panic();
                }
            }
            NoteEvent::NoteOn {
                voice_id,
                channel,
                key,
                ..
            }
            | NoteEvent::NoteOff {
                voice_id,
                channel,
                key,
                ..
            } => {
                let (voice_id, channel, note) = legacy_note(voice_id, channel, key);
                self.release(note_address(channel, note, voice_id));
            }
            NoteEvent::Choke {
                voice_id,
                channel,
                key,
                ..
            } => {
                let (voice_id, channel, note) = legacy_note(voice_id, channel, key);
                self.choke(note_address(channel, note, voice_id));
            }
            NoteEvent::PolyTuning {
                voice_id,
                channel,
                key,
                tuning,
                ..
            } if tuning.is_finite() => {
                let (voice_id, channel, note) = legacy_note(voice_id, channel, key);
                self.tune(
                    note_address(channel, note, voice_id),
                    tuning.clamp(-48.0, 48.0),
                );
            }
            NoteEvent::MidiPitchBend { channel, value, .. } if value.is_finite() => {
                self.bend(channel as usize, (2.0 * (value - 0.5)).clamp(-1.0, 1.0));
            }
            NoteEvent::MidiChannelPressure {
                channel, pressure, ..
            } if pressure.is_finite() => {
                self.pressure(channel as usize, pressure.clamp(0.0, 1.0));
            }
            NoteEvent::MidiCC {
                channel,
                cc: 1,
                value,
                ..
            } if value.is_finite() => {
                self.wheel(channel as usize, value.clamp(0.0, 1.0));
            }
            NoteEvent::MidiCC { cc, .. } if cc == control_change::ALL_SOUND_OFF => self.panic(),
            NoteEvent::MidiCC { cc, .. } if cc == control_change::ALL_NOTES_OFF => {
                self.all_notes_off()
            }
            _ => {}
        }
    }
}

/// This instrument's note laws, which `mxm_part_routing::PartState::resolve` applies.
struct NoteLaws {
    assignments: [PartAssignment; SLOT_COUNT],
    claimed: u16,
}

impl PartPolicy for NoteLaws {
    fn accepts(&self, slot: usize, owner: NoteOwner) -> bool {
        assignment_matches(
            self.assignments[slot],
            FIRST_KEY + slot as u8,
            owner,
            self.claimed,
            FixedChannelCollision::ExcludeClaimed,
        )
    }

    /// A total order, so host order never picks the owner: channel breaks the last tie, which
    /// ID-less MIDI on several unclaimed channels reaches for one Kit key.
    fn outranks(&self, candidate: NoteCandidate, current: NoteCandidate) -> bool {
        (
            candidate.owner.key,
            candidate.strike.to_bits(),
            candidate.owner.note_id,
            candidate.owner.channel,
        ) > (
            current.owner.key,
            current.strike.to_bits(),
            current.owner.note_id,
            current.owner.channel,
        )
    }

    /// Combining is still required so that host event order cannot change the sound...
    fn reduce(&self, accumulated: f32, next: f32) -> f32 {
        f32::max(accumulated, next)
    }

    /// ...but the value this instrument uses is the winner's own: a hit is its own velocity, and a
    /// note nobody can hear must not set the level of the one they can (owner, 2026-09-20).
    fn sounding(&self, result: &ArbitrationResult) -> f32 {
        result.owner_strike
    }

    /// A pitched model sits at its own concert pitch, so the keyboard plays it in tune; any other
    /// is reached at note 60 (owner, 2026-09-18).
    fn chromatic_pitch(&self, slot: usize, owner: NoteOwner) -> f32 {
        if self.assignments[slot] == PartAssignment::FixedNote {
            0.0
        } else {
            f32::from(owner.key) - CHROMATIC_REFERENCE_KEY
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ResolvedEvents {
    triggers: TriggerGroup,
    chokes: u16,
    panic: bool,
}

fn note_address(channel: u8, note: u8, note_id: Option<i32>) -> NoteAddress {
    // nice-plug 0.3 casts CLAP's legal -1 channel/key wildcards to u8 for choke events.
    NoteAddress {
        channel: (channel != u8::MAX).then_some(channel),
        key: (note != u8::MAX).then_some(note),
        note_id,
    }
}

impl MxmModelDrums {
    /// Every slot's model installed at once, anything in flight dropped: activation, off the audio
    /// thread.
    fn prepare_models(&mut self) {
        while self.handover.arrived.pop().is_ok() {}
        let models: [ModelId; SLOT_COUNT] =
            std::array::from_fn(|i| self.params.slots[i].model_id());
        if let Ok(mut builder) = self.builder.lock() {
            while builder.asks.pop().is_ok() {}
            while builder.spent.pop().is_ok() {}
            builder.library.set_sample_rate(self.sample_rate);
            builder.wanted = models;
            let builder = &mut *builder;
            self.engine.prepare(&mut builder.library, &models);
            builder.library.keep(&models);
        }
    }

    /// An export's models in before the callback's first hit: asked for now, and waited for.
    fn wait_for_models(&mut self) {
        let models = std::array::from_fn(|i| self.params.slots[i].model_id());
        self.engine.select_models(&models);
        let end = Instant::now() + EXPORT_WAIT;
        loop {
            self.hand_over();
            if !self.engine.awaits_models() {
                return;
            }
            if Instant::now() >= end {
                self.export = Export::RanOut;
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The models' handover, once a callback: install the voices that arrived, give back what they
    /// displaced and what has gone silent, and ask for what a slot now selects; the builder thread
    /// finds them. Allocates and frees nothing.
    fn hand_over(&mut self) {
        // Room first for what an installation gives back: it is never dropped here.
        while self.handover.spent.slots() >= 2 {
            let Ok((slot, voices)) = self.handover.arrived.pop() else {
                break;
            };
            for spent in self.engine.install(slot, voices).into_iter().flatten() {
                let _ = self.handover.spent.push(spent);
            }
        }
        while self.handover.spent.slots() >= 1 {
            let Some(spent) = self.engine.spare() else {
                break;
            };
            let _ = self.handover.spent.push(spent);
        }
        while let Some((slot, model)) = self.engine.wanting() {
            if self.handover.asks.push((slot, model)).is_err() {
                self.engine.unask(slot);
                break;
            }
        }
    }

    fn midi_assignments(&self) -> [PartAssignment; SLOT_COUNT] {
        std::array::from_fn(|slot| {
            PartAssignment::from_parameter(self.params.slots[slot].midi_channel.value())
        })
    }

    fn output_destinations(&self) -> [Destination; SLOT_COUNT] {
        if self.multi_output {
            std::array::from_fn(|slot| {
                Destination::from_parameter(self.params.slots[slot].output.value(), SLOT_COUNT)
            })
        } else {
            [Destination::Main; SLOT_COUNT]
        }
    }

    fn resolve_events(&mut self, events: &EventGroup) -> ResolvedEvents {
        // A local-event flood keeps only what no host order can change: a choke anywhere in the
        // group becomes panic; otherwise every owner releases expression and no tuning in the group
        // applies. Stored events still apply, which the superset already includes.
        let overflow = events.overflowed();
        if events.panicked() || (overflow && events.any_choke()) {
            self.parts.panic();
            return ResolvedEvents {
                triggers: TriggerGroup::new(),
                chokes: u16::MAX,
                panic: true,
            };
        }

        let assignments = self.midi_assignments();
        let laws = NoteLaws {
            assignments,
            claimed: claimed_channels(&assignments),
        };
        let flags = ResolveFlags {
            release_all: events.all_notes_off_requested() || overflow,
            apply_tunings: !overflow,
        };
        let parts = self.parts.resolve(events, &laws, flags);
        let mut resolved = ResolvedEvents {
            triggers: TriggerGroup::new(),
            chokes: 0,
            panic: false,
        };
        for slot in 0..SLOT_COUNT {
            if parts.chokes[slot] {
                resolved.chokes |= 1 << slot;
            }
            if let Some(strike) = parts.strikes[slot] {
                resolved.triggers.push(slot, strike);
            }
        }
        resolved
    }

    fn apply_events(&mut self, modulation: &ModulationPatch, events: ResolvedEvents) {
        if events.panic {
            self.engine.reset();
            self.engine
                .reset_output_destinations(&self.output_destinations());
            return;
        }
        for slot in 0..SLOT_COUNT {
            if events.chokes & (1 << slot) != 0 {
                self.engine.choke(slot);
            }
        }
        if !events.triggers.is_empty() {
            self.engine
                .trigger_group(&self.patches, modulation, events.triggers);
        }
    }

    /// A clone of the builder's library: what a test's capture renders with, its tables shared.
    #[cfg(test)]
    fn library(&self) -> ModelLibrary {
        self.builder.lock().map_or_else(
            |_| ModelLibrary::new(self.sample_rate),
            |builder| builder.library.clone(),
        )
    }

    /// The discrete settings, once an internal block: model, choke group, the routes' sources and
    /// targets, Mute and Solo, and where each slot plays.
    fn refresh_block(&mut self) {
        self.destinations = self.output_destinations();
        self.engine.route_outputs(&self.destinations);
        let any_solo = self.params.slots.iter().any(|slot| slot.solo.value());
        for (index, (patch, params)) in self.patches.iter_mut().zip(&self.params.slots).enumerate()
        {
            patch.model = params.model_id();
            // Stepped, not smoothed: a group is an assignment, not a signal.
            patch.choke_group = params
                .choke_group
                .value()
                .clamp(0, i32::from(CHOKE_GROUP_MAX)) as u8;
            for (route, route_params) in patch.routes.iter_mut().zip(params.routes.all()) {
                route.source = route_params.source.value().dsp();
                route.target = RouteTarget::from_index(route_params.target.value().max(0) as usize);
            }
            self.audible[index] = slot_is_audible(params, any_solo);
        }
    }

    /// What a strike reads, at an event offset: every slot's controls, and the keyboard's pitch —
    /// its key on a claimed channel, the bend (±2 semitones) and the note's own tuning.
    fn refresh_strikes(&mut self) {
        for (index, (patch, params)) in self.patches.iter_mut().zip(&self.params.slots).enumerate()
        {
            for (control, param) in patch.controls.iter_mut().zip(params.controls.all()) {
                *control = param.value();
            }
            let channel = self.parts.channel(index) as usize % NUM_CHANNELS;
            patch.pitch = (self.parts.chromatic_pitch(index)
                + 2.0 * self.parts.bend(channel)
                + self.parts.tuning(index))
            .clamp(-48.0, 48.0);
        }
    }

    /// Every sample: Level, Pan and the route amounts, the LFOs and Master.
    fn next_frame(&mut self) -> (ModulationPatch, f32) {
        for (index, (patch, params)) in self.patches.iter_mut().zip(&self.params.slots).enumerate()
        {
            let level = params.level.smoothed.next();
            patch.level = if self.audible[index] { level } else { 0.0 };
            patch.pan = params.pan.smoothed.next();
            for (route, route_params) in patch.routes.iter_mut().zip(params.routes.all()) {
                route.amount = route_params.amount.smoothed.next();
            }
        }
        let free_rates = [
            self.params.lfo1_rate.smoothed.next(),
            self.params.lfo2_rate.smoothed.next(),
            self.params.lfo3_rate.smoothed.next(),
        ];
        let modulation = ModulationPatch {
            // A synced rate is resolved once a block; the free smoother advances as with sync off,
            // so turning sync off lands on the current knob.
            lfo_rate_hz: std::array::from_fn(|lfo| {
                self.synced_lfo_hz[lfo].unwrap_or(free_rates[lfo])
            }),
            lfo_shape: [
                self.params.lfo1_shape.value().dsp(),
                self.params.lfo2_shape.value().dsp(),
                self.params.lfo3_shape.value().dsp(),
            ],
            wheel: std::array::from_fn(|slot| {
                self.parts
                    .wheel(self.parts.channel(slot) as usize % NUM_CHANNELS)
            }),
            pressure: std::array::from_fn(|slot| {
                self.parts
                    .pressure(self.parts.channel(slot) as usize % NUM_CHANNELS)
            }),
        };
        (modulation, self.params.master.smoothed.next())
    }

    /// Whether every smoother [`Self::next_frame`] advances has settled. The next sample's patches,
    /// modulation and Master are then this one's, which is what lets a silent engine rest
    /// (`Engine::rest`).
    fn settled(&self) -> bool {
        let still = |param: &FloatParam| !param.smoothed.is_smoothing();
        self.params.slots.iter().all(|params| {
            still(&params.level)
                && still(&params.pan)
                && params.routes.all().iter().all(|route| still(&route.amount))
        }) && still(&self.params.lfo1_rate)
            && still(&self.params.lfo2_rate)
            && still(&self.params.lfo3_rate)
            && still(&self.params.master)
    }

    fn handle_developer_event(&self, event: NoteEvent<()>) {
        if !self.dev_cc {
            return;
        }
        if let NoteEvent::MidiCC { cc, value, .. } = event {
            let raw = (value.clamp(0.0, 1.0) * 127.0).round() as u8;
            match cc {
                DEV_VIEW_CC => self.telemetry.dev.request_view(raw),
                DEV_BROWSER_CC => self.telemetry.dev.request_browser(raw >= 64),
                DEV_THEME_CC => self.telemetry.dev.request_theme(raw),
                _ => {}
            }
        }
    }
}

fn slot_is_audible(params: &params::SlotParams, any_solo: bool) -> bool {
    !params.mute.value() && (!any_solo || params.solo.value())
}

/// Each LFO's synced rate for a block, or `None` for its free rate: the collection's one contract
/// (`plans/plan-tempo-sync-controls.md`), as the drum machine's.
fn synced_lfo_rates(params: &MxmModelDrumsParams, tempo: Option<f64>) -> [Option<f32>; 3] {
    [
        (&params.lfo1_rate, &params.lfo1_sync),
        (&params.lfo2_rate, &params.lfo2_sync),
        (&params.lfo3_rate, &params.lfo3_sync),
    ]
    .map(|(rate, sync)| {
        params::LFO_SYNC
            .resolve(
                sync.value(),
                tempo,
                rate.modulated_normalized_value(),
                f64::from(rate.preview_plain(0.0)),
                f64::from(rate.preview_plain(1.0)),
            )
            .map(|hz| hz as f32)
    })
}

impl Plugin for MxmModelDrums {
    const NAME: &'static str = NAME;
    const VENDOR: &'static str = "mxm";
    const URL: &'static str = "https://mxm.dk";
    const EMAIL: &'static str = "plugins@mxm.dk";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    /// Full routing first, as the drum machine's: default-layout hosts see every slot output.
    /// Stereo-only is advertised second for MXM Player and other single-port hosts.
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: None,
            main_output_channels: NonZeroU32::new(2),
            aux_output_ports: &INDIVIDUAL_OUTPUT_PORTS,
            names: PortNames {
                layout: Some("Main plus 16 mono outputs"),
                main_input: None,
                main_output: Some("L+R"),
                aux_inputs: &[],
                aux_outputs: &INDIVIDUAL_OUTPUT_NAMES,
            },
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: None,
            main_output_channels: NonZeroU32::new(2),
            names: PortNames {
                layout: Some("Stereo compatibility"),
                main_input: None,
                main_output: Some("L+R"),
                aux_inputs: &[],
                aux_outputs: &[],
            },
            ..AudioIOLayout::const_default()
        },
    ];
    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type Editor = editor::MxmModelDrumsEditor;
    type SysExMessage = ();
    type BackgroundTask = CaptureTask;

    /// Deliberately empty: this plugin never uses nice-plug's shared background thread, which a task
    /// still queued when its instance is destroyed kills for every instance (the drum machine's
    /// `mxm_drum_shell::capture`). Captures and packs run on the plugin's own thread; a GUI task here only
    /// wakes the host.
    fn task_executor(&mut self) -> TaskExecutor<Self> {
        Box::new(|_task| {})
    }

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    /// The slot names a state holds, canonical before they are restored (`slot_names::filter`).
    fn filter_state(state: &mut PluginState) {
        slot_names::filter(&mut state.fields);
    }

    fn editor(&mut self, async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        // A slot the editor asks to hear waits in `Telemetry` for the next `process`; the task,
        // which does nothing, wakes a host that has let the plugin sleep (nice-plug's MXM patch,
        // the GUI-task process wake).
        let wake: editor::Wake = Arc::new(move || async_executor.execute_gui(CaptureTask::Wake));
        // Export is a transient act begun by a button, handed to the capture thread. The gate
        // outlives the thread at both ends: a pack asked for before it exists waits for it.
        let spawn: editor::Spawn = {
            let gate = self.resample.gate.clone();
            let telemetry = self.telemetry.clone();
            Arc::new(move |task| {
                let CaptureTask::ExportPack {
                    sample_rate,
                    destination,
                } = task
                else {
                    return;
                };
                match destination.or_else(pack::root) {
                    Some(root) => gate.request_export(sample_rate, root),
                    None => telemetry
                        .signals
                        .publish_export(mxm_drum_shell::signals::Export::NoDestination),
                }
            })
        };
        editor::create(self.params.clone(), self.telemetry.clone(), spawn, wake)
    }

    fn activate(
        &mut self,
        audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        // A new activation starts with no tempo and nothing resolved: the first callback reports
        // the tempo (`plans/plan-tempo-sync-controls.md`).
        self.telemetry.tempo.publish(None);
        self.synced_lfo_hz = [None; 3];
        if !buffer_config.sample_rate.is_finite() || buffer_config.sample_rate < MIN_SAMPLE_RATE {
            return false;
        }
        self.sample_rate = buffer_config.sample_rate;
        self.export = match buffer_config.process_mode {
            ProcessMode::Offline => Export::Waiting,
            ProcessMode::Realtime | ProcessMode::Buffered => Export::No,
        };
        self.multi_output = audio_io_layout.aux_output_ports.len() == SLOT_COUNT;
        // Rebuilds the voices at the rate, the tables shared, and installs every slot's model:
        // here, never in `process`.
        self.engine.set_sample_rate(self.sample_rate);
        self.prepare_models();
        self.engine.reset();
        self.engine
            .reset_output_destinations(&self.output_destinations());
        // **An activation supersedes everything asked before it**: a kit still rendering was made
        // for the rate and the patch as they were. A new engage; the kit captured now when
        // Resample is on, kept when its patch has not moved; the capture thread spawned the first
        // time (`Resample::activate`).
        self.resample.activate(
            &mut self.engine,
            self.params.resample.value(),
            &self.telemetry,
            self.sample_rate,
        );
        true
    }

    fn reset(&mut self) {
        self.engine.reset();
        self.parts = PartState::new();
        // A hit the editor asked for before the reset is pending input, cleared with the rest.
        let _ = self.telemetry.signals.take_audition();
        self.engine
            .reset_output_destinations(&self.output_destinations());
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let tempo = mxm_tempo::tempo(context.transport().tempo);
        self.synced_lfo_hz = synced_lfo_rates(&self.params, tempo);
        self.telemetry.tempo.publish(tempo);
        let samples = buffer.samples();
        let output = buffer.as_slice();
        self.resample.service(
            &mut self.engine,
            self.params.resample.value(),
            &self.telemetry.signals,
            self.sample_rate,
        );
        if self.export == Export::Waiting {
            self.wait_for_models();
        }
        let mut next_event = context.next_event();
        // The slots the editor asked to hear, struck at the buffer's first sample as a note would be;
        // a callback of no frames has no first sample, so it leaves the request for the next.
        let mut audition = if samples > 0 {
            self.telemetry.signals.take_audition()
        } else {
            0
        };

        for block_start in (0..samples).step_by(INTERNAL_BLOCK) {
            self.refresh_block();
            let block_end = (block_start + INTERNAL_BLOCK).min(samples);
            let mut block_peak = 0.0_f32;

            let mut index = block_start;
            while index < block_end {
                // Collect and resolve only at event offsets: an event-free sample changes no
                // ownership, so it does not pay for the bounded group.
                let due = next_event.is_some_and(|event| event.timing() as usize <= index);
                let events = if due || audition != 0 {
                    let mut resolved = if due {
                        let mut events = EventGroup::new();
                        while let Some(event) = next_event {
                            if event.timing() as usize > index {
                                break;
                            }
                            self.handle_developer_event(event);
                            events.collect(event);
                            next_event = context.next_event();
                        }
                        self.resolve_events(&events)
                    } else {
                        ResolvedEvents {
                            triggers: TriggerGroup::new(),
                            chokes: 0,
                            panic: false,
                        }
                    };
                    for slot in (0..SLOT_COUNT).filter(|slot| audition & (1 << slot) != 0) {
                        resolved.triggers.push(slot, AUDITION_VELOCITY);
                    }
                    audition = 0;
                    self.refresh_strikes();
                    Some(resolved)
                } else {
                    None
                };

                let (modulation, master) = self.next_frame();
                let quiet = events.is_none();
                if let Some(events) = events {
                    self.apply_events(&modulation, events);
                }
                // **A silent engine rests to the next event or the block's edge at once.** With no
                // event or audition here and every smoother settled, each sample until then reads
                // these patches and renders silence that moves only the LFOs' phases and each slot's
                // model, which `Engine::rest` moves exactly; Master is above zero, so the silence
                // is zero.
                if quiet && !self.engine.is_active() && self.settled() {
                    let until = next_event.map_or(block_end, |event| {
                        (event.timing() as usize).clamp(index + 1, block_end)
                    });
                    self.engine.rest(until - index, &self.patches, &modulation);
                    output[0][index..until].fill(0.0);
                    output[1][index..until].fill(0.0);
                    for port in aux.outputs.iter_mut() {
                        port.as_slice()[0][index..until].fill(0.0);
                    }
                    index = until;
                    continue;
                }
                let frame =
                    self.engine
                        .process_routed(&self.patches, &modulation, &self.destinations);
                let left = frame.main[0] * master;
                let right = frame.main[1] * master;
                block_peak = block_peak.max(left.abs()).max(right.abs());
                output[0][index] = left;
                output[1][index] = right;
                for (port, sample) in aux.outputs.iter_mut().zip(frame.individual) {
                    let value = sample * master;
                    block_peak = block_peak.max(value.abs());
                    port.as_slice()[0][index] = value;
                }
                index += 1;
            }

            self.telemetry.meter.publish(block_peak);
            self.telemetry
                .publish_slot_peaks(self.engine.take_slot_peaks());
        }

        self.hand_over();

        if self.export == Export::RanOut {
            self.export = Export::Reported;
            return ProcessStatus::Error("an export went on before its models were built");
        }
        if self.engine.is_active() {
            // A frozen hit read out slowly can outlast the live tail: the longer is told, so a host
            // asking how long to keep processing does not cut it off.
            let live = (7.0 * self.sample_rate) as u64;
            let frozen = self.engine.frozen_tail_frames().unwrap_or(0);
            ProcessStatus::Tail(live.max(frozen).min(u64::from(u32::MAX)) as u32)
        } else {
            ProcessStatus::Normal
        }
    }
}

impl ClapPlugin for MxmModelDrums {
    const CLAP_ID: &'static str = CLAP_ID;
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Sixteen slots of realistic synthesized drums that reach far past the real ones");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Drum,
        ClapFeature::Stereo,
    ];

    /// Each Kit slot's name on its key, so a host's drum lanes read as the slots do
    /// (`slot_names::HostNames`).
    fn note_names(&self) -> Option<Arc<dyn ClapNoteNames>> {
        Some(Arc::new(slot_names::HostNames(self.params.clone())))
    }

    /// The outputs the slots are routed to, each named after its slots, so a host can give each
    /// its own track (`outputs::HostOutputs`).
    fn outputs_in_use(&self) -> Option<Arc<dyn OutputsInUse>> {
        Some(Arc::new(outputs::HostOutputs(self.params.clone())))
    }

    // Its factory presets, for a host to list and load (`mxm_preset::clap`).
    const CLAP_PRESETS: Option<ClapPresets> = Some(mxm_preset::clap::PRESETS);

    fn preset_loader(&self) -> Option<Arc<dyn ClapPresetLoader>> {
        Some(Arc::new(mxm_preset::clap::Loader(self.params.clone())))
    }
}

impl Vst3Plugin for MxmModelDrums {
    /// Permanent, as `CLAP_ID` is: the CLAP id's hash written out, held to it by
    /// `identity::the_vst3_class_id_is_the_clap_ids_hash`.
    const VST3_CLASS_ID: [u8; 16] = [
        0x8e, 0xc2, 0x03, 0xa1, 0xb6, 0xee, 0x2e, 0xdb, 0x6b, 0x27, 0xd1, 0xe5, 0x2d, 0xa2, 0xde,
        0x54,
    ];
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[
        Vst3SubCategory::Instrument,
        Vst3SubCategory::Drum,
        Vst3SubCategory::Stereo,
    ];

    /// The same outputs as the CLAP's, through the MXM VST3 interface `IOutputsInUse`.
    fn outputs_in_use(&self) -> Option<Arc<dyn OutputsInUse>> {
        Some(Arc::new(outputs::HostOutputs(self.params.clone())))
    }
}

nice_export_clap!(MxmModelDrums);
nice_export_vst3!(MxmModelDrums);

#[cfg(test)]
mod tests {
    use super::*;
    use nice_plug::params::InternalParamMut;

    fn note_on(note: u8, velocity: f32) -> NoteEvent<()> {
        note_on_as(0, note, None, velocity)
    }

    fn note_on_as(channel: u8, note: u8, voice_id: Option<i32>, velocity: f32) -> NoteEvent<()> {
        NoteEvent::NoteOn {
            timing: 0,
            voice_id: voice_id.map_or(VoiceID::Wildcard, VoiceID::ID),
            channel: Channel::Number(channel),
            key: Key::Number(note),
            velocity,
        }
    }

    fn group(events: impl IntoIterator<Item = NoteEvent<()>>) -> EventGroup {
        let mut group = EventGroup::new();
        for event in events {
            group.collect(event);
        }
        group
    }

    fn choke(channel: u8, note: u8, voice_id: Option<i32>) -> NoteEvent<()> {
        NoteEvent::Choke {
            timing: 0,
            voice_id: voice_id.map_or(VoiceID::Wildcard, VoiceID::ID),
            channel: Channel::Number(channel),
            key: Key::Number(note),
        }
    }

    fn with_midi_channel(slot: usize, value: i32) -> MxmModelDrums {
        let plugin = MxmModelDrums::default();
        // SAFETY: exclusive test ownership; no process or GUI thread exists.
        unsafe {
            plugin.params.slots[slot]
                .midi_channel
                ._internal_set_plain_value(value)
        };
        plugin
    }

    #[test]
    fn the_developer_channel_is_off_unless_the_environment_asked_for_it() {
        let cc = |cc: u8, value: f32| -> NoteEvent<()> {
            NoteEvent::MidiCC {
                timing: 0,
                channel: 0,
                cc,
                value,
            }
        };
        let requests = [
            (DEV_VIEW_CC, 1.0),
            (DEV_BROWSER_CC, 1.0),
            (DEV_THEME_CC, 1.0 / 127.0),
        ];
        let mut plugin = MxmModelDrums {
            dev_cc: false,
            ..Default::default()
        };
        for (number, value) in requests {
            plugin.handle_developer_event(cc(number, value));
        }
        assert_eq!(plugin.telemetry.dev.take_view(), None);
        assert_eq!(plugin.telemetry.dev.take_browser(), None);
        assert_eq!(plugin.telemetry.dev.take_theme(), None);
        plugin.dev_cc = true;
        for (number, value) in requests {
            plugin.handle_developer_event(cc(number, value));
        }
        assert!(plugin.telemetry.dev.take_view().is_some());
        assert_eq!(plugin.telemetry.dev.take_browser(), Some(true));
        assert!(plugin.telemetry.dev.take_theme().is_some());
    }

    #[test]
    fn two_same_offset_hits_each_keep_their_own_velocity_in_any_order() {
        let collect = |reverse: bool| {
            let mut plugin = MxmModelDrums::default();
            let mut hits = [note_on(36, 0.2), note_on(37, 0.9)];
            if reverse {
                hits.reverse();
            }
            plugin.resolve_events(&group(hits)).triggers
        };
        assert_eq!(collect(false), collect(true));
        let mut expected = TriggerGroup::new();
        expected.push(0, 0.2);
        expected.push(1, 0.9);
        assert_eq!(collect(false), expected);
    }

    /// A claimed channel is chromatic about note 60, with the bend and the note's own tuning, and
    /// the Kit note of a claimed slot no longer strikes it.
    #[test]
    fn a_claimed_channel_plays_the_kick_chromatically_about_note_60() {
        let mut plugin = with_midi_channel(5, 1);
        let resolved = plugin.resolve_events(&group([note_on_as(0, 41, Some(1), 0.9)]));
        let mut expected = TriggerGroup::new();
        expected.push(5, 0.9);
        assert_eq!(
            resolved.triggers, expected,
            "Kit slot 6 ignores claimed channel 1"
        );

        let pitch_for = |plugin: &mut MxmModelDrums, events: Vec<NoteEvent<()>>| {
            let _ = plugin.resolve_events(&group(events));
            plugin.refresh_strikes();
            plugin.patches[5].pitch
        };
        assert_eq!(
            pitch_for(&mut plugin, vec![note_on_as(0, 60, Some(2), 0.8)]),
            0.0
        );
        assert_eq!(
            pitch_for(&mut plugin, vec![note_on_as(0, 67, Some(3), 0.8)]),
            7.0
        );
        let tuned = vec![
            note_on_as(0, 62, Some(4), 0.8),
            NoteEvent::PolyTuning {
                timing: 0,
                voice_id: VoiceID::ID(4),
                channel: Channel::Number(0),
                key: Key::Number(62),
                tuning: 0.5,
            },
            NoteEvent::MidiPitchBend {
                timing: 0,
                channel: 0,
                value: 1.0,
            },
        ];
        assert_eq!(pitch_for(&mut plugin, tuned), 2.0 + 0.5 + 2.0);
        assert_eq!(
            pitch_for(&mut plugin, vec![note_on_as(0, 0, Some(5), 0.8)]),
            -48.0
        );
    }

    #[test]
    fn a_choke_after_release_still_ends_the_hit_and_panic_dominates() {
        let mut kit = MxmModelDrums::default();
        let _ = kit.resolve_events(&group([note_on(36, 0.8)]));
        let _ = kit.resolve_events(&group([NoteEvent::NoteOff {
            timing: 0,
            voice_id: VoiceID::Wildcard,
            channel: Channel::Number(0),
            key: Key::Number(36),
            velocity: 0.0,
        }]));
        assert!(!kit.parts.owns_expression(0));
        assert_eq!(kit.resolve_events(&group([choke(0, 36, None)])).chokes, 1);

        let mut plugin = MxmModelDrums::default();
        let events = plugin.resolve_events(&group([
            note_on(36, 1.0),
            NoteEvent::MidiCC {
                timing: 0,
                channel: 0,
                cc: control_change::ALL_SOUND_OFF,
                value: 0.0,
            },
        ]));
        assert!(events.panic);
        plugin.refresh_block();
        let (modulation, _) = plugin.next_frame();
        plugin.apply_events(&modulation, events);
        assert!(!plugin.engine.is_active());
    }

    #[test]
    fn a_saturated_group_holding_a_choke_or_too_many_strikes_is_panic() {
        let mut plugin = MxmModelDrums::default();
        let _ = plugin.resolve_events(&group([note_on(36, 0.8)]));
        let events: Vec<_> = (0..=MAX_GROUP_NOTE_EVENTS)
            .map(|n| NoteEvent::NoteOff {
                timing: 0,
                voice_id: VoiceID::Wildcard,
                channel: Channel::Number(0),
                key: Key::Number((n % 128) as u8),
                velocity: 0.0,
            })
            .chain(std::iter::once(choke(0, 40, None)))
            .collect();
        assert!(plugin.resolve_events(&group(events)).panic);
        let strikes = (0..=MAX_GROUP_NOTE_EVENTS).map(|n| note_on_as(0, 36, Some(n as i32), 0.5));
        assert!(
            MxmModelDrums::default()
                .resolve_events(&group(strikes))
                .panic
        );
    }

    #[test]
    fn stereo_compatibility_folds_stored_individual_outputs_to_main() {
        let mut plugin = MxmModelDrums::default();
        for (slot, params) in plugin.params.slots.iter().enumerate() {
            // SAFETY: exclusive test ownership; no process or GUI thread exists.
            unsafe { params.output._internal_set_plain_value(16 - slot as i32) };
        }
        plugin.multi_output = false;
        assert_eq!(
            plugin.output_destinations(),
            [Destination::Main; SLOT_COUNT]
        );
        plugin.multi_output = true;
        assert_eq!(
            plugin.output_destinations(),
            std::array::from_fn(|slot| Destination::Auxiliary(15 - slot))
        );
    }

    #[test]
    fn full_layout_is_first_and_stereo_compatibility_is_second() {
        let layouts = <MxmModelDrums as Plugin>::AUDIO_IO_LAYOUTS;
        assert_eq!(layouts.len(), 2);
        assert_eq!(layouts[0].names.layout, Some("Main plus 16 mono outputs"));
        assert_eq!(layouts[0].aux_output_ports.len(), 16);
        assert!(layouts[0].aux_output_ports.iter().all(|c| c.get() == 1));
        for (index, name) in INDIVIDUAL_OUTPUT_NAMES.iter().enumerate() {
            assert_eq!(*name, format!("Slot {:02}", index + 1));
        }
        assert_eq!(layouts[1].names.layout, Some("Stereo compatibility"));
        assert!(layouts[1].aux_output_ports.is_empty());
    }

    #[test]
    fn mute_wins_over_solo_and_any_solo_isolates_the_soloed_slots() {
        let plugin = MxmModelDrums::default();
        // SAFETY: the test owns the plugin and no process or GUI thread can access it.
        unsafe {
            plugin.params.slots[0].mute._internal_set_plain_value(true);
            plugin.params.slots[1].solo._internal_set_plain_value(true);
        }
        assert!(!slot_is_audible(&plugin.params.slots[0], true));
        assert!(slot_is_audible(&plugin.params.slots[1], true));
        assert!(!slot_is_audible(&plugin.params.slots[2], true));
        // SAFETY: as above.
        unsafe { plugin.params.slots[1].mute._internal_set_plain_value(true) };
        assert!(!slot_is_audible(&plugin.params.slots[1], true));
    }
}

#[cfg(test)]
mod identity {
    use super::{CLAP_ID, NAME};
    use mxm_plugin_test::formats;

    #[test]
    fn the_vst3_class_id_is_the_clap_ids_hash() {
        formats::the_vst3_class_id_is_the_clap_ids_hash::<super::MxmModelDrums>();
    }

    #[test]
    fn the_vst3_categories_follow_the_clap_features() {
        formats::the_vst3_categories_follow_the_clap_features::<super::MxmModelDrums>();
    }

    #[test]
    fn clap_id_and_bundle_name_follow_the_single_plugin_literal() {
        assert_eq!(CLAP_ID, format!("dk.mxm.{NAME}"));
        mxm_plugin_test::bundle::is_named(env!("CARGO_MANIFEST_DIR"), env!("CARGO_PKG_NAME"), NAME);
    }
}

/// The plugin's own `process()` with both layouts, as a host drives it.
#[cfg(test)]
mod through_process {
    use std::collections::VecDeque;

    use nice_plug::context::process::SendEventError;
    use nice_plug::params::InternalParamMut;

    use super::*;

    const SAMPLE_RATE: f32 = 48_000.0;
    /// Deliberately not a multiple of the 64-sample internal block.
    const FRAMES: usize = 1000;

    struct Activation;

    impl ActivateContext<MxmModelDrums> for Activation {
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Clap
        }
        fn execute(&self, _task: CaptureTask) {}
        fn set_latency_samples(&self, _samples: u32) {}
        fn set_current_voice_capacity(&self, _capacity: u32) {}
    }

    struct Events {
        transport: Transport,
        events: VecDeque<NoteEvent<()>>,
    }

    impl ProcessContext<MxmModelDrums> for Events {
        // A test double has no host to ask for a restart (nice-plug 0.4).
        fn request_restart(&self) {}
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Clap
        }
        fn execute_background(&self, _task: CaptureTask) {}
        fn execute_gui(&self, _task: CaptureTask) {}
        fn transport(&self) -> &Transport {
            &self.transport
        }
        fn next_event(&mut self) -> Option<NoteEvent<()>> {
            self.events.pop_front()
        }
        fn try_send_event(
            &mut self,
            _event: NoteEvent<()>,
        ) -> Result<(), (NoteEvent<()>, SendEventError)> {
            Ok(())
        }
        fn set_latency_samples(&self, _samples: u32) {}
        fn set_current_voice_capacity(&self, _capacity: u32) {}
    }

    /// Slot `s` on individual output `(5 s + 3) mod 16`, a permutation.
    fn port_for(slot: usize) -> usize {
        (slot * 5 + 3) % SLOT_COUNT
    }

    /// Activates `layout` after `configure`, with every smoother at its target.
    fn activated(layout: usize, configure: impl FnOnce(&MxmModelDrumsParams)) -> MxmModelDrums {
        let mut plugin = MxmModelDrums::default();
        for (slot, params) in plugin.params.slots.iter().enumerate() {
            // SAFETY: exclusive test ownership; no process or GUI thread exists.
            unsafe {
                params
                    .output
                    ._internal_set_plain_value(port_for(slot) as i32 + 1)
            };
        }
        configure(&plugin.params);
        for (_, ptr, _) in plugin.params.param_map() {
            // SAFETY: as above.
            unsafe { ptr._internal_update_smoother(SAMPLE_RATE, true) };
        }
        assert!(plugin.activate(
            &MxmModelDrums::AUDIO_IO_LAYOUTS[layout],
            &BufferConfig {
                sample_rate: SAMPLE_RATE,
                min_buffer_size: Some(1),
                max_buffer_size: 4096,
                process_mode: ProcessMode::Realtime,
            },
            &mut Activation,
        ));
        plugin
    }

    struct Rendered {
        main: [Vec<f32>; 2],
        individual: Vec<Vec<f32>>,
        /// The tail `process` told, if it told one.
        tail: Option<u32>,
    }

    fn silent(samples: &[f32]) -> bool {
        samples.iter().all(|sample| *sample == 0.0)
    }

    /// One `process()` call of `FRAMES`, striking Kit `notes` at sample 0.
    fn render(plugin: &mut MxmModelDrums, notes: &[u8]) -> Rendered {
        render_frames(plugin, notes, FRAMES)
    }

    /// [`render`] of `frames`, as few as none.
    fn render_frames(plugin: &mut MxmModelDrums, notes: &[u8], frames: usize) -> Rendered {
        let events = notes
            .iter()
            .map(|&note| NoteEvent::NoteOn {
                timing: 0,
                voice_id: VoiceID::Wildcard,
                channel: Channel::Number(0),
                key: Key::Number(note),
                velocity: 0.8,
            })
            .collect();
        render_events(plugin, events, frames)
    }

    /// One `process()` call of `frames`, the host sending `events`.
    fn render_events(
        plugin: &mut MxmModelDrums,
        events: VecDeque<NoteEvent<()>>,
        frames: usize,
    ) -> Rendered {
        let ports = if plugin.multi_output { SLOT_COUNT } else { 0 };
        let mut left = vec![0.0_f32; frames];
        let mut right = vec![0.0_f32; frames];
        let mut individual = vec![vec![0.0_f32; frames]; ports];
        let tail;
        {
            let mut main = Buffer::default();
            // SAFETY: the slices outlive the buffers, which are dropped at the end of this block.
            unsafe {
                main.set_slices(frames, |channels| {
                    channels.clear();
                    channels.push(left.as_mut_slice());
                    channels.push(right.as_mut_slice());
                });
            }
            let mut outputs: Vec<Buffer> = individual
                .iter_mut()
                .map(|port| {
                    let port = port.as_mut_slice();
                    let mut buffer = Buffer::default();
                    // SAFETY: as above.
                    unsafe {
                        buffer.set_slices(frames, move |channels| {
                            channels.clear();
                            channels.push(port);
                        });
                    }
                    buffer
                })
                .collect();
            let mut inputs = [];
            let mut aux = AuxiliaryBuffers {
                inputs: &mut inputs,
                outputs: &mut outputs,
            };
            tail = match plugin.process(
                &mut main,
                &mut aux,
                &mut Events {
                    transport: Transport::new(SAMPLE_RATE),
                    events,
                },
            ) {
                ProcessStatus::Tail(samples) => Some(samples),
                _ => None,
            };
        }
        Rendered {
            main: [left, right],
            individual,
            tail,
        }
    }

    #[test]
    fn each_slot_reaches_exactly_its_selected_port_and_folds_to_main_in_stereo() {
        for slot in [0, 7, 15] {
            let note = 36 + slot as u8;
            let mut full = activated(0, |_| {});
            assert!(full.multi_output);
            let rendered = render(&mut full, &[note]);
            assert!(rendered.main.iter().all(|channel| silent(channel)));
            for (port, samples) in rendered.individual.iter().enumerate() {
                assert_eq!(
                    !silent(samples),
                    port == port_for(slot),
                    "slot {slot} port {port}"
                );
            }
            let mut stereo = activated(1, |_| {});
            let folded = render(&mut stereo, &[note]);
            assert!(folded.individual.is_empty());
            assert!(!silent(&folded.main[0]), "slot {slot} silent in stereo");
        }
    }

    /// A host's parameter fuzz in process: random values on every parameter, random hits, the
    /// builder run between buffers as its thread would. Slow: `--ignored`.
    #[test]
    #[ignore = "slow: a stress run"]
    fn random_parameters_and_models_stay_finite() {
        // `process` on a host's audio thread, whose stack may be small (`MXM_STRESS_STACK_KB`);
        // activation and the builder on threads of their own, as a host runs them.
        let kb: usize = std::env::var("MXM_STRESS_STACK_KB")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(2048);
        let mut plugin = Box::new(activated(0, |_| {}));
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut unit = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % 1_000_001) as f32 / 1_000_000.0
        };
        for set in 0..50 {
            for (_, ptr, _) in plugin.params.param_map() {
                // SAFETY: exclusive test ownership; no process or GUI thread exists.
                unsafe {
                    ptr._internal_set_normalized_value(unit());
                    ptr._internal_update_smoother(SAMPLE_RATE, true);
                }
            }
            for _ in 0..5 {
                let notes: Vec<u8> = (0..4).map(|_| 36 + (unit() * 15.0) as u8).collect();
                let rendered = std::thread::scope(|scope| {
                    std::thread::Builder::new()
                        .stack_size(kb * 1024)
                        .spawn_scoped(scope, || render(&mut plugin, &notes))
                        .unwrap()
                        .join()
                        .unwrap()
                });
                assert!(
                    rendered.main.iter().flatten().all(|s| s.is_finite()),
                    "set {set}"
                );
                plugin.builder.lock().unwrap().run(&AtomicBool::new(false));
            }
        }
    }

    /// Init through `process()` is its kick's reference: a Kit hit on the stereo layout, at Level
    /// and Master unity and centred, is the lone voice times the pan law's centre.
    #[test]
    fn a_kit_hit_through_process_is_the_reference_kick() {
        // SAFETY: exclusive test ownership.
        let mut plugin = activated(1, |params| unsafe {
            params.slots[0].level._internal_set_plain_value(1.0);
        });
        let rendered = render(&mut plugin, &[36]);
        let mut kick = mxm_model_drums_dsp::SynthKick::new(
            mxm_model_drums_dsp::kit::kick_24_open::reference(),
            f64::from(SAMPLE_RATE),
        );
        kick.strike(f64::from(0.8f32));
        let mut want = vec![0.0f32; FRAMES];
        kick.render(&mut want);
        let centre = std::f32::consts::FRAC_PI_4.cos();
        for (got, want) in rendered.main[0].iter().zip(&want) {
            assert!(
                (got - want * centre).abs() <= 1e-6,
                "{got} not {}",
                want * centre
            );
        }
    }

    /// A song that switches a slot's model: an export's next hit, on the switch's own callback, is
    /// the new model's, to the bit what a kit on that model from the start plays; live, it is still
    /// the old one's.
    #[test]
    fn an_export_waits_for_the_model_a_song_switches_to() {
        let on = |model: ModelId| {
            move |params: &MxmModelDrumsParams| {
                // SAFETY: exclusive test ownership; no process or GUI thread exists.
                unsafe {
                    params.slots[0]
                        .model
                        ._internal_set_plain_value(model.0.into())
                };
            }
        };
        let (from, to) = (ModelId::RINGING_KICK, ModelId::SNARE_14_A);
        let was = render(&mut activated(1, on(from)), &[36]).main;
        let want = render(&mut activated(1, on(to)), &[36]).main;
        assert!(was != want && !silent(&want[0]));
        for (export, hit) in [(Export::No, &was), (Export::Waiting, &want)] {
            let mut plugin = activated(1, on(from));
            plugin.export = export;
            on(to)(&plugin.params);
            assert!(render(&mut plugin, &[36]).main == *hit, "{export:?}");
            assert_eq!(plugin.export, export);
        }
    }

    /// A slot the editor asks to hear (`Signals::request_audition`) is struck at the next
    /// buffer's first sample, as a Kit hit at `AUDITION_VELOCITY` is, and the request is taken.
    #[test]
    fn a_slot_asked_to_be_heard_is_struck_at_the_next_buffer() {
        // SAFETY: exclusive test ownership.
        let mut plugin = activated(1, |params| unsafe {
            params.slots[0].level._internal_set_plain_value(1.0);
        });
        plugin.telemetry.signals.request_audition(0);
        // A host's callback of no frames first: it has no sample to strike at, so it leaves the
        // request for the next (the review's round 2).
        let _ = render_frames(&mut plugin, &[], 0);
        let rendered = render(&mut plugin, &[]);
        let mut kick = mxm_model_drums_dsp::SynthKick::new(
            mxm_model_drums_dsp::kit::kick_24_open::reference(),
            f64::from(SAMPLE_RATE),
        );
        kick.strike(f64::from(AUDITION_VELOCITY));
        let mut want = vec![0.0f32; FRAMES];
        kick.render(&mut want);
        let centre = std::f32::consts::FRAC_PI_4.cos();
        assert!(want.iter().any(|v| v.abs() > 0.01), "the reference sounds");
        for (got, want) in rendered.main[0].iter().zip(&want) {
            assert!(
                (got - want * centre).abs() <= 1e-6,
                "{got} not {}",
                want * centre
            );
        }
        assert_eq!(
            plugin.telemetry.signals.take_audition(),
            0,
            "the request was taken"
        );
    }

    /// A reset clears a hit asked for before it, as it clears every pending event.
    #[test]
    fn a_reset_drops_a_slot_asked_to_be_heard() {
        // SAFETY: exclusive test ownership.
        let mut plugin = activated(1, |params| unsafe {
            params.slots[0].level._internal_set_plain_value(1.0);
        });
        plugin.telemetry.signals.request_audition(0);
        plugin.reset();
        assert!(
            silent(&render(&mut plugin, &[]).main[0]),
            "nothing sounds after the reset"
        );
    }

    /// **A frozen hit longer than the live tail is told as the tail** (the whole review, round 2):
    /// a crash's capture runs to the eight-second cap, past the seven seconds a live slot tells, so
    /// a host asking how long to keep processing must hear the longer.
    #[test]
    fn a_frozen_hit_longer_than_the_live_tail_is_told_as_the_tail() {
        let mut plugin = activated(1, |params| {
            the_kick_alone(params);
            // SAFETY: exclusive test ownership; no process or GUI thread exists.
            unsafe {
                params.slots[0]
                    .model
                    ._internal_set_plain_value(i32::from(ModelId::CRASH_17.0));
                params.resample._internal_set_plain_value(true);
            }
        });
        let tail = render(&mut plugin, &[36]).tail.expect("a tail");
        let live = (7.0 * SAMPLE_RATE) as u32;
        let cap = (mxm_model_drums_dsp::capture::MAX_CAPTURE_SECONDS * SAMPLE_RATE) as u32;
        assert!(tail > live, "{tail} frames told, the live tail {live}");
        assert!(tail <= cap, "and no more than the capture: {tail} of {cap}");
    }

    /// Slot 1's kick alone, at Level unity, the other fifteen Off: a debug build captures it
    /// quickly.
    fn the_kick_alone(params: &MxmModelDrumsParams) {
        for (slot, params) in params.slots.iter().enumerate() {
            // SAFETY: exclusive test ownership; no process or GUI thread exists.
            unsafe {
                if slot == 0 {
                    params.level._internal_set_plain_value(1.0);
                } else {
                    params.model._internal_set_plain_value(0);
                }
            }
        }
    }

    /// Resample engaged when the plugin activates plays the capture from the first callback: a
    /// Kit hit is the capture at its velocity's level, through Pan's centre.
    #[test]
    fn resample_engaged_at_activation_plays_the_capture() {
        let mut plugin = activated(1, |params| {
            the_kick_alone(params);
            // SAFETY: as above.
            unsafe { params.resample._internal_set_plain_value(true) };
        });
        assert!(plugin.engine.is_frozen(), "activation captured it");
        let kit = mxm_model_drums_dsp::capture::capture_kit(
            &capture_patches(&plugin.params),
            SAMPLE_RATE,
            plugin.library(),
        )
        .expect("a kit");
        let rendered = render(&mut plugin, &[36]);
        let gain = mxm_model_drums_dsp::capture::velocity_gain(ModelId::KICK_24_OPEN, 0.8);
        let centre = std::f32::consts::FRAC_PI_4.cos();
        let captured = kit.slot(0).samples();
        assert!(
            captured.iter().any(|v| v.abs() > 0.01),
            "the capture sounds"
        );
        for (got, want) in rendered.main[0].iter().zip(captured) {
            let want = want * gain * centre;
            assert!((got - want).abs() <= 1e-6, "{got} not {want}");
        }
    }

    /// **A reactivation at the same rate captures a patch that moved** (the review's second
    /// finding: a state restored between two activations), and keeps the kit of one that did not.
    #[test]
    fn a_same_rate_reactivation_captures_a_changed_patch() {
        let mut plugin = activated(1, |params| {
            the_kick_alone(params);
            // SAFETY: exclusive test ownership; no process or GUI thread exists.
            unsafe { params.resample._internal_set_plain_value(true) };
        });
        let first = plugin
            .telemetry
            .signals
            .frozen()
            .expect("frozen at activation");
        let heard = |plugin: &MxmModelDrums| {
            let engagement = plugin.telemetry.signals.frozen().expect("frozen");
            plugin
                .resample
                .gate
                .heard_for(engagement)
                .expect("remembered")
                .patches[0]
                .model
        };
        assert_eq!(heard(&plugin), ModelId::KICK_24_OPEN);
        let reactivate = |plugin: &mut MxmModelDrums| {
            assert!(plugin.activate(
                &MxmModelDrums::AUDIO_IO_LAYOUTS[1],
                &BufferConfig {
                    sample_rate: SAMPLE_RATE,
                    min_buffer_size: Some(1),
                    max_buffer_size: 4096,
                    process_mode: ProcessMode::Realtime,
                },
                &mut Activation,
            ));
        };
        reactivate(&mut plugin);
        let second = plugin.telemetry.signals.frozen().expect("still frozen");
        assert_ne!(second, first, "the kit is this engage's now");
        assert_eq!(
            heard(&plugin),
            ModelId::KICK_24_OPEN,
            "the unchanged patch's, kept"
        );

        // SAFETY: as above.
        unsafe {
            plugin.params.slots[0]
                .model
                ._internal_set_plain_value(i32::from(ModelId::SNARE_14_A.0));
        }
        reactivate(&mut plugin);
        assert_eq!(
            heard(&plugin),
            ModelId::SNARE_14_A,
            "the changed patch captured again"
        );
        let kit = mxm_model_drums_dsp::capture::capture_kit(
            &capture_patches(&plugin.params),
            SAMPLE_RATE,
            plugin.library(),
        )
        .expect("a kit");
        let rendered = render(&mut plugin, &[36]);
        let gain = mxm_model_drums_dsp::capture::velocity_gain(ModelId::SNARE_14_A, 0.8);
        let centre = std::f32::consts::FRAC_PI_4.cos();
        for (got, want) in rendered.main[0].iter().zip(kit.slot(0).samples()) {
            let want = want * gain * centre;
            assert!((got - want).abs() <= 1e-6, "{got} not {want}");
        }
    }

    /// **A kit from an earlier engage is never installed** (the drum machine's test): engaged, a
    /// kit lands for the patch as it was; off, an edit and on again before `process` takes it, and
    /// it is refused, the new engage asks for the edited patch, and only its answer installs.
    #[test]
    fn a_kit_from_an_earlier_engage_is_never_installed() {
        let mut plugin = activated(1, the_kick_alone);
        // Stopped and joined: this test stands in for it.
        plugin.resample.worker = None;
        // SAFETY: exclusive test ownership; no process or GUI thread exists.
        unsafe { plugin.params.resample._internal_set_plain_value(true) };
        render(&mut plugin, &[]);
        let first = plugin
            .telemetry
            .signals
            .take_capture_request()
            .expect("the engage asked");
        let old = mxm_model_drums_dsp::capture::capture_kit(
            &capture_patches(&plugin.params),
            first.sample_rate,
            plugin.library(),
        )
        .expect("a kit");
        plugin
            .resample
            .bank
            .publish(old.answering(first.engagement));

        // SAFETY: as above.
        unsafe { plugin.params.resample._internal_set_plain_value(false) };
        render(&mut plugin, &[]);
        // SAFETY: as above.
        unsafe {
            plugin.params.slots[0]
                .model
                ._internal_set_plain_value(i32::from(ModelId::SNARE_14_A.0));
            plugin.params.resample._internal_set_plain_value(true);
        }
        render(&mut plugin, &[]);
        assert!(
            !plugin.engine.is_frozen(),
            "the old patch's kit was installed"
        );
        let second = plugin
            .telemetry
            .signals
            .take_capture_request()
            .expect("the new engage asked for the edited patch");
        assert_ne!(second.engagement, first.engagement);

        // Stand in for the worker, which frees what was retired before it renders.
        plugin.resample.bank.drain();
        let new = mxm_model_drums_dsp::capture::capture_kit(
            &capture_patches(&plugin.params),
            second.sample_rate,
            plugin.library(),
        )
        .expect("a kit");
        plugin
            .resample
            .bank
            .publish(new.answering(second.engagement));
        render(&mut plugin, &[]);
        assert!(plugin.engine.is_frozen(), "the edited patch's kit installs");
    }

    /// **One capture per engage**: editing while frozen asks for no render (installing one cuts
    /// every hit, so a knob sweep would crackle through the kit); off and on again does.
    #[test]
    fn an_edit_while_frozen_renders_nothing_at_all() {
        let mut plugin = activated(1, |params| {
            the_kick_alone(params);
            // SAFETY: exclusive test ownership; no process or GUI thread exists.
            unsafe { params.resample._internal_set_plain_value(true) };
        });
        assert!(plugin.engine.is_frozen(), "activation captured it");
        plugin.resample.worker = None;
        let _ = plugin.telemetry.signals.take_capture_request();
        for step in 0..4 {
            // SAFETY: as above.
            unsafe {
                let controls = plugin.params.slots[0].controls.all();
                controls[1]._internal_set_plain_value(-1.0 + 0.5 * step as f32);
                controls[2]._internal_set_plain_value(0.25 * step as f32);
            }
            render(&mut plugin, &[36]);
            assert_eq!(
                plugin.telemetry.signals.take_capture_request(),
                None,
                "step {step} asked for a re-render while frozen"
            );
        }
        // SAFETY: as above.
        unsafe { plugin.params.resample._internal_set_plain_value(false) };
        render(&mut plugin, &[]);
        assert!(!plugin.engine.is_frozen(), "disengaging is immediate");
        // SAFETY: as above.
        unsafe { plugin.params.resample._internal_set_plain_value(true) };
        render(&mut plugin, &[]);
        assert_eq!(
            plugin
                .telemetry
                .signals
                .take_capture_request()
                .map(|request| request.sample_rate),
            Some(SAMPLE_RATE),
            "re-engaging is what picks the edits up"
        );
    }

    /// A slot set to the snare plays the snare's reference through `process()`, at Level unity.
    #[test]
    fn a_kit_hit_through_process_is_the_reference_snare() {
        let mut plugin = activated(1, |params| {
            // SAFETY: exclusive test ownership.
            unsafe {
                params.slots[0].model._internal_set_plain_value(i32::from(
                    mxm_model_drums_dsp::engine::ModelId::TWF_SNARE.0,
                ));
                params.slots[0].level._internal_set_plain_value(1.0);
            }
        });
        let rendered = render(&mut plugin, &[36]);
        let mut snare = mxm_model_drums_dsp::SynthKick::new(
            mxm_model_drums_dsp::twf_snare::reference(),
            f64::from(SAMPLE_RATE),
        );
        snare.strike(f64::from(0.8f32));
        let mut want = vec![0.0f32; FRAMES];
        snare.render(&mut want);
        let centre = std::f32::consts::FRAC_PI_4.cos();
        for (got, want) in rendered.main[0].iter().zip(&want) {
            assert!(
                (got - want * centre).abs() <= 1e-6,
                "{got} not {}",
                want * centre
            );
        }
    }

    #[test]
    fn master_mute_and_solo_act_on_individual_ports() {
        let (first, second) = (port_for(0), port_for(1));
        let unity = render(&mut activated(0, |_| {}), &[36]).individual[first].clone();
        assert!(!silent(&unity));
        let halved = render(
            &mut activated(0, |params| {
                // SAFETY: exclusive test ownership.
                unsafe { params.master._internal_set_plain_value(0.5) };
            }),
            &[36],
        );
        for (half, full) in halved.individual[first].iter().zip(&unity) {
            assert!((half - 0.5 * full).abs() <= 1.0e-7 * full.abs().max(1.0));
        }
        let muted = render(
            &mut activated(0, |params| {
                // SAFETY: exclusive test ownership.
                unsafe { params.slots[0].mute._internal_set_plain_value(true) };
            }),
            &[36, 37],
        );
        assert!(silent(&muted.individual[first]));
        assert!(!silent(&muted.individual[second]));
        let soloed = render(
            &mut activated(0, |params| {
                // SAFETY: exclusive test ownership.
                unsafe { params.slots[1].solo._internal_set_plain_value(true) };
            }),
            &[36, 37],
        );
        assert!(silent(&soloed.individual[first]));
        assert!(!silent(&soloed.individual[second]));
    }

    /// **Resting is exact** (the idle floor, 2026-11-04): buffers long enough for a silent engine to
    /// rest render what never rests: one-frame buffers each carrying a controller message nothing
    /// reads, so that every sample is an event's. Routed hits, choked, and silences, through one of
    /// which every smoothed parameter glides to a new value.
    #[test]
    fn a_silent_kit_rests_what_rendering_every_sample_makes() {
        use nice_plug::params::internals::ParamPtr;
        use params::{LfoShapeChoice, SourceChoice};
        let configure = |params: &MxmModelDrumsParams| {
            let level = RouteTarget::Level.index() as i32;
            let tune = RouteTarget::Control(1).index() as i32;
            let routes = [
                (0, SourceChoice::Lfo1, level, -0.4),
                (2, SourceChoice::Lfo3, tune, 0.5),
            ];
            for (slot, source, target, amount) in routes {
                let route = params.slots[slot].routes.all()[0];
                // SAFETY: exclusive test ownership; no process or GUI thread exists.
                unsafe {
                    route.source._internal_set_plain_value(source);
                    route.target._internal_set_plain_value(target);
                    route.amount._internal_set_plain_value(amount);
                }
            }
            // A sample and hold fast enough to draw in every silence, read by slot 2's next hit.
            // SAFETY: as above.
            unsafe {
                params
                    .lfo3_shape
                    ._internal_set_plain_value(LfoShapeChoice::SampleHold);
                params.lfo3_rate._internal_set_plain_value(17.0);
            }
        };
        let glide = |plugin: &MxmModelDrums| {
            for (_, ptr, _) in plugin.params.param_map() {
                if let ParamPtr::FloatParam(param) = ptr {
                    // SAFETY: as above; the pointer is the plugin's own parameter.
                    unsafe {
                        let param = &*param;
                        let moved = (param.unmodulated_normalized_value() + 0.37).fract();
                        param._internal_set_normalized_value(moved);
                        param._internal_update_smoother(SAMPLE_RATE, false);
                    }
                }
            }
        };
        let hits: &[u8] = &[36, 37, 38, 39];
        // Notes, frames, whether every smoothed parameter starts gliding first, and whether every
        // slot is choked after.
        let steps: [(&[u8], usize, bool, bool); 5] = [
            (hits, 3_000, false, true),
            (&[], 12_000, false, false),
            (&[], 12_000, true, false),
            (hits, 3_000, false, true),
            (&[], 6_000, false, false),
        ];
        let play = |rests: bool| {
            let mut plugin = activated(0, configure);
            let mut bits = Vec::new();
            for (step, &(notes, frames, glides, chokes)) in steps.iter().enumerate() {
                if glides {
                    glide(&plugin);
                    assert!(!plugin.settled(), "the glide is under way");
                }
                let mut done = 0;
                while done < frames {
                    let n = if rests { 512.min(frames - done) } else { 1 };
                    let mut events: VecDeque<NoteEvent<()>> = if done == 0 {
                        notes
                            .iter()
                            .map(|&note| NoteEvent::NoteOn {
                                timing: 0,
                                voice_id: VoiceID::Wildcard,
                                channel: Channel::Number(0),
                                key: Key::Number(note),
                                velocity: 0.8,
                            })
                            .collect()
                    } else {
                        VecDeque::new()
                    };
                    if !rests {
                        events.push_back(NoteEvent::MidiCC {
                            timing: 0,
                            channel: 0,
                            cc: 3,
                            value: 0.5,
                        });
                    }
                    let rendered = render_events(&mut plugin, events, n);
                    for i in 0..n {
                        bits.push(rendered.main[0][i].to_bits());
                        bits.push(rendered.main[1][i].to_bits());
                        bits.extend(rendered.individual.iter().map(|port| port[i].to_bits()));
                    }
                    done += n;
                }
                if chokes {
                    for slot in 0..SLOT_COUNT {
                        plugin.engine.choke(slot);
                    }
                }
                if step == 1 {
                    // The silence the resting side rests: settled, and nothing sounding.
                    assert!(plugin.settled(), "settled");
                    assert!(!plugin.engine.is_active(), "silent");
                }
            }
            bits
        };
        assert!(
            play(false) == play(true),
            "resting changed what the instrument renders"
        );
    }

    /// `settled` sees every smoother a sample reads: a parameter gliding alone either moves the next
    /// sample's patches, modulation or Master, and then the kit is not settled, or it moves none.
    #[test]
    fn a_parameter_gliding_where_a_sample_reads_keeps_the_kit_from_resting() {
        use nice_plug::params::internals::ParamPtr;
        let mut plugin = activated(1, |_| {});
        let mut read = 0;
        for (id, ptr, _) in plugin.params.param_map() {
            let ParamPtr::FloatParam(param) = ptr else {
                continue;
            };
            assert!(plugin.settled(), "settled before {id} glides");
            // SAFETY: exclusive test ownership; the pointer is the plugin's own parameter.
            let param = unsafe { &*param };
            let moved = (param.unmodulated_normalized_value() + 0.37).fract();
            // SAFETY: as above.
            unsafe {
                param._internal_set_normalized_value(moved);
                param._internal_update_smoother(SAMPLE_RATE, false);
            }
            let settled = plugin.settled();
            let first = format!("{:?}", (plugin.next_frame(), plugin.patches));
            let second = format!("{:?}", (plugin.next_frame(), plugin.patches));
            if first != second {
                read += 1;
                assert!(!settled, "{id} glides where `settled` does not look");
            }
            // SAFETY: as above. Settled at its new value, for the next parameter.
            unsafe { param._internal_update_smoother(SAMPLE_RATE, true) };
        }
        assert!(
            read > SLOT_COUNT * 5,
            "only {read} smoothers moved a sample"
        );
    }
}

/// What a player reads — on hover in the editor, and in a host's plugin browser — speaks to the
/// player about the sound, never about the machine or the code (`mxm_plugin_test::hover_text`).
#[cfg(test)]
mod speaks_to_the_player {
    #[test]
    fn hover_text() {
        mxm_plugin_test::hover_text::speaks_to_the_player(env!("CARGO_MANIFEST_DIR"));
    }

    #[test]
    fn host_description() {
        mxm_plugin_test::hover_text::host_description_speaks_to_the_player(env!(
            "CARGO_MANIFEST_DIR"
        ));
    }
}
