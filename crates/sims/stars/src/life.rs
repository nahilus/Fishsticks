//! The life of a star, by its mass: how bright and large it is, year by year.

use crate::tracks::TRACKS;
use crate::{SUN_HEAT, SUN_POWER, YEAR};
use fs_core::constants::{NATURE, SUN_MASS};
use fs_core::math::pow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Hydrogen turns into helium in the middle.
    Main,
    /// The middle has run out of hydrogen, and the outside swells.
    Swelling,
    Giant,
    /// Helium turns into carbon and oxygen in the middle.
    Helium,
    /// Shells of helium and hydrogen burn round an ash core.
    Shells,
    /// Its wind has blown the outside away.
    Stripped,
    White,
    Neutron,
    Hole,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// In millions of years.
    pub age: f64,
    pub stage: Stage,
    /// In Suns.
    pub mass: f64,
    /// Power and radius, in those of the Sun. A dead core has no power here.
    pub power: f64,
    pub radius: f64,
}

impl Moment {
    /// Temperature of the surface, from Stefan and Boltzmann: P = 4πR²σT⁴.
    pub fn heat(&self) -> f64 {
        SUN_HEAT * (self.power / (self.radius * self.radius)).sqrt().sqrt()
    }
}

/// A star of so many Suns at birth. There are tables for some masses only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Life(usize);

impl Life {
    pub const COUNT: usize = TRACKS.len();

    pub fn new(index: usize) -> Self {
        Self(index.min(Self::COUNT - 1))
    }

    /// The one with the nearest mass, in the logarithm.
    pub fn of(mass: f64) -> Self {
        let off = |i: &usize| (TRACKS[*i].0 / mass).max(mass / TRACKS[*i].0);
        Self((0..Self::COUNT).min_by(|a, b| off(a).total_cmp(&off(b))).expect("there are tables"))
    }

    pub fn index(self) -> usize {
        self.0
    }

    pub fn mass(self) -> f64 {
        TRACKS[self.0].0
    }

    fn moment(self, i: usize) -> Moment {
        let (age, stage, mass, power, radius) = TRACKS[self.0].1[i];
        Moment { age, stage, mass, power: pow(10.0, power), radius: pow(10.0, radius) }
    }

    pub fn moments(self) -> impl Iterator<Item = Moment> {
        (0..TRACKS[self.0].1.len()).map(move |i| self.moment(i))
    }

    /// When the hydrogen in the middle runs out, in millions of years.
    pub fn main(self) -> f64 {
        self.moments().find(|m| m.stage != Stage::Main).expect("it ends").age
    }

    /// When it stops shining by fusion.
    pub fn death(self) -> f64 {
        let dead = |m: &Moment| matches!(m.stage, Stage::White | Stage::Neutron | Stage::Hole);
        self.moments().find(dead).expect("it ends").age
    }

    /// What is left at the end.
    pub fn end(self) -> Moment {
        self.moments().last().expect("it ends")
    }

    pub fn at(self, age: f64) -> Moment {
        let all = TRACKS[self.0].1;
        let i = all.partition_point(|p| p.0 <= age).clamp(1, all.len());
        let a = all[i - 1];
        let Some(&b) = all.get(i) else { return self.moment(all.len() - 1) };
        if a.1 != b.1 {
            return self.moment(i - 1);
        }
        let part = ((age - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
        let mix = |a: f64, b: f64| a + (b - a) * part;
        Moment {
            age,
            stage: a.1,
            mass: mix(a.2, b.2),
            power: pow(10.0, mix(a.3, b.3)),
            radius: pow(10.0, mix(a.4, b.4)),
        }
    }

    /// The light that it gives off while hydrogen burns in the middle, against
    /// all that fusion could get out of a tenth of its mass.
    pub fn fuel(self) -> f64 {
        let end = self.main();
        let light: f64 = (0..400).map(|i| self.at(end * (f64::from(i) + 0.5) / 400.0).power).sum::<f64>();
        let joules = light / 400.0 * SUN_POWER * end * 1e6 * YEAR;
        joules / (0.1 * fused(self.mass() * SUN_MASS))
    }
}

/// Energy from turning so much hydrogen gas, seven tenths of it hydrogen, into
/// helium: 0.7 % of the mass of the hydrogen.
pub fn fused(mass: f64) -> f64 {
    0.7 * 0.0071 * mass * NATURE.c * NATURE.c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lives_are_as_known() {
        let sun = Life::of(1.0);
        let now = sun.at(4570.0);
        assert!((now.power - 1.0).abs() < 0.2 && (now.heat() / 5772.0 - 1.0).abs() < 0.03, "{now:?}");
        assert!((9_000.0..13_000.0).contains(&sun.main()));
        assert_eq!(sun.end().stage, Stage::White);
        assert_eq!(Life::of(12.0).end().stage, Stage::Neutron);
        assert_eq!(Life::of(40.0).end().stage, Stage::Hole);
        for i in 0..Life::COUNT {
            let l = Life::new(i);
            assert!((0.3..12.0).contains(&l.fuel()), "{}: {}", l.mass(), l.fuel());
        }
    }
}
