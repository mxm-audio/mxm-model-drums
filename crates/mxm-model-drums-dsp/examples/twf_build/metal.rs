//! The cymbal route (`build --metal yes`): a cymbal's long-ringing lines into the tables, grouped by
//! their lives as a drum's are, and the rest of its ring read from its hardest layer's first take,
//! less those lines, into the voice's `Metal` — fourteen bands, each its partials' count and spread,
//! the noise between them and its level over time, and a sparse band's lines and the strongest low
//! ones exactly. The softest and the middle layers' first takes are read too, each band's level
//! over time, each table's level and decay, and their own tone (`MetalSofter`). Then the hardest
//! layer by the step
//! method, its tables' slow stages held as read, and the softer layers' strike and tone, the
//! hardest held. What is read lives beside the patch, in `metal.tsv`, which `saved` loads with it
//! and `write_named` writes with it.

use super::*;
use mxm_model_drums_dsp::synth_kick::{
    METAL_BANDS, METAL_EXACT, METAL_KNOT_S, METAL_KNOTS, Metal, MetalBand, MetalSofter, MetalTone,
    TABLES,
};
use std::f64::consts::TAU;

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
/// A peak this close to a tabled line, Hz, is that line, played by its table already.
const TABLED_HZ: f64 = 2.0;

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
/// from `LATE_FROM_S` while it still falls, and the share that meets it there. `None` when the
/// levels hold no fall slower than the stage the table has.
fn late_tail(g: &Group, late: &[Vec<(f64, f64)>]) -> Option<(f64, f64)> {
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
    if tail_s <= g.tail_s.max(g.t60) {
        return None;
    }
    let at = 10f64.powf((md + slope * (LATE_FROM_S - mt)) / 20.0);
    let (e1, e2) = (
        10f64.powf(-3.0 * LATE_FROM_S / g.t60),
        10f64.powf(-3.0 * LATE_FROM_S / tail_s),
    );
    Some((((at - e1) / (e2 - e1)).clamp(0.0, 1.0), tail_s))
}

/// `x` between `lo` and `hi` Hz alone, `spectrum` being its transform padded a second past its end so
/// a band's ringing does not wrap: a brick wall on the whole take, whose bins are the take's length
/// fine. Band filters at the edges were too gentle for bands this narrow (the crash's loud 400–550 Hz
/// partials leaked 12 dB into the band under them), and a brick wall on each point's own window no
/// finer than the window: through the strike, 2 ms of it, the bins were 2 kHz wide and the strike's
/// loud middle read as the lowest bands' level, 10–35 dB over the recording's on the crash, stack,
/// ride and bell, heard as a cymbal too low and too dark (the owner, 2026-10-11).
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
    let (k0, k1) = (
        ((lo / bin).ceil() as usize).clamp(1, n / 2),
        ((hi / bin).ceil() as usize).clamp(1, n / 2),
    );
    // The band and its mirror, conjugated, so the forward transform inverts it.
    let mut re = vec![0.0; n];
    let mut im = vec![0.0; n];
    for k in k0..k1 {
        re[k] = re0[k];
        im[k] = -im0[k];
        re[n - k] = re0[n - k];
        im[n - k] = -im0[n - k];
    }
    fft(&mut re, &mut im);
    re.truncate(len);
    re.iter_mut().for_each(|v| *v /= n as f64);
    re
}

/// The mean power of `y` over `width` seconds from `start`, Hann-weighted.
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

/// An in-place radix-2 FFT of `re + i·im`, whose length is a power of two.
fn fft(re: &mut [f64], im: &mut [f64]) {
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
/// `TABLED_HZ` of each, and their mirrors.
fn notch_lines(spectrum: &mut (Vec<f64>, Vec<f64>), rate: f64, tabled: &[f64]) {
    let n = spectrum.0.len();
    let bin = rate / n as f64;
    for &hz in tabled {
        let k0 = ((hz - TABLED_HZ) / bin).floor().max(1.0) as usize;
        let k1 = (((hz + TABLED_HZ) / bin).ceil() as usize).min(n / 2);
        for k in k0..=k1 {
            for j in [k, n - k] {
                spectrum.0[j] = 0.0;
                spectrum.1[j] = 0.0;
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
        METAL_KNOT_S.map(|t| {
            let width = knot_width(lo, hi, t);
            let power = mean_power(&alone, rate, (t - width / 2.0).max(0.0), width);
            10.0 * power.max(1e-20).log10()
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
/// and its own tone (`read_tone`), the take whole, the tables' lines left out.
fn softer_reading(
    m: &Metal,
    hard_whole: &[[f64; METAL_KNOTS]; METAL_BANDS],
    hard: &[f64],
    soft: &[f64],
    rate: f64,
    tables: &[Vec<f64>],
) -> MetalSofter {
    let tabled = tables.concat();
    let soft_whole = curves_of(soft, rate, m, &tabled);
    let level = 10.0 * (early_power(&soft_whole) / early_power(hard_whole).max(1e-30)).log10();
    let read = softer_tables(hard, soft, rate, tables, level);
    let tone = read_tone(soft, rate, m, &tabled);
    let strike = soft[..((0.0003 * rate) as usize).clamp(1, soft.len())]
        .iter()
        .copied()
        .fold(0.0f64, |a, v| if v.abs() > a.abs() { v } else { a });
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

/// The ring read from one take: `rest` the take from its strike less the tables' lines, `ring` the
/// take from its strike, `held` those lines; its tone (`read_tone`) from `rest`.
pub(super) fn read_metal(rest: &[f64], ring: &[f64], rate: f64, held: &[Held]) -> Metal {
    let mut m = Metal {
        level: 1.0,
        hi_hz: TOP_HZ.min(0.45 * rate),
        ..Metal::default()
    };
    let take = ring;
    let ring = rest;
    // The stick's tick: the largest sample of the first 0.3 ms, signed.
    m.strike = ring[..((0.0003 * rate) as usize).clamp(1, ring.len())]
        .iter()
        .copied()
        .fold(0.0f64, |a, v| if v.abs() > a.abs() { v } else { a });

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
    let mut curves = [[0.0; METAL_KNOTS]; METAL_BANDS];
    for (b, curve) in curves.iter_mut().enumerate() {
        let (lo, hi) = m.edges(b);
        let alone = band_alone(&spectrum, ring.len(), rate, lo, hi);
        let alone_whole = band_alone(&whole, take.len(), rate, lo, hi);
        let in_band: Vec<&Held> = held.iter().filter(|h| h.hz >= lo && h.hz < hi).collect();
        for (k, &t) in METAL_KNOT_S.iter().enumerate() {
            let width = knot_width(lo, hi, t);
            let from = (t - width / 2.0).max(0.0);
            // The rest holds no more than the take: the lines taken away leave their onsets' skirts
            // in the bands under them, and the stack's 50–117 Hz read 4–22 dB over its take's.
            let power = if t <= WAVE_UNTIL_S {
                mean_power(&alone, rate, from, width).min(mean_power(
                    &alone_whole,
                    rate,
                    from,
                    width,
                ))
            } else {
                let whole = mean_power(&alone_whole, rate, from, width);
                let lines: f64 = in_band.iter().map(|h| 0.5 * h.at(t).powi(2)).sum();
                (whole - lines).max(HELD_LEAVES * whole)
            };
            curve[k] = 10.0 * power.max(1e-20).log10();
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
/// band's curve at it, each table's level and T60s' factor, each band's tone and its exact lines.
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
    for (i, (hz, db)) in m.exact_hz.iter().zip(&m.exact_db).enumerate() {
        o.push_str(&format!("exact\t{i}\t{hz}\t{db}\n"));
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
        for (k, (hz, db)) in tone.exact_hz.iter().zip(&tone.exact_db).enumerate() {
            if *hz > 0.0 {
                o.push_str(&format!("softer_exact\t{i}\t{k}\t{hz}\t{db}\n"));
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
            }
            _ => {}
        }
    }
    // Read once a build, held for the process: the voice takes a tone by reference.
    for (s, tone) in m.softer.iter_mut().zip(tones) {
        s.tone = tone.map(|t| &*Box::leak(Box::new(t)));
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
    let Lines { laws, .. } = match LINES.get() {
        Some(path) => read_lines_file(path)?,
        None => {
            let lines = read_lines(&c, &take.takes[0], Lead::Strongest)?;
            write_lines_file(&out.join(drum).join("lines.tsv"), &lines)?;
            lines
        }
    };
    let tone = |l: &LineLaw| l.t60 >= LONG_T60_S && l.hz < TONE_BELOW_HZ;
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
    let mut groups: Vec<Group> = if long.is_empty() {
        Vec::new()
    } else {
        group_by_life(&long, TABLES.min(long.len()))
            .iter()
            .map(|members| {
                let lines: Vec<LineLaw> = members.iter().map(|&i| long[i]).collect();
                group_of(&lines)
            })
            .collect()
    };
    // Each table's slow stage, read from its lines late in the take.
    let ring = &c.x[c.onset..];
    let tabled_held: Vec<Vec<Held>> = groups
        .iter()
        .map(|g| held_lines(ring, c.rate, &g.lines))
        .collect();
    let mut late_read = vec![false; groups.len()];
    for ((g, held), read) in groups.iter_mut().zip(&tabled_held).zip(&mut late_read) {
        let late: Vec<Vec<(f64, f64)>> = held.iter().map(|h| h.late.clone()).collect();
        if let Some((tail, tail_s)) = late_tail(g, &late) {
            (g.tail, g.tail_s) = (tail, tail_s);
            *read = true;
        }
    }
    for (n, g) in groups.iter().enumerate() {
        println!(
            "  table {} holds {} Hz; T60 {:.3} s, {:.3} of it {:.2} s",
            n + 1,
            g.lines
                .iter()
                .map(|l| format!("{:.0}", l.hz))
                .collect::<Vec<_>>()
                .join(" "),
            g.t60,
            g.tail,
            g.tail_s
        );
    }
    clock("the tone's lines read");
    // The rest of the ring: the take less the lines the tables play.
    let tabled: Vec<LineLaw> = groups
        .iter()
        .flat_map(|g| g.lines.iter().copied())
        .collect();
    let n = c.x.len() - c.onset;
    let held = lines_sound(&tabled, None, c.rate, n);
    let rest: Vec<f64> = (0..n).map(|i| c.x[c.onset + i] - held[i]).collect();
    println!("{drum}: the rest of the ring read");
    let held: Vec<Held> = tabled_held.into_iter().flatten().collect();
    let mut m = read_metal(&rest, ring, c.rate, &held);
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
        m.softer[i] = softer_reading(&m, &hard_whole, ring, &ct.x[ct.onset..], ct.rate, &table_hz);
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
    METAL
        .set(m)
        .map_err(|_| "the metal was read already".to_string())?;
    clock("the ring read");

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
        put_table(&mut x, n + 1, g, None, 1.0, true);
    }
    let hard = Layers {
        voice: problem,
        targets: &targets[hard_at..=hard_at],
    };
    let (loss, counts) = judge(&hard, &x);
    println!(
        "== the ring as read: {} established, loss {loss:.2}",
        counts_line(&counts)
    );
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
    let (loss, counts) = judge(problem, &x);
    println!(
        "== {drum} built: {} established, loss {loss:.2}",
        counts_line(&counts)
    );
    let dir = out.join(drum);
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
