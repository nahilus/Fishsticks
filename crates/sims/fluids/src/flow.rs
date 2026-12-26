//! A liquid flowing in the plane past walls and objects.
//!
//! Each cell holds nine groups of fluid that hop to the neighbours and collide
//! (the lattice Boltzmann method with two relaxation times). On scales larger
//! than a cell this solves the Navier–Stokes equations for a fluid that can be
//! squeezed a little. Only +, −, × and ÷ are used, so every machine agrees.
//!
//! Inside, lengths are in cells, times in steps, and densities in ρ.

use fs_core::{Approximation, V3, v3};

/// Hops: rest, the four sides, the four corners. Each is followed by its reverse.
const HOP: [[i64; 2]; 9] = [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [-1, -1], [1, -1], [-1, 1]];
const SHARE: [f64; 9] =
    [4.0 / 9.0, 1.0 / 9.0, 1.0 / 9.0, 1.0 / 9.0, 1.0 / 9.0, 1.0 / 36.0, 1.0 / 36.0, 1.0 / 36.0, 1.0 / 36.0];

const fn back(q: usize) -> usize {
    if q == 0 {
        0
    } else if q % 2 == 1 {
        q + 1
    } else {
        q - 1
    }
}

/// Puts still walls exactly half a cell from the last fluid cell.
const WALL_CONSTANT: f64 = 3.0 / 16.0;

/// Pushes the liquid along x within some columns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pump {
    pub from: usize,
    pub to: usize,
    /// Rise in pressure across it, in pascals.
    pub rise: f64,
}

/// Deliberate bugs, to prove that the laws catch them.
#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sabotage {
    /// One column loses a little fluid.
    Leak,
    /// Walls take only half the push.
    SoftWall,
    /// The liquid is a little thicker than it says.
    Thick,
}

#[derive(Clone, Debug)]
pub struct Flow {
    pub(crate) n: [usize; 2],
    /// Metres in a cell, seconds in a step, kg/m³.
    pub(crate) cell: f64,
    pub(crate) h: f64,
    pub(crate) density: f64,
    /// Pa·s.
    pub(crate) viscosity: f64,
    f: Vec<[f64; 9]>,
    next: Vec<[f64; 9]>,
    /// 0 is liquid; anything else is a solid with that number.
    pub(crate) solid: Vec<u8>,
    pub(crate) rho: Vec<f64>,
    pub(crate) u: Vec<[f64; 2]>,
    /// A step earlier.
    pub(crate) rho_before: Vec<f64>,
    pub(crate) u_before: Vec<[f64; 2]>,
    pub(crate) pump: Option<Pump>,
    /// m/s² along −y.
    pub(crate) g: f64,
    /// Push on each solid in the last step.
    push: Vec<[f64; 2]>,
    /// The same by the column of the liquid that pushes, for all solids together,
    /// less what liquid at rest and at its usual density would do.
    pub(crate) push_at: Vec<[f64; 2]>,
    steps: u64,
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<Sabotage>,
}

impl Flow {
    /// A channel of `n` cells that joins up with itself at the left and right
    /// ends, with walls above and below. `h` must keep the liquid well below the
    /// speed cell/h; see `squeeze`.
    pub fn new(n: [usize; 2], cell: f64, density: f64, viscosity: f64, h: f64) -> Self {
        let total = n[0] * n[1];
        Self {
            n,
            cell,
            h,
            density,
            viscosity,
            f: vec![SHARE; total],
            next: vec![SHARE; total],
            solid: vec![0; total],
            rho: vec![1.0; total],
            u: vec![[0.0; 2]; total],
            rho_before: vec![1.0; total],
            u_before: vec![[0.0; 2]; total],
            pump: None,
            g: 0.0,
            push: vec![[0.0; 2]; 256],
            push_at: vec![[0.0; 2]; n[0]],
            steps: 0,
            #[cfg(feature = "sabotage")]
            sabotage: None,
        }
    }

    pub fn size(&self) -> [usize; 2] {
        self.n
    }

    pub fn cell(&self) -> f64 {
        self.cell
    }

    pub fn density(&self) -> f64 {
        self.density
    }

    pub fn viscosity(&self) -> f64 {
        self.viscosity
    }

    pub fn step_size(&self) -> f64 {
        self.h
    }

    pub fn step_number(&self) -> u64 {
        self.steps
    }

    pub fn pump(&self) -> Option<Pump> {
        self.pump
    }

    pub fn set_pump(&mut self, pump: Option<Pump>) {
        self.pump = pump;
    }

    pub fn set_viscosity(&mut self, viscosity: f64) {
        self.viscosity = viscosity;
    }

    pub(crate) fn index(&self, x: usize, y: usize) -> usize {
        y * self.n[0] + x
    }

    pub fn solid(&self, x: usize, y: usize) -> u8 {
        self.solid[self.index(x, y)]
    }

    /// Weight pulls along −y. A liquid at rest begins with the pressure of the
    /// liquid above it, so that no wave runs through it.
    pub fn set_gravity(&mut self, g: f64) {
        self.g = g;
        // P = ρc²/3 in these units, so density falls as e^(−3ay).
        let pull = 3.0 * g * self.h * self.h / self.cell;
        for y in 0..self.n[1] {
            let deep = (self.n[1] as f64) / 2.0 - y as f64 - 0.5;
            let rho = fs_core::math::exp(pull * deep);
            for x in 0..self.n[0] {
                let i = self.index(x, y);
                // Half a step of the pull is still to come.
                let late = 1.5 * g * self.h * self.h / self.cell;
                self.f[i] = std::array::from_fn(|q| SHARE[q] * rho * (1.0 + late * HOP[q][1] as f64));
                self.rho[i] = rho;
            }
        }
    }

    /// Say what is solid: `which` gets the middle of each cell, in metres, and
    /// answers with the number of a solid, or 0. Where a solid has gone, still
    /// liquid takes its place.
    pub fn set_solids(&mut self, which: impl Fn(f64, f64) -> u8) {
        for y in 0..self.n[1] {
            for x in 0..self.n[0] {
                let i = self.index(x, y);
                let now = which((x as f64 + 0.5) * self.cell, (y as f64 + 0.5) * self.cell);
                if (now == 0) != (self.solid[i] == 0) {
                    (self.f[i], self.rho[i], self.u[i]) = (SHARE, 1.0, [0.0; 2]);
                    (self.rho_before[i], self.u_before[i]) = (1.0, [0.0; 2]);
                }
                self.solid[i] = now;
            }
        }
    }

    /// Acceleration by the pump and gravity in one column, in cells per step².
    pub(crate) fn pull(&self, x: usize) -> [f64; 2] {
        let scale = self.h * self.h / self.cell;
        let along = match self.pump {
            Some(p) if (p.from..p.to).contains(&x) => {
                p.rise / (self.density * (p.to - p.from) as f64 * self.cell)
            }
            _ => 0.0,
        };
        [along * scale, -self.g * scale]
    }

    /// Viscosity in cells² per step.
    pub(crate) fn thickness(&self) -> f64 {
        self.viscosity / self.density * self.h / (self.cell * self.cell)
    }

    pub fn step(&mut self) {
        self.rho_before.copy_from_slice(&self.rho);
        self.u_before.copy_from_slice(&self.u);
        self.collide();
        self.hop();
        std::mem::swap(&mut self.f, &mut self.next);
        self.sum_up();
        self.steps += 1;
    }

    pub fn run(&mut self, steps: u64) {
        for _ in 0..steps {
            self.step();
        }
    }

    fn collide(&mut self) {
        #[allow(unused_mut)]
        let mut nu = self.thickness();
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(Sabotage::Thick) {
            nu *= 1.3;
        }
        let even = 1.0 / (3.0 * nu + 0.5);
        let odd = 1.0 / (0.5 + WALL_CONSTANT / (1.0 / even - 0.5));
        let w = self.n[0];
        let pulls: Vec<[f64; 2]> = (0..w).map(|x| self.pull(x)).collect();
        for (i, f) in self.f.iter_mut().enumerate() {
            if self.solid[i] != 0 {
                continue;
            }
            let (rho, [ux, uy], [ax, ay]) = (self.rho[i], self.u[i], pulls[i % w]);
            let still = 1.0 - 1.5 * (ux * ux + uy * uy);
            // Rest.
            let calm = SHARE[0] * rho * still;
            f[0] += even * (calm - f[0]) + (1.0 - even / 2.0) * SHARE[0] * rho * -3.0 * (ax * ux + ay * uy);
            for q in [1, 3, 5, 7] {
                let (ex, ey) = (HOP[q][0] as f64, HOP[q][1] as f64);
                let along = ex * ux + ey * uy;
                let (a, b) = (f[q], f[q + 1]);
                let share = SHARE[q] * rho;
                // What a hop and its reverse have in common, and what not.
                let same = (a + b) / 2.0 - share * (still + 4.5 * along * along);
                let other = (a - b) / 2.0 - share * 3.0 * along;
                let pull = ex * ax + ey * ay;
                let push_same = share * (9.0 * along * pull - 3.0 * (ax * ux + ay * uy));
                let push_other = share * 3.0 * pull;
                let s = -even * same + (1.0 - even / 2.0) * push_same;
                let o = -odd * other + (1.0 - odd / 2.0) * push_other;
                f[q] = a + s + o;
                f[q + 1] = b + s - o;
            }
        }
    }

    /// Every group moves one hop. One that meets a solid comes straight back and
    /// pushes the solid by twice its momentum.
    fn hop(&mut self) {
        let [w, h] = self.n;
        self.push.iter_mut().for_each(|p| *p = [0.0; 2]);
        self.push_at.iter_mut().for_each(|p| *p = [0.0; 2]);
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if self.solid[i] != 0 {
                    continue;
                }
                self.next[i][0] = self.f[i][0];
                for (q, hop) in HOP.iter().enumerate().skip(1) {
                    let nx = match hop[0] {
                        0 => x,
                        1 => {
                            if x + 1 == w {
                                0
                            } else {
                                x + 1
                            }
                        }
                        _ => {
                            if x == 0 {
                                w - 1
                            } else {
                                x - 1
                            }
                        }
                    };
                    let ny = y as i64 + hop[1];
                    let inside = (0..h as i64).contains(&ny);
                    let there = if inside { ny as usize * w + nx } else { 0 };
                    // The channel's own walls count as solid 1.
                    let hit = if inside { self.solid[there] } else { 1 };
                    if hit == 0 {
                        self.next[there][q] = self.f[i][q];
                        continue;
                    }
                    self.next[i][back(q)] = self.f[i][q];
                    #[allow(unused_mut)]
                    let mut push = 2.0 * self.f[i][q];
                    #[cfg(feature = "sabotage")]
                    if self.sabotage == Some(Sabotage::SoftWall) {
                        push *= 0.5;
                    }
                    for a in 0..2 {
                        let p = push * hop[a] as f64;
                        self.push[hit as usize][a] += p;
                        self.push_at[x][a] += p - 2.0 * SHARE[q] * hop[a] as f64;
                    }
                }
                #[cfg(feature = "sabotage")]
                if self.sabotage == Some(Sabotage::Leak) && x == w / 2 {
                    self.next[i][0] *= 0.98;
                }
            }
        }
    }

    fn sum_up(&mut self) {
        let w = self.n[0];
        let pulls: Vec<[f64; 2]> = (0..w).map(|x| self.pull(x)).collect();
        for (i, f) in self.f.iter().enumerate() {
            if self.solid[i] != 0 {
                continue;
            }
            let rho: f64 = f.iter().sum();
            let px = f[1] - f[2] + f[5] - f[6] + f[7] - f[8];
            let py = f[3] - f[4] + f[5] - f[6] - f[7] + f[8];
            let [ax, ay] = pulls[i % w];
            self.rho[i] = rho;
            self.u[i] = [px / rho + ax / 2.0, py / rho + ay / 2.0];
        }
    }

    // ---- what can be read, in SI units

    /// Pressure in a unit of the store, in Pa.
    pub(crate) fn pascal(&self) -> f64 {
        self.density * self.cell * self.cell / (self.h * self.h)
    }

    /// Pressure in a cell above that of liquid at its usual density.
    pub fn pressure(&self, x: usize, y: usize) -> f64 {
        (self.rho[self.index(x, y)] - 1.0) / 3.0 * self.pascal()
    }

    /// Relative to the channel.
    pub fn velocity(&self, x: usize, y: usize) -> V3 {
        let [a, b] = self.u[self.index(x, y)];
        v3(a, b, 0.0) * (self.cell / self.h)
    }

    /// Force on a solid by its number, per metre of depth. 1 is the channel.
    pub fn force_on(&self, solid: u8) -> V3 {
        let [x, y] = self.push[solid as usize];
        v3(x, y, 0.0) * (self.pascal() * self.cell)
    }

    /// Mass of liquid per metre of depth.
    pub fn mass(&self) -> f64 {
        let liquid = self.rho.iter().zip(&self.solid).filter(|(_, s)| **s == 0);
        liquid.map(|(r, _)| r).sum::<f64>() * self.density * self.cell * self.cell
    }

    /// Fastest speed anywhere, in m/s.
    pub fn fastest(&self) -> f64 {
        let square = |u: &[f64; 2]| u[0] * u[0] + u[1] * u[1];
        self.u.iter().map(square).fold(0.0, f64::max).sqrt() * self.cell / self.h
    }

    /// The liquid can be squeezed a little, unlike in the usual equations.
    pub fn squeeze(&self) -> Approximation {
        let mach2 = 3.0 * (self.fastest() * self.h / self.cell) * (self.fastest() * self.h / self.cell);
        let weight = 3.0 * self.g * self.h * self.h / self.cell * self.n[1] as f64;
        Approximation::new("Slightly squeezable liquid", "A liquid of constant density", mach2 + weight / 2.0)
    }

    /// A digest of every bit that the next step reads.
    pub fn digest(&self) -> u64 {
        let mut d = 0xcbf2_9ce4_8422_2325u64;
        for x in self.f.iter().flatten() {
            d = (d ^ x.to_bits()).wrapping_mul(0x0100_0000_01b3).rotate_left(23);
        }
        d
    }
}
