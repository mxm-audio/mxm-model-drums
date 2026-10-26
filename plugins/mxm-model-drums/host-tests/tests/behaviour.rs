//! mxm-model-drums through MXM Player's real CLAP boundary: ordinary discovery, the stereo layout,
//! Init's kit on every Kit note, the general host names, CLAP state, a model built on demand, and
//! soft hits on a loud crash's ring.
//!
//! Build first with `cargo xtask bundle mxm-model-drums --release`.

use mxm_player::session::Session;
use std::path::PathBuf;

const PLUGIN: &str = "dk.mxm.mxm-model-drums";
const SKIP: &str = "skipping: run `cargo xtask bundle mxm-model-drums --release`";

fn bundle() -> Option<PathBuf> {
    mxm_player_harness::host_test::plugin_bundle("mxm-model-drums").map(|(_, file)| file)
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
    assert_eq!(
        plugin.params.len(),
        651,
        "the brief's 650 parameters and Resample's"
    );
}

/// Init plays its kit: every Kit note sounds, finite and under full scale.
#[test]
fn every_kit_note_plays_init_s_drum() {
    let Some(mut session) = loaded("model-drums-kit-hit") else {
        eprintln!("{SKIP}");
        return;
    };
    // Sounding, not silent: Init's cymbals sit 6 dB and its hats 16 dB under their recordings (the
    // owner, 2026-10-26), its quietest hit near -43 dBFS.
    const FLOOR: f32 = 0.003;
    let peaks: Vec<(u8, f32)> = (36..=51)
        .map(|note| {
            let audio = render(&mut session, note);
            assert!(audio.iter().all(|s| s.is_finite()), "note {note}");
            (note, audio.iter().fold(0.0f32, |p, s| p.max(s.abs())))
        })
        .collect();
    for &(note, peak) in &peaks {
        assert!(
            peak > FLOOR && peak < 1.0,
            "note {note}: peak {peak} of {peaks:?}"
        );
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

/// How bright a render is: its first difference's power against its own, about `(2πf/rate)²` for a
/// tone at `f` — a kick's thump reads near nothing, a cymbal's wash near one.
fn brightness(x: &[f32]) -> f32 {
    let power: f32 = x.iter().map(|s| s * s).sum();
    let edges: f32 = x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
    edges / power.max(f32::MIN_POSITIVE)
}

/// A kit model is built off the audio thread when a slot asks for it (`plans/plan-synth-snare.md`
/// §5): the slot plays the model it has until the new one arrives, then the crash plays.
#[test]
fn a_kit_model_arrives_and_plays() {
    let Some(mut session) = loaded("model-drums-kit") else {
        eprintln!("{SKIP}");
        return;
    };
    let kick = render(&mut session, 36);
    assert!(
        brightness(&kick) < 0.01,
        "the kick reads {}",
        brightness(&kick)
    );
    let (id, _) = slot_1(&mut session, "Model");
    session.app().set_parameter(id, 15.0);
    session.advance_blocks(2).unwrap();
    assert_eq!(slot_1(&mut session, "Model").1, "Big Red Crash 17");
    let mut crash = Vec::new();
    for _ in 0..100 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        crash = render(&mut session, 36);
        if brightness(&crash) > 0.05 {
            break;
        }
    }
    let peak = crash.iter().fold(0.0f32, |p, s| p.max(s.abs()));
    assert!(crash.iter().all(|s| s.is_finite()));
    assert!(peak > 0.05 && peak < 1.0, "peak {peak}");
    assert!(
        brightness(&crash) > 0.05,
        "the crash reads {}",
        brightness(&crash)
    );
}

/// The crash (note 49) struck at `loud` velocities, `every` blocks apart, then at `soft` ones, then
/// left to ring; the left channel, and the sample the last hit fell on.
fn loud_then_soft(name: &str, loud: &[f64], soft: &[f64], every: u64) -> Option<(Vec<f32>, usize)> {
    let mut session = loaded(name)?;
    session.advance_blocks(2).unwrap();
    session.clear_capture();
    let mut last = 0;
    for &velocity in loud.iter().chain(soft) {
        last = session.captured().len() / 2;
        session.app().note_on(49, velocity);
        session.advance_blocks(1).unwrap();
        session.app().note_off(49);
        session.advance_blocks(every - 1).unwrap();
    }
    session.advance_blocks(300).unwrap();
    let left = session.captured().iter().step_by(2).copied().collect();
    Some((left, last))
}

/// The owner's case (2026-10-16: "If I press 8+ loud notes and the a few soft ones, the loud stops
/// ringing out"): ten loud crash hits, then three soft ones, each 0.04 to 0.16 s apart. The soft
/// hits only add to the loud ring: it is no quieter for them, within the noise's 0.5 dB.
#[test]
fn soft_hits_leave_a_loud_crash_ringing() {
    let loud = [1.0, 0.86, 0.97, 0.9, 1.0, 0.88, 0.95, 0.92, 0.99, 0.87];
    let energy = |x: &[f32]| x.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>();
    for (every, soft) in [(4u64, 0.3), (8, 0.15), (15, 0.3)] {
        let Some((with, last)) =
            loud_then_soft("model-drums-soft-on-loud", &loud, &[soft; 3], every)
        else {
            eprintln!("{SKIP}");
            return;
        };
        let (alone, _) = loud_then_soft("model-drums-loud-alone", &loud, &[], every).unwrap();
        // From 0.3 s after the last soft hit, 1.5 s.
        let window = last + 14_400..last + 86_400;
        let change = 10.0 * (energy(&with[window.clone()]) / energy(&alone[window])).log10();
        assert!(
            change > -0.5,
            "every {every} blocks, soft {soft}: the loud ring {change:+.1} dB"
        );
    }
}
