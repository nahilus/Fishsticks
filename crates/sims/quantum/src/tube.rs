//! Light knocks electrons out of metal, and a voltage may hold them back.

use fs_core::constants::{ELECTRON_MASS, EV, NATURE};
use fs_core::math::{TAU, sin};
use fs_core::{Random, V3, v3};

/// The least energy that frees an electron, in eV.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metal {
    pub name: &'static str,
    pub frees: f64,
}

/// Work functions as in the usual tables. They depend on how clean the metal is.
pub const METALS: [Metal; 4] = [
    Metal { name: "Caesium", frees: 2.14 },
    Metal { name: "Sodium", frees: 2.46 },
    Metal { name: "Zinc", frees: 4.31 },
    Metal { name: "Copper", frees: 4.70 },
];

#[derive(Clone, Copy, Debug)]
pub struct Freed {
    pub r: V3,
    pub p: V3,
    /// Energy that held it beyond what holds the loosest ones, in joules.
    pub depth: f64,
    /// Energy of the photon that freed it.
    pub photon: f64,
    /// Work done on it so far.
    pub work: f64,
}

/// A photon that arrived: where, when, and whether it freed an electron.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub y: f64,
    pub step: u64,
    pub freed: bool,
}

#[derive(Clone, Debug)]
pub struct Tube {
    pub metal: Metal,
    pub wave: f64,
    /// Photons in a second.
    pub bright: f64,
    /// Of the far plate against the metal. Below zero, it pushes electrons back.
    pub volts: f64,
    pub gap: f64,
    /// Half of the height of the lit part.
    pub lit: f64,
    electrons: Vec<Freed>,
    hits: Vec<Hit>,
    random: Random,
    owed: f64,
    steps: u64,
    step: f64,
    arrived: Vec<u64>,
    /// Worst energy error of any electron so far, as a part of its photon's.
    worst: f64,
    /// Most energy that any had on leaving, and how many left.
    fastest: f64,
    count: u64,
}

impl Tube {
    pub fn new(metal: Metal, wave: f64, seed: u64) -> Self {
        Self {
            metal,
            wave,
            bright: 1.5e9,
            volts: 0.0,
            gap: 0.01,
            lit: 0.002,
            electrons: vec![],
            hits: vec![],
            random: Random::new(seed),
            owed: 0.0,
            steps: 0,
            step: 1e-10,
            arrived: vec![],
            worst: 0.0,
            fastest: 0.0,
            count: 0,
        }
    }

    /// hf, in joules.
    pub fn photon(&self) -> f64 {
        NATURE.h * NATURE.c / self.wave
    }

    /// What the fastest electrons keep, hf − φ, in joules. Below zero, none
    /// come out.
    pub fn left_over(&self) -> f64 {
        self.photon() - self.metal.frees * EV
    }

    /// Forget what was measured, as after a change of the light or the metal.
    pub fn afresh(&mut self) {
        (self.worst, self.fastest, self.count) = (0.0, 0.0, 0);
        self.electrons.clear();
        self.arrived.clear();
    }

    pub fn step(&mut self) {
        self.steps += 1;
        self.owed += self.bright * self.step;
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            self.arrive();
        }
        // Between flat plates the field is even, so these steps are exact.
        let push = NATURE.e * self.volts / self.gap;
        let (dt, m) = (self.step, ELECTRON_MASS);
        for e in &mut self.electrons {
            let old = e.r;
            e.r += (e.p + V3::X * (0.5 * push * dt)) * (dt / m);
            e.p.x += push * dt;
            e.work += push * (e.r.x - old.x);
            let kept = e.p.length_squared() / (2.0 * m) - e.work;
            let spent = self.metal.frees * EV + e.depth;
            self.worst = self.worst.max(((kept + spent) / e.photon - 1.0).abs());
        }
        let (gap, now) = (self.gap, self.steps);
        let arrived = &mut self.arrived;
        self.electrons.retain(|e| {
            if e.r.x >= gap {
                arrived.push(now);
            }
            (0.0..gap).contains(&e.r.x) && e.r.y.abs() < gap
        });
        self.arrived.retain(|s| now - s < 400);
        self.hits.retain(|h| now - h.step < 60);
    }

    fn arrive(&mut self) {
        let y = self.random.range(-self.lit, self.lit);
        // Many are taken in by electrons that sit too deep or lose their energy
        // on the way out. In a real metal, nearly all are.
        let depth = self.random.range(0.0, 2.0) * EV;
        let kept = self.left_over() - depth;
        let freed = kept > 0.0;
        self.hits.push(Hit { y, step: self.steps, freed });
        if !freed {
            return;
        }
        let angle = self.random.range(-0.15, 0.15) * TAU;
        let p = (2.0 * ELECTRON_MASS * kept).sqrt();
        let p = v3(p * fs_core::math::cos(angle), p * sin(angle), 0.0);
        self.electrons.push(Freed { r: v3(0.0, y, 0.0), p, depth, photon: self.photon(), work: 0.0 });
        self.fastest = self.fastest.max(kept);
        self.count += 1;
    }

    pub fn electrons(&self) -> &[Freed] {
        &self.electrons
    }

    pub fn hits(&self) -> &[Hit] {
        &self.hits
    }

    /// Electrons that reach the far plate, in amperes, over the last 40 ns.
    pub fn current(&self) -> f64 {
        self.arrived.len() as f64 * NATURE.e / (400.0 * self.step)
    }

    pub fn worst(&self) -> f64 {
        self.worst
    }

    pub fn fastest(&self) -> f64 {
        self.fastest
    }

    /// How many came out since the light last changed.
    pub fn count(&self) -> u64 {
        self.count
    }

    pub fn step_size(&self) -> f64 {
        self.step
    }

    pub fn step_number(&self) -> u64 {
        self.steps
    }
}
