//! The reflowing editor, after `mxm-drum-machine`'s (`docs/briefs/mxm-model-drums.md` §4–§10): the
//! sixteen slots, the kit LFOs, and the selected slot's model, its controls under the model's own
//! names with each control's routes beneath it, and its output.
//!
//! **The panel shows the model's names; the host its general ones** (the owner, 2026-09-30). A knob
//! reads in the model's own units — semitones, decibels, times the reference — taken from the
//! model's mapping itself (each model's `reading`), while the host and typed entry keep the
//! parameter's general percentage.

pub mod binding;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use egui::Ui;
use mxm_model_drums_dsp::engine::{MODELS, ModelId, ROUTES, RouteTarget};
use mxm_model_drums_dsp::model::{CONTROLS, Reading};
use mxm_model_drums_dsp::{SLOT_COUNT, SynthKick};
use mxm_model_drums_dsp::{damped_kick, kit, ringing_kick, twf_snare};
use mxm_ui::control::{self, ParamView, Size, Steps, Wave, Wheel};
use mxm_ui::space::{MIN_TARGET, SPACE_2, SPACE_3, SPACE_5};
use mxm_ui::theme::Tokens;
use mxm_ui::tree::{
    self, Height, Kind, Node, group, leaf, pad, pad_all, row_gap, stack, stack_gap,
};
use nice_plug::context::gui::GuiContext;
use nice_plug::prelude::*;

use self::binding::{
    Bound, ErasedParam, selector as bound_selector, set_together,
    toggle_compact as bound_toggle_compact,
};
use crate::params::{
    AVAILABLE_MODELS, MxmModelDrumsParams, RouteParams, SlotParams, SourceChoice, at, available,
    slot_ids,
};
use crate::telemetry::Telemetry;

pub use mxm_preset::PresetUi;

/// The opening size: the quarter-4K budget, hugged. **Measured** by
/// `the_opening_size_is_the_budget_hugged`, which fails with the size it should be.
const REFERENCE: (u32, u32) = (1841, 783);
/// The smallest window this editor advertises: the widest card with the workspace's gutters, or
/// the app bar at its last compact step. **Measured** by the paging and bar checks.
const MINIMUM: (u32, u32) = (444, 320);

/// How much of the minimum window a card gets, once the workspace gutters are spent.
pub const MINIMUM_CARD_WIDTH: f32 = MINIMUM.0 as f32 - 2.0 * SPACE_5;
/// The keyboard cursor's card for the app bar's Master, outside the paging keys.
const MASTER_CARD: u64 = 64;
/// The same, for the app bar's Resample toggle.
const RESAMPLE_CARD: u64 = 65;
/// The rate a sample pack is written at, whatever the host is running.
///
/// Deliberately fixed, and not the host's: a pack is for a tracker or a groovebox, several of
/// which resample anything that is not 44.1 or 48 on import, and a folder whose rate depends on
/// whichever session happened to export it is a trap. `kit.txt` records it either way.
const PACK_SAMPLE_RATE: f32 = 48_000.0;
/// The text on the export half of the app bar's Resample pair.
///
/// Named once because the pair is sized from it: the label used to be shorter than the width the
/// pair reserved, and when it grew the button overflowed its allocation, wrapped the app bar and
/// cost the window 335 pt of height. Measuring the string is what stops that happening again.
const EXPORT_LABEL: &str = "Export samples";
/// The export's label while its folder dialog is open.
const EXPORT_CHOOSING: &str = "Choosing…";
/// The export's help, on the bar's button and on its row in the `…` menu alike.
const EXPORT_HELP: &str = "Choose a folder and write this kit into it as numbered 24-bit WAV one-shots, for a tracker or a sampler. Turn Resample on first, so you hear them before they leave.";
/// Why the export cannot be used, on both forms.
const EXPORT_DISABLED: &str = "Turn Resample on first: a pack is the samples you are hearing.";
/// Why the export cannot run at all: the capture thread did not start, on both forms.
const EXPORT_UNAVAILABLE: &str =
    "Resample cannot run here: the system would not start the thread that records the kit.";
/// Why the export waits, Resample on and its kit not yet installed, on both forms.
const EXPORT_CAPTURING: &str =
    "Resample is still recording the kit: a pack is the samples you are hearing.";
/// Resample's help, on the bar's toggle and on its row in the `…` menu alike.
const RESAMPLE_HELP: &str = "Plays every slot from a recording of itself, which costs far less; Tune and Decay still work. To change anything else, turn this off, edit, and turn it on again.";
/// The pair's rows in the app bar's `…` menu at the bar's last step ([`resample_menu_items`]).
const RESAMPLE_ITEM: usize = 0;
const EXPORT_ITEM: usize = 1;
/// The floor for each half of the Resample/Export pair, before either label is measured.
const RESAMPLE_MIN_WIDTH: f32 = 86.0;

/// How wide each half of the app-bar pair is drawn.
///
/// The widest of the two labels wins, so the two always match and neither ever overflows. It is
/// measured rather than guessed because mxm-kit's `crates/ui` (*The app bar*, in its `AGENTS.md`
/// and `NOTES.md`) requires a bar control to reserve its widest form — an under-reserved one does
/// not clip, it wraps the whole bar.
fn resample_pair_width(ui: &Ui, params: &MxmModelDrumsParams) -> f32 {
    let button = egui::TextStyle::Button.resolve(ui.style());
    let export = ui
        .painter()
        .layout_no_wrap(EXPORT_LABEL.to_owned(), button, egui::Color32::PLACEHOLDER)
        .size()
        .x;
    mxm_ui::control::toggle_min_width(ui, Param::name(&params.resample))
        .max(export + SPACE_5 * 2.0)
        .max(RESAMPLE_MIN_WIDTH)
}

/// The model button's minimum width in a slot row (the drum machine's: a name must read).
const SLOT_MODEL_MIN: f32 = 140.0;
/// The keys of the slots' name boxes in the keyboard cursor's registry, one a slot. Not
/// parameters: a name is the song's state (`crate::slot_names`).
pub const SLOT_NAME_KEYS: [&str; SLOT_COUNT] = [
    "slot_name_1",
    "slot_name_2",
    "slot_name_3",
    "slot_name_4",
    "slot_name_5",
    "slot_name_6",
    "slot_name_7",
    "slot_name_8",
    "slot_name_9",
    "slot_name_10",
    "slot_name_11",
    "slot_name_12",
    "slot_name_13",
    "slot_name_14",
    "slot_name_15",
    "slot_name_16",
];

/// The keys of the slots' model names in the keyboard cursor's registry, one a slot. Not
/// parameters: OPEN on one strikes its slot (`slot_row`).
pub const SLOT_MODEL_KEYS: [&str; SLOT_COUNT] = [
    "slot_model_1",
    "slot_model_2",
    "slot_model_3",
    "slot_model_4",
    "slot_model_5",
    "slot_model_6",
    "slot_model_7",
    "slot_model_8",
    "slot_model_9",
    "slot_model_10",
    "slot_model_11",
    "slot_model_12",
    "slot_model_13",
    "slot_model_14",
    "slot_model_15",
    "slot_model_16",
];

/// A slot row's frame margin, left and right.
const SLOT_MARGIN: f32 = 2.0;
/// The Model card's sound display is this tall and fills the card's width.
const SOUND_HEIGHT: f32 = 72.0;
/// The cards, in paging order (the brief's §6).
const TITLES: [&str; 9] = [
    "Slots 1–8",
    "Slots 9–16",
    "LFOs",
    "Model",
    "Strike",
    "Waveforms",
    "Noise",
    "Envelopes & tone",
    // The output stage ends the signal chain (design system §3.4), so it is the last card.
    "Output",
];
const PREVIEW_BINS: usize = 96;
const PREVIEW_SAMPLE_RATE: f64 = 48_000.0;
const PREVIEW_SECONDS: f64 = 2.0;
const PREVIEW_ATTACK_SECONDS: f64 = 0.080;
const PREVIEW_ATTACK_BINS: usize = 64;
/// The velocity the sound display strikes at: a firm hit, below the hardest, as the drum
/// machine's.
const PREVIEW_VELOCITY: f64 = 0.82;
/// Sound displays kept for reuse across frames and windows.
const PREVIEW_CACHE: usize = 8;

const OUTPUT_OPTIONS: [&str; 17] = [
    "L+R", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
];
const CHOKE_GROUP_OPTIONS: [&str; 17] = [
    "Off", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
];
/// The kit-wide output row's cells, in [`KitOutputs`] order.
const KIT_OUTPUT_OPTIONS: [&str; 2] = ["L+R", "Own outputs"];
/// The keyboard cursor's name for the kit-wide output row. Not a parameter id: the row writes the
/// sixteen `output_*` settings and stores nothing of its own.
const KIT_OUTPUTS_ID: &str = "outputs_all";
const MIDI_CHANNEL_OPTIONS: [&str; 17] = [
    "Kit", "Ch 1", "Ch 2", "Ch 3", "Ch 4", "Ch 5", "Ch 6", "Ch 7", "Ch 8", "Ch 9", "Ch 10",
    "Ch 11", "Ch 12", "Ch 13", "Ch 14", "Ch 15", "Ch 16",
];
/// The Model selector's painted label.
const MODEL_LABEL: &str = "Model";
/// The kit-wide output row's painted label.
const KIT_OUTPUTS_LABEL: &str = "All slots";

/// One of a model's controls on the panel: its name and what it does, in the player's words (the
/// brief's Appendix A).
struct ModelControl {
    name: &'static str,
    help: &'static str,
}

/// A model on the panel: its controls by number from 1, and which shaping card shows which, in rows
/// of at most three knobs (the cards' widths, and so the smallest window, stay the kick's).
struct Panel {
    controls: &'static [ModelControl],
    strike: &'static [&'static [usize]],
    waveforms: &'static [&'static [usize]],
    noise: &'static [&'static [usize]],
    tone: &'static [&'static [usize]],
    /// What control `k` reads at `c`, in the model's own unit.
    reading: fn(usize, f32) -> Reading,
}

/// The panel for a slot's model. A slot whose model this build does not play keeps the kick's,
/// disabled: a card's identity never depends on the slot.
fn model_panel(model: ModelId) -> &'static Panel {
    match model {
        ModelId::TWF_SNARE => &SNARE_PANEL,
        ModelId::DAMPED_KICK => &DAMPED_PANEL,
        id if id.0 >= ModelId::KICK_24_OPEN.0 && id.is_available() => &KIT_PANEL,
        _ => &KICK_PANEL,
    }
}

/// The number of the control `model`'s panel names `name`, if it has one: how the factory kits
/// name what they move (`preset::kits`).
#[cfg(test)]
pub(crate) fn control_number(model: ModelId, name: &str) -> Option<usize> {
    model_panel(model)
        .controls
        .iter()
        .position(|control| control.name == name)
        .map(|i| i + 1)
}

/// The name `model`'s panel gives control `k`, if it has one.
#[cfg(test)]
pub(crate) fn control_name(model: ModelId, k: usize) -> Option<&'static str> {
    model_panel(model)
        .controls
        .get(k.checked_sub(1)?)
        .map(|control| control.name)
}

/// What control `k` of `model` reads at `c`, in the panel's own unit; unused where the panel hides
/// it.
#[cfg(test)]
pub(crate) fn model_reading(model: ModelId, k: usize, c: f32) -> Reading {
    if shows(model, k) {
        (model_panel(model).reading)(k, c)
    } else {
        Reading::Unused
    }
}

/// Whether `model`'s panel shows control `k`: one of its knobs that the model plays. A control the
/// model ignores (`Model::ignores`) is hidden, the owner's word (2026-10-25: "Unused parameters
/// should be hidden").
fn shows(model: ModelId, k: usize) -> bool {
    let p = model_panel(model);
    [p.strike, p.waveforms, p.noise, p.tone]
        .iter()
        .any(|rows| rows.iter().any(|row| row.contains(&k)))
        && model
            .index()
            .is_none_or(|i| !MODELS[i].ignores.contains(&k))
}

/// Shaping card `index`'s (4–7) rows of knobs for `model`: its panel's rows without the controls
/// it hides, a row left empty dropped.
fn knobs(model: ModelId, index: usize) -> Vec<Vec<usize>> {
    let p = model_panel(model);
    let rows = match index {
        4 => p.strike,
        5 => p.waveforms,
        6 => p.noise,
        _ => p.tone,
    };
    rows.iter()
        .map(|row| {
            row.iter()
                .copied()
                .filter(|&k| shows(model, k))
                .collect::<Vec<_>>()
        })
        .filter(|row| !row.is_empty())
        .collect()
}

/// The cards a slot playing `model` shows, by their place in [`TITLES`]: all but a shaping card
/// whose every knob its model hides (the kit's Noise).
fn shown_cards(model: ModelId) -> Vec<usize> {
    (0..TITLES.len())
        .filter(|&index| !(4..=7).contains(&index) || !knobs(model, index).is_empty())
        .collect()
}

const KICK_PANEL: Panel = Panel {
    controls: &KICK,
    strike: &[&[1, 4, 14], &[6, 7, 5]],
    waveforms: &[&[8, 10, 12], &[9, 11, 13]],
    noise: &[&[15, 16]],
    tone: &[&[2, 3]],
    reading: ringing_kick::reading,
};

const SNARE_PANEL: Panel = Panel {
    controls: &SNARE,
    strike: &[&[1, 4], &[6, 7, 5]],
    waveforms: &[&[8, 10, 12], &[9, 11, 13], &[14, 15]],
    noise: &[&[16, 17], &[18, 19, 20]],
    tone: &[&[2, 3]],
    reading: twf_snare::reading,
};

const KIT_PANEL: Panel = Panel {
    controls: &KIT,
    strike: &[&[1, 4], &[6, 7, 5]],
    waveforms: &[&[8, 10, 12], &[9, 11, 13], &[14, 15]],
    noise: &[&[16]],
    tone: &[&[2, 3]],
    reading: kit::reading,
};

const DAMPED_PANEL: Panel = Panel {
    controls: &DAMPED,
    strike: &[&[1, 4], &[6, 7, 5]],
    waveforms: &[&[8, 10, 12], &[9, 11, 13], &[14, 15]],
    noise: &[&[16, 17]],
    tone: &[&[2, 3]],
    reading: damped_kick::reading,
};

/// The Ringing kick's sixteen controls, by number from 1.
const KICK: [ModelControl; 16] = [
    ModelControl {
        name: "Tune",
        help: "Tunes the whole drum, every ring with it, as a head's tension does.",
    },
    ModelControl {
        name: "Decay",
        help: "Shortens or lengthens the whole ring.",
    },
    ModelControl {
        name: "Tone",
        help: "Darkens or brightens the drum.",
    },
    ModelControl {
        name: "Attack",
        help: "How hard the beater lands: a faster rise and a louder contact.",
    },
    ModelControl {
        name: "Velocity",
        help: "How far a soft hit moves from a hard one: lower, darker, less beater. At the bottom only the level follows velocity.",
    },
    ModelControl {
        name: "Pitch drop",
        help: "How far the pitch falls when the drum is struck.",
    },
    ModelControl {
        name: "Pitch decay",
        help: "How quickly the falling pitch settles.",
    },
    ModelControl {
        name: "Body",
        help: "The drum's main tone.",
    },
    ModelControl {
        name: "Body decay",
        help: "How long the main tone rings.",
    },
    ModelControl {
        name: "Skin",
        help: "The second skin: the short tones of the strike.",
    },
    ModelControl {
        name: "Skin decay",
        help: "How long the second skin rings.",
    },
    ModelControl {
        name: "Ring",
        help: "The long ring under the drum.",
    },
    ModelControl {
        name: "Ring decay",
        help: "How long the long ring lasts.",
    },
    ModelControl {
        name: "Click",
        help: "The beater's tick.",
    },
    ModelControl {
        name: "Noise",
        help: "The ringing noise over the drum.",
    },
    ModelControl {
        name: "Noise decay",
        help: "How long the ringing noise lasts.",
    },
];

/// The Damped kick's seventeen controls, by number from 1: its four tables by their lives and the
/// noise.
const DAMPED: [ModelControl; 17] = [
    ModelControl {
        name: "Tune",
        help: "Tunes the whole drum, every ring with it, as a head's tension does.",
    },
    ModelControl {
        name: "Decay",
        help: "Shortens or lengthens the whole ring.",
    },
    ModelControl {
        name: "Tone",
        help: "Darkens or brightens the drum.",
    },
    ModelControl {
        name: "Attack",
        help: "How hard the beater lands: a faster rise and a louder contact.",
    },
    ModelControl {
        name: "Velocity",
        help: "How far a soft hit moves from a hard one: rounder and darker, and more damped at a medium hit. At the bottom only the level follows velocity.",
    },
    ModelControl {
        name: "Pitch drop",
        help: "How far the pitch falls when the drum is struck.",
    },
    ModelControl {
        name: "Pitch decay",
        help: "How quickly the falling pitch settles.",
    },
    ModelControl {
        name: "Body",
        help: "The drum's main tone.",
    },
    ModelControl {
        name: "Body decay",
        help: "How long the main tone rings.",
    },
    ModelControl {
        name: "Overtone",
        help: "The tone an octave above the body.",
    },
    ModelControl {
        name: "Overtone decay",
        help: "How long the overtone rings.",
    },
    ModelControl {
        name: "Sub",
        help: "The beater's low push under the body.",
    },
    ModelControl {
        name: "Sub decay",
        help: "How long the low push lasts.",
    },
    ModelControl {
        name: "Ring",
        help: "The shell's ring around the drum.",
    },
    ModelControl {
        name: "Ring decay",
        help: "How long the shell rings.",
    },
    ModelControl {
        name: "Noise",
        help: "The beater's slap and the noise over the drum.",
    },
    ModelControl {
        name: "Noise decay",
        help: "How long that noise lasts.",
    },
];

/// The kit's sixteen controls, by number from 1: four registers, each a table and a quarter of the
/// metal's bands, lowest first, and the noise between the metal's lines.
const KIT: [ModelControl; 16] = [
    ModelControl {
        name: "Tune",
        help: "Tunes the whole drum or cymbal, every ring with it.",
    },
    ModelControl {
        name: "Decay",
        help: "Shortens or lengthens the whole ring.",
    },
    ModelControl {
        name: "Tone",
        help: "Darkens or brightens it.",
    },
    ModelControl {
        name: "Attack",
        help: "How hard it is struck: a faster rise and a sharper strike.",
    },
    ModelControl {
        name: "Velocity",
        help: "How far a soft hit moves from a hard one. At the bottom only the level follows velocity.",
    },
    ModelControl {
        name: "Pitch drop",
        help: "How far the pitch falls when it is struck.",
    },
    ModelControl {
        name: "Pitch decay",
        help: "How quickly the falling pitch settles.",
    },
    ModelControl {
        name: "Lows",
        help: "The lowest part of the sound.",
    },
    ModelControl {
        name: "Lows decay",
        help: "How long the lows ring.",
    },
    ModelControl {
        name: "Low mids",
        help: "The low middle of the sound.",
    },
    ModelControl {
        name: "Low mids decay",
        help: "How long the low middle rings.",
    },
    ModelControl {
        name: "High mids",
        help: "The high middle of the sound.",
    },
    ModelControl {
        name: "High mids decay",
        help: "How long the high middle rings.",
    },
    ModelControl {
        name: "Highs",
        help: "The top of the sound.",
    },
    ModelControl {
        name: "Highs decay",
        help: "How long the top rings.",
    },
    ModelControl {
        name: "Noise",
        help: "Noise against tone: more wash between the ringing lines, or cleaner lines.",
    },
];

/// The TWF snare's twenty controls, by number from 1: its four tables by their lives, the noise, and
/// the snares (its wires).
const SNARE: [ModelControl; 20] = [
    ModelControl {
        name: "Tune",
        help: "Tunes the whole drum, every ring with it, as a head's tension does.",
    },
    ModelControl {
        name: "Decay",
        help: "Shortens or lengthens the whole ring, the snares' buzz with it.",
    },
    ModelControl {
        name: "Tone",
        help: "Darkens or brightens the drum.",
    },
    ModelControl {
        name: "Attack",
        help: "How hard the stick lands: a faster rise and a louder contact.",
    },
    ModelControl {
        name: "Velocity",
        help: "How far a soft hit moves from a hard one. At the bottom only the level follows velocity.",
    },
    ModelControl {
        name: "Pitch drop",
        help: "How far the pitch falls when the drum is struck.",
    },
    ModelControl {
        name: "Pitch decay",
        help: "How quickly the falling pitch settles.",
    },
    ModelControl {
        name: "Crack",
        help: "The short, high crack of the stick on the head.",
    },
    ModelControl {
        name: "Crack decay",
        help: "How long the crack rings.",
    },
    ModelControl {
        name: "Head",
        help: "The head's own tone, swelling just after the strike.",
    },
    ModelControl {
        name: "Head decay",
        help: "How long the head rings.",
    },
    ModelControl {
        name: "Shell",
        help: "The shell's tones under the head.",
    },
    ModelControl {
        name: "Shell decay",
        help: "How long the shell rings.",
    },
    ModelControl {
        name: "Ring",
        help: "The drum's long ring.",
    },
    ModelControl {
        name: "Ring decay",
        help: "How long the long ring lasts.",
    },
    ModelControl {
        name: "Noise",
        help: "The noise of the strike and the drum's body.",
    },
    ModelControl {
        name: "Noise decay",
        help: "How long that noise lasts.",
    },
    ModelControl {
        name: "Snares",
        help: "The snares' buzz under the drum; off at the bottom.",
    },
    ModelControl {
        name: "Snare decay",
        help: "How long the snares buzz.",
    },
    ModelControl {
        name: "Snare return",
        help: "How late the snares come back after the strike.",
    },
];

/// The sources a route can take, without Off, in the parameter's order.
const SOURCES: [SourceChoice; 7] = [
    SourceChoice::Lfo1,
    SourceChoice::Lfo2,
    SourceChoice::Lfo3,
    SourceChoice::Wheel,
    SourceChoice::Pressure,
    SourceChoice::Velocity,
    SourceChoice::Random,
];

pub type MxmModelDrumsEditor = mxm_editor::Editor<MxmModelDrumsApp>;

/// Wakes a host that has let the plugin sleep, so a slot asked to be heard sounds now
/// (`Telemetry::request_audition`).
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// Hands the plugin a task from the editor: a sample pack, which renders and writes files, so it
/// belongs to the capture thread and never to a frame or the audio thread. Boxed, so `panel` stays
/// testable: a headless test passes `None` and draws the same bar without a host.
pub type Spawn = Arc<dyn Fn(crate::CaptureTask) + Send + Sync>;

pub fn create(
    params: Arc<MxmModelDrumsParams>,
    telemetry: Arc<Telemetry>,
    spawn: Spawn,
    wake: Wake,
) -> Option<MxmModelDrumsEditor> {
    mxm_editor::create(
        crate::NAME,
        REFERENCE,
        MINIMUM,
        MxmModelDrumsApp::new(params, telemetry, Some(spawn), wake),
    )
}

pub struct MxmModelDrumsApp {
    params: Arc<MxmModelDrumsParams>,
    telemetry: Arc<Telemetry>,
    spawn: Option<Spawn>,
    wake: Wake,
    selected_slot: usize,
    text_entry: HashMap<&'static str, Option<String>>,
    presets: PresetUi,
    nav: mxm_ui::navigation::State,
}

impl MxmModelDrumsApp {
    fn new(
        params: Arc<MxmModelDrumsParams>,
        telemetry: Arc<Telemetry>,
        spawn: Option<Spawn>,
        wake: Wake,
    ) -> Self {
        let presets = PresetUi::new(params.as_ref());
        Self {
            params,
            telemetry,
            spawn,
            wake,
            selected_slot: 0,
            text_entry: HashMap::new(),
            presets,
            nav: mxm_ui::navigation::State::default(),
        }
    }
}

impl mxm_editor::Panel for MxmModelDrumsApp {
    fn ui(&mut self, ui: &mut Ui, context: &GuiContext) {
        let (telemetry, wake) = (&self.telemetry, &self.wake);
        let audition = |slot: usize| {
            telemetry.request_audition(slot);
            wake();
        };
        panel(
            ui,
            &self.params,
            &self.telemetry,
            &context.param_setter(),
            &mut self.selected_slot,
            &mut self.text_entry,
            &mut self.presets,
            &mut self.nav,
            self.spawn.as_ref(),
            &audition,
        );
        // A name typed, or emptied by a kit load or Init: the host hears of it.
        crate::slot_names::announce(&self.params, context);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn panel(
    ui: &mut Ui,
    params: &MxmModelDrumsParams,
    telemetry: &Telemetry,
    setter: &ParamSetter<'_>,
    selected_slot: &mut usize,
    text_entry: &mut HashMap<&'static str, Option<String>>,
    presets: &mut PresetUi,
    nav: &mut mxm_ui::navigation::State,
    spawn: Option<&Spawn>,
    audition: &dyn Fn(usize),
) {
    let tokens = tokens_for(ui);
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(50));

    if let Some(request) = telemetry.dev.take_view()
        && let Some(category) = mxm_ui::paging::Category::from_request(request)
    {
        mxm_ui::paging::editor::request_category(ui.ctx(), category);
    }
    mxm_ui::shell::developer_theme(ui.ctx(), &telemetry.dev);
    if let Some(open) = telemetry.dev.take_browser() {
        presets.set_browser_open(open);
    }

    let busy = presets.holds_the_keyboard() || text_entry.values().any(Option::is_some);
    mxm_ui::paging::editor::hold(ui.ctx(), busy);
    mxm_ui::navigation::paged_with_bar(ui.ctx(), nav, busy, &[RESAMPLE_CARD, MASTER_CARD]);

    mxm_ui::AppBar::new(crate::NAME).show_with(
        ui,
        &tokens,
        |ui| mxm_preset::ui::preset_row(ui, &tokens, params, setter, presets),
        |ui| {
            mxm_ui::shell::peak_meter(ui, &tokens, &telemetry.meter);
            // The whole kit's output control sits beside its meter (design system §3.1 slot 6).
            mxm_ui::navigation::bar_card(ui, MASTER_CARD, |ui| {
                ui.scope(|ui| {
                    Bound::new(
                        "master",
                        &params.master,
                        "Overall volume of the whole kit, on every output.",
                    )
                    .slider_inline(ui, &tokens, setter, text_entry, 96.0);
                })
                .response
                .rect
            });
            mxm_ui::shell::zoom_control(ui);
            mxm_ui::shell::editor_theme_control(ui);
            // Added last, so the right-to-left group puts the pair at its left edge: kit-wide, so
            // in the bar and not on a slot's card, and the last thing a narrow bar gives up to its
            // `…` menu (the drum machine's rules, its owner's 2026-09-22 and 2026-09-26).
            let items = resample_menu_items(ui.ctx(), params, telemetry, spawn);
            if mxm_ui::shell::product_actions(ui, items, |ui| {
                resample_pair(ui, &tokens, params, telemetry, setter, spawn);
            })
            .is_none()
            {
                mxm_ui::navigation::bar_card_absent(ui.ctx(), RESAMPLE_CARD);
            }
        },
    );
    match mxm_ui::shell::take_product_action(ui.ctx()) {
        Some(RESAMPLE_ITEM) => {
            let engaged = params.resample.value();
            set_together(
                setter,
                &[(&params.resample, if engaged { 0.0 } else { 1.0 })],
            );
        }
        Some(EXPORT_ITEM) => start_export(ui.ctx()),
        _ => {}
    }
    collect_export(ui.ctx(), spawn);
    mxm_preset::ui::overlays(ui, &tokens, params, setter, presets);

    let slot_peaks = telemetry.take_slot_peaks();
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(tokens.canvas)
                .inner_margin(egui::Margin::same(SPACE_5 as i8)),
        )
        .show(ui, |ui| {
            cards(
                ui,
                &tokens,
                params,
                setter,
                selected_slot,
                text_entry,
                slot_peaks,
                telemetry.tempo.get(),
                audition,
            );
        });
}

#[allow(clippy::too_many_arguments)]
fn cards(
    ui: &mut Ui,
    tokens: &Tokens,
    params: &MxmModelDrumsParams,
    setter: &ParamSetter<'_>,
    selected_slot: &mut usize,
    text_entry: &mut HashMap<&'static str, Option<String>>,
    slot_peaks: [f32; SLOT_COUNT],
    tempo: Option<f64>,
    audition: &dyn Fn(usize),
) {
    // Every card is built around the slot selected when the frame began; a click on another slot
    // lands on the next frame, which rebuilds every tree around it.
    let slot = *selected_slot;
    // **The slot's model is read once a frame**, and the page listed and built from that one
    // reading: a preset loading changes it under the editor, and a list made from one reading and
    // cards from the next disagreed by the Noise card, an index past the list's end (the owner,
    // 2026-10-25: a crash "during changing presets").
    let model = params.slots[slot].model_id();
    let items = items_for(ui, params, slot, model);
    let cards = shown_cards(model);
    let text_editing = text_entry.values().any(Option::is_some);
    let mut live = Live {
        params,
        setter,
        slot,
        selected_slot,
        entries: text_entry,
        peaks: slot_peaks,
        text_editing,
        tempo,
        audition,
    };
    mxm_ui::paging::editor::show(
        ui,
        tokens,
        &items,
        &[&[mxm_ui::paging::Key(0), mxm_ui::paging::Key(1)]],
        text_editing,
        &mut |ui, n| card(ui, cards[n], params, slot, model),
        &mut |ui, _, leaf, rect| paint(ui, tokens, leaf, rect, &mut live),
    );
}

/// Every paging item the slot being edited shows ([`shown_cards`]), each floor computed from its
/// card's tree for that slot, and each card exactly as wide as that floor
/// (`plans/plan-editor-standard.md` A1). An item's key is its card's place in [`TITLES`].
pub fn page_items(
    ui: &Ui,
    params: &MxmModelDrumsParams,
    selected_slot: usize,
) -> Vec<mxm_ui::paging::Item<'static>> {
    items_for(
        ui,
        params,
        selected_slot,
        params.slots[selected_slot].model_id(),
    )
}

/// [`page_items`] for the slot playing `model`, as the frame read it.
fn items_for(
    ui: &Ui,
    params: &MxmModelDrumsParams,
    selected_slot: usize,
    model: ModelId,
) -> Vec<mxm_ui::paging::Item<'static>> {
    use mxm_ui::flow::Card;
    use mxm_ui::paging::{Category, Item, Key};
    const CATEGORIES: [Category; 9] = [
        Category::Performance,
        Category::Performance,
        Category::Modulators,
        Category::Generators,
        Category::Generators,
        Category::Generators,
        Category::Generators,
        Category::Tone,
        Category::Tone,
    ];
    const KINDS: [&str; 9] = [
        "Slots", "Slots", "LFO", "Model", "Shape", "Shape", "Shape", "Shape", "Output",
    ];
    shown_cards(model)
        .into_iter()
        .map(|index| {
            let title = TITLES[index];
            let content =
                mxm_ui::tree::card_floor(ui, title, &card(ui, index, params, selected_slot, model));
            Item {
                key: Key(index as u64),
                card: Card::new(title, content).capped(content),
                category: CATEGORIES[index],
                kind: KINDS[index],
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The cards, as trees (plans/plan-layout-tree.md): each described once — `card` — and that one
// description is both measured and drawn, leaf by leaf, through the bindings (`paint`).
// ---------------------------------------------------------------------------------------------

/// One of the selected slot's knobs: a model's control by number, or the output stage's.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
enum Axis {
    Control(ModelId, usize),
    Level,
    Pan,
}

impl Axis {
    /// What its route rows carry.
    fn target(self) -> RouteTarget {
        match self {
            Self::Control(_, k) => RouteTarget::Control(k as u8),
            Self::Level => RouteTarget::Level,
            Self::Pan => RouteTarget::Pan,
        }
    }

    /// What the panel calls it: the model's name for a control.
    fn name(self) -> &'static str {
        match self {
            Self::Control(model, k) => model_panel(model).controls[k - 1].name,
            Self::Level => "Level",
            Self::Pan => "Pan",
        }
    }

    /// The parameter, as its knob draws it.
    fn bound(self, params: &MxmModelDrumsParams, slot: usize) -> Bound<'_> {
        let p = &params.slots[slot];
        let ids = slot_ids(slot);
        match self {
            Self::Control(model, k) => Bound::new(
                ids[at::control(k)],
                p.controls.all()[k - 1],
                model_panel(model).controls[k - 1].help,
            )
            .labelled(model_panel(model).controls[k - 1].name)
            .bipolar(),
            Self::Level => Bound::new(ids[at::LEVEL], &p.level, "Volume of the selected slot."),
            Self::Pan => Bound::new(
                ids[at::PAN],
                &p.pan,
                "Stereo position; a slot on an output of its own ignores it.",
            )
            .bipolar(),
        }
    }

    /// The widest reading its knob can show.
    fn widest(self, params: &MxmModelDrumsParams, slot: usize) -> String {
        match self {
            Self::Control(model, k) => {
                control::widest_value(|n| control_reading(model, k, (2.0 * n - 1.0) as f32))
            }
            Self::Level | Self::Pan => {
                let bound = self.bound(params, slot);
                control::widest_value(|n| bound.param.format(n as f32))
            }
        }
    }
}

/// A control's reading in the model's own unit.
fn control_reading(model: ModelId, k: usize, c: f32) -> String {
    match (model_panel(model).reading)(k, c) {
        Reading::Semitones(st) => format!("{} st", mxm_params::text::signed(st as f32, 1)),
        Reading::Times(x) => format!("×{x:.2}"),
        Reading::Decibels(db) if db == f64::NEG_INFINITY => "Off".to_owned(),
        Reading::Decibels(db) => format!("{} dB", mxm_params::text::signed(db as f32, 1)),
        Reading::Unused => "—".to_owned(),
    }
}

/// What a leaf draws. Hashed by what it names — a slot, an LFO, an axis of a slot — which keeps its
/// widget ids stable when a route appears above it.
#[derive(Clone, Debug, Hash)]
enum Leaf {
    /// One slot's inventory row.
    Slot(usize),
    /// A kit LFO's rate knob, its Sync switch and its shapes.
    Rate(usize),
    Sync(usize),
    Shape(usize),
    /// The selected slot's model selector. It names no slot, so a search in it survives choosing
    /// another slot.
    Model,
    /// The selected slot's sound, drawn from its own DSP.
    Sound(usize),
    /// An axis's knob and its routes, by slot.
    Knob(usize, Axis),
    Routes(usize, Axis),
    Output(usize),
    KitOutputs,
    ChokeGroup(usize),
    MidiChannel(usize),
}

/// Card `index`'s body, as a tree, for the slot being edited, playing `model` as the frame read it.
fn card(
    ui: &Ui,
    index: usize,
    params: &MxmModelDrumsParams,
    slot: usize,
    model: ModelId,
) -> Node<Leaf> {
    // A slot whose model this build does not play keeps the kick's cards, disabled: a card's
    // identity never depends on the slot.
    let enabled = model.is_available();
    match index {
        // Eight inventory rows share one card, with no gap between them.
        0 | 1 => stack_gap(
            0.0,
            (index * 8..index * 8 + 8)
                .map(|row| {
                    leaf(
                        Leaf::Slot(row),
                        Kind::Custom {
                            min_width: slot_row_min_width(ui),
                            height: Height::Fixed(MIN_TARGET),
                            fills: true,
                        },
                    )
                })
                .collect(),
        ),
        2 => stack(
            (0..3)
                .map(|index| {
                    let lfo = group(vec![lfo_row(ui, params, index)]);
                    if index == 0 { lfo } else { pad(SPACE_3, lfo) }
                })
                .collect(),
        ),
        3 => stack(vec![
            leaf(
                Leaf::Model,
                Kind::Selector {
                    label: MODEL_LABEL.to_owned(),
                    options: model_options(model),
                    caption: false,
                    width: None,
                },
            ),
            pad(
                SPACE_3,
                leaf(
                    Leaf::Sound(slot),
                    Kind::Custom {
                        min_width: 0.0,
                        height: Height::Fixed(SOUND_HEIGHT),
                        fills: true,
                    },
                ),
            ),
        ]),
        4..=7 => shaping(ui, params, slot, enabled, model, &knobs(model, index)),
        // The selected slot's output stage, then the one kit-wide row that routes every slot.
        _ => {
            let p = &params.slots[slot];
            stack(vec![
                knob_row(ui, params, slot, true, &[Axis::Level, Axis::Pan]),
                pad(SPACE_3, routes_leaf(ui, params, slot, Axis::Level, true)),
                routes_leaf(ui, params, slot, Axis::Pan, true),
                pad(
                    SPACE_3,
                    selector_leaf(Leaf::Output(slot), &p.output, &OUTPUT_OPTIONS),
                ),
                leaf(
                    Leaf::KitOutputs,
                    Kind::Segmented {
                        label: KIT_OUTPUTS_LABEL.to_owned(),
                        options: KIT_OUTPUT_OPTIONS.map(str::to_owned).to_vec(),
                        beside: None,
                    },
                ),
                selector_leaf(Leaf::ChokeGroup(slot), &p.choke_group, &CHOKE_GROUP_OPTIONS),
                selector_leaf(
                    Leaf::MidiChannel(slot),
                    &p.midi_channel,
                    &MIDI_CHANNEL_OPTIONS,
                ),
            ])
        }
    }
}

/// A shaping card: rows of the model's knobs, then — `SPACE_3` below them — each knob's routes, in
/// the order its knob reads.
fn shaping(
    ui: &Ui,
    params: &MxmModelDrumsParams,
    slot: usize,
    enabled: bool,
    model: ModelId,
    rows: &[Vec<usize>],
) -> Node<Leaf> {
    let axes: Vec<Vec<Axis>> = rows
        .iter()
        .map(|row| row.iter().map(|&k| Axis::Control(model, k)).collect())
        .collect();
    let mut body: Vec<Node<Leaf>> = axes
        .iter()
        .map(|row| knob_row(ui, params, slot, enabled, row))
        .collect();
    for (n, axis) in axes.iter().flatten().enumerate() {
        let routes = routes_leaf(ui, params, slot, *axis, enabled);
        body.push(if n == 0 { pad(SPACE_3, routes) } else { routes });
    }
    stack(body)
}

/// The collection's knob row (`mxm_ui::tree::knob_row`).
fn knob_row(
    ui: &Ui,
    params: &MxmModelDrumsParams,
    slot: usize,
    enabled: bool,
    axes: &[Axis],
) -> Node<Leaf> {
    mxm_ui::tree::knob_row(
        ui,
        axes.iter()
            .map(|axis| {
                let knob = leaf(
                    Leaf::Knob(slot, *axis),
                    Kind::Knob {
                        name: axis.name().to_owned(),
                        widest: axis.widest(params, slot),
                        size: Size::Standard,
                        column: 0.0,
                    },
                );
                let knob = if enabled { knob } else { tree::disabled(knob) };
                (Size::Standard, knob)
            })
            .collect(),
    )
}

/// An axis's routes. A composite with a rule of its own — its floor is every source a row could
/// show — so it states its size and fills the card's width.
fn routes_leaf(
    ui: &Ui,
    params: &MxmModelDrumsParams,
    slot: usize,
    axis: Axis,
    enabled: bool,
) -> Node<Leaf> {
    let size = stack_size(ui, axis.name(), &params.slots[slot], axis.target());
    let stack = leaf(
        Leaf::Routes(slot, axis),
        Kind::Custom {
            min_width: size.x,
            height: Height::Fixed(size.y),
            fills: true,
        },
    );
    if enabled {
        stack
    } else {
        tree::disabled(stack)
    }
}

/// One of the Output card's caret selectors, labelled by its parameter.
fn selector_leaf(key: Leaf, param: &dyn ErasedParam, options: &[&str]) -> Node<Leaf> {
    leaf(
        key,
        Kind::Selector {
            label: param.name().to_owned(),
            options: options.iter().map(|option| (*option).to_owned()).collect(),
            caption: false,
            width: None,
        },
    )
}

/// One LFO, as the drum machine's: the knob carries its number, Sync and the shapes stacked beside
/// it.
fn lfo_row(ui: &Ui, params: &MxmModelDrumsParams, index: usize) -> Node<Leaf> {
    let lfo = lfo(params, index);
    row_gap(
        ui.spacing().item_spacing.x,
        vec![
            leaf(
                Leaf::Rate(index),
                Kind::Knob {
                    name: lfo.label.to_owned(),
                    widest: binding::synced_widest(lfo.rate, crate::params::LFO_SYNC.span),
                    size: Size::Standard,
                    column: mxm_ui::control::KNOB_COLUMN_MIN,
                },
            ),
            pad_all(
                0.0,
                SPACE_3,
                0.0,
                stack_gap(
                    SPACE_2,
                    vec![
                        pad(
                            mxm_ui::control::name_box_height(ui),
                            leaf(Leaf::Sync(index), Kind::SyncToggle),
                        ),
                        leaf(
                            Leaf::Shape(index),
                            Kind::Waves {
                                label: None,
                                count: LFO_SHAPES.len(),
                                marks: Vec::new(),
                                beside: None,
                            },
                        ),
                    ],
                ),
            ),
        ],
    )
}

/// Everything a leaf draws with.
struct Live<'a, 'b> {
    params: &'a MxmModelDrumsParams,
    setter: &'a ParamSetter<'b>,
    /// The slot every card was built around this frame.
    slot: usize,
    selected_slot: &'a mut usize,
    entries: &'a mut HashMap<&'static str, Option<String>>,
    peaks: [f32; SLOT_COUNT],
    /// A value is being typed somewhere, so the slot rows hold still.
    text_editing: bool,
    /// The host tempo in force: a synced rate reads its division with one and its hertz without.
    tempo: Option<f64>,
    /// Strikes a slot to hear it (`Telemetry::request_audition`).
    audition: &'a dyn Fn(usize),
}

/// Draws one leaf, in the `Ui` the tree bounded to `rect`.
fn paint(ui: &mut Ui, tokens: &Tokens, leaf: &Leaf, rect: egui::Rect, live: &mut Live<'_, '_>) {
    let params = live.params;
    let setter = live.setter;
    match *leaf {
        Leaf::Slot(index) => slot_row(
            ui,
            tokens,
            params,
            index,
            live.selected_slot,
            live.peaks[index],
            setter,
            live.entries,
            live.text_editing,
            live.audition,
        ),
        Leaf::Rate(index) => {
            let lfo = lfo(params, index);
            let ladder = crate::params::LFO_SYNC;
            let reading = lfo
                .sync
                .value()
                .then(|| {
                    ladder.shown(
                        lfo.rate.unmodulated_normalized_value(),
                        live.tempo,
                        f64::from(lfo.rate.preview_plain(0.0)),
                        f64::from(lfo.rate.preview_plain(1.0)),
                    )
                })
                .flatten()
                .map(mxm_tempo::Division::label);
            let rate = Bound::new(
                lfo.rate_id,
                lfo.rate,
                "How fast this LFO runs; with Sync on, a note length.",
            )
            .labelled(lfo.label);
            if let Some(reading) = reading {
                rate.knob_with_reading(
                    ui,
                    tokens,
                    setter,
                    Size::Standard,
                    rect.width(),
                    live.entries,
                    reading,
                );
            } else {
                rate.knob(
                    ui,
                    tokens,
                    setter,
                    Size::Standard,
                    rect.width(),
                    live.entries,
                );
            }
        }
        Leaf::Sync(index) => {
            let lfo = lfo(params, index);
            binding::sync_picture(ui, tokens, lfo.sync_id, lfo.sync, setter);
        }
        Leaf::Shape(index) => {
            let lfo = lfo(params, index);
            binding::segmented_waves_unlabelled(
                ui,
                tokens,
                lfo.shape_id,
                lfo.shape,
                &LFO_SHAPES,
                &LFO_DETAILS,
                setter,
            );
        }
        Leaf::Model => model_selector(ui, tokens, live.slot, &params.slots[live.slot], setter),
        Leaf::Sound(slot) => sound_display(ui, tokens, &params.slots[slot]),
        Leaf::Knob(slot, axis) => {
            let bound = axis.bound(params, slot);
            match axis {
                Axis::Control(model, k) => {
                    let value = params.slots[slot].controls.all()[k - 1].value();
                    bound.knob_with_reading(
                        ui,
                        tokens,
                        setter,
                        Size::Standard,
                        rect.width(),
                        live.entries,
                        &control_reading(model, k, value),
                    );
                }
                Axis::Level | Axis::Pan => bound.knob(
                    ui,
                    tokens,
                    setter,
                    Size::Standard,
                    rect.width(),
                    live.entries,
                ),
            }
        }
        Leaf::Routes(slot, axis) => route_stack(
            ui,
            tokens,
            &params.slots[slot],
            slot,
            axis,
            setter,
            live.entries,
        ),
        Leaf::Output(slot) => bound_selector(
            ui,
            tokens,
            slot_ids(slot)[at::OUTPUT],
            &params.slots[slot].output,
            &OUTPUT_OPTIONS,
            None,
            "Where this slot plays: the main stereo output, or an output of its own.",
            setter,
        ),
        Leaf::KitOutputs => kit_outputs_row(ui, tokens, params, setter),
        Leaf::ChokeGroup(slot) => bound_selector(
            ui,
            tokens,
            slot_ids(slot)[at::CHOKE_GROUP],
            &params.slots[slot].choke_group,
            &CHOKE_GROUP_OPTIONS,
            None,
            "Slots sharing a group cut each other: an open and a closed sound, or a long and a short one.",
            setter,
        ),
        Leaf::MidiChannel(slot) => bound_selector(
            ui,
            tokens,
            slot_ids(slot)[at::MIDI_CHANNEL],
            &params.slots[slot].midi_channel,
            &MIDI_CHANNEL_OPTIONS,
            None,
            "Use the kit note, or claim a MIDI channel and play this slot by note, around note 60.",
            setter,
        ),
    }
}

/// The sample-pack export action, drawn beside Resample (plan §4.7).
///
/// **Available only while Resample is engaged** (owner, 2026-09-21): you export the samples you
/// have been listening to, which is how you know they sound right before they leave the plugin.
/// Disengaged, the button is present and disabled — the collection's treatment for a control that
/// cannot be used — so the feature is discoverable rather than hidden.
///
/// `width` is the toggle's, because the two are one decision and sat as a wide control above a
/// narrow one until the owner said so (2026-09-21). The caller measures it once and gives it to
/// both, so neither can drift from the other.
///
/// The work goes to the plugin's capture thread and never through the audio thread: it renders and
/// writes files, neither of which belongs in `process` or in an editor frame.
/// Why Export cannot be used now, or `None`: Resample off, or on with its kit not yet installed
/// (`Telemetry::frozen`), when the parameters may not be what will play.
fn export_blocked(params: &MxmModelDrumsParams, telemetry: &Telemetry) -> Option<&'static str> {
    if telemetry.capture_unavailable() {
        Some(EXPORT_UNAVAILABLE)
    } else if !params.resample.value() {
        Some(EXPORT_DISABLED)
    } else if telemetry.frozen().is_none() {
        Some(EXPORT_CAPTURING)
    } else {
        None
    }
}

fn export_button(ui: &mut Ui, blocked: Option<&str>, width: f32, spawn: Option<&Spawn>) {
    // **"Export samples", not "Export pack"** (owner, 2026-09-22, and their original wording).
    // The preset browser's footer already has an `Export…` that packs *presets* into a bank file,
    // a few centimetres away in the same window; two buttons reading "Export" that do unrelated
    // things is a trap. "Samples" is the word that separates them.
    let picking = mxm_ui::offthread::running::<std::path::PathBuf>(ui.ctx(), folder_picker());
    let button = ui
        .add_enabled(
            blocked.is_none() && spawn.is_some() && !picking,
            egui::Button::new(if picking {
                EXPORT_CHOOSING
            } else {
                EXPORT_LABEL
            })
            .min_size(egui::vec2(width, mxm_ui::space::MIN_TARGET)),
        )
        .on_hover_text(EXPORT_HELP)
        .on_disabled_hover_text(blocked.unwrap_or(EXPORT_DISABLED));
    if button.clicked() {
        start_export(ui.ctx());
    }
}

/// Asks where to write the pack, off the frame.
///
/// A pack's natural destination is removable media — an SD card for a tracker — so the export asks
/// where (owner, 2026-09-21). The dialog is **blocking**, and blocking an editor frame hangs the
/// host, so `mxm_ui::offthread` runs it on its own thread and [`collect_export`] takes the answer on
/// a later frame. That is the pattern the sampler and the convolution already use for their file
/// picks; a *folder* pick is the collection's first, and its Linux portal path is unverified.
fn start_export(ctx: &egui::Context) {
    let start = crate::pack::root();
    mxm_ui::offthread::start(ctx, folder_picker(), move || {
        let mut dialog = rfd::FileDialog::new().set_title("Write the sample pack into");
        // Opening on the default pack folder makes "the usual place" one more click rather
        // than a navigation, without taking the choice away.
        if let Some(start) = start.filter(|path| path.is_dir()) {
            dialog = dialog.set_directory(start);
        }
        dialog.pick_folder()
    });
}

/// Hands a chosen folder to the capture thread, on whichever frame the dialog finished on.
///
/// **Every frame, wherever the export was started** — from the bar's button or from the `…` menu
/// that holds it at the bar's last step — so the answer is collected even when neither is drawn.
/// Cancelling picks nothing and writes nothing, which is the whole of the cancel path.
fn collect_export(ctx: &egui::Context, spawn: Option<&Spawn>) {
    if let Some(chosen) = mxm_ui::offthread::take::<std::path::PathBuf>(ctx, folder_picker())
        && let Some(spawn) = spawn
    {
        spawn(crate::CaptureTask::ExportPack {
            sample_rate: PACK_SAMPLE_RATE,
            destination: Some(chosen),
        });
    }
}

/// The pair as the app bar's `…` menu lists it at the bar's last step, in [`RESAMPLE_ITEM`] and
/// [`EXPORT_ITEM`] order, with the export's status under them when there is one: the same words,
/// the same enabled state and the same help as the pair drawn on the bar.
fn resample_menu_items(
    ctx: &egui::Context,
    params: &MxmModelDrumsParams,
    telemetry: &Telemetry,
    spawn: Option<&Spawn>,
) -> Vec<mxm_ui::shell::MenuItem> {
    use mxm_ui::shell::{MenuItem, MenuKind};
    let engaged = params.resample.value();
    let picking = mxm_ui::offthread::running::<std::path::PathBuf>(ctx, folder_picker());
    let mut items = vec![
        MenuItem {
            label: Param::name(&params.resample).to_owned(),
            hover: RESAMPLE_HELP.to_owned(),
            kind: MenuKind::Toggle(engaged),
            disabled: None,
        },
        MenuItem {
            label: (if picking {
                EXPORT_CHOOSING
            } else {
                EXPORT_LABEL
            })
            .to_owned(),
            hover: EXPORT_HELP.to_owned(),
            kind: MenuKind::Action,
            disabled: {
                let blocked = export_blocked(params, telemetry);
                (blocked.is_some() || spawn.is_none() || picking)
                    .then(|| blocked.unwrap_or(EXPORT_DISABLED).to_owned())
            },
        },
    ];
    let status = export_status_text(ctx, telemetry);
    if !status.is_empty() {
        items.push(MenuItem {
            label: status,
            hover: String::new(),
            kind: MenuKind::Note,
            disabled: None,
        });
    }
    items
}

/// Where the folder pick is parked while the dialog is open.
fn folder_picker() -> egui::Id {
    egui::Id::new("mxm-model-drums-pack-folder")
}

/// The export status line, under the pair rather than beside them.
///
/// It reserves its space at rest so the card's measured floor does not move when a result arrives.
fn export_status(ui: &mut Ui, tokens: &Tokens, telemetry: &Telemetry) {
    let text = export_status_text(ui.ctx(), telemetry);
    ui.label(egui::RichText::new(text).color(tokens.text_secondary));
}

/// The last export's outcome in words, empty until there is one. It takes a fresh outcome off the
/// telemetry and remembers it, so it can be asked twice in a frame — by the bar and by its menu.
fn export_status_text(ctx: &egui::Context, telemetry: &Telemetry) -> String {
    if let Some(outcome) = telemetry.take_export() {
        ctx.memory_mut(|memory| memory.data.insert_temp(export_status_id(), outcome));
    }
    let status = ctx.memory(|memory| {
        memory
            .data
            .get_temp::<crate::telemetry::Export>(export_status_id())
    });
    match status {
        Some(crate::telemetry::Export::Written { files, clipped: 0 }) => {
            format!("Wrote {files} samples")
        }
        Some(crate::telemetry::Export::Written { files, clipped }) => {
            format!("Wrote {files} samples, {clipped} clipped")
        }
        Some(crate::telemetry::Export::NoDestination) => {
            "No folder to write to on this system".to_owned()
        }
        Some(crate::telemetry::Export::Failed(why)) => format!("Could not write: {why}"),
        // Reserved rather than absent: a line that appears only after an export would move the
        // card's floor, which the paging tests measure.
        None => String::new(),
    }
}

/// Where the last export's outcome is remembered between frames.
fn export_status_id() -> egui::Id {
    egui::Id::new("mxm-model-drums-export-status")
}

/// The kit-wide Resample toggle and the export beside it (plan §4.7).
///
/// Kit-wide like the row above it, and on this card because a frozen kit is an output-stage
/// decision rather than a per-slot sound one — and because design system §3.1 keeps a rare action
/// out of the app bar. Unlike *All slots* Resample **is** a parameter, so it goes through the
/// ordinary bracketed gesture; it is an instance setting, so no kit moves it.
///
/// **The two share a row and a width** (owner, 2026-09-21). They are one decision — freeze the
/// kit, then write the frozen kit out — and drawing a wide toggle above a narrow button read as
/// two unrelated controls.
///
/// **In the app bar, laid out along it** (owner, 2026-09-22), which mxm-kit's `crates/ui` requires
/// of anything in the bar (its `NOTES.md`, *A control in the app bar is laid out along it*): the
/// pair opens its own left-to-right region inside the bar's right-to-left group, and reserves a
/// fixed width so nothing downstream jitters as the status text changes. The status is a bar-width
/// label rather than the card's line, because the bar is one row high.
fn resample_pair(
    ui: &mut Ui,
    tokens: &Tokens,
    params: &MxmModelDrumsParams,
    telemetry: &Telemetry,
    setter: &ParamSetter<'_>,
    spawn: Option<&Spawn>,
) {
    let width = resample_pair_width(ui, params);
    ui.allocate_ui_with_layout(
        egui::vec2(
            width * 2.0 + ui.spacing().item_spacing.x,
            mxm_ui::space::MIN_TARGET,
        ),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            mxm_ui::navigation::bar_card(ui, RESAMPLE_CARD, |ui| {
                // The pair shares one width: the toggle is at least the Export button's.
                mxm_ui::control::toggle_stack(ui, width, |ui| {
                    ui.scope(|ui| {
                        self::binding::toggle(
                            ui,
                            tokens,
                            "resample",
                            &params.resample,
                            RESAMPLE_HELP,
                            setter,
                        );
                    })
                    .response
                    .rect
                })
            });
            export_button(ui, export_blocked(params, telemetry), width, spawn);
        },
    );
    export_status(ui, tokens, telemetry);
}

/// What a slot row occupies at its narrowest: the frame's margins, the name box, the model button at
/// its own minimum, Mute and Solo, and the spacing between the four.
fn slot_row_min_width(ui: &Ui) -> f32 {
    2.0 * SLOT_MARGIN
        + slot_name_width(ui)
        + SLOT_MODEL_MIN
        + 2.0 * mxm_ui::control::toggle_compact_size().x
        + 3.0 * ui.spacing().item_spacing.x
}

/// The name box's width: about eight letters of the button's text, measured, so a name like
/// `subkick` shows whole and a longer one is cut (its hover shows it all).
fn slot_name_width(ui: &Ui) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let letters = ui.ctx().fonts_mut(|fonts| {
        fonts
            .layout_no_wrap("oooooooo".to_owned(), font, egui::Color32::PLACEHOLDER)
            .rect
            .width()
    });
    letters + 2.0 * ui.spacing().button_padding.x
}

/// One slot's name box: what the slot is called (`slot_names::shown`), or its number when nothing
/// names it. Double-click it, or press OPEN with the cursor on it, to type a name; Enter keeps it,
/// Escape (BACK) cancels, and an empty name brings back the one the slot is given. Returns the box
/// while it isn't being typed in, so a click on it selects the slot as the model's button does.
fn slot_name_box(
    ui: &mut Ui,
    params: &MxmModelDrumsParams,
    index: usize,
    entries: &mut HashMap<&'static str, Option<String>>,
    text_editing: bool,
) -> Option<egui::Response> {
    let key = SLOT_NAME_KEYS[index];
    let size = egui::vec2(slot_name_width(ui), MIN_TARGET);
    if let Some(Some(buffer)) = entries.get_mut(key) {
        let id = ui.make_persistent_id(key);
        let response = ui.add_sized(
            size,
            egui::TextEdit::singleline(buffer)
                .id(id)
                .char_limit(crate::slot_names::NAME_CHARS),
        );
        // The frame it opens in, it takes the keyboard with the whole name selected, so typing
        // replaces it.
        if ui
            .ctx()
            .data_mut(|d| d.remove_temp::<bool>(id.with("opened")))
            .is_some()
        {
            response.request_focus();
            let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            let end = egui::text::CCursor::new(buffer.chars().count());
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    end,
                )));
            state.store(ui.ctx(), id);
        } else if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            entries.insert(key, None);
        } else if response.lost_focus() {
            let typed = buffer.clone();
            crate::slot_names::set(params, index, &typed);
            entries.insert(key, None);
        }
        return None;
    }

    let shown = crate::slot_names::shown(params)[index].clone();
    let text = shown.clone().unwrap_or_else(|| format!("{:02}", index + 1));
    let response = mxm_ui::navigation::at(ui, key, |ui| {
        let response = ui
            .add_enabled_ui(!text_editing, |ui| {
                ui.add_sized(size, egui::Button::new(text).frame(false).truncate())
            })
            .inner;
        mxm_ui::navigation::mark(ui, &response, response.rect);
        response
    });
    let response = response.on_hover_text(slot_name_hover(params, index, shown.as_deref()));
    let open =
        response.double_clicked() || (!text_editing && mxm_ui::navigation::take_type(ui, key));
    if open && !text_editing {
        let id = ui.make_persistent_id(key);
        ui.ctx()
            .data_mut(|d| d.insert_temp(id.with("opened"), true));
        entries.insert(key, Some(shown.unwrap_or_default()));
    }
    Some(response)
}

/// The name box's hover: the whole name, then which slot and which key, or the channel a chromatic
/// slot plays every key of.
fn slot_name_hover(params: &MxmModelDrumsParams, index: usize, shown: Option<&str>) -> String {
    let slot = format!("Slot {:02}", index + 1);
    let plays = match mxm_part_routing::PartAssignment::from_parameter(
        params.slots[index].midi_channel.value(),
    ) {
        mxm_part_routing::PartAssignment::FixedNote => {
            format!("note {}", u16::from(crate::FIRST_KEY) + index as u16)
        }
        mxm_part_routing::PartAssignment::Channel(channel) => {
            format!("every note on Ch {}", channel + 1)
        }
    };
    let name = shown.map_or_else(String::new, |name| format!("{name}\n"));
    format!("{name}{slot}, {plays}. Double-click to name it.")
}

/// One slot's inventory row, as the drum machine's: its name, its model — a button that selects the
/// slot for editing and strikes it to be heard — and its Mute and Solo; the activity bar and the
/// selection painted over it.
#[allow(clippy::too_many_arguments)]
fn slot_row(
    ui: &mut Ui,
    tokens: &Tokens,
    params: &MxmModelDrumsParams,
    index: usize,
    selected_slot: &mut usize,
    peak: f32,
    setter: &ParamSetter<'_>,
    entries: &mut HashMap<&'static str, Option<String>>,
    text_editing: bool,
    audition: &dyn Fn(usize),
) {
    let name = model_name(params.slots[index].model_id());
    let selected = *selected_slot == index;
    let ids = slot_ids(index);
    let row = slot_frame(tokens, selected).show(ui, |ui| {
        ui.horizontal(|ui| {
            let slot = &params.slots[index];
            if slot_name_box(ui, params, index, entries, text_editing)
                .is_some_and(|response| response.clicked())
            {
                *selected_slot = index;
            }
            let controls =
                2.0 * (mxm_ui::control::toggle_compact_size().x + ui.spacing().item_spacing.x);
            let width = (ui.available_width() - controls).max(SLOT_MODEL_MIN);
            let key = SLOT_MODEL_KEYS[index];
            let response = ui
                .add_enabled_ui(!text_editing, |ui| {
                    mxm_ui::navigation::at(ui, key, |ui| {
                        let response = ui.add_sized(
                            egui::vec2(width, MIN_TARGET),
                            // Truncated, so the rows stay a column.
                            egui::Button::new(name).selected(selected).truncate(),
                        );
                        mxm_ui::navigation::mark(ui, &response, response.rect);
                        response
                    })
                })
                .inner
                .on_hover_text("Plays this slot's drum and selects it for editing.");
            // A click, or OPEN with the cursor on it, selects the slot and strikes it: a test of
            // its sound while editing (the owner, 2026-10-26: "an easy way to test the sound when
            // editing"; of Enter, "now we cant navigate or edit so end/finish this").
            if response.clicked() || (!text_editing && mxm_ui::navigation::take_type(ui, key)) {
                *selected_slot = index;
                audition(index);
            }
            let model_rect = response.rect;
            let solo_clicked = ui
                .add_enabled_ui(!text_editing, |ui| {
                    bound_toggle_compact(
                        ui,
                        tokens,
                        ids[at::MUTE],
                        "M",
                        &slot.mute,
                        "Silence this slot without cutting off its ring.",
                        setter,
                    );
                    bound_toggle_compact(
                        ui,
                        tokens,
                        ids[at::SOLO],
                        "S",
                        &slot.solo,
                        "Hear this slot on its own and select it for editing.",
                        setter,
                    )
                })
                .inner;
            if solo_clicked {
                *selected_slot = index;
            }
            model_rect
        })
        .inner
    });
    activity_bar(ui, tokens, row.inner, peak);
    if selected {
        // Painted inward and after the activity bar: adjacent rows leave no room for a centred
        // stroke, and the activity line must not cover it.
        ui.painter().rect_stroke(
            row.response.rect,
            4.0,
            egui::Stroke::new(2.0, tokens.accent),
            egui::StrokeKind::Inside,
        );
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                row.response.rect.min,
                egui::pos2(row.response.rect.left() + 4.0, row.response.rect.bottom()),
            ),
            2.0,
            tokens.accent,
        );
    }
}

fn slot_frame(tokens: &Tokens, selected: bool) -> egui::Frame {
    // Selection must not resize the model button: the frame owns only fill and fixed margin.
    egui::Frame::new()
        .fill(if selected {
            tokens.selection
        } else {
            egui::Color32::TRANSPARENT
        })
        .stroke(egui::Stroke::NONE)
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(SLOT_MARGIN as i8, 0))
}

fn activity_bar(ui: &mut Ui, tokens: &Tokens, button: egui::Rect, peak: f32) {
    let rect = egui::Rect::from_min_max(
        egui::pos2(button.left() + 3.0, button.bottom() - 4.0),
        egui::pos2(button.right() - 3.0, button.bottom() - 2.0),
    );
    ui.painter().rect_filled(rect, 1.0, tokens.surface_2);
    let fraction = if peak.is_finite() {
        peak.clamp(0.0, 1.0)
    } else {
        0.0
    };
    ui.painter().rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * fraction, rect.height())),
        1.0,
        tokens.accent,
    );
}

/// What each LFO shape does, in [`LFO_SHAPES`]' order.
const LFO_DETAILS: [&str; 6] = [
    "A smooth wobble.",
    "Rises and falls in straight lines.",
    "Rises, then snaps back down.",
    "Falls, then snaps back up.",
    "Jumps between two values, like a trill.",
    "A new random value on every cycle.",
];
/// The kit LFOs' six shapes, drawn rather than named (design system §7.3).
const LFO_SHAPES: [(Wave, &str); 6] = [
    (Wave::Sine, "Sine"),
    (Wave::Triangle, "Triangle"),
    (Wave::RampUp, "Ramp up"),
    (Wave::RampDown, "Ramp down"),
    (Wave::Square, "Square"),
    (Wave::Random, "Sample & hold"),
];

/// One kit LFO's parameters and the name its rate knob paints.
struct Lfo<'a> {
    label: &'static str,
    rate_id: &'static str,
    shape_id: &'static str,
    sync_id: &'static str,
    rate: &'a FloatParam,
    shape: &'a dyn ErasedParam,
    sync: &'a BoolParam,
}

/// LFO `index`, from zero. The knob carries the LFO's number; the card already says *LFOs*.
fn lfo(params: &MxmModelDrumsParams, index: usize) -> Lfo<'_> {
    match index {
        0 => Lfo {
            label: "Rate 1",
            rate_id: "lfo1_rate",
            shape_id: "lfo1_shape",
            sync_id: "lfo1_sync",
            rate: &params.lfo1_rate,
            shape: &params.lfo1_shape,
            sync: &params.lfo1_sync,
        },
        1 => Lfo {
            label: "Rate 2",
            rate_id: "lfo2_rate",
            shape_id: "lfo2_shape",
            sync_id: "lfo2_sync",
            rate: &params.lfo2_rate,
            shape: &params.lfo2_shape,
            sync: &params.lfo2_sync,
        },
        _ => Lfo {
            label: "Rate 3",
            rate_id: "lfo3_rate",
            shape_id: "lfo3_shape",
            sync_id: "lfo3_sync",
            rate: &params.lfo3_rate,
            shape: &params.lfo3_shape,
            sync: &params.lfo3_sync,
        },
    }
}

// ---------------------------------------------------------------------------------------------
// Routes: four slots a drum (the brief), shown as rows under the knob each moves. The rows are
// derived from parameter values alone, so a preset decides the panel. The collection's route
// stack (`mxm_modulation_params::ui`) draws one fixed pair per source; a route here is a slot that
// any source and target can take, so this draws the same rows over its own parameters.
// ---------------------------------------------------------------------------------------------

/// What a route's source is called on the panel.
fn source_name(source: SourceChoice) -> &'static str {
    match source {
        SourceChoice::Off => "Off",
        SourceChoice::Lfo1 => "LFO 1",
        SourceChoice::Lfo2 => "LFO 2",
        SourceChoice::Lfo3 => "LFO 3",
        SourceChoice::Wheel => "Wheel",
        SourceChoice::Pressure => "Pressure",
        SourceChoice::Velocity => "Velocity",
        SourceChoice::Random => "Random",
    }
}

fn target_of(route: &RouteParams) -> RouteTarget {
    RouteTarget::from_index(route.target.value().max(0) as usize)
}

/// The route slots, 0-based, that move `target`: aimed at it with a source on.
fn routes_on(p: &SlotParams, target: RouteTarget) -> Vec<usize> {
    let all = p.routes.all();
    (0..ROUTES)
        .filter(|&r| all[r].source.value() != SourceChoice::Off && target_of(all[r]) == target)
        .collect()
}

/// The route slot adding a source to `target` takes: a free one already aimed at it first (a
/// source removed from this knob, so adding one back keeps its depth), else the first free one. A
/// slot is free when its source or its target is Off.
fn free_route(p: &SlotParams, target: RouteTarget) -> Option<usize> {
    let all = p.routes.all();
    let free = |r: usize| {
        all[r].source.value() == SourceChoice::Off || target_of(all[r]) == RouteTarget::Off
    };
    (0..ROUTES)
        .find(|&r| free(r) && target_of(all[r]) == target)
        .or_else(|| (0..ROUTES).find(|&r| free(r)))
}

/// The sources the add menu offers on `target`: those not already moving it, while a slot is free.
fn offered(p: &SlotParams, target: RouteTarget) -> Vec<SourceChoice> {
    if free_route(p, target).is_none() {
        return Vec::new();
    }
    let all = p.routes.all();
    let on: Vec<SourceChoice> = routes_on(p, target)
        .into_iter()
        .map(|r| all[r].source.value())
        .collect();
    SOURCES.into_iter().filter(|s| !on.contains(s)).collect()
}

/// Adds `source` to `target` in one gesture: the free slot's source and target, and its amount to
/// zero unless the slot already aimed there.
fn add_route(p: &SlotParams, target: RouteTarget, source: SourceChoice, setter: &ParamSetter<'_>) {
    let Some(r) = free_route(p, target) else {
        return;
    };
    let route = p.routes.all()[r];
    let mut edits: Vec<(&dyn ErasedParam, f32)> = vec![
        (&route.source, route.source.preview_normalized(source)),
        (
            &route.target,
            route.target.preview_normalized(target.index() as i32),
        ),
    ];
    if target_of(route) != target {
        edits.push((&route.amount, route.amount.preview_normalized(0.0)));
    }
    set_together(setter, &edits);
}

/// What [`route_stack`] occupies, without drawing it: at its narrowest the widest row any source
/// could draw, or the target's line; its height as the patch stands. The collection's own stack's
/// rule (`mxm_modulation_params::ui::stack_size`), over this plugin's route slots.
fn stack_size(ui: &Ui, panel: &str, p: &SlotParams, target: RouteTarget) -> egui::Vec2 {
    let spacing = ui.spacing().item_spacing;
    let inset = 2.0 * mxm_ui::tree::GROUP_INSET;
    let amount: &dyn ErasedParam = &p.routes.route1.amount;
    let widest = control::widest_value(|n| amount.format(n as f32));
    let row = |source: SourceChoice| {
        let slider = control::slider_size(ui, source_name(source), true, &widest);
        egui::Vec2::new(
            slider.x.max(mxm_modulation_params::ui::TRACK_MIN) + spacing.x + control::REMOVE_SIZE,
            slider.y.max(control::REMOVE_SIZE),
        )
    };
    let line = control::selector_size(ui, panel, &["modulate"]);
    let widest_row = SOURCES.iter().map(|s| row(*s).x).fold(0.0, f32::max);
    let width = (widest_row.max(line.x) + inset).max(line.x);
    let all = p.routes.all();
    let rows: Vec<f32> = routes_on(p, target)
        .into_iter()
        .map(|r| row(all[r].source.value()).y)
        .collect();
    let height = if !rows.is_empty() {
        inset + line.y + SPACE_2 + rows.iter().sum::<f32>() + SPACE_2 * (rows.len() - 1) as f32
    } else if !offered(p, target).is_empty() {
        line.y
    } else {
        0.0
    };
    egui::Vec2::new(width, height)
}

/// One knob's routes: its line offering `‹ modulate ›`, and a row for each route that moves it.
fn route_stack(
    ui: &mut Ui,
    tokens: &Tokens,
    p: &SlotParams,
    slot: usize,
    axis: Axis,
    setter: &ParamSetter<'_>,
    entries: &mut HashMap<&'static str, Option<String>>,
) {
    let target = axis.target();
    let on = routes_on(p, target);
    let offered = offered(p, target);
    if !on.is_empty() {
        mxm_ui::shell::group(ui, tokens, |ui| {
            target_line(ui, tokens, p, axis, &offered, setter);
            for r in on {
                route_row(ui, tokens, p, slot, r, axis, setter, entries);
            }
        });
    } else if !offered.is_empty() {
        target_line(ui, tokens, p, axis, &offered, setter);
    }
}

/// The knob's line: its name, and `‹ modulate ›` offering the sources it can still take.
fn target_line(
    ui: &mut Ui,
    tokens: &Tokens,
    p: &SlotParams,
    axis: Axis,
    offered: &[SourceChoice],
    setter: &ParamSetter<'_>,
) {
    if offered.is_empty() {
        ui.horizontal(|ui| {
            ui.set_min_height(MIN_TARGET);
            ui.label(egui::RichText::new(axis.name()).color(tokens.text_primary));
        });
        return;
    }
    let labels: Vec<&str> = std::iter::once("modulate")
        .chain(offered.iter().map(|s| source_name(*s)))
        .collect();
    let mut chosen = 0usize;
    let description = format!("Add a modulation source to {}", axis.name());
    let changed = control::selector(
        ui,
        tokens,
        axis.name(),
        &labels,
        &mut chosen,
        None,
        Some(0),
        &description,
    );
    if changed && chosen > 0 {
        add_route(p, axis.target(), offered[chosen - 1], setter);
    }
}

/// One route: its amount, painted as its source and named in full, with a remove beside it that
/// switches the source off — one write, the depth kept.
#[allow(clippy::too_many_arguments)]
fn route_row(
    ui: &mut Ui,
    tokens: &Tokens,
    p: &SlotParams,
    slot: usize,
    r: usize,
    axis: Axis,
    setter: &ParamSetter<'_>,
    entries: &mut HashMap<&'static str, Option<String>>,
) {
    let route = p.routes.all()[r];
    let ids = slot_ids(slot);
    let source = source_name(route.source.value());
    let amount: &dyn ErasedParam = &route.amount;
    let name = format!("{} from {source}", axis.name());
    let text = amount.text();
    let description = format!(
        "How much {source} moves {}. Signed: below the centre inverts it.",
        axis.name()
    );
    let (fine_up, fine_down, coarse_up, coarse_down) = amount.stepping();
    let view = ParamView {
        name: &name,
        label: source,
        text: &text,
        widest: "",
        description: &description,
        default: f64::from(amount.default_normalised()),
        bipolar: true,
        read_only: false,
        modulation: f64::from(amount.modulation()),
        marked: amount.modulation() != 0.0,
        steps: Steps {
            fine_up,
            fine_down,
            coarse_up,
            coarse_down,
        },
        next: None,
        quiet_label: true,
    };
    let mut normalised = f64::from(amount.normalised());
    let entry = entries.entry(ids[at::amount(r)]).or_default();
    let mut removed = false;
    let outcome = ui
        .horizontal(|ui| {
            // The remove's width is reserved before the slider takes the rest.
            let gap = ui.spacing().item_spacing.x;
            let track = (ui.available_width() - control::REMOVE_SIZE - gap)
                .max(mxm_modulation_params::ui::TRACK_MIN);
            let out = ui
                .scope(|ui| {
                    ui.set_max_width(track);
                    mxm_ui::navigation::at(ui, ids[at::amount(r)], |ui| {
                        control::slider(
                            ui,
                            tokens,
                            &view,
                            &mut normalised,
                            track,
                            entry,
                            Wheel::FocusOrModifier,
                        )
                    })
                })
                .inner;
            // Bottom-aligned onto the slider's track, as the collection's route rows are.
            let height = ui.min_rect().height().max(control::REMOVE_SIZE);
            ui.allocate_ui_with_layout(
                egui::Vec2::new(control::REMOVE_SIZE, height),
                egui::Layout::bottom_up(egui::Align::Center),
                |ui| {
                    mxm_ui::navigation::at(ui, ids[at::source(r)], |ui| {
                        if control::remove_mark(
                            ui,
                            tokens,
                            control::REMOVE_SIZE,
                            true,
                            &format!("Remove {source} from {}", axis.name()),
                            ErasedParam::modulation(&route.source) != 0.0,
                            "The depth stays, so adding the source back restores it.",
                        ) {
                            set_together(
                                setter,
                                &[(
                                    &route.source as &dyn ErasedParam,
                                    route.source.preview_normalized(SourceChoice::Off),
                                )],
                            );
                            removed = true;
                        }
                    });
                },
            );
            out
        })
        .inner;
    if removed {
        return;
    }
    if outcome.gesture_started {
        amount.begin(setter);
    }
    if outcome.changed {
        amount.set(setter, normalised as f32);
    }
    if outcome.gesture_ended {
        amount.end(setter);
    }
}

// ---------------------------------------------------------------------------------------------
// The model: its selector and its sound.
// ---------------------------------------------------------------------------------------------

/// What the selected model sounds like, in a line: the Model selector's hover text.
fn explanation(model: ModelId) -> &'static str {
    if model == ModelId::RINGING_KICK {
        "An open kick with a long, low ring and a second skin under the beater: the real drum at zero, and far past it."
    } else if model == ModelId::TWF_SNARE {
        "A snare with its snares on: a sharp crack, a ringing head and the snares' buzz; the real drum at zero, and far past it."
    } else if model == ModelId::DAMPED_KICK {
        "A worn kick with a pillow inside: a short, dry thump, damped more as it is hit harder; the real drum at zero, and far past it."
    } else if model == ModelId::KICK_24_OPEN {
        "A big open kick, no pillow: a deep thump that falls in pitch into a long low ring; the real drum at zero, and far past it."
    } else if model == ModelId::SNARE_14_A {
        "A deep wired snare with a low thump under the stick and a ringing body; the real drum at zero, and far past it."
    } else if model == ModelId::SNARE_14_B {
        "The same snare with a sharper attack: its first peak comes sooner, as the recording's does; the real drum at zero, and far past it."
    } else if model == ModelId::TOM_14 {
        "A 14-inch tom: a short, singing rack tom; the real drum at zero, and far past it."
    } else if model == ModelId::TOM_15 {
        "A 15-inch tom: a little lower and longer than the 14; the real drum at zero, and far past it."
    } else if model == ModelId::TOM_18 {
        "An 18-inch floor tom: low and round; the real drum at zero, and far past it."
    } else if model == ModelId::TOM_22 {
        "A 22-inch floor tom: very low, with a long ring; the real drum at zero, and far past it."
    } else if model == ModelId::HIHAT_CLOSED {
        "A closed 14-inch hi-hat: a tight, short chick; the real cymbals at zero, and far past them."
    } else if model == ModelId::HIHAT_OPEN {
        "An open 14-inch hi-hat: a washy ring; the real cymbals at zero, and far past them."
    } else if model == ModelId::CRASH_17 {
        "A 17-inch crash: a bright splash that rings out; the real cymbal at zero, and far past it."
    } else if model == ModelId::CRASH_17_SIZZLE {
        "A 17-inch crash with sizzles fitted: a long, rattling wash; the real cymbal at zero, and far past it."
    } else if model == ModelId::RIDE_22 {
        "A 22-inch ride struck on its bow: a clear ping over a long wash; the real cymbal at zero, and far past it."
    } else if model == ModelId::RIDE_22_BELL {
        "The 22-inch ride struck on its bell: a bright, ringing bell tone; the real cymbal at zero, and far past it."
    } else if model == ModelId::RIDE_19_SIZZLE {
        "A 19-inch ride with sizzles fitted: a ping inside a long rattle; the real cymbal at zero, and far past it."
    } else if model == ModelId::CHINA_18 {
        "An 18-inch china: a trashy, explosive crash; the real cymbal at zero, and far past it."
    } else if model == ModelId::STACK {
        "A stack of three cymbals: a short, trashy, cutting hit; the real stack at zero, and far past it."
    } else if model == ModelId::CRASH_17_CHOKE {
        "The 17-inch crash struck and grabbed: a splash cut off by the hand; the real choke at zero."
    } else if model == ModelId::CRASH_17_SIZZLE_CHOKE {
        "The 17-inch sizzle crash struck and grabbed: its rattle cut off by the hand; the real choke at zero."
    } else if model == ModelId::CHINA_18_CHOKE {
        "The 18-inch china struck and grabbed: a trashy bark cut off by the hand; the real choke at zero."
    } else if model == ModelId::SNARE_14_SIDESTICK {
        "The 14-inch snare's sidestick, the stick laid on the head and struck on the rim: a woody click; the real sidestick at zero."
    } else if model == ModelId::TOM_14_MALLET {
        "The 14-inch tom struck with a felt mallet: a round, soft thump of its lowest note; the real mallet at zero."
    } else if model == ModelId::TOM_14_RIM_CLICK {
        "The 14-inch tom's rim click, the stick laid on the head and struck on the rim: a hollow knock; the real rim click at zero."
    } else if model == ModelId::TOM_14_BRUSH {
        "The 14-inch tom struck with a wire brush: a soft, papery tap over its note; the real brush at zero."
    } else if model == ModelId::SNARE_14_RIMSHOT {
        "The 14-inch snare's rimshot, the stick on the head and the rim at once: a loud, ringing crack; the real rimshot at zero."
    } else if model == ModelId::SNARE_14_RIM_CLICK {
        "The 14-inch snare's rim click, the stick laid on the head and struck on the rim: a dry, woody knock; the real rim click at zero."
    } else if model == ModelId::HIHAT_HALF_OPEN {
        "The 14-inch hi-hat half open: a loose, sizzling wash between closed and open; the real hi-hat at zero."
    } else if model == ModelId::TOM_15_RIM_CLICK {
        "The 15-inch tom's rim click, the stick laid on the head and struck on the rim: a hollow knock; the real rim click at zero."
    } else if model == ModelId::TOM_22_RIM_CLICK {
        "The 22-inch floor tom's rim click, the stick laid on the head and struck on the rim: a deep, hollow knock; the real rim click at zero."
    } else if model == ModelId::RIDE_22_EDGE {
        "The 22-inch ride struck on its edge: a broad, washy crash of the ride; the real cymbal at zero."
    } else if model == ModelId::CHINA_18_MALLET {
        "The 18-inch china struck with a felt mallet: a soft swell of its trashy ring; the real mallet at zero."
    } else if model == ModelId::CHINA_18_BRUSH {
        "The 18-inch china struck with a wire brush: a light, trashy splash; the real brush at zero."
    } else if model == ModelId::HIHAT_FOOT_CHICK {
        "The 14-inch hi-hat closed by its pedal alone: a short, tight chick; the real foot chick at zero."
    } else if model == ModelId::HIHAT_FOOT_SPLASH {
        "The 14-inch hi-hat's foot splash, its pedal pressed and let go: the cymbals meet and ring open; the real splash at zero."
    } else if model == ModelId::RIDE_19_SIZZLE_EDGE {
        "The 19-inch sizzle ride struck on its edge: a broad wash over its rattling rivets; the real cymbal at zero."
    } else if model == ModelId::SNARE_14_MALLET {
        "The 14-inch snare struck with a felt mallet: a soft, round thud over its wires; the real mallet at zero."
    } else if model == ModelId::TOM_15_MALLET {
        "The 15-inch tom struck with a felt mallet: a round, soft thump of its note; the real mallet at zero."
    } else if model == ModelId::TOM_18_MALLET {
        "The 18-inch tom struck with a felt mallet: a deep, soft thump of its note; the real mallet at zero."
    } else if model == ModelId::CRASH_17_MALLET {
        "The 17-inch crash struck with a felt mallet: a swelling wash without the stick's crack; the real mallet at zero."
    } else if model == ModelId::RIDE_22_MALLET {
        "The 22-inch ride struck with a felt mallet: a dark, swelling hum of the ride; the real mallet at zero."
    } else if model == ModelId::RIDE_22_BRUSH {
        "The 22-inch ride struck with a wire brush: a light, airy wash; the real brush at zero."
    } else if model == ModelId::RIDE_19_SIZZLE_BRUSH {
        "The 19-inch sizzle ride struck with a wire brush: a light wash over its rattling rivets; the real brush at zero."
    } else if model == ModelId::HIHAT_CLOSED_BRUSH {
        "The 14-inch hi-hat closed, struck with a wire brush: a short, papery tick; the real brush at zero."
    } else if model == ModelId::HIHAT_OPEN_BRUSH {
        "The 14-inch hi-hat open, struck with a wire brush: a soft, shimmering wash; the real brush at zero."
    } else if model == ModelId::TOM_22_MALLET {
        "The 22-inch floor tom struck with a felt mallet: a deep, round boom of its lowest note; the real mallet at zero."
    } else if model == ModelId::CRASH_17_SIZZLE_MALLET {
        "The 17-inch sizzle crash struck with a felt mallet: a swelling wash over its rattling rivets; the real mallet at zero."
    } else if model == ModelId::RIDE_19_SIZZLE_MALLET {
        "The 19-inch sizzle ride struck with a felt mallet: a dark swell over its rattling rivets; the real mallet at zero."
    } else if model == ModelId::SNARE_14_BRUSH {
        "The 14-inch snare struck with a wire brush: a soft swish over its wires; the real brush at zero."
    } else if model == ModelId::TOM_22_BRUSH {
        "The 22-inch floor tom struck with a wire brush: a soft swish over its low note; the real brush at zero."
    } else if model == ModelId::CRASH_17_BRUSH {
        "The 17-inch crash struck with a wire brush: a light, airy wash; the real brush at zero."
    } else if model == ModelId::CRASH_17_SIZZLE_BRUSH {
        "The 17-inch sizzle crash struck with a wire brush: a light wash over its rattling rivets; the real brush at zero."
    } else if model == ModelId::SNARE_14_EDGE {
        "The 14-inch snare struck on its edge: a thinner, ringing crack off the centre; the real edge hit at zero."
    } else if model == ModelId::TOM_18_BRUSH {
        "The 18-inch tom struck with a wire brush: a soft swish over its low note; the real brush at zero."
    } else if model == ModelId::HIHAT_QUARTER_OPEN {
        "The 14-inch hi-hat a quarter open: a short, crisp wash just past closed; the real hi-hat at zero."
    } else if model == ModelId::TOM_18_RIM_CLICK {
        "The 18-inch tom's rim click, the stick laid on the head and struck on the rim: a deep, hollow knock; the real rim click at zero."
    } else if model == ModelId::TOM_15_BRUSH {
        "The 15-inch tom struck with a wire brush: a soft swish over its note; the real brush at zero."
    } else if model == ModelId::OFF {
        "Silent. Mute silences a slot; Off is kept only so a stored slot restores."
    } else {
        "This version does not have this drum, so the slot is silent."
    }
}

/// What a slot row and the Model selector call a model id.
fn model_name(model: ModelId) -> String {
    available(model).map_or_else(
        || {
            if model == ModelId::OFF {
                "Off".to_owned()
            } else {
                format!("Unavailable {}", model.0)
            }
        },
        |spec| spec.label.to_owned(),
    )
}

/// The Model selector's options: every available model, and the current id after them when it is
/// not one of them (shown, never offered as an alias).
fn model_options(current: ModelId) -> Vec<String> {
    let mut labels: Vec<String> = AVAILABLE_MODELS
        .iter()
        .map(|spec| spec.label.to_owned())
        .collect();
    if available(current).is_none() {
        labels.push(model_name(current));
    }
    labels
}

fn model_selector(
    ui: &mut Ui,
    tokens: &Tokens,
    slot: usize,
    slot_params: &SlotParams,
    setter: &ParamSetter<'_>,
) {
    let current = slot_params.model_id();
    let options = model_options(current);
    let labels: Vec<&str> = options.iter().map(String::as_str).collect();
    let mut selected = AVAILABLE_MODELS
        .iter()
        .position(|spec| spec.id == current)
        .unwrap_or(AVAILABLE_MODELS.len());
    let default = AVAILABLE_MODELS
        .iter()
        .position(|spec| i32::from(spec.id.0) == slot_params.model.default_plain_value())
        .unwrap_or(0);
    let help = format!("Choose the drum for this slot. {}", explanation(current));
    let changed = mxm_ui::navigation::at(ui, slot_ids(slot)[at::MODEL], |ui| {
        mxm_ui::control::selector(
            ui,
            tokens,
            MODEL_LABEL,
            &labels,
            &mut selected,
            None,
            Some(default),
            &help,
        )
    });
    if changed && selected < AVAILABLE_MODELS.len() {
        set_together(
            setter,
            &[(
                &slot_params.model as &dyn ErasedParam,
                slot_params
                    .model
                    .preview_normalized(i32::from(AVAILABLE_MODELS[selected].id.0)),
            )],
        );
    }
}

/// The selected slot's sound: its strike in detail, its tail compressed, drawn from its own DSP at
/// its current controls (the brief's §8.2).
#[derive(Clone)]
struct SoundPreview {
    signature: u64,
    low: [f32; PREVIEW_BINS],
    high: [f32; PREVIEW_BINS],
}

/// The model a display plays: the slot's, or the kick for a model this build does not play.
fn displayed(model: ModelId) -> usize {
    model.index().unwrap_or(0)
}

/// A model at the display's rate, built once: its tables and filter take a moment, and every display
/// strikes a copy of it.
fn prototype(model: ModelId) -> &'static SynthKick {
    static BUILT: [OnceLock<SynthKick>; MODELS.len()] = [const { OnceLock::new() }; MODELS.len()];
    let m = displayed(model);
    BUILT[m].get_or_init(|| SynthKick::new((MODELS[m].reference)(), PREVIEW_SAMPLE_RATE))
}

/// The displays drawn lately, newest last: a knob swept back and forth draws each once.
fn preview_cache() -> &'static Mutex<Vec<SoundPreview>> {
    static CACHE: OnceLock<Mutex<Vec<SoundPreview>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(Vec::new()))
}

fn sound_display(ui: &mut Ui, tokens: &Tokens, params: &SlotParams) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), SOUND_HEIGHT),
        egui::Sense::hover(),
    );
    ui.painter().rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0, tokens.border),
        egui::StrokeKind::Inside,
    );
    let model = params.model_id();
    if !model.is_available() {
        return;
    }
    let controls = preview_controls(params);
    let preview = sound_preview(model, &controls);

    let plot = rect.shrink2(egui::vec2(12.0, 9.0));
    let middle = plot.center().y;
    ui.painter().line_segment(
        [
            egui::pos2(plot.left(), middle),
            egui::pos2(plot.right(), middle),
        ],
        egui::Stroke::new(1.0, tokens.border),
    );
    let point = |index: usize, sample: f32| {
        let x = index as f32 / (PREVIEW_BINS - 1) as f32;
        egui::pos2(
            plot.left() + plot.width() * x,
            middle - sample * plot.height() * 0.46,
        )
    };
    let upper: Vec<_> = preview
        .high
        .iter()
        .enumerate()
        .map(|(index, sample)| point(index, *sample))
        .collect();
    let lower: Vec<_> = preview
        .low
        .iter()
        .enumerate()
        .map(|(index, sample)| point(index, *sample))
        .collect();
    for (top, bottom) in upper.iter().zip(&lower) {
        ui.painter().line_segment(
            [*top, *bottom],
            egui::Stroke::new(1.0, tokens.accent.gamma_multiply(0.16)),
        );
    }
    ui.painter().add(egui::Shape::line(
        upper,
        egui::Stroke::new(1.25, tokens.accent),
    ));
    ui.painter().add(egui::Shape::line(
        lower,
        egui::Stroke::new(1.25, tokens.accent),
    ));
}

/// The slot's controls, on a grid of 1/64: close enough to see, coarse enough to cache.
fn preview_controls(params: &SlotParams) -> [f32; CONTROLS] {
    let all = params.controls.all();
    std::array::from_fn(|k| {
        let value = all[k].value();
        if value.is_finite() {
            (value * 64.0).round() / 64.0
        } else {
            0.0
        }
    })
}

fn preview_signature(model: ModelId, controls: &[f32; CONTROLS]) -> u64 {
    let mut signature = 0xcbf2_9ce4_8422_2325_u64 ^ u64::from(model.0);
    for value in controls {
        signature ^= u64::from(value.to_bits());
        signature = signature.wrapping_mul(0x100_0000_01b3);
    }
    signature
}

/// The display for these controls: from the cache, or rendered and cached.
fn sound_preview(model: ModelId, controls: &[f32; CONTROLS]) -> SoundPreview {
    let signature = preview_signature(model, controls);
    let mut cache = preview_cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(preview) = cache.iter().find(|p| p.signature == signature) {
        return preview.clone();
    }
    let preview = render_sound_preview(model, controls, signature);
    if cache.len() >= PREVIEW_CACHE {
        cache.remove(0);
    }
    cache.push(preview.clone());
    preview
}

fn render_sound_preview(
    model: ModelId,
    controls: &[f32; CONTROLS],
    signature: u64,
) -> SoundPreview {
    let mut kick = prototype(model).clone();
    let (c, reach) = (MODELS[displayed(model)].controls)(controls);
    kick.strike_with(&c, reach, PREVIEW_VELOCITY);

    let total = (PREVIEW_SECONDS * PREVIEW_SAMPLE_RATE) as usize;
    let attack_samples = (PREVIEW_ATTACK_SECONDS * PREVIEW_SAMPLE_RATE) as usize;
    let mut low = [0.0_f32; PREVIEW_BINS];
    let mut high = [0.0_f32; PREVIEW_BINS];
    let mut cursor = 0;
    let mut peak = 0.0_f32;
    for bin in 0..PREVIEW_BINS {
        let end = if bin < PREVIEW_ATTACK_BINS {
            let progress = (bin + 1) as f32 / PREVIEW_ATTACK_BINS as f32;
            (progress * attack_samples as f32).round() as usize
        } else {
            let tail_bin = bin + 1 - PREVIEW_ATTACK_BINS;
            let tail_bins = PREVIEW_BINS - PREVIEW_ATTACK_BINS;
            let progress = tail_bin as f32 / tail_bins as f32;
            attack_samples + (progress.powf(2.0) * (total - attack_samples) as f32).round() as usize
        }
        .max(cursor + 1)
        .min(total);
        let mut minimum = f32::INFINITY;
        let mut maximum = f32::NEG_INFINITY;
        while cursor < end {
            let sample = kick.tick();
            minimum = minimum.min(sample);
            maximum = maximum.max(sample);
            peak = peak.max(sample.abs());
            cursor += 1;
        }
        low[bin] = if minimum.is_finite() { minimum } else { 0.0 };
        high[bin] = if maximum.is_finite() { maximum } else { 0.0 };
    }
    if peak > 1.0e-9 {
        for sample in low.iter_mut().chain(high.iter_mut()) {
            *sample /= peak;
        }
    }
    SoundPreview {
        signature,
        low,
        high,
    }
}

// ---------------------------------------------------------------------------------------------
// The kit-wide output row, as the drum machine's.
// ---------------------------------------------------------------------------------------------

/// Where the whole kit leaves, read from the sixteen per-slot Output settings: derived, never
/// stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KitOutputs {
    /// Every slot on main `L+R`.
    Main = 0,
    /// Slot N on individual output N, for every slot.
    Own = 1,
    /// Anything else.
    Mixed = 2,
}

impl KitOutputs {
    fn of(params: &MxmModelDrumsParams) -> Self {
        let outputs = params.slots.iter().map(|slot| slot.output.value());
        if outputs.clone().all(|output| output == 0) {
            Self::Main
        } else if outputs.zip(1..).all(|(output, own)| output == own) {
            Self::Own
        } else {
            Self::Mixed
        }
    }
}

/// Routes every slot at once, to its own output or back to main: one balanced edit of the sixteen
/// instance settings.
fn route_every_slot(params: &MxmModelDrumsParams, setter: &ParamSetter<'_>, own: bool) {
    let edits: Vec<(&dyn ErasedParam, f32)> = params
        .slots
        .iter()
        .zip(1..)
        .map(|(slot, number)| {
            let target = if own { number } else { 0 };
            let param: &dyn ErasedParam = &slot.output;
            (param, slot.output.preview_normalized(target))
        })
        .collect();
    set_together(setter, &edits);
}

fn kit_outputs_row(
    ui: &mut Ui,
    tokens: &Tokens,
    params: &MxmModelDrumsParams,
    setter: &ParamSetter<'_>,
) {
    let current = KitOutputs::of(params);
    let mut selected = current as usize;
    let changed = mxm_ui::navigation::at(ui, KIT_OUTPUTS_ID, |ui| {
        mxm_ui::control::segmented(
            ui,
            tokens,
            KIT_OUTPUTS_LABEL,
            &KIT_OUTPUT_OPTIONS,
            &mut selected,
            None,
            None,
            &[
                "Every slot plays through the main stereo output.",
                "Each slot plays through its own output, for mixing drums separately.",
            ],
        )
    });
    if changed && selected != current as usize {
        route_every_slot(params, setter, selected == KitOutputs::Own as usize);
    }
}

fn tokens_for(ui: &Ui) -> Tokens {
    if ui.visuals().dark_mode {
        mxm_ui::DARK
    } else {
        mxm_ui::LIGHT
    }
}

/// The paging items for slot 1 at Init, from a scratch editor context, for tests.
#[cfg(test)]
pub(crate) fn test_items() -> Vec<mxm_ui::paging::Item<'static>> {
    items_in(&MxmModelDrumsParams::default(), 0)
}

/// [`page_items`] for `params` with `slot` selected, in a scratch editor context.
#[cfg(test)]
pub(crate) fn items_in(
    params: &MxmModelDrumsParams,
    slot: usize,
) -> Vec<mxm_ui::paging::Item<'static>> {
    let ctx = egui::Context::default();
    mxm_ui::typography::apply(&ctx);
    mxm_ui::theme::apply(&ctx);
    let mut items = Vec::new();
    for _ in 0..3 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            items = page_items(ui, params, slot);
        });
        output.textures_delta.clear();
    }
    items
}

/// The cards' floors in paging order, as [`test_items`] computes them.
#[cfg(test)]
pub(crate) fn test_floors() -> Vec<f32> {
    test_items().iter().map(|item| item.card.floor).collect()
}

#[cfg(test)]
mod tests;
