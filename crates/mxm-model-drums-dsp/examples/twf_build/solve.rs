//! The twf-resolver (the owner's name for it, 2026-10-23), the fit's `solve`: a patch's levels fitted
//! to its takes on its parts, the build's last step (`build --solve yes`) or alone (`solve --from
//! DIR`). The owner heard it on Big Rusty's drums ("It has improved
//! immensely", 2026-10-22) as `tools/drum_cells.py solve`, and asked for it here, where it costs a
//! drum seconds rather than minutes ("We are using a lot of CPU hours on this").
//!
//! The voice is the sum of its parts (`stems::render_layer`): each metal band its table under its
//! curve, each table line a sine under its table's envelope, the tick, the rest. A level is a part's
//! gain, a band's curve point the ratio of its new envelope to its old (`envelope_db`, the synth's
//! law exactly), so the whole for any set of levels is a weighted sum. Each layer is read on a grid
//! of cells, third-octave bands over windows doubling from the strike, against its take, and the
//! levels are fitted together by a bounded quasi-Newton method (`fit`) with the lessons of the hand
//! (`docs/hand-tuning-a-drum.md`) as its rules:
//! - a cell counts where the model stands outside its two takes, beyond `CELL_TOL_DB` and what it
//!   owes to where a line sits by its band's edge (`pitch_slack`): bleed only adds, so the quieter
//!   take bounds the drum from below; one quieter than its band's loudest by `CELL_SPAN_DB` only
//!   where the model stands over it;
//! - the onset's first `ONSET_S` are the strike's, left to the build and the hand; the strike's cells
//!   after them (to `ATTACK_S`) weigh `ATTACK_WEIGHT`: the attack wins;
//! - an exact line's trim never stands over `TRIM_CAP_DB`: lines raised to fill "lacks" were the
//!   bells, dings and gongs; no lever rises more than `RAISE_CAP_DB`, a band's point more than
//!   `POINT_RAISE_DB`; a softer reading's table line never over its table's strongest there;
//! - a line may not stand over the take where it sounds by more than `LINE_TOL_DB` beyond the takes';
//! - from its 0.5 s point on, a band's curve never rises (`RISE_FROM_S`): a struck ring only falls;
//! - the model is compared with the drum's part of the take, its hiss taken out (`hiss`, read from
//!   the take's end backwards, or the drum's `recording_noise` where the drum sounds, if more), and
//!   where the take holds next to nothing but its hiss, stands `HISS_UNDER_DB` under it: the
//!   recording's floor is no target;
//! - the model is compared at one level, read at the solve's start and held: the median over the
//!   take's loudest cells of take less model (`MATCH_SPAN_DB`), so no one part sets it. Let move,
//!   the match made the loudest part a volume knob, and a pitched drum's body, its pitch, was cut to
//!   lift everything else (the 18-inch tom mallet's 61 Hz, 20 dB, for its highs; the owner,
//!   2026-10-22: "some of the drums with more pitch are off");
//! - every change costs a little (`CHANGE_COST`), and the fit is done again with each change under
//!   `KEEP_DB` held at none: few edits, each worth hearing.
//!
//! Lines of a band closer than its ring can part are one part with one trim (`line_groups`): fitted
//! apart they took huge opposite amplitudes, which a trim on one set free (the snare edge's soft hit
//! was predicted 130 dB louder late than it rendered, 2026-10-22). The edits are written beside the
//! patch in `drum_hand.py`'s words (`edits.txt`), so every change is named and a hand continues
//! from them.

use super::metal::{fft, write_metal};
use super::stems::{Rendered, reading_tone, render_layer, spec_of};
use super::*;
use mxm_model_drums_dsp::synth_kick::{
    METAL_BANDS, METAL_EXACT, METAL_EXACT_GONE_DB, METAL_KNOT_S, METAL_KNOTS, Metal, MetalTone,
    OVERTONES, TICK_CUT_HZ, metal_period_s,
};
use std::f64::consts::PI;

/// The grid: third-octave bands from `BAND_FROM_HZ`, each read over windows doubling from the strike
/// (`CELL_EDGES_S`), its early ones merged until each holds `CELL_CYCLES` over its width; each
/// window read in `SUB` parts, so a gain that moves within it is weighed where it acts.
const BAND_FROM_HZ: f64 = 25.0;
const BAND_COUNT: usize = 30;
const CELL_EDGES_S: [f64; 14] = [
    0.0, 0.002, 0.005, 0.01, 0.02, 0.04, 0.08, 0.16, 0.32, 0.64, 1.28, 2.56, 5.12, 10.24,
];
const CELL_CYCLES: f64 = 2.0;
const SUB: usize = 4;
/// The loudness match's windows: the gate's body, 5 ms over the first second.
const BODY_S: f64 = 0.005;
/// A part reaches a band this far past its own edges, a fraction of an octave (the filters' skirts).
const SKIRT_OCTAVES: f64 = 0.35;
/// Every part reaches every band over its first `SPREAD_S`: a band or a line rising to its level in
/// 2 ms spreads its strike far past its pitch, and counted only where it rings, the 18-inch tom
/// mallet's strike read 6-13 dB weak at 22-224 Hz (2026-10-22).
const SPREAD_S: f64 = 0.2;
/// A cell's or a line's miss past this, dB, counts in proportion rather than in square: a cell no
/// level can reach (a band gone silent where its take still sounds) outweighed every other (the snare
/// edge, 2026-10-22).
const ROBUST_DB: f64 = 20.0;

const PART_CYCLES: f64 = 2.0;
const RING_SPAN_DB: f64 = 30.0;
const PART_RCOND: f64 = 1e-3;

/// A cell is right anywhere between its two takes, and this far beyond them (with `pitch_slack`). Read
/// as their difference either way around the first take, capped at 12 dB, a cell where one take
/// carried another drum's bleed held the model to it: the 18-inch tom mallet's first hard take holds
/// 22-56 Hz at -77 to -86 dBFS from 0.6 to 1.6 s, its second falls to -100 to -115, and the solve
/// raised the low band's 1.5 s point toward the rumble, rang the fundamental on 18-23 dB over both
/// takes, and cut the 60.5 Hz line 17 dB for it, the body 5-7 dB short at 160-640 ms (the owner,
/// 2026-10-23: "rtom18mallet.hard.noise is clearly most off"; `drum_screen.py`: 34 % off). Where the
/// quieter take is down to its hiss, the cell counts one way: the second hard take's 22-45 Hz from
/// 0.6 s is its noise, and held over it the low band could not come down after 0.5 s, where its
/// curve stays within 5 dB to 1.5 s and the 60.5 Hz line on it rang 17-23 dB over the takes.
const CELL_TOL_DB: f64 = 1.5;
/// A band moved this far either way, a semitone, for `pitch_slack`.
const PITCH_SLACK: f64 = 1.059_463_094_359_295_3;
/// The onset's first `ONSET_S` are the strike's: a cell ending by then reads where the take's attack
/// falls against the model's and the strike's shape (a table's phase and attack, the tick), which the
/// build and the hand set, not a level. Counted, the 18-inch tom mallet's body table, starting near a
/// cosine's peak, stood 30-44 dB over its take at 4-18 kHz in the first 2 ms, and the solve cut the
/// body 19 dB for it; the approved patch keeps that click 20-32 dB over. Left out to 2 ms only, the
/// 15-inch tom rim click's 2-5 ms raised its attack and sank its ring 5 dB (2026-10-22).
const ONSET_S: f64 = 0.005;
/// The level the model is compared at, held from the solve's start: the median over the take's
/// loudest cells (within `MATCH_SPAN_DB` of its loudest, after `ONSET_S`) of the take's level less
/// the model's. Taken from the body's loudness instead, it was one part's: the 18-inch tom mallet's
/// middle reading held its body table's 285 Hz line 33 dB over the fundamental, the body's loudness
/// was that line's, and compared 34 dB down, the line read right and all else 30 dB short. The solve
/// raised 62 band points to their cap and cut the line 8 dB, a "Du" and little else (the owner,
/// 2026-10-22: "rtom18mallet.middle.falls fell to shit ... More of a bongo drum").
const MATCH_SPAN_DB: f64 = 20.0;
const CELL_SPAN_DB: f64 = 40.0;
const ATTACK_S: f64 = 0.08;
const ATTACK_WEIGHT: f64 = 2.0;
const TRIM_CAP_DB: f64 = 6.0;
const RAISE_CAP_DB: f64 = 12.0;
const POINT_RAISE_DB: f64 = 15.0;
/// How far a lever may lower its part: the closed hi-hat brush's soft reading held a table line at
/// 1280 Hz 73 dB over its take from 0.1 s, which 40 dB left ringing (the owner, 2026-10-22: "still
/// has a slight high pitched ringing").
const LOWER_DB: f64 = 80.0;
const TICK_RAISE_DB: f64 = 6.0;
/// The tick, a spike 0.07 ms wide, sounds within `ONSET_S`, which the cells leave out, and is judged
/// there alone (`TickCheck`): the strike in its first `ONSET_S`, octave by octave from `TICK_CUT_HZ`,
/// the tick at its lever's level and every other part as built, against the take's within the two
/// takes' difference and `CELL_TOL_DB`, each dB beyond weighing `ATTACK_WEIGHT` cells'. Read over
/// the whole band at once, the 18-inch tom's hard strike stood 4 dB over its take, its mids short
/// hiding the click's 22-35 dB. Judged by the cells after it,
/// where only its filters' ringing reaches, the 18-inch tom mallet's hard tick rose to its cap, its
/// strike 22 dB over the take at 2.5-5 kHz and 35 at 5-10 kHz in the first 5 ms, where the hand had
/// cut it 11 dB to 2 and 14 over (the owner, 2026-10-23: "rtom18mallet.hard.noise is clearly most
/// off"; `drum_screen.py`: too loud at 1.3-13 kHz over its first 100 ms). Only the tick's lever
/// answers it: counted for every part, the body table's own onset click cut the body (`ONSET_S`).
/// How far a line may stand over the take where it sounds, beyond the takes' own difference: let
/// stand 6 dB over, the closed hi-hat brush's soft hit kept a 1673 Hz line 9 dB over its take, 21
/// over its band, through its strike (the owner, 2026-10-22: "a sound of hitting a cymbals cup in
/// the attack").
const LINE_TOL_DB: f64 = 3.0;
const LINE_SPAN_DB: f64 = 40.0;
const LINE_WINDOWS: [(f64, f64); 3] = [(0.0, 0.06), (0.01, 0.25), (0.1, 1.1)];
const LINE_SUBS: usize = 8;
/// A line is read where it sounds in each window, not at its written pitch: within `SOUNDS_DB` of
/// its own peak, searched `SOUNDS_SEARCH` beyond its reach. A tom's table glides down to its pitch
/// and a softer reading is tuned off the hardest's, so read at the written pitch a body line met the
/// take's skirt and was cut.
const SOUNDS_DB: f64 = 10.0;
const SOUNDS_SEARCH: f64 = 1.41;
const LINE_WEIGHT: f64 = 1.0;
const KEEP_DB: f64 = 1.0;
const CHANGE_COST: f64 = 2.0;
/// A band's tail past its last point falls at least this fast (the synth's `METAL_TAIL_DB_S`).
const TAIL_DB_S: f64 = 6.0;
/// From its point at `RISE_FROM_S` on, a band's curve never rises (each rise weighs `RISE_WEIGHT`
/// times a cell's miss): a struck ring only falls. A cell's mean cannot see a curve's shape inside
/// it, and lowered at 0.5 s and kept at 1.5 s, the 18-inch tom mallet's soft hit swelled 6 dB at
/// 1.5-2.3 kHz as solved and 13-15 dB at 0.6-1.5 kHz in the approved patch, a noise rising to its
/// end (the owner, 2026-10-22: "it has a weird rising noise in the end"; of the approved one: "now i
/// can actually hear tha rtom18mallet.soft.appr has it too"). A point under `SILENT_DB` is silent.
const RISE_FROM_S: f64 = 0.5;
const RISE_WEIGHT: f64 = 4.0;
const SILENT_DB: f64 = -150.0;

/// The recording's hiss, read from the take's end backwards (the owner, 2026-10-22: "do a fft
/// analysis of the noise from the end of the samples (reverse) and find out what is that hiss"): each
/// band's last `HISS_S`, short of the file's last `HISS_GUARD_S`, in `HISS_FRAME_S` frames, its level
/// and how fast it still falls. Holding still, it is the recording's; still falling, beyond
/// `HISS_SURE` times what its frames' own noise could make of a still band, it is the drum's, and
/// the recording's lies under it by what it would fall in `HISS_AHEAD_S` more. It is taken out of
/// the take's cells (`hiss`). Stretched over 2 s, a band's fall read 6 dB under
/// the export's dither at the 18-inch tom mallet's 6 kHz, which the ride's 17 s takes hold still.
const HISS_S: f64 = 0.5;
const HISS_FRAME_S: f64 = 0.1;
const HISS_GUARD_S: f64 = 0.01;
const HISS_SURE: f64 = 2.0;
const HISS_AHEAD_S: f64 = 0.5;
/// Where the take holds its hiss and next to nothing else, the model stands this far under the hiss
/// (`drum_gate.FLOOR_UNDER_DB`; the owner, 2026-10-13: "this sounds like you have recreated som
/// recording hiss on the model"). Read with the hiss only added, a model at the hiss's own level
/// missed by 3 dB, within its tolerance: the sizzle crash brush's soft highs held flat at the dither
/// to 4 s (the owner, 2026-10-22: "sound like the moise has seepd into the model"; "It is a recurent
/// problem with the soft notes"). Under the hiss the drum keeps falling as it fell just before it
/// sank there: held under a level line, the model stood level a few dB under it, a
/// noise all the same, where the approved soft tails fall on (the sizzle crash brush's 8 kHz 7 dB a
/// second); a fixed rate would not do, a quarter of the approved patches' late segments falling
/// slower than 6 dB a second, the rides', crashes' and open hi-hat's.
const HISS_UNDER_DB: f64 = 10.0;
/// A cell within this of its hiss holds next to nothing else. The hiss read at a file's end stands
/// within a dB or two of the take's earlier floor, and taken out of a cell that close it leaves a
/// "drum" of that error: the sizzle crash brush's soft 8 kHz, 1.6 dB over its hiss from 1.3 s, read
/// as a drum 5 dB under the hiss, and the model was set there.
const HISS_CLEAR_DB: f64 = 3.0;
/// The drum's fall under the hiss is carried on no deeper than this under the hiss: a band that
/// sank fast reached -206 to -285 dB by 5 s, a target no level reaches.
const HISS_DEEP_DB: f64 = 40.0;
/// The drum's fall under the hiss is carried on no faster than this, dB a second: a strike falls
/// faster than the ring after it, and the closed hi-hat brush's soft highs, falling 125 dB a second
/// as they sank into the hiss, were carried 40 dB under it within tenths of a second, where its
/// approved patch holds them 15-20 dB under it, falling about 10 dB a second (the owner,
/// 2026-10-22: "the decay is a bit too fast").
const HISS_FALL_DB_S: f64 = 20.0;
/// The recording's noise while the drum sounds, read where a band first holds still after the
/// strike: the takes fade out over their last two fifths or so, and their ends hold only the
/// dither, the noise faded under it (the owner, 2026-10-23: "Your low solves are still suffering
/// from recording noise"). The 18-inch tom mallet's soft 300 Hz-1.1 kHz read -135 to -141 dBFS at
/// its end and holds still at -110 to -113 from 0.4 s; the model copied that plateau as drum, flat
/// for a second. A stretch of `NOISE_FLAT_S` from `NOISE_FROM_S` holds still when its slope is
/// within `HISS_SURE` times what its frames' own noise could make of a still band, and never over
/// `NOISE_FLAT_DB_S`.
const NOISE_FROM_S: f64 = 0.1;
const NOISE_FLAT_S: f64 = 0.6;
const NOISE_FLAT_DB_S: f64 = 3.0;
/// A still stretch is the recording's noise only under this, dBFS a band (the 16-bit takes' own
/// scale): their noise stands at -96 to -118 dBFS in every third octave where it shows (the 18-inch
/// tom mallet, the sizzle crash brush, the snare edge, the 15-inch tom rim click), where the slow
/// rings that also hold still stand over it (the sizzle ride's -45 to -88, the crash's hard -52 to
/// -78). A drum's noise is the quietest of its strengths' (one chain recorded them all), so a hard
/// hit's kit ringing on at -94 to -102 is not taken for it.
const NOISE_CEILING_DB: f64 = -95.0;

/// How many threads the grid's bands are read on: few, the machine stays usable (the owner,
/// 2026-10-11: "stop running so much in parallel").
const THREADS: usize = 4;

// --- Signals ---------------------------------------------------------------------------------

/// The first sample within 40 dB of the peak (the gate's onset).
fn onset(x: &[f64]) -> usize {
    let peak = x.iter().fold(0.0f64, |p, v| p.max(v.abs()));
    x.iter().position(|v| v.abs() >= 0.01 * peak).unwrap_or(0)
}

/// The gate's body loudness: the mean power of the 5 ms windows of the first second within 20 dB
/// of the loudest, as an RMS.
fn body(x: &[f64], rate: f64) -> f64 {
    let w = (rate / 200.0) as usize;
    let n = x.len().min(rate as usize);
    let p: Vec<f64> = (0..n.saturating_sub(w))
        .step_by(w.max(1))
        .map(|i| x[i..i + w].iter().map(|v| v * v).sum::<f64>() / w as f64)
        .collect();
    let top = p.iter().copied().fold(0.0f64, f64::max);
    let kept: Vec<f64> = p.into_iter().filter(|&v| v >= 0.01 * top).collect();
    (kept.iter().sum::<f64>() / kept.len().max(1) as f64).sqrt()
}

/// A fourth-order Butterworth band-pass as four second-order sections `(b, a)`, the analog
/// prototype moved to the band and through the bilinear transform (`scipy.signal.butter(4, [lo,
/// hi], "band")`): each section's zeros at 0 and Nyquist, its poles a conjugate pair.
fn band_pass(lo: f64, hi: f64, rate: f64) -> Vec<([f64; 3], [f64; 3])> {
    let fs2 = 2.0 * rate;
    let (wl, wh) = (
        fs2 * (PI * lo / rate).tan(),
        fs2 * (PI * hi.min(0.45 * rate) / rate).tan(),
    );
    let (bw, w0sq) = (wh - wl, wl * wh);
    let n = 4;
    let mut poles: Vec<(f64, f64)> = Vec::new();
    for k in 0..n {
        let theta = PI * (2 * k + n + 1) as f64 / (2 * n) as f64;
        let a = (0.5 * bw * theta.cos(), 0.5 * bw * theta.sin());
        // sqrt(a^2 - w0^2), complex.
        let (re, im) = (a.0 * a.0 - a.1 * a.1 - w0sq, 2.0 * a.0 * a.1);
        let r = (re * re + im * im).sqrt().sqrt();
        let ph = 0.5 * im.atan2(re);
        let d = (r * ph.cos(), r * ph.sin());
        poles.push((a.0 + d.0, a.1 + d.1));
        poles.push((a.0 - d.0, a.1 - d.1));
    }
    // The bilinear transform of each pole, and the gain: bw^n fs2^n / prod(fs2 - p).
    let (mut gr, mut gi) = (1.0, 0.0);
    let digital: Vec<(f64, f64)> = poles
        .iter()
        .map(|&(pr, pi)| {
            let (nr, ni) = (fs2 + pr, pi);
            let (dr, di) = (fs2 - pr, -pi);
            let (r, i) = (gr * dr - gi * di, gr * di + gi * dr);
            (gr, gi) = (r, i);
            let den = dr * dr + di * di;
            ((nr * dr + ni * di) / den, (ni * dr - nr * di) / den)
        })
        .collect();
    let gain = (bw * fs2).powi(n) * gr / (gr * gr + gi * gi);
    let mut sections: Vec<([f64; 3], [f64; 3])> = digital
        .iter()
        .filter(|p| p.1 > 0.0)
        .map(|&(pr, pi)| ([1.0, 0.0, -1.0], [1.0, -2.0 * pr, pr * pr + pi * pi]))
        .collect();
    if let Some(first) = sections.first_mut() {
        first.0 = first.0.map(|v| v * gain);
    }
    sections
}

/// `x` through `sos` forward and back, padded at each end by its odd extension and started where a
/// step would leave each section (`scipy.signal.sosfiltfilt`).
fn filtfilt(sos: &[([f64; 3], [f64; 3])], x: &[f64]) -> Vec<f64> {
    let n = x.len();
    if n < 2 {
        return x.to_vec();
    }
    let pad = (3 * (2 * sos.len() + 1)).min(n - 1);
    let mut ext = Vec::with_capacity(n + 2 * pad);
    for i in (1..=pad).rev() {
        ext.push(2.0 * x[0] - x[i]);
    }
    ext.extend_from_slice(x);
    for i in 1..=pad {
        ext.push(2.0 * x[n - 1] - x[n - 1 - i]);
    }
    let zi: Vec<[f64; 2]> = {
        let mut scale = 1.0;
        sos.iter()
            .map(|(b, a)| {
                let dc = (b[0] + b[1] + b[2]) / (1.0 + a[1] + a[2]);
                let z1 = b[2] - a[2] * dc;
                let z0 = b[1] - a[1] * dc + z1;
                let out = [z0 * scale, z1 * scale];
                scale *= dc;
                out
            })
            .collect()
    };
    let pass = |y: &mut [f64]| {
        let first = y[0];
        for ((b, a), z) in sos.iter().zip(&zi) {
            let (mut z0, mut z1) = (z[0] * first, z[1] * first);
            for v in y.iter_mut() {
                let xin = *v;
                let out = b[0] * xin + z0;
                z0 = b[1] * xin - a[1] * out + z1;
                z1 = b[2] * xin - a[2] * out;
                *v = out;
            }
        }
    };
    pass(&mut ext);
    ext.reverse();
    pass(&mut ext);
    ext.reverse();
    ext[pad..pad + n].to_vec()
}

/// The third-octave bands under 0.45 of the rate, (lo, hi) Hz.
fn grid_bands(rate: f64) -> Vec<(f64, f64)> {
    (0..BAND_COUNT)
        .map(|k| BAND_FROM_HZ * 2f64.powf(k as f64 / 3.0))
        .map(|c| (c * 2f64.powf(-1.0 / 6.0), c * 2f64.powf(1.0 / 6.0)))
        .filter(|&(_, hi)| hi < 0.45 * rate)
        .collect()
}

/// A band's windows to `end`, (t0, t1) s.
fn windows(lo: f64, hi: f64, end: f64) -> Vec<(f64, f64)> {
    let least = CELL_CYCLES / (hi - lo);
    let mut edges: Vec<f64> = CELL_EDGES_S.iter().copied().filter(|&t| t < end).collect();
    edges.push(end);
    let mut out = Vec::new();
    let mut start = edges[0];
    for (i, &t) in edges.iter().enumerate().skip(1) {
        if t - start >= least || i == edges.len() - 1 {
            out.push((start, t));
            start = t;
        }
    }
    out
}

/// The sample span of `(t0, t1)` s, at least one sample.
fn span(t0: f64, t1: f64, rate: f64, n: usize) -> (usize, usize) {
    let a = ((t0 * rate) as usize).min(n.saturating_sub(1));
    let b = ((t1 * rate) as usize).max(a + 1).min(n);
    (a, b.max(a + 1).min(n.max(a + 1)))
}

/// Each band's mean power over its windows (`windows`), `x` band-passed whole.
fn cell_powers(x: &[f64], rate: f64, end: f64, bands: &[(f64, f64)]) -> Vec<Vec<f64>> {
    let n = ((end * rate) as usize + 1).min(x.len());
    bands
        .iter()
        .map(|&(lo, hi)| {
            let y = filtfilt(&band_pass(lo, hi, rate), &x[..n]);
            windows(lo, hi, end)
                .iter()
                .map(|&(a, b)| {
                    let (i, j) = span(a, b, rate, y.len());
                    y[i..j].iter().map(|v| v * v).sum::<f64>() / (j - i) as f64
                })
                .collect()
        })
        .collect()
}

/// How far each of a band's cells in `x` moves with the band moved `PITCH_SLACK` up or down, dB: what
/// a cell's level owes to where a line sits by its edge. The solve sets levels, not pitches, and a
/// line a semitone off the take's splits between two cells otherwise: the 18-inch tom mallet's body
/// glides to 58 Hz where the take's rings at 61-63, its 45-56 Hz cell read 5 dB over, and the solve
/// cut the body 20 dB for it, its pitch gone (the owner, 2026-10-22: "some of the drums with more
/// pitch are off"). Cut the same in the approved patch, that cell was 8 dB over.
fn pitch_slack(x: &[f64], rate: f64, end: f64, (lo, hi): (f64, f64), level: &[f64]) -> Vec<f64> {
    let n = ((end * rate) as usize + 1).min(x.len());
    let wins = windows(lo, hi, end);
    let moved = |f: f64| -> Vec<f64> {
        let y = filtfilt(&band_pass(lo * f, (hi * f).min(0.45 * rate), rate), &x[..n]);
        wins.iter()
            .map(|&(a, b)| {
                let (i, j) = span(a, b, rate, y.len());
                10.0 * (y[i..j].iter().map(|v| v * v).sum::<f64>() / (j - i) as f64 + 1e-30).log10()
            })
            .collect()
    };
    let (up, down) = (moved(PITCH_SLACK), moved(1.0 / PITCH_SLACK));
    level
        .iter()
        .zip(up.iter().zip(&down))
        .map(|(m, (u, d))| (u - m).abs().max((d - m).abs()))
        .collect()
}

/// A Hann window's power spectrum of `x` over `t0`-`t1` s, padded to a power of two `min_n` or
/// longer: (bin width Hz, powers, the window's sum of squares, its length padded).
fn hann_power(x: &[f64], rate: f64, t0: f64, t1: f64, min_n: usize) -> (f64, Vec<f64>, f64, usize) {
    let (a, b) = span(t0, t1, rate, x.len());
    let len = b - a;
    let n = min_n.max(len.next_power_of_two());
    let mut re = vec![0.0; n];
    let mut im = vec![0.0; n];
    let mut w2 = 0.0;
    for i in 0..len {
        let w = 0.5 - 0.5 * (2.0 * PI * i as f64 / (len.max(2) - 1) as f64).cos();
        re[i] = x[a + i] * w;
        w2 += w * w;
    }
    fft(&mut re, &mut im);
    let p = (0..n / 2 + 1)
        .map(|k| re[k] * re[k] + im[k] * im[k])
        .collect();
    (rate / n as f64, p, w2, n)
}

/// A window of a sound read once for its lines (`hann_power`, padded to 2^16 or more).
struct Spectrum {
    bin: f64,
    power: Vec<f64>,
    w2: f64,
    n: usize,
}

impl Spectrum {
    fn of(x: &[f64], rate: f64, t0: f64, t1: f64) -> Self {
        let (bin, power, w2, n) = hann_power(x, rate, t0, t1, 1 << 16);
        Self { bin, power, w2, n }
    }

    /// Where a line sounds between `lo` and `hi` Hz: its peak, and how far either side it stays within
    /// `SOUNDS_DB` of it, Hz.
    fn sounds(&self, lo: f64, hi: f64) -> (f64, f64) {
        let p = &self.power;
        let k0 = ((lo / self.bin) as usize).min(p.len() - 1);
        let k1 = ((hi / self.bin).ceil() as usize).clamp(k0 + 1, p.len());
        let top = (k0..k1)
            .max_by(|&a, &b| p[a].total_cmp(&p[b]))
            .unwrap_or(k0);
        let floor = p[top] * 10f64.powf(-SOUNDS_DB / 10.0);
        let (mut l, mut h) = (top, top);
        while l > 0 && p[l - 1] >= floor {
            l -= 1;
        }
        while h + 1 < p.len() && p[h + 1] >= floor {
            h += 1;
        }
        (
            top as f64 * self.bin,
            (top - l).max(h - top) as f64 * self.bin,
        )
    }

    /// The mean power within `res` Hz of `hz` (`drum_cells.narrow_power`): a sine's own.
    fn narrow(&self, hz: f64, res: f64) -> f64 {
        let p = &self.power;
        let (k0, k1) = (
            ((hz - res) / self.bin).ceil().max(0.0) as usize,
            ((hz + res) / self.bin).floor() as usize,
        );
        2.0 * p[k0.min(p.len())..(k1 + 1).min(p.len())]
            .iter()
            .sum::<f64>()
            / (self.n as f64 * self.w2.max(1e-30))
    }
}

/// Each band's hiss in the take `o`, a power as the cells read it (`HISS_S`). Big Rusty's takes are
/// 16-bit, and their ends hold the export's shaped dither, 1.1 steps RMS, rising to the top: the
/// same in every file, 8-16 kHz at -95 dBFS, whether the strike peaks at -40 dBFS or at 0. Compared
/// without it, the solve raised the snare edge soft hit's late points to their cap in 13 places and
/// the 18-inch tom mallet's soft highs into a noise rising to the end (the owner, 2026-10-22: "it has
/// a weird rising noise in the end"; "the recording hiss is also cheating you").
fn hiss(o: &[f64], rate: f64, bands: &[(f64, f64)]) -> Vec<f64> {
    let frame = (HISS_FRAME_S * rate) as usize;
    let frames = (HISS_S / HISS_FRAME_S).round() as usize;
    let stop = o.len().saturating_sub((HISS_GUARD_S * rate) as usize);
    // A take too short to hold the stretch after its strike has none; each band is filtered from a
    // second before the stretch, settled by then.
    let from = stop.saturating_sub(frames * frame);
    if frame == 0 || (from as f64) < ATTACK_S * rate {
        return vec![0.0; bands.len()];
    }
    let lead = from.saturating_sub(rate as usize);
    bands
        .iter()
        .map(|&(lo, hi)| {
            let y = filtfilt(&band_pass(lo, hi, rate), &o[lead..stop]);
            let tail = &y[from - lead..];
            let db: Vec<f64> = tail
                .chunks_exact(frame)
                .map(|c| {
                    10.0 * (c.iter().map(|v| v * v).sum::<f64>() / frame as f64 + 1e-30).log10()
                })
                .collect();
            let k = db.len() as f64;
            let (tm, dm) = ((k - 1.0) / 2.0, db.iter().sum::<f64>() / k);
            // Seconds squared about the frames' middle.
            let spread = (0..db.len())
                .map(|i| ((i as f64 - tm) * HISS_FRAME_S).powi(2))
                .sum::<f64>()
                .max(1e-12);
            let slope = db
                .iter()
                .enumerate()
                .map(|(i, d)| (i as f64 - tm) * HISS_FRAME_S * (d - dm))
                .sum::<f64>()
                / spread;
            // A still noise's frame `w` Hz wide reads within 10/ln 10 / √(w T) dB of its mean.
            let noise = 10.0
                / std::f64::consts::LN_10
                / ((hi - lo) * HISS_FRAME_S).max(1.0).sqrt()
                / spread.sqrt();
            let fall = (-slope - HISS_SURE * noise).max(0.0);
            let mean = tail.iter().map(|v| v * v).sum::<f64>() / tail.len().max(1) as f64;
            mean * 10f64.powf(-fall * HISS_AHEAD_S / 10.0)
        })
        .collect()
}

/// Each band's recording noise in the take `o`, a power, where it first holds still after the
/// strike under `NOISE_CEILING_DB` (`NOISE_FROM_S`); none where it never does.
fn recording_noise(o: &[f64], rate: f64, bands: &[(f64, f64)]) -> Vec<Option<f64>> {
    let frame = (HISS_FRAME_S * rate) as usize;
    let span = (NOISE_FLAT_S / HISS_FRAME_S).round() as usize;
    let stop = o.len().saturating_sub((HISS_GUARD_S * rate) as usize);
    let first = (NOISE_FROM_S / HISS_FRAME_S).round() as usize;
    if frame == 0 || stop / frame < first + span {
        return vec![None; bands.len()];
    }
    let tm = (span as f64 - 1.0) / 2.0;
    let spread = (0..span)
        .map(|i| ((i as f64 - tm) * HISS_FRAME_S).powi(2))
        .sum::<f64>();
    bands
        .iter()
        .map(|&(lo, hi)| {
            let y = filtfilt(&band_pass(lo, hi, rate), &o[..stop]);
            let p: Vec<f64> = y
                .chunks_exact(frame)
                .map(|c| c.iter().map(|v| v * v).sum::<f64>() / frame as f64)
                .collect();
            let db: Vec<f64> = p.iter().map(|v| 10.0 * (v + 1e-30).log10()).collect();
            let allow = (HISS_SURE * 10.0
                / std::f64::consts::LN_10
                / ((hi - lo) * HISS_FRAME_S).max(1.0).sqrt()
                / spread.sqrt())
            .min(NOISE_FLAT_DB_S);
            (first..=db.len() - span).find_map(|k| {
                let d = &db[k..k + span];
                let dm = d.iter().sum::<f64>() / span as f64;
                let slope = d
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (i as f64 - tm) * HISS_FRAME_S * (v - dm))
                    .sum::<f64>()
                    / spread;
                let mean = p[k..k + span].iter().sum::<f64>() / span as f64;
                (slope.abs() <= allow && 10.0 * (mean + 1e-30).log10() <= NOISE_CEILING_DB)
                    .then_some(mean)
            })
        })
        .collect()
}

// --- A band's envelope ------------------------------------------------------------------------

/// A band's curve as one reading plays it: its points' times (s from the strike) and levels (dB).
#[derive(Clone)]
struct Curve {
    times: [f64; METAL_KNOTS],
    db: [f64; METAL_KNOTS],
}

impl Curve {
    fn of(m: &Metal, slot: usize, b: usize) -> Self {
        let stretch = m.bands[b].stretch.max(0.0);
        let db = if slot < 2 && m.softer[slot].velocity > 0.0 {
            m.softer[slot].curve_db[b]
        } else {
            m.bands[b].curve_db
        };
        Self {
            times: METAL_KNOT_S.map(|t| t * stretch),
            db,
        }
    }

    /// The level at `t`, dB, as weights on the points (`MetalBandRun::advance`: straight in dB
    /// between points, then the last two's slope, `TAIL_DB_S` at least) and a constant.
    fn weights(&self, t: f64) -> ([f64; METAL_KNOTS], f64) {
        let mut h = [0.0; METAL_KNOTS];
        let k_last = METAL_KNOTS - 1;
        if t <= self.times[0] {
            h[0] = 1.0;
            return (h, 0.0);
        }
        if t < self.times[k_last] {
            let k = self.times.iter().position(|&x| x > t).unwrap_or(k_last);
            let span = (self.times[k] - self.times[k - 1]).max(1e-9);
            let u = (t - self.times[k - 1]) / span;
            h[k - 1] = 1.0 - u;
            h[k] = u;
            return (h, 0.0);
        }
        let gap = (self.times[k_last] - self.times[k_last - 1]).max(1e-3);
        let past = t - self.times[k_last];
        if (self.db[k_last] - self.db[k_last - 1]) / gap <= -TAIL_DB_S {
            h[k_last] = 1.0 + past / gap;
            h[k_last - 1] = -past / gap;
            (h, 0.0)
        } else {
            h[k_last] = 1.0;
            (h, -TAIL_DB_S * past)
        }
    }

    fn db_at(&self, t: f64) -> f64 {
        let (h, c) = self.weights(t);
        h.iter().zip(&self.db).map(|(w, d)| w * d).sum::<f64>() + c
    }
}

// --- The parts ---------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Band(usize),
    Line(usize),
    Table(usize, usize),
    Tick,
    Rest,
}

/// One layer's parts, cut where the whole begins: each band less its exact lines, each group of
/// its lines (`line_groups`), each table line, the tick and the rest; and each line group's lines
/// (their indices and middle and half width, Hz).
struct Parts {
    rate: f64,
    n: usize,
    /// The cut's start from the strike, s.
    offset: f64,
    y: Vec<Vec<f64>>,
    kind: Vec<Kind>,
    groups: Vec<(Vec<usize>, f64, f64)>,
}

/// The lines of a band in groups no wider apart than its ring can part.
fn line_groups(lines: &[(usize, f64)], ring_s: f64) -> Vec<Vec<(usize, f64)>> {
    let apart = PART_CYCLES / ring_s.max(0.01);
    let mut sorted = lines.to_vec();
    sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut groups: Vec<Vec<(usize, f64)>> = Vec::new();
    for l in sorted {
        match groups.last_mut() {
            Some(g) if l.1 - g[g.len() - 1].1 < apart => g.push(l),
            _ => groups.push(vec![l]),
        }
    }
    groups
}

/// The pseudo-inverse solution of `ata c = atb` (`ata` square, row by row) by Jacobi's
/// eigenvalues, dropping those under `rcond²` of the largest (`numpy.linalg.lstsq`'s `rcond` on
/// singular values).
fn solve_normal(mut a: Vec<f64>, atb: &[f64], rcond: f64) -> Vec<f64> {
    let m = atb.len();
    let at = |i: usize, j: usize| i * m + j;
    let mut v = vec![0.0; m * m];
    for i in 0..m {
        v[at(i, i)] = 1.0;
    }
    for _ in 0..60 {
        let off: f64 = (0..m)
            .flat_map(|i| (i + 1..m).map(move |j| (i, j)))
            .map(|(i, j)| a[at(i, j)] * a[at(i, j)])
            .sum();
        let diag: f64 = (0..m).map(|i| a[at(i, i)] * a[at(i, i)]).sum();
        if off < 1e-22 * diag.max(1e-300) {
            break;
        }
        for p in 0..m {
            for q in p + 1..m {
                let apq = a[at(p, q)];
                if apq.abs() < 1e-300 {
                    continue;
                }
                let theta = (a[at(q, q)] - a[at(p, p)]) / (2.0 * apq);
                let t = if theta == 0.0 {
                    1.0
                } else {
                    theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt())
                };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..m {
                    let (akp, akq) = (a[at(k, p)], a[at(k, q)]);
                    a[at(k, p)] = c * akp - s * akq;
                    a[at(k, q)] = s * akp + c * akq;
                }
                for k in 0..m {
                    let (apk, aqk) = (a[at(p, k)], a[at(q, k)]);
                    a[at(p, k)] = c * apk - s * aqk;
                    a[at(q, k)] = s * apk + c * aqk;
                }
                for k in 0..m {
                    let (vkp, vkq) = (v[at(k, p)], v[at(k, q)]);
                    v[at(k, p)] = c * vkp - s * vkq;
                    v[at(k, q)] = s * vkp + c * vkq;
                }
            }
        }
    }
    let eig: Vec<f64> = (0..m).map(|i| a[at(i, i)]).collect();
    let top = eig.iter().copied().fold(0.0f64, f64::max);
    let mut out = vec![0.0; m];
    for (k, &e) in eig.iter().enumerate() {
        if e <= rcond * rcond * top || e <= 0.0 {
            continue;
        }
        let proj: f64 = (0..m).map(|i| v[at(i, k)] * atb[i]).sum::<f64>() / e;
        for (i, o) in out.iter_mut().enumerate() {
            *o += v[at(i, k)] * proj;
        }
    }
    out
}

impl Parts {
    fn new(r: &Rendered, m: &Metal, slot: usize, rate: f64, end: f64) -> Self {
        let whole: Vec<f64> = r.whole.iter().map(|&v| f64::from(v)).collect();
        let start = onset(&whole);
        let n = (whole.len() - start).min((end * rate) as usize);
        let offset = (start as f64 - r.lead as f64) / rate;
        let cut =
            |y: &[f32]| -> Vec<f64> { y[start..start + n].iter().map(|&v| f64::from(v)).collect() };
        let tone = reading_tone(m, slot);
        let mut out = Self {
            rate,
            n,
            offset,
            y: Vec::new(),
            kind: Vec::new(),
            groups: Vec::new(),
        };
        for (name, kind, stem) in &r.parts {
            match *kind {
                "band" => {
                    let b: usize = name[5..].parse().unwrap_or(0);
                    let curve = Curve::of(m, slot, b);
                    let (lo, hi) = m.edges(b);
                    let period = metal_period_s(b);
                    let lines: Vec<(usize, f64)> = (0..METAL_EXACT)
                        .filter(|&i| {
                            let hz = tone.exact_hz[i];
                            hz >= lo && hz < hi && tone.exact_trim_db[i] > METAL_EXACT_GONE_DB
                        })
                        .map(|i| {
                            let hz = tone.exact_hz[i];
                            (i, (hz * period).round().max(1.0) / period * m.rate)
                        })
                        .collect();
                    let mut y = cut(stem);
                    if lines.is_empty() {
                        out.y.push(y);
                        out.kind.push(Kind::Band(b));
                        continue;
                    }
                    // The band's envelope over the cut, and how long it rings.
                    let env: Vec<f64> = (0..n)
                        .map(|i| 10f64.powf(curve.db_at(offset + i as f64 / rate) / 20.0))
                        .collect();
                    let top = env.iter().copied().fold(0.0f64, f64::max);
                    let ring = env
                        .iter()
                        .filter(|&&e| e >= top * 10f64.powf(-RING_SPAN_DB / 20.0))
                        .count() as f64
                        / rate;
                    let used = env
                        .iter()
                        .rposition(|&e| e >= top * 1e-6)
                        .map_or(0, |i| i + 1);
                    let groups = line_groups(&lines, ring);
                    let freqs: Vec<f64> = groups.iter().flatten().map(|l| l.1).collect();
                    let cols = 2 * freqs.len();
                    let basis = |i: usize, c: usize| -> f64 {
                        let t = offset + i as f64 / rate;
                        let w = 2.0 * PI * freqs[c / 2] * t;
                        env[i]
                            * if c.is_multiple_of(2) {
                                w.cos()
                            } else {
                                w.sin()
                            }
                    };
                    let mut ata = vec![0.0; cols * cols];
                    let mut atb = vec![0.0; cols];
                    let mut row = vec![0.0; cols];
                    for (i, yi) in y.iter().enumerate().take(used) {
                        for (c, slot_) in row.iter_mut().enumerate() {
                            *slot_ = basis(i, c);
                        }
                        for (c, (rc, b)) in row.iter().zip(atb.iter_mut()).enumerate() {
                            *b += rc * yi;
                            for (d, rd) in row.iter().enumerate().skip(c) {
                                ata[c * cols + d] += rc * rd;
                            }
                        }
                    }
                    for c in 0..cols {
                        for d in 0..c {
                            ata[c * cols + d] = ata[d * cols + c];
                        }
                    }
                    let coef = solve_normal(ata, &atb, PART_RCOND);
                    let mut col = 0;
                    for group in &groups {
                        let mut part = vec![0.0; n];
                        for _ in group {
                            for (i, p) in part.iter_mut().enumerate().take(used) {
                                *p += coef[col] * basis(i, col) + coef[col + 1] * basis(i, col + 1);
                            }
                            col += 2;
                        }
                        for (a, p) in y.iter_mut().zip(&part) {
                            *a -= p;
                        }
                        let hz: Vec<f64> = group.iter().map(|l| l.1).collect();
                        let (lo_hz, hi_hz) = (hz[0], hz[hz.len() - 1]);
                        out.groups.push((
                            group.iter().map(|l| l.0).collect(),
                            0.5 * (lo_hz + hi_hz),
                            0.5 * (hi_hz - lo_hz),
                        ));
                        out.y.push(part);
                        out.kind.push(Kind::Line(out.groups.len() - 1));
                    }
                    out.y.push(y);
                    out.kind.push(Kind::Band(b));
                }
                "table" => {
                    let mut it = name[6..]
                        .split('-')
                        .map(|v| v.parse::<usize>().unwrap_or(1));
                    let (tn, tk) = (it.next().unwrap_or(1), it.next().unwrap_or(1));
                    out.y.push(cut(stem));
                    out.kind.push(Kind::Table(tn, tk));
                }
                "tick" => {
                    out.y.push(cut(stem));
                    out.kind.push(Kind::Tick);
                }
                _ => {
                    out.y.push(cut(stem));
                    out.kind.push(Kind::Rest);
                }
            }
        }
        out
    }

    /// The span of frequencies a part sounds in, Hz (with `SKIRT_OCTAVES` either side); None for one
    /// heard everywhere.
    fn reach(&self, j: usize, m: &Metal, base: &SynthKickSpec) -> Option<(f64, f64)> {
        let skirt = 2f64.powf(SKIRT_OCTAVES);
        match self.kind[j] {
            Kind::Band(b) => {
                let (lo, hi) = m.edges(b);
                Some((lo * m.rate / skirt, hi * m.rate * skirt))
            }
            Kind::Line(gi) => {
                let (_, mid, half) = self.groups[gi];
                Some(((mid - half) / skirt, (mid + half) * skirt))
            }
            Kind::Table(n, k) => {
                let t = &base.tables[n - 1];
                let step = t.step.clamp(1e-4, 1.0);
                let hz = (t.overtones[k - 1].ratio / step).round().max(1.0) * t.hz * step;
                let glide = 1.0 + t.drop.max(0.0) + t.drop2.max(0.0);
                Some((hz / skirt, hz * glide * skirt))
            }
            Kind::Tick | Kind::Rest => None,
        }
    }
}

// --- The grid's cross-powers ----------------------------------------------------------------------

/// One band of the grid: the parts sounding in it, its windows and sub-windows, and each pair's mean
/// product over every sub-window and over the body's windows.
struct GridBand {
    lo: f64,
    hi: f64,
    members: Vec<usize>,
    windows: Vec<(f64, f64)>,
    /// Sub-windows' middles, s from the cut.
    subs: Vec<f64>,
    /// Over each sub-window, and each of the body's windows: the members sounding there (by their
    /// place in `members`) and their pairs' mean products, a square over them. A part spreading
    /// into a band at its strike only is silent there after it, and left out.
    cross: Vec<(Vec<usize>, Vec<f64>)>,
    body: Vec<(Vec<usize>, Vec<f64>)>,
}

/// One band of the grid from its members: each part and whether it rings in the band (filtered
/// whole) or only spreads into it at the strike (its first `SPREAD_S` filtered, silent after).
fn grid_band(
    parts: &Parts,
    members: Vec<(usize, bool)>,
    lo: f64,
    hi: f64,
    end: f64,
    body_n: usize,
) -> Option<GridBand> {
    let rate = parts.rate;
    let sos = band_pass(lo, hi, rate);
    let short = ((SPREAD_S * rate) as usize).min(parts.n);
    let ys: Vec<Vec<f64>> = members
        .iter()
        .map(|&(j, full)| {
            if full {
                filtfilt(&sos, &parts.y[j])
            } else {
                filtfilt(&sos, &parts.y[j][..short])
            }
        })
        .collect();
    let members: Vec<usize> = members.iter().map(|m| m.0).collect();
    let pw: Vec<f64> = ys
        .iter()
        .map(|y| y.iter().map(|v| v * v).sum::<f64>() / parts.n.max(1) as f64)
        .collect();
    let top = pw.iter().copied().fold(0.0f64, f64::max);
    let keep: Vec<usize> = (0..ys.len())
        .filter(|&i| pw[i] > 0.0 && pw[i] > top * 1e-6)
        .collect();
    if keep.is_empty() {
        return None;
    }
    let windows = windows(lo, hi, end);
    let mut subs = Vec::new();
    let mut spans = Vec::new();
    for &(a, b) in &windows {
        for k in 0..SUB {
            let (s0, s1) = (
                a + (b - a) * k as f64 / SUB as f64,
                a + (b - a) * (k + 1) as f64 / SUB as f64,
            );
            subs.push(0.5 * (s0 + s1));
            spans.push(span(s0, s1, rate, parts.n));
        }
    }
    let products = |(i0, i1): (usize, usize)| -> (Vec<usize>, Vec<f64>) {
        // A strike-only member is silent past its length.
        let active: Vec<usize> = (0..keep.len())
            .filter(|&p| {
                let a = &ys[keep[p]];
                i0 < a.len() && a[i0..i1.min(a.len())].iter().any(|v| *v != 0.0)
            })
            .collect();
        let ka = active.len();
        let mut c = vec![0.0; ka * ka];
        for p in 0..ka {
            for q in p..ka {
                let (a, b) = (&ys[keep[active[p]]], &ys[keep[active[q]]]);
                let stop = i1.min(a.len()).min(b.len());
                let s: f64 =
                    (i0..stop.max(i0)).map(|i| a[i] * b[i]).sum::<f64>() / (i1 - i0) as f64;
                c[p * ka + q] = s;
                c[q * ka + p] = s;
            }
        }
        (active, c)
    };
    let cross = spans.iter().map(|&s| products(s)).collect();
    let w = (BODY_S * rate) as usize;
    let body = (0..body_n)
        .map(|s| products((s * w, ((s + 1) * w).min(parts.n))))
        .collect();
    Some(GridBand {
        lo,
        hi,
        members: keep.iter().map(|&i| members[i]).collect(),
        windows,
        subs,
        cross,
        body,
    })
}

// --- The levers -------------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Lever {
    Point(usize, usize),
    Trim(Vec<usize>),
    Table(usize, usize),
    Tick,
}

/// A heard line of the model, its own power in a window and the take's at its pitch.
struct LineCheck {
    part: usize,
    times: Vec<f64>,
    mine: f64,
    take: f64,
    tol: f64,
}

/// The tick judged in the strike's first `ONSET_S`, octave by octave from `TICK_CUT_HZ`
/// (`TICK_RAISE_DB`): the tick's lever, and in each octave the other parts' power as built, the
/// tick's own and their cross power, the take's, and the takes' difference.
struct TickCheck {
    lever: usize,
    octaves: Vec<TickOctave>,
}

struct TickOctave {
    hz: f64,
    others: f64,
    cross: f64,
    tick: f64,
    take: f64,
    tol: f64,
}

impl TickOctave {
    /// The model less the take here, dB, the tick at gain `g` and the model at `matched`.
    fn miss(&self, g: f64, matched: f64) -> f64 {
        10.0 * ((self.others + 2.0 * g * self.cross + g * g * self.tick).max(1e-30)
            / (self.take + 1e-30))
            .log10()
            + matched
    }
}

/// One layer's solve: its parts, grid, levers and the take's cells.
struct Layer {
    parts: Parts,
    bands: Vec<GridBand>,
    levers: Vec<Lever>,
    lo: Vec<f64>,
    hi: Vec<f64>,
    /// Each part's own lever and its metal band, if any.
    own: Vec<Option<usize>>,
    band_of: Vec<Option<usize>>,
    /// Each metal band's curve and its points' levers.
    curves: Vec<Option<(Curve, [Option<usize>; METAL_KNOTS])>>,
    take: Vec<Vec<f64>>,
    /// How far each cell may stand over its take, and under it (`CELL_TOL_DB`).
    tol: Vec<Vec<f64>>,
    tol_under: Vec<Vec<f64>>,
    weight: Vec<Vec<f64>>,
    oneway: Vec<Vec<bool>>,
    /// Each band's hiss in the take (`hiss`), taken out of its cells.
    hiss: Vec<f64>,
    lines: Vec<LineCheck>,
    tick: Option<TickCheck>,
    body_take: f64,
    body_n: usize,
    match0: std::cell::Cell<Option<f64>>,
}

impl Layer {
    #[allow(clippy::too_many_arguments)]
    fn new(
        r: &Rendered,
        m: &Metal,
        base: &SynthKickSpec,
        x: &[f64],
        slot: usize,
        rate: f64,
        takes: &[Vec<f64>],
        noise: &[Option<f64>],
    ) -> Self {
        let o = &takes[0];
        let end0 = (o.len() as f64 / rate).min((r.whole.len() - r.lead) as f64 / rate) - 0.01;
        let clock = std::time::Instant::now();
        let parts = Parts::new(r, m, slot, rate, end0);
        let parted = clock.elapsed().as_secs_f64();
        let end = end0.min(parts.n as f64 / rate);
        let body_n = (end.min(1.0) / BODY_S) as usize;
        // Each grid band's members: the parts whose reach meets it.
        let bands_hz = grid_bands(rate);
        let member_lists: Vec<Vec<(usize, bool)>> = bands_hz
            .iter()
            .map(|&(lo, hi)| {
                (0..parts.y.len())
                    .map(|j| {
                        let full = parts
                            .reach(j, m, base)
                            .is_none_or(|(a, b)| a < hi && b > lo);
                        (j, full)
                    })
                    .collect()
            })
            .collect();
        let clock = std::time::Instant::now();
        // Each band, and its place among the grid's.
        let (place, bands): (Vec<usize>, Vec<GridBand>) = {
            let jobs: Vec<(usize, Vec<(usize, bool)>)> =
                member_lists.into_iter().enumerate().collect();
            let chunk = jobs.len().div_ceil(THREADS).max(1);
            let parts_ref = &parts;
            let hz_ref = &bands_hz;
            let mut found: Vec<(usize, Option<GridBand>)> = std::thread::scope(|s| {
                let handles: Vec<_> = jobs
                    .chunks(chunk)
                    .map(|c| {
                        s.spawn(move || {
                            c.iter()
                                .map(|(b, members)| {
                                    let (lo, hi) = hz_ref[*b];
                                    (
                                        *b,
                                        grid_band(parts_ref, members.clone(), lo, hi, end, body_n),
                                    )
                                })
                                .collect::<Vec<_>>()
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .flat_map(|h| h.join().unwrap_or_default())
                    .collect()
            });
            found.sort_by_key(|f| f.0);
            found
                .into_iter()
                .filter_map(|(b, g)| g.map(|g| (b, g)))
                .unzip()
        };
        if std::env::var_os("MXM_SOLVE_TIMES").is_some() {
            println!(
                "    parts {parted:.1} s, grid {:.1} s ({} bands, {:.0} members each)",
                clock.elapsed().as_secs_f64(),
                bands.len(),
                bands.iter().map(|g| g.members.len()).sum::<usize>() as f64
                    / bands.len().max(1) as f64
            );
        }
        // The levers.
        let tone = reading_tone(m, slot);
        let mut levers = Vec::new();
        let (mut lo, mut hi) = (Vec::new(), Vec::new());
        let mut own = vec![None; parts.y.len()];
        let mut band_of = vec![None; parts.y.len()];
        let mut curves: Vec<Option<(Curve, [Option<usize>; METAL_KNOTS])>> =
            vec![None; METAL_BANDS];
        for (j, k) in parts.kind.iter().enumerate() {
            if let Kind::Band(b) = *k {
                band_of[j] = Some(b);
                if curves[b].is_none() {
                    let curve = Curve::of(m, slot, b);
                    let mut idx = [None; METAL_KNOTS];
                    for (kk, i) in idx.iter_mut().enumerate() {
                        if kk == 0 || curve.times[kk - 1] < end + parts.offset {
                            *i = Some(levers.len());
                            levers.push(Lever::Point(b, kk));
                            lo.push(-LOWER_DB);
                            hi.push(POINT_RAISE_DB);
                        }
                    }
                    curves[b] = Some((curve, idx));
                }
            }
        }
        for (j, k) in parts.kind.iter().enumerate() {
            match *k {
                Kind::Line(gi) => {
                    let idx = parts.groups[gi].0.clone();
                    let trim = idx
                        .iter()
                        .map(|&i| tone.exact_trim_db[i])
                        .fold(f64::NEG_INFINITY, f64::max);
                    // A line rides on its band's curve.
                    let b = (0..METAL_BANDS).find(|&b| {
                        let (l, h) = m.edges(b);
                        let hz = tone.exact_hz[idx[0]];
                        hz >= l && hz < h
                    });
                    band_of[j] = b;
                    own[j] = Some(levers.len());
                    levers.push(Lever::Trim(idx));
                    lo.push(-LOWER_DB);
                    hi.push(RAISE_CAP_DB.min(TRIM_CAP_DB - trim));
                }
                Kind::Table(n, kk) => {
                    let t = &base.tables[n - 1];
                    let line_db = |q: usize| {
                        20.0 * t.overtones[q].level.max(1e-12).log10() + tone.tables_db[n - 1][q]
                    };
                    let top = if slot == 2 {
                        -problem_value(x, &format!("t{n}o{kk}_db"))
                    } else {
                        (0..OVERTONES)
                            .filter(|&q| t.overtones[q].level > 0.0)
                            .map(line_db)
                            .fold(f64::NEG_INFINITY, f64::max)
                            - line_db(kk - 1)
                    };
                    own[j] = Some(levers.len());
                    levers.push(Lever::Table(n, kk));
                    lo.push(-LOWER_DB);
                    hi.push(RAISE_CAP_DB.min(top.max(0.0)));
                }
                Kind::Tick => {
                    own[j] = Some(levers.len());
                    levers.push(Lever::Tick);
                    lo.push(-LOWER_DB);
                    hi.push(TICK_RAISE_DB);
                }
                _ => {}
            }
        }
        // A line raised far over the cap comes down further than the others may go.
        for (l, h) in lo.iter_mut().zip(&hi) {
            *l = l.min(*h);
        }
        // The take's cells, their tolerance (a second take against the first), weights and rules.
        let wanted: Vec<(f64, f64)> = bands.iter().map(|g| (g.lo, g.hi)).collect();
        let tc = cell_powers(o, rate, end, &wanted);
        let t2 = takes.get(1).map(|t| cell_powers(t, rate, end, &wanted));
        let mut take = Vec::new();
        let mut tol = Vec::new();
        let mut tol_under = Vec::new();
        let mut weight = Vec::new();
        let mut oneway = Vec::new();
        // The hiss read at the take's end, or the recording's noise where the drum sounds, if more.
        let hiss: Vec<f64> = hiss(o, rate, &wanted)
            .into_iter()
            .zip(&place)
            .map(|(end, &b)| noise.get(b).copied().flatten().map_or(end, |n| n.max(end)))
            .collect();
        let under = 10f64.powf(-HISS_UNDER_DB / 10.0);
        let clear_of = 10f64.powf(HISS_CLEAR_DB / 10.0);
        for (bi, g) in bands.iter().enumerate() {
            let td: Vec<f64> = tc[bi].iter().map(|p| 10.0 * (p + 1e-30).log10()).collect();
            let top = td.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let slack = pitch_slack(o, rate, end, (g.lo, g.hi), &td);
            // The second take less the first, dB; with none, 1.5 dB either way.
            let apart: Vec<f64> = match &t2 {
                Some(t2) => t2[bi]
                    .iter()
                    .zip(&td)
                    .map(|(p, d)| 10.0 * (p + 1e-30).log10() - d)
                    .collect(),
                None => vec![f64::NAN; td.len()],
            };
            let side = |a: f64, sign: f64| {
                if a.is_nan() {
                    3.0 - CELL_TOL_DB
                } else {
                    (sign * a).max(0.0)
                }
            };
            tol.push(
                apart
                    .iter()
                    .zip(&slack)
                    .map(|(&a, p)| side(a, 1.0) + p + CELL_TOL_DB)
                    .collect(),
            );
            tol_under.push(
                apart
                    .iter()
                    .zip(&slack)
                    .map(|(&a, p)| side(a, -1.0) + p + CELL_TOL_DB)
                    .collect(),
            );
            weight.push(
                g.windows
                    .iter()
                    .map(|w| {
                        if w.1 <= ONSET_S + 1e-9 {
                            0.0
                        } else if w.0 < ATTACK_S {
                            ATTACK_WEIGHT
                        } else {
                            1.0
                        }
                    })
                    .collect(),
            );
            // The drum's part of each cell, the take less its hiss; where the take is within
            // `HISS_CLEAR_DB` of its hiss, the model stands `HISS_UNDER_DB` under it, one way, and
            // under the drum's fall carried on from its last two cells clear of it after the strike.
            // Where the second take is down to the hiss, the drum may be anything under it there:
            // only the model's excess counts.
            let lost: Vec<bool> = tc[bi].iter().map(|&p| p < clear_of * hiss[bi]).collect();
            let lost2: Vec<bool> = match &t2 {
                Some(t2) => t2[bi].iter().map(|&p| p < clear_of * hiss[bi]).collect(),
                None => vec![false; td.len()],
            };
            oneway.push(
                td.iter()
                    .zip(lost.iter().zip(&lost2))
                    .map(|(&d, (&l, &l2))| l || l2 || d < top - CELL_SPAN_DB)
                    .collect(),
            );
            let mut clear: Vec<(f64, f64)> = Vec::new();
            let drum: Vec<f64> = tc[bi]
                .iter()
                .zip(&lost)
                .zip(&g.windows)
                .map(|((&p, &l), w)| {
                    let mid = 0.5 * (w.0 + w.1);
                    if !l {
                        let d = 10.0 * (p - hiss[bi] + 1e-30).log10();
                        if w.0 >= ATTACK_S {
                            clear.push((mid, d));
                        }
                        return d;
                    }
                    let floor = 10.0 * (under * hiss[bi] + 1e-30).log10();
                    match clear.as_slice() {
                        [.., (t1, d1), (t2, d2)] if d2 < d1 => floor.min(
                            (d2 + ((d2 - d1) / (t2 - t1).max(1e-6)).max(-HISS_FALL_DB_S)
                                * (mid - t2))
                                .max(floor + HISS_UNDER_DB - HISS_DEEP_DB),
                        ),
                        _ => floor,
                    }
                })
                .collect();
            take.push(drum);
        }
        // The lines: each line part's own power over the line windows (a sine's: its windowed mean
        // square), and the take's at its pitch.
        // Each line window of the take and the second take, read once.
        let spectra: Vec<(Spectrum, Option<Spectrum>)> = LINE_WINDOWS
            .iter()
            .map(|&(a, c)| {
                (
                    Spectrum::of(o, rate, a, c),
                    takes.get(1).map(|t| Spectrum::of(t, rate, a, c)),
                )
            })
            .collect();
        // The tick in the strike's first moments, octave by octave over its cut, the other parts as
        // built.
        let tick = parts
            .kind
            .iter()
            .position(|k| matches!(k, Kind::Tick))
            .and_then(|j| own[j].map(|lever| (j, lever)))
            .map(|(j, lever)| {
                let n0 = ((ONSET_S * rate) as usize).max(1);
                let settle = n0 + (0.01 * rate) as usize;
                let others: Vec<f64> = (0..settle.min(parts.n))
                    .map(|s| {
                        (0..parts.y.len())
                            .filter(|&k| k != j)
                            .map(|k| parts.y[k].get(s).copied().unwrap_or(0.0))
                            .sum()
                    })
                    .collect();
                let mut octaves = Vec::new();
                let mut lo = TICK_CUT_HZ;
                while lo < 0.45 * rate / 1.5 {
                    let hi = (2.0 * lo).min(0.45 * rate);
                    let bp = band_pass(lo, hi, rate);
                    let high = |x: &[f64]| {
                        let mut y = filtfilt(&bp, &x[..settle.min(x.len())]);
                        y.truncate(n0);
                        y
                    };
                    let power = |y: &[f64]| y.iter().map(|v| v * v).sum::<f64>() / n0 as f64;
                    let (o_hp, t_hp) = (high(&others), high(&parts.y[j]));
                    let take = power(&high(o));
                    let tol = takes.get(1).map_or(3.0 - CELL_TOL_DB, |t| {
                        (10.0 * ((power(&high(t)) + 1e-30) / (take + 1e-30)).log10()).abs()
                    }) + CELL_TOL_DB;
                    octaves.push(TickOctave {
                        hz: lo,
                        others: power(&o_hp),
                        cross: o_hp.iter().zip(&t_hp).map(|(a, b)| a * b).sum::<f64>() / n0 as f64,
                        tick: power(&t_hp),
                        take,
                        tol,
                    });
                    lo = hi;
                }
                TickCheck { lever, octaves }
            });
        let mut lines: Vec<LineCheck> = Vec::new();
        let mut tops = [0.0f64; LINE_WINDOWS.len()];
        let mut which = Vec::new();
        for (j, k) in parts.kind.iter().enumerate() {
            let (hz, half) = match *k {
                Kind::Line(gi) => (parts.groups[gi].1, parts.groups[gi].2),
                Kind::Table(n, kk) => {
                    let t = &base.tables[n - 1];
                    let step = t.step.clamp(1e-4, 1.0);
                    (
                        (t.overtones[kk - 1].ratio / step).round().max(1.0) * t.hz * step,
                        0.0,
                    )
                }
                _ => continue,
            };
            for (wi, &(a, c)) in LINE_WINDOWS.iter().enumerate() {
                if c > end {
                    continue;
                }
                let res = half + (2.0 / (c - a)).max(1.5);
                let (i0, i1) = span(a, c, rate, parts.n);
                let len = i1 - i0;
                let (mut num, mut den) = (0.0, 0.0);
                for i in 0..len {
                    let w = 0.5 - 0.5 * (2.0 * PI * i as f64 / (len.max(2) - 1) as f64).cos();
                    num += (w * parts.y[j][i0 + i]).powi(2);
                    den += w * w;
                }
                let mine = num / den.max(1e-30);
                if mine <= 0.0 {
                    continue;
                }
                let (at, res) = match parts.reach(j, m, base) {
                    Some((l, h)) => {
                        let own = Spectrum::of(&parts.y[j], rate, a, c);
                        let (at, wide) = own.sounds(l / SOUNDS_SEARCH, h * SOUNDS_SEARCH);
                        (at, wide.max(res))
                    }
                    None => (hz, res),
                };
                let tk = spectra[wi].0.narrow(at, res);
                let tk2 = spectra[wi].1.as_ref().map_or(tk, |sp| sp.narrow(at, res));
                // Each line's check (`MXM_SOLVE_LINES`): where it sounds, its power, and the take's
                // there and at its written pitch.
                if std::env::var_os("MXM_SOLVE_LINES").is_some() {
                    let d = |p: f64| 10.0 * (p + 1e-30).log10();
                    println!(
                        "    line {k:?} {a:.2}-{c:.2} s: {hz:.1} Hz, sounds {at:.1} ± {res:.1}; mine {:.1}, the take there {:.1}, at {hz:.1} {:.1}",
                        d(mine),
                        d(tk),
                        d(spectra[wi].0.narrow(hz, half + (2.0 / (c - a)).max(1.5)))
                    );
                }
                tops[wi] = tops[wi].max(mine);
                which.push(wi);
                lines.push(LineCheck {
                    part: j,
                    times: (0..LINE_SUBS)
                        .map(|s| a + (c - a) * (s as f64 + 0.5) / LINE_SUBS as f64)
                        .collect(),
                    mine,
                    take: tk,
                    tol: (10.0 * ((tk2 + 1e-30) / (tk + 1e-30)).log10()).abs(),
                });
            }
        }
        let lines = lines
            .into_iter()
            .zip(which)
            .filter(|(l, wi)| l.mine > tops[*wi] * 10f64.powf(-LINE_SPAN_DB / 10.0))
            .map(|(l, _)| l)
            .collect();
        Self {
            body_take: body(o, rate),
            parts,
            bands,
            levers,
            lo,
            hi,
            own,
            band_of,
            curves,
            take,
            tol,
            tol_under,
            weight,
            oneway,
            hiss,
            lines,
            tick,
            body_n,
            match0: std::cell::Cell::new(None),
        }
    }

    /// Each member's gain at `times` (s from the cut): its own lever's, times its band's envelope
    /// moved by its points; and per member, its band (for the points' derivative).
    fn gains(&self, x: &[f64], times: &[f64], members: &[usize]) -> Vec<Vec<f64>> {
        let mut moved: Vec<Option<Vec<f64>>> = vec![None; METAL_BANDS];
        members
            .iter()
            .map(|&j| {
                let own = self.own[j].map_or(1.0, |i| 10f64.powf(x[i] / 20.0));
                match self.band_of[j].and_then(|b| self.curves[b].as_ref().map(|c| (b, c))) {
                    Some((b, (curve, idx))) => {
                        let env = moved[b].get_or_insert_with(|| {
                            times
                                .iter()
                                .map(|&t| {
                                    let (h, _) = curve.weights(self.parts.offset + t);
                                    let d: f64 = h
                                        .iter()
                                        .zip(idx)
                                        .map(|(w, i)| i.map_or(0.0, |i| w * x[i]))
                                        .sum();
                                    10f64.powf(d / 20.0)
                                })
                                .collect()
                        });
                        env.iter().map(|e| e * own).collect()
                    }
                    None => vec![own; times.len()],
                }
            })
            .collect()
    }

    /// Add Σ_s v_s Σ_j u_sj d(ln g_sj)/dx to `grad` (u_sj the power's derivative per ln-gain over 2).
    fn spread(
        &self,
        grad: &mut [f64],
        times: &[f64],
        members: &[usize],
        u: &[Vec<f64>],
        v: &[f64],
    ) {
        let k = 2.0 * std::f64::consts::LN_10 / 20.0;
        for (jj, &j) in members.iter().enumerate() {
            let w: Vec<f64> = (0..times.len()).map(|s| u[jj][s] * v[s] * k).collect();
            if let Some(i) = self.own[j] {
                grad[i] += w.iter().sum::<f64>();
            }
            if let Some((curve, idx)) = self.band_of[j].and_then(|b| self.curves[b].as_ref()) {
                for (s, &t) in times.iter().enumerate() {
                    let (h, _) = curve.weights(self.parts.offset + t);
                    for (kk, i) in idx.iter().enumerate() {
                        if let Some(i) = i {
                            grad[*i] += h[kk] * w[s];
                        }
                    }
                }
            }
        }
    }

    /// The objective, its gradient, each cell's model less take (dB) and the loudness match.
    /// The loudness match at `x`: the take's body loudness over the model's, dB (the page's, the
    /// gate's: the 5 ms windows of the first second within 20 dB of the loudest).
    fn loudness(&self, x: &[f64]) -> f64 {
        let body_times: Vec<f64> = (0..self.body_n)
            .map(|s| (s as f64 + 0.5) * BODY_S)
            .collect();
        let mut body_p = vec![0.0; self.body_n];
        for g in &self.bands {
            let gs = self.gains(x, &body_times, &g.members);
            for (s, p) in body_p.iter_mut().enumerate() {
                let (active, c) = &g.body[s];
                let ka = active.len();
                for (pa, &a) in active.iter().enumerate() {
                    for (qa, &q) in active.iter().enumerate() {
                        *p += gs[a][s] * c[pa * ka + qa] * gs[q][s];
                    }
                }
            }
        }
        let top = body_p.iter().copied().fold(0.0f64, f64::max);
        let selected: Vec<f64> = body_p.into_iter().filter(|&p| p >= 0.01 * top).collect();
        let body2 = selected.iter().sum::<f64>() / selected.len().max(1) as f64;
        20.0 * (self.body_take / body2.sqrt().max(1e-30)).log10()
    }

    /// The model's power in every cell at `x`, unmatched.
    fn powers(&self, x: &[f64]) -> Vec<Vec<f64>> {
        self.bands
            .iter()
            .map(|g| {
                let gs = self.gains(x, &g.subs, &g.members);
                let ps: Vec<f64> = (0..g.subs.len())
                    .map(|s| {
                        let (active, c) = &g.cross[s];
                        let ka = active.len();
                        let mut p = 0.0;
                        for (pa, &a) in active.iter().enumerate() {
                            for (qa, &q) in active.iter().enumerate() {
                                p += gs[a][s] * c[pa * ka + qa] * gs[q][s];
                            }
                        }
                        p
                    })
                    .collect();
                ps.chunks(SUB)
                    .map(|c| c.iter().sum::<f64>() / SUB as f64)
                    .collect()
            })
            .collect()
    }

    /// The level the model is compared at (`MATCH_SPAN_DB`): over the take's loudest cells, the
    /// median of the take's level less the model's, dB; the body's loudness where too few are.
    fn compared_at(&self, x: &[f64]) -> f64 {
        let pw = self.powers(x);
        let counted = |bi: usize, w: usize| self.bands[bi].windows[w].1 > ONSET_S + 1e-9;
        let top = self
            .take
            .iter()
            .enumerate()
            .flat_map(|(bi, t)| t.iter().enumerate().filter(move |(w, _)| counted(bi, *w)))
            .map(|(_, &d)| d)
            .fold(f64::NEG_INFINITY, f64::max);
        let mut d: Vec<f64> = Vec::new();
        for (bi, t) in self.take.iter().enumerate() {
            for (w, &td) in t.iter().enumerate() {
                if counted(bi, w) && td >= top - MATCH_SPAN_DB && pw[bi][w] > 0.0 {
                    d.push(td - 10.0 * pw[bi][w].log10());
                }
            }
        }
        if d.len() < 3 {
            return self.loudness(x);
        }
        d.sort_by(f64::total_cmp);
        let n = d.len();
        if n % 2 == 1 {
            d[n / 2]
        } else {
            0.5 * (d[n / 2 - 1] + d[n / 2])
        }
    }

    /// The objective, its gradient and each cell's model less take (dB, the take's hiss out), the
    /// model at the level of the solve's start (`compared_at`).
    fn evaluate(&self, x: &[f64]) -> (f64, Vec<f64>, Vec<Vec<f64>>) {
        let mut grad = vec![0.0; x.len()];
        let matched = self.match0.get().unwrap_or_else(|| {
            let m = self.compared_at(x);
            self.match0.set(Some(m));
            m
        });
        let mut total = 0.0;
        let mut cells = Vec::new();
        let db = 10.0 / std::f64::consts::LN_10;
        for (bi, g) in self.bands.iter().enumerate() {
            let gs = self.gains(x, &g.subs, &g.members);
            let mm = g.members.len();
            let ns = g.subs.len();
            let mut cg = vec![vec![0.0; ns]; mm];
            let mut ps = vec![0.0; ns];
            for s in 0..ns {
                let (active, c) = &g.cross[s];
                let ka = active.len();
                for (pa, &p) in active.iter().enumerate() {
                    let mut acc = 0.0;
                    for (qa, &q) in active.iter().enumerate() {
                        acc += c[pa * ka + qa] * gs[q][s];
                    }
                    cg[p][s] = acc;
                    ps[s] += gs[p][s] * acc;
                }
            }
            let mut d_cells = Vec::new();
            let mut v = vec![0.0; ns];
            for (w, _) in g.windows.iter().enumerate() {
                let pw = ps[w * SUB..(w + 1) * SUB].iter().sum::<f64>() / SUB as f64;
                let d = db * (pw + 1e-30).ln() + matched - self.take[bi][w];
                d_cells.push(d);
                let over = (d - self.tol[bi][w]).max(0.0);
                let under = if self.oneway[bi][w] {
                    0.0
                } else {
                    (-d - self.tol_under[bi][w]).max(0.0)
                };
                let wt = self.weight[bi][w];
                total += wt * (robust(over) + robust(under));
                let dphi = wt * (robust_slope(over) - robust_slope(under));
                v[w * SUB..(w + 1) * SUB].fill(dphi * db / pw.max(1e-30) / SUB as f64);
            }
            cells.push(d_cells);
            let u: Vec<Vec<f64>> = (0..mm)
                .map(|p| (0..ns).map(|s| gs[p][s] * cg[p][s]).collect())
                .collect();
            self.spread(&mut grad, &g.subs, &g.members, &u, &v);
        }
        // The lines, one way.
        let mut line_terms = Vec::new();
        for (i, l) in self.lines.iter().enumerate() {
            let gl = self.gains(x, &l.times, &[l.part]);
            let r2 = gl[0].iter().map(|g| g * g).sum::<f64>() / l.times.len() as f64;
            let mine = l.mine * r2;
            let d = db * ((mine + 1e-30) / (l.take + 1e-30)).ln() + matched;
            let over = (d - LINE_TOL_DB - l.tol).max(0.0);
            total += LINE_WEIGHT * robust(over);
            if over > 0.0 {
                line_terms.push((
                    i,
                    gl,
                    LINE_WEIGHT * robust_slope(over) * db / mine.max(1e-30),
                ));
            }
        }
        // The tick in the strike's first moments, octave by octave.
        if let Some(t) = &self.tick {
            let g = 10f64.powf(x[t.lever] / 20.0);
            for o in &t.octaves {
                let p = (o.others + 2.0 * g * o.cross + g * g * o.tick).max(1e-30);
                let d = o.miss(g, matched);
                let over = (d - o.tol).max(0.0);
                let under = (-d - o.tol).max(0.0);
                total += ATTACK_WEIGHT * (robust(over) + robust(under));
                let slope = ATTACK_WEIGHT * (robust_slope(over) - robust_slope(under));
                // d p / d x: the tick's gain moves by ln 10 / 20 a dB.
                let dp =
                    (2.0 * g * o.cross + 2.0 * g * g * o.tick) * std::f64::consts::LN_10 / 20.0;
                grad[t.lever] += slope * db / p * dp;
            }
        }
        // A ring never rises late.
        for (curve, idx) in self.curves.iter().flatten() {
            let at = |k: usize| curve.db[k] + idx[k].map_or(0.0, |i| x[i]);
            for k in 1..METAL_KNOTS {
                if curve.times[k - 1] < RISE_FROM_S - 1e-9 || curve.db[k] <= SILENT_DB {
                    continue;
                }
                let rise = (at(k) - at(k - 1)).max(0.0);
                if rise > 0.0 {
                    total += RISE_WEIGHT * robust(rise);
                    let slope = RISE_WEIGHT * robust_slope(rise);
                    if let Some(i) = idx[k] {
                        grad[i] += slope;
                    }
                    if let Some(i) = idx[k - 1] {
                        grad[i] -= slope;
                    }
                }
            }
        }
        // Every change's small cost.
        for (i, xi) in x.iter().enumerate() {
            let r = (xi * xi + 0.25).sqrt();
            total += CHANGE_COST * r;
            grad[i] += CHANGE_COST * xi / r;
        }
        for (i, gl, coef) in line_terms {
            let l = &self.lines[i];
            let u = vec![
                gl[0]
                    .iter()
                    .map(|g| l.mine * g * g / l.times.len() as f64)
                    .collect::<Vec<f64>>(),
            ];
            self.spread(
                &mut grad,
                &l.times,
                &[l.part],
                &u,
                &vec![coef; l.times.len()],
            );
        }
        (total, grad, cells)
    }
}

/// A miss's cost: its square to `ROBUST_DB`, in proportion past it.
fn robust(e: f64) -> f64 {
    if e <= ROBUST_DB {
        e * e
    } else {
        ROBUST_DB * (2.0 * e - ROBUST_DB)
    }
}

/// `robust`'s slope.
fn robust_slope(e: f64) -> f64 {
    2.0 * e.min(ROBUST_DB)
}

/// The value of setting `name` in `x`.
fn problem_value(x: &[f64], name: &str) -> f64 {
    let i = index(name);
    SETTINGS[i].axis.at(x[i])
}

// --- The fit ----------------------------------------------------------------------------------

/// An objective: its value and gradient at a point.
type Objective<'a> = &'a dyn Fn(&[f64]) -> (f64, Vec<f64>);

/// `f` minimised within `lo`-`hi` from `x0` by a bounded limited-memory quasi-Newton method: the
/// two-loop direction over the free variables (those not held at a bound by their gradient), a
/// backtracking search along the projected path. Returns the point and its value.
fn fit(f: Objective, x0: &[f64], lo: &[f64], hi: &[f64], iters: usize) -> (Vec<f64>, f64) {
    let n = x0.len();
    let clip = |x: &mut [f64]| {
        for i in 0..n {
            x[i] = x[i].clamp(lo[i], hi[i]);
        }
    };
    let mut x = x0.to_vec();
    clip(&mut x);
    let (mut fx, mut g) = f(&x);
    let mut mem: Vec<(Vec<f64>, Vec<f64>, f64)> = Vec::new();
    for _ in 0..iters {
        let free: Vec<bool> = (0..n)
            .map(|i| !((x[i] <= lo[i] && g[i] > 0.0) || (x[i] >= hi[i] && g[i] < 0.0)))
            .collect();
        let mut q: Vec<f64> = (0..n).map(|i| if free[i] { g[i] } else { 0.0 }).collect();
        let mut alphas = Vec::new();
        for (s, y, rho) in mem.iter().rev() {
            let a = rho * s.iter().zip(&q).map(|(a, b)| a * b).sum::<f64>();
            for i in 0..n {
                q[i] -= a * y[i];
            }
            alphas.push(a);
        }
        let gamma = mem.last().map_or_else(
            || 1.0 / g.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12),
            |(s, y, _)| {
                s.iter().zip(y).map(|(a, b)| a * b).sum::<f64>()
                    / y.iter().map(|v| v * v).sum::<f64>().max(1e-30)
            },
        );
        for v in q.iter_mut() {
            *v *= gamma;
        }
        for ((s, y, rho), a) in mem.iter().zip(alphas.iter().rev()) {
            let b = rho * y.iter().zip(&q).map(|(a, b)| a * b).sum::<f64>();
            for i in 0..n {
                q[i] += s[i] * (a - b);
            }
        }
        let mut d: Vec<f64> = (0..n).map(|i| if free[i] { -q[i] } else { 0.0 }).collect();
        if d.iter().zip(&g).map(|(a, b)| a * b).sum::<f64>() >= 0.0 {
            d = (0..n).map(|i| if free[i] { -g[i] } else { 0.0 }).collect();
            mem.clear();
        }
        let mut step = 1.0;
        let mut moved = None;
        for _ in 0..30 {
            let mut xn: Vec<f64> = (0..n).map(|i| x[i] + step * d[i]).collect();
            clip(&mut xn);
            let dec: f64 = (0..n).map(|i| g[i] * (xn[i] - x[i])).sum();
            let (fn_, gn) = f(&xn);
            if fn_ <= fx + 1e-4 * dec {
                moved = Some((xn, fn_, gn));
                break;
            }
            step *= 0.5;
        }
        let Some((xn, fn_, gn)) = moved else { break };
        let s: Vec<f64> = (0..n).map(|i| xn[i] - x[i]).collect();
        let y: Vec<f64> = (0..n).map(|i| gn[i] - g[i]).collect();
        let sy: f64 = s.iter().zip(&y).map(|(a, b)| a * b).sum();
        if sy > 1e-12 {
            mem.push((s, y, 1.0 / sy));
            if mem.len() > 10 {
                mem.remove(0);
            }
        }
        let gained = fx - fn_;
        (x, fx, g) = (xn, fn_, gn);
        if gained < 1e-9 * fx.abs().max(1.0) {
            break;
        }
    }
    (x, fx)
}

// --- The solve -----------------------------------------------------------------------------------

/// The build in `x` and its metal solved on each layer's parts against its takes (`hits`, the
/// manifest's, for the second takes), the hardest first; written to `out` with `edits.txt`.
pub(crate) fn solve_patch(
    problem: &SynthProblem,
    hits: &[&Hit],
    x: &[f64],
    out: &Path,
) -> Result<(), String> {
    let begun = std::time::Instant::now();
    let drum = &problem.drum;
    // Every layer is read from the patch as it came: a softer reading's changes are made against it,
    // the hardest's table changes given back to the softer readings (as `drum_hand.py` gives back).
    let m0 = *METAL.get().ok_or("solve: the patch has no metal")?;
    let x0 = x.to_vec();
    let mut m = m0;
    let mut x = x.to_vec();
    let at = problem.velocities(&x);
    let mut targets: Vec<&Target> = problem.targets.iter().collect();
    targets.sort_by_key(|t| std::cmp::Reverse(t.slot));
    let mut edits = Vec::new();
    let mut hard_tables: Vec<((usize, usize), f64)> = Vec::new();
    let mut solved = Vec::new();
    // The recording's noise, a band's quietest over every strength (`NOISE_CEILING_DB`), by rate.
    let mut noises: Vec<(u32, Vec<Option<f64>>)> = Vec::new();
    for t in &targets {
        let rate = f64::from(t.rate);
        let first: Vec<f64> = t.first.samples.iter().map(|&s| f64::from(s)).collect();
        let read = recording_noise(&first[onset(&first)..], rate, &grid_bands(rate));
        match noises.iter_mut().find(|(r, _)| *r == t.rate) {
            Some((_, quietest)) => {
                for (q, n) in quietest.iter_mut().zip(read) {
                    *q = match (*q, n) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (a, b) => a.or(b),
                    };
                }
            }
            None => noises.push((t.rate, read)),
        }
    }
    for t in targets {
        let rate = f64::from(t.rate);
        let v = at[t.slot];
        let slot = t.slot;
        // The takes: the first, and a second for the yardstick.
        let first: Vec<f64> = t.first.samples.iter().map(|&s| f64::from(s)).collect();
        let mut takes = vec![first[onset(&first)..].to_vec()];
        if let Some(path) = t.files.get(1) {
            if let Some(h) = hits.iter().find(|h| &h.path == path) {
                if let Ok(s) = load(h) {
                    let y: Vec<f64> = s.samples.iter().map(|&v| f64::from(v)).collect();
                    let y = y[onset(&y)..].to_vec();
                    let g = body(&takes[0], rate) / body(&y, rate).max(1e-30);
                    takes.push(y.iter().map(|v| v * g).collect());
                }
            }
        }
        let seconds = t.first.duration_s().clamp(1.0, 10.0);
        let clock = std::time::Instant::now();
        let r = render_layer(problem, &x0, t, v, seconds, true, Some(m0));
        let rendered = clock.elapsed().as_secs_f64();
        let base = spec_of(problem, &x0, Some(&m0));
        let noise = noises
            .iter()
            .find(|(r, _)| *r == t.rate)
            .map(|(_, n)| n.as_slice())
            .unwrap_or_default();
        let layer = Layer::new(&r, &m0, &base, &x0, slot, rate, &takes, noise);
        let read = clock.elapsed().as_secs_f64() - rendered;
        let clock = std::time::Instant::now();
        let f = |y: &[f64]| {
            let (v, g, _) = layer.evaluate(y);
            (v, g)
        };
        let x0 = vec![0.0; layer.levers.len()];
        let (before, _, cells0) = layer.evaluate(
            &layer
                .lo
                .iter()
                .zip(&layer.hi)
                .map(|(a, b)| 0f64.clamp(*a, *b))
                .collect::<Vec<_>>(),
        );
        let (first_fit, _) = fit(&f, &x0, &layer.lo, &layer.hi, 300);
        // Again, every change under `KEEP_DB` held at none.
        let held: Vec<bool> = first_fit
            .iter()
            .zip(layer.lo.iter().zip(&layer.hi))
            .map(|(v, (l, h))| v.abs() < KEEP_DB && *l <= 0.0 && *h >= 0.0)
            .collect();
        let lo2: Vec<f64> = layer
            .lo
            .iter()
            .zip(&held)
            .map(|(l, h)| if *h { 0.0 } else { *l })
            .collect();
        let hi2: Vec<f64> = layer
            .hi
            .iter()
            .zip(&held)
            .map(|(u, h)| if *h { 0.0 } else { *u })
            .collect();
        let start: Vec<f64> = first_fit
            .iter()
            .zip(&held)
            .map(|(v, h)| if *h { 0.0 } else { *v })
            .collect();
        let (solution, after) = fit(&f, &start, &lo2, &hi2, 300);
        if std::env::var_os("MXM_SOLVE_TIMES").is_some() {
            println!(
                "    rendered {rendered:.1} s, read {read:.1} s, fitted {:.1} s",
                clock.elapsed().as_secs_f64()
            );
        }
        let match0 = layer.match0.get().unwrap_or(0.0);
        let (_, _, cells1) = layer.evaluate(&solution);
        let body0 = layer.loudness(&vec![0.0; layer.levers.len()]);
        let matched = layer.loudness(&solution);
        // Every cell before the solve and after, to set beside another ruler's (`MXM_SOLVE_DUMP`, a
        // folder): each band's edges and windows, the take's level, its hiss, its tolerance and the
        // model's less the take's.
        if let Some(dir) = std::env::var_os("MXM_SOLVE_DUMP") {
            let bands: Vec<String> = layer
                .bands
                .iter()
                .zip(&layer.take)
                .zip(&cells0)
                .zip(&cells1)
                .zip(layer.tol.iter().zip(&layer.tol_under))
                .zip(&layer.hiss)
                .map(|(((((g, take), d), d1), (tol, tol_under)), hiss)| {
                    format!(
                        "{{\"lo\": {}, \"hi\": {}, \"windows\": {:?}, \"take\": {:?}, \"hiss\": {}, \"tol\": {:?}, \"tol_under\": {:?}, \"d\": {:?}, \"d1\": {:?}, \"members\": {}}}",
                        g.lo,
                        g.hi,
                        g.windows.iter().map(|w| [w.0, w.1]).collect::<Vec<_>>(),
                        take,
                        10.0 * (hiss + 1e-30).log10(),
                        tol,
                        tol_under,
                        d,
                        d1,
                        g.members.len()
                    )
                })
                .collect();
            let path = PathBuf::from(dir).join(format!("{}-L{}.json", drum, t.layer));
            let _ = std::fs::write(
                &path,
                format!(
                    "{{\"match\": {match0}, \"match1\": {matched}, \"parts\": {}, \"bands\": [\n{}\n]}}\n",
                    layer.parts.y.len(),
                    bands.join(",\n")
                ),
            );
        }
        // Why a lever sits where it does (`MXM_SOLVE_WHY`, levers as `Table(2, 1);Trim([8])`): the
        // objective's change, band by band and the rest, with it put back at none.
        if let Ok(why) = std::env::var("MXM_SOLVE_WHY") {
            let by_band = |y: &[f64]| -> (f64, Vec<f64>) {
                let (total, _, cells) = layer.evaluate(y);
                let bands: Vec<f64> = cells
                    .iter()
                    .enumerate()
                    .map(|(bi, ds)| {
                        ds.iter()
                            .enumerate()
                            .map(|(w, &d)| {
                                let over = (d - layer.tol[bi][w]).max(0.0);
                                let under = if layer.oneway[bi][w] {
                                    0.0
                                } else {
                                    (-d - layer.tol_under[bi][w]).max(0.0)
                                };
                                layer.weight[bi][w] * (robust(over) + robust(under))
                            })
                            .sum()
                    })
                    .collect();
                (total, bands)
            };
            let (t1, b1) = by_band(&solution);
            for (i, lever) in layer.levers.iter().enumerate() {
                let name = format!("{lever:?}");
                if !why.split(';').any(|w| w == name) {
                    continue;
                }
                let mut back = solution.clone();
                back[i] = 0.0f64.clamp(layer.lo[i], layer.hi[i]);
                let (t2, b2) = by_band(&back);
                let mut rows: Vec<(usize, f64)> =
                    b2.iter().zip(&b1).map(|(a, b)| a - b).enumerate().collect();
                rows.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
                println!(
                    "    {name} at {:+.1} dB, back to none: objective {:+.0} ({:+.0} the bands, {:+.0} the rest); {}",
                    solution[i],
                    t2 - t1,
                    b2.iter().sum::<f64>() - b1.iter().sum::<f64>(),
                    (t2 - b2.iter().sum::<f64>()) - (t1 - b1.iter().sum::<f64>()),
                    rows.iter()
                        .take(8)
                        .map(|(bi, d)| format!(
                            "{:.0}-{:.0} Hz {d:+.0}",
                            layer.bands[*bi].lo, layer.bands[*bi].hi
                        ))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
        }
        let moved = solution.iter().filter(|v| v.abs() >= 0.3).count();
        println!(
            "  layer {}: {moved} of {} levers moved, objective {before:.0} -> {after:.0}, compared at {match0:+.1} dB, the body's loudness match {body0:+.1} -> {matched:+.1} dB",
            t.layer,
            layer.levers.len()
        );
        if let Some(c) = &layer.tick {
            let (g0, g1) = (1.0, 10f64.powf(solution[c.lever] / 20.0));
            println!(
                "    the strike's first {:.0} ms against the take's, from {TICK_CUT_HZ:.0} Hz by octaves (dB, before -> after, within): {}; the tick {:+.1} dB",
                ONSET_S * 1000.0,
                c.octaves
                    .iter()
                    .map(|o| format!(
                        "{:.0} Hz {:+.0} -> {:+.0} ({:.0})",
                        o.hz,
                        o.miss(g0, match0),
                        o.miss(g1, match0),
                        o.tol
                    ))
                    .collect::<Vec<_>>()
                    .join(", "),
                solution[c.lever]
            );
        }
        // The edits, applied to the patch and written as a hand would.
        for (lever, &dv) in layer.levers.iter().zip(&solution) {
            let dv = if let Lever::Table(n, k) = lever {
                if slot < 2 {
                    dv - hard_tables
                        .iter()
                        .find(|(nk, _)| *nk == (*n, *k))
                        .map_or(0.0, |h| h.1)
                } else {
                    dv
                }
            } else {
                dv
            };
            if dv.abs() < 0.3 {
                continue;
            }
            apply(&mut m, &mut x, slot, lever, dv, &mut edits);
            if let (Lever::Table(n, k), 2) = (lever, slot) {
                hard_tables.push(((*n, *k), dv));
            }
        }
        if slot < 2 {
            // The hardest's table changes given back to this reading where it has no lever for them.
            let have: Vec<(usize, usize)> = layer
                .levers
                .iter()
                .filter_map(|l| {
                    if let Lever::Table(n, k) = l {
                        Some((*n, *k))
                    } else {
                        None
                    }
                })
                .collect();
            for &((n, k), dv) in &hard_tables {
                if !have.contains(&(n, k)) {
                    apply(&mut m, &mut x, slot, &Lever::Table(n, k), -dv, &mut edits);
                }
            }
        }
        solved.push((t.layer, layer.levers.len(), moved));
    }
    write_named(out, "solved on its parts (twf_build::solve)", &x)?;
    write_metal(&out.join("metal.tsv"), &m)?;
    std::fs::write(out.join("edits.txt"), edits.join("\n") + "\n").map_err(|e| e.to_string())?;
    println!(
        "== {drum} solved: {} edits in {:.1} s -> {}",
        edits.len(),
        begun.elapsed().as_secs_f64(),
        out.display()
    );
    Ok(())
}

/// One lever's change `dv` (dB) applied to the metal or the settings, and its edit in
/// `drum_hand.py`'s words.
fn apply(
    m: &mut Metal,
    x: &mut [f64],
    slot: usize,
    lever: &Lever,
    dv: f64,
    edits: &mut Vec<String>,
) {
    match lever {
        Lever::Point(b, k) => {
            if slot == 2 {
                m.bands[*b].curve_db[*k] += dv;
            } else {
                m.softer[slot].curve_db[*b][*k] += dv;
            }
            edits.push(format!("band:{slot}:{b}:{k}={dv:.1}"));
        }
        Lever::Trim(idx) => {
            if slot == 2 {
                let mut trims = m.exact_trim_db.copied().unwrap_or([0.0; METAL_EXACT]);
                for &i in idx {
                    trims[i] += dv;
                }
                m.exact_trim_db = Some(Box::leak(Box::new(trims)));
            } else if let Some(tone) = m.softer[slot].tone {
                let mut tone: MetalTone = tone.clone();
                for &i in idx {
                    tone.exact_trim_db[i] += dv;
                }
                m.softer[slot].tone = Some(Box::leak(Box::new(tone)));
            } else {
                return;
            }
            for &i in idx {
                edits.push(format!("trim:{slot}:{i}={dv:.1}"));
            }
        }
        Lever::Table(n, k) => {
            if slot == 2 {
                let name = format!("t{n}o{k}_db");
                let i = index(&name);
                let to = (SETTINGS[i].axis.at(x[i]) + dv).min(0.0);
                x[i] = SETTINGS[i].axis.inverse(to);
                edits.push(format!("add:{name}={dv:.2}"));
            } else if let Some(tone) = m.softer[slot].tone {
                let mut tone: MetalTone = tone.clone();
                tone.tables_db[n - 1][k - 1] += dv;
                m.softer[slot].tone = Some(Box::leak(Box::new(tone)));
                edits.push(format!("sline:{slot}:{}:{}={dv:.2}", n - 1, k - 1));
            }
        }
        Lever::Tick => {
            let g = 10f64.powf(dv / 20.0);
            if slot == 2 {
                m.strike *= g;
            } else {
                m.softer[slot].strike *= g;
            }
            edits.push(format!("tick:{slot}={dv:.1}"));
        }
    }
}
