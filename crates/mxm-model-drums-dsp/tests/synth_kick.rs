//! The synthesized kick's laws on synthetic signals (`src/synth_kick.rs`,
//! `plans/plan-mxm-model-drums-synth-kick.md` §3).

use mxm_model_drums_dsp::synth_kick::{
    BANK_OFF_DB, Bank, Body, Broad, METAL_BANDS, METAL_EXACT, METAL_EXACT_GONE_DB, METAL_KNOTS,
    Metal, MetalSofter, MetalTone, Noise, OVERTONES, Overtone, PARTIALS, Partial, Partials, Rattle,
    Ring, Table, Tone, Wires,
};
use mxm_model_drums_dsp::{SynthKick, SynthKickSpec};

const RATE: f64 = 48_000.0;

fn render(spec: SynthKickSpec, velocity: f64, seconds: f64) -> Vec<f32> {
    let mut kick = SynthKick::new(spec, RATE);
    kick.strike(velocity);
    let mut out = vec![0.0; (seconds * RATE) as usize];
    kick.render(&mut out);
    out
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

fn body(f: impl FnOnce(&mut Body)) -> SynthKickSpec {
    let mut spec = SynthKickSpec::default();
    f(&mut spec.body);
    spec
}

/// A patch with every section on, and the recording's low cut.
fn everything() -> SynthKickSpec {
    let d = SynthKickSpec::default();
    SynthKickSpec {
        body: Body {
            tail: 0.3,
            tail_s: 0.6,
            drive: 2.0,
            shape: 0.3,
            ..d.body
        },
        second: Tone {
            level: 0.4,
            hz: 38.0,
            drop: 0.5,
            ..d.second
        },
        partials: Partials {
            partials: {
                let mut p = d.partials.partials;
                p[0] = Partial {
                    level: 0.2,
                    ratio: 1.6,
                    t60_s: 0.5,
                    ..Partial::default()
                };
                // A line in two stages, from its own phase, building up over its own attack.
                p[1] = Partial {
                    level: 0.1,
                    ratio: 2.1,
                    t60_s: 0.3,
                    tail: 0.3,
                    tail_s: 1.2,
                    phase: 1.1,
                    attack_s: 0.02,
                };
                p
            },
            drop: 0.3,
            ..d.partials
        },
        click: Noise {
            level: 0.5,
            ..d.click
        },
        noise: Noise {
            level: 0.3,
            ..d.noise
        },
        noise2: Noise {
            level: 0.2,
            q: 3.0,
            tail: 0.2,
            tail_s: 0.5,
            ..d.noise2
        },
        // The animated filter: its broad band, a moving ring and the strike's contact.
        bank: Bank {
            level: 1.0,
            broad: Broad {
                level_db: -30.0,
                slope_db: -3.0,
                t60_s: 0.3,
                tilt_db: -6.0,
                ..d.bank.broad
            },
            rings: {
                let mut r = d.bank.rings;
                r[0] = Ring {
                    level_db: -20.0,
                    from_hz: 600.0,
                    to_hz: 420.0,
                    move_s: 0.5,
                    q: 30.0,
                    rise_s: 0.01,
                    t60_s: 0.2,
                    tail: 0.3,
                    tail_s: 1.0,
                };
                r
            },
            contact: {
                let mut c = d.bank.contact;
                c.level_db[20] = -25.0;
                c.t60_s[20] = 0.005;
                c.rise_s = 0.001;
                c
            },
            ..d.bank
        },
        // A table: two overtones, a glide and a closing low-pass.
        tables: {
            let mut t = d.tables;
            let mut overtones = t[0].overtones;
            overtones[1] = Overtone {
                ratio: 2.57,
                level: 0.4,
                phase: 0.7,
            };
            t[0] = Table {
                level: 0.3,
                hz: 105.0,
                overtones,
                drop: 0.1,
                drop_s: 0.03,
                t60_s: 0.3,
                lp_from_hz: 4_000.0,
                lp_to_hz: 300.0,
                lp_s: 0.1,
                ..t[0]
            };
            t
        },
        low_cut_hz: 25.0,
        ..d
    }
}

/// The body's pitch drops linearly in hertz, `f_rest·(1 + k·e^(−t/τ))`: read from the time between
/// upward zero crossings, each period's frequency within 2 % of the law at its middle.
#[test]
fn the_pitch_drop_follows_its_law() {
    let spec = body(|b| {
        b.hz = 50.0;
        b.drop = 2.0;
        b.drop_s = 0.02;
        b.decay_s = 5.0;
    });
    let out = render(spec, 0.5, 0.2);
    let ups: Vec<f64> = out
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
        .map(|(i, w)| {
            let (a, b) = (f64::from(w[0]), f64::from(w[1]));
            (i as f64 + a / (a - b)) / RATE
        })
        .collect();
    assert!(ups.len() > 5, "too few periods: {}", ups.len());
    for pair in ups.windows(2) {
        let measured = 1.0 / (pair[1] - pair[0]);
        let mid = 0.5 * (pair[0] + pair[1]);
        let law = 50.0 * (1.0 + 2.0 * (-mid / 0.02).exp());
        assert!(
            (measured / law - 1.0).abs() < 0.02,
            "at {:.1} ms: {measured:.1} Hz against {law:.1} Hz",
            mid * 1000.0
        );
    }
}

/// The body falls 60 dB in its T60: its level 300 ms later, over one period, stands 60 dB under.
#[test]
fn the_body_falls_sixty_decibels_in_its_t60() {
    let spec = body(|b| {
        b.hz = 100.0;
        b.drop = 0.0;
        b.decay_s = 0.3;
    });
    let out = render(spec, 0.5, 0.5);
    let period = (RATE / 100.0) as usize;
    let at = |t: f64| rms(&out[(t * RATE) as usize..(t * RATE) as usize + period]);
    let fell = 20.0 * (at(0.35) / at(0.05)).log10();
    assert!((fell + 60.0).abs() < 0.5, "fell {fell:.2} dB in 300 ms");
}

/// The sections are separate voices (the owner: "having things separate is the most logical way"):
/// the mix is the sum of each section rendered alone, to rounding and to what each section alone
/// leaves out once it parks under −100 dBFS (1e-5), where in the mix it rings on under the others.
#[test]
fn the_mix_is_the_sum_of_its_sections() {
    let all = everything();
    let alone = |keep: &str| {
        let mut s = all;
        if keep != "body" {
            s.body.level = 0.0;
        }
        if keep != "second" {
            s.second.level = 0.0;
        }
        if keep != "partials" {
            s.partials.partials.iter_mut().for_each(|p| p.level = 0.0);
        }
        if keep != "click" {
            s.click.level = 0.0;
        }
        if keep != "noise" {
            s.noise.level = 0.0;
        }
        if keep != "noise2" {
            s.noise2.level = 0.0;
        }
        if keep != "bank" {
            s.bank.level = 0.0;
        }
        if keep != "tables" {
            s.tables.iter_mut().for_each(|t| t.level = 0.0);
        }
        render(s, 0.8, 0.6)
    };
    let mix = render(all, 0.8, 0.6);
    let parts: Vec<Vec<f32>> = [
        "body", "second", "partials", "click", "noise", "noise2", "bank", "tables",
    ]
    .iter()
    .map(|k| alone(k))
    .collect();
    for (i, &m) in mix.iter().enumerate() {
        let sum: f32 = parts.iter().map(|p| p[i]).sum();
        assert!(
            (m - sum).abs() < 1e-4,
            "sample {i}: mix {m}, sections {sum}"
        );
    }
}

/// A patch renders the same every time; the noise follows its seed.
#[test]
fn a_render_is_reproducible_and_the_noise_follows_its_seed() {
    let spec = everything();
    let a = render(spec, 0.7, 0.3);
    assert_eq!(a, render(spec, 0.7, 0.3));
    assert!(a.iter().all(|s| s.is_finite()));
    assert_ne!(a, render(SynthKickSpec { seed: 2, ..spec }, 0.7, 0.3));
}

/// Once every section has faded the voice parks at exact zeros; nothing starts at its peak.
#[test]
fn the_voice_starts_below_its_peak_and_parks_at_zeros() {
    let mut kick = SynthKick::new(everything(), RATE);
    kick.strike(1.0);
    let mut out = vec![0.0f32; (4.0 * RATE) as usize];
    kick.render(&mut out);
    let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(
        out[0].abs() < 0.05 * peak,
        "first sample {} of peak {peak}",
        out[0]
    );
    assert!(!kick.is_active(), "still sounding after 4 s");
    assert!(out[out.len() - 1000..].iter().all(|&s| s == 0.0));
}

/// A section whose level is 0 is not run: its other settings change nothing, to the bit.
#[test]
fn a_section_at_level_zero_changes_nothing() {
    let plain = render(SynthKickSpec::default(), 0.8, 0.5);
    let d = SynthKickSpec::default();
    let off = SynthKickSpec {
        second: Tone {
            hz: 333.0,
            drop: 3.0,
            ..d.second
        },
        partials: Partials {
            partials: [Partial {
                level: 0.0,
                ratio: 7.7,
                t60_s: 2.0,
                ..Partial::default()
            }; PARTIALS],
            drop: 0.5,
            ..d.partials
        },
        click: Noise {
            hz: 4_000.0,
            q: 5.0,
            ..d.click
        },
        noise: Noise {
            hz: 90.0,
            attack_s: 0.02,
            ..d.noise
        },
        bank: Bank {
            level: 0.0,
            broad: Broad {
                level_db: -10.0,
                ..d.bank.broad
            },
            ..d.bank
        },
        seed: 99,
        ..d
    };
    assert_eq!(plain, render(off, 0.8, 0.5));
}

/// The animated filter plays its law: a broad band alone, read in the filter's own bands
/// (`bank_levels`), follows its law — the law the analysis fits is the law the voice plays. Noise read
/// in 200 ms over one third-octave band wanders by a decibel or two, so twelve bands' readings are
/// averaged against the law's power over the same spans.
#[test]
fn the_animated_filter_plays_its_law() {
    use mxm_model_drums_dsp::synth_kick::bank_levels;
    let d = SynthKickSpec::default();
    let bank = Bank {
        level: 1.0,
        broad: Broad {
            level_db: -20.0,
            t60_s: 2.0,
            ..d.bank.broad
        },
        ..d.bank
    };
    let spec = SynthKickSpec {
        body: Body {
            level: 0.0,
            ..d.body
        },
        bank,
        ..d
    };
    let out: Vec<f64> = render(spec, 1.0, 1.2)
        .iter()
        .map(|&v| f64::from(v))
        .collect();
    let at: Vec<usize> = [0.1, 0.3, 0.5, 0.7, 0.9, 1.1]
        .iter()
        .map(|t| (t * RATE) as usize)
        .collect();
    let levels = bank_levels(&out, RATE, &at);
    for k in 1..at.len() - 1 {
        let (a, b) = (
            (at[k - 1] + at[k]) as f64 / 2.0 / RATE,
            (at[k] + at[k + 1]) as f64 / 2.0 / RATE,
        );
        let power: f64 = (0..200)
            .map(|i| {
                10f64.powf(bank.level_db(1000.0, a + (b - a) * (f64::from(i) + 0.5) / 200.0) / 10.0)
            })
            .sum::<f64>()
            / 200.0;
        let law = 10.0 * power.log10();
        let read = 10.0
            * ((12..24)
                .map(|band| 10f64.powf(levels[band][k] / 10.0))
                .sum::<f64>()
                / 12.0)
                .log10();
        assert!(
            (read - law).abs() < 1.0,
            "{a:.2}–{b:.2} s: read {read:.2} dB, the law {law:.2} dB"
        );
    }
    const { assert!(BANK_OFF_DB < -100.0) };
}

/// A table plays each overtone at its ratio rounded to the step, and its period joins without a step:
/// one overtone at 1.3 times 120 Hz, step 1/64, reads as 83/64 of 120 Hz by its zero crossings, and
/// from 1 ms on (past the low-pass settling as the sine begins) no sample-to-sample jump, the period's
/// join at 0.53 s included, is larger than the sine's own largest.
#[test]
fn a_table_rounds_its_overtones_to_its_step_and_loops_smoothly() {
    let d = SynthKickSpec::default();
    let mut overtones = [Overtone {
        ratio: 1.0,
        level: 0.0,
        phase: 0.0,
    }; 8];
    overtones[0] = Overtone {
        ratio: 1.3,
        level: 1.0,
        phase: 0.0,
    };
    let table = Table {
        level: 1.0,
        hz: 120.0,
        overtones,
        step: 1.0 / 64.0,
        attack_s: 0.0,
        t60_s: 1_000.0,
        ..d.tables[0]
    };
    let mut tables = d.tables;
    tables[0] = table;
    let spec = SynthKickSpec {
        body: Body {
            level: 0.0,
            ..d.body
        },
        tables,
        ..d
    };
    // Past one whole period (64 cycles of 120 Hz, 0.53 s) and on.
    let out = render(spec, 1.0, 1.2);
    let (a, b) = ((0.1 * RATE) as usize, (1.1 * RATE) as usize);
    let ups: Vec<usize> = (a..b)
        .filter(|&i| out[i - 1] < 0.0 && out[i] >= 0.0)
        .collect();
    let hz = (ups.len() - 1) as f64 * RATE / (ups[ups.len() - 1] - ups[0]) as f64;
    let want = 120.0 * 83.0 / 64.0;
    assert!(
        (hz / want - 1.0).abs() < 1e-3,
        "{hz:.3} Hz, not {want:.3} Hz"
    );
    let (at, largest) = ((RATE as usize / 1000)..out.len())
        .map(|i| (i, (out[i] - out[i - 1]).abs()))
        .fold((0, 0.0f32), |m, x| if x.1 > m.1 { x } else { m });
    let sine = (std::f64::consts::TAU * want / RATE) as f32;
    assert!(
        largest <= 1.05 * sine,
        "a jump of {largest} at sample {at} ({:?}) against the sine's {sine}",
        &out[at.saturating_sub(3)..(at + 3).min(out.len())]
    );
}

/// The editor's controls: neutral, the preset exactly; each moves what it names — tune a table's pitch
/// by its semitones and the rings with it, a decay its table's two stages, the mix its level.
#[test]
fn the_controls_are_neutral_at_the_preset_and_move_what_they_name() {
    use mxm_model_drums_dsp::Controls;
    let preset = everything();
    assert_eq!(Controls::default().apply(&preset), preset);
    let turned = Controls {
        tune: 12.0,
        decay: [2.0, 1.0, 1.0, 1.0],
        mix_db: [-6.0, 0.0, 0.0, 0.0],
        ..Controls::default()
    }
    .apply(&preset);
    assert!((turned.tables[0].hz - 2.0 * preset.tables[0].hz).abs() < 1e-9);
    assert!((turned.bank.rings[0].from_hz - 2.0 * preset.bank.rings[0].from_hz).abs() < 1e-9);
    assert!((turned.tables[0].t60_s - 2.0 * preset.tables[0].t60_s).abs() < 1e-12);
    assert!((turned.tables[0].tail_s - 2.0 * preset.tables[0].tail_s).abs() < 1e-12);
    assert!(
        (turned.tables[0].level / preset.tables[0].level - 10f64.powf(-6.0 / 20.0)).abs() < 1e-12
    );
}

/// Velocity morphs the controls: at velocity 1 a patch with a softest-strike setting plays exactly as
/// without one; at 0.5 a table tuned an octave down at the softest strike plays half an octave down.
#[test]
fn velocity_moves_the_controls_as_far_as_the_strike_is_soft() {
    let (plain, morphed) = tuned_by_velocity();
    assert_eq!(render(plain, 1.0, 0.3), render(morphed, 1.0, 0.3));
    let hz = rising_hz(&render(morphed, 0.5, 1.2));
    let want = 120.0 * 2f64.powf(-0.5);
    assert!(
        (hz / want - 1.0).abs() < 2e-3,
        "{hz:.3} Hz, not {want:.3} Hz"
    );
}

/// A table of 120 Hz under a softest strike an octave down, the voice's spec for the velocity tests.
fn tuned_by_velocity() -> (SynthKickSpec, SynthKickSpec) {
    use mxm_model_drums_dsp::Controls;
    let d = SynthKickSpec::default();
    let mut tables = d.tables;
    tables[0] = Table {
        level: 1.0,
        hz: 120.0,
        attack_s: 0.0,
        t60_s: 1_000.0,
        ..d.tables[0]
    };
    let plain = SynthKickSpec {
        body: Body {
            level: 0.0,
            ..d.body
        },
        tables,
        ..d
    };
    let morphed = SynthKickSpec {
        velocity: Controls {
            tune: -12.0,
            ..Controls::default()
        },
        ..plain
    };
    (plain, morphed)
}

/// A render's frequency from its rising zero crossings between 0.1 and 1.1 s.
fn rising_hz(out: &[f32]) -> f64 {
    let (a, b) = ((0.1 * RATE) as usize, (1.1 * RATE) as usize);
    let ups: Vec<usize> = (a..b)
        .filter(|&i| out[i - 1] < 0.0 && out[i] >= 0.0)
        .collect();
    (ups.len() - 1) as f64 * RATE / (ups[ups.len() - 1] - ups[0]) as f64
}

/// A middle strike (`Middle`) at the line's own controls plays as without one; with its own, a strike
/// at or above its velocity sits between the preset and them, and one below it between them and the
/// softest strike's.
#[test]
fn a_middle_strike_bends_the_line_from_hard_to_soft() {
    use mxm_model_drums_dsp::{Controls, Middle};
    let (plain, morphed) = tuned_by_velocity();
    let middle = |tune: f64| SynthKickSpec {
        middle: Middle {
            velocity: 0.5,
            controls: Controls {
                tune,
                ..Controls::default()
            },
        },
        ..morphed
    };
    for v in [0.8, 0.3] {
        let (a, b) = (render(morphed, v, 0.3), render(middle(-6.0), v, 0.3));
        let largest = a
            .iter()
            .zip(&b)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0, f32::max);
        assert!(largest < 1e-5, "velocity {v}: {largest} apart");
    }
    assert_eq!(render(middle(0.0), 0.5, 0.3), render(plain, 0.5, 0.3));
    assert_eq!(render(middle(0.0), 0.75, 0.3), render(plain, 0.75, 0.3));
    let hz = rising_hz(&render(middle(0.0), 0.25, 1.2));
    let want = 120.0 * 2f64.powf(-0.5);
    assert!(
        (hz / want - 1.0).abs() < 2e-3,
        "{hz:.3} Hz, not {want:.3} Hz"
    );
}

/// A snare's wires are silent until their return, then sound; a softer strike's controls bring them
/// back sooner (`Controls::wires_delay`).
#[test]
fn the_wires_wait_for_their_return() {
    use mxm_model_drums_dsp::Controls;
    let d = SynthKickSpec::default();
    let wired = SynthKickSpec {
        body: Body {
            level: 0.0,
            ..d.body
        },
        bank: Bank {
            level: 1.0,
            wires: Wires {
                band: Broad {
                    level_db: -20.0,
                    t60_s: 0.3,
                    ..d.bank.broad
                },
                delay_s: 0.015,
            },
            ..d.bank
        },
        ..d
    };
    let ms = |t: f64| (t * RATE / 1000.0) as usize;
    let out = render(wired, 1.0, 0.05);
    assert!(rms(&out[..ms(14.0)]) < 1e-6, "sound before the return");
    assert!(rms(&out[ms(17.0)..ms(30.0)]) > 1e-3, "no wires after it");
    let mut voice = SynthKick::new(wired, RATE);
    let sooner = Controls {
        wires_delay: 0.5,
        ..Controls::default()
    };
    voice.strike_with(&sooner, 1.0, 1.0);
    let mut out = vec![0.0f32; ms(14.0)];
    voice.render(&mut out);
    assert!(rms(&out[ms(9.0)..]) > 1e-3, "no wires at half the delay");
}

/// With `fresh_noise` each strike after a voice's first has noise of its own, the first as without it;
/// without, every strike replays the first's.
#[test]
fn fresh_noise_moves_the_seed_each_strike() {
    let strikes = |spec: SynthKickSpec| -> [Vec<f32>; 2] {
        let mut voice = SynthKick::new(spec, RATE);
        std::array::from_fn(|_| {
            voice.strike(0.8);
            let mut out = vec![0.0f32; (0.2 * RATE) as usize];
            voice.render(&mut out);
            out
        })
    };
    let [a, b] = strikes(everything());
    assert_eq!(a, b);
    let [c, e] = strikes(SynthKickSpec {
        fresh_noise: true,
        ..everything()
    });
    assert_eq!(a, c);
    assert_ne!(c, e);
}

/// A sine's amplitude at `hz` in `x`, by its one bin.
fn amplitude_at(x: &[f32], hz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, &s) in x.iter().enumerate() {
        let phase = std::f64::consts::TAU * hz * i as f64 / RATE;
        re += f64::from(s) * phase.cos();
        im += f64::from(s) * phase.sin();
    }
    2.0 * (re * re + im * im).sqrt() / x.len() as f64
}

/// A table's lines at a softer reading of the metal (`MetalTone::tables_db`): a strike there plays
/// that reading's balance, the hardest strike the patch's. Read whole, a table followed its loudest
/// line, and Big Rusty's 14-inch tom's soft 405 Hz rang 24 dB over its take (2026-10-12).
#[test]
fn a_softer_reading_moves_each_table_line() {
    let mut overtones = [Overtone {
        ratio: 1.0,
        level: 0.0,
        phase: 0.0,
    }; OVERTONES];
    overtones[0].level = 1.0;
    overtones[1] = Overtone {
        ratio: 2.0,
        level: 1.0,
        phase: 0.0,
    };
    let tone: &'static MetalTone = {
        let mut t = MetalTone::default();
        t.tables_db[0][1] = -20.0;
        Box::leak(Box::new(t))
    };
    let mut spec = SynthKickSpec::default();
    spec.tables[0] = Table {
        level: 1.0,
        hz: 200.0,
        overtones,
        t60_s: 5.0,
        ..Table::default()
    };
    // The metal itself silent: its readings carry the table's lines.
    let mut metal = Metal {
        level: 1.0,
        strike: 0.0,
        ..Metal::default()
    };
    for band in &mut metal.bands {
        band.curve_db = [-200.0; METAL_KNOTS];
    }
    metal.softer[0] = MetalSofter {
        velocity: 0.25,
        curve_db: [[-200.0; METAL_KNOTS]; METAL_BANDS],
        tone: Some(tone),
        ..MetalSofter::default()
    };
    spec.metal = metal;
    let balance = |velocity: f64| {
        let out = render(spec, velocity, 0.3);
        let ring = &out[(0.05 * RATE) as usize..];
        20.0 * (amplitude_at(ring, 400.0) / amplitude_at(ring, 200.0)).log10()
    };
    let (hard, soft) = (balance(1.0), balance(0.25));
    assert!(
        hard.abs() < 0.5,
        "the hardest strike's balance: {hard:.2} dB"
    );
    assert!(
        (soft + 20.0).abs() < 0.5,
        "the soft strike's balance: {soft:.2} dB"
    );
}

/// An exact line's trim moves it alone (`MetalTone::exact_trim_db`): its band keeps the scale it
/// was read at, so the band's other lines stay where they are, and a line trimmed to
/// `METAL_EXACT_GONE_DB` is gone. Without trims, or with every trim 0, the render is bit-identical.
#[test]
fn a_trimmed_exact_line_moves_alone() {
    // Two lines on the lowest band's bins (its period is 1.6 s), the rest of the metal silent.
    let spec = |trims: Option<&'static [f64; METAL_EXACT]>| {
        let mut metal = Metal {
            level: 1.0,
            strike: 0.0,
            exact_trim_db: trims,
            ..Metal::default()
        };
        for band in &mut metal.bands {
            band.curve_db = [-200.0; METAL_KNOTS];
        }
        metal.bands[0].curve_db = [0.0; METAL_KNOTS];
        metal.exact_hz[..2].copy_from_slice(&[55.0, 70.0]);
        SynthKickSpec {
            metal,
            ..SynthKickSpec::default()
        }
    };
    let trims = |first: f64| -> &'static [f64; METAL_EXACT] {
        let mut t = [0.0; METAL_EXACT];
        t[0] = first;
        Box::leak(Box::new(t))
    };
    let lines = |trims| {
        // Over one period, where the table's bins part.
        let out = render(spec(trims), 1.0, 1.8);
        let ring = &out[(0.1 * RATE) as usize..(1.7 * RATE) as usize];
        (amplitude_at(ring, 55.0), amplitude_at(ring, 70.0))
    };
    let db = |a: f64, b: f64| 20.0 * (a / b).log10();
    let (a, b) = lines(None);
    let (ta, tb) = lines(Some(trims(-12.0)));
    assert!(
        (db(ta, a) + 12.0).abs() < 0.1,
        "the trimmed line: {:.2} dB",
        db(ta, a)
    );
    assert!(db(tb, b).abs() < 0.1, "its neighbour: {:.2} dB", db(tb, b));
    let (ga, gb) = lines(Some(trims(METAL_EXACT_GONE_DB)));
    // What is left in its bin is the playback's leakage from its neighbour.
    assert!(db(ga, a) < -40.0, "the line taken out: {:.1} dB", db(ga, a));
    assert!(
        db(gb, b).abs() < 0.1,
        "its neighbour then: {:.2} dB",
        db(gb, b)
    );
    assert_eq!(
        render(spec(None), 1.0, 0.3),
        render(spec(Some(trims(0.0))), 1.0, 0.3)
    );
}

/// A sizzle cymbal's rattle (`Rattle`) kicks its top bands about their curve and leaves the bands
/// under 2.6 kHz as they were (the silent top bands' rounding aside). Over 1.6 s at five kicks a
/// second of 4 dB, a top band's level scatters, in 20 ms frames, where without it it holds, and its
/// mean stays within 1.5 dB of its curve.
#[test]
fn a_rattle_kicks_only_the_top_bands_about_their_curve() {
    let rattle = Rattle {
        rate_hz: 5.0,
        jump_db: 4.0,
        relax_s: 0.1,
    };
    let spec = |bands: std::ops::Range<usize>, rattle: Rattle| {
        let mut metal = Metal {
            level: 1.0,
            strike: 0.0,
            rattle,
            ..Metal::default()
        };
        for (b, band) in metal.bands.iter_mut().enumerate() {
            band.floor = 1.0;
            band.curve_db = if bands.contains(&b) {
                [0.0; METAL_KNOTS]
            } else {
                [-200.0; METAL_KNOTS]
            };
        }
        // The metal alone.
        SynthKickSpec {
            metal,
            body: Body {
                level: 0.0,
                ..SynthKickSpec::default().body
            },
            ..SynthKickSpec::default()
        }
    };
    let low = 0..9;
    let still = render(spec(low.clone(), Rattle::OFF), 1.0, 0.5);
    let kicked = render(spec(low, rattle), 1.0, 0.5);
    let peak = still.iter().fold(0.0f32, |p, s| p.max(s.abs()));
    assert!(peak > 0.0);
    for (k, (a, b)) in still.iter().zip(&kicked).enumerate() {
        assert!((a - b).abs() <= 1e-6 * peak, "sample {k}: {b} not {a}");
    }
    // The 8.1–12.4 kHz band, where the rattle's depth is about 1.
    let frames = |rattle| {
        let out = render(spec(12..13, rattle), 1.0, 1.8);
        out[(0.2 * RATE) as usize..]
            .chunks((0.02 * RATE) as usize)
            .map(|f| 20.0 * rms(f).log10())
            .collect::<Vec<f64>>()
    };
    let spread = |db: &[f64]| {
        let mean = db.iter().sum::<f64>() / db.len() as f64;
        (db.iter().map(|d| (d - mean).powi(2)).sum::<f64>() / db.len() as f64).sqrt()
    };
    let power = |db: &[f64]| {
        10.0 * (db.iter().map(|d| 10f64.powf(d / 10.0)).sum::<f64>() / db.len() as f64).log10()
    };
    let (still, rattling) = (frames(Rattle::OFF), frames(rattle));
    assert!(spread(&still) < 0.7, "without it: {:.2} dB", spread(&still));
    assert!(
        spread(&rattling) > 1.2,
        "with it: {:.2} dB",
        spread(&rattling)
    );
    let moved = power(&rattling) - power(&still);
    assert!(moved.abs() < 1.5, "its mean moved {moved:.2} dB");
}
