//! Following the liquid: along a streamline, and between two cross-sections.
//! Everything here is read from pressures and velocities, never from the way
//! the flow was stepped.

use crate::Flow;
use fs_core::{V3, v3};

/// What changes along a streamline, in pascals.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    /// Metres from the lower left corner of the channel. x goes on growing when
    /// the path passes the right end.
    pub points: Vec<V3>,
    /// P + ½ρv² + ρgy at the end, less at the start.
    pub change: f64,
    /// Added by the pump on the way.
    pub pumped: f64,
    /// Taken by viscosity: ∫η∇²v·dl.
    pub rubbed: f64,
    /// Used to speed the liquid up: ∫ρ ∂v/∂t·dl.
    pub hurried: f64,
    /// How much `change` moved during half of the last step. While sound runs
    /// through, that is how blurred it is. In steady flow it is zero.
    pub blur: f64,
    /// Largest ½ρv² on the way.
    pub scale: f64,
}

/// Two cross-sections and what lies between them, per metre of depth.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Between {
    /// Volume and mass that cross each section in a second.
    pub volume: [f64; 2],
    pub mass: [f64; 2],
    /// Mass gained between them in a second.
    pub gathered: f64,
    /// How much the mass and momentum that cross changed during the last step
    /// alone. While sound runs through, that is how blurred they are.
    pub blur: [f64; 2],
    /// Heights of the sections' openings, added up.
    pub open: [f64; 2],
    /// Force by the liquid between them on every solid, beyond what liquid at
    /// rest does.
    pub on_solids: V3,
    /// Momentum that enters by flow and pressure and stress at the sections, and
    /// by the pump and weight in between, per second.
    pub entering: V3,
    /// Momentum gained by the liquid between them, per second.
    pub gained: V3,
}

impl Flow {
    fn wrap(&self, x: i64) -> usize {
        x.rem_euclid(self.n[0] as i64) as usize
    }

    /// Something known at the middle of each cell, at any point, in cells.
    fn at(&self, p: V3, what: impl Fn(usize) -> f64) -> f64 {
        let (x, y) = (p.x - 0.5, p.y - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (a, b) = (x - x0, y - y0);
        let value = |dx: i64, dy: i64| {
            let y = (y0 as i64 + dy).clamp(0, self.n[1] as i64 - 1) as usize;
            what(self.index(self.wrap(x0 as i64 + dx), y))
        };
        (value(0, 0) * (1.0 - a) + value(1, 0) * a) * (1.0 - b)
            + (value(0, 1) * (1.0 - a) + value(1, 1) * a) * b
    }

    /// Velocity at a point, both in metres, relative to the channel.
    pub fn velocity_at(&self, p: V3) -> V3 {
        let q = p / self.cell;
        v3(self.at(q, |i| self.u[i][0]), self.at(q, |i| self.u[i][1]), 0.0) * (self.cell / self.h)
    }

    /// Whether a point is in the liquid.
    pub fn is_liquid(&self, p: V3) -> bool {
        let (x, y) = ((p.x / self.cell).floor() as i64, (p.y / self.cell).floor() as i64);
        (0..self.n[1] as i64).contains(&y) && self.solid[self.index(self.wrap(x), y as usize)] == 0
    }

    /// ∇²u in cells and steps, or zero beside a solid, where it is not known.
    fn bend(&self, i: usize, a: usize) -> Option<f64> {
        let (x, y) = (i % self.n[0], i / self.n[0]);
        if y == 0 || y + 1 == self.n[1] {
            return None;
        }
        let around = [
            self.index(self.wrap(x as i64 + 1), y),
            self.index(self.wrap(x as i64 - 1), y),
            self.index(x, y + 1),
            self.index(x, y - 1),
        ];
        if around.iter().any(|&j| self.solid[j] != 0) {
            return None;
        }
        Some(around.iter().map(|&j| self.u[j][a]).sum::<f64>() - 4.0 * self.u[i][a])
    }

    /// Follow the liquid downstream for `length` metres. It stops early where
    /// the liquid hardly moves or a solid is near.
    ///
    /// `by` is the velocity of whoever measures, relative to the channel. It
    /// enters `change` only: the path is where the liquid goes in the channel.
    pub fn follow(&self, start: V3, length: f64, by: V3) -> Path {
        const STRIDE: f64 = 0.25;
        let speed = |p: V3| v3(self.at(p, |i| self.u[i][0]), self.at(p, |i| self.u[i][1]), 0.0);
        let clear = |p: V3| {
            let (x, y) = ((p.x - 0.5).floor() as i64, (p.y - 0.5).floor() as i64);
            let known = |dx, dy| {
                let y = y + dy;
                (0..self.n[1] as i64).contains(&y)
                    && self.solid[self.index(self.wrap(x + dx), y as usize)] == 0
                    && self.bend(self.index(self.wrap(x + dx), y as usize), 0).is_some()
            };
            known(0, 0) && known(1, 0) && known(0, 1) && known(1, 1)
        };
        // Divided by ρ, what each unit of path adds.
        let nu = self.thickness();
        let terms = |p: V3| {
            let bend = |a: usize| self.at(p, |i| self.bend(i, a).unwrap_or(0.0));
            let late = |a: usize| self.at(p, |i| self.u[i][a] - self.u_before[i][a]);
            let rho = self.at(p, |i| self.rho[i]);
            let pull = self.pull(self.wrap(p.x.floor() as i64))[0];
            (v3(rho * pull, 0.0, 0.0), v3(bend(0), bend(1), 0.0) * nu * rho, v3(late(0), late(1), 0.0) * rho)
        };
        let by = by * (self.h / self.cell);
        let gravity = self.g * self.h * self.h / self.cell;
        // Before and after the last step. Their mean belongs with `hurried`.
        let head = |p: V3| {
            let one = |rho: &[f64], u: &[[f64; 2]]| {
                let rho = self.at(p, |i| rho[i]);
                let u = v3(self.at(p, |i| u[i][0]), self.at(p, |i| u[i][1]), 0.0);
                (rho - 1.0) / 3.0 + 0.5 * rho * (u - by).length_squared() + rho * gravity * p.y
            };
            [one(&self.rho_before, &self.u_before), one(&self.rho, &self.u)]
        };
        let mut p = start / self.cell;
        let mut path = Path { points: vec![start], ..Path::default() };
        if !clear(p) {
            return path;
        }
        let first = head(p);
        let (mut gone, mut pumped, mut rubbed, mut hurried, mut scale) = (0.0, 0.0, 0.0, 0.0, 0.0f64);
        while gone < length / self.cell {
            let Some(way) = speed(p).try_normalize() else { break };
            let middle = p + way * (STRIDE / 2.0);
            let Some(way) = speed(middle).try_normalize() else { break };
            let next = p + way * STRIDE;
            if !clear(next) || !clear(middle) {
                break;
            }
            let (push, rub, late) = terms(middle);
            pumped += push.dot(way) * STRIDE;
            rubbed += rub.dot(way) * STRIDE;
            hurried += late.dot(way) * STRIDE;
            scale = scale.max(0.5 * (speed(middle) - by).length_squared());
            (p, gone) = (next, gone + STRIDE);
            path.points.push(p * self.cell);
        }
        let unit = self.pascal();
        let last = head(p);
        let [was, is] = [last[0] - first[0], last[1] - first[1]];
        path.change = (was + is) / 2.0 * unit;
        path.blur = (is - was).abs() / 2.0 * unit;
        (path.pumped, path.rubbed) = (pumped * unit, rubbed * unit);
        (path.hurried, path.scale) = (hurried * unit, scale * unit);
        path
    }

    /// Compare what crosses two sections, `a` upstream of `b`. Each lies between
    /// its column and the next.
    pub fn between(&self, a: usize, b: usize) -> Between {
        let nu = self.thickness();
        // Halfway through the last step, as what is gained and pushed is.
        let rho = |k: usize| (self.rho[k] + self.rho_before[k]) / 2.0;
        let u = |k: usize, c: usize| (self.u[k][c] + self.u_before[k][c]) / 2.0;
        let mut out = Between::default();
        let mut entering = [0.0f64; 2];
        let mut blur = [[0.0f64; 2]; 2];
        for (side, x) in [a, b].into_iter().enumerate() {
            let sign = if side == 0 { 1.0 } else { -1.0 };
            for y in 0..self.n[1] {
                let (i, j) = (self.index(x, y), self.index(self.wrap(x as i64 + 1), y));
                if self.solid[i] != 0 || self.solid[j] != 0 {
                    continue;
                }
                let mean = |f: &dyn Fn(usize) -> f64| (f(i) + f(j)) / 2.0;
                let flow = mean(&|k| rho(k) * u(k, 0));
                blur[0][side] +=
                    mean(&|k| self.rho[k] * self.u[k][0] - self.rho_before[k] * self.u_before[k][0]);
                blur[1][side] += mean(&|k| self.rho[k] - self.rho_before[k]) / 3.0;
                out.open[side] += self.cell;
                out.volume[side] += mean(&|k| u(k, 0));
                out.mass[side] += flow;
                // Slopes of the velocity. A wall half a cell away is at rest.
                let above = |k: usize, up: bool| {
                    let edge = if up { y + 1 == self.n[1] } else { y == 0 };
                    let next = if edge {
                        k
                    } else if up {
                        k + self.n[0]
                    } else {
                        k - self.n[0]
                    };
                    if edge || self.solid[next] != 0 { -u(k, 0) } else { u(next, 0) }
                };
                let stretch = 2.0 * (u(j, 0) - u(i, 0));
                let shear = mean(&|k| (above(k, true) - above(k, false)) / 2.0) + u(j, 1) - u(i, 1);
                let density = mean(&|k| rho(k));
                let carried = |c: usize| mean(&|k| rho(k) * u(k, 0) * u(k, c));
                entering[0] += sign * ((density - 1.0) / 3.0 + carried(0) - density * nu * stretch);
                entering[1] += sign * (carried(1) - density * nu * shear);
            }
        }
        let (mut gathered, mut gained, mut push) = (0.0, [0.0; 2], [0.0; 2]);
        let mut x = a;
        while x != b {
            x = (x + 1) % self.n[0];
            let pull = self.pull(x);
            for y in 0..self.n[1] {
                let i = self.index(x, y);
                if self.solid[i] != 0 {
                    continue;
                }
                gathered += self.rho[i] - self.rho_before[i];
                for c in 0..2 {
                    let was = self.rho_before[i] * self.u_before[i][c];
                    gained[c] += self.rho[i] * self.u[i][c] - was;
                    entering[c] += self.rho[i] * pull[c];
                }
            }
            (0..2).for_each(|c| push[c] += self.push_at[x][c]);
        }
        let (speed, force) = (self.cell / self.h, self.pascal() * self.cell);
        out.volume = out.volume.map(|v| v * speed * self.cell);
        out.mass = out.mass.map(|m| m * speed * self.cell * self.density);
        let blur = blur.map(|[a, b]| a.abs() + b.abs());
        out.blur = [blur[0] * speed * self.cell * self.density, blur[1] * force];
        out.gathered = gathered * self.density * self.cell * self.cell / self.h;
        out.on_solids = v3(push[0], push[1], 0.0) * force;
        out.entering = v3(entering[0], entering[1], 0.0) * force;
        out.gained = v3(gained[0], gained[1], 0.0) * force;
        out
    }
}
