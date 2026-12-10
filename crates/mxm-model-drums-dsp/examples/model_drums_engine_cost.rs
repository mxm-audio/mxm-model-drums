//! What the sixteen-slot engine costs to play, as the plugin plays it: the Ringing kick's reference in
//! every slot, rendered at 48 kHz for ten seconds of hits and timed. Prints each case's share of one
//! core: idle, one slot, sixteen together, sixteen retriggered fast (a ring fading under each new
//! hit), and sixteen with every control at its end (the longest decays, the brightest tone); then
//! one voice of each kit model, struck hard once and left to ring.
//!
//! `cargo run --release -p mxm-model-drums-dsp --example model_drums_engine_cost`

use mxm_model_drums_dsp::SLOT_COUNT;
use mxm_model_drums_dsp::engine::{Engine, ModelId, ModulationPatch, SlotPatch, TriggerGroup};
use mxm_part_routing::Destination;
use std::hint::black_box;
use std::time::Instant;

const RATE: f32 = 48_000.0;
const SECONDS: f32 = 10.0;

/// The share of one core `slots` take, each struck every `every` seconds under `patch`.
fn cost(slots: usize, every: f32, patch: SlotPatch) -> f64 {
    let mut engine = Engine::new();
    engine.set_sample_rate(RATE);
    let patches = [patch; SLOT_COUNT];
    let modulation = ModulationPatch::default();
    let destinations = [Destination::Main; SLOT_COUNT];
    let total = (SECONDS * RATE) as usize;
    let period = (every * RATE) as usize;
    // The slots' model built before the clock starts, as the plugin's arrives built.
    black_box(engine.process_routed(&patches, &modulation, &destinations));
    let start = Instant::now();
    let mut sum = 0.0f32;
    for n in 0..total {
        if slots > 0 && n % period == 0 {
            let mut hits = TriggerGroup::new();
            for slot in 0..slots {
                hits.push(slot, 0.9);
            }
            engine.trigger_group(&patches, &modulation, hits);
        }
        let frame = engine.process_routed(&patches, &modulation, &destinations);
        sum += frame.main[0];
    }
    black_box(sum);
    start.elapsed().as_secs_f64() / f64::from(SECONDS)
}

fn main() {
    let reference = SlotPatch::default();
    let mut far = SlotPatch::default();
    far.controls[..16].fill(1.0);
    let cases = [
        ("idle", 0, 1.0, reference),
        ("one slot, a hit every 0.5 s", 1, 0.5, reference),
        ("sixteen slots, together every 0.5 s", 16, 0.5, reference),
        ("sixteen slots retriggered every 0.1 s", 16, 0.1, reference),
        (
            "sixteen slots, every control at +1, every 0.5 s",
            16,
            0.5,
            far,
        ),
    ];
    for (name, slots, every, patch) in cases {
        println!(
            "{name}: {:.1} % of one core",
            100.0 * cost(slots, every, patch)
        );
    }
    // A voice of each kit model, struck hard once and left to ring for the ten seconds.
    for id in 6..=21 {
        let patch = SlotPatch {
            model: ModelId(id),
            ..SlotPatch::default()
        };
        println!(
            "one voice of model {id}, ringing: {:.2} % of one core",
            100.0 * cost(1, SECONDS, patch)
        );
    }
}
