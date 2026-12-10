//! Every model the drums play, through the TWF voice, fingerprinted. The voice is a library of its
//! own since 2026-11-09, `mxm-twf-voice` (ops' `plans/plan-mxm-twf.md` D2, ruling 10), which
//! mxm-twf-synth's keyboard instruments play too, and a change made there for another instrument must
//! leave every drum bit-identical (its `AGENTS.md`). Each model's `reference()` (`engine::MODELS`) is
//! struck at 1, 0.5 and 0.15 and once under moved controls, 2 s at 48 kHz, its samples' bits hashed
//! (FNV-1a), against `tests/voice_fingerprint.txt`. Windows' bits (the workspace's contract; another
//! platform's maths library rounds otherwise). A model approved anew rewrites the file:
//! `MXM_VOICE_FINGERPRINT_WRITE=1`.
//!
//! cargo test -p mxm-model-drums-dsp --release --test voice_fingerprint -- --ignored

use std::path::Path;

use mxm_model_drums_dsp::engine::MODELS;
use mxm_model_drums_dsp::synth_kick::{Controls, SynthKick};

/// FNV-1a, 64 bits, over the samples' bits in order.
fn fnv(x: &[f32]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for v in x {
        for b in v.to_bits().to_le_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

/// 2 s each at 48 kHz.
const RATE: f64 = 48_000.0;
const SAMPLES: usize = 96_000;

#[test]
#[ignore = "release gate: every model struck four times, run when the voice changes"]
fn every_drum_renders_as_before_through_the_twf_voice() {
    let moved = Controls {
        tune: 2.0,
        tone: 1.4,
        ..Controls::default()
    };
    let render = |voice: &mut SynthKick| {
        let mut y = vec![0.0f32; SAMPLES];
        voice.render(&mut y);
        fnv(&y)
    };
    let mut text = String::new();
    for m in &MODELS {
        let spec = (m.reference)();
        let mut line = format!("{}", m.id.0);
        for v in [1.0, 0.5, 0.15] {
            let mut voice = SynthKick::new(spec, RATE);
            voice.strike(v);
            line += &format!(" {:016x}", render(&mut voice));
        }
        let mut voice = SynthKick::new(spec, RATE);
        voice.strike_with(&moved, 1.0, 0.8);
        line += &format!(" {:016x}", render(&mut voice));
        text += &line;
        text.push('\n');
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/voice_fingerprint.txt");
    if std::env::var_os("MXM_VOICE_FINGERPRINT_WRITE").is_some() {
        std::fs::write(&path, &text).expect("the fingerprint written");
        return;
    }
    if cfg!(windows) {
        let want = std::fs::read_to_string(&path).expect("tests/voice_fingerprint.txt");
        for (got, want) in text.lines().zip(want.lines()) {
            assert_eq!(got, want, "model renders differently through the voice");
        }
        assert_eq!(
            text.lines().count(),
            want.lines().count(),
            "models added or gone"
        );
    }
}
