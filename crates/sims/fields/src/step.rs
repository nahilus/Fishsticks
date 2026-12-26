//! One step forward: half a move, forces and currents in the middle, half a
//! move. See docs/engine/fields.md.

use crate::eye::Field;
use crate::lab::{Kind, Lab, Motion, Placed, Rule, Settled};
use crate::mesh::{Factor, area, middle, panel};
use crate::shape::Shape;
use fs_core::spacetime::gamma_of_speed;
use fs_core::{Spacetime, V3};
use std::rc::Rc;

/// Deliberate bugs for the tests to catch.
#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sabotage {
    /// Induced current runs the wrong way (against Lenz's law).
    Lenz,
    /// A coil pushes a magnet, and is not pushed back.
    OneSided,
    /// The pull between charges falls off a little too fast.
    Coulomb,
}

/// The push on one thing in the middle of a step.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Push {
    pub e: V3,
    pub b: V3,
    /// Force that does not depend on the thing's own velocity.
    pub force: V3,
    pub torque: V3,
    /// The part of `force` or of qE that comes from what a hand holds.
    pub outside: V3,
}

impl Lab {
    pub fn run(&mut self, steps: u64) {
        for _ in 0..steps {
            self.step();
        }
    }

    pub fn step(&mut self) {
        let h = self.h;
        let time = self.time();
        self.drift(h / 2.0);
        // Currents in the middle of the step: L I + Φ = the linked flux half a
        // step on, which the resistance is still changing.
        self.sheets();
        let mid = time + h / 2.0;
        let circuits = self.circuits();
        self.currents(&circuits, h / 2.0, mid);
        let (mut heat, mut fed) = (0.0, 0.0);
        for &i in &circuits {
            let current = self.now.current[i];
            if let Kind::Circuit { ohms, battery, linked, .. } = &mut self.things[i].kind {
                let volts = battery.volts(mid);
                *linked += h * (volts - *ohms * current);
                heat += h * *ohms * current * current;
                fed += h * volts * current;
            }
        }
        self.tally.heat.add(heat);
        self.tally.battery.add(fed);
        self.kick(h);
        let before = std::mem::take(&mut self.now.middle);
        let middle = self.now.current.clone();
        for t in &mut self.things {
            if let Kind::Gap { current, charge, .. } = &mut t.kind {
                *charge += *current * h;
            }
        }
        self.drift(h / 2.0);
        self.step += 1;
        self.settle();
        // Where a current follows the emf far quicker than one step, its value at
        // the end of a step rings. Go by the middles of the last two instead.
        for &i in &circuits {
            let Kind::Circuit { ohms, .. } = self.things[i].kind else { continue };
            if h * ohms > self.mutual(i, i) {
                let last = before.get(i).copied().unwrap_or(middle[i]);
                self.now.current[i] = 1.5 * middle[i] - 0.5 * last;
                self.now.rate[i] = (middle[i] - last) / h;
            }
        }
        self.now.middle = middle;
        // Charge that a battery sends onto metal at V brings energy V dQ.
        let charges = self.metal_charge();
        for (i, now) in charges.iter().enumerate() {
            let sent = now - self.tally.on_metal[i];
            if let Kind::Metal { rule: Rule::Volts(v), .. } = self.things[i].kind {
                self.tally.battery.add(v * sent);
                self.tally.charge.add(sent);
            }
        }
        self.tally.on_metal = charges;
    }

    /// Everything that follows from places and links, at a whole step.
    pub(crate) fn settle(&mut self) {
        self.sheets();
        let circuits = self.circuits();
        self.currents(&circuits, 0.0, self.time());
    }

    fn drift(&mut self, dt: f64) {
        for i in 1..self.things.len() {
            let u = self.velocity_of(i);
            let spin = self.spin_of(i);
            let t = &mut self.things[i];
            t.at += u * dt;
            t.turn = t.turned(spin, dt);
        }
    }

    /// Let charge settle on metal: one potential throughout each piece.
    fn sheets(&mut self) {
        let n = self.things.len();
        self.now.volts.clear();
        self.now.volts.resize(n, 0.0);
        let metal: Vec<usize> = (0..n).filter(|&i| self.things[i].panels() > 0).collect();
        if metal.is_empty() {
            self.now.sheet.clear();
            return;
        }
        let place = |&i: &usize| {
            let t = &self.things[i];
            let Kind::Metal { mesh, rule } = &t.kind else { unreachable!() };
            mesh.placed(t.at, t.turn).map(move |p| (p, i, *rule)).collect::<Vec<_>>()
        };
        let panels: Vec<_> = metal.iter().flat_map(place).collect();
        let size = panels.len() + metal.len();
        let k = self.nature.k();
        let floats = |r: &Rule| matches!(r, Rule::Charge(_));
        let same = self.factor.as_ref().is_some_and(|f| {
            f.0.len() == panels.len()
                && f.0
                    .iter()
                    .zip(&panels)
                    .all(|(a, b)| a.0 == b.0 && a.1 == b.1 && floats(&a.2) == floats(&b.2))
        });
        if !same {
            // One row for the potential in the middle of each panel, and one for
            // the total charge, or the given potential, of each piece.
            let mut m = vec![0.0; size * size];
            for (row, p) in panels.iter().enumerate() {
                let at = middle(&p.0);
                for (col, q) in panels.iter().enumerate() {
                    m[row * size + col] = panel(&q.0, at).0;
                }
                let own = metal.iter().position(|&i| i == p.1).unwrap();
                m[row * size + panels.len() + own] = -1.0;
            }
            for (own, i) in metal.iter().enumerate() {
                let row = panels.len() + own;
                let Kind::Metal { rule, .. } = &self.things[*i].kind else { unreachable!() };
                if floats(rule) {
                    for (col, q) in panels.iter().enumerate().filter(|(_, q)| q.1 == *i) {
                        m[row * size + col] = area(&q.0);
                    }
                } else {
                    m[row * size + row] = 1.0;
                }
            }
            self.factor = Some(Rc::new((panels.clone(), Factor::new(size, m))));
        }
        let mut b: Vec<f64> = panels.iter().map(|p| -self.free_potential(middle(&p.0)) / k).collect();
        b.extend(metal.iter().map(|&i| match self.things[i].kind {
            Kind::Metal { rule: Rule::Volts(v), .. } => v / k,
            Kind::Metal { rule: Rule::Charge(q), .. } => q,
            _ => unreachable!(),
        }));
        let x = self.factor.as_ref().unwrap().1.solve(&b);
        self.now.sheet = panels.iter().zip(&x).map(|(p, s)| (p.0, *s)).collect();
        for (own, &i) in metal.iter().enumerate() {
            self.now.volts[i] = x[panels.len() + own] * k;
        }
    }

    /// Potential from everything but metal.
    pub(crate) fn free_potential(&self, at: V3) -> f64 {
        let own: f64 = (0..self.things.len())
            .filter(|&i| self.things[i].panels() == 0)
            .map(|i| self.potential_of(i, at))
            .sum();
        own - self.uniform.e.dot(at)
    }

    pub(crate) fn potential_of(&self, i: usize, at: V3) -> f64 {
        let t = &self.things[i];
        let k = self.nature.k();
        if t.panels() > 0 {
            return self.sheet_of(i).iter().map(|(p, s)| panel(p, at).0 * s).sum::<f64>() * k;
        }
        match t.shape() {
            Some(s) if t.charge() != 0.0 => k * t.charge() * s.unit(t.turn.inverse() * (at - t.at)).v,
            _ => 0.0,
        }
    }

    /// Solve L I + M I′ + Φ = linked + ahead (V − R I) for all circuits at once,
    /// and find how fast the currents change.
    fn currents(&mut self, circuits: &[usize], ahead: f64, time: f64) {
        let old = std::mem::take(&mut self.now);
        self.now = Settled {
            magnetic: 0.0,
            current: self.things.iter().map(|t| t.steady() / t.turns()).collect(),
            rate: vec![0.0; self.things.len()],
            ..old
        };
        if circuits.is_empty() {
            return;
        }
        let n = circuits.len();
        let mut links = vec![0.0; n * n];
        for (a, &i) in circuits.iter().enumerate() {
            for (b, &j) in circuits.iter().enumerate() {
                links[a * n + b] = self.mutual(i, j);
            }
        }
        let (mut m, mut right) = (links.clone(), vec![]);
        for (a, &i) in circuits.iter().enumerate() {
            let Kind::Circuit { ohms, battery, linked, .. } = self.things[i].kind else { unreachable!() };
            m[a * n + a] += ahead * ohms;
            let others = self.linked_from_others(i);
            #[cfg(feature = "sabotage")]
            let others = if self.sabotage == Some(Sabotage::Lenz) { 2.0 * linked - others } else { others };
            right.push(linked - others + ahead * battery.volts(time));
        }
        let current = Factor::new(n, m).solve(&right);
        for (&i, c) in circuits.iter().zip(&current) {
            self.now.current[i] = *c;
        }
        let energy = |(a, i): (usize, &f64)| -> f64 {
            0.5 * i * links[a * n..][..n].iter().zip(&current).map(|(l, j)| l * j).sum::<f64>()
        };
        self.now.magnetic = current.iter().enumerate().map(energy).sum();
        // L dI/dt + M dI′/dt = V − R I + the emf of everything that moves.
        let push: Vec<f64> = circuits
            .iter()
            .map(|&i| {
                let Kind::Circuit { ohms, battery, .. } = self.things[i].kind else { unreachable!() };
                battery.volts(time) - ohms * self.now.current[i] + self.moving_emf(i)
            })
            .collect();
        for (&i, r) in circuits.iter().zip(Factor::new(n, links).solve(&push)) {
            self.now.rate[i] = r;
        }
    }

    /// ∮(E + u × B)·ds around all turns, from what moves (Eq. 30.5).
    pub(crate) fn moving_emf(&self, i: usize) -> f64 {
        let still = |j: usize| self.velocity_of(j) == V3::ZERO && self.spin_of(j) == V3::ZERO;
        // Nothing moves, so there is nothing to add.
        if (0..self.things.len()).all(still) {
            return 0.0;
        }
        let eye = self.solver(Some(i));
        let (t, u, spin) = (&self.things[i], self.velocity_of(i), self.spin_of(i));
        let mut sum = 0.0;
        let far = self.uniform.b;
        if far != V3::ZERO {
            let part = |p: Placed| (u + spin.cross(p.at)).cross(far).dot(p.run);
            sum += t.pieces(self.fineness).into_iter().map(part).sum::<f64>();
        }
        for j in (0..self.things.len()).filter(|&j| j != i && self.now.current[j] != 0.0) {
            for p in self.pieces_facing(i, j).0 {
                // Rates are zero here, so currents that change are not counted twice.
                let f = eye.field_of(j, t.at + p.at, 0.0);
                sum += (f.e + (u + spin.cross(p.at)).cross(f.b)).dot(p.run);
            }
        }
        sum * t.turns()
    }

    /// The push on `i` from every other thing.
    pub(crate) fn push_on(&self, i: usize) -> Push {
        let t = &self.things[i];
        let mut out = Push::default();
        let ball = matches!(t.kind, Kind::Charged { shape: Shape::Ball { .. }, .. });
        let (charge, amps) = (t.charge(), self.now.current[i] * t.turns());
        let eye = self.solver(Some(i));
        let add = |out: &mut Push, p: &Placed, f: Field, outside: bool, axis: Option<V3>| {
            let electric = f.e * (p.charge * charge);
            let mut force = electric + (p.run * amps).cross(f.b);
            if let Some(axis) = axis {
                // The parts across the axis cancel, all the way round.
                force = axis * force.dot(axis);
            } else {
                out.torque += p.at.cross(force);
            }
            if ball {
                out.e += f.e;
                out.b += f.b;
            } else {
                out.force += force;
            }
            if outside {
                out.outside += force;
            }
        };
        for j in 0..self.things.len() {
            if j == i || matches!(self.things[j].kind, Kind::Mark | Kind::Gone) {
                continue;
            }
            let held = matches!(self.things[j].motion, Motion::Held { .. });
            let (pieces, axis) = self.pieces_facing(i, j);
            for p in &pieces {
                let f = eye.field_of(j, t.at + p.at, 0.0);
                #[cfg(feature = "sabotage")]
                let f = self.spoil(i, j, t.at + p.at, f);
                add(&mut out, p, f, held, axis);
            }
        }
        let far = Field { e: self.uniform.e, b: self.uniform.b };
        if far != Field::default() {
            t.pieces(self.fineness).iter().for_each(|p| add(&mut out, p, far, true, None));
        }
        for (p, s) in self.sheet_of(i) {
            // A piece of metal cannot push itself as a whole.
            let force = eye.field(middle(p)).e * (area(p) * s);
            out.force += force;
            out.torque += (middle(p) - t.at).cross(force);
        }
        out.force += self.uniform.g * t.mass;
        out.outside += self.uniform.g * t.mass;
        out
    }

    #[cfg(feature = "sabotage")]
    fn spoil(&self, i: usize, j: usize, at: V3, mut f: Field) -> Field {
        match self.sabotage {
            Some(Sabotage::OneSided) if i > j => f = Field::default(),
            Some(Sabotage::Coulomb) => f.e /= 1.0 + 0.1 * (at - self.things[j].at).length(),
            _ => {}
        }
        f
    }

    fn kick(&mut self, h: f64) {
        let n = self.things.len();
        // Only a hand that moves something does work.
        let led = |i: usize| self.velocity_of(i) != V3::ZERO || self.spin_of(i) != V3::ZERO;
        let counts = |i: usize| match self.things[i].motion {
            Motion::Free { .. } => true,
            Motion::Held { .. } => led(i),
        };
        let pushes: Vec<Option<Push>> = (0..n).map(|i| counts(i).then(|| self.push_on(i))).collect();
        let spacetime = self.spacetime;
        for (i, push) in pushes.into_iter().enumerate() {
            let Some(push) = push else { continue };
            let charge = self.things[i].charge();
            let (u, spin) = (self.velocity_of(i), self.spin_of(i));
            let t = &mut self.things[i];
            let Motion::Free { p } = &mut t.motion else {
                let work = push.force.dot(u) + push.torque.dot(spin);
                self.tally.hand.add(-work * h);
                continue;
            };
            let before = *p;
            // Boris: half of the push, a turn about B, the other half.
            let half = (push.force + push.e * charge) * (h / 2.0);
            *p += half;
            if push.b != V3::ZERO {
                let gamma = match spacetime {
                    Spacetime::Galilean => 1.0,
                    Spacetime::Minkowski { c } => gamma_of_speed(spacetime.velocity(*p, t.mass), c),
                };
                let turn = push.b * (charge * h / (2.0 * gamma * t.mass));
                let a = *p + p.cross(turn);
                *p += a.cross(turn) * (2.0 / (1.0 + turn.length_squared()));
            }
            *p += half;
            let (after, mass) = (*p, t.mass);
            let magnetic = after - before - half * 2.0;
            self.tally.impulse.add(push.outside * h + magnetic);
            self.tally.moved += (after - before).length();
            self.tally.traffic += spacetime.kinetic_change(before, after, mass).abs();
        }
    }
}
