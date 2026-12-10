//! The cymbal route (`build --metal yes`), a drum's too: a cymbal's long-ringing lines into the
//! tables, grouped by their lives as a drum's are, with a drum's strong lines under the bands and,
//! while a table is left, its strike's lines; and the rest of its ring read from its hardest
//! layer's first take, less those lines, into the voice's `Metal` — fourteen bands, each its
//! partials' count and spread, the noise between them and its level over time, and a sparse band's
//! lines and the strongest low ones exactly. The softest and the middle layers' first takes are
//! read too, each band's level over time, each table's level and decay and its lines', and their
//! own tone (`MetalSofter`). Then the hardest layer by the step method, its tables' slow stages held
//! as read, and the softer layers' strike and tone, the hardest held. What is read lives beside the
//! patch, in `metal.tsv`, which `saved` loads with it and `write_named` writes with it.

use super::*;
use mxm_model_drums_dsp::synth_kick::{
    METAL_BANDS, METAL_EXACT, METAL_EXACT_GONE_DB, METAL_KNOT_S, METAL_KNOTS, Metal, MetalBand,
    MetalSofter, MetalTone, Rattle, TABLES, TICK_CUT_HZ, TICK_CUT_Q,
};
use std::f64::consts::{FRAC_PI_2, TAU};

/// The partials kept over the whole ring, shared between the bands as their peaks are: about a
/// thousand brought the crash, china and hats inside a second strike's fine structure (the
/// model-drums plan, revision 14).
const KEPT: f64 = 1000.0;
/// The fewest a band keeps, when it has as many.
const KEPT_LEAST: usize = 8;
/// The strongest kept lines below `EXACT_BELOW_HZ`, this many, are exact: the cymbal's own low
/// tones, which carry its identity. Which lines are exact moves what the bands above scatter and the
/// phases they draw, and the crash's middle band, seven lines within 27 Hz near 470, beats as they
/// fall: every place of `METAL_EXACT` filled read 81 established differences on its hardest layer,
/// 24 taken past the sparse bands 83, these 24 and the sparse bands' 74. The places left go to the
/// kept lines standing furthest over the floor, anywhere: scattered, a softer strike's clean high
/// rings fell at random pitches, its 2–5 kHz tones 15–45 dB under the take's where the bands' levels
/// matched (the owner, 2026-10-12: "the model is lower", "the balance on the tone").
const STRONGEST: usize = 24;
const EXACT_BELOW_HZ: f64 = 2000.0;
/// A band below `SPARSE_BELOW_HZ` keeping this many partials or fewer plays them all exactly.
/// Scattered, a few partials a few hertz apart beat at random rates: a "brrr" about 10 Hz in the
/// crash's tail, where its own low tones ring clean (the owner, 2026-10-11). Its four lowest bands'
/// strongest tenth of bins stood 38–57 dB over their median, the scattered ones' 3–26.
const SPARSE: usize = 16;
const SPARSE_BELOW_HZ: f64 = 420.0;
/// The ring's spectrum: two seconds from 0.1 s after the strike (revision 15: a 2 s window keeps
/// the near pairs apart, so their beating is not doubled).
const RING_FROM_S: f64 = 0.1;
const RING_S: f64 = 2.0;
/// A peak stands this far above the floor, as a power ratio.
const PEAK_OVER_FLOOR: f64 = 4.0;
/// The floor is read as the median of blocks this wide, Hz.
const FLOOR_BLOCK_HZ: f64 = 60.0;
/// The running median reads the floor about twice too high (revision 14): half is kept.
const FLOOR_SHARE: f64 = 0.5;
/// The highest band's top, Hz, and never above this share of the rate.
const TOP_HZ: f64 = 19_000.0;
/// A line that rings this long or longer is the cymbal's tone, and goes to a table: one curve a band
/// cannot hold both the crash's 478 Hz, gone in 27 ms, and its 546 Hz ringing 8 s.
const LONG_T60_S: f64 = 0.5;
/// The tone's lines lie below this, Hz.
const TONE_BELOW_HZ: f64 = 3000.0;
/// The bands start at `LOW_EDGE_HZ` rather than the default's 50 Hz when a take's first two seconds
/// hold at least `LOW_EDGE_SHARE` of their power under 50 Hz. Big Rusty's undamped kick rings its
/// 25–45 Hz loudest of all, its 25–35 Hz with a T60 near 3 s, which the line reading's short windows
/// did not resolve: from 50 Hz, the model stood 35–66 dB under the take there (2026-10-12). A
/// cymbal holds a few thousandths there, and keeps its bands.
const LOW_EDGE_HZ: f64 = 25.0;
const LOW_EDGE_SHARE: f64 = 0.05;

/// The bands' lowest edge for a take, its strike first (`LOW_EDGE_HZ`).
fn lowest_edge(take: &[f64], rate: f64) -> f64 {
    let x = &take[..take.len().min((2.0 * rate) as usize)];
    let n = x.len().next_power_of_two();
    let mut s = (x.to_vec(), vec![0.0; n]);
    s.0.resize(n, 0.0);
    fft(&mut s.0, &mut s.1);
    let bin = rate / n as f64;
    let (mut under, mut all) = (0.0, 0.0);
    for k in 1..n / 2 {
        let p = s.0[k] * s.0[k] + s.1[k] * s.1[k];
        all += p;
        if (k as f64) * bin < Metal::default().lo_hz {
            under += p;
        }
    }
    if under >= LOW_EDGE_SHARE * all {
        LOW_EDGE_HZ
    } else {
        Metal::default().lo_hz
    }
}
/// A line under the bands' lowest edge goes to a table however short it rings when it stands
/// within this share of the strongest line, in amplitude (−30 dB). Big Rusty's undamped kick rings
/// its strongest line at 48 Hz for 0.09 s, its 39 Hz 9 dB under it: left to the bands, which start
/// at 50 Hz, nothing played them, the take's loudest octave, 30–50 Hz, stood 18–33 dB under it, and
/// matched in loudness the rest of the model rang 10–15 dB over (2026-10-12).
const UNDER_SHARE: f64 = 0.03;
/// The strike's lines: those ringing shorter than `LONG_T60_S` within this share of the strongest
/// line, in amplitude (−20 dB), up to a table's overtones, in a table of their own while one is
/// left. Scattered over the bands at random phases, Big Rusty's snare lost its first swing, the
/// head's push and return peaking at 3 ms, and peaked at 10 ms in noise (2026-10-12).
const STRIKE_SHARE: f64 = 0.1;
/// A long line stays out of the tables with a short one this close, Hz, when the short one is the
/// louder and rings at least `PAIR_T60_S`: the two are one sound read as a pair, opposite at the
/// strike, and the long one alone rings loud where they cancel. The open hi-hat's 52 Hz beside its
/// 50 Hz (T60 0.40 s): 81 established differences on its hardest layer, 99 tabled alone. A burst
/// beside a long line, the crash's 478 Hz by its 481 Hz (T60 0.03 s), cancels nothing audible, and
/// the long line stays: left out with it, 85 against 78 (the china's 174 Hz, 94 against 77).
const CLOSE_HZ: f64 = 3.0;
const PAIR_T60_S: f64 = 0.2;

/// A tabled line's level late in the ring is read from the take narrow-band, through a 1 s Hann
/// window centred on each of these times, s, its peak within `LATE_HZ` of the line. The lines'
/// laws are read over the first second, and a cymbal's long lines slow after it: the crash's
/// 546 Hz rang 13 s from 2 s on, its 420 Hz 20 s, where the laws held 8 s and the tables' tails
/// less, and its middle band carried the rest of its ring as a cluster of exact lines beating: a
/// "brrr" from about 2 s (the owner, 2026-10-11).
const LATE_AT_S: [f64; 8] = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0];
const LATE_HZ: f64 = 1.5;
/// A table's slow stage is read from this time on, s, while its level still falls.
const LATE_FROM_S: f64 = 2.0;
/// The longest slow stage, s: the tables' `tail_s` reach.
const TAIL_MAX_S: f64 = 30.0;
/// Up to this time, s, a band's level is read from the take less the tables' lines as waveforms;
/// after it, as powers: a law's frequency a few hundredths of a hertz off turns it a radian out of
/// phase by 4 s, and the waveform it takes away then adds as much as it removes.
const WAVE_UNTIL_S: f64 = 1.0;
/// A band less the tables' lines keeps at least this share of its power.
const HELD_LEAVES: f64 = 0.05;
/// A band's noise floor, the recording's hiss: its quarter-seconds (`FLOOR_WINDOW_S`) from
/// `FLOOR_FROM_S` on, the quieter `FLOOR_QUANTILE` of them, where those stand within
/// `FLOOR_STEADY_DB` of each other; where they do not, the band's drum is still falling there and
/// it has none. A point is read less `FLOOR_OVER` times it, the floor's swing allowed for, and one
/// within that of it is silent. Read with the floor, every model rang the recording's hiss as long
/// as its bands' curves reached: each take's 4–16 kHz falls under 1.3 dB over its last second, and
/// the undamped kick's and the snare's models sat within 6 dB of it to their ends (the owner,
/// 2026-10-13: "this sounds like you have recreated som recording hiss on the model", on the soft
/// kick, snare and 18-inch tom). Read from the take's last second alone, the snare's 1.9 s takes
/// had none and its soft 8–19 kHz bands held the hiss flat from 0.5 to 1.5 s, and the kick's 3–7
/// kHz bands held −103 to −106 dB at 1.5 s, where its takes' 4–16 kHz stands at the floor;
/// read as its last half-second where that stood flat, the 18-inch tom's hiss, swinging 2–5 dB,
/// left its 3.5–8 kHz bands 5–10 dB under it through the first 1.5 s.
const FLOOR_FROM_S: f64 = 0.3;
const FLOOR_WINDOW_S: f64 = 0.25;
const FLOOR_QUANTILE: f64 = 0.25;
const FLOOR_STEADY_DB: f64 = 6.0;
const FLOOR_OVER: f64 = 4.0;
/// A peak this close to a tabled line, Hz, is that line, played by its table already.
const TABLED_HZ: f64 = 2.0;
/// A band's edges cross over this share of the narrower band's width each side, as sin² and cos²,
/// so a partial at an edge is shared between its bands, never lost or counted twice; and a tabled
/// line's notch rises back over `NOTCH_EDGE_HZ` past `TABLED_HZ`. Cut as brick walls, their
/// ringing spread the strike over the whole take, 30–60 dB over a drum's ring half a second on:
/// the snare's middle take read its 76–117 Hz 40 dB down at 1.5 s, where these edges read 81, and
/// the model rang on there 24–44 dB over the take (2026-10-12).
const EDGE_SHARE: f64 = 0.1;
const NOTCH_EDGE_HZ: f64 = 2.0;
/// The strike's span, s, which `after_strike` reads clear of, and the first point it reads.
const STRIKE_GAP_S: f64 = 0.01;
const AFTER_FROM_S: f64 = 0.02;

/// The take's amplitude near `hz` at each of `LATE_AT_S` that fits inside it, with the time.
fn late_levels(ring: &[f64], rate: f64, hz: f64) -> Vec<(f64, f64)> {
    levels_at(ring, rate, hz, &LATE_AT_S, 1.0)
}

/// The take's amplitude near `hz` (the largest within `LATE_HZ`) at each of `times` whose Hann
/// window of `width` seconds about it fits inside it, with the time.
fn levels_at(ring: &[f64], rate: f64, hz: f64, times: &[f64], width: f64) -> Vec<(f64, f64)> {
    let len = (width * rate) as usize;
    let window: Vec<f64> = (0..len)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / (len - 1) as f64).cos())
        .collect();
    let gain: f64 = window.iter().sum::<f64>() / 2.0;
    times
        .iter()
        .filter_map(|&t| {
            let a = ((t - 0.5 * width) * rate).max(0.0) as usize;
            let seg = ring.get(a..a + len)?;
            let top = (0..=12)
                .map(|j| {
                    let f = hz - LATE_HZ + LATE_HZ * f64::from(j) / 6.0;
                    let (s, c) = (TAU * f / rate).sin_cos();
                    let (mut re, mut im, mut pr, mut pi) = (0.0, 0.0, 1.0, 0.0);
                    for (x, w) in seg.iter().zip(&window) {
                        re += x * w * pr;
                        im -= x * w * pi;
                        (pr, pi) = (pr * c - pi * s, pr * s + pi * c);
                    }
                    (re * re + im * im).sqrt() / gain
                })
                .fold(0.0, f64::max);
            Some((t, top))
        })
        .collect()
}

/// A table's slow stage from its lines' late levels: the group's level against its strike, its fall
/// from `LATE_FROM_S` while it still falls, and the share that meets it there, with the first
/// stage's T60: `(t60, tail, tail_s)`. Where the take falls faster late than the table's slowest
/// stage, by `LATE_SHORTER` or more, neither stage rings slower than that fall: Big Rusty's undamped
/// kick held its 72 Hz table at its read T60's 8 s cap, ringing on past 3 s where the take's had
/// gone (2026-10-12). `None` when the levels change nothing.
fn late_tail(g: &Group, late: &[Vec<(f64, f64)>]) -> Option<(f64, f64, f64)> {
    let at_strike: f64 = g.lines.iter().map(|l| l.amp * l.amp).sum::<f64>().sqrt();
    let points: Vec<(f64, f64)> = LATE_AT_S
        .iter()
        .filter(|&&t| t >= LATE_FROM_S)
        .map_while(|&t| {
            let power: f64 = late
                .iter()
                .map(|ls| ls.iter().find(|p| p.0 == t).map_or(0.0, |p| p.1 * p.1))
                .sum();
            (power > 0.0).then(|| (t, 20.0 * (power.sqrt() / at_strike).log10()))
        })
        .collect();
    // While it still falls: a level within 1 dB of the one before is the floor.
    let falling: Vec<(f64, f64)> = points
        .iter()
        .enumerate()
        .take_while(|(i, p)| *i == 0 || p.1 < points[i - 1].1 - 1.0)
        .map(|(_, p)| *p)
        .collect();
    if falling.len() < 2 {
        return None;
    }
    let n = falling.len() as f64;
    let (mt, md) = falling
        .iter()
        .fold((0.0, 0.0), |a, p| (a.0 + p.0 / n, a.1 + p.1 / n));
    let (num, den) = falling.iter().fold((0.0, 0.0), |a, p| {
        (a.0 + (p.0 - mt) * (p.1 - md), a.1 + (p.0 - mt).powi(2))
    });
    let slope = num / den.max(1e-12);
    if slope >= 0.0 {
        return None;
    }
    let tail_s = (-60.0 / slope).min(TAIL_MAX_S);
    let slowest = g.tail_s.max(g.t60);
    let t60 = if tail_s > slowest {
        g.t60
    } else if tail_s * LATE_SHORTER <= slowest {
        g.t60.min(tail_s)
    } else {
        return None;
    };
    let at = 10f64.powf((md + slope * (LATE_FROM_S - mt)) / 20.0);
    let (e1, e2) = (
        10f64.powf(-3.0 * LATE_FROM_S / t60),
        10f64.powf(-3.0 * LATE_FROM_S / tail_s),
    );
    let tail = if (e2 - e1).abs() > 1e-12 {
        ((at - e1) / (e2 - e1)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Some((t60, tail, tail_s))
}

/// A table's slowest stage is shortened to its lines' late fall when that is this many times
/// faster.
const LATE_SHORTER: f64 = 1.5;
/// A tabled line this far under its table's slow stage at `LATE_FROM_S`, dB, leaves the table.
const LATE_APART_DB: f64 = 20.0;
/// Where a tabled line is read against its table's envelope, s, each through a Hann window
/// `LINE_WINDOW_S` long about it, clear of the strike; the points where the envelope stands within
/// `LINE_SPAN_DB` of the strike, and the most it comes down, dB (a tenth of it the least).
const LINE_AT_S: [f64; 3] = [0.3, 0.6, 1.0];
const LINE_WINDOW_S: f64 = 0.4;
const LINE_SPAN_DB: f64 = 40.0;
const LINE_UP_DB: f64 = 30.0;
const LINE_UP_T60_S: f64 = 2.0;
/// The strike's highs, a click: the power above `HIGHS_HZ` over the bare first `HIGHS_S` from the
/// onset. The window's edges spread a thump into the highs; `tools/drum_gate.py` high-passes first
/// (2026-10-14), and the strike's steps that read this (the tick, the softening) are open
/// ([`docs/hand-tuning-a-drum.md`](../../../../docs/hand-tuning-a-drum.md)).
const HIGHS_HZ: f64 = 2000.0;
const HIGHS_S: f64 = 0.003;
/// The strike's lows, its thump: the power over the strike table's lines, half an octave either
/// side, over the first `LOWS_S` from the onset; the table moves at most `STRIKE_FIT_DB` from its
/// reading.
const LOWS_S: f64 = 0.03;
const STRIKE_FIT_DB: f64 = 20.0;
/// The strike is softened, its tables' rise slowed, where its highs stand this far over the take's
/// with the tick off, dB; `SOFTEN_OCTAVES` at most, found in `SOFTEN_STEPS` halvings.
const SOFTEN_OVER_DB: f64 = 1.0;
const SOFTEN_OCTAVES: f64 = 3.0;
const SOFTEN_STEPS: usize = 5;
/// Each octave of it lowers the bands' first point (0 ms) this much, dB, the 2 ms point left.
const SOFTEN_ONSET_DB: f64 = 10.0;
/// The bands' strike: their curves' first points met in a render (0, 2, 7 and 20 ms), each lowered at
/// most `STRIKE_KNOT_DB` a pass, `STRIKE_KNOT_PASSES` renders; a band more than
/// `STRIKE_KNOT_SPAN_DB` under the take's loudest there is left.
const STRIKE_KNOTS: usize = 4;
const STRIKE_KNOT_DB: f64 = 20.0;
const STRIKE_KNOT_PASSES: usize = 2;
const STRIKE_KNOT_SPAN_DB: f64 = 40.0;
/// Where each of those points reads the strike, s from the onset and long: the first two the
/// strike's first 4 ms, the others the windows about their points.
const STRIKE_WINDOWS: [(f64, f64); STRIKE_KNOTS] =
    [(0.0, 0.004), (0.0, 0.004), (0.004, 0.006), (0.012, 0.016)];
/// The rest pitch is met where a render's stands more than `REST_MARGIN` from the take's, as the
/// drum gate's margin: the lines within `REST_NEAR` of the pitch moved `REST_STEP_DB` a render,
/// `REST_STEPS` renders at most. `REST_NEAR` is the listener's for a mode seen again
/// (`pitch::PERSISTS`).
const REST_MARGIN: f64 = 0.03;
const REST_NEAR: f64 = 0.03;
const REST_STEP_DB: f64 = 3.0;
const REST_STEPS: usize = 6;
/// A band's points in the listener's ring window (160–400 ms), 0.17 and 0.5 s (`METAL_KNOT_S`).
const REST_KNOTS: [usize; 2] = [5, 6];
/// Where a render meets its take, s from the onset: the ring, clear of the strike.
const RING_MATCH_S: (f64, f64) = (0.06, 1.0);
/// A tabled line meets the take in a render through a Hann window `MEET_WINDOW_S` long centred at
/// `MEET_AT_S`, s, as the drum gate reads louder lines; `MEET_PASSES` renders.
const MEET_AT_S: f64 = 0.6;
const MEET_WINDOW_S: f64 = 1.0;
const MEET_PASSES: usize = 3;
/// A render's length, s: past the last window read in it.
const RENDER_S: f64 = 1.5;
/// An exact line still ringing this far over the take in a render on the last pass, dB, is dropped.
const EXACT_DROP_DB: f64 = 10.0;

/// The first sample within 40 dB of `x`'s peak, as the drum gate takes a hit from.
fn onset_of(x: &[f64]) -> usize {
    let peak = x.iter().fold(0.0f64, |a, v| a.max(v.abs()));
    x.iter().position(|v| v.abs() >= 0.01 * peak).unwrap_or(0)
}

/// The power of `x` between `lo` and `hi` Hz over `span_s` from `from`.
fn power_over(x: &[f64], from: usize, span_s: f64, lo: f64, hi: f64, rate: f64) -> f64 {
    let n = ((span_s * rate) as usize).min(x.len().saturating_sub(from));
    let size = n.next_power_of_two().max(1 << 14);
    let (mut re, mut im) = (vec![0.0; size], vec![0.0; size]);
    re[..n].copy_from_slice(&x[from..from + n]);
    fft(&mut re, &mut im);
    let bin = rate / size as f64;
    (0..size / 2)
        .filter(|&k| (lo..hi).contains(&(k as f64 * bin)))
        .map(|k| re[k] * re[k] + im[k] * im[k])
        .sum()
}

/// The gain that brings `model` to `take` over their rings (`RING_MATCH_S`), each from its onset.
fn ring_gain(take: &[f64], model: &[f64], rate: f64) -> f64 {
    let power = |x: &[f64]| {
        let (a, z) = (
            (RING_MATCH_S.0 * rate) as usize,
            ((RING_MATCH_S.1 * rate) as usize).min(x.len()),
        );
        x[a.min(z)..z].iter().map(|v| v * v).sum::<f64>()
    };
    (power(take) / power(model).max(1e-30)).sqrt()
}

/// The gain that brings `model` to `take` by their bodies' loudness, each from its onset, as the
/// drum gate matches them: the mean power of the 5 ms windows of the first second within 20 dB of
/// the loudest.
fn body_gain(take: &[f64], model: &[f64], rate: f64) -> f64 {
    let power = |x: &[f64]| {
        let w = (rate / 200.0) as usize;
        let n = x.len().min(rate as usize);
        let windows: Vec<f64> = (0..n.saturating_sub(w))
            .step_by(w)
            .map(|i| x[i..i + w].iter().map(|v| v * v).sum::<f64>() / w as f64)
            .collect();
        let top = windows.iter().copied().fold(0.0, f64::max);
        let loud: Vec<f64> = windows.into_iter().filter(|&p| p >= 0.01 * top).collect();
        loud.iter().sum::<f64>() / loud.len().max(1) as f64
    };
    (power(take) / power(model).max(1e-30)).sqrt()
}

/// What `part` must be scaled by for `rest + part` to hold `want`'s power, the two taken as
/// uncorrelated; `None` when the part has none there.
fn fill_share(want: f64, rest: f64, part: f64) -> Option<f64> {
    (part > 0.0).then(|| ((want - rest).max(0.0) / part).sqrt())
}

/// The tick a reading plays: the hardest's, or a softer layer's (`slot` 0 the softest).
fn tick_of(m: &mut Metal, slot: usize) -> &mut f64 {
    match slot {
        0 | 1 => &mut m.softer[slot].strike,
        _ => &mut m.strike,
    }
}

/// `x` between `lo` and `hi` Hz alone, `spectrum` being its transform padded a second past its end so
/// a band's ringing does not wrap: cut from the whole take, whose bins are the take's length fine,
/// with edges `EDGE_SHARE` wide. Band filters at the edges were too gentle for bands this narrow (the
/// crash's loud 400–550 Hz partials leaked 12 dB into the band under them), and a cut on each point's
/// own window no finer than the window: through the strike, 2 ms of it, the bins were 2 kHz wide and
/// the strike's loud middle read as the lowest bands' level, 10–35 dB over the recording's on the
/// crash, stack, ride and bell, heard as a cymbal too low and too dark (the owner, 2026-10-11).
fn band_alone(
    spectrum: &(Vec<f64>, Vec<f64>),
    len: usize,
    rate: f64,
    lo: f64,
    hi: f64,
) -> Vec<f64> {
    let (re0, im0) = spectrum;
    let n = re0.len();
    let bin = rate / n as f64;
    // Each edge's half-width: a share of the narrower band beside it, the same from both sides of
    // an edge, the bands being geometric.
    let narrow = 1.0 - lo / hi;
    let (e_lo, e_hi) = (EDGE_SHARE * lo * narrow, EDGE_SHARE * hi * narrow);
    let gain = |f: f64| {
        let rise = ((f - lo + e_lo) / (2.0 * e_lo)).clamp(0.0, 1.0);
        let fall = ((f - hi + e_hi) / (2.0 * e_hi)).clamp(0.0, 1.0);
        (FRAC_PI_2 * rise).sin() * (FRAC_PI_2 * fall).cos()
    };
    let (k0, k1) = (
        (((lo - e_lo) / bin).floor() as usize).clamp(1, n / 2),
        (((hi + e_hi) / bin).ceil() as usize).clamp(1, n / 2),
    );
    // The band and its mirror, conjugated, so the forward transform inverts it.
    let mut re = vec![0.0; n];
    let mut im = vec![0.0; n];
    for k in k0..k1 {
        let g = gain(k as f64 * bin);
        re[k] = g * re0[k];
        im[k] = -g * im0[k];
        re[n - k] = g * re0[n - k];
        im[n - k] = -g * im0[n - k];
    }
    fft(&mut re, &mut im);
    re.truncate(len);
    re.iter_mut().for_each(|v| *v /= n as f64);
    re
}

/// The mean power of `y` over `width` seconds from `start`, Hann-weighted.
/// `x`'s power between `lo` and `hi` Hz over a Hann window `width` s long from `from` s.
fn window_power(x: &[f64], rate: f64, from: f64, width: f64, lo: f64, hi: f64) -> f64 {
    let a = ((from * rate) as usize).min(x.len());
    let n = ((width * rate) as usize).min(x.len() - a);
    if n < 2 {
        return 0.0;
    }
    let size = (8 * n).next_power_of_two();
    let (mut re, mut im) = (vec![0.0; size], vec![0.0; size]);
    for i in 0..n {
        re[i] = x[a + i] * (0.5 - 0.5 * (TAU * i as f64 / (n - 1) as f64).cos());
    }
    fft(&mut re, &mut im);
    let bin = rate / size as f64;
    (0..size / 2)
        .filter(|&k| (lo..hi).contains(&(k as f64 * bin)))
        .map(|k| re[k] * re[k] + im[k] * im[k])
        .sum()
}

/// `x`'s transform padded a second past its end, as `band_alone` takes it.
fn spectrum_of(x: &[f64], rate: f64) -> (Vec<f64>, Vec<f64>) {
    let n = (x.len() + rate as usize).next_power_of_two();
    let mut s = (x.to_vec(), vec![0.0; n]);
    s.0.resize(n, 0.0);
    fft(&mut s.0, &mut s.1);
    s
}

/// `alone`'s noise floor, power (`FLOOR_QUANTILE`); 0 where its quiet quarter-seconds still fall.
fn floor_of(alone: &[f64], rate: f64) -> f64 {
    let end = alone.len() as f64 / rate;
    let count = ((end - FLOOR_FROM_S) / FLOOR_WINDOW_S).floor().max(0.0) as usize;
    if count < 4 {
        return 0.0;
    }
    let mut powers: Vec<f64> = (0..count)
        .map(|i| {
            mean_power(
                alone,
                rate,
                FLOOR_FROM_S + i as f64 * FLOOR_WINDOW_S,
                FLOOR_WINDOW_S,
            )
        })
        .collect();
    powers.sort_by(f64::total_cmp);
    // The quieter half's spread: steady where it is hiss, falling where it is still the drum.
    let quiet = &powers[..count / 2];
    let spread = 10.0 * (quiet[quiet.len() - 1] / quiet[0].max(1e-30)).log10();
    if spread > FLOOR_STEADY_DB {
        return 0.0;
    }
    powers[((count as f64 * FLOOR_QUANTILE) as usize).min(count - 1)]
}

/// `power` less a band's noise floor (`FLOOR_OVER`); silent within it.
fn less_floor(power: f64, floor: f64) -> f64 {
    if power > FLOOR_OVER * floor {
        power - FLOOR_OVER * floor
    } else {
        1e-20
    }
}

fn mean_power(y: &[f64], rate: f64, start: f64, width: f64) -> f64 {
    let a = ((start * rate) as usize).min(y.len().saturating_sub(1));
    let z = ((a as f64 + width * rate) as usize).max(a + 2).min(y.len());
    let len = z - a;
    if len < 2 {
        return 1e-20;
    }
    let (mut sum, mut weight) = (0.0, 0.0);
    for i in 0..len {
        let w = 0.5 - 0.5 * (TAU * i as f64 / (len - 1) as f64).cos();
        sum += w * w * y[a + i] * y[a + i];
        weight += w * w;
    }
    sum / weight.max(1e-30)
}

/// A band's mean power around `t` read clear of the strike: a Hann window two of the band's beats
/// long, centred on `t` but starting no earlier than `STRIKE_GAP_S`, the bins within `TABLED_HZ` of
/// a tabled line left out. Cut from the whole take, a low band cannot be finer in time than about
/// one over its width, and the strike, 40–60 dB over a drum's ring, smears forward through it: the
/// hard snare's 50–117 Hz read 6–17 dB over this from 20 to 170 ms, and its model thudded there 21 dB
/// over the take (2026-10-12). A curve's point takes the lower of the two from `AFTER_FROM_S`.
fn after_strike(x: &[f64], rate: f64, lo: f64, hi: f64, t: f64, tabled: &[f64]) -> f64 {
    let length = (2.0 / (hi - lo)).max(0.01);
    let a = ((t - length / 2.0).max(STRIKE_GAP_S) * rate) as usize;
    let z = (a + (length * rate) as usize).min(x.len());
    if z <= a + 2 {
        return 1e-20;
    }
    let len = z - a;
    let n = (4 * len).next_power_of_two();
    let mut re = vec![0.0; n];
    let mut im = vec![0.0; n];
    let mut weight = 0.0;
    for i in 0..len {
        let w = 0.5 - 0.5 * (TAU * i as f64 / (len - 1) as f64).cos();
        re[i] = w * x[a + i];
        weight += w * w;
    }
    fft(&mut re, &mut im);
    let bin = rate / n as f64;
    let power: f64 = (((lo / bin).ceil() as usize)..((hi / bin).ceil() as usize).min(n / 2))
        .filter(|&k| {
            tabled
                .iter()
                .all(|hz| (k as f64 * bin - hz).abs() > TABLED_HZ)
        })
        .map(|k| re[k] * re[k] + im[k] * im[k])
        .sum();
    2.0 * power / (n as f64 * weight.max(1e-30))
}

/// An in-place radix-2 FFT of `re + i·im`, whose length is a power of two.
pub(super) fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (wi, wr) = (-TAU / len as f64).sin_cos();
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0, 0.0);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                (cr, ci) = (cr * wr - ci * wi, cr * wi + ci * wr);
            }
        }
        len <<= 1;
    }
}

/// A band's power at a curve's point `t` is read over this many seconds: a tenth of the point's
/// time, and never less than four of the band's beats (four over its width), a low band holding a
/// few partials whose beating swings their power ±10 dB within a few milliseconds; through the
/// strike, where the beating cannot be heard yet, no wider than half the point's time: four beats
/// of a middle band smeared the stick's 1.5 ms burst over 12.
fn knot_width(lo: f64, hi: f64, t: f64) -> f64 {
    (4.0 / (hi - lo))
        .min((0.5 * t).max(0.002))
        .max(0.1 * t)
        .max(0.002)
}

/// The tables' lines (`tabled`, Hz) taken out of a whole take's transform: its bins within
/// `TABLED_HZ` of each, rising back over `NOTCH_EDGE_HZ` past it, and their mirrors.
fn notch_lines(spectrum: &mut (Vec<f64>, Vec<f64>), rate: f64, tabled: &[f64]) {
    let n = spectrum.0.len();
    let bin = rate / n as f64;
    for &hz in tabled {
        let k0 = ((hz - TABLED_HZ - NOTCH_EDGE_HZ) / bin).floor().max(1.0) as usize;
        let k1 = (((hz + TABLED_HZ + NOTCH_EDGE_HZ) / bin).ceil() as usize).min(n / 2);
        for k in k0..=k1 {
            let off = ((k as f64 * bin - hz).abs() - TABLED_HZ) / NOTCH_EDGE_HZ;
            let g = (FRAC_PI_2 * off.clamp(0.0, 1.0)).sin();
            for j in [k, n - k] {
                spectrum.0[j] *= g;
                spectrum.1[j] *= g;
            }
        }
    }
}

/// Each band's power at the curve's points in `x` from its strike, dB, less the tables' lines
/// (`notch_lines`). Read whole, the open hi-hat's soft 645 Hz, which its table plays twice as long
/// there, raised its band, whose own 651 Hz line then stood 7 dB under it and beat with it 6 times
/// a second, 38 dB under in the take.
fn curves_of(x: &[f64], rate: f64, m: &Metal, tabled: &[f64]) -> [[f64; METAL_KNOTS]; METAL_BANDS] {
    let n = (x.len() + rate as usize).next_power_of_two();
    let mut spectrum = (x.to_vec(), vec![0.0; n]);
    spectrum.0.resize(n, 0.0);
    fft(&mut spectrum.0, &mut spectrum.1);
    notch_lines(&mut spectrum, rate, tabled);
    std::array::from_fn(|b| {
        let (lo, hi) = m.edges(b);
        let alone = band_alone(&spectrum, x.len(), rate, lo, hi);
        let floor = floor_of(&alone, rate);
        METAL_KNOT_S.map(|t| {
            let width = knot_width(lo, hi, t);
            let mut power = mean_power(&alone, rate, (t - width / 2.0).max(0.0), width);
            if (AFTER_FROM_S..=WAVE_UNTIL_S).contains(&t) {
                power = power.min(after_strike(x, rate, lo, hi, t, tabled));
            }
            10.0 * less_floor(power, floor).max(1e-20).log10()
        })
    })
}

/// The power in `curves` over a hit's first half-second, the points' spans as weights.
fn early_power(curves: &[[f64; METAL_KNOTS]; METAL_BANDS]) -> f64 {
    let spans: Vec<f64> = (0..METAL_KNOTS)
        .map(|k| {
            let at = |j: usize| METAL_KNOT_S[j.min(METAL_KNOTS - 1)].min(0.5);
            0.5 * (at(k + 1) - at(k.saturating_sub(1)))
        })
        .collect();
    curves
        .iter()
        .map(|c| {
            (0..METAL_KNOTS)
                .map(|k| spans[k] * 10f64.powf(c[k] / 10.0))
                .sum::<f64>()
        })
        .sum()
}

/// A softer strike's reading: the hardest's curves moved by how the softer take's bands differ
/// from the hard take's, each read whole less the tables' lines, their overall level over the
/// first half-second taken out (the velocity sets it); the difference held within `SOFTER_DB`,
/// and where either take has gone quiet, none. Its tick likewise, its tables (`softer_tables`),
/// each tabled line against its table, as `softer_tables` reads a table of that line alone, and
/// its own tone (`read_tone`), the take whole, the tables' lines left out. The strike's table is
/// not read late: its lines are gone in tens of milliseconds, so what `softer_tables` reads at their
/// pitches from a quarter-second on is other lines and noise, which set the 18-inch tom mallet's
/// and the ride brush's soft strike tables (2026-10-22); its level at a softer strike is the meet's,
/// read in the strike (`LOWS_S`).
fn softer_reading(
    m: &Metal,
    hard_whole: &[[f64; METAL_KNOTS]; METAL_BANDS],
    hard: &[f64],
    soft: &[f64],
    rate: f64,
    tables: &[Vec<f64>],
    strike_table: Option<usize>,
) -> MetalSofter {
    let tabled = tables.concat();
    let late: Vec<Vec<f64>> = tables
        .iter()
        .enumerate()
        .map(|(n, lines)| {
            if Some(n) == strike_table {
                Vec::new()
            } else {
                lines.clone()
            }
        })
        .collect();
    let soft_whole = curves_of(soft, rate, m, &tabled);
    let level = 10.0 * (early_power(&soft_whole) / early_power(hard_whole).max(1e-30)).log10();
    let read = softer_tables(hard, soft, rate, &late, level);
    let mut tone = read_tone(soft, rate, m, &tabled);
    if let Some(tone) = tone.as_mut() {
        for (n, lines) in late.iter().enumerate().take(TABLES) {
            for (k, &hz) in lines.iter().enumerate().take(OVERTONES) {
                let (db, _) = softer_tables(hard, soft, rate, &[vec![hz]], level)[0];
                tone.tables_db[n][k] = (db - read[n].0).clamp(SOFTER_DB.0, SOFTER_DB.1);
            }
        }
    }
    let strike = tick_peak(soft, rate);
    MetalSofter {
        velocity: 0.5,
        curve_db: std::array::from_fn(|b| {
            std::array::from_fn(|k| {
                let (s, h) = (soft_whole[b][k], hard_whole[b][k]);
                let moved = if s > QUIET_DB && h > QUIET_DB {
                    (s - h - level).clamp(SOFTER_DB.0, SOFTER_DB.1)
                } else {
                    0.0
                };
                m.bands[b].curve_db[k] + moved
            })
        }),
        strike: strike * 10f64.powf(-level / 20.0),
        tables_db: read.map(|r| r.0),
        tables_decay: read.map(|r| r.1),
        // Read once a build, held for the process: the voice takes a tone by reference.
        tone: tone.map(|t| &*Box::leak(Box::new(t))),
        rattle: Rattle::OFF,
    }
}

/// A softer band against the hard one moves at most this far, dB.
const SOFTER_DB: (f64, f64) = (-40.0, 20.0);

/// Where a softer strike's tables are read, s, each through a Hann window `TABLE_WINDOW_S` long:
/// from the strike's ring, past the 1.6 s the listener hears, to where most tables have fallen.
const TABLE_AT_S: [f64; 7] = [0.25, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0];
const TABLE_WINDOW_S: f64 = 0.5;
/// A table's power is read where it stands within this of its loudest, dB.
const TABLE_SPAN_DB: f64 = 50.0;
/// A softer table's T60s move at most this far, a factor either way.
const TABLE_DECAY: f64 = 4.0;

/// Each table's level and T60s' factor at a softer strike: its lines' power through `TABLE_AT_S`,
/// the softer take's against the hardest's less the overall `level`, fitted with a line in time;
/// its value at the strike the level, its slope against the hard table's own fall the factor. A
/// table read at fewer than three points, or not falling, keeps the hardest's T60s.
fn softer_tables(
    hard: &[f64],
    soft: &[f64],
    rate: f64,
    tables: &[Vec<f64>],
    level: f64,
) -> [(f64, f64); TABLES] {
    let power = |x: &[f64], lines: &[f64]| -> Vec<(f64, f64)> {
        let mut sum = vec![0.0; TABLE_AT_S.len()];
        let mut fits = TABLE_AT_S.len();
        for &hz in lines {
            let read = levels_at(x, rate, hz, &TABLE_AT_S, TABLE_WINDOW_S);
            fits = fits.min(read.len());
            for (k, (_, a)) in read.iter().enumerate() {
                sum[k] += a * a;
            }
        }
        TABLE_AT_S
            .iter()
            .zip(sum)
            .take(fits)
            .filter(|(_, p)| *p > 0.0)
            .map(|(&t, p)| (t, 10.0 * p.log10()))
            .collect()
    };
    // A straight line through points (t, dB): its value at 0 and its slope.
    let line = |p: &[(f64, f64)]| {
        let n = p.len() as f64;
        let (mt, md) = (
            p.iter().map(|q| q.0).sum::<f64>() / n,
            p.iter().map(|q| q.1).sum::<f64>() / n,
        );
        let var: f64 = p.iter().map(|q| (q.0 - mt).powi(2)).sum();
        let slope = p.iter().map(|q| (q.0 - mt) * (q.1 - md)).sum::<f64>() / var.max(1e-12);
        (md - slope * mt, slope)
    };
    std::array::from_fn(|n| {
        let Some(lines) = tables.get(n) else {
            return (0.0, 1.0);
        };
        let (h, s) = (power(hard, lines), power(soft, lines));
        let top = |p: &[(f64, f64)]| p.iter().map(|q| q.1).fold(f64::NEG_INFINITY, f64::max);
        let (ht, st) = (top(&h), top(&s));
        let both: Vec<(f64, f64, f64)> = h
            .iter()
            .filter_map(|&(t, hd)| {
                let sd = s.iter().find(|q| q.0 == t)?.1;
                (hd > ht - TABLE_SPAN_DB && sd > st - TABLE_SPAN_DB).then_some((t, hd, sd))
            })
            .collect();
        if both.len() < 3 {
            return (0.0, 1.0);
        }
        let hard_line: Vec<(f64, f64)> = both.iter().map(|q| (q.0, q.1)).collect();
        let apart: Vec<(f64, f64)> = both.iter().map(|q| (q.0, q.2 - q.1 - level)).collect();
        let ((_, fall), (at, more)) = (line(&hard_line), line(&apart));
        let db = at.clamp(SOFTER_DB.0, SOFTER_DB.1);
        if fall > -1e-3 {
            return (db, 1.0);
        }
        // The softer table falls `fall + more` dB a second where the hard one falls `fall`.
        let decay = if fall + more > -1e-3 {
            TABLE_DECAY
        } else {
            (fall / (fall + more)).clamp(1.0 / TABLE_DECAY, TABLE_DECAY)
        };
        (db, decay)
    })
}
/// A band under this, dB, has gone quiet: its difference is not read.
const QUIET_DB: f64 = -150.0;

/// A tabled line as the bands' reading takes it away: its law's frequency, amplitude at the strike
/// and T60, and its late levels as read (`late_levels`).
pub(super) struct Held {
    hz: f64,
    amp: f64,
    t60: f64,
    late: Vec<(f64, f64)>,
}

impl Held {
    /// Its amplitude at `t`: by its law, or by its late levels where they are louder, in dB
    /// straight between them and on along the last two past them.
    fn at(&self, t: f64) -> f64 {
        let law = self.amp * 10f64.powf(-3.0 * t / self.t60);
        let db = |v: f64| 20.0 * v.max(1e-12).log10();
        let late = match self.late.as_slice() {
            [first, .., _] if t < first.0 => 0.0,
            [.., a, b] => {
                let pair = self
                    .late
                    .windows(2)
                    .find(|w| t <= w[1].0)
                    .map_or((*a, *b), |w| (w[0], w[1]));
                let (p, q) = pair;
                let d = db(p.1) + (db(q.1) - db(p.1)) * (t - p.0) / (q.0 - p.0);
                10f64.powf(d / 20.0)
            }
            _ => 0.0,
        };
        law.max(late)
    }
}

/// Each tabled line of `laws` held, its late levels read from `ring`.
pub(super) fn held_lines(ring: &[f64], rate: f64, laws: &[LineLaw]) -> Vec<Held> {
    laws.iter()
        .map(|l| Held {
            hz: l.hz,
            amp: l.amp,
            t60: l.t60,
            late: late_levels(ring, rate, l.hz),
        })
        .collect()
}

/// The stick's tick at a take's strike: the largest sample of its first 0.3 ms, signed, through the
/// voice's own low cut (`TICK_CUT_HZ`), which the voice scales its tick back up to. Read whole, a
/// kick's first 0.3 ms is the start of its beater's slow push, and the hard kick's tick, cut and
/// scaled back to it, clicked 11 dB over the take above 2 kHz (the owner, 2026-10-12: "a little too
/// much click, or the click has too much HF signal"). A cymbal's first 0.3 ms is its tick already.
fn tick_peak(x: &[f64], rate: f64) -> f64 {
    let n = ((0.0003 * rate) as usize).clamp(1, x.len());
    let mut y: Vec<f64> = x[..n].to_vec();
    for q in TICK_CUT_Q {
        // An RBJ high-pass section at the cut.
        let w = TAU * TICK_CUT_HZ / rate;
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        let (b0, b1, b2) = (
            (1.0 + w.cos()) / 2.0,
            -(1.0 + w.cos()),
            (1.0 + w.cos()) / 2.0,
        );
        let (a1, a2) = (-2.0 * w.cos(), 1.0 - alpha);
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        for v in y.iter_mut() {
            let out = (b0 * *v + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2) / a0;
            (x2, x1, y2, y1) = (x1, *v, y1, out);
            *v = out;
        }
    }
    y.iter()
        .copied()
        .fold(0.0f64, |a, v| if v.abs() > a.abs() { v } else { a })
}

/// The ring read from one take: `rest` the take from its strike less the tables' lines, `ring` the
/// take from its strike, `held` those lines; its tone (`read_tone`) from `rest`.
pub(super) fn read_metal(
    rest: &[f64],
    ring: &[f64],
    rate: f64,
    held: &[Held],
    lo_hz: f64,
) -> Metal {
    let mut m = Metal {
        level: 1.0,
        lo_hz,
        hi_hz: TOP_HZ.min(0.45 * rate),
        ..Metal::default()
    };
    let take = ring;
    let ring = rest;
    m.strike = tick_peak(ring, rate);

    // Each band alone, then its power at the curve's points, over a tenth of the point's time, and
    // never less than four of the band's beats (four over its width): a low band holds a few
    // partials, whose beating swings their power ±10 dB within a few milliseconds.
    let transform = |x: &[f64]| {
        let n = (x.len() + rate as usize).next_power_of_two();
        let mut s = (x.to_vec(), vec![0.0; n]);
        s.0.resize(n, 0.0);
        fft(&mut s.0, &mut s.1);
        s
    };
    let (spectrum, whole) = (transform(ring), transform(take));
    // The take with the tables' lines notched out, whatever their laws: taken away as waveforms,
    // a law's level off left most of its line in the rest, which the band then played on its own
    // lines, the 22-inch tom's 103, 162 and 166 Hz 22–28 dB over the take, the undamped kick's
    // 71.5 Hz at 93 Hz 39 dB over (2026-10-12).
    let mut notched = whole.clone();
    notch_lines(
        &mut notched,
        rate,
        &held.iter().map(|h| h.hz).collect::<Vec<_>>(),
    );
    let mut curves = [[0.0; METAL_KNOTS]; METAL_BANDS];
    for (b, curve) in curves.iter_mut().enumerate() {
        let (lo, hi) = m.edges(b);
        let alone = band_alone(&spectrum, ring.len(), rate, lo, hi);
        let alone_whole = band_alone(&whole, take.len(), rate, lo, hi);
        let alone_notched = band_alone(&notched, take.len(), rate, lo, hi);
        let in_band: Vec<&Held> = held.iter().filter(|h| h.hz >= lo && h.hz < hi).collect();
        let floor = floor_of(&alone_whole, rate);
        for (k, &t) in METAL_KNOT_S.iter().enumerate() {
            let width = knot_width(lo, hi, t);
            let from = (t - width / 2.0).max(0.0);
            // The rest holds no more than the take: the lines taken away leave their onsets' skirts
            // in the bands under them, and the stack's 50–117 Hz read 4–22 dB over its take's.
            let power = if t <= WAVE_UNTIL_S {
                let cut = mean_power(&alone, rate, from, width)
                    .min(mean_power(&alone_whole, rate, from, width))
                    .min(mean_power(&alone_notched, rate, from, width));
                if t >= AFTER_FROM_S {
                    cut.min(after_strike(ring, rate, lo, hi, t, &[]))
                } else {
                    cut
                }
            } else {
                let whole = mean_power(&alone_whole, rate, from, width);
                let lines: f64 = in_band.iter().map(|h| 0.5 * h.at(t).powi(2)).sum();
                (whole - lines).max(HELD_LEAVES * whole).min(mean_power(
                    &alone_notched,
                    rate,
                    from,
                    width,
                ))
            };
            curve[k] = 10.0 * less_floor(power, floor).max(1e-20).log10();
        }
    }

    let tabled: Vec<f64> = held.iter().map(|h| h.hz).collect();
    let Some(tone) = read_tone(ring, rate, &m, &tabled) else {
        return m;
    };
    for (b, band) in m.bands.iter_mut().enumerate() {
        *band = MetalBand {
            partials: tone.partials[b],
            spread_db: tone.spread_db[b],
            floor: tone.floor[b],
            curve_db: curves[b],
            stretch: 1.0,
        };
    }
    (m.exact_hz, m.exact_db) = (tone.exact_hz, tone.exact_db);
    m
}

/// `ring`'s tone, from its strike, in `m`'s bands, the tables' lines (`tabled`, Hz) left out: no
/// peak within `TABLED_HZ` of one, and their bins in no band's power. `None` for a ring too short.
fn read_tone(ring: &[f64], rate: f64, m: &Metal, tabled: &[f64]) -> Option<MetalTone> {
    // The ring's spectrum, Blackman–Harris windowed alone: a Hann on top widens each peak until
    // near partials merge.
    let from = (RING_FROM_S * rate) as usize;
    let len = ((RING_S * rate) as usize).min(ring.len().saturating_sub(from));
    let segment: Vec<f64> = (0..len)
        .map(|i| {
            let p = TAU * i as f64 / (len.max(2) - 1) as f64;
            let w =
                0.35875 - 0.48829 * p.cos() + 0.14128 * (2.0 * p).cos() - 0.01168 * (3.0 * p).cos();
            ring[from + i] * w
        })
        .collect();
    if segment.is_empty() {
        return None;
    }
    let n = (1usize << 19).max(segment.len().next_power_of_two());
    let mut re = segment;
    re.resize(n, 0.0);
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im);
    let power: Vec<f64> = (0..=n / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect();
    let power = &power;
    let bin = rate / n as f64;
    let bins_of = |lo: f64, hi: f64| {
        ((lo / bin).ceil() as usize).min(power.len())..((hi / bin).ceil() as usize).min(power.len())
    };
    // The floor: the median of each block.
    let block = ((FLOOR_BLOCK_HZ / bin) as usize).max(3);
    let mut floor = vec![0.0; power.len()];
    for start in (0..power.len()).step_by(block) {
        let end = (start + block).min(power.len());
        let mut part = power[start..end].to_vec();
        let mid = part.len() / 2;
        let (_, median, _) = part.select_nth_unstable_by(mid, f64::total_cmp);
        let median = *median;
        floor[start..end].fill(median);
    }
    // The peaks over it, their frequency and power from a parabola through the log power.
    let mut peaks: Vec<(f64, f64)> = Vec::new();
    for i in 1..power.len() - 1 {
        if power[i] > power[i - 1]
            && power[i] >= power[i + 1]
            && power[i] > PEAK_OVER_FLOOR * floor[i]
            && !tabled
                .iter()
                .any(|hz| (hz - i as f64 * bin).abs() < TABLED_HZ)
        {
            let (a, b, c) = (
                power[i - 1].max(1e-300).ln(),
                power[i].ln(),
                power[i + 1].max(1e-300).ln(),
            );
            let d = 0.5 * (a - c) / (a - 2.0 * b + c);
            peaks.push(((i as f64 + d) * bin, (b - 0.25 * (a - c) * d).exp()));
        }
    }
    let edges: [(f64, f64); METAL_BANDS] = std::array::from_fn(|b| m.edges(b));
    let inside = |b: usize| {
        let (lo, hi) = edges[b];
        move |hz: f64| hz >= lo && hz < hi
    };
    let all = peaks
        .iter()
        .filter(|(hz, _)| *hz >= m.lo_hz && *hz < m.hi_hz)
        .count()
        .max(1);
    // Each band's kept partials, strongest first.
    let kept: Vec<Vec<(f64, f64)>> = (0..METAL_BANDS)
        .map(|b| {
            let mut ps: Vec<(f64, f64)> = peaks
                .iter()
                .copied()
                .filter(|(hz, _)| inside(b)(*hz))
                .collect();
            ps.sort_by(|p, q| q.1.total_cmp(&p.1));
            let share = (KEPT * ps.len() as f64 / all as f64).round() as usize;
            ps.truncate(share.max(KEPT_LEAST).min(ps.len()));
            ps
        })
        .collect();
    // The exact lines: the strongest kept below 2 kHz, then the rest of every sparse band's.
    let mut low: Vec<(f64, f64)> = kept
        .iter()
        .flatten()
        .copied()
        .filter(|(hz, _)| *hz < EXACT_BELOW_HZ)
        .collect();
    low.sort_by(|p, q| q.1.total_cmp(&p.1));
    low.truncate(STRONGEST);
    let sparse = |b: usize| kept[b].len() <= SPARSE && edges[b].1 <= SPARSE_BELOW_HZ;
    for b in (0..METAL_BANDS).filter(|&b| sparse(b)) {
        for p in &kept[b] {
            if low.len() < METAL_EXACT && !low.iter().any(|q| q.0 == p.0) {
                low.push(*p);
            }
        }
    }
    let over_floor =
        |p: &(f64, f64)| p.1 / floor[((p.0 / bin).round() as usize).min(floor.len() - 1)];
    let mut standing: Vec<(f64, f64)> = kept
        .iter()
        .flatten()
        .copied()
        .filter(|p| !low.iter().any(|q| q.0 == p.0))
        .collect();
    standing.sort_by(|p, q| over_floor(q).total_cmp(&over_floor(p)));
    low.extend(
        standing
            .into_iter()
            .take(METAL_EXACT.saturating_sub(low.len())),
    );
    let is_exact = |p: &(f64, f64)| low.iter().any(|q| q.0 == p.0);

    let mut tone = MetalTone::default();
    let near_tabled = |i: usize| {
        tabled
            .iter()
            .any(|hz| (hz - i as f64 * bin).abs() < TABLED_HZ)
    };
    for (b, ps) in kept.iter().enumerate() {
        let (lo, hi) = edges[b];
        let bins: Vec<usize> = bins_of(lo, hi).filter(|&i| !near_tabled(i)).collect();
        let total: f64 = bins.iter().map(|&i| power[i]).sum();
        let between: f64 = bins.iter().map(|&i| power[i].min(floor[i])).sum();
        let scattered: Vec<f64> = ps
            .iter()
            .filter(|p| !is_exact(p))
            .map(|p| 10.0 * p.1.log10())
            .collect();
        let n = scattered.len().max(1) as f64;
        let mean = scattered.iter().sum::<f64>() / n;
        let spread = (scattered.iter().map(|d| (d - mean).powi(2)).sum::<f64>() / n).sqrt();
        tone.partials[b] = scattered.len() as f64;
        tone.spread_db[b] = if scattered.is_empty() { 6.0 } else { spread };
        tone.floor[b] = if total > 0.0 {
            (FLOOR_SHARE * between / total).min(0.9)
        } else {
            0.0
        };
        for (i, (hz, p)) in low.iter().enumerate() {
            if inside(b)(*hz) {
                tone.exact_hz[i] = *hz;
                tone.exact_db[i] = 10.0 * p.log10() - if scattered.is_empty() { 0.0 } else { mean };
            }
        }
    }
    Some(tone)
}

/// `metal.tsv`: the read ring, one line a value; a band's line its partials, spread, floor,
/// stretch and curve; an exact line its Hz and dB; a softer strike its velocity and tick, then each
/// band's curve at it, each table's level and T60s' factor, each band's tone and its exact lines;
/// a rattle (`Rattle`, set by hand) its reading (2 the hardest), rate, lift and time, when on.
pub(super) fn write_metal(path: &Path, m: &Metal) -> Result<(), String> {
    let mut o = String::from("# the metal: a cymbal's ring, read (`twf_build::metal`)\n");
    o.push_str(&format!(
        "lo_hz\t{}\nhi_hz\t{}\nrate\t{}\nseed\t{}\nstrike\t{}\nstrike_s\t{}\n",
        m.lo_hz, m.hi_hz, m.rate, m.seed, m.strike, m.strike_s
    ));
    for (b, band) in m.bands.iter().enumerate() {
        let curve: Vec<String> = band.curve_db.iter().map(|d| d.to_string()).collect();
        o.push_str(&format!(
            "band\t{b}\t{}\t{}\t{}\t{}\t{}\n",
            band.partials,
            band.spread_db,
            band.floor,
            band.stretch,
            curve.join("\t")
        ));
    }
    let trims = m.exact_trim_db.copied().unwrap_or([0.0; METAL_EXACT]);
    for (i, ((hz, db), trim)) in m.exact_hz.iter().zip(&m.exact_db).zip(trims).enumerate() {
        o.push_str(&format!("exact\t{i}\t{hz}\t{db}\t{trim}\n"));
    }
    let rattles = m.softer.iter().map(|s| s.rattle).chain([m.rattle]);
    for (i, r) in rattles.enumerate().filter(|(_, r)| r.is_on()) {
        o.push_str(&format!(
            "rattle	{i}	{}	{}	{}
",
            r.rate_hz, r.jump_db, r.relax_s
        ));
    }
    for (i, s) in m
        .softer
        .iter()
        .enumerate()
        .filter(|(_, s)| s.velocity > 0.0)
    {
        o.push_str(&format!("softer\t{i}\t{}\t{}\n", s.velocity, s.strike));
        for (b, curve) in s.curve_db.iter().enumerate() {
            let curve: Vec<String> = curve.iter().map(|d| d.to_string()).collect();
            o.push_str(&format!("softer_band\t{i}\t{b}\t{}\n", curve.join("\t")));
        }
        for (n, (db, decay)) in s.tables_db.iter().zip(&s.tables_decay).enumerate() {
            o.push_str(&format!("softer_table\t{i}\t{n}\t{db}\t{decay}\n"));
        }
        let Some(tone) = s.tone else { continue };
        for b in 0..METAL_BANDS {
            o.push_str(&format!(
                "softer_tone\t{i}\t{b}\t{}\t{}\t{}\n",
                tone.partials[b], tone.spread_db[b], tone.floor[b]
            ));
        }
        let exact = tone
            .exact_hz
            .iter()
            .zip(&tone.exact_db)
            .zip(&tone.exact_trim_db);
        for (k, ((hz, db), trim)) in exact.enumerate() {
            if *hz > 0.0 {
                o.push_str(&format!("softer_exact\t{i}\t{k}\t{hz}\t{db}\t{trim}\n"));
            }
        }
        for (n, lines) in tone.tables_db.iter().enumerate() {
            for (k, db) in lines.iter().enumerate().filter(|(_, db)| **db != 0.0) {
                o.push_str(&format!("softer_line\t{i}\t{n}\t{k}\t{db}\n"));
            }
        }
    }
    std::fs::write(path, o).map_err(|e| e.to_string())
}

/// `metal.tsv` read back; `None` when there is none. Its level is the patch's `metal_db`.
pub(crate) fn read_metal_file(path: &Path) -> Option<Metal> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut m = Metal::default();
    let mut tones: [Option<MetalTone>; 2] = [None, None];
    // The hardest's trims; a file from before them has none.
    let mut trims = [0.0; METAL_EXACT];
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split('\t').collect();
        let num = |i: usize| f.get(i).and_then(|v| v.trim().parse::<f64>().ok());
        match f[0] {
            "lo_hz" => m.lo_hz = num(1)?,
            "hi_hz" => m.hi_hz = num(1)?,
            "rate" => m.rate = num(1)?,
            "strike" => m.strike = num(1)?,
            "strike_s" => m.strike_s = num(1)?,
            "seed" => m.seed = f.get(1)?.trim().parse().ok()?,
            "band" => {
                let b = num(1)? as usize;
                let band = m.bands.get_mut(b)?;
                band.partials = num(2)?;
                band.spread_db = num(3)?;
                band.floor = num(4)?;
                band.stretch = num(5)?;
                for k in 0..METAL_KNOTS {
                    band.curve_db[k] = num(6 + k)?;
                }
            }
            "exact" => {
                let i = num(1)? as usize;
                *m.exact_hz.get_mut(i)? = num(2)?;
                *m.exact_db.get_mut(i)? = num(3)?;
                *trims.get_mut(i)? = num(4).unwrap_or(0.0);
            }
            "softer" => {
                let s = m.softer.get_mut(num(1)? as usize)?;
                s.velocity = num(2)?;
                s.strike = num(3)?;
            }
            "softer_band" => {
                let s = m.softer.get_mut(num(1)? as usize)?;
                let curve = s.curve_db.get_mut(num(2)? as usize)?;
                for (k, db) in curve.iter_mut().enumerate() {
                    *db = num(3 + k)?;
                }
            }
            "softer_table" => {
                let s = m.softer.get_mut(num(1)? as usize)?;
                let n = num(2)? as usize;
                *s.tables_db.get_mut(n)? = num(3)?;
                *s.tables_decay.get_mut(n)? = num(4)?;
            }
            "softer_tone" => {
                let s = tones.get_mut(num(1)? as usize)?.get_or_insert_default();
                let b = num(2)? as usize;
                *s.partials.get_mut(b)? = num(3)?;
                *s.spread_db.get_mut(b)? = num(4)?;
                *s.floor.get_mut(b)? = num(5)?;
            }
            "softer_exact" => {
                let s = tones.get_mut(num(1)? as usize)?.get_or_insert_default();
                let k = num(2)? as usize;
                *s.exact_hz.get_mut(k)? = num(3)?;
                *s.exact_db.get_mut(k)? = num(4)?;
                *s.exact_trim_db.get_mut(k)? = num(5).unwrap_or(0.0);
            }
            "softer_line" => {
                let s = tones.get_mut(num(1)? as usize)?.get_or_insert_default();
                let lines = s.tables_db.get_mut(num(2)? as usize)?;
                *lines.get_mut(num(3)? as usize)? = num(4)?;
            }
            "rattle" => {
                let rattle = Rattle {
                    rate_hz: num(2)?,
                    jump_db: num(3)?,
                    relax_s: num(4)?,
                };
                match num(1)? as usize {
                    2 => m.rattle = rattle,
                    i => m.softer.get_mut(i)?.rattle = rattle,
                }
            }
            _ => {}
        }
    }
    // Read once a build, held for the process: the voice takes a tone by reference.
    for (s, tone) in m.softer.iter_mut().zip(tones) {
        s.tone = tone.map(|t| &*Box::leak(Box::new(t)));
    }
    if trims.iter().any(|&t| t != 0.0) {
        m.exact_trim_db = Some(&*Box::leak(Box::new(trims)));
    }
    Some(m)
}

/// The cymbal route: the ring read from the hardest layer's first take, every other section off;
/// then the hardest layer stepped, and the softer layers as the softest strike's controls, the
/// hardest held.
pub(crate) fn build_metal(
    problem: &SynthProblem,
    out: &Path,
    passes: usize,
    first_step: f64,
) -> Result<(), String> {
    let drum = &problem.drum;
    let targets = &problem.targets;
    let hard_at = targets
        .iter()
        .position(|t| t.slot == 2)
        .ok_or("no hardest layer")?;
    let take = &targets[hard_at];
    let c = mxm_listening::parts::Context::new(&take.first.samples, take.first.rate)
        .ok_or("the take cannot be read")?;
    let begun = std::time::Instant::now();
    let clock = |stage: &str| println!("[{:.0} s] {stage}", begun.elapsed().as_secs_f64());
    println!(
        "{drum}: the lines read from layer {}'s first take",
        take.layer
    );
    let Lines { laws, glide } = match LINES.get() {
        Some(path) => read_lines_file(path)?,
        None => {
            let lines = read_lines(&c, &take.takes[0], Lead::Strongest)?;
            write_lines_file(&out.join(drum).join("lines.tsv"), &lines)?;
            lines
        }
    };
    // The lead's glide held to its own mode track, which the listener reads window by window: where
    // the glide misses a reading of it by more than the listener's same-mode span, it is fitted to
    // the track instead, as the glide readings are (`read_lines`). Fitted to the waveform with the
    // lines about it, the 22-inch tom's 45.1 Hz glided 30 % over 326 ms, the fit's limit, where its
    // track reads 45.9, 44.9 and 45.1 Hz from 60 ms; its table glided whole, and its 78–156 Hz
    // lines, steady in the take, swept over 85–170 Hz and rang there 18–28 dB over it (2026-10-13).
    let glide = glide.map(|(k, tau)| {
        use mxm_listening::resynth::{SAME_TRACK, tracks};
        let Some(lead) = laws.first() else {
            return (k, tau);
        };
        let windows = mxm_listening::parts::pitch::analyse(&c);
        let Some(track) = tracks(&windows).into_iter().find(|t| {
            t.len() >= 2 && t.last().is_some_and(|p| (p.1.hz / lead.hz - 1.0).abs() <= SAME_TRACK)
        }) else {
            return (k, tau);
        };
        let points: Vec<((f64, f64), f64)> = track
            .iter()
            .map(|(w, mode)| {
                let (a, b) = windows[*w].window_ms;
                ((a / 1000.0, b / 1000.0), mode.hz / lead.hz - 1.0)
            })
            .collect();
        // The glide's mean over a window, per unit of `k`.
        let mean = |t: f64, (a, b): (f64, f64)| t * ((-a / t).exp() - (-b / t).exp()) / (b - a);
        let miss = |k: f64, t: f64| {
            points
                .iter()
                .map(|&(w, r)| (r - k * mean(t, w)).abs())
                .fold(0.0, f64::max)
        };
        if miss(k, tau) <= SAME_TRACK {
            return (k, tau);
        }
        let (mut fitted, mut best) = ((0.0, 0.05), f64::INFINITY);
        for step in 0..=60 {
            let t = 0.003 * 300f64.powf(f64::from(step) / 60.0);
            let (num, den) = points.iter().fold((0.0, 0.0), |(n, d), &(w, r)| {
                (n + r * mean(t, w), d + mean(t, w).powi(2))
            });
            if den <= 0.0 {
                continue;
            }
            // Never more than the glide read: where a window's weight all but vanishes (a fast glide
            // read from 60 ms on), the slope alone would run away (3·10⁸ over 3 ms).
            let kk = (num / den).clamp(0.0, k);
            let err: f64 = points.iter().map(|&(w, r)| (r - kk * mean(t, w)).powi(2)).sum();
            if err < best {
                (fitted, best) = ((kk, t), err);
            }
        }
        println!(
            "  the lead's glide {:.1} % over {:.0} ms misses its track by {:.1} %: {:.1} % over {:.0} ms, fitted to it",
            100.0 * k,
            1000.0 * tau,
            100.0 * miss(k, tau),
            100.0 * fitted.0,
            1000.0 * fitted.1
        );
        fitted
    });
    // A strong line under the bands' lowest edge goes to a table however short it rings: no band
    // holds it.
    let strongest = laws.iter().map(|l| l.amp).fold(0.0, f64::max);
    let under = lowest_edge(&c.x[c.onset..], c.rate);
    let tone = |l: &LineLaw| {
        (l.t60 >= LONG_T60_S && l.hz < TONE_BELOW_HZ)
            || (l.hz < under && l.amp >= UNDER_SHARE * strongest)
    };
    let long: Vec<LineLaw> = laws
        .iter()
        .copied()
        .filter(|l| tone(l))
        .filter(|l| {
            !laws.iter().any(|o| {
                !tone(o) && (o.hz - l.hz).abs() < CLOSE_HZ && o.amp > l.amp && o.t60 >= PAIR_T60_S
            })
        })
        .collect();
    // The strike's lines, the strongest shorter ones, in a table of their own with their phases:
    // scattered over the bands, a drum's first swing came apart.
    let mut short: Vec<LineLaw> = laws
        .iter()
        .copied()
        .filter(|l| !tone(l) && l.hz >= under && l.hz < TONE_BELOW_HZ)
        .filter(|l| l.amp >= STRIKE_SHARE * strongest)
        .collect();
    short.sort_by(|a, b| b.amp.total_cmp(&a.amp));
    short.truncate(OVERTONES);
    let for_long = if short.is_empty() { TABLES } else { TABLES - 1 };
    let mut groups: Vec<Group> = if long.is_empty() {
        Vec::new()
    } else {
        group_by_life(&long, for_long.min(long.len()))
            .iter()
            .map(|members| {
                let lines: Vec<LineLaw> = members.iter().map(|&i| long[i]).collect();
                group_of(&lines)
            })
            .collect()
    };
    if !short.is_empty() {
        println!(
            "  the strike's lines: {} Hz",
            short
                .iter()
                .map(|l| format!("{:.0}", l.hz))
                .collect::<Vec<_>>()
                .join(" ")
        );
        // One stage: its lines all ring short, and a second carried the snare's 71 Hz on at 0.31 s
        // where its take's had gone in 0.1.
        let mut g = group_of(&short);
        g.tail = 0.0;
        groups.push(g);
    }
    let strike_table = (!short.is_empty()).then(|| groups.len() - 1);
    // The lead line, the take's rest pitch, glides as the drum route's does, and so does its table:
    // the 14-inch tom's settles from 99 to 95.6 Hz over its first 100 ms.
    let lead = laws.first().copied();
    // Each table's slow stage, read from its lines late in the take; not the strike's, whose lines
    // are gone in tens of milliseconds: read late, the 20 ms tables of seven of Big Rusty's
    // articulations took a tail from what else rang at their pitches (the sizzle ride mallet's 209 Hz
    // a 5 % one at 13.9 s, rung 18 dB over its take; the open hi-hat brush's 104 and 118 Hz, 21-36
    // dB over), which the hand then took back (2026-10-22).
    let ring = &c.x[c.onset..];
    let tabled_held: Vec<Vec<Held>> = groups
        .iter()
        .map(|g| held_lines(ring, c.rate, &g.lines))
        .collect();
    let mut late_read = vec![false; groups.len()];
    for (gi, ((g, held), read)) in groups
        .iter_mut()
        .zip(&tabled_held)
        .zip(&mut late_read)
        .enumerate()
    {
        if Some(gi) == strike_table {
            continue;
        }
        let late: Vec<Vec<(f64, f64)>> = held.iter().map(|h| h.late.clone()).collect();
        if let Some((t60, tail, tail_s)) = late_tail(g, &late) {
            (g.t60, g.tail, g.tail_s) = (t60, tail, tail_s);
            *read = true;
        }
    }
    // A line whose own level at `LATE_FROM_S` stands `LATE_APART_DB` under what its table's slow
    // stage gives it leaves the table for the bands, which follow it as the take does, and the
    // table is read again without it: a table's lines share its envelope, and the undamped kick's
    // 66 and 86 Hz, gone in half a second, rode its 53 Hz's 2.7 s slow stage 30–41 dB over the take,
    // the kick ringing a note above it (the owner, 2026-10-12: "pitched a little higher").
    let mut tabled_held = tabled_held;
    for (gi, g) in groups.iter_mut().enumerate() {
        if !late_read[gi] {
            continue;
        }
        let env = |t: f64| {
            (1.0 - g.tail) * 10f64.powf(-3.0 * t / g.t60) + g.tail * 10f64.powf(-3.0 * t / g.tail_s)
        };
        let keep: Vec<LineLaw> = g
            .lines
            .iter()
            .zip(&tabled_held[gi])
            .filter(|(l, h)| {
                h.late
                    .iter()
                    .find(|p| p.0 == LATE_FROM_S)
                    .is_none_or(|&(_, read)| {
                        20.0 * (read / (l.amp * env(LATE_FROM_S)).max(1e-30)).log10()
                            > -LATE_APART_DB
                    })
            })
            .map(|(l, _)| *l)
            .collect();
        if keep.is_empty() || keep.len() == g.lines.len() {
            continue;
        }
        *g = group_of(&keep);
        tabled_held[gi] = held_lines(ring, c.rate, &g.lines);
        let late: Vec<Vec<(f64, f64)>> = tabled_held[gi].iter().map(|h| h.late.clone()).collect();
        late_read[gi] = false;
        if let Some((t60, tail, tail_s)) = late_tail(g, &late) {
            (g.t60, g.tail, g.tail_s) = (t60, tail, tail_s);
            late_read[gi] = true;
        }
    }
    // Each tabled line meets the take at its pitch, read clear of the strike (`LINE_AT_S`): its level
    // at the strike moves by the median of the take against its table's envelope there, over the
    // points where the envelope stands within `LINE_SPAN_DB` of the strike; down always, up only for
    // a line ringing `LINE_UP_T60_S` or longer by its own law, by `LINE_UP_DB` at most. The line reading's levels at the strike, read through the strike's
    // broadband first windows, put the 22-inch tom's 58 Hz 14 dB under its 45 Hz, which its take
    // holds 44 dB under through the ring, and it rang 31–39 dB over the take; the undamped kick's
    // 86 Hz 14 dB over its 71.5 Hz, which its take holds 12–19 dB under, and the kick rang a note
    // above its take (the owner, 2026-10-12: "pitched a little higher"); its 71.5 Hz 25 dB under
    // the take, which left most of it in the rest, where its band played it at 93 Hz 39 dB over.
    // Raised as well, short lines read where they had gone into other sounds: the strike's table
    // rose 30 dB; and the snare's 346 Hz, ringing 0.64 s, read in its wires' noise, rose 22 dB.
    for g in &mut groups {
        let env = |t: f64| {
            (1.0 - g.tail) * 10f64.powf(-3.0 * t / g.t60) + g.tail * 10f64.powf(-3.0 * t / g.tail_s)
        };
        let mut moved = Vec::new();
        for (l, u) in g.lines.iter_mut().zip(g.undone.iter_mut()) {
            let mut apart: Vec<f64> = levels_at(ring, c.rate, l.hz, &LINE_AT_S, LINE_WINDOW_S)
                .into_iter()
                .filter(|&(t, _)| 20.0 * env(t).log10() > -LINE_SPAN_DB)
                .map(|(t, a)| 20.0 * (a / (l.amp * env(t)).max(1e-30)).log10())
                .collect();
            if apart.is_empty() {
                continue;
            }
            apart.sort_by(f64::total_cmp);
            let db = apart[apart.len() / 2];
            // Up only for a line that rings long by its own law: it is still there to read.
            let up = l.t60 >= LINE_UP_T60_S && db > LINE_SPAN_DB / 10.0;
            if db < -LINE_SPAN_DB / 10.0 || up {
                let db = db.clamp(-LINE_SPAN_DB, LINE_UP_DB);
                let gain = 10f64.powf(db / 20.0);
                l.amp *= gain;
                u.0 *= gain;
                moved.push(format!("{:.0} Hz {db:+.0}", l.hz));
            }
        }
        g.top = g.undone.iter().map(|u| u.0).fold(0.0, f64::max);
        if !moved.is_empty() {
            println!("  lines moved to the take's level: {} dB", moved.join(", "));
        }
    }
    let lead_table = lead.and_then(|l| {
        groups
            .iter()
            .position(|g| g.lines.iter().any(|m| m.hz == l.hz))
    });
    for (n, g) in groups.iter().enumerate() {
        println!(
            "  table {} holds {} Hz; T60 {:.3} s, {:.3} of it {:.2} s{}",
            n + 1,
            g.lines
                .iter()
                .map(|l| format!("{:.0}", l.hz))
                .collect::<Vec<_>>()
                .join(" "),
            g.t60,
            g.tail,
            g.tail_s,
            if lead_table == Some(n) && glide.is_some() {
                "; glides"
            } else {
                ""
            }
        );
    }
    clock("the tone's lines read");
    // The rest of the ring: the take less the lines the tables play.
    let mut tabled: Vec<LineLaw> = groups
        .iter()
        .flat_map(|g| g.lines.iter().copied())
        .collect();
    // The lead first: `lines_sound` glides the first line.
    if let Some(i) = lead.and_then(|l| tabled.iter().position(|m| m.hz == l.hz)) {
        tabled.swap(0, i);
    }
    let n = c.x.len() - c.onset;
    let held = lines_sound(&tabled, lead_table.and(glide), c.rate, n);
    let rest: Vec<f64> = (0..n).map(|i| c.x[c.onset + i] - held[i]).collect();
    println!("{drum}: the rest of the ring read");
    let held: Vec<Held> = tabled_held.into_iter().flatten().collect();
    let mut m = read_metal(&rest, ring, c.rate, &held, under);
    if under < Metal::default().lo_hz {
        println!("  the bands start at {under:.0} Hz: the take rings under 50 Hz");
    }
    // The softer strikes: the softest layer's first take, then the middle's.
    let table_hz: Vec<Vec<f64>> = groups
        .iter()
        .map(|g| g.lines.iter().map(|l| l.hz).collect())
        .collect();
    let hard_whole = curves_of(ring, c.rate, &m, &table_hz.concat());
    for (i, slot) in [0, 1].into_iter().enumerate() {
        let Some(t) = targets.iter().find(|t| t.slot == slot) else {
            continue;
        };
        let Some(ct) = mxm_listening::parts::Context::new(&t.first.samples, t.first.rate) else {
            continue;
        };
        m.softer[i] = softer_reading(
            &m,
            &hard_whole,
            ring,
            &ct.x[ct.onset..],
            ct.rate,
            &table_hz,
            strike_table,
        );
        let moved: Vec<String> = (0..METAL_BANDS)
            .map(|b| {
                format!(
                    "{:+.0}",
                    m.softer[i].curve_db[b][4] - m.bands[b].curve_db[4]
                )
            })
            .collect();
        println!(
            "  layer {}'s bands at 60 ms against the hardest's: {} dB",
            t.layer,
            moved.join(" ")
        );
        let s = &m.softer[i];
        let tables: Vec<String> = (0..groups.len())
            .map(|n| format!("{:+.1} dB, T60s x{:.2}", s.tables_db[n], s.tables_decay[n]))
            .collect();
        println!(
            "  layer {}'s tables against the hardest's: {}",
            t.layer,
            tables.join("; ")
        );
        if let Some(tone) = s.tone {
            let lines: Vec<String> = groups
                .iter()
                .zip(&tone.tables_db)
                .map(|(g, dbs)| {
                    dbs.iter()
                        .take(g.lines.len())
                        .map(|db| format!("{db:+.0}"))
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect();
            println!(
                "  layer {}'s table lines against their tables: {} dB",
                t.layer,
                lines.join("; ")
            );
        }
        let mut own: Vec<f64> = s
            .tone
            .map(|t| t.exact_hz.iter().copied().filter(|&hz| hz > 0.0).collect())
            .unwrap_or_default();
        own.sort_by(f64::total_cmp);
        let high: Vec<String> = own
            .iter()
            .filter(|&&hz| hz >= EXACT_BELOW_HZ)
            .map(|hz| format!("{hz:.0}"))
            .collect();
        println!(
            "  layer {}'s own tone: {} exact lines, {} from 2 kHz: {} Hz",
            t.layer,
            own.len(),
            high.len(),
            high.join(" ")
        );
    }
    for (b, band) in m.bands.iter().enumerate() {
        let (lo, hi) = m.edges(b);
        println!(
            "  band {:2} {:6.0}-{:6.0} Hz: {:4.0} partials, spread {:4.1} dB, floor {:.3}; {:6.1} dB at 0, {:6.1} at 20 ms, {:6.1} at 0.5 s, {:6.1} at 4 s",
            b + 1,
            lo,
            hi,
            band.partials,
            band.spread_db,
            band.floor,
            band.curve_db[0],
            band.curve_db[3],
            band.curve_db[6],
            band.curve_db[8]
        );
    }
    let exact: Vec<String> = m
        .exact_hz
        .iter()
        .filter(|&&hz| hz > 0.0)
        .map(|hz| format!("{hz:.0}"))
        .collect();
    println!("  exact lines: {} Hz", exact.join(" "));

    // Everything but the metal off; the recording's low cut off.
    let mut x = problem.start();
    for (name, value) in named_of(&SynthKickSpec {
        click: mxm_model_drums_dsp::synth_kick::Noise {
            level: 0.0,
            ..SynthKickSpec::default().click
        },
        bank: Bank {
            level: 0.0,
            ..Bank::default()
        },
        tables: [Table::default(); TABLES],
        low_cut_hz: 0.0,
        ..SynthKickSpec::default()
    }) {
        put(&mut x, &name, value);
    }
    put(&mut x, "metal_db", 0.0);
    put(&mut x, "v_hard", 1.0);
    // The tables in the take's units, as the bands are.
    for (n, g) in groups.iter().enumerate() {
        let glides = (lead_table == Some(n)).then_some(glide).flatten();
        put_table(&mut x, n + 1, g, glides, 1.0, true);
    }
    // Each layer met against its take in a render of the patch, matched to the take over the ring
    // (`RING_MATCH_S`); the hardest first, the softer readings' tables being relative to its. Not
    // when its levels are solved after it (`SOLVE`): the solve sets them all on the parts at once,
    // and from the levels as read it came closer than from the met ones on the twelve drums tried,
    // in half the time (2026-10-23, `NOTES.md`); met, the 18-inch tom mallet's middle body stood
    // 34 dB off its take before the solve began.
    //
    // Its tabled lines first, each moved by how far the render's stands from the take's, both read
    // as the drum gate reads them (`MEET_AT_S`), `MEET_PASSES` times: set from the lines' readings,
    // the undamped kick's 85.9 Hz rang 7–13 dB over the take on every strike, read with its 87.0 Hz
    // neighbour through a window that could not part them (2026-10-13). Read the same way in both,
    // a pair the window merges is met as the pair.
    //
    // Then its strike. The strike's table fills what the rest leaves of the take's lows over the
    // strike (`LOWS_S`): its lines, read at the strike through its broadband first windows, left the
    // undamped kick's hard thump 6 dB weak, and matched in loudness the whole hit then rang 7 dB
    // loud. The tick then fills what is left of the take's highs (`HIGHS_S`), within
    // `STRIKE_FIT_DB` of its peak reading: read as the peak of a take's first 0.3 ms, a kick's tick
    // carried a spike's flat highs where the take's first milliseconds are its beater's push, and
    // the snare's hard strike, at its peak reading, struck 11 dB dull; and the kick's hard hit clicked
    // 13 dB over its take (the owner, 2026-10-12: "a little too much click, or the click has too
    // much HF signal").
    let at = problem.velocities(&x);
    clock("the bands read");
    let meet = !SOLVE.get().copied().unwrap_or(false);
    let mut order: Vec<&Target> = targets.iter().filter(|_| meet).collect();
    order.sort_by_key(|t| std::cmp::Reverse(t.slot));
    for t in order {
        if t.slot < 2 && m.softer[t.slot].velocity <= 0.0 {
            continue;
        }
        let rate = f64::from(t.rate);
        let render = |x: &[f64], m: &Metal| -> Vec<f64> {
            let mut spec = problem.spec(x);
            let mut softer = m.softer;
            for (s, v) in softer.iter_mut().zip(at) {
                if s.velocity > 0.0 {
                    s.velocity = v;
                }
            }
            spec.metal = Metal {
                level: 1.0,
                softer,
                ..*m
            };
            let mut kick = SynthKick::new(spec, rate);
            let mut out = vec![0.0f32; (RENDER_S * rate) as usize];
            kick.strike(at[t.slot]);
            kick.render(&mut out);
            out.into_iter().map(f64::from).collect()
        };
        let take: Vec<f64> = t.first.samples.iter().map(|&v| f64::from(v)).collect();
        let take = &take[onset_of(&take)..];
        // The tabled lines, the strike's aside (it is gone by `MEET_AT_S`), where the take holds a
        // line within `LINE_SPAN_DB` of its strongest tabled one; a softer reading's only where it
        // has its own tone, which carries its lines' levels.
        let level = |y: &[f64], hz: f64| {
            levels_at(y, rate, hz, &[MEET_AT_S], MEET_WINDOW_S)
                .first()
                .map_or(0.0, |p| p.1)
        };
        let lines: Vec<(usize, usize, f64)> = groups
            .iter()
            .enumerate()
            .filter(|&(n, g)| {
                // A table gone by the window's start cannot be met there: the snare's 41 Hz, ringing
                // 0.125 s, rose 90 dB, three passes at the most, and its thump drowned the hit.
                let from = MEET_AT_S - MEET_WINDOW_S / 2.0;
                let env = (1.0 - g.tail) * 10f64.powf(-3.0 * from / g.t60)
                    + g.tail * 10f64.powf(-3.0 * from / g.tail_s);
                Some(n) != strike_table && n < TABLES && 20.0 * env.log10() > -LINE_SPAN_DB / 2.0
            })
            .flat_map(|(n, g)| {
                g.lines
                    .iter()
                    .take(OVERTONES)
                    .enumerate()
                    .map(move |(k, l)| (n, k, l.hz))
            })
            .collect();
        let wants: Vec<f64> = lines.iter().map(|&(_, _, hz)| level(take, hz)).collect();
        let strongest = wants.iter().copied().fold(0.0, f64::max);
        let own_tone = t.slot == 2 || m.softer[t.slot].tone.is_some();
        // The render met at one level, read before anything moves: matched again on every pass, a
        // part carrying most of the ring never reads louder for being raised.
        let gain = {
            let first = render(&x, &m);
            ring_gain(take, &first[onset_of(&first)..], rate)
        };
        let mut moved = vec![0.0; lines.len()];
        for _ in 0..if own_tone { MEET_PASSES } else { 0 } {
            let out = render(&x, &m);
            let model = &out[onset_of(&out)..];
            let mut tone = m.softer.get(t.slot).and_then(|s| s.tone).cloned();
            for (i, &(n, k, hz)) in lines.iter().enumerate() {
                let got = gain * level(model, hz);
                if wants[i] < strongest * 10f64.powf(-LINE_SPAN_DB / 20.0) || got <= 0.0 {
                    continue;
                }
                let db = (20.0 * (wants[i] / got).log10()).clamp(-LINE_SPAN_DB, LINE_UP_DB);
                if t.slot == 2 {
                    let name = format!("t{}o{}_db", n + 1, k + 1);
                    let axis = &SETTINGS[index(&name)].axis;
                    let to = (problem.value(&x, &name) + db).clamp(axis.lo, axis.hi);
                    moved[i] += to - problem.value(&x, &name);
                    put(&mut x, &name, to);
                } else if let Some(tone) = tone.as_mut() {
                    tone.tables_db[n][k] += db;
                    moved[i] += db;
                }
            }
            if let Some(tone) = tone {
                m.softer[t.slot].tone = Some(&*Box::leak(Box::new(tone)));
            }
        }
        let said: Vec<String> = lines
            .iter()
            .zip(&moved)
            .filter(|(_, db)| db.abs() >= 1.0)
            .map(|(&(_, _, hz), db)| format!("{hz:.0} Hz {db:+.0}"))
            .collect();
        if !said.is_empty() {
            println!(
                "  layer {}'s lines met in its render: {} dB",
                t.layer,
                said.join(", ")
            );
        }
        // Then its bands' exact lines under `EXACT_BELOW_HZ`, each trimmed to the take's level
        // there (`MetalTone::exact_trim_db`); one still ringing `EXACT_DROP_DB` over it on the
        // last pass is taken out. Moved by its read level instead, a line moved its band's others
        // the other way, the band being scaled to its curve whatever its lines: the undamped
        // kick's 64–104 Hz band, read between its tabled lines, rang it all at 92.6 Hz, 30 dB over
        // the take there, and the snare's soft 61, 63 and 75 Hz, dropped, handed their power to its
        // 52 and 66 Hz, 16–20 dB over (2026-10-13). Given to the band's floor instead, the floor
        // rose between the lines left and the kick's soft and middle hits lost six to nine of their
        // 239–709 Hz lines into it.
        //
        // The render is matched to the take again first, its tabled lines met: matched as it
        // was before them, the undamped kick's hard 86 Hz having come down 7 dB, its exact lines
        // read low against the take, rose, and its 173.0 and 173.6 Hz rang together 10 dB over
        // the take's 174.9 (2026-10-13).
        let gain = if own_tone {
            let now = render(&x, &m);
            let after = ring_gain(take, &now[onset_of(&now)..], rate);
            println!(
                "  layer {}'s render matched to its take: {:+.1} dB, then {:+.1} dB with its lines met",
                t.layer,
                20.0 * gain.log10(),
                20.0 * after.log10()
            );
            after
        } else {
            gain
        };
        let (mut exact_moved, mut dropped) = ([0.0f64; METAL_EXACT], Vec::new());
        for pass in 0..if own_tone { MEET_PASSES } else { 0 } {
            let out = render(&x, &m);
            let model = &out[onset_of(&out)..];
            let mut tone = match m.softer.get(t.slot).and_then(|s| s.tone) {
                Some(tone) => tone.clone(),
                None => MetalTone {
                    partials: m.bands.map(|b| b.partials),
                    spread_db: m.bands.map(|b| b.spread_db),
                    floor: m.bands.map(|b| b.floor),
                    exact_hz: m.exact_hz,
                    exact_db: m.exact_db,
                    exact_trim_db: m.exact_trim_db.copied().unwrap_or([0.0; METAL_EXACT]),
                    ..MetalTone::default()
                },
            };
            let lines = tone.exact_hz.iter().zip(&mut tone.exact_trim_db);
            for ((hz, trim), moved) in lines.zip(&mut exact_moved) {
                if *hz <= 0.0 || *hz >= EXACT_BELOW_HZ || *trim <= METAL_EXACT_GONE_DB {
                    continue;
                }
                let (want, got) = (level(take, *hz), gain * level(model, *hz));
                if (want < strongest * 10f64.powf(-LINE_SPAN_DB / 20.0) && got <= want)
                    || got <= 0.0
                {
                    continue;
                }
                let by = (20.0 * (want.max(1e-12) / got).log10()).clamp(-LINE_SPAN_DB, LINE_UP_DB);
                if pass + 1 == MEET_PASSES && by < -EXACT_DROP_DB {
                    dropped.push(format!("{hz:.0}"));
                    *trim = METAL_EXACT_GONE_DB;
                } else {
                    *trim += by;
                    *moved += by;
                }
            }
            match m.softer.get_mut(t.slot) {
                Some(s) => s.tone = Some(&*Box::leak(Box::new(tone))),
                None => m.exact_trim_db = Some(&*Box::leak(Box::new(tone.exact_trim_db))),
            }
        }
        let exact_hz = match m.softer.get(t.slot).and_then(|s| s.tone) {
            Some(tone) => tone.exact_hz,
            None => m.exact_hz,
        };
        let said: Vec<String> = exact_hz
            .iter()
            .zip(&exact_moved)
            .filter(|(_, db)| db.abs() >= 3.0)
            .map(|(hz, db)| format!("{hz:.0} Hz {db:+.0}"))
            .collect();
        if !said.is_empty() {
            println!(
                "  layer {}'s exact lines met in its render: {} dB",
                t.layer,
                said.join(", ")
            );
        }
        if !dropped.is_empty() {
            println!(
                "  layer {}'s exact lines dropped, ringing over the take: {} Hz",
                t.layer,
                dropped.join(" ")
            );
        }
        // `rest` and `part`, the render without the part and the part alone, matched to the take
        // by `matched` (`ring_gain` or `body_gain`).
        let apart = |with: &[f64],
                     without: &[f64],
                     matched: fn(&[f64], &[f64], f64) -> f64|
         -> (Vec<f64>, Vec<f64>) {
            let from = onset_of(with);
            let gain = matched(take, &with[from..], rate);
            (
                without[from..].iter().map(|b| b * gain).collect(),
                with[from..]
                    .iter()
                    .zip(&without[from..])
                    .map(|(a, b)| (a - b) * gain)
                    .collect(),
            )
        };
        if let Some(n) = strike_table {
            let hz: Vec<f64> = groups[n].lines.iter().map(|l| l.hz).collect();
            let (lo, hi) = (
                hz.iter().copied().fold(f64::MAX, f64::min) / 2f64.sqrt(),
                hz.iter().copied().fold(0.0, f64::max) * 2f64.sqrt(),
            );
            let name = format!("t{}_db", n + 1);
            let mut quiet = x.clone();
            put(&mut quiet, &name, -80.0);
            // Fitted with the bands' strike silent in its range, its tones fill the take's lows
            // themselves, and the bands' strike is met after it: fitted against the bands as read,
            // the bands' noise filled them first, the 18-inch tom's hard strike table went to its
            // limit, 20 dB down, and the hit had "far too much click and too little body" (the
            // owner, 2026-10-13); its soft table, 14 dB up beside bands lowered 18 dB, went to 7 dB
            // down beside bands as read.
            let mut clear = m;
            for b in (0..METAL_BANDS).filter(|&b| {
                let (a, z) = m.edges(b);
                z > lo && a < hi
            }) {
                let curve = match t.slot {
                    0 | 1 => &mut clear.softer[t.slot].curve_db[b],
                    _ => &mut clear.bands[b].curve_db,
                };
                for db in curve.iter_mut().take(STRIKE_KNOTS) {
                    *db = -200.0;
                }
            }
            let (rest, part) = apart(&render(&x, &clear), &render(&quiet, &clear), ring_gain);
            let lows = |y: &[f64]| power_over(y, 0, LOWS_S, lo, hi, rate);
            if let Some(share) = fill_share(lows(take), lows(&rest), lows(&part)) {
                let db = (20.0 * share.max(1e-6).log10()).clamp(-STRIKE_FIT_DB, STRIKE_FIT_DB);
                if t.slot == 2 {
                    let read = problem.value(&x, &name);
                    put(&mut x, &name, read + db);
                } else {
                    m.softer[t.slot].tables_db[n] += db;
                }
                println!(
                    "  layer {}'s strike table: {db:+.1} dB, to its take's lows over the strike",
                    t.layer
                );
            }
        }
        // Then its bands' strike, the curves' first `STRIKE_KNOTS` points, each band met to the
        // take's there, both read alike (each band alone from the whole sound, `band_alone`, over
        // the point's window) and matched by the body's loudness, as the gate matches them. A band
        // cut from a whole take spreads a narrow band's energy tens of milliseconds either way, and
        // read so from the take alone, a band's first points took in the louder ring after the
        // strike, which the model then played from its first sample: the 18-inch tom's soft and
        // middle strikes stood 3–10 dB over their takes in every octave from 250 Hz through the
        // first 3 ms (the owner, 2026-10-13: the kick's hard "like a carboard box in the beginnig",
        // the snare "mainly noise", the 22-inch tom's "attack is too noisy"). Read alike in the
        // render, the spread would be the same in both only where their rings match: met so, the
        // 18-inch tom's soft strike stood 6–10 dB over its take in every octave from 125 Hz through
        // its first 3 ms, its bands alone 7–11 dB over at 0.5–4 kHz. So a band as wide as a short
        // window resolves is read in that window over the strike itself (`STRIKE_WINDOWS`), Hann,
        // the same in both; a narrower one, cut from the whole sound. Only ever lowered: met both
        // ways, the tom's middle bands rose up to 36 dB where the render's read under the take's,
        // and its strike clicked 17 dB over its take.
        if own_tone {
            let take_spectrum = spectrum_of(take, rate);
            let edges: [(f64, f64); METAL_BANDS] = std::array::from_fn(|b| m.edges(b));
            let take_bands: Vec<Vec<f64>> = edges
                .iter()
                .map(|&(lo, hi)| band_alone(&take_spectrum, take.len(), rate, lo, hi))
                .collect();
            let at_knot = |y: &[f64], b: usize, k: usize| {
                let (lo, hi) = edges[b];
                let t = METAL_KNOT_S[k];
                let width = knot_width(lo, hi, t);
                mean_power(y, rate, (t - width / 2.0).max(0.0), width)
            };
            let read = |y: &[f64], alone: &[f64], b: usize, k: usize| {
                let (lo, hi) = edges[b];
                let (from, width) = STRIKE_WINDOWS[k];
                if hi - lo >= 1.0 / width {
                    window_power(y, rate, from, width, lo, hi)
                } else {
                    at_knot(alone, b, k)
                }
            };
            let mut moved = [[0.0f64; STRIKE_KNOTS]; METAL_BANDS];
            for _ in 0..STRIKE_KNOT_PASSES {
                let out = render(&x, &m);
                let model = &out[onset_of(&out)..];
                let gain = body_gain(take, model, rate);
                let spectrum = spectrum_of(model, rate);
                let model_bands: Vec<Vec<f64>> = edges
                    .iter()
                    .map(|&(lo, hi)| band_alone(&spectrum, model.len(), rate, lo, hi))
                    .collect();
                for k in 0..STRIKE_KNOTS {
                    let wants: Vec<f64> = (0..METAL_BANDS)
                        .map(|b| read(take, &take_bands[b], b, k))
                        .collect();
                    let loudest = wants.iter().copied().fold(0.0, f64::max);
                    for (b, &want) in wants.iter().enumerate() {
                        let got = gain * gain * read(model, &model_bands[b], b, k);
                        if want < loudest * 10f64.powf(-STRIKE_KNOT_SPAN_DB / 10.0) || got <= 1e-30
                        {
                            continue;
                        }
                        let db = (10.0 * (want / got).log10()).clamp(-STRIKE_KNOT_DB, 0.0);
                        let curve = match t.slot {
                            0 | 1 => &mut m.softer[t.slot].curve_db[b],
                            _ => &mut m.bands[b].curve_db,
                        };
                        curve[k] += db;
                        moved[b][k] += db;
                    }
                }
            }
            let said: Vec<String> = (0..STRIKE_KNOTS)
                .map(|k| {
                    let all: Vec<f64> = (0..METAL_BANDS).map(|b| moved[b][k]).collect();
                    let mean = all.iter().sum::<f64>() / all.len() as f64;
                    let (lo, hi) = all
                        .iter()
                        .fold((f64::MAX, f64::MIN), |(a, z), &v| (a.min(v), z.max(v)));
                    format!(
                        "{:.0} ms {mean:+.0} dB ({lo:+.0} to {hi:+.0})",
                        1000.0 * METAL_KNOT_S[k]
                    )
                })
                .collect();
            println!(
                "  layer {}'s bands' strike met in its render: {}",
                t.layer,
                said.join(", ")
            );
        }
        let mut silent = m;
        *tick_of(&mut silent, t.slot) = 0.0;
        // The strike's highs matched as the drum gate matches them, by the body's loudness: matched
        // over the ring, the 18-inch tom's soft hit read its highs 3.9 dB under the gate's reading
        // of them, +4.9 dB over its take where the gate read +8.7 (2026-10-13).
        let (rest, tick) = apart(&render(&x, &m), &render(&x, &silent), body_gain);
        let highs = |y: &[f64]| power_over(y, 0, HIGHS_S, HIGHS_HZ, rate / 2.0, rate);
        let mut tick_off = false;
        if let Some(share) = fill_share(highs(take), highs(&rest), highs(&tick)) {
            let share = share.min(10f64.powf(STRIKE_FIT_DB / 20.0));
            *tick_of(&mut m, t.slot) *= share;
            tick_off = share <= 0.0;
            println!(
                "  layer {}'s tick: {}",
                t.layer,
                if share > 0.0 {
                    format!("{:+.1} dB from its peak reading", 20.0 * share.log10())
                } else {
                    "off, the rest of its strike plays the take's highs".to_string()
                }
            );
        }
        // Then, where the rest of the strike still plays more highs than the take with the tick
        // off, its tables' rise slowed: a softer stick stays on the head longer, and the modes build
        // over its contact. Risen over 1 ms, the 18-inch tom's 41 Hz table and its strike's 152 Hz
        // each played as much of the soft and middle strikes' highs as the takes', and the hits
        // clicked 7–9 dB over them (2026-10-13). As the strike's hardness slows them
        // (`Controls::attack`, which reaches a metal patch's tables alone): each octave doubles
        // their rise, the middle's by `vm_attack` at its velocity, the softest's by `vs_attack`,
        // the hardest's tables' own attacks. The bands' strike is met above, not lowered with it:
        // lowered 6 dB an octave as the hardness lowers it, 2.8 octaves, the 18-inch tom's middle
        // strike went dull, its first 20 ms' centroid 90 Hz where the take's is 131 (the owner,
        // 2026-10-13: "a biuv sound in the attack. Very short pitch decay"). Their first point alone
        // comes down, `SOFTEN_ONSET_DB` an octave, the bands rising into their strike: started at
        // their strike's level, they stepped on, and the tom's soft strike, its tables risen 8 times
        // slower and its bands' strike met, clicked 8 dB over its take, the bands alone 3 dB over
        // its highs. The least softening that meets the take's highs.
        let over = |x: &[f64], m: &Metal| {
            let out = render(x, m);
            let model = &out[onset_of(&out)..];
            let gain = body_gain(take, model, rate);
            10.0 * (gain * gain * highs(model) / highs(take).max(1e-30)).log10()
        };
        if tick_off && over(&x, &m) > SOFTEN_OVER_DB {
            let tables: Vec<(String, f64)> = (1..=TABLES)
                .filter(|n| problem.value(&x, &format!("t{n}_db")) > -79.9)
                .map(|n| {
                    let name = format!("t{n}_attack_ms");
                    let read = problem.value(&x, &name);
                    (name, read)
                })
                .collect();
            let softened = |octaves: f64| {
                let mut y = x.clone();
                let hardness = 2f64.powf(octaves);
                match t.slot {
                    2 => {
                        for (name, read) in &tables {
                            let axis = &SETTINGS[index(name)].axis;
                            put(&mut y, name, (read / hardness).clamp(axis.lo, axis.hi));
                        }
                    }
                    1 => {
                        put(&mut y, "vm_velocity", at[1]);
                        put(&mut y, "vm_attack", hardness);
                    }
                    _ => put(&mut y, "vs_attack", hardness),
                }
                // And its bands rise into the strike: their first point comes down, the rest stay.
                let mut n = m;
                for b in 0..METAL_BANDS {
                    let curve = match t.slot {
                        0 | 1 => &mut n.softer[t.slot].curve_db[b],
                        _ => &mut n.bands[b].curve_db,
                    };
                    curve[0] += SOFTEN_ONSET_DB * octaves;
                }
                (y, n)
            };
            // Between none (over) and `SOFTEN_OCTAVES`.
            let (mut meets, mut over_at) = (-SOFTEN_OCTAVES, 0.0);
            let at_most = softened(meets);
            if over(&at_most.0, &at_most.1) <= 0.0 {
                for _ in 0..SOFTEN_STEPS {
                    let mid = 0.5 * (meets + over_at);
                    let (y, n) = softened(mid);
                    if over(&y, &n) > 0.0 {
                        over_at = mid;
                    } else {
                        meets = mid;
                    }
                }
            }
            (x, m) = softened(meets);
            println!(
                "  layer {}'s strike softened: its tables rise {:.1} times slower and its bands from \
                 {:.0} dB under their strike, to its take's highs over the strike",
                t.layer,
                2f64.powf(-meets),
                -SOFTEN_ONSET_DB * meets
            );
        }
        // Last, its rest pitch, read by the listener's rule as the drum gate reads it (the lowest
        // believed mode within 12 dB of the strongest, 160–400 ms): where the render's sits under
        // the take's, its lines there come down `REST_STEP_DB` at a time; where it sits over, its
        // lines at the take's come up. Met at 0.6 s, the undamped kick's middle 56 Hz was the
        // strongest mode of its ring by the listener's reading, 4.9 dB over its 71 Hz, where the
        // take has none and a spectrum of the window put it 15 dB under; the hit rested at 56 Hz
        // for the take's 71, and the snare's middle at 129 Hz for its take's 217 (2026-10-13). Met
        // before the strike's steps, the kick's middle rested at 71.5 Hz, and at 56 once its
        // strike's table (-7.3 dB) and tick (+14.1 dB) were set.
        let rest_of = |samples: &[f32]| -> Option<f64> {
            use mxm_listening::parts::{Context, pitch};
            let c = Context::new(samples, t.first.rate)?;
            pitch::rest(&pitch::analyse(&c), &[]).map(|mode| mode.hz)
        };
        // Only where its first two takes agree on it, as the gate holds a hit to a pitch: the
        // undamped kick's hard takes rest at 56 and 71 Hz, and its 56 Hz, raised 9 dB to the first,
        // rang over its take.
        let rests: Vec<f64> = t
            .takes
            .iter()
            .take(2)
            .filter_map(|r| r.find("pitch.rest", None).and_then(|x| x.value))
            .collect();
        let agree = rests.len() == 2 && (rests[1] / rests[0] - 1.0).abs() <= REST_MARGIN;
        if own_tone && !agree {
            println!(
                "  layer {}'s rest pitch not met: its first two takes rest at {} Hz",
                t.layer,
                rests
                    .iter()
                    .map(|r| format!("{r:.1}"))
                    .collect::<Vec<_>>()
                    .join(" and ")
            );
        }
        if let Some(want) = rest_of(&t.first.samples).filter(|_| own_tone && agree) {
            let mut said = Vec::new();
            for _ in 0..REST_STEPS {
                let out: Vec<f32> = render(&x, &m).iter().map(|&v| v as f32).collect();
                let Some(got) = rest_of(&out) else {
                    break;
                };
                let (at_hz, db) = if got < want * (1.0 - REST_MARGIN) {
                    (got, -REST_STEP_DB)
                } else if got > want * (1.0 + REST_MARGIN) {
                    (want, REST_STEP_DB)
                } else {
                    break;
                };
                let near = |hz: f64| hz > 0.0 && (hz / at_hz - 1.0).abs() <= REST_NEAR;
                let mut moved = 0;
                let mut tone = m.softer.get(t.slot).and_then(|s| s.tone).cloned();
                for &(n, k, _) in lines.iter().filter(|l| near(l.2)) {
                    if t.slot == 2 {
                        let name = format!("t{}o{}_db", n + 1, k + 1);
                        let axis = &SETTINGS[index(&name)].axis;
                        let to = (problem.value(&x, &name) + db).clamp(axis.lo, axis.hi);
                        put(&mut x, &name, to);
                    } else if let Some(tone) = tone.as_mut() {
                        tone.tables_db[n][k] += db;
                    }
                    moved += 1;
                }
                let mut hard_trims = m.exact_trim_db.copied().unwrap_or([0.0; METAL_EXACT]);
                let (exact_hz, trims) = match tone.as_mut() {
                    Some(tone) => (tone.exact_hz, &mut tone.exact_trim_db),
                    None => (m.exact_hz, &mut hard_trims),
                };
                for (hz, trim) in exact_hz.iter().zip(trims.iter_mut()) {
                    if near(*hz) && *trim > METAL_EXACT_GONE_DB {
                        *trim += db;
                        moved += 1;
                    }
                }
                match tone {
                    Some(tone) => m.softer[t.slot].tone = Some(&*Box::leak(Box::new(tone))),
                    None => m.exact_trim_db = Some(&*Box::leak(Box::new(hard_trims))),
                }
                // No line there: a pitch the render's bands ring under the take's comes down with the
                // band holding it, over the ring's window (`REST_KNOTS`). The 18-inch tom's middle,
                // its strike's bands met, rested at 53 Hz in its 50–76 Hz band, no line within 3 %.
                if moved == 0 && db < 0.0 {
                    if let Some(b) = (0..METAL_BANDS).find(|&b| {
                        let (lo, hi) = m.edges(b);
                        at_hz >= lo && at_hz < hi
                    }) {
                        let curve = match t.slot {
                            0 | 1 => &mut m.softer[t.slot].curve_db[b],
                            _ => &mut m.bands[b].curve_db,
                        };
                        for k in REST_KNOTS {
                            curve[k] += db;
                        }
                        said.push(format!("{at_hz:.0} Hz's band {db:+.0} dB"));
                        continue;
                    }
                }
                if moved == 0 {
                    said.push(format!("no line at {at_hz:.0} Hz to move"));
                    break;
                }
                said.push(format!("{at_hz:.0} Hz {db:+.0} dB"));
            }
            let now: Vec<f32> = render(&x, &m).iter().map(|&v| v as f32).collect();
            println!(
                "  layer {}'s rest pitch, {want:.1} Hz in its take: {}; {} in its render",
                t.layer,
                if said.is_empty() {
                    "met".to_string()
                } else {
                    said.join(", ")
                },
                rest_of(&now).map_or("none".to_string(), |hz| format!("{hz:.1} Hz"))
            );
        }
    }
    // Each layer's rest pitch once every layer is met: a later layer's steps may reach an earlier
    // one's strike.
    for t in targets.iter().filter(|_| meet) {
        if t.slot < 2 && m.softer[t.slot].velocity <= 0.0 {
            continue;
        }
        let mut spec = problem.spec(&x);
        let mut softer = m.softer;
        for (s, v) in softer.iter_mut().zip(at) {
            if s.velocity > 0.0 {
                s.velocity = v;
            }
        }
        spec.metal = Metal {
            level: 1.0,
            softer,
            ..m
        };
        let mut kick = SynthKick::new(spec, f64::from(t.rate));
        let mut out = vec![0.0f32; (RENDER_S * f64::from(t.rate)) as usize];
        kick.strike(at[t.slot]);
        kick.render(&mut out);
        let rest = |samples: &[f32]| {
            use mxm_listening::parts::{Context, pitch};
            Context::new(samples, t.rate)
                .and_then(|c| pitch::rest(&pitch::analyse(&c), &[]))
                .map_or("none".to_string(), |mode| format!("{:.1} Hz", mode.hz))
        };
        println!(
            "  layer {}'s rest pitch with every layer met: {} in its render, {} in its take",
            t.layer,
            rest(&out),
            rest(&t.first.samples)
        );
    }
    METAL
        .set(m)
        .map_err(|_| "the metal was read already".to_string())?;
    clock("the ring read");
    let hard = Layers {
        voice: problem,
        targets: &targets[hard_at..=hard_at],
    };
    let solving = SOLVE.get().copied().unwrap_or(false);
    if !solving {
        let (loss, counts) = judge(&hard, &x);
        println!(
            "== the ring as read: {} established, loss {loss:.2}",
            counts_line(&counts)
        );
    }
    write_named(&out.join("read").join(drum), "metal, as read", &x)?;
    if passes > 0 {
        // The hardest layer by the step method, every setting the patch uses, as a drum's is: as
        // read, eight cymbals' hardest layers stood 7–33 established differences behind the
        // drum route's stepped ones.
        // A table's slow stage stays as its late lines read it: the listener hears a hit's first
        // 1.6 s, the ring goes on for ten, and stepped by the first alone the crash's 472 Hz line
        // held 21 dB over its reading, beating at 9 Hz with 481 where the take's 462 and 481 beat
        // at 19 (the owner, 2026-10-11: "it still has the brr sound. it starts after about 2
        // seconds").
        let held_late = |name: &str| {
            (1..=groups.len()).any(|n| {
                late_read[n - 1] && (name == format!("t{n}_tail") || name == format!("t{n}_tail_s"))
            })
        };
        // A table's level, its lines' levels, its T60 and its lowpass stay as read too: the
        // listener reads tone as octaves to 0.7 s, and stepped by it the crash's 546 Hz table rose
        // 4.6 dB and its lowpass an octave, its softest strike's 500–1000 Hz 5 dB over the take's
        // from 0.3 s on (the owner, 2026-10-12: "the model is lower").
        let held_read = |name: &str| {
            (1..=groups.len()).any(|n| {
                name.strip_prefix(&format!("t{n}")).is_some_and(|r| {
                    r == "_db"
                        || r == "_s"
                        || r.starts_with("_lp")
                        || (r.starts_with('o') && r.ends_with("_db"))
                })
            })
        };
        let live: Vec<(usize, String)> = live_settings(&x)
            .into_iter()
            .filter(|(_, name)| !held_late(name) && !held_read(name))
            .collect();
        println!(
            "{drum}: the step method on layer {}, {} settings",
            take.layer,
            live.len()
        );
        let signs = signs_for(&hard, &x);
        (x, _) = steps_ahead(&hard, &x, &signs, &live, first_step, passes);
        write_named(&out.join("steps").join(drum), "metal, stepped", &x)?;
        clock("the hardest layer stepped");
    }
    if passes > 0 && hard_at > 0 {
        soften_layers(problem, &mut x, first_step, passes);
        clock("the softer layers stepped");
    }
    let dir = out.join(drum);
    if solving {
        println!("== {drum} built: its levels solved next");
        write_named(&dir, "build, metal", &x)?;
        clock("built");
        return Ok(());
    }
    let (loss, counts) = judge(problem, &x);
    println!(
        "== {drum} built: {} established, loss {loss:.2}",
        counts_line(&counts)
    );
    write_named(&dir, &format!("build, metal, loss {loss}"), &x)?;
    let signs = signs_for(problem, &x);
    for (t, sign) in targets.iter().zip(&signs) {
        if let Some(s) = render_target(problem, &x, t, *sign, t.seconds) {
            mxm_audio_file::write(
                dir.join(format!("synth-L{}.wav", t.layer)),
                &s.samples,
                1,
                s.rate,
                mxm_audio_file::Target::WavFloat32,
            )
            .map_err(|e| format!("{e:?}"))?;
        }
    }
    println!("-> {}", dir.display());
    Ok(())
}
