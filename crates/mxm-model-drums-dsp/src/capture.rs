//! Rendering a kit to one-shots, and playing those one-shots back: Resample, as
//! `mxm-drum-machine-dsp`'s `capture` (the owner, 2026-10-26: "It does not have the resample feature
//! to make sample packs").
//!
//! Resample freezes each slot into a buffer and plays the buffer instead of the model. This module
//! owns both halves and nothing else: it renders, it reads back, and it never touches a file, a
//! parameter or a host. Writing a sample pack is the plugin's.
//!
//! # A capture is a pure function of the patch and the rate
//!
//! A slot's sound depends on more than its patch. [`CAPTURE_VELOCITY`] fixes the strike, the mix is
//! neutralised and the routes are left off ([`capture_patch`]), and the engine starts from its
//! deterministic reset. Every slot is struck at the same instant in one engine and read from its own
//! auxiliary output: model drums' voices share no source, so that is each slot's own render.
//!
//! **The models are not built again.** A capture is rendered with a [`ModelLibrary`] the caller
//! hands over, normally a clone of the plugin's own, whose tables are shared: a model a slot already
//! plays costs nothing to capture, and one still missing is built in the clone.
//!
//! # What the reader does and does not do
//!
//! A frozen hit reads its slot's Tune as a playback rate, so pitch and duration move together as on
//! any sampler, and its Decay only ever shortens **the capture it is given**: there is no material
//! past the end of a buffer. So Decay is baked into the capture and Tune is not, as the drum
//! machine's found (its owner's report of 2026-09-21: capturing at the reference Decay put every
//! longer one out of reach). Both are read at the strike, with the slot's routes, as a live strike
//! reads its controls, so a route on Tune still varies each hit.
//!
//! **The named losses** (`plans/plan-names-and-resample.md` §3): a frozen hit keeps the tone it was
//! captured at, its velocity scaling only its level by the model's own law; the other controls and
//! their routes are as captured; a choke group's cut, a hi-hat's pedal included, fades it over the
//! de-click rather than closing it as the model would.

use crate::SLOT_COUNT;
use crate::engine::{
    Engine, MODELS, ModelId, ModelLibrary, ModulationPatch, RING_VOICES, RouteSource, SlotPatch,
    TriggerGroup,
};
use crate::ringing_kick::CONTROLS;
use mxm_part_routing::Destination;

/// The strike every capture is taken at: the drum machine's, and model drums' own sound display's
/// (velocity 0.82), so a capture and the drawing describe the same hit.
pub const CAPTURE_VELOCITY: f32 = 0.82;

/// The longest capture, in seconds, before truncation. A cymbal still ringing here is faded out and
/// **reported** as truncated: reaching the cap is not a failure.
pub const MAX_CAPTURE_SECONDS: f32 = 8.0;

/// Below this a captured sample counts as silence when trimming a tail. A voice parks at exact
/// zeros, so this only has to survive the last flushed step.
const SILENCE: f32 = 1.0e-9;

/// The fade applied to a capture that reached [`MAX_CAPTURE_SECONDS`], in seconds.
pub const TRUNCATION_FADE_SECONDS: f32 = 0.010;

/// The lowest rate a capture renders at: the engine's and the plugin's floor.
pub const MIN_SAMPLE_RATE: f32 = 1_000.0;

/// The general controls a frozen hit reads, by index: Tune (control 1) and Decay (control 2), every
/// model's (`kit::controls`, `ringing_kick::controls`, …).
pub const TUNE: usize = 0;
pub const DECAY: usize = 1;

/// Why a kit could not be captured. Reaching the length cap is deliberately absent: that is
/// truncation, reported on the capture itself.
#[derive(Debug, Clone, PartialEq)]
pub enum CaptureError {
    /// A buffer could not be reserved. The kit keeps whatever it had.
    Allocation { slot: usize, frames: usize },
    /// A model produced a non-finite sample, which must never reach a buffer or a file.
    NonFinite { slot: usize, frame: usize },
    /// The sample rate was not a usable audio rate.
    SampleRate(f32),
    /// The caller asked to stop before the kit was finished: a capture is long, and the thread
    /// running it is joined when the plugin goes away.
    Cancelled,
}

/// One slot's frozen one-shot: immutable once built.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotCapture {
    samples: Vec<f32>,
    sample_rate: f32,
    truncated: bool,
    peak: f32,
    decay: f32,
    model: ModelId,
}

impl SlotCapture {
    /// The captured audio, mono, at [`Self::sample_rate`].
    #[must_use]
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    /// The rate the capture was rendered at. A kit captured at another rate is stale.
    #[must_use]
    pub const fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// Whether the model was still sounding when [`MAX_CAPTURE_SECONDS`] ran out.
    #[must_use]
    pub const fn truncated(&self) -> bool {
        self.truncated
    }

    /// The largest absolute sample in the capture.
    #[must_use]
    pub const fn peak(&self) -> f32 {
        self.peak
    }

    /// The Decay the capture was rendered at (control 2), which the reader shortens *from*.
    #[must_use]
    pub const fn decay(&self) -> f32 {
        self.decay
    }

    /// The model captured: a frozen hit reads its laws (its Tune, its velocity), whatever the slot
    /// selects since, as nothing re-renders while frozen.
    #[must_use]
    pub const fn model(&self) -> ModelId {
        self.model
    }

    /// The capture's length in frames.
    #[must_use]
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Whether the slot captured nothing, which is what an Off or unavailable slot does.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}

/// Sixteen one-shots rendered together.
#[derive(Debug, Clone, PartialEq)]
pub struct KitCapture {
    slots: [SlotCapture; SLOT_COUNT],
    sample_rate: f32,
    /// Which request this kit answers: a number the owner stamps and compares, zero until stamped.
    /// The plugin numbers its engages, so a kit made for one it has since left is never installed.
    request: u32,
}

impl KitCapture {
    /// One slot's capture.
    #[must_use]
    pub fn slot(&self, slot: usize) -> &SlotCapture {
        &self.slots[slot]
    }

    /// The rate every slot in this kit was rendered at.
    #[must_use]
    pub const fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// Whether any slot ran out of capture length.
    #[must_use]
    pub fn any_truncated(&self) -> bool {
        self.slots.iter().any(SlotCapture::truncated)
    }

    /// The request this kit answers, as stamped by [`Self::answering`]; zero if never stamped.
    #[must_use]
    pub const fn request(&self) -> u32 {
        self.request
    }

    /// This kit, stamped as the answer to `request`.
    #[must_use]
    pub fn answering(mut self, request: u32) -> Self {
        self.request = request;
        self
    }
}

/// The patch a slot is captured with: its own sound, none of the mix around it.
///
/// Level, Pan and the keyboard's pitch are the frozen slot's to apply after the capture; Mute and
/// Solo reach the engine as Level zero, so a muted slot still captures. **Tune is captured at its
/// reference and Decay as set** (the module documentation). The routes are left off: what a route
/// does at a strike is performance, and Level and Pan's are applied after the capture, as live. Its
/// choke group is left off too, as every slot is struck together.
#[must_use]
pub fn capture_patch(patch: SlotPatch) -> SlotPatch {
    let mut controls = patch.controls;
    controls[TUNE] = 0.0;
    let mut routes = patch.routes;
    for route in &mut routes {
        route.source = RouteSource::Off;
    }
    SlotPatch {
        controls,
        pitch: 0.0,
        level: 1.0,
        pan: 0.0,
        choke_group: 0,
        routes,
        ..patch
    }
}

/// Renders every slot of `patches` to its own one-shot, with the models of `library`.
///
/// **Never call this from an audio thread**: it allocates and renders seconds of audio. The engine
/// it builds is its own, so the live one is untouched.
///
/// # Errors
///
/// [`CaptureError`] when the rate is unusable, a buffer cannot be reserved, or a model produces a
/// non-finite sample. A failure leaves the caller's existing kit alone.
pub fn capture_kit(
    patches: &[SlotPatch; SLOT_COUNT],
    sample_rate: f32,
    library: ModelLibrary,
) -> Result<KitCapture, CaptureError> {
    capture_kit_until(patches, sample_rate, library, &|| false)
}

/// How often `capture_kit_until` asks whether to stop.
const CANCEL_CHECK_FRAMES: usize = 1_024;

/// Renders every slot, stopping early if `cancelled` says to: the form to use wherever the render
/// can outlive the caller's certainty that it is still wanted.
///
/// # Errors
///
/// As [`capture_kit`], plus [`CaptureError::Cancelled`].
pub fn capture_kit_until(
    patches: &[SlotPatch; SLOT_COUNT],
    sample_rate: f32,
    library: ModelLibrary,
    cancelled: &dyn Fn() -> bool,
) -> Result<KitCapture, CaptureError> {
    let mut progress = KitCaptureInProgress::begin_until(patches, sample_rate, library, cancelled)?;
    loop {
        if cancelled() {
            return Err(CaptureError::Cancelled);
        }
        if progress.render(CANCEL_CHECK_FRAMES)? {
            return Ok(progress.finish());
        }
    }
}

/// A kit capture that can be rendered a piece at a time: the caller asks for a bounded number of
/// frames and comes back for the rest, and nothing is published until [`Self::finish`]. The engine
/// is boxed, so this value stays small on a host's main thread (`a_capture_fits_a_one_megabyte_stack`).
pub struct KitCaptureInProgress {
    engine: Box<Engine>,
    patches: [SlotPatch; SLOT_COUNT],
    destinations: [Destination; SLOT_COUNT],
    buffers: [Vec<f32>; SLOT_COUNT],
    rendered: usize,
    cap: usize,
    sample_rate: f32,
}

impl KitCaptureInProgress {
    /// Installs every slot's model from `library`, reserves the buffers and strikes every slot that
    /// plays: all the allocation happens here, so a chunk never grows a buffer part-way.
    ///
    /// # Errors
    ///
    /// [`CaptureError::SampleRate`] or [`CaptureError::Allocation`].
    pub fn begin(
        patches: &[SlotPatch; SLOT_COUNT],
        sample_rate: f32,
        library: ModelLibrary,
    ) -> Result<Self, CaptureError> {
        Self::begin_until(patches, sample_rate, library, &|| false)
    }

    /// [`Self::begin`], stopping between one batch of model builds and the next if `cancelled` says
    /// to: a model missing from `library` is built here, the slow part of a start, and the capture
    /// thread's teardown must not wait for a kit's worth of them.
    ///
    /// # Errors
    ///
    /// As [`Self::begin`], plus [`CaptureError::Cancelled`].
    pub fn begin_until(
        patches: &[SlotPatch; SLOT_COUNT],
        sample_rate: f32,
        mut library: ModelLibrary,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Self, CaptureError> {
        if !sample_rate.is_finite() || sample_rate < MIN_SAMPLE_RATE {
            return Err(CaptureError::SampleRate(sample_rate));
        }
        let capture_patches: [SlotPatch; SLOT_COUNT] =
            core::array::from_fn(|i| capture_patch(patches[i]));
        let destinations: [Destination; SLOT_COUNT] = core::array::from_fn(Destination::Auxiliary);

        let mut engine = Box::new(Engine::new());
        drop(engine.take_library());
        engine.set_sample_rate(sample_rate);
        library.set_sample_rate(sample_rate);
        let models: [ModelId; SLOT_COUNT] = core::array::from_fn(|i| capture_patches[i].model);
        // A batch of the machine's cores' worth at once, as the library builds them side by side:
        // between batches the start can stop, so a teardown waits for one batch, about one
        // model's build.
        let batch = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
        for models in models.chunks(batch) {
            if cancelled() {
                return Err(CaptureError::Cancelled);
            }
            library.build(models);
        }
        engine.prepare(&mut library, &models);
        // Installed rather than transitioned: a transfer would fade each capture's first
        // milliseconds.
        engine.reset_output_destinations(&destinations);

        let cap = (sample_rate * MAX_CAPTURE_SECONDS) as usize;
        let mut buffers: [Vec<f32>; SLOT_COUNT] = core::array::from_fn(|_| Vec::new());
        let mut triggers = TriggerGroup::new();
        for (slot, buffer) in buffers.iter_mut().enumerate() {
            if capture_patches[slot].model.index().is_none() {
                continue;
            }
            // Reserved up front so a render cannot grow a buffer mid-pass, and fallibly because an
            // infallible allocation that fails aborts the host.
            buffer
                .try_reserve_exact(cap)
                .map_err(|_| CaptureError::Allocation { slot, frames: cap })?;
            triggers.push(slot, CAPTURE_VELOCITY);
        }
        engine.trigger_group(&capture_patches, &ModulationPatch::default(), triggers);

        Ok(Self {
            engine,
            patches: capture_patches,
            destinations,
            buffers,
            rendered: 0,
            cap,
            sample_rate,
        })
    }

    /// Renders at most `frames` more, and says whether the kit is complete.
    ///
    /// # Errors
    ///
    /// [`CaptureError::NonFinite`], which must never reach a buffer because it would reach a file
    /// next.
    pub fn render(&mut self, frames: usize) -> Result<bool, CaptureError> {
        let modulation = ModulationPatch::default();
        let until = (self.rendered + frames).min(self.cap);
        while self.rendered < until {
            let frame = self
                .engine
                .process_routed(&self.patches, &modulation, &self.destinations);
            for (slot, buffer) in self.buffers.iter_mut().enumerate() {
                if buffer.capacity() == 0 {
                    continue;
                }
                let sample = frame.individual[slot];
                if !sample.is_finite() {
                    return Err(CaptureError::NonFinite {
                        slot,
                        frame: self.rendered,
                    });
                }
                buffer.push(sample);
            }
            self.rendered += 1;
            if !self.engine.is_active() {
                return Ok(true);
            }
        }
        Ok(self.rendered >= self.cap)
    }

    /// Trims, fades and hands over the finished kit.
    #[must_use]
    pub fn finish(mut self) -> KitCapture {
        // Only a kit that filled the cap was still sounding when it ran out.
        let truncated = self.rendered >= self.cap;
        let fade = ((self.sample_rate * TRUNCATION_FADE_SECONDS) as usize).max(1);
        let (sample_rate, cap) = (self.sample_rate, self.cap);
        let patches = self.patches;
        let slots = core::array::from_fn(|slot| {
            let mut samples = std::mem::take(&mut self.buffers[slot]);
            // The pass runs until the *last* slot goes quiet, so each buffer is cut back to its own
            // tail: a slot's capture is independent of what it was captured beside, and an exported
            // one-shot is not mostly padding.
            let sounding = samples
                .iter()
                .rposition(|s| s.abs() > SILENCE)
                .map_or(0, |last| last + 1);
            samples.truncate(sounding);
            let cut = samples.len() == cap && truncated;
            if cut {
                fade_out(&mut samples, fade);
            }
            let peak = samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
            SlotCapture {
                samples,
                sample_rate,
                truncated: cut,
                peak,
                decay: patches[slot].controls[DECAY],
                model: patches[slot].model,
            }
        });
        KitCapture {
            slots,
            sample_rate,
            request: 0,
        }
    }
}

/// Ramps the last `fade` frames to zero, so a truncated tail does not click.
fn fade_out(samples: &mut [f32], fade: usize) {
    let len = samples.len();
    let fade = fade.min(len);
    if fade == 0 {
        return;
    }
    let start = len - fade;
    for (offset, sample) in samples[start..].iter_mut().enumerate() {
        *sample *= 1.0 - (offset as f32 + 1.0) / fade as f32;
    }
}

/// How a frozen hit's level follows its velocity, relative to the capture's: the model's own law.
/// A sound recorded at one strength (`Model::struck_at`) sets only its level, `STRUCK_RANGE_DB` down
/// at the softest, exactly as live; any other's level is its velocity, its tone the capture's (the
/// named loss).
#[must_use]
pub fn velocity_gain(model: ModelId, velocity: f32) -> f32 {
    let law = |v: f32| match model.index().and_then(|m| MODELS[m].struck_at) {
        Some(at) => crate::engine::struck_gain(v, at),
        None => v,
    };
    let velocity = if velocity.is_finite() {
        velocity.clamp(0.0, 1.0)
    } else {
        0.0
    };
    law(velocity) / law(CAPTURE_VELOCITY)
}

/// The playback rate's semitones a frozen hit reads for its routed Tune (control 1) and the
/// keyboard's `pitch`: the model's own Tune law, from its controls.
#[must_use]
pub fn playback_semitones(model: ModelId, tune: f32, pitch: f32) -> f32 {
    let Some(m) = model.index() else {
        return 0.0;
    };
    let mut controls = [0.0f32; CONTROLS];
    controls[TUNE] = if tune.is_finite() {
        tune.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let tune = (MODELS[m].controls)(&controls).0.tune;
    let pitch = if pitch.is_finite() { pitch } else { 0.0 };
    (tune as f32 + pitch).clamp(-48.0, 48.0)
}

/// How many hits one frozen slot can have sounding at once: as many as a live slot rings
/// (`RING_VOICES`), and one to spare, so a hit that finds every ring sounding fades the oldest over
/// the de-click rather than cutting it (`CaptureVoice::trigger`). A reader is a position and an
/// envelope over the one immutable buffer, so overlap costs reader state and no memory.
pub const READERS_PER_SLOT: usize = RING_VOICES + 1;

/// Half the interpolator's width, in source frames.
const SINC_TAPS: isize = 8;

/// How a slot answers a second hit while the first still sounds, as its model does live
/// (`Model::rings_on`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Retrigger {
    /// The new hit cuts the old, which fades over the de-click.
    #[default]
    Restart,
    /// A new reader beside the old, so the tails sum: a kit drum's ring.
    Overlap,
}

/// One sounding hit: a position in the buffer, its rate and the envelope over it.
#[derive(Debug, Clone, Copy)]
struct Reader {
    position: f64,
    rate: f64,
    gain: f32,
    /// Per-frame multiplier for the shortening envelope; 1.0 leaves the captured decay alone.
    decay_step: f32,
    envelope: f32,
    /// The de-click fade: 1 while the hit sounds, falling by `fade_step` once it is cut.
    fade: f32,
    fade_step: f32,
    age: u64,
    active: bool,
}

impl Reader {
    const SILENT: Self = Self {
        position: 0.0,
        rate: 1.0,
        gain: 0.0,
        decay_step: 1.0,
        envelope: 1.0,
        fade: 1.0,
        fade_step: 0.0,
        age: 0,
        active: false,
    };
}

/// Plays one slot's capture.
#[derive(Debug, Clone)]
pub struct CaptureVoice {
    readers: [Reader; READERS_PER_SLOT],
    struck: u64,
}

impl Default for CaptureVoice {
    fn default() -> Self {
        Self::new()
    }
}

impl CaptureVoice {
    /// A voice with nothing sounding.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            readers: [Reader::SILENT; READERS_PER_SLOT],
            struck: 0,
        }
    }

    /// Starts a hit at `gain` ([`velocity_gain`]), its Decay `decay` (control 2, routed: below the
    /// capture's it shortens, above it does nothing), `semitones` of playback rate
    /// ([`playback_semitones`]). `retire_step` is the de-click's fade a frame, for a hit a
    /// [`Retrigger::Restart`] cuts.
    pub fn trigger(
        &mut self,
        capture: &SlotCapture,
        gain: f32,
        decay: f32,
        semitones: f32,
        retrigger: Retrigger,
        retire_step: f32,
    ) {
        if capture.is_empty() {
            return;
        }
        if retrigger == Retrigger::Restart {
            self.retire(retire_step);
        }
        self.struck = self.struck.wrapping_add(1);
        // A spare is kept free: the hit that takes the last one fades the oldest still sounding, so
        // the next has a reader without cutting one. Only a burst of more hits than readers within
        // the de-click cuts the oldest, as a last resort.
        let index = self
            .readers
            .iter()
            .position(|r| !r.active)
            .unwrap_or_else(|| self.oldest());
        self.readers[index] = Reader {
            position: 0.0,
            rate: f64::from(2.0_f32.powf(semitones / 12.0)),
            gain: if gain.is_finite() { gain.max(0.0) } else { 0.0 },
            decay_step: decay_step(decay, capture),
            envelope: 1.0,
            fade: 1.0,
            fade_step: 0.0,
            age: self.struck,
            active: true,
        };
        if self.readers.iter().all(|r| r.active) {
            let oldest = self
                .readers
                .iter()
                .enumerate()
                .filter(|(i, r)| *i != index && r.fade_step == 0.0)
                .min_by_key(|(_, r)| r.age)
                .map(|(i, _)| i);
            if let Some(oldest) = oldest {
                self.readers[oldest].fade_step = retire_step.max(f32::MIN_POSITIVE);
            }
        }
    }

    /// Fades every hit out over the de-click: a choke, a choke group's cut, or a restart.
    pub fn retire(&mut self, retire_step: f32) {
        for reader in &mut self.readers {
            if reader.active && reader.fade_step == 0.0 {
                reader.fade_step = retire_step.max(f32::MIN_POSITIVE);
            }
        }
    }

    /// Clears every reader and the strike counter.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Whether any hit still sounds.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.readers.iter().any(|r| r.active)
    }

    /// The frames until every hit has read `capture` out, at the latest: Decay or a fade can end
    /// one sooner, never later. Tune down, a hit reads it out slowly, so this is what the plugin
    /// tells a host as its tail.
    #[must_use]
    pub fn remaining_frames(&self, capture: &SlotCapture) -> u64 {
        let len = capture.len() as f64;
        self.readers
            .iter()
            .filter(|r| r.active)
            .map(|r| ((len - r.position).max(0.0) / r.rate.max(f64::MIN_POSITIVE)).ceil() as u64)
            .max()
            .unwrap_or(0)
    }

    /// Renders one frame. A rate is a clock: pitch and duration move together.
    #[must_use]
    pub fn process(&mut self, capture: &SlotCapture) -> f32 {
        if capture.is_empty() {
            return 0.0;
        }
        let samples = capture.samples();
        let mut sum = 0.0_f32;
        for reader in &mut self.readers {
            if !reader.active {
                continue;
            }
            let value = read(samples, reader.position, reader.rate);
            sum += value * reader.gain * reader.envelope * reader.fade;
            reader.envelope *= reader.decay_step;
            reader.position += reader.rate;
            reader.fade -= reader.fade_step;
            // A reader stops at the end of its material, when the shortening envelope has taken it
            // below audibility, or when its fade is over: exact idle, as a parked voice's.
            if reader.position >= samples.len() as f64
                || reader.envelope < SILENCE
                || reader.fade <= 0.0
            {
                reader.active = false;
            }
        }
        sum
    }

    fn oldest(&self) -> usize {
        self.readers
            .iter()
            .enumerate()
            .min_by_key(|(_, r)| r.age)
            .map_or(0, |(i, _)| i)
    }
}

/// The per-frame envelope multiplier for `decay`, **relative to the value the capture holds**:
/// matching it leaves the capture alone, below it the hit reaches silence in a share of its length
/// (a twentieth at the axis floor), and above it nothing happens here, because a capture has no
/// material past its end.
fn decay_step(decay: f32, capture: &SlotCapture) -> f32 {
    let decay = if decay.is_finite() { decay } else { 0.0 } - capture.decay;
    if decay >= 0.0 || capture.is_empty() {
        return 1.0;
    }
    const SHORTEST: f32 = 0.05;
    let shrink = SHORTEST + (1.0 - SHORTEST) * (1.0 + decay.max(-1.0));
    let frames = (capture.len() as f32 * shrink).max(1.0);
    (SILENCE.ln() / frames).exp()
}

/// Reads `samples` at a fractional `position`, band-limited for the playback `rate`: a windowed
/// sinc whose cutoff narrows above unity (mxm-kit's `docs/oscillators/14-samplers.md` §14.5), and at
/// unity on a whole position a plain fetch, so a kit at its reference pitch is a straight copy.
fn read(samples: &[f32], position: f64, rate: f64) -> f32 {
    let len = samples.len() as f64;
    if position < 0.0 || position >= len {
        return 0.0;
    }
    let index = position.floor() as isize;
    let fraction = position - position.floor();
    if rate == 1.0 && fraction == 0.0 {
        return samples[index as usize];
    }
    let cutoff = if rate > 1.0 { 1.0 / rate } else { 1.0 };
    let mut sum = 0.0_f64;
    let mut weight = 0.0_f64;
    for tap in -SINC_TAPS + 1..=SINC_TAPS {
        let at = index + tap;
        if at < 0 || at as usize >= samples.len() {
            continue;
        }
        let x = f64::from(tap as i32) - fraction;
        let w = sinc(x * cutoff) * blackman(x);
        sum += f64::from(samples[at as usize]) * w;
        weight += w;
    }
    if weight.abs() < 1.0e-12 {
        return 0.0;
    }
    (sum / weight) as f32
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1.0e-9 {
        1.0
    } else {
        (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x)
    }
}

/// The Blackman window over the kernel's full width, zero at the ends.
fn blackman(x: f64) -> f64 {
    let half = SINC_TAPS as f64;
    if x.abs() >= half {
        return 0.0;
    }
    let t = (x + half) / (2.0 * half);
    0.42 - 0.5 * (2.0 * std::f64::consts::PI * t).cos()
        + 0.08 * (4.0 * std::f64::consts::PI * t).cos()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn kit(model: ModelId) -> [SlotPatch; SLOT_COUNT] {
        let mut patches = [SlotPatch {
            model: ModelId::OFF,
            ..SlotPatch::default()
        }; SLOT_COUNT];
        patches[0].model = model;
        patches
    }

    fn capture(patches: &[SlotPatch; SLOT_COUNT]) -> KitCapture {
        capture_kit(patches, RATE, ModelLibrary::new(RATE)).expect("a kit")
    }

    /// The plugin captures inside `activate`, on the host's main thread, whose stack is 1 MB on
    /// Windows (`clap-validator`'s included). Overflowing aborts the whole test binary, loudly.
    #[test]
    fn a_capture_fits_a_one_megabyte_stack() {
        let rendered = std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(|| {
                let patches = kit(ModelId::KICK_24_OPEN);
                let mut progress =
                    KitCaptureInProgress::begin(&patches, RATE, ModelLibrary::new(RATE))
                        .expect("begins");
                progress.render(4_800).expect("renders")
            })
            .expect("spawns")
            .join();
        assert!(rendered.is_ok(), "the capture fits");
    }

    #[test]
    fn a_capture_is_the_slots_own_render_and_off_slots_capture_nothing() {
        let kit = capture(&kit(ModelId::KICK_24_OPEN));
        assert!(!kit.slot(0).is_empty(), "the kick sounds");
        assert!(kit.slot(0).peak() > 0.01);
        for slot in 1..SLOT_COUNT {
            assert!(kit.slot(slot).is_empty(), "slot {slot} is Off");
        }
        assert_eq!(kit.slot(0).model(), ModelId::KICK_24_OPEN);
        assert!(!kit.any_truncated(), "a kick ends before the cap");
    }

    #[test]
    fn the_same_patch_captures_the_same_bytes() {
        let patches = kit(ModelId::SNARE_14_A);
        assert_eq!(capture(&patches), capture(&patches));
    }

    /// Level, Pan, the keyboard's pitch, Tune and the routes are applied after the capture.
    #[test]
    fn the_mix_and_tune_are_not_baked_into_a_capture() {
        let plain = capture(&kit(ModelId::TOM_14));
        let mut mixed = kit(ModelId::TOM_14);
        mixed[0].level = 0.25;
        mixed[0].pan = -1.0;
        mixed[0].pitch = 7.0;
        mixed[0].controls[TUNE] = 0.5;
        mixed[0].routes[0] = crate::engine::Route {
            source: RouteSource::Random,
            target: crate::engine::RouteTarget::Control(3),
            amount: 1.0,
        };
        assert_eq!(plain.slot(0).samples(), capture(&mixed).slot(0).samples());
    }

    /// Decay is baked in: a longer one captures a longer tail, and the capture remembers it.
    #[test]
    fn a_longer_decay_is_baked_into_the_capture() {
        let short = capture(&kit(ModelId::TOM_14));
        let mut long = kit(ModelId::TOM_14);
        long[0].controls[DECAY] = 0.5;
        let long = capture(&long);
        assert!(long.slot(0).len() > short.slot(0).len());
        assert_eq!(long.slot(0).decay(), 0.5);
    }

    #[test]
    fn a_hostile_sample_rate_is_refused_rather_than_rendered() {
        for rate in [0.0, -48_000.0, f32::NAN, 500.0] {
            assert!(matches!(
                capture_kit(&kit(ModelId::KICK_24_OPEN), rate, ModelLibrary::new(RATE)),
                Err(CaptureError::SampleRate(_))
            ));
        }
    }

    #[test]
    fn a_cancelled_capture_stops() {
        let result = capture_kit_until(
            &kit(ModelId::KICK_24_OPEN),
            RATE,
            ModelLibrary::new(RATE),
            &|| true,
        );
        assert_eq!(result, Err(CaptureError::Cancelled));
    }

    /// A crash rings past the cap: reported as truncated, and faded to silence at its end.
    #[test]
    fn a_truncated_capture_ends_at_silence() {
        let kit = capture(&kit(ModelId::CRASH_17));
        let crash = kit.slot(0);
        assert!(crash.truncated() && kit.any_truncated());
        assert_eq!(crash.len(), (RATE * MAX_CAPTURE_SECONDS) as usize);
        assert!(crash.samples().last().unwrap().abs() < 1e-6);
        assert!(crash.samples().iter().all(|s| s.is_finite()));
    }

    /// At its reference Tune and Decay and the capture's velocity, a frozen hit is the capture,
    /// sample for sample.
    #[test]
    fn a_frozen_hit_at_the_reference_is_the_capture() {
        let kit = capture(&kit(ModelId::SNARE_14_A));
        let capture = kit.slot(0);
        let mut voice = CaptureVoice::new();
        let gain = velocity_gain(capture.model(), CAPTURE_VELOCITY);
        assert_eq!(gain, 1.0);
        let semitones = playback_semitones(capture.model(), 0.0, 0.0);
        voice.trigger(capture, gain, 0.0, semitones, Retrigger::Overlap, 0.01);
        let played: Vec<f32> = (0..capture.len()).map(|_| voice.process(capture)).collect();
        assert_eq!(played, capture.samples());
        assert!(!voice.is_active(), "and stops at its end");
    }

    /// An octave up reads twice as fast, half as long; a shorter Decay ends sooner; a longer one
    /// than the capture's changes nothing.
    #[test]
    fn tune_is_a_playback_rate_and_decay_only_shortens() {
        let kit = capture(&kit(ModelId::TOM_14));
        let capture = kit.slot(0);
        let length = |tune: f32, decay: f32| {
            let mut voice = CaptureVoice::new();
            let semitones = playback_semitones(capture.model(), tune, 0.0);
            voice.trigger(capture, 1.0, decay, semitones, Retrigger::Overlap, 0.01);
            let mut frames = 0;
            while voice.is_active() {
                let _ = voice.process(capture);
                frames += 1;
            }
            frames
        };
        let reference = length(0.0, 0.0);
        assert_eq!(reference, capture.len());
        let octave = playback_semitones(capture.model(), 1.0, 0.0);
        assert!(octave > 0.0, "Tune up raises the rate");
        let up = length(1.0, 0.0);
        assert!(up < reference, "{up} not under {reference}");
        assert!(length(0.0, -0.5) < reference, "a shorter Decay ends sooner");
        assert_eq!(
            length(0.0, 0.5),
            reference,
            "a longer one has nothing to read"
        );
    }

    /// A restart fades the hit it cuts over the de-click; a ringing model's hits overlap.
    #[test]
    fn a_restart_fades_the_old_hit_and_an_overlap_keeps_it() {
        let kit = capture(&kit(ModelId::CRASH_17));
        let capture = kit.slot(0);
        let step = 1.0 / 240.0;
        let mut voice = CaptureVoice::new();
        voice.trigger(capture, 1.0, 0.0, 0.0, Retrigger::Restart, step);
        for _ in 0..1_000 {
            let _ = voice.process(capture);
        }
        voice.trigger(capture, 1.0, 0.0, 0.0, Retrigger::Restart, step);
        for _ in 0..241 {
            let _ = voice.process(capture);
        }
        let sounding = voice.readers.iter().filter(|r| r.active).count();
        assert_eq!(sounding, 1, "the cut hit is gone after its fade");

        let mut voice = CaptureVoice::new();
        voice.trigger(capture, 1.0, 0.0, 0.0, Retrigger::Overlap, step);
        for _ in 0..1_000 {
            let _ = voice.process(capture);
        }
        voice.trigger(capture, 1.0, 0.0, 0.0, Retrigger::Overlap, step);
        for _ in 0..241 {
            let _ = voice.process(capture);
        }
        let sounding = voice.readers.iter().filter(|r| r.active).count();
        assert_eq!(sounding, 2, "both ring on");

        voice.retire(step);
        for _ in 0..241 {
            let _ = voice.process(capture);
        }
        assert!(!voice.is_active(), "a choke fades every hit out");
    }

    /// A capture asked to stop at its start stops before building a model: a model missing from the
    /// library is the slow part of a start, which the capture thread's teardown must not wait on.
    #[test]
    fn a_capture_cancelled_at_its_start_stops_before_building() {
        let started = std::time::Instant::now();
        let result = KitCaptureInProgress::begin_until(
            &kit(ModelId::CRASH_17),
            48_000.0,
            ModelLibrary::new(48_000.0),
            &|| true,
        );
        assert!(matches!(result, Err(CaptureError::Cancelled)));
        assert!(
            started.elapsed() < std::time::Duration::from_millis(100),
            "no model was built"
        );
    }

    /// A hit's remaining length is its capture read out at its rate: an octave down, twice the
    /// capture, as it plays.
    #[test]
    fn a_hit_an_octave_down_has_twice_its_capture_left() {
        let kit = capture(&kit(ModelId::CRASH_17));
        let capture = kit.slot(0);
        let mut voice = CaptureVoice::new();
        assert_eq!(
            voice.remaining_frames(capture),
            0,
            "nothing sounding, nothing left"
        );
        voice.trigger(capture, 1.0, 0.0, -12.0, Retrigger::Overlap, 1.0 / 240.0);
        let left = voice.remaining_frames(capture);
        assert_eq!(left, 2 * capture.len() as u64);
        let mut played = 0_u64;
        while voice.is_active() {
            let _ = voice.process(capture);
            played += 1;
        }
        assert!(
            played <= left,
            "it ends within what it said: {played} of {left}"
        );
    }

    /// A ringing drum hit faster than its rings die keeps as many as live (`RING_VOICES`): the hit
    /// that takes the last reader fades the oldest over the de-click, never cutting one.
    #[test]
    fn a_frozen_ring_keeps_the_live_ring_count_and_fades_the_oldest() {
        let kit = capture(&kit(ModelId::CRASH_17));
        let capture = kit.slot(0);
        let step = 1.0 / 240.0;
        let mut voice = CaptureVoice::new();
        let sounding = |voice: &CaptureVoice| voice.readers.iter().filter(|r| r.active).count();
        for hit in 0..RING_VOICES {
            voice.trigger(capture, 1.0, 0.0, 0.0, Retrigger::Overlap, step);
            for _ in 0..1_000 {
                let _ = voice.process(capture);
            }
            assert_eq!(sounding(&voice), hit + 1, "hit {hit} rings on");
        }
        voice.trigger(capture, 1.0, 0.0, 0.0, Retrigger::Overlap, step);
        assert_eq!(sounding(&voice), READERS_PER_SLOT, "the spare took the hit");
        let oldest = voice
            .readers
            .iter()
            .min_by_key(|r| r.age)
            .expect("a reader");
        assert!(
            oldest.active && oldest.fade_step > 0.0,
            "the oldest fades, not cut"
        );
        for _ in 0..241 {
            let _ = voice.process(capture);
        }
        assert_eq!(
            sounding(&voice),
            RING_VOICES,
            "and is gone after the de-click"
        );
        voice.trigger(capture, 1.0, 0.0, 0.0, Retrigger::Overlap, step);
        assert_eq!(
            sounding(&voice),
            READERS_PER_SLOT,
            "the next hit finds the spare again"
        );
    }

    /// A sound recorded at one strength keeps its live level law frozen; any other's level is its
    /// velocity.
    #[test]
    fn a_frozen_hits_level_follows_its_models_velocity_law() {
        assert!((velocity_gain(ModelId::KICK_24_OPEN, 0.41) - 0.5).abs() < 1e-6);
        assert_eq!(velocity_gain(ModelId::KICK_24_OPEN, f32::NAN), 0.0);
        let recorded = MODELS
            .iter()
            .find(|m| m.struck_at.is_some())
            .expect("a model recorded at one strength");
        let soft = velocity_gain(recorded.id, 0.1);
        assert!(soft > 0.0 && soft < 1.0);
        assert_eq!(velocity_gain(recorded.id, CAPTURE_VELOCITY), 1.0);
    }
}
