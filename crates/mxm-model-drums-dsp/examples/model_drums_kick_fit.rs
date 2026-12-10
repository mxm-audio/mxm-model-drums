//! The kick's corpus fit (the plan's §4.9 and revision 22): one kick model, each real kick's own
//! settings, judged by the listener.
//!
//! ```text
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_fit -- <manifest.tsv> baseline
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_fit -- <manifest.tsv> fit [--drum ID,…] [--gens 30] [--pop 24] [--seed 1] [--out DIR]
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_fit -- <manifest.tsv> page --from DIR --site SITE
//! cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_fit -- <manifest.tsv> tune --drum D --from-fit DIR --params a,b [--passes 2] [--out DIR]
//! ```
//!
//! `--from-fit DIR` starts from each drum's saved fit, `DIR/<drum>/fit-named.tsv` (by axis name, in
//! physical units) or `fit.txt`, and `--set axis=value` then overrides one of its values: to probe a
//! fit, or to go on from it. A fit searches two starts briefly — the given one and a pillow-deadened
//! "thud" — and carries the better on; `--starts 1` carries the given one on alone. `--freeze a,b`
//! holds those settings at their start.
//!
//! What does not depend on the physical model — the takes, the listener's cost, the search, the room,
//! the fast loop and the page — lives in `kick_fit/mod.rs`, shared with the synthesized kick's fit;
//! the physical kick is one `Voice` of it.
//!
//! `--drum a+b` fits one drum recorded in more than one session (Big Rusty's kick with and without
//! its pillow) as one drum: the heads, tuning, loss, beater and the rest are shared, and each session
//! has only its own pillow, its own velocities (`PER_SESSION`) and its own microphones. Its settings
//! are named `a:inside.mic_radius` and `b:pillow_s`, for `--set` and `--freeze` too; with no joint
//! fit saved, `--from-fit` starts it from each session's own.
//!
//! `page` writes a listening site from each drum's saved fit (`DIR/<drum>/fit.txt`): for every
//! listening point and fitted layer, the render beside one real take, in the comparison site's
//! layout (`SITE/audio/NNN-model.wav`, `NNN-original.wav`, `ab-mapping.json`, `index.html`), which
//! `listen site` reads and the fitting guide's server serves. Everything it writes is derived from
//! research-only recordings and stays local.
//!
//! The manifest is local and never committed (it names research-only recordings): one hit per line,
//! `drum<TAB>perspective<TAB>layer<TAB>take<TAB>channel<TAB>path`, the perspective the recording's
//! listening point (`inside`, `front` or `beater`), the channel 0 for a mono file or the 1-based
//! channel of a multichannel one.
//!
//! **What is fitted.** Each drum gets its own settings — its heads' tunings and film, its depth where
//! it is not known, its loss and pillow, its port, its beater, where the beater strikes, the dense
//! residual's level and the glide — and one velocity for each of three layers (the drum's softest
//! tenth, its middle and its loudest tenth). Each of its listening points gets a microphone: its
//! distance, its foot on the head, how much of the far head it hears, its gradient share and the
//! recording chain's low cut; which
//! side of which head it is on is the recording's label, never fitted. A size the collection states is
//! fixed. The loss is the listener's own comparison of each render with that layer's real takes
//! (`mxm_listening::compare::compare_to_set`): every compared reading's difference in thresholds
//! beyond the takes' own spread, capped at eight and weighted by its window's salience, plus a penalty for each reading the takes
//! hold and the render does not, so a fit cannot win by making readings absent. A recording's
//! polarity is its microphone's wiring, so each listening point's render takes the sign its takes'
//! first swing has.
//!
//! **Search:** the cross-entropy method over the unit cube (Rubinstein 1999): each generation draws
//! a population around the mean, keeps the best quarter, and moves the mean and spread to theirs.
//! The population is evaluated in parallel. Renders of the best fit go to `DIR/<drum>/`, beside the
//! takes' own files named in `DIR/<drum>/takes.tsv`, for `listen compare` and for listening.

use mxm_listening::Sound;
use mxm_model_drums_dsp::reference::kick_22;
use mxm_model_drums_dsp::{DrumSpec, HeadSetup, MembraneDrum};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[path = "kick_fit/mod.rs"]
mod kick_fit;
use kick_fit::*;

const PET_DENSITY: f64 = 1_390.0;
const INCH: f64 = 0.0254;

/// A drum's facts: its stated size, where the collection states one.
#[derive(Clone, Copy)]
struct Known {
    diameter_in: Option<f64>,
    depth_in: Option<f64>,
}

fn known(drum: &str) -> Known {
    match drum {
        "br24-damped" | "br24-open" => Known {
            diameter_in: Some(24.0),
            depth_in: Some(18.0),
        },
        "unruly20" | "swirly20" => Known {
            diameter_in: Some(20.0),
            depth_in: None,
        },
        _ => Known {
            diameter_in: None,
            depth_in: None,
        },
    }
}

/// The drum's own axes, in order.
const DRUM_AXES: [Axis; 40] = [
    axis("batter_hz", 30.0, 110.0, true),
    axis("resonant_ratio", 0.7, 1.6, true),
    axis("film_mil", 7.0, 20.0, true),
    axis("diameter_in", 16.0, 28.0, false),
    axis("depth_in", 10.0, 22.0, false),
    axis("loss_low_s", 0.1, 10.0, true),
    axis("loss_high_s", 0.01, 0.5, true),
    axis("pillow_s", 0.02, 100.0, true),
    // The pillow's share on the modes with nodal diameters (`HeadSetup::muffle_spread`).
    axis("pillow_spread", 0.0, 1.0, false),
    // The mass it adds, a share of the film's (`HeadSetup::muffle_mass`).
    axis("pillow_mass", 0.0, 3.0, false),
    // A pillow that lets go (`DrumSpec::pillow_resistance`, …): at the bottom of the resistance's
    // and the stiffness's ranges, off.
    axis("pillow_resistance", 0.0, 200.0, false),
    axis("pillow_stiffness", 0.0, 200_000.0, false),
    axis("pillow_preload_m", -0.002, 0.002, false),
    axis("pillow_at", 0.0, 0.9, false),
    axis("pillow_patch", 0.02, 0.5, false),
    axis("port", 0.0, 1.0, false),
    // The port as a Helmholtz resonator (`DrumSpec::port_radius_m`, `port_damping`, `port_heard_m`):
    // at the bottom of its range, no port resonator (the static relief above instead).
    axis("port_radius_m", 0.0, 0.08, false),
    // The shell's air spring against the closed-cylinder law (`DrumSpec::air_spring_scale`).
    axis("air_spring", 0.05, 2.0, true),
    // The shell's air loss as it is compressed, a pillow filling it (`DrumSpec::air_loss_s`).
    axis("air_loss_s", 0.0, 0.01, false),
    // How much of the shell a porous fill takes (`DrumSpec::shell_fill`).
    axis("shell_fill", 0.0, 1.0, false),
    // The comparison's room level (`--room`), never the drum's: read only when a room is asked for.
    axis("room_gain", 0.0, 0.5, false),
    axis("port_damping", 0.01, 2.0, true),
    axis("port_heard_m", 0.02, 1.0, true),
    axis("beater_kg", 0.03, 0.5, true),
    axis("beater_stiffness", 1.0e7, 3.0e9, true),
    // The felt's law (`StrikerSpec::exponent`, `loss`): each recording's own beater (the kick
    // fine-tuning plan's amendment). The stiffness above keeps its meaning across exponents: the
    // force at 2 mm of compression, stated as the 2.5-law stiffness that gives it.
    axis("beater_exponent", 1.5, 6.0, false),
    axis("beater_loss", 0.01, 2.0, true),
    axis("strike_radius", 0.0, 0.4, false),
    axis("contact_radius", 0.05, 0.2, false),
    axis("residual_gain", 0.0005, 5.0, true),
    // How much of the force's instantaneous share is heard (`DrumSpec::direct_share`).
    axis("direct_share", 0.0, 1.0, false),
    // How much brighter a harder strike is (`DrumSpec::upward_transfer`).
    axis("upward_transfer", 5.0, 1000.0, true),
    axis("glide", 0.02, 20.0, true),
    // Per drum while the corpus says whether it is one constant (the plan's §4.9).
    axis("radiation", 0.005, 1.0, true),
    // How much the two heads radiate together (`DrumSpec::mutual_radiation`).
    axis("mutual", 0.0, 1.0, false),
    // The upward cascade (`DrumSpec::cascade_rate`, `cascade_top_hz`): a drum-type constant, off in
    // the reference kick; the snare's is 1000 from 800 Hz.
    axis("cascade_rate", 1.0, 100_000.0, true),
    axis("cascade_top_hz", 20.0, 1_000.0, true),
    axis("v_hard", 0.4, 1.0, false),
    axis("v_mid_share", 0.1, 1.0, false),
    axis("v_soft_share", 0.05, 1.0, false),
];

fn drum_index(name: &str) -> usize {
    DRUM_AXES
        .iter()
        .position(|a| a.name == name)
        .expect("a drum axis")
}

fn drum_axis(name: &str) -> Axis {
    DRUM_AXES[drum_index(name)]
}

/// Each listening point's axes, in order.
const MIC_AXES: [Axis; 5] = [
    axis("mic_distance_m", 0.02, 0.5, true),
    axis("mic_radius", 0.0, 0.8, false),
    axis("far_head", 0.0, 1.0, false),
    axis("gradient", 0.0, 1.0, false),
    // The recording chain's low cut (`DrumSpec::mic_low_cut_hz`): at the bottom, none.
    axis("low_cut_hz", 0.0, 80.0, false),
];

/// The drum axes a drum recorded in more than one session (`--drum a+b`) sets per session: what
/// changes between recordings of one drum — its pillow, and how hard it is played. The rest is the
/// drum, shared.
const PER_SESSION: [&str; 6] = [
    "pillow_s",
    "pillow_spread",
    "pillow_mass",
    "v_hard",
    "v_mid_share",
    "v_soft_share",
];

/// A setting's layout: the drum's axes (the first session's per-session values among them), each
/// further session's per-session values, then a microphone for each session's listening point.
struct Problem {
    drum: String,
    /// The recording sessions of one drum: its own name, or the names `--drum a+b` joins.
    sessions: Vec<String>,
    known: Known,
    /// Each session's listening points, a microphone each.
    points: Vec<(usize, Perspective)>,
    targets: Vec<Target>,
}

impl Problem {
    fn dims(&self) -> usize {
        self.mic_base() + MIC_AXES.len() * self.points.len()
    }

    fn mic_base(&self) -> usize {
        DRUM_AXES.len() + (self.sessions.len() - 1) * PER_SESSION.len()
    }

    /// A listening point's name: its perspective, prefixed with its session in a joint fit.
    fn point_name(&self, p: usize) -> String {
        let (s, persp) = self.points[p];
        if self.sessions.len() == 1 {
            persp.name().to_string()
        } else {
            format!("{}:{}", self.sessions[s], persp.name())
        }
    }

    /// A listening point's name as a file name spells it.
    fn file_name(&self, p: usize) -> String {
        self.point_name(p).replace(':', "-")
    }

    /// Setting `i`'s name, as `fit-named.tsv`, `--set` and `--freeze` spell it: a drum axis, a
    /// session's own `session:axis`, or a microphone's `point.axis`.
    fn name_of(&self, i: usize) -> String {
        let (d, m, per) = (DRUM_AXES.len(), self.mic_base(), PER_SESSION.len());
        if i < d {
            DRUM_AXES[i].name.to_string()
        } else if i < m {
            format!(
                "{}:{}",
                self.sessions[1 + (i - d) / per],
                PER_SESSION[(i - d) % per]
            )
        } else {
            let k = (i - m) % MIC_AXES.len();
            format!(
                "{}.{}",
                self.point_name((i - m) / MIC_AXES.len()),
                MIC_AXES[k].name
            )
        }
    }

    /// Setting `i`'s axis.
    fn axis_of(&self, i: usize) -> Axis {
        let (d, m) = (DRUM_AXES.len(), self.mic_base());
        if i < d {
            DRUM_AXES[i]
        } else if i < m {
            drum_axis(PER_SESSION[(i - d) % PER_SESSION.len()])
        } else {
            MIC_AXES[(i - m) % MIC_AXES.len()]
        }
    }

    /// The setting a name spells, if any.
    fn index_of(&self, name: &str) -> Option<usize> {
        if let Some(i) = DRUM_AXES.iter().position(|a| a.name == name) {
            return Some(i);
        }
        (0..self.dims()).find(|&i| self.name_of(i) == name)
    }

    /// The drum's axes as one session sets them: its own per-session values in place of the first
    /// session's.
    fn view(&self, x: &[f64], session: usize) -> Vec<f64> {
        let mut v = x[..DRUM_AXES.len()].to_vec();
        if session > 0 {
            let o = DRUM_AXES.len() + (session - 1) * PER_SESSION.len();
            for (k, name) in PER_SESSION.iter().enumerate() {
                v[drum_index(name)] = x[o + k];
            }
        }
        v
    }

    /// The starting point: the reference kick's values, the batter tuned to the takes' own rest pitch,
    /// a mid microphone.
    fn start(&self) -> Vec<f64> {
        self.default_start()
    }

    fn default_start(&self) -> Vec<f64> {
        let k = kick_22();
        let mut x = vec![0.5; self.dims()];
        let mut rests: Vec<f64> = self
            .targets
            .iter()
            .flat_map(|t| &t.takes)
            .filter_map(early_fundamental)
            .collect();
        rests.sort_by(f64::total_cmp);
        let rest = rests.get(rests.len() / 2).copied();
        let set = |x: &mut Vec<f64>, name: &str, v: f64| {
            let i = DRUM_AXES
                .iter()
                .position(|a| a.name == name)
                .expect("an axis");
            x[i] = DRUM_AXES[i].inverse(v);
        };
        // The early line glides above its rest; the coupled pair's lower member sits a little under
        // the batter's own (0,1). The two about cancel.
        set(
            &mut x,
            "batter_hz",
            rest.map_or(k.batter.fundamental_hz, |r| r * 0.95),
        );
        set(&mut x, "resonant_ratio", 52.0 / 48.0);
        set(&mut x, "film_mil", 10.0);
        set(&mut x, "diameter_in", 22.0);
        set(&mut x, "depth_in", 16.0);
        set(&mut x, "loss_low_s", k.batter.loss_t60_low_s);
        set(&mut x, "loss_high_s", k.batter.loss_t60_high_s);
        set(&mut x, "pillow_s", k.batter.muffle_t60_s);
        set(&mut x, "pillow_spread", 0.5);
        set(&mut x, "pillow_resistance", 0.0);
        set(&mut x, "pillow_stiffness", 0.0);
        set(&mut x, "pillow_preload_m", 0.0);
        set(&mut x, "pillow_at", 0.6);
        set(&mut x, "pillow_patch", 0.25);
        set(&mut x, "pillow_mass", 0.0);
        set(&mut x, "port", k.port_relief);
        set(&mut x, "port_radius_m", k.port_radius_m);
        set(&mut x, "air_spring", k.air_spring_scale);
        set(&mut x, "air_loss_s", k.air_loss_s);
        set(&mut x, "shell_fill", k.shell_fill);
        set(&mut x, "room_gain", 0.05);
        set(&mut x, "port_damping", 0.2);
        set(&mut x, "port_heard_m", 0.2);
        set(&mut x, "beater_kg", k.striker.mass_kg);
        set(&mut x, "beater_stiffness", k.striker.stiffness);
        set(&mut x, "beater_exponent", k.striker.exponent);
        set(&mut x, "beater_loss", k.striker.loss);
        set(&mut x, "strike_radius", k.strike_radius);
        set(&mut x, "contact_radius", k.contact_radius);
        set(&mut x, "residual_gain", k.residual_gain);
        set(&mut x, "direct_share", k.direct_share);
        set(&mut x, "upward_transfer", k.upward_transfer);
        set(&mut x, "glide", k.glide_calibration);
        set(&mut x, "radiation", k.radiation_scale);
        set(&mut x, "mutual", k.mutual_radiation);
        set(&mut x, "cascade_rate", k.cascade_rate.max(1.0));
        set(&mut x, "cascade_top_hz", k.cascade_top_hz.max(20.0));
        set(&mut x, "v_hard", 0.9);
        set(&mut x, "v_mid_share", 0.6);
        set(&mut x, "v_soft_share", 0.5);
        for s in 1..self.sessions.len() {
            let o = DRUM_AXES.len() + (s - 1) * PER_SESSION.len();
            for (k, name) in PER_SESSION.iter().enumerate() {
                x[o + k] = x[drum_index(name)];
            }
        }
        for p in 0..self.points.len() {
            let o = self.mic_base() + p * MIC_AXES.len();
            x[o] = MIC_AXES[0].inverse(0.1);
            x[o + 1] = MIC_AXES[1].inverse(0.25);
            x[o + 2] = MIC_AXES[2].inverse(0.3);
            x[o + 3] = MIC_AXES[3].inverse(0.5);
            x[o + 4] = MIC_AXES[4].inverse(0.0);
        }
        x
    }

    fn value(&self, x: &[f64], name: &str) -> f64 {
        let i = DRUM_AXES
            .iter()
            .position(|a| a.name == name)
            .expect("an axis");
        let v = DRUM_AXES[i].at(x[i]);
        match name {
            "diameter_in" => self.known.diameter_in.unwrap_or(v),
            "depth_in" => self.known.depth_in.unwrap_or(v),
            _ => v,
        }
    }

    /// A session's velocities for its three layers, soft to hard.
    fn velocities(&self, x: &[f64], session: usize) -> [f64; 3] {
        let x = &self.view(x, session);
        let hard = self.value(x, "v_hard");
        let mid = hard * self.value(x, "v_mid_share");
        [mid * self.value(x, "v_soft_share"), mid, hard]
    }

    /// The drum at one listening point.
    fn spec(&self, all: &[f64], point: usize) -> DrumSpec {
        let (session, perspective) = self.points[point];
        let x = &self.view(all, session);
        let base = kick_22();
        let film_mil = self.value(x, "film_mil");
        let diameter = self.value(x, "diameter_in");
        let depth = self.value(x, "depth_in") * INCH;
        let batter_hz = self.value(x, "batter_hz");
        let head = |fundamental_hz: f64| HeadSetup {
            head: mxm_model_drums_dsp::HeadSpec {
                radius_m: diameter * INCH / 2.0,
                surface_density: PET_DENSITY * film_mil * 25.4e-6,
                thickness_m: film_mil * 25.4e-6,
                ..base.batter.head
            },
            fundamental_hz,
            loss_t60_low_s: self.value(x, "loss_low_s"),
            loss_t60_high_s: self.value(x, "loss_high_s"),
            muffle_t60_s: self.value(x, "pillow_s"),
            muffle_spread: self.value(x, "pillow_spread"),
            muffle_mass: self.value(x, "pillow_mass"),
        };
        let mic = &all[self.mic_base() + point * MIC_AXES.len()..];
        let dist = MIC_AXES[0].at(mic[0]);
        let far = MIC_AXES[2].at(mic[2]);
        let (mic_distance_m, resonant_mic_distance_m, batter_mix, resonant_mix, mic_inside) =
            match perspective {
                Perspective::Inside => (dist, (depth - dist).max(0.02), 1.0, far, true),
                Perspective::Front => (depth + dist, dist, -far, 1.0, false),
                Perspective::Beater => (dist, depth + dist, 1.0, -far, false),
            };
        DrumSpec {
            batter: head(batter_hz),
            resonant: Some(head(batter_hz * self.value(x, "resonant_ratio"))),
            shell_depth_m: depth,
            port_relief: self.value(x, "port"),
            port_radius_m: self.value(x, "port_radius_m"),
            air_spring_scale: self.value(x, "air_spring"),
            air_loss_s: self.value(x, "air_loss_s"),
            shell_fill: self.value(x, "shell_fill"),
            port_damping: self.value(x, "port_damping"),
            port_heard_m: self.value(x, "port_heard_m"),
            glide_calibration: self.value(x, "glide"),
            radiation_scale: self.value(x, "radiation"),
            mutual_radiation: self.value(x, "mutual"),
            // At the bottom of its range the cascade is off, as the reference kick's is.
            cascade_rate: if x[drum_index("cascade_rate")] <= 0.0 {
                0.0
            } else {
                self.value(x, "cascade_rate")
            },
            cascade_top_hz: self.value(x, "cascade_top_hz"),
            residual_gain: self.value(x, "residual_gain"),
            direct_share: self.value(x, "direct_share"),
            residual_muffled: law("residual_muffled"),
            implicit_contact: law("implicit_contact"),
            pillow_resistance: self.value(x, "pillow_resistance"),
            pillow_stiffness: self.value(x, "pillow_stiffness"),
            pillow_preload_m: self.value(x, "pillow_preload_m"),
            pillow_at: self.value(x, "pillow_at"),
            pillow_patch: self.value(x, "pillow_patch"),
            residual_steep_input: law("residual_steep_input"),
            upward_transfer: self.value(x, "upward_transfer"),
            striker: {
                let exponent = self.value(x, "beater_exponent");
                mxm_model_drums_dsp::StrikerSpec {
                    mass_kg: self.value(x, "beater_kg"),
                    stiffness: self.value(x, "beater_stiffness") * 0.002f64.powf(2.5 - exponent),
                    exponent,
                    loss: self.value(x, "beater_loss"),
                }
            },
            strike_radius: self.value(x, "strike_radius"),
            contact_radius: self.value(x, "contact_radius"),
            mic_radius: MIC_AXES[1].at(mic[1]),
            mic_gradient: MIC_AXES[3].at(mic[3]),
            mic_low_cut_hz: MIC_AXES[4].at(mic[4]),
            mic_distance_m,
            resonant_mic_distance_m,
            batter_mix,
            resonant_mix,
            mic_inside,
            ..base
        }
    }

    /// A target's render at `velocity`, unmatched: its own body loudness (K-weighted RMS).
    fn raw_body(&self, x: &[f64], t: &Target, velocity: f64) -> f64 {
        let rate = f64::from(t.rate);
        let mut drum = MembraneDrum::new(self.spec(x, t.point), rate);
        let mut out = vec![0.0f32; (t.seconds * rate) as usize];
        drum.strike(velocity);
        drum.render(&mut out);
        f64::from(mxm_listening::prep::body_rms(&out, t.rate))
    }

    /// The velocity map from the recordings' loudness (mxm-drum-machine's
    /// `docs/drum-model-fitting.md` §7): each session's hardest layer keeps its velocity, and each
    /// softer layer gets the velocity whose own body loudness stands as far under the hardest
    /// render's as its takes' stand under the hardest takes'. Bisection: a harder strike is never
    /// quieter.
    fn map_velocities(&self, x: &mut [f64]) {
        self.map_velocities_with(x, true, 20);
    }

    /// The map as a search applies it to every candidate: fewer halvings, nothing printed.
    fn map_velocities_quiet(&self, x: &mut [f64]) {
        self.map_velocities_with(x, false, 12);
    }

    fn map_velocities_with(&self, x: &mut [f64], say: bool, halvings: usize) {
        for s in 0..self.sessions.len() {
            let v = self.velocities(x, s);
            let of = |slot: usize| {
                self.targets
                    .iter()
                    .find(|t| self.points[t.point].0 == s && t.slot == slot)
            };
            let Some(hard) = of(2) else { continue };
            let reference = self.raw_body(x, hard, v[2]);
            let mut mapped = v;
            for slot in [1, 0] {
                let Some(t) = of(slot) else { continue };
                let want = f64::from(t.body / hard.body) * reference;
                let (mut lo, mut hi) = (0.0, v[2]);
                for _ in 0..halvings {
                    let mid = 0.5 * (lo + hi);
                    if self.raw_body(x, t, mid) < want {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                mapped[slot] = 0.5 * (lo + hi);
            }
            if say {
                println!(
                    "  {}: velocities mapped from the takes' loudness {:.3} {:.3} {:.3} (were {:.3} {:.3} {:.3})",
                    self.sessions[s], mapped[0], mapped[1], mapped[2], v[0], v[1], v[2]
                );
            }
            let share = |name: &str| {
                if s == 0 {
                    drum_index(name)
                } else {
                    DRUM_AXES.len()
                        + (s - 1) * PER_SESSION.len()
                        + PER_SESSION
                            .iter()
                            .position(|n| *n == name)
                            .expect("per session")
                }
            };
            x[share("v_mid_share")] = drum_axis("v_mid_share").inverse(mapped[1] / mapped[2]);
            x[share("v_soft_share")] = drum_axis("v_soft_share").inverse(mapped[0] / mapped[1]);
        }
    }
}

impl Voice for Problem {
    fn dims(&self) -> usize {
        Problem::dims(self)
    }

    fn index_of(&self, name: &str) -> Option<usize> {
        Problem::index_of(self, name)
    }

    fn axis_of(&self, i: usize) -> Axis {
        Problem::axis_of(self, i)
    }

    fn targets(&self) -> &[Target] {
        &self.targets
    }

    fn velocity(&self, x: &[f64], point: usize, slot: usize) -> f64 {
        self.velocities(x, self.points[point].0)[slot]
    }

    fn room_gain(&self, x: &[f64]) -> f64 {
        self.value(x, "room_gain")
    }

    fn raw(&self, x: &[f64], point: usize, velocity: f64, rate: f64, seconds: f64) -> Vec<f32> {
        let mut drum = MembraneDrum::new(self.spec(x, point), rate);
        let lead = (0.005 * rate) as usize;
        let mut out = vec![0.0f32; lead + (seconds * rate) as usize];
        drum.render(&mut out[..lead]);
        drum.strike(velocity);
        drum.render(&mut out[lead..]);
        out
    }

    fn label(&self, t: &Target) -> String {
        format!("{}-{}-L{}", self.drum, self.file_name(t.point), t.layer)
    }

    fn map_velocities_quiet(&self, x: &mut [f64]) {
        Problem::map_velocities_quiet(self, x);
    }
}

/// The problem for one drum, or for one drum's sessions joined as `a+b`.
fn build(hits: &[Hit], drum: &str) -> Result<Problem, String> {
    let sessions: Vec<String> = drum.split('+').map(str::to_string).collect();
    let mut points = Vec::new();
    let mut targets = Vec::new();
    for (s, session) in sessions.iter().enumerate() {
        let mine: Vec<&Hit> = hits.iter().filter(|h| &h.drum == session).collect();
        if mine.is_empty() {
            return Err(format!("no hits for {session}"));
        }
        let mut perspectives: Vec<Perspective> = mine.iter().map(|h| h.perspective).collect();
        perspectives.sort();
        perspectives.dedup();
        for p in perspectives {
            points.push((s, p));
            session_targets(&mine, p, points.len() - 1, &mut targets)?;
        }
    }
    Ok(Problem {
        drum: drum.to_string(),
        known: known(&sessions[0]),
        sessions,
        points,
        targets,
    })
}

fn report_fit(problem: &Problem, x: &[f64], signs: &[f64], out: &Path) -> Result<(), String> {
    // The renders and the saved setting carry the velocities the search scored.
    let mapped;
    let x = if MAP_VELOCITY.get().copied().unwrap_or(false) {
        let mut m = x.to_vec();
        problem.map_velocities(&mut m);
        mapped = m;
        &mapped[..]
    } else {
        x
    };
    let (loss, comparisons) = evaluate(problem, x, signs, true);
    println!("\n== {} — loss {loss:.2}", problem.drum);
    for a in &DRUM_AXES {
        println!("  {:18} {:.4}", a.name, problem.value(x, a.name));
    }
    let show = |t: &[(f64, f64)]| {
        t.iter()
            .take(6)
            .map(|(hz, t60)| format!("{hz:.1} Hz {t60:.2} s"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    for (s, session) in problem.sessions.iter().enumerate() {
        let d = problem.view(x, s);
        let v = problem.velocities(x, s);
        println!(
            "  {session}: pillow {:.3} s, spread {:.3}, velocities {:.3} {:.3} {:.3}",
            problem.value(&d, "pillow_s"),
            problem.value(&d, "pillow_spread"),
            v[0],
            v[1],
            v[2]
        );
        let first = problem
            .points
            .iter()
            .position(|p| p.0 == s)
            .expect("a point");
        let drum = MembraneDrum::new(problem.spec(x, first), 44_100.0);
        let (batter, resonant) = drum.mode_tables();
        println!("    batter modes     {}", show(&batter));
        println!("    resonant modes   {}", show(&resonant));
    }
    for p in 0..problem.points.len() {
        let o = problem.mic_base() + p * MIC_AXES.len();
        let m: Vec<String> = MIC_AXES
            .iter()
            .enumerate()
            .map(|(k, a)| format!("{} {:.3}", a.name, a.at(x[o + k])))
            .collect();
        println!("  mic {:7} {}", problem.point_name(p), m.join(", "));
    }
    let dir = out.join(&problem.drum);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut takes = String::new();
    for ((t, c), sign) in problem.targets.iter().zip(&comparisons).zip(signs) {
        let Some(c) = c else { continue };
        let audible: Vec<String> = c
            .audible()
            .take(8)
            .map(|f| {
                format!(
                    "{}{} {:.3}→{:.3} ({:.1}×)",
                    f.id,
                    f.window_ms
                        .map_or(String::new(), |(a, b)| format!(" {a:.0}–{b:.0}")),
                    f.reference,
                    f.candidate,
                    f.units
                )
            })
            .collect();
        println!(
            "  {} L{} ({} takes, sign {sign:+}, cost {:.1}): {} audible — {}",
            problem.point_name(t.point),
            t.layer,
            t.takes.len(),
            cost(c, &t.takes[0]),
            c.audible().count(),
            audible.join("; ")
        );
        if let Some(s) = render_target(problem, x, t, *sign, t.seconds) {
            let name = format!("{}-L{}.wav", problem.file_name(t.point), t.layer);
            mxm_audio_file::write(
                dir.join(&name),
                &s.samples,
                1,
                s.rate,
                mxm_audio_file::Target::WavFloat32,
            )
            .map_err(|e| format!("{e:?}"))?;
            for f in &t.files {
                takes.push_str(&format!("{}\t{}\t{}\n", name, t.layer, f.display()));
            }
        }
    }
    std::fs::write(dir.join("takes.tsv"), takes).map_err(|e| e.to_string())?;
    let values: Vec<String> = x.iter().map(|v| format!("{v:.5}")).collect();
    std::fs::write(
        dir.join("fit.txt"),
        format!("{loss}\n{}\n", values.join(" ")),
    )
    .map_err(|e| e.to_string())?;
    // By name, in physical units: a fit that survives an axis added or moved.
    let mut named = format!("# loss {loss}\n");
    for i in 0..problem.dims() {
        // A drum's known size stands in for its axis, which the model then ignores.
        let v = if i < DRUM_AXES.len() {
            problem.value(x, DRUM_AXES[i].name)
        } else {
            problem.axis_of(i).at(x[i])
        };
        named.push_str(&format!("{}\t{v}\n", problem.name_of(i)));
    }
    std::fs::write(dir.join("fit-named.tsv"), named).map_err(|e| e.to_string())?;
    Ok(())
}

/// A saved fit as a setting: `DIR/<drum>/fit-named.tsv` by name (a setting it lacks keeps its
/// start), else `fit.txt` by position where its length matches. Sessions joined as `a+b` with no
/// joint fit saved start from each session's own: the first session's for the drum, each other's for
/// its pillow, velocities and microphones.
fn saved(problem: &Problem, dir: &Path) -> Option<Vec<f64>> {
    let named = |name: &str| std::fs::read_to_string(dir.join(name).join("fit-named.tsv")).ok();
    let mut x = problem.start();
    if let Some(text) = named(&problem.drum) {
        apply_named(problem, &mut x, &text, None);
        return Some(x);
    }
    if problem.sessions.len() > 1 {
        let mut any = false;
        for (s, session) in problem.sessions.iter().enumerate() {
            if let Some(text) = named(session) {
                apply_named(problem, &mut x, &text, Some(s));
                any = true;
            }
        }
        return any.then_some(x);
    }
    let text = std::fs::read_to_string(dir.join(&problem.drum).join("fit.txt")).ok()?;
    let v: Vec<f64> = text
        .lines()
        .nth(1)
        .unwrap_or("")
        .split_whitespace()
        .filter_map(|v| v.parse().ok())
        .collect();
    (v.len() == x.len()).then_some(v)
}

/// A named fit's values into `x`: the problem's own, or (`Some(s)`) session `s`'s fitted alone.
fn apply_named(problem: &Problem, x: &mut [f64], text: &str, session: Option<usize>) {
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let Some((name, value)) = line.split_once('\t') else {
            continue;
        };
        let Ok(v) = value.trim().parse::<f64>() else {
            continue;
        };
        let full = match session {
            None => name.to_string(),
            Some(s) if name.contains('.') => format!("{}:{name}", problem.sessions[s]),
            Some(0) => name.to_string(),
            Some(s) if PER_SESSION.contains(&name) => format!("{}:{name}", problem.sessions[s]),
            Some(_) => continue,
        };
        if let Some(i) = problem.index_of(&full) {
            x[i] = problem.axis_of(i).inverse(v);
        }
    }
}

/// Laws switched on for every render (`--laws residual_muffled`): a law is the model's physics, not
/// a drum's setting, so it is stated on the command line and never fitted.
static LAWS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

fn law(name: &str) -> bool {
    LAWS.get().is_some_and(|l| l.iter().any(|n| n == name))
}

/// Generations each start is searched for before the better one is carried on.
const PROBE_GENS: usize = 10;

/// The "thud" start: the drum a pillow deadens — its batter a fifth under the takes' loud early line
/// (that line glides above the settled fundamental), a strong pillow on the fundamental that spares
/// the modes with diameters, a deep glide.
fn thud(problem: &Problem, start: &[f64]) -> Vec<f64> {
    let mut x = start.to_vec();
    let set = |x: &mut Vec<f64>, name: &str, v: f64| {
        let i = DRUM_AXES
            .iter()
            .position(|a| a.name == name)
            .expect("an axis");
        x[i] = DRUM_AXES[i].inverse(v);
    };
    set(&mut x, "batter_hz", problem.value(start, "batter_hz") * 0.8);
    set(&mut x, "pillow_s", 0.15);
    set(&mut x, "pillow_spread", 0.2);
    set(&mut x, "glide", 0.6);
    x
}

fn fit(
    problem: &Problem,
    start: &[f64],
    starts: usize,
    gens: usize,
    pop: usize,
    seed: u64,
    out: &Path,
) -> Result<Vec<f64>, String> {
    println!(
        "{}: {} targets, {} dimensions",
        problem.drum,
        problem.targets.len(),
        problem.dims()
    );
    // Two starts, each searched briefly; the better is carried on. The loss has more than one basin:
    // a drum ringing on its fundamental, and one a pillow deadens to a thud.
    let mut begin = vec![start.to_vec(), thud(problem, start)];
    begin.truncate(starts.max(1));
    let mut best: Option<(Vec<f64>, f64, Vec<f64>)> = None;
    if begin.len() == 1 {
        let signs = signs_for(problem, &begin[0]);
        let loss = evaluate(problem, &begin[0], &signs, false).0;
        best = Some((begin[0].clone(), loss, signs));
        begin.clear();
    }
    for (k, s) in begin.iter().enumerate() {
        let signs = signs_for(problem, s);
        let (x, loss) = search(problem, s, &signs, PROBE_GENS, pop, seed + k as u64, 0.2);
        println!("  start {k}: {loss:.2}");
        if best.as_ref().is_none_or(|b| loss < b.1) {
            best = Some((x, loss, signs));
        }
    }
    let (x, _, signs) = best.expect("a start");
    let (x, _) = search(problem, &x, &signs, gens, pop, seed + 17, 0.12);
    report_fit(problem, &x, &signs, out)?;
    Ok(x)
}

/// The fast loop (`render --drum D --layer N --from-fit DIR [--set a=v]… [--try a=v,b=w]… [--laws …]
/// [--parts …] [--room-after MS] [--velocity V] --out FILE.wav`): one layer's takes read once, then for
/// the setting and each `--try` on top of it one render at that layer's velocity, and the listener's
/// established differences — only the parts asked for, only before the room — most audible first.
/// Seconds per try, where a search over three layers takes minutes.
#[allow(clippy::too_many_arguments)]
fn render_one(
    hits: &[Hit],
    drum: Option<&str>,
    from_fit: &Option<PathBuf>,
    sets: &[(String, f64)],
    tries: &[Vec<(String, f64)>],
    layer: Option<u32>,
    velocity_override: Option<f64>,
    out: &Path,
) -> Result<(), String> {
    let drum = drum.ok_or("render needs --drum")?;
    let layer = layer.ok_or("render needs --layer")?;
    let lt = layer_takes(hits, drum, layer)?;
    let problem = Problem {
        drum: drum.to_string(),
        sessions: vec![drum.to_string()],
        known: known(drum),
        points: vec![(0, lt.perspective)],
        targets: Vec::new(),
    };
    let mut base = problem.start();
    if let Some(dir) = from_fit {
        if let Some(saved) = saved(&problem, dir) {
            base = saved;
        }
    }
    for (k, val) in sets {
        let i = problem
            .index_of(k)
            .ok_or_else(|| format!("nothing is named {k}"))?;
        base[i] = problem.axis_of(i).inverse(*val);
    }
    fast_loop(
        &problem,
        &lt,
        hits,
        drum,
        layer,
        &base,
        tries,
        velocity_override,
        out,
    )
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let manifest = args
        .first()
        .ok_or("usage: model_drums_kick_fit <manifest.tsv> baseline|fit …")?;
    let mode = args.get(1).map_or("baseline", String::as_str);
    let mut only: Option<String> = None;
    let (mut gens, mut pop, mut seed) = (30usize, 24usize, 1u64);
    let mut out = PathBuf::from("target/rendered/mxm-model-drums/kick-fit");
    let mut sets: Vec<(String, f64)> = Vec::new();
    let mut from = PathBuf::from("target/rendered/mxm-model-drums/kick-fit");
    let mut site = PathBuf::from("target/kick-ab");
    let mut rows: Vec<String> = Vec::new();
    let mut from_fit: Option<PathBuf> = None;
    let mut starts = 2usize;
    let mut map_velocity = false;
    let mut probe_rate: Option<f64> = None;
    let mut layer: Option<u32> = None;
    let mut tries: Vec<Vec<(String, f64)>> = Vec::new();
    let mut velocity_override: Option<f64> = None;
    let mut params: Vec<String> = Vec::new();
    let mut passes = 2usize;
    let mut first_step = 0.05f64;
    let mut aims: Vec<(String, String)> = Vec::new();
    let mut i = 2;
    while i < args.len() {
        let v = args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--drum" => only = Some(v),
            "--gens" => gens = v.parse().map_err(|_| "--gens")?,
            "--pop" => pop = v.parse().map_err(|_| "--pop")?,
            "--seed" => seed = v.parse().map_err(|_| "--seed")?,
            "--out" => out = PathBuf::from(v),
            "--from" => from = PathBuf::from(v),
            "--from-fit" => from_fit = Some(PathBuf::from(v)),
            "--starts" => starts = v.parse().map_err(|_| "--starts")?,
            "--rate" => probe_rate = Some(v.parse().map_err(|_| "--rate")?),
            "--layer" => layer = Some(v.parse().map_err(|_| "--layer")?),
            "--try" => {
                let mut one = Vec::new();
                for pair in v.split(',').filter(|p| !p.trim().is_empty()) {
                    let (k, val) = pair.split_once('=').ok_or("--try name=value,…")?;
                    one.push((
                        k.trim().to_string(),
                        val.trim().parse::<f64>().map_err(|_| "--try value")?,
                    ));
                }
                tries.push(one);
            }
            "--velocity" => velocity_override = Some(v.parse().map_err(|_| "--velocity")?),
            "--params" => params = v.split(',').map(|n| n.trim().to_string()).collect(),
            "--passes" => passes = v.parse().map_err(|_| "--passes")?,
            "--step" => first_step = v.parse().map_err(|_| "--step")?,
            "--aims" => {
                for pair in v.split(',') {
                    let (k, id) = pair.split_once('=').ok_or("--aims setting=reading,…")?;
                    aims.push((k.trim().to_string(), id.trim().to_string()));
                }
            }
            "--laws" => {
                let _ = LAWS.set(v.split(',').map(|n| n.trim().to_string()).collect());
            }
            "--site" => site = PathBuf::from(v),
            "--set" => {
                let (k, val) = v.split_once('=').ok_or("--set name=value")?;
                sets.push((
                    k.to_string(),
                    val.parse::<f64>().map_err(|_| "--set value")?,
                ));
            }
            "--map-velocity" => {
                map_velocity = v == "yes";
                shared_option("--map-velocity", &v)?;
            }
            other => {
                if !shared_option(other, &v)? {
                    return Err(format!("unknown option {other}"));
                }
            }
        }
        i += 2;
    }
    let hits = read_manifest(Path::new(manifest))?;
    if mode == "render" {
        return render_one(
            &hits,
            only.as_deref(),
            &from_fit,
            &sets,
            &tries,
            layer,
            velocity_override,
            &out,
        );
    }
    let mut drums: Vec<String> = hits.iter().map(|h| h.drum.clone()).collect();
    drums.sort();
    drums.dedup();
    if let Some(d) = &only {
        // A list (`a,b`); one drum's sessions joined (`a+b`) are fitted as one drum.
        drums = d.split(',').map(str::to_string).collect();
    }
    let mut summary: BTreeMap<String, f64> = BTreeMap::new();
    for drum in &drums {
        let problem = build(&hits, drum)?;
        for name in FROZEN.get().into_iter().flatten() {
            problem
                .index_of(name)
                .ok_or_else(|| format!("{drum}: nothing is named {name}"))?;
        }
        let mut start = problem.start();
        if let Some(dir) = &from_fit {
            if let Some(x) = saved(&problem, dir) {
                start = x;
            }
        }
        for (k, val) in &sets {
            let i = problem
                .index_of(k)
                .ok_or_else(|| format!("{drum}: nothing is named {k}"))?;
            start[i] = problem.axis_of(i).inverse(*val);
        }
        if map_velocity {
            problem.map_velocities(&mut start);
        }
        match mode {
            "baseline" => {
                let signs = signs_for(&problem, &start);
                report_fit(&problem, &start, &signs, &out.join("baseline"))?;
                summary.insert(drum.clone(), evaluate(&problem, &start, &signs, false).0);
            }
            "tune-kit" => {
                // The recording's kit (`--kit FILE`): its coupling levels, the drum held.
                let signs = signs_for(&problem, &start);
                let lines = tune_kit(&problem, &start, &signs, passes);
                std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
                write_kit(&out.join("kit.tsv"), &lines)?;
                println!("kit -> {}", out.join("kit.tsv").display());
            }
            "calibrate" => {
                // A first try aimed at the takes' measurements (`kick_fit::calibrate`).
                let named = aims
                    .iter()
                    .map(|(n, id)| {
                        problem
                            .index_of(n)
                            .map(|i| (i, n.clone(), id.clone()))
                            .ok_or_else(|| format!("{drum}: nothing is named {n}"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let signs = signs_for(&problem, &start);
                let mut x = calibrate(&problem, &start, &signs, &named, passes);
                if map_velocity {
                    problem.map_velocities(&mut x);
                }
                let signs = signs_for(&problem, &x);
                report_fit(&problem, &x, &signs, &out)?;
                summary.insert(drum.clone(), evaluate(&problem, &x, &signs, false).0);
            }
            "tune" | "steps" => {
                // A parallel bisection of the named settings (`kick_fit::tune`), or the owner's
                // step each side (`kick_fit::step_search`).
                let named = params
                    .iter()
                    .map(|n| {
                        problem
                            .index_of(n)
                            .map(|i| (i, n.clone()))
                            .ok_or_else(|| format!("{drum}: nothing is named {n}"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let signs = signs_for(&problem, &start);
                let (mut x, _) = if mode == "steps" {
                    step_search(&problem, &start, &signs, &named, first_step, passes)
                } else {
                    tune(&problem, &start, &signs, &named, passes)
                };
                if map_velocity {
                    problem.map_velocities(&mut x);
                }
                let signs = signs_for(&problem, &x);
                report_fit(&problem, &x, &signs, &out)?;
                summary.insert(drum.clone(), evaluate(&problem, &x, &signs, false).0);
            }
            "fit" => {
                let x = fit(&problem, &start, starts, gens, pop, seed, &out)?;
                let signs = signs_for(&problem, &x);
                summary.insert(drum.clone(), evaluate(&problem, &x, &signs, false).0);
            }
            "force" => {
                // The contact force through the strike, per layer: every 0.5 ms for 25 ms, and how
                // often its slope turns during the contact (a smooth push turns once).
                let x = start.clone();
                let mut x = x;
                if map_velocity {
                    problem.map_velocities(&mut x);
                }
                for t in &problem.targets {
                    let rate = probe_rate.unwrap_or(f64::from(t.rate));
                    let mut drum = MembraneDrum::new(problem.spec(&x, t.point), rate);
                    let velocity = problem.velocities(&x, problem.points[t.point].0)[t.slot];
                    drum.strike(velocity);
                    let n = (0.025 * rate) as usize;
                    let (mut force, mut drive) = (Vec::with_capacity(n), Vec::with_capacity(n));
                    for _ in 0..n {
                        drum.tick();
                        let (f, d) = drum.contact_now();
                        force.push(f);
                        drive.push(d);
                    }
                    let turns = force
                        .windows(3)
                        .filter(|w| w[1] > 0.0 && (w[1] - w[0]) * (w[2] - w[1]) < 0.0)
                        .count();
                    let step = (0.0005 * rate) as usize;
                    let trace: Vec<String> = force
                        .iter()
                        .step_by(step)
                        .map(|f| format!("{f:.0}"))
                        .collect();
                    let report = drum.last_strike();
                    println!(
                        "L{} v {velocity:.3}: contact {:.2} ms, peak {:.0} N, slope turns {turns}; drive/force at peak {:.2}
  force (N, every 0.5 ms): {}",
                        t.layer,
                        f64::from(report.contact_samples) / rate * 1000.0,
                        report.peak_force,
                        drive.iter().zip(&force).fold(0.0f64, |m, (d, f)| if *f > 0.0 { m.max(d / f) } else { m }),
                        trace.join(" ")
                    );
                }
            }
            "page" => {
                let Some(x) = saved(&problem, &from) else {
                    println!(
                        "{drum}: no fit the model can read in {}; skipped",
                        from.display()
                    );
                    continue;
                };
                let signs = signs_for(&problem, &x);
                let audio = site.join("audio");
                std::fs::create_dir_all(&audio).map_err(|e| e.to_string())?;
                for (t, sign) in problem.targets.iter().zip(&signs) {
                    let session = problem.points[t.point].0;
                    let d = problem.view(&x, session);
                    let v = problem.velocities(&x, session);
                    let seconds = t.first.duration_s().clamp(1.0, 3.5);
                    let Some(model) = render_target(&problem, &x, t, *sign, seconds) else {
                        continue;
                    };
                    let id = rows.len() + 1;
                    let write = |name: String, s: &Sound| {
                        mxm_audio_file::write(
                            audio.join(name),
                            &s.samples,
                            1,
                            s.rate,
                            mxm_audio_file::Target::WavFloat32,
                        )
                        .map_err(|e| format!("{e:?}"))
                    };
                    write(format!("{id:03}-model.wav"), &model)?;
                    write(format!("{id:03}-original.wav"), &t.first)?;
                    let q = |s: &str| s.replace('\\', "/").replace('"', "'");
                    rows.push(format!(
                        "{{\"id\": {id}, \"label\": \"{} {} layer {}\", \"group\": \"{}\", \"machine\": \"mxm-model-drums\", \"voice\": \"{}-{}\", \"reference\": \"{}\", \"source\": \"{}\", \"note\": \"fitted: velocity {:.2}, batter {:.1} Hz, loss {:.2} s, pillow {:.2} s\"}}",
                        drum,
                        problem.point_name(t.point),
                        t.layer,
                        drum,
                        drum,
                        problem.file_name(t.point),
                        q(&t.files[0].display().to_string()),
                        drum,
                        v[t.slot],
                        problem.value(&d, "batter_hz"),
                        problem.value(&d, "loss_low_s"),
                        problem.value(&d, "pillow_s"),
                    ));
                }
            }
            other => return Err(format!("unknown mode {other}")),
        }
    }
    if mode == "page" {
        std::fs::write(
            site.join("ab-mapping.json"),
            format!("[\n{}\n]\n", rows.join(",\n")),
        )
        .map_err(|e| e.to_string())?;
        std::fs::write(
            site.join("index.html"),
            page_html(
                "Kick fit",
                "Kick fit: one model, many kicks",
                "Each fitted kick's render beside one real take at the same listening point and layer, level-matched. Local only.",
                &rows,
            ),
        )
        .map_err(|e| e.to_string())?;
        println!("{} rows -> {}", rows.len(), site.display());
        return Ok(());
    }
    println!("\nloss by drum:");
    for (d, l) in &summary {
        println!("  {d:14} {l:.2}");
    }
    Ok(())
}
