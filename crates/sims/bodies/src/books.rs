//! The books for one system, as kept by one observer over an interval.
//! See docs/engine/ledger.md.

mod turning;

use crate::force::End;
use crate::step::Push;
use crate::world::World;
use fs_core::math::cross_z;
use fs_core::{Anchor, Id, Observer, Spacetime, Sum, System, V3, VecSum};

/// What one force did to the system.
#[derive(Clone, Debug, Default)]
pub struct Cause {
    pub name: String,
    /// Impulse from outside the system.
    pub impulse: VecSum,
    /// Work done from outside the system.
    pub work: Sum,
    /// Change in energy stored inside the system.
    pub potential: Sum,
    /// Internal energy made inside the system.
    pub heat: Sum,
    /// Work done inside the system by a force with no potential.
    pub inner_work: Sum,
}

#[derive(Clone, Copy, Debug, Default)]
struct Last {
    r: V3,
    m: f64,
    p: V3,
    spin: f64,
    heat: f64,
}

#[derive(Clone, Debug)]
pub struct Books {
    system: System,
    observer: Observer,
    steps: u64,
    velocity: V3,
    /// Turning rate and angle of the observer's axes at the last entry.
    axes: (f64, f64),
    /// Books are kept only for inertial observers in Minkowski spacetime.
    readable: bool,
    last: Vec<Last>,
    /// Moments of the last step when velocities changed: the time left, and how
    /// the observer moved in it and jumped at the start of it.
    turns: Vec<(f64, V3, V3)>,
    pub causes: Vec<Cause>,

    /// Change in kinetic energy.
    pub kinetic: Sum,
    /// Change in internal energy.
    pub internal: Sum,
    /// Heat that came in from rubbing against something outside.
    pub heat_in: Sum,
    /// Change in momentum.
    pub momentum: VecSum,
    /// Change in angular momentum about the observer's anchor.
    pub angular: Sum,
    /// Angular impulse from outside about the observer's anchor.
    pub angular_impulse: Sum,
    /// The same from pushes inside the system. Forces along the line between
    /// two bodies give none, except in Minkowski spacetime for someone who
    /// passes by: when the push crosses from one centre to the other at one
    /// moment for the solver, it does not for them. See docs/laws/rotation.md.
    pub angular_across: Sum,
    /// Work by every force on every body in the system.
    pub all_work: Sum,

    /// What an accelerating observer must add, because no body causes it.
    pub fictitious_impulse: VecSum,
    pub fictitious_work: Sum,
    pub fictitious_angular: Sum,

    /// Largest rounding error the momentum could have gathered.
    pub momentum_rounding: f64,
    /// For an observer who turns, the effects of turning are added up step by
    /// step, so these laws are only as exact as the step. Otherwise zero.
    pub momentum_scale: f64,
    pub angular_scale: f64,
    pub angular_rounding: f64,
    /// Largest rounding error the energy could have gathered.
    pub energy_rounding: f64,
    /// Largest energy that has moved, to compare errors with.
    pub energy_scale: f64,
}

/// The way between two places at one moment for the solver, as someone moving at
/// `v` measures it. For them the two moments differ, which does not matter to
/// angular momentum: something free moves along its own momentum.
fn stretch(st: Spacetime, r: V3, v: V3) -> V3 {
    let Spacetime::Minkowski { c } = st else { return r };
    let g = fs_core::spacetime::gamma_of_speed(v, c);
    r + v * (r.dot(v) * g * g / (c * c * (g + 1.0)))
}

impl Books {
    pub fn open(world: &World, system: System, observer: impl Into<Observer>) -> Self {
        let observer = observer.into();
        let causes = world.forces.iter().map(|f| Cause { name: f.name().into(), ..Default::default() });
        let mut books = Self {
            steps: 0,
            velocity: world.anchor_velocity(&observer.anchor),
            axes: turning::axes(world, &observer),
            readable: true,
            last: vec![],
            turns: vec![],
            causes: causes.collect(),
            kinetic: Sum::default(),
            internal: Sum::default(),
            heat_in: Sum::default(),
            momentum: VecSum::default(),
            angular: Sum::default(),
            angular_impulse: Sum::default(),
            angular_across: Sum::default(),
            all_work: Sum::default(),
            fictitious_impulse: VecSum::default(),
            fictitious_work: Sum::default(),
            fictitious_angular: Sum::default(),
            momentum_rounding: 0.0,
            momentum_scale: 0.0,
            angular_scale: 0.0,
            angular_rounding: 0.0,
            energy_rounding: 0.0,
            energy_scale: 0.0,
            system,
            observer,
        };
        books.last = books.look(world);
        books
    }

    pub fn system(&self) -> &System {
        &self.system
    }

    pub fn observer(&self) -> &Observer {
        &self.observer
    }

    /// False if this observer accelerated in Minkowski spacetime. There is then
    /// no single "now" over which to add up a system.
    pub fn readable(&self) -> bool {
        self.readable
    }

    pub fn steps(&self) -> u64 {
        self.steps
    }

    pub fn potential(&self) -> f64 {
        self.causes.iter().map(|c| c.potential.get()).sum()
    }

    pub fn work(&self) -> f64 {
        self.causes.iter().map(|c| c.work.get()).sum()
    }

    pub fn inner_work(&self) -> f64 {
        self.causes.iter().map(|c| c.inner_work.get()).sum()
    }

    pub fn heat(&self) -> f64 {
        self.causes.iter().map(|c| c.heat.get()).sum()
    }

    pub fn impulse(&self) -> V3 {
        self.causes.iter().map(|c| c.impulse.get()).fold(V3::ZERO, |s, j| s + j)
    }

    /// What is left when everything in Eq. 8.2 is counted. This is the error of
    /// the method, and it is never moved into another line.
    pub fn energy_error(&self) -> f64 {
        self.kinetic.get() + self.potential() + self.internal.get()
            - self.work()
            - self.heat_in.get()
            - self.fictitious_work.get()
    }

    fn look(&self, world: &World) -> Vec<Last> {
        let see = |&id: &Id| {
            let b = world.body(id);
            let r = world.between(&Anchor::At(id), &self.observer.anchor);
            Last { r, m: b.mass, p: b.p, spin: b.spin, heat: b.heat }
        };
        self.system.ids().iter().map(see).collect()
    }

    fn slot(&self, world: &World, body: End) -> Option<usize> {
        match body {
            End::Body(i) => self.system.ids().binary_search(&world.bodies[i].id).ok(),
            End::Outside(_) => None,
        }
    }

    /// Enter what the last step did. Call after every step.
    pub fn enter(&mut self, world: &World) {
        let turns = world.record.turns.iter().map(|t| {
            let (moved, jump) = world.anchor_turn(&self.observer.anchor, t);
            (t.late, moved, jump)
        });
        self.turns = turns.collect();
        let axes = turning::axes(world, &self.observer);
        if self.axes.0 != 0.0 || axes.0 != 0.0 || self.axes.1 != 0.0 {
            self.enter_turning(world, axes);
            return;
        }
        let st = world.spacetime;
        let now = self.look(world);
        let (v0, v1) = (self.velocity, world.anchor_velocity(&self.observer.anchor));
        let (v, dv) = ((v0 + v1) / 2.0, v1 - v0);
        if dv != V3::ZERO && st != Spacetime::Galilean {
            self.readable = false;
        }

        for push in &world.record.pushes {
            let Some(on) = self.slot(world, End::Body(push.on)) else { continue };
            self.momentum_rounding += 2.0 * f64::EPSILON * push.impulse.length();
            let inside = self.slot(world, push.by).is_some();
            let held = matches!(push.by, End::Outside(_));
            let potential = world.potential_cause(push.cause);
            let (impulse, energy) = st.relative_push(push.impulse, push.work + push.rest, v);
            let work = energy - push.rest;
            self.all_work.add(work);
            let cause = &mut self.causes[push.cause];
            if inside {
                if !potential {
                    cause.inner_work.add(work);
                }
                if st != Spacetime::Galilean {
                    let at = stretch(st, self.place_of(push, on, &now, v1), v) + push.arm;
                    self.angular_across.add(cross_z(at, impulse));
                    self.angular_rounding += f64::EPSILON * at.length() * impulse.length();
                }
                continue;
            }
            cause.impulse.add(impulse);
            if potential && held {
                cause.work.add(st.relative_push(push.impulse, push.outside_work, v).1);
            } else {
                cause.work.add(work);
            }
            let at = stretch(st, self.place_of(push, on, &now, v1), v) + push.arm;
            self.angular_impulse.add(cross_z(at, impulse));
            self.angular_rounding += f64::EPSILON * at.length() * impulse.length();
        }
        self.enter_stores(world);

        for ((id, a), b) in self.system.ids().iter().zip(&self.last).zip(&now) {
            let body = world.body(*id);
            let m = body.mass;
            let dp = b.p - a.p;
            // An observer's own change of velocity is entered apart, so that a
            // very heavy body's small recoil is not lost.
            let (dp_seen, dk) = if a.m == m {
                st.relative_push(dp, st.kinetic_change(a.p, b.p, m), v)
            } else {
                // Rest mass was made from motion, or the reverse.
                let rest = (m - a.m) * world.constants.c * world.constants.c;
                let (dp, de) = st.relative_push(dp, st.energy(b.p, m) - st.energy(a.p, a.m), v);
                (dp, de - rest)
            };
            if dp != V3::ZERO {
                let size = st.energy(a.p, a.m) + st.energy(b.p, m) + v.dot(dp).abs();
                self.energy_rounding += 8.0 * f64::EPSILON * size;
            }
            self.momentum.add(dp_seen);
            self.kinetic.add(dk);
            if dv != V3::ZERO {
                let mean = (st.velocity(a.p, m) + st.velocity(b.p, m)) / 2.0 - v;
                self.momentum.add(-dv * m);
                self.fictitious_impulse.add(-dv * m);
                self.kinetic.add(-m * dv.dot(mean));
                self.fictitious_work.add(-m * dv.dot(mean));
                // The observer's velocity can jump within the step. What is
                // left changes evenly.
                let mut even = dv;
                for (t, &(_, moved, jump)) in world.record.turns.iter().zip(&self.turns) {
                    let r = b.r - (t.since[world.body_index(*id).unwrap()].0 - moved);
                    self.fictitious_angular.add(-m * cross_z(r, jump));
                    even -= jump;
                }
                self.fictitious_angular.add(-m * cross_z((a.r + b.r) / 2.0, even));
            }
            if body.inertia > 0.0 {
                let (w0, w1) = (a.spin / body.inertia, b.spin / body.inertia);
                self.kinetic.add((b.spin - a.spin) * (w0 + w1) / 2.0);
            }
            let (p0, p1) = (st.relative_momentum(a.p, a.m, v0), st.relative_momentum(b.p, m, v1));
            let moved = stretch(st, b.r - a.r, v);
            self.angular.add(cross_z(moved, (p0 + p1) / 2.0));
            let middle = stretch(st, (a.r + b.r) / 2.0, v);
            self.angular.add(cross_z(middle, dp_seen - dv * m));
            self.angular.add(b.spin - a.spin);
            self.internal.add(b.heat - a.heat);
            // An observer's velocity carries rounding too, and a heavy body makes it large.
            let carried = m * (v0.length() + v1.length());
            self.momentum_rounding += 2.0 * f64::EPSILON * (a.p.length() + b.p.length() + carried);
            self.angular_rounding += 4.0
                * f64::EPSILON
                * ((a.r.length() + b.r.length()) * (p0.length() + p1.length() + carried)
                    + a.spin.abs()
                    + b.spin.abs());
        }
        self.close(v1, now);
    }

    /// Where a body was, from the observer, when it was pushed.
    fn place_of(&self, push: &Push, on: usize, now: &[Last], velocity: V3) -> V3 {
        if push.late > 0.0 && self.turns.iter().any(|t| t.0 == push.late) {
            let moved = self.turns.iter().find(|t| t.0 == push.late).unwrap().1;
            now[on].r - (push.since - moved)
        } else if push.late > 0.0 {
            now[on].r - (push.since - velocity * push.late)
        } else if push.at_end {
            now[on].r
        } else {
            self.last[on].r
        }
    }

    /// Energy stored by forces, and heat. The same for every observer.
    fn enter_stores(&mut self, world: &World) {
        for s in &world.record.stored {
            let a = self.slot(world, End::Body(s.a)).is_some();
            let b = matches!(s.b, End::Outside(_)) || self.slot(world, s.b).is_some();
            if a && b {
                self.causes[s.cause].potential.add(s.change);
            }
        }
        for w in &world.record.warmed {
            if self.slot(world, End::Body(w.on)).is_some() {
                self.causes[w.cause].heat.add(w.heat);
                if self.slot(world, w.with).is_none() {
                    self.heat_in.add(w.heat);
                }
            }
        }
    }

    fn close(&mut self, velocity: V3, now: Vec<Last>) {
        self.energy_scale = self.energy_scale.max(
            self.kinetic.get().abs() + self.potential().abs() + self.internal.get().abs() + self.work().abs(),
        );
        self.velocity = velocity;
        self.last = now;
        self.steps += 1;
    }
}

impl World {
    pub(crate) fn potential_cause(&self, cause: usize) -> bool {
        self.forces.get(cause).is_some_and(|f| f.has_potential(self.spacetime))
    }

    /// Step, and enter each step in the books.
    pub fn run_with(&mut self, steps: u64, books: &mut [&mut Books]) {
        for _ in 0..steps {
            self.step();
            for b in books.iter_mut() {
                b.enter(self);
            }
        }
    }
}
