//! The synthesized kick fitted to a recorded kick (`plans/plan-mxm-model-drums-synth-kick.md`): the
//! same ruler as the physical kick's fit (`kick_fit/mod.rs`), a ladder of rungs deciding which of
//! `SynthKick`'s elements earn their place.
//!
//! ```text
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_synth_fit -- <manifest.tsv> fit --drum D --rung N [--from-fit DIR] [--gens 30] [--pop 48] [--seed 1] [--out DIR]
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_synth_fit -- <manifest.tsv> tune --drum D --rung N --from-fit DIR [--params a,b] [--passes 2] [--out DIR]
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_synth_fit -- <manifest.tsv> render --drum D --layer L --rung N --from-fit DIR [--try a=v,…] --out FILE.wav
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_synth_fit -- <manifest.tsv> page --drum D --rung N --from DIR --site SITE
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_synth_fit -- <manifest.tsv> stems --drum D --rung 14 --from DIR [--parts no] --out DIR
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_synth_fit -- <manifest.tsv> solve --drum D --rung 14 --from DIR --out DIR
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_synth_fit -- <manifest.tsv> export --drum D --from-fit DIR > body.rs
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_synth_fit -- <manifest.tsv> reference --drum D --from-fit DIR
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_synth_fit -- <manifest.tsv> export-spec --drum D --from-fit DIR --model "What it is" > module.rs
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_synth_fit -- <manifest.tsv> build --drum D [--lines FILE] [--remainder lines|tables] [--course fixed|measured] [--passes 2] [--step 0.05] [--ahead N] --out DIR
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_synth_fit -- <manifest.tsv> judge --drum D --from-fit DIR
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_synth_fit -- <manifest.tsv> soft --drum D --from-fit DIR --out DIR
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_synth_fit -- <manifest.tsv> shipped --drum D --out DIR
//! ```
//!
//! **A patch built, not tuned by hand** (`build`, `twf_build/mod.rs`): the TWF route from a
//! drum's layers to a fine-tuned patch, no hand step on the way. `judge` prints a saved patch's loss
//! and each layer's established differences as `build` reads them; `shipped` writes the Ringing
//! kick's reference as a patch, so the hand-tuned kick is judged by the same ruler.
//! `stems` renders a patch's parts alone, each layer at its velocity, beside the whole
//! (`twf_build/stems.rs`); `solve` fits a patch's levels on them against its takes, the metal
//! build's last step with `build --solve yes` (`twf_build/solve.rs`).
//!
//! **The plugin's reference.** `export` writes a tuned patch as the body of
//! `ringing_kick::reference()`, rounded to six figures, and `reference` renders that function beside
//! the patch it came from and prints how far apart they are — the only way a patch reaches the
//! plugin, and the owner's approval is needed before one does (root `AGENTS.md`, *Research
//! citations*; in full, mxm-kit's `docs/collection-rules.md`, *Research boundary*). `export-spec`
//! writes a whole patch as a model's module, every field at full precision, metal and partials too,
//! and its measured output trim: the route a cymbal-route or hand-tuned patch takes.
//!
//! **The rungs.** Every axis belongs to the rung that brings its element in; a rung searches its own
//! and every earlier rung's axes, and holds every later one at its start, where each element is off
//! exactly (a level axis's bottom is off, not merely quiet). A rung started from the rung before's
//! saved fit therefore starts at that rung's loss.
//! 1. The classic kick: the body (pitch drop, shape, start phase, attack, decay, its drive), a click,
//!    the recording's low cut, and velocity routes for the drop, the body's decay and the click.
//! 2. The body's second, slower stage.
//! 3. A second oscillator with its own drop and attack, and a route for its level.
//! 4. A noise body, and routes for its level and centre.
//! 5. Sixteen partials, as ratios of the body's pitch, with their own drop and attack.
//!
//! **One section at a time** (the owner: "You could keep the separate parts of the model"): `tune
//! --section body|click|second|noise|partials` narrows that section's settings, holding the others,
//! judged by the whole sound (`--focus yes` judges them on the part of the sound the section makes,
//! `SECTIONS`); `tune` without a section polishes every setting the rung searches. A section enters
//! its rung switched on (`--set second_db=-20`), its level tuned last so it can still leave: entered
//! at level 0, its other settings move nothing.
//!
//! Levels are searched in decibels from −80 up; −80 is off. Velocities come from the takes'
//! loudness (`--map-velocity yes`), the hardest layer at full velocity. Everything this writes is
//! derived from research-only recordings and stays local.

#[path = "kick_fit/mod.rs"]
mod kick_fit;
use kick_fit::*;

#[path = "twf_build/mod.rs"]
mod twf_build;

use mxm_listening::Sound;
use mxm_model_drums_dsp::synth_kick::{
    Bank, Body, Broad, Contact, MAX_BANDS, Noise, OVERTONES, Overtone, PARTIALS, Partial, Partials,
    RINGS, Ring, TABLES, Table, Tone, Wires,
};
use mxm_model_drums_dsp::{SynthKick, SynthKickSpec};
use std::path::{Path, PathBuf};

/// A level axis's bottom, dB: off.
const OFF_DB: f64 = -80.0;

/// One setting and the rung that brings it in.
struct Setting {
    axis: Axis,
    rung: u8,
    /// Its value before its rung: its element off, or a route at 0.
    start: f64,
}

const fn s(name: &'static str, lo: f64, hi: f64, log: bool, rung: u8, start: f64) -> Setting {
    Setting {
        axis: axis(name, lo, hi, log),
        rung,
        start,
    }
}

/// Every setting, in order, by section. Level axes (`*_db`) are decibels against the body; their
/// bottom is off.
static SETTINGS: [Setting; 612] = [
    // 1: the classic kick — the body, a click, the recording chain, the velocities.
    s("body_hz", 30.0, 120.0, true, 1, 55.0),
    s("drop", 0.0, 8.0, false, 1, 1.0),
    s("drop_ms", 1.0, 100.0, true, 1, 15.0),
    s("shape", 0.0, 1.0, false, 1, 0.0),
    s("phase", 0.0, std::f64::consts::FRAC_PI_2, false, 1, 0.0),
    s("attack_ms", 0.1, 20.0, true, 1, 1.0),
    s("decay_s", 0.02, 3.0, true, 1, 0.3),
    s("body_drive", 0.0, 10.0, false, 1, 0.0),
    s("vel.drop", -6.0, 6.0, false, 1, 0.0),
    s("vel.body_decay", -6.0, 6.0, false, 1, 0.0),
    s("click_db", OFF_DB, 20.0, false, 1, -30.0),
    s("click_hz", 100.0, 10_000.0, true, 1, 1_000.0),
    s("click_q", 0.3, 10.0, true, 1, 0.7),
    s("click_ms", 1.0, 100.0, true, 1, 10.0),
    s("vel.click", -6.0, 6.0, false, 1, 0.0),
    s("vel.click_hz", -6.0, 6.0, false, 1, 0.0),
    s("low_cut_hz", 0.0, 80.0, false, 1, 25.0),
    s("room_gain", 0.0, 0.5, false, 1, 0.08),
    s("v_hard", 0.4, 1.0, false, 1, 1.0),
    s("v_mid_share", 0.1, 1.0, false, 1, 0.5),
    s("v_soft_share", 0.05, 1.0, false, 1, 0.3),
    // 2: the body's second stage.
    s("tail", 0.0, 1.0, false, 2, 0.0),
    s("tail_s", 0.05, 5.0, true, 2, 0.8),
    // 3: a second oscillator.
    s("second_db", OFF_DB, 12.0, false, 3, OFF_DB),
    s("second_hz", 20.0, 400.0, true, 3, 40.0),
    s("second_drop", 0.0, 8.0, false, 3, 0.0),
    s("second_drop_ms", 1.0, 100.0, true, 3, 15.0),
    s("second_attack_ms", 0.1, 50.0, true, 3, 1.0),
    s("second_s", 0.02, 5.0, true, 3, 0.3),
    s("vel.second", -6.0, 6.0, false, 3, 0.0),
    // 4: a noise body.
    s("noise_db", OFF_DB, 20.0, false, 4, OFF_DB),
    s("noise_hz", 100.0, 10_000.0, true, 4, 700.0),
    s("noise_q", 0.3, 60.0, true, 4, 0.7),
    s("noise_attack_ms", 0.1, 50.0, true, 4, 1.0),
    s("noise_s", 0.01, 1.0, true, 4, 0.08),
    // The noise's second stage: the share that hangs on, and its T60 (a drum's ring).
    s("noise_tail", 0.0, 1.0, false, 4, 0.0),
    s("noise_tail_s", 0.05, 4.0, true, 4, 1.0),
    // Noise 2: a second band with its own envelope (a drum's broad ring).
    s("noise2_db", OFF_DB, 20.0, false, 4, OFF_DB),
    s("noise2_hz", 100.0, 10_000.0, true, 4, 400.0),
    s("noise2_q", 0.3, 60.0, true, 4, 1.0),
    s("noise2_attack_ms", 0.1, 50.0, true, 4, 1.0),
    s("noise2_s", 0.01, 1.0, true, 4, 0.15),
    s("noise2_tail", 0.0, 1.0, false, 4, 0.0),
    s("noise2_tail_s", 0.05, 4.0, true, 4, 1.0),
    s("vel.noise", -6.0, 6.0, false, 4, 0.0),
    s("vel.noise_hz", -6.0, 6.0, false, 4, 0.0),
    // 5: partials, the drum's lines, as ratios of the body's rest pitch: level, ratio, T60, the share
    // falling with a second T60, the start phase (radians, of a sine) and an own attack (0: the
    // section's).
    s("p1_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p1_ratio", 0.25, 32.0, true, 5, 1.5),
    s("p1_s", 0.02, 8.0, true, 5, 0.4),
    s("p1_tail", 0.0, 1.0, false, 5, 0.0),
    s("p1_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p1_phase", -7.0, 7.0, false, 5, 0.0),
    s("p1_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p2_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p2_ratio", 0.25, 32.0, true, 5, 2.0),
    s("p2_s", 0.02, 8.0, true, 5, 0.4),
    s("p2_tail", 0.0, 1.0, false, 5, 0.0),
    s("p2_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p2_phase", -7.0, 7.0, false, 5, 0.0),
    s("p2_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p3_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p3_ratio", 0.25, 32.0, true, 5, 2.5),
    s("p3_s", 0.02, 8.0, true, 5, 0.4),
    s("p3_tail", 0.0, 1.0, false, 5, 0.0),
    s("p3_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p3_phase", -7.0, 7.0, false, 5, 0.0),
    s("p3_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p4_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p4_ratio", 0.25, 32.0, true, 5, 3.0),
    s("p4_s", 0.02, 8.0, true, 5, 0.4),
    s("p4_tail", 0.0, 1.0, false, 5, 0.0),
    s("p4_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p4_phase", -7.0, 7.0, false, 5, 0.0),
    s("p4_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p5_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p5_ratio", 0.25, 32.0, true, 5, 3.5),
    s("p5_s", 0.02, 8.0, true, 5, 0.4),
    s("p5_tail", 0.0, 1.0, false, 5, 0.0),
    s("p5_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p5_phase", -7.0, 7.0, false, 5, 0.0),
    s("p5_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p6_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p6_ratio", 0.25, 32.0, true, 5, 4.0),
    s("p6_s", 0.02, 8.0, true, 5, 0.4),
    s("p6_tail", 0.0, 1.0, false, 5, 0.0),
    s("p6_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p6_phase", -7.0, 7.0, false, 5, 0.0),
    s("p6_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p7_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p7_ratio", 0.25, 32.0, true, 5, 4.5),
    s("p7_s", 0.02, 8.0, true, 5, 0.4),
    s("p7_tail", 0.0, 1.0, false, 5, 0.0),
    s("p7_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p7_phase", -7.0, 7.0, false, 5, 0.0),
    s("p7_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p8_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p8_ratio", 0.25, 32.0, true, 5, 5.0),
    s("p8_s", 0.02, 8.0, true, 5, 0.4),
    s("p8_tail", 0.0, 1.0, false, 5, 0.0),
    s("p8_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p8_phase", -7.0, 7.0, false, 5, 0.0),
    s("p8_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p9_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p9_ratio", 0.25, 32.0, true, 5, 5.5),
    s("p9_s", 0.02, 8.0, true, 5, 0.4),
    s("p9_tail", 0.0, 1.0, false, 5, 0.0),
    s("p9_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p9_phase", -7.0, 7.0, false, 5, 0.0),
    s("p9_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p10_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p10_ratio", 0.25, 32.0, true, 5, 6.0),
    s("p10_s", 0.02, 8.0, true, 5, 0.4),
    s("p10_tail", 0.0, 1.0, false, 5, 0.0),
    s("p10_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p10_phase", -7.0, 7.0, false, 5, 0.0),
    s("p10_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p11_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p11_ratio", 0.25, 32.0, true, 5, 6.5),
    s("p11_s", 0.02, 8.0, true, 5, 0.4),
    s("p11_tail", 0.0, 1.0, false, 5, 0.0),
    s("p11_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p11_phase", -7.0, 7.0, false, 5, 0.0),
    s("p11_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p12_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p12_ratio", 0.25, 32.0, true, 5, 7.0),
    s("p12_s", 0.02, 8.0, true, 5, 0.4),
    s("p12_tail", 0.0, 1.0, false, 5, 0.0),
    s("p12_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p12_phase", -7.0, 7.0, false, 5, 0.0),
    s("p12_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p13_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p13_ratio", 0.25, 32.0, true, 5, 7.5),
    s("p13_s", 0.02, 8.0, true, 5, 0.4),
    s("p13_tail", 0.0, 1.0, false, 5, 0.0),
    s("p13_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p13_phase", -7.0, 7.0, false, 5, 0.0),
    s("p13_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p14_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p14_ratio", 0.25, 32.0, true, 5, 8.0),
    s("p14_s", 0.02, 8.0, true, 5, 0.4),
    s("p14_tail", 0.0, 1.0, false, 5, 0.0),
    s("p14_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p14_phase", -7.0, 7.0, false, 5, 0.0),
    s("p14_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p15_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p15_ratio", 0.25, 32.0, true, 5, 8.5),
    s("p15_s", 0.02, 8.0, true, 5, 0.4),
    s("p15_tail", 0.0, 1.0, false, 5, 0.0),
    s("p15_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p15_phase", -7.0, 7.0, false, 5, 0.0),
    s("p15_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p16_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p16_ratio", 0.25, 32.0, true, 5, 9.0),
    s("p16_s", 0.02, 8.0, true, 5, 0.4),
    s("p16_tail", 0.0, 1.0, false, 5, 0.0),
    s("p16_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p16_phase", -7.0, 7.0, false, 5, 0.0),
    s("p16_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p17_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p17_ratio", 0.25, 32.0, true, 5, 9.5),
    s("p17_s", 0.02, 8.0, true, 5, 0.4),
    s("p17_tail", 0.0, 1.0, false, 5, 0.0),
    s("p17_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p17_phase", -7.0, 7.0, false, 5, 0.0),
    s("p17_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p18_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p18_ratio", 0.25, 32.0, true, 5, 10.0),
    s("p18_s", 0.02, 8.0, true, 5, 0.4),
    s("p18_tail", 0.0, 1.0, false, 5, 0.0),
    s("p18_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p18_phase", -7.0, 7.0, false, 5, 0.0),
    s("p18_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p19_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p19_ratio", 0.25, 32.0, true, 5, 10.5),
    s("p19_s", 0.02, 8.0, true, 5, 0.4),
    s("p19_tail", 0.0, 1.0, false, 5, 0.0),
    s("p19_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p19_phase", -7.0, 7.0, false, 5, 0.0),
    s("p19_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p20_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p20_ratio", 0.25, 32.0, true, 5, 11.0),
    s("p20_s", 0.02, 8.0, true, 5, 0.4),
    s("p20_tail", 0.0, 1.0, false, 5, 0.0),
    s("p20_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p20_phase", -7.0, 7.0, false, 5, 0.0),
    s("p20_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p21_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p21_ratio", 0.25, 32.0, true, 5, 11.5),
    s("p21_s", 0.02, 8.0, true, 5, 0.4),
    s("p21_tail", 0.0, 1.0, false, 5, 0.0),
    s("p21_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p21_phase", -7.0, 7.0, false, 5, 0.0),
    s("p21_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p22_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p22_ratio", 0.25, 32.0, true, 5, 12.0),
    s("p22_s", 0.02, 8.0, true, 5, 0.4),
    s("p22_tail", 0.0, 1.0, false, 5, 0.0),
    s("p22_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p22_phase", -7.0, 7.0, false, 5, 0.0),
    s("p22_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p23_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p23_ratio", 0.25, 32.0, true, 5, 12.5),
    s("p23_s", 0.02, 8.0, true, 5, 0.4),
    s("p23_tail", 0.0, 1.0, false, 5, 0.0),
    s("p23_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p23_phase", -7.0, 7.0, false, 5, 0.0),
    s("p23_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p24_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p24_ratio", 0.25, 32.0, true, 5, 13.0),
    s("p24_s", 0.02, 8.0, true, 5, 0.4),
    s("p24_tail", 0.0, 1.0, false, 5, 0.0),
    s("p24_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p24_phase", -7.0, 7.0, false, 5, 0.0),
    s("p24_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p25_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p25_ratio", 0.25, 32.0, true, 5, 13.5),
    s("p25_s", 0.02, 8.0, true, 5, 0.4),
    s("p25_tail", 0.0, 1.0, false, 5, 0.0),
    s("p25_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p25_phase", -7.0, 7.0, false, 5, 0.0),
    s("p25_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p26_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p26_ratio", 0.25, 32.0, true, 5, 14.0),
    s("p26_s", 0.02, 8.0, true, 5, 0.4),
    s("p26_tail", 0.0, 1.0, false, 5, 0.0),
    s("p26_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p26_phase", -7.0, 7.0, false, 5, 0.0),
    s("p26_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p27_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p27_ratio", 0.25, 32.0, true, 5, 14.5),
    s("p27_s", 0.02, 8.0, true, 5, 0.4),
    s("p27_tail", 0.0, 1.0, false, 5, 0.0),
    s("p27_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p27_phase", -7.0, 7.0, false, 5, 0.0),
    s("p27_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p28_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p28_ratio", 0.25, 32.0, true, 5, 15.0),
    s("p28_s", 0.02, 8.0, true, 5, 0.4),
    s("p28_tail", 0.0, 1.0, false, 5, 0.0),
    s("p28_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p28_phase", -7.0, 7.0, false, 5, 0.0),
    s("p28_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p29_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p29_ratio", 0.25, 32.0, true, 5, 15.5),
    s("p29_s", 0.02, 8.0, true, 5, 0.4),
    s("p29_tail", 0.0, 1.0, false, 5, 0.0),
    s("p29_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p29_phase", -7.0, 7.0, false, 5, 0.0),
    s("p29_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p30_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p30_ratio", 0.25, 32.0, true, 5, 16.0),
    s("p30_s", 0.02, 8.0, true, 5, 0.4),
    s("p30_tail", 0.0, 1.0, false, 5, 0.0),
    s("p30_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p30_phase", -7.0, 7.0, false, 5, 0.0),
    s("p30_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p31_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p31_ratio", 0.25, 32.0, true, 5, 16.5),
    s("p31_s", 0.02, 8.0, true, 5, 0.4),
    s("p31_tail", 0.0, 1.0, false, 5, 0.0),
    s("p31_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p31_phase", -7.0, 7.0, false, 5, 0.0),
    s("p31_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("p32_db", OFF_DB, 0.0, false, 5, OFF_DB),
    s("p32_ratio", 0.25, 32.0, true, 5, 17.0),
    s("p32_s", 0.02, 8.0, true, 5, 0.4),
    s("p32_tail", 0.0, 1.0, false, 5, 0.0),
    s("p32_tail_s", 0.05, 8.0, true, 5, 1.0),
    s("p32_phase", -7.0, 7.0, false, 5, 0.0),
    s("p32_attack_ms", 0.0, 1000.0, false, 5, 0.0),
    s("partial_drop", 0.0, 8.0, false, 5, 0.0),
    s("partial_drop_ms", 1.0, 100.0, true, 5, 15.0),
    s("partial_attack_ms", 0.1, 50.0, true, 5, 1.0),
    s("vel.partials", -6.0, 6.0, false, 5, 0.0),
    // 6: the animated filter (the owner's): a broad band and four rings, each a law.
    s("bank_db", OFF_DB, 20.0, false, 6, OFF_DB),
    s("broad_db", -200.0, 60.0, false, 6, -200.0),
    s("broad_slope", -40.0, 40.0, false, 6, 0.0),
    s("broad_curve", -20.0, 20.0, false, 6, 0.0),
    s("broad_rise_ms", 0.01, 100.0, true, 6, 0.5),
    s("broad_s", 0.003, 8.0, true, 6, 0.3),
    s("broad_tail", 0.0, 1.0, false, 6, 0.0),
    s("broad_tail_s", 0.05, 8.0, true, 6, 1.0),
    s("broad_tilt", -40.0, 40.0, false, 6, 0.0),
    s("broad_tilt_ms", 1.0, 3000.0, true, 6, 50.0),
    s("contact_rise_ms", 0.01, 20.0, true, 6, 0.5),
    s("c0_db", -200.0, 0.0, false, 6, -200.0),
    s("c0_ms", 1.0, 30.0, true, 6, 5.0),
    s("c1_db", -200.0, 0.0, false, 6, -200.0),
    s("c1_ms", 1.0, 30.0, true, 6, 5.0),
    s("c2_db", -200.0, 0.0, false, 6, -200.0),
    s("c2_ms", 1.0, 30.0, true, 6, 5.0),
    s("c3_db", -200.0, 0.0, false, 6, -200.0),
    s("c3_ms", 1.0, 30.0, true, 6, 5.0),
    s("c4_db", -200.0, 0.0, false, 6, -200.0),
    s("c4_ms", 1.0, 30.0, true, 6, 5.0),
    s("c5_db", -200.0, 0.0, false, 6, -200.0),
    s("c5_ms", 1.0, 30.0, true, 6, 5.0),
    s("c6_db", -200.0, 0.0, false, 6, -200.0),
    s("c6_ms", 1.0, 30.0, true, 6, 5.0),
    s("c7_db", -200.0, 0.0, false, 6, -200.0),
    s("c7_ms", 1.0, 30.0, true, 6, 5.0),
    s("c8_db", -200.0, 0.0, false, 6, -200.0),
    s("c8_ms", 1.0, 30.0, true, 6, 5.0),
    s("c9_db", -200.0, 0.0, false, 6, -200.0),
    s("c9_ms", 1.0, 30.0, true, 6, 5.0),
    s("c10_db", -200.0, 0.0, false, 6, -200.0),
    s("c10_ms", 1.0, 30.0, true, 6, 5.0),
    s("c11_db", -200.0, 0.0, false, 6, -200.0),
    s("c11_ms", 1.0, 30.0, true, 6, 5.0),
    s("c12_db", -200.0, 0.0, false, 6, -200.0),
    s("c12_ms", 1.0, 30.0, true, 6, 5.0),
    s("c13_db", -200.0, 0.0, false, 6, -200.0),
    s("c13_ms", 1.0, 30.0, true, 6, 5.0),
    s("c14_db", -200.0, 0.0, false, 6, -200.0),
    s("c14_ms", 1.0, 30.0, true, 6, 5.0),
    s("c15_db", -200.0, 0.0, false, 6, -200.0),
    s("c15_ms", 1.0, 30.0, true, 6, 5.0),
    s("c16_db", -200.0, 0.0, false, 6, -200.0),
    s("c16_ms", 1.0, 30.0, true, 6, 5.0),
    s("c17_db", -200.0, 0.0, false, 6, -200.0),
    s("c17_ms", 1.0, 30.0, true, 6, 5.0),
    s("c18_db", -200.0, 0.0, false, 6, -200.0),
    s("c18_ms", 1.0, 30.0, true, 6, 5.0),
    s("c19_db", -200.0, 0.0, false, 6, -200.0),
    s("c19_ms", 1.0, 30.0, true, 6, 5.0),
    s("c20_db", -200.0, 0.0, false, 6, -200.0),
    s("c20_ms", 1.0, 30.0, true, 6, 5.0),
    s("c21_db", -200.0, 0.0, false, 6, -200.0),
    s("c21_ms", 1.0, 30.0, true, 6, 5.0),
    s("c22_db", -200.0, 0.0, false, 6, -200.0),
    s("c22_ms", 1.0, 30.0, true, 6, 5.0),
    s("c23_db", -200.0, 0.0, false, 6, -200.0),
    s("c23_ms", 1.0, 30.0, true, 6, 5.0),
    s("c24_db", -200.0, 0.0, false, 6, -200.0),
    s("c24_ms", 1.0, 30.0, true, 6, 5.0),
    s("c25_db", -200.0, 0.0, false, 6, -200.0),
    s("c25_ms", 1.0, 30.0, true, 6, 5.0),
    s("c26_db", -200.0, 0.0, false, 6, -200.0),
    s("c26_ms", 1.0, 30.0, true, 6, 5.0),
    s("c27_db", -200.0, 0.0, false, 6, -200.0),
    s("c27_ms", 1.0, 30.0, true, 6, 5.0),
    s("c28_db", -200.0, 0.0, false, 6, -200.0),
    s("c28_ms", 1.0, 30.0, true, 6, 5.0),
    s("c29_db", -200.0, 0.0, false, 6, -200.0),
    s("c29_ms", 1.0, 30.0, true, 6, 5.0),
    s("c30_db", -200.0, 0.0, false, 6, -200.0),
    s("c30_ms", 1.0, 30.0, true, 6, 5.0),
    s("c31_db", -200.0, 0.0, false, 6, -200.0),
    s("c31_ms", 1.0, 30.0, true, 6, 5.0),
    s("r1_db", -200.0, 60.0, false, 6, -200.0),
    s("r1_from_hz", 20.0, 20_000.0, true, 6, 500.0),
    s("r1_to_hz", 20.0, 20_000.0, true, 6, 500.0),
    s("r1_move_s", 0.005, 5.0, true, 6, 0.1),
    s("r1_q", 0.5, 100.0, true, 6, 10.0),
    s("r1_rise_ms", 0.01, 100.0, true, 6, 0.5),
    s("r1_s", 0.003, 8.0, true, 6, 0.3),
    s("r1_tail", 0.0, 1.0, false, 6, 0.0),
    s("r1_tail_s", 0.05, 8.0, true, 6, 1.0),
    s("r2_db", -200.0, 60.0, false, 6, -200.0),
    s("r2_from_hz", 20.0, 20_000.0, true, 6, 500.0),
    s("r2_to_hz", 20.0, 20_000.0, true, 6, 500.0),
    s("r2_move_s", 0.005, 5.0, true, 6, 0.1),
    s("r2_q", 0.5, 100.0, true, 6, 10.0),
    s("r2_rise_ms", 0.01, 100.0, true, 6, 0.5),
    s("r2_s", 0.003, 8.0, true, 6, 0.3),
    s("r2_tail", 0.0, 1.0, false, 6, 0.0),
    s("r2_tail_s", 0.05, 8.0, true, 6, 1.0),
    s("r3_db", -200.0, 60.0, false, 6, -200.0),
    s("r3_from_hz", 20.0, 20_000.0, true, 6, 500.0),
    s("r3_to_hz", 20.0, 20_000.0, true, 6, 500.0),
    s("r3_move_s", 0.005, 5.0, true, 6, 0.1),
    s("r3_q", 0.5, 100.0, true, 6, 10.0),
    s("r3_rise_ms", 0.01, 100.0, true, 6, 0.5),
    s("r3_s", 0.003, 8.0, true, 6, 0.3),
    s("r3_tail", 0.0, 1.0, false, 6, 0.0),
    s("r3_tail_s", 0.05, 8.0, true, 6, 1.0),
    s("r4_db", -200.0, 60.0, false, 6, -200.0),
    s("r4_from_hz", 20.0, 20_000.0, true, 6, 500.0),
    s("r4_to_hz", 20.0, 20_000.0, true, 6, 500.0),
    s("r4_move_s", 0.005, 5.0, true, 6, 0.1),
    s("r4_q", 0.5, 100.0, true, 6, 10.0),
    s("r4_rise_ms", 0.01, 100.0, true, 6, 0.5),
    s("r4_s", 0.003, 8.0, true, 6, 0.3),
    s("r4_tail", 0.0, 1.0, false, 6, 0.0),
    s("r4_tail_s", 0.05, 8.0, true, 6, 1.0),
    // 7: the owner's tables — wavetables of set overtones, each with a glide, an envelope and a
    // moving low-pass (a subtractive synth's oscillator and filter, with a drum's overtones).
    s("body_db", OFF_DB, 12.0, false, 7, 0.0),
    s("t1_db", OFF_DB, 12.0, false, 7, OFF_DB),
    s("t1_hz", 20.0, 2_000.0, true, 7, 100.0),
    s("t1_den", 1.0, 1024.0, true, 7, 64.0),
    s("t1_drop", 0.0, 0.5, false, 7, 0.0),
    s("t1_drop_ms", 1.0, 1000.0, true, 7, 50.0),
    s("t1_drop2", 0.0, 4.0, false, 7, 0.0),
    s("t1_drop2_ms", 0.3, 100.0, true, 7, 4.0),
    s("t1_attack_ms", 0.1, 50.0, true, 7, 1.0),
    s("t1_s", 0.02, 8.0, true, 7, 0.5),
    s("t1_tail", 0.0, 1.0, false, 7, 0.0),
    s("t1_tail_s", 0.05, 30.0, true, 7, 1.0),
    s("t1_lp_from", 20.0, 20_000.0, true, 7, 20_000.0),
    s("t1_lp_to", 20.0, 20_000.0, true, 7, 20_000.0),
    s("t1_lp_ms", 1.0, 5000.0, true, 7, 100.0),
    s("t1_q", 0.3, 20.0, true, 7, std::f64::consts::FRAC_1_SQRT_2),
    s("t1o1_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t1o1_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t1o1_phase", -7.0, 7.0, false, 7, 0.0),
    s("t1o2_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t1o2_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t1o2_phase", -7.0, 7.0, false, 7, 0.0),
    s("t1o3_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t1o3_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t1o3_phase", -7.0, 7.0, false, 7, 0.0),
    s("t1o4_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t1o4_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t1o4_phase", -7.0, 7.0, false, 7, 0.0),
    s("t1o5_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t1o5_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t1o5_phase", -7.0, 7.0, false, 7, 0.0),
    s("t1o6_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t1o6_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t1o6_phase", -7.0, 7.0, false, 7, 0.0),
    s("t1o7_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t1o7_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t1o7_phase", -7.0, 7.0, false, 7, 0.0),
    s("t1o8_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t1o8_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t1o8_phase", -7.0, 7.0, false, 7, 0.0),
    s("t2_db", OFF_DB, 12.0, false, 7, OFF_DB),
    s("t2_hz", 20.0, 2_000.0, true, 7, 100.0),
    s("t2_den", 1.0, 1024.0, true, 7, 64.0),
    s("t2_drop", 0.0, 0.5, false, 7, 0.0),
    s("t2_drop_ms", 1.0, 1000.0, true, 7, 50.0),
    s("t2_drop2", 0.0, 4.0, false, 7, 0.0),
    s("t2_drop2_ms", 0.3, 100.0, true, 7, 4.0),
    s("t2_attack_ms", 0.1, 50.0, true, 7, 1.0),
    s("t2_s", 0.02, 8.0, true, 7, 0.5),
    s("t2_tail", 0.0, 1.0, false, 7, 0.0),
    s("t2_tail_s", 0.05, 30.0, true, 7, 1.0),
    s("t2_lp_from", 20.0, 20_000.0, true, 7, 20_000.0),
    s("t2_lp_to", 20.0, 20_000.0, true, 7, 20_000.0),
    s("t2_lp_ms", 1.0, 5000.0, true, 7, 100.0),
    s("t2_q", 0.3, 20.0, true, 7, std::f64::consts::FRAC_1_SQRT_2),
    s("t2o1_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t2o1_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t2o1_phase", -7.0, 7.0, false, 7, 0.0),
    s("t2o2_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t2o2_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t2o2_phase", -7.0, 7.0, false, 7, 0.0),
    s("t2o3_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t2o3_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t2o3_phase", -7.0, 7.0, false, 7, 0.0),
    s("t2o4_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t2o4_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t2o4_phase", -7.0, 7.0, false, 7, 0.0),
    s("t2o5_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t2o5_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t2o5_phase", -7.0, 7.0, false, 7, 0.0),
    s("t2o6_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t2o6_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t2o6_phase", -7.0, 7.0, false, 7, 0.0),
    s("t2o7_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t2o7_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t2o7_phase", -7.0, 7.0, false, 7, 0.0),
    s("t2o8_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t2o8_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t2o8_phase", -7.0, 7.0, false, 7, 0.0),
    s("t3_db", OFF_DB, 12.0, false, 7, OFF_DB),
    s("t3_hz", 20.0, 2_000.0, true, 7, 100.0),
    s("t3_den", 1.0, 1024.0, true, 7, 64.0),
    s("t3_drop", 0.0, 0.5, false, 7, 0.0),
    s("t3_drop_ms", 1.0, 1000.0, true, 7, 50.0),
    s("t3_drop2", 0.0, 4.0, false, 7, 0.0),
    s("t3_drop2_ms", 0.3, 100.0, true, 7, 4.0),
    s("t3_attack_ms", 0.1, 50.0, true, 7, 1.0),
    s("t3_s", 0.02, 8.0, true, 7, 0.5),
    s("t3_tail", 0.0, 1.0, false, 7, 0.0),
    s("t3_tail_s", 0.05, 30.0, true, 7, 1.0),
    s("t3_lp_from", 20.0, 20_000.0, true, 7, 20_000.0),
    s("t3_lp_to", 20.0, 20_000.0, true, 7, 20_000.0),
    s("t3_lp_ms", 1.0, 5000.0, true, 7, 100.0),
    s("t3_q", 0.3, 20.0, true, 7, std::f64::consts::FRAC_1_SQRT_2),
    s("t3o1_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t3o1_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t3o1_phase", -7.0, 7.0, false, 7, 0.0),
    s("t3o2_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t3o2_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t3o2_phase", -7.0, 7.0, false, 7, 0.0),
    s("t3o3_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t3o3_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t3o3_phase", -7.0, 7.0, false, 7, 0.0),
    s("t3o4_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t3o4_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t3o4_phase", -7.0, 7.0, false, 7, 0.0),
    s("t3o5_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t3o5_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t3o5_phase", -7.0, 7.0, false, 7, 0.0),
    s("t3o6_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t3o6_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t3o6_phase", -7.0, 7.0, false, 7, 0.0),
    s("t3o7_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t3o7_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t3o7_phase", -7.0, 7.0, false, 7, 0.0),
    s("t3o8_ratio", 0.1, 32.0, true, 7, 1.0),
    s("t3o8_db", OFF_DB, 0.0, false, 7, OFF_DB),
    s("t3o8_phase", -7.0, 7.0, false, 7, 0.0),
    // 8: the editor's controls, neutral by default, applied over everything above.
    s("ctl_tune", -24.0, 24.0, false, 8, 0.0),
    s("ctl_mix1_db", -40.0, 20.0, false, 8, 0.0),
    s("ctl_decay1", 0.1, 10.0, true, 8, 1.0),
    s("ctl_mix2_db", -40.0, 20.0, false, 8, 0.0),
    s("ctl_decay2", 0.1, 10.0, true, 8, 1.0),
    s("ctl_mix3_db", -40.0, 20.0, false, 8, 0.0),
    s("ctl_decay3", 0.1, 10.0, true, 8, 1.0),
    s("ctl_pitch_depth", 0.0, 4.0, false, 8, 1.0),
    s("ctl_pitch_time", 0.1, 10.0, true, 8, 1.0),
    s("ctl_attack", 0.1, 10.0, true, 8, 1.0),
    s("ctl_click_db", -40.0, 20.0, false, 8, 0.0),
    s("ctl_noise_db", -40.0, 20.0, false, 8, 0.0),
    s("ctl_noise_decay", 0.1, 10.0, true, 8, 1.0),
    s("ctl_tone", 0.1, 10.0, true, 8, 1.0),
    // 9: the controls at the softest strike (a strike at v sits between the patch and these).
    s("vs_tune", -24.0, 24.0, false, 9, 0.0),
    s("vs_mix1_db", -40.0, 20.0, false, 9, 0.0),
    s("vs_decay1", 0.1, 10.0, true, 9, 1.0),
    s("vs_mix2_db", -40.0, 20.0, false, 9, 0.0),
    s("vs_decay2", 0.1, 10.0, true, 9, 1.0),
    s("vs_mix3_db", -40.0, 20.0, false, 9, 0.0),
    s("vs_decay3", 0.1, 10.0, true, 9, 1.0),
    s("vs_pitch_depth", 0.0, 4.0, false, 9, 1.0),
    s("vs_pitch_time", 0.1, 10.0, true, 9, 1.0),
    s("vs_attack", 0.05, 10.0, true, 9, 1.0),
    s("vs_click_db", -40.0, 20.0, false, 9, 0.0),
    s("vs_noise_db", -40.0, 20.0, false, 9, 0.0),
    s("vs_noise_decay", 0.1, 10.0, true, 9, 1.0),
    s("vs_tone", 0.05, 10.0, true, 9, 1.0),
    // 10: a snare's wires, a broad band of the animated filter's from their first return on, and
    // their own controls at the softest strike. A rung of their own, so no earlier rung's search
    // moves.
    s("wires_db", -200.0, 60.0, false, 10, -200.0),
    s("wires_slope", -40.0, 40.0, false, 10, 0.0),
    s("wires_curve", -20.0, 20.0, false, 10, 0.0),
    s("wires_delay_ms", 0.5, 40.0, true, 10, 10.0),
    s("wires_rise_ms", 0.01, 100.0, true, 10, 1.0),
    s("wires_s", 0.01, 8.0, true, 10, 0.3),
    s("wires_tail", 0.0, 1.0, false, 10, 0.0),
    s("wires_tail_s", 0.05, 8.0, true, 10, 1.0),
    s("wires_tilt", -40.0, 40.0, false, 10, 0.0),
    s("wires_tilt_ms", 1.0, 3000.0, true, 10, 50.0),
    s("vs_wires_db", -40.0, 20.0, false, 10, 0.0),
    s("vs_wires_decay", 0.1, 10.0, true, 10, 1.0),
    s("vs_wires_delay", 0.2, 5.0, true, 10, 1.0),
    // 11: a fourth table, for a drum whose lines fall into four lives (a snare's), and its controls.
    // A rung of its own, so no earlier rung's search moves.
    s("t4_db", OFF_DB, 12.0, false, 11, OFF_DB),
    s("t4_hz", 20.0, 2_000.0, true, 11, 100.0),
    s("t4_den", 1.0, 1024.0, true, 11, 64.0),
    s("t4_drop", 0.0, 0.5, false, 11, 0.0),
    s("t4_drop_ms", 1.0, 1000.0, true, 11, 50.0),
    s("t4_drop2", 0.0, 4.0, false, 11, 0.0),
    s("t4_drop2_ms", 0.3, 100.0, true, 11, 4.0),
    s("t4_attack_ms", 0.1, 50.0, true, 11, 1.0),
    s("t4_s", 0.02, 8.0, true, 11, 0.5),
    s("t4_tail", 0.0, 1.0, false, 11, 0.0),
    s("t4_tail_s", 0.05, 30.0, true, 11, 1.0),
    s("t4_lp_from", 20.0, 20_000.0, true, 11, 20_000.0),
    s("t4_lp_to", 20.0, 20_000.0, true, 11, 20_000.0),
    s("t4_lp_ms", 1.0, 5000.0, true, 11, 100.0),
    s("t4_q", 0.3, 20.0, true, 11, std::f64::consts::FRAC_1_SQRT_2),
    s("t4o1_ratio", 0.1, 32.0, true, 11, 1.0),
    s("t4o1_db", OFF_DB, 0.0, false, 11, OFF_DB),
    s("t4o1_phase", -7.0, 7.0, false, 11, 0.0),
    s("t4o2_ratio", 0.1, 32.0, true, 11, 1.0),
    s("t4o2_db", OFF_DB, 0.0, false, 11, OFF_DB),
    s("t4o2_phase", -7.0, 7.0, false, 11, 0.0),
    s("t4o3_ratio", 0.1, 32.0, true, 11, 1.0),
    s("t4o3_db", OFF_DB, 0.0, false, 11, OFF_DB),
    s("t4o3_phase", -7.0, 7.0, false, 11, 0.0),
    s("t4o4_ratio", 0.1, 32.0, true, 11, 1.0),
    s("t4o4_db", OFF_DB, 0.0, false, 11, OFF_DB),
    s("t4o4_phase", -7.0, 7.0, false, 11, 0.0),
    s("t4o5_ratio", 0.1, 32.0, true, 11, 1.0),
    s("t4o5_db", OFF_DB, 0.0, false, 11, OFF_DB),
    s("t4o5_phase", -7.0, 7.0, false, 11, 0.0),
    s("t4o6_ratio", 0.1, 32.0, true, 11, 1.0),
    s("t4o6_db", OFF_DB, 0.0, false, 11, OFF_DB),
    s("t4o6_phase", -7.0, 7.0, false, 11, 0.0),
    s("t4o7_ratio", 0.1, 32.0, true, 11, 1.0),
    s("t4o7_db", OFF_DB, 0.0, false, 11, OFF_DB),
    s("t4o7_phase", -7.0, 7.0, false, 11, 0.0),
    s("t4o8_ratio", 0.1, 32.0, true, 11, 1.0),
    s("t4o8_db", OFF_DB, 0.0, false, 11, OFF_DB),
    s("t4o8_phase", -7.0, 7.0, false, 11, 0.0),
    // 8: the editor's controls, neutral by default, applied over everything above.
    s("ctl_mix4_db", -40.0, 20.0, false, 11, 0.0),
    s("ctl_decay4", 0.1, 10.0, true, 11, 1.0),
    s("vs_mix4_db", -40.0, 20.0, false, 11, 0.0),
    s("vs_decay4", 0.1, 10.0, true, 11, 1.0),
    // 12: a table that swells over its attack (`Table::swell`), each table's. A rung of its own, so
    // no earlier rung's search moves.
    s("t1_swell", 0.0, 1.0, false, 12, 0.0),
    s("t2_swell", 0.0, 1.0, false, 12, 0.0),
    s("t3_swell", 0.0, 1.0, false, 12, 0.0),
    s("t4_swell", 0.0, 1.0, false, 12, 0.0),
    // 13: a middle strike (`SynthKickSpec::middle`), off at velocity 0: its velocity and its controls.
    // A rung of its own, so no earlier rung's search moves.
    s("vm_velocity", 0.0, 1.0, false, 13, 0.0),
    s("vm_tune", -24.0, 24.0, false, 13, 0.0),
    s("vm_mix1_db", -40.0, 20.0, false, 13, 0.0),
    s("vm_decay1", 0.1, 10.0, true, 13, 1.0),
    s("vm_mix2_db", -40.0, 20.0, false, 13, 0.0),
    s("vm_decay2", 0.1, 10.0, true, 13, 1.0),
    s("vm_mix3_db", -40.0, 20.0, false, 13, 0.0),
    s("vm_decay3", 0.1, 10.0, true, 13, 1.0),
    s("vm_mix4_db", -40.0, 20.0, false, 13, 0.0),
    s("vm_decay4", 0.1, 10.0, true, 13, 1.0),
    s("vm_pitch_depth", 0.0, 4.0, false, 13, 1.0),
    s("vm_pitch_time", 0.1, 10.0, true, 13, 1.0),
    s("vm_attack", 0.05, 10.0, true, 13, 1.0),
    s("vm_click_db", -40.0, 20.0, false, 13, 0.0),
    s("vm_noise_db", -40.0, 20.0, false, 13, 0.0),
    s("vm_noise_decay", 0.1, 10.0, true, 13, 1.0),
    s("vm_tone", 0.05, 10.0, true, 13, 1.0),
    s("vm_wires_db", -40.0, 20.0, false, 13, 0.0),
    s("vm_wires_decay", 0.1, 10.0, true, 13, 1.0),
    s("vm_wires_delay", 0.2, 5.0, true, 13, 1.0),
    // 14: a cymbal's ring (`Metal`), its level; the rest is read into `metal.tsv` beside the patch
    // (`twf_build::metal`). A rung of its own, so no earlier rung's search moves.
    s("metal_db", OFF_DB, 12.0, false, 14, OFF_DB),
];

/// A section: its settings, and the part of the sound it makes — the focus `tune --section` fits it
/// against, holding the others (bands in Hz, a window in ms).
struct Section {
    name: &'static str,
    settings: &'static [&'static str],
    bands: (f64, f64),
    window: Option<(f64, f64)>,
}

const SECTIONS: [Section; 6] = [
    // The tables' strike: the body's start (its phases, rise and both glide stages) and the strike
    // table, judged with `--focus yes` on the first 60 ms (Virtuosity's hard hit: its first
    // half-cycles 3.2 and 4.3 ms long, then 5.5–6; the tables' first cycles 3 ms late).
    Section {
        name: "strike",
        settings: &[
            "t1o1_phase",
            "t1o2_phase",
            "t1o3_phase",
            "t1_attack_ms",
            "t1_drop",
            "t1_drop_ms",
            "t1_drop2",
            "t1_drop2_ms",
            "t2_db",
            "t2_s",
            "t2_tail",
            "t2_attack_ms",
            "t2_drop2",
            "t2_drop2_ms",
            "t2o1_db",
            "t2o1_phase",
            "t2o2_db",
            "t2o2_phase",
            "t2o3_db",
            "t2o3_phase",
        ],
        bands: (20.0, 20_000.0),
        window: Some((0.0, 60.0)),
    },
    Section {
        name: "body",
        settings: &[
            "body_hz",
            "drop",
            "drop_ms",
            "shape",
            "phase",
            "attack_ms",
            "decay_s",
            "tail",
            "tail_s",
            "body_drive",
            "vel.drop",
            "vel.body_decay",
            "low_cut_hz",
        ],
        bands: (20.0, 300.0),
        window: None,
    },
    Section {
        name: "click",
        settings: &[
            "click_db",
            "click_hz",
            "click_q",
            "click_ms",
            "vel.click",
            "vel.click_hz",
        ],
        bands: (300.0, 20_000.0),
        window: Some((0.0, 60.0)),
    },
    Section {
        name: "second",
        settings: &[
            "second_db",
            "second_hz",
            "second_drop",
            "second_drop_ms",
            "second_attack_ms",
            "second_s",
            "vel.second",
        ],
        bands: (20.0, 200.0),
        window: None,
    },
    Section {
        name: "noise",
        settings: &[
            "noise_db",
            "noise_hz",
            "noise_q",
            "noise_attack_ms",
            "noise_s",
            "noise_tail",
            "noise_tail_s",
            "noise2_db",
            "noise2_hz",
            "noise2_q",
            "noise2_attack_ms",
            "noise2_s",
            "noise2_tail",
            "noise2_tail_s",
            "vel.noise",
            "vel.noise_hz",
        ],
        bands: (200.0, 20_000.0),
        window: None,
    },
    Section {
        name: "partials",
        settings: &[
            "p1_db",
            "p1_ratio",
            "p1_s",
            "p1_tail",
            "p1_tail_s",
            "p1_phase",
            "p1_attack_ms",
            "p2_db",
            "p2_ratio",
            "p2_s",
            "p2_tail",
            "p2_tail_s",
            "p2_phase",
            "p2_attack_ms",
            "p3_db",
            "p3_ratio",
            "p3_s",
            "p3_tail",
            "p3_tail_s",
            "p3_phase",
            "p3_attack_ms",
            "p4_db",
            "p4_ratio",
            "p4_s",
            "p4_tail",
            "p4_tail_s",
            "p4_phase",
            "p4_attack_ms",
            "p5_db",
            "p5_ratio",
            "p5_s",
            "p5_tail",
            "p5_tail_s",
            "p5_phase",
            "p5_attack_ms",
            "p6_db",
            "p6_ratio",
            "p6_s",
            "p6_tail",
            "p6_tail_s",
            "p6_phase",
            "p6_attack_ms",
            "p7_db",
            "p7_ratio",
            "p7_s",
            "p7_tail",
            "p7_tail_s",
            "p7_phase",
            "p7_attack_ms",
            "p8_db",
            "p8_ratio",
            "p8_s",
            "p8_tail",
            "p8_tail_s",
            "p8_phase",
            "p8_attack_ms",
            "p9_db",
            "p9_ratio",
            "p9_s",
            "p9_tail",
            "p9_tail_s",
            "p9_phase",
            "p9_attack_ms",
            "p10_db",
            "p10_ratio",
            "p10_s",
            "p10_tail",
            "p10_tail_s",
            "p10_phase",
            "p10_attack_ms",
            "p11_db",
            "p11_ratio",
            "p11_s",
            "p11_tail",
            "p11_tail_s",
            "p11_phase",
            "p11_attack_ms",
            "p12_db",
            "p12_ratio",
            "p12_s",
            "p12_tail",
            "p12_tail_s",
            "p12_phase",
            "p12_attack_ms",
            "p13_db",
            "p13_ratio",
            "p13_s",
            "p13_tail",
            "p13_tail_s",
            "p13_phase",
            "p13_attack_ms",
            "p14_db",
            "p14_ratio",
            "p14_s",
            "p14_tail",
            "p14_tail_s",
            "p14_phase",
            "p14_attack_ms",
            "p15_db",
            "p15_ratio",
            "p15_s",
            "p15_tail",
            "p15_tail_s",
            "p15_phase",
            "p15_attack_ms",
            "p16_db",
            "p16_ratio",
            "p16_s",
            "p16_tail",
            "p16_tail_s",
            "p16_phase",
            "p16_attack_ms",
            "p17_db",
            "p17_ratio",
            "p17_s",
            "p17_tail",
            "p17_tail_s",
            "p17_phase",
            "p17_attack_ms",
            "p18_db",
            "p18_ratio",
            "p18_s",
            "p18_tail",
            "p18_tail_s",
            "p18_phase",
            "p18_attack_ms",
            "p19_db",
            "p19_ratio",
            "p19_s",
            "p19_tail",
            "p19_tail_s",
            "p19_phase",
            "p19_attack_ms",
            "p20_db",
            "p20_ratio",
            "p20_s",
            "p20_tail",
            "p20_tail_s",
            "p20_phase",
            "p20_attack_ms",
            "p21_db",
            "p21_ratio",
            "p21_s",
            "p21_tail",
            "p21_tail_s",
            "p21_phase",
            "p21_attack_ms",
            "p22_db",
            "p22_ratio",
            "p22_s",
            "p22_tail",
            "p22_tail_s",
            "p22_phase",
            "p22_attack_ms",
            "p23_db",
            "p23_ratio",
            "p23_s",
            "p23_tail",
            "p23_tail_s",
            "p23_phase",
            "p23_attack_ms",
            "p24_db",
            "p24_ratio",
            "p24_s",
            "p24_tail",
            "p24_tail_s",
            "p24_phase",
            "p24_attack_ms",
            "p25_db",
            "p25_ratio",
            "p25_s",
            "p25_tail",
            "p25_tail_s",
            "p25_phase",
            "p25_attack_ms",
            "p26_db",
            "p26_ratio",
            "p26_s",
            "p26_tail",
            "p26_tail_s",
            "p26_phase",
            "p26_attack_ms",
            "p27_db",
            "p27_ratio",
            "p27_s",
            "p27_tail",
            "p27_tail_s",
            "p27_phase",
            "p27_attack_ms",
            "p28_db",
            "p28_ratio",
            "p28_s",
            "p28_tail",
            "p28_tail_s",
            "p28_phase",
            "p28_attack_ms",
            "p29_db",
            "p29_ratio",
            "p29_s",
            "p29_tail",
            "p29_tail_s",
            "p29_phase",
            "p29_attack_ms",
            "p30_db",
            "p30_ratio",
            "p30_s",
            "p30_tail",
            "p30_tail_s",
            "p30_phase",
            "p30_attack_ms",
            "p31_db",
            "p31_ratio",
            "p31_s",
            "p31_tail",
            "p31_tail_s",
            "p31_phase",
            "p31_attack_ms",
            "p32_db",
            "p32_ratio",
            "p32_s",
            "p32_tail",
            "p32_tail_s",
            "p32_phase",
            "p32_attack_ms",
            "partial_drop",
            "partial_drop_ms",
            "partial_attack_ms",
            "vel.partials",
        ],
        bands: (60.0, 400.0),
        window: None,
    },
];

fn index(name: &str) -> usize {
    SETTINGS
        .iter()
        .position(|s| s.axis.name == name)
        .expect("a setting")
}

/// A level from decibels; the axis's bottom is off.
fn level(db: f64) -> f64 {
    if db <= OFF_DB + 1e-9 {
        0.0
    } else {
        10f64.powf(db / 20.0)
    }
}

/// The animated filter's ring law, in the order `bank_of` reads it and the analysis fits it.
const BANK_LAW: [&str; 45] = [
    "broad_db",
    "broad_slope",
    "broad_curve",
    "broad_rise_ms",
    "broad_s",
    "broad_tail",
    "broad_tail_s",
    "broad_tilt",
    "broad_tilt_ms",
    "r1_db",
    "r1_from_hz",
    "r1_to_hz",
    "r1_move_s",
    "r1_q",
    "r1_rise_ms",
    "r1_s",
    "r1_tail",
    "r1_tail_s",
    "r2_db",
    "r2_from_hz",
    "r2_to_hz",
    "r2_move_s",
    "r2_q",
    "r2_rise_ms",
    "r2_s",
    "r2_tail",
    "r2_tail_s",
    "r3_db",
    "r3_from_hz",
    "r3_to_hz",
    "r3_move_s",
    "r3_q",
    "r3_rise_ms",
    "r3_s",
    "r3_tail",
    "r3_tail_s",
    "r4_db",
    "r4_from_hz",
    "r4_to_hz",
    "r4_move_s",
    "r4_q",
    "r4_rise_ms",
    "r4_s",
    "r4_tail",
    "r4_tail_s",
];

/// A snare's wires' law, fitted with the rest of the law when the first try finds them.
const WIRES_LAW: [&str; 10] = [
    "wires_db",
    "wires_slope",
    "wires_curve",
    "wires_delay_ms",
    "wires_rise_ms",
    "wires_s",
    "wires_tail",
    "wires_tail_s",
    "wires_tilt",
    "wires_tilt_ms",
];

/// The animated filter's law from its settings by name (its level on top is the caller's).
fn bank_of(v: &dyn Fn(&str) -> f64) -> Bank {
    let ms = |n: &str| v(n) / 1000.0;
    Bank {
        level: 1.0,
        broad: Broad {
            level_db: v("broad_db"),
            slope_db: v("broad_slope"),
            curve_db: v("broad_curve"),
            rise_s: ms("broad_rise_ms"),
            t60_s: v("broad_s"),
            tail: v("broad_tail"),
            tail_s: v("broad_tail_s"),
            tilt_db: v("broad_tilt"),
            tilt_s: ms("broad_tilt_ms"),
        },
        contact: Contact {
            level_db: std::array::from_fn(|k| v(&format!("c{k}_db"))),
            t60_s: std::array::from_fn(|k| ms(&format!("c{k}_ms"))),
            rise_s: ms("contact_rise_ms"),
        },
        rings: std::array::from_fn(|k| {
            let k = k + 1;
            Ring {
                level_db: v(&format!("r{k}_db")),
                from_hz: v(&format!("r{k}_from_hz")),
                to_hz: v(&format!("r{k}_to_hz")),
                move_s: v(&format!("r{k}_move_s")),
                q: v(&format!("r{k}_q")),
                rise_s: ms(&format!("r{k}_rise_ms")),
                t60_s: v(&format!("r{k}_s")),
                tail: v(&format!("r{k}_tail")),
                tail_s: v(&format!("r{k}_tail_s")),
            }
        }),
        wires: Wires {
            band: Broad {
                level_db: v("wires_db"),
                slope_db: v("wires_slope"),
                curve_db: v("wires_curve"),
                rise_s: ms("wires_rise_ms"),
                t60_s: v("wires_s"),
                tail: v("wires_tail"),
                tail_s: v("wires_tail_s"),
                tilt_db: v("wires_tilt"),
                tilt_s: ms("wires_tilt_ms"),
            },
            delay_s: ms("wires_delay_ms"),
        },
        vel_level: 0.0,
    }
}

/// One drum's synthesized kick at its one listening point, and its layers' takes.
struct SynthProblem {
    drum: String,
    targets: Vec<Target>,
}

impl SynthProblem {
    fn value(&self, x: &[f64], name: &str) -> f64 {
        let i = index(name);
        SETTINGS[i].axis.at(x[i])
    }

    /// The layers' velocities, soft to hard.
    fn velocities(&self, x: &[f64]) -> [f64; 3] {
        let hard = self.value(x, "v_hard");
        let mid = hard * self.value(x, "v_mid_share");
        [mid * self.value(x, "v_soft_share"), mid, hard]
    }

    fn spec(&self, x: &[f64]) -> SynthKickSpec {
        let v = |name: &str| self.value(x, name);
        // A strike's controls by their settings' prefix: `vs_` the softest, `vm_` the middle.
        let struck = |p: &str| mxm_model_drums_dsp::Controls {
            tune: v(&format!("{p}tune")),
            mix_db: std::array::from_fn(|i| v(&format!("{p}mix{}_db", i + 1))),
            decay: std::array::from_fn(|i| v(&format!("{p}decay{}", i + 1))),
            pitch_depth: v(&format!("{p}pitch_depth")),
            pitch_time: v(&format!("{p}pitch_time")),
            attack: v(&format!("{p}attack")),
            click_db: v(&format!("{p}click_db")),
            noise_db: v(&format!("{p}noise_db")),
            noise_decay: v(&format!("{p}noise_decay")),
            tone: v(&format!("{p}tone")),
            wires_db: v(&format!("{p}wires_db")),
            wires_decay: v(&format!("{p}wires_decay")),
            wires_delay: v(&format!("{p}wires_delay")),
        };
        let mut engine = self.engine(x);
        engine.velocity = struck("vs_");
        engine.middle = mxm_model_drums_dsp::Middle {
            velocity: v("vm_velocity"),
            controls: struck("vm_"),
        };
        mxm_model_drums_dsp::Controls {
            tune: v("ctl_tune"),
            mix_db: std::array::from_fn(|i| v(&format!("ctl_mix{}_db", i + 1))),
            decay: std::array::from_fn(|i| v(&format!("ctl_decay{}", i + 1))),
            pitch_depth: v("ctl_pitch_depth"),
            pitch_time: v("ctl_pitch_time"),
            attack: v("ctl_attack"),
            click_db: v("ctl_click_db"),
            noise_db: v("ctl_noise_db"),
            noise_decay: v("ctl_noise_decay"),
            tone: v("ctl_tone"),
            ..mxm_model_drums_dsp::Controls::default()
        }
        .apply(&engine)
    }

    /// The engine's settings before the editor's controls.
    fn engine(&self, x: &[f64]) -> SynthKickSpec {
        let v = |name: &str| self.value(x, name);
        let ms = |name: &str| v(name) / 1000.0;
        let partial = |k: usize| Partial {
            level: level(v(&format!("p{k}_db"))),
            ratio: v(&format!("p{k}_ratio")),
            t60_s: v(&format!("p{k}_s")),
            tail: v(&format!("p{k}_tail")),
            tail_s: v(&format!("p{k}_tail_s")),
            phase: v(&format!("p{k}_phase")),
            attack_s: ms(&format!("p{k}_attack_ms")),
        };
        SynthKickSpec {
            body: Body {
                level: level(v("body_db")),
                hz: v("body_hz"),
                drop: v("drop"),
                drop_s: ms("drop_ms"),
                shape: v("shape"),
                phase: v("phase"),
                attack_s: ms("attack_ms"),
                decay_s: v("decay_s"),
                tail: v("tail"),
                tail_s: v("tail_s"),
                drive: v("body_drive"),
                vel_drop: v("vel.drop"),
                vel_decay: v("vel.body_decay"),
            },
            second: Tone {
                level: level(v("second_db")),
                hz: v("second_hz"),
                drop: v("second_drop"),
                drop_s: ms("second_drop_ms"),
                attack_s: ms("second_attack_ms"),
                t60_s: v("second_s"),
                vel_level: v("vel.second"),
            },
            partials: Partials {
                partials: std::array::from_fn(|k| partial(k + 1)),
                drop: v("partial_drop"),
                drop_s: ms("partial_drop_ms"),
                attack_s: ms("partial_attack_ms"),
                vel_level: v("vel.partials"),
            },
            click: Noise {
                level: level(v("click_db")),
                hz: v("click_hz"),
                q: v("click_q"),
                attack_s: 0.0,
                t60_s: ms("click_ms"),
                tail: 0.0,
                tail_s: 1.0,
                vel_level: v("vel.click"),
                vel_hz: v("vel.click_hz"),
            },
            noise: Noise {
                level: level(v("noise_db")),
                hz: v("noise_hz"),
                q: v("noise_q"),
                attack_s: ms("noise_attack_ms"),
                t60_s: v("noise_s"),
                tail: v("noise_tail"),
                tail_s: v("noise_tail_s"),
                vel_level: v("vel.noise"),
                vel_hz: v("vel.noise_hz"),
            },
            noise2: Noise {
                level: level(v("noise2_db")),
                hz: v("noise2_hz"),
                q: v("noise2_q"),
                attack_s: ms("noise2_attack_ms"),
                t60_s: v("noise2_s"),
                tail: v("noise2_tail"),
                tail_s: v("noise2_tail_s"),
                // It follows the first noise's velocity routes.
                vel_level: v("vel.noise"),
                vel_hz: v("vel.noise_hz"),
            },
            bank: Bank {
                level: level(v("bank_db")),
                ..bank_of(&|n| v(n))
            },
            tables: std::array::from_fn(|i| {
                let n = i + 1;
                Table {
                    level: level(v(&format!("t{n}_db"))),
                    hz: v(&format!("t{n}_hz")),
                    overtones: std::array::from_fn(|k| Overtone {
                        ratio: v(&format!("t{n}o{}_ratio", k + 1)),
                        level: level(v(&format!("t{n}o{}_db", k + 1))),
                        phase: v(&format!("t{n}o{}_phase", k + 1)),
                    }),
                    step: 1.0 / v(&format!("t{n}_den")),
                    drop: v(&format!("t{n}_drop")),
                    drop_s: ms(&format!("t{n}_drop_ms")),
                    drop2: v(&format!("t{n}_drop2")),
                    drop2_s: ms(&format!("t{n}_drop2_ms")),
                    attack_s: ms(&format!("t{n}_attack_ms")),
                    swell: v(&format!("t{n}_swell")),
                    t60_s: v(&format!("t{n}_s")),
                    tail: v(&format!("t{n}_tail")),
                    tail_s: v(&format!("t{n}_tail_s")),
                    lp_from_hz: v(&format!("t{n}_lp_from")),
                    lp_to_hz: v(&format!("t{n}_lp_to")),
                    lp_s: ms(&format!("t{n}_lp_ms")),
                    q: v(&format!("t{n}_q")),
                    vel_level: 0.0,
                }
            }),
            // The softest and the middle strike's controls are the caller's (`spec`).
            velocity: mxm_model_drums_dsp::Controls::default(),
            middle: mxm_model_drums_dsp::Middle::default(),
            metal: METAL
                .get()
                .map_or_else(mxm_model_drums_dsp::Metal::default, |m| {
                    // A softer strike's reading sits at its layer's velocity in this patch.
                    let at = self.velocities(x);
                    let mut softer = m.softer;
                    for (s, v) in softer.iter_mut().zip(at) {
                        if s.velocity > 0.0 {
                            s.velocity = v;
                        }
                    }
                    mxm_model_drums_dsp::Metal {
                        level: level(v("metal_db")),
                        softer,
                        ..*m
                    }
                }),
            low_cut_hz: v("low_cut_hz"),
            seed: SEED.get().copied().unwrap_or(1),
            fresh_noise: false,
            output_gain: 1.0,
        }
    }

    /// A render at `velocity` without the lead, unmatched: its body loudness.
    fn raw_body(&self, x: &[f64], t: &Target, velocity: f64) -> f64 {
        let rate = f64::from(t.rate);
        let mut kick = SynthKick::new(self.spec(x), rate);
        let mut out = vec![0.0f32; (t.seconds * rate) as usize];
        kick.strike(velocity);
        kick.render(&mut out);
        f64::from(mxm_listening::prep::body_rms(&out, t.rate))
    }

    /// The velocity map from the takes' loudness: the hardest layer keeps its velocity; each softer
    /// one gets the velocity whose render stands as far under the hardest as its takes do.
    fn map_velocities_with(&self, x: &mut [f64], say: bool, halvings: usize) {
        let v = self.velocities(x);
        let of = |slot: usize| self.targets.iter().find(|t| t.slot == slot);
        let Some(hard) = of(2) else { return };
        let reference = self.raw_body(x, hard, v[2]);
        let mut mapped = v;
        for slot in [1, 0] {
            let Some(t) = of(slot) else { continue };
            let want = f64::from(t.body / hard.body) * reference;
            let (mut lo, mut hi) = (0.0, v[2]);
            for _ in 0..halvings {
                let mid = 0.5 * (lo + hi);
                if self.raw_body(x, t, mid) < want {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            mapped[slot] = 0.5 * (lo + hi);
        }
        if say {
            println!(
                "  velocities mapped from the takes' loudness {:.3} {:.3} {:.3}",
                mapped[0], mapped[1], mapped[2]
            );
        }
        let (mid, soft) = (index("v_mid_share"), index("v_soft_share"));
        x[mid] = SETTINGS[mid].axis.inverse(mapped[1] / mapped[2]);
        x[soft] = SETTINGS[soft].axis.inverse(mapped[0] / mapped[1]);
    }

    /// The first try from the takes' measurements (the owner: "analyse the real drum, see what the
    /// measurements said and then try to hit that sound in first try"), read on the middle layer's
    /// takes: the body at the rest pitch; its drop from the rest line's glide at 0–40 and 20–60 ms;
    /// its attack at the time to peak; its first stage's T60 from the first-stage decay rate, the
    /// second stage's from the late ring's, and the second stage's share from the late level; the
    /// click at the first 10 ms's centre above 300 Hz; the partials at the attack window's strongest
    /// modes above the fundamental, their levels against it and their T60s. What the takes do not
    /// say keeps its start.
    fn measured_start(&self) -> Vec<f64> {
        let mut x = self.start();
        let Some(t) = self
            .targets
            .iter()
            .find(|t| t.slot == 1)
            .or(self.targets.first())
        else {
            return x;
        };
        let mean = |id: &str, from: Option<f64>| {
            let v: Vec<f64> = t
                .takes
                .iter()
                .filter_map(|r| r.find(id, from).and_then(|x| x.value))
                .collect();
            (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
        };
        let mut set = |name: &str, value: f64| {
            let i = index(name);
            x[i] = SETTINGS[i].axis.inverse(value);
        };
        if let Some(hz) = mean("pitch.rest", None) {
            set("body_hz", hz);
        }
        // A linear rise's 10–90 % time is 0.8 of it (the peak comes later, on the swing).
        if let Some(ms) =
            mean("attack.rise_time", Some(0.0)).or_else(|| mean("attack.rise_time", None))
        {
            set("attack_ms", ms / 0.8);
        }
        let first = mean("decay.early_slope", None).filter(|r| *r < 0.0);
        if let Some(rate) = first {
            set("decay_s", 60.0 / -rate);
        }
        if let (Some(rate), Some(first)) =
            (mean("decay.late_slope", None).filter(|r| *r < 0.0), first)
        {
            let (t1, t2) = (60.0 / -first, 60.0 / -rate);
            set("tail_s", t2);
            // The second stage's share from the level 300–350 ms: (1−a)·10^(−3t/T1) + a·10^(−3t/T2).
            if let Some(db) = mean("decay.late_level", Some(300.0)) {
                let t = 0.325;
                let (e1, e2) = (10f64.powf(-3.0 * t / t1), 10f64.powf(-3.0 * t / t2));
                if e2 > e1 {
                    set(
                        "tail",
                        ((10f64.powf(db / 20.0) - e1) / (e2 - e1)).clamp(0.0, 1.0),
                    );
                }
            }
        }
        // The drop: the rest line c cents over settled at 20 and 40 ms, r = 2^(c/1200) − 1 = k·e^(−t/τ).
        let r = |c: f64| 2f64.powf(c / 1200.0) - 1.0;
        if let (Some(c1), Some(c2)) = (
            mean("pitch.glide", Some(0.0)),
            mean("pitch.glide", Some(20.0)),
        ) {
            let (r1, r2) = (r(c1), r(c2));
            if r1 > r2 && r2 > 0.0 {
                let tau = 0.020 / (r1 / r2).ln();
                set("drop_ms", tau * 1000.0);
                set("drop", r1 * (0.020 / tau).exp());
            } else {
                set("drop", r1.max(r2).max(0.0));
                set("drop_ms", 30.0);
            }
        }
        if let Some(hz) = mean("tone.median", Some(0.0)) {
            set("click_hz", hz);
        }
        // The partials: every line the takes hold, in every window of the ring (10–60, 60–160,
        // 160–400 and 400–1000 ms), gathered across the takes: lines within 1.5 % are one line, kept
        // when two takes or more hold it; its decay the median, its level traced back to 10 ms along
        // it, against the fundamental's there. The strongest sixteen become the partials, and the
        // fundamental's own lines, on its glide, are the body's drop.
        let rest = mean("pitch.rest", None).unwrap_or(0.0);
        // Take, Hz, dB traced to 10 ms, T60 s, and the window it was read in (ms).
        let mut found: Vec<(usize, f64, f64, f64, f64)> = Vec::new();
        for (take, r) in t.takes.iter().enumerate() {
            for tb in r
                .sections
                .iter()
                .flat_map(|s| &s.tables)
                .filter(|tb| tb.id == "pitch.modes")
            {
                let from = tb.window_ms.map_or(10.0, |w| w.0);
                for row in &tb.rows {
                    let (Some(hz), Some(db), Some(t60)) = (
                        row.first().copied().flatten(),
                        row.get(2).copied().flatten(),
                        row.get(3).copied().flatten(),
                    ) else {
                        continue;
                    };
                    // The analysis's floor rows: no decay worth the name, or no level below 0 dB.
                    if t60 < 50.0 || db >= 0.0 {
                        continue;
                    }
                    let back = 60.0 * (from - 10.0) / t60;
                    found.push((take, hz, db + back.min(30.0), t60 / 1000.0, from));
                }
            }
        }
        found.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut lines: Vec<(f64, f64, f64)> = Vec::new(); // Hz, dB at 10 ms, T60 s
        let mut i = 0;
        while i < found.len() {
            let mut j = i + 1;
            while j < found.len() && found[j].1 <= found[i].1 * 1.015 {
                j += 1;
            }
            let group = &found[i..j];
            let mut takes: Vec<usize> = group.iter().map(|g| g.0).collect();
            takes.sort_unstable();
            takes.dedup();
            if takes.len() >= 2 {
                let median = |mut v: Vec<f64>| {
                    v.sort_by(f64::total_cmp);
                    v[v.len() / 2]
                };
                // The level from the earliest window the line is read in: traced back from a late
                // window along a short decay, it grew 20–40 dB too loud.
                let first = group.iter().map(|g| g.4).fold(f64::INFINITY, f64::min);
                lines.push((
                    median(group.iter().map(|g| g.1).collect()),
                    median(group.iter().filter(|g| g.4 == first).map(|g| g.2).collect()),
                    median(group.iter().map(|g| g.3).collect()),
                ));
            }
            i = j;
        }
        if rest > 0.0 && !lines.is_empty() {
            // The fundamental: the loudest line within 3 % of the rest pitch or its early glide.
            let fundamental = lines
                .iter()
                .filter(|l| (l.0 / rest - 1.0).abs() < 0.05)
                .map(|l| l.1)
                .fold(f64::NEG_INFINITY, f64::max);
            let top = if fundamental.is_finite() {
                fundamental
            } else {
                lines.iter().map(|l| l.1).fold(f64::NEG_INFINITY, f64::max)
            };
            // Lines within 10 % of the rest pitch are the fundamental on its glide (a hard strike
            // starts 100 cents over rest): the body's drop, not partials.
            // Only lines that ring are lines: the takes read their short-lived upper "lines" as
            // noise (0.2 % tonal at 400–800 Hz over 20–200 ms), so those go to the noise body.
            let mut over: Vec<&(f64, f64, f64)> = lines
                .iter()
                .filter(|l| (l.0 / rest - 1.0).abs() >= 0.10 && l.2 >= 0.5)
                .collect();
            let noisy: Vec<&(f64, f64, f64)> =
                lines.iter().filter(|l| l.0 > 300.0 && l.2 < 0.5).collect();
            if !noisy.is_empty() {
                let weight = |l: &&(f64, f64, f64)| 10f64.powf(l.1 / 20.0);
                let total: f64 = noisy.iter().map(weight).sum();
                let centre =
                    (noisy.iter().map(|l| weight(l) * l.0.ln()).sum::<f64>() / total).exp();
                let loudest = noisy.iter().map(|l| l.1).fold(f64::NEG_INFINITY, f64::max);
                let mut t60s: Vec<f64> = noisy.iter().map(|l| l.2).collect();
                t60s.sort_by(f64::total_cmp);
                set("noise_hz", centre);
                set("noise_q", 0.7);
                set("noise_db", (loudest - top).clamp(-79.0, 0.0));
                set("noise_s", t60s[t60s.len() / 2]);
                set("noise_attack_ms", 0.5);
            }
            over.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (k, l) in over.iter().take(16).enumerate() {
                set(&format!("p{}_ratio", k + 1), l.0 / rest);
                set(&format!("p{}_db", k + 1), (l.1 - top).clamp(-79.0, 0.0));
                set(&format!("p{}_s", k + 1), l.2);
            }
            // The upper modes sound at the impact: the takes' first 3 ms already hold 200–800 Hz.
            set("partial_attack_ms", 0.5);
        }
        x
    }

    fn start(&self) -> Vec<f64> {
        let mut x: Vec<f64> = SETTINGS.iter().map(|s| s.axis.inverse(s.start)).collect();
        // The body starts at the middle layer's fundamental while it is loud.
        if let Some(hz) = self
            .targets
            .iter()
            .find(|t| t.slot == 1)
            .or(self.targets.first())
            .and_then(|t| t.takes.first())
            .and_then(early_fundamental)
        {
            let i = index("body_hz");
            x[i] = SETTINGS[i].axis.inverse(hz);
        }
        x
    }
}

impl Voice for SynthProblem {
    fn dims(&self) -> usize {
        SETTINGS.len()
    }

    fn index_of(&self, name: &str) -> Option<usize> {
        SETTINGS.iter().position(|s| s.axis.name == name)
    }

    fn axis_of(&self, i: usize) -> Axis {
        SETTINGS[i].axis
    }

    fn targets(&self) -> &[Target] {
        &self.targets
    }

    fn velocity(&self, x: &[f64], _point: usize, slot: usize) -> f64 {
        self.velocities(x)[slot]
    }

    fn room_gain(&self, x: &[f64]) -> f64 {
        self.value(x, "room_gain")
    }

    fn raw(&self, x: &[f64], _point: usize, velocity: f64, rate: f64, seconds: f64) -> Vec<f32> {
        let mut kick = SynthKick::new(self.spec(x), rate);
        let lead = (0.005 * rate) as usize;
        let mut out = vec![0.0f32; lead + (seconds * rate) as usize];
        kick.strike(velocity);
        kick.render(&mut out[lead..]);
        out
    }

    fn label(&self, t: &Target) -> String {
        format!("{}-synth-L{}", self.drum, t.layer)
    }

    fn map_velocities_quiet(&self, x: &mut [f64]) {
        self.map_velocities_with(x, false, 12);
    }
}

/// The noise's seed for every render (`--noise-seed`): a fit is read again at other seeds.
static SEED: std::sync::OnceLock<u64> = std::sync::OnceLock::new();

/// The setting saved by name in `DIR/<drum>/fit-named.tsv`, over `start`.
fn saved(dir: &Path, drum: &str, start: &[f64]) -> Option<Vec<f64>> {
    let text = std::fs::read_to_string(dir.join(drum).join("fit-named.tsv")).ok()?;
    if let Some(m) = twf_build::read_metal_file(&dir.join(drum).join("metal.tsv")) {
        let _ = METAL.set(m);
    }
    let mut x = start.to_vec();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let Some((name, value)) = line.split_once('\t') else {
            continue;
        };
        let (Some(i), Ok(v)) = (
            SETTINGS.iter().position(|s| s.axis.name == name),
            value.trim().parse::<f64>(),
        ) else {
            continue;
        };
        x[i] = SETTINGS[i].axis.inverse(v);
    }
    Some(x)
}

/// A value as a Rust `f64` literal, rounded to six significant figures.
fn lit(x: f64) -> String {
    let figures = FIGURES.get().copied().unwrap_or(6).clamp(1, 17);
    let r: f64 = format!("{x:.*e}", figures - 1).parse().unwrap_or(x);
    let s = format!("{r:?}");
    let (int, rest) = s.split_at(s.find(['.', 'e']).unwrap_or(s.len()));
    let (sign, digits) = int.split_at(usize::from(int.starts_with('-')));
    if digits.len() <= 4 {
        return s;
    }
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push('_');
        }
        grouped.push(c);
    }
    format!("{sign}{grouped}{rest}")
}

/// A tuned patch as the body of `ringing_kick::reference()` (`export`). The patch must be the tables'
/// kind — body, second oscillator, partials and the two noises off, the editor's controls neutral —
/// the only kind the plugin's reference is.
fn export(problem: &SynthProblem, x: &[f64]) -> Result<String, String> {
    let v = |n: &str| problem.value(x, n);
    let f = |n: &str| lit(v(n));
    let off = |n: &str| v(n) <= OFF_DB + 1e-9;
    let mut silent = vec!["body_db", "second_db", "noise_db", "noise2_db"];
    let partials: Vec<String> = (1..=PARTIALS).map(|k| format!("p{k}_db")).collect();
    silent.extend(partials.iter().map(String::as_str));
    if let Some(n) = silent.iter().find(|n| !off(n)) {
        return Err(format!(
            "{n} is on: the reference holds the tables, the filter and the click"
        ));
    }
    let neutral = SETTINGS
        .iter()
        .filter(|s| s.axis.name.starts_with("ctl_"))
        .find(|s| (v(s.axis.name) - s.start).abs() > 1e-9);
    if let Some(s) = neutral {
        return Err(format!("{} is not neutral", s.axis.name));
    }
    // A law level 150 dB down is written off: nothing of it is heard.
    let law = |n: &str| {
        if v(n) <= -150.0 {
            "OFF".to_string()
        } else {
            f(n)
        }
    };
    let mut o = String::new();
    o.push_str("    let off = SynthKickSpec::default();\n    SynthKickSpec {\n");
    o.push_str(
        "        body: Body {\n            level: 0.0,\n            ..off.body\n        },\n",
    );
    o.push_str(&format!(
        "        click: Noise {{\n            level: db({}),\n            hz: {},\n            q: {},\n            attack_s: 0.0,\n            t60_s: ms({}),\n            tail: 0.0,\n            tail_s: 1.0,\n            vel_level: {},\n            vel_hz: {},\n        }},\n",
        f("click_db"),
        f("click_hz"),
        f("click_q"),
        f("click_ms"),
        f("vel.click"),
        f("vel.click_hz")
    ));
    let contact_db: Vec<String> = (0..MAX_BANDS).map(|k| law(&format!("c{k}_db"))).collect();
    let contact_ms: Vec<String> = (0..MAX_BANDS).map(|k| f(&format!("c{k}_ms"))).collect();
    o.push_str(&format!(
        "        bank: Bank {{\n            level: db({}),\n            broad: Broad {{\n                level_db: {},\n                slope_db: {},\n                curve_db: {},\n                rise_s: ms({}),\n                t60_s: {},\n                tail: {},\n                tail_s: {},\n                tilt_db: {},\n                tilt_s: ms({}),\n            }},\n            contact: Contact {{\n                level_db: [{}],\n                t60_s: [{}].map(ms),\n                rise_s: ms({}),\n            }},\n            rings: [\n",
        f("bank_db"),
        law("broad_db"),
        f("broad_slope"),
        f("broad_curve"),
        f("broad_rise_ms"),
        f("broad_s"),
        f("broad_tail"),
        f("broad_tail_s"),
        f("broad_tilt"),
        f("broad_tilt_ms"),
        contact_db.join(", "),
        contact_ms.join(", "),
        f("contact_rise_ms"),
    ));
    for k in 1..=RINGS {
        let r = |n: &str| format!("r{k}_{n}");
        o.push_str(&format!(
            "                Ring {{\n                    level_db: {},\n                    from_hz: {},\n                    to_hz: {},\n                    move_s: {},\n                    q: {},\n                    rise_s: ms({}),\n                    t60_s: {},\n                    tail: {},\n                    tail_s: {},\n                }},\n",
            law(&r("db")),
            f(&r("from_hz")),
            f(&r("to_hz")),
            f(&r("move_s")),
            f(&r("q")),
            f(&r("rise_ms")),
            f(&r("s")),
            f(&r("tail")),
            f(&r("tail_s")),
        ));
    }
    o.push_str("            ],\n");
    // A snare's wires, when the patch has them.
    let wires = v("wires_db") > -150.0;
    if wires {
        o.push_str(&format!(
            "            wires: Wires {{\n                band: Broad {{\n                    level_db: {},\n                    slope_db: {},\n                    curve_db: {},\n                    rise_s: ms({}),\n                    t60_s: {},\n                    tail: {},\n                    tail_s: {},\n                    tilt_db: {},\n                    tilt_s: ms({}),\n                }},\n                delay_s: ms({}),\n            }},\n",
            f("wires_db"),
            f("wires_slope"),
            f("wires_curve"),
            f("wires_rise_ms"),
            f("wires_s"),
            f("wires_tail"),
            f("wires_tail_s"),
            f("wires_tilt"),
            f("wires_tilt_ms"),
            f("wires_delay_ms"),
        ));
    }
    // Every field written, a struct update would be needless.
    o.push_str(if wires {
        "            vel_level: 0.0,\n        },\n        tables: [\n"
    } else {
        "            vel_level: 0.0,\n            ..Bank::default()\n        },\n        tables: [\n"
    });
    for n in 1..=TABLES {
        let t = |k: &str| format!("t{n}_{k}");
        if off(&t("db")) {
            o.push_str("            Table::default(),\n");
            continue;
        }
        let overtones: Vec<String> = (1..=OVERTONES)
            .map(|k| {
                let a = |m: &str| f(&format!("t{n}o{k}_{m}"));
                format!(
                    "                    overtone({}, {}, {}),\n",
                    a("ratio"),
                    a("db"),
                    a("phase")
                )
            })
            .collect();
        o.push_str(&format!(
            "            Table {{\n                level: db({}),\n                hz: {},\n                overtones: [\n{}                ],\n                step: 1.0 / {},\n                drop: {},\n                drop_s: ms({}),\n                drop2: {},\n                drop2_s: ms({}),\n                attack_s: ms({}),\n                swell: {},\n                t60_s: {},\n                tail: {},\n                tail_s: {},\n                lp_from_hz: {},\n                lp_to_hz: {},\n                lp_s: ms({}),\n                q: {},\n                vel_level: 0.0,\n            }},\n",
            f(&t("db")),
            f(&t("hz")),
            overtones.concat(),
            f(&t("den")),
            f(&t("drop")),
            f(&t("drop_ms")),
            f(&t("drop2")),
            f(&t("drop2_ms")),
            f(&t("attack_ms")),
            f(&t("swell")),
            f(&t("s")),
            f(&t("tail")),
            f(&t("tail_s")),
            f(&t("lp_from")),
            f(&t("lp_to")),
            f(&t("lp_ms")),
            f(&t("q")),
        ));
    }
    let each = |name: &str| {
        (1..=TABLES)
            .map(|n| f(&name.replace('#', &n.to_string())))
            .collect::<Vec<_>>()
            .join(", ")
    };
    o.push_str(&format!(
        "        ],\n        velocity: Controls {{\n            tune: {},\n            mix_db: [{}],\n            decay: [{}],\n            pitch_depth: {},\n            pitch_time: {},\n            attack: {},\n            click_db: {},\n            noise_db: {},\n            noise_decay: {},\n            tone: {},\n{}        }},\n{}{}        low_cut_hz: {},\n        seed: {},\n        output_gain: OUTPUT_TRIM,\n        ..off\n    }}\n",
        f("vs_tune"),
        each("vs_mix#_db"),
        each("vs_decay#"),
        f("vs_pitch_depth"),
        f("vs_pitch_time"),
        f("vs_attack"),
        f("vs_click_db"),
        f("vs_noise_db"),
        f("vs_noise_decay"),
        f("vs_tone"),
        if wires {
            format!(
                "            wires_db: {},\n            wires_decay: {},\n            wires_delay: {},\n",
                f("vs_wires_db"),
                f("vs_wires_decay"),
                f("vs_wires_delay")
            )
        } else {
            "            ..Controls::default()\n".to_string()
        },
        if v("vm_velocity") > 0.0 {
            format!(
                "        middle: Middle {{\n            velocity: {},\n            controls: Controls {{\n                tune: {},\n                mix_db: [{}],\n                decay: [{}],\n                pitch_depth: {},\n                pitch_time: {},\n                attack: {},\n                click_db: {},\n                noise_db: {},\n                noise_decay: {},\n                tone: {},\n{}            }},\n        }},\n",
                f("vm_velocity"),
                f("vm_tune"),
                each("vm_mix#_db"),
                each("vm_decay#"),
                f("vm_pitch_depth"),
                f("vm_pitch_time"),
                f("vm_attack"),
                f("vm_click_db"),
                f("vm_noise_db"),
                f("vm_noise_decay"),
                f("vm_tone"),
                if wires {
                    format!(
                        "                wires_db: {},\n                wires_decay: {},\n                wires_delay: {},\n",
                        f("vm_wires_db"),
                        f("vm_wires_decay"),
                        f("vm_wires_delay")
                    )
                } else {
                    "                ..Controls::default()\n".to_string()
                },
            )
        } else {
            String::new()
        },
        if FRESH_NOISE.get().copied().unwrap_or(false) {
            "        fresh_noise: true,\n"
        } else {
            ""
        },
        f("low_cut_hz"),
        SEED.get().copied().unwrap_or(1),
    ));
    Ok(o)
}

/// A whole patch as a model's module (`export-spec`): its spec as built, every field at full
/// precision, so the reference is the patch exactly — a cymbal route's metal and its softer readings'
/// tones, a hand-tuned patch's partials — and the output trim that puts its hardest strike alone, every
/// control at zero, at −1 dBFS, measured. The spec is written as Rust's `Debug` prints it, which is a
/// struct literal but for the references a patch holds (a softer reading's tone, the exact lines'
/// trims); `rustfmt` lays it out.
fn export_spec(problem: &SynthProblem, x: &[f64], what: &str) -> Result<String, String> {
    let rate = 48_000.0;
    let spec = SynthKickSpec {
        output_gain: 1.0,
        ..problem.spec(x)
    };
    let mut kick = SynthKick::new(spec, rate);
    let mut out = vec![0.0f32; (4.0 * rate) as usize];
    kick.strike(1.0);
    kick.render(&mut out);
    let peak = f64::from(out.iter().fold(0.0f32, |m, s| m.max(s.abs())));
    if peak <= 0.0 {
        return Err("the hardest strike is silent".into());
    }
    let trim = 10f64.powf(-1.0 / 20.0) / peak;
    let literal = format!("{spec:?}");
    if literal.contains("inf") || literal.contains("NaN") {
        return Err("the spec holds a value Rust cannot write as a literal".into());
    }
    let literal = literal
        .replace("Some(MetalTone {", "Some(&MetalTone {")
        .replace("exact_trim_db: Some([", "exact_trim_db: Some(&[")
        .replace("output_gain: 1.0", "output_gain: OUTPUT_TRIM");
    Ok(format!(
        "//! {what}: its reference, the approved patch exactly, written by the fit tool's `export-spec`.\n\
         //! Only these numbers ship; nothing of the recording does.\n\n\
         use crate::synth_kick::*;\n\n\
         /// Its output trim: its hardest strike, alone at 48 kHz with every control at zero, peaks at\n\
         /// −1 dBFS. **Measured** by `export-spec`.\n\
         pub const OUTPUT_TRIM: f64 = {trim:?};\n\n\
         /// The approved patch.\n\
         #[must_use]\n\
         #[allow(clippy::all, clippy::pedantic, clippy::unreadable_literal, clippy::excessive_precision)]\n\
         pub fn reference() -> SynthKickSpec {{\n    {literal}\n}}\n"
    ))
}

/// The significant figures `export` writes (`--figures N`, six by default): a patch mostly noise
/// rounds further from itself than the kick, and its reference must stay within −100 dB of its patch
/// (the wired snare at six figures read −92 to −96 dB).
static FIGURES: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

/// `export` writes new noise on every strike (`--fresh-noise yes`): a snare's, whose noise is most of
/// its sound and whose roll must not replay one noise (`SynthKickSpec::fresh_noise`).
static FRESH_NOISE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// A cymbal's ring as read (`twf_build::metal`): set by the cymbal route, or loaded with a saved
/// patch from the `metal.tsv` beside it; its level is the patch's `metal_db`.
pub static METAL: std::sync::OnceLock<mxm_model_drums_dsp::Metal> = std::sync::OnceLock::new();

/// `build` takes the cymbal route (`--metal yes`, `twf_build::build_metal`).
static METAL_ROUTE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// The model whose `reference()` the `reference` mode checks (`--model kick|snare|damped`); what
/// `export-spec` names in the module it writes.
static MODEL: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// `ringing_kick::reference()` beside the patch it was exported from (`reference`): each velocity's
/// largest difference against the patch's peak, and the peak the reference plays at.
fn check_reference(problem: &SynthProblem, x: &[f64]) {
    let rate = 48_000.0;
    let patch = problem.spec(x);
    let shipped = match MODEL.get().map(String::as_str) {
        Some("snare") => mxm_model_drums_dsp::twf_snare::reference(),
        Some("damped") => mxm_model_drums_dsp::damped_kick::reference(),
        _ => mxm_model_drums_dsp::ringing_kick::reference(),
    };
    let trim = shipped.output_gain;
    for velocity in [1.0, 0.7, 0.4, 0.15] {
        let render = |spec: SynthKickSpec| {
            let mut kick = SynthKick::new(spec, rate);
            let mut out = vec![0.0f32; (2.5 * rate) as usize];
            kick.strike(velocity);
            kick.render(&mut out);
            out
        };
        let a = render(patch);
        let b = render(SynthKickSpec {
            output_gain: 1.0,
            ..shipped
        });
        let peak = a.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let apart = a
            .iter()
            .zip(&b)
            .fold(0.0f32, |m, (p, q)| m.max((p - q).abs()));
        println!(
            "velocity {velocity:.2}: {:.1} dB apart (against the patch's peak), the reference peaks at {:.2} dBFS",
            20.0 * f64::from(apart / peak).max(1e-12).log10(),
            20.0 * (f64::from(peak) * trim).log10()
        );
    }
}

/// What a fit leaves: the setting by name, each layer's render and its established differences.
fn report(problem: &SynthProblem, x: &[f64], rung: u8, out: &Path) -> Result<(), String> {
    let signs = signs_for(problem, x);
    let (loss, comparisons) = evaluate(problem, x, &signs, true);
    let dir = out.join(&problem.drum);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut named = format!("# rung {rung}, loss {loss}\n");
    for (i, setting) in SETTINGS.iter().enumerate() {
        named.push_str(&format!(
            "{}\t{}\n",
            setting.axis.name,
            setting.axis.at(x[i])
        ));
    }
    std::fs::write(dir.join("fit-named.tsv"), named).map_err(|e| e.to_string())?;
    println!("\n== {} — rung {rung}, loss {loss:.2}", problem.drum);
    for (i, setting) in SETTINGS.iter().enumerate().filter(|(_, s)| s.rung <= rung) {
        println!("  {:16} {:.4}", setting.axis.name, setting.axis.at(x[i]));
    }
    let v = problem.velocities(x);
    for ((t, c), sign) in problem.targets.iter().zip(&comparisons).zip(&signs) {
        let Some(c) = c else { continue };
        let audible = c.audible().count();
        println!(
            "  L{} at velocity {:.3}: {audible} audible (the fast loop's established count is the table's)",
            t.layer, v[t.slot]
        );
        if let Some(sound) = render_target(problem, x, t, *sign, t.seconds) {
            mxm_audio_file::write(
                dir.join(format!("synth-L{}.wav", t.layer)),
                &sound.samples,
                1,
                sound.rate,
                mxm_audio_file::Target::WavFloat32,
            )
            .map_err(|e| format!("{e:?}"))?;
        }
    }
    Ok(())
}

/// Where the animated filter's law is read, ms after the strike: close together through the contact,
/// then further apart as the ring settles.
const LAW_KNOTS_MS: [f64; 44] = [
    0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 15.0, 18.0, 22.0, 26.0, 30.0,
    35.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 115.0, 130.0, 145.0, 160.0, 180.0, 200.0,
    230.0, 260.0, 300.0, 350.0, 400.0, 470.0, 550.0, 650.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0,
];

/// A setting by name, in its own units, into `x`.
fn put(x: &mut [f64], name: &str, value: f64) {
    let i = index(name);
    x[i] = SETTINGS[i].axis.inverse(value);
}

/// The fewest squares of `residuals(u)` over `u` in the unit cube (the settings' own axes, so a
/// frequency moves in octaves and a level in decibels): Levenberg–Marquardt, forward differences,
/// each step clamped into the cube.
fn fewest_squares(
    residuals: &dyn Fn(&[f64]) -> Vec<f64>,
    start: &[f64],
    iterations: usize,
) -> Vec<f64> {
    use mxm_listening::numeric::{Matrix, least_squares};
    let cost = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();
    let mut u = start.to_vec();
    let mut r = residuals(&u);
    let mut now = cost(&r);
    let mut lambda: f64 = 1e-2;
    let n = u.len();
    for _ in 0..iterations {
        let m = r.len();
        let mut jac = Matrix::zeros(m, n);
        for c in 0..n {
            let mut v = u.clone();
            let h = if u[c] + 1e-3 <= 1.0 { 1e-3 } else { -1e-3 };
            v[c] += h;
            let rv = residuals(&v);
            for i in 0..m {
                jac.set(i, c, (rv[i] - r[i]) / h);
            }
        }
        // The damping scales with each column, floored at a thousandth of the largest: a setting the
        // law does not use yet (a ring's movement while it starts where it ends, a tail's time while
        // its share is 0) has an empty column and would leave the step undetermined.
        let norms: Vec<f64> = (0..n)
            .map(|c| (0..m).map(|i| jac.get(i, c).powi(2)).sum::<f64>().sqrt())
            .collect();
        let largest = norms.iter().copied().fold(0.0, f64::max).max(1e-12);
        let scale: Vec<f64> = norms.iter().map(|v| v.max(1e-3 * largest)).collect();
        let before = now;
        loop {
            let mut a = Matrix::zeros(m + n, n);
            let mut b = vec![0.0; m + n];
            for i in 0..m {
                for c in 0..n {
                    a.set(i, c, jac.get(i, c));
                }
                b[i] = -r[i];
            }
            for (c, &sc) in scale.iter().enumerate() {
                a.set(m + c, c, lambda.sqrt() * sc);
            }
            let Some(step) = least_squares(&a, &b) else {
                return u;
            };
            let v: Vec<f64> = u
                .iter()
                .zip(&step)
                .map(|(x, d)| (x + d).clamp(0.0, 1.0))
                .collect();
            let rv = residuals(&v);
            let next = cost(&rv);
            if next < now {
                u = v;
                r = rv;
                now = next;
                lambda = (lambda / 3.0).max(1e-9);
                break;
            }
            lambda *= 4.0;
            if lambda > 1e9 {
                return u;
            }
        }
        if before - now < 1e-7 * before {
            break;
        }
    }
    u
}

/// A line's law as the analysis fits it: its amplitude at the strike (the take's units), T60,
/// frequency (under a glide, the settled one), the phase of a sine at the strike, and an attack (a
/// line that builds up keeps the law its windows gave; it is not fitted).
#[derive(Clone, Copy, Debug)]
struct LineLaw {
    amp: f64,
    t60: f64,
    hz: f64,
    phase: f64,
    attack: f64,
}

/// Lines fitted jointly to the take's waveform in one band, by least squares (analysis by synthesis):
/// the band zero-phase (`bands::band`), so a line passes it unchanged; from 2 ms to 1 s after the
/// strike (from 8 ms, the lines left the strike to a contact that could not follow it: 51 established
/// differences on Virtuosity's hard hit against 34), each moment weighted by the band's own envelope, so the late ring counts as much as the
/// strike. The first line glides by `(k, τ)` when given, and the glide is fitted with it. Phases are
/// started from the given ones and from quarter turns of the two strongest; the best fit is kept.
/// Measured on Virtuosity's hard hit: the body as two lines fitted so left −21 to −25 dB of its band
/// from 10 to 400 ms, where one line from the listener's windows left +0.5 dB by 160–400 ms.
fn fit_lines(
    x: &[f64],
    rate: f64,
    onset: usize,
    (lo, hi): (f64, f64),
    lines: &mut [LineLaw],
    glide: &mut Option<(f64, f64)>,
) {
    use std::f64::consts::TAU;
    let Some(band) = mxm_listening::repr::bands::band(x, rate, lo, hi) else {
        return;
    };
    let step = ((rate / (8.0 * hi)).floor() as usize).clamp(1, 8);
    let from = onset + (0.002 * rate) as usize;
    let to = (onset + rate as usize).min(band.len());
    let points: Vec<usize> = (from..to).step_by(step).collect();
    let half = (0.005 * rate) as usize;
    let envelope: Vec<f64> = points
        .iter()
        .map(|&j| {
            let (a, b) = (j.saturating_sub(half), (j + half).min(band.len()));
            (band[a..b].iter().map(|v| v * v).sum::<f64>() / (b - a) as f64).sqrt()
        })
        .collect();
    let top = envelope.iter().copied().fold(0.0, f64::max).max(1e-12);
    let weights: Vec<f64> = envelope.iter().map(|e| 1.0 / (e + 1e-3 * top)).collect();
    let times: Vec<f64> = points.iter().map(|&j| (j - onset) as f64 / rate).collect();

    // The unit cube's axes: per line level (dB about its start), T60 (log), frequency (±3 %), phase
    // (three turns); then the glide's depth and time.
    let fitted: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].attack <= 0.0)
        .collect();
    let start = lines.to_vec();
    let with_glide = glide.is_some() && fitted.first() == Some(&0);
    let decode = |u: &[f64]| -> (Vec<LineLaw>, Option<(f64, f64)>) {
        let mut out = start.clone();
        for (slot, &i) in fitted.iter().enumerate() {
            let v = &u[4 * slot..4 * slot + 4];
            let s0 = start[i];
            out[i].amp = s0.amp * 10f64.powf((-40.0 + 60.0 * v[0]) / 20.0);
            out[i].t60 = 0.02 * (400.0f64).powf(v[1]);
            out[i].hz = s0.hz * (0.97 + 0.06 * v[2]);
            out[i].phase = -TAU + 3.0 * TAU * v[3];
        }
        let g = if with_glide {
            let v = &u[4 * fitted.len()..];
            Some((0.3 * v[0], 0.003 * (200.0f64).powf(v[1])))
        } else {
            *glide
        };
        (out, g)
    };
    let encode = |ls: &[LineLaw], g: Option<(f64, f64)>| -> Vec<f64> {
        let mut u = Vec::new();
        for &i in &fitted {
            let (l, s0) = (ls[i], start[i]);
            u.push(((20.0 * (l.amp / s0.amp).log10() + 40.0) / 60.0).clamp(0.0, 1.0));
            u.push(((l.t60 / 0.02).ln() / (400.0f64).ln()).clamp(0.0, 1.0));
            u.push(((l.hz / s0.hz - 0.97) / 0.06).clamp(0.0, 1.0));
            u.push(((l.phase.rem_euclid(TAU) + TAU) / (3.0 * TAU)).clamp(0.0, 1.0));
        }
        if with_glide {
            let (k, tau) = g.unwrap_or((0.05, 0.05));
            u.push((k / 0.3).clamp(0.0, 1.0));
            u.push(((tau / 0.003).ln() / (200.0f64).ln()).clamp(0.0, 1.0));
        }
        u
    };
    let residuals = |u: &[f64]| -> Vec<f64> {
        let (ls, g) = decode(u);
        times
            .iter()
            .zip(&points)
            .zip(&weights)
            .map(|((&t, &j), &w)| {
                let mut y = 0.0;
                for (i, l) in ls.iter().enumerate() {
                    let r = if l.attack > 0.0 {
                        (t / l.attack).min(1.0)
                    } else {
                        1.0
                    };
                    let after = (t - l.attack).max(0.0);
                    let travelled = match g {
                        Some((k, tau)) if i == 0 => l.hz * (t + k * tau * (1.0 - (-t / tau).exp())),
                        _ => l.hz * t,
                    };
                    y += l.amp
                        * r
                        * 10f64.powf(-3.0 * after / l.t60)
                        * (TAU * travelled + l.phase).sin();
                }
                (y - band[j]) * w
            })
            .collect()
    };
    let cost = |u: &[f64]| residuals(u).iter().map(|v| v * v).sum::<f64>();
    let base = encode(lines, *glide);
    let mut order: Vec<usize> = (0..fitted.len()).collect();
    order.sort_by(|&a, &b| lines[fitted[b]].amp.total_cmp(&lines[fitted[a]].amp));
    let mut best = (f64::INFINITY, base.clone());
    // Sixteen starts for a few lines; four for a crowd, whose phases start from their windows'.
    let starts = if fitted.len() > 6 { 4 } else { 16 };
    for q in 0..starts {
        let mut u = base.clone();
        for (turn, &slot) in [q % 4, q / 4].iter().zip(order.iter().take(2)) {
            u[4 * slot + 3] = (u[4 * slot + 3] + *turn as f64 / 12.0) % 1.0;
        }
        let v = fewest_squares(&residuals, &u, 80);
        let c = cost(&v);
        if c < best.0 {
            best = (c, v);
        }
        if fitted.len() < 2 && q >= 3 {
            break;
        }
    }
    let (ls, g) = decode(&best.1);
    lines.copy_from_slice(&ls);
    *glide = g;
}

/// Which line leads a reading: it carries the glide, and the others are kept against its level.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lead {
    /// The strongest line near the listener's rest pitch: a kick's body (`analyse`).
    NearRest,
    /// The strongest line, gliding only where it is the rest line (`build`): a snare has no body,
    /// its strongest line 17 dB over the rest line on Virtuosity's wires-off hard hit.
    Strongest,
}

/// A take's lines as laws, the lead first, and the lead's glide `(k, τ)` when it glides.
struct Lines {
    laws: Vec<LineLaw>,
    glide: Option<(f64, f64)>,
}

/// A take's lines read as laws (`analyse`, `build`), from the listener's modes linked window to
/// window (`resynth::tracks`): each line's level at the strike, its T60, its phase traced back to the
/// strike, an attack for a line that builds up; the lead gliding as the listener's glide readings
/// say; a short low line for the strike's push; then each group of lines whose bands overlap fitted
/// to the take's waveform together (`fit_lines`).
fn read_lines(
    c: &mxm_listening::parts::Context,
    reading: &mxm_listening::Report,
    lead: Lead,
) -> Result<Lines, String> {
    use mxm_listening::parts::pitch;
    use std::f64::consts::{FRAC_PI_2, TAU};
    let rate = c.rate;
    let windows = pitch::analyse(c);
    let tracks = mxm_listening::resynth::tracks(&windows);
    let rest = match (reading.find("pitch.rest", None).and_then(|r| r.value), lead) {
        (Some(rest), _) => rest,
        (None, Lead::NearRest) => return Err("the take has no rest pitch".into()),
        // No line is near a pitch that is not there.
        (None, Lead::Strongest) => f64::INFINITY,
    };
    let start_s = |w: usize| windows[w].window_ms.0 / 1000.0;

    // The glide, `f = f_rest·(1 + k·e^(−t/τ))`, fitted to the glide readings (cents over rest, each
    // a window's mean): for each τ on a grid, k by least squares, the best pair kept.
    let glide: Vec<((f64, f64), f64)> = [(0.0, 40.0), (20.0, 60.0), (50.0, 90.0), (80.0, 120.0)]
        .iter()
        .filter_map(|&(a, b)| {
            let cents = reading.find("pitch.glide", Some(a))?.value?;
            Some(((a / 1000.0, b / 1000.0), 2f64.powf(cents / 1200.0) - 1.0))
        })
        .collect();
    let (mut k, mut tau, mut best) = (0.0, 0.05, f64::INFINITY);
    for step in 0..=60 {
        let t = 0.003 * (300.0f64).powf(f64::from(step) / 60.0);
        let mean = |(a, b): (f64, f64)| t * ((-a / t).exp() - (-b / t).exp()) / (b - a);
        let (num, den) = glide.iter().fold((0.0, 0.0), |(n, d), &(w, r)| {
            (n + r * mean(w), d + mean(w).powi(2))
        });
        if den <= 0.0 {
            continue;
        }
        let kk = (num / den).max(0.0);
        let err: f64 = glide.iter().map(|&(w, r)| (r - kk * mean(w)).powi(2)).sum();
        if err < best {
            (k, tau, best) = (kk, t, err);
        }
    }

    // A track as a law: (hz, amplitude at the strike or at the end of its attack, T60, tail share,
    // tail T60, phase of a sine at the strike, attack s).
    let law = |track: &[(usize, mxm_listening::repr::modes::Mode)], glide: Option<(f64, f64)>| {
        let (w1, m1) = track[0];
        let t1 = start_s(w1);
        let traced = m1.amplitude * (m1.decay * t1).exp();
        let (amplitude, attack) = if w1 == 0 || 20.0 * (traced / m1.amplitude).log10() <= 12.0 {
            (traced, 0.0)
        } else {
            (m1.amplitude, t1)
        };
        let t60 = m1.t60();
        let (mut tail, mut tail_s) = (0.0, 1.0);
        if let Some(&(wl, ml)) = track.last().filter(|_| track.len() > 1) {
            if ml.decay < 0.7 * m1.decay && ml.decay > 0.0 {
                // The share that meets the last window's level: A_l = A0((1−a)e^(−d1 t) + a e^(−d2 t)).
                let t = start_s(wl) - attack;
                let (e1, e2) = ((-m1.decay * t).exp(), (-ml.decay * t).exp());
                if e2 > e1 {
                    tail = ((ml.amplitude / amplitude - e1) / (e2 - e1)).clamp(0.0, 1.0);
                    tail_s = ml.t60();
                }
            }
        }
        // The frequency and the phase at the strike from every window's phase: `Φ(t) = a + 2π·f·g(t)`,
        // with `g(t) = t`, or `t + kτ(1 − e^(−t/τ))` under the glide (then `f` is the settled pitch).
        // Each window's phase is unwrapped against the one the previous window's frequency predicts,
        // then `a` and `f` by least squares: a line's frequency from its first window alone was a few
        // tenths of a hertz off and a turn out of phase by 0.4 s (measured on Virtuosity's hard hit).
        let g = |t: f64| match glide {
            Some((kk, tt)) => t + kk * tt * (1.0 - (-t / tt).exp()),
            None => t,
        };
        let mut points: Vec<(f64, f64)> = Vec::with_capacity(track.len());
        for (i, &(w, m)) in track.iter().enumerate() {
            let t = start_s(w);
            let phase = if i == 0 {
                m.phase
            } else {
                let (tp, up) = points[i - 1];
                let (_, mp) = track[i - 1];
                let f = match glide {
                    Some(_) => rest,
                    None => 0.5 * (mp.hz + m.hz),
                };
                let predicted = up + TAU * f * (g(t) - g(tp));
                m.phase + TAU * ((predicted - m.phase) / TAU).round()
            };
            points.push((t, phase));
        }
        let (hz, at_strike) = if points.len() > 1 {
            let n = points.len() as f64;
            let (sx, sy) = points
                .iter()
                .fold((0.0, 0.0), |(a, b), &(t, u)| (a + TAU * g(t), b + u));
            let (mx, my) = (sx / n, sy / n);
            let (num, den) = points.iter().fold((0.0, 0.0), |(a, b), &(t, u)| {
                let x = TAU * g(t) - mx;
                (a + x * (u - my), b + x * x)
            });
            let f = num / den;
            (f, my - f * mx)
        } else {
            let f = match glide {
                Some(_) => rest,
                None => m1.hz,
            };
            (f, m1.phase - TAU * f * g(t1))
        };
        // cos(… + φ) is sin(… + φ + π/2).
        let phase = (at_strike + FRAC_PI_2).rem_euclid(TAU);
        (hz, amplitude, t60, tail, tail_s, phase, attack)
    };

    // The body: the strongest track that starts near the rest pitch (within the glide's reach).
    let near_rest =
        |t: &Vec<(usize, mxm_listening::repr::modes::Mode)>| (t[0].1.hz / rest - 1.0).abs() < 0.08;
    let body_track = tracks
        .iter()
        .filter(|t| lead == Lead::Strongest || near_rest(t))
        .max_by(|a, b| law(a, None).1.total_cmp(&law(b, None).1))
        .ok_or("no line near the rest pitch")?;
    // Every track, window by window: what each line's law is read from.
    for t in &tracks {
        let cells: Vec<String> = t
            .iter()
            .map(|(w, m)| {
                format!(
                    "{}ms {:.2}Hz {:.1}dB T60 {:.2}s",
                    windows[*w].window_ms.0,
                    m.hz,
                    20.0 * (m.amplitude / c.peak).log10(),
                    m.t60()
                )
            })
            .collect();
        println!("  track: {}", cells.join(" | "));
    }
    // Every line from its windows, the body first; then each group of lines whose bands overlap
    // (15 % below to 18 % above a line, the body's reaching up its glide) fitted to the take.
    let as_law = |l: (f64, f64, f64, f64, f64, f64, f64)| LineLaw {
        amp: l.1,
        t60: l.2,
        hz: l.0,
        phase: l.5,
        attack: l.6,
    };
    // The lead glides only where it is the rest line, whose glide the listener read.
    let glides = lead == Lead::NearRest || near_rest(body_track);
    let k = if glides { k } else { 0.0 };
    let first = law(body_track, glides.then_some((k, tau)));
    let mut laws: Vec<LineLaw> = vec![as_law(first)];
    for t in &tracks {
        if std::ptr::eq(t, body_track) {
            continue;
        }
        let l = as_law(law(t, None));
        if 20.0 * (l.amp / first.1).log10() > OFF_DB + 1.0 {
            laws.push(l);
        }
    }
    // The strike's thump, the beater's push: a short low line fitted to the waveform with the rest
    // (Virtuosity's hard hit: 25–50 Hz 8 dB short in its first 20 ms without it).
    laws.push(LineLaw {
        amp: first.1 * 0.05,
        t60: 0.04,
        hz: 40.0,
        phase: 0.0,
        attack: 0.0,
    });
    let mut glide = glides.then_some((k, tau));
    let reach = |i: usize, l: &LineLaw| {
        let up = if i == 0 { 1.18 * (1.0 + k) } else { 1.18 };
        (0.85 * l.hz, up * l.hz)
    };
    let mut order: Vec<usize> = (0..laws.len()).collect();
    order.sort_by(|&a, &b| reach(a, &laws[a]).0.total_cmp(&reach(b, &laws[b]).0));
    let mut groups: Vec<(f64, f64, Vec<usize>)> = Vec::new();
    for &i in &order {
        let (lo, hi) = reach(i, &laws[i]);
        match groups.last_mut() {
            Some(g) if lo < g.1 => {
                g.1 = g.1.max(hi);
                g.2.push(i);
            }
            _ => groups.push((lo, hi, vec![i])),
        }
    }
    // Lines whose bands overlap are fitted together (on Virtuosity's hard hit they chain into one
    // group, 62–1298 Hz). Fitted instead in narrow groups against the take with the others taken out
    // (backfitting), the weak lines fitted worse — 271 Hz went to −64 dB — and its energy came back
    // as noise: 46 established differences against 35.
    for (lo, hi, members) in &groups {
        // The body leads its group, so the glide is its.
        let mut members = members.clone();
        members.sort_by_key(|&i| usize::from(i != 0));
        let mut group: Vec<LineLaw> = members.iter().map(|&i| laws[i]).collect();
        let mut g = if members[0] == 0 { glide } else { None };
        fit_lines(&c.x, rate, c.onset, (*lo, *hi), &mut group, &mut g);
        for (&i, l) in members.iter().zip(&group) {
            laws[i] = *l;
        }
        if members[0] == 0 {
            glide = g;
        }
        println!(
            "  group {lo:.0}-{hi:.0} Hz: {}",
            group
                .iter()
                .map(|l| format!("{:.2} Hz", l.hz))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    Ok(Lines { laws, glide })
}

/// Where the animated filter's law starts (`fit_bank`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum FirstTry {
    /// What the Virtuosity kick's remainder held (`analyse`).
    Kick,
    /// The remainder's own spectrum and peaks, with a fixed course (`peaks_first_try`, `build`).
    Peaks,
    /// The same, with the course measured: the rise, the fall and the tilt read from the
    /// remainder's own peak and spectral movement (`peaks_first_try`, `build`).
    Course,
}

/// A sound read in the animated filter's own bands at the law's knots (`LAW_KNOTS_MS`) from its
/// strike: each band's level in dB, `offset` below the sound's units; the bands' centres; the knots'
/// times.
fn law_readings(x: &[f64], rate: f64, offset: f64) -> (Vec<Vec<f64>>, Vec<f64>, Vec<f64>) {
    use mxm_model_drums_dsp::synth_kick::{bank_bands, bank_levels};
    let knots: Vec<usize> = LAW_KNOTS_MS
        .iter()
        .map(|ms| (ms / 1000.0 * rate) as usize)
        .filter(|&i| i < x.len())
        .collect();
    let measured: Vec<Vec<f64>> = bank_levels(x, rate, &knots)
        .into_iter()
        .map(|b| b.into_iter().map(|db| db - offset).collect())
        .collect();
    let centres: Vec<f64> = bank_bands(rate)
        .iter()
        .map(|(lo, hi)| (lo * hi).sqrt())
        .collect();
    let times: Vec<f64> = knots.iter().map(|&i| i as f64 / rate).collect();
    (measured, centres, times)
}

/// The animated filter's law fitted to what the lines or tables leave (`analyse`, `build`), in its
/// own bands from the strike on: the ring's law from 8 ms, then the contact and the ring together
/// over every reading. `offset` is the level, dB in the take's units, the patch's level 1 stands for.
fn fit_bank(x: &mut [f64], remainder: &[f64], rate: f64, offset: f64, first_try: FirstTry) {
    let (measured, centres, times) = law_readings(remainder, rate, offset);
    let top = measured
        .iter()
        .flatten()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);

    match first_try {
        FirstTry::Kick => {
            // The law's first try: what the Virtuosity kick's remainder held (a broad band darkening, a ring
            // near 570 Hz sinking, one near 350 Hz sinking, early resonances near 190 Hz and 1 kHz).
            for (name, value) in [
                ("broad_db", top - 10.0),
                ("broad_slope", -3.0),
                ("broad_curve", -2.0),
                ("broad_rise_ms", 0.5),
                ("broad_s", 0.4),
                ("broad_tail", 0.02),
                ("broad_tail_s", 1.5),
                ("broad_tilt", -4.0),
                ("broad_tilt_ms", 40.0),
                ("r1_db", top - 6.0),
                ("r1_from_hz", 574.0),
                ("r1_to_hz", 418.0),
                ("r1_move_s", 1.0),
                ("r1_q", 30.0),
                ("r1_rise_ms", 10.0),
                ("r1_s", 0.1),
                ("r1_tail", 0.3),
                ("r1_tail_s", 1.3),
                ("r2_db", top - 30.0),
                ("r2_from_hz", 345.0),
                ("r2_to_hz", 161.0),
                ("r2_move_s", 3.0),
                ("r2_q", 4.0),
                ("r2_rise_ms", 1.0),
                ("r2_s", 0.05),
                ("r2_tail", 0.2),
                ("r2_tail_s", 3.0),
                ("r3_db", top - 12.0),
                ("r3_from_hz", 190.0),
                ("r3_to_hz", 190.0),
                ("r3_q", 6.0),
                ("r3_s", 0.15),
                ("r4_db", top - 20.0),
                ("r4_from_hz", 1030.0),
                ("r4_to_hz", 1030.0),
                ("r4_q", 10.0),
                ("r4_s", 0.3),
                ("r4_tail", 0.1),
                ("r4_tail_s", 0.5),
            ] {
                put(x, name, value);
            }
        }
        FirstTry::Peaks | FirstTry::Course => {
            let course = first_try == FirstTry::Course;
            for (name, value) in twf_build::peaks_first_try(&measured, &centres, &times, course) {
                put(x, &name, value);
            }
        }
    }
    // A snare's wires, when the first try found them, are fitted after the rest of the law, to what
    // it leaves, the rest held, and are not moved by the contact's fit: fitted together, the broad
    // band was reshaped around them (Virtuosity's wired snare: 11 dB louder and darkening within
    // 67 ms, its 1 kHz octave 4–9 dB short from 30 ms on), and the build read 65, 71, 59 established
    // against 62, 67, 57 without wires. Only their level and spectrum: their course is the first
    // try's, read from the high band's dip and rise (with it free they came back at 5 ms, brightening
    // 14 dB an octave within 8 ms — the strike's spectrum mended, not a buzz). Off, the law fit is
    // the one it was.
    let wires_db = index("wires_db");
    let wires_first = x[wires_db];
    let wires_on = wires_first > SETTINGS[wires_db].axis.inverse(-150.0);
    x[wires_db] = SETTINGS[wires_db].axis.inverse(SETTINGS[wires_db].start);
    let law_index: Vec<usize> = BANK_LAW.iter().map(|n| index(n)).collect();
    // The ring from 8 ms on; the strike is the contact's.
    let weights: Vec<Vec<f64>> = measured
        .iter()
        .map(|b| {
            b.iter()
                .zip(&times)
                .map(|(&y, &t)| {
                    if t < 0.008 {
                        0.0
                    } else if y > top - 70.0 {
                        1.0
                    } else {
                        0.05
                    }
                })
                .collect()
        })
        .collect();
    // The settings `set` of the law fitted by least squares, every other held; the weighted residuals
    // before and after.
    let fit_law = |x: &mut [f64], set: &[usize]| -> (Vec<f64>, Vec<f64>) {
        let held = x.to_vec();
        let residuals = |u: &[f64]| -> Vec<f64> {
            let mut y = held.clone();
            for (&i, &v) in set.iter().zip(u) {
                y[i] = v;
            }
            let bank = bank_of(&|n| {
                let i = index(n);
                SETTINGS[i].axis.at(y[i])
            });
            let mut r = Vec::with_capacity(centres.len() * times.len());
            for (b, &centre) in centres.iter().enumerate() {
                for (j, &t) in times.iter().enumerate() {
                    r.push((bank.level_db(centre, t) - measured[b][j]) * weights[b][j]);
                }
            }
            r
        };
        let first: Vec<f64> = set.iter().map(|&i| held[i]).collect();
        let before = residuals(&first);
        let u = fewest_squares(&residuals, &first, 300);
        let after = residuals(&u);
        for (&i, &v) in set.iter().zip(&u) {
            x[i] = v;
        }
        (before, after)
    };
    let (before, after) = fit_law(x, &law_index);
    let rms = |r: &[f64]| (r.iter().map(|v| v * v).sum::<f64>() / r.len() as f64).sqrt();
    if wires_on {
        x[wires_db] = wires_first;
        let wires_index: Vec<usize> = ["wires_db", "wires_slope", "wires_curve", "wires_tilt"]
            .iter()
            .map(|n| index(n))
            .collect();
        let (from, to) = fit_law(x, &wires_index);
        println!(
            "the wires on what the law leaves: weighted rms {:.2} dB from {:.2} dB",
            rms(&to),
            rms(&from)
        );
    }
    // The contact's first try: in each band, what the lines and the ring's law leave over the first
    // 3 ms, falling in 5 ms. Then the ring and the contact together over every reading: fitted
    // apart, the ring's law, read from 8 ms, was at its brightest at the strike, which it had not
    // seen (1.6–3.2 kHz 4 dB loud on Virtuosity's hard hit), and the contact could not take it back.
    let ring = bank_of(&|n| {
        let i = index(n);
        SETTINGS[i].axis.at(x[i])
    });
    put(x, "contact_rise_ms", 1.0);
    let mut contact_names: Vec<String> = vec!["contact_rise_ms".to_string()];
    for (b, &centre) in centres.iter().enumerate() {
        let k = ((centre / 20.0).log2() * 3.0).floor() as usize;
        // The contact is the knock and the tick; the thump below is a line.
        if k >= 32 || centre < 150.0 {
            continue;
        }
        let early: Vec<f64> = times
            .iter()
            .enumerate()
            .filter(|&(_, &t)| (0.0005..=0.003).contains(&t))
            .map(|(j, &t)| {
                10f64.powf(measured[b][j] / 10.0) - 10f64.powf(ring.level_db(centre, t) / 10.0)
            })
            .collect();
        let left = early.iter().sum::<f64>() / early.len().max(1) as f64;
        let level = if left > 0.0 {
            10.0 * left.log10()
        } else {
            top - 60.0
        };
        put(x, &format!("c{k}_db"), level.max(top - 60.0));
        put(x, &format!("c{k}_ms"), 5.0);
        contact_names.push(format!("c{k}_db"));
        contact_names.push(format!("c{k}_ms"));
    }
    // From the remainder's own peaks (`build`), the law's times hold while the contact comes in:
    // free, a ring took the stick's strike as a +50 dB burst of 3 ms (Virtuosity's wires-off snare).
    let held = |i: &usize| {
        let name = SETTINGS[*i].axis.name;
        first_try != FirstTry::Kick
            && (name.ends_with("_ms") || name.ends_with("_s") || name.ends_with("_tail"))
    };
    let joint_index: Vec<usize> = law_index
        .iter()
        .copied()
        .filter(|i| !held(i))
        .chain(contact_names.iter().map(|n| index(n)))
        .collect();
    // A reading counts as far as its window holds two periods of its band: the first readings, a
    // quarter of a millisecond, cannot read a 40 Hz band (fitted as if they could, the contact went
    // to +40 dB ticks of 0.4 ms).
    let spans: Vec<f64> = (0..times.len())
        .map(|j| {
            let a = if j == 0 {
                times[0]
            } else {
                0.5 * (times[j - 1] + times[j])
            };
            let b = if j + 1 == times.len() {
                times[j] + 0.001
            } else {
                0.5 * (times[j] + times[j + 1])
            };
            b - a
        })
        .collect();
    let all_weights: Vec<Vec<f64>> = measured
        .iter()
        .zip(&centres)
        .map(|(b, &centre)| {
            b.iter()
                .zip(&spans)
                .map(|(&y, &span)| {
                    let seen = (span * centre / 2.0).min(1.0);
                    seen * if y > top - 70.0 { 1.0 } else { 0.05 }
                })
                .collect()
        })
        .collect();
    let joint = |u: &[f64]| -> Vec<f64> {
        let mut y = x.to_vec();
        for (&i, &v) in joint_index.iter().zip(u) {
            y[i] = v;
        }
        let bank = bank_of(&|n| {
            let i = index(n);
            SETTINGS[i].axis.at(y[i])
        });
        let mut r = Vec::with_capacity(centres.len() * times.len());
        for (b, &centre) in centres.iter().enumerate() {
            for (j, &t) in times.iter().enumerate() {
                r.push((bank.level_db(centre, t) - measured[b][j]) * all_weights[b][j]);
            }
        }
        r
    };
    let first_joint: Vec<f64> = joint_index.iter().map(|&i| x[i]).collect();
    let joint_before = joint(&first_joint);
    let uj = fewest_squares(&joint, &first_joint, 300);
    let joint_after = joint(&uj);
    for (&i, &v) in joint_index.iter().zip(&uj) {
        x[i] = v;
    }
    let contact_rms = [rms(&joint_after), rms(&joint_before)];
    for (b, &centre) in centres.iter().enumerate() {
        let k = ((centre / 20.0).log2() * 3.0).floor() as usize;
        if k < 32 && b % 3 == 0 {
            println!(
                "  contact {centre:7.0} Hz: {:6.1} dB, T60 {:5.1} ms",
                SETTINGS[index(&format!("c{k}_db"))]
                    .axis
                    .at(x[index(&format!("c{k}_db"))]),
                SETTINGS[index(&format!("c{k}_ms"))]
                    .axis
                    .at(x[index(&format!("c{k}_ms"))])
            );
        }
    }
    put(x, "bank_db", 0.0);
    println!(
        "the animated filter's ring law (from 8 ms): weighted rms {:.2} dB from the first try's {:.2} dB",
        rms(&after),
        rms(&before)
    );
    println!(
        "ring and contact together, every reading: weighted rms {:.2} dB from {:.2} dB",
        contact_rms[0], contact_rms[1]
    );
    for name in BANK_LAW.iter().chain(WIRES_LAW.iter().filter(|_| wires_on)) {
        let i = index(name);
        println!("  {name:14} {:.4}", SETTINGS[i].axis.at(x[i]));
    }
}

/// The owner's engine read from one take (`analyse`): its lines as laws, from the listener's modes
/// linked window to window (`resynth::tracks`) — each line's level at the strike, one or two stages,
/// its phase traced back to the strike, an attack for a line that builds up; the body the rest line,
/// gliding as the listener's glide readings say; then what the lines leave, read in the animated
/// filter's own bands from the strike on, and the filter's law fitted to it. Writes the patch.
fn analyse(
    sound: &Sound,
    reading: &mxm_listening::Report,
    out: &Path,
    drum: &str,
) -> Result<(), String> {
    use mxm_listening::parts::Context;
    use std::f64::consts::TAU;

    let c = Context::new(&sound.samples, sound.rate).ok_or("the take cannot be read")?;
    let rate = c.rate;
    let Lines { laws, glide } = read_lines(&c, reading, Lead::NearRest)?;
    let (k, tau) = glide.unwrap_or((0.0, 0.05));
    let scale = 1.0 / laws[0].amp;
    let rest = laws[0].hz;
    let body = (
        laws[0].hz,
        laws[0].amp,
        laws[0].t60,
        0.0,
        1.0,
        laws[0].phase,
        0.0,
    );
    let mut fitted: Vec<(f64, f64, f64, f64, f64, f64, f64)> = laws[1..]
        .iter()
        .map(|l| {
            (
                l.hz,
                l.amp,
                l.t60,
                0.0,
                1.0,
                l.phase.rem_euclid(TAU),
                l.attack,
            )
        })
        .filter(|l| 20.0 * (l.1 * scale).log10() > OFF_DB + 1.0)
        .collect();
    fitted.sort_by(|a, b| b.1.total_cmp(&a.1));
    fitted.truncate(PARTIALS);

    let problem = SynthProblem {
        drum: drum.to_string(),
        targets: Vec::new(),
    };
    let mut x = problem.start();
    for (name, value) in [
        ("body_hz", rest),
        ("drop", k),
        ("drop_ms", tau * 1000.0),
        ("shape", 0.0),
        ("phase", body.5.rem_euclid(TAU)),
        // The lines rise over 1 ms at the strike: switched on at full level at their phases they
        // stepped (a click; 53 established differences on Virtuosity's hard hit, 44 with 1 ms).
        ("attack_ms", 1.0),
        ("decay_s", body.2),
        ("tail", body.3),
        ("tail_s", body.4),
        ("body_drive", 0.0),
        ("click_db", OFF_DB),
        ("second_db", OFF_DB),
        ("noise_db", OFF_DB),
        ("noise2_db", OFF_DB),
        ("low_cut_hz", 0.0),
        ("partial_drop", 0.0),
        ("partial_attack_ms", 1.0),
        ("vel.partials", 0.0),
        ("v_hard", 1.0),
        ("bank_db", OFF_DB),
    ] {
        put(&mut x, name, value);
    }
    let lines = fitted;
    for p in 1..=PARTIALS {
        put(&mut x, &format!("p{p}_db"), OFF_DB);
    }
    println!(
        "{}: rest {rest:.2} Hz, glide k {k:.4} over {:.1} ms; body at the strike {:.4}, T60 {:.2} s, tail {:.3} at {:.2} s",
        sound.name,
        tau * 1000.0,
        body.1,
        body.2,
        body.3,
        body.4
    );
    for (p, l) in lines.iter().enumerate() {
        let p = p + 1;
        let db = 20.0 * (l.1 * scale).log10();
        put(&mut x, &format!("p{p}_db"), db.min(0.0));
        put(&mut x, &format!("p{p}_ratio"), l.0 / rest);
        put(&mut x, &format!("p{p}_s"), l.2);
        put(&mut x, &format!("p{p}_tail"), l.3);
        put(&mut x, &format!("p{p}_tail_s"), l.4);
        put(&mut x, &format!("p{p}_phase"), l.5);
        put(&mut x, &format!("p{p}_attack_ms"), l.6 * 1000.0);
        println!(
            "  line {p:2}: {:7.1} Hz {db:6.1} dB, T60 {:.2} s, tail {:.3} at {:.2} s, attack {:.0} ms",
            l.0,
            l.2,
            l.3,
            l.4,
            l.6 * 1000.0
        );
    }

    // What the lines leave, from the strike on, in the take's units.
    let n = c.x.len() - c.onset;
    let mut kick = SynthKick::new(problem.spec(&x), rate);
    kick.strike(1.0);
    let mut rendered = vec![0.0f32; n];
    kick.render(&mut rendered);
    let remainder: Vec<f64> = (0..n)
        .map(|i| c.x[c.onset + i] - f64::from(rendered[i]) * body.1)
        .collect();
    // The lines and what they leave, file-aligned and in the take's units, for reading beside it.
    let dir = out.join(drum);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let aligned = |part: &dyn Fn(usize) -> f64| -> Vec<f32> {
        (0..c.x.len())
            .map(|j| {
                if j < c.onset {
                    0.0
                } else {
                    part(j - c.onset) as f32
                }
            })
            .collect()
    };
    for (name, samples) in [
        ("lines.wav", aligned(&|i| f64::from(rendered[i]) * body.1)),
        ("remainder.wav", aligned(&|i| remainder[i])),
    ] {
        mxm_audio_file::write(
            dir.join(name),
            &samples,
            1,
            sound.rate,
            mxm_audio_file::Target::WavFloat32,
        )
        .map_err(|e| format!("{e:?}"))?;
    }
    fit_bank(
        &mut x,
        &remainder,
        rate,
        20.0 * body.1.log10(),
        FirstTry::Kick,
    );

    let dir = out.join(drum);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut named = format!("# the engine read from {} (analyse)\n", sound.name);
    for (i, setting) in SETTINGS.iter().enumerate() {
        named.push_str(&format!(
            "{}\t{}\n",
            setting.axis.name,
            setting.axis.at(x[i])
        ));
    }
    std::fs::write(dir.join("fit-named.tsv"), named).map_err(|e| e.to_string())?;
    println!("-> {}", dir.join("fit-named.tsv").display());
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let manifest = args
        .first()
        .ok_or("usage: model_drums_kick_synth_fit <manifest.tsv> fit|render|page …")?;
    let mode = args.get(1).map_or("fit", String::as_str);
    let mut drum: Option<String> = None;
    let (mut gens, mut pop, mut seed) = (30usize, 48usize, 1u64);
    let mut rung = 1u8;
    let mut out = PathBuf::from("target/rendered/mxm-model-drums/kick-synth");
    let mut from_fit: Option<PathBuf> = None;
    let mut site = PathBuf::from("target/kick-synth-ab");
    let mut layer: Option<u32> = None;
    let mut take = 1usize;
    let mut tries: Vec<Vec<(String, f64)>> = Vec::new();
    let mut sets: Vec<(String, f64)> = Vec::new();
    let mut velocity_override: Option<f64> = None;
    let mut extra_frozen: Vec<String> = Vec::new();
    let mut params: Option<Vec<String>> = None;
    let mut section: Option<String> = None;
    let mut measured = false;
    let mut first_step = 0.05f64;
    let mut focus = false;
    let mut passes = 2usize;
    let mut i = 2;
    while i < args.len() {
        let v = args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--drum" => drum = Some(v),
            "--gens" => gens = v.parse().map_err(|_| "--gens")?,
            "--pop" => pop = v.parse().map_err(|_| "--pop")?,
            "--seed" => seed = v.parse().map_err(|_| "--seed")?,
            "--rung" => rung = v.parse().map_err(|_| "--rung")?,
            "--params" => params = Some(v.split(',').map(|n| n.trim().to_string()).collect()),
            "--section" => section = Some(v),
            "--start" => measured = v == "measured",
            "--step" => first_step = v.parse().map_err(|_| "--step")?,
            "--focus" => focus = v == "yes",
            "--passes" => passes = v.parse().map_err(|_| "--passes")?,
            "--parts" => {
                let _ = twf_build::STEM_PARTS.set(v != "no");
            }
            "--solve" => {
                let _ = twf_build::SOLVE.set(v == "yes");
            }
            "--lines" => {
                let _ = twf_build::LINES.set(PathBuf::from(v));
            }
            "--remainder" => {
                let _ = twf_build::FROM_TABLES.set(v == "tables");
            }
            "--course" => {
                let _ = twf_build::MEASURED_COURSE.set(v == "measured");
            }
            "--flips" => {
                let _ = FLIPS_AS_ONE.set(v != "cents");
            }
            "--figures" => {
                let _ = FIGURES.set(v.parse().map_err(|_| "--figures")?);
            }
            "--fresh-noise" => {
                let _ = FRESH_NOISE.set(v == "yes");
            }
            "--metal" => {
                let _ = METAL_ROUTE.set(v == "yes");
            }
            "--model" => {
                let _ = MODEL.set(v);
            }
            "--ahead" => {
                let _ = twf_build::AHEAD.set(v.parse().map_err(|_| "--ahead")?);
            }
            "--out" => out = PathBuf::from(v),
            "--from-fit" | "--from" => from_fit = Some(PathBuf::from(v)),
            "--site" => site = PathBuf::from(v),
            "--layer" => layer = Some(v.parse().map_err(|_| "--layer")?),
            "--take" => take = v.parse().map_err(|_| "--take")?,
            "--velocity" => velocity_override = Some(v.parse().map_err(|_| "--velocity")?),
            "--noise-seed" => {
                let _ = SEED.set(v.parse().map_err(|_| "--noise-seed")?);
            }
            // Held besides the later rungs' settings.
            "--freeze" => extra_frozen.extend(v.split(',').map(|n| n.trim().to_string())),
            "--try" => {
                let mut one = Vec::new();
                for pair in v.split(',').filter(|p| !p.trim().is_empty()) {
                    let (k, val) = pair.split_once('=').ok_or("--try name=value,…")?;
                    one.push((
                        k.trim().to_string(),
                        val.trim().parse::<f64>().map_err(|_| "--try value")?,
                    ));
                }
                tries.push(one);
            }
            "--set" => {
                let (k, val) = v.split_once('=').ok_or("--set name=value")?;
                sets.push((
                    k.to_string(),
                    val.parse::<f64>().map_err(|_| "--set value")?,
                ));
            }
            other => {
                if !shared_option(other, &v)? {
                    return Err(format!("unknown option {other}"));
                }
            }
        }
        i += 2;
    }
    // A section's settings; with `--focus yes`, judged only on the part of the sound it makes. By
    // default the whole sound judges them: focused, a second oscillator tuned against 20–300 Hz
    // bettered its focus and worsened every layer (19, 27, 25 against 14, 25, 24), because the
    // listener hears the sum and reads it against its own peak and loudness.
    if let Some(name) = &section {
        let sec = SECTIONS
            .iter()
            .find(|s| s.name == name.as_str())
            .ok_or_else(|| format!("no section {name}"))?;
        params.get_or_insert_with(|| sec.settings.iter().map(|n| n.to_string()).collect());
        if focus {
            let _ = BANDS.set(sec.bands);
            if let Some(w) = sec.window {
                let _ = WINDOW.set(w);
            }
        }
    }
    // A flip of one mode reading to another counts as one difference (`kick_fit::FLIPS_AS_ONE`).
    let _ = FLIPS_AS_ONE.set(true);
    // A rung searches its own and every earlier rung's settings; the later ones stay off.
    let mut frozen: Vec<String> = SETTINGS
        .iter()
        .filter(|s| s.rung > rung)
        .map(|s| s.axis.name.to_string())
        .collect();
    frozen.extend(extra_frozen);
    let _ = FROZEN.set(frozen);

    let drum = drum.ok_or("--drum is needed")?;
    if mode == "shipped" {
        // The Ringing kick's reference as a patch, checked against the function it came from.
        let x = twf_build::x_of(&mxm_model_drums_dsp::ringing_kick::reference());
        let problem = SynthProblem {
            drum: drum.clone(),
            targets: Vec::new(),
        };
        check_reference(&problem, &x);
        let path = twf_build::write_named(
            &out.join(&drum),
            "the Ringing kick's reference (shipped)",
            &x,
        )?;
        println!("-> {}", path.display());
        return Ok(());
    }
    if mode == "export" || mode == "export-spec" || mode == "reference" {
        let problem = SynthProblem {
            drum: drum.clone(),
            targets: Vec::new(),
        };
        let start = problem.start();
        let dir = from_fit.as_ref().ok_or("export needs --from-fit")?;
        let x = saved(dir, &drum, &start).ok_or("no fit-named.tsv there")?;
        if mode == "export" {
            print!("{}", export(&problem, &x)?);
        } else if mode == "export-spec" {
            let what = MODEL.get().map_or(drum.as_str(), String::as_str);
            print!("{}", export_spec(&problem, &x, what)?);
        } else {
            check_reference(&problem, &x);
        }
        return Ok(());
    }
    let hits = read_manifest(Path::new(manifest))?;
    let mine: Vec<&Hit> = hits.iter().filter(|h| h.drum == drum).collect();
    let perspective = mine.first().ok_or("no hits for that drum")?.perspective;

    if mode == "analyse" {
        // The owner's engine read from one take of a layer (1-based `--take`).
        let layer = layer.ok_or("analyse needs --layer")?;
        let lt = layer_takes(&hits, &drum, layer)?;
        let i = take
            .checked_sub(1)
            .filter(|&i| i < lt.sounds.len())
            .ok_or("no such --take")?;
        return analyse(&lt.sounds[i], &lt.takes[i], &out, &drum);
    }
    if mode == "render" {
        let layer = layer.ok_or("render needs --layer")?;
        let lt = layer_takes(&hits, &drum, layer)?;
        let problem = SynthProblem {
            drum: drum.clone(),
            targets: Vec::new(),
        };
        let mut base = problem.start();
        if let Some(dir) = &from_fit {
            if let Some(x) = saved(dir, &drum, &base) {
                base = x;
            }
        }
        for (k, val) in &sets {
            let i = problem
                .index_of(k)
                .ok_or_else(|| format!("nothing is named {k}"))?;
            base[i] = SETTINGS[i].axis.inverse(*val);
        }
        return fast_loop(
            &problem,
            &lt,
            &hits,
            &drum,
            layer,
            &base,
            &tries,
            velocity_override,
            &out,
        );
    }

    let mut targets = Vec::new();
    if mode == "solve" {
        let _ = UNREAD.set(true);
    }
    session_targets(&mine, perspective, 0, &mut targets)?;
    // A sound recorded at one strength (a pedal's click, a brush's flutter, a choke) or two: its
    // loudest layer is the hardest, which `session_targets` leaves out where it repeats the one
    // before. Without softer readings the voice plays the hardest at every velocity, the velocity
    // its level (`Model::struck_at`): what a relabelled manifest of the take 8 and 16 dB down and its
    // readings copied made of Big Red's eleven such sounds (2026-10-22), read from the take itself.
    if !targets.iter().any(|t| t.slot == 2) {
        if let Some(loudest) = targets.iter_mut().max_by_key(|t| t.layer) {
            loudest.slot = 2;
        }
    }
    let problem = SynthProblem {
        drum: drum.clone(),
        targets,
    };
    let mut start = if measured {
        problem.measured_start()
    } else {
        problem.start()
    };
    if let Some(dir) = &from_fit {
        if let Some(x) = saved(dir, &drum, &start) {
            start = x;
        }
    }
    for (k, val) in &sets {
        let i = problem
            .index_of(k)
            .ok_or_else(|| format!("nothing is named {k}"))?;
        start[i] = SETTINGS[i].axis.inverse(*val);
    }
    if MAP_VELOCITY.get().copied().unwrap_or(false) {
        problem.map_velocities_with(&mut start, true, 20);
    }
    match mode {
        "build" if METAL_ROUTE.get().copied().unwrap_or(false) => {
            twf_build::build_metal(&problem, &out, passes, first_step)?;
            if !twf_build::SOLVE.get().copied().unwrap_or(false) {
                return Ok(());
            }
            // The build as read kept in `built/`, its levels solved in its place.
            let dir = out.join(&drum);
            let kept = out.join("built").join(&drum);
            std::fs::create_dir_all(&kept).map_err(|e| e.to_string())?;
            for f in ["fit-named.tsv", "metal.tsv", "lines.tsv"] {
                if dir.join(f).exists() {
                    std::fs::copy(dir.join(f), kept.join(f)).map_err(|e| e.to_string())?;
                }
            }
            let x = saved(&out, &drum, &start).ok_or("the build wrote no patch")?;
            twf_build::solve_patch(&problem, &mine, &x, &dir)
        }
        "solve" => twf_build::solve_patch(&problem, &mine, &start, &out.join(&drum)),
        "build" => twf_build::build(&problem, &out, passes, first_step),
        "soft" => twf_build::soft(&problem, &start, &out, passes, first_step),
        "judge" => {
            let (loss, counts) = twf_build::judge_both(&problem, &start);
            for (layer, n, once) in counts {
                println!("  L{layer}: {n} established, {once} with a mode flip counted once");
            }
            println!("  loss {loss:.2}");
            Ok(())
        }
        "fit" => {
            println!(
                "{drum}: rung {rung}, {} targets, {} settings searched",
                problem.targets.len(),
                SETTINGS.iter().filter(|s| s.rung <= rung).count()
            );
            let signs = signs_for(&problem, &start);
            let begin = evaluate(&problem, &start, &signs, false).0;
            println!("  start: {begin:.2}");
            let (mut x, _) = search(&problem, &start, &signs, gens, pop, seed, 0.2);
            if MAP_VELOCITY.get().copied().unwrap_or(false) {
                problem.map_velocities_with(&mut x, true, 20);
            }
            report(&problem, &x, rung, &out)
        }
        "baseline" => report(&problem, &start, rung, &out),
        "tune-kit" => {
            // The recording's kit (`--kit FILE`): its coupling levels, the voice held.
            let signs = signs_for(&problem, &start);
            let lines = tune_kit(&problem, &start, &signs, passes);
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            write_kit(&out.join("kit.tsv"), &lines)?;
            println!("kit -> {}", out.join("kit.tsv").display());
            Ok(())
        }
        "tune" | "steps" => {
            // By default every setting this rung searches.
            let frozen = FROZEN.get().cloned().unwrap_or_default();
            let searched = |n: &str| {
                SETTINGS.iter().any(|s| s.axis.name == n && s.rung <= rung)
                    && !frozen.iter().any(|f| f == n)
            };
            let names: Vec<String> = match params {
                Some(p) => p.into_iter().filter(|n| searched(n)).collect(),
                None => SETTINGS
                    .iter()
                    .filter(|s| searched(s.axis.name))
                    .map(|s| s.axis.name.to_string())
                    .collect(),
            };
            let named = names
                .iter()
                .map(|n| {
                    problem
                        .index_of(n)
                        .map(|i| (i, n.clone()))
                        .ok_or_else(|| format!("nothing is named {n}"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            let signs = signs_for(&problem, &start);
            let (mut x, _) = if mode == "steps" {
                step_search(&problem, &start, &signs, &named, first_step, passes)
            } else {
                tune(&problem, &start, &signs, &named, passes)
            };
            if MAP_VELOCITY.get().copied().unwrap_or(false) {
                problem.map_velocities_with(&mut x, true, 20);
            }
            report(&problem, &x, rung, &out)
        }
        "stems" => twf_build::write_stems(&problem, &start, &out),
        "page" => {
            let signs = signs_for(&problem, &start);
            let audio = site.join("audio");
            std::fs::create_dir_all(&audio).map_err(|e| e.to_string())?;
            let mut rows = Vec::new();
            let v = problem.velocities(&start);
            for (t, sign) in problem.targets.iter().zip(&signs) {
                // The take's whole ring, to 10 s: cut at 3.5 s, an undamped kick stopped where its
                // take rang on.
                let seconds = t.first.duration_s().clamp(1.0, 10.0);
                let Some(model) = render_target(&problem, &start, t, *sign, seconds) else {
                    continue;
                };
                let id = rows.len() + 1;
                let write = |name: String, s: &Sound| {
                    mxm_audio_file::write(
                        audio.join(name),
                        &s.samples,
                        1,
                        s.rate,
                        mxm_audio_file::Target::WavFloat32,
                    )
                    .map_err(|e| format!("{e:?}"))
                };
                write(format!("{id:03}-model.wav"), &model)?;
                write(format!("{id:03}-original.wav"), &t.first)?;
                rows.push(format!(
                    "{{\"id\": {id}, \"label\": \"{drum} synthesized, layer {}\", \"group\": \"{drum}\", \"machine\": \"mxm-model-drums\", \"voice\": \"{drum}-synth\", \"note\": \"rung {rung}, velocity {:.2}, body {:.1} Hz\"}}",
                    t.layer,
                    v[t.slot],
                    problem.value(&start, "body_hz"),
                ));
            }
            std::fs::write(
                site.join("ab-mapping.json"),
                format!("[\n{}\n]\n", rows.join(",\n")),
            )
            .map_err(|e| e.to_string())?;
            std::fs::write(
                site.join("index.html"),
                page_html(
                    "Synth kick",
                    "Synthesized kick beside take",
                    "The synthesized kick's render beside one real take of each layer, level-matched. Local only.",
                    &rows,
                ),
            )
            .map_err(|e| e.to_string())?;
            println!("{} rows -> {}", rows.len(), site.display());
            Ok(())
        }
        other => Err(format!("unknown mode {other}")),
    }
}
