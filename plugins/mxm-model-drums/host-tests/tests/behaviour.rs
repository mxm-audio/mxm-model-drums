//! mxm-model-drums through MXM Player's real CLAP boundary: ordinary discovery, the stereo layout,
//! a Kit hit that plays the Ringing kick, the general host names, and CLAP state.
//!
//! Build first with `cargo xtask bundle mxm-model-drums --release`.

use mxm_player::session::Session;
use std::path::PathBuf;

const PLUGIN: &str = "dk.mxm.mxm-model-drums";
const SKIP: &str = "skipping: run `cargo xtask bundle mxm-model-drums --release`";

fn bundle() -> Option<PathBuf> {
    let path = mxm_player_harness::workspace_root().join("target/bundled/mxm-model-drums.clap");
    path.exists().then_some(path)
}

fn loaded(name: &str) -> Option<Session> {
    let bundle = bundle()?;
    let search = bundle.parent().unwrap().to_path_buf();
    let mut session = Session::scratch(name, vec![search]);
    session.load(bundle, PLUGIN);
    Some(session)
}

/// Reads the plugin itself: a slot's parameter by its host name.
fn slot_1(session: &mut Session, name: &str) -> (u32, String) {
    let param = session
        .app()
        .engine_mut()
        .read_params()
        .params
        .into_iter()
        .find(|p| p.module == "Slot 1" && p.name == name)
        .unwrap_or_else(|| panic!("no Slot 1 {name}"));
    (param.id, param.text)
}

/// Note `note` at velocity 0.82, held 48 blocks and released for 16, after a two-block settle.
fn render(session: &mut Session, note: u8) -> Vec<f32> {
    session.advance_blocks(2).unwrap();
    session.clear_capture();
    session.app().note_on(note, 0.82);
    session.advance_blocks(48).unwrap();
    session.app().note_off(note);
    session.advance_blocks(16).unwrap();
    session.captured()
}

#[test]
fn player_skips_the_full_layout_and_selects_stereo_compatibility() {
    let Some(mut session) = loaded("model-drums-stereo-layout") else {
        eprintln!("{SKIP}");
        return;
    };
    let plugin = session.state().plugin.expect("loaded model drums");
    assert_eq!(plugin.channels, 2);
    assert!(
        plugin.selection.contains("Stereo compatibility"),
        "{}",
        plugin.selection
    );
    assert_eq!(plugin.params.len(), 650, "the brief's 650 parameters");
}

/// Init plays: two Kit notes each sound, finite and under full scale.
#[test]
fn a_kit_hit_plays_the_ringing_kick() {
    let Some(mut session) = loaded("model-drums-kit-hit") else {
        eprintln!("{SKIP}");
        return;
    };
    for note in [36, 51] {
        let audio = render(&mut session, note);
        let peak = audio.iter().fold(0.0f32, |p, s| p.max(s.abs()));
        assert!(audio.iter().all(|s| s.is_finite()), "note {note}");
        assert!(peak > 0.05 && peak < 1.0, "note {note}: peak {peak}");
    }
}

/// The host sees a slot's sound controls by their general names, and a moved one survives CLAP
/// state.
#[test]
fn a_general_control_round_trips_through_clap_state() {
    let Some(mut session) = loaded("model-drums-state") else {
        eprintln!("{SKIP}");
        return;
    };
    let (tune, reference) = slot_1(&mut session, "Control 1");
    // A continuous parameter's CLAP value is normalised: 0.5 is a control's zero.
    session.app().set_parameter(tune, 0.75);
    session.advance_blocks(2).unwrap();
    let moved = slot_1(&mut session, "Control 1").1;
    assert_ne!(moved, reference);
    assert!(
        session
            .app()
            .run_cli_command("dumpstate")
            .contains("\"ok\"")
    );
    session.app().set_parameter(tune, 0.5);
    session.advance_blocks(2).unwrap();
    assert_eq!(slot_1(&mut session, "Control 1").1, reference);
    assert!(
        session
            .app()
            .run_cli_command("loadstate")
            .contains("\"ok\"")
    );
    assert_eq!(slot_1(&mut session, "Control 1").1, moved);
}

/// A turned control changes the next hit: Tune, Decay and Body, each moved through the host.
#[test]
fn a_turned_control_changes_the_next_hit() {
    let Some(mut session) = loaded("model-drums-turned") else {
        eprintln!("{SKIP}");
        return;
    };
    let reference = render(&mut session, 36);
    for name in ["Control 1", "Control 2", "Control 8"] {
        let (id, _) = slot_1(&mut session, name);
        session.app().set_parameter(id, 0.8);
        session.advance_blocks(2).unwrap();
        let turned = render(&mut session, 36);
        assert_ne!(turned, reference, "{name} moved nothing");
        session.app().set_parameter(id, 0.5);
        session.advance_blocks(2).unwrap();
    }
}

/// Slot 1's Model set to the snare through the host plays the snare: a sound, and not the kick's.
#[test]
fn the_model_selector_plays_the_snare() {
    let Some(mut session) = loaded("model-drums-snare") else {
        eprintln!("{SKIP}");
        return;
    };
    let kick = render(&mut session, 36);
    let (id, _) = slot_1(&mut session, "Model");
    // CLAP's values are the parameter's own: the model's id.
    session.app().set_parameter(id, 4.0);
    session.advance_blocks(2).unwrap();
    assert_eq!(slot_1(&mut session, "Model").1, "Snare");
    let snare = render(&mut session, 36);
    let peak = snare.iter().fold(0.0f32, |p, s| p.max(s.abs()));
    assert!(snare.iter().all(|s| s.is_finite()));
    assert!(peak > 0.05 && peak < 1.0, "peak {peak}");
    assert_ne!(snare, kick);
}
