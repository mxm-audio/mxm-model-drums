//! Fit grid for the snare wires: renders the wired snare at soft, medium and hard across the
//! wires' rest gap and the buzz level, at the fitted contact loss and crack. Writes
//! `target/rendered/mxm-model-drums/wires/<setting>-v<velocity>.wav` for the scorer, which reads them
//! against the research-only Virtuosity snare with its wires on (the plan's revision table).
//!
//! `cargo run -p mxm-model-drums-dsp --release --example model_drums_wire_sweep`

use mxm_model_drums_dsp::reference::snare_14;
use mxm_model_drums_dsp::{DrumSpec, MembraneDrum, WireGroupSpec, WireSetSpec};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = "target/rendered/mxm-model-drums/wires";
    std::fs::create_dir_all(dir)?;
    let base = snare_14();
    let set = base.wires.expect("the reference snare has wires");
    let (loss, crack) = (2.0, 0.01);
    for gap_mm in [0.1, 0.2] {
        for buzz in [3.0, 5.0, 8.0] {
            {
                let groups = set.groups.map(|g| WireGroupSpec {
                    gap_m: gap_mm * 1e-3,
                    ..g
                });
                let spec = DrumSpec {
                    wires: Some(WireSetSpec {
                        groups,
                        contact_loss: loss,
                        buzz_gain: buzz,
                        ..set
                    }),
                    residual_gain: crack,
                    ..base
                };
                for velocity in [0.5, 0.82, 1.0] {
                    let mut drum = MembraneDrum::new(spec, 48_000.0);
                    let mut out = vec![0.0f32; 72_000];
                    drum.render(&mut out[..240]);
                    drum.strike(velocity);
                    drum.render(&mut out[240..]);
                    if out.iter().any(|s| !s.is_finite()) {
                        println!("unstable: p{gap_mm} b{buzz} v{velocity}");
                        continue;
                    }
                    let path = format!("{dir}/p{gap_mm}_b{buzz}-v{velocity}.wav");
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
    Ok(())
}
