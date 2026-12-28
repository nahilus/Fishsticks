//! A rod of atoms between two mirrors, and a lamp that lifts the atoms. Light
//! that passes a lifted atom may be copied, and light that passes one at rest
//! may be swallowed, both with the same chance (Einstein).
//!
//! The model is flat and small: some hundred atoms in place of 10¹⁹, each with a
//! width to match. Atoms are lifted straight to the level that shines, as the
//! levels above it empty at once, and that level lasts as long as light takes for
//! some rounds. In ruby it lasts a million times longer.

use fs_core::constants::NATURE;
use fs_core::math::{PI, TAU, cos, sin};
use fs_core::{Random, V3, v3};

/// Half the length and half the height of the rod, in metres.
pub const ROD: [f64; 2] = [0.05, 0.02];
/// Where the mirrors stand.
pub const MIRROR: f64 = 0.065;
/// Red light of ruby.
pub const WAVE: f64 = 694.3e-9;
pub const ATOMS: usize = 210;
/// How near light must pass, and the chance that it then matters.
const NEAR: f64 = 0.0011;
pub const CHANCE: f64 = 0.5;
/// Seconds in a step, and for which an atom stays lifted on average.
pub const STEP: f64 = 4e-12;
const LASTS: f64 = 4e-9;
/// Light within this angle of the axis is the beam.
const NARROW: f64 = 0.02;
/// More light than this is not followed.
const FULL: usize = 1500;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub at: V3,
    pub way: V3,
    /// Along the axis, so that the mirrors send it back and forth.
    pub beam: bool,
    /// The atom it has just met, which it is still beside.
    beside: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub at: V3,
    pub lifted: bool,
    /// Step at which it last sent out light.
    pub lit: u64,
}

/// Counted one by one, each where it happens.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    pub pumped: u64,
    pub by_itself: u64,
    pub copied: u64,
    pub swallowed: u64,
    /// Times that light passed a lifted atom, and one at rest.
    pub met: [u64; 2],
    /// Light that left through the right mirror, and any other way.
    pub beam: u64,
    pub lost: u64,
}

#[derive(Clone, Debug)]
pub struct Laser {
    pub atoms: Vec<Site>,
    pub light: Vec<Light>,
    /// How often the lamp lifts an atom at rest, per lifetime of a lifted one.
    pub lamp: f64,
    /// The part that the right mirror throws back.
    pub mirror: f64,
    /// The mirrors are there.
    pub mirrors: bool,
    pub counts: Counts,
    /// Lifted atoms and light when counting began.
    begun: u64,
    /// Light out through the mirror of late, per step.
    pub power: f64,
    pub steps: u64,
    dice: Random,
    #[cfg(feature = "sabotage")]
    /// Light is copied twice as often as it is swallowed.
    pub unfair: bool,
}

impl Laser {
    pub fn new(lamp: f64, mirror: f64) -> Self {
        let mut dice = Random::new(1960);
        let mut atoms: Vec<Site> = vec![];
        while atoms.len() < ATOMS {
            let at = v3(dice.range(-ROD[0], ROD[0]) * 0.97, dice.range(-ROD[1], ROD[1]) * 0.9, 0.0);
            if atoms.iter().all(|a| (a.at - at).length() > 0.0021) {
                atoms.push(Site { at, lifted: false, lit: 0 });
            }
        }
        Self {
            atoms,
            light: vec![],
            lamp,
            mirror,
            mirrors: true,
            counts: Counts::default(),
            begun: 0,
            power: 0.0,
            steps: 0,
            dice,
            #[cfg(feature = "sabotage")]
            unfair: false,
        }
    }

    pub fn lifted(&self) -> usize {
        self.atoms.iter().filter(|a| a.lifted).count()
    }

    fn held(&self) -> u64 {
        (self.lifted() + self.light.len()) as u64
    }

    /// Count afresh, since something was changed.
    pub fn afresh(&mut self) {
        self.counts = Counts::default();
        self.begun = self.held();
    }

    /// Portions of energy: those that are here now, less those that came in and
    /// did not go out.
    pub fn balance(&self) -> f64 {
        let c = &self.counts;
        let due = self.begun as i64 + c.pumped as i64 - c.beam as i64 - c.lost as i64;
        (self.held() as i64 - due) as f64
    }

    pub fn step(&mut self) {
        self.steps += 1;
        let before = self.counts.beam;
        self.lift();
        self.fall();
        self.fly();
        self.power += ((self.counts.beam - before) as f64 - self.power) * 0.004;
    }

    fn lift(&mut self) {
        let chance = self.lamp * STEP / LASTS;
        for a in self.atoms.iter_mut().filter(|a| !a.lifted) {
            if self.dice.range(0.0, 1.0) < chance {
                a.lifted = true;
                self.counts.pumped += 1;
            }
        }
    }

    fn fall(&mut self) {
        for i in 0..self.atoms.len() {
            let a = &mut self.atoms[i];
            if !a.lifted || self.dice.range(0.0, 1.0) >= STEP / LASTS {
                continue;
            }
            (a.lifted, a.lit) = (false, self.steps);
            self.counts.by_itself += 1;
            // Any way at all, but some of it into the beam: in the flat model as
            // many as keep the numbers small.
            let angle = if self.dice.range(0.0, 1.0) < 0.12 {
                self.dice.range(-NARROW, NARROW) * 0.5
                    + if self.dice.range(0.0, 1.0) < 0.5 { PI } else { 0.0 }
            } else {
                self.dice.range(0.0, TAU)
            };
            let way = v3(cos(angle), sin(angle), 0.0);
            let beam = way.y.abs() < NARROW;
            let way = if beam { V3::X * way.x.signum() } else { way };
            self.light.push(Light { at: self.atoms[i].at, way, beam, beside: i });
        }
    }

    fn fly(&mut self) {
        let go = NATURE.c * STEP;
        let mut all = std::mem::take(&mut self.light);
        let mut new = vec![];
        all.retain_mut(|l| {
            l.at += l.way * go;
            let met = |a: &Site| (a.at - l.at).length_squared() < NEAR * NEAR;
            if let Some(i) = self.atoms.iter().position(met) {
                if i != l.beside {
                    l.beside = i;
                    let a = &mut self.atoms[i];
                    self.counts.met[usize::from(!a.lifted)] += 1;
                    #[allow(unused_mut)]
                    let mut chance = CHANCE;
                    #[cfg(feature = "sabotage")]
                    if self.unfair && !a.lifted {
                        chance *= 0.5;
                    }
                    if self.dice.range(0.0, 1.0) < chance {
                        if a.lifted {
                            (a.lifted, a.lit) = (false, self.steps);
                            self.counts.copied += 1;
                            new.push(*l);
                        } else {
                            a.lifted = true;
                            self.counts.swallowed += 1;
                            return false;
                        }
                    }
                }
            } else {
                l.beside = usize::MAX;
            }
            if self.mirrors && l.at.x.abs() > MIRROR && l.at.y.abs() < ROD[1] * 1.15 && l.at.x * l.way.x > 0.0
            {
                let through = l.at.x > 0.0 && self.dice.range(0.0, 1.0) >= self.mirror;
                if through {
                    self.counts.beam += 1;
                    return false;
                }
                l.way.x = -l.way.x;
                return true;
            }
            if l.at.x.abs() > 1.3 * MIRROR || l.at.y.abs() > 3.0 * ROD[1] {
                self.counts.lost += 1;
                return false;
            }
            true
        });
        all.append(&mut new);
        // What is too much to follow is counted as lost.
        self.counts.lost += all.len().saturating_sub(FULL) as u64;
        all.truncate(FULL);
        self.light = all;
    }

    /// Those that go along the axis.
    pub fn in_beam(&self) -> usize {
        self.light.iter().filter(|l| l.beam).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(lamp: f64, mirrors: bool) -> [f64; 3] {
        let mut l = Laser::new(lamp, 0.8);
        l.mirrors = mirrors;
        (0..5000).for_each(|_| l.step());
        l.afresh();
        (0..5000).for_each(|_| l.step());
        assert_eq!(l.balance(), 0.0);
        let c = l.counts;
        [c.beam as f64 / 5.0, l.lifted() as f64 / ATOMS as f64, c.copied as f64 / c.by_itself as f64]
    }

    #[test]
    fn it_starts_only_above_half_and_only_with_mirrors() {
        for lamp in [0.3, 0.7, 1.0, 1.5, 2.0, 3.0, 5.0, 8.0] {
            println!("{lamp}: {:?} {:?}", run(lamp, true), run(lamp, false));
        }
        assert!(run(5.0, true)[0] > 20.0 * run(0.7, true)[0]);
        assert!(run(5.0, false)[2] < 0.5 * run(5.0, true)[2]);
    }
}
