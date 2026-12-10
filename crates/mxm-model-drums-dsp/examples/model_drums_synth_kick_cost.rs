//! What the synthesized kick costs to play: a voice shaped like the tables' Virtuosity patch (three
//! tables of eight overtones with moving low-passes, the animated filter with its broad band, four
//! rings and a contact on every band, a click), each section alone and all together, and with a
//! snare's wires added (as the wired Virtuosity snare's build read them), rendered for ten seconds
//! of strikes at 48 kHz and timed. Prints the share of one core a voice takes, and what
//! building the voice (its tables) takes.
//!
//! `cargo run --release -p mxm-model-drums-dsp --example model_drums_synth_kick_cost`

use mxm_model_drums_dsp::synth_kick::{
    Bank, Body, Broad, MAX_BANDS, Noise, Overtone, Ring, Table, Wires,
};
use mxm_model_drums_dsp::{SynthKick, SynthKickSpec};
use std::time::Instant;

const RATE: f64 = 48_000.0;

fn patch() -> SynthKickSpec {
    let d = SynthKickSpec::default();
    let table = |hz: f64, t60: f64, from: f64, to: f64| Table {
        level: 0.5,
        hz,
        overtones: std::array::from_fn(|k| Overtone {
            ratio: 1.0 + 0.61 * k as f64,
            level: 1.0 / (1.0 + k as f64),
            phase: 0.9 * k as f64,
        }),
        step: 1.0 / 128.0,
        drop: 0.09,
        drop_s: 0.1,
        t60_s: t60,
        tail: 0.3,
        tail_s: 2.0 * t60,
        lp_from_hz: from,
        lp_to_hz: to,
        lp_s: 0.3,
        ..d.tables[0]
    };
    let mut contact = d.bank.contact;
    contact.level_db = [-30.0; MAX_BANDS];
    contact.t60_s = [0.005; MAX_BANDS];
    contact.rise_s = 0.001;
    SynthKickSpec {
        body: Body {
            level: 0.0,
            ..d.body
        },
        tables: [
            table(82.4, 0.65, 20_000.0, 20_000.0),
            table(103.3, 0.025, 12_000.0, 3_500.0),
            table(152.6, 1.35, 1_300.0, 240.0),
            Table::default(),
        ],
        bank: Bank {
            level: 0.5,
            broad: Broad {
                level_db: -36.0,
                slope_db: 3.0,
                curve_db: -3.0,
                t60_s: 0.47,
                tilt_db: -13.0,
                tilt_s: 0.027,
                ..d.bank.broad
            },
            contact,
            rings: std::array::from_fn(|k| Ring {
                level_db: -40.0 - 5.0 * k as f64,
                from_hz: 580.0 / (1.0 + k as f64),
                to_hz: 450.0 / (1.0 + k as f64),
                move_s: 1.0,
                q: 30.0,
                rise_s: 0.01,
                t60_s: 0.6,
                tail: 0.8,
                tail_s: 1.1,
            }),
            ..d.bank
        },
        click: Noise {
            level: 0.02,
            hz: 6_000.0,
            q: 0.7,
            t60_s: 0.01,
            ..d.click
        },
        ..d
    }
}

/// `spec` with a snare's wires: a band near 3.5 kHz from 20 ms on, falling over 0.3 s, new noise
/// every strike.
fn wired(spec: SynthKickSpec) -> SynthKickSpec {
    let mut s = spec;
    s.bank.wires = Wires {
        band: Broad {
            level_db: -94.0,
            slope_db: 39.0,
            curve_db: -6.9,
            rise_s: 0.001,
            t60_s: 0.32,
            tail: 0.0,
            tail_s: 1.0,
            tilt_db: 0.0,
            tilt_s: 0.05,
        },
        delay_s: 0.02,
    };
    s.fresh_noise = true;
    s
}

/// Seconds of one core to play `seconds` of audio: a strike every second.
fn cost(spec: SynthKickSpec, seconds: usize) -> f64 {
    let mut kick = SynthKick::new(spec, RATE);
    let mut block = vec![0.0f32; RATE as usize];
    let mut sink = 0.0f32;
    let start = Instant::now();
    for _ in 0..seconds {
        kick.strike(0.9);
        kick.render(&mut block);
        sink += block[block.len() / 2];
    }
    let took = start.elapsed().as_secs_f64();
    std::hint::black_box(sink);
    took
}

fn main() {
    let full = patch();
    let seconds = 10;
    let off_tables = SynthKickSpec {
        tables: full.tables.map(|t| Table { level: 0.0, ..t }),
        ..full
    };
    let only = |keep: &str| -> SynthKickSpec {
        let mut s = full;
        if keep != "tables" {
            s.tables.iter_mut().for_each(|t| t.level = 0.0);
        }
        if keep != "filter" {
            s.bank.level = 0.0;
        }
        if keep != "click" {
            s.click.level = 0.0;
        }
        s
    };
    println!("{seconds} s of strikes at {RATE} Hz, one voice; share of one core:");
    for (name, spec) in [
        ("the three tables", only("tables")),
        ("the animated filter", only("filter")),
        ("the click", only("click")),
        ("everything but the tables", off_tables),
        ("everything", full),
        ("everything, with wires", wired(full)),
    ] {
        let took = cost(spec, seconds);
        println!(
            "  {name:26} {:6.2} % ({:.1} µs per 64-sample block)",
            100.0 * took / seconds as f64,
            1e6 * took / (seconds as f64 * RATE / 64.0)
        );
    }
    let start = Instant::now();
    let kick = SynthKick::new(full, RATE);
    std::hint::black_box(&kick);
    println!(
        "  building the voice (its three tables, its filter's calibration): {:.1} ms",
        1e3 * start.elapsed().as_secs_f64()
    );
}
