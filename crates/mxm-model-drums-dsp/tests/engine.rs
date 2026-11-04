//! The sixteen-slot engine: silence, the reference at zero, the retrigger's and the choke's fades,
//! the kit's rings that ring on, routes, and the controls a model does not use.

use mxm_model_drums_dsp::engine::{
    Engine, Fall, MODELS, ModelId, ModelLibrary, ModulationPatch, OutputFrame, Route, RouteSource,
    RouteTarget, SlotPatch, TriggerGroup,
};
use mxm_model_drums_dsp::{SLOT_COUNT, SynthKick};
use mxm_model_drums_dsp::{damped_kick, kit, ringing_kick, twf_snare};
use mxm_part_routing::Destination;

const RATE: f32 = 48_000.0;

/// Every slot to its own output, so a slot's signal is read before Pan.
fn own_outputs() -> [Destination; SLOT_COUNT] {
    std::array::from_fn(Destination::Auxiliary)
}

fn engine(destinations: &[Destination; SLOT_COUNT]) -> Engine {
    let mut e = Engine::new();
    e.set_sample_rate(RATE);
    e.reset_output_destinations(destinations);
    e
}

fn hit(
    e: &mut Engine,
    patches: &[SlotPatch; SLOT_COUNT],
    m: &ModulationPatch,
    slot: usize,
    v: f32,
) {
    let mut t = TriggerGroup::new();
    t.push(slot, v);
    e.trigger_group(patches, m, t);
}

fn run(
    e: &mut Engine,
    patches: &[SlotPatch; SLOT_COUNT],
    m: &ModulationPatch,
    destinations: &[Destination; SLOT_COUNT],
    samples: usize,
) -> Vec<OutputFrame> {
    (0..samples)
        .map(|_| e.process_routed(patches, m, destinations))
        .collect()
}

fn slot_out(frames: &[OutputFrame], slot: usize) -> Vec<f32> {
    frames.iter().map(|f| f.individual[slot]).collect()
}

#[test]
fn an_idle_engine_is_exact_silence() {
    let d = [Destination::Main; SLOT_COUNT];
    let mut e = engine(&d);
    let frames = run(
        &mut e,
        &[SlotPatch::default(); SLOT_COUNT],
        &ModulationPatch::default(),
        &d,
        4_800,
    );
    assert!(frames.iter().all(|f| *f == OutputFrame::default()));
    assert!(!e.is_active());
}

/// At zero controls a slot plays the Ringing kick's reference exactly, and it parks at exact zeros.
#[test]
fn a_hit_at_zero_is_the_reference_and_rings_out() {
    let d = own_outputs();
    let mut e = engine(&d);
    let patches = [SlotPatch::default(); SLOT_COUNT];
    let m = ModulationPatch::default();
    hit(&mut e, &patches, &m, 3, 0.8);
    let seconds = 10;
    let out = slot_out(&run(&mut e, &patches, &m, &d, seconds * RATE as usize), 3);
    let mut kick = SynthKick::new(ringing_kick::reference(), f64::from(RATE));
    // The engine's velocity is the host's `f32`.
    kick.strike(f64::from(0.8f32));
    let mut want = vec![0.0f32; out.len()];
    kick.render(&mut want);
    assert_eq!(out, want);
    assert!(!e.is_active(), "still ringing after {seconds} s");
    assert!(out[out.len() - 4_800..].iter().all(|&s| s == 0.0));
}

/// The loudest a slot can be: every control at an end, at full velocity. A stated bound, not a limit.
#[test]
fn every_control_at_its_ends_stays_finite_and_bounded() {
    let d = own_outputs();
    let m = ModulationPatch::default();
    for end in [-1.0f32, 1.0] {
        for pattern in 0..4u32 {
            let mut e = engine(&d);
            let mut patch = SlotPatch::default();
            for (k, c) in patch.controls.iter_mut().enumerate() {
                // All at one end, then alternating patterns of both.
                *c = if pattern == 0 || (k as u32 >> (pattern - 1)) & 1 == 0 {
                    end
                } else {
                    -end
                };
            }
            let patches = [patch; SLOT_COUNT];
            hit(&mut e, &patches, &m, 0, 1.0);
            let out = slot_out(&run(&mut e, &patches, &m, &d, RATE as usize / 2), 0);
            let peak = out.iter().fold(0.0f32, |p, s| p.max(s.abs()));
            assert!(out.iter().all(|s| s.is_finite()));
            assert!(peak < 16.0, "{end} pattern {pattern}: peak {peak}");
        }
    }
}

/// A retrigger fades the ring it cuts over 5 ms, and the new hit plays as if alone.
#[test]
fn a_retrigger_fades_the_old_ring_and_starts_the_new_one_clean() {
    let d = own_outputs();
    let patches = [SlotPatch::default(); SLOT_COUNT];
    let m = ModulationPatch::default();
    let gap = 4_000;
    let after = 1_000;
    let mut both = engine(&d);
    hit(&mut both, &patches, &m, 0, 1.0);
    let mut out = slot_out(&run(&mut both, &patches, &m, &d, gap), 0);
    hit(&mut both, &patches, &m, 0, 0.6);
    out.extend(slot_out(&run(&mut both, &patches, &m, &d, after), 0));

    let mut first = engine(&d);
    hit(&mut first, &patches, &m, 0, 1.0);
    let old = slot_out(&run(&mut first, &patches, &m, &d, gap + after), 0);
    let mut second = engine(&d);
    hit(&mut second, &patches, &m, 0, 0.6);
    let new = slot_out(&run(&mut second, &patches, &m, &d, after), 0);

    let step = 1.0 / (RATE * 0.005);
    for k in 0..after {
        let fade = (1.0 - k as f32 * step).max(0.0);
        let want = new[k] + old[gap + k] * fade;
        assert!(
            (out[gap + k] - want).abs() < 1e-6,
            "sample {k}: {} not {want}",
            out[gap + k]
        );
    }
}

/// The slot's output, `slot` struck at each `(sample, velocity)` and run to `samples`.
fn struck(patches: &[SlotPatch; SLOT_COUNT], hits: &[(usize, f32)], samples: usize) -> Vec<f32> {
    let d = own_outputs();
    let m = ModulationPatch::default();
    let mut e = engine(&d);
    let mut out = Vec::with_capacity(samples);
    let mut at = 0;
    for &(when, v) in hits {
        out.extend(slot_out(&run(&mut e, patches, &m, &d, when - at), 0));
        hit(&mut e, patches, &m, 0, v);
        at = when;
    }
    out.extend(slot_out(&run(&mut e, patches, &m, &d, samples - at), 0));
    out
}

fn energy(x: &[f32]) -> f32 {
    x.iter().map(|s| s * s).sum()
}

/// A kit model's hits ring on (the owner, 2026-10-16: "If weak hit is hit it should just be
/// added"): a quiet hit on a loud crash's ring, quieter than the ring, is the two rings summed.
#[test]
fn a_kit_hit_rings_on_under_the_next() {
    let patches = [SlotPatch {
        model: ModelId::CRASH_17,
        ..SlotPatch::default()
    }; SLOT_COUNT];
    let (gap, len) = (4_000, 20_000);
    let both = struck(&patches, &[(0, 1.0), (gap, 0.05)], len);
    let loud = struck(&patches, &[(0, 1.0)], len);
    let quiet = struck(&patches, &[(gap, 0.05)], len);
    for k in 0..len {
        let want = loud[k] + quiet[k];
        assert!(
            (both[k] - want).abs() < 1e-5,
            "sample {k}: {} not {want}",
            both[k]
        );
    }
}

/// A newer hit louder than the ring takes over (the owner, 2026-10-16: "When that happens all
/// sounds should just change to the new sound"): the old rings fade once the new one is louder than
/// them together, and from then on the slot plays the new hit alone.
#[test]
fn a_louder_hit_takes_over_the_ring() {
    let patches = [SlotPatch {
        model: ModelId::CRASH_17,
        ..SlotPatch::default()
    }; SLOT_COUNT];
    let (gap, len) = (24_000, 40_000);
    let both = struck(&patches, &[(0, 1.0), (gap, 1.0)], len);
    let new = struck(&patches, &[(gap, 1.0)], len);
    let loud = struck(&patches, &[(0, 1.0)], len);
    // The old ring is gone within 0.2 s of the new hit: the new one's 0.1 s attack, its loudness
    // over the old averaged over 50 ms, then the 5 ms fade.
    let after = gap + 9_600;
    for k in after..len {
        assert!(
            (both[k] - new[k]).abs() < 1e-6,
            "sample {k}: {} not {}",
            both[k],
            new[k]
        );
    }
    assert!(energy(&loud[after..len]) > 0.0);
}

/// A choke is its cymbal under a hand: the free cymbal's output split at 500 Hz, each half times its
/// fall from the grab on, the fast fall to the knee and the slow one after it, until the voice stops.
/// The China choke, struck at the strength it was recorded at.
#[test]
fn a_choke_is_its_cymbal_under_the_grab() {
    let len = 2 * RATE as usize;
    let choked = MODELS[ModelId::CHINA_18_CHOKE.index().unwrap()];
    let render = |model| {
        struck(
            &[SlotPatch {
                model,
                ..SlotPatch::default()
            }; SLOT_COUNT],
            &[(0, choked.struck_at.unwrap())],
            len,
        )
    };
    let (free, choke) = (render(ModelId::CHINA_18), render(ModelId::CHINA_18_CHOKE));
    let grab = choked.grab.unwrap();
    let step = |fall: Fall, held: f32| {
        let per = |db_per_s: f32| 10f32.powf(-db_per_s / (20.0 * RATE));
        held * if held > 10f32.powf(-fall.knee_db / 20.0) {
            per(fall.db_per_s)
        } else {
            per(fall.then_db_per_s)
        }
    };
    let cross = 1.0 - (-std::f32::consts::TAU * 500.0 / RATE).exp();
    let after = (grab.after_s * RATE).round() as usize;
    let peak = free.iter().fold(0.0f32, |p, s| p.max(s.abs()));
    let (mut split, mut lows, mut highs) = (0.0f32, 1.0f32, 1.0f32);
    for k in 0..len {
        split += cross * (free[k] - split);
        let mut want = free[k];
        if k + 1 > after {
            lows = step(grab.lows, lows);
            highs = step(grab.highs, highs);
            want = if lows.max(highs) < 1e-5 {
                0.0
            } else {
                split * lows + (free[k] - split) * highs
            };
        }
        assert!(
            (choke[k] - want).abs() <= 1e-6 * peak,
            "sample {k}: {} not {want}",
            choke[k]
        );
    }
    assert!(choke[after / 2] != 0.0 && choke[len - 1].abs() < 1e-3 * peak);
}

/// A sound recorded at one strength plays that strength's tone at every velocity, its velocity
/// setting only its level: the China choke struck at half its recorded strength is the same hit,
/// 8 dB down.
#[test]
fn a_sound_struck_at_one_strength_changes_only_its_level() {
    let patches = [SlotPatch {
        model: ModelId::CHINA_18_CHOKE,
        ..SlotPatch::default()
    }; SLOT_COUNT];
    let at = MODELS[ModelId::CHINA_18_CHOKE.index().unwrap()]
        .struck_at
        .unwrap();
    let len = RATE as usize;
    let full = struck(&patches, &[(0, at)], len);
    let half = struck(&patches, &[(0, at / 2.0)], len);
    let gain = 10f32.powf(-8.0 / 20.0);
    let peak = full.iter().fold(0.0f32, |p, s| p.max(s.abs()));
    assert!(peak > 0.0);
    for (k, (h, f)) in half.iter().zip(&full).enumerate() {
        assert!(
            (h - f * gain).abs() <= 1e-6 * peak,
            "sample {k}: {h} not {}",
            f * gain
        );
    }
}

/// A struck slot ends the ring of another in its choke group within 5 ms; a slot outside it rings on.
#[test]
fn a_choke_group_ends_the_others_ring_within_its_fade() {
    let d = own_outputs();
    let m = ModulationPatch::default();
    let mut patches = [SlotPatch::default(); SLOT_COUNT];
    patches[0].choke_group = 2;
    patches[1].choke_group = 2;
    let mut e = engine(&d);
    let mut t = TriggerGroup::new();
    t.push(0, 1.0);
    t.push(2, 1.0);
    e.trigger_group(&patches, &m, t);
    run(&mut e, &patches, &m, &d, 2_000);
    hit(&mut e, &patches, &m, 1, 1.0);
    let frames = run(&mut e, &patches, &m, &d, 2_000);
    let fade = (RATE * 0.005) as usize + 1;
    assert!(slot_out(&frames, 0)[fade..].iter().all(|&s| s == 0.0));
    assert!(slot_out(&frames, 2)[fade..].iter().any(|&s| s != 0.0));
    assert!(slot_out(&frames, 1)[fade..].iter().any(|&s| s != 0.0));
}

/// The closed hi-hat closes the open one in its choke group: from the cut, the free open hat split
/// at 500 Hz, each half times its fall (`Model::close`), the ring still sounding after the de-click.
#[test]
fn a_choke_group_closes_the_open_hi_hat() {
    let d = own_outputs();
    let m = ModulationPatch::default();
    let mut patches = [SlotPatch {
        model: ModelId::HIHAT_OPEN,
        choke_group: 1,
        ..SlotPatch::default()
    }; SLOT_COUNT];
    patches[1].model = ModelId::HIHAT_CLOSED;
    let (cut, len) = (2_400, RATE as usize);
    let render = |closed: bool| {
        let mut e = engine(&d);
        hit(&mut e, &patches, &m, 0, 0.7);
        let mut out = slot_out(&run(&mut e, &patches, &m, &d, cut), 0);
        if closed {
            hit(&mut e, &patches, &m, 1, 0.7);
        }
        out.extend(slot_out(&run(&mut e, &patches, &m, &d, len), 0));
        out
    };
    let (free, closed) = (render(false), render(true));
    let close = MODELS[ModelId::HIHAT_OPEN.index().unwrap()].close.unwrap();
    let step = |fall: Fall, held: f32| {
        let per = |db_per_s: f32| 10f32.powf(-db_per_s / (20.0 * RATE));
        held * if held > 10f32.powf(-fall.knee_db / 20.0) {
            per(fall.db_per_s)
        } else {
            per(fall.then_db_per_s)
        }
    };
    let cross = 1.0 - (-std::f32::consts::TAU * 500.0 / RATE).exp();
    let peak = free.iter().fold(0.0f32, |p, s| p.max(s.abs()));
    let (mut split, mut lows, mut highs) = (0.0f32, 1.0f32, 1.0f32);
    for k in 0..free.len() {
        split += cross * (free[k] - split);
        let mut want = free[k];
        if k >= cut {
            lows = step(close.lows, lows);
            highs = step(close.highs, highs);
            want = split * lows + (free[k] - split) * highs;
        }
        assert!(
            (closed[k] - want).abs() <= 1e-6 * peak,
            "sample {k}: {} not {want}",
            closed[k]
        );
    }
    let fade = (RATE * 0.005) as usize + 1;
    assert!(closed[cut + fade..cut + 2 * fade].iter().any(|&s| s != 0.0));
}

/// Controls 17–20 are the kick's exact no-ops, set directly or through routes.
#[test]
fn the_controls_the_kick_does_not_use_move_nothing() {
    let d = own_outputs();
    let m = ModulationPatch {
        wheel: [1.0; SLOT_COUNT],
        ..ModulationPatch::default()
    };
    let plain = [SlotPatch::default(); SLOT_COUNT];
    let mut busy = SlotPatch::default();
    busy.controls[16..].copy_from_slice(&[0.7, -1.0, 0.3, 1.0]);
    for (r, route) in busy.routes.iter_mut().enumerate() {
        *route = Route {
            source: RouteSource::Wheel,
            target: RouteTarget::Control(17 + r as u8),
            amount: 0.9,
        };
    }
    let busy = [busy; SLOT_COUNT];
    let render = |patches: &[SlotPatch; SLOT_COUNT]| {
        let mut e = engine(&d);
        hit(&mut e, patches, &m, 5, 0.9);
        slot_out(&run(&mut e, patches, &m, &d, 4_800), 5)
    };
    assert_eq!(render(&plain), render(&busy));
}

/// A route moves its control as far as its source times its amount, and on Level it is the
/// collection's amplitude law: Velocity at full amount plays a half-velocity hit at half the level.
#[test]
fn routes_move_their_targets_by_source_times_amount() {
    let d = own_outputs();
    let m = ModulationPatch {
        wheel: [1.0; SLOT_COUNT],
        ..ModulationPatch::default()
    };
    let render = |patch: SlotPatch, v: f32| {
        let patches = [patch; SLOT_COUNT];
        let mut e = engine(&d);
        hit(&mut e, &patches, &m, 0, v);
        slot_out(&run(&mut e, &patches, &m, &d, 4_800), 0)
    };
    let mut direct = SlotPatch::default();
    direct.controls[0] = 0.25;
    let mut routed = SlotPatch::default();
    routed.routes[2] = Route {
        source: RouteSource::Wheel,
        target: RouteTarget::Control(1),
        amount: 0.25,
    };
    assert_eq!(render(direct, 1.0), render(routed, 1.0));

    let mut level = SlotPatch::default();
    level.routes[0] = Route {
        source: RouteSource::Velocity,
        target: RouteTarget::Level,
        amount: 1.0,
    };
    let halved: Vec<f32> = render(SlotPatch::default(), 0.5)
        .iter()
        .map(|s| s * 0.5)
        .collect();
    assert_eq!(render(level, 0.5), halved);
}

/// A model this build does not play is silence, and reset silences a ring at once.
#[test]
fn unavailable_models_are_silent_and_reset_is_immediate() {
    let d = own_outputs();
    let m = ModulationPatch::default();
    for id in [
        ModelId::OFF,
        ModelId::MEMBRANE_KICK,
        ModelId::MEMBRANE_SNARE,
        ModelId(255),
    ] {
        let patches = [SlotPatch {
            model: id,
            ..SlotPatch::default()
        }; SLOT_COUNT];
        let mut e = engine(&d);
        hit(&mut e, &patches, &m, 0, 1.0);
        assert!(
            run(&mut e, &patches, &m, &d, 480)
                .iter()
                .all(|f| *f == OutputFrame::default())
        );
    }
    let patches = [SlotPatch::default(); SLOT_COUNT];
    let mut e = engine(&d);
    hit(&mut e, &patches, &m, 0, 1.0);
    run(&mut e, &patches, &m, &d, 480);
    e.reset();
    assert!(!e.is_active());
    assert!(
        run(&mut e, &patches, &m, &d, 480)
            .iter()
            .all(|f| *f == OutputFrame::default())
    );
}

/// At zero the general controls are the reference exactly; each end is its stated reach.
#[test]
fn the_general_controls_map_to_their_stated_ranges() {
    use mxm_model_drums_dsp::Controls;
    let zero = [0.0f32; ringing_kick::CONTROLS];
    assert_eq!(ringing_kick::controls(&zero), (Controls::default(), 1.0));
    let at = |k: usize, v: f32| {
        let mut c = zero;
        c[k - 1] = v;
        ringing_kick::controls(&c)
    };
    assert_eq!(at(1, 1.0).0.tune, 24.0);
    assert_eq!(at(2, -1.0).0.decay, [0.125; 4]);
    assert_eq!(at(6, -1.0).0.pitch_depth, 0.0);
    assert_eq!(at(6, 1.0).0.pitch_depth, 4.0);
    assert_eq!(at(5, -1.0).1, 0.0);
    assert_eq!(at(8, 1.0).0.mix_db[0], 12.0);
    assert_eq!(at(8, -1.0).0.mix_db[0], f64::NEG_INFINITY);
    assert_eq!(at(16, 1.0).0.noise_decay, 8.0);
}

/// Each control's reading is its own effect: the panel's units come from the mapping itself.
#[test]
fn each_controls_reading_is_what_it_does() {
    use ringing_kick::{Reading, reading};
    assert_eq!(reading(1, 0.5), Reading::Semitones(12.0));
    assert_eq!(reading(2, 1.0), Reading::Times(8.0));
    assert_eq!(reading(5, 1.0), Reading::Times(4.0));
    assert_eq!(reading(10, -1.0), Reading::Decibels(f64::NEG_INFINITY));
    assert_eq!(reading(14, 0.5), Reading::Decibels(6.0));
    for k in 17..=20 {
        assert_eq!(reading(k, 1.0), Reading::Unused);
    }
}

/// At zero controls a slot set to each model after the kick plays that model's reference exactly,
/// and its ring ends: the drums whose rings fit ten seconds, and the kit's kick, which rings on
/// (the kit's cymbals ring long, and a debug build renders their metal slowly: `kit` holds them to
/// their references through the same voice).
#[test]
fn every_models_hit_at_zero_is_its_reference() {
    for model in MODELS[1..]
        .iter()
        .filter(|m| m.id.0 <= ModelId::DAMPED_KICK.0)
    {
        let d = own_outputs();
        let mut e = engine(&d);
        let patches = [SlotPatch {
            model: model.id,
            ..SlotPatch::default()
        }; SLOT_COUNT];
        let m = ModulationPatch::default();
        hit(&mut e, &patches, &m, 2, 0.8);
        let seconds = 10;
        let out = slot_out(&run(&mut e, &patches, &m, &d, seconds * RATE as usize), 2);
        let mut voice = SynthKick::new((model.reference)(), f64::from(RATE));
        voice.strike(f64::from(0.8f32));
        let mut want = vec![0.0f32; out.len()];
        voice.render(&mut want);
        assert_eq!(out, want, "model {}", model.id.0);
        assert!(
            !e.is_active(),
            "model {} still ringing after {seconds} s",
            model.id.0
        );
    }
}

/// A slot changed from the kick to the snare fades the kick's ring over the de-click and plays the
/// snare's reference from its own hit; nothing of the kick is heard after the fade.
#[test]
fn a_model_change_fades_the_old_ring_and_plays_the_new_model() {
    let d = own_outputs();
    let mut e = engine(&d);
    let m = ModulationPatch::default();
    let kick = [SlotPatch::default(); SLOT_COUNT];
    let snare = [SlotPatch {
        model: ModelId::TWF_SNARE,
        ..SlotPatch::default()
    }; SLOT_COUNT];
    hit(&mut e, &kick, &m, 0, 1.0);
    run(&mut e, &kick, &m, &d, 2_400);
    hit(&mut e, &snare, &m, 0, 1.0);
    let out = slot_out(&run(&mut e, &snare, &m, &d, 9_600), 0);
    let mut voice = SynthKick::new(twf_snare::reference(), f64::from(RATE));
    voice.strike(1.0);
    let mut want = vec![0.0f32; out.len()];
    voice.render(&mut want);
    // The kick's fade lasts 5 ms (240 samples); after it the slot is the snare alone.
    assert_eq!(out[300..], want[300..]);
    assert!(out[..240].iter().zip(&want).any(|(a, b)| a != b));
}

/// The snare's general controls: zero its reference, each end its stated reach; its readings the
/// mapping's own, every control used.
#[test]
fn the_snares_controls_map_to_their_stated_ranges() {
    use mxm_model_drums_dsp::Controls;
    use twf_snare::{Reading, reading};
    let zero = [0.0f32; twf_snare::CONTROLS];
    assert_eq!(twf_snare::controls(&zero), (Controls::default(), 1.0));
    let at = |k: usize, v: f32| {
        let mut c = zero;
        c[k - 1] = v;
        twf_snare::controls(&c)
    };
    assert_eq!(at(2, -1.0).0.decay, [0.125; 4]);
    assert_eq!(at(2, -1.0).0.wires_decay, 0.125);
    assert_eq!(at(14, 1.0).0.mix_db[3], 12.0);
    assert_eq!(at(15, 1.0).0.decay[3], 8.0);
    assert_eq!(at(18, -1.0).0.wires_db, f64::NEG_INFINITY);
    assert_eq!(at(20, 1.0).0.wires_delay, 8.0);
    assert_eq!(reading(18, 0.5), Reading::Decibels(6.0));
    assert_eq!(reading(20, -1.0), Reading::Times(0.125));
    for k in 1..=twf_snare::CONTROLS {
        assert_ne!(reading(k, 1.0), Reading::Unused, "control {k}");
    }
}

/// The Damped kick's controls: zero is the reference, its fourth table and its noise are on the
/// panel, and 18–20 are unused.
#[test]
fn the_damped_kicks_controls_map_to_their_stated_ranges() {
    use damped_kick::{Reading, reading};
    use mxm_model_drums_dsp::Controls;
    let zero = [0.0f32; damped_kick::CONTROLS];
    assert_eq!(damped_kick::controls(&zero), (Controls::default(), 1.0));
    let at = |k: usize, v: f32| {
        let mut c = zero;
        c[k - 1] = v;
        damped_kick::controls(&c)
    };
    assert_eq!(at(2, -1.0).0.decay, [0.125; 4]);
    assert_eq!(at(14, 1.0).0.mix_db[3], 12.0);
    assert_eq!(at(17, 1.0).0.noise_decay, 8.0);
    for k in 1..=17 {
        assert_ne!(reading(k, 1.0), Reading::Unused, "control {k}");
    }
    for k in 18..=damped_kick::CONTROLS {
        assert_eq!(at(k, 1.0), (Controls::default(), 1.0), "control {k}");
        assert_eq!(reading(k, 1.0), Reading::Unused, "control {k}");
    }
}

/// A kit model's hit at zero is its reference: the kit's kick, its first second.
#[test]
fn a_kit_models_hit_at_zero_is_its_reference() {
    let d = own_outputs();
    let mut e = engine(&d);
    let patches = [SlotPatch {
        model: ModelId::KICK_24_OPEN,
        ..SlotPatch::default()
    }; SLOT_COUNT];
    let m = ModulationPatch::default();
    hit(&mut e, &patches, &m, 2, 0.8);
    let out = slot_out(&run(&mut e, &patches, &m, &d, RATE as usize), 2);
    let mut voice = SynthKick::new(kit::kick_24_open::reference(), f64::from(RATE));
    voice.strike(f64::from(0.8f32));
    let mut want = vec![0.0f32; out.len()];
    voice.render(&mut want);
    assert_eq!(out, want);
    assert!(out.iter().any(|s| *s != 0.0));
}

/// The kit's controls: zero its references, each end its stated reach; its readings the mapping's
/// own; 17 to 20 unused.
#[test]
fn the_kits_controls_map_to_their_stated_ranges() {
    use kit::{Reading, reading};
    use mxm_model_drums_dsp::Controls;
    let zero = [0.0f32; kit::CONTROLS];
    assert_eq!(kit::controls(&zero), (Controls::default(), 1.0));
    let at = |k: usize, v: f32| {
        let mut c = zero;
        c[k - 1] = v;
        kit::controls(&c)
    };
    assert_eq!(at(1, 1.0).0.tune, 24.0);
    assert_eq!(at(2, -1.0).0.decay, [0.125; 4]);
    assert_eq!(at(8, 1.0).0.mix_db[0], 12.0);
    assert_eq!(at(15, 1.0).0.decay[3], 8.0);
    assert_eq!(at(16, -1.0).0.noise_db, f64::NEG_INFINITY);
    assert_eq!(reading(16, 0.5), Reading::Decibels(6.0));
    for k in 17..=20 {
        assert_eq!(at(k, 1.0), (Controls::default(), 1.0));
        assert_eq!(reading(k, 1.0), Reading::Unused);
    }
}

/// **A model ignores exactly the controls it lists** (`Model::ignores`), which its panel hides:
/// each control the panel reads, moved alone to ±0.6 and struck at four strengths, renders sample
/// for sample as the model at zero if it is listed, and differs from it if it is not.
#[test]
#[ignore = "renders every model: run in release, on purpose"]
fn a_model_ignores_exactly_the_controls_it_lists() {
    const STRENGTHS: [f32; 4] = [0.1, 0.4, 0.7, 1.0];
    let d = own_outputs();
    let m = ModulationPatch::default();
    let mut library = ModelLibrary::new(RATE);
    library.build(&MODELS.map(|model| model.id));
    let mut wrong = Vec::new();
    for model in &MODELS {
        let reading: fn(usize, f32) -> kit::Reading = match model.id {
            ModelId::RINGING_KICK => ringing_kick::reading,
            ModelId::TWF_SNARE => twf_snare::reading,
            ModelId::DAMPED_KICK => damped_kick::reading,
            _ => kit::reading,
        };
        let mut play = |controls: [f32; kit::CONTROLS]| -> Vec<Vec<f32>> {
            let mut patches = [SlotPatch {
                model: ModelId::OFF,
                ..SlotPatch::default()
            }; SLOT_COUNT];
            patches[0] = SlotPatch {
                model: model.id,
                controls,
                ..SlotPatch::default()
            };
            STRENGTHS
                .iter()
                .map(|&v| {
                    let mut e = engine(&d);
                    drop(e.take_library());
                    e.prepare(&mut library, &patches.map(|p| p.model));
                    hit(&mut e, &patches, &m, 0, v);
                    slot_out(&run(&mut e, &patches, &m, &d, 24_000), 0)
                })
                .collect()
        };
        let reference = play([0.0; kit::CONTROLS]);
        let ignored: Vec<usize> = (1..=kit::CONTROLS)
            .filter(|&k| reading(k, 0.6) != kit::Reading::Unused)
            .filter(|&k| {
                [-0.6, 0.6].iter().all(|&c| {
                    let mut controls = [0.0; kit::CONTROLS];
                    controls[k - 1] = c;
                    play(controls) == reference
                })
            })
            .collect();
        if ignored != model.ignores {
            wrong.push(format!(
                "model {}: ignores {ignored:?}, lists {:?}",
                model.id.0, model.ignores
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A realtime host's handover: the engine without its library asks for a slot's new model once,
/// plays the old one until the new voices are installed, fades the old ring, and gives the old
/// voices back once silent; voices for a model the slot no longer selects come straight back.
#[test]
fn a_realtime_engine_asks_installs_and_gives_back() {
    let d = own_outputs();
    let mut e = engine(&d);
    let mut library = e.take_library().expect("a new engine holds its library");
    library.set_sample_rate(RATE);
    let m = ModulationPatch::default();
    let kick = [SlotPatch::default(); SLOT_COUNT];
    e.prepare(&mut library, &[ModelId::RINGING_KICK; SLOT_COUNT]);
    assert_eq!(e.wanting(), None);
    hit(&mut e, &kick, &m, 0, 1.0);
    run(&mut e, &kick, &m, &d, 480);

    let mut snare = kick;
    snare[0].model = ModelId::TWF_SNARE;
    run(&mut e, &snare, &m, &d, 1);
    assert_eq!(e.wanting(), Some((0, ModelId::TWF_SNARE)));
    assert_eq!(e.wanting(), None, "asked once");
    // Until it arrives the slot plays the kick.
    hit(&mut e, &snare, &m, 0, 1.0);
    let before = slot_out(&run(&mut e, &snare, &m, &d, 480), 0);
    let mut kick_voice = SynthKick::new(ringing_kick::reference(), f64::from(RATE));
    kick_voice.strike(1.0);
    let mut want = vec![0.0f32; 480];
    kick_voice.render(&mut want);
    // The earlier hit's ring fades over the first 5 ms (240 samples) in the other voice.
    assert_eq!(before[300..], want[300..]);

    // Installed, the kick fades and the snare plays from its own hit.
    let displaced = e.install(0, library.voices(ModelId::TWF_SNARE));
    assert!(
        displaced.iter().all(Option::is_none),
        "the ringing kick fades, it is not freed yet"
    );
    hit(&mut e, &snare, &m, 0, 1.0);
    let after = slot_out(&run(&mut e, &snare, &m, &d, 4_800), 0);
    let mut snare_voice = SynthKick::new(twf_snare::reference(), f64::from(RATE));
    snare_voice.strike(1.0);
    let mut want = vec![0.0f32; 4_800];
    snare_voice.render(&mut want);
    assert_eq!(after[300..], want[300..]);
    let spare = e.spare().expect("the faded kick comes back");
    assert_eq!(spare.model(), ModelId::RINGING_KICK);
    assert!(e.spare().is_none());

    // Voices for a model the slot no longer selects come straight back, and it asks again.
    let stale = e.install(1, library.voices(ModelId::TWF_SNARE));
    assert_eq!(
        stale[0].as_ref().map(|v| v.model()),
        Some(ModelId::TWF_SNARE)
    );

    // The library lets go of what no slot plays.
    library.keep(&[ModelId::TWF_SNARE]);
    assert_eq!(library.held(), vec![ModelId::TWF_SNARE]);
    drop(ModelLibrary::new(RATE));
}

/// Frozen (Resample), a struck slot plays its capture: at the capture's velocity and the reference
/// Tune and Decay it is the capture, sample for sample, and Level applies after it, as live.
#[test]
fn a_frozen_slot_plays_its_capture_with_level_after_it() {
    use mxm_model_drums_dsp::capture::{CAPTURE_VELOCITY, capture_kit};
    let d = own_outputs();
    let mut patches = [SlotPatch {
        model: ModelId::OFF,
        ..SlotPatch::default()
    }; SLOT_COUNT];
    patches[3].model = ModelId::SNARE_14_A;
    let kit = capture_kit(&patches, RATE, ModelLibrary::new(RATE)).expect("a kit");
    let captured = kit.slot(3).samples().to_vec();
    let mut e = engine(&d);
    assert!(!e.is_frozen());
    assert!(e.set_captures(Some(Box::new(kit))).is_none());
    assert!(e.is_frozen());
    let m = ModulationPatch::default();
    hit(&mut e, &patches, &m, 3, CAPTURE_VELOCITY);
    let played = slot_out(&run(&mut e, &patches, &m, &d, captured.len()), 3);
    assert_eq!(played, captured);
    assert!(!e.is_active(), "and stops at its end");

    patches[3].level = 0.5;
    hit(&mut e, &patches, &m, 3, CAPTURE_VELOCITY);
    let halved = slot_out(&run(&mut e, &patches, &m, &d, 2_000), 3);
    for (got, want) in halved.iter().zip(&captured) {
        assert!((got - 0.5 * want).abs() <= 1e-7, "{got} not {}", 0.5 * want);
    }
}

/// Frozen, a choke group's cut fades the others within the de-click, and taking the kit away plays
/// the models again, at once.
#[test]
fn a_frozen_choke_fades_and_a_kit_taken_away_plays_the_models() {
    use mxm_model_drums_dsp::capture::capture_kit;
    let d = own_outputs();
    let mut patches = [SlotPatch {
        model: ModelId::OFF,
        ..SlotPatch::default()
    }; SLOT_COUNT];
    patches[0].model = ModelId::HIHAT_OPEN;
    patches[1].model = ModelId::HIHAT_CLOSED;
    patches[0].choke_group = 1;
    patches[1].choke_group = 1;
    let kit = capture_kit(&patches, RATE, ModelLibrary::new(RATE)).expect("a kit");
    let mut e = engine(&d);
    drop(e.set_captures(Some(Box::new(kit))));
    let m = ModulationPatch::default();
    hit(&mut e, &patches, &m, 0, 0.9);
    let _ = run(&mut e, &patches, &m, &d, 4_800);
    hit(&mut e, &patches, &m, 1, 0.9);
    // The de-click is 5 ms: past it the open hat is silent.
    let after = slot_out(&run(&mut e, &patches, &m, &d, 480), 0);
    assert!(after[..240].iter().any(|s| *s != 0.0), "it fades");
    assert!(after[250..].iter().all(|s| *s == 0.0), "then it is gone");

    let taken = e.set_captures(None).expect("the kit comes back");
    assert!(
        !e.is_frozen() && !e.is_active(),
        "taking it away cuts the sound"
    );
    drop(taken);
    hit(&mut e, &patches, &m, 0, 0.9);
    let live = slot_out(&run(&mut e, &patches, &m, &d, 480), 0);
    assert!(live.iter().any(|s| *s != 0.0), "the model plays again");
}

/// Every frame of `patches` played, as bits, and the samples rested: every slot struck, choked,
/// silent for 5,000 samples in uneven pieces (slot 7's model changed halfway), struck again. Resting,
/// each piece is rested if nothing sounds.
fn rest_or_render(
    patches: &[SlotPatch; SLOT_COUNT],
    frozen: bool,
    rests: bool,
) -> (Vec<[u32; 2 + SLOT_COUNT]>, usize) {
    use mxm_model_drums_dsp::capture::capture_kit;
    use mxm_model_drums_dsp::engine::LfoShape;
    let d: [Destination; SLOT_COUNT] = std::array::from_fn(|slot| {
        if slot % 3 == 0 {
            Destination::Auxiliary(slot)
        } else {
            Destination::Main
        }
    });
    let mut e = engine(&d);
    if frozen {
        let kit = capture_kit(patches, RATE, ModelLibrary::new(RATE)).expect("a kit");
        assert!(e.set_captures(Some(Box::new(kit))).is_none());
    }
    // Fast enough to wrap in the silence, the sample and hold drawing as it does.
    let m = ModulationPatch {
        lfo_rate_hz: [3.0, 37.0, 11.0],
        lfo_shape: [LfoShape::Sine, LfoShape::Triangle, LfoShape::SampleHold],
        wheel: [0.3; SLOT_COUNT],
        pressure: [0.6; SLOT_COUNT],
    };
    let strike = |e: &mut Engine, patches: &[SlotPatch; SLOT_COUNT]| {
        let mut t = TriggerGroup::new();
        for slot in 0..SLOT_COUNT {
            t.push(slot, 0.9);
        }
        e.trigger_group(patches, &m, t);
    };
    let mut patches = *patches;
    let mut frames = Vec::new();
    strike(&mut e, &patches);
    frames.extend(run(&mut e, &patches, &m, &d, 1_500));
    for slot in 0..SLOT_COUNT {
        e.choke(slot);
    }
    frames.extend(run(&mut e, &patches, &m, &d, 1_000));
    assert!(!e.is_active(), "the chokes have faded");
    let mut rested = 0;
    let mut left = 5_000;
    for piece in [1, 2, 3, 7, 64, 200, 333].into_iter().cycle() {
        if left == 0 {
            break;
        }
        if left < 2_500 {
            patches[7].model = ModelId::TWF_SNARE;
        }
        let piece = piece.min(left);
        if rests && !e.is_active() {
            e.rest(piece, &patches, &m);
            frames.extend(std::iter::repeat_n(OutputFrame::default(), piece));
            rested += piece;
        } else {
            frames.extend(run(&mut e, &patches, &m, &d, piece));
        }
        left -= piece;
    }
    strike(&mut e, &patches);
    frames.extend(run(&mut e, &patches, &m, &d, 1_500));
    let bits = frames
        .iter()
        .map(|frame| {
            let mut bits = [0; 2 + SLOT_COUNT];
            bits[..2].copy_from_slice(&frame.main.map(f32::to_bits));
            bits[2..].copy_from_slice(&frame.individual.map(f32::to_bits));
            bits
        })
        .collect();
    (bits, rested)
}

/// **A silent engine rests a stretch as it renders it** (the idle floor, 2026-11-04): the LFOs'
/// phases and draws, each slot's model and the next strike's sources come out the same, so the
/// hits after it are sample for sample the rendered ones, live and frozen.
#[test]
fn a_silent_engine_rests_as_it_renders() {
    let route = |source, target, amount| Route {
        source,
        target,
        amount,
    };
    let mut live = [SlotPatch::default(); SLOT_COUNT];
    let models = [
        ModelId::KICK_24_OPEN,
        ModelId::SNARE_14_A,
        ModelId::TOM_14,
        ModelId::HIHAT_CLOSED,
        ModelId::HIHAT_OPEN,
        ModelId::CRASH_17,
        ModelId::RIDE_22,
        ModelId::RINGING_KICK,
    ];
    for (slot, patch) in live.iter_mut().enumerate() {
        patch.model = models[slot % models.len()];
        patch.pan = if slot < 8 { -0.2 } else { 0.3 };
    }
    live[3].choke_group = 1;
    live[4].choke_group = 1;
    live[0].routes[0] = route(RouteSource::Lfo1, RouteTarget::Level, -0.3);
    live[1].routes[0] = route(RouteSource::Lfo2, RouteTarget::Pan, 0.4);
    live[2].routes[0] = route(RouteSource::Lfo3, RouteTarget::Control(1), 0.5);
    live[5].routes[0] = route(RouteSource::Random, RouteTarget::Control(2), 0.3);
    live[5].routes[1] = route(RouteSource::Lfo3, RouteTarget::Level, 0.2);
    live[9].routes[0] = route(RouteSource::Lfo1, RouteTarget::Control(1), -0.4);
    live[14].routes[0] = route(RouteSource::Lfo2, RouteTarget::Level, 0.6);

    let mut frozen = [SlotPatch {
        model: ModelId::OFF,
        ..SlotPatch::default()
    }; SLOT_COUNT];
    frozen[0].model = ModelId::SNARE_14_A;
    frozen[0].routes[0] = route(RouteSource::Lfo3, RouteTarget::Control(1), 0.5);
    frozen[1].model = ModelId::HIHAT_CLOSED;
    frozen[1].routes[0] = route(RouteSource::Lfo1, RouteTarget::Level, -0.3);

    for (patches, is_frozen, what) in [(&live, false, "live"), (&frozen, true, "frozen")] {
        let (rendered, _) = rest_or_render(patches, is_frozen, false);
        let (rested, samples) = rest_or_render(patches, is_frozen, true);
        assert_eq!(samples, 5_000, "{what}: the whole silence rested");
        assert_eq!(rendered.len(), rested.len(), "{what}: lengths");
        if let Some(at) = (0..rendered.len()).find(|&n| rendered[n] != rested[n]) {
            panic!("{what}: the rested render differs from sample {at}");
        }
    }
}
