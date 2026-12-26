//! One electron and a nucleus, held together by their charges.

use crate::{HBAR, levels};
use fs_core::constants::{ELECTRON_MASS, EPSILON_0, NATURE, PROTON_MASS};
use fs_core::math::{PI, cos, exp};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Atom {
    /// Protons in the nucleus.
    pub charge: f64,
    /// Mass of the nucleus.
    pub nucleus: f64,
}

pub const HYDROGEN: Atom = Atom { charge: 1.0, nucleus: PROTON_MASS };

impl Atom {
    /// Both move about their centre of mass, which acts as a lighter electron.
    pub fn mass(&self) -> f64 {
        ELECTRON_MASS * self.nucleus / (ELECTRON_MASS + self.nucleus)
    }

    /// k·Z·e².
    fn pull(&self) -> f64 {
        self.charge * NATURE.e * NATURE.e / (4.0 * PI * EPSILON_0)
    }

    /// ħ²/m·kZe², 0.0529 nm for hydrogen.
    pub fn radius(&self) -> f64 {
        HBAR * HBAR / (self.mass() * self.pull())
    }

    /// −13.6 eV/n² for hydrogen, in joules.
    pub fn energy(&self, n: u32) -> f64 {
        -self.pull() / (2.0 * self.radius() * f64::from(n * n))
    }

    /// Wavelength of the light between two levels.
    pub fn light(&self, high: u32, low: u32) -> f64 {
        NATURE.h * NATURE.c / (self.energy(high) - self.energy(low))
    }

    /// The same energy, found by solving Schrödinger's equation on points along
    /// the radius, and how far off that may be. The last points and half of them
    /// are compared, since the error goes as the square of the gap.
    pub fn solved(&self, n: u32, l: u32) -> [f64; 2] {
        let far = self.radius() * f64::from(4 * n * n + 14 * n);
        let on = |points: usize| {
            let side = far / (points + 1) as f64;
            let turn = f64::from(l * (l + 1)) * HBAR * HBAR / (2.0 * self.mass());
            let at = |i: usize| {
                let r = (i + 1) as f64 * side;
                turn / (r * r) - self.pull() / r
            };
            let energy: Vec<f64> = (0..points).map(at).collect();
            levels(&energy, side, self.mass(), (n - l) as usize).pop().expect("n is above l").energy
        };
        let (coarse, fine) = (on(1999), on(3999));
        let better = fine + (fine - coarse) / 3.0;
        [better, (better - fine).abs()]
    }

    /// The part of the wave that depends on the distance. Its square times r²
    /// adds up to 1.
    pub fn radial(&self, n: u32, l: u32, r: f64) -> f64 {
        let x = 2.0 * r / (f64::from(n) * self.radius());
        // Laguerre's polynomials, each from the two before.
        let (a, count) = (f64::from(2 * l + 1), n - l - 1);
        let (mut before, mut here) = (0.0, 1.0);
        for k in 0..count {
            let k = f64::from(k);
            (before, here) = (here, ((2.0 * k + 1.0 + a - x) * here - (k + a) * before) / (k + 1.0));
        }
        // (n − l − 1)!/(2n·(n + l)!)
        let ratio: f64 = (n - l..=n + l).map(|i| 1.0 / f64::from(i)).product();
        let unit = 2.0 / (f64::from(n) * self.radius());
        let size = (unit * unit * unit * ratio / (2.0 * f64::from(n))).sqrt();
        size * exp(-x / 2.0) * (0..l).fold(1.0, |p, _| p * x) * here
    }

    /// |ψ|² at a distance and an angle from the axis: the chance of finding the
    /// electron in each cubic metre there.
    pub fn density(&self, [n, l, m]: [u32; 3], r: f64, angle: f64) -> f64 {
        let part = self.radial(n, l, r) * around(l, m, cos(angle));
        part * part
    }
}

/// The size of the spherical harmonic. Its phase, e^(imφ), does not show in |ψ|².
fn around(l: u32, m: u32, c: f64) -> f64 {
    let s = (1.0 - c * c).max(0.0).sqrt();
    // Legendre's functions, up from l = m.
    let mut here = (0..m).fold(1.0, |p, k| -p * f64::from(2 * k + 1) * s);
    let mut before = 0.0;
    for k in m..l {
        let next = (f64::from(2 * k + 1) * c * here - f64::from(k + m) * before) / f64::from(k + 1 - m);
        (before, here) = (here, next);
    }
    let ratio: f64 = (l - m + 1..=l + m).map(|i| 1.0 / f64::from(i)).product();
    (f64::from(2 * l + 1) / (4.0 * PI) * ratio).sqrt() * here
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_core::math::{TAU, sin};

    #[test]
    fn every_cloud_holds_one_electron() {
        for n in 1..=4 {
            for l in 0..n {
                for m in 0..=l {
                    let far = HYDROGEN.radius() * f64::from(6 * n * n + 20);
                    let (nr, na) = (900, 90);
                    let (dr, da) = (far / f64::from(nr), PI / f64::from(na));
                    let mut sum = 0.0;
                    for i in 0..nr {
                        for k in 0..na {
                            let (r, a) = ((f64::from(i) + 0.5) * dr, (f64::from(k) + 0.5) * da);
                            sum += HYDROGEN.density([n, l, m], r, a) * r * r * sin(a) * dr * da * TAU;
                        }
                    }
                    assert!((sum - 1.0).abs() < 3e-3, "{n} {l} {m}: {sum}");
                }
            }
        }
    }
}
