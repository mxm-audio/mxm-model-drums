//! Fit grid for the kick: renders soft, medium and hard strikes across the radiation calibration,
//! the residual's level and its strain drive, at the reference loss and pillow.
//! Writes `target/rendered/mxm-model-drums/kick/<setting>-v<velocity>.wav`; the scorer reads them
//! against the research-only Big Rusty damped kick (the plan's revision table).
//!
//! `cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_sweep`

use mxm_model_drums_dsp::reference::kick_22;
use mxm_model_drums_dsp::{DrumSpec, HeadSetup, MembraneDrum};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = "target/rendered/mxm-model-drums/kick";
    std::fs::create_dir_all(dir)?;
    let base = kick_22();
    let (low, high, muffle) = (0.6, 0.08, 0.35);
    for radiation in [0.3, 1.0] {
        for residual in [0.005, 0.015] {
            for transfer in [30.0, 60.0, 120.0] {
                {
                    let head = |setup: HeadSetup| HeadSetup {
                        loss_t60_low_s: low,
                        loss_t60_high_s: high,
                        muffle_t60_s: muffle,
                        ..setup
                    };
                    let spec = DrumSpec {
                        batter: head(base.batter),
                        resonant: base.resonant.map(head),
                        radiation_scale: radiation,
                        upward_transfer: transfer,
                        residual_gain: residual,
                        ..base
                    };
                    for velocity in [0.5, 0.82, 1.0] {
                        let mut drum = MembraneDrum::new(spec, 48_000.0);
                        let mut out = vec![0.0f32; 72_000];
                        drum.render(&mut out[..240]);
                        drum.strike(velocity);
                        drum.render(&mut out[240..]);
                        if out.iter().any(|s| !s.is_finite()) {
                            println!("unstable: r{radiation} g{residual} u{transfer} v{velocity}");
                            continue;
                        }
                        let path =
                            format!("{dir}/r{radiation}_g{residual}_u{transfer}-v{velocity}.wav");
                        mxm_audio_file::write(
                            &path,
                            &out,
                            1,
                            48_000,
                            mxm_audio_file::Target::WavFloat32,
                        )?;
                    }
                }
            }
        }
    }
    Ok(())
}
