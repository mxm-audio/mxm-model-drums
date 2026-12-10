//! The kick fits' shared machinery: the manifest and the takes, the listener's reading and the
//! cost, the cross-entropy search, the comparison room, the fast loop and the listening page. Both
//! `model_drums_kick_fit` (the physical kick) and `model_drums_kick_synth_fit` (the synthesized
//! kick) include it (`#[path = "kick_fit/mod.rs"] mod kick_fit;`), so every voice is judged by the
//! same ruler. A voice gives only what differs (`Voice`).
#![allow(dead_code)]

use mxm_listening::audibility::{Thresholds, Vocabulary};
use mxm_listening::compare::{Comparison, compare_to_set};
use mxm_listening::describe::{Options, describe_with};
use mxm_listening::{Family, Report, Sound};
use mxm_rng::Xorshift64Star;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A difference counts as `CAP·ln(1 + u/CAP)` thresholds: linear while small, growing slowly past
/// this so one plainly wrong reading cannot outweigh the rest, yet still pulling. A hard cap here left
/// a rest pitch 50 % off costing what 10 % off did, and the fit never retuned the drum.
pub const CAP_UNITS: f64 = 8.0;
/// A reading the takes hold and the render lacks costs this many thresholds.
pub const MISSING_UNITS: f64 = 4.0;
/// Readings a kick microphone shares with the rest of the kit: the snare's wires and the room buzz in
/// sympathy, so a recording's late high frequencies can only be louder than its kick's own. These
/// count one way only, where the render holds more than the takes: with the late wire level left out
/// altogether, a fit gave the model 18–21 dB more of it than any take.
pub fn bleed(f: &mxm_listening::compare::Finding) -> bool {
    f.part == "texture"
        || (matches!(f.id, "tone.median" | "tone.centroid")
            && f.window_ms.is_some_and(|w| w.0 >= 60.0))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Perspective {
    Inside,
    Front,
    Beater,
}

impl Perspective {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "inside" => Some(Self::Inside),
            "front" => Some(Self::Front),
            "beater" => Some(Self::Beater),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Inside => "inside",
            Self::Front => "front",
            Self::Beater => "beater",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub drum: String,
    pub perspective: Perspective,
    pub layer: u32,
    pub channel: usize,
    pub path: PathBuf,
}

pub fn read_manifest(path: &Path) -> Result<Vec<Hit>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hits = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 6 {
            return Err(format!("a manifest line needs six fields: {line}"));
        }
        hits.push(Hit {
            drum: f[0].to_string(),
            perspective: Perspective::parse(f[1]).ok_or_else(|| format!("perspective {}", f[1]))?,
            layer: f[2].parse().map_err(|_| format!("layer {}", f[2]))?,
            channel: f[4].parse().map_err(|_| format!("channel {}", f[4]))?,
            path: PathBuf::from(f[5]),
        });
    }
    Ok(hits)
}

/// A hit as a mono sound: a mono file's mean, or one channel of a multichannel file.
pub fn load(hit: &Hit) -> Result<Sound, String> {
    use mxm_audio_file_decode::{AtLimit, Keep, Limits};
    let limits = Limits::new(44_100 * 30, AtLimit::Stop, Keep::First(8));
    let d = mxm_audio_file_decode::decode_file(&hit.path, &limits)
        .map_err(|e| format!("{}: {e:?}", hit.path.display()))?;
    let n = d.channels.max(1);
    let samples: Vec<f32> = if hit.channel == 0 {
        d.interleaved
            .chunks(n)
            .map(|fr| fr.iter().sum::<f32>() / fr.len() as f32)
            .collect()
    } else {
        let c = hit.channel - 1;
        if c >= n {
            return Err(format!(
                "{}: no channel {}",
                hit.path.display(),
                hit.channel
            ));
        }
        d.interleaved.iter().skip(c).step_by(n).copied().collect()
    };
    let name = hit
        .path
        .file_stem()
        .map_or_else(|| "take".to_string(), |s| s.to_string_lossy().to_string());
    Ok(Sound::new(name, d.sample_rate, samples))
}

pub fn read(sound: &Sound) -> Report {
    describe_with(
        sound,
        &Options {
            family: Some(Family::Percussive),
            without_perception: true,
            ..Options::default()
        },
    )
}

/// One layer at one listening point: its takes, as read.
pub struct Target {
    /// Its session's listening point (`Problem::points`).
    pub point: usize,
    pub layer: u32,
    /// 0 soft, 1 middle, 2 hard.
    pub slot: usize,
    pub takes: Vec<Report>,
    pub files: Vec<PathBuf>,
    pub rate: u32,
    pub seconds: f64,
    /// The takes' first swing: +1 or −1 by majority.
    pub polarity: f64,
    /// The takes' mean K-weighted body loudness (RMS), which a render is matched to.
    pub body: f32,
    /// The first take, for a listening page.
    pub first: Sound,
}

/// One fitted dimension on the unit interval: linear or logarithmic between its bounds.
#[derive(Clone, Copy)]
pub struct Axis {
    pub name: &'static str,
    pub lo: f64,
    pub hi: f64,
    pub log: bool,
}

impl Axis {
    pub fn at(&self, u: f64) -> f64 {
        let u = u.clamp(0.0, 1.0);
        if self.log {
            (self.lo.ln() + u * (self.hi.ln() - self.lo.ln())).exp()
        } else {
            self.lo + u * (self.hi - self.lo)
        }
    }

    pub fn inverse(&self, v: f64) -> f64 {
        let u = if self.log {
            (v.ln() - self.lo.ln()) / (self.hi.ln() - self.lo.ln())
        } else {
            (v - self.lo) / (self.hi - self.lo)
        };
        u.clamp(0.0, 1.0)
    }
}

pub const fn axis(name: &'static str, lo: f64, hi: f64, log: bool) -> Axis {
    Axis { name, lo, hi, log }
}

pub fn thresholds() -> Thresholds {
    Thresholds::literature()
}

/// A comparison's cost: each compared reading's difference in thresholds beyond the takes' spread,
/// capped, weighted by its window's salience; each reading the takes hold that the render lacks,
/// `MISSING_UNITS`.
/// The part of the sound a step works on, by frequency and time (`--bands lo,hi` in Hz, `--window
/// lo,hi` in ms): the owner, 2026-09-29, "You could keep the separate parts of the model". A
/// synthesized kick's elements are separate, but the listener hears their sum; fitting the body
/// against the low bands and the click against the attack's top, each holding the others, keeps each
/// search small. A reading counts when its band and window overlap the focus; one without a band or
/// a window always does. Unset, everything counts.
pub static BANDS: std::sync::OnceLock<(f64, f64)> = std::sync::OnceLock::new();
pub static WINDOW: std::sync::OnceLock<(f64, f64)> = std::sync::OnceLock::new();

pub fn in_focus(band_hz: Option<(f64, f64)>, window_ms: Option<(f64, f64)>) -> bool {
    let overlaps = |range: Option<&(f64, f64)>, span: Option<(f64, f64)>| match (range, span) {
        (Some(&(lo, hi)), Some((a, b))) => b > lo && a < hi,
        _ => true,
    };
    overlaps(BANDS.get(), band_hz) && overlaps(WINDOW.get(), window_ms)
}

/// The two sounds take a reading of one mode from different modes (`flips_as_one`): the rest pitch,
/// when the listener says its two values are different modes (`detail`), or the strongest mode,
/// when they lie further apart than the listener's own tolerance for one mode (`PERSISTS`).
pub fn mode_flip(f: &mxm_listening::compare::Finding) -> bool {
    match f.id {
        "pitch.rest" => f.detail.is_some(),
        "pitch.strongest" => {
            f.reference > 0.0
                && (f.candidate / f.reference - 1.0).abs() > mxm_listening::parts::pitch::PERSISTS
        }
        _ => false,
    }
}

/// A flip of one mode reading to another mode counts as one difference of `MISSING_UNITS`, not as
/// its size in cents: the synth fit's loss (`--flips cents` turns it off). On Virtuosity's wires-off snare the
/// take's late 839 and 335 Hz modes stand 0.2 dB apart, and the render's rest pitch read 226 Hz:
/// 66 thresholds, the strongest mode 219, where a reading is most often 1 to 10 — whichever way the
/// model tipped a near tie the search chased it, and the softer layers swung by ten from build to
/// build. Off, the loss is the one the physical fit's searches were made with.
pub static FLIPS_AS_ONE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

pub fn cost(c: &Comparison, takes: &Report) -> f64 {
    let flips_as_one = FLIPS_AS_ONE.get().copied().unwrap_or(false);
    // Only the listener's parts a step works on count (`--parts`); every part otherwise.
    let counted = |part: &str| PARTS.get().is_none_or(|p| p.iter().any(|q| q == part));
    // A reading in the room's tail is not missing from a render that is silent there.
    let held: usize = takes
        .sections
        .iter()
        .filter(|s| s.part != "artefacts" && counted(s.part))
        .flat_map(|s| &s.readings)
        .filter(|r| r.value.is_some() && !in_room(r.id, r.window_ms))
        .filter(|r| in_focus(r.band_hz, r.window_ms))
        .count();
    let compared = c
        .findings
        .iter()
        .filter(|f| {
            counted(f.part) && !in_room(f.id, f.window_ms) && in_focus(f.band_hz, f.window_ms)
        })
        .filter(|f| !(bleed(f) && f.candidate <= f.reference))
        .count();
    let missing = held.saturating_sub(compared) as f64;
    c.findings
        .iter()
        .filter(|f| counted(f.part) && in_focus(f.band_hz, f.window_ms))
        .filter(|f| !room(f))
        .filter(|f| !f.file_property && !(bleed(f) && f.candidate <= f.reference))
        // When the rest pitches are different modes, the readings taken at the rest pitch differ
        // because of it (the listener's `detail` says so): one cause, which `pitch.rest` already
        // counts. Counted again, a switch of the rest rule moved the loss by 150 at once and walled
        // off the drum whose fundamental a pillow kills.
        .filter(|f| !(mxm_listening::compare::AT_REST_PITCH.contains(&f.id) && f.detail.is_some()))
        .map(|f| {
            // Only what lies beyond the takes' own spread counts, as the listener's established
            // differences do: a reading the takes disagree on (a kick's glide in a 40 ms window
            // holds two or three periods) cannot steer the fit.
            let d = (f.candidate - f.reference).abs();
            let beyond = if d > 0.0 {
                (d - f.spread.unwrap_or(0.0)).max(0.0) / d
            } else {
                0.0
            };
            let units = if flips_as_one && mode_flip(f) {
                f.units.min(MISSING_UNITS)
            } else {
                f.units
            };
            CAP_UNITS * (units * beyond / CAP_UNITS).ln_1p() * f.salience
        })
        .sum::<f64>()
        + missing * MISSING_UNITS * 0.5
}

/// A take's fundamental while it is loud: the lowest line within 12 dB of the strongest in its
/// 10–60 ms mode window. A pillowed kick's late rest is a surviving (1,1), 1.5–1.7 times higher.
pub fn early_fundamental(r: &Report) -> Option<f64> {
    let table = r
        .sections
        .iter()
        .flat_map(|s| &s.tables)
        .find(|t| t.id == "pitch.modes" && t.window_ms.is_some_and(|w| w.0 < 20.0))?;
    let rows: Vec<(f64, f64)> = table
        .rows
        .iter()
        .filter_map(|row| {
            Some((
                row.first().copied().flatten()?,
                row.get(2).copied().flatten()?,
            ))
        })
        .collect();
    let top = rows.iter().map(|r| r.1).fold(f64::NEG_INFINITY, f64::max);
    rows.iter()
        .filter(|r| r.1 >= top - 12.0)
        .map(|r| r.0)
        .min_by(f64::total_cmp)
}

/// A deterministic normal draw: `mxm-rng`'s xorshift64* through Box–Muller, each uniform taken at
/// the centre of its step so neither is ever zero.
pub fn normal(rng: &mut Xorshift64Star) -> f64 {
    let mut uniform = || ((rng.next_u64() >> 11) as f64 + 0.5) / (1u64 << 53) as f64;
    let (u, v) = (uniform(), uniform());
    (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
}

/// The takes loaded without the listener's reading of each (`Target::takes` empty, the polarity
/// positive): for a caller that compares levels only (the synth fit's `solve`), whose setup the
/// readings took most of. Off, every target is as it was.
pub static UNREAD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// One listening point's targets: the layers at its softest tenth, its middle and its loudest tenth.
pub fn session_targets(
    mine: &[&Hit],
    p: Perspective,
    point: usize,
    targets: &mut Vec<Target>,
) -> Result<(), String> {
    let mut layers: Vec<u32> = mine
        .iter()
        .filter(|h| h.perspective == p)
        .map(|h| h.layer)
        .collect();
    layers.sort_unstable();
    layers.dedup();
    let pick = |q: f64| layers[((layers.len() - 1) as f64 * q).round() as usize];
    let chosen = [pick(0.1), pick(0.5), pick(0.9)];
    for (slot, &layer) in chosen.iter().enumerate() {
        if slot > 0 && layer == chosen[slot - 1] {
            continue;
        }
        // Only the layers asked for (`--layers 8`): a fine-tuning step works one layer.
        if LAYERS.get().is_some_and(|only| !only.contains(&layer)) {
            continue;
        }
        let files: Vec<&Hit> = mine
            .iter()
            .copied()
            .filter(|h| h.perspective == p && h.layer == layer)
            .collect();
        let sounds: Vec<Sound> = files.iter().map(|h| load(h)).collect::<Result<_, _>>()?;
        let rate = sounds[0].rate;
        let mut lengths: Vec<f64> = sounds.iter().map(Sound::duration_s).collect();
        lengths.sort_by(f64::total_cmp);
        let seconds = lengths[lengths.len() / 2].clamp(0.8, 1.6);
        let takes: Vec<Report> = if UNREAD.get().copied().unwrap_or(false) {
            Vec::new()
        } else {
            sounds.iter().map(read).collect()
        };
        let body = sounds
            .iter()
            .map(|s| mxm_listening::prep::body_rms(&s.samples, s.rate))
            .sum::<f32>()
            / sounds.len() as f32;
        let signs: Vec<f64> = takes
            .iter()
            .filter_map(|r| r.find("attack.polarity", None).and_then(|x| x.value))
            .collect();
        let polarity = if signs.iter().sum::<f64>() >= 0.0 {
            1.0
        } else {
            -1.0
        };
        targets.push(Target {
            point,
            layer,
            slot,
            takes,
            files: files.iter().map(|h| h.path.clone()).collect(),
            rate,
            seconds,
            polarity,
            body,
            first: sounds[0].clone(),
        });
    }
    Ok(())
}

/// A room for the comparison only (`--room gain,t60`), never part of the drum: the takes were
/// recorded in one, and a damped kick falls into its early reflections within 50–150 ms, so the
/// comparison hears the render in a room like it (mxm-drum-machine's `docs/drum-model-fitting.md`
/// §7, *Tell the drum from the room*). An eight-line feedback delay network with a Householder mix,
/// each line losing what the T60 asks for its length; the render plus `gain` times the network's
/// output.
pub static ROOM: std::sync::OnceLock<(f64, f64)> = std::sync::OnceLock::new();

thread_local! {
    /// The room's level for the render in hand, when a search places it (`room_gain` axis).
    pub static ROOM_GAIN: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}

/// The kit around the drum, for the comparison only (`--kit FILE`), never part of the drum. Big
/// Rusty's kick was recorded with the whole kit set up: the snare (wires on) and the toms ring in
/// sympathy with every kick and the kick's microphone hears them. Its takes hold the snare's 109 and
/// 153 Hz modes (the snare's own recordings) at 111–113 and 149–158 Hz, the 15- and 18-inch toms' 91
/// and 65 Hz at 88–91 and 61–63 Hz; the hard takes' strongest line from 60 ms is the snare's. So the
/// comparison hears a render with the kit it was recorded in: each line a band-pass resonator at
/// its pitch with its decay, driven by the render and added at its coupling level, and the snare's
/// wires as noise above 2 kHz that follows the resonators' motion (the wires rattle as the snare's
/// head moves). One coupling level per line holds for every layer: a property of the recording,
/// found by `tune_kit` with the voice held. The file has one line per resonator, `hz<TAB>t60_s<TAB>
/// level_db`, and optionally `buzz<TAB>0<TAB>level_db`.
pub static KIT: std::sync::OnceLock<Vec<KitLine>> = std::sync::OnceLock::new();

/// One of the kit's lines (see `KIT`); `hz` 0 is the wires' buzz.
#[derive(Debug, Clone, Copy)]
pub struct KitLine {
    pub hz: f64,
    pub t60: f64,
    pub level_db: f64,
}

thread_local! {
    /// The kit's levels for the render in hand, while `tune_kit` tries them.
    pub static KIT_LEVELS: std::cell::RefCell<Option<Vec<f64>>> = const { std::cell::RefCell::new(None) };
}

/// Read a kit file (`KIT`).
pub fn read_kit(path: &Path) -> Result<Vec<KitLine>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() < 3 {
                return Err(format!("a kit line needs hz, t60 and level: {l}"));
            }
            let hz = if f[0] == "buzz" {
                0.0
            } else {
                f[0].parse().map_err(|_| format!("kit hz {}", f[0]))?
            };
            Ok(KitLine {
                hz,
                t60: f[1].parse().map_err(|_| format!("kit t60 {}", f[1]))?,
                level_db: f[2].parse().map_err(|_| format!("kit level {}", f[2]))?,
            })
        })
        .collect()
}

/// Write a kit file with these levels.
pub fn write_kit(path: &Path, lines: &[KitLine]) -> Result<(), String> {
    let mut text =
        String::from("# hz\tt60_s\tlevel_db — the kit around the drum, for the comparison only\n");
    for l in lines {
        if l.hz > 0.0 {
            text.push_str(&format!("{}\t{}\t{}\n", l.hz, l.t60, l.level_db));
        } else {
            text.push_str(&format!("buzz\t0\t{}\n", l.level_db));
        }
    }
    std::fs::write(path, text).map_err(|e| e.to_string())
}

/// The trapezoidal state-variable filter's band output, unity at its centre
/// (mxm-kit's `docs/filters/02-topologies.md` §2.2).
struct Band {
    k: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    ic1: f64,
    ic2: f64,
}

impl Band {
    fn new(hz: f64, q: f64, rate: f64) -> Self {
        let g = (std::f64::consts::PI * hz.clamp(1.0, 0.45 * rate) / rate).tan();
        let k = 1.0 / q.max(0.05);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        Self {
            k,
            a1,
            a2,
            a3: g * a2,
            ic1: 0.0,
            ic2: 0.0,
        }
    }

    fn tick(&mut self, v0: f64) -> (f64, f64) {
        let v3 = v0 - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (self.k * v1, v0 - self.k * v1 - v2)
    }
}

/// Add the kit around the drum (`KIT`) to a render; nothing when no kit is given.
pub fn add_kit(x: &mut [f32], rate: u32) {
    let Some(kit) = KIT.get() else {
        return;
    };
    let levels: Vec<f64> = KIT_LEVELS
        .with(|l| l.borrow().clone())
        .unwrap_or_else(|| kit.iter().map(|l| l.level_db).collect());
    let fs = f64::from(rate);
    let gain = |db: f64| {
        if db <= -79.999 {
            0.0
        } else {
            10f64.powf(db / 20.0)
        }
    };
    // A resonator rings for its T60 when its Q is π·f·T60/ln 1000.
    let mut lines: Vec<(Band, f64)> = kit
        .iter()
        .zip(&levels)
        .filter(|(l, _)| l.hz > 0.0)
        .map(|(l, &db)| {
            let q = std::f64::consts::PI * l.hz * l.t60 / 1000f64.ln();
            (Band::new(l.hz, q, fs), gain(db))
        })
        .collect();
    let buzz = kit
        .iter()
        .zip(&levels)
        .find(|(l, _)| l.hz == 0.0)
        .map_or(0.0, |(_, &db)| gain(db));
    if lines.iter().all(|(_, g)| *g == 0.0) && buzz == 0.0 {
        return;
    }
    // The wires: white noise above 2 kHz, following the lines' summed motion (a 2 ms follower).
    let mut wires = Band::new(2_000.0, std::f64::consts::FRAC_1_SQRT_2, fs);
    let mut wires2 = Band::new(2_000.0, std::f64::consts::FRAC_1_SQRT_2, fs);
    let follow = 1.0 - (-1.0 / (0.002 * fs)).exp();
    let (mut envelope, mut noise) = (0.0f64, Xorshift64Star::from_state(0x2545_F491_4F6C_DD1D));
    for sample in x.iter_mut() {
        let dry = f64::from(*sample);
        let mut ring = 0.0;
        let mut motion = 0.0;
        for (band, g) in &mut lines {
            let y = band.tick(dry).0;
            ring += *g * y;
            motion += y;
        }
        let mut wet = ring;
        if buzz > 0.0 {
            envelope += follow * (motion.abs() - envelope);
            let white = noise.bipolar_f64();
            let high = wires2.tick(wires.tick(white).1).1;
            wet += buzz * envelope * high;
        }
        *sample = (dry + wet) as f32;
    }
}

/// Narrow each of the kit's levels in turn (`tune`'s parallel bisection, over −80 to 0 dB), the voice
/// held: the coupling of the recording's kit, found once per drum.
pub fn tune_kit<V: Voice>(problem: &V, x: &[f64], signs: &[f64], passes: usize) -> Vec<KitLine> {
    let Some(kit) = KIT.get() else {
        return Vec::new();
    };
    let k = std::thread::available_parallelism().map_or(8, |n| n.get().clamp(4, 16));
    let mut levels: Vec<f64> = kit.iter().map(|l| l.level_db).collect();
    let loss_at = |levels: &[f64]| {
        KIT_LEVELS.with(|l| *l.borrow_mut() = Some(levels.to_vec()));
        evaluate(problem, x, signs, false).0
    };
    let mut best = loss_at(&levels);
    println!("  tune-kit: start {best:.2}");
    let (lo_db, hi_db) = (-80.0f64, 0.0f64);
    for pass in 0..passes.max(1) {
        let before = best;
        for i in 0..levels.len() {
            let (mut lo, mut hi) = (lo_db, hi_db);
            let mut rounds = 0;
            while hi - lo > 0.3 && rounds < 6 {
                let points: Vec<f64> = (0..k)
                    .map(|j| lo + (hi - lo) * (j as f64 + 0.5) / k as f64)
                    .collect();
                let losses: Vec<f64> = std::thread::scope(|s| {
                    let handles: Vec<_> = points
                        .iter()
                        .map(|&db| {
                            let mut trial = levels.clone();
                            trial[i] = db;
                            s.spawn(move || loss_at(&trial))
                        })
                        .collect();
                    handles
                        .into_iter()
                        .map(|h| h.join().expect("a worker"))
                        .collect()
                });
                let (j, loss) = losses
                    .iter()
                    .copied()
                    .enumerate()
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .expect("points");
                if loss < best {
                    best = loss;
                    levels[i] = points[j];
                }
                let step = (hi - lo) / k as f64;
                (lo, hi) = ((levels[i] - step).max(lo_db), (levels[i] + step).min(hi_db));
                rounds += 1;
            }
            let name = if kit[i].hz > 0.0 {
                format!("{:.0} Hz", kit[i].hz)
            } else {
                "wires".to_string()
            };
            println!(
                "  pass {pass}: {name:8} {:.1} dB, loss {best:.2}",
                levels[i]
            );
        }
        if before - best < 0.5 {
            break;
        }
    }
    KIT_LEVELS.with(|l| *l.borrow_mut() = None);
    kit.iter()
        .zip(&levels)
        .map(|(l, &db)| KitLine { level_db: db, ..*l })
        .collect()
}

pub fn add_room(x: &mut [f32], rate: u32) {
    let Some(&(gain, t60)) = ROOM.get() else {
        return;
    };
    let gain = ROOM_GAIN.with(|g| g.get()).unwrap_or(gain);
    if gain <= 0.0 || t60 <= 0.0 {
        return;
    }
    // Mutually prime line lengths, 11–43 ms: dense and colourless enough for a comparison.
    const MS: [f64; 8] = [11.3, 14.9, 19.1, 23.3, 27.7, 31.9, 37.1, 43.3];
    let fs = f64::from(rate);
    let lengths: Vec<usize> = MS.iter().map(|ms| (ms * fs / 1000.0) as usize).collect();
    let losses: Vec<f64> = lengths
        .iter()
        .map(|&n| 10f64.powf(-3.0 * n as f64 / (t60 * fs)))
        .collect();
    let mut lines: Vec<Vec<f64>> = lengths.iter().map(|&n| vec![0.0; n]).collect();
    let mut at = [0usize; 8];
    let dry: Vec<f64> = x.iter().map(|&s| f64::from(s)).collect();
    for (i, sample) in x.iter_mut().enumerate() {
        let outs: Vec<f64> = (0..8).map(|k| lines[k][at[k]] * losses[k]).collect();
        let sum: f64 = outs.iter().sum();
        let wet = sum / 8.0;
        for k in 0..8 {
            // Householder: each line gets the input and the others' outputs less twice the mean.
            let feed = outs[k] - 2.0 * sum / 8.0 + dry[i] * if k % 2 == 0 { 1.0 } else { -1.0 };
            lines[k][at[k]] = feed;
            at[k] = (at[k] + 1) % lengths[k];
        }
        *sample = (dry[i] + gain * wet) as f32;
    }
}

/// The layers a search reads (`--layers 8,13`); every picked layer otherwise.
pub static LAYERS: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();

/// The fast loop also reads each take against the others (`--yardstick yes`).
pub static YARDSTICK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// The fast loop also reads the takes of other layers of the same drum against this layer's
/// (`--neighbours 7,9`), each matched to this layer's body loudness and counted as the renders are:
/// how far the real drum is from itself one velocity step away.
pub static NEIGHBOURS: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();

/// The fast loop prints the attack's first 15 ms (`--shape yes`), or as many as asked (`--shape 60`).
pub static ATTACK_SHAPE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

/// Every candidate's velocities follow from the takes' loudness (`--map-velocity yes`).
pub static MAP_VELOCITY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Where a recording's room takes over from its drum, ms (`--room-after 150`): a damped drum dead by
/// then leaves the room's tail, which the model does not carry. From there a reading counts only one
/// way — the render may not ring louder or longer than the takes — and readings that take their
/// meaning from the tail (the rest pitch and what is read against it, the late spectrum) not at all.
pub static ROOM_AFTER: std::sync::OnceLock<f64> = std::sync::OnceLock::new();

/// Whether a reading lies in the room's tail (`--room-after`), or takes its meaning from it.
pub fn in_room(id: &str, window_ms: Option<(f64, f64)>) -> bool {
    let Some(&after) = ROOM_AFTER.get() else {
        return false;
    };
    let tail_reading = matches!(
        id,
        "decay.t40"
            | "decay.fall_20_40"
            | "decay.late_slope"
            | "decay.end_level"
            | "decay.digital_silence"
    );
    window_ms.is_some_and(|w| w.0 >= after)
        || tail_reading
        || mxm_listening::compare::AT_REST_PITCH.contains(&id)
        || matches!(id, "pitch.rest" | "pitch.rest_t60" | "pitch.strongest")
}

/// Whether the room rule leaves this finding out of the cost.
pub fn room(f: &mxm_listening::compare::Finding) -> bool {
    if !in_room(f.id, f.window_ms) {
        return false;
    }
    // Louder, longer or slower-falling than the takes still counts: the room only adds.
    let one_way = matches!(
        f.id,
        "decay.late_level"
            | "decay.end_level"
            | "decay.t40"
            | "decay.fall_20_40"
            | "decay.late_slope"
            | "perception.loudness"
            | "perception.loudness_peak"
    );
    !(one_way && f.candidate > f.reference)
}

/// The listener's parts of the sound a search counts (`--parts attack,decay`): a fine-tuning step
/// searches its own settings against its own part (`plans/plan-mxm-model-drums-kick-alike.md` §4).
pub static PARTS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// Settings held at their start (`--freeze a,b`, by the names `Problem::name_of` gives): a search
/// leaves them where they are.
pub static FROZEN: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// What a fit asks of the voice it fits: its setting's layout, its layers' velocities, the
/// comparison room's level, and a render. Everything else — the takes, the listener's comparison,
/// the cost, the search, the fast loop — is the same for every voice, so two voices are judged
/// alike.
pub trait Voice: Sync {
    /// Settings in all.
    fn dims(&self) -> usize;
    /// The setting a name spells, if any.
    fn index_of(&self, name: &str) -> Option<usize>;
    /// Setting `i`'s axis.
    fn axis_of(&self, i: usize) -> Axis;
    /// The layers a fit reads.
    fn targets(&self) -> &[Target];
    /// The velocity setting `x` gives layer `slot` (0 soft, 1 middle, 2 hard) at listening point
    /// `point`.
    fn velocity(&self, x: &[f64], point: usize, slot: usize) -> f64;
    /// The comparison room's level this setting asks for.
    fn room_gain(&self, x: &[f64]) -> f64;
    /// The voice at listening point `point`, struck at `velocity` after 5 ms of silence, `seconds`
    /// long after it, at `rate`, as it comes out: before the room and any level match.
    fn raw(&self, x: &[f64], point: usize, velocity: f64, rate: f64, seconds: f64) -> Vec<f32>;
    /// A render's name.
    fn label(&self, t: &Target) -> String;
    /// Each layer's velocity from the takes' loudness, as a search applies it to every candidate.
    fn map_velocities_quiet(&self, x: &mut [f64]);
}

/// A target's render, heard in the comparison room and matched to the takes' body loudness, with
/// `sign` on it; `None` when it is silent or not finite.
pub fn render_target<V: Voice>(
    voice: &V,
    x: &[f64],
    t: &Target,
    sign: f64,
    seconds: f64,
) -> Option<Sound> {
    ROOM_GAIN.with(|g| g.set(Some(voice.room_gain(x))));
    let velocity = voice.velocity(x, t.point, t.slot);
    let rate = f64::from(t.rate);
    let mut out = voice.raw(x, t.point, velocity, rate, seconds);
    if out.iter().any(|s| !s.is_finite()) || out.iter().all(|s| *s == 0.0) {
        return None;
    }
    // Matched to the takes' body loudness, so a level reading compares the sound's shape (its
    // peak against its body), not the model's arbitrary gain.
    add_kit(&mut out, t.rate);
    add_room(&mut out, t.rate);
    let own = mxm_listening::prep::body_rms(&out, t.rate);
    if own <= 0.0 {
        return None;
    }
    let g = sign as f32 * t.body / own;
    Some(Sound::new(
        voice.label(t),
        t.rate,
        out.iter().map(|s| s * g).collect(),
    ))
}

/// The loss of one setting over every target, and each target's comparison.
pub fn evaluate<V: Voice>(
    problem: &V,
    x: &[f64],
    signs: &[f64],
    keep: bool,
) -> (f64, Vec<Option<Comparison>>) {
    let t = thresholds();
    let v = Vocabulary::owner();
    let mut total = 0.0;
    let mut kept = Vec::new();
    // Velocities follow from the takes' loudness, per setting (`--map-velocity yes`).
    let mapped;
    let x = if MAP_VELOCITY.get().copied().unwrap_or(false) && !MAPPED.with(|m| m.get()) {
        let mut m = x.to_vec();
        problem.map_velocities_quiet(&mut m);
        mapped = m;
        &mapped[..]
    } else {
        x
    };
    for (target, sign) in problem.targets().iter().zip(signs) {
        let Some(sound) = render_target(problem, x, target, *sign, target.seconds) else {
            return (f64::INFINITY, Vec::new());
        };
        let report = read(&sound);
        let refs: Vec<&Report> = target.takes.iter().collect();
        let c = compare_to_set(&refs, &report, &t, &v, "takes");
        total += cost(&c, &target.takes[0]);
        if keep {
            kept.push(Some(c));
        }
    }
    (total / problem.targets().len() as f64, kept)
}

/// Each target's sign: the takes' first swing against the render's own.
pub fn signs_for<V: Voice>(problem: &V, x: &[f64]) -> Vec<f64> {
    problem
        .targets()
        .iter()
        .map(|t| {
            let own = render_target(problem, x, t, 1.0, t.seconds)
                .map(|s| read(&s))
                .and_then(|r| r.find("attack.polarity", None).and_then(|x| x.value))
                .unwrap_or(1.0);
            if own * t.polarity < 0.0 { -1.0 } else { 1.0 }
        })
        .collect()
}

/// The cross-entropy search from `start`, its spread starting at `sigma0` on the unit cube: the best
/// setting found and its loss.
pub fn search<V: Voice>(
    problem: &V,
    start: &[f64],
    signs: &[f64],
    gens: usize,
    pop: usize,
    seed: u64,
    sigma0: f64,
) -> (Vec<f64>, f64) {
    let n = problem.dims();
    let mut mean = start.to_vec();
    let mut sigma = vec![sigma0; n];
    let mut rng = Xorshift64Star::from_state(seed.max(1) ^ 0x9E37_79B9_7F4A_7C15);
    let elite = (pop / 4).max(2);
    let (mut best_x, mut best) = (mean.clone(), evaluate(problem, &mean, signs, false).0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let frozen: Vec<bool> = (0..n)
        .map(|i| {
            FROZEN
                .get()
                .is_some_and(|f| f.iter().any(|name| problem.index_of(name) == Some(i)))
        })
        .collect();
    for g in 0..gens {
        let candidates: Vec<Vec<f64>> = (0..pop)
            .map(|_| {
                (0..n)
                    .map(|i| {
                        let step = if frozen[i] {
                            0.0
                        } else {
                            sigma[i] * normal(&mut rng)
                        };
                        (mean[i] + step).clamp(0.0, 1.0)
                    })
                    .collect()
            })
            .collect();
        let losses: Vec<f64> = std::thread::scope(|s| {
            let chunks: Vec<_> = candidates
                .chunks(candidates.len().div_ceil(threads))
                .map(|chunk| {
                    s.spawn(move || {
                        chunk
                            .iter()
                            .map(|x| evaluate(problem, x, signs, false).0)
                            .collect::<Vec<f64>>()
                    })
                })
                .collect();
            chunks
                .into_iter()
                .flat_map(|h| h.join().expect("a worker"))
                .collect()
        });
        let mut order: Vec<usize> = (0..pop).collect();
        order.sort_by(|a, b| losses[*a].total_cmp(&losses[*b]));
        if losses[order[0]] < best {
            best = losses[order[0]];
            best_x = candidates[order[0]].clone();
        }
        for i in 0..n {
            let m = order[..elite]
                .iter()
                .map(|&k| candidates[k][i])
                .sum::<f64>()
                / elite as f64;
            let var = order[..elite]
                .iter()
                .map(|&k| (candidates[k][i] - m).powi(2))
                .sum::<f64>()
                / elite as f64;
            // Smoothed toward the elite, with a floor so a dimension never freezes early.
            mean[i] = 0.3 * mean[i] + 0.7 * m;
            sigma[i] = (0.3 * sigma[i] + 0.7 * var.sqrt()).max(0.02);
        }
        println!(
            "  gen {g:2}: best {:.2}, generation's best {:.2}, median {:.2}",
            best,
            losses[order[0]],
            losses[order[pop / 2]]
        );
    }
    (best_x, best)
}

thread_local! {
    /// Set while `tune` judges candidates at velocities it mapped once for the setting in hand, so
    /// `evaluate` does not map them again for every candidate.
    static MAPPED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A first try aimed at the takes' measurements, for a voice whose settings do not map one to one
/// onto them (the physical kick): each named setting is set so the middle layer's render reads what
/// the middle layer's takes read on its aim (`batter_hz` at `pitch.rest`, `loss_low_s` at
/// `decay.late_slope`, …). A round renders 16 points across the setting's range at once and keeps
/// the one whose reading lands nearest, if nearer than the current setting's; a second round does the
/// same across the step around it. The list is gone through `passes` times, since the settings pull
/// on each other's readings. A setting never moves away from its aim: a first version always took the
/// round's nearest point, and a second pass threw a good first pass away (a pillow at its bound, the
/// first stage at −456 dB/s against −76).
pub fn calibrate<V: Voice>(
    problem: &V,
    start: &[f64],
    signs: &[f64],
    aims: &[(usize, String, String)],
    passes: usize,
) -> Vec<f64> {
    let Some((t, sign)) = problem
        .targets()
        .iter()
        .zip(signs)
        .find(|(t, _)| t.slot == 1)
        .or_else(|| problem.targets().iter().zip(signs).next())
    else {
        return start.to_vec();
    };
    let reading = |r: &Report, id: &str| r.find(id, None).and_then(|x| x.value);
    let k = 16;
    let mut x = start.to_vec();
    if MAP_VELOCITY.get().copied().unwrap_or(false) {
        problem.map_velocities_quiet(&mut x);
    }
    for pass in 0..passes.max(1) {
        for (i, name, id) in aims {
            let i = *i;
            let takes: Vec<f64> = t.takes.iter().filter_map(|r| reading(r, id)).collect();
            if takes.is_empty() {
                println!("  calibrate: the takes have no {id}; {name} left");
                continue;
            }
            let aim = takes.iter().sum::<f64>() / takes.len() as f64;
            let (mut lo, mut hi) = (0.0f64, 1.0f64);
            let mut got = render_target(problem, &x, t, *sign, t.seconds)
                .and_then(|sound| reading(&read(&sound), id))
                .unwrap_or(f64::NAN);
            for _ in 0..2 {
                let points: Vec<f64> = (0..k)
                    .map(|j| lo + (hi - lo) * (j as f64 + 0.5) / k as f64)
                    .collect();
                let values: Vec<Option<f64>> = std::thread::scope(|s| {
                    let handles: Vec<_> = points
                        .iter()
                        .map(|&u| {
                            let mut c = x.clone();
                            c[i] = u;
                            s.spawn(move || {
                                render_target(problem, &c, t, *sign, t.seconds)
                                    .and_then(|sound| reading(&read(&sound), id))
                            })
                        })
                        .collect();
                    handles
                        .into_iter()
                        .map(|h| h.join().expect("a worker"))
                        .collect()
                });
                let Some((j, v)) = values
                    .iter()
                    .enumerate()
                    .filter_map(|(j, v)| v.map(|v| (j, v)))
                    .min_by(|a, b| (a.1 - aim).abs().total_cmp(&(b.1 - aim).abs()))
                else {
                    break;
                };
                if got.is_nan() || (v - aim).abs() < (got - aim).abs() {
                    x[i] = points[j];
                    got = v;
                }
                let step = (hi - lo) / k as f64;
                (lo, hi) = ((x[i] - step).max(0.0), (x[i] + step).min(1.0));
            }
            println!(
                "  calibrate pass {pass}: {name:16} {:.4} — {id} {got:.2} against the takes' {aim:.2}",
                problem.axis_of(i).at(x[i])
            );
        }
    }
    x
}

/// The owner's method (2026-09-29): "I would analyse the real drum. See what the measurements said
/// and then try to hit that sound in first try. Then do something on each side of that parameter wise
/// and see if I got close or further to the original. Then I would take another parameter and do the
/// same again. And continue with every parameter. Then I would start from the beginning and do it
/// again. Until it gets no better." From a start taken from the takes' measurements, each setting in
/// turn is tried one step to each side (both rendered at once); the setting moves to the side the
/// listener finds closer, or its step halves. Passes repeat until one brings nothing and every step
/// is fine. Two renders a setting a pass, where `tune`'s whole-range narrowing takes 48: a scan of the
/// whole range only pays where the start is far from the answer, and a measured start is not.
pub fn step_search<V: Voice>(
    problem: &V,
    start: &[f64],
    signs: &[f64],
    params: &[(usize, String)],
    first_step: f64,
    passes: usize,
) -> (Vec<f64>, f64) {
    const FINEST: f64 = 0.01;
    let map = MAP_VELOCITY.get().copied().unwrap_or(false);
    let params: Vec<&(usize, String)> = params
        .iter()
        .filter(|(_, n)| !(map && (n.ends_with("v_mid_share") || n.ends_with("v_soft_share"))))
        .collect();
    let judged = |c: &[f64]| {
        MAPPED.with(|m| m.set(map));
        evaluate(problem, c, signs, false).0
    };
    let mut x = start.to_vec();
    if map {
        problem.map_velocities_quiet(&mut x);
    }
    let mut best = judged(&x);
    let mut steps = vec![first_step; params.len()];
    let mut renders = 1usize;
    println!("  steps: start {best:.2}, first step {first_step} of each range");
    for pass in 0..passes.max(1) {
        let before = best;
        for (p, setting) in params.iter().enumerate() {
            let (i, name) = (setting.0, &setting.1);
            if map {
                problem.map_velocities_quiet(&mut x);
                best = judged(&x);
                renders += 1;
            }
            let (was, step) = (x[i], steps[p]);
            let sides: Vec<f64> = [was - step, was + step]
                .iter()
                .map(|u| u.clamp(0.0, 1.0))
                .filter(|u| (u - was).abs() > 1e-12)
                .collect();
            let losses: Vec<f64> = std::thread::scope(|s| {
                let handles: Vec<_> = sides
                    .iter()
                    .map(|&u| {
                        let mut c = x.clone();
                        c[i] = u;
                        s.spawn(move || judged(&c))
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|h| h.join().expect("a worker"))
                    .collect()
            });
            renders += losses.len();
            match losses
                .iter()
                .copied()
                .enumerate()
                .min_by(|a, b| a.1.total_cmp(&b.1))
            {
                Some((j, loss)) if loss < best => {
                    best = loss;
                    x[i] = sides[j];
                }
                _ => steps[p] = step / 2.0,
            }
            println!(
                "  pass {pass}: {name:16} {:.4} -> {:.4} (step {step:.3}), loss {best:.2}",
                problem.axis_of(i).at(was),
                problem.axis_of(i).at(x[i])
            );
        }
        println!("  pass {pass}: loss {best:.2}, {renders} settings judged so far");
        // Until it gets no better: a pass that gains less than a quarter of a unit, once every step
        // has been halved (a last run crept on by hundredths a pass for an hour), or every step fine.
        if (before - best < 0.25 && steps.iter().all(|&s| s < first_step))
            || steps.iter().all(|&s| s < FINEST)
        {
            break;
        }
    }
    (x, best)
}

/// Narrow each named setting in turn, a parallel bisection (`tune`; the owner, 2026-09-29: "why not
/// do some kind of binary search where you get closer and closer for each search?"). A round renders
/// one point per thread, spread evenly over the setting's current interval, and keeps the interval's
/// two neighbours of the best — the current value when no point beats it — so the interval shrinks
/// by half the thread count each round. The first round spans the whole axis, a coarse look before
/// any narrowing, so a cliff in the loss cannot trap it. Settings are narrowed one after another, and
/// the passes repeat while the loss still falls by more than half a unit, because they interact. A
/// setting only moves where the loss falls: the result is never worse than the start.
pub fn tune<V: Voice>(
    problem: &V,
    start: &[f64],
    signs: &[f64],
    params: &[(usize, String)],
    passes: usize,
) -> (Vec<f64>, f64) {
    let k = std::thread::available_parallelism().map_or(8, |n| n.get().clamp(4, 16));
    // Velocities are mapped once before each setting (`--map-velocity yes`), not for every
    // candidate; the velocity shares are the map's, so they are not narrowed.
    let map = MAP_VELOCITY.get().copied().unwrap_or(false);
    let params: Vec<&(usize, String)> = params
        .iter()
        .filter(|(_, n)| !(map && (n.ends_with("v_mid_share") || n.ends_with("v_soft_share"))))
        .collect();
    let judged = |c: &[f64]| {
        MAPPED.with(|m| m.set(map));
        evaluate(problem, c, signs, false).0
    };
    let mut x = start.to_vec();
    if map {
        problem.map_velocities_quiet(&mut x);
    }
    let mut best = judged(&x);
    println!("  tune: start {best:.2}, {k} points a round");
    for pass in 0..passes.max(1) {
        let before = best;
        for p in &params {
            let (i, name) = (p.0, &p.1);
            if map {
                problem.map_velocities_quiet(&mut x);
                best = judged(&x);
            }
            let was = problem.axis_of(i).at(x[i]);
            let (mut lo, mut hi) = (0.0f64, 1.0f64);
            let mut rounds = 0;
            while hi - lo > 0.004 && rounds < 6 {
                let points: Vec<f64> = (0..k)
                    .map(|j| lo + (hi - lo) * (j as f64 + 0.5) / k as f64)
                    .collect();
                let losses: Vec<f64> = std::thread::scope(|s| {
                    let handles: Vec<_> = points
                        .iter()
                        .map(|&u| {
                            let mut c = x.clone();
                            c[i] = u;
                            s.spawn(move || judged(&c))
                        })
                        .collect();
                    handles
                        .into_iter()
                        .map(|h| h.join().expect("a worker"))
                        .collect()
                });
                let (j, loss) = losses
                    .iter()
                    .copied()
                    .enumerate()
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .expect("points");
                if loss < best {
                    best = loss;
                    x[i] = points[j];
                }
                let step = (hi - lo) / k as f64;
                (lo, hi) = ((x[i] - step).max(0.0), (x[i] + step).min(1.0));
                rounds += 1;
            }
            println!(
                "  pass {pass}: {name:16} {was:.4} -> {:.4}, loss {best:.2}",
                problem.axis_of(i).at(x[i])
            );
        }
        if before - best < 0.5 {
            break;
        }
    }
    (x, best)
}

/// One layer's takes as the fast loop reads them: loaded, read, their mean body loudness and first
/// swing, and the layer's slot among the drum's softest tenth, middle and loudest tenth.
pub struct LayerTakes {
    pub perspective: Perspective,
    pub sounds: Vec<Sound>,
    pub takes: Vec<Report>,
    pub body: f32,
    pub first_swing: f64,
    pub slot: usize,
}

/// A layer's takes for the fast loop (`fast_loop`).
pub fn layer_takes(hits: &[Hit], drum: &str, layer: u32) -> Result<LayerTakes, String> {
    let mine: Vec<&Hit> = hits.iter().filter(|h| h.drum == drum).collect();
    let perspective = mine.first().ok_or("no hits for that drum")?.perspective;
    let files: Vec<&Hit> = mine
        .iter()
        .copied()
        .filter(|h| h.perspective == perspective && h.layer == layer)
        .collect();
    if files.is_empty() {
        return Err(format!("{drum} has no layer {layer}"));
    }
    let sounds: Vec<Sound> = files.iter().map(|h| load(h)).collect::<Result<_, _>>()?;
    let takes: Vec<Report> = sounds.iter().map(read).collect();
    let body = sounds
        .iter()
        .map(|s| mxm_listening::prep::body_rms(&s.samples, s.rate))
        .sum::<f32>()
        / sounds.len() as f32;
    let first_swing: f64 = takes
        .iter()
        .filter_map(|r| r.find("attack.polarity", None).and_then(|x| x.value))
        .sum();
    // The layer's slot among the drum's softest tenth, middle and loudest tenth, as the fit picks.
    let mut layers: Vec<u32> = mine
        .iter()
        .filter(|h| h.perspective == perspective)
        .map(|h| h.layer)
        .collect();
    layers.sort_unstable();
    layers.dedup();
    let pick = |q: f64| layers[((layers.len() - 1) as f64 * q).round() as usize];
    let slot = [pick(0.1), pick(0.5), pick(0.9)]
        .iter()
        .position(|&l| l == layer)
        .unwrap_or(1);
    Ok(LayerTakes {
        perspective,
        sounds,
        takes,
        body,
        first_swing,
        slot,
    })
}

/// The fast loop (mxm-drum-machine's `docs/drum-model-fitting.md` §7): the setting `base` and each
/// `--try` on top of it rendered at this layer's velocity, and the listener's established
/// differences against the layer's takes — only the parts asked for, only before the room — most
/// audible first. With `--yardstick`, each take against the others; with `--neighbours`, other
/// layers' takes; with `--shape`, the envelope a millisecond at a time.
#[allow(clippy::too_many_arguments)]
pub fn fast_loop<V: Voice>(
    voice: &V,
    lt: &LayerTakes,
    hits: &[Hit],
    drum: &str,
    layer: u32,
    base: &[f64],
    tries: &[Vec<(String, f64)>],
    velocity_override: Option<f64>,
    out: &Path,
) -> Result<(), String> {
    let (perspective, sounds, takes, body, first_swing, slot) = (
        lt.perspective,
        &lt.sounds,
        &lt.takes,
        lt.body,
        lt.first_swing,
        lt.slot,
    );
    let mine: Vec<&Hit> = hits.iter().filter(|h| h.drum == drum).collect();
    let refs: Vec<&Report> = takes.iter().collect();
    let apply = |x: &mut Vec<f64>, pairs: &[(String, f64)]| -> Result<(), String> {
        for (k, val) in pairs {
            let i = voice
                .index_of(k)
                .ok_or_else(|| format!("nothing is named {k}"))?;
            x[i] = voice.axis_of(i).inverse(*val);
        }
        Ok(())
    };
    let base = base.to_vec();
    let variants: Vec<Vec<(String, f64)>> = if tries.is_empty() {
        vec![Vec::new()]
    } else {
        tries.to_vec()
    };
    // The yardstick (`--yardstick yes`): each take against the other takes, counted as the renders
    // are, per part — how far one strike of the drum is from the others.
    let counted = |part: &str| PARTS.get().is_none_or(|p| p.iter().any(|q| q == part));
    if YARDSTICK.get().copied().unwrap_or(false) && takes.len() > 2 {
        for k in 0..takes.len() {
            let others: Vec<&Report> = takes
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != k)
                .map(|(_, r)| r)
                .collect();
            let c = compare_to_set(
                &others,
                &takes[k],
                &thresholds(),
                &Vocabulary::owner(),
                "takes",
            );
            let here: Vec<&mxm_listening::compare::Finding> = c
                .audible()
                .filter(|f| {
                    counted(f.part)
                        && !in_room(f.id, f.window_ms)
                        && in_focus(f.band_hz, f.window_ms)
                })
                .filter(|f| !(bleed(f) && f.candidate <= f.reference))
                .collect();
            let mut parts: BTreeMap<&str, usize> = BTreeMap::new();
            for f in &here {
                *parts.entry(f.part).or_default() += 1;
            }
            let largest = here.iter().map(|f| f.units).fold(0.0f64, f64::max);
            // The loss this take would score as a render (`cost`): what a fit's loss is aiming at.
            let loss = cost(&c, others[0]);
            println!(
                "yardstick: take {k} against the others: {} established audible differences here, largest {largest:.1}x, loss {loss:.1} — {:?}",
                here.len(),
                parts
            );
        }
    }
    for &other in NEIGHBOURS.get().map_or(&[][..], |v| &v[..]) {
        for h in mine
            .iter()
            .filter(|h| h.perspective == perspective && h.layer == other)
        {
            let sound = load(h)?;
            let own = mxm_listening::prep::body_rms(&sound.samples, sound.rate);
            if own <= 0.0 {
                continue;
            }
            let g = body / own;
            let matched = Sound::new(
                "neighbour",
                sound.rate,
                sound.samples.iter().map(|s| s * g).collect(),
            );
            let c = compare_to_set(
                &refs,
                &read(&matched),
                &thresholds(),
                &Vocabulary::owner(),
                "takes",
            );
            let here: Vec<&mxm_listening::compare::Finding> = c
                .audible()
                .filter(|f| {
                    counted(f.part)
                        && !in_room(f.id, f.window_ms)
                        && in_focus(f.band_hz, f.window_ms)
                })
                .filter(|f| !(bleed(f) && f.candidate <= f.reference))
                .collect();
            let mut parts: BTreeMap<&str, usize> = BTreeMap::new();
            for f in &here {
                *parts.entry(f.part).or_default() += 1;
            }
            println!(
                "neighbour: {} against layer {layer}'s takes: {} established audible differences here — {:?}",
                h.path
                    .file_name()
                    .map_or("?".into(), |n| n.to_string_lossy()),
                here.len(),
                parts
            );
        }
    }
    let rate = sounds[0].rate;
    let seconds = sounds[0].duration_s().clamp(0.8, 1.6);
    // The render's first swing against the takes', found on the first variant: nearby settings keep
    // it, and reading it costs as much as the comparison.
    let mut sign: Option<f32> = None;
    for (n, variant) in variants.iter().enumerate() {
        let mut x = base.clone();
        apply(&mut x, variant)?;
        let path = if variants.len() == 1 {
            out.to_path_buf()
        } else {
            out.with_file_name(format!(
                "{}-{n}.wav",
                out.file_stem()
                    .map_or("try".into(), |s| s.to_string_lossy())
            ))
        };
        let velocity = velocity_override.unwrap_or(voice.velocity(&x, 0, slot));
        ROOM_GAIN.with(|g| g.set(Some(voice.room_gain(&x))));
        let mut samples = voice.raw(&x, 0, velocity, f64::from(rate), seconds);
        add_kit(&mut samples, rate);
        add_room(&mut samples, rate);
        let own = mxm_listening::prep::body_rms(&samples, rate);
        if own <= 0.0 || samples.iter().any(|s| !s.is_finite()) {
            println!("[{n}] silent or not finite");
            continue;
        }
        let sign = *sign.get_or_insert_with(|| {
            let own_swing = read(&Sound::new("model", rate, samples.clone()))
                .find("attack.polarity", None)
                .and_then(|x| x.value)
                .unwrap_or(1.0);
            if own_swing * first_swing < 0.0 {
                -1.0
            } else {
                1.0
            }
        });
        let g = sign * body / own;
        let sound = Sound::new("model", rate, samples.iter().map(|s| s * g).collect());
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        mxm_audio_file::write(
            &path,
            &sound.samples,
            1,
            rate,
            mxm_audio_file::Target::WavFloat32,
        )
        .map_err(|e| format!("{e:?}"))?;
        let c = compare_to_set(
            &refs,
            &read(&sound),
            &thresholds(),
            &Vocabulary::owner(),
            "takes",
        );
        let mut shown: Vec<&mxm_listening::compare::Finding> = c
            .audible()
            .filter(|f| {
                counted(f.part) && !in_room(f.id, f.window_ms) && in_focus(f.band_hz, f.window_ms)
            })
            .filter(|f| !(bleed(f) && f.candidate <= f.reference))
            .collect();
        shown.sort_by(|a, b| b.units.total_cmp(&a.units));
        let mut parts: BTreeMap<&str, usize> = BTreeMap::new();
        for f in &shown {
            *parts.entry(f.part).or_default() += 1;
        }
        let label: Vec<String> = variant.iter().map(|(k, v)| format!("{k}={v}")).collect();
        println!(
            "[{n}] {} — {drum} layer {layer} at velocity {velocity:.3}: {} established audible differences here ({} in all) -> {}",
            if label.is_empty() {
                "as set".to_string()
            } else {
                label.join(", ")
            },
            shown.len(),
            c.audible().count(),
            path.display()
        );
        println!("  by part: {parts:?}");
        // The first 15 ms (or `--shape MS`), 1 ms at a time from the listener's onset, dB against
        // each sound's peak: the attack's shape, finer than the listener's windows.
        let span = ATTACK_SHAPE.get().copied().unwrap_or(0);
        let shape = |x: &[f32]| -> String {
            let start = mxm_listening::prep::onset(x).unwrap_or(0);
            let peak = mxm_listening::prep::peak(x).max(1e-12);
            let ms = (f64::from(rate) / 1000.0) as usize;
            (0..span)
                .map(|k| {
                    let w = &x[(start + k * ms).min(x.len())..(start + (k + 1) * ms).min(x.len())];
                    let rms = (w.iter().map(|s| s * s).sum::<f32>() / w.len().max(1) as f32).sqrt();
                    format!("{:4.0}", 20.0 * (rms / peak).max(1e-9).log10())
                })
                .collect::<Vec<_>>()
                .join("")
        };
        // What lies under the listener's lowest octave: each sound's mean against its RMS over the
        // first 300 ms, and its level below 30 Hz (a one-pole low-pass run forward and back).
        let low = |x: &[f32]| -> String {
            let start = mxm_listening::prep::onset(x).unwrap_or(0);
            let w = &x[start..(start + (0.3 * f64::from(rate)) as usize).min(x.len())];
            let n = w.len().max(1) as f64;
            let mean = w.iter().map(|&s| f64::from(s)).sum::<f64>() / n;
            let rms = (w.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>() / n)
                .sqrt()
                .max(1e-12);
            let a = (-std::f64::consts::TAU * 30.0 / f64::from(rate)).exp();
            let mut y: Vec<f64> = Vec::with_capacity(w.len());
            let mut z = 0.0;
            for &s in w {
                z = a * z + (1.0 - a) * f64::from(s);
                y.push(z);
            }
            let mut z = 0.0;
            for v in y.iter_mut().rev() {
                z = a * z + (1.0 - a) * *v;
                *v = z;
            }
            let lp = (y.iter().map(|v| v * v).sum::<f64>() / n).sqrt();
            format!(
                "mean {:+.1} dB, below 30 Hz {:+.1} dB (against its RMS)",
                20.0 * (mean.abs() / rms).max(1e-9).log10(),
                20.0 * (lp / rms).max(1e-9).log10()
            )
        };
        if span > 0 {
            for (k, t) in sounds.iter().enumerate() {
                println!("  take {k}: {}", low(&t.samples));
            }
            println!("  model:  {}", low(&sound.samples));
            println!(
                "  first {span} ms, dB/ms: takes {}",
                shape(&sounds[0].samples)
            );
            println!("                       model {}", shape(&sound.samples));
        }
        let keep = if variants.len() == 1 { usize::MAX } else { 12 };
        for f in shown.into_iter().take(keep) {
            println!(
                "  {:5.1}x  {}{}{}: {:.3} -> {:.3}",
                f.units,
                f.id,
                f.window_ms
                    .map_or(String::new(), |(a, b)| format!(" {a:.0}-{b:.0} ms")),
                f.band_hz
                    .map_or(String::new(), |(a, b)| format!(" {a:.0}-{b:.0} Hz")),
                f.reference,
                f.candidate
            );
        }
    }
    Ok(())
}

/// A plain listening page: each row's model and original, and the row's note.
pub fn page_html(title: &str, heading: &str, intro: &str, rows: &[String]) -> String {
    let mut body = String::new();
    for (i, row) in rows.iter().enumerate() {
        let id = i + 1;
        let label = row
            .split("\"label\": \"")
            .nth(1)
            .and_then(|r| r.split('"').next())
            .unwrap_or("");
        let note = row
            .split("\"note\": \"")
            .nth(1)
            .and_then(|r| r.split('"').next())
            .unwrap_or("");
        body.push_str(&format!(
            "<article class=\"row\" data-id=\"{id}\"><div class=\"name\"><span class=\"id\">{id}</span> {label}<div class=\"note\">{note}</div></div>\
             <div class=\"play\"><label>Model <audio controls preload=\"none\" src=\"audio/{id:03}-model.wav\"></audio></label>\
             <label>Original <audio controls preload=\"none\" src=\"audio/{id:03}-original.wav\"></audio></label></div></article>\n"
        ));
    }
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{title}</title><style>\
         :root {{ --bg:#f6f7f9; --card:#fff; --text:#1b1f24; --muted:#5d6670; --line:#dde1e6; }}\
         @media (prefers-color-scheme: dark) {{ :root {{ --bg:#121417; --card:#1b1f24; --text:#e8eaed; --muted:#9aa3ad; --line:#2c3238; }} }}\
         body {{ margin:0; font:15px/1.45 system-ui, sans-serif; background:var(--bg); color:var(--text); }}\
         main {{ max-width:1000px; margin:0 auto; padding:16px; }}\
         .row {{ background:var(--card); border:1px solid var(--line); border-radius:8px; padding:10px 12px; margin:8px 0; display:grid; gap:8px; grid-template-columns:minmax(200px,1fr) auto; align-items:center; }}\
         .note {{ color:var(--muted); font-size:13px; }} .id {{ color:var(--muted); margin-right:6px; }}\
         .play {{ display:flex; gap:12px; flex-wrap:wrap; }} label {{ display:flex; gap:6px; align-items:center; }}\
         @media (max-width:640px) {{ .row {{ grid-template-columns:1fr; }} }}\
         </style></head><body><main><h1>{heading}</h1>\
         <p class=\"note\">{intro}</p>\n{body}</main></body></html>\n"
    )
}

/// The options every kick fit shares, set from the command line: `true` when `flag` was one of them.
pub fn shared_option(flag: &str, v: &str) -> Result<bool, String> {
    match flag {
        "--freeze" => {
            let _ = FROZEN.set(v.split(',').map(|n| n.trim().to_string()).collect());
        }
        "--room" => {
            let (g, t) = v.split_once(',').ok_or("--room gain,t60")?;
            let _ = ROOM.set((
                g.parse().map_err(|_| "--room gain")?,
                t.parse().map_err(|_| "--room t60")?,
            ));
        }
        "--layers" => {
            let mut only = Vec::new();
            for l in v.split(',') {
                only.push(l.trim().parse::<u32>().map_err(|_| "--layers")?);
            }
            let _ = LAYERS.set(only);
        }
        "--neighbours" => {
            let layers = v
                .split(',')
                .map(|l| l.parse().map_err(|_| "--neighbours 7,9"))
                .collect::<Result<Vec<u32>, _>>()?;
            let _ = NEIGHBOURS.set(layers);
        }
        "--yardstick" => {
            let _ = YARDSTICK.set(v == "yes");
        }
        "--shape" => {
            let _ = ATTACK_SHAPE.set(match v {
                "yes" => 15,
                "no" => 0,
                n => n.parse().map_err(|_| "--shape yes|no|MS")?,
            });
        }
        "--map-velocity" => {
            let _ = MAP_VELOCITY.set(v == "yes");
        }
        "--room-after" => {
            let _ = ROOM_AFTER.set(v.parse().map_err(|_| "--room-after")?);
        }
        "--bands" | "--window" => {
            let (a, b) = v.split_once(',').ok_or("--bands lo,hi / --window lo,hi")?;
            let range = (
                a.parse().map_err(|_| "--bands/--window lo")?,
                b.parse().map_err(|_| "--bands/--window hi")?,
            );
            let _ = if flag == "--bands" {
                BANDS.set(range)
            } else {
                WINDOW.set(range)
            };
        }
        "--kit" => {
            let _ = KIT.set(read_kit(Path::new(v))?);
        }
        "--parts" => {
            let _ = PARTS.set(v.split(',').map(|n| n.trim().to_string()).collect());
        }
        _ => return Ok(false),
    }
    Ok(true)
}
