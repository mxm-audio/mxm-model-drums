//! Model drums' sample pack: its one-shots, rendered through the reader its frozen kit plays, and
//! what a recording of it loses. The writer, the manifest, the naming and the never-overwriting
//! are mxm-kit's `mxm_drum_shell::pack` (the drum machine's design, shared since 2026-10-26).
//!
//! A frozen slot is heard as its capture, then its Tune and Decay, then Level, Mute, Solo, Pan,
//! Master and the Level/Pan routes; the pack takes the chain up to Tune and Decay and stops, so a
//! file is at the capture's level and centred, and moving a fader cannot change an exported byte.

use std::path::Path;

use mxm_drum_shell::pack::{OneShots, render_one_shot};
use mxm_model_drums_dsp::capture::{
    CaptureVoice, DECAY, KitCapture, Retrigger, TUNE, playback_semitones,
};
use mxm_model_drums_dsp::engine::SlotPatch;
use mxm_model_drums_dsp::{SLOT_COUNT, note_for_slot};

pub use mxm_drum_shell::pack::{PackError, Written, root, slug};

/// What a recording of model drums loses: the manifest's last paragraph.
const LOSSES: &str = "Each one is a single hit at one strength:\n\
     a softer or harder hit only scales the file, where the drum would change its tone, and a \
     cymbal rings for at most eight seconds.\n";

/// What a slot's model is called in a pack's file names and manifest: its label.
fn label(patch: &SlotPatch) -> &'static str {
    crate::params::available(patch.model).map_or("slot", |spec| spec.label)
}

/// Renders one slot's exported one-shot: the capture, with its Tune and Decay applied.
///
/// Reuses the reader the frozen kit plays through, so the file is the sound rather than a second
/// implementation of it. At the capture's own level: the pack is the instrument, not a performance
/// of it.
#[must_use]
pub fn one_shot(capture: &KitCapture, slot: usize, patch: &SlotPatch) -> Vec<f32> {
    one_shot_until(capture, slot, patch, &|| false).unwrap_or_default()
}

/// [`one_shot`], stopping if `cancelled` says to (`mxm_drum_shell::pack::render_one_shot`).
///
/// # Errors
///
/// [`PackError::Cancelled`] when it stopped, [`PackError::Allocation`] when its buffer cannot be
/// had.
pub fn one_shot_until(
    capture: &KitCapture,
    slot: usize,
    patch: &SlotPatch,
    cancelled: &dyn Fn() -> bool,
) -> Result<Vec<f32>, PackError> {
    let slot_capture = capture.slot(slot);
    if slot_capture.is_empty() {
        return Ok(Vec::new());
    }
    let semitones = playback_semitones(slot_capture.model(), patch.controls[TUNE], 0.0);
    let mut voice = CaptureVoice::new();
    voice.trigger(
        slot_capture,
        1.0,
        patch.controls[DECAY],
        semitones,
        Retrigger::Restart,
        1.0,
    );
    // Tuning down lengthens the read, so the buffer cannot be sized from the capture alone.
    let rate = 2.0_f32.powf(semitones / 12.0);
    let bound = ((slot_capture.len() as f32 / rate.max(0.01)).ceil() as usize) + 1;
    render_one_shot(slot, bound, cancelled, || {
        voice.is_active().then(|| voice.process(slot_capture))
    })
}

/// A captured kit as a pack reads it, each slot played by its patch's Tune and Decay.
struct Shots<'a> {
    capture: &'a KitCapture,
    patches: &'a [SlotPatch; SLOT_COUNT],
}

impl OneShots for Shots<'_> {
    fn sample_rate(&self) -> f32 {
        self.capture.sample_rate()
    }
    fn is_empty(&self, slot: usize) -> bool {
        self.capture.slot(slot).is_empty()
    }
    fn one_shot_until(
        &self,
        slot: usize,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<f32>, PackError> {
        one_shot_until(self.capture, slot, &self.patches[slot], cancelled)
    }
    fn label(&self, slot: usize) -> &str {
        label(&self.patches[slot])
    }
    fn note(&self, slot: usize) -> Option<u8> {
        note_for_slot(slot)
    }
    fn product(&self) -> &str {
        "mxm-model-drums"
    }
    fn losses(&self) -> &str {
        LOSSES
    }
}

/// The manifest that ships beside the audio (`mxm_drum_shell::pack::manifest`).
#[must_use]
pub fn manifest(
    kit: &str,
    capture: &KitCapture,
    patches: &[SlotPatch; SLOT_COUNT],
    names: &[Option<String>; SLOT_COUNT],
) -> String {
    mxm_drum_shell::pack::manifest(kit, &Shots { capture, patches }, names)
}

/// Writes `capture` as a pack, each slot played by `patches` (`mxm_drum_shell::pack::write`).
///
/// # Errors
///
/// As the shell's.
pub fn write(
    root: &Path,
    kit: &str,
    capture: &KitCapture,
    patches: &[SlotPatch; SLOT_COUNT],
) -> Result<Written, PackError> {
    mxm_drum_shell::pack::write(root, kit, &Shots { capture, patches })
}

/// [`write`], stopping if `cancelled` says to (`mxm_drum_shell::pack::write_until`).
///
/// # Errors
///
/// As the shell's.
pub fn write_until(
    root: &Path,
    kit: &str,
    capture: &KitCapture,
    patches: &[SlotPatch; SLOT_COUNT],
    cancelled: &dyn Fn() -> bool,
) -> Result<Written, PackError> {
    mxm_drum_shell::pack::write_until(root, kit, &Shots { capture, patches }, cancelled)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use mxm_model_drums_dsp::capture::capture_kit;
    use mxm_model_drums_dsp::engine::{ModelId, ModelLibrary};
    use std::path::PathBuf;

    /// A folder for one test's packs, under the build's own folder (never the real pack folder, and
    /// never on C:), empty.
    pub(crate) fn scratch(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-packs")
            .join(format!(
                "{name}-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch root");
        dir
    }

    fn patches() -> [SlotPatch; SLOT_COUNT] {
        let mut patches = [SlotPatch {
            model: ModelId::OFF,
            ..SlotPatch::default()
        }; SLOT_COUNT];
        patches[0].model = ModelId::SNARE_14_A;
        patches[1].model = ModelId::HIHAT_CLOSED;
        patches
    }

    fn kit(patches: &[SlotPatch; SLOT_COUNT]) -> KitCapture {
        capture_kit(patches, 48_000.0, ModelLibrary::new(48_000.0)).expect("a kit")
    }

    const SNARE: &str = "01-big-red-snare-14-a.wav";

    #[test]
    fn a_pack_holds_one_file_per_sounding_slot_and_a_manifest() {
        let root = scratch("files");
        let patches = patches();
        let written = write(&root, "Test Kit", &kit(&patches), &patches).expect("a pack");
        assert_eq!(written.files, 2, "two loaded slots, two files");
        let mut names: Vec<String> = std::fs::read_dir(&written.directory)
            .expect("the pack")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        assert_eq!(
            names,
            vec![
                SNARE.to_owned(),
                "02-big-red-hi-hat-closed.wav".to_owned(),
                "kit.txt".to_owned(),
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The pack stops before Level, Pan, Mute and Solo, so moving them leaves the files identical;
    /// Tune and Decay, which it takes, change them.
    #[test]
    fn the_mix_cannot_change_an_exported_byte_and_tune_and_decay_do() {
        let root = scratch("mix");
        let plain = patches();
        let kit = kit(&plain);
        let file = |name: &str, patches: &[SlotPatch; SLOT_COUNT]| {
            let written = write(&root, name, &kit, patches).expect("a pack");
            std::fs::read(written.directory.join(SNARE)).expect("a file")
        };
        let reference = file("plain", &plain);
        let mut mixed = plain;
        mixed[0].level = 0.1;
        mixed[0].pan = -1.0;
        assert_eq!(file("mixed", &mixed), reference);
        let mut lower = plain;
        lower[0].controls[TUNE] = -0.5;
        assert!(
            file("lower", &lower).len() > reference.len(),
            "tuned down is longer"
        );
        let mut shorter = plain;
        shorter[0].controls[DECAY] = -0.5;
        assert!(
            file("shorter", &shorter).len() < reference.len(),
            "a shorter Decay is shorter"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_cancelled_one_shot_stops() {
        let patches = patches();
        let kit = kit(&patches);
        assert!(matches!(
            one_shot_until(&kit, 0, &patches[0], &|| true),
            Err(PackError::Cancelled)
        ));
        assert!(!one_shot(&kit, 0, &patches[0]).is_empty());
    }

    #[test]
    fn the_manifest_names_every_file_and_says_what_a_pack_is() {
        let patches = patches();
        let mut names: [Option<String>; SLOT_COUNT] = std::array::from_fn(|_| None);
        names[0] = Some(SNARE.to_owned());
        let text = manifest("Test Kit", &kit(&patches), &patches, &names);
        assert!(text.contains(SNARE));
        assert!(text.contains("note 36"), "the kit note map is in it");
        assert!(text.contains("48000 Hz"));
        assert!(text.contains("recordings of the instrument, not the instrument"));
    }
}
