//! What starlight tells: how far a star is, how hot and what it is made of, how
//! fast it moves, and whether a planet goes round it.

use crate::{AU, PARSEC, YEAR};
use fs_core::constants::{ELECTRON_MASS, EV, NATURE};
use fs_core::math::{PI, TAU, acos, asin, atan2, cos, exp, pow, sin};
use fs_core::{Random, V3, v3};

pub const ARCSECOND: f64 = TAU / 1_296_000.0;

// ---- how far

/// A star that is near enough to shift as the Earth goes round the Sun.
/// The Sun is in the middle, and the star along y.
#[derive(Clone, Debug)]
pub struct Far {
    pub distance: f64,
    /// Where the Earth is, in radians.
    pub angle: f64,
    /// Largest and smallest direction seen since the start, in radians.
    seen: Option<[f64; 2]>,
    /// Flashes of light sent out by the star, and those that a mirror caught.
    pub sent: u64,
    pub caught: u64,
    dice: Random,
    pub time: f64,
    pub count: u64,
}

/// The mirror here takes up this much of the sky of a star 1 parsec away: far
/// more than a real one, so that a few flashes are caught.
const MIRROR: f64 = 0.03;

impl Far {
    pub fn new(distance: f64) -> Self {
        Self {
            distance,
            angle: 0.0,
            seen: None,
            sent: 0,
            caught: 0,
            dice: Random::new(61),
            time: 0.0,
            count: 0,
        }
    }

    pub fn put(&mut self, distance: f64) {
        self.distance = distance;
        (self.seen, self.sent, self.caught) = (None, 0, 0);
    }

    pub fn earth(&self) -> V3 {
        v3(cos(self.angle), sin(self.angle), 0.0) * AU
    }

    /// The direction in which the star stands, away from where the Sun would see
    /// it, in radians.
    pub fn shift(&self) -> f64 {
        let to = V3::Y * self.distance - self.earth();
        atan2(to.x, to.y)
    }

    pub fn step(&mut self, dt: f64) {
        self.angle += TAU * dt / YEAR;
        self.time += dt;
        self.count += 1;
        let now = self.shift();
        let [a, b] = self.seen.unwrap_or([now; 2]);
        self.seen = Some([a.min(now), b.max(now)]);
        // Light goes evenly in all directions. The mirror catches what falls on
        // a small round part of the ball around the star.
        let part = MIRROR * (PARSEC / self.distance) * (PARSEC / self.distance);
        for _ in 0..200 {
            self.sent += 1;
            // Height on a ball of radius 1: all values are equally likely.
            self.caught += u64::from(self.dice.range(-1.0, 1.0) > 1.0 - 2.0 * part);
        }
    }

    /// Half of the whole shift, once it has been seen for a year.
    pub fn parallax(&self) -> Option<f64> {
        let [a, b] = self.seen?;
        (b - a > 1.99 * asin(AU / self.distance)).then_some(0.5 * (b - a))
    }

    /// Flashes that the inverse square of the distance lets us expect.
    pub fn expected(&self) -> f64 {
        self.sent as f64 * MIRROR * (PARSEC / self.distance) * (PARSEC / self.distance)
    }

    /// The part of its light that is caught, against that from a star at 1 parsec.
    pub fn bright(&self) -> f64 {
        (PARSEC / self.distance) * (PARSEC / self.distance)
    }
}

// ---- how hot, and made of what

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    Hydrogen,
    Helium,
    Calcium,
    Sodium,
    Magnesium,
    Iron,
}

impl Element {
    pub const ALL: [Self; 6] =
        [Self::Hydrogen, Self::Helium, Self::Calcium, Self::Sodium, Self::Magnesium, Self::Iron];

    pub fn name(self) -> &'static str {
        ["Hydrogen", "Helium", "Calcium", "Sodium", "Magnesium", "Iron"][self as usize]
    }

    /// Atoms for each one of hydrogen, in the Sun (Asplund and others, 2009).
    fn share(self) -> f64 {
        [1.0, 8.5e-2, 2.2e-6, 1.7e-6, 4.0e-5, 3.2e-5][self as usize]
    }

    /// Energy to take the first electron off, and the second, in eV. With them
    /// 2 × states with one electron less over states of the whole atom.
    fn grips(self) -> [[f64; 2]; 2] {
        match self {
            Self::Hydrogen => [[13.598, 1.0], [f64::INFINITY, 1.0]],
            Self::Helium => [[24.587, 4.0], [54.418, 1.0]],
            Self::Calcium => [[6.113, 4.0], [11.872, 1.0]],
            Self::Sodium => [[5.139, 1.0], [47.286, 8.0]],
            Self::Magnesium => [[7.646, 4.0], [15.035, 1.0]],
            Self::Iron => [[7.902, 2.7], [16.199, 1.2]],
        }
    }

    /// Parts of the atoms that are whole, lack one electron, or lack two (Saha),
    /// where the free electrons push with this pressure in Pa.
    pub fn parts(self, t: f64, electrons: f64) -> [f64; 3] {
        let free = pow(TAU * ELECTRON_MASS * NATURE.k_b * t / (NATURE.h * NATURE.h), 1.5) * NATURE.k_b * t;
        let [a, b] = self.grips().map(|[grip, states]| {
            if grip.is_finite() {
                states * free / electrons * exp(-grip * EV / (NATURE.k_b * t))
            } else {
                0.0
            }
        });
        let all = 1.0 + a + a * b;
        [1.0 / all, a / all, a * b / all]
    }
}

/// Dark lines in the light of stars: element, wavelength in air in m, whether
/// the atom lacks an electron, the energy that it must have before it can take
/// up this light in eV, and how readily it does (states × strength).
pub const LINES: [(Element, f64, usize, f64, f64); 17] = [
    (Element::Hydrogen, 656.28e-9, 0, 10.199, 5.1),
    (Element::Hydrogen, 486.13e-9, 0, 10.199, 0.95),
    (Element::Hydrogen, 434.05e-9, 0, 10.199, 0.36),
    (Element::Hydrogen, 410.17e-9, 0, 10.199, 0.18),
    (Element::Helium, 587.56e-9, 0, 20.964, 5.5),
    (Element::Helium, 447.15e-9, 0, 20.964, 1.1),
    (Element::Helium, 667.82e-9, 0, 21.218, 2.1),
    (Element::Calcium, 393.37e-9, 1, 0.0, 0.68),
    (Element::Calcium, 396.85e-9, 1, 0.0, 0.33),
    (Element::Calcium, 422.67e-9, 0, 0.0, 1.75),
    (Element::Sodium, 589.00e-9, 0, 0.0, 0.64),
    (Element::Sodium, 589.59e-9, 0, 0.0, 0.32),
    (Element::Magnesium, 518.36e-9, 0, 2.717, 0.69),
    (Element::Magnesium, 517.27e-9, 0, 2.712, 0.42),
    (Element::Iron, 438.35e-9, 0, 1.485, 1.6),
    (Element::Iron, 526.95e-9, 0, 0.859, 0.05),
    (Element::Iron, 495.76e-9, 0, 2.808, 0.6),
];

/// Pressure of free electrons where most starlight sets out, in Pa: about right
/// for stars on the main sequence.
const ELECTRONS: f64 = 20.0;

/// How strongly the atoms over a star of this temperature take up the light of
/// a line. Above 1 or so it is black in the middle.
pub fn strength(line: usize, t: f64) -> f64 {
    let (element, _, lacks, energy, weight) = LINES[line];
    let ready = exp(-energy * EV / (NATURE.k_b * t));
    // One number for all lines: how much gas light passes through.
    const GAS: f64 = 1.5e6;
    GAS * element.share() * element.parts(t, ELECTRONS)[lacks] * ready * weight
}

/// How much of the light at a wavelength gets out, between 0 and 1, for a star
/// that moves away at `v` (or comes closer, below zero).
pub fn passes(wave: f64, t: f64, v: f64) -> f64 {
    let own = wave / stretch(v);
    let mut thick = 0.0;
    for (i, line) in LINES.iter().enumerate() {
        // Moving atoms and crowds of them make lines wide. Here all have about
        // the same width, wide enough to see.
        let x = (own - line.1) / 0.55e-9;
        if x.abs() < 40.0 {
            thick += strength(i, t) / ((1.0 + x * x) * (1.0 + 0.05 * x * x));
        }
    }
    0.12 + 0.88 * exp(-thick)
}

/// How much longer waves arrive if their source moves away at `v`.
pub fn stretch(v: f64) -> f64 {
    let b = v / NATURE.c;
    ((1.0 + b) / (1.0 - b)).sqrt()
}

/// The same, by following two crests from a star that moves: when it sends
/// them, by its own clock, and when they arrive here.
pub fn stretch_by_crests(v: f64) -> f64 {
    let c = NATURE.c;
    let gamma = 1.0 / (1.0 - v * v / (c * c)).sqrt();
    // The star passes here at time 0. Its clock shows τ when ours show γτ.
    let arrives = |own: f64| {
        let t = gamma * own;
        t + v * t / c
    };
    let own = 1.0;
    (arrives(2.0 * own) - arrives(own)) / own
}

// ---- a planet

/// A planet that passes in front of its star, seen from afar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wink {
    /// Radius of the star, its mass, and the radius and distance of the planet.
    pub star: f64,
    pub mass: f64,
    pub planet: f64,
    pub far: f64,
    /// How far above the middle of the star it passes, in radii of the star.
    pub above: f64,
    /// Stars look darker near their edge: two numbers for how much.
    pub dims: [f64; 2],
    /// Where it is on its way: 0 is in front of the star.
    pub angle: f64,
}

/// Of Jupiter, at its equator.
pub const JUPITER_RADIUS: f64 = 7.1492e7;

impl Wink {
    /// HD 209458, the first planet that was seen to pass its star, in 1999.
    pub fn first() -> Self {
        Self {
            star: 1.14 * crate::SUN_RADIUS,
            mass: 1.09 * fs_core::constants::SUN_MASS,
            planet: 1.35 * JUPITER_RADIUS,
            far: 0.047 * AU,
            above: 0.51,
            dims: [0.40, 0.26],
            angle: -0.35,
        }
    }

    /// Time for one turn, by Kepler's third law.
    pub fn period(&self) -> f64 {
        TAU * (self.far * self.far * self.far / (NATURE.g * self.mass)).sqrt()
    }

    /// Where the planet is, seen from here, in radii of the star: to the side,
    /// up, and towards us.
    pub fn place(&self) -> V3 {
        let a = self.far / self.star;
        let lean = asin((self.above / a).clamp(-1.0, 1.0));
        v3(a * sin(self.angle), a * cos(self.angle) * sin(lean), a * cos(self.angle) * cos(lean))
    }

    /// Brightness of the star at a distance from the middle of its disc, against
    /// that in the middle.
    pub fn glow(&self, r: f64) -> f64 {
        let edge = 1.0 - (1.0 - r * r).max(0.0).sqrt();
        1.0 - self.dims[0] * edge - self.dims[1] * edge * edge
    }

    /// Light that arrives, with 1 when nothing is in the way: found by adding up
    /// how much of each ring of the star is covered.
    pub fn light(&self) -> f64 {
        let at = self.place();
        let (off, k) = ((at.x * at.x + at.y * at.y).sqrt(), self.planet / self.star);
        if at.z < 0.0 || off >= 1.0 + k {
            return 1.0;
        }
        // The part of the ring at r that lies within k of the planet's middle.
        let part = |r: f64| {
            if off + r <= k {
                1.0
            } else {
                acos(((r * r + off * off - k * k) / (2.0 * r * off)).clamp(-1.0, 1.0)) / PI
            }
        };
        // Rings that are wholly covered, then those that are cut. Steps are finer
        // near both ends, where the covered part changes fast.
        let whole = (k - off).max(0.0);
        let mut hidden = 0.0;
        for (from, to) in [(0.0, whole), ((off - k).max(whole), (off + k).min(1.0))] {
            const N: i32 = 300;
            for i in 0..N {
                let turn = PI * (f64::from(i) + 0.5) / f64::from(N);
                let r = 0.5 * (from + to - (to - from) * cos(turn));
                let wide = 0.5 * (to - from) * sin(turn) * PI / f64::from(N);
                hidden += r * self.glow(r) * part(r) * wide;
            }
        }
        // The light of the whole disc.
        let all = 0.5 * (1.0 - self.dims[0] / 3.0 - self.dims[1] / 6.0);
        1.0 - hidden / all
    }

    /// How deep the wink is with the planet at its nearest to the middle.
    pub fn depth(&self) -> f64 {
        1.0 - Self { angle: 0.0, ..*self }.light()
    }

    /// The same for a small planet, from how bright the star is just there
    /// against its mean.
    pub fn depth_there(&self) -> f64 {
        let [a, b] = self.dims;
        let k = self.planet / self.star;
        k * k * self.glow(self.above) / (1.0 - a / 3.0 - b / 6.0)
    }

    pub fn step(&mut self, dt: f64) {
        self.angle += TAU * dt / self.period();
        if self.angle > PI {
            self.angle -= TAU;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_strongest_where_they_should_be() {
        let best = |line: usize| {
            (30..500)
                .map(|i| 100.0 * f64::from(i))
                .max_by(|a, b| strength(line, *a).total_cmp(&strength(line, *b)))
        };
        // Hydrogen in white stars such as Vega and Sirius, helium in hot blue ones.
        assert!((9000.0..10_500.0).contains(&best(0).unwrap()));
        assert!((15_000.0..28_000.0).contains(&best(4).unwrap()));
        assert!((4000.0..6500.0).contains(&best(7).unwrap()));
    }

    #[test]
    fn the_first_planet_winks_as_measured() {
        let w = Wink::first();
        assert!((w.period() / 86_400.0 - 3.52).abs() < 0.06, "{}", w.period() / 86_400.0);
        // 1.6 % or so.
        assert!((0.014..0.0175).contains(&w.depth()), "{}", w.depth());
        assert!((w.depth() / w.depth_there() - 1.0).abs() < 0.02);
        let plain = Wink { dims: [0.0; 2], ..w };
        let k = w.planet / w.star;
        assert!((plain.depth() / (k * k) - 1.0).abs() < 2e-3);
    }
}
