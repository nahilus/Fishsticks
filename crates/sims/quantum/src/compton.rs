//! A photon hits an electron at rest. Both leave with the energy and momentum
//! that there were. Which way is chance, by the formula of Klein and Nishina.

use fs_core::constants::{ELECTRON_MASS, NATURE};
use fs_core::math::{PI, TAU, acos, cos, sin};
use fs_core::{Random, V3, v3};

/// Energy and momentum, both as energies: E, and p·c.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub energy: f64,
    pub push: V3,
}

impl Quad {
    /// Seen by someone who moves with velocity `v`, as a part of c, along x.
    fn seen_from(self, v: f64) -> Self {
        let g = 1.0 / (1.0 - v * v).sqrt();
        let p = self.push;
        Self { energy: g * (self.energy - v * p.x), push: v3(g * (p.x - v * self.energy), p.y, p.z) }
    }
}

/// mc² of an electron.
pub fn rest() -> f64 {
    ELECTRON_MASS * NATURE.c * NATURE.c
}

pub fn energy(wave: f64) -> f64 {
    NATURE.h * NATURE.c / wave
}

pub fn wave(energy: f64) -> f64 {
    NATURE.h * NATURE.c / energy
}

/// Photon and electron after a hit that turns the photon by `angle` as seen by
/// someone for whom the two came together with equal and opposite momenta. For
/// them, only directions change. That keeps energy and momentum, and nothing
/// else goes in.
pub fn bounce(before: f64, angle: f64) -> [Quad; 2] {
    let photon = Quad { energy: before, push: V3::X * before };
    let electron = Quad { energy: rest(), push: V3::ZERO };
    let v = before / (before + rest());
    let [p, e] = [photon, electron].map(|q| q.seen_from(v));
    let way = v3(cos(angle), sin(angle), 0.0);
    let p = Quad { push: way * p.energy, ..p };
    let e = Quad { push: way * -p.energy, ..e };
    [p, e].map(|q| q.seen_from(-v))
}

/// The angle by which it turned.
pub fn turned(photon: &Quad) -> f64 {
    acos((photon.push.x / photon.push.length()).clamp(-1.0, 1.0)).copysign(photon.push.y)
}

/// λ′ − λ = h/mc·(1 − cos φ).
pub fn longer(angle: f64) -> f64 {
    NATURE.h / (ELECTRON_MASS * NATURE.c) * (1.0 - cos(angle))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub photon: Quad,
    pub electron: Quad,
    pub step: u64,
}

/// Bins of the detector, over wavelengths up to `far` times that of the lamp.
pub const BINS: usize = 60;
pub const STEP: f64 = 2e-12;
/// Steps from one photon to the next.
pub const EACH: u64 = 30;
/// The detector takes in photons this far off its middle.
pub const OPEN: f64 = 6.0 * PI / 180.0;

#[derive(Clone, Debug)]
pub struct Target {
    /// Wavelength of the light that comes in.
    pub wave: f64,
    /// Where the detector stands.
    pub detector: f64,
    pub hits: Vec<Hit>,
    /// How many of each wavelength it took in.
    pub counts: Vec<u32>,
    pub steps: u64,
    dice: Random,
    /// The largest difference from the formula, as a part of h/mc.
    worst: f64,
    #[cfg(feature = "sabotage")]
    /// The electron's energy goes as ½mv², which fits only slow ones.
    pub slow: bool,
}

impl Target {
    pub fn new(wave: f64, detector: f64) -> Self {
        Self {
            wave,
            detector,
            hits: vec![],
            counts: vec![0; BINS],
            steps: 0,
            dice: Random::new(1923),
            worst: 0.0,
            #[cfg(feature = "sabotage")]
            slow: false,
        }
    }

    pub fn afresh(&mut self) {
        self.hits.clear();
        self.counts.fill(0);
        self.worst = 0.0;
    }

    /// The longest wavelength that the detector tells apart: a little more than
    /// what comes straight back.
    pub fn far(&self) -> f64 {
        self.wave + 1.15 * longer(PI)
    }

    /// Klein and Nishina: how likely each angle is, 1 at most.
    fn likely(&self, angle: f64) -> f64 {
        let part = 1.0 / (1.0 + longer(angle) / self.wave);
        let s = sin(angle);
        0.5 * part * part * (part + 1.0 / part - s * s)
    }

    fn hit(&mut self) -> Hit {
        let before = energy(self.wave);
        loop {
            // Even over a sphere, as seen by the one for whom they are balanced.
            // What that does to the angles here is weighed below.
            let angle = acos(self.dice.range(-1.0, 1.0)).copysign(self.dice.range(-1.0, 1.0));
            #[allow(unused_mut)]
            let mut out = bounce(before, angle);
            let there = turned(&out[0]);
            // Angles here are crowded forwards by the square of the change of
            // energy between the two views.
            let v = before / (before + rest());
            let crowd = (1.0 - v * v) / ((1.0 - v * cos(there)) * (1.0 - v * cos(there)));
            let most = (1.0 - v * v) / ((1.0 - v) * (1.0 - v));
            let least = (1.0 - v * v) / ((1.0 + v) * (1.0 + v));
            debug_assert!(crowd <= most * 1.0001);
            if self.dice.range(0.0, 1.0) < self.likely(there) * least / crowd {
                #[cfg(feature = "sabotage")]
                if self.slow {
                    // ½mv² = p²/2m for what the photon lost, as Newton has it.
                    let e = &mut out[1];
                    let lost = e.push.length_squared() / (2.0 * rest());
                    out[0].energy = before - lost.min(0.9 * before);
                }
                return Hit { photon: out[0], electron: out[1], step: self.steps };
            }
        }
    }

    fn take(&mut self, h: Hit) {
        let angle = turned(&h.photon);
        let after = wave(h.photon.energy);
        let off = (after - self.wave - longer(angle)) * ELECTRON_MASS * NATURE.c / NATURE.h;
        self.worst = self.worst.max(off.abs());
        let away = (angle.abs() - self.detector.abs()).abs();
        if away < OPEN {
            let bin = (after - self.wave) / (self.far() - self.wave) * (BINS - 6) as f64 + 5.0;
            if let Some(n) = self.counts.get_mut(bin.round().max(0.0) as usize) {
                *n += 1;
            }
        }
    }

    pub fn step(&mut self) {
        self.steps += 1;
        if self.steps.is_multiple_of(EACH) {
            let h = self.hit();
            self.take(h);
            self.hits.push(h);
        }
        let now = self.steps;
        self.hits.retain(|h| now - h.step < 5 * EACH);
    }

    pub fn many(&mut self, count: usize) {
        for _ in 0..count {
            let h = self.hit();
            self.take(h);
        }
    }

    pub fn worst(&self) -> f64 {
        self.worst
    }

    pub fn seen(&self) -> u32 {
        self.counts.iter().sum()
    }
}

/// Every direction once round, for a picture of how likely each is.
pub fn round(target: &Target, count: usize) -> Vec<[f64; 2]> {
    let one = |i: usize| {
        let a = TAU * i as f64 / count as f64;
        [a, target.likely(a)]
    };
    (0..=count).map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_lost_in_a_bounce() {
        for wave in [1e-12, 5e-12, 7e-11] {
            for k in 0..12 {
                let e = energy(wave);
                let [p, q] = bounce(e, f64::from(k) * 0.5 - 3.0);
                assert!(((p.energy + q.energy - rest()) / e - 1.0).abs() < 1e-9);
                assert!((p.push + q.push - V3::X * e).length() < 1e-9 * e);
                // Both still are what they were.
                assert!((p.push.length() / p.energy - 1.0).abs() < 1e-9);
                let mass = (q.energy * q.energy - q.push.length_squared()).sqrt();
                assert!((mass / rest() - 1.0).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn angles_come_as_klein_and_nishina_say() {
        let mut t = Target::new(5e-12, 0.0);
        let all = 40_000;
        let mut back = 0;
        for _ in 0..all {
            if t.hit().photon.push.x < 0.0 {
                back += 1;
            }
        }
        let part = |from: f64, to: f64| {
            let n = 2000;
            let one = |i: i32| {
                let a = from + (to - from) * (f64::from(i) + 0.5) / f64::from(n);
                t.likely(a) * sin(a) * (to - from) / f64::from(n)
            };
            (0..n).map(one).sum::<f64>()
        };
        let due = part(PI / 2.0, PI) / part(0.0, PI);
        let found = f64::from(back) / f64::from(all);
        assert!((found - due).abs() < 0.012, "{found} {due}");
    }
}
