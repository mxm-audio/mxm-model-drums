//! P1a impact spike: render the reference kick and snare body, and print what each strike did.
//!
//! `cargo run -p mxm-model-drums-dsp --release --example model_drums_p1a [out_dir]`
//!
//! Writes 32-bit float WAVs at 48 kHz (unnormalised, so levels compare across velocities) into
//! `out_dir`, default `target/rendered/mxm-model-drums/p1a`, and prints per strike: contact time,
//! peak force, the fundamental's glide trajectory, peak level and its time, and render cost.

use mxm_model_drums_dsp::reference::{kick_22, snare_14, snare_14_body};
use mxm_model_drums_dsp::{DrumSpec, MembraneDrum};
use std::time::Instant;

const SAMPLE_RATE: f64 = 48_000.0;
const VELOCITIES: [f64; 4] = [0.25, 0.5, 0.82, 1.0];
const GLIDE_PROBES_MS: [f64; 7] = [0.0, 5.0, 10.0, 20.0, 50.0, 100.0, 300.0];

fn cents(hz: f64, rest: f64) -> f64 {
    1200.0 * (hz / rest).log2()
}

fn one_hit(spec: DrumSpec, velocity: f64, seconds: f64) -> (Vec<f32>, String) {
    let mut drum = MembraneDrum::new(spec, SAMPLE_RATE);
    let rest_hz = drum.fundamental_now_hz();
    let total = (seconds * SAMPLE_RATE) as usize;
    let lead = (0.005 * SAMPLE_RATE) as usize;
    let mut out = vec![0.0f32; total];
    let mut glide = Vec::new();
    let mut probe = 0;
    drum.render(&mut out[..lead]);
    drum.strike(velocity);
    for (i, sample) in out[lead..].iter_mut().enumerate() {
        *sample = drum.tick();
        let t_ms = i as f64 / SAMPLE_RATE * 1000.0;
        if probe < GLIDE_PROBES_MS.len() && t_ms >= GLIDE_PROBES_MS[probe] {
            glide.push(cents(drum.fundamental_now_hz(), rest_hz));
            probe += 1;
        }
    }
    let (peak_index, peak) = out
        .iter()
        .enumerate()
        .fold((0, 0.0f32), |(bi, bp), (i, &s)| {
            if s.abs() > bp { (i, s.abs()) } else { (bi, bp) }
        });
    let report = drum.last_strike();
    let glide_text: Vec<String> = GLIDE_PROBES_MS
        .iter()
        .zip(&glide)
        .map(|(ms, c)| format!("{ms:.0}ms {c:+.0}c"))
        .collect();
    let line = format!(
        "v={velocity:.2} contact {:.2} ms ({} smp), peak force {:.0} N, peak {:+.1} dBFS at {:.2} ms, glide [{}], idle at end: {}",
        f64::from(report.contact_samples) / SAMPLE_RATE * 1000.0,
        report.contact_samples,
        report.peak_force,
        20.0 * f64::from(peak).log10(),
        (peak_index.saturating_sub(lead)) as f64 / SAMPLE_RATE * 1000.0,
        glide_text.join(", "),
        drum.is_idle(),
    );
    (out, line)
}

/// A pattern of strikes on one drum, re-striking a head that is still moving.
fn pattern(spec: DrumSpec, hits: &[(f64, f64)], seconds: f64) -> Vec<f32> {
    let mut drum = MembraneDrum::new(spec, SAMPLE_RATE);
    let mut out = vec![0.0f32; (seconds * SAMPLE_RATE) as usize];
    let mut next = 0;
    for (i, sample) in out.iter_mut().enumerate() {
        while next < hits.len() && (hits[next].0 * SAMPLE_RATE) as usize == i {
            drum.strike(hits[next].1);
            next += 1;
        }
        *sample = drum.tick();
    }
    out
}

fn write(dir: &str, name: &str, samples: &[f32]) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("{dir}/{name}.wav");
    mxm_audio_file::write(
        &path,
        samples,
        1,
        SAMPLE_RATE as u32,
        mxm_audio_file::Target::WavFloat32,
    )?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/rendered/mxm-model-drums/p1a".to_string());
    std::fs::create_dir_all(&dir)?;

    for (name, spec, seconds) in [
        ("kick", kick_22(), 2.0),
        ("snare-body", snare_14_body(), 1.5),
        ("snare", snare_14(), 1.5),
    ] {
        let drum = MembraneDrum::new(spec, SAMPLE_RATE);
        let (batter, resonant) = drum.mode_tables();
        let (nb, nr) = drum.mode_counts();
        println!(
            "{name}: {nb} batter + {nr} resonant modes, {} residual bands",
            drum.residual_band_count()
        );
        let show = |table: &[(f64, f64)]| {
            table
                .iter()
                .take(8)
                .map(|(hz, t60)| format!("{hz:.0}Hz/{:.0}ms", t60 * 1000.0))
                .collect::<Vec<_>>()
                .join(" ")
        };
        println!("  batter modes (rest, T60): {}", show(&batter));
        if !resonant.is_empty() {
            println!("  resonant modes (rest, T60): {}", show(&resonant));
        }
        for velocity in VELOCITIES {
            let (samples, line) = one_hit(spec, velocity, seconds);
            println!("  {line}");
            write(
                &dir,
                &format!("{name}-v{:03}", (velocity * 100.0).round() as u32),
                &samples,
            )?;
        }

        // Render cost only: the drum is built, and struck, before the clock starts.
        let mut timed = MembraneDrum::new(spec, SAMPLE_RATE);
        let mut samples = vec![0.0f32; SAMPLE_RATE as usize];
        timed.strike(0.82);
        let start = Instant::now();
        timed.render(&mut samples);
        let per_sample_ns = start.elapsed().as_nanos() as f64 / samples.len() as f64;
        println!(
            "  cost: {per_sample_ns:.0} ns/sample for one struck drum (release build expected)"
        );
    }

    // Re-strikes on a moving head: a snare roll with accents, and a kick double.
    let mut roll = Vec::new();
    for i in 0..24 {
        let accent = if i % 4 == 0 { 0.9 } else { 0.45 };
        roll.push((0.05 + i as f64 * 0.0714, accent));
    }
    write(
        &dir,
        "snare-body-roll",
        &pattern(snare_14_body(), &roll, 2.5),
    )?;
    write(&dir, "snare-roll", &pattern(snare_14(), &roll, 2.5))?;
    let double = [(0.05, 0.82), (0.19, 0.82), (0.75, 1.0), (0.80, 0.6)];
    write(&dir, "kick-double", &pattern(kick_22(), &double, 2.5))?;

    println!("wrote {dir}");
    Ok(())
}
