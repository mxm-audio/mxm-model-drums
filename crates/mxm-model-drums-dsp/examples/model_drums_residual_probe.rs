//! Probe: the dense residual's contribution, by rendering the snare body with its level and its
//! upward transfer stepped. Writes
//! `target/rendered/mxm-model-drums/probe/snare-r<gain>-u<transfer>-v<velocity>.wav`.
//!
//! `cargo run -p mxm-model-drums-dsp --release --example model_drums_residual_probe`

use mxm_model_drums_dsp::reference::snare_14_body;
use mxm_model_drums_dsp::{DrumSpec, MembraneDrum};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = "target/rendered/mxm-model-drums/probe";
    std::fs::create_dir_all(dir)?;
    for (gain, transfer) in [
        (0.05, 0.0),
        (0.05, 2.0),
        (0.05, 5.0),
        (0.05, 10.0),
        (0.1, 5.0),
    ] {
        for velocity in [0.3, 1.0] {
            let spec = DrumSpec {
                residual_gain: gain,
                upward_transfer: transfer,
                ..snare_14_body()
            };
            let mut drum = MembraneDrum::new(spec, 48_000.0);
            let mut out = vec![0.0f32; 48_000];
            drum.render(&mut out[..240]);
            drum.strike(velocity);
            drum.render(&mut out[240..]);
            let path = format!("{dir}/snare-r{gain}-u{transfer}-v{velocity}.wav");
            mxm_audio_file::write(&path, &out, 1, 48_000, mxm_audio_file::Target::WavFloat32)?;
        }
    }
    Ok(())
}
