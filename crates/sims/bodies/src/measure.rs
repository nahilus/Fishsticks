//! Measurements. Each needs an observer: `world.velocity(ball).by(train)`.

use crate::force::End;
use crate::world::World;
use fs_core::math::{cross_z, spin_cross, turn};
use fs_core::spacetime::Event;
use fs_core::{Anchor, Approximation, Axes, Id, Measured, Observer, Spacetime, System, V3};

/// How an observer moves relative to the solver frame. Never leaves the crate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Motion {
    pub velocity: V3,
    pub omega: f64,
    pub angle: f64,
}

/// A measurement waiting for its observer.
pub struct Ask<'a, V> {
    world: &'a World,
    of: Anchor,
    answer: fn(&World, &Anchor, &Observer) -> V,
}

impl<V> Ask<'_, V> {
    pub fn by(self, observer: impl Into<Observer>) -> Measured<V> {
        let by = observer.into();
        let value = (self.answer)(self.world, &self.of, &by);
        let at = self.world.clock(&by);
        Measured { value, of: self.of, by, at }
    }
}

/// One force on a body right now, and what makes it.
#[derive(Clone, Debug, PartialEq)]
pub struct ForceOn {
    pub name: &'static str,
    /// The other body, or `None` if it is held from outside.
    pub by: Option<Id>,
    pub force: V3,
    /// Where it acts, from the body's centre.
    pub arm: V3,
}

/// Positions of one thing over time, for one observer.
pub type Path = Vec<Measured<V3>>;

impl World {
    pub fn position(&self, of: impl Into<Anchor>) -> Ask<'_, V3> {
        self.ask(of, |w, of, by| {
            let r = w.between(of, &by.anchor);
            let m = w.motion(by);
            if let Spacetime::Minkowski { c } = w.spacetime {
                // Where it is *now for this observer*, if it goes on as it is.
                // `History::glimpse` uses its real path instead.
                let u = w.anchor_velocity(of);
                let v = m.velocity;
                let t = v.dot(r) / (c * c) / (1.0 - v.dot(u) / (c * c));
                return w.spacetime.change_observer(Event { t, r: r + u * t }, v).r;
            }
            turn(r, -m.angle)
        })
    }

    pub fn velocity(&self, of: impl Into<Anchor>) -> Ask<'_, V3> {
        self.ask(of, |w, of, by| {
            let m = w.motion(by);
            let u = w.spacetime.relative_velocity(w.anchor_velocity(of), m.velocity);
            turn(u - spin_cross(m.omega, w.between(of, &by.anchor)), -m.angle)
        })
    }

    /// Momentum of a body, or of a whole system through its centre of mass.
    pub fn momentum(&self, of: impl Into<Anchor>) -> Ask<'_, V3> {
        self.ask(of, |w, of, by| {
            let m = w.motion(by);
            let one = |id: Id| {
                let b = w.body(id);
                let swept = spin_cross(m.omega, w.between(&Anchor::At(id), &by.anchor));
                w.spacetime.relative_momentum(b.p, b.mass, m.velocity) - swept * b.mass
            };
            turn(w.members(of).iter().map(|&id| one(id)).fold(V3::ZERO, |s, p| s + p), -m.angle)
        })
    }

    /// Kinetic energy, spin included.
    pub fn kinetic_energy(&self, of: impl Into<Anchor>) -> Ask<'_, f64> {
        self.ask(of, |w, of, by| {
            let m = w.motion(by);
            let one = |id: Id| {
                let b = w.body(id);
                let swept = spin_cross(m.omega, w.between(&Anchor::At(id), &by.anchor));
                let p = w.spacetime.relative_momentum(b.p, b.mass, m.velocity) - swept * b.mass;
                let turning = b.omega() - m.omega;
                w.spacetime.kinetic(p, b.mass) + 0.5 * b.inertia * turning * turning
            };
            w.members(of).iter().map(|&id| one(id)).sum()
        })
    }

    /// Angular momentum about the observer's anchor.
    pub fn angular_momentum(&self, of: impl Into<Anchor>) -> Ask<'_, f64> {
        self.ask(of, |w, of, by| {
            let m = w.motion(by);
            let one = |id: Id| {
                let b = w.body(id);
                let r = w.between(&Anchor::At(id), &by.anchor);
                let p = w.spacetime.relative_momentum(b.p, b.mass, m.velocity);
                cross_z(r, p - spin_cross(m.omega, r) * b.mass) + b.spin - b.inertia * m.omega
            };
            w.members(of).iter().map(|&id| one(id)).sum()
        })
    }

    /// Coordinate acceleration, for an observer whose own acceleration and
    /// turning are taken into account (Galilean).
    pub fn acceleration(&self, of: impl Into<Anchor>) -> Ask<'_, V3> {
        self.ask(of, |w, of, by| {
            let m = w.motion(by);
            let r = w.between(of, &by.anchor);
            let u = w.anchor_velocity(of) - m.velocity;
            let turned = u - spin_cross(m.omega, r);
            let a = w.anchor_acceleration(of)
                - w.anchor_acceleration(&by.anchor)
                - spin_cross(w.turning_rate(by), r)
                - spin_cross(m.omega, turned) * 2.0
                - spin_cross(m.omega, spin_cross(m.omega, r));
            turn(a, -m.angle)
        })
    }

    pub fn angle(&self, of: Id) -> Ask<'_, f64> {
        self.ask(of, |w, of, by| {
            let Anchor::At(id) = of else { unreachable!() };
            w.owner(*id).map_or(0.0, |o| w.body(o).angle) - w.motion(by).angle
        })
    }

    pub fn angular_velocity(&self, of: Id) -> Ask<'_, f64> {
        self.ask(of, |w, of, by| {
            let Anchor::At(id) = of else { unreachable!() };
            w.owner(*id).map_or(0.0, |o| w.body(o).omega()) - w.motion(by).omega
        })
    }

    /// Compare two things without naming a frame. Direction is given in axes
    /// that do not turn.
    pub fn relative(&self, a: Id, b: Id) -> (V3, V3) {
        let u = self.spacetime.relative_velocity(self.node_velocity(a), self.node_velocity(b));
        (self.separation(a, b), u)
    }

    /// Every force on a body right now. Rods, pivots and lasting contact report
    /// the average over the last step, since only the motion determines them.
    /// Impacts are not included; see `World::impacts`.
    pub fn forces_on(&self, body: Id) -> Vec<ForceOn> {
        let Some(i) = self.body_index(body) else { return vec![] };
        let id = |i: usize| self.bodies[i].id;
        let mut out = vec![];
        let mut pairs = vec![];
        for (cause, f) in self.forces.iter().enumerate() {
            pairs.clear();
            f.evaluate(self, cause, &mut pairs);
            for p in &pairs {
                if p.a == i {
                    let by = if let End::Body(b) = p.b { Some(id(b)) } else { None };
                    out.push(ForceOn { name: f.name(), by, force: p.force, arm: p.arm_a });
                } else if p.b == End::Body(i) {
                    out.push(ForceOn { name: f.name(), by: Some(id(p.a)), force: -p.force, arm: p.arm_b });
                }
            }
            if let Some((a, medium, force, arm)) = self.drag_now(f) {
                if a == i {
                    out.push(ForceOn { name: f.name(), by: medium.map(id), force, arm: V3::ZERO });
                } else if medium == Some(i) {
                    out.push(ForceOn { name: f.name(), by: Some(id(a)), force: -force, arm });
                }
            }
        }
        for push in
            self.record.pushes.iter().filter(|p| p.on == i && !p.brief && self.found_from_motion(p.cause))
        {
            let by = if let End::Body(b) = push.by { Some(id(b)) } else { None };
            let force = push.impulse / self.h;
            let name = self.cause_name(push.cause);
            // The same point, though the body turned a little during the step.
            let near = 1e-3 + 0.02 * push.arm.length();
            match out.iter_mut().find(|f| f.name == name && f.by == by && (f.arm - push.arm).length() < near)
            {
                Some(same) => same.force += force,
                None => out.push(ForceOn { name, by, force, arm: push.arm }),
            }
        }
        out
    }

    fn body_acceleration(&self, i: usize) -> V3 {
        let b = &self.bodies[i];
        let force = self.forces_on(b.id).iter().fold(V3::ZERO, |s, f| s + f.force);
        self.spacetime.acceleration(b.p, b.mass, force)
    }

    fn angular_acceleration(&self, i: usize) -> f64 {
        let b = &self.bodies[i];
        if b.inertia == 0.0 {
            return 0.0;
        }
        self.forces_on(b.id).iter().map(|f| cross_z(f.arm, f.force)).sum::<f64>() / b.inertia
    }

    pub(crate) fn turning_rate(&self, by: &Observer) -> f64 {
        match (&by.anchor, by.axes) {
            (Anchor::At(id), Axes::Turning) => {
                self.owner_index(*id).map_or(0.0, |i| self.angular_acceleration(i))
            }
            _ => 0.0,
        }
    }

    pub(crate) fn anchor_acceleration(&self, anchor: &Anchor) -> V3 {
        match anchor {
            Anchor::At(id) => {
                let Some(i) = self.owner_index(*id) else { return V3::ZERO };
                let centre = self.body_acceleration(i);
                if self.is_body(*id) {
                    return centre;
                }
                let (r, w) = (self.separation(*id, self.bodies[i].id), self.bodies[i].omega());
                centre + spin_cross(self.angular_acceleration(i), r) + spin_cross(w, spin_cross(w, r))
            }
            Anchor::CentreOfMass(system) => {
                let (mut total, mut sum) = (0.0, V3::ZERO);
                for &id in system.ids() {
                    let i = self.body_index(id).expect("a system holds bodies");
                    total += self.bodies[i].mass;
                    sum += self.body_acceleration(i) * self.bodies[i].mass;
                }
                sum / total
            }
        }
    }

    /// Every simplification in use, with its size now.
    pub fn approximations(&self) -> Vec<Approximation> {
        let mut all: Vec<_> = self.forces.iter().flat_map(|f| f.approximations(self)).collect();
        if self.spacetime == Spacetime::Galilean {
            // The fastest relative speed: twice the largest from any one body.
            let fastest = self
                .bodies
                .iter()
                .map(|b| (self.node_velocity(b.id) - self.node_velocity(Self::START)).length())
                .fold(0.0, f64::max);
            let size = self.spacetime.neglected(2.0 * fastest, self.constants.c);
            all.push(Approximation::new("One shared time", "special relativity", size));
        }
        all
    }

    /// How far an observer's axes have turned from the fixed ones.
    pub fn axes_angle(&self, by: &Observer) -> f64 {
        self.motion(by).angle
    }

    fn ask<V>(&self, of: impl Into<Anchor>, answer: fn(&World, &Anchor, &Observer) -> V) -> Ask<'_, V> {
        Ask { world: self, of: of.into(), answer }
    }

    fn members(&self, of: &Anchor) -> Vec<Id> {
        match of {
            Anchor::At(id) => vec![*id],
            Anchor::CentreOfMass(system) => system.ids().to_vec(),
        }
    }

    /// The observer's own time.
    pub fn clock(&self, by: &Observer) -> f64 {
        match (self.spacetime, &by.anchor) {
            (Spacetime::Minkowski { .. }, Anchor::At(id)) if self.owner(*id).is_some() => {
                self.body(self.owner(*id).unwrap()).proper
            }
            (Spacetime::Minkowski { c }, anchor) => {
                let v = self.anchor_velocity(anchor);
                self.time() * (1.0 - v.length_squared() / (c * c)).sqrt()
            }
            _ => self.time(),
        }
    }

    /// Where `a` is relative to `b`, in fixed axes.
    pub(crate) fn between(&self, a: &Anchor, b: &Anchor) -> V3 {
        // Centres of mass are measured from one member, to keep precision.
        let reference = |x: &Anchor| match x {
            Anchor::At(id) => (*id, V3::ZERO),
            Anchor::CentreOfMass(s) => {
                let first = s.ids()[0];
                (first, self.centre_from(s, first))
            }
        };
        let ((ia, da), (ib, db)) = (reference(a), reference(b));
        self.separation(ia, ib) + (da - db)
    }

    fn centre_from(&self, system: &System, from: Id) -> V3 {
        let (mut total, mut sum) = (0.0, V3::ZERO);
        for &id in system.ids() {
            let b = self.body(id);
            let weight = self.spacetime.energy_weight(b.p, b.mass);
            total += weight;
            sum += self.separation(id, from) * weight;
        }
        sum / total
    }

    pub(crate) fn anchor_velocity(&self, anchor: &Anchor) -> V3 {
        match anchor {
            Anchor::At(id) => self.node_velocity(*id),
            Anchor::CentreOfMass(system) => {
                let (mut total, mut sum) = (0.0, V3::ZERO);
                for &id in system.ids() {
                    let b = self.body(id);
                    total += self.spacetime.energy_weight(b.p, b.mass);
                    sum += b.p;
                }
                sum / total
            }
        }
    }

    pub(crate) fn motion(&self, by: &Observer) -> Motion {
        let velocity = self.anchor_velocity(&by.anchor);
        let turning = match (&by.anchor, by.axes) {
            (Anchor::At(id), Axes::Turning) => self.owner_index(*id),
            _ => None,
        };
        match turning {
            Some(i) => {
                let b = &self.bodies[i];
                Motion { velocity, omega: b.omega(), angle: b.angle }
            }
            None => Motion { velocity, omega: 0.0, angle: 0.0 },
        }
    }
}
