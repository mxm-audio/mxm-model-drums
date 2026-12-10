//! The spike's two reference instruments: a 22-inch kick and a 14-inch snare body.
//!
//! Each value is marked **measured-from** (set from a measurement in
//! `research:physical-modelling/drum-membranes.md`, cited), **calibrated** (fitted so a measured
//! quantity comes out right; the quantity is named) or **chosen** (ordinary construction; no
//! measurement exists). Head film is polyester (PET): about 1,390 kg/m³, Young's modulus about
//! 4.5 GPa, Poisson's ratio about 0.38 — handbook values for the material, not a head maker's.

use crate::drum::DrumSpec;
use crate::head::HeadSetup;
use crate::membrane::HeadSpec;
use crate::striker::StrikerSpec;
use crate::wires::{WireGroupSpec, WireSetSpec};

const PET_DENSITY: f64 = 1_390.0;
const PET_MODULUS: f64 = 4.5e9;
const PET_POISSON: f64 = 0.38;
const INCH: f64 = 0.0254;
/// §2.4: Berger's averaged tension over-predicts a real drum's glide about three times.
const BERGER_TO_DRUM: f64 = 0.3;

const fn film(diameter_in: f64, thickness_mil: f64) -> HeadSpec {
    let thickness = thickness_mil * 25.4e-6;
    HeadSpec {
        radius_m: diameter_in * INCH / 2.0,
        surface_density: PET_DENSITY * thickness,
        youngs_modulus: PET_MODULUS,
        thickness_m: thickness,
        poisson: PET_POISSON,
    }
}

/// A 22 × 18-inch kick: single-ply 10-mil batter and a ported resonant head of the same film, a
/// pillow touching both, a felt beater near the centre, a cardioid inside the shell.
///
/// **No kick drum was measured in any document the research obtained** (§8), so its tuning, loss,
/// muffle, port and beater are chosen; the glide calibration is §2.4's general one. Coarse targets
/// come from the research-only recordings instead (the plan's §4.4).
pub fn kick_22() -> DrumSpec {
    let loss = |fundamental_hz| HeadSetup {
        head: film(22.0, 10.0),
        fundamental_hz,
        loss_t60_low_s: 0.6,
        loss_t60_high_s: 0.08,
        // A pillow: chosen.
        muffle_t60_s: 0.35,
        muffle_spread: 1.0,
        muffle_mass: 0.0,
    };
    DrumSpec {
        batter: loss(48.0),
        resonant: Some(loss(52.0)),
        wires: None,
        shell_depth_m: 18.0 * INCH,
        air_spring_scale: 1.0,
        air_loss_s: 0.0,
        shell_fill: 0.0,
        // A 4–5 inch port: chosen, unverified (§4.2).
        port_relief: 0.6,
        port_radius_m: 0.0,
        port_damping: 0.0,
        port_heard_m: 0.0,
        // Derived (`cavity.rs`); the port relieves only the uniform compression.
        cavity_scale: 1.0,
        // Fitted with the snare's result: two heads' in-phase motion radiates less than two lone heads.
        radiation_scale: 0.3,
        mutual_radiation: 0.0,
        resonant_mix: 0.3,
        mode_ratio_limit: 8.0,
        glide_calibration: BERGER_TO_DRUM,
        cascade_rate: 0.0,
        cascade_top_hz: 0.0,
        striker: StrikerSpec {
            // Felt beater on a pedal: effective mass at the felt, a soft power-law contact. No
            // measured beater constants exist (§6.3).
            mass_kg: 0.07,
            stiffness: 4.0e8,
            exponent: 2.5,
            // Felt is lossy but a beater still rebounds: chosen so its restitution stays well above
            // zero at full speed (Hunt–Crossley's restitution falls roughly as 1 − (2/3)·μ·v).
            loss: 0.1,
        },
        max_strike_speed: 5.0,
        strike_radius: 0.08,
        // A 2.5-inch felt face.
        contact_radius: 0.11,
        // Inside the shell, a hand's width off the batter, near the centre; the resonant head is the
        // rest of the shell's depth away.
        mic_radius: 0.25,
        mic_angle: 0.7,
        resonant_mic_distance_m: 18.0 * INCH - 0.10,
        // Fitted by a scored grid against Big Rusty's damped 24-inch kick at three velocities (the
        // plan's revision table): a felt beater's long contact puts little above a few hundred hertz,
        // so the dense residual is quiet, and a hard strike's local strain brings the brightness a real
        // kick gains — about +8 to +9 dB above 480 Hz, soft to hard, against the real +7 to +14.
        pillow_resistance: 0.0,
        pillow_stiffness: 0.0,
        pillow_preload_m: 0.0,
        pillow_at: 0.0,
        pillow_patch: 0.0,
        implicit_contact: false,
        direct_share: 1.0,
        residual_gain: 0.005,
        residual_steep_input: false,
        residual_muffled: false,
        upward_transfer: 120.0,
        // Calibrated to the measured forte stick force and contact (§6.1).
        continuum_resistance: 20.0,
        continuum_recovery_s: 0.0002,
        mic_distance_m: 0.10,
        mic_gradient: 0.5,
        mic_low_cut_hz: 0.0,
        // Heard with the outside sign since P1a's first renders; revision 22's corpus fit places the
        // kick's listening points.
        batter_mix: 1.0,
        mic_inside: false,
        output_gain: 3.0,
    }
}

/// A 14 × 5-inch snare with its wires off: coated 10-mil batter, a resonant head of the same film
/// tuned above it, struck by a stick a third of the way out, heard from a top microphone near the rim.
/// The wires are D2's.
///
/// **Measured-from:** the batter's own (0,1), 188 Hz, and the resonant head's, 308 Hz, which lands
/// the pair's in-phase member on the measured 240 Hz (§4.1, §8, Wagner's high tension); the
/// internal-loss anchors, from Skrodzka's batter (§5.2: 310 ms at the (1,1), and a quadratic law
/// through 195 ms at 734 Hz that reaches about 50 ms at 2 kHz); the strike speed, from forte strokes
/// of 4–6 m/s (§6.1). **Calibrated:** the stick's effective mass and stiffness, to a forte contact of
/// about 4–5 ms and 100 N (§6.1).
pub fn snare_14_body() -> DrumSpec {
    let head = |fundamental_hz| HeadSetup {
        head: film(14.0, 10.0),
        fundamental_hz,
        // Fitted to the Virtuosity wires-off snare's per-octave decays (0.2–0.5 s, longest at
        // 0.8–3 kHz); Skrodzka's batter (§5.2), the first coarse anchor, was a damped head.
        loss_t60_low_s: 0.45,
        loss_t60_high_s: 0.6,
        muffle_t60_s: f64::INFINITY,
        muffle_spread: 1.0,
        muffle_mass: 0.0,
    };
    DrumSpec {
        batter: head(188.0),
        resonant: Some(head(308.0)),
        wires: None,
        shell_depth_m: 5.0 * INCH,
        air_spring_scale: 1.0,
        air_loss_s: 0.0,
        shell_fill: 0.0,
        port_relief: 0.0,
        port_radius_m: 0.0,
        port_damping: 0.0,
        port_heard_m: 0.0,
        // Derived (`cavity.rs`): the shell's air carries the batter's ring to the resonant head.
        cavity_scale: 1.0,
        // Fitted across the research corpus's snares (the plan's revision 18): the heads' in-phase
        // motion radiates less than two lone heads. At 0.3 the lower coupled mode (~230 Hz) died two
        // to three times faster than in almost any recorded snare, so the upper one took over the
        // heard pitch at 60-80 ms instead of the recorded median 0.2 s.
        radiation_scale: 0.1,
        mutual_radiation: 0.0,
        resonant_mix: 0.3,
        mode_ratio_limit: 9.0,
        // Fitted across the corpus with the radiation (revision 18): 6, the single-snare calibration
        // of revision 9, glided the upper coupled mode 25-100 cents where recorded snares stay
        // within about ±55. Still above §2.4's general 0.3.
        glide_calibration: 1.0,
        // Fitted to the wires-off snare's ring against velocity (the plan's revision table).
        cascade_rate: 1_000.0,
        cascade_top_hz: 800.0,
        striker: StrikerSpec {
            // A stick pivoting in the hand: the effective mass at the tip is a fraction of the stick.
            mass_kg: 0.02,
            stiffness: 8.0e6,
            exponent: 1.5,
            // A wooden tip on film rebounds almost elastically: chosen so restitution stays near 0.9
            // at forte. The first coarse value, 0.2 s/m, left almost nothing to rebound at 7 m/s, so
            // force grew slower than speed and a hard hit came out darker than a soft one.
            loss: 0.02,
        },
        max_strike_speed: 7.0,
        strike_radius: 0.33,
        contact_radius: 0.05,
        // Over the rim, angled in, about two inches off; the resonant head is behind the batter and
        // the shell, so it is heard only faintly (resonant_mix).
        mic_radius: 0.85,
        mic_angle: 0.4,
        resonant_mic_distance_m: 0.05 + 5.0 * INCH,
        // Calibrated with upward_transfer to the Virtuosity wires-off snare's first 20 ms: energy
        // above 2 kHz from about −25 dB (softest) to −22.5 dB (hardest), centroid 257 → 300 Hz.
        pillow_resistance: 0.0,
        pillow_stiffness: 0.0,
        pillow_preload_m: 0.0,
        pillow_at: 0.0,
        pillow_patch: 0.0,
        implicit_contact: false,
        direct_share: 1.0,
        residual_gain: 0.04,
        residual_steep_input: false,
        residual_muffled: false,
        upward_transfer: 7.0,
        // Calibrated to the measured forte stick force and contact (§6.1).
        continuum_resistance: 20.0,
        continuum_recovery_s: 0.0002,
        mic_distance_m: 0.05,
        mic_gradient: 0.5,
        mic_low_cut_hz: 0.0,
        batter_mix: 1.0,
        mic_inside: false,
        // The hardest strike's peak just under full scale; lowered from 2.6 with revision 18's
        // radiation, whose longer-ringing lower mode lifted the peak by about 1.2 dB.
        output_gain: 2.25,
    }
}

/// The same 14 × 5-inch snare with its wires on: four wire groups under the resonant head.
///
/// **Chosen, every value** (`research:physical-modelling/snare-wires.md` §6: no snare wire's
/// tension, mass, preload or contact has been measured). The groups are tuned apart (a first mode of
/// 52–75 Hz, a flight of 7–10 ms, inside the simulated first returns of §2.4) and touch the head off
/// its centre and off its diameter (§2.8); each stands for a handful of strands, about 0.7 g moving
/// at the contact. The calibration reference is the Virtuosity snare recorded with its wires on and
/// off (`research:sources/acoustic-percussion/recordings/README.md`).
pub fn snare_14() -> DrumSpec {
    let group = |radius, angle, frequency_hz| WireGroupSpec {
        radius,
        angle,
        frequency_hz,
        modal_mass_kg: 0.0007,
        t60_s: 0.3,
        // A fifth of a millimetre off the head: below that head motion the wires stop buzzing, the
        // threshold §3.3 derives; fitted with the buzz below.
        gap_m: 0.2e-3,
    };
    DrumSpec {
        wires: Some(WireSetSpec {
            groups: [
                group(0.15, 0.2, 52.0),
                group(0.35, -0.3, 60.0),
                group(0.55, 0.15, 68.0),
                group(0.25, 3.0, 75.0),
            ],
            contact_stiffness: 3.0e7,
            contact_exponent: 1.5,
            // Fitted: the wires drain the head, as a real snare's do (§2.6); 5 s/m goes unstable on a
            // hard strike under the one-sample-delay contact, so the fit stayed at or below 3.
            contact_loss: 2.0,
            // Fitted by a scored grid against the Virtuosity snare with its wires on (the plan's
            // revision table): the tone of the ring, per-octave decay, the late centroid and when the
            // buzz peaks.
            buzz_low_hz: 400.0,
            buzz_gain: 3.0,
            buzz_tilt_db_per_octave: -9.0,
            buzz_t60_s: 0.3,
            // Revision 21's impact drive: not yet set on the reference.
            impact_gain: 0.0,
            impact_saturation_mps: 0.0,
            randomised_after_returns: 3.0,
        }),
        // With the buzz carrying the upper octaves, the stick's crack fitted at a quarter of the
        // body's: the attack's centroid (4–27 ms) otherwise lies above every recorded snare's.
        pillow_resistance: 0.0,
        pillow_stiffness: 0.0,
        pillow_preload_m: 0.0,
        pillow_at: 0.0,
        pillow_patch: 0.0,
        implicit_contact: false,
        direct_share: 1.0,
        residual_gain: 0.01,
        residual_steep_input: false,
        residual_muffled: false,
        ..snare_14_body()
    }
}
