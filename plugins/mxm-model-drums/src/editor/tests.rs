//! The editor's checks: the collection's four standard ones (opening size, paging and fit, painting
//! inside the viewport, the keyboard cursor), the layout tree's, and this editor's own — the slot
//! rows, the kit-wide output row, the route slots and the sound display.

use super::*;
use nice_plug::params::InternalParamMut;

use mxm_plugin_test::keyboard_checks;
use mxm_plugin_test::{opening_size, paging_checks};

/// Nothing is behind a disclosure in this editor.
const REVEAL: fn(&egui::Context) = |_| {};

type EditorState = (
    usize,
    HashMap<&'static str, Option<String>>,
    PresetUi,
    mxm_ui::navigation::State,
);

fn editor_state(params: &MxmModelDrumsParams) -> EditorState {
    (
        0,
        HashMap::new(),
        PresetUi::at(crate::preset::Library::at(None), params),
        mxm_ui::navigation::State::default(),
    )
}

/// Drives `panel` with throwaway editor state.
fn drive<'a>(
    params: &'a MxmModelDrumsParams,
    telemetry: &'a Telemetry,
    setter: &'a ParamSetter<'a>,
    state: &'a mut EditorState,
) -> impl FnMut(&mut Ui) + 'a {
    move |ui| {
        let (slot, text_entry, presets, nav) = state;
        panel(
            ui,
            params,
            telemetry,
            setter,
            slot,
            text_entry,
            presets,
            nav,
            // No host here, so no executor: Export draws disabled, as it does with Resample off.
            None,
            &|slot| telemetry.signals.request_audition(slot),
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    Begin,
    Set,
    End,
}

/// A host that applies each write at once and records every gesture call in order, by the
/// parameter pointer's debug text.
#[derive(Default)]
struct RecordingHost {
    calls: std::sync::Mutex<Vec<(Call, String)>>,
}

impl RecordingHost {
    fn calls(&self) -> Vec<(Call, String)> {
        self.calls.lock().unwrap().clone()
    }

    fn record(&self, call: Call, param: nice_plug::params::internals::ParamPtr) {
        self.calls
            .lock()
            .unwrap()
            .push((call, format!("{param:?}")));
    }
}

impl nice_plug::context::gui::GuiContextInner for RecordingHost {
    // A test double has no host to ask for a restart (nice-plug 0.4).
    fn request_restart(&self) {}
    fn plugin_api(&self) -> nice_plug::prelude::PluginApi {
        nice_plug::prelude::PluginApi::Clap
    }

    unsafe fn raw_begin_set_parameter(&self, param: nice_plug::params::internals::ParamPtr) {
        self.record(Call::Begin, param);
    }

    unsafe fn raw_set_parameter_normalized(
        &self,
        param: nice_plug::params::internals::ParamPtr,
        normalized: f32,
    ) {
        self.record(Call::Set, param);
        // SAFETY: the test owns the parameters and no other thread touches them.
        unsafe {
            param._internal_set_normalized_value(normalized);
        }
    }

    unsafe fn raw_end_set_parameter(&self, param: nice_plug::params::internals::ParamPtr) {
        self.record(Call::End, param);
    }

    fn get_state(&self) -> nice_plug::prelude::PluginState {
        nice_plug::prelude::PluginState {
            version: String::new(),
            params: Default::default(),
            fields: Default::default(),
        }
    }

    fn set_state(&self, _state: nice_plug::prelude::PluginState) {}
}

/// Sets route `r` of `slot` to `source` on `target` at `amount`.
fn route(
    params: &MxmModelDrumsParams,
    slot: usize,
    r: usize,
    source: SourceChoice,
    target: RouteTarget,
    amount: f32,
) {
    let route = params.slots[slot].routes.all()[r];
    // SAFETY: exclusive test ownership; no process or GUI thread exists.
    unsafe {
        route.source._internal_set_plain_value(source);
        route
            .target
            ._internal_set_plain_value(target.index() as i32);
        route.amount._internal_set_plain_value(amount);
    }
}

/// Every slot's four routes on four knobs of four cards, at full negative depth — the widest
/// reading a row shows — so every route control is painted.
fn present_every_route(params: &MxmModelDrumsParams) {
    let knobs = [
        RouteTarget::Control(1),
        RouteTarget::Control(8),
        RouteTarget::Control(15),
        RouteTarget::Level,
    ];
    for slot in 0..SLOT_COUNT {
        for (r, target) in knobs.into_iter().enumerate() {
            route(params, slot, r, SOURCES[r], target, -1.0);
        }
    }
}

/// Every id the editor may register from the keyboard: this plugin's parameters but the ones no
/// control draws — a route's target, which is the knob its row sits under and is written by adding
/// the route; and each slot's controls its model's panel hides (`shows`) — plus the kit-wide output
/// row.
fn keyboard_reachable_ids(params: &MxmModelDrumsParams) -> Vec<String> {
    use mxm_preset::Instrument;
    let unshown: Vec<&str> = (0..SLOT_COUNT)
        .flat_map(|slot| {
            let model = params.slots[slot].model_id();
            (1..=CONTROLS)
                .filter(move |&k| !shows(model, k))
                .map(move |k| slot_ids(slot)[at::control(k)])
        })
        .collect();
    let hidden =
        |id: &str| id.starts_with("route") && id.contains("_target_") || unshown.contains(&id);
    let mut ids: Vec<String> = params
        .parameters()
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| !hidden(id))
        .map(str::to_owned)
        .collect();
    ids.push(KIT_OUTPUTS_ID.to_owned());
    // Each slot's name box and waveform: not parameters, but in the cursor's reach.
    ids.extend(SLOT_NAME_KEYS.iter().map(|key| (*key).to_owned()));
    ids.extend(SLOT_WAVE_KEYS.iter().map(|key| (*key).to_owned()));
    // Each `+` trigger that offers a source: not a parameter either.
    for (slot, p) in params.slots.iter().enumerate() {
        let model = p.model_id();
        let targets = (1..=CONTROLS)
            .filter(|&k| shows(model, k))
            .map(|k| RouteTarget::Control(k as u8))
            .chain([RouteTarget::Level, RouteTarget::Pan]);
        for target in targets {
            if !offered(p, target).is_empty() {
                ids.push(modulate_key(slot, target));
            }
        }
    }
    ids
}

/// **The editor opens at the quarter-4K budget, hugged** (the owner, 2026-09-09), **whichever model
/// the selected slot plays**: each draws its own controls, and selecting one with more than the
/// window was hugged to would split the cards onto pages. Not the three models with a Noise card:
/// no window in the budget holds a seventh card in the row, and one tall enough for a second row
/// would stand half empty for every other model, so theirs take two pages.
#[test]
fn the_opening_size_is_the_budget_hugged() {
    let params = MxmModelDrumsParams::default();
    let telemetry = Telemetry::default();
    let host = RecordingHost::default();
    let setter = ParamSetter::new(&host);
    let mut most = egui::Vec2::ZERO;
    for spec in crate::params::AVAILABLE_MODELS
        .iter()
        .filter(|spec| knobs(spec.id, 4).is_empty())
    {
        // SAFETY: exclusive test ownership; no process or GUI thread exists.
        unsafe {
            params.slots[0]
                .model
                ._internal_set_plain_value(i32::from(spec.id.0))
        };
        let mut state = editor_state(&params);
        let size = opening_size::derive(
            &REVEAL,
            &mut drive(&params, &telemetry, &setter, &mut state),
        );
        most = most.max(size.expect("the panel plans a page at the budget"));
    }
    opening_size::is_hugged_to(egui::vec2(REFERENCE.0 as f32, REFERENCE.1 as f32), most);
}

/// The app bar holds in the narrowest window: its `…` menu whole and nothing drawn over anything.
#[test]
fn the_app_bar_holds_in_the_minimum_window() {
    let params = MxmModelDrumsParams::default();
    let telemetry = Telemetry::default();
    let host = RecordingHost::default();
    let setter = ParamSetter::new(&host);
    let mut state = editor_state(&params);
    opening_size::bar_holds_from_the_minimum(
        egui::vec2(MINIMUM.0 as f32, MINIMUM.1 as f32),
        &mut drive(&params, &telemetry, &setter, &mut state),
    );
}

/// Every card reachable on some page, at every size and both scales.
#[test]
fn every_dynamic_page_fits_and_every_card_is_reachable() {
    let params = MxmModelDrumsParams::default();
    let telemetry = Telemetry::default();
    let host = RecordingHost::default();
    let setter = ParamSetter::new(&host);
    let mut state = editor_state(&params);
    paging_checks::verify(
        &test_items(),
        &[
            egui::vec2(REFERENCE.0 as f32, REFERENCE.1 as f32),
            egui::vec2(MINIMUM.0 as f32, MINIMUM.1 as f32),
            egui::vec2(717.0, 562.0),
            egui::vec2(900.0, 700.0),
            egui::vec2(1280.0, 800.0),
        ],
        drive(&params, &telemetry, &setter, &mut state),
    );
}

/// The advertised minimum holds the widest card, measured from the pager.
#[test]
fn the_widest_card_fits_the_pager_viewport_at_the_advertised_minimum() {
    let params = MxmModelDrumsParams::default();
    let telemetry = Telemetry::default();
    let host = RecordingHost::default();
    let setter = ParamSetter::new(&host);
    let mut state = editor_state(&params);
    let mut panel = drive(&params, &telemetry, &setter, &mut state);
    let widest = test_floors().into_iter().fold(0.0_f32, f32::max);
    let context = egui::Context::default();
    mxm_ui::typography::apply(&context);
    mxm_ui::theme::apply(&context);
    context.all_styles_mut(|style| style.animation_time = 0.0);
    let size = egui::vec2(MINIMUM.0 as f32, MINIMUM.1 as f32);
    for _ in 0..4 {
        let mut output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            },
            &mut panel,
        );
        output.textures_delta.clear();
    }
    let report = mxm_ui::paging::editor::report(&context).expect("a paged panel");
    assert!(
        report.viewport.width() >= widest,
        "the minimum window {size:?} gives the pager {} pt, the widest card needs {widest}",
        report.viewport.width()
    );
}

/// A slot playing any other model keeps every card within the kick's widest, so the advertised
/// minimum holds whichever model a slot plays: their knobs sit in rows of three, as the kick's do.
#[test]
fn every_models_slot_keeps_every_card_within_the_kicks_widest() {
    let widest = test_floors().into_iter().fold(0.0_f32, f32::max);
    for spec in &crate::params::AVAILABLE_MODELS[1..] {
        let params = MxmModelDrumsParams::default();
        // SAFETY: exclusive test ownership; no process or GUI thread exists.
        unsafe {
            params.slots[0]
                .model
                ._internal_set_plain_value(i32::from(spec.id.0))
        };
        assert_eq!(params.slots[0].model_id(), spec.id);
        for (index, item) in items_in(&params, 0).iter().enumerate() {
            assert!(
                item.card.floor <= widest,
                "{}, card {index}: {} pt against the kick's widest {widest}",
                spec.label,
                item.card.floor
            );
        }
    }
}

/// Laid out together, no two cards sit on top of each other.
#[test]
fn no_two_cards_overlap_when_they_are_all_laid_out() {
    let params = MxmModelDrumsParams::default();
    let telemetry = Telemetry::default();
    let host = RecordingHost::default();
    let setter = ParamSetter::new(&host);
    let mut state = editor_state(&params);
    let mut panel = drive(&params, &telemetry, &setter, &mut state);
    let canvas = egui::vec2(REFERENCE.0 as f32, 6_000.0);
    let context = egui::Context::default();
    mxm_ui::typography::apply(&context);
    mxm_ui::theme::apply(&context);
    context.all_styles_mut(|style| style.animation_time = 0.0);
    for _ in 0..3 {
        let mut output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, canvas)),
                ..Default::default()
            },
            &mut panel,
        );
        output.textures_delta.clear();
    }
    let rects: Vec<egui::Rect> = mxm_ui::paging::editor::report(&context)
        .expect("a paged panel")
        .visible
        .iter()
        .map(|(_, rect)| *rect)
        .collect();
    assert_eq!(rects.len(), shown_cards(params.slots[0].model_id()).len());
    for (first, a) in rects.iter().enumerate() {
        for (second, b) in rects.iter().enumerate().skip(first + 1) {
            let shared = a.intersect(*b);
            assert!(
                shared.width() <= 0.5 || shared.height() <= 0.5,
                "cards {first} and {second} overlap over {shared:?}"
            );
        }
    }
}

/// No text inside a card is cut off by its own clip, at both sizes and scales, with every route
/// present.
#[test]
fn nothing_paints_outside_the_viewport_at_any_supported_size() {
    let params = MxmModelDrumsParams::default();
    present_every_route(&params);
    let telemetry = Telemetry::default();
    let host = RecordingHost::default();
    let setter = ParamSetter::new(&host);
    let items = test_items();
    for physical in [
        egui::vec2(REFERENCE.0 as f32, REFERENCE.1 as f32),
        egui::vec2(MINIMUM.0 as f32, MINIMUM.1 as f32),
    ] {
        for scale in [1.0, 2.0] {
            let size = physical / scale;
            let mut state = editor_state(&params);
            let mut panel = drive(&params, &telemetry, &setter, &mut state);
            let context = egui::Context::default();
            context.set_pixels_per_point(scale);
            mxm_ui::typography::apply(&context);
            mxm_ui::theme::apply(&context);
            context.all_styles_mut(|style| style.animation_time = 0.0);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            for item in &items {
                mxm_ui::paging::editor::request_card(&context, item.key);
                let mut last = None;
                for _ in 0..4 {
                    let mut output = context.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        &mut panel,
                    );
                    output.textures_delta.clear();
                    last = Some(output.shapes);
                }
                let report = mxm_ui::paging::editor::report(&context).expect("a plan");
                for clipped in last.into_iter().flatten() {
                    let egui::Shape::Text(text) = &clipped.shape else {
                        continue;
                    };
                    let painted = text.visual_bounding_rect();
                    if !painted.is_positive() {
                        continue;
                    }
                    let visible = painted.intersect(clipped.clip_rect);
                    let lost = painted.width() - visible.width().max(0.0);
                    // The app bar carries the preset name, which truncates by design.
                    let in_the_app_bar = clipped.clip_rect.height() < 64.0;
                    // A page holding a card wider than the window scrolls (the pager's overflow
                    // page: the Kit card's 4 × 4 at 2x of the minimum), and its viewport cuts
                    // whatever straddles its edge: scrolled, not squeezed. Only that much is
                    // excused; a cut inside the viewport is still a squeeze.
                    let scrolled = if report.scrolling {
                        painted.width() - painted.intersect(report.viewport).width().max(0.0)
                    } else {
                        0.0
                    };
                    assert!(
                        lost - scrolled <= 1.0 || in_the_app_bar,
                        "card {:?} at {physical:?} x{scale}: {lost:.1} pt of {:?} clipped",
                        item.card.title,
                        text.galley.text()
                    );
                }
            }
        }
    }
}

/// A control whose `navigation::at` scope was forgotten paints as before and is unreachable from
/// the keyboard; this is what says so.
#[test]
fn the_keyboard_cursor_reaches_and_operates_every_parameter() {
    let params = MxmModelDrumsParams::default();
    let telemetry = Telemetry::default();
    let recorder = Arc::new(keyboard_checks::Recorder::default());
    let setter = ParamSetter::new(recorder.as_ref());
    let mut state = editor_state(&params);
    let owned = keyboard_reachable_ids(&params);
    let reachable: Vec<&str> = owned.iter().map(String::as_str).collect();
    // The cursor opens on slot 1's name, which is no parameter: the edit is proved on its Mute, as
    // the drum machine's is.
    keyboard_checks::the_cursor_reaches_and_operates_from(
        egui::vec2(REFERENCE.0 as f32, REFERENCE.1 as f32),
        &test_items(),
        keyboard_checks::Coverage::Within(&reachable),
        slot_ids(0)[at::MUTE],
        &REVEAL,
        &recorder,
        &mut drive(&params, &telemetry, &setter, &mut state),
    );
}

/// The cursor reaches every slot's every control and route, not merely nothing unexpected: the
/// editor paints one slot at a time, so every slot is walked, with every route present.
#[test]
fn the_keyboard_cursor_reaches_every_slot_and_every_route() {
    let params = MxmModelDrumsParams::default();
    present_every_route(&params);
    let telemetry = Telemetry::default();
    let recorder = Arc::new(keyboard_checks::Recorder::default());
    let setter = ParamSetter::new(recorder.as_ref());
    let items = test_items();
    let mut found = std::collections::HashSet::new();
    for slot in 0..SLOT_COUNT {
        let mut state = editor_state(&params);
        state.0 = slot;
        let mut panel = drive(&params, &telemetry, &setter, &mut state);
        let session =
            keyboard_checks::Session::new(egui::vec2(REFERENCE.0 as f32, REFERENCE.1 as f32));
        for item in &items {
            mxm_ui::paging::editor::request_card(session.context(), item.key);
            REVEAL(session.context());
            session.settle(&mut panel);
            found.extend(session.registered());
        }
    }
    let expected = keyboard_reachable_ids(&params);
    let missing: Vec<&String> = expected.iter().filter(|id| !found.contains(*id)).collect();
    assert!(missing.is_empty(), "never reach the cursor: {missing:?}");
    let unknown: Vec<&String> = found.iter().filter(|id| !expected.contains(id)).collect();
    assert!(unknown.is_empty(), "not this plugin's: {unknown:?}");
}

/// Adding a source to a knob takes the first free route in one bracketed gesture — its source, its
/// target and its depth at zero — and a knob that already had the slot keeps its depth.
#[test]
fn adding_a_route_takes_the_first_free_slot_in_one_gesture() {
    let params = MxmModelDrumsParams::default();
    // Route 1 busy on Level; routes 2–4 free.
    route(&params, 0, 0, SourceChoice::Lfo1, RouteTarget::Level, 0.5);
    let p = &params.slots[0];
    // A leftover depth in route 2, aimed elsewhere, is not inherited.
    // SAFETY: exclusive test ownership.
    unsafe { p.routes.route2.amount._internal_set_plain_value(0.7) };
    let host = RecordingHost::default();
    let setter = ParamSetter::new(&host);
    add_route(p, RouteTarget::Control(1), SourceChoice::Wheel, &setter);
    assert_eq!(p.routes.route2.source.value(), SourceChoice::Wheel);
    assert_eq!(target_of(&p.routes.route2), RouteTarget::Control(1));
    assert_eq!(p.routes.route2.amount.value(), 0.0);
    assert_eq!(routes_on(p, RouteTarget::Control(1)), vec![1]);
    let calls = host.calls();
    let phase = |call: Call| match call {
        Call::Begin => 0,
        Call::Set => 1,
        Call::End => 2,
    };
    assert_eq!(calls.len(), 9, "three writes, each bracketed: {calls:?}");
    assert!(calls.windows(2).all(|w| phase(w[0].0) <= phase(w[1].0)));

    // Removed and added back, the route keeps its depth.
    // SAFETY: as above.
    unsafe {
        p.routes.route2.amount._internal_set_plain_value(-0.4);
        p.routes
            .route2
            .source
            ._internal_set_plain_value(SourceChoice::Off);
    }
    assert!(routes_on(p, RouteTarget::Control(1)).is_empty());
    add_route(p, RouteTarget::Control(1), SourceChoice::Lfo2, &setter);
    assert_eq!(p.routes.route2.amount.value(), -0.4);
    assert_eq!(p.routes.route2.source.value(), SourceChoice::Lfo2);
}

/// With every slot taken, nothing more is offered anywhere; a knob's own sources are never offered
/// twice.
#[test]
fn a_knob_offers_what_it_can_still_take() {
    let params = MxmModelDrumsParams::default();
    let p = &params.slots[0];
    assert_eq!(offered(p, RouteTarget::Control(1)).len(), SOURCES.len());
    route(
        &params,
        0,
        0,
        SourceChoice::Lfo1,
        RouteTarget::Control(1),
        0.2,
    );
    assert!(!offered(p, RouteTarget::Control(1)).contains(&SourceChoice::Lfo1));
    assert!(offered(p, RouteTarget::Control(2)).contains(&SourceChoice::Lfo1));
    for (r, source) in SOURCES.iter().enumerate().take(ROUTES).skip(1) {
        route(&params, 0, r, *source, RouteTarget::Pan, 0.2);
    }
    assert!(offered(p, RouteTarget::Control(2)).is_empty());
    assert!(free_route(p, RouteTarget::Control(2)).is_none());
}

fn with_outputs(outputs: [i32; SLOT_COUNT]) -> MxmModelDrumsParams {
    let params = MxmModelDrumsParams::default();
    for (slot, output) in params.slots.iter().zip(outputs) {
        // SAFETY: exclusive test ownership; no process or GUI thread exists.
        unsafe { slot.output._internal_set_plain_value(output) };
    }
    params
}

const MAIN: [i32; SLOT_COUNT] = [0; SLOT_COUNT];
const OWN: [i32; SLOT_COUNT] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
const SHARED: [i32; SLOT_COUNT] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 12, 14, 15, 16];

#[test]
fn kit_outputs_are_read_from_the_sixteen_settings_and_set_in_one_balanced_edit() {
    assert_eq!(KitOutputs::of(&with_outputs(MAIN)), KitOutputs::Main);
    assert_eq!(KitOutputs::of(&with_outputs(OWN)), KitOutputs::Own);
    assert_eq!(KitOutputs::of(&with_outputs(SHARED)), KitOutputs::Mixed);
    for start in [MAIN, OWN, SHARED] {
        for own in [true, false] {
            let params = with_outputs(start);
            let host = RecordingHost::default();
            let setter = ParamSetter::new(&host);
            route_every_slot(&params, &setter, own);
            let expected = if own { OWN } else { MAIN };
            for (slot, output) in params.slots.iter().zip(expected) {
                assert_eq!(slot.output.value(), output);
            }
            let moved = start
                .iter()
                .zip(expected)
                .filter(|(a, b)| **a != *b)
                .count();
            assert_eq!(host.calls().len(), 3 * moved, "{start:?} own={own}");
        }
    }
}

#[test]
fn routing_every_slot_leaves_a_loaded_kit_clean() {
    let params = MxmModelDrumsParams::default();
    mxm_preset::mark_loaded(&params, "Kit", mxm_preset::Origin::Factory);
    let host = RecordingHost::default();
    let setter = ParamSetter::new(&host);
    route_every_slot(&params, &setter, true);
    assert!(!mxm_preset::loaded(&params).is_modified());
}

#[test]
fn an_unavailable_current_id_is_shown_but_never_offered() {
    for id in [ModelId::OFF, ModelId::MEMBRANE_KICK, ModelId(200)] {
        let options = model_options(id);
        assert_eq!(options.len(), AVAILABLE_MODELS.len() + 1);
        assert_eq!(options.last().unwrap(), &model_name(id));
    }
    assert_eq!(
        model_options(ModelId::RINGING_KICK),
        vec![
            "Ringing kick",
            "Snare",
            "Damped kick",
            "Big Red Kick 24 open",
            "Big Red Snare 14 A",
            "Big Red Snare 14 B",
            "Big Red Tom 14",
            "Big Red Tom 15",
            "Big Red Tom 18",
            "Big Red Tom 22",
            "Big Red Hi-hat closed",
            "Big Red Hi-hat open",
            "Big Red Crash 17",
            "Big Red Crash 17 sizzle",
            "Big Red Ride 22",
            "Big Red Ride 22 bell",
            "Big Red Ride 19 sizzle",
            "Big Red China 18",
            "Big Red Stack",
            "Big Red Crash 17 choke",
            "Big Red Crash 17 sizzle choke",
            "Big Red China 18 choke",
            "Big Red Snare 14 sidestick",
            "Big Red Tom 14 mallet",
            "Big Red Tom 14 rim click",
            "Big Red Tom 14 brush",
            "Big Red Snare 14 rimshot",
            "Big Red Snare 14 rim click",
            "Big Red Hi-hat half-open",
            "Big Red Tom 15 rim click",
            "Big Red Tom 22 rim click",
            "Big Red Ride 22 edge",
            "Big Red China 18 mallet",
            "Big Red China 18 brush",
            "Big Red Hi-hat foot chick",
            "Big Red Hi-hat foot splash",
            "Big Red Ride 19 sizzle edge",
            "Big Red Snare 14 mallet",
            "Big Red Tom 15 mallet",
            "Big Red Tom 18 mallet",
            "Big Red Crash 17 mallet",
            "Big Red Ride 22 mallet",
            "Big Red Ride 22 brush",
            "Big Red Ride 19 sizzle brush",
            "Big Red Hi-hat closed brush",
            "Big Red Hi-hat open brush",
            "Big Red Tom 22 mallet",
            "Big Red Crash 17 sizzle mallet",
            "Big Red Ride 19 sizzle mallet",
            "Big Red Snare 14 brush",
            "Big Red Tom 22 brush",
            "Big Red Crash 17 brush",
            "Big Red Crash 17 sizzle brush",
            "Big Red Snare 14 edge",
            "Big Red Tom 18 brush",
            "Big Red Hi-hat quarter-open",
            "Big Red Tom 18 rim click",
            "Big Red Tom 15 brush",
        ]
    );
}

/// The display is the kick's own sound at the slot's controls: finite, normalised, and moved by
/// what the controls move.
#[test]
fn the_sound_display_follows_the_controls() {
    let reference = [0.0f32; CONTROLS];
    let mut longer = reference;
    longer[1] = 0.5;
    let mut higher = reference;
    higher[0] = 0.5;
    let draw = |c: &[f32; CONTROLS]| render_sound_preview(ModelId::RINGING_KICK, c, 0);
    let (a, b, c) = (draw(&reference), draw(&longer), draw(&higher));
    for sample in a.low.iter().chain(&a.high) {
        assert!(sample.is_finite() && (-1.0..=1.0).contains(sample));
    }
    assert_ne!(a.high, b.high, "Decay moved nothing");
    assert_ne!(
        a.high[..shell_kit::ATTACK_BINS],
        c.high[..shell_kit::ATTACK_BINS],
        "Tune moved nothing"
    );
    assert_ne!(
        preview_signature(ModelId::RINGING_KICK, &reference),
        preview_signature(ModelId::RINGING_KICK, &longer)
    );
}

/// The readings are the model's: at zero the reference, at the ends the stated reaches.
#[test]
fn the_knobs_read_in_the_models_units() {
    assert_eq!(control_reading(ModelId::RINGING_KICK, 1, 0.0), "+0.0 st");
    assert_eq!(control_reading(ModelId::RINGING_KICK, 1, 1.0), "+24.0 st");
    assert_eq!(control_reading(ModelId::RINGING_KICK, 2, 0.0), "×1.00");
    // An eighth, its tie rounded to even.
    assert_eq!(control_reading(ModelId::RINGING_KICK, 2, -1.0), "×0.12");
    assert_eq!(control_reading(ModelId::RINGING_KICK, 8, 1.0), "+12.0 dB");
    assert_eq!(control_reading(ModelId::RINGING_KICK, 8, -1.0), "Off");
    assert_eq!(control_reading(ModelId::RINGING_KICK, 5, -1.0), "×0.00");
}

use mxm_plugin_test::tree_checks;

/// A slot's model selector keeps its search under its widget id, and a search must survive
/// choosing another slot. So each cell's `Ui`, which its selector's id is made from, is the same
/// whichever slot the card was built for.
#[test]
fn each_slots_model_selector_keeps_its_id_whichever_slot_is_selected() {
    let params = MxmModelDrumsParams::default();
    let ctx = egui::Context::default();
    let mut ids = Vec::new();
    for selected in [0, SLOT_COUNT - 1] {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let tree = card(
                ui,
                KIT_CARD,
                &params,
                selected,
                params.slots[selected].model_id(),
            );
            let mut cells = Vec::new();
            mxm_ui::tree::show(ui, &mxm_ui::LIGHT, &tree, |ui, leaf, _| {
                if let Leaf::Slot(slot) = leaf {
                    cells.push((*slot, ui.id()));
                }
            });
            ids.push(cells);
        });
        output.textures_delta.clear();
    }
    assert_eq!(
        ids[0].len(),
        SLOT_COUNT,
        "the Kit card draws every slot's cell"
    );
    assert_eq!(
        ids[0], ids[1],
        "a cell's id follows its slot, not the selection"
    );
}

/// Runs the layout tree's checks over `cards` with `slot` selected: each card's floor holds its
/// content, the height its tree states is what it draws, and every leaf stays in its room. The Kit
/// card is checked twice: at its floor, and again at its content floor, a cell a line, so the width
/// a cell states is held to what it paints even though the editor never draws the card that
/// narrow.
fn check_cards(state: &str, params: &MxmModelDrumsParams, slot: usize, cards: &[usize]) {
    let host = RecordingHost::default();
    let setter = ParamSetter::new(&host);
    let items = items_in(params, slot);
    let model = params.slots[slot].model_id();
    let checks = cards.iter().flat_map(|&index| {
        let floor = items
            .iter()
            .find(|item| item.key.0 == index as u64)
            .expect("a card the slot shows")
            .card
            .floor;
        let content = (index == KIT_CARD).then(|| content_floor(params, slot, index));
        std::iter::once((index, floor)).chain(content.map(|floor| (index, floor)))
    });
    for (index, floor) in checks {
        let mut selected = slot;
        let mut entries = HashMap::new();
        let mut live = Live {
            params,
            setter: &setter,
            selected_slot: &mut selected,
            entries: &mut entries,
            // Half-lit, so every cell paints its flash too.
            peaks: [0.5; SLOT_COUNT],
            text_editing: false,
            tempo: Some(120.0),
            audition: &|_| {},
        };
        tree_checks::card(
            &|_| {},
            state,
            TITLES[index],
            floor,
            &|ui| card(ui, index, params, slot, model),
            &mut |ui, leaf, rect| paint(ui, &mxm_ui::LIGHT, leaf, rect, &mut live),
        );
    }
}

/// Card `index`'s content floor alone — its tree's narrowest and the card's chrome, with no
/// usability minimum — in a scratch editor context.
fn content_floor(params: &MxmModelDrumsParams, slot: usize, index: usize) -> f32 {
    let ctx = egui::Context::default();
    mxm_ui::typography::apply(&ctx);
    mxm_ui::theme::apply(&ctx);
    let model = params.slots[slot].model_id();
    let mut floor = 0.0;
    for _ in 0..3 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let body = mxm_ui::shell::body_ui(ui);
            floor = mxm_ui::tree::card_floor(
                &body,
                TITLES[index],
                &card(&body, index, params, slot, model),
            );
        });
        output.textures_delta.clear();
    }
    floor
}

/// Every card the slot shows, in every state that changes what it holds: Init, whose kick hides its
/// Noise card; the ringing kick, which shows every card; every route present at full negative
/// depth; all four on one knob; every LFO synced; the last slot selected; an unavailable model,
/// whose cards stay and are disabled.
#[test]
fn every_card_passes_the_tree_checks_in_every_state() {
    let init = MxmModelDrumsParams::default();
    assert!(shown_cards(init.slots[0].model_id()).len() < TITLES.len());
    check_cards("init", &init, 0, &shown_cards(init.slots[0].model_id()));

    let kick = MxmModelDrumsParams::default();
    // SAFETY: exclusive test ownership.
    unsafe {
        kick.slots[0]
            .model
            ._internal_set_plain_value(i32::from(ModelId::RINGING_KICK.0))
    };
    let every: Vec<usize> = (0..TITLES.len()).collect();
    assert_eq!(shown_cards(kick.slots[0].model_id()), every);
    check_cards("the ringing kick", &kick, 0, &every);

    let revealed = MxmModelDrumsParams::default();
    present_every_route(&revealed);
    check_cards(
        "every route present",
        &revealed,
        0,
        &shown_cards(revealed.slots[0].model_id()),
    );

    let stacked = MxmModelDrumsParams::default();
    for (r, source) in SOURCES.iter().take(ROUTES).enumerate() {
        route(&stacked, 0, r, *source, RouteTarget::Control(1), -1.0);
    }
    check_cards("four routes on Tune", &stacked, 0, &[2]);

    let synced = MxmModelDrumsParams::default();
    for sync in [&synced.lfo1_sync, &synced.lfo2_sync, &synced.lfo3_sync] {
        // SAFETY: exclusive test ownership.
        unsafe { sync._internal_set_plain_value(true) };
    }
    check_cards("every LFO synced", &synced, 0, &[1]);

    check_cards(
        "slot 16 selected",
        &init,
        SLOT_COUNT - 1,
        &shown_cards(init.slots[SLOT_COUNT - 1].model_id()),
    );

    let unavailable = MxmModelDrumsParams::default();
    // SAFETY: exclusive test ownership.
    unsafe { unavailable.slots[0].model._internal_set_plain_value(200) };
    assert_eq!(shown_cards(unavailable.slots[0].model_id()), every);
    check_cards("an unavailable model", &unavailable, 0, &every);
}

/// **A preset changing a slot's model never breaks the open editor's frame** (the owner,
/// 2026-10-25, of a crash "during changing presets"): every factory kit loaded and a slot's page
/// drawn after it, while a second thread, as a host applying a preset does, keeps switching every
/// slot between a model that shows every card (the ringing kick) and one that hides its Noise
/// (the kit's kick). A frame that read the model twice listed one page and built another, an index
/// past the list's end; this caught it within the first kits.
#[test]
fn a_preset_changing_the_models_never_breaks_the_open_editor() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let params = MxmModelDrumsParams::default();
    let telemetry = Telemetry::default();
    let host = RecordingHost::default();
    let setter = ParamSetter::new(&host);
    let map: HashMap<String, ParamPtr> = params
        .param_map()
        .into_iter()
        .map(|(id, ptr, _)| (id, ptr))
        .collect();
    let every = ModelId::RINGING_KICK;
    let hides = ModelId::KICK_24_OPEN;
    assert_ne!(shown_cards(every), shown_cards(hides));
    let stop = AtomicBool::new(false);
    // Stops the writer however the frames end: the scope joins it before a panic is passed on.
    struct Stop<'a>(&'a AtomicBool);
    impl Drop for Stop<'_> {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }
    std::thread::scope(|scope| {
        let _stop = Stop(&stop);
        scope.spawn(|| {
            for model in [every, hides].into_iter().cycle() {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                for slot in &params.slots {
                    // SAFETY: an atomic store, as a host's thread writes a parameter.
                    unsafe { slot.model._internal_set_plain_value(i32::from(model.0)) };
                }
            }
        });
        let context = egui::Context::default();
        mxm_ui::typography::apply(&context);
        mxm_ui::theme::apply(&context);
        context.all_styles_mut(|style| style.animation_time = 0.0);
        let mut state = editor_state(&params);
        for (n, &(_, text)) in crate::preset::FACTORY_FILES.iter().enumerate() {
            let kit = mxm_preset::Preset::parse(text, crate::CLAP_ID).expect("a kit parses");
            for (id, value) in &kit.params {
                if let Some(ptr) = map.get(id) {
                    // SAFETY: an atomic store, as the preset browser's writes land.
                    unsafe { ptr._internal_set_normalized_value(value.v) };
                }
            }
            state.0 = n % SLOT_COUNT;
            let mut panel = drive(&params, &telemetry, &setter, &mut state);
            let mut output = context.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(REFERENCE.0 as f32, REFERENCE.1 as f32),
                    )),
                    ..Default::default()
                },
                &mut panel,
            );
            output.textures_delta.clear();
        }
    });
}

/// **The page is listed and built from one reading of the slot's model** (`items_for`, `card`):
/// built for a model other than the one the slot's parameter holds by then, as when a preset
/// changes it mid-frame, the page is still whole, each card it lists built for that model.
#[test]
fn the_page_is_built_from_one_reading_of_the_model() {
    // Slot 1 plays Init's kit kick, which hides its Noise card; the ringing kick shows every card.
    let params = MxmModelDrumsParams::default();
    assert!(shown_cards(params.slots[0].model_id()).len() < TITLES.len());
    let context = egui::Context::default();
    mxm_ui::typography::apply(&context);
    mxm_ui::theme::apply(&context);
    for read in [ModelId::RINGING_KICK, params.slots[0].model_id()] {
        let mut output = context.run_ui(egui::RawInput::default(), |ui| {
            let items = items_for(ui, &params, 0, read);
            let cards = shown_cards(read);
            assert_eq!(
                items
                    .iter()
                    .map(|item| item.key.0 as usize)
                    .collect::<Vec<_>>(),
                cards
            );
            for &index in &cards {
                let tree = card(ui, index, &params, 0, read);
                assert!(mxm_ui::tree::card_floor(ui, TITLES[index], &tree) > 0.0);
            }
        });
        output.textures_delta.clear();
    }
}

/// Every page at the opening size and at the minimum width, light and dark, every slot's waveform
/// drawn, for review:
/// `MXM_PICTURES=after cargo test -p mxm-model-drums --lib tree_pictures -- --ignored`, written
/// below the build's target folder (`CARGO_TARGET_DIR`, else the repository's), in
/// `layout-tree/mxm-model-drums/<tag>/<width>x<height>/`.
#[test]
#[ignore = "renders through wgpu; run by hand"]
fn tree_pictures() {
    let tag = std::env::var("MXM_PICTURES").unwrap_or_else(|_| "after".to_owned());
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"),
        std::path::PathBuf::from,
    );
    let dir = target.join("layout-tree/mxm-model-drums").join(tag);
    let params = MxmModelDrumsParams::default();
    let telemetry = Telemetry::default();
    let host = RecordingHost::default();
    let setter = ParamSetter::new(&host);
    for (width, height) in [REFERENCE, (MINIMUM.0, 900)] {
        let mut state = editor_state(&params);
        let mut panel = drive(&params, &telemetry, &setter, &mut state);
        tree_checks::pictures(
            &|ctx| kit_card::warm(ctx, &params),
            egui::vec2(width as f32, height as f32),
            &dir.join(format!("{width}x{height}")),
            &mut panel,
        );
    }
}

/// A click on a slot's waveform, or OPEN with the cursor on it, selects the slot and strikes it,
/// to hear it while editing (the owner, 2026-10-26, moved to the waveform 2026-11-28); OPEN on a
/// knob still types its value and strikes nothing. Pressing jobs, as the language does.
#[test]
fn a_click_or_open_on_a_slots_waveform_selects_and_strikes_it() {
    use keyboard_checks::{Job, key_of, press};
    let params = MxmModelDrumsParams::default();
    let telemetry = Telemetry::default();
    let recorder = Arc::new(keyboard_checks::Recorder::default());
    let setter = ParamSetter::new(recorder.as_ref());
    let mut state = editor_state(&params);
    let mut panel = drive(&params, &telemetry, &setter, &mut state);
    let session = keyboard_checks::Session::new(egui::vec2(REFERENCE.0 as f32, REFERENCE.1 as f32));
    let none = egui::Modifiers::NONE;
    let open = key_of(Job::from_name("open").unwrap());
    session.settle(&mut panel);
    let spot = |key: &str| {
        mxm_ui::navigation::spots(session.context())
            .into_iter()
            .find(|spot| spot.key == key)
            .unwrap_or_else(|| panic!("{key} is on the opening page"))
    };
    fn click(session: &keyboard_checks::Session, panel: &mut impl FnMut(&mut Ui), at: egui::Pos2) {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        session.frame(panel, vec![egui::Event::PointerMoved(at), button(true)]);
        session.frame(panel, vec![button(false)]);
        session.frame(panel, Vec::new());
    }

    click(&session, &mut panel, spot(SLOT_WAVE_KEYS[2]).rect.center());
    assert_eq!(
        telemetry.signals.take_audition(),
        1 << 2,
        "a click strikes slot 3"
    );

    // The click put the cursor on the waveform; OPEN strikes it again.
    session.frame(&mut panel, press(open, none));
    session.frame(&mut panel, Vec::new());
    assert_eq!(
        telemetry.signals.take_audition(),
        1 << 2,
        "OPEN strikes slot 3"
    );
    drop(panel);
    assert_eq!(state.0, 2, "and selects it");

    // On a knob, OPEN types the value, as everywhere: nothing is struck.
    let mut panel = drive(&params, &telemetry, &setter, &mut state);
    session.settle(&mut panel);
    let controls = &slot_ids(2)[at::control(1)..=at::control(CONTROLS)];
    let knob = mxm_ui::navigation::spots(session.context())
        .into_iter()
        .find(|spot| controls.contains(&spot.key.as_str()))
        .expect("one of slot 3's knobs is on the opening page");
    click(&session, &mut panel, knob.rect.center());
    session.frame(&mut panel, press(open, none));
    session.frame(&mut panel, Vec::new());
    assert_eq!(
        telemetry.signals.take_audition(),
        0,
        "OPEN on a knob strikes nothing"
    );
}

/// OPEN on a slot's name box types a name over the one it is given; Enter keeps it. BACK
/// cancels one, and an empty one gives the slot its name back. Pressing jobs, as the language
/// does, with the cursor put on the box as a click puts it.
#[test]
fn open_on_a_slots_name_types_a_name_and_back_cancels_one() {
    use keyboard_checks::{Job, key_of, press};
    let params = MxmModelDrumsParams::default();
    let telemetry = Telemetry::default();
    let recorder = Arc::new(keyboard_checks::Recorder::default());
    let setter = ParamSetter::new(recorder.as_ref());
    let mut state = editor_state(&params);
    let mut panel = drive(&params, &telemetry, &setter, &mut state);
    let session = keyboard_checks::Session::new(egui::vec2(REFERENCE.0 as f32, REFERENCE.1 as f32));
    let none = egui::Modifiers::NONE;
    let open = key_of(Job::from_name("open").unwrap());
    let back = key_of(Job::Back);
    // The registry is the last frame's, so the box is looked for once the frames settle.
    fn to_the_box(session: &keyboard_checks::Session, panel: &mut impl FnMut(&mut Ui)) {
        session.settle(panel);
        let none = egui::Modifiers::NONE;
        let spot = mxm_ui::navigation::spots(session.context())
            .into_iter()
            .find(|spot| spot.key == SLOT_NAME_KEYS[0])
            .expect("slot 1's name box is on the opening page");
        let at = spot.rect.center();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: none,
        };
        session.frame(panel, vec![egui::Event::PointerMoved(at), button(true)]);
        session.frame(panel, vec![button(false)]);
        session.frame(panel, Vec::new());
    }
    let typed = |text: &str| vec![egui::Event::Text(text.to_owned())];

    to_the_box(&session, &mut panel);
    session.frame(&mut panel, press(open, none));
    session.frame(&mut panel, Vec::new());
    session.frame(&mut panel, typed("subkick"));
    session.frame(&mut panel, press(egui::Key::Enter, none));
    session.frame(&mut panel, Vec::new());
    assert_eq!(params.slot_names.read().unwrap()[0], "subkick");

    to_the_box(&session, &mut panel);
    session.frame(&mut panel, press(open, none));
    session.frame(&mut panel, Vec::new());
    session.frame(&mut panel, typed("crack"));
    session.frame(&mut panel, press(back, none));
    session.frame(&mut panel, Vec::new());
    assert_eq!(
        params.slot_names.read().unwrap()[0],
        "subkick",
        "BACK keeps nothing"
    );

    to_the_box(&session, &mut panel);
    session.frame(&mut panel, press(open, none));
    session.frame(&mut panel, Vec::new());
    session.frame(&mut panel, press(egui::Key::Backspace, none));
    session.frame(&mut panel, press(egui::Key::Enter, none));
    session.frame(&mut panel, Vec::new());
    assert_eq!(
        crate::slot_names::shown(&params)[0].as_deref(),
        Some("bd1"),
        "emptied, it is called what it is again"
    );
}
