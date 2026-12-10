//! Check the calibrated glide against the two measured drums in
//! `research:physical-modelling/drum-membranes.md` §2.3.
//!
//! `cargo run -p mxm-model-drums-dsp --release --example model_drums_glide_check`
//!
//! Wagner's 14 × 5 snare, batter only, low tension ((0,1) 138 Hz), forte at the centre: the (0,1)
//! "increases slightly by 3 Hz" over a 340 ms spectrum, about +37 cents. The model's snare batter is
//! set to that construction, struck at the centre at forte speeds, and read the same way: the (0,1)
//! peak of a 340 ms spectrum from the strike against one late in the ring. The report prints the
//! instantaneous glide too, because the windowed measure under-reads it (§2.3).

use mxm_model_drums_dsp::reference::snare_14_body;
use mxm_model_drums_dsp::{DrumSpec, HeadSetup, MembraneDrum};
use std::f64::consts::TAU;

const RATE: f64 = 48_000.0;

/// The strongest frequency between `lo` and `hi` Hz in `x`, by a Hann-windowed DFT on a fine grid.
fn peak_hz(x: &[f32], lo: f64, hi: f64) -> f64 {
    let n = x.len();
    let window = |i: usize| 0.5 - 0.5 * (TAU * i as f64 / n as f64).cos();
    let mut best = (lo, 0.0);
    let mut hz = lo;
    while hz <= hi {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, &s) in x.iter().enumerate() {
            let w = f64::from(s) * window(i);
            let phase = TAU * hz * i as f64 / RATE;
            re += w * phase.cos();
            im -= w * phase.sin();
        }
        let power = re * re + im * im;
        if power > best.1 {
            best = (hz, power);
        }
        hz += 0.05;
    }
    best.0
}

fn main() {
    let snare = snare_14_body();
    let spec = DrumSpec {
        batter: HeadSetup {
            fundamental_hz: 138.0,
            ..snare.batter
        },
        resonant: None,
        strike_radius: 0.0,
        mic_radius: 0.0,
        ..snare
    };
    println!("Wagner snare, batter only, 138 Hz, centre strike (measured: about +37 cents, forte)");
    for speed in [3.0, 4.0, 5.0, 6.0] {
        let mut drum = MembraneDrum::new(spec, RATE);
        drum.strike(speed / spec.max_strike_speed);
        let rest = MembraneDrum::new(spec, RATE).fundamental_now_hz();
        let mut out = vec![0.0f32; (0.5 * RATE) as usize];
        let probes = [0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2];
        let mut trace = Vec::new();
        for (i, s) in out.iter_mut().enumerate() {
            *s = drum.tick();
            if i == (0.003 * RATE) as usize && speed >= 5.0 {
                let profile = drum.batter_energy_profile();
                let total: f64 = profile.iter().map(|p| p.1).sum();
                let mut bands = [0.0; 4];
                for (hz, e) in &profile {
                    let band = if *hz < 300.0 {
                        0
                    } else if *hz < 600.0 {
                        1
                    } else if *hz < 1000.0 {
                        2
                    } else {
                        3
                    };
                    bands[band] += e / total;
                }
                println!(
                    "    energy at 3 ms: {:.1} mJ; <300 Hz {:.0}%, 300-600 {:.0}%, 600-1k {:.0}%, >1k {:.0}%; contacts end at {} smp",
                    total * 1000.0,
                    bands[0] * 100.0,
                    bands[1] * 100.0,
                    bands[2] * 100.0,
                    bands[3] * 100.0,
                    drum.last_strike().contact_samples
                );
            }
            if probes.iter().any(|&t| i == (t * RATE) as usize) {
                trace.push(format!(
                    "{:.0}ms {:+.0}c",
                    i as f64 / RATE * 1000.0,
                    1200.0 * (drum.fundamental_now_hz() / rest).log2()
                ));
            }
        }
        // Wagner's measure: the (0,1) peak of a 340 ms spectrum from the strike, against rest.
        let windowed = peak_hz(&out[..(0.34 * RATE) as usize], 125.0, 160.0);
        println!(
            "  {speed:.0} m/s: peak force {:.0} N; windowed glide {:+.1} cents; instantaneous [{}]",
            drum.last_strike().peak_force,
            1200.0 * (windowed / rest).log2(),
            trace.join(", "),
        );
    }
}
