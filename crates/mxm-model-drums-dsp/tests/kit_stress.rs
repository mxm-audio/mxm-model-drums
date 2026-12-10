//! The kit's models under any controls: random models, controls and velocities on every slot, as a
//! host's parameter fuzz sets them, rendered and read for anything not finite. Slow in a debug
//! build: `cargo test --release -p mxm-model-drums-dsp --test kit_stress -- --ignored`.

use mxm_model_drums_dsp::SLOT_COUNT;
use mxm_model_drums_dsp::engine::{
    Engine, MODELS, ModulationPatch, OutputFrame, SlotPatch, TriggerGroup,
};
use mxm_part_routing::Destination;

#[test]
#[ignore = "slow: a stress run"]
fn random_models_and_controls_stay_finite() {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut unit = move || (next() % 1_000_001) as f32 / 1_000_000.0;
    let destinations = [Destination::Main; SLOT_COUNT];
    let modulation = ModulationPatch::default();
    let mut engine = Engine::new();
    engine.set_sample_rate(48_000.0);
    for set in 0..50 {
        let patches: [SlotPatch; SLOT_COUNT] = std::array::from_fn(|_| {
            let mut p = SlotPatch {
                model: MODELS[(unit() * (MODELS.len() - 1) as f32).round() as usize].id,
                ..SlotPatch::default()
            };
            for c in &mut p.controls {
                // Either end, or anywhere between, as the fuzz tests draw them.
                *c = match (unit() * 3.0) as u32 {
                    0 => -1.0,
                    1 => 1.0,
                    _ => unit() * 2.0 - 1.0,
                };
            }
            p.pitch = unit() * 96.0 - 48.0;
            p
        });
        for _ in 0..5 {
            let mut triggers = TriggerGroup::new();
            for slot in 0..SLOT_COUNT {
                if unit() < 0.3 {
                    triggers.push(slot, unit());
                }
            }
            engine.trigger_group(&patches, &modulation, triggers);
            for _ in 0..512 {
                let frame: OutputFrame =
                    engine.process_routed(&patches, &modulation, &destinations);
                assert!(
                    frame.main.iter().all(|s| s.is_finite()),
                    "set {set}: not finite, models {:?}",
                    patches.iter().map(|p| p.model.0).collect::<Vec<_>>()
                );
            }
        }
    }
}
