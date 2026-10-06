//! The head above its explicit modes, as band energies driven by the contact force.
//!
//! **Derived, and chosen where marked.** A membrane's mode count grows with the square of frequency
//! (the Bessel zeros of `membrane.rs` are roughly evenly spaced in each order, and the orders pile up),
//! so above a few multiples of the fundamental the modes are closer together than their own
//! bandwidths and the head responds as a continuum. Modelling each is out of reach and unnecessary;
//! what matters is how much energy the strike puts into each band and how fast that band loses it.
//!
//! Each band therefore holds one energy: the contact force, band-passed to that band, adds its
//! square; the band's loss law removes it at the rate the material law of
//! `research:physical-modelling/physical-modelling-synthesis.md` §6.3 gives at the band's centre; and
//! the band sounds as its share of one deterministic noise, band-passed again and scaled by the
//! energy's square root. A short, hard contact has a broad force spectrum and so fills the upper
//! bands; a soft felt does not. This is the stick's crack, made by the same force that moves the
//! modes. Van den Doel & Pai's attack click (§5.1) is the same idea without the band structure.
//!
//! **The input's skirts (derived; `steep`).** A two-pole band-pass passes what lies far below its band
//! at only 6 dB an octave down: a felt beater's 17 ms push, whose energy is below about 60 Hz, reached
//! a 5 kHz band only 38 dB down, where the push's own content there is some 40–60 dB lower still, so
//! every band filled for as long as the beater pressed and a kick's top rang through the contact
//! (mxm-drum-machine's `docs/drum-model-fitting.md` §7, *A filter bank's skirts set its top*).
//! Steep input runs the force through the band-pass twice, 12 dB an octave, so a band takes the
//! force's content there.

/// Energy below which a band is silent and parks, in the band's own (force² · s) units.
const PARK_ENERGY: f64 = 1e-24;

/// A constant-peak-gain band-pass biquad (Bristow-Johnson's *Audio EQ Cookbook*), transposed direct
/// form II, `f64` state.
#[derive(Debug, Clone, Copy)]
struct BandPass {
    b0: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    s1: f64,
    s2: f64,
}

impl BandPass {
    fn new(centre_hz: f64, q: f64, sample_rate: f64) -> Self {
        let w0 = std::f64::consts::TAU * centre_hz / sample_rate;
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b2: -alpha / a0,
            a1: -2.0 * w0.cos() / a0,
            a2: (1.0 - alpha) / a0,
            s1: 0.0,
            s2: 0.0,
        }
    }

    fn tick(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.s1;
        self.s1 = -self.a1 * y + self.s2;
        self.s2 = self.b2 * x - self.a2 * y;
        y
    }

    fn clear(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct Band {
    input: BandPass,
    /// The input's second stage, used when the input is steep.
    input_steep: BandPass,
    colour: BandPass,
    energy: f64,
    decay: f64,
    /// The band's share of the output: the tilt, relative to the lowest band.
    level: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct Residual {
    bands: Vec<Band>,
    steep: bool,
    noise: u64,
    gain: f64,
    dt: f64,
    quiet: bool,
}

impl Residual {
    /// Half-octave bands from `start_hz` to `top_hz`, each losing energy at `t60(centre)` and
    /// sounding `tilt_db_per_octave` louder per octave above the lowest band (negative falls).
    pub(crate) fn new(
        start_hz: f64,
        top_hz: f64,
        sample_rate: f64,
        gain: f64,
        tilt_db_per_octave: f64,
        steep: bool,
        t60: impl Fn(f64) -> f64,
    ) -> Self {
        // Chosen: half-octave bands, Q √2, so neighbouring bands cross near −3 dB.
        const BAND_Q: f64 = std::f64::consts::SQRT_2;
        let mut bands = Vec::new();
        let mut centre = start_hz * 2f64.powf(0.25);
        while centre < top_hz {
            let t60 = t60(centre).max(1e-3);
            let octaves = (centre / start_hz).log2();
            bands.push(Band {
                input: BandPass::new(centre, BAND_Q, sample_rate),
                input_steep: BandPass::new(centre, BAND_Q, sample_rate),
                colour: BandPass::new(centre, BAND_Q, sample_rate),
                level: 10f64.powf(tilt_db_per_octave * octaves / 20.0),
                energy: 0.0,
                // Energy falls 60 dB (a factor 10⁻⁶) in T60.
                decay: 10f64.powf(-6.0 / (t60 * sample_rate)),
            });
            centre *= std::f64::consts::SQRT_2;
        }
        Self {
            bands,
            steep,
            noise: 0x9E37_79B9_7F4A_7C15,
            gain,
            dt: 1.0 / sample_rate,
            quiet: true,
        }
    }

    /// xorshift64*, uniform in [−1, 1): deterministic, so a render is reproducible.
    fn white(&mut self) -> f64 {
        self.noise ^= self.noise >> 12;
        self.noise ^= self.noise << 25;
        self.noise ^= self.noise >> 27;
        let bits = self.noise.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        bits as f64 / (1u64 << 52) as f64 - 1.0
    }

    pub(crate) fn tick(&mut self, force: f64) -> f64 {
        if self.quiet && force == 0.0 {
            return 0.0;
        }
        let white = self.white();
        let mut out = 0.0;
        let mut loudest = 0.0f64;
        for band in &mut self.bands {
            let x = if self.steep {
                band.input_steep.tick(band.input.tick(force))
            } else {
                band.input.tick(force)
            };
            band.energy = band.energy * band.decay + x * x * self.dt;
            loudest = loudest.max(band.energy);
            out += band.colour.tick(white) * band.energy.sqrt() * band.level;
        }
        if force == 0.0 && loudest < PARK_ENERGY {
            self.clear();
        } else {
            self.quiet = false;
        }
        out * self.gain
    }

    pub(crate) fn is_quiet(&self) -> bool {
        self.quiet
    }

    pub(crate) fn clear(&mut self) {
        for band in &mut self.bands {
            band.input.clear();
            band.input_steep.clear();
            band.colour.clear();
            band.energy = 0.0;
        }
        self.quiet = true;
    }

    pub(crate) fn band_count(&self) -> usize {
        self.bands.len()
    }
}

#[cfg(test)]
mod tests {
    use super::Residual;

    /// A felt beater's slow push, a 17 ms half sine, reaches the residual's top band only through the
    /// input filter's skirt. The steep input takes the push's own content there, which is far less
    /// (*The input's skirts*): 29 dB less at 48 kHz. Not more, because the half sine's corners at its
    /// start and end carry content falling only 12 dB an octave, which the band rightly keeps.
    #[test]
    fn a_slow_push_hardly_reaches_the_top_band_through_the_steep_input() {
        let rate = 48_000.0;
        let top_energy = |steep: bool| {
            let mut residual = Residual::new(440.0, 18_000.0, rate, 1.0, 0.0, steep, |_| 10.0);
            let n = (0.017 * rate) as usize;
            for i in 0..n {
                let phase = std::f64::consts::PI * i as f64 / n as f64;
                residual.tick(100.0 * phase.sin());
            }
            residual.bands.last().expect("a band").energy
        };
        let (shallow, steep) = (top_energy(false), top_energy(true));
        assert!(
            steep < 1e-2 * shallow,
            "top band's energy: 6 dB skirts {shallow:.3e}, 12 dB skirts {steep:.3e}"
        );
    }
}
