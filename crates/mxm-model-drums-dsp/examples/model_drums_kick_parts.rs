//! Probe: which part of the kick carries its late mid band. Renders the reference kick at medium
//! velocity with one part switched off at a time: the resonant head, the dense residual, the
//! microphone's proximity term. Writes `target/rendered/mxm-model-drums/kick-parts/<part>.wav`, and
//! prints the batter's and resonant head's mode tables.
//!
//! `cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_parts`

use mxm_model_drums_dsp::reference::kick_22;
use mxm_model_drums_dsp::{DrumSpec, MembraneDrum};

fn render(spec: DrumSpec, name: &str) -> Result<(), Box<dyn std::error::Error>> {
    let dir = "target/rendered/mxm-model-drums/kick-parts";
    std::fs::create_dir_all(dir)?;
    let mut drum = MembraneDrum::new(spec, 48_000.0);
    let mut out = vec![0.0f32; 48_000];
    drum.strike(0.82);
    drum.render(&mut out);
    mxm_audio_file::write(
        format!("{dir}/{name}.wav"),
        &out,
        1,
        48_000,
        mxm_audio_file::Target::WavFloat32,
    )?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base = kick_22();
    let drum = MembraneDrum::new(base, 48_000.0);
    let (batter, resonant) = drum.mode_tables();
    let show = |t: &[(f64, f64)]| {
        t.iter()
            .take(14)
            .map(|(hz, t60)| format!("{hz:.0}/{:.0}", t60 * 1000.0))
            .collect::<Vec<_>>()
            .join(" ")
    };
    println!("batter Hz/T60ms: {}", show(&batter));
    println!("resonant Hz/T60ms: {}", show(&resonant));
    render(base, "all")?;
    render(
        DrumSpec {
            resonant: None,
            ..base
        },
        "no-resonant",
    )?;
    render(
        DrumSpec {
            residual_gain: 0.0,
            ..base
        },
        "no-residual",
    )?;
    render(
        DrumSpec {
            mic_gradient: 0.0,
            ..base
        },
        "no-proximity",
    )?;
    render(
        DrumSpec {
            resonant_mix: 0.0,
            ..base
        },
        "resonant-unheard",
    )?;
    Ok(())
}
