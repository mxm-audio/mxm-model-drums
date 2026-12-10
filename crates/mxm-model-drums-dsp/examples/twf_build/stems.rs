//! `stems`: a patch's parts rendered alone, each layer at its velocity, beside the whole (the
//! owner, 2026-10-22: "Is it possible to make the measurements and test more targeted"). The voice
//! is the sum of its parts — each metal band its own table under its own curve, every band drawing
//! its start whether it sounds or not; each drum table its overtones' sines under one envelope; the
//! tick; the rest of the voice — so what a level, a curve point or a decay would do is that part's
//! stem scaled, and the whole for any set of them a weighted sum: `tools/drum_cells.py` solves the
//! levels on the stems instead of rendering a try at a time.
//!
//! Each layer goes to `<out>/L<layer>/`: `whole.wav`, `rest.wav` (the voice without its tables and
//! metal), `tick.wav`, `band-B.wav` and `table-N-K.wav` (table `N`'s overtone `K`, from 1, as the
//! settings name them), rendered as the page renders, raw (5 ms of silence ahead, unscaled), at the
//! take's length to 10 s; a part that is silent is not written. `stems.json` says what each file is
//! and what it played: each band's edges, period, stretch and curve, so a curve's change is its
//! stem times the ratio of the two envelopes; each exact line's frequency as its band's table plays
//! it, so its share of its band is read from the band's stem; each table's level, overtones and
//! envelope; and the parts' sum against the whole.
//!
//! An exact line is not rendered alone: its trim changes its band's table, and the band's start,
//! picked where the table is calm (`calm_starts`), moved with it on most lines of the 18-inch tom's
//! mallet, so a render without the line less the band was two realisations of the band, 3 dB over
//! it (2026-10-22).

use super::*;
use mxm_model_drums_dsp::synth_kick::{
    METAL_BANDS, METAL_EXACT, METAL_EXACT_GONE_DB, METAL_KNOT_S, METAL_KNOTS, Metal, MetalTone,
    OVERTONES, TABLES, metal_period_s,
};

/// A curve point no band can be heard at, dB: a band rendered alone holds every other band here.
/// Its tables and their starts are as in the whole, which they do not depend on.
const SILENT_DB: f64 = -400.0;

/// The page's silence ahead of each render (`Voice::raw`), s.
const LEAD_S: f64 = 0.005;

/// Whether the parts are rendered (`--parts no`: the whole alone, which a note's check reads).
pub(crate) static PARTS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// A part's name, its kind and its render.
pub(super) type Part = (String, &'static str, Vec<f32>);

/// One layer rendered as the page renders it (`LEAD` samples of silence ahead, unscaled), the
/// whole and, with `parts`, each part alone: the rest of the voice, the tick, each metal band and
/// each table line, a silent one left out. Each part shares the whole's metal tables
/// (`SynthKick::sharing_metal`): only the curves and levels move between them.
pub(super) struct Rendered {
    pub whole: Vec<f32>,
    pub parts: Vec<Part>,
    pub lead: usize,
}

/// The patch's spec, its metal `m` where given (else the patch's), its softer readings at their
/// layers' velocities.
pub(super) fn spec_of(problem: &SynthProblem, x: &[f64], m: Option<&Metal>) -> SynthKickSpec {
    let mut spec = problem.spec(x);
    if let Some(m) = m {
        let mut softer = m.softer;
        for (s, v) in softer.iter_mut().zip(problem.velocities(x)) {
            if s.velocity > 0.0 {
                s.velocity = v;
            }
        }
        spec.metal = Metal {
            level: spec.metal.level,
            softer,
            ..*m
        };
    }
    spec
}

/// `t`'s layer of the patch `x` (its metal `m` where given) at velocity `v`, `seconds` long
/// (`Rendered`).
pub(super) fn render_layer(
    problem: &SynthProblem,
    x: &[f64],
    t: &Target,
    v: f64,
    seconds: f64,
    parts: bool,
    m: Option<Metal>,
) -> Rendered {
    let rate = f64::from(t.rate);
    let base = spec_of(problem, x, m.as_ref());
    let lead = (LEAD_S * rate) as usize;
    let voice = SynthKick::new(base, rate);
    let play = |spec: Option<SynthKickSpec>| -> Vec<f32> {
        let mut kick = match spec {
            Some(spec) => voice.sharing_metal(spec),
            None => voice.sharing_metal(base),
        };
        let mut y = vec![0.0f32; lead + (seconds * rate) as usize];
        kick.strike(v);
        kick.render(&mut y[lead..]);
        y
    };
    let whole = play(None);
    let mut out: Vec<Part> = Vec::new();
    let mut keep = |name: String, kind: &'static str, y: Vec<f32>| {
        if y.iter().any(|s| *s != 0.0) {
            out.push((name, kind, y));
        }
    };
    if parts {
        keep(
            "rest".into(),
            "rest",
            play(Some(without_tables(without_metal(base)))),
        );
        keep(
            "tick".into(),
            "tick",
            play(Some(metal_only(base, None, true))),
        );
        for b in 0..METAL_BANDS {
            keep(
                format!("band-{b}"),
                "band",
                play(Some(metal_only(base, Some(b), false))),
            );
        }
        let silent_metal = with_tables(metal_only(base, None, false), base);
        for n in 0..TABLES {
            for k in 0..OVERTONES {
                if base.tables[n].level <= 0.0 || base.tables[n].overtones[k].level <= 0.0 {
                    continue;
                }
                let mut spec = silent_metal;
                for (i, table) in spec.tables.iter_mut().enumerate() {
                    if i != n {
                        table.level = 0.0;
                    }
                }
                for (j, o) in spec.tables[n].overtones.iter_mut().enumerate() {
                    if j != k {
                        o.level = 0.0;
                    }
                }
                keep(
                    format!("table-{}-{}", n + 1, k + 1),
                    "table",
                    play(Some(spec)),
                );
            }
        }
    }
    Rendered {
        whole,
        parts: out,
        lead,
    }
}

/// The patch's parts at each layer of `problem`, as the module says.
pub(crate) fn write_stems(problem: &SynthProblem, x: &[f64], out: &Path) -> Result<(), String> {
    let at = problem.velocities(x);
    let signs = signs_for(problem, x);
    let mut layers = Vec::new();
    for (t, sign) in problem.targets.iter().zip(&signs) {
        let begun = std::time::Instant::now();
        let seconds = t.first.duration_s().clamp(1.0, 10.0);
        let v = at[t.slot];
        let base = problem.spec(x);
        let dir = out.join(format!("L{}", t.layer));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let rendered = PARTS.get().copied().unwrap_or(true);
        let Rendered { whole, parts, .. } = render_layer(problem, x, t, v, seconds, rendered, None);
        // The parts against the whole.
        let mut sum = if rendered {
            vec![0.0f64; whole.len()]
        } else {
            whole.iter().map(|&s| f64::from(s)).collect()
        };
        for (_, _, y) in &parts {
            for (s, v) in sum.iter_mut().zip(y) {
                *s += f64::from(*v);
            }
        }
        let peak = whole.iter().fold(0.0f64, |p, s| p.max(f64::from(s.abs())));
        let miss = whole
            .iter()
            .zip(&sum)
            .fold(0.0f64, |p, (w, s)| p.max((f64::from(*w) - s).abs()));
        let miss_db = 20.0 * (miss / peak.max(1e-30)).max(1e-30).log10();
        let write = |name: &str, y: &[f32]| {
            mxm_audio_file::write(
                dir.join(format!("{name}.wav")),
                y,
                1,
                t.rate,
                mxm_audio_file::Target::WavFloat32,
            )
            .map_err(|e| format!("{e:?}"))
        };
        write("whole", &whole)?;
        for (name, _, y) in &parts {
            write(name, y)?;
        }
        let secs = begun.elapsed().as_secs_f64();
        if rendered {
            println!(
                "layer {} (velocity {v:.3}): {} parts, their sum {miss_db:.1} dB from the whole's peak, {secs:.1} s",
                t.layer,
                parts.len(),
            );
        } else {
            println!(
                "layer {} (velocity {v:.3}): the whole, {secs:.1} s",
                t.layer
            );
        }
        let names: Vec<String> = parts
            .iter()
            .map(|(name, kind, _)| format!("{{\"name\": \"{name}\", \"kind\": \"{kind}\"}}"))
            .collect();
        layers.push(format!(
            "{{\"layer\": {}, \"slot\": {}, \"velocity\": {v}, \"rate\": {}, \"seconds\": {seconds}, \"lead_s\": {LEAD_S}, \"sign\": {sign}, \"files\": [{}], \"sum_db\": {miss_db:.1}, \"render_s\": {secs:.2},\n \"parts\": [{}],\n \"metal\": {},\n \"tables\": [{}]}}",
            t.layer,
            t.slot,
            t.rate,
            t.files
                .iter()
                .map(|f| format!("\"{}\"", f.display().to_string().replace('\\', "/")))
                .collect::<Vec<_>>()
                .join(", "),
            names.join(", "),
            metal_json(&base.metal, t.slot, v),
            tables_json(&base, t.slot, v),
        ));
    }
    std::fs::write(
        out.join("stems.json"),
        format!(
            "{{\"drum\": \"{}\", \"knot_s\": {:?}, \"layers\": [\n{}\n]}}\n",
            problem.drum,
            METAL_KNOT_S,
            layers.join(",\n")
        ),
    )
    .map_err(|e| e.to_string())?;
    println!("-> {}", out.display());
    Ok(())
}

/// What the metal plays struck at `v`, reading `slot`'s: each band's edges, table period, stretch
/// and curve; the tick; and the exact lines of the reading's tone, each at the frequency its band's
/// table plays it (`band_tables` puts a line in its nearest bin of the period).
fn metal_json(m: &Metal, slot: usize, v: f64) -> String {
    let played = m.at_velocity(v);
    let bands: Vec<String> = (0..METAL_BANDS)
        .map(|b| {
            let (lo, hi) = m.edges(b);
            format!(
                "{{\"lo\": {lo}, \"hi\": {hi}, \"period_s\": {}, \"stretch\": {}, \"curve_db\": {:?}}}",
                metal_period_s(b),
                played.bands[b].stretch,
                played.bands[b].curve_db,
            )
        })
        .collect();
    let tone = reading_tone(m, slot);
    let lines: Vec<String> = (0..METAL_EXACT)
        .filter(|&i| tone.exact_hz[i] > 0.0 && tone.exact_trim_db[i] > METAL_EXACT_GONE_DB)
        .filter_map(|i| {
            let hz = tone.exact_hz[i];
            let b = (0..METAL_BANDS).find(|&b| {
                let (lo, hi) = m.edges(b);
                hz >= lo && hz < hi
            })?;
            let period = metal_period_s(b);
            let plays = (hz * period).round().max(1.0) / period * m.rate;
            Some(format!(
                "{{\"index\": {i}, \"hz\": {hz}, \"plays_hz\": {plays}, \"band\": {b}, \"db\": {}, \"trim_db\": {}}}",
                tone.exact_db[i], tone.exact_trim_db[i]
            ))
        })
        .collect();
    format!(
        "{{\"level\": {}, \"rate\": {}, \"tick\": {}, \"tick_s\": {}, \"rattle\": [{}, {}, {}],\n  \"bands\": [{}],\n  \"lines\": [{}]}}",
        m.level,
        m.rate,
        played.strike,
        m.strike_s,
        played.rattle.rate_hz,
        played.rattle.jump_db,
        played.rattle.relax_s,
        bands.join(", "),
        lines.join(", "),
    )
}

/// Each drum table as struck at `v`, reading `slot`'s: its level against the patch's (the
/// reading's), its pitch, its overtones' frequencies, levels and the reading's moves of them
/// (`MetalTone::tables_db`), and its envelope's settings, its T60s by the reading's factor.
fn tables_json(spec: &SynthKickSpec, slot: usize, v: f64) -> String {
    let readings = spec.metal.tables_at(v);
    let lines = spec
        .metal
        .softer
        .get(slot)
        .and_then(|s| s.tone)
        .map_or([[0.0; OVERTONES]; TABLES], |t| t.tables_db);
    (0..TABLES)
        .filter(|&n| spec.tables[n].level > 0.0)
        .map(|n| {
            let t = &spec.tables[n];
            let (db, decay) = readings[n];
            let step = t.step.clamp(1e-4, 1.0);
            let overtones: Vec<String> = (0..OVERTONES)
                .filter(|&k| t.overtones[k].level > 0.0)
                .map(|k| {
                    let o = &t.overtones[k];
                    format!(
                        "{{\"k\": {}, \"hz\": {}, \"level\": {}, \"reading_db\": {}}}",
                        k + 1,
                        (o.ratio / step).round().max(1.0) * t.hz * step,
                        o.level,
                        lines[n][k]
                    )
                })
                .collect();
            format!(
                "{{\"n\": {}, \"level\": {}, \"reading_db\": {db}, \"decay\": {decay}, \"hz\": {}, \"t60_s\": {}, \"tail\": {}, \"tail_s\": {}, \"attack_s\": {}, \"swell\": {}, \"overtones\": [{}]}}",
                n + 1,
                t.level,
                t.hz,
                t.t60_s,
                t.tail,
                t.tail_s,
                t.attack_s,
                t.swell,
                overtones.join(", ")
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The spec without its drum tables.
pub(super) fn without_tables(mut spec: SynthKickSpec) -> SynthKickSpec {
    for table in &mut spec.tables {
        table.level = 0.0;
    }
    spec
}

/// `spec` with `from`'s drum tables.
fn with_tables(spec: SynthKickSpec, from: SynthKickSpec) -> SynthKickSpec {
    SynthKickSpec {
        tables: from.tables,
        ..spec
    }
}

/// The spec without its metal.
fn without_metal(mut spec: SynthKickSpec) -> SynthKickSpec {
    spec.metal.level = 0.0;
    spec
}

/// The spec's metal alone, its tables and the rest of the voice off: only band `band` sounding
/// (none, `None`), and the tick only with `tick`. The metal stays on, so a softer reading's tables,
/// put back with `with_tables`, keep their levels, decays and lines.
pub(super) fn metal_only(spec: SynthKickSpec, band: Option<usize>, tick: bool) -> SynthKickSpec {
    let mut spec = without_tables(silenced(spec));
    let m = &mut spec.metal;
    for (b, mb) in m.bands.iter_mut().enumerate() {
        if Some(b) != band {
            mb.curve_db = [SILENT_DB; METAL_KNOTS];
        }
    }
    for s in &mut m.softer {
        for (b, curve) in s.curve_db.iter_mut().enumerate() {
            if Some(b) != band {
                *curve = [SILENT_DB; METAL_KNOTS];
            }
        }
        if !tick {
            s.strike = 0.0;
        }
    }
    if !tick {
        m.strike = 0.0;
    }
    spec
}

/// The voice's sections other than its tables and metal, off.
fn silenced(mut spec: SynthKickSpec) -> SynthKickSpec {
    spec.body.level = 0.0;
    spec.second.level = 0.0;
    for p in &mut spec.partials.partials {
        p.level = 0.0;
    }
    spec.click.level = 0.0;
    spec.noise.level = 0.0;
    spec.noise2.level = 0.0;
    spec.bank.level = 0.0;
    spec
}

/// The tone reading `slot` plays: the softest's and the middle's own, else the hardest's.
pub(super) fn reading_tone(m: &Metal, slot: usize) -> MetalTone {
    match m.softer.get(slot).and_then(|s| s.tone) {
        Some(tone) => tone.clone(),
        None => MetalTone {
            exact_hz: m.exact_hz,
            exact_db: m.exact_db,
            exact_trim_db: m.exact_trim_db.copied().unwrap_or([0.0; METAL_EXACT]),
            ..MetalTone::default()
        },
    }
}
