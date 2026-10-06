//! Probe: what the snare wires do on one strike — contact, force, and the resonant head's motion.
//!
//! `cargo run -p mxm-model-drums-dsp --release --example model_drums_wire_probe`

use mxm_model_drums_dsp::MembraneDrum;
use mxm_model_drums_dsp::reference::snare_14;

fn main() {
    for velocity in [0.5, 1.0] {
        let mut drum = MembraneDrum::new(snare_14(), 48_000.0);
        drum.strike(velocity);
        let mut out = vec![0.0f32; 24_000];
        drum.render(&mut out);
        let report = drum.wire_report().unwrap_or_default();
        println!(
            "v{velocity}: wires touched in {} of {} samples, peak total force {:.3} N",
            report.contact_samples, report.samples, report.peak_force
        );
    }
}
