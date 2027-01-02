//! What is in a flat room full of air. It says nothing about a grid, so the
//! processor and the graphics card can each solve it on their own.

use crate::swing;
use fs_core::math::PI;
use fs_core::{V3, v3};

/// Still air. The room itself is what everything is relative to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// Bulk modulus for quick changes, γP, in Pa (section 16.7).
    pub bulk: f64,
    pub density: f64,
}

impl Air {
    /// At 20 °C and one atmosphere.
    pub const USUAL: Self = Self { bulk: 1.4 * 101_325.0, density: 1.204 };

    pub fn speed(&self) -> f64 {
        (self.bulk / self.density).sqrt()
    }
}

/// Swells and shrinks, so that air flows out and in all around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speaker {
    /// Where it is at t = 0.
    pub start: V3,
    /// Relative to the air.
    pub velocity: V3,
    pub frequency: f64,
    /// When it starts.
    pub begin: f64,
    /// Largest volume that it gives out in a second, for each metre of height.
    pub flow: f64,
    pub radius: f64,
}

impl Speaker {
    pub fn at(&self, t: f64) -> V3 {
        self.start + self.velocity * t
    }

    pub fn flow_at(&self, t: f64) -> f64 {
        self.flow * swing(self.frequency, t - self.begin)
    }

    /// Another frequency from time t on, without a jump.
    pub fn tuned(self, frequency: f64, t: f64) -> Self {
        Self { frequency, begin: t - (t - self.begin) * self.frequency / frequency, ..self }
    }

    /// Put somewhere at time t, moving on with this velocity.
    pub fn put(self, at: V3, velocity: V3, t: f64) -> Self {
        Self { start: at - velocity * t, velocity, ..self }
    }

    /// Flow for each square metre at a distance from the middle, as a part of
    /// the whole: a smooth bump.
    pub fn spread(&self, r: V3, t: f64) -> f64 {
        let q = 1.0 - (r - self.at(t)).length_squared() / (self.radius * self.radius);
        if q > 0.0 { 3.0 / (PI * self.radius * self.radius) * q * q } else { 0.0 }
    }
}

/// A hard wall from `a` to `b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub a: V3,
    pub b: V3,
    pub thick: f64,
}

impl Wall {
    pub fn away(&self, r: V3) -> f64 {
        let along = self.b - self.a;
        let part = if along == V3::ZERO { 0.0 } else { (r - self.a).dot(along) / along.length_squared() };
        (r - self.a - along * part.clamp(0.0, 1.0)).length()
    }
}

/// A round pocket of air at the same pressure but another temperature. Its
/// density changes and γP does not, so sound goes √(T/T₀) times as fast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pocket {
    pub at: V3,
    pub radius: f64,
    /// Temperature over that of the room, both in kelvin.
    pub warmth: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    /// Width and depth. The room reaches from −size/2 to size/2.
    pub size: [f64; 2],
    pub air: Air,
    /// The room has hard walls all around. Without them the air goes on.
    pub closed: bool,
    pub speakers: Vec<Speaker>,
    pub walls: Vec<Wall>,
    pub pockets: Vec<Pocket>,
}

/// Hottest pocket that the step size allows, with a little to spare.
pub const HOTTEST: f64 = 1.9;
/// Part of a cell that a wave in ordinary air crosses in a step.
pub const COURANT: f64 = 0.5;
/// Without outer walls, the last part of the grid takes in what reaches it.
/// It is this wide, as a part of the shorter side.
const SPONGE: f64 = 0.15;

impl Room {
    pub fn empty(size: [f64; 2]) -> Self {
        Self { size, air: Air::USUAL, closed: false, speakers: vec![], walls: vec![], pockets: vec![] }
    }

    /// Density of ordinary air over the density here. Nothing flows in a wall.
    pub fn lightness(&self, r: V3) -> f64 {
        if self.walls.iter().any(|w| w.away(r) <= w.thick / 2.0) {
            return 0.0;
        }
        let pocket = self.pockets.iter().rev().find(|p| (r - p.at).length() <= p.radius);
        pocket.map_or(1.0, |p| p.warmth.clamp(0.1, HOTTEST))
    }

    /// Width of the edge that takes in sound.
    pub fn sponge(&self) -> f64 {
        if self.closed { 0.0 } else { SPONGE * self.size[0].min(self.size[1]) }
    }

    /// How quickly the edge damps the air here, in 1/s. It sets in gently, since
    /// a sudden change would throw sound back.
    pub fn damping(&self, r: V3) -> f64 {
        let wide = self.sponge();
        if wide == 0.0 {
            return 0.0;
        }
        let gap = (self.size[0] / 2.0 - r.x.abs()).min(self.size[1] / 2.0 - r.y.abs());
        let deep = (1.0 - gap / wide).clamp(0.0, 1.0);
        // Chosen by trial: more or less than this sends more back.
        12.0 * self.air.speed() / wide * deep * deep
    }

    /// Middle of a cell, counted from the lower left.
    pub fn middle(&self, dx: f64, i: usize, j: usize) -> V3 {
        v3((i as f64 + 0.5) * dx - self.size[0] / 2.0, (j as f64 + 0.5) * dx - self.size[1] / 2.0, 0.0)
    }
}
