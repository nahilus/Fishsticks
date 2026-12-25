//! Measurements. Each needs an observer: `world.velocity(ball).by(train)`.

use crate::world::World;
use fs_core::math::{cross_z, spin_cross, turn};
use fs_core::{Anchor, Axes, Id, Measured, Observer, Spacetime, System, V3};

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

/// Positions of one thing over time, for one observer.
pub type Path = Vec<Measured<V3>>;

impl World {
    pub fn position(&self, of: impl Into<Anchor>) -> Ask<'_, V3> {
        self.ask(of, |w, of, by| {
            let r = w.between(of, &by.anchor);
            turn(r, -w.motion(by).angle)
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
