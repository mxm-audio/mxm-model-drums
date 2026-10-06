//! A stick, beater or mallet as a mass on a lossy contact spring: the Hunt–Crossley law.
//!
//! `f = k·x^α·(1 + μ·ẋ)` for compression `x > 0`, zero otherwise
//! (`research:physical-modelling/physical-modelling-synthesis.md` §5.2). The striker is a free mass
//! after it leaves the hand: the contact decelerates it, and it leaves when it stops compressing the
//! head. Contact time falls as the strike gets faster and the tip gets stiffer, which is what makes a
//! harder hit brighter rather than only louder.
//!
//! The loop between force and head is closed with a one-sample delay in the head's position (§5.3,
//! Chaigne & Askenfelt's second answer). That is accurate while the contact spans many samples; the
//! spike's tests hold every reference striker to at least five samples of contact at full speed,
//! above the four-sample floor §5.3 cites.
//!
//! **Or solved in the sample (derived; `DrumSpec::implicit_contact`).** A head that yields within the
//! sample — the dense head's patch under the tip moves at `f/R` — closes a loop the delay cannot hold:
//! the force reads the head's velocity from before its own push, and on a felt beater against a kick
//! head the force chattered at a fixed number of samples per swing (43, 85 and 161 turns in one
//! contact at 44.1, 96 and 192 kHz), which the dense residual sounded as a washy top. The implicit
//! step solves `f = k·x(f)^α·(1 + μ·ẋ(f))` by Newton's method with the tip's and the head's motion at
//! the end of the sample as linear functions of `f`, so the force and what it moves agree.

/// The striker as a physical object. Every value is a chosen reference, not a measured implement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrikerSpec {
    /// Effective moving mass at the tip, kg.
    pub mass_kg: f64,
    /// Contact stiffness `k`, N/m^α.
    pub stiffness: f64,
    /// Contact exponent `α`: 1.5 for a hard sphere, larger for felt.
    pub exponent: f64,
    /// Hunt–Crossley loss `μ`, s/m.
    pub loss: f64,
}

/// Longest a strike may stay unresolved before it is released anyway: a guard, not a law.
const MAX_STRIKE_SECONDS: f64 = 0.25;
/// How long the tip flies free after leaving the head before the strike is over. A tip that bounces
/// off a light patch of head is met again by the head a few milliseconds later — Wagner measured
/// re-contacts at 3.75 and 5.6 ms (`research:physical-modelling/drum-membranes.md` §6.2) — so the
/// strike stays live through that window. Chosen above the measured re-contacts.
const FLIGHT_SECONDS: f64 = 0.015;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Striker {
    spec: StrikerSpec,
    /// Tip position, metres, positive into the head.
    position: f64,
    /// Tip velocity, m/s, positive into the head.
    velocity: f64,
    active: bool,
    /// Samples since launch at the first and the latest sample of contact.
    first_touch: Option<u32>,
    last_touch: u32,
    /// Consecutive samples without contact since the latest one.
    flying: u32,
    elapsed_samples: u32,
    /// Span of the last completed strike's contact, first touch to last, re-contacts included.
    pub(crate) last_contact_samples: u32,
    /// Largest force in the current or last strike, N.
    pub(crate) peak_force: f64,
}

impl Striker {
    pub(crate) fn new(spec: StrikerSpec) -> Self {
        Self {
            spec,
            position: 0.0,
            velocity: 0.0,
            active: false,
            first_touch: None,
            last_touch: 0,
            flying: 0,
            elapsed_samples: 0,
            last_contact_samples: 0,
            peak_force: 0.0,
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active
    }

    /// Launch the tip at `speed` from just above the head's current position at the strike point,
    /// so contact begins on the next sample whatever the head is doing.
    pub(crate) fn launch(&mut self, head_position: f64, speed: f64, dt: f64) {
        self.position = head_position - 0.5 * speed * dt;
        self.velocity = speed;
        self.active = true;
        self.first_touch = None;
        self.last_touch = 0;
        self.flying = 0;
        self.elapsed_samples = 0;
        self.peak_force = 0.0;
    }

    /// The contact force for this sample, given the head's position and velocity at the strike
    /// point, and the tip advanced under its reaction.
    pub(crate) fn step(&mut self, head_position: f64, head_velocity: f64, dt: f64) -> f64 {
        let compression = self.position - head_position;
        let force = if compression > 0.0 {
            let rate = self.velocity - head_velocity;
            (self.spec.stiffness
                * compression.powf(self.spec.exponent)
                * (1.0 + self.spec.loss * rate))
                .max(0.0)
        } else {
            0.0
        };
        self.advance(force, dt)
    }

    /// The contact force for this sample solved with its own effect: at the end of the sample the
    /// head's contact point stands at `head_position + give_position·f` and moves at
    /// `head_velocity + give_velocity·f`, and the tip, slowed by `f`, at its own new place.
    pub(crate) fn step_implicit(
        &mut self,
        head_position: f64,
        head_velocity: f64,
        give_position: f64,
        give_velocity: f64,
        dt: f64,
    ) -> f64 {
        let StrikerSpec {
            mass_kg,
            stiffness,
            exponent,
            loss,
        } = self.spec;
        // Compression and its rate at the end of the sample, for a trial force `f`.
        let state = |f: f64| {
            let tip_velocity = self.velocity - f / mass_kg * dt;
            let tip_position = self.position + tip_velocity * dt;
            (
                tip_position - (head_position + give_position * f),
                tip_velocity - (head_velocity + give_velocity * f),
            )
        };
        let law = |f: f64| {
            let (x, rate) = state(f);
            if x > 0.0 {
                (stiffness * x.powf(exponent) * (1.0 + loss * rate)).max(0.0)
            } else {
                0.0
            }
        };
        let mut force = law(0.0);
        if force > 0.0 {
            // g(f) = f − law(f) falls through zero once: law(f) only shrinks as f grows.
            for _ in 0..8 {
                let (x, rate) = state(force);
                if x <= 0.0 {
                    force *= 0.5;
                    continue;
                }
                let spring = stiffness * x.powf(exponent);
                let g = force - (spring * (1.0 + loss * rate)).max(0.0);
                let dx = -(dt * dt / mass_kg + give_position);
                let drate = -(dt / mass_kg + give_velocity);
                let slope = 1.0
                    - (exponent * spring / x * dx * (1.0 + loss * rate) + spring * loss * drate);
                let next = (force - g / slope).max(0.0);
                if (next - force).abs() <= 1e-9 * force.max(1.0) {
                    force = next;
                    break;
                }
                force = next;
            }
        }
        self.advance(force, dt)
    }

    /// The tip advanced under `force`, and the contact's bookkeeping.
    fn advance(&mut self, force: f64, dt: f64) -> f64 {
        if force > 0.0 {
            self.first_touch.get_or_insert(self.elapsed_samples);
            self.last_touch = self.elapsed_samples;
            self.flying = 0;
            self.peak_force = self.peak_force.max(force);
        } else if self.first_touch.is_some() {
            self.flying += 1;
        }
        self.velocity -= force / self.spec.mass_kg * dt;
        self.position += self.velocity * dt;
        self.elapsed_samples += 1;

        let flown = f64::from(self.flying) * dt > FLIGHT_SECONDS;
        let expired = f64::from(self.elapsed_samples) * dt > MAX_STRIKE_SECONDS;
        if flown || expired {
            self.last_contact_samples = self
                .first_touch
                .map_or(0, |first| self.last_touch - first + 1);
            self.active = false;
        }
        force
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::new(self.spec);
    }
}
