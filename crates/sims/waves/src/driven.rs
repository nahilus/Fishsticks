//! A mass on a spring with drag, pushed by a force that swings:
//! m d²x/dt² = F₀ sin ωt − b dx/dt − kx (Eq. 15.34).

use crate::Tally;
use fs_core::math::{TAU, exp, expm1, sin};

#[derive(Clone, Debug, PartialEq)]
pub struct Driven {
    pub mass: f64,
    /// Stiffness of the spring, N/m.
    pub k: f64,
    /// Drag relative to the air, which is at rest relative to the support, N·s/m.
    pub b: f64,
    /// Largest push, N.
    pub push: f64,
    /// Swings of the push in a second.
    pub frequency: f64,
    /// How far the swing of the push was turned at t = 0, in radians.
    phase: f64,
    /// Position relative to the support, from where the spring is at rest.
    x: f64,
    /// Momentum relative to the support.
    p: f64,
    h: f64,
    step: u64,
    pub tally: Tally,
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<crate::Sabotage>,
}

impl Driven {
    pub fn new(mass: f64, k: f64, b: f64, push: f64, frequency: f64, h: f64) -> Self {
        Self {
            mass,
            k,
            b,
            push,
            frequency,
            phase: 0.0,
            x: 0.0,
            p: 0.0,
            h,
            step: 0,
            tally: Tally::default(),
            #[cfg(feature = "sabotage")]
            sabotage: None,
        }
    }

    /// Begin somewhere else, with a velocity.
    pub fn from(mut self, x: f64, u: f64) -> Self {
        (self.x, self.p) = (x, self.mass * u);
        self
    }

    /// Move it by hand and let go.
    pub fn place(&mut self, x: f64) {
        (self.x, self.p) = (x, 0.0);
    }

    /// Push this hard and this often from now on, without a break in the swing.
    pub fn tune(&mut self, frequency: f64, push: f64) {
        self.phase = (self.phase + TAU * (self.frequency - frequency) * self.time()) % TAU;
        (self.frequency, self.push) = (frequency, push);
    }

    /// How far the swing of the push has turned at time t, in radians.
    pub fn turned(&self, t: f64) -> f64 {
        TAU * self.frequency * t + self.phase
    }

    pub fn x(&self) -> f64 {
        self.x
    }

    pub fn velocity(&self) -> f64 {
        self.p / self.mass
    }

    pub fn time(&self) -> f64 {
        self.step as f64 * self.h
    }

    pub fn step_size(&self) -> f64 {
        self.h
    }

    pub fn step_number(&self) -> u64 {
        self.step
    }

    pub fn kinetic(&self) -> f64 {
        self.p * self.p / (2.0 * self.mass)
    }

    pub fn potential(&self) -> f64 {
        0.5 * self.k * self.x * self.x
    }

    /// The push at time t. It is there from the start.
    pub fn push_at(&self, t: f64) -> f64 {
        self.push * sin(self.turned(t))
    }

    pub fn step(&mut self) {
        let (h, t) = (self.h, self.time());
        #[cfg(feature = "sabotage")]
        let k = if self.sabotage == Some(crate::Sabotage::WrongPull) { 1.1 * self.k } else { self.k };
        #[cfg(not(feature = "sabotage"))]
        let k = self.k;
        self.drag();
        let first = self.push_at(t);
        self.p += h / 2.0 * (first - k * self.x);
        let moved = h * self.p / self.mass;
        self.x += moved;
        self.step += 1;
        let last = self.push_at(self.time());
        self.p += h / 2.0 * (last - k * self.x);
        self.tally.work.add((first + last) / 2.0 * moved);
        self.drag();
    }

    /// Half a step of drag alone, solved exactly.
    fn drag(&mut self) {
        let turns = self.b * self.h / self.mass;
        // ∫ b u² dt while u falls as e^(−bt/m).
        let heat = -self.kinetic() * expm1(-turns);
        self.p *= exp(-turns / 2.0);
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(crate::Sabotage::LostHeat) {
            return;
        }
        self.tally.heat.add(heat);
    }
}
