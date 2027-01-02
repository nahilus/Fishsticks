//! A medium in one dimension: a string that moves sideways, or an air column
//! that moves along itself. Both obey w ∂²y/∂t² = ∂/∂x (s ∂y/∂x), where w is
//! mass per length and s is the tension, or for air the bulk modulus times the
//! area. It is solved as beads joined by springs, with leapfrog.

use crate::ear::Ear;
use crate::{Tally, swing};
use fs_core::math::{PI, exp, expm1};
use fs_core::{V3, v3};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    /// Cannot move: a wall, or the closed end of a pipe.
    Fixed,
    /// Nothing holds it: a ring on a smooth pole, or the open end of a pipe.
    Free,
    /// The medium goes on without end.
    Open,
    /// Shaken evenly.
    Moved(Shake),
    /// Led by a hand: where it will be at the end of the next step.
    Led(f64),
}

/// Grows to full size over the first period.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shake {
    pub amplitude: f64,
    pub frequency: f64,
    /// When it starts.
    pub begin: f64,
}

/// A small source that pushes on the medium and moves through it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Buzzer {
    /// Where it is at t = 0, relative to the medium.
    pub start: f64,
    /// Relative to the medium.
    pub velocity: f64,
    /// Largest force, N.
    pub force: f64,
    pub frequency: f64,
    /// Half the width it pushes on.
    pub reach: f64,
}

/// What does not change while it runs.
#[derive(Clone, Debug, PartialEq)]
struct Medium {
    dx: f64,
    /// Of each cell.
    weight: Vec<f64>,
    tension: Vec<f64>,
    /// Of each bead: half of both neighbouring cells.
    mass: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    medium: Arc<Medium>,
    ends: [End; 2],
    /// Force for each unit of relative stretch. When it equals the tension, as
    /// for a soft spring stretched far beyond its own length, the wave equation
    /// is exact at any size. Otherwise it is good only for small slopes.
    stiffness: Option<f64>,
    /// Drag per length and speed, relative to air at rest in the medium.
    drag: f64,
    y: Vec<f64>,
    p: Vec<f64>,
    force: Vec<f64>,
    h: f64,
    step: u64,
    /// How fast a hand moved each end in the last step.
    hands: [f64; 2],
    pub buzzer: Option<Buzzer>,
    pub ears: Vec<Ear>,
    pub tally: Tally,
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<crate::Sabotage>,
}

impl Line {
    /// `weight` and `tension` are asked for at the middle of each cell. In a
    /// step, the fastest wave crosses `courant` of a cell.
    pub fn new(
        length: f64,
        cells: usize,
        courant: f64,
        weight: impl Fn(f64) -> f64,
        tension: impl Fn(f64) -> f64,
    ) -> Self {
        assert!(cells >= 2 && courant > 0.0 && courant <= 1.0, "stable only up to one cell in a step");
        let dx = length / cells as f64;
        let middle = |i: usize| (i as f64 + 0.5) * dx;
        let weight: Vec<f64> = (0..cells).map(|i| weight(middle(i))).collect();
        let tension: Vec<f64> = (0..cells).map(|i| tension(middle(i))).collect();
        let mut mass = vec![0.0; cells + 1];
        for (i, w) in weight.iter().enumerate() {
            mass[i] += w * dx / 2.0;
            mass[i + 1] += w * dx / 2.0;
        }
        let fastest = weight.iter().zip(&tension).map(|(w, t)| (t / w).sqrt()).fold(0.0, f64::max);
        Self {
            medium: Arc::new(Medium { dx, weight, tension, mass }),
            ends: [End::Fixed; 2],
            stiffness: None,
            drag: 0.0,
            y: vec![0.0; cells + 1],
            p: vec![0.0; cells + 1],
            force: vec![0.0; cells + 1],
            h: courant * dx / fastest,
            step: 0,
            hands: [0.0; 2],
            buzzer: None,
            ears: vec![],
            tally: Tally::default(),
            #[cfg(feature = "sabotage")]
            sabotage: None,
        }
    }

    pub fn ends(mut self, left: End, right: End) -> Self {
        self.set_ends([left, right]);
        self
    }

    pub fn stiffness(mut self, force: f64) -> Self {
        self.stiffness = Some(force);
        self
    }

    pub fn drag(mut self, drag: f64) -> Self {
        self.drag = drag;
        self
    }

    /// Give it a shape and a sideways velocity.
    pub fn shaped(mut self, y: impl Fn(f64) -> f64, u: impl Fn(f64) -> f64) -> Self {
        self.set_shape(y, u);
        self
    }

    pub fn set_shape(&mut self, y: impl Fn(f64) -> f64, u: impl Fn(f64) -> f64) {
        for i in 0..self.y.len() {
            let x = self.x(i);
            self.y[i] = y(x);
            self.p[i] = self.medium.mass[i] * u(x);
        }
        self.hold();
        self.feel();
    }

    /// Knock it: add a velocity to what it does now.
    pub fn knock(&mut self, u: impl Fn(f64) -> f64) {
        for i in 0..self.y.len() {
            self.p[i] += self.medium.mass[i] * u(self.x(i));
        }
        self.hold();
    }

    /// Take over the clock of another line.
    pub fn set_time(&mut self, step: u64) {
        self.step = step;
    }

    pub fn set_drag(&mut self, drag: f64) {
        self.drag = drag;
    }

    pub fn set_ends(&mut self, ends: [End; 2]) {
        self.ends = ends;
        self.hold();
        self.feel();
    }

    /// Take the hands along: any end that is led goes where `ends` says.
    pub fn follow(&mut self, ends: [End; 2]) {
        for (own, to) in self.ends.iter_mut().zip(ends) {
            if let (End::Led(own), End::Led(to)) = (own, to) {
                *own = to;
            }
        }
    }

    /// Fixed ends are pulled back to zero, and moved ones to where the hand is.
    fn hold(&mut self) {
        for (side, i) in [(0, 0), (1, self.cells())] {
            match self.ends[side] {
                End::Fixed => (self.y[i], self.p[i]) = (0.0, 0.0),
                End::Moved(s) => (self.y[i], self.p[i]) = (s.at(self.time()), 0.0),
                End::Led(to) => (self.y[i], self.p[i]) = (to, 0.0),
                End::Free | End::Open => {}
            }
        }
    }

    /// Two lines that add up to this one: the first has what is left of the
    /// middle now, and the second has the rest and all that is done from outside.
    pub fn split(&self) -> [Self; 2] {
        let (mut a, mut b) = (self.clone(), self.clone());
        let half = self.y.len() / 2;
        a.y[half..].fill(0.0);
        a.p[half..].fill(0.0);
        b.y[..half].fill(0.0);
        b.p[..half].fill(0.0);
        let still = |e| if let End::Moved(_) | End::Led(_) = e { End::Fixed } else { e };
        a.buzzer = None;
        for part in [&mut a, &mut b] {
            part.ears.clear();
        }
        a.set_ends(self.ends.map(still));
        b.set_ends(self.ends);
        [a, b]
    }

    // ---- reading

    pub fn cells(&self) -> usize {
        self.medium.weight.len()
    }

    pub fn dx(&self) -> f64 {
        self.medium.dx
    }

    pub fn length(&self) -> f64 {
        self.medium.dx * self.cells() as f64
    }

    /// Where bead `i` belongs, from the left end.
    pub fn x(&self, i: usize) -> f64 {
        i as f64 * self.medium.dx
    }

    pub fn both_ends(&self) -> [End; 2] {
        self.ends
    }

    pub fn drag_per_length(&self) -> f64 {
        self.drag
    }

    /// Displacement of each bead from its place at rest.
    pub fn y(&self) -> &[f64] {
        &self.y
    }

    /// Velocity of a bead relative to the medium at rest.
    pub fn u(&self, i: usize) -> f64 {
        if self.held(i) { 0.0 } else { self.p[i] / self.medium.mass[i] }
    }

    /// Mass per length and tension of a cell.
    pub fn material(&self, cell: usize) -> (f64, f64) {
        (self.medium.weight[cell], self.medium.tension[cell])
    }

    pub fn uniform(&self) -> bool {
        let m = &self.medium;
        m.weight.iter().all(|w| *w == m.weight[0]) && m.tension.iter().all(|t| *t == m.tension[0])
    }

    /// Whether the wave equation is exact here, at any size.
    pub fn linear(&self) -> bool {
        self.stiffness.is_none_or(|s| self.medium.tension.iter().all(|t| *t == s))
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

    /// Kinetic and stored energy of the beads and the springs. A held bead
    /// belongs to whatever holds it.
    pub fn energy(&self) -> (f64, f64) {
        let kinetic = (0..self.y.len()).map(|i| 0.5 * self.p[i] * self.u(i)).sum();
        let stored = (0..self.cells()).map(|c| self.stored(c)).sum();
        (kinetic, stored)
    }

    fn stored(&self, c: usize) -> f64 {
        let (dx, tension) = (self.medium.dx, self.medium.tension[c]);
        let d = self.y[c + 1] - self.y[c];
        match self.stiffness {
            None => 0.5 * tension * d * d / dx,
            Some(stiff) => {
                // How much longer the piece is, without subtracting two
                // nearly equal lengths.
                let more = d * d / ((dx * dx + d * d).sqrt() + dx);
                tension * more + 0.5 * stiff * more * more / dx
            }
        }
    }

    /// Where the energy is: the sum of energy times position.
    pub fn energy_moment(&self) -> f64 {
        let beads = (0..self.y.len()).map(|i| 0.5 * self.p[i] * self.u(i) * self.x(i));
        let springs = (0..self.cells()).map(|c| self.stored(c) * (self.x(c) + self.medium.dx / 2.0));
        beads.sum::<f64>() + springs.sum::<f64>()
    }

    /// Energy moving right less energy moving left, now.
    pub fn balance(&self) -> f64 {
        let part = |c| {
            let (right, left, v) = self.power(c);
            (right - left) / v * self.medium.dx
        };
        (0..self.cells()).map(part).sum()
    }

    /// Power passing the middle of a cell to the right and to the left, in
    /// watts, and the speed of waves there.
    pub fn power(&self, c: usize) -> (f64, f64, f64) {
        let (w, t) = self.material(c);
        let v = (t / w).sqrt();
        let u = (self.u(c) + self.u(c + 1)) / 2.0;
        let slope = v * (self.y[c + 1] - self.y[c]) / self.medium.dx;
        let z = w * v / 4.0;
        (z * (u - slope) * (u - slope), z * (u + slope) * (u + slope), v)
    }

    /// How far the energy may be off because time goes in steps. This is the
    /// first term that leapfrog leaves out, worked out from the state now.
    pub fn energy_doubt(&self) -> f64 {
        let mut u: Vec<f64> = (0..self.y.len()).map(|i| self.u(i)).collect();
        for (side, i) in [(0, 0), (1, self.cells())] {
            if self.held(i) {
                u[i] = self.hands[side];
            }
        }
        let pull = |c: usize| self.medium.tension[c] / self.medium.dx * (u[c + 1] - u[c]) * (u[c + 1] - u[c]);
        let push = |i: usize| {
            if self.held(i) { 0.0 } else { self.force[i] * self.force[i] / self.medium.mass[i] }
        };
        let (a, b): (f64, f64) = ((0..self.cells()).map(pull).sum(), (0..u.len()).map(push).sum());
        self.h * self.h * (a / 12.0 + b / 24.0)
    }

    // ---- stepping

    fn held(&self, i: usize) -> bool {
        let end = |side: usize| matches!(self.ends[side], End::Fixed | End::Moved(_) | End::Led(_));
        (i == 0 && end(0)) || (i == self.cells() && end(1))
    }

    /// Work out the force on every bead.
    fn feel(&mut self) {
        self.force.fill(0.0);
        let dx = self.medium.dx;
        for c in 0..self.cells() {
            let d = self.y[c + 1] - self.y[c];
            let tension = self.medium.tension[c];
            #[allow(unused_mut)]
            let mut pull = match self.stiffness {
                None => tension * d / dx,
                Some(stiff) => {
                    let long = (dx * dx + d * d).sqrt();
                    let more = d * d / (long + dx);
                    (tension + stiff * more / dx) * d / long
                }
            };
            #[cfg(feature = "sabotage")]
            match self.sabotage {
                Some(crate::Sabotage::WrongPull) => pull *= 1.1,
                Some(crate::Sabotage::WeakHalf) if c >= self.cells() / 2 => pull *= 0.9,
                Some(crate::Sabotage::Uneven) => pull += 0.1 * tension * (d / dx) * (d / dx),
                Some(crate::Sabotage::OneSided) => self.force[c] -= 0.1 * pull,
                _ => {}
            }
            self.force[c] += pull;
            self.force[c + 1] -= pull;
        }
    }

    /// The buzzer's push on each bead at time t.
    fn buzz(&self, t: f64) -> Vec<(usize, f64)> {
        let Some(b) = &self.buzzer else { return vec![] };
        #[cfg(feature = "sabotage")]
        let moved = if self.sabotage == Some(crate::Sabotage::StuckSource) { 0.0 } else { t };
        #[cfg(not(feature = "sabotage"))]
        let moved = t;
        let (at, dx) = (b.start + b.velocity * moved, self.medium.dx);
        // A smooth bump whose whole area is 1.
        let bump = |x: f64| {
            let q = 1.0 - ((x - at) / b.reach) * ((x - at) / b.reach);
            if q > 0.0 { 15.0 / (16.0 * b.reach) * q * q } else { 0.0 }
        };
        let from = ((at - b.reach) / dx).max(0.0) as usize;
        let to = (((at + b.reach) / dx).max(0.0) as usize + 1).min(self.cells());
        let push = b.force * swing(b.frequency, t);
        (from..=to).map(|i| (i, push * bump(self.x(i)) * dx)).filter(|f| f.1 != 0.0).collect()
    }

    /// The medium beyond an open end answers with a force √(sw) times the speed,
    /// as any wave going out does. That force is taken at the whole step, in
    /// both halves of the kick, so that hardly anything comes back.
    fn beyond(&self, side: usize) -> f64 {
        let cell = if side == 0 { 0 } else { self.cells() - 1 };
        let (w, t) = self.material(cell);
        if self.ends[side] == End::Open { (w * t).sqrt() } else { 0.0 }
    }

    fn leave(&mut self, side: usize) {
        let i = side * self.cells();
        let out = self.beyond(side) * self.u(i) * self.u(i) * self.h / 2.0;
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(crate::Sabotage::LostHeat) {
            return;
        }
        self.tally.out.add(out);
    }

    fn kick(&mut self, extra: &[(usize, f64)], at_end: bool) {
        let last = self.cells();
        let turns = [0, 1].map(|s| self.beyond(s) * self.h / 2.0 / self.medium.mass[s * last]);
        if !at_end {
            for (side, turns) in turns.into_iter().enumerate() {
                self.leave(side);
                self.p[side * last] *= 1.0 - turns;
            }
        }
        for (p, f) in self.p.iter_mut().zip(&self.force) {
            *p += self.h / 2.0 * f;
        }
        for &(i, f) in extra {
            self.p[i] += self.h / 2.0 * f;
        }
        for (side, turns) in turns.into_iter().enumerate() {
            if self.held(side * last) {
                self.p[side * last] = 0.0;
            } else if at_end {
                self.p[side * last] /= 1.0 + turns;
                self.leave(side);
            }
        }
    }

    pub fn step(&mut self) {
        let (h, last) = (self.h, self.cells());
        self.resist();
        let before = self.buzz(self.time());
        self.kick(&before, false);
        for i in 0..=last {
            self.y[i] += h * self.p[i] / self.medium.mass[i];
        }
        self.step += 1;
        let old = [self.force[0], self.force[last]];
        let mut carried = [0.0; 2];
        for (side, i) in [(0, 0), (1, last)] {
            let to = match self.ends[side] {
                End::Moved(s) => Some(s.at(self.time())),
                End::Led(to) => Some(to),
                _ => None,
            };
            if let Some(to) = to {
                carried[side] = to - self.y[i];
                self.y[i] = to;
            }
        }
        // Work of the buzzer: its push times how far each bead moved.
        let after = self.buzz(self.time());
        for &(i, f) in before.iter().chain(&after) {
            self.tally.work.add(f / 2.0 * h * self.p[i] / self.medium.mass[i]);
        }
        self.hands = carried.map(|c| c / h);
        self.feel();
        for (side, i) in [(0, 0), (1, last)] {
            // The hand pulls against the medium.
            if carried[side] != 0.0 {
                self.tally.work.add(-(old[side] + self.force[i]) / 2.0 * carried[side]);
            }
        }
        self.kick(&after, true);
        self.resist();
        let t = self.time();
        for e in 0..self.ears.len() {
            let heard = self.at(self.ears[e].at(t).x, |i| self.u(i));
            self.ears[e].hear(t, heard);
        }
    }

    /// Half a step of drag.
    fn resist(&mut self) {
        if self.drag == 0.0 {
            return;
        }
        let mut heat = 0.0;
        for i in 0..self.p.len() {
            // Drag and mass both go with the length of a bead's share.
            let share = if i == 0 || i == self.cells() { 0.5 } else { 1.0 };
            heat += self.slow(i, self.drag * share * self.medium.dx);
        }
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(crate::Sabotage::LostHeat) {
            return;
        }
        self.tally.heat.add(heat);
    }

    /// A force −bu alone for half a step. Returns ∫ bu² dt.
    fn slow(&mut self, i: usize, b: f64) -> f64 {
        let turns = b * self.h / self.medium.mass[i];
        let loss = -0.5 * self.p[i] * self.p[i] / self.medium.mass[i] * expm1(-turns);
        self.p[i] *= exp(-turns / 2.0);
        loss
    }

    /// A value between beads, on a straight line.
    fn at(&self, x: f64, value: impl Fn(usize) -> f64) -> f64 {
        let s = x / self.medium.dx;
        if s < 0.0 || s >= self.cells() as f64 {
            return 0.0;
        }
        let (i, part) = (s as usize, s - s.floor());
        value(i) * (1.0 - part) + value(i + 1) * part
    }

    /// Displacement at `x`.
    pub fn y_at(&self, x: f64) -> f64 {
        self.at(x, |i| self.y[i])
    }

    /// Place a listener. It hears how fast the medium moves.
    pub fn listen(&mut self, x: f64, velocity: f64) {
        self.ears.push(Ear::new(v3(x, 0.0, 0.0), V3::X * velocity));
    }

    /// The wave number of a swinging shape on this grid, at frequency f. Waves
    /// on a grid lag: sin(πfh) = (vh/Δx) sin(kΔx/2).
    pub fn grid_wave_number(&self, frequency: f64) -> f64 {
        let (w, t) = self.material(0);
        let courant = (t / w).sqrt() * self.h / self.medium.dx;
        2.0 / self.medium.dx * fs_core::math::asin(fs_core::math::sin(PI * frequency * self.h) / courant)
    }

    pub fn digest(&self) -> u64 {
        crate::sheet::digest(self.y.iter().chain(&self.p))
    }
}

impl Shake {
    pub fn at(&self, t: f64) -> f64 {
        self.amplitude * swing(self.frequency, t - self.begin)
    }

    /// Another frequency from time t on, without a jump.
    pub fn tuned(self, frequency: f64, t: f64) -> Self {
        Self { frequency, begin: t - (t - self.begin) * self.frequency / frequency, ..self }
    }
}
