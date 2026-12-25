//! Sound in a flat room, solved on a grid of square cells.
//!
//! The unknown is ψ, with pressure change −∂ψ/∂t and air velocity ∇ψ/ρ. Then
//! Newton's second law holds by itself, and the rest is
//! (1/γP) ∂²ψ/∂t² = ∇·(∇ψ/ρ) − flow from the speakers.
//! Energies are for a layer of air one metre high.

use crate::Tally;
use crate::ear::Ear;
use crate::room::{COURANT, Room};
use fs_core::V3;
use fs_core::math::{PI, asin, exp, expm1, sin};
use std::sync::Arc;

/// The room as the grid sees it.
#[derive(Clone, Debug, PartialEq)]
struct Grid {
    /// 1/ρ between a cell and the next one to the right, and above.
    right: Vec<f64>,
    up: Vec<f64>,
    /// Cells that damp, with what half a step leaves of `rate`, and what it
    /// takes from its square.
    soft: Vec<(usize, f64, f64)>,
    solid: Vec<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    room: Arc<Room>,
    grid: Arc<Grid>,
    nx: usize,
    ny: usize,
    dx: f64,
    h: f64,
    step: u64,
    psi: Vec<f64>,
    /// ∂ψ/∂t, less than zero where the pressure is higher.
    rate: Vec<f64>,
    /// ∂²ψ/∂t², less what the speakers add.
    pull: Vec<f64>,
    pub ears: Vec<Ear>,
    pub tally: Tally,
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<crate::Sabotage>,
}

impl Sheet {
    /// `nx` cells along the first side, and as many as fit along the second.
    pub fn new(room: Room, nx: usize) -> Self {
        let dx = room.size[0] / nx as f64;
        let ny = (room.size[1] / dx).round() as usize;
        let h = COURANT * dx / room.air.speed();
        let grid = Arc::new(Grid::new(&room, dx, h, nx, ny));
        let zero = vec![0.0; nx * ny];
        Self {
            room: Arc::new(room),
            grid,
            nx,
            ny,
            dx,
            h,
            step: 0,
            psi: zero.clone(),
            rate: zero.clone(),
            pull: zero,
            ears: vec![],
            tally: Tally::default(),
            #[cfg(feature = "sabotage")]
            sabotage: None,
        }
    }

    pub fn room(&self) -> &Arc<Room> {
        &self.room
    }

    /// Change what is in the room by hand, while the sound goes on. Sound inside
    /// a new wall is gone.
    pub fn change(&mut self, change: impl FnOnce(&mut Room)) {
        let old = self.room.clone();
        change(Arc::make_mut(&mut self.room));
        self.listen_anew();
        let room = &self.room;
        if (old.closed, &old.walls, &old.pockets) == (room.closed, &room.walls, &room.pockets) {
            return;
        }
        self.grid = Arc::new(Grid::new(room, self.dx, self.h, self.nx, self.ny));
        for i in (0..self.psi.len()).filter(|&i| self.grid.solid[i]) {
            (self.psi[i], self.rate[i]) = (0.0, 0.0);
        }
        self.feel();
    }

    /// Begin with a pressure change and no wind.
    pub fn pressed(mut self, pressure: impl Fn(V3) -> f64) -> Self {
        for j in 0..self.ny {
            for i in 0..self.nx {
                let c = j * self.nx + i;
                if !self.grid.solid[c] {
                    self.rate[c] = -pressure(self.room.middle(self.dx, i, j));
                }
            }
        }
        self
    }

    // ---- reading

    pub fn cells(&self) -> [usize; 2] {
        [self.nx, self.ny]
    }

    pub fn dx(&self) -> f64 {
        self.dx
    }

    pub fn time(&self) -> f64 {
        self.step as f64 * self.h
    }

    pub fn step_size(&self) -> f64 {
        self.h
    }

    pub fn step_number(&self) -> u64 {
        self.step
    }

    pub fn is_solid(&self, cell: usize) -> bool {
        self.grid.solid[cell]
    }

    /// Pressure change in a cell, in pascals. Cells go row by row from the lower
    /// left.
    pub fn pressure(&self, cell: usize) -> f64 {
        -self.rate[cell]
    }

    pub fn psi(&self) -> &[f64] {
        &self.psi
    }

    /// Pressure change at a place, between the cells around it.
    pub fn pressure_at(&self, r: V3) -> f64 {
        let x = (r.x + self.room.size[0] / 2.0) / self.dx - 0.5;
        let y = (r.y + self.room.size[1] / 2.0) / self.dx - 0.5;
        if x < 0.0 || y < 0.0 || x >= (self.nx - 1) as f64 || y >= (self.ny - 1) as f64 {
            return 0.0;
        }
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f64, y - j as f64);
        let p = |i: usize, j: usize| self.pressure(j * self.nx + i);
        let low = p(i, j) * (1.0 - fx) + p(i + 1, j) * fx;
        let high = p(i, j + 1) * (1.0 - fx) + p(i + 1, j + 1) * fx;
        low * (1.0 - fy) + high * fy
    }

    /// Kinetic energy of the air, ½ρu², and energy stored by squeezing it,
    /// ½(ΔP)²/γP.
    pub fn energy(&self) -> (f64, f64) {
        let area = self.dx * self.dx;
        let stored: f64 = self.rate.iter().map(|r| r * r).sum();
        let mut moving = 0.0;
        self.links(|c, n, light| {
            let d = self.psi[n] - self.psi[c];
            moving += light * d * d;
        });
        (0.5 * moving, 0.5 * area * stored / self.room.air.bulk)
    }

    /// How far the energy may be off because time goes in steps, as for `Line`.
    pub fn energy_doubt(&self) -> f64 {
        let mut a = 0.0;
        self.links(|c, n, light| {
            let d = self.rate[n] - self.rate[c];
            a += light * d * d;
        });
        let area = self.dx * self.dx / self.room.air.bulk;
        let b: f64 = self.pull.iter().map(|f| f * f * area).sum();
        self.h * self.h * (a / 12.0 + b / 24.0)
    }

    fn links(&self, mut each: impl FnMut(usize, usize, f64)) {
        for j in 0..self.ny {
            for i in 0..self.nx {
                let c = j * self.nx + i;
                if i + 1 < self.nx {
                    each(c, c + 1, self.grid.right[c]);
                }
                if j + 1 < self.ny {
                    each(c, c + self.nx, self.grid.up[c]);
                }
            }
        }
    }

    /// The same room with only what `keep` leaves in it, from silence.
    pub fn quiet(&self, keep: impl FnOnce(&mut Room)) -> Self {
        let mut other = self.clone();
        other.psi.fill(0.0);
        other.rate.fill(0.0);
        other.pull.fill(0.0);
        other.ears.clear();
        other.change(keep);
        other
    }

    /// Speed of waves of this frequency along a row of the grid, over their true
    /// speed. Along a diagonal the lag is smaller.
    pub fn grid_lag(&self, frequency: f64) -> f64 {
        let v = self.room.air.speed();
        let k = 2.0 / self.dx * asin(sin(PI * frequency * self.h) / COURANT);
        2.0 * PI * frequency / (k * v)
    }

    // ---- stepping

    pub fn step(&mut self) {
        self.damp();
        self.kick(false);
        for (y, r) in self.psi.iter_mut().zip(&self.rate) {
            *y += self.h * r;
        }
        self.step += 1;
        self.feel();
        self.kick(true);
        self.damp();
        let t = self.time();
        for e in 0..self.ears.len() {
            let heard = self.pressure_at(self.ears[e].at(t));
            self.ears[e].hear(t, heard);
        }
    }

    fn feel(&mut self) {
        let (nx, grid) = (self.nx, &self.grid);
        #[allow(unused_mut)]
        let mut stiff = self.room.air.bulk / (self.dx * self.dx);
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(crate::Sabotage::WrongPull) {
            stiff *= 1.1;
        }
        let psi = &self.psi;
        // One row at a time, so that the compiler can do several cells at once.
        for (j, row) in self.pull.chunks_exact_mut(nx).enumerate() {
            let c = j * nx;
            let here = &psi[c..c + nx];
            let right = &grid.right[c..c + nx];
            row.fill(0.0);
            for i in 0..nx - 1 {
                let flow = right[i] * (here[i + 1] - here[i]);
                row[i] += flow;
                row[i + 1] -= flow;
            }
            if c + 2 * nx <= psi.len() {
                let (above, up) = (&psi[c + nx..c + 2 * nx], &grid.up[c..c + nx]);
                for i in 0..nx {
                    row[i] += up[i] * (above[i] - here[i]);
                }
            }
            if j > 0 {
                let (below, up) = (&psi[c - nx..c], &grid.up[c - nx..c]);
                for i in 0..nx {
                    row[i] -= up[i] * (here[i] - below[i]);
                }
            }
            row.iter_mut().for_each(|f| *f *= stiff);
            #[cfg(feature = "sabotage")]
            if self.sabotage == Some(crate::Sabotage::Uneven) {
                row.iter_mut().zip(here).for_each(|(f, y)| *f += stiff * 0.5 * y * y);
            }
        }
    }

    fn kick(&mut self, at_end: bool) {
        let half = self.h / 2.0;
        // The speaker's work: the pressure it works against times the air it
        // gives. The pressure in the middle of the step moves ψ, so that is used.
        if at_end {
            self.speak(|s, c, flow| s.tally.work.add(-s.rate[c] * flow * half * s.dx * s.dx));
        }
        for (r, f) in self.rate.iter_mut().zip(&self.pull) {
            *r += half * f;
        }
        let bulk = self.room.air.bulk;
        self.speak(|s, c, flow| s.rate[c] -= half * bulk * flow);
        if !at_end {
            self.speak(|s, c, flow| s.tally.work.add(-s.rate[c] * flow * half * s.dx * s.dx));
        }
    }

    /// Visit the cells under each speaker, with its flow per area there.
    fn speak(&mut self, mut each: impl FnMut(&mut Self, usize, f64)) {
        let room = self.room.clone();
        #[allow(unused_mut)]
        let mut t = self.time();
        for s in &room.speakers {
            let flow = s.flow_at(t);
            #[cfg(feature = "sabotage")]
            if self.sabotage == Some(crate::Sabotage::StuckSource) {
                t = 0.0;
            }
            if flow == 0.0 {
                continue;
            }
            let at = s.at(t);
            let range = |x: f64, size: f64, n: usize| {
                let low = ((x - s.radius + size / 2.0) / self.dx).max(0.0) as usize;
                let high = ((x + s.radius + size / 2.0) / self.dx + 1.0).max(0.0) as usize;
                low..high.min(n)
            };
            let (across, along) = (range(at.x, room.size[0], self.nx), range(at.y, room.size[1], self.ny));
            for j in along {
                for i in across.clone() {
                    let (c, part) = (j * self.nx + i, s.spread(room.middle(self.dx, i, j), t));
                    if part > 0.0 && !self.grid.solid[c] {
                        each(self, c, flow * part);
                    }
                }
            }
        }
    }

    /// Half a step in the edge that takes in sound.
    fn damp(&mut self) {
        let mut loss = 0.0;
        for &(c, left, taken) in &self.grid.soft {
            loss += self.rate[c] * self.rate[c] * taken;
            self.rate[c] *= left;
        }
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(crate::Sabotage::LostHeat) {
            return;
        }
        self.tally.out.add(0.5 * loss * self.dx * self.dx / self.room.air.bulk);
    }

    /// Place a listener, here at t = 0 and with this velocity relative to the
    /// air.
    pub fn listen(&mut self, at: V3, velocity: V3) {
        self.ears.push(Ear::new(at, velocity));
        self.listen_anew();
    }

    /// Forget what the ears heard. With one speaker, they wait until its sound
    /// from now on can have reached them.
    pub fn listen_anew(&mut self) {
        let (t, v) = (self.time(), self.room.air.speed());
        for e in &mut self.ears {
            *e = Ear::new(e.start, e.velocity);
            if let [s] = self.room.speakers.as_slice() {
                let (gap, u) = (e.at(t) - s.at(t), e.velocity);
                let (a, b) = (v * v - u.length_squared(), gap.dot(u));
                let wait = (b + (b * b + a * gap.length_squared()).sqrt()) / a;
                e.from = if a > 0.0 { t + wait } else { f64::INFINITY };
            }
        }
    }

    pub fn digest(&self) -> u64 {
        digest(self.psi.iter().chain(&self.rate))
    }
}

impl Grid {
    fn new(room: &Room, dx: f64, h: f64, nx: usize, ny: usize) -> Self {
        let light: Vec<f64> = (0..nx * ny)
            .map(|c| room.lightness(room.middle(dx, c % nx, c / nx)) / room.air.density)
            .collect();
        // Between two cells the resistances of the two halves add.
        let link = |a: f64, b: f64| if a * b > 0.0 { 2.0 * a * b / (a + b) } else { 0.0 };
        let right = |c: usize| if c % nx + 1 < nx { link(light[c], light[c + 1]) } else { 0.0 };
        let up = |c: usize| if c + nx < nx * ny { link(light[c], light[c + nx]) } else { 0.0 };
        let soft = |c: usize| {
            let rate = room.damping(room.middle(dx, c % nx, c / nx));
            (rate > 0.0).then(|| (c, exp(-rate * h / 2.0), -expm1(-rate * h)))
        };
        Self {
            right: (0..nx * ny).map(right).collect(),
            up: (0..nx * ny).map(up).collect(),
            soft: (0..nx * ny).filter_map(soft).collect(),
            solid: light.iter().map(|l| *l == 0.0).collect(),
        }
    }
}

/// Mixes every bit (FNV-1a over whole words).
pub(crate) fn digest<'a>(values: impl Iterator<Item = &'a f64>) -> u64 {
    let mix = |hash: u64, v: &f64| {
        let mixed = (hash ^ v.to_bits()).wrapping_mul(0x0000_0100_0000_01b3);
        mixed ^ (mixed >> 29)
    };
    values.fold(0xcbf2_9ce4_8422_2325, mix)
}
