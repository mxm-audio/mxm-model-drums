//! One model struck through the engine, as the plugin plays it, written to a mono 32-bit float WAV:
//! a slot at zero controls, struck once at a velocity, rendered for a time. For hearing or reading a
//! model with what the engine adds to its patch (a choke's grab, the voices' handover).
//!
//! `cargo run --release -p mxm-model-drums-dsp --example model_drums_engine_render -- --model 22 --velocity 0.6 --seconds 3 --out choke.wav`

use mxm_model_drums_dsp::SLOT_COUNT;
use mxm_model_drums_dsp::engine::{Engine, ModelId, ModulationPatch, SlotPatch, TriggerGroup};
use mxm_part_routing::Destination;

const RATE: u32 = 48_000;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let model: u8 = arg("--model")
        .ok_or("--model ID")?
        .parse()
        .map_err(|_| "--model takes an ID")?;
    let velocity: f32 = arg("--velocity")
        .map_or(Ok(0.8), |v| v.parse())
        .map_err(|_| "--velocity")?;
    let seconds: f32 = arg("--seconds")
        .map_or(Ok(3.0), |v| v.parse())
        .map_err(|_| "--seconds")?;
    let out = arg("--out").ok_or("--out FILE.wav")?;

    let mut engine = Engine::new();
    engine.set_sample_rate(RATE as f32);
    // Each slot on its own output, so slot 1's is read alone.
    let destinations: [Destination; SLOT_COUNT] = std::array::from_fn(Destination::Auxiliary);
    engine.reset_output_destinations(&destinations);
    let patches = [SlotPatch {
        model: ModelId(model),
        ..SlotPatch::default()
    }; SLOT_COUNT];
    let modulation = ModulationPatch::default();
    // The model built before the hit, as the plugin's arrives built.
    let _ = engine.process_routed(&patches, &modulation, &destinations);
    let mut hits = TriggerGroup::new();
    hits.push(0, velocity);
    engine.trigger_group(&patches, &modulation, hits);
    let samples: Vec<f32> = (0..(seconds * RATE as f32) as usize)
        .map(|_| {
            engine
                .process_routed(&patches, &modulation, &destinations)
                .individual[0]
        })
        .collect();
    write_wav(&out, &samples)
}

fn write_wav(path: &str, samples: &[f32]) -> Result<(), String> {
    let data = (samples.len() * 4) as u32;
    let mut bytes = Vec::with_capacity(44 + data as usize);
    bytes.extend(b"RIFF");
    bytes.extend((36 + data).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend(3u16.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(RATE.to_le_bytes());
    bytes.extend((RATE * 4).to_le_bytes());
    bytes.extend(4u16.to_le_bytes());
    bytes.extend(32u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(data.to_le_bytes());
    for s in samples {
        bytes.extend(s.to_le_bytes());
    }
    std::fs::write(path, bytes).map_err(|e| format!("{path}: {e}"))
}
