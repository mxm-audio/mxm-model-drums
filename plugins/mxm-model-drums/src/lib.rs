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

pub mod editor;
pub mod params;
pub mod preset;
pub mod telemetry;

use std::sync::Arc;

use mxm_model_drums_dsp::SLOT_COUNT;
use mxm_model_drums_dsp::engine::{
    CHOKE_GROUP_MAX, Engine, ModulationPatch, RouteTarget, SlotPatch, TriggerGroup,
};
use mxm_part_routing::{
    Destination, FixedChannelCollision, MonophonicArbitrator, NoteAddress, NoteCandidate,
    NoteOwner, PartAssignment, assignment_matches, claimed_channels,
};
use nice_plug::midi::{Channel, Key, VoiceID};
use nice_plug::prelude::*;

use params::MxmModelDrumsParams;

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
    bend: [f32; NUM_CHANNELS],
    wheel: [f32; NUM_CHANNELS],
    pressure: [f32; NUM_CHANNELS],
    slot_channel: [u8; SLOT_COUNT],
    tuning: [f32; SLOT_COUNT],
    chromatic_pitch: [f32; SLOT_COUNT],
    /// The note that owns each slot's current hit. It addresses the hit until choke, retrigger or
    /// panic, so a NoteChoke still finds a one-shot tail after its note was released.
    owner: [Option<NoteOwner>; SLOT_COUNT],
    /// Whether per-note expression still follows `owner`. NoteOff and CC123 end this, not the hit.
    owns_expression: [bool; SLOT_COUNT],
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
}

impl Default for MxmModelDrums {
    fn default() -> Self {
        Self {
            params: Arc::new(MxmModelDrumsParams::default()),
            engine: Box::new(Engine::new()),
            sample_rate: 48_000.0,
            bend: [0.0; NUM_CHANNELS],
            wheel: [0.0; NUM_CHANNELS],
            pressure: [0.0; NUM_CHANNELS],
            slot_channel: [0; SLOT_COUNT],
            tuning: [0.0; SLOT_COUNT],
            chromatic_pitch: [0.0; SLOT_COUNT],
            owner: [None; SLOT_COUNT],
            owns_expression: [false; SLOT_COUNT],
            multi_output: false,
            patches: [SlotPatch::default(); SLOT_COUNT],
            audible: [true; SLOT_COUNT],
            destinations: [Destination::Main; SLOT_COUNT],
            telemetry: telemetry::Telemetry::shared(),
            synced_lfo_hz: [None; 3],
            dev_cc: std::env::var_os(DEV_CC_ENV).is_some(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum PartEvent {
    Off(NoteAddress),
    Choke(NoteAddress),
    Tuning {
        address: NoteAddress,
        semitones: f32,
    },
}

#[derive(Debug, Clone, Copy)]
struct EventGroup {
    note_ons: MonophonicArbitrator<MAX_GROUP_NOTE_EVENTS>,
    events: [Option<PartEvent>; MAX_GROUP_NOTE_EVENTS],
    local_count: usize,
    /// More releases, chokes and tunings arrived than `events` holds.
    local_overflow: bool,
    /// Any NoteChoke arrived, whether or not it was stored.
    any_choke: bool,
    panic: bool,
    all_notes_off: bool,
    bend: [Option<f32>; NUM_CHANNELS],
    wheel: [Option<f32>; NUM_CHANNELS],
    pressure: [Option<f32>; NUM_CHANNELS],
}

impl EventGroup {
    fn new() -> Self {
        Self {
            note_ons: MonophonicArbitrator::new(),
            events: [None; MAX_GROUP_NOTE_EVENTS],
            local_count: 0,
            local_overflow: false,
            any_choke: false,
            panic: false,
            all_notes_off: false,
            bend: [None; NUM_CHANNELS],
            wheel: [None; NUM_CHANNELS],
            pressure: [None; NUM_CHANNELS],
        }
    }

    fn push_note_on(&mut self, candidate: NoteCandidate) {
        // A same-sample NoteOn flood is panic rather than a chord whose winner depends on which
        // event crossed the bound.
        if !self.note_ons.push(candidate) {
            self.panic = true;
        }
    }

    /// Stores a release, choke or tuning. Past capacity only the flags remain, and
    /// `resolve_events` replaces the group's local events with a superset no host order can change.
    fn push_local(&mut self, event: PartEvent) {
        self.any_choke |= matches!(event, PartEvent::Choke(_));
        if self.local_count < MAX_GROUP_NOTE_EVENTS {
            self.events[self.local_count] = Some(event);
            self.local_count += 1;
        } else {
            self.local_overflow = true;
        }
    }

    fn local_events(&self) -> impl Iterator<Item = PartEvent> + '_ {
        self.events[..self.local_count].iter().flatten().copied()
    }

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
                self.push_note_on(NoteCandidate {
                    owner: NoteOwner {
                        channel,
                        key: note,
                        note_id: voice_id,
                    },
                    strike: velocity.clamp(0.0, 1.0),
                });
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
                self.push_local(PartEvent::Off(note_address(channel, note, voice_id)));
            }
            NoteEvent::Choke {
                voice_id,
                channel,
                key,
                ..
            } => {
                let (voice_id, channel, note) = legacy_note(voice_id, channel, key);
                self.push_local(PartEvent::Choke(note_address(channel, note, voice_id)));
            }
            NoteEvent::PolyTuning {
                voice_id,
                channel,
                key,
                tuning,
                ..
            } if tuning.is_finite() => {
                let (voice_id, channel, note) = legacy_note(voice_id, channel, key);
                self.push_local(PartEvent::Tuning {
                    address: note_address(channel, note, voice_id),
                    semitones: tuning.clamp(-48.0, 48.0),
                });
            }
            NoteEvent::MidiPitchBend { channel, value, .. } if value.is_finite() => {
                self.bend[channel as usize % NUM_CHANNELS] =
                    Some((2.0 * (value - 0.5)).clamp(-1.0, 1.0));
            }
            NoteEvent::MidiChannelPressure {
                channel, pressure, ..
            } if pressure.is_finite() => {
                self.pressure[channel as usize % NUM_CHANNELS] = Some(pressure.clamp(0.0, 1.0));
            }
            NoteEvent::MidiCC {
                channel,
                cc: 1,
                value,
                ..
            } if value.is_finite() => {
                self.wheel[channel as usize % NUM_CHANNELS] = Some(value.clamp(0.0, 1.0));
            }
            NoteEvent::MidiCC { cc, .. } if cc == control_change::ALL_SOUND_OFF => {
                self.panic = true
            }
            NoteEvent::MidiCC { cc, .. } if cc == control_change::ALL_NOTES_OFF => {
                self.all_notes_off = true
            }
            _ => {}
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
        // group becomes panic; otherwise every owner releases expression and no tuning applies.
        let overflow = events.local_overflow;
        if events.panic || (overflow && events.any_choke) {
            self.bend = [0.0; NUM_CHANNELS];
            self.wheel = [0.0; NUM_CHANNELS];
            self.pressure = [0.0; NUM_CHANNELS];
            self.tuning = [0.0; SLOT_COUNT];
            self.chromatic_pitch = [0.0; SLOT_COUNT];
            self.owner = [None; SLOT_COUNT];
            self.owns_expression = [false; SLOT_COUNT];
            return ResolvedEvents {
                triggers: TriggerGroup::new(),
                chokes: u16::MAX,
                panic: true,
            };
        }

        for channel in 0..NUM_CHANNELS {
            if let Some(value) = events.bend[channel] {
                self.bend[channel] = value;
            }
            if let Some(value) = events.wheel[channel] {
                self.wheel[channel] = value;
            }
            if let Some(value) = events.pressure[channel] {
                self.pressure[channel] = value;
            }
        }

        let assignments = self.midi_assignments();
        let claimed = claimed_channels(&assignments);
        let release_all = events.all_notes_off || overflow;
        // A same-offset choke removes every NoteOn it matches before any slot arbitrates.
        let mut strikes = events.note_ons;
        if events.any_choke {
            strikes.retain(|owner| {
                !events.local_events().any(
                    |event| matches!(event, PartEvent::Choke(address) if address.matches(owner)),
                )
            });
        }
        let mut resolved = ResolvedEvents {
            triggers: TriggerGroup::new(),
            chokes: 0,
            panic: false,
        };

        for (slot, &assignment) in assignments.iter().enumerate() {
            let accepts_owner = |owner: NoteOwner| {
                assignment_matches(
                    assignment,
                    mxm_model_drums_dsp::FIRST_NOTE + slot as u8,
                    owner,
                    claimed,
                    FixedChannelCollision::ExcludeClaimed,
                )
            };

            // The stored owner is matched on its own terms, not through the current assignment:
            // reassigning a slot's channel while its tail rings must not strand that note.
            if let Some(owner) = self.owner[slot] {
                let (mut choked, mut released, mut tuning) = (false, false, None);
                for event in events.local_events() {
                    match event {
                        PartEvent::Choke(address) if address.matches(owner) => choked = true,
                        PartEvent::Off(address) if address.matches(owner) => released = true,
                        PartEvent::Tuning { address, semitones }
                            if !overflow && address.matches(owner) =>
                        {
                            tuning = Some(semitones);
                        }
                        _ => {}
                    }
                }
                // Reduced, not replayed, so host order cannot matter.
                if choked {
                    resolved.chokes |= 1 << slot;
                    self.owner[slot] = None;
                    self.owns_expression[slot] = false;
                    self.tuning[slot] = 0.0;
                } else {
                    if let Some(semitones) = tuning.filter(|_| self.owns_expression[slot]) {
                        self.tuning[slot] = semitones;
                    }
                    if released {
                        self.owns_expression[slot] = false;
                    }
                }
            }
            if release_all {
                self.owns_expression[slot] = false;
            }

            let winner = strikes.resolve(
                accepts_owner,
                // A total order, so host order never picks the owner.
                |candidate, current| {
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
                },
                // A hit is its own velocity: the winner's (the drum machine's, owner 2026-09-20).
                f32::max,
            );

            if let Some(winner) = winner {
                let owner = winner.owner;
                self.owner[slot] = Some(owner);
                self.owns_expression[slot] = true;
                self.slot_channel[slot] = owner.channel;
                self.chromatic_pitch[slot] = if assignment == PartAssignment::FixedNote {
                    0.0
                } else {
                    f32::from(owner.key) - CHROMATIC_REFERENCE_KEY
                };
                self.tuning[slot] = 0.0;
                for event in events.local_events().filter(|_| !overflow) {
                    if let PartEvent::Tuning { address, semitones } = event
                        && address.matches(owner)
                    {
                        self.tuning[slot] = semitones;
                    }
                }
                resolved.triggers.push(slot, winner.owner_strike);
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
            let channel = self.slot_channel[index] as usize % NUM_CHANNELS;
            patch.pitch =
                (self.chromatic_pitch[index] + 2.0 * self.bend[channel] + self.tuning[index])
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
                self.wheel[self.slot_channel[slot] as usize % NUM_CHANNELS]
            }),
            pressure: std::array::from_fn(|slot| {
                self.pressure[self.slot_channel[slot] as usize % NUM_CHANNELS]
            }),
        };
        (modulation, self.params.master.smoothed.next())
    }

    fn handle_developer_event(&self, event: NoteEvent<()>) {
        if !self.dev_cc {
            return;
        }
        if let NoteEvent::MidiCC { cc, value, .. } = event {
            let raw = (value.clamp(0.0, 1.0) * 127.0).round() as u8;
            match cc {
                DEV_VIEW_CC => self.telemetry.request_view(raw),
                DEV_BROWSER_CC => self.telemetry.request_browser(raw >= 64),
                DEV_THEME_CC => self.telemetry.request_theme(raw),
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
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(self.params.clone(), self.telemetry.clone())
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
        self.multi_output = audio_io_layout.aux_output_ports.len() == SLOT_COUNT;
        // Rebuilds the voices at the rate, the tables shared: here, never in `process`.
        self.engine.set_sample_rate(self.sample_rate);
        self.engine.reset();
        self.engine
            .reset_output_destinations(&self.output_destinations());
        true
    }

    fn reset(&mut self) {
        self.engine.reset();
        self.bend = [0.0; NUM_CHANNELS];
        self.wheel = [0.0; NUM_CHANNELS];
        self.pressure = [0.0; NUM_CHANNELS];
        self.slot_channel = [0; SLOT_COUNT];
        self.tuning = [0.0; SLOT_COUNT];
        self.chromatic_pitch = [0.0; SLOT_COUNT];
        self.owner = [None; SLOT_COUNT];
        self.owns_expression = [false; SLOT_COUNT];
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
        let mut next_event = context.next_event();

        for block_start in (0..samples).step_by(INTERNAL_BLOCK) {
            self.refresh_block();
            let block_end = (block_start + INTERNAL_BLOCK).min(samples);
            let mut block_peak = 0.0_f32;

            let mut index = block_start;
            while index < block_end {
                // Collect and resolve only at event offsets: an event-free sample changes no
                // ownership, so it does not pay for the bounded group.
                let events = if next_event.is_some_and(|event| event.timing() as usize <= index) {
                    let mut events = EventGroup::new();
                    while let Some(event) = next_event {
                        if event.timing() as usize > index {
                            break;
                        }
                        self.handle_developer_event(event);
                        events.collect(event);
                        next_event = context.next_event();
                    }
                    let resolved = self.resolve_events(&events);
                    self.refresh_strikes();
                    Some(resolved)
                } else {
                    None
                };

                let (modulation, master) = self.next_frame();
                if let Some(events) = events {
                    self.apply_events(&modulation, events);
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

            self.telemetry.publish_peak(block_peak);
            self.telemetry
                .publish_slot_peaks(self.engine.take_slot_peaks());
        }

        if self.engine.is_active() {
            ProcessStatus::Tail((7.0 * self.sample_rate).min(u32::MAX as f32) as u32)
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
}

nice_export_clap!(MxmModelDrums);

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
        assert_eq!(plugin.telemetry.take_view_request(), None);
        assert_eq!(plugin.telemetry.take_browser_request(), None);
        assert_eq!(plugin.telemetry.take_theme_request(), None);
        plugin.dev_cc = true;
        for (number, value) in requests {
            plugin.handle_developer_event(cc(number, value));
        }
        assert!(plugin.telemetry.take_view_request().is_some());
        assert_eq!(plugin.telemetry.take_browser_request(), Some(true));
        assert!(plugin.telemetry.take_theme_request().is_some());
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
        assert!(!kit.owns_expression[0]);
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
        fn execute(&self, _task: ()) {}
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
        fn execute_background(&self, _task: ()) {}
        fn execute_gui(&self, _task: ()) {}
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
    }

    fn silent(samples: &[f32]) -> bool {
        samples.iter().all(|sample| *sample == 0.0)
    }

    /// One `process()` call of `FRAMES`, striking Kit `notes` at sample 0.
    fn render(plugin: &mut MxmModelDrums, notes: &[u8]) -> Rendered {
        let ports = if plugin.multi_output { SLOT_COUNT } else { 0 };
        let mut left = vec![0.0_f32; FRAMES];
        let mut right = vec![0.0_f32; FRAMES];
        let mut individual = vec![vec![0.0_f32; FRAMES]; ports];
        {
            let mut main = Buffer::default();
            // SAFETY: the slices outlive the buffers, which are dropped at the end of this block.
            unsafe {
                main.set_slices(FRAMES, |channels| {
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
                        buffer.set_slices(FRAMES, move |channels| {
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
            plugin.process(
                &mut main,
                &mut aux,
                &mut Events {
                    transport: Transport::new(SAMPLE_RATE),
                    events,
                },
            );
        }
        Rendered {
            main: [left, right],
            individual,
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

    /// Init through `process()` is the Ringing kick's reference: a Kit hit on the stereo layout, at
    /// Level and Master unity and centred, is the lone voice times the pan law's centre.
    #[test]
    fn a_kit_hit_through_process_is_the_reference_kick() {
        let mut plugin = activated(1, |_| {});
        let rendered = render(&mut plugin, &[36]);
        let mut kick = mxm_model_drums_dsp::SynthKick::new(
            mxm_model_drums_dsp::ringing_kick::reference(),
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

    /// A slot set to the snare plays the snare's reference through `process()`.
    #[test]
    fn a_kit_hit_through_process_is_the_reference_snare() {
        let mut plugin = activated(1, |params| {
            // SAFETY: exclusive test ownership.
            unsafe {
                params.slots[0].model._internal_set_plain_value(i32::from(
                    mxm_model_drums_dsp::engine::ModelId::TWF_SNARE.0,
                ));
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
