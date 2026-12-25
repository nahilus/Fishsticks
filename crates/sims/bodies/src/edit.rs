//! Changes made by hand, from outside the scene.

use crate::force::Force;
use crate::solid::Solid;
use crate::world::{NodeKind, World};
use fs_core::{Id, V3};

impl World {
    /// Put a body at `offset` from `anchor`, keeping its motion.
    pub fn place(&mut self, id: Id, anchor: Id, offset: V3) {
        let parent = self.parent(id).expect("the start marker cannot be moved");
        let offset = offset + self.separation(anchor, parent);
        self.node_mut(id).offset = offset;
    }

    /// Find how things press and pull on each other in a world just built or
    /// changed, which is otherwise known only once a step has been made. The
    /// state stays as it is.
    pub fn feel(&mut self) {
        let mut next = self.clone();
        next.step();
        self.record = next.record;
    }

    /// Give a body a velocity relative to `anchor`.
    pub fn set_velocity(&mut self, id: Id, anchor: Id, velocity: V3) {
        let u = self.combine(self.node_velocity(anchor), velocity);
        let spacetime = self.spacetime;
        match self.body_index(id) {
            Some(i) => {
                let b = &mut self.bodies[i];
                b.p = spacetime.momentum(u, b.mass);
            }
            None => {
                if let NodeKind::Free { velocity } = &mut self.node_mut(id).kind {
                    *velocity = u;
                }
            }
        }
    }

    /// Change mass or shape. Velocity and angular velocity stay as they are.
    pub fn reshape(&mut self, id: Id, mass: f64, solid: Solid) {
        assert!(mass > 0.0, "mass must be positive");
        let Some(i) = self.body_index(id) else { return };
        let (u, omega) = (self.velocity_of(i), self.bodies[i].omega());
        let p = self.spacetime.momentum(u, mass);
        let b = &mut self.bodies[i];
        b.inertia = solid.inertia(mass);
        (b.mass, b.solid, b.p, b.spin) = (mass, solid, p, b.inertia * omega);
    }

    pub fn set_charge(&mut self, id: Id, charge: f64) {
        if let Some(i) = self.body_index(id) {
            self.bodies[i].charge = charge;
        }
    }

    pub fn set_angle(&mut self, id: Id, angle: f64, omega: f64) {
        if let Some(i) = self.body_index(id) {
            let b = &mut self.bodies[i];
            (b.angle, b.spin) = (angle, b.inertia * omega);
        }
    }

    pub fn rename(&mut self, id: Id, name: &str) {
        self.node_mut(id).name = name.into();
    }

    pub fn remove_force(&mut self, index: usize) -> Force {
        self.record = Default::default();
        self.grips.clear();
        self.forces.remove(index)
    }
}
