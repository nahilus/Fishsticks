//! Maxwell's equations on a grid of cubes, with nothing left out but what is
//! smaller than a cube. Yee's method: each part of E sits in the middle of an
//! edge and each part of B in the middle of a face, so that charge and the
//! absence of magnetic charge are kept to rounding. Book section 33.2.
//!
//! Everything is measured by the box itself, from its lowest corner.

use crate::lab::Nature;
use fs_core::math::{PI, TAU, atan2, cos, exp, sin};
use fs_core::spacetime::gamma_of_speed;
use fs_core::{Spacetime, Sum, V3, VecSum, v3};
use serde::{Deserialize, Serialize};

/// What happens at the sides of the box.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Edge {
    /// What leaves on one side comes in on the other.
    Repeats,
    /// Walls of perfect metal, which reflect.
    Metal,
    /// A layer this many cells thick soaks up what reaches it.
    Fades(usize),
}

/// A soft ball of charge, which moves by the forces on it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cloud {
    pub charge: f64,
    pub mass: f64,
    /// Standard deviation of its Gaussian shape.
    pub width: f64,
    at: V3,
    p: V3,
}

impl Cloud {
    pub fn new(charge: f64, mass: f64, width: f64, at: V3) -> Self {
        Self { charge, mass, width, at, p: V3::ZERO }
    }

    pub fn at(&self) -> V3 {
        self.at
    }

    pub fn momentum(&self) -> V3 {
        self.p
    }
}

/// Charge driven up and down in a soft ball: a small antenna (section 33.6).
/// Its dipole moment is `peak` sin(`omega` t), after a gentle start.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Antenna {
    pub at: V3,
    pub axis: V3,
    pub width: f64,
    /// In coulomb metres.
    pub peak: f64,
    pub omega: f64,
}

/// A box of whole cells, from `low` up to but not including `high`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub low: [usize; 3],
    pub high: [usize; 3],
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Tally {
    /// Energy in fields and clouds at the start.
    start: f64,
    momentum: V3,
    /// Energy that drivers put in.
    driven: Sum,
    /// Energy soaked up at the sides.
    soaked: Sum,
    /// Work done on clouds, from q u·E.
    work: Sum,
    /// Impulse on clouds, from q(E + u × B).
    impulse: VecSum,
    /// Energy that has moved, whichever way.
    traffic: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Grid {
    nature: Nature,
    n: [usize; 3],
    /// Side of a cell.
    d: f64,
    h: f64,
    step: u64,
    e: [Vec<f64>; 3],
    b: [Vec<f64>; 3],
    /// Current in the last step: part, cell and amount per area.
    j: Vec<(usize, usize, f64)>,
    edge: Edge,
    clouds: Vec<Cloud>,
    antennas: Vec<Antenna>,
    tally: Tally,
    /// Adds a false source of B, for the tests to catch.
    #[cfg(feature = "sabotage")]
    #[serde(skip)]
    pub sabotage: bool,
}

/// out += k ∂f/∂(axis), between neighbours, forwards or backwards.
fn slope(n: [usize; 3], f: &[f64], out: &mut [f64], axis: usize, forward: bool, k: f64) {
    let [nx, ny, nz] = n;
    if axis == 0 {
        for (f, out) in f.chunks_exact(nx).zip(out.chunks_exact_mut(nx)) {
            if forward {
                for (o, w) in out.iter_mut().zip(f.windows(2)) {
                    *o += k * (w[1] - w[0]);
                }
                out[nx - 1] += k * (f[0] - f[nx - 1]);
            } else {
                for (o, w) in out[1..].iter_mut().zip(f.windows(2)) {
                    *o += k * (w[1] - w[0]);
                }
                out[0] += k * (f[0] - f[nx - 1]);
            }
        }
        return;
    }
    for z in 0..nz {
        for y in 0..ny {
            let (count, at) = if axis == 1 { (ny, y) } else { (nz, z) };
            let next = if forward { (at + 1) % count } else { (at + count - 1) % count };
            let other = if axis == 1 { nx * (next + ny * z) } else { nx * (y + ny * next) };
            let row = nx * (y + ny * z);
            let (here, there) = (&f[row..row + nx], &f[other..other + nx]);
            let sign = if forward { k } else { -k };
            for ((o, a), b) in out[row..row + nx].iter_mut().zip(here).zip(there) {
                *o += sign * (b - a);
            }
        }
    }
}

/// out += k curl f
fn curl(n: [usize; 3], f: &[Vec<f64>; 3], out: &mut [Vec<f64>; 3], forward: bool, k: f64) {
    for (a, out) in out.iter_mut().enumerate() {
        let (b, c) = ((a + 1) % 3, (a + 2) % 3);
        slope(n, &f[c], out, b, forward, k);
        slope(n, &f[b], out, c, forward, -k);
    }
}

impl Grid {
    /// Cells of side `d`. The step is what stability allows, times `pace`, which
    /// must be below 1: light crosses less than a cell.
    pub fn new(n: [usize; 3], d: f64, edge: Edge, pace: f64) -> Self {
        assert!(pace > 0.0 && pace < 1.0);
        let nature = Nature::default();
        let cells = n[0] * n[1] * n[2];
        let blank = || [vec![0.0; cells], vec![0.0; cells], vec![0.0; cells]];
        Self {
            nature,
            n,
            d,
            h: pace * d / (nature.c * 3f64.sqrt()),
            step: 0,
            e: blank(),
            b: blank(),
            j: vec![],
            edge,
            clouds: vec![],
            antennas: vec![],
            tally: Tally::default(),
            #[cfg(feature = "sabotage")]
            sabotage: false,
        }
    }

    fn open_books(&mut self) {
        let start = self.field_energy() + self.kinetic();
        self.tally = Tally { start, momentum: self.momentum(), ..Tally::default() };
    }

    /// Charge must add up to zero at each place, for the field starts without any.
    pub fn add_pair(&mut self, one: Cloud, other: Cloud) {
        assert!(one.at == other.at && one.width == other.width && one.charge == -other.charge);
        self.clouds.extend([one, other]);
        self.open_books();
    }

    pub fn add_antenna(&mut self, antenna: Antenna) {
        self.antennas.push(antenna);
        self.open_books();
    }

    pub fn antennas(&self) -> &[Antenna] {
        &self.antennas
    }

    /// Swing or move the antennas otherwise. The books start again.
    pub fn alter_antenna(&mut self, i: usize, to: Antenna) {
        self.antennas[i] = to;
        self.open_books();
    }

    pub fn clouds(&self) -> &[Cloud] {
        &self.clouds
    }

    /// Add a flat pulse of light that travels along `way` (0, 1 or 2 for x, y or
    /// z), with E along the next axis: E = `peak` · Gaussian · cos k(s − `centre`).
    pub fn add_pulse(&mut self, way: usize, centre: f64, width: f64, k: f64, peak: f64) {
        self.flash(way, 1.0, centre, width, k, peak);
    }

    /// The same, but it travels against the axis if `sign` is −1.
    pub fn flash(&mut self, way: usize, sign: f64, centre: f64, width: f64, k: f64, peak: f64) {
        let c = self.nature.c;
        let shape = |s: f64| {
            let away = (s - centre) / width;
            exp(-0.5 * away * away) * cos(k * (s - centre))
        };
        let (e, b) = ((way + 1) % 3, (way + 2) % 3);
        for i in 0..self.e[0].len() {
            let s = self.cell(i)[way] as f64 * self.d;
            self.e[e][i] += peak * shape(s);
            self.b[b][i] += sign * peak / c * shape(s + self.d / 2.0);
        }
        self.open_books();
    }

    fn cell(&self, i: usize) -> [usize; 3] {
        [i % self.n[0], i / self.n[0] % self.n[1], i / (self.n[0] * self.n[1])]
    }

    fn index(&self, c: [usize; 3]) -> usize {
        c[0] % self.n[0] + self.n[0] * (c[1] % self.n[1] + self.n[1] * (c[2] % self.n[2]))
    }

    pub fn cells(&self) -> [usize; 3] {
        self.n
    }

    pub fn side(&self) -> f64 {
        self.d
    }

    pub fn size(&self) -> V3 {
        v3(self.n[0] as f64, self.n[1] as f64, self.n[2] as f64) * self.d
    }

    pub fn step_size(&self) -> f64 {
        self.h
    }

    pub fn step_number(&self) -> u64 {
        self.step
    }

    pub fn time(&self) -> f64 {
        self.step as f64 * self.h
    }

    pub fn nature(&self) -> Nature {
        self.nature
    }

    pub fn edge(&self) -> Edge {
        self.edge
    }

    /// Visit the places of part `a` of E (or of B) that a soft ball covers, with
    /// the share of the ball per volume there. The shares add up to exactly one.
    fn cover(&self, at: V3, width: f64, a: usize, magnetic: bool, mut visit: impl FnMut(usize, f64)) {
        let reach = (4.5 * width / self.d).ceil() as i64;
        let mut weights: [Vec<(usize, f64)>; 3] = Default::default();
        for (axis, list) in weights.iter_mut().enumerate() {
            let n = self.n[axis] as i64;
            // Along its own axis E sits half a cell on; B does so across it.
            let shift = if (axis == a) != magnetic { 0.5 } else { 0.0 };
            let place = at[axis] / self.d - shift;
            let middle = place.round() as i64;
            let mut whole = 0.0;
            for i in middle - reach..=middle + reach {
                let away = (i as f64 - place) * self.d / width;
                let w = exp(-0.5 * away * away);
                whole += w;
                list.push((i.rem_euclid(n) as usize, w));
            }
            list.iter_mut().for_each(|w| w.1 /= whole * self.d);
        }
        for &(z, wz) in &weights[2] {
            for &(y, wy) in &weights[1] {
                for &(x, wx) in &weights[0] {
                    visit(self.index([x, y, z]), wx * wy * wz);
                }
            }
        }
    }

    /// E and B averaged over a soft ball.
    fn felt(&self, at: V3, width: f64) -> (V3, V3) {
        let volume = self.d * self.d * self.d;
        let (mut e, mut b) = (V3::ZERO, V3::ZERO);
        for a in 0..3 {
            self.cover(at, width, a, false, |i, w| e[a] += w * volume * self.e[a][i]);
            self.cover(at, width, a, true, |i, w| b[a] += w * volume * self.b[a][i]);
        }
        (e, b)
    }

    fn space(&self) -> Spacetime {
        Spacetime::Minkowski { c: self.nature.c }
    }

    pub fn run(&mut self, steps: u64) {
        for _ in 0..steps {
            self.step();
        }
    }

    pub fn step(&mut self) {
        let (h, n) = (self.h, self.n);
        self.push_clouds(h / 2.0);
        let mut e = std::mem::take(&mut self.e);
        let mut b = std::mem::take(&mut self.b);
        curl(n, &e, &mut b, true, -h / 2.0 / self.d);
        #[cfg(feature = "sabotage")]
        if self.sabotage {
            b[0][n[0] / 2] += h * self.nature.c * 1e-3;
        }
        // The current in the middle of the step.
        self.j.clear();
        let space = self.space();
        let mut j = vec![];
        for q in &mut self.clouds {
            q.at += space.velocity(q.p, q.mass) * (h / 2.0);
        }
        for q in &self.clouds {
            let u = space.velocity(q.p, q.mass);
            for a in 0..3 {
                self.cover(q.at, q.width, a, false, |i, w| j.push((a, i, q.charge * u[a] * w)));
            }
        }
        let own = j.len();
        let time = self.time() + h / 2.0;
        for s in &self.antennas {
            let start = (time * s.omega / TAU).min(1.0);
            let gentle = start * start * (3.0 - 2.0 * start);
            let flow = s.axis.normalize() * (s.peak * s.omega * cos(s.omega * time) * gentle);
            for a in (0..3).filter(|&a| flow[a] != 0.0) {
                self.cover(s.at, s.width, a, false, |i, w| j.push((a, i, flow[a] * w)));
            }
        }
        let volume = self.d * self.d * self.d;
        let work = |e: &[Vec<f64>; 3], part: &[(usize, usize, f64)]| -> f64 {
            part.iter().map(|&(a, i, j)| j * e[a][i]).sum::<f64>() * volume * h / 2.0
        };
        let (mut given, mut done) = (work(&e, &j[own..]), work(&e, &j[..own]));
        curl(n, &b, &mut e, false, h * self.nature.c * self.nature.c / self.d);
        for &(a, i, flow) in &j {
            e[a][i] -= h * flow / self.nature.epsilon;
        }
        given += work(&e, &j[own..]);
        done += work(&e, &j[..own]);
        self.tally.driven.add(-given);
        self.tally.work.add(done);
        self.tally.traffic += given.abs() + done.abs();
        self.j = j;
        if self.edge != Edge::Repeats {
            self.short(&mut e);
        }
        curl(n, &e, &mut b, true, -h / 2.0 / self.d);
        (self.e, self.b) = (e, b);
        if let Edge::Fades(cells) = self.edge {
            self.soak(cells);
        }
        for q in &mut self.clouds {
            q.at += space.velocity(q.p, q.mass) * (h / 2.0);
        }
        self.push_clouds(h / 2.0);
        self.step += 1;
    }

    fn push_clouds(&mut self, dt: f64) {
        let c = self.nature.c;
        for i in 0..self.clouds.len() {
            let (e, b) = self.felt(self.clouds[i].at, self.clouds[i].width);
            let space = self.space();
            let q = &mut self.clouds[i];
            let before = q.p;
            let half = e * (q.charge * dt / 2.0);
            q.p += half;
            let gamma = gamma_of_speed(space.velocity(q.p, q.mass), c);
            let turn = b * (q.charge * dt / (2.0 * gamma * q.mass));
            let a = q.p + q.p.cross(turn);
            q.p += a.cross(turn) * (2.0 / (1.0 + turn.length_squared()));
            q.p += half;
            self.tally.impulse.add(q.p - before);
        }
    }

    /// Metal at the lowest layer, which is also the far side: no E along it.
    fn short(&self, e: &mut [Vec<f64>; 3]) {
        let [nx, ny, nz] = self.n;
        for (a, part) in e.iter_mut().enumerate() {
            for z in 0..nz {
                for y in 0..ny {
                    let row = nx * (y + ny * z);
                    if (a != 1 && y == 0) || (a != 2 && z == 0) {
                        part[row..row + nx].fill(0.0);
                    } else if a != 0 {
                        part[row] = 0.0;
                    }
                }
            }
        }
    }

    /// Weaken E and B alike near the sides, which reflects next to nothing, and
    /// count the energy taken out.
    fn soak(&mut self, cells: usize) {
        let (nature, d, h) = (self.nature, self.d, self.h);
        // Enough for a wave to lose all but e⁻⁸ of its size on the way in and out.
        let rate = 8.0 * 4.0 / 2.0 * nature.c / (cells as f64 * d);
        let keep = |x: f64, n: usize| {
            let deep = (cells as f64 - x.min(n as f64 - x)).max(0.0) / cells as f64;
            deep * deep * deep * rate * h
        };
        let volume = d * d * d;
        let mut lost = 0.0;
        for (fields, half, size) in
            [(&mut self.e, 0.5, nature.epsilon / 2.0), (&mut self.b, 0.0, 0.5 / nature.mu())]
        {
            for (a, part) in fields.iter_mut().enumerate() {
                let shift = |axis: usize| if axis == a { half } else { 0.5 - half };
                let along: [Vec<f64>; 3] = std::array::from_fn(|axis| {
                    (0..self.n[axis]).map(|i| exp(-keep(i as f64 + shift(axis), self.n[axis]))).collect()
                });
                for (row, line) in part.chunks_exact_mut(self.n[0]).enumerate() {
                    let side = along[1][row % self.n[1]] * along[2][row / self.n[1]];
                    for (f, x) in line.iter_mut().zip(&along[0]) {
                        let k = side * x;
                        if k < 1.0 {
                            lost += size * *f * *f * (1.0 - k * k);
                            *f *= k;
                        }
                    }
                }
            }
        }
        self.tally.soaked.add(lost * volume);
        self.tally.traffic += lost * volume;
    }

    // ---- reading

    /// E and B in the middle of a cell.
    pub fn field(&self, cell: [usize; 3]) -> crate::Field {
        let mut out = crate::Field::default();
        for a in 0..3 {
            let (b, c) = ((a + 1) % 3, (a + 2) % 3);
            let step = |axis: &[usize]| {
                let mut to = cell;
                axis.iter().for_each(|&x| to[x] += 1);
                self.index(to)
            };
            let e = &self.e[a];
            out.e[a] = 0.25 * (e[step(&[])] + e[step(&[b])] + e[step(&[c])] + e[step(&[b, c])]);
            out.b[a] = 0.5 * (self.b[a][step(&[])] + self.b[a][step(&[a])]);
        }
        out
    }

    pub fn field_energy(&self) -> f64 {
        let square = |f: &[Vec<f64>; 3]| f.iter().flatten().map(|x| x * x).sum::<f64>();
        let volume = self.d * self.d * self.d;
        volume * (0.5 * self.nature.epsilon * square(&self.e) + 0.5 / self.nature.mu() * square(&self.b))
    }

    /// ε₀∫E × B dV
    pub fn field_momentum(&self) -> V3 {
        let volume = self.d * self.d * self.d;
        let one = |i| {
            let f = self.field(self.cell(i));
            f.e.cross(f.b)
        };
        (0..self.e[0].len()).map(one).sum::<V3>() * (self.nature.epsilon * volume)
    }

    pub fn kinetic(&self) -> f64 {
        self.clouds.iter().map(|q| self.space().kinetic(q.p, q.mass)).sum()
    }

    pub fn cloud_momentum(&self) -> V3 {
        self.clouds.iter().map(|q| q.p).sum()
    }

    fn momentum(&self) -> V3 {
        self.field_momentum() + self.cloud_momentum()
    }

    pub fn driven(&self) -> f64 {
        self.tally.driven.get()
    }

    pub fn soaked(&self) -> f64 {
        self.tally.soaked.get()
    }

    /// Fields and clouds now, less at the start, less what came in, plus what was
    /// soaked up; and the size of what should cancel.
    pub fn energy_error(&self) -> (f64, f64) {
        let now = self.field_energy() + self.kinetic();
        let t = &self.tally;
        (now - t.start - t.driven.get() + t.soaked.get(), now + t.start + t.traffic)
    }

    /// Change of the momentum in clouds and fields together, and of the clouds
    /// alone, since the last change by hand.
    pub fn momentum_change(&self) -> (V3, V3) {
        (self.momentum() - self.tally.momentum, self.tally.impulse.get())
    }

    /// Momentum that has gone out of the fields since the last change by hand.
    pub fn field_momentum_lost(&self) -> V3 {
        let clouds = self.cloud_momentum() - self.tally.impulse.get();
        self.tally.momentum - clouds - self.field_momentum()
    }

    /// The length over which the fields change most quickly, about.
    pub fn finest(&self) -> f64 {
        // From the mean square of E's slope against the mean square of E.
        let (mut steps, mut size) = (0.0, 0.0);
        for part in &self.e {
            for axis in 0..3 {
                let mut diff = vec![0.0; part.len()];
                slope(self.n, part, &mut diff, axis, true, 1.0);
                steps += diff.iter().map(|x| x * x).sum::<f64>();
            }
            size += part.iter().map(|x| x * x).sum::<f64>();
        }
        if steps == 0.0 { f64::INFINITY } else { self.d * (size / steps).sqrt() }
    }

    /// The largest ∮B·dA over any one cell, and the largest single flux. Cells
    /// within `margin` of a side are left out.
    pub fn magnetic_leak(&self, margin: usize) -> (f64, f64) {
        let mut leak = vec![0.0; self.b[0].len()];
        let mut most: f64 = 0.0;
        for (axis, part) in self.b.iter().enumerate() {
            slope(self.n, part, &mut leak, axis, true, 1.0);
            most = part.iter().fold(most, |m, x| m.max(x.abs()));
        }
        let area = self.d * self.d;
        let inside = |i: &usize| (0..3).all(|a| (margin..self.n[a] - margin).contains(&self.cell(*i)[a]));
        let worst = (0..leak.len()).filter(inside).map(|i| leak[i].abs()).fold(0.0, f64::max);
        (worst * area, most * area)
    }

    /// Work done on clouds, from J·E.
    pub fn work_on_clouds(&self) -> f64 {
        self.tally.work.get()
    }

    /// Visit the faces of a region: cell, axis, and whether it is the high side.
    fn faces(&self, r: &Region, mut visit: impl FnMut(usize, usize, f64)) {
        for axis in 0..3 {
            let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
            for u in r.low[b]..r.high[b] {
                for v in r.low[c]..r.high[c] {
                    for (at, sign) in [(r.low[axis], -1.0), (r.high[axis], 1.0)] {
                        let mut cell = [0; 3];
                        (cell[axis], cell[b], cell[c]) = (at, u, v);
                        visit(self.index(cell), axis, sign);
                    }
                }
            }
        }
    }

    /// ∮B·dA over the sides of a region, and the size of the parts.
    pub fn magnetic_flux(&self, r: &Region) -> (f64, f64) {
        let (mut sum, mut size) = (0.0, 0.0);
        self.faces(r, |i, a, sign| {
            sum += sign * self.b[a][i];
            size += self.b[a][i].abs();
        });
        (sum * self.d * self.d, size * self.d * self.d)
    }

    /// Charge at the corners of cells in a region, by Gauss's law: E sits on the
    /// edges, and so crosses the sides of cubes drawn around the corners.
    pub fn charge(&self, r: &Region) -> f64 {
        self.through_corners(r, |a, i| self.e[a][i]) * self.nature.epsilon
    }

    /// Charge that the last step's current brought into the same region.
    pub fn brought(&self, r: &Region) -> f64 {
        let cells = self.e[0].len();
        let mut j = [vec![0.0; cells], vec![0.0; cells], vec![0.0; cells]];
        for &(a, i, flow) in &self.j {
            j[a][i] += flow;
        }
        -self.through_corners(r, |a, i| j[a][i]) * self.h
    }

    fn through_corners(&self, r: &Region, f: impl Fn(usize, usize) -> f64) -> f64 {
        let mut sum = 0.0;
        self.faces(r, |i, a, sign| {
            let mut cell = self.cell(i);
            cell[a] = (cell[a] + self.n[a] - 1) % self.n[a];
            sum += sign * f(a, self.index(cell));
        });
        sum * self.d * self.d
    }

    /// Energy per second through the sides of a region, S = E × B/μ₀ (Eq. 33.25).
    pub fn outflow(&self, r: &Region) -> f64 {
        let mut sum = 0.0;
        self.faces(r, |i, a, sign| {
            // Average the cells on both sides of the face.
            let cell = self.cell(i);
            let mut before = cell;
            before[a] = (cell[a] + self.n[a] - 1) % self.n[a];
            let (f, g) = (self.field(cell), self.field(before));
            sum += sign * ((f.e + g.e) / 2.0).cross((f.b + g.b) / 2.0)[a];
        });
        sum * self.d * self.d / self.nature.mu()
    }

    /// Field energy within a region.
    pub fn energy_in(&self, r: &Region) -> f64 {
        let mut sum = 0.0;
        for x in r.low[0]..r.high[0] {
            for y in r.low[1]..r.high[1] {
                for z in r.low[2]..r.high[2] {
                    let f = self.field([x, y, z]);
                    sum += 0.5 * self.nature.epsilon * f.e.length_squared();
                    sum += 0.5 / self.nature.mu() * f.b.length_squared();
                }
            }
        }
        sum * self.d * self.d * self.d
    }

    /// Where the energy is along one axis of a box that repeats, from 0 up to its
    /// length: the direction of its mean around the ring.
    pub fn whereabouts(&self, way: usize) -> f64 {
        let n = self.n[way];
        let mut layers = vec![0.0; n];
        for (e, b) in self.e.iter().zip(&self.b) {
            for i in 0..e.len() {
                let weight = self.nature.epsilon * e[i] * e[i] + b[i] * b[i] / self.nature.mu();
                layers[self.cell(i)[way]] += weight;
            }
        }
        let round = |f: fn(f64) -> f64| -> f64 {
            layers.iter().enumerate().map(|(i, w)| w * f(TAU * i as f64 / n as f64)).sum()
        };
        let angle = atan2(round(sin), round(cos));
        (angle / TAU).rem_euclid(1.0) * n as f64 * self.d
    }

    /// One part of E (0, 1, 2) or B (3, 4, 5) at its own place in a cell.
    pub fn part(&self, which: usize, cell: [usize; 3]) -> f64 {
        let i = self.index(cell);
        if which < 3 { self.e[which][i] } else { self.b[which - 3][i] }
    }

    /// The angular frequency this grid gives a flat wave along one axis with wave
    /// number `k`. In empty space it would be ck; the grid lags a little.
    pub fn grid_frequency(&self, k: f64) -> f64 {
        let s = self.nature.c * self.h / self.d * sin(k * self.d / 2.0);
        2.0 / self.h * fs_core::math::asin(s)
    }

    pub fn digest(&self) -> u64 {
        let bytes = postcard::to_allocvec(self).expect("a grid can always be written");
        bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    }
}

/// Wave number of a wave that fits `count` times into `length`.
pub fn wave_number(count: usize, length: f64) -> f64 {
    2.0 * PI * count as f64 / length
}
