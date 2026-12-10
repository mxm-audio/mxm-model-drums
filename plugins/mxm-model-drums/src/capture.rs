//! Resample's capture: the one part of it mxm-kit's `mxm-drum-shell` cannot know, what model drums'
//! engine renders and how. The capture thread, the bank, the kit each engage heard, the state
//! machine and the pack's writer are the shell's (`mxm_drum_shell::capture`, the drum machine's
//! design).
//!
//! **A capture renders with a clone of the builder's library**, whose tables are shared, so a model
//! a slot already plays costs nothing; one still missing is built in the clone, in batches of the
//! machine's cores, the start stopping between them for teardown
//! (`KitCaptureInProgress::begin_until`).

use std::path::Path;
use std::sync::Arc;

use mxm_drum_shell::capture::Capturer;
use mxm_drum_shell::pack::Written;
use mxm_model_drums_dsp::SLOT_COUNT;
use mxm_model_drums_dsp::capture::{DECAY, KitCapture, KitCaptureInProgress, TUNE, capture_patch};
use mxm_model_drums_dsp::engine::{Engine, ModelLibrary, SlotPatch};

use crate::params::MxmModelDrumsParams;

/// The models a capture renders with: a clone of the builder's library. The builder holds its lock
/// while it builds a model, so the wait for it stops when its argument says to, `None` then.
pub type Library = Arc<dyn Fn(&dyn Fn() -> bool) -> Option<ModelLibrary> + Send + Sync>;

/// Model drums' capture: its parameters, read unsmoothed, and the builder's library.
pub struct Capture {
    pub params: Arc<MxmModelDrumsParams>,
    pub library: Library,
}

impl Capturer for Capture {
    const THREAD_NAME: &'static str = "mxm-model-drums capture";
    type Patches = [SlotPatch; SLOT_COUNT];
    type Kit = KitCapture;
    type Progress = KitCaptureInProgress;
    type Engine = Engine;

    fn read(&self) -> (Self::Patches, String) {
        (
            crate::capture_patches(&self.params),
            crate::kit_name(&self.params),
        )
    }

    fn same_capture(was: &Self::Patches, now: &Self::Patches) -> bool {
        was.iter()
            .zip(now)
            .all(|(was, now)| capture_patch(*was) == capture_patch(*now))
    }

    fn begin(
        &self,
        patches: &Self::Patches,
        sample_rate: f32,
        abandon: &dyn Fn() -> bool,
    ) -> Option<Self::Progress> {
        let library = (self.library)(abandon)?;
        // A model the builder has not built yet is built here, so the start stops for teardown too.
        KitCaptureInProgress::begin_until(patches, sample_rate, library, abandon).ok()
    }

    fn render(progress: &mut Self::Progress, frames: usize) -> Option<bool> {
        progress.render(frames).ok()
    }

    fn finish(progress: Self::Progress, engagement: u32) -> Self::Kit {
        progress.finish().answering(engagement)
    }

    /// Tune and Decay as set now, as they are live.
    fn live(heard: &Self::Patches, now: &Self::Patches) -> Self::Patches {
        let mut played = *heard;
        for (patch, now) in played.iter_mut().zip(now) {
            patch.controls[TUNE] = now.controls[TUNE];
            patch.controls[DECAY] = now.controls[DECAY];
        }
        played
    }

    fn write_pack(
        &self,
        root: &Path,
        name: &str,
        captured: &Self::Patches,
        played: &Self::Patches,
        sample_rate: f32,
        stop: &dyn Fn() -> bool,
    ) -> Result<Written, String> {
        let Some(library) = (self.library)(stop) else {
            return Err(mxm_drum_shell::capture::cancelled());
        };
        mxm_model_drums_dsp::capture::capture_kit_until(captured, sample_rate, library, stop)
            .map_err(|error| format!("{error:?}"))
            .and_then(|kit| {
                crate::pack::write_until(root, name, &kit, played, stop)
                    .map_err(|error| error.to_string())
            })
    }

    fn install(engine: &mut Self::Engine, kit: Option<Box<Self::Kit>>) -> Option<Box<Self::Kit>> {
        engine.set_captures(kit)
    }

    fn is_frozen(engine: &Self::Engine) -> bool {
        engine.is_frozen()
    }

    fn kit_engagement(kit: &Self::Kit) -> u32 {
        kit.request()
    }

    fn kit_rate(kit: &Self::Kit) -> f32 {
        kit.sample_rate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mxm_drum_shell::bank::CaptureBank;
    use mxm_drum_shell::capture::{CaptureWorker, Gate, Heard, Inputs};
    use mxm_drum_shell::signals::Export;
    use mxm_model_drums_dsp::engine::ModelId;
    use nice_plug::params::InternalParamMut;

    /// One snare and fifteen slots Off, the snare already built in the library the captures clone,
    /// as the builder's has the models the slots play: a debug build renders it quickly, and a
    /// capture's first chunk is not a model's build.
    fn capture() -> Capture {
        static LIBRARY: std::sync::OnceLock<ModelLibrary> = std::sync::OnceLock::new();
        let library = LIBRARY
            .get_or_init(|| {
                let mut library = ModelLibrary::new(48_000.0);
                drop(library.voices(ModelId::SNARE_14_A));
                library
            })
            .clone();
        let params = MxmModelDrumsParams::default();
        for (slot, params) in params.slots.iter().enumerate() {
            let model = if slot == 0 {
                ModelId::SNARE_14_A
            } else {
                ModelId::OFF
            };
            // SAFETY: exclusive test ownership; no process or GUI thread exists.
            unsafe { params.model._internal_set_plain_value(i32::from(model.0)) };
        }
        Capture {
            params: Arc::new(params),
            library: Arc::new(move |_: &dyn Fn() -> bool| Some(library.clone())),
        }
    }

    /// The one pack under `root`: its name, and every file in it by name.
    fn pack_files(root: &Path) -> (std::ffi::OsString, Vec<(std::ffi::OsString, Vec<u8>)>) {
        let pack = std::fs::read_dir(root)
            .expect("the root")
            .map(|entry| entry.expect("an entry").path())
            .find(|path| path.is_dir())
            .expect("a pack");
        let mut files: Vec<_> = std::fs::read_dir(&pack)
            .expect("the pack")
            .map(|entry| {
                let path = entry.expect("an entry").path();
                (
                    path.file_name().expect("a name").to_owned(),
                    std::fs::read(&path).expect("a file"),
                )
            })
            .collect();
        files.sort();
        (pack.file_name().expect("a name").to_owned(), files)
    }

    /// Says `name` is the kit loaded, as a kit load does.
    fn load_kit_named(params: &MxmModelDrumsParams, name: &str) {
        params
            .preset
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .loaded = Some(mxm_preset::LoadedPreset {
            name: name.to_owned(),
            origin: mxm_preset::Origin::Factory,
        });
    }

    /// **Export writes the kit heard, under its name**, through the shell's thread as the editor
    /// asks for it: frozen, a kit loaded since and an edit of a control the capture bakes in are not
    /// what plays, so the pack is the patches the playing kit was captured from, named for it.
    #[test]
    fn an_export_while_frozen_writes_the_kit_heard_not_an_edit_since() {
        let capture = capture();
        let params = Arc::clone(&capture.params);
        let library = Arc::clone(&capture.library);
        load_kit_named(&params, "Kit A");
        let (heard, name) = capture.read();
        let telemetry = crate::telemetry::Telemetry::shared();
        let gate = Gate::default();
        gate.remember(
            5,
            Heard {
                patches: heard,
                name,
            },
        );
        telemetry.signals.set_frozen(Some(5));
        // Kit B loaded while frozen, and an edit: slot 1's Tone, which the capture bakes in.
        load_kit_named(&params, "Kit B");
        // SAFETY: exclusive test ownership; no process or GUI thread exists.
        unsafe { params.slots[0].controls.all()[2]._internal_set_plain_value(0.9) };

        let frozen = crate::pack::tests::scratch("heard");
        let worker = CaptureWorker::spawn(
            &gate,
            Inputs {
                capturer: Arc::new(capture),
                bank: Arc::new(CaptureBank::new()),
                telemetry: Arc::clone(&telemetry),
            },
        );
        gate.request_export(48_000.0, frozen.clone());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let outcome = loop {
            if let Some(outcome) = telemetry.signals.take_export() {
                break outcome;
            }
            assert!(std::time::Instant::now() < deadline, "no export");
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        drop(worker);
        assert!(matches!(outcome, Export::Written { .. }), "{outcome:?}");

        let reference = crate::pack::tests::scratch("heard-reference");
        let kit = mxm_model_drums_dsp::capture::capture_kit(
            &heard,
            48_000.0,
            library(&|| false).expect("a library"),
        )
        .expect("a kit");
        crate::pack::write(&reference, "Kit A", &kit, &heard).expect("a pack");
        assert_eq!(
            pack_files(&frozen),
            pack_files(&reference),
            "the pack is the kit heard, under its name"
        );
        for root in [frozen, reference] {
            let _ = std::fs::remove_dir_all(root);
        }
    }

    /// **A teardown waits at most for the model being built** (the whole review, round 3): a model
    /// missing from the library is built inside a capture's start, a build the worker cannot
    /// interrupt, so the wait is measured against that build, timed here first.
    #[test]
    #[ignore = "a timing: run it alone, on purpose, as other tests' load slows the build it times"]
    fn dropping_the_worker_mid_build_waits_for_that_build_alone() {
        let started = std::time::Instant::now();
        ModelLibrary::new(48_000.0).build(&[ModelId::SNARE_14_A]);
        let one_build = started.elapsed();

        // The snare alone, its library empty: the capture's start builds it, right after the
        // library is handed over, which says so.
        let handed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut capture = capture();
        capture.library = {
            let handed = Arc::clone(&handed);
            Arc::new(move |_: &dyn Fn() -> bool| {
                handed.store(true, std::sync::atomic::Ordering::Release);
                Some(ModelLibrary::new(48_000.0))
            })
        };
        let telemetry = crate::telemetry::Telemetry::shared();
        let gate = Gate::default();
        let worker = CaptureWorker::spawn(
            &gate,
            Inputs {
                capturer: Arc::new(capture),
                bank: Arc::new(CaptureBank::new()),
                telemetry: Arc::clone(&telemetry),
            },
        );
        telemetry.signals.request_capture(48_000.0, 1);
        gate.nudge();
        while !handed.load(std::sync::atomic::Ordering::Acquire) {
            std::thread::yield_now();
        }
        // Inside the build now: a moment past its start.
        std::thread::sleep(std::time::Duration::from_millis(50));

        let dropping = std::time::Instant::now();
        drop(worker);
        let waited = dropping.elapsed();
        assert!(
            waited <= one_build * 3 / 2,
            "teardown waited {waited:?}, a build takes {one_build:?}"
        );
    }

    /// The controls that stay live while frozen are Tune and Decay; a capture is the same kit when
    /// only the mix moved.
    #[test]
    fn tune_and_decay_stay_live_and_the_mix_is_not_a_new_capture() {
        let (heard, _) = capture().read();
        let mut now = heard;
        now[0].controls[TUNE] = -0.5;
        now[0].controls[DECAY] = 0.25;
        now[0].controls[2] = 0.9;
        let played = Capture::live(&heard, &now);
        assert_eq!(played[0].controls[TUNE], -0.5);
        assert_eq!(played[0].controls[DECAY], 0.25);
        assert_eq!(
            played[0].controls[2], heard[0].controls[2],
            "Tone is the capture's"
        );
        let mut mixed = heard;
        mixed[0].level = 0.1;
        mixed[0].pan = -1.0;
        assert!(Capture::same_capture(&heard, &mixed));
        let mut toned = heard;
        toned[0].controls[2] = 0.5;
        assert!(!Capture::same_capture(&heard, &toned));
    }
}
