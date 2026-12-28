//! What stars are made of, and how hard it pushes back when it is squeezed:
//! hot gas with the light in it, a cold cloud, and matter so crowded that
//! electrons and neutrons hold it up.

use fs_core::constants::NATURE;
use fs_core::math::{PI, ln, pow};
use std::sync::LazyLock;

/// A twelfth of an atom of carbon-12, in kg.
pub const ATOM: f64 = 1.660_539_07e-27;
const ELECTRON: f64 = 9.109_383_7e-31;

/// Pressure of light at 1 K, times 3, in J/m³.
pub fn radiation() -> f64 {
    let k = NATURE.k_b;
    8.0 * pow(PI, 5.0) * k * k * k * k / (15.0 * pow(NATURE.h * NATURE.c, 3.0))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Matter {
    /// Hot gas and the light in it. The mean mass of its pieces, in atomic
    /// masses: about 0.6 where hydrogen is split into protons and electrons.
    Gas { weight: f64 },
    /// A cloud that shines its heat away and stays at this temperature, until it
    /// is as dense as `dark` and light can no longer get out.
    Cloud { weight: f64, cold: f64, dark: f64 },
    /// Cold matter as in a dead star, from crowded electrons to crowded
    /// neutrons. Heat above that pushes as well.
    Crowded,
}

/// How much of the heat in crowded matter pushes: between that of slow pieces,
/// 2/3, and of fast ones, 1/3.
pub const PUSH: f64 = 0.5;

impl Matter {
    /// Pressure for a density and an energy per kilogram.
    pub fn pressure(self, rho: f64, e: f64) -> f64 {
        match self {
            Self::Gas { weight } => {
                let t = self.temperature(rho, e);
                rho * NATURE.k_b * t / (weight * ATOM) + light().0 * t * t * t * t / 3.0
            }
            Self::Cloud { weight, .. } => rho * NATURE.k_b * self.temperature(rho, e) / (weight * ATOM),
            Self::Crowded => {
                let cold = crowded(rho);
                cold.pressure + PUSH * rho * (e - cold.energy).max(0.0)
            }
        }
    }

    pub fn temperature(self, rho: f64, e: f64) -> f64 {
        match self {
            Self::Gas { weight } => {
                // 3/2 kT for each piece, and the light between them.
                let (gas, rad) = (1.5 * NATURE.k_b / (weight * ATOM), light().0 / rho);
                let mut t = (e / gas).min((e / rad).sqrt().sqrt());
                for _ in 0..20 {
                    let cube = rad * t * t * t;
                    let next = t - (gas * t + cube * t - e) / (gas + 4.0 * cube);
                    let near = (next - t).abs() <= 1e-14 * t;
                    t = next;
                    if near {
                        break;
                    }
                }
                t
            }
            Self::Cloud { cold, dark, .. } => cold * (1.0 + pow(rho / dark, 0.4)),
            // Shared between the pieces as in a gas of neutrons.
            Self::Crowded => (e - crowded(rho).energy).max(0.0) * PUSH * ATOM / NATURE.k_b,
        }
    }

    /// Energy per kilogram at a temperature.
    pub fn energy(self, rho: f64, t: f64) -> f64 {
        match self {
            Self::Gas { weight } => 1.5 * NATURE.k_b * t / (weight * ATOM) + light().0 * t * t * t * t / rho,
            Self::Cloud { weight, .. } => 2.5 * NATURE.k_b * self.temperature(rho, 0.0) / (weight * ATOM),
            Self::Crowded => crowded(rho).energy + t * NATURE.k_b / (PUSH * ATOM),
        }
    }

    /// Speed of sound, as far as it sets how long a step may be.
    pub fn sound(self, rho: f64, p: f64, e: f64) -> f64 {
        let c2 = NATURE.c * NATURE.c;
        let square = match self {
            Self::Crowded => {
                let cold = crowded(rho);
                cold.slope + (1.0 + PUSH) * PUSH * (e - cold.energy).max(0.0)
            }
            _ => 5.0 / 3.0 * p / rho,
        };
        (square / (1.0 + (e + p / rho) / c2)).sqrt()
    }
}

fn light() -> &'static (f64,) {
    static LIGHT: LazyLock<(f64,)> = LazyLock::new(|| (radiation(),));
    &LIGHT
}

/// Cold matter at one density.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cold {
    pub pressure: f64,
    /// Joules per kilogram, besides the mass itself.
    pub energy: f64,
    /// How fast pressure grows with density.
    pub slope: f64,
}

/// Half as many electrons as protons and neutrons, as in carbon and oxygen.
const SHARE: f64 = 0.5;
/// From here on electrons are pushed into protons, in kg/m³. That makes neutrons
/// and leaves fewer electrons to push back, so pressure stops growing.
pub const CAPTURE: f64 = 1e13;
/// Pressure K ρ^Γ, from this density on.
#[derive(Clone, Copy, Debug)]
struct Piece {
    from: f64,
    k: f64,
    gamma: f64,
    /// Makes the energy go on without a jump.
    a: f64,
}

/// Electrons that fill all the lowest states there are, at any speed up to that
/// of light (Chandrasekhar): pressure, energy and slope.
fn electrons(rho: f64) -> Cold {
    static UNITS: LazyLock<[f64; 2]> = LazyLock::new(|| {
        let (c, h) = (NATURE.c, NATURE.h);
        let small = ELECTRON * c / h;
        // Density at which the fastest have momentum mc, and the unit of pressure.
        [
            8.0 * PI / 3.0 * small * small * small * ATOM / SHARE,
            PI / 3.0 * small * small * small * ELECTRON * c * c,
        ]
    });
    let [dense, unit] = *UNITS;
    let x = fs_core::math::cbrt(rho / dense);
    let x2 = x * x;
    let root = (1.0 + x2).sqrt();
    let f = if x < 0.05 {
        x2 * x2 * x * (1.6 + x2 * (-4.0 / 7.0 + x2 / 3.0))
    } else {
        x * (2.0 * x2 - 3.0) * root + 3.0 * ln(x + root)
    };
    // √(1 + x²) − 1, without losing digits.
    let kinetic = 8.0 * x2 * x * (x2 / (1.0 + root)) - f;
    Cold {
        pressure: unit * f,
        energy: unit * kinetic / rho,
        slope: unit * 8.0 * x2 * x2 * x / (3.0 * root * rho),
    }
}

/// Neutron-rich matter and neutrons: straight pieces fitted by Read and others
/// (2009) to the crust SLy and the core APR4.
static PIECES: LazyLock<Vec<Piece>> = LazyLock::new(|| {
    // Their K has P/c² and ρ in g/cm³. In kg/m³ both are 1000 times as much.
    let c2 = NATURE.c * NATURE.c;
    let metric = |k: f64, gamma: f64| k * c2 * pow(1000.0, 1.0 - gamma);
    let start = electrons(CAPTURE);
    let crust = [(1.061_86e-6, 1.287_33), (5.326_97e1, 0.622_23), (3.998_74e-8, 1.356_92)]
        .map(|(k, gamma)| (metric(k, gamma), gamma));
    // Pressure at 10^14.7 g/cm³: 10^34.269 dyn/cm².
    let [one, two] = [pow(10.0, 17.7), 1e18];
    let p1 = pow(10.0, 33.269);
    let cores = [2.830, 3.445, 3.348];
    let k1 = p1 / pow(one, cores[0]);
    let k2 = p1 / pow(one, cores[1]);
    let k3 = k2 * pow(two, cores[1] - cores[2]);
    let meet = |a: (f64, f64), b: (f64, f64)| pow(a.0 / b.0, 1.0 / (b.1 - a.1));
    let flat = (start.pressure, 0.0);
    let core = (k1, cores[0]);
    let all = [
        (CAPTURE, flat),
        (meet(flat, crust[0]), crust[0]),
        (meet(crust[0], crust[1]), crust[1]),
        (meet(crust[1], crust[2]), crust[2]),
        (meet(crust[2], core), core),
        (one, (k2, cores[1])),
        (two, (k3, cores[2])),
    ];
    let mut out: Vec<Piece> = vec![];
    let mut energy = start.energy;
    for (from, (k, gamma)) in all {
        if let Some(last) = out.last() {
            energy = last.at(from).energy;
        }
        let own = k / (gamma - 1.0) * pow(from, gamma - 1.0);
        out.push(Piece { from, k, gamma, a: energy - own });
    }
    out
});

impl Piece {
    fn at(&self, rho: f64) -> Cold {
        let part = self.k * pow(rho, self.gamma - 1.0);
        Cold { pressure: part * rho, energy: self.a + part / (self.gamma - 1.0), slope: self.gamma * part }
    }
}

pub fn crowded(rho: f64) -> Cold {
    match PIECES.iter().rev().find(|p| rho >= p.from) {
        Some(p) => p.at(rho),
        None => electrons(rho),
    }
}

/// The density at which cold matter has this pressure.
pub fn density(pressure: f64) -> f64 {
    let pieces = &*PIECES;
    if pressure >= pieces[1].k * pow(pieces[1].from, pieces[1].gamma) {
        let of = |p: &&Piece| pressure >= p.k * pow(p.from, p.gamma);
        let p = pieces[1..].iter().rev().find(of).expect("the first fits");
        return pow(pressure / p.k, 1.0 / p.gamma);
    }
    // Newton's method in the logarithms, from the nearer of the two simple ends.
    let all = electrons(CAPTURE).pressure;
    let mut rho = CAPTURE * pow(pressure / all, 0.75).min(pow(pressure / all, 0.6) * 0.5);
    for _ in 0..40 {
        let here = electrons(rho);
        let next =
            rho * fs_core::math::exp(ln(pressure / here.pressure) * here.pressure / (here.slope * rho));
        let near = (next / rho - 1.0).abs() < 1e-13;
        rho = next;
        if near {
            break;
        }
    }
    rho.min(CAPTURE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crowded_matter_has_no_jumps_and_pays_for_every_squeeze() {
        for p in PIECES.iter() {
            let (a, b) = (crowded(p.from * (1.0 - 1e-9)), crowded(p.from * (1.0 + 1e-9)));
            assert!((a.pressure / b.pressure - 1.0).abs() < 1e-3, "{p:?} {a:?} {b:?}");
            assert!((a.energy / b.energy - 1.0).abs() < 1e-6, "{p:?} {a:?} {b:?}");
        }
        // dε = P dρ/ρ², and the slope is that of the pressure.
        let mut rho = 1e3;
        while rho < 3e18 {
            let (a, b, c) = (crowded(rho * 0.9999), crowded(rho), crowded(rho * 1.0001));
            let work = b.pressure / rho * 2e-4;
            assert!(((c.energy - a.energy) / work - 1.0).abs() < 1e-2, "{rho:e}");
            assert!(
                ((c.pressure - a.pressure) / (2e-4 * rho) - b.slope).abs() <= 0.02 * b.slope + 1.0,
                "{rho:e}"
            );
            assert!(
                (density(b.pressure) / rho - 1.0).abs() < 1e-6 || (CAPTURE..2e13).contains(&rho),
                "{rho:e}"
            );
            rho *= 1.7;
        }
    }

    #[test]
    fn gas_and_light_share_the_energy() {
        let m = Matter::Gas { weight: 0.6 };
        for (rho, t) in [(1e5, 1.5e7), (1.0, 1e6), (1e-3, 1e8), (1e-6, 5e3)] {
            let e = m.energy(rho, t);
            assert!((m.temperature(rho, e) / t - 1.0).abs() < 1e-12);
        }
        assert!((radiation() / 7.565_7e-16 - 1.0).abs() < 1e-4);
    }
}
