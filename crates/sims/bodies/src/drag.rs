//! Resistance from a medium. Book section 6.4.

use crate::force::{Drag, End, Force};
#[cfg(feature = "sabotage")]
use crate::step::Sabotage;
use crate::world::World;
use fs_core::V3;
use fs_core::math::{cross_z, exp, spin_cross};

/// Motion of a body relative to the medium around it.
struct Slip {
    body: usize,
    medium: Option<usize>,
    /// From the medium's body to this one.
    arm: V3,
    velocity: V3,
}

impl World {
    fn slip(&self, force: &Force) -> Option<Slip> {
        let Force::Drag { on, medium, .. } = force else { return None };
        let body = self.body_index(*on)?;
        let owner = self.owner_index(medium.anchor);
        // The medium moves with its anchor's body, turning included.
        let (arm, flow) = match owner {
            Some(b) => {
                let arm = self.separation(*on, self.bodies[b].id);
                (arm, self.velocity_of(b) + spin_cross(self.bodies[b].omega(), arm))
            }
            None => (V3::ZERO, self.node_velocity(medium.anchor)),
        };
        #[cfg(feature = "sabotage")]
        let flow = if self.sabotage == Some(Sabotage::WrongFrame) { V3::ZERO } else { flow };
        Some(Slip { body, medium: owner, arm, velocity: self.velocity_of(body) - flow })
    }

    /// Drag at this instant: the body, the medium's body, the force and its arm.
    pub(crate) fn drag_now(&self, force: &Force) -> Option<(usize, Option<usize>, V3, V3)> {
        let Force::Drag { law, .. } = force else { return None };
        let s = self.slip(force)?;
        let push = match law {
            Drag::Linear { b } => -s.velocity * *b,
            Drag::Quadratic { k } => -s.velocity * (*k * s.velocity.length()),
        };
        Some((s.body, s.medium, push, s.arm))
    }

    /// Drag alone, solved exactly over `time` for the relative velocity, so it
    /// can never reverse the motion.
    pub(crate) fn drag(&mut self, time: f64, at_end: bool) {
        for cause in 0..self.forces.len() {
            let Force::Drag { medium, law, .. } = self.forces[cause] else { continue };
            let Some(Slip { body: a, medium: owner, arm: arm_b, velocity: slip }) =
                self.slip(&self.forces[cause])
            else {
                continue;
            };
            let u = self.velocity_of(a);
            let speed = slip.length();
            if speed == 0.0 {
                continue;
            }
            let along = slip / speed;
            let mut ease = 1.0 / self.bodies[a].mass;
            if let Some(b) = owner {
                let other = &self.bodies[b];
                ease += 1.0 / other.mass;
                if other.inertia > 0.0 {
                    let lever = cross_z(arm_b, along);
                    ease += lever * lever / other.inertia;
                }
            }
            let speed_at = |t: f64| match law {
                Drag::Linear { b } => speed * exp(-b * ease * t),
                Drag::Quadratic { k } => speed / (1.0 + k * ease * speed * t),
            };
            let force_at = |v: f64| match law {
                Drag::Linear { b } => b * v,
                Drag::Quadratic { k } => k * v * v,
            };
            let impulse = |v: f64| -along * ((speed - v) / ease);
            // Simpson's rule for force × slip and force × movement.
            let (mut heat, mut work_a, mut work_b) = (0.0, 0.0, 0.0);
            for (t, weight) in [(0.0, 1.0), (0.5, 4.0), (1.0, 1.0)] {
                let v = speed_at(t * time);
                let force = -along * force_at(v);
                let w = weight * time / 6.0;
                heat += w * force_at(v) * v;
                work_a += w * force.dot(u + impulse(v) / self.bodies[a].mass);
                // The medium's speed where the drag acts, turning included.
                work_b -= w * force.dot(u + impulse(v) / self.bodies[a].mass - along * v);
            }
            let total = impulse(speed_at(time));
            let by = owner.map_or(End::Outside(medium.anchor), End::Body);
            self.push(cause, a, by, total, V3::ZERO, at_end);
            self.record.pushes.last_mut().unwrap().work = work_a;
            if let Some(b) = owner {
                #[cfg(feature = "sabotage")]
                if self.sabotage == Some(Sabotage::OneSided) {
                    continue;
                }
                self.push(cause, b, End::Body(a), -total, arm_b, at_end);
                self.record.pushes.last_mut().unwrap().work = work_b;
                self.warm(cause, b, End::Body(a), heat);
            }
        }
    }
}
