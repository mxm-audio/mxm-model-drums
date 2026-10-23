//! `build`: a TWF patch made from a recorded drum's layers with no hand step before the fine-tuning
//! (`plans/plan-synth-snare.md` §3; the owner, 2026-10-08: "analyse a sound and then generate the
//! waveforms, the filters the envelopes, the noise etc. automatically. ANd then finetune it too").
//! Included by `model_drums_kick_synth_fit` (`#[path]`), whose settings, renders and ruler it uses.
//!
//! 1. **Read** the hardest layer's first take into lines (`read_lines`, the strongest line leading).
//! 2. **Group** the lines into tables by their life: contiguous runs of their T60s, in logarithm,
//!    weighted by energy, split where the weighted spread is least (`group_by_life`). One to four
//!    tables are each built, given a short pass of the step method (`coarse_settings`) and judged,
//!    and the closest kept: a drum gets the tables it needs.
//! 3. **Each table** from its lines (`put_table`): its pitch the strongest line's, the others as
//!    ratios, each line's level and phase at the strike; the two-stage envelope of the group's
//!    summed power (`group_envelope`), and a low-pass whose corner moves so higher lines die faster
//!    (`group_lowpass`); the lead's glide.
//! 4. **The animated filter** fitted to what the lines leave (`fit_bank`, from the remainder's own
//!    peaks, its course fixed or measured, the law's times held while the contact comes in).
//! 5. **Fine-tune** by the step method on the hardest layer, every setting the patch uses
//!    (`live_settings`), then the softest strike's controls on the soft and middle layers; the
//!    settings after the current one tried ahead on the machine's cores (`steps_ahead`), with
//!    the step method's result exactly.
//!
//! What it reads from a recording is a start for the fine-tuning, never a curve that ships
//! (`docs/adding-a-drum-model.md` §1). Its patches stay local.

use super::*;

mod metal;
mod solve;
mod stems;
pub(super) use metal::{build_metal, read_metal_file};
use mxm_listening::compare::Comparison;
use mxm_model_drums_dsp::synth_kick::BANK_OFF_DB;
pub(super) use solve::solve_patch;
pub(super) use stems::{PARTS as STEM_PARTS, write_stems};

/// The lines a build read before (`--lines FILE`, the `lines.tsv` a build writes beside its patch):
/// reading them again costs minutes, and the steps after it are what is being worked on.
pub(super) static LINES: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// The metal build's levels solved on its parts after it (`build --solve yes`, `solve::solve_patch`):
/// the levels stay as read, the meet skipped, and the listener's judgements of the build as read and
/// built are skipped, the solve judging instead.
pub(super) static SOLVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// The lines as read, one a row (`hz amp t60 phase attack`), the lead first; a `glide k tau` row when
/// the lead glides.
fn write_lines_file(path: &Path, lines: &Lines) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut text = String::from("# hz\tamp\tt60\tphase\tattack\n");
    if let Some((k, tau)) = lines.glide {
        text.push_str(&format!("glide\t{k}\t{tau}\n"));
    }
    for l in &lines.laws {
        text.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\n",
            l.hz, l.amp, l.t60, l.phase, l.attack
        ));
    }
    std::fs::write(path, text).map_err(|e| e.to_string())
}

fn read_lines_file(path: &Path) -> Result<Lines, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut lines = Lines {
        laws: Vec::new(),
        glide: None,
    };
    for row in text
        .lines()
        .filter(|r| !r.starts_with('#') && !r.trim().is_empty())
    {
        let f: Vec<&str> = row.split('\t').collect();
        let num = |i: usize| -> Result<f64, String> {
            f.get(i)
                .and_then(|v| v.trim().parse().ok())
                .ok_or_else(|| format!("{}: a bad row: {row}", path.display()))
        };
        if f[0] == "glide" {
            lines.glide = Some((num(1)?, num(2)?));
        } else {
            lines.laws.push(LineLaw {
                hz: num(0)?,
                amp: num(1)?,
                t60: num(2)?,
                phase: num(3)?,
                attack: num(4)?,
            });
        }
    }
    Ok(lines)
}

/// The animated filter's first try takes its course from the remainder (`--course measured`).
pub(super) static MEASURED_COURSE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// The animated filter is fitted to what the tables leave (`--remainder tables`), not to what the
/// lines leave.
pub(super) static FROM_TABLES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// The lines as read, summed in the take's units, `fit_lines`' own law: each line's level at the
/// strike, its rise, its fall and its phase, the lead gliding.
fn lines_sound(laws: &[LineLaw], glide: Option<(f64, f64)>, rate: f64, n: usize) -> Vec<f64> {
    use std::f64::consts::TAU;
    let mut y = vec![0.0; n];
    for (i, l) in laws.iter().enumerate() {
        let g = if i == 0 { glide } else { None };
        for (j, v) in y.iter_mut().enumerate() {
            let t = j as f64 / rate;
            let rise = if l.attack > 0.0 {
                (t / l.attack).min(1.0)
            } else {
                1.0
            };
            let after = (t - l.attack).max(0.0);
            let travelled = match g {
                Some((k, tau)) => l.hz * (t + k * tau * (1.0 - (-t / tau).exp())),
                None => l.hz * t,
            };
            *v +=
                l.amp * rise * 10f64.powf(-3.0 * after / l.t60) * (TAU * travelled + l.phase).sin();
        }
    }
    y
}

/// The tables' low-pass resonance: the patch's own default, a plain two-pole low-pass.
const LP_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// A TWF patch by setting name: what `SynthProblem::spec` reads back — the tables, the animated
/// filter, the click, the softest strike's controls and the recording's low cut — with every older
/// section off and the editor's controls neutral (their starts).
pub(super) fn named_of(p: &SynthKickSpec) -> Vec<(String, f64)> {
    let db = |l: f64| if l > 0.0 { 20.0 * l.log10() } else { OFF_DB };
    let mut v: Vec<(String, f64)> = Vec::new();
    let mut set = |n: &str, value: f64| v.push((n.to_string(), value));
    for n in ["body_db", "second_db", "noise_db", "noise2_db"] {
        set(n, OFF_DB);
    }
    for k in 1..=PARTIALS {
        set(&format!("p{k}_db"), OFF_DB);
    }
    let c = &p.click;
    set("click_db", db(c.level));
    set("click_hz", c.hz);
    set("click_q", c.q);
    set("click_ms", 1000.0 * c.t60_s);
    set("vel.click", c.vel_level);
    set("vel.click_hz", c.vel_hz);
    set("metal_db", db(p.metal.level));
    let b = &p.bank;
    set("bank_db", db(b.level));
    set("broad_db", b.broad.level_db);
    set("broad_slope", b.broad.slope_db);
    set("broad_curve", b.broad.curve_db);
    set("broad_rise_ms", 1000.0 * b.broad.rise_s);
    set("broad_s", b.broad.t60_s);
    set("broad_tail", b.broad.tail);
    set("broad_tail_s", b.broad.tail_s);
    set("broad_tilt", b.broad.tilt_db);
    set("broad_tilt_ms", 1000.0 * b.broad.tilt_s);
    set("contact_rise_ms", 1000.0 * b.contact.rise_s);
    for k in 0..MAX_BANDS {
        set(&format!("c{k}_db"), b.contact.level_db[k]);
        set(&format!("c{k}_ms"), 1000.0 * b.contact.t60_s[k]);
    }
    for (k, r) in b.rings.iter().enumerate() {
        let r_ = |n: &str| format!("r{}_{n}", k + 1);
        set(&r_("db"), r.level_db);
        set(&r_("from_hz"), r.from_hz);
        set(&r_("to_hz"), r.to_hz);
        set(&r_("move_s"), r.move_s);
        set(&r_("q"), r.q);
        set(&r_("rise_ms"), 1000.0 * r.rise_s);
        set(&r_("s"), r.t60_s);
        set(&r_("tail"), r.tail);
        set(&r_("tail_s"), r.tail_s);
    }
    let w = &b.wires;
    set("wires_db", w.band.level_db);
    set("wires_slope", w.band.slope_db);
    set("wires_curve", w.band.curve_db);
    set("wires_delay_ms", 1000.0 * w.delay_s);
    set("wires_rise_ms", 1000.0 * w.band.rise_s);
    set("wires_s", w.band.t60_s);
    set("wires_tail", w.band.tail);
    set("wires_tail_s", w.band.tail_s);
    set("wires_tilt", w.band.tilt_db);
    set("wires_tilt_ms", 1000.0 * w.band.tilt_s);
    for (n, t) in p.tables.iter().enumerate() {
        let t_ = |k: &str| format!("t{}_{k}", n + 1);
        set(&t_("db"), db(t.level));
        set(&t_("hz"), t.hz);
        set(&t_("den"), 1.0 / t.step);
        set(&t_("drop"), t.drop);
        set(&t_("drop_ms"), 1000.0 * t.drop_s);
        set(&t_("drop2"), t.drop2);
        set(&t_("drop2_ms"), 1000.0 * t.drop2_s);
        set(&t_("attack_ms"), 1000.0 * t.attack_s);
        set(&t_("swell"), t.swell);
        set(&t_("s"), t.t60_s);
        set(&t_("tail"), t.tail);
        set(&t_("tail_s"), t.tail_s);
        set(&t_("lp_from"), t.lp_from_hz);
        set(&t_("lp_to"), t.lp_to_hz);
        set(&t_("lp_ms"), 1000.0 * t.lp_s);
        set(&t_("q"), t.q);
        for (k, o) in t.overtones.iter().enumerate() {
            let o_ = |m: &str| format!("t{}o{}_{m}", n + 1, k + 1);
            set(&o_("ratio"), o.ratio);
            set(&o_("db"), db(o.level));
            set(&o_("phase"), o.phase);
        }
    }
    let s = &p.velocity;
    set("vs_tune", s.tune);
    for i in 0..TABLES {
        set(&format!("vs_mix{}_db", i + 1), s.mix_db[i]);
        set(&format!("vs_decay{}", i + 1), s.decay[i]);
    }
    set("vs_pitch_depth", s.pitch_depth);
    set("vs_pitch_time", s.pitch_time);
    set("vs_attack", s.attack);
    set("vs_click_db", s.click_db);
    set("vs_noise_db", s.noise_db);
    set("vs_noise_decay", s.noise_decay);
    set("vs_tone", s.tone);
    set("vs_wires_db", s.wires_db);
    set("vs_wires_decay", s.wires_decay);
    set("vs_wires_delay", s.wires_delay);
    let m = &p.middle;
    set("vm_velocity", m.velocity);
    let s = &m.controls;
    set("vm_tune", s.tune);
    for i in 0..TABLES {
        set(&format!("vm_mix{}_db", i + 1), s.mix_db[i]);
        set(&format!("vm_decay{}", i + 1), s.decay[i]);
    }
    set("vm_pitch_depth", s.pitch_depth);
    set("vm_pitch_time", s.pitch_time);
    set("vm_attack", s.attack);
    set("vm_click_db", s.click_db);
    set("vm_noise_db", s.noise_db);
    set("vm_noise_decay", s.noise_decay);
    set("vm_tone", s.tone);
    set("vm_wires_db", s.wires_db);
    set("vm_wires_decay", s.wires_decay);
    set("vm_wires_delay", s.wires_delay);
    set("low_cut_hz", p.low_cut_hz);
    v
}

/// A TWF patch as the fit's setting, every other setting at its start; says which values its axes
/// could not hold.
pub(super) fn x_of(p: &SynthKickSpec) -> Vec<f64> {
    let mut x: Vec<f64> = SETTINGS.iter().map(|s| s.axis.inverse(s.start)).collect();
    for (name, value) in named_of(p) {
        let i = index(&name);
        x[i] = SETTINGS[i].axis.inverse(value);
        let back = SETTINGS[i].axis.at(x[i]);
        if (back - value).abs() > 1e-6 * value.abs().max(1.0) {
            println!("  {name}: {value} lies outside its axis, held at {back}");
        }
    }
    x
}

/// The setting by name in `dir/fit-named.tsv`, `saved`'s format.
pub(super) fn write_named(dir: &Path, header: &str, x: &[f64]) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut named = format!("# {header}\n");
    for (i, setting) in SETTINGS.iter().enumerate() {
        named.push_str(&format!(
            "{}\t{}\n",
            setting.axis.name,
            setting.axis.at(x[i])
        ));
    }
    let path = dir.join("fit-named.tsv");
    std::fs::write(&path, named).map_err(|e| e.to_string())?;
    if let Some(m) = METAL.get() {
        metal::write_metal(&dir.join("metal.tsv"), m)?;
    }
    Ok(path)
}

/// The fast loop's count: the listener's audible differences beyond the takes' spread, by the
/// fast loop's rules (`fast_loop`: the parts counted, the room, the focus and the kit's bleed).
fn established(c: &Comparison) -> usize {
    let counted = |part: &str| PARTS.get().is_none_or(|p| p.iter().any(|q| q == part));
    c.audible()
        .filter(|f| {
            counted(f.part) && !in_room(f.id, f.window_ms) && in_focus(f.band_hz, f.window_ms)
        })
        .filter(|f| !(bleed(f) && f.candidate <= f.reference))
        .count()
}

/// `established`, a flip of one mode reading to another (`mode_flip`) and the readings taken at a
/// flipped rest pitch counted once: how many differences remain when a near tie between two modes
/// counts as the one difference it is.
fn established_once(c: &Comparison) -> usize {
    let counted = |part: &str| PARTS.get().is_none_or(|p| p.iter().any(|q| q == part));
    let mut flipped = false;
    c.audible()
        .filter(|f| {
            counted(f.part) && !in_room(f.id, f.window_ms) && in_focus(f.band_hz, f.window_ms)
        })
        .filter(|f| !(bleed(f) && f.candidate <= f.reference))
        .filter(|f| {
            let at_rest =
                mxm_listening::compare::AT_REST_PITCH.contains(&f.id) && f.detail.is_some();
            if !(mode_flip(f) || at_rest) {
                return true;
            }
            !std::mem::replace(&mut flipped, true)
        })
        .count()
}

/// The loss, and each layer's established differences: as the listener counts them, and with a
/// mode flip counted once (`established_once`).
pub(super) fn judge_both<V: Voice>(voice: &V, x: &[f64]) -> (f64, Vec<(u32, usize, usize)>) {
    let signs = signs_for(voice, x);
    let (loss, comparisons) = evaluate(voice, x, &signs, true);
    let counts = voice
        .targets()
        .iter()
        .zip(&comparisons)
        .map(|(t, c)| {
            (
                t.layer,
                c.as_ref().map_or(usize::MAX, established),
                c.as_ref().map_or(usize::MAX, established_once),
            )
        })
        .collect();
    (loss, counts)
}

/// A voice judged on a run of its layers: the same settings and renders, fewer targets.
struct Layers<'a> {
    voice: &'a SynthProblem,
    targets: &'a [Target],
}

impl Voice for Layers<'_> {
    fn dims(&self) -> usize {
        self.voice.dims()
    }

    fn index_of(&self, name: &str) -> Option<usize> {
        self.voice.index_of(name)
    }

    fn axis_of(&self, i: usize) -> Axis {
        self.voice.axis_of(i)
    }

    fn targets(&self) -> &[Target] {
        self.targets
    }

    fn velocity(&self, x: &[f64], point: usize, slot: usize) -> f64 {
        self.voice.velocity(x, point, slot)
    }

    fn room_gain(&self, x: &[f64]) -> f64 {
        self.voice.room_gain(x)
    }

    fn raw(&self, x: &[f64], point: usize, velocity: f64, rate: f64, seconds: f64) -> Vec<f32> {
        self.voice.raw(x, point, velocity, rate, seconds)
    }

    fn label(&self, t: &Target) -> String {
        self.voice.label(t)
    }

    fn map_velocities_quiet(&self, x: &mut [f64]) {
        self.voice.map_velocities_quiet(x);
    }
}

/// The loss and each layer's established differences.
pub(super) fn judge<V: Voice>(voice: &V, x: &[f64]) -> (f64, Vec<(u32, usize)>) {
    let signs = signs_for(voice, x);
    let (loss, comparisons) = evaluate(voice, x, &signs, true);
    let counts = voice
        .targets()
        .iter()
        .zip(&comparisons)
        .map(|(t, c)| (t.layer, c.as_ref().map_or(usize::MAX, established)))
        .collect();
    (loss, counts)
}

fn counts_line(counts: &[(u32, usize)]) -> String {
    counts
        .iter()
        .map(|(layer, n)| format!("L{layer} {n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A line's weight in a group: its energy, `A²·T60`, against the strongest line's level. Weighted by
/// level in decibels instead, a line 30 dB down counted half as much as the strongest, and the kick's
/// long ring took a 5.9 s envelope from its faint lines (Virtuosity's hard hit, 84 established
/// differences before fine-tuning).
fn weight(l: &LineLaw, strongest: f64) -> f64 {
    ((l.amp / strongest).powi(2) * l.t60).max(1e-9)
}

/// The lines split into `tables` groups that live alike: sorted by T60, cut into contiguous runs so
/// the energy-weighted spread of their log T60s is least (by dynamic programming, exact). Each group's
/// lines strongest first.
fn group_by_life(laws: &[LineLaw], tables: usize) -> Vec<Vec<usize>> {
    let strongest = laws.iter().map(|l| l.amp).fold(0.0, f64::max);
    let mut order: Vec<usize> = (0..laws.len()).collect();
    order.sort_by(|&a, &b| laws[a].t60.total_cmp(&laws[b].t60));
    let n = order.len();
    let k = tables.min(n).max(1);
    // The spread of a run, order[i..j].
    let spread = |i: usize, j: usize| {
        let (mut w, mut m) = (0.0, 0.0);
        for &o in &order[i..j] {
            let (wo, v) = (weight(&laws[o], strongest), laws[o].t60.ln());
            w += wo;
            m += wo * v;
        }
        let m = m / w;
        order[i..j]
            .iter()
            .map(|&o| weight(&laws[o], strongest) * (laws[o].t60.ln() - m).powi(2))
            .sum::<f64>()
    };
    // best[g][j]: the least spread of order[..j] in g runs; cut[g][j]: where its last run starts.
    let mut best = vec![vec![f64::INFINITY; n + 1]; k + 1];
    let mut cut = vec![vec![0usize; n + 1]; k + 1];
    best[0][0] = 0.0;
    for g in 1..=k {
        for j in g..=n {
            for i in (g - 1)..j {
                let s = best[g - 1][i] + spread(i, j);
                if s < best[g][j] {
                    best[g][j] = s;
                    cut[g][j] = i;
                }
            }
        }
    }
    let mut groups = Vec::new();
    let mut j = n;
    for g in (1..=k).rev() {
        let i = cut[g][j];
        let mut run: Vec<usize> = order[i..j].to_vec();
        run.sort_by(|&a, &b| laws[b].amp.total_cmp(&laws[a].amp));
        groups.push(run);
        j = i;
    }
    groups.reverse();
    groups
}

/// A two-pole low-pass's gain at `f` with its corner at `c`, dB.
fn lowpass_db(f: f64, c: f64) -> f64 {
    let x = f / c;
    -10.0 * ((1.0 - x * x).powi(2) + (x / LP_Q).powi(2)).log10()
}

/// The moving corner, `c(t) = c₁·(c₀/c₁)^(e^(−t/τ))`, as the voice moves it.
fn corner(c0: f64, c1: f64, tau: f64, t: f64) -> f64 {
    c1 * (c0 / c1).powf((-t / tau).exp())
}

/// The voice's two-stage fall in dB, `(1 − a)·10^(−3t/T₁) + a·10^(−3t/T₂)`.
fn stages_db(t: f64, t1: f64, a: f64, t2: f64) -> f64 {
    20.0 * ((1.0 - a) * 10f64.powf(-3.0 * t / t1) + a * 10f64.powf(-3.0 * t / t2))
        .max(1e-12)
        .log10()
}

/// A group's envelope `(T₁, a, T₂)`, the voice's two-stage fall fitted to the group's summed power
/// (each line `A²·10^(−6t/T60)`) from 1 ms until it is 60 dB down: how the group dies as a whole, a
/// fast fall after the strike and what hangs on (the hand-tuned kick's tables hang on with shares of
/// 0.2–0.4).
fn group_envelope(members: &[LineLaw]) -> (f64, f64, f64) {
    let power = |t: f64| {
        members
            .iter()
            .map(|l| l.amp * l.amp * 10f64.powf(-6.0 * t / l.t60))
            .sum::<f64>()
    };
    let at_strike = power(0.0);
    let times: Vec<f64> = (0..)
        .map(|j| 0.001 * 1.15f64.powi(j))
        .take_while(|&t| t <= 3.0 && power(t) > 1e-6 * at_strike)
        .collect();
    let lead_t60 = members[0].t60;
    let longest = members.iter().map(|l| l.t60).fold(0.0, f64::max);
    if members.len() < 2 || times.len() < 4 {
        return (lead_t60, 0.0, longest.max(0.05));
    }
    let target: Vec<f64> = times
        .iter()
        .map(|&t| 10.0 * (power(t) / at_strike).log10())
        .collect();
    let decode = |u: &[f64]| {
        (
            0.02 * 400f64.powf(u[0]),
            u[1].clamp(0.0, 1.0),
            0.05 * 160f64.powf(u[2]),
        )
    };
    let residuals = |u: &[f64]| -> Vec<f64> {
        let (t1, a, t2) = decode(u);
        times
            .iter()
            .zip(&target)
            .map(|(&t, &y)| stages_db(t, t1, a, t2) - y)
            .collect()
    };
    let start = [
        ((lead_t60 / 0.02).ln() / 400f64.ln()).clamp(0.0, 1.0),
        0.1,
        ((longest.max(0.05) / 0.05).ln() / 160f64.ln()).clamp(0.0, 1.0),
    ];
    decode(&fewest_squares(&residuals, &start, 200))
}

/// A moving low-pass over a group's envelope, `(corner from, corner to, its time s)`: least squares
/// on how each line falls over its own life against the envelope, energy-weighted, so a higher line
/// dying faster than the group is the corner closing over it. The corner starts at twice the
/// highest line, so the strike sounds every line as read, and never closes below the strongest line
/// (left free, it sank below the lines and the levels undone at the strike went wrong).
fn group_lowpass(members: &[LineLaw], envelope: (f64, f64, f64)) -> (f64, f64, f64) {
    let open = (20_000.0, 20_000.0, 0.1);
    if members.len() < 2 {
        return open;
    }
    let strongest = members.iter().map(|l| l.amp).fold(0.0, f64::max);
    let w_top = members
        .iter()
        .map(|l| weight(l, strongest))
        .fold(0.0, f64::max);
    let f_max = members.iter().map(|l| l.hz).fold(0.0, f64::max);
    let from_floor = (2.0 * f_max).min(20_000.0);
    let to_floor = (1.2 * members[0].hz).min(from_floor);
    let decode = |u: &[f64]| {
        (
            from_floor * (20_000.0 / from_floor).powf(u[0]),
            to_floor * (20_000.0 / to_floor).powf(u[1]),
            0.001 * 5000f64.powf(u[2]),
        )
    };
    let (t1, a, t2) = envelope;
    const SHARES: [f64; 7] = [0.05, 0.1, 0.2, 0.35, 0.5, 0.75, 1.0];
    let residuals = |u: &[f64]| -> Vec<f64> {
        let (c0, c1, tau) = decode(u);
        let mut r = Vec::new();
        for l in members {
            let w = (weight(l, strongest) / w_top).sqrt();
            let at_strike = lowpass_db(l.hz, c0);
            for share in SHARES {
                let t = (share * l.t60).min(2.0);
                let model =
                    stages_db(t, t1, a, t2) + lowpass_db(l.hz, corner(c0, c1, tau, t)) - at_strike;
                r.push(w * (model + 60.0 * t / l.t60));
            }
        }
        r
    };
    // From a corner that does not move: the low-pass enters only where it helps.
    let still = ((from_floor / to_floor).ln() / (20_000.0 / to_floor).ln()).clamp(0.0, 1.0);
    let u = fewest_squares(&residuals, &[0.0, still, 0.5], 200);
    decode(&u)
}

/// A group of lines as its table holds them.
struct Group {
    /// Strongest first, at most a table's overtones.
    lines: Vec<LineLaw>,
    /// Each line's level and phase at the strike with the low-pass's gain and lag at its first
    /// corner undone, so the table sounds each line as the take held it.
    undone: Vec<(f64, f64)>,
    /// The loudest of them.
    top: f64,
    /// `group_envelope`.
    t60: f64,
    tail: f64,
    tail_s: f64,
    /// `group_lowpass`.
    c0: f64,
    c1: f64,
    tau: f64,
}

fn group_of(members: &[LineLaw]) -> Group {
    let lines: Vec<LineLaw> = members.iter().copied().take(OVERTONES).collect();
    let (t60, tail, tail_s) = group_envelope(&lines);
    let (c0, c1, tau) = group_lowpass(&lines, (t60, tail, tail_s));
    let undone: Vec<(f64, f64)> = lines
        .iter()
        .map(|l| {
            let x = l.hz / c0;
            let lag = (x / LP_Q).atan2(1.0 - x * x);
            (
                l.amp / 10f64.powf(lowpass_db(l.hz, c0) / 20.0),
                l.phase + lag,
            )
        })
        .collect();
    let top = undone.iter().map(|u| u.0).fold(0.0, f64::max);
    Group {
        lines,
        undone,
        top,
        t60,
        tail,
        tail_s,
        c0,
        c1,
        tau,
    }
}

/// A table's swell (`Table::swell`) and its attack, from its lead line in the listener's first mode
/// window after the strike (10–60 ms): a line falling there slower than its law holds, as a snare's
/// resonant head does while the batter drives it through the shell's air (Virtuosity's wires-off
/// snare: 336 Hz falling 60 dB in 1.23 s over 10–60 ms, in 0.54 s after it, in 0.58 s by its law).
/// The table then rises from the swell to the window's end, so it falls over the window by what the
/// line did; at least 0.3. `None` for a line falling as fast as its law or faster. Read narrow-band
/// instead, a line's onset smears over tens of milliseconds (a 12 Hz band: a render falling from its
/// strike read 2 dB up over 40 ms).
fn table_swell(
    windows: &[mxm_listening::parts::pitch::WindowModes],
    lead: &LineLaw,
) -> Option<(f64, f64)> {
    use mxm_listening::parts::pitch::PERSISTS;
    let w = windows
        .iter()
        .find(|w| w.window_ms.0 >= 10.0 - 1e-9 && !w.modes.is_empty())?;
    let (from, to) = (w.window_ms.0 / 1000.0, w.window_ms.1 / 1000.0);
    let (m, _) = w
        .modes
        .iter()
        .filter(|(m, _)| (m.hz / lead.hz - 1.0).abs() <= PERSISTS)
        .min_by(|a, b| {
            (a.0.hz - lead.hz)
                .abs()
                .total_cmp(&(b.0.hz - lead.hz).abs())
        })?;
    let t60 = m.t60();
    if t60 <= lead.t60 || !t60.is_finite() {
        return None;
    }
    // dB the law falls over the window more than the line does; the rise makes it up.
    let owed = 60.0 * (to - from) * (1.0 / lead.t60 - 1.0 / t60);
    let at_from = 10f64.powf(-owed / 20.0);
    let f = from / to;
    Some((((at_from - f) / (1.0 - f)).clamp(0.3, 1.0), to))
}

/// Table `n` (1-based) from a group: `scale` turns the take's units into the patch's; `fine` (a
/// cymbal's) puts its lines on as fine a step as the axes allow.
fn put_table(
    x: &mut [f64],
    n: usize,
    g: &Group,
    glide: Option<(f64, f64)>,
    scale: f64,
    fine: bool,
) {
    use std::f64::consts::{PI, TAU};
    let t = |k: &str| format!("t{n}_{k}");
    // The table's pitch is the strongest line's that holds every line within the ratio's axis, or
    // the lowest's: at the strongest's, Big Rusty's open hi-hat held its 94 Hz lines at a tenth of
    // 1293, 129 Hz, its 76–117 Hz 10–15 dB under the recording, and its ride sizzle a 71 Hz at 131.
    // A fine table's is the lowest line's that does, its step then the finest.
    let lead = &g.lines[0];
    let ratio = &SETTINGS[index("t1o1_ratio")].axis;
    let lowest = g.lines.iter().map(|l| l.hz).fold(f64::INFINITY, f64::min);
    let highest = g.lines.iter().map(|l| l.hz).fold(0.0, f64::max);
    let mut pitches: Vec<f64> = g.lines.iter().map(|l| l.hz).collect();
    if fine {
        pitches.sort_by(f64::total_cmp);
    }
    let hz = pitches
        .into_iter()
        .find(|&hz| hz <= 2_000.0 && lowest / hz >= ratio.lo && highest / hz <= ratio.hi)
        .unwrap_or(lowest);
    let widest = g.lines.iter().map(|l| l.hz / hz).fold(1.0, f64::max);
    // A step of 1/256 of the pitch, coarser where the highest overtone would pass 4096 periods. A
    // fine table's goes to the axis' finest: a cymbal's close lines beat a few times a second, and
    // at 1/256 of its strongest line's pitch the stack's 920.7 and 922.1 Hz played as one, their
    // 1.4 Hz beat gone, and its lines stood up to 2.5 Hz off.
    let finest = if fine {
        SETTINGS[index("t1_den")].axis.hi
    } else {
        256.0
    };
    let den = (4096.0 / widest).min(finest).floor().max(1.0);
    put(x, &t("db"), 20.0 * (g.top * scale).log10());
    put(x, &t("hz"), hz);
    put(x, &t("den"), den);
    let (drop, drop_s) = glide.unwrap_or((0.0, 0.05));
    put(x, &t("drop"), drop);
    put(x, &t("drop_ms"), 1000.0 * drop_s);
    put(x, &t("drop2"), 0.0);
    // A line that builds up gives the table its rise; otherwise the lines rise over 1 ms (switched
    // on at full level at their phases they step: a click).
    let attack_ms = if lead.attack > 0.0 {
        1000.0 * lead.attack
    } else {
        1.0
    };
    put(x, &t("attack_ms"), attack_ms);
    put(x, &t("s"), g.t60);
    put(x, &t("tail"), g.tail);
    put(x, &t("tail_s"), g.tail_s);
    put(x, &t("lp_from"), g.c0);
    put(x, &t("lp_to"), g.c1);
    put(x, &t("lp_ms"), 1000.0 * g.tau);
    put(x, &t("q"), LP_Q);
    for k in 1..=OVERTONES {
        let o = |m: &str| format!("t{n}o{k}_{m}");
        match (g.lines.get(k - 1), g.undone.get(k - 1)) {
            (Some(l), Some(&(amp, phase))) => {
                put(x, &o("ratio"), l.hz / hz);
                put(x, &o("db"), 20.0 * (amp / g.top).log10());
                put(x, &o("phase"), (phase + PI).rem_euclid(TAU) - PI);
            }
            _ => put(x, &o("db"), OFF_DB),
        }
    }
}

/// The animated filter's first try from what is left (`FirstTry::Peaks` and `Course`): each band's
/// mean level over 300 ms, in power; the broad band a parabola in octaves through them, 6 dB over
/// their mean for the strike before the fall; a ring at each of the four bands standing highest over
/// the parabola, by 3 dB or more, a third of an octave wide; every fall the remainder's own, read from
/// its total level over the same span; a tenth hanging on for a second. Its course is fixed — the
/// span from 8 ms, rises of a millisecond, a tilt of −3 dB an octave — or, with `course`, measured:
/// the span and the broad band's rise from when the total power peaks, its tilt from how far the
/// spectrum's centre of gravity moves from the peak's first 30 ms to its 100–300 ms. Each start reads
/// some drums better (Virtuosity's kick 61, 55, 43 established fixed, 51, 52, 43 measured; its
/// wires-on snare 62, 67, 57 fixed, 71, 72, 59 measured); `--course measured` takes the second.
pub(super) fn peaks_first_try(
    measured: &[Vec<f64>],
    centres: &[f64],
    times: &[f64],
    course: bool,
) -> Vec<(String, f64)> {
    use mxm_listening::numeric::{Matrix, least_squares};
    let power = |j: usize| -> f64 { measured.iter().map(|b| 10f64.powf(b[j] / 10.0)).sum() };
    // The peak of the total within the first 100 ms, read from 1 ms on: the earliest readings cannot
    // yet hold the low bands.
    let peak_at = (0..times.len())
        .filter(|&j| (0.001..=0.1).contains(&times[j]))
        .max_by(|&a, &b| power(a).total_cmp(&power(b)))
        .map_or(0.001, |j| times[j]);
    let from = if course { peak_at.max(0.008) } else { 0.008 };
    let span = |t: f64| (from..=from + 0.3).contains(&t);
    // The spectrum's centre of gravity in octaves about 500 Hz, and its spread, over a window.
    let centre = |lo: f64, hi: f64| -> (f64, f64) {
        let (mut w, mut m, mut m2) = (0.0, 0.0, 0.0);
        for (b, levels) in measured.iter().enumerate() {
            let x = (centres[b] / 500.0).log2();
            for (j, &t) in times.iter().enumerate() {
                if (lo..=hi).contains(&t) {
                    let p = 10f64.powf(levels[j] / 10.0);
                    w += p;
                    m += p * x;
                    m2 += p * x * x;
                }
            }
        }
        if w <= 0.0 {
            return (0.0, 1.0);
        }
        let mean = m / w;
        (mean, (m2 / w - mean * mean).max(0.05))
    };
    let (early, spread) = centre(peak_at, peak_at + 0.03);
    let (late, _) = centre(peak_at + 0.1, peak_at + 0.3);
    // A tilt of k dB an octave moves a spectrum's centre by k·ln10/10 times its spread (in octaves
    // squared), exactly for a Gaussian spectrum, near enough for a broad one.
    let tilt = if course {
        ((late - early) * 10.0 / (std::f64::consts::LN_10 * spread)).clamp(-40.0, 40.0)
    } else {
        -3.0
    };
    let rise_ms = if course {
        (1000.0 * peak_at).clamp(0.5, 100.0)
    } else {
        1.0
    };
    let mean: Vec<f64> = measured
        .iter()
        .map(|b| {
            let p: Vec<f64> = b
                .iter()
                .zip(times)
                .filter(|&(_, &t)| span(t))
                .map(|(&y, _)| 10f64.powf(y / 10.0))
                .collect();
            10.0 * (p.iter().sum::<f64>() / p.len().max(1) as f64)
                .max(1e-30)
                .log10()
        })
        .collect();
    let top = mean.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let used: Vec<usize> = (0..mean.len()).filter(|&b| mean[b] > top - 60.0).collect();
    let octave = |b: usize| (centres[b] / 500.0).log2();
    let mut a = Matrix::zeros(used.len(), 3);
    let mut y = vec![0.0; used.len()];
    for (r, &b) in used.iter().enumerate() {
        a.set(r, 0, 1.0);
        a.set(r, 1, octave(b));
        a.set(r, 2, octave(b).powi(2));
        y[r] = mean[b];
    }
    let fit = least_squares(&a, &y).unwrap_or_else(|| vec![top - 10.0, 0.0, 0.0]);
    let parabola = |b: usize| fit[0] + fit[1] * octave(b) + fit[2] * octave(b).powi(2);
    // The remainder's fall: its total level against time, by least squares, over the span.
    let total: Vec<(f64, f64)> = times
        .iter()
        .enumerate()
        .filter(|&(_, &t)| span(t))
        .map(|(j, &t)| (t, 10.0 * power(j).max(1e-30).log10()))
        .collect();
    let m = total.len().max(1) as f64;
    let (mt, my) = total
        .iter()
        .fold((0.0, 0.0), |(a, b), &(t, l)| (a + t / m, b + l / m));
    let (num, den) = total.iter().fold((0.0, 0.0), |(a, b), &(t, l)| {
        (a + (t - mt) * (l - my), b + (t - mt).powi(2))
    });
    let slope = if den > 0.0 { num / den } else { -200.0 };
    let t60 = (-60.0 / slope.min(-1.0)).clamp(0.01, 4.0);
    let mut peaks: Vec<(f64, usize)> = (1..mean.len().saturating_sub(1))
        .filter(|&b| mean[b] > top - 60.0 && mean[b] >= mean[b - 1] && mean[b] >= mean[b + 1])
        .map(|b| (mean[b] - parabola(b), b))
        .filter(|&(d, _)| d >= 3.0)
        .collect();
    peaks.sort_by(|p, q| q.0.total_cmp(&p.0));
    let mut out: Vec<(String, f64)> = [
        ("broad_db", fit[0] + 6.0),
        ("broad_slope", fit[1]),
        ("broad_curve", fit[2]),
        ("broad_rise_ms", rise_ms),
        ("broad_s", t60),
        ("broad_tail", 0.1),
        ("broad_tail_s", 1.0),
        ("broad_tilt", tilt),
        ("broad_tilt_ms", 50.0),
    ]
    .iter()
    .map(|&(n, v)| (n.to_string(), v))
    .collect();
    for k in 1..=RINGS {
        let r = |n: &str| format!("r{k}_{n}");
        match peaks.get(k - 1) {
            Some(&(_, b)) => {
                for (n, v) in [
                    ("db", mean[b] + 6.0),
                    ("from_hz", centres[b]),
                    ("to_hz", centres[b]),
                    ("move_s", 1.0),
                    ("q", 4.3),
                    ("rise_ms", 1.0),
                    ("s", t60),
                    ("tail", 0.1),
                    ("tail_s", 1.0),
                ] {
                    out.push((r(n), v));
                }
            }
            None => out.push((r("db"), BANK_OFF_DB)),
        }
    }
    out.extend(wires_first_try(measured, centres, times));
    out
}

/// A snare's wires' first try, if what is left has them: its bands from 3 kHz up, summed, dip after
/// the strike and rise again by 6 dB or more within 60 ms (the wires' return; a kick's high band and
/// a wires-off snare's only fall). They return at the last reading before the rise's peak still
/// within 3 dB of the dip; their spectrum is a parabola through the bands from 2 to 12.8 kHz over
/// 40 ms from the peak, bending down by 0.5 to 5 dB an octave squared: never up (it would rise
/// without end below them), and never so sharply that its slope leaves its axis (through every band
/// to 20 kHz, the wired snare's bent by 10 and its first try fell off the axes, the band off). Their
/// fall is the high band's over 200 ms from the peak. Otherwise they stay off.
fn wires_first_try(measured: &[Vec<f64>], centres: &[f64], times: &[f64]) -> Vec<(String, f64)> {
    use mxm_listening::numeric::{Matrix, least_squares};
    let off = vec![("wires_db".to_string(), BANK_OFF_DB)];
    let high = |j: usize| -> f64 {
        let p: f64 = measured
            .iter()
            .zip(centres)
            .filter(|&(_, &c)| c >= 3000.0)
            .map(|(b, _)| 10f64.powf(b[j] / 10.0))
            .sum();
        10.0 * p.max(1e-30).log10()
    };
    let Some(dip) = (0..times.len())
        .filter(|&j| (0.002..=0.02).contains(&times[j]))
        .min_by(|&a, &b| high(a).total_cmp(&high(b)))
    else {
        return off;
    };
    let Some(peak) = (dip + 1..times.len())
        .filter(|&j| times[j] <= times[dip] + 0.06)
        .max_by(|&a, &b| high(a).total_cmp(&high(b)))
    else {
        return off;
    };
    if high(peak) - high(dip) < 6.0 {
        return off;
    }
    let back = (dip..peak)
        .rev()
        .find(|&j| high(j) <= high(dip) + 3.0)
        .unwrap_or(dip);
    let (from, at) = (times[back], times[peak]);
    // Each band's mean over 40 ms from the peak, power.
    let used: Vec<(f64, f64)> = measured
        .iter()
        .zip(centres)
        .filter(|&(_, &c)| (2000.0..=12_800.0).contains(&c))
        .map(|(b, &c)| {
            let p: Vec<f64> = b
                .iter()
                .zip(times)
                .filter(|&(_, &t)| (at..=at + 0.04).contains(&t))
                .map(|(&y, _)| 10f64.powf(y / 10.0))
                .collect();
            let mean = p.iter().sum::<f64>() / p.len().max(1) as f64;
            ((c / 500.0).log2(), 10.0 * mean.max(1e-30).log10())
        })
        .collect();
    let fit = |curve: Option<f64>| -> Option<Vec<f64>> {
        let columns = if curve.is_some() { 2 } else { 3 };
        let mut a = Matrix::zeros(used.len(), columns);
        let mut y = vec![0.0; used.len()];
        for (r, &(x, level)) in used.iter().enumerate() {
            a.set(r, 0, 1.0);
            a.set(r, 1, x);
            y[r] = level;
            match curve {
                Some(k) => y[r] -= k * x * x,
                None => a.set(r, 2, x * x),
            }
        }
        let mut f = least_squares(&a, &y)?;
        if let Some(k) = curve {
            f.push(k);
        }
        Some(f)
    };
    let Some(shape) = fit(None).and_then(|f| {
        if (-5.0..=-0.5).contains(&f[2]) {
            Some(f)
        } else {
            fit(Some(f[2].clamp(-5.0, -0.5)))
        }
    }) else {
        return off;
    };
    // The high band's fall from the peak, by least squares.
    let fall: Vec<(f64, f64)> = (peak..times.len())
        .filter(|&j| times[j] <= at + 0.2)
        .map(|j| (times[j], high(j)))
        .collect();
    let m = fall.len().max(1) as f64;
    let (mt, my) = fall
        .iter()
        .fold((0.0, 0.0), |(a, b), &(t, l)| (a + t / m, b + l / m));
    let (num, den) = fall.iter().fold((0.0, 0.0), |(a, b), &(t, l)| {
        (a + (t - mt) * (l - my), b + (t - mt).powi(2))
    });
    let slope = if den > 0.0 { num / den } else { -200.0 };
    println!(
        "  the wires: back at {:.1} ms, {:.1} dB over the dip by {:.1} ms; their band at its height near {:.0} Hz",
        1000.0 * from,
        high(peak) - high(dip),
        1000.0 * at,
        500.0 * 2f64.powf(-shape[1] / (2.0 * shape[2]))
    );
    [
        ("wires_db", shape[0]),
        ("wires_slope", shape[1]),
        ("wires_curve", shape[2]),
        ("wires_delay_ms", 1000.0 * from),
        ("wires_rise_ms", (1000.0 * (at - from)).max(0.5)),
        ("wires_s", (-60.0 / slope.min(-1.0)).clamp(0.02, 4.0)),
        ("wires_tail", 0.05),
        ("wires_tail_s", 1.0),
        ("wires_tilt", 0.0),
        ("wires_tilt_ms", 50.0),
    ]
    .iter()
    .map(|&(n, v)| (n.to_string(), v))
    .collect()
}

/// The settings a patch uses, in the fitting guide's order — the tables' strike and fall, their
/// overtones, then the animated filter: what the step method moves. Pitches and ratios are read,
/// not stepped: an axis's step is octaves wide.
fn live_settings(x: &[f64]) -> Vec<(usize, String)> {
    let on = |name: &str| {
        let i = index(name);
        SETTINGS[i].axis.at(x[i]) > OFF_DB + 1e-9
    };
    let law_on = |name: &str| {
        let i = index(name);
        SETTINGS[i].axis.at(x[i]) > -150.0
    };
    let mut names: Vec<String> = Vec::new();
    for n in 1..=TABLES {
        if !on(&format!("t{n}_db")) {
            continue;
        }
        let swell = index(&format!("t{n}_swell"));
        if SETTINGS[swell].axis.at(x[swell]) > 0.0 {
            names.push(format!("t{n}_swell"));
        }
        for k in [
            "db",
            "attack_ms",
            "drop",
            "drop_ms",
            "s",
            "tail",
            "tail_s",
            "lp_from",
            "lp_to",
            "lp_ms",
        ] {
            names.push(format!("t{n}_{k}"));
        }
        for k in 1..=OVERTONES {
            if on(&format!("t{n}o{k}_db")) {
                names.push(format!("t{n}o{k}_db"));
                names.push(format!("t{n}o{k}_phase"));
            }
        }
    }
    if on("bank_db") {
        names.push("bank_db".into());
        for name in BANK_LAW.iter().chain(&WIRES_LAW) {
            let element = name.split('_').next().unwrap_or(name);
            if law_on(&format!("{element}_db")) {
                names.push(name.to_string());
            }
        }
        names.push("contact_rise_ms".into());
        for k in 0..MAX_BANDS {
            if law_on(&format!("c{k}_db")) {
                names.push(format!("c{k}_db"));
                names.push(format!("c{k}_ms"));
            }
        }
    }
    if on("metal_db") {
        names.push("metal_db".into());
    }
    names.into_iter().map(|n| (index(&n), n)).collect()
}

/// The settings that shape the whole, for the short pass that chooses the table count: each
/// table's level, envelope, attack and closing corner; the filter's level, its broad band's level,
/// fall and tilt, and each ring's level.
fn coarse_settings(x: &[f64]) -> Vec<(usize, String)> {
    let live: Vec<String> = live_settings(x).into_iter().map(|(_, n)| n).collect();
    let coarse = |n: &str| {
        // A table's own setting, `t1_s`, not an overtone's, `t1o1_db`.
        let table = n.starts_with('t') && !n.split('_').next().is_some_and(|h| h.contains('o'));
        let table_kept = ["_db", "_s", "_tail", "_tail_s", "_attack_ms", "_lp_to"]
            .iter()
            .any(|k| n.ends_with(k));
        let filter = matches!(
            n,
            "bank_db"
                | "broad_db"
                | "broad_s"
                | "broad_tail"
                | "broad_tilt"
                | "wires_db"
                | "wires_delay_ms"
                | "wires_s"
        ) || (n.starts_with('r') && n.ends_with("_db"));
        (table && table_kept) || filter
    };
    live.into_iter()
        .filter(|n| coarse(n))
        .map(|n| (index(&n), n))
        .collect()
}

/// Settings the step method tries ahead (`--ahead N`, `steps_ahead`): by default four, two sides each
/// (fewer on a machine of fewer than 32 threads); 1 tries one at a time. The result is the same at
/// every count.
pub(super) static AHEAD: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

/// The step method (`step_search`) with the settings after the current one tried ahead: `ahead`
/// settings' sides rendered at once, each as if none before it in the run moves. Read in order, the
/// first that moves is taken and the renders after it, made for a patch that is no longer the one,
/// are thrown away; so every setting is judged on the patch `step_search` would judge it on, and the
/// result is `step_search`'s exactly (the kick's build at one, four and eight ahead wrote the same
/// patch). A try moves its setting about one time in three (26–36 % over four builds), so four ahead
/// advance about two and a half settings a round where `step_search` advances one. Four, not more:
/// renders at once run slower each, and most of eight's are thrown away (the kick's build alone on a
/// machine of 32 threads: 1004 s one at a time, 546 s four ahead, 617 s eight). Most likely the
/// cores: that machine, an i9-13900K, has 8 performance cores of two threads and 16 efficiency
/// cores, and four ahead render eight at once, eight ahead sixteen, which land on second threads
/// and efficiency cores.
fn steps_ahead<V: Voice>(
    problem: &V,
    start: &[f64],
    signs: &[f64],
    params: &[(usize, String)],
    first_step: f64,
    passes: usize,
) -> (Vec<f64>, f64) {
    let ahead = AHEAD.get().copied().unwrap_or_else(|| {
        std::thread::available_parallelism().map_or(1, |n| (n.get() / 8).clamp(1, 4))
    });
    if ahead <= 1 || MAP_VELOCITY.get().copied().unwrap_or(false) {
        return step_search(problem, start, signs, params, first_step, passes);
    }
    const FINEST: f64 = 0.01;
    let judged = |c: &[f64]| evaluate(problem, c, signs, false).0;
    let mut x = start.to_vec();
    let mut best = judged(&x);
    let mut steps = vec![first_step; params.len()];
    let (mut renders, mut thrown) = (1usize, 0usize);
    println!(
        "  steps: start {best:.2}, first step {first_step} of each range, {ahead} tried ahead"
    );
    for pass in 0..passes.max(1) {
        let before = best;
        let mut p = 0;
        while p < params.len() {
            let run: Vec<usize> = (p..(p + ahead).min(params.len())).collect();
            // Each setting's sides, on the patch as it stands.
            let sides: Vec<Vec<f64>> = run
                .iter()
                .map(|&q| {
                    let was = x[params[q].0];
                    [was - steps[q], was + steps[q]]
                        .iter()
                        .map(|u| u.clamp(0.0, 1.0))
                        .filter(|u| (u - was).abs() > 1e-12)
                        .collect()
                })
                .collect();
            let losses: Vec<Vec<f64>> = std::thread::scope(|s| {
                let handles: Vec<Vec<_>> = run
                    .iter()
                    .zip(&sides)
                    .map(|(&q, us)| {
                        us.iter()
                            .map(|&u| {
                                let mut c = x.clone();
                                c[params[q].0] = u;
                                s.spawn(move || judged(&c))
                            })
                            .collect()
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|hs| {
                        hs.into_iter()
                            .map(|h| h.join().expect("a worker"))
                            .collect()
                    })
                    .collect()
            });
            for (k, &q) in run.iter().enumerate() {
                let (i, name) = (params[q].0, &params[q].1);
                let (was, step) = (x[i], steps[q]);
                renders += losses[k].len();
                let moved = match losses[k]
                    .iter()
                    .copied()
                    .enumerate()
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                {
                    Some((j, loss)) if loss < best => {
                        best = loss;
                        x[i] = sides[k][j];
                        true
                    }
                    _ => {
                        steps[q] = step / 2.0;
                        false
                    }
                };
                println!(
                    "  pass {pass}: {name:16} {:.4} -> {:.4} (step {step:.3}), loss {best:.2}",
                    problem.axis_of(i).at(was),
                    problem.axis_of(i).at(x[i])
                );
                p = q + 1;
                if moved {
                    thrown += losses[k + 1..].iter().map(Vec::len).sum::<usize>();
                    break;
                }
            }
        }
        println!(
            "  pass {pass}: loss {best:.2}, {renders} settings judged so far ({thrown} more tried ahead and thrown away)"
        );
        // `step_search`'s end.
        if (before - best < 0.25 && steps.iter().all(|&s| s < first_step))
            || steps.iter().all(|&s| s < FINEST)
        {
            break;
        }
    }
    (x, best)
}

/// Passes at least for the softest strike's controls: up to sixteen settings (nineteen with wires),
/// cheap, and still gaining after two (the kick's soft layer 71 established after two, 61 after six;
/// the snare's 41 and 37).
const SOFTEST_PASSES: usize = 6;

/// The softest strike's controls (`SynthKickSpec::velocity`), fitted on the softer layers; a table's
/// own (`vs_mix<n>_db`, `vs_decay<n>`) only while it plays (`softest_of`). Not the tune: it is read
/// (`read_softest_tune`).
const SOFTEST: [&str; 15] = [
    "vs_mix1_db",
    "vs_decay1",
    "vs_mix2_db",
    "vs_decay2",
    "vs_mix3_db",
    "vs_decay3",
    "vs_mix4_db",
    "vs_decay4",
    "vs_pitch_depth",
    "vs_pitch_time",
    "vs_attack",
    "vs_click_db",
    "vs_noise_db",
    "vs_noise_decay",
    "vs_tone",
];

/// The softest strike's controls of a snare's wires, fitted with the rest when the patch has them.
const SOFTEST_WIRES: [&str; 3] = ["vs_wires_db", "vs_wires_decay", "vs_wires_delay"];

/// The softest strike's controls `x` uses: `SOFTEST` but a table's that is off, and the wires' when
/// it has them.
fn softest_of(x: &[f64]) -> Vec<(usize, String)> {
    let on = |name: &str| {
        let i = index(name);
        SETTINGS[i].axis.at(x[i])
    };
    let wires = on("wires_db") > -150.0;
    // A cymbal's softer strikes read their tables' levels and decays (`MetalSofter`), which the
    // voice plays instead of these controls'.
    let read = METAL
        .get()
        .is_some_and(mxm_model_drums_dsp::Metal::reads_softer);
    SOFTEST
        .iter()
        .filter(|n| {
            let table = n
                .strip_prefix("vs_mix")
                .and_then(|r| r.strip_suffix("_db"))
                .or_else(|| n.strip_prefix("vs_decay"));
            table.is_none_or(|t| !read && on(&format!("t{t}_db")) > OFF_DB + 1e-9)
        })
        .chain(SOFTEST_WIRES.iter().filter(|_| wires))
        .map(|n| (index(n), n.to_string()))
        .collect()
}

/// Where the wires' level is compared from layer to layer, in octaves about 500 Hz: 5 kHz, inside
/// the bands their spectrum is read from (2–12.8 kHz). Their law's own level, at 500 Hz, is the
/// parabola run out three octaves below them, and moves with its bend.
const WIRES_AT: f64 = std::f64::consts::LOG2_10;

/// A sound's wires as `wires_first_try` reads them, from its strike: their level at 5 kHz against
/// the sound's body loudness, which the listener matches a render to (dB), their return and their
/// T60 (s); `None` where it finds none.
fn wires_in(x: &[f64], rate: f64) -> Option<(f64, f64, f64)> {
    let (measured, centres, times) = law_readings(x, rate, 0.0);
    let read = wires_first_try(&measured, &centres, &times);
    let get = |name: &str| read.iter().find(|(n, _)| n == name).map(|p| p.1);
    let db = get("wires_db").filter(|&db| db > -150.0)?;
    let samples: Vec<f32> = x.iter().map(|&v| v as f32).collect();
    let body = f64::from(mxm_listening::prep::body_rms(&samples, rate as u32));
    let level = db + get("wires_slope")? * WIRES_AT + get("wires_curve")? * WIRES_AT * WIRES_AT;
    Some((
        level - 20.0 * body.max(1e-12).log10(),
        get("wires_delay_ms")? / 1000.0,
        get("wires_s")?,
    ))
}

/// The wires' softest-strike controls read from the softer layers into `x`, the step method's start
/// for them. Each layer's first take and the voice's render at its velocity, under the patch as it
/// stands, are read alike (`wires_in`); what the take changes from the hardest's, less what the render
/// changes from the hardest's, is what the controls still owe at the layer's share `1 − v` of the way
/// to the softest strike — the wires' level in dB, their return and fall as ratios — fitted through
/// zero over the layers. Read against the render, a reading's own leaning cancels, and so does where
/// the hard layer's wires stand. From neutral, the step method moved none of the wired snare's
/// softest controls: every first step was worse, and it ends a pass whose steps all fail. As read
/// (the wires +5.7 dB, returning ×0.57, falling ×0.90) the softer layers read 63, 71 against 61, 71,
/// but from there the step method moved for four passes: built 56, 70, 52 against 61, 71, 52, the
/// hard layer the same patch.
fn read_softest_wires(problem: &SynthProblem, x: &mut [f64]) {
    let targets = &problem.targets;
    let Some(hard_at) = targets.iter().position(|t| t.slot == 2) else {
        return;
    };
    let v = problem.velocities(x);
    let second = |samples: &[f64], rate: f64| samples[..samples.len().min(rate as usize)].to_vec();
    let take = |t: &Target| {
        let c = mxm_listening::parts::Context::new(&t.first.samples, t.first.rate)?;
        wires_in(&second(&c.x[c.onset..], c.rate), c.rate)
    };
    let render = |t: &Target| {
        let rate = f64::from(t.rate);
        let raw = problem.raw(x, t.point, v[t.slot], rate, 1.0);
        let lead = (0.005 * rate) as usize;
        let samples: Vec<f64> = raw[lead..].iter().map(|&s| f64::from(s)).collect();
        wires_in(&samples, rate)
    };
    println!("  the wires, takes and renders, hardest layer first:");
    let hard = &targets[hard_at];
    let (Some(take_h), Some(render_h)) = (take(hard), render(hard)) else {
        println!("  the hardest layer's wires are not read: the softest controls stay as they are");
        return;
    };
    // Per softer layer: its share, and what the controls still owe there (dB, ln, ln).
    let owed: Vec<(f64, [f64; 3])> = targets[..hard_at]
        .iter()
        .filter_map(|t| {
            let (tk, rd) = (take(t)?, render(t)?);
            let share = 1.0 - v[t.slot];
            let d = [
                (tk.0 - take_h.0) - (rd.0 - render_h.0),
                (tk.1 / take_h.1).ln() - (rd.1 / render_h.1).ln(),
                (tk.2 / take_h.2).ln() - (rd.2 / render_h.2).ln(),
            ];
            println!(
                "  layer {} (a share {share:.2} toward the softest): the take {:+.1} dB, back {:.2}x, T60 {:.2}x from the hardest's; the render {:+.1} dB, {:.2}x, {:.2}x",
                t.layer,
                tk.0 - take_h.0,
                tk.1 / take_h.1,
                tk.2 / take_h.2,
                rd.0 - render_h.0,
                rd.1 / render_h.1,
                rd.2 / render_h.2
            );
            Some((share, d))
        })
        .collect();
    let den: f64 = owed.iter().map(|(s, _)| s * s).sum();
    if den <= 0.0 {
        println!("  no softer layer's wires are read: the softest controls stay as they are");
        return;
    }
    let fit = |k: usize| owed.iter().map(|(s, d)| s * d[k]).sum::<f64>() / den;
    let value = |name: &str| SETTINGS[index(name)].axis.at(x[index(name)]);
    let read = [
        ("vs_wires_db", value("vs_wires_db") + fit(0)),
        ("vs_wires_delay", value("vs_wires_delay") * fit(1).exp()),
        ("vs_wires_decay", value("vs_wires_decay") * fit(2).exp()),
    ];
    for (name, value) in read {
        put(x, name, value);
        let i = index(name);
        println!("  {name:16} {:.3}", SETTINGS[i].axis.at(x[i]));
    }
}

/// The softest strike's tune read from the layers' rest pitches (the listener's `pitch.rest`, the
/// median of each layer's takes), each against the hardest's, fitted through zero against the layers'
/// shares; a layer whose rest pitch is another mode (further than `PERSISTS` from the hardest's, a
/// snare's near tie) is left out. Searched instead, the tune went where it made up for something
/// else: the built kicks' and the hand-tuned Ringing kick's softest strike 2.1–2.4 semitones down,
/// where Virtuosity's soft kick rests 0.05 semitones from its hard one (the owner, 2026-10-09: "the
/// softer the bass drum the lower the pitch. That does not follow the recording").
fn read_softest_tune(problem: &SynthProblem, x: &mut [f64]) {
    use mxm_listening::parts::pitch::PERSISTS;
    let targets = &problem.targets;
    let Some(hard_at) = targets.iter().position(|t| t.slot == 2) else {
        return;
    };
    let rest = |t: &Target| {
        let mut v: Vec<f64> = t
            .takes
            .iter()
            .filter_map(|r| r.find("pitch.rest", None)?.value)
            .collect();
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied()
    };
    let Some(hard) = rest(&targets[hard_at]) else {
        return;
    };
    let v = problem.velocities(x);
    let (mut num, mut den) = (0.0, 0.0);
    for t in &targets[..hard_at] {
        let Some(r) = rest(t) else { continue };
        let share = 1.0 - v[t.slot];
        if (r / hard - 1.0).abs() > PERSISTS {
            println!(
                "  layer {}: its rest pitch {r:.1} Hz is another mode than the hardest's {hard:.1} Hz, left out",
                t.layer
            );
            continue;
        }
        let semitones = 12.0 * (r / hard).log2();
        println!(
            "  layer {}: rests {semitones:+.2} semitones from the hardest (a share {share:.2})",
            t.layer
        );
        num += share * semitones;
        den += share * share;
    }
    let tune = if den > 0.0 { num / den } else { 0.0 };
    put(x, "vs_tune", tune);
    println!("  vs_tune          {tune:.3}");
}

/// The softer layers as the softest strike's controls, the hardest held: the tune read
/// (`read_softest_tune`), a wired drum's wires read as a start (`read_softest_wires`), then the step
/// method over the rest (`softest_of`).
fn soften_layers(problem: &SynthProblem, x: &mut Vec<f64>, first_step: f64, passes: usize) {
    let drum = &problem.drum;
    let targets = &problem.targets;
    let Some(hard_at) = targets.iter().position(|t| t.slot == 2) else {
        return;
    };
    let softer = Layers {
        voice: problem,
        targets: &targets[..hard_at],
    };
    println!("{drum}: the softest strike's tune read from the layers' rest pitches");
    read_softest_tune(problem, x);
    let wires = SETTINGS[index("wires_db")].axis.at(x[index("wires_db")]) > -150.0;
    if wires {
        println!("{drum}: the wires' softest controls read from the softer layers");
        let (_, before) = judge(&softer, x);
        read_softest_wires(problem, x);
        let (_, after) = judge(&softer, x);
        println!(
            "== the wires' softest controls read: {} established, from {}",
            counts_line(&after),
            counts_line(&before)
        );
    }
    println!("{drum}: the softest strike's controls on the softer layers");
    let soft = softest_of(x);
    let signs = signs_for(&softer, x);
    (*x, _) = steps_ahead(
        &softer,
        x,
        &signs,
        &soft,
        first_step,
        passes.max(SOFTEST_PASSES),
    );
}

/// `soft`: a patch's softest strike's controls made again on its softer layers (`soften_layers`), the
/// hardest layer as it is; writes the patch under `out` and prints each layer's established
/// differences.
pub(super) fn soft(
    problem: &SynthProblem,
    x: &[f64],
    out: &Path,
    passes: usize,
    first_step: f64,
) -> Result<(), String> {
    let mut x = x.to_vec();
    soften_layers(problem, &mut x, first_step, passes);
    let (loss, counts) = judge_both(problem, &x);
    println!(
        "== {} softened: {} established ({} with a mode flip counted once), loss {loss:.2}",
        problem.drum,
        counts
            .iter()
            .map(|(l, n, _)| format!("L{l} {n}"))
            .collect::<Vec<_>>()
            .join(", "),
        counts
            .iter()
            .map(|(l, _, o)| format!("L{l} {o}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    write_named(
        &out.join(&problem.drum),
        &format!("softened, loss {loss}"),
        &x,
    )?;
    Ok(())
}

/// The whole route on `problem`'s layers (soft, middle, hard), writing each stage's patch under
/// `out`: `tables-N/` for each table count read, `steps/` after the hardest layer's fine-tuning,
/// and the result in `out/<drum>/`, with a render of each layer.
pub(super) fn build(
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
    let hard = Layers {
        voice: problem,
        targets: &targets[hard_at..=hard_at],
    };
    let softer = Layers {
        voice: problem,
        targets: &targets[..hard_at],
    };
    let take = &targets[hard_at];
    let sound = &take.first;
    let c = mxm_listening::parts::Context::new(&sound.samples, sound.rate)
        .ok_or("the take cannot be read")?;
    let rate = c.rate;
    let begun = std::time::Instant::now();
    let clock = |stage: &str| println!("[{:.0} s] {stage}", begun.elapsed().as_secs_f64());
    println!("{drum}: reading layer {}'s first take", take.layer);
    let Lines { laws, glide } = match LINES.get() {
        Some(path) => read_lines_file(path)?,
        None => {
            let lines = read_lines(&c, &take.takes[0], Lead::Strongest)?;
            write_lines_file(&out.join(drum).join("lines.tsv"), &lines)?;
            lines
        }
    };
    clock("the lines read");
    // The listener's modes window by window, for each table's swell (`table_swell`).
    let windows = mxm_listening::parts::pitch::analyse(&c);
    let strongest = laws.iter().map(|l| l.amp).fold(0.0, f64::max);
    for l in &laws {
        println!(
            "  line {:8.1} Hz {:6.1} dB, T60 {:.3} s, attack {:.0} ms",
            l.hz,
            20.0 * (l.amp / strongest).log10(),
            l.t60,
            1000.0 * l.attack
        );
    }
    if let Some((k, tau)) = glide {
        println!(
            "  the lead glides {:.2} % over {:.1} ms",
            100.0 * k,
            1000.0 * tau
        );
    }

    // Everything but the tables and the filter off; the recording's low cut off.
    let mut base = problem.start();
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
        put(&mut base, &name, value);
    }
    put(&mut base, "v_hard", 1.0);

    let mut best: Option<(usize, f64, Vec<f64>)> = None;
    for count in 1..=TABLES.min(laws.len()) {
        let groups: Vec<(Group, bool)> = group_by_life(&laws, count)
            .iter()
            .map(|members| {
                let lines: Vec<LineLaw> = members.iter().map(|&i| laws[i]).collect();
                (group_of(&lines), members.contains(&0))
            })
            .collect();
        // The patch's level 1 is the loudest line once its table's low-pass is undone.
        let scale = 1.0 / groups.iter().map(|g| g.0.top).fold(0.0, f64::max);
        let mut x = base.clone();
        for (n, (g, has_lead)) in groups.iter().enumerate() {
            put_table(
                &mut x,
                n + 1,
                g,
                has_lead.then_some(glide).flatten(),
                scale,
                false,
            );
            if let Some((swell, attack)) = table_swell(&windows, &g.lines[0]) {
                put(&mut x, &format!("t{}_swell", n + 1), swell);
                put(&mut x, &format!("t{}_attack_ms", n + 1), 1000.0 * attack);
                println!(
                    "  {count} tables: table {} swells from {swell:.2} over {:.0} ms",
                    n + 1,
                    1000.0 * attack
                );
            }
            println!(
                "  {count} tables: table {} holds {} Hz; T60 {:.3} s, {:.3} of it {:.2} s, low-pass {:.0} -> {:.0} Hz over {:.0} ms",
                n + 1,
                g.lines
                    .iter()
                    .map(|l| format!("{:.0}", l.hz))
                    .collect::<Vec<_>>()
                    .join(" "),
                g.t60,
                g.tail,
                g.tail_s,
                g.c0,
                g.c1,
                1000.0 * g.tau
            );
        }
        // What the lines leave, from the strike on, in the take's units: the filter holds what is
        // not a line. Fitted to what the tables leave instead (`--remainder tables`), it took up
        // where a table's shared envelope missed a line, and on the snare a broad band falling over
        // 0.45 s covered the 400–800 Hz lines (32 % tonal from 20 ms, the take 87 %).
        let n = c.x.len() - c.onset;
        let held: Vec<f64> = if FROM_TABLES.get().copied().unwrap_or(false) {
            let mut voice = SynthKick::new(problem.spec(&x), rate);
            voice.strike(1.0);
            let mut rendered = vec![0.0f32; n];
            voice.render(&mut rendered);
            rendered.iter().map(|&v| f64::from(v) / scale).collect()
        } else {
            lines_sound(&laws, glide, rate, n)
        };
        let remainder: Vec<f64> = (0..n).map(|i| c.x[c.onset + i] - held[i]).collect();
        let tables = x;
        // One start a run: judged after a short pass both chose the fixed course on every drum, yet
        // the kick ended closer with the measured one (51, 52, 43 against 61, 55, 43).
        let starts = if MEASURED_COURSE.get().copied().unwrap_or(false) {
            [("measured", FirstTry::Course)]
        } else {
            [("fixed", FirstTry::Peaks)]
        };
        for (start, first_try) in starts {
            let mut x = tables.clone();
            fit_bank(
                &mut x,
                &remainder,
                rate,
                20.0 * (1.0 / scale).log10(),
                first_try,
            );
            let (loss, counts) = judge(&hard, &x);
            println!(
                "== {count} tables, the filter's course {start}: {} established, loss {loss:.2}",
                counts_line(&counts)
            );
            write_named(
                &out.join(format!("tables-{count}-{start}")).join(drum),
                &format!("build, {count} tables, the filter's course {start}, loss {loss}"),
                &x,
            )?;
            // Each candidate is judged after one short pass of the step method over the settings
            // that shape the whole, not as read: as read, the snare's one table beat three (65
            // against 71), and the fine-tuning then had no room for its long ring (838 and 335 Hz
            // after 160 ms, 54 established).
            let (x, n_est, loss) = if passes == 0 {
                (x, counts.first().map_or(usize::MAX, |c| c.1), loss)
            } else {
                let coarse = coarse_settings(&x);
                let signs = signs_for(&hard, &x);
                let (tuned, _) = steps_ahead(&hard, &x, &signs, &coarse, first_step, 1);
                let (loss, counts) = judge(&hard, &tuned);
                println!(
                    "== {count} tables, the filter's course {start}, after a short pass ({} settings): {} established, loss {loss:.2}",
                    coarse.len(),
                    counts_line(&counts)
                );
                (tuned, counts.first().map_or(usize::MAX, |c| c.1), loss)
            };
            let better = best
                .as_ref()
                .is_none_or(|(b, l, _)| n_est < *b || (n_est == *b && loss < *l));
            if better {
                best = Some((n_est, loss, x));
            }
        }
    }
    let (_, _, mut x) = best.ok_or("no table count could be built")?;
    clock("the tables chosen");

    if passes == 0 {
        // The tables and the filter as read, no fine-tuning: the build's own steps, judged alone.
        return Ok(());
    }
    // The hardest layer by the step method, every setting the patch uses.
    let live = live_settings(&x);
    println!(
        "{drum}: the step method on layer {}, {} settings",
        take.layer,
        live.len()
    );
    let signs = signs_for(&hard, &x);
    (x, _) = steps_ahead(&hard, &x, &signs, &live, first_step, passes);
    write_named(&out.join("steps").join(drum), "build, stepped", &x)?;
    clock("the hardest layer stepped");

    // The softer layers as the softest strike's controls, the hardest held.
    if !softer.targets.is_empty() {
        soften_layers(problem, &mut x, first_step, passes);
        clock("the softer layers stepped");
    }
    let (loss, counts) = judge(problem, &x);
    println!(
        "== {drum} built: {} established, loss {loss:.2}",
        counts_line(&counts)
    );
    let dir = out.join(drum);
    write_named(&dir, &format!("build, loss {loss}"), &x)?;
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
