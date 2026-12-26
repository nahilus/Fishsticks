//! What crossed into each body, and into Earth, since the last change by hand.
//! Kept for every observer at once. See docs/engine/ledger.md.
//!
//! Everything here comes from pushes and places. What a body has is read from
//! its state. The two are compared by the laws.

use crate::step::When;
use crate::world::{Part, World};
use fs_core::{Id, Sum, V3, VecSum};
use glam::DQuat;

/// What one observer saw cross into one body.
#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    twist: VecSum,
    work: Sum,
    /// The part of it that Earth did.
    by_earth: Sum,
    /// Because the observer speeds up or turns aside.
    apparent_twist: VecSum,
    apparent_work: Sum,
}

/// How a thing was at the start.
#[derive(Clone, Copy, Debug, Default)]
struct Then {
    at: V3,
    v: V3,
    s: V3,
    turn: DQuat,
    turning: f64,
    heat: f64,
}

/// How a body was when the books were begun, relative to the start mark.
#[derive(Clone, Copy, Debug)]
pub struct Start {
    pub position: V3,
    pub velocity: V3,
    pub spin: V3,
    pub attitude: DQuat,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Tally {
    from: u64,
    then: Vec<Then>,
    earth: (V3, V3, V3, f64),
    /// Heat from rubbing on Earth, for each thing.
    warmed: Vec<Sum>,
    /// For each thing, and Earth at the end.
    impulse: Vec<VecSum>,
    /// Of impulses and of twists about its own centre, for rounding.
    sizes: Vec<(f64, f64)>,
    /// Torque about its own centre.
    own_twist: Vec<VecSum>,
    /// By observer, then by thing.
    seen: Vec<Seen>,
    unsolved: bool,
}

/// Everything about one system, or one body, that the laws compare.
#[derive(Clone, Debug, Default)]
pub struct Balance {
    pub steps: u64,
    /// Whether the observer moved steadily the whole time.
    pub inertial: bool,
    /// Whether Earth is counted in.
    pub with_earth: bool,
    /// One body, and nothing else.
    pub single: bool,
    /// Changes of what is there.
    pub momentum: V3,
    pub angular: V3,
    pub kinetic: f64,
    pub potential: f64,
    pub internal: f64,
    /// What came in from outside.
    pub impulse: V3,
    pub twist: V3,
    pub work: f64,
    pub heat_in: f64,
    /// What an observer who speeds up or slows down adds.
    pub apparent_impulse: V3,
    pub apparent_twist: V3,
    pub apparent_work: f64,
    /// Work of all pushes, also those between bodies of the system.
    pub all_work: f64,
    /// Sizes of what was added up, for rounding.
    pub momentum_size: f64,
    pub angular_size: f64,
    pub energy_size: f64,
    /// Whether every push was found.
    pub solved: bool,
}

/// What a body has turned by itself since the start.
#[derive(Clone, Copy, Debug)]
pub struct OwnSpin {
    /// Change of its angular momentum about its own centre.
    pub change: V3,
    /// Torque about its centre, times time.
    pub twist: V3,
    pub size: f64,
    /// Change of its energy of turning, and that energy.
    pub energy: (f64, f64),
}

impl Tally {
    pub fn absorb(&mut self, w: &World) {
        let n = w.things.len();
        self.unsolved |= w.did.unsolved;
        for m in &w.did.moments {
            for p in &m.pushes {
                let i = p.on.unwrap_or(n);
                self.impulse[i].add(p.j);
                let arm = p.on.map_or(p.at, |i| p.at - m.at[i]);
                let own = arm.cross(p.j);
                self.own_twist[i].add(own);
                self.sizes[i].0 += p.j.length();
                self.sizes[i].1 += arm.length() * p.j.length();
                // How the point moved that was pushed: in the flight next to
                // a lasting push, and halfway through an impact.
                let of = |all: &[crate::solver::Motion]| p.on.map_or(V3::ZERO, |i| all[i].at(arm));
                let moved = |f: &dyn Fn(&[crate::solver::Motion]) -> V3| match m.when {
                    When::Before => f(&m.after),
                    When::After => f(&m.before),
                    When::Hit => (f(&m.before) + f(&m.after)) / 2.0,
                };
                let u = moved(&of);
                for k in 0..n {
                    if matches!(w.things[k].part, Part::Gone) {
                        continue;
                    }
                    let seen = &mut self.seen[k * (n + 1) + i];
                    seen.twist.add((p.at - m.at[k]).cross(p.j));
                    let work = p.j.dot(u - moved(&|all| all[k].v));
                    seen.work.add(work);
                    if p.from_earth {
                        seen.by_earth.add(work);
                    }
                }
            }
            for &(a, b, heat) in &m.rubbed {
                let loose = |i: Option<usize>| i.filter(|&i| w.things[i].loose().is_some());
                if let (Some(i), None) | (None, Some(i)) = (loose(a), loose(b)) {
                    self.warmed[i].add(heat / 2.0);
                }
            }
            for k in 0..n {
                let change = m.after[k].v - m.before[k].v;
                if change == V3::ZERO {
                    continue;
                }
                for (i, t) in w.things.iter().enumerate() {
                    let Some(b) = t.loose() else { continue };
                    let j = -change * b.mass;
                    let seen = &mut self.seen[k * (n + 1) + i];
                    seen.apparent_twist.add((m.at[i] - m.at[k]).cross(j));
                    let u = |all: &[crate::solver::Motion]| all[i].v - all[k].v;
                    let u = match m.when {
                        When::Before => u(&m.after),
                        When::After => u(&m.before),
                        When::Hit => (u(&m.before) + u(&m.after)) / 2.0,
                    };
                    seen.apparent_work.add(j.dot(u));
                }
            }
        }
    }
}

impl World {
    /// Start the books again from here.
    pub fn begin(&mut self) {
        let n = self.things.len();
        let then = |t: &crate::world::Thing| {
            let m = t.motion();
            let (s, heat) = t.loose().map_or((V3::ZERO, 0.0), |b| (b.s, b.heat));
            let turn = t.body().map_or(DQuat::IDENTITY, |b| b.turn);
            Then { at: t.at, v: m.v, s, turn, turning: m.w.dot(s) / 2.0, heat }
        };
        self.tally = Tally {
            from: self.step,
            then: self.things.iter().map(then).collect(),
            earth: (self.earth.p.get(), self.earth.l.get(), self.earth.shift, self.earth.heat),
            warmed: vec![Sum::default(); n],
            impulse: vec![VecSum::default(); n + 1],
            sizes: vec![(0.0, 0.0); n + 1],
            own_twist: vec![VecSum::default(); n + 1],
            seen: vec![Seen::default(); n * (n + 1)],
            unsolved: false,
        };
        self.did = crate::step::Did::default();
    }

    /// The books of one body, or of everything together, by an observer. Earth
    /// is part of everything, unless the observer is pushed about: Earth would
    /// then seem to be thrown around with all its mass.
    pub fn balance(&self, by: Id, of: Option<Id>) -> Balance {
        let (n, k) = (self.things.len(), by.0 as usize);
        let t = &self.tally;
        let inertial = !matches!(self.things[k].part, Part::Body(ref b) if !b.held)
            || t.impulse[k].get() == V3::ZERO && t.sizes[k].0 == 0.0;
        let with_earth = of.is_none() && inertial;
        let mut b = Balance {
            steps: self.step - t.from,
            inertial,
            with_earth,
            single: of.is_some(),
            solved: !t.unsolved,
            ..Balance::default()
        };
        let (r0, v0) = (t.then[k].at, t.then[k].v);
        let (r1, v1) = (self.things[k].at, self.things[k].motion().v);
        for (i, thing) in self.things.iter().enumerate() {
            let Some(body) = thing.loose() else { continue };
            if of.is_some_and(|o| o.0 as usize != i) {
                continue;
            }
            let (a, z, m) = (&t.then[i], thing.motion(), body.mass);
            let (u0, u1) = (a.v - v0, z.v - v1);
            b.momentum += (u1 - u0) * m;
            let (l0, l1) = ((a.at - r0).cross(u0 * m), (thing.at - r1).cross(u1 * m));
            b.angular += (l1 - l0) + (body.s - a.s);
            b.kinetic += m * (u1 - u0).dot(u1 + u0) / 2.0 + (z.w.dot(body.s) / 2.0 - a.turning);
            let fell = m * self.gravity * (thing.at.y - a.at.y);
            if with_earth {
                b.potential += fell;
            }
            let heat = body.heat - a.heat;
            b.internal += heat;
            b.heat_in += if of.is_some() { heat } else { t.warmed[i].get() };
            let seen = &t.seen[k * (n + 1) + i];
            b.impulse += t.impulse[i].get();
            b.twist += seen.twist.get();
            b.all_work += seen.work.get();
            b.work += if of.is_some() { seen.work.get() } else { seen.by_earth.get() };
            b.apparent_impulse -= (v1 - v0) * m;
            b.apparent_twist += seen.apparent_twist.get();
            b.apparent_work += seen.apparent_work.get();
            b.momentum_size += t.sizes[i].0 + m * (u0.length() + u1.length() + (v1 - v0).length());
            let far = (a.at - r0).length().max((thing.at - r1).length()) + (r1 - r0).length();
            b.angular_size += far * (t.sizes[i].0 + m * (u0.length() + u1.length()))
                + t.sizes[i].1
                + body.s.length()
                + a.s.length();
            // Holding something still is solved to a small part of what it would
            // gain by falling for one step.
            let falls = self.gravity * self.h;
            b.energy_size += 1e-9 * m * falls * falls;
            b.energy_size += m * (u0.length_squared() + u1.length_squared()) / 2.0
                + z.w.dot(body.s) / 2.0
                + a.turning
                + fell.abs()
                + heat.abs();
        }
        if with_earth {
            let (p, l, shift, heat) = t.earth;
            let (dp, dl) = (self.earth.p.get() - p, self.earth.l.get() - l);
            b.momentum += dp;
            // About the observer, who passes by while Earth moves a little.
            b.angular += dl - r1.cross(dp) - (r1 - r0).cross(p) + v1.cross(self.earth.shift - shift);
            b.kinetic -= v1.dot(dp);
            b.internal += self.earth.heat - heat;
            let seen = &t.seen[k * (n + 1) + n];
            b.impulse += t.impulse[n].get();
            b.twist += seen.twist.get();
            b.all_work += seen.work.get();
            b.momentum_size += t.sizes[n].0;
            b.angular_size += t.sizes[n].1 + (r1.length() + r0.length()) * (dp.length() + p.length());
            b.energy_size += (v1.dot(dp)).abs() + (self.earth.heat - heat).abs();
            // Everything pushes on something else in here.
            (b.work, b.heat_in) = (0.0, 0.0);
        }
        b
    }

    /// Steps since the books were begun.
    pub fn steps_kept(&self) -> u64 {
        self.step - self.tally.from
    }

    pub fn at_start(&self, of: Id) -> Start {
        let t = &self.tally.then[of.0 as usize];
        Start { position: t.at, velocity: t.v, spin: t.s, attitude: t.turn }
    }

    /// The spin of one body about its own centre.
    pub fn own_spin(&self, of: Id) -> OwnSpin {
        let i = of.0 as usize;
        let (a, m) = (&self.tally.then[i], self.things[i].motion());
        let s = self.spin(of);
        let energy = m.w.dot(s) / 2.0;
        OwnSpin {
            change: s - a.s,
            twist: self.tally.own_twist[i].get(),
            size: self.tally.sizes[i].1 + s.length() + a.s.length(),
            energy: (energy - a.turning, energy),
        }
    }

    /// Kinetic energy of everything that can move, for an observer.
    pub fn kinetic_energy(&self, by: Id) -> f64 {
        let v = self.thing(by).motion().v;
        let one = |t: &crate::world::Thing| {
            let m = t.motion();
            t.loose().map_or(0.0, |b| b.mass * (m.v - v).length_squared() / 2.0 + m.w.dot(b.s) / 2.0)
        };
        self.things.iter().map(one).sum()
    }

    /// Energy stored between everything and Earth, from the ground up.
    pub fn potential_energy(&self) -> f64 {
        self.things.iter().map(|t| t.loose().map_or(0.0, |b| b.mass * self.gravity * t.at.y)).sum()
    }

    /// Heat made by all impacts and rubbing since the scene began.
    pub fn heat(&self) -> f64 {
        self.earth.heat + self.things.iter().map(|t| t.loose().map_or(0.0, |b| b.heat)).sum::<f64>()
    }
}
