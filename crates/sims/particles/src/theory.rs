//! What kinetic theory predicts for these molecules. Only the laws use it; the
//! simulation never does.

use crate::Gas;
use crate::gas::SKIN;
use fs_core::math::{PI, exp, pow};

/// Simpson's rule over 0..1.
fn integral(f: impl Fn(f64) -> f64) -> f64 {
    const N: usize = 200;
    let weight = |i: usize| match i {
        0 | N => 1.0,
        _ if i.is_multiple_of(2) => 2.0,
        _ => 4.0,
    };
    (0..=N).map(|i| weight(i) * f(i as f64 / N as f64)).sum::<f64>() / (3 * N) as f64
}

impl Gas {
    /// Area or volume of one molecule seen as a hard disc or ball.
    pub fn volume_of_one(&self) -> f64 {
        let d = self.diameter;
        if self.dims == 2 { PI * d * d / 4.0 } else { PI * d * d * d / 6.0 }
    }

    /// Room that each molecule takes from every other one, B₂(T), at first order
    /// in the density. From the energy of a pair: ½∫(1 − e^(−U/kT)) dV.
    /// For gases of single atoms.
    pub fn room_taken(&self, temperature: f64) -> f64 {
        let hot = self.hardness / (self.constants.k_b * temperature);
        let kept = |s: f64| 1.0 - exp(-hot * s * s * s);
        let d = self.diameter;
        if self.dims == 2 {
            PI * d * d / 2.0 * integral(|t| kept(1.0 - t))
        } else {
            2.0 * PI * d * d * d * integral(|x| kept(1.0 - x * x) * x * x)
        }
    }

    /// Mean energy of the pairs, at first order in the density.
    pub fn pair_energy(&self, temperature: f64) -> f64 {
        let dt = 1e-3 * temperature;
        let slope = (self.room_taken(temperature + dt) - self.room_taken(temperature - dt)) / (2.0 * dt);
        let n = self.len() as f64;
        -n * n / self.room(temperature) * self.constants.k_b * temperature * temperature * slope
    }

    /// How far from a wall a molecule turns round, on average.
    fn kept_off(&self, temperature: f64) -> f64 {
        let hot = self.hardness / (self.constants.k_b * temperature);
        SKIN * self.diameter * integral(|x| 1.0 - exp(-hot * pow(1.0 - x, 3.0)))
    }

    /// Mean energy that the walls hold, at first order.
    pub fn wall_energy(&self, temperature: f64) -> f64 {
        let hot = self.hardness / (self.constants.k_b * temperature);
        let s = |x: f64| hot * pow(1.0 - x, 3.0);
        let layer = SKIN * self.diameter * integral(|x| s(x) * exp(-s(x)));
        let each: f64 = (0..self.dims).map(|a| 2.0 * layer / self.free_side(a, temperature)).sum();
        self.len() as f64 * self.constants.k_b * temperature * each
    }

    /// Length along one axis that the middles of molecules can use.
    pub fn free_side(&self, axis: usize, temperature: f64) -> f64 {
        self.side(axis) - 2.0 * self.kept_off(temperature)
    }

    /// Area or volume that the middles of molecules can use.
    pub fn room(&self, temperature: f64) -> f64 {
        (0..self.dims).map(|a| self.free_side(a, temperature)).product()
    }

    /// Part of the room taken up by the molecules' own size.
    pub fn crowding(&self, temperature: f64) -> f64 {
        self.len() as f64 * self.room_taken(temperature) / self.room(temperature)
    }

    /// The share of molecules expected between two kinetic energies, in units of
    /// the mean energy per direction, ½k_BT.
    ///
    /// With `shared`, the molecules share a fixed total between them, which for
    /// a few hundred of them differs slightly from the Maxwell–Boltzmann limit.
    pub fn share_between(&self, low: f64, high: f64, shared: bool) -> f64 {
        let (n, d) = (self.len() as f64, self.dims as f64);
        // In x = √energy the density is x^(d−1) times how the rest shares out.
        let density = |x: f64| {
            let e = x * x;
            let rest = (n - 1.0) * d / 2.0 - 1.0;
            let left = (1.0 - e / (n * d)).max(0.0);
            pow(x, d - 1.0) * if shared { pow(left, rest) } else { exp(-e / 2.0) }
        };
        let between = |a: f64, b: f64| (b - a) * integral(|t| density(a + (b - a) * t));
        let top = 9.0f64.min((n * d).sqrt());
        between(low.sqrt().min(top), high.sqrt().min(top)) / (between(0.0, 3.0) + between(3.0, top))
    }
}
