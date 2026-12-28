//! A galaxy that turns: stars and gas in a thin disc, in a ball of matter that
//! nobody can see. Measured after NGC 3198, a galaxy like ours.

use crate::{LIGHT_YEAR, PARSEC};
use fs_core::constants::{NATURE, SUN_MASS};
use fs_core::math::{TAU, atan, cos, exp, sin};
use fs_core::{Random, V3, v3};

pub const KPC: f64 = 1e3 * PARSEC;

/// How fast the gas of NGC 3198 goes round: distance from the middle in
/// thousands of parsecs, speed in km/s and how sure that is. From the table of
/// Karukes, Salucci and Gentile (2015), arXiv:1503.04049.
pub const MEASURED: [[f64; 3]; 29] = [
    [2.0, 79.0, 7.0],
    [3.0, 97.8, 5.0],
    [4.0, 118.0, 5.6],
    [5.5, 139.4, 4.3],
    [6.0, 144.2, 4.3],
    [7.0, 143.3, 4.5],
    [8.0, 150.3, 4.3],
    [9.0, 149.9, 4.3],
    [10.1, 152.1, 4.3],
    [11.0, 151.1, 4.5],
    [12.1, 156.2, 4.3],
    [14.1, 161.0, 4.3],
    [16.1, 155.3, 4.3],
    [18.1, 148.7, 4.3],
    [20.1, 149.1, 4.3],
    [22.1, 148.4, 4.3],
    [24.1, 146.2, 4.3],
    [26.1, 145.5, 4.3],
    [28.1, 147.3, 4.3],
    [30.2, 146.5, 4.3],
    [32.2, 148.4, 4.3],
    [34.2, 149.3, 5.0],
    [36.2, 149.9, 4.3],
    [38.2, 149.3, 4.3],
    [40.2, 150.0, 4.6],
    [42.1, 147.6, 7.0],
    [44.2, 149.8, 4.3],
    [46.2, 151.5, 4.3],
    [48.2, 151.9, 7.7],
];

/// Mass of the disc that fits best, in kg, and the distance over which it thins
/// out by e, from the same paper.
pub const DISC: f64 = 3.53e10 * SUN_MASS;
pub const THINS: f64 = 3.7 * KPC;
/// The unseen matter that fits best: the speed that it gives far out, and the
/// distance within which it is spread evenly.
const HALO: f64 = 154.1e3;
const CORE: f64 = 6.76 * KPC;

#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sabotage {
    /// Stars drift outwards by themselves.
    Drift,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    pub r: V3,
    pub v: V3,
    /// r × v at the start.
    spin: f64,
}

#[derive(Clone, Debug)]
pub struct Galaxy {
    /// Against what fits best.
    pub seen: f64,
    pub unseen: f64,
    pub stars: Vec<Sun>,
    pub time: f64,
    pub count: u64,
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<Sabotage>,
}

/// Modified Bessel functions I0 K0 − I1 K1 of y, from their integrals:
/// what the flat disc of a galaxy does to the pull (Freeman, 1970).
fn flat(y: f64) -> f64 {
    let n = 60;
    let (mut i0, mut i1, mut k0, mut k1) = (0.0, 0.0, 0.0, 0.0);
    // I_n(y) = 1/π ∫ e^(y cos θ) cos nθ dθ, scaled by e^−y. The midpoint rule is
    // very good for a whole turn.
    for i in 0..n {
        let c = cos(TAU / 2.0 * (f64::from(i) + 0.5) / f64::from(n));
        let e = exp(y * (c - 1.0)) / f64::from(n);
        (i0, i1) = (i0 + e, i1 + e * c);
    }
    // K_n(y) = ∫ e^(−y cosh t) cosh nt dt, scaled by e^y.
    let top = 8.0 / (1.0 + 0.3 * y.min(20.0));
    let h = top / 400.0;
    for i in 0..400 {
        let t = h * (f64::from(i) + 0.5);
        let cosh = 0.5 * (exp(t) + exp(-t));
        let e = exp(-y * (cosh - 1.0)) * h;
        (k0, k1) = (k0 + e, k1 + e * cosh);
    }
    i0 * k0 - i1 * k1
}

/// Speeds squared from the disc alone, for every so many parsecs, once.
fn disc(r: f64) -> f64 {
    static TABLE: std::sync::LazyLock<Vec<f64>> = std::sync::LazyLock::new(|| {
        let one = |i: usize| {
            let y = (i as f64 * STEP).max(1e-3 * STEP) / (2.0 * THINS);
            2.0 * NATURE.g * DISC / THINS * y * y * flat(y)
        };
        (0..=COUNT).map(one).collect()
    });
    const COUNT: usize = 600;
    const STEP: f64 = 0.2 * KPC;
    let x = r / STEP;
    if x >= COUNT as f64 {
        return NATURE.g * DISC / r;
    }
    let i = (x as usize).min(COUNT - 1);
    TABLE[i] + (TABLE[i + 1] - TABLE[i]) * (x - i as f64)
}

impl Galaxy {
    /// Stars on round paths, at the speeds that were measured.
    pub fn new(count: usize) -> Self {
        let mut g = Self {
            seen: 1.0,
            unseen: 1.0,
            stars: vec![],
            time: 0.0,
            count: 0,
            #[cfg(feature = "sabotage")]
            sabotage: None,
        };
        g.fill(count);
        g
    }

    /// All stars back on round paths, for the matter that there is now.
    pub fn fill(&mut self, count: usize) {
        let mut dice = Random::new(3198);
        let star = |i: usize| {
            // More of them near the middle, and enough outside to see.
            let part = (i as f64 + 0.5) / count as f64;
            let far = (1.5 + 32.0 * part * (0.35 + 0.65 * part)) * KPC;
            let turn = dice.range(0.0, TAU);
            let speed = self.speed(far);
            let (r, v) = (v3(cos(turn), sin(turn), 0.0) * far, v3(-sin(turn), cos(turn), 0.0) * speed);
            Sun { r, v, spin: far * speed }
        };
        self.stars = (0..count).map(star).collect();
        (self.time, self.count) = (0.0, 0);
    }

    /// How fast a star must go to stay on a circle, if only the matter that
    /// shines pulled at it.
    pub fn speed_seen(&self, r: f64) -> f64 {
        (self.seen * disc(r)).sqrt()
    }

    fn halo(&self, r: f64) -> f64 {
        let x = r / CORE;
        // For small x the two terms nearly cancel.
        let part = if x < 0.02 { x * x / 3.0 } else { 1.0 - atan(x) / x };
        self.unseen * HALO * HALO * part
    }

    /// And with the unseen matter too.
    pub fn speed(&self, r: f64) -> f64 {
        (self.seen * disc(r) + self.halo(r)).sqrt()
    }

    /// Mass of the unseen matter inside a radius, in kg.
    pub fn unseen_in(&self, r: f64) -> f64 {
        self.halo(r) * r / NATURE.g
    }

    /// Mass of what shines inside a radius.
    pub fn seen_in(&self, r: f64) -> f64 {
        let x = r / THINS;
        self.seen * DISC * (1.0 - (1.0 + x) * exp(-x))
    }

    pub fn pull(&self, r: V3) -> V3 {
        let far = r.length();
        let v = self.speed(far);
        -r * (v * v / (far * far))
    }

    pub fn step(&mut self, dt: f64) {
        let mut stars = std::mem::take(&mut self.stars);
        for s in &mut stars {
            s.v += self.pull(s.r) * (0.5 * dt);
            s.r += s.v * dt;
            s.v += self.pull(s.r) * (0.5 * dt);
            #[cfg(feature = "sabotage")]
            if self.sabotage == Some(Sabotage::Drift) {
                s.r *= 1.0 + 1e-4;
            }
        }
        self.stars = stars;
        self.time += dt;
        self.count += 1;
    }

    /// A change by hand: what was so far no longer counts.
    pub fn restart(&mut self) {
        for s in &mut self.stars {
            s.spin = fs_core::math::cross_z(s.r, s.v);
        }
    }

    /// The largest change of r × v of any star, as a part of it.
    pub fn spin_error(&self) -> f64 {
        let off = |s: &Sun| (fs_core::math::cross_z(s.r, s.v) / s.spin - 1.0).abs();
        self.stars.iter().map(off).fold(0.0, f64::max)
    }

    /// How far the curve is from what was measured, in the usual way: the mean
    /// of (difference/error)².
    pub fn misses(&self) -> f64 {
        let one = |[r, v, d]: &[f64; 3]| {
            let off = (self.speed(r * KPC) / 1e3 - v) / d;
            off * off
        };
        MEASURED.iter().map(one).sum::<f64>() / MEASURED.len() as f64
    }

    /// Part of the stars that have flown off, further out than any had been.
    pub fn lost(&self) -> f64 {
        let out = self.stars.iter().filter(|s| s.r.length() > 45.0 * KPC).count();
        out as f64 / self.stars.len() as f64
    }
}

pub fn light_years(metres: f64) -> f64 {
    metres / LIGHT_YEAR
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_needs_what_nobody_sees() {
        let mut g = Galaxy::new(100);
        // I0 K0 − I1 K1 at 1, from tables.
        assert!((flat(1.0) - (1.266_066 * 0.421_024 - 0.565_159 * 0.601_907)).abs() < 1e-5);
        assert!(g.misses() < 1.0, "{}", g.misses());
        let r = 30.0 * KPC;
        assert!(g.unseen_in(r) > 3.0 * g.seen_in(r));
        g.unseen = 0.0;
        assert!(g.misses() > 100.0);
        // Not even a disc as heavy as can be fits.
        for i in 1..60 {
            g.seen = 0.1 * f64::from(i);
            assert!(g.misses() > 20.0, "{} {}", g.seen, g.misses());
        }
    }
}
