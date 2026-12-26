//! Neutrons that split uranium, which frees more neutrons.
//!
//! A flat model with few nuclei, much larger and closer than in a reactor. What
//! is real is the counting: each split takes one neutron and frees three, and
//! gives the energy that its masses say.

use crate::reaction::Reaction;
use fs_core::math::{TAU, cos, exp, sin};
use fs_core::{Random, V3, v3};

/// What is at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Water,
    Rod,
}

#[derive(Clone, Copy, Debug)]
pub struct Neutron {
    pub r: V3,
    pub v: V3,
}

/// A nucleus that split.
#[derive(Clone, Copy, Debug)]
pub struct Flash {
    pub r: V3,
    pub step: u64,
}

/// Lengths are in units of the space between nuclei.
#[derive(Clone, Debug)]
pub struct Pile {
    /// Nuclei in each row, and rows.
    pub size: [usize; 2],
    /// Nuclei that can split, and the step from which a fresh one is there.
    ready: Vec<u64>,
    /// How far each rod is in, from 0 to 1.
    pub rods: Vec<f64>,
    neutrons: Vec<Neutron>,
    flashes: Vec<Flash>,
    random: Random,
    step: f64,
    steps: u64,
    split: Reaction,
    /// Neutrons made by splits and by stray sources, taken by splits, by rods
    /// or water, and lost over the edge.
    pub made: u64,
    pub stray: u64,
    pub used: u64,
    pub soaked: u64,
    pub leaked: u64,
    /// Kinetic energy that came out of all splits, in MeV.
    pub energy: f64,
    /// Splits, sixteen steps to a number, latest last.
    recent: Vec<u32>,
}

pub const RADIUS: f64 = 0.15;
/// Water takes in a neutron after this far, on average.
pub const WATER: f64 = 4.0;
const SPEED: f64 = 4.0;
/// A rod is this wide, and a neutron gets this far into one on average.
pub const ROD: f64 = 0.5;
const DEEP: f64 = 0.25;
/// A nucleus that split is replaced after so many steps.
const REST: u64 = 60;
pub const MOST: usize = 1500;

impl Pile {
    pub fn new(size: [usize; 2], rods: usize, seed: u64) -> Self {
        Self {
            size,
            ready: vec![0; size[0] * size[1]],
            rods: vec![1.0; rods],
            neutrons: vec![],
            flashes: vec![],
            random: Random::new(seed),
            step: 0.01,
            steps: 0,
            split: Reaction::of(
                &["neutron", "uranium-235"],
                &["barium-141", "krypton-92", "neutron", "neutron", "neutron"],
            ),
            made: 0,
            stray: 0,
            used: 0,
            soaked: 0,
            leaked: 0,
            energy: 0.0,
            recent: vec![],
        }
    }

    pub fn split(&self) -> &Reaction {
        &self.split
    }

    pub fn wide(&self) -> f64 {
        self.size[0] as f64
    }

    pub fn high(&self) -> f64 {
        self.size[1] as f64
    }

    pub fn nucleus(&self, i: usize) -> V3 {
        v3((i % self.size[0]) as f64 + 0.5, (i / self.size[0]) as f64 + 0.5, 0.0)
    }

    pub fn nuclei(&self) -> usize {
        self.ready.len()
    }

    pub fn is_ready(&self, i: usize) -> bool {
        self.ready[i] <= self.steps
    }

    /// Rods stand between columns of nuclei.
    pub fn rod(&self, k: usize) -> f64 {
        ((k + 1) as f64 * self.wide() / (self.rods.len() + 1) as f64).round()
    }

    pub fn place(&self, r: V3) -> Place {
        let inside = |(k, &deep): (usize, &f64)| {
            (r.x - self.rod(k)).abs() < ROD / 2.0 && r.y > self.high() * (1.0 - deep)
        };
        if self.rods.iter().enumerate().any(inside) { Place::Rod } else { Place::Water }
    }

    fn toss(&mut self, r: V3) {
        let angle = self.random.range(0.0, TAU);
        self.neutrons.push(Neutron { r, v: v3(SPEED * cos(angle), SPEED * sin(angle), 0.0) });
    }

    /// A neutron from outside, at this place.
    pub fn add(&mut self, r: V3) {
        self.stray += 1;
        self.toss(r);
    }

    pub fn step(&mut self) {
        self.steps += 1;
        // Now and then one comes by itself, as in any uranium.
        if self.steps.is_multiple_of(80) {
            let (w, h) = (self.wide(), self.high());
            let at = v3(self.random.range(0.0, w), self.random.range(0.0, h), 0.0);
            self.add(at);
        }
        let [thin, taken] = [WATER, DEEP].map(|far| 1.0 - exp(-SPEED * self.step / far));
        let mut splits = vec![];
        let mut left = Vec::with_capacity(self.neutrons.len());
        for mut n in std::mem::take(&mut self.neutrons) {
            n.r += n.v * self.step;
            let (x, y) = (n.r.x, n.r.y);
            if x < 0.0 || y < 0.0 || x >= self.wide() || y >= self.high() {
                self.leaked += 1;
                continue;
            }
            let chance = [thin, taken][usize::from(self.place(n.r) == Place::Rod)];
            if self.random.range(0.0, 1.0) < chance {
                self.soaked += 1;
                continue;
            }
            let i = y as usize * self.size[0] + x as usize;
            if self.is_ready(i) && (self.nucleus(i) - n.r).length() < RADIUS {
                self.ready[i] = self.steps + REST;
                self.used += 1;
                splits.push(self.nucleus(i));
                continue;
            }
            left.push(n);
        }
        self.neutrons = left;
        for r in &splits {
            let out = self.split.happen(0.0, &mut self.random).expect("it gives energy");
            self.energy += out.iter().map(|f| f.kinetic()).sum::<f64>();
            for f in out.iter().filter(|f| f.what.id == "neutron") {
                self.made += 1;
                let flat = v3(f.p.x, f.p.y, 0.0).normalize_or(V3::X);
                // They start outside, and slow down at once, as water makes them.
                self.neutrons.push(Neutron { r: *r + flat * RADIUS, v: flat * SPEED });
            }
            self.flashes.push(Flash { r: *r, step: self.steps });
        }
        let now = self.steps;
        self.flashes.retain(|f| now - f.step < 40);
        if now % 16 == 1 {
            self.recent.push(0);
            if self.recent.len() > 240 {
                self.recent.remove(0);
            }
        }
        if let Some(last) = self.recent.last_mut() {
            *last += splits.len() as u32;
        }
    }

    pub fn neutrons(&self) -> &[Neutron] {
        &self.neutrons
    }

    pub fn flashes(&self) -> &[Flash] {
        &self.flashes
    }

    pub fn recent(&self) -> &[u32] {
        &self.recent
    }

    pub fn step_size(&self) -> f64 {
        self.step
    }

    pub fn step_number(&self) -> u64 {
        self.steps
    }

    /// Neutrons that are unaccounted for. Zero, unless something is wrong.
    pub fn neutron_error(&self) -> i64 {
        let came = self.made + self.stray;
        let went = self.used + self.soaked + self.leaked;
        came as i64 - went as i64 - self.neutrons.len() as i64
    }
}
