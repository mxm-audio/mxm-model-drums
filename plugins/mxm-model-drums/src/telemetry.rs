//! Lock-free DSP-to-editor activity and developer requests: `mxm-drum-machine`'s, without its capture
//! channel. Written once per block with atomics; nothing locks or allocates on the audio thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

use mxm_model_drums_dsp::SLOT_COUNT;

const NO_REQUEST: u8 = u8::MAX;

#[derive(Debug)]
pub struct Telemetry {
    peak: AtomicU32,
    clipped: AtomicBool,
    slot_peaks: [AtomicU32; SLOT_COUNT],
    dev_view: AtomicU8,
    dev_browser: AtomicU8,
    dev_theme: AtomicU8,
    /// The host tempo in force, for the synced rates' readings (`plans/plan-tempo-sync-controls.md`).
    pub tempo: mxm_tempo::TempoCell,
}

impl Default for Telemetry {
    fn default() -> Self {
        Self {
            peak: AtomicU32::new(0),
            clipped: AtomicBool::new(false),
            slot_peaks: std::array::from_fn(|_| AtomicU32::new(0)),
            dev_view: AtomicU8::new(NO_REQUEST),
            dev_browser: AtomicU8::new(NO_REQUEST),
            dev_theme: AtomicU8::new(NO_REQUEST),
            tempo: mxm_tempo::TempoCell::new(),
        }
    }
}

impl Telemetry {
    #[must_use]
    pub fn shared() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn publish_peak(&self, peak: f32) {
        max_combine(&self.peak, peak);
        if peak.is_finite() && peak >= 1.0 {
            self.clipped.store(true, Ordering::Relaxed);
        }
    }

    pub fn publish_slot_peaks(&self, peaks: [f32; SLOT_COUNT]) {
        for (target, peak) in self.slot_peaks.iter().zip(peaks) {
            max_combine(target, peak);
        }
    }

    #[must_use]
    pub fn take_peak(&self) -> f32 {
        f32::from_bits(self.peak.swap(0, Ordering::Relaxed))
    }

    #[must_use]
    pub fn take_slot_peaks(&self) -> [f32; SLOT_COUNT] {
        std::array::from_fn(|index| {
            f32::from_bits(self.slot_peaks[index].swap(0, Ordering::Relaxed))
        })
    }

    #[must_use]
    pub fn clipped(&self) -> bool {
        self.clipped.load(Ordering::Relaxed)
    }

    pub fn clear_clip(&self) {
        self.clipped.store(false, Ordering::Relaxed);
    }

    pub fn request_view(&self, value: u8) {
        self.dev_view.store(value, Ordering::Relaxed);
    }

    pub fn request_browser(&self, open: bool) {
        self.dev_browser.store(u8::from(open), Ordering::Relaxed);
    }

    pub fn request_theme(&self, value: u8) {
        self.dev_theme.store(value, Ordering::Relaxed);
    }

    #[must_use]
    pub fn take_view_request(&self) -> Option<usize> {
        take_request(&self.dev_view).map(usize::from)
    }

    #[must_use]
    pub fn take_browser_request(&self) -> Option<bool> {
        take_request(&self.dev_browser).map(|value| value != 0)
    }

    #[must_use]
    pub fn take_theme_request(&self) -> Option<u8> {
        take_request(&self.dev_theme)
    }
}

fn max_combine(target: &AtomicU32, value: f32) {
    if !value.is_finite() || value <= 0.0 {
        return;
    }
    let mut current = target.load(Ordering::Relaxed);
    loop {
        if f32::from_bits(current) >= value {
            return;
        }
        match target.compare_exchange_weak(
            current,
            value.to_bits(),
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => return,
            Err(seen) => current = seen,
        }
    }
}

fn take_request(source: &AtomicU8) -> Option<u8> {
    let value = source.swap(NO_REQUEST, Ordering::Relaxed);
    (value != NO_REQUEST).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_max_combine_and_clip_latches() {
        let telemetry = Telemetry::default();
        telemetry.publish_peak(0.2);
        telemetry.publish_peak(1.2);
        telemetry.publish_peak(0.4);
        assert_eq!(telemetry.take_peak(), 1.2);
        assert_eq!(telemetry.take_peak(), 0.0);
        assert!(telemetry.clipped());
        telemetry.clear_clip();
        assert!(!telemetry.clipped());
    }

    #[test]
    fn every_slot_has_independent_drop_tolerant_activity() {
        let telemetry = Telemetry::default();
        let mut first = [0.0; SLOT_COUNT];
        first[0] = 0.4;
        first[15] = 0.7;
        telemetry.publish_slot_peaks(first);
        let seen = telemetry.take_slot_peaks();
        assert_eq!(seen[0], 0.4);
        assert_eq!(seen[15], 0.7);
        assert_eq!(telemetry.take_slot_peaks(), [0.0; SLOT_COUNT]);
    }
}
