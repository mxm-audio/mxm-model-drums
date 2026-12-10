//! How much stack a kit model needs: built, and struck, each on a thread of `MXM_STACK_KB`.
//! `cargo test --release -p mxm-model-drums-dsp --test kit_stack -- --ignored --nocapture`.

use mxm_model_drums_dsp::{Controls, SynthKick, kit};

fn on_stack(kb: usize, f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(kb * 1024)
        .spawn(f)
        .unwrap()
        .join()
        .unwrap();
}

fn kb() -> usize {
    std::env::var("MXM_STACK_KB")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(256)
}

#[test]
#[ignore = "a probe"]
fn building_a_kit_model() {
    on_stack(kb(), || {
        let voice = SynthKick::new(kit::crash_17::reference(), 48_000.0);
        assert!(!voice.is_active());
        println!("built at {} KB", kb());
    });
}

#[test]
#[ignore = "a probe"]
fn striking_a_kit_model() {
    // On the heap, as the engine holds it: only the strike's own frames use the thread's stack.
    let mut voice = Box::new(SynthKick::new(kit::crash_17::reference(), 48_000.0));
    on_stack(kb(), move || {
        voice.strike_with(&Controls::default(), 1.0, 0.7);
        let mut out = vec![0.0f32; 4800];
        voice.render(&mut out);
        println!("struck at {} KB", kb());
    });
}

#[test]
#[ignore = "a probe"]
fn building_every_kit_model() {
    use mxm_model_drums_dsp::engine::MODELS;
    for model in MODELS.iter().filter(|m| m.id.0 >= 6) {
        let reference = model.reference;
        let id = model.id.0;
        on_stack(kb(), move || {
            let voice = SynthKick::new(reference(), 48_000.0);
            assert!(!voice.is_active());
            println!("model {id} built at {} KB", kb());
        });
    }
}

#[test]
#[ignore = "a probe"]
fn sizes_of_a_voice() {
    println!(
        "SynthKickSpec {} bytes, SynthKick {} bytes, Metal {} bytes",
        std::mem::size_of::<mxm_model_drums_dsp::SynthKickSpec>(),
        std::mem::size_of::<SynthKick>(),
        std::mem::size_of::<mxm_model_drums_dsp::Metal>(),
    );
}
