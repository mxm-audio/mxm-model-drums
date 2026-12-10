//! Fit grid for the snare body: renders soft, medium and hard strikes for combinations of the
//! upward cascade's top and rate, the radiation calibration, the glide and the residual transfer, at
//! the fitted internal-loss anchors. Writes
//! `target/rendered/mxm-model-drums/sweep/<setting>-v<velocity>.wav`; the scorer reads them against the
//! research-only references (the plan's revision table records the fit).
//!
//! `cargo run -p mxm-model-drums-dsp --release --example model_drums_velocity_sweep`

use mxm_model_drums_dsp::reference::snare_14_body;
use mxm_model_drums_dsp::{DrumSpec, HeadSetup, MembraneDrum};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = "target/rendered/mxm-model-drums/sweep";
    std::fs::create_dir_all(dir)?;
    let base = snare_14_body();
    let (low, high) = (0.45, 0.6);
    for top in [400.0, 800.0, 1_600.0] {
        for radiation in [0.3, 0.5] {
            for cascade in [1_000.0, 2_000.0, 3_000.0] {
                for (glide, transfer) in [(3.0, 5.0), (6.0, 5.0), (6.0, 7.0)] {
                    let loss = |setup: HeadSetup| HeadSetup {
                        loss_t60_low_s: low,
                        loss_t60_high_s: high,
                        ..setup
                    };
                    let spec = DrumSpec {
                        batter: loss(base.batter),
                        resonant: base.resonant.map(loss),
                        radiation_scale: radiation,
                        cascade_rate: cascade,
                        cascade_top_hz: top,
                        glide_calibration: glide,
                        upward_transfer: transfer,
                        ..base
                    };
                    for velocity in [0.5, 0.82, 1.0] {
                        let mut drum = MembraneDrum::new(spec, 48_000.0);
                        let mut out = vec![0.0f32; 72_000];
                        drum.render(&mut out[..240]);
                        drum.strike(velocity);
                        drum.render(&mut out[240..]);
                        if out.iter().any(|s| !s.is_finite()) {
                            println!(
                                "unstable: t{top} r{radiation} c{cascade} g{glide} u{transfer} v{velocity}"
                            );
                            continue;
                        }
                        let path = format!(
                            "{dir}/t{top}_r{radiation}_c{cascade}_g{glide}_u{transfer}-v{velocity}.wav"
                        );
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
