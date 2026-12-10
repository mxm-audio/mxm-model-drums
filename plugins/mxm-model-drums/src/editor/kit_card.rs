//! The Kit card: the sixteen slots as a grid of their sounds, each cell its slot's waveform with the
//! slot's controls inside it — mxm-kit's `mxm_drum_shell::kit`, as the drum machine's. What is
//! this instrument's is how a slot is struck for its trace (a copy of its model, alone, at the
//! slot's controls), the trace's signature, and the model selector.

use std::collections::HashMap;

use egui::{Rect, Ui};
use mxm_drum_shell::kit::{self as shell_kit, Toggle, Trace, Traces};
use mxm_ui::theme::Tokens;
use nice_plug::prelude::*;

use super::{
    SLOT_NAME_KEYS, SLOT_WAVE_KEYS, model_name, model_selector, preview_controls,
    preview_signature, render_sound_preview,
};
use crate::params::{MxmModelDrumsParams, SlotParams, at, slot_ids};

fn traces() -> Traces {
    Traces::new("mxm-model-drums")
}

/// Whether a slot is heard: not muted, and soloed when anything is.
fn heard(params: &MxmModelDrumsParams, slot: usize) -> bool {
    let soloing = params.slots.iter().any(|s| s.solo.value());
    let p = &params.slots[slot];
    !p.mute.value() && (!soloing || p.solo.value())
}

/// A slot's trace, rendered off the frame when its sound changed; nothing for a slot playing no
/// model this build has.
fn trace(ctx: &egui::Context, params: &SlotParams, slot: usize) -> Option<Trace> {
    let model = params.model_id();
    let controls = preview_controls(params);
    let signature = preview_signature(model, &controls);
    traces().get(
        ctx,
        slot,
        model.is_available().then_some(signature),
        move || render_sound_preview(model, &controls, signature),
    )
}

/// Renders every slot's waveform into the cache at once — for a test's pictures, which draw a few
/// frames and would otherwise catch the cache half filled.
#[cfg(test)]
pub fn warm(ctx: &egui::Context, params: &MxmModelDrumsParams) {
    for (index, slot) in params.slots.iter().enumerate() {
        let model = slot.model_id();
        if !model.is_available() {
            continue;
        }
        let controls = preview_controls(slot);
        let signature = preview_signature(model, &controls);
        traces().put(
            ctx,
            index,
            render_sound_preview(model, &controls, signature),
        );
    }
}

/// Draws slot `index`'s cell into `rect` (`mxm_drum_shell::kit::show`).
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    tokens: &Tokens,
    rect: Rect,
    params: &MxmModelDrumsParams,
    index: usize,
    selected_slot: &mut usize,
    peak: f32,
    setter: &ParamSetter<'_>,
    entries: &mut HashMap<&'static str, Option<String>>,
    text_editing: bool,
    audition: &dyn Fn(usize),
) {
    let slot = &params.slots[index];
    let current = slot.model_id();
    let name = model_name(current);
    let ids = slot_ids(index);
    let cell = shell_kit::Cell {
        index,
        name_key: SLOT_NAME_KEYS[index],
        wave_key: SLOT_WAVE_KEYS[index],
        mute: Toggle {
            id: ids[at::MUTE],
            param: &slot.mute,
            help: "Silence this slot without cutting off its ring.",
        },
        solo: Toggle {
            id: ids[at::SOLO],
            param: &slot.solo,
            help: "Hear this slot on its own and select it for editing.",
        },
        model: &name,
        heard: heard(params, index) && current.is_available(),
        peak,
        trace: trace(ui.ctx(), slot, index),
    };
    shell_kit::show(
        ui,
        tokens,
        rect,
        params,
        &cell,
        selected_slot,
        setter,
        entries,
        text_editing,
        audition,
        |ui| model_selector(ui, tokens, index, slot, setter),
    );
}
