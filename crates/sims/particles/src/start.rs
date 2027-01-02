//! Filling a box with gas.

use crate::Gas;
use fs_core::Random;
use fs_core::math::{TAU, cos, ln, sin};
use serde::{Deserialize, Serialize};

/// One sort of molecule.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kind {
    /// Mass of one atom.
    pub mass: f64,
    pub count: usize,
    /// Two atoms held together by a stiff bond, instead of one atom.
    pub pair: bool,
    /// The part of the box it starts in, as fractions of the length.
    pub from: f64,
    pub to: f64,
}

impl Kind {
    pub fn new(mass: f64, count: usize) -> Self {
        Self { mass, count, pair: false, from: 0.0, to: 1.0 }
    }

    pub fn within(self, from: f64, to: f64) -> Self {
        Self { from, to, ..self }
    }

    pub fn pairs(self) -> Self {
        Self { pair: true, ..self }
    }
}

/// How speeds are handed out at the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Speeds {
    /// As in equilibrium.
    Settled,
    /// All alike, in every direction. Collisions then spread them.
    Alike,
}

#[derive(Clone, Debug)]
pub struct Setup {
    /// Metres. A depth of zero makes a planar gas.
    pub size: [f64; 3],
    pub kinds: Vec<Kind>,
    /// Distance at which two atoms begin to push each other.
    pub diameter: f64,
    /// Energy that would bring two centres together, in joules.
    pub hardness: f64,
    pub temperature: f64,
    pub speeds: Speeds,
    pub seed: u64,
    /// Seconds in a step.
    pub step: f64,
}

pub const ARGON: f64 = 6.633_5e-26;
pub const HELIUM: f64 = 6.646_5e-27;
/// Roughly the distance at which two argon atoms begin to push.
const ARGON_SIZE: f64 = 3.4e-10;

impl Setup {
    /// Argon in a box, with a step that suits temperatures up to about four
    /// times the one given.
    pub fn argon(size: [f64; 3], count: usize, temperature: f64) -> Self {
        Self::of(size, vec![Kind::new(ARGON, count)], temperature)
    }

    pub fn of(size: [f64; 3], kinds: Vec<Kind>, temperature: f64) -> Self {
        let k_b = fs_core::constants::NATURE.k_b;
        let lightest = kinds.iter().map(|k| k.mass).fold(f64::INFINITY, f64::min);
        let speed = (k_b * temperature / lightest).sqrt();
        // A bond shakes faster than anything else.
        let step = if kinds.iter().any(|k| k.pair) { 0.005 } else { 0.01 };
        Self {
            size,
            kinds,
            diameter: ARGON_SIZE,
            hardness: 30.0 * k_b * temperature,
            temperature,
            speeds: Speeds::Settled,
            seed: 1,
            step: step * ARGON_SIZE / speed,
        }
    }

    pub fn build(&self) -> Gas {
        Gas::new(self)
    }
}

/// Two independent numbers with a bell-shaped spread of width 1.
pub(crate) fn bell(r: &mut Random) -> [f64; 2] {
    let size = (-2.0 * ln(1.0 - r.range(0.0, 1.0))).sqrt();
    let angle = r.range(0.0, TAU);
    [size * cos(angle), size * sin(angle)]
}

/// Places for `count` molecules on an even grid with room `gap` between them,
/// inside `low..high`, and a little off it.
pub(crate) fn places(
    r: &mut Random,
    count: usize,
    low: [f64; 3],
    high: [f64; 3],
    dims: usize,
    gap: f64,
) -> Vec<[f64; 3]> {
    let side = |a: usize| (high[a] - low[a]).max(0.0);
    let volume: f64 = (0..dims).map(side).product();
    let mut pitch = fs_core::math::pow(volume / count.max(1) as f64, 1.0 / dims as f64);
    let fit = |pitch: f64| -> [usize; 3] {
        std::array::from_fn(|a| if a < dims { ((side(a) / pitch) as usize).max(1) } else { 1 })
    };
    while fit(pitch).iter().product::<usize>() < count {
        pitch *= 0.99;
    }
    assert!(pitch >= gap, "{count} molecules do not fit in this box");
    let n = fit(pitch);
    let total = n[0] * n[1] * n[2];
    (0..count)
        .map(|i| {
            // Spread what is missing from the grid over all of it.
            let c = i * total / count;
            let c = [c / (n[1] * n[2]), c / n[2] % n[1], c % n[2]];
            std::array::from_fn(|a| {
                if a >= dims {
                    return 0.0;
                }
                let cell = side(a) / n[a] as f64;
                let loose = (cell - gap) / 2.0;
                low[a] + (c[a] as f64 + 0.5) * cell + r.range(-loose, loose)
            })
        })
        .collect()
}
