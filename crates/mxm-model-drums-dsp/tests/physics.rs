//! Physical sanity of the struck membrane: what the plan's §8 *Physics sanity per family* row asks
//! of a membrane before any listening.

use mxm_model_drums_dsp::reference::{kick_22, snare_14_body};
use mxm_model_drums_dsp::{DrumSpec, MembraneDrum};

const RATE: f64 = 48_000.0;

fn strike_and_run(spec: DrumSpec, velocity: f64, seconds: f64) -> (MembraneDrum, Vec<f32>) {
    let mut drum = MembraneDrum::new(spec, RATE);
    drum.strike(velocity);
    let mut out = vec![0.0; (seconds * RATE) as usize];
    drum.render(&mut out);
    (drum, out)
}

fn energy(samples: &[f32]) -> f64 {
    samples.iter().map(|&s| f64::from(s).powi(2)).sum()
}

/// `research:physical-modelling/drum-membranes.md` §6.1–6.2: the head, not the stick, sets the
/// contact; measured contacts shorten from piano to forte and lie between 3 and 8 ms on a snare or
/// tom. Below mezzo the model's tip law dominates and the measured trend is not claimed.
#[test]
fn contact_does_not_lengthen_from_mezzo_to_forte() {
    for spec in [kick_22(), snare_14_body()] {
        let mut previous = u32::MAX;
        for velocity in [0.5, 0.8, 1.0] {
            let (drum, _) = strike_and_run(spec, velocity, 0.3);
            let contact = drum.last_strike().contact_samples;
            assert!(contact > 0, "no contact at velocity {velocity}");
            assert!(
                contact <= previous,
                "contact grew with velocity: {contact} after {previous}"
            );
            previous = contact;
        }
    }
}

#[test]
fn the_snare_contact_lies_in_the_measured_range() {
    for velocity in [0.3, 0.5, 0.8, 1.0] {
        let (drum, _) = strike_and_run(snare_14_body(), velocity, 0.3);
        let ms = f64::from(drum.last_strike().contact_samples) / RATE * 1000.0;
        assert!(
            (3.0..=8.0).contains(&ms),
            "{ms:.2} ms at velocity {velocity}"
        );
    }
}

#[test]
fn every_reference_contact_spans_more_than_four_samples_at_full_speed() {
    // research:physical-modelling/physical-modelling-synthesis.md §5.3: at four samples or fewer the
    // one-sample-delay contact is unreliable.
    for spec in [kick_22(), snare_14_body()] {
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let mut drum = MembraneDrum::new(spec, rate);
            drum.strike(1.0);
            let mut out = vec![0.0; (0.3 * rate) as usize];
            drum.render(&mut out);
            assert!(drum.last_strike().contact_samples > 4, "rate {rate}");
        }
    }
}

#[test]
fn the_pitch_falls_and_a_harder_strike_starts_it_higher() {
    let peak_glide = |velocity: f64| {
        let mut drum = MembraneDrum::new(kick_22(), RATE);
        drum.strike(velocity);
        let mut highest: f64 = 0.0;
        for _ in 0..(0.02 * RATE) as usize {
            drum.tick();
            highest = highest.max(drum.fundamental_now_hz());
        }
        for _ in 0..(0.5 * RATE) as usize {
            drum.tick();
        }
        (highest, drum.fundamental_now_hz())
    };
    let (soft_peak, _) = peak_glide(0.3);
    let (hard_peak, hard_late) = peak_glide(1.0);
    let rest = MembraneDrum::new(kick_22(), RATE).fundamental_now_hz();
    assert!(
        hard_peak > soft_peak && soft_peak > rest,
        "{soft_peak} {hard_peak}"
    );
    assert!(
        (hard_late - rest).abs() / rest < 0.01,
        "not back at rest: {hard_late}"
    );
}

#[test]
fn a_linear_head_does_not_glide() {
    let spec = DrumSpec {
        glide_calibration: 0.0,
        ..kick_22()
    };
    let mut drum = MembraneDrum::new(spec, RATE);
    let rest = drum.fundamental_now_hz();
    drum.strike(1.0);
    for _ in 0..(0.05 * RATE) as usize {
        drum.tick();
        assert_eq!(drum.fundamental_now_hz(), rest);
    }
}

#[test]
fn the_ring_loses_energy_once_the_strike_is_over() {
    for spec in [kick_22(), snare_14_body()] {
        let (_, out) = strike_and_run(spec, 1.0, 1.0);
        let block = (0.05 * RATE) as usize;
        let energies: Vec<f64> = out[block..].chunks(block).map(energy).collect();
        for pair in energies.windows(2) {
            assert!(pair[1] <= pair[0] * 1.05, "energy grew: {pair:?}");
        }
        assert!(out.iter().all(|s| s.is_finite()));
    }
}

#[test]
fn a_struck_drum_parks_at_exact_silence() {
    let (drum, out) = strike_and_run(kick_22(), 1.0, 4.0);
    assert!(drum.is_idle());
    assert!(out[out.len() - 1000..].iter().all(|&s| s == 0.0));
}

#[test]
fn a_restrike_meets_the_moving_head() {
    // Two identical strikes 30 ms apart are not one strike's sound added to itself 30 ms later:
    // the second meets a head that is moving, and a stored excitation cannot do that (§5.2).
    let spec = snare_14_body();
    let gap = (0.03 * RATE) as usize;
    let length = (0.5 * RATE) as usize;

    let (_, single) = strike_and_run(spec, 0.8, 0.5);
    let mut superposed = single.clone();
    for i in gap..length {
        superposed[i] += single[i - gap];
    }

    let mut drum = MembraneDrum::new(spec, RATE);
    let mut restruck = vec![0.0; length];
    drum.strike(0.8);
    drum.render(&mut restruck[..gap]);
    drum.strike(0.8);
    drum.render(&mut restruck[gap..]);

    let difference: f64 = restruck
        .iter()
        .zip(&superposed)
        .map(|(a, b)| f64::from(a - b).powi(2))
        .sum();
    assert!(
        difference / energy(&superposed) > 1e-3,
        "the re-strike was a copy"
    );
}

#[test]
fn a_new_strike_point_changes_only_the_next_strike() {
    let spec = snare_14_body();
    let mut a = MembraneDrum::new(spec, RATE);
    let mut b = MembraneDrum::new(spec, RATE);
    a.strike(0.8);
    b.strike(0.8);
    // Past the contact: the stick has left, and the head rings on its own.
    let mut ra = vec![0.0; (0.03 * RATE) as usize];
    let mut rb = ra.clone();
    a.render(&mut ra);
    b.render(&mut rb);
    b.set_strike_point(0.9);
    a.render(&mut ra);
    b.render(&mut rb);
    assert_eq!(ra, rb, "moving the strike point changed a ringing head");
}

#[test]
fn panic_reset_is_immediate_silence() {
    let mut drum = MembraneDrum::new(kick_22(), RATE);
    drum.strike(1.0);
    let mut out = vec![0.0; 1_000];
    drum.render(&mut out);
    drum.reset();
    drum.render(&mut out);
    assert!(drum.is_idle());
    assert!(out.iter().all(|&s| s == 0.0));
}

/// `research:physical-modelling/snare-wires.md` §2.4 and §5: the buzz starts when the wires return,
/// not at the strike, and a snare with its wires on differs from the same drum with them off.
#[test]
fn the_wires_buzz_after_the_strike_and_the_drum_parks() {
    use mxm_model_drums_dsp::reference::snare_14;
    let (on_drum, on) = strike_and_run(snare_14(), 0.82, 3.0);
    let (_, off) = strike_and_run(snare_14_body(), 0.82, 3.0);
    let report = on_drum.wire_report().expect("the snare has wires");
    assert!(
        report.contact_samples > 0,
        "the wires never touched the head"
    );
    // The wires' first contact is the head's push; the rattle needs them to fly and come back.
    let first_return_ms = 5.0;
    let early = (first_return_ms / 1000.0 * RATE) as usize;
    let difference_early: f64 = on[..early]
        .iter()
        .zip(&off[..early])
        .map(|(a, b)| f64::from(a - b).powi(2))
        .sum();
    let difference_late: f64 = on[early..(0.1 * RATE) as usize]
        .iter()
        .zip(&off[early..(0.1 * RATE) as usize])
        .map(|(a, b)| f64::from(a - b).powi(2))
        .sum();
    assert!(
        difference_late > 10.0 * difference_early,
        "the buzz is at the strike"
    );
    assert!(on_drum.is_idle(), "the wired snare did not park");
    assert!(on.iter().all(|s| s.is_finite()));
}

/// The two heads' air coupling must not feed energy in: a nearly lossless snare with no cascade (the
/// cascade drains energy upward and once hid this) keeps falling. The coupling's force, read before
/// the heads' free motion and applied after it, grew a 2 s head to 10⁴ times full scale in 1.4 s.
#[test]
fn a_long_ringing_pair_of_heads_does_not_gain_energy() {
    let long = |setup: mxm_model_drums_dsp::HeadSetup| mxm_model_drums_dsp::HeadSetup {
        loss_t60_low_s: 5.0,
        loss_t60_high_s: 5.0,
        ..setup
    };
    let base = snare_14_body();
    let spec = DrumSpec {
        batter: long(base.batter),
        resonant: base.resonant.map(long),
        cascade_rate: 0.0,
        ..base
    };
    let (_, out) = strike_and_run(spec, 1.0, 3.0);
    let window = (0.25 * RATE) as usize;
    let levels: Vec<f64> = out.chunks(window).map(energy).collect();
    for pair in levels[1..].windows(2) {
        assert!(
            pair[1] < pair[0],
            "energy rose between quarter seconds: {levels:?}"
        );
    }
}

/// A kick whose heads are tuned alike and ring long, with no pillow: radiating together
/// (`DrumSpec::mutual_radiation`), the member whose heads move in and out in turn hardly radiates.
fn alike_heads(mutual_radiation: f64) -> DrumSpec {
    let open = |setup: mxm_model_drums_dsp::HeadSetup| mxm_model_drums_dsp::HeadSetup {
        fundamental_hz: 50.0,
        loss_t60_low_s: 5.0,
        loss_t60_high_s: 5.0,
        muffle_t60_s: f64::INFINITY,
        ..setup
    };
    let base = kick_22();
    DrumSpec {
        batter: open(base.batter),
        resonant: base.resonant.map(open),
        radiation_scale: 1.0,
        mutual_radiation,
        ..base
    }
}

/// Two heads radiating together (the two-source law, the plan's revision 23): the member that does
/// not breathe keeps ringing while the heads radiating alone die away. From 1.5 s the modes with
/// nodal diameters, which hardly radiate either way, carry the sound.
#[test]
fn heads_radiating_together_keep_one_member_ringing() {
    let late = |mutual| {
        let (_, out) = strike_and_run(alike_heads(mutual), 0.8, 1.0);
        energy(&out[(0.25 * RATE) as usize..(0.75 * RATE) as usize])
    };
    let (apart, together) = (late(0.0), late(1.0));
    assert!(
        together > 4.0 * apart,
        "late energy apart {apart:.3e}, together {together:.3e}"
    );
}

/// The mutual radiation is symmetric and no more than the heads' own, so it cannot feed energy in.
#[test]
fn heads_radiating_together_do_not_gain_energy() {
    let (_, out) = strike_and_run(alike_heads(1.0), 1.0, 3.0);
    let window = (0.25 * RATE) as usize;
    let levels: Vec<f64> = out.chunks(window).map(energy).collect();
    for pair in levels[1..].windows(2) {
        assert!(
            pair[1] < pair[0],
            "energy rose between quarter seconds: {levels:?}"
        );
    }
}

/// A pillow damps the head's dense upper modes too (`DrumSpec::residual_muffled`, the kick
/// fine-tuning plan): with it, a pillowed kick's noise above its explicit modes dies with the pillow.
/// Without it, Big Rusty's damped kick carried 20 dB more 1.6–6.4 kHz at 30–150 ms than its takes.
#[test]
fn a_pillow_damps_the_residual_too() {
    let late = |residual_muffled| {
        let pillowed = |setup: mxm_model_drums_dsp::HeadSetup| mxm_model_drums_dsp::HeadSetup {
            muffle_t60_s: 0.1,
            ..setup
        };
        let base = kick_22();
        let spec = DrumSpec {
            batter: pillowed(base.batter),
            resonant: base.resonant.map(pillowed),
            residual_gain: 0.05,
            residual_muffled,
            ..base
        };
        let (_, out) = strike_and_run(spec, 0.8, 0.3);
        energy(&out[(0.1 * RATE) as usize..])
    };
    let (own, muffled) = (late(false), late(true));
    assert!(
        muffled < 0.5 * own,
        "energy after 100 ms: residual's own loss {own:.3e}, with the pillow {muffled:.3e}"
    );
}

/// Solved within the sample (`DrumSpec::implicit_contact`), a lossy felt damps the contact instead of
/// pumping it: read one sample late, the loss term chased the head's patch and nearly doubled a
/// middle strike's peak force (75 against 40 N) while chattering at a fixed number of samples.
#[test]
fn a_lossy_felt_does_not_pump_the_implicit_contact() {
    let peak = |loss: f64| {
        let base = kick_22();
        let spec = DrumSpec {
            implicit_contact: true,
            striker: mxm_model_drums_dsp::StrikerSpec {
                mass_kg: 0.084,
                loss,
                ..base.striker
            },
            ..base
        };
        let (drum, out) = strike_and_run(spec, 0.5, 0.3);
        assert!(out.iter().all(|s| s.is_finite()));
        drum.last_strike().peak_force
    };
    let (gentle, lossy) = (peak(0.05), peak(1.0));
    assert!(
        lossy <= 1.2 * gentle,
        "peak force: felt loss 0.05 {gentle:.1} N, felt loss 1 {lossy:.1} N"
    );
}

/// A port as a Helmholtz resonator (`DrumSpec::port_radius_m`): its air relieves the shell and
/// pushes back without feeding the drum energy, and a microphone at its opening hears it below 60 Hz.
/// Outside the drum it takes from what the heads give there, as a ported box does below its port's
/// resonance: the plug moves out as the heads move in.
#[test]
fn a_port_rings_low_and_does_not_gain_energy() {
    let ported = |heard_m: f64| DrumSpec {
        port_radius_m: 0.05,
        port_damping: 0.2,
        port_heard_m: heard_m,
        ..kick_22()
    };
    let (_, out) = strike_and_run(ported(0.1), 1.0, 2.0);
    assert!(out.iter().all(|s| s.is_finite()));
    let window = (0.25 * RATE) as usize;
    let levels: Vec<f64> = out.chunks(window).map(energy).collect();
    // Falling each quarter second, or parked at exact silence.
    for pair in levels[1..].windows(2) {
        assert!(
            pair[1] < pair[0] || pair[0] == 0.0,
            "energy rose between quarter seconds: {levels:?}"
        );
    }
    // Below 60 Hz over the first 200 ms, through a one-pole low-pass run forward and back.
    let low = |x: &[f32]| {
        let a = (-std::f64::consts::TAU * 60.0 / RATE).exp();
        let n = (0.2 * RATE) as usize;
        let mut y = vec![0.0f64; n];
        let mut z = 0.0;
        for (v, &s) in y.iter_mut().zip(x) {
            z = a * z + (1.0 - a) * f64::from(s);
            *v = z;
        }
        let mut z = 0.0;
        for v in y.iter_mut().rev() {
            z = a * z + (1.0 - a) * *v;
            *v = z;
        }
        y.iter().map(|v| v * v).sum::<f64>()
    };
    let (_, unheard) = strike_and_run(ported(0.0), 1.0, 0.3);
    let (heard, alone) = (low(&out), low(&unheard));
    assert!(
        heard < alone / 1.5 || heard > 1.5 * alone,
        "below 60 Hz: heard at 0.1 m {heard:.3e}, not heard {alone:.3e}"
    );
}

/// A filled shell loses as it is compressed (`DrumSpec::air_loss_s`): a dashpot on the heads'
/// breathing alone, which takes energy out and never puts it in.
#[test]
fn a_filled_shell_loses_and_does_not_gain_energy() {
    let filled = |air_loss_s: f64| DrumSpec {
        air_loss_s,
        ..kick_22()
    };
    let (_, lossy) = strike_and_run(filled(0.001), 1.0, 2.0);
    assert!(lossy.iter().all(|s| s.is_finite()));
    let window = (0.25 * RATE) as usize;
    let levels: Vec<f64> = lossy.chunks(window).map(energy).collect();
    for pair in levels[1..].windows(2) {
        assert!(
            pair[1] < pair[0] || pair[0] == 0.0,
            "energy rose between quarter seconds: {levels:?}"
        );
    }
    let (_, lossless) = strike_and_run(filled(0.0), 1.0, 2.0);
    let after = |x: &[f32]| energy(&x[(0.05 * RATE) as usize..(0.3 * RATE) as usize]);
    assert!(
        after(&lossy) < after(&lossless),
        "50-300 ms: lossy {:.3e}, lossless {:.3e}",
        after(&lossy),
        after(&lossless)
    );
}

/// A pillow that lets go (`DrumSpec::pillow_resistance`, `pillow_stiffness`) pushes a head back only
/// while the head presses into it, and never pulls: it takes energy and puts none in.
#[test]
fn a_pillow_that_lets_go_never_feeds_the_drum() {
    let spec = DrumSpec {
        pillow_resistance: 50.0,
        pillow_stiffness: 10_000.0,
        pillow_preload_m: 0.0,
        pillow_at: 0.5,
        pillow_patch: 0.25,
        ..kick_22()
    };
    let (_, out) = strike_and_run(spec, 1.0, 2.0);
    assert!(out.iter().all(|s| s.is_finite()));
    let window = (0.25 * RATE) as usize;
    let levels: Vec<f64> = out.chunks(window).map(energy).collect();
    for pair in levels[1..].windows(2) {
        assert!(
            pair[1] < pair[0] || pair[0] == 0.0,
            "energy rose between quarter seconds: {levels:?}"
        );
    }
    let (_, free) = strike_and_run(kick_22(), 1.0, 2.0);
    assert!(
        energy(&out[window..]) < energy(&free[window..]),
        "the pillow takes energy"
    );
}

/// A filled shell (`DrumSpec::shell_fill`) softens its air spring and slows its sound, and stays
/// passive.
#[test]
fn a_filled_shell_stays_passive() {
    let spec = DrumSpec {
        shell_fill: 1.0,
        ..kick_22()
    };
    let (_, out) = strike_and_run(spec, 1.0, 2.0);
    assert!(out.iter().all(|s| s.is_finite()));
    let window = (0.25 * RATE) as usize;
    let levels: Vec<f64> = out.chunks(window).map(energy).collect();
    for pair in levels[1..].windows(2) {
        assert!(
            pair[1] < pair[0] || pair[0] == 0.0,
            "energy rose between quarter seconds: {levels:?}"
        );
    }
    let (_, empty) = strike_and_run(kick_22(), 1.0, 0.1);
    assert!(
        out[..empty.len()] != empty[..],
        "a filled shell sounds different"
    );
}

/// The microphone's low cut (`DrumSpec::mic_low_cut_hz`) passes no steady pressure: a kick heard
/// inside its shell through a 25 Hz cut holds a far smaller net push against its level than without
/// it, and keeps most of its level, which lies above the corner.
#[test]
fn the_microphones_low_cut_passes_no_steady_push() {
    let render = |cut: f64| {
        let spec = DrumSpec {
            mic_inside: true,
            mic_low_cut_hz: cut,
            ..kick_22()
        };
        strike_and_run(spec, 0.8, 1.0).1
    };
    let (open, cut) = (render(0.0), render(25.0));
    let rms = |x: &[f32]| (energy(x) / x.len() as f64).sqrt();
    let push =
        |x: &[f32]| x.iter().map(|&s| f64::from(s)).sum::<f64>().abs() / x.len() as f64 / rms(x);
    assert!(
        push(&cut) < 0.1 * push(&open),
        "net push against RMS: {:.2e} without the cut, {:.2e} with it",
        push(&open),
        push(&cut)
    );
    assert!(
        rms(&cut) > 0.5 * rms(&open),
        "level: {:.3e} without the cut, {:.3e} with it",
        rms(&open),
        rms(&cut)
    );
}

/// A slack resonant head lets the wires sink deep into their contact, whose stiffness grows with the
/// compression until the one-sample-delay loop can no longer hold it. These are settings a corpus fit
/// reached: a 10-inch snare, 14.5-mil heads at 80 and 88 Hz, a 4.2-inch shell, the long internal
/// loss, the wires two thirds nearer, struck at the centre. They blew up within 90 ms. The contact's
/// stiffness is now capped at a safe share of the loop's limit.
#[test]
fn wires_under_a_slack_resonant_head_stay_bounded() {
    use mxm_model_drums_dsp::reference::snare_14;
    use mxm_model_drums_dsp::{HeadSetup, WireGroupSpec, WireSetSpec};
    let slack = |setup: HeadSetup, hz: f64| HeadSetup {
        head: mxm_model_drums_dsp::HeadSpec {
            radius_m: 5.0 * 0.0254,
            surface_density: setup.head.surface_density * 1.4528,
            thickness_m: setup.head.thickness_m * 1.4528,
            ..setup.head
        },
        fundamental_hz: hz,
        loss_t60_low_s: 4.0,
        loss_t60_high_s: 0.3,
        ..setup
    };
    let base = snare_14();
    let wires = base.wires.map(|w| WireSetSpec {
        groups: w.groups.map(|g| WireGroupSpec {
            gap_m: g.gap_m * 0.656,
            ..g
        }),
        ..w
    });
    let spec = DrumSpec {
        batter: slack(base.batter, 80.0),
        resonant: base.resonant.map(|r| slack(r, 88.0)),
        wires,
        shell_depth_m: 4.23 * 0.0254,
        strike_radius: 0.0,
        ..base
    };
    let (_, out) = strike_and_run(spec, 0.668, 1.0);
    assert!(out.iter().all(|s| s.is_finite()), "non-finite output");
    let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(peak < 4.0, "peak {peak}");
    let window = (0.1 * RATE) as usize;
    let early = energy(&out[window..2 * window]);
    let late = energy(&out[8 * window..9 * window]);
    assert!(late < early, "energy grew: {early} -> {late}");
}

/// Wires resting on the head (a zero gap) are hit by it whenever it comes back from moving away, so
/// with the landings driving the buzz they keep slapping while the head rings; wires held off by a gap
/// stop once the head moves less than the gap (the plan's revision 21).
#[test]
fn resting_wires_keep_slapping_after_gapped_ones_stop() {
    use mxm_model_drums_dsp::reference::snare_14;
    use mxm_model_drums_dsp::{WireGroupSpec, WireSetSpec};
    let with_gap = |gap_m: f64| {
        let base = snare_14();
        DrumSpec {
            wires: base.wires.map(|w| WireSetSpec {
                groups: w.groups.map(|g| WireGroupSpec { gap_m, ..g }),
                buzz_t60_s: 0.15,
                impact_gain: 0.005,
                randomised_after_returns: 30.0,
                ..w
            }),
            // The dense residual's noise would sit under the buzz in both; the wires are the question.
            residual_gain: 0.0,
            ..base
        }
    };
    // The buzz lives above the heads' modes: the third difference weights a 5 kHz buzz about 650
    // times more than a ring near 1.7 kHz.
    let late_buzz = |out: &[f32]| {
        out[(0.5 * RATE) as usize..(0.8 * RATE) as usize]
            .windows(4)
            .map(|p| {
                f64::from(p[3]) - 3.0 * f64::from(p[2]) + 3.0 * f64::from(p[1]) - f64::from(p[0])
            })
            .map(|d| d * d)
            .sum::<f64>()
    };
    let (_, gapped) = strike_and_run(with_gap(0.2e-3), 0.8, 1.0);
    let (drum, resting) = strike_and_run(with_gap(0.0), 0.8, 8.0);
    assert!(resting.iter().all(|s| s.is_finite()));
    assert!(
        late_buzz(&resting) > 10.0 * late_buzz(&gapped),
        "late buzz {} against {}",
        late_buzz(&resting),
        late_buzz(&gapped)
    );
    assert!(drum.is_idle(), "the snare with resting wires did not park");
}

/// Wires pressed on by the strainer (a negative gap) stay in contact with the head, so their contact
/// is read after both have moved (`Wires::step`). Read before the head moved, the lag held a preloaded
/// snare at −33 dB indefinitely; now it comes to rest and parks.
#[test]
fn preloaded_wires_come_to_rest() {
    use mxm_model_drums_dsp::reference::snare_14;
    use mxm_model_drums_dsp::{WireGroupSpec, WireSetSpec};
    let base = snare_14();
    let spec = DrumSpec {
        wires: base.wires.map(|w| WireSetSpec {
            groups: w.groups.map(|g| WireGroupSpec { gap_m: -2e-6, ..g }),
            ..w
        }),
        ..base
    };
    let (drum, out) = strike_and_run(spec, 0.8, 8.0);
    assert!(out.iter().all(|s| s.is_finite()));
    let late: f64 = out[(6.0 * RATE) as usize..]
        .iter()
        .map(|&s| f64::from(s).powi(2))
        .sum();
    assert!(late < 1e-12, "still sounding at 6-8 s: {late}");
    assert!(drum.is_idle(), "the preloaded snare did not park");
}
