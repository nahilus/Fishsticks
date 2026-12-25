//! Thin films, such as soap. Light goes to and fro inside, and every part that
//! comes back out is added with its phase.

use crate::complex::Complex;
use crate::surface::{amplitudes, cos_beyond};
use fs_core::math::TAU;

/// A film between two other things: light comes from `above`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Film {
    pub above: f64,
    pub film: f64,
    pub below: f64,
}

impl Film {
    /// Part of the light that comes back, for a film of this thickness.
    /// `cos` is of the angle in front of the film.
    pub fn reflected(&self, thick: f64, wave: f64, cos: f64) -> f64 {
        let film = Complex::from(self.film);
        let inside = cos_beyond(self.above, film, cos).re;
        let first = amplitudes(self.above, film, cos);
        let second = amplitudes(self.film, self.below.into(), inside);
        let round = Complex::turned(2.0 * TAU / wave * self.film * thick * inside);
        let back = amplitudes(self.film, self.above.into(), inside);
        let one = |i: usize| {
            // Straight back, and then once round, twice round and so on.
            let ((r1, t1), (r2, _), (r3, t3)) = (first[i], second[i], back[i]);
            let loops = Complex::ONE - r2 * r3 * round;
            (r1 + t1 * r2 * t3 * round / loops).square()
        };
        (one(0) + one(1)) / 2.0
    }

    /// Whether exactly one of the two surfaces turns the wave upside down.
    pub fn one_flip(&self) -> bool {
        (self.film > self.above) != (self.below > self.film)
    }

    /// The thinnest film above `from` with the most (or the least) light back,
    /// looking straight at it.
    pub fn extreme(&self, from: f64, wave: f64, most: bool) -> f64 {
        let sign = if most { -1.0 } else { 1.0 };
        let f = |t: f64| sign * self.reflected(t, wave, 1.0);
        let step = wave / self.film / 400.0;
        let mut t = from + step;
        while !(f(t) <= f(t - step) && f(t) < f(t + step)) {
            t += step;
        }
        // The top of a parabola through three points, on a finer scale each time.
        let mut gap = step;
        for _ in 0..3 {
            let (a, b, c) = (f(t - gap), f(t), f(t + gap));
            t += gap * (a - c) / (2.0 * (a - 2.0 * b + c));
            gap /= 4.0;
        }
        t
    }
}

/// Thickness of an upright film at `down` metres below its top, after it has
/// drained for `time` seconds. Its skins stand still and the liquid creeps down
/// between them: ∂h/∂t + ∂(ρgh³/12η)/∂y = 0 (Reynolds).
pub fn drained(down: f64, time: f64, viscosity: f64, density: f64, g: f64) -> f64 {
    2.0 * (viscosity * down / (density * g * time)).sqrt()
}
