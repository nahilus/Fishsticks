//! A long round pipe, solved ring by ring: ρ ∂v/∂t = ΔP/L + (1/r) ∂/∂r(ηr ∂v/∂r).

use fs_core::math::{PI, exp, pow};

/// Above about this Reynolds number, smooth flow breaks up.
const SMOOTH: f64 = 2300.0;

#[derive(Clone, Debug)]
pub struct Pipe {
    /// Metres.
    pub radius: f64,
    pub length: f64,
    /// Pressure at the inlet less that at the outlet, in Pa.
    pub drop: f64,
    pub density: f64,
    pub viscosity: f64,
    /// Speed in each ring, from the middle outwards.
    v: Vec<f64>,
    h: f64,
}

impl Pipe {
    /// Liquid at rest, in `rings` rings.
    pub fn new(radius: f64, length: f64, drop: f64, density: f64, viscosity: f64, rings: usize) -> Self {
        // Time for the wall to be felt in the middle, in a few hundred steps.
        let h = radius * radius * density / viscosity / 300.0;
        Self { radius, length, drop, density, viscosity, v: vec![0.0; rings], h }
    }

    pub fn speeds(&self) -> &[f64] {
        &self.v
    }

    fn ring(&self) -> f64 {
        self.radius / self.v.len() as f64
    }

    /// Volume per second.
    pub fn flow(&self) -> f64 {
        let w = self.ring();
        self.v.iter().enumerate().map(|(i, v)| v * 2.0 * PI * (i as f64 + 0.5) * w * w).sum()
    }

    /// 2ρvR/η, with the mean speed.
    pub fn reynolds(&self) -> f64 {
        2.0 * self.density * self.flow() / (PI * self.radius) / self.viscosity
    }

    /// Whether the liquid flows in smooth layers.
    pub fn is_smooth(&self) -> bool {
        self.reynolds() <= SMOOTH
    }

    /// Thickness of the liquid at the outer face of a ring. In rough water,
    /// eddies carry momentum across: Prandtl's mixing length with Nikuradse's
    /// measured shape and van Driest's damping at the wall. This is a model
    /// fitted to measurements, not a law of nature.
    fn thickness(&self, i: usize, rough: bool) -> f64 {
        if !rough || i + 1 == self.v.len() {
            return self.viscosity;
        }
        let w = self.ring();
        let slope = (self.v[i + 1] - self.v[i]).abs() / w;
        let out = (i + 1) as f64 * w / self.radius;
        let mixing = self.radius * (0.14 - 0.08 * out * out - 0.06 * out * out * out * out);
        // Friction at the wall balances the drop in pressure once steady.
        let rub = (self.drop.abs() * self.radius / (2.0 * self.length) / self.density).sqrt();
        let from_wall = (1.0 - out) * self.radius * rub * self.density / self.viscosity;
        let damped = mixing * (1.0 - exp(-from_wall / 26.0));
        self.viscosity + self.density * damped * damped * slope
    }

    pub fn step(&mut self) {
        let rough = !self.is_smooth();
        let (n, w) = (self.v.len(), self.ring());
        // Solved for the speeds at the end of the step, ring by ring.
        let link = |i: usize| {
            let r = (i + 1) as f64 * w;
            let gap = if i + 1 == n { w / 2.0 } else { w };
            r * self.thickness(i, rough) / gap
        };
        let (mut above, mut right) = (vec![0.0; n], vec![0.0; n]);
        let mut inner = 0.0;
        for i in 0..n {
            let outer = link(i);
            let area = (i as f64 + 0.5) * w * w;
            let mass = self.density * area / self.h;
            let own = mass + inner + outer;
            let push = mass * self.v[i] + self.drop / self.length * area;
            let (a, b) = if i == 0 { (0.0, 0.0) } else { (above[i - 1], right[i - 1]) };
            let pivot = own - inner * a;
            above[i] = if i + 1 == n { 0.0 } else { outer / pivot };
            right[i] = (push + inner * b) / pivot;
            inner = outer;
        }
        for i in (0..n).rev() {
            self.v[i] = right[i] + if i + 1 == n { 0.0 } else { above[i] * self.v[i + 1] };
        }
    }

    /// Step until the flow no longer changes.
    pub fn settle(&mut self) {
        for _ in 0..200_000 {
            let was = self.flow();
            self.step();
            if (self.flow() - was).abs() <= 1e-13 * self.flow().abs() {
                return;
            }
        }
    }

    /// Mean speed that measurements give for rough flow in a smooth pipe
    /// (Blasius), for Reynolds numbers up to about 100 000.
    pub fn measured_rough_speed(&self) -> f64 {
        let across = 2.0 * self.radius;
        let push = self.drop / self.length * 2.0 * across / (0.316 * self.density);
        pow(push * pow(self.density * across / self.viscosity, 0.25), 4.0 / 7.0)
    }
}
