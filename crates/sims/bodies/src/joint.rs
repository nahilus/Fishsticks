//! Rods and pivots. The force is whatever keeps the joint together, so it is
//! found from the motion: once so that positions fit at the end of the step,
//! and once so that velocities do (the RATTLE method).
//! See docs/engine/integration.md.

use crate::force::{End, Force, arm, end};
use crate::step::Movement;
use crate::world::World;
use fs_core::math::{cross_z, turn};
use fs_core::{Id, V3};

/// Joints are met to this fraction of their size, near the limit of rounding.
const TIGHT: f64 = 1e-14;
const MOST_ROUNDS: usize = 2000;

#[derive(Clone, Copy)]
struct Joint {
    cause: usize,
    a: End,
    b: End,
    arm_a: V3,
    arm_b: V3,
    sep: V3,
    /// Rod length, or `None` for a pivot.
    length: Option<f64>,
}

/// Where the bodies were before the joints were solved.
struct Start {
    bodies: Vec<(V3, f64)>,
    /// Pushes recorded before.
    pushes: usize,
    at_end: bool,
}

impl World {
    pub(crate) fn has_joints(&self) -> bool {
        self.forces.iter().any(|f| matches!(f, Force::Rod { .. } | Force::Pivot { .. }))
    }

    fn joints(&self) -> Vec<Joint> {
        let make = |cause, a: Id, b: Id, length| Joint {
            cause,
            a: end(self, a),
            b: end(self, b),
            arm_a: arm(self, a),
            arm_b: arm(self, b),
            sep: self.separation(a, b),
            length,
        };
        let joint = |(cause, f): (usize, &Force)| match *f {
            Force::Rod { a, b, length } => Some(make(cause, a, b, Some(length))),
            Force::Pivot { a, b } => Some(make(cause, a, b, None)),
            _ => None,
        };
        self.forces.iter().enumerate().filter_map(joint).collect()
    }

    /// How far, and how much, an end moves in time `t`.
    fn reach(&self, end: End, arm: V3, t: f64) -> V3 {
        match end {
            End::Body(i) => {
                let turned = self.bodies[i].omega() * t;
                let swing = if turned == 0.0 { V3::ZERO } else { turn(arm, turned) - arm };
                self.velocity_of(i) * t + swing
            }
            End::Outside(id) => self.node_velocity(id) * t,
        }
    }

    fn end_velocity(&self, end: End, arm: V3) -> V3 {
        match end {
            End::Body(i) => self.velocity_of(i) + fs_core::math::spin_cross(self.bodies[i].omega(), arm),
            End::Outside(id) => self.node_velocity(id),
        }
    }

    /// How easily an impulse along `n` changes the ends' relative velocity:
    /// one over the effective mass.
    pub(crate) fn ease(&self, end: End, arm: V3, n: V3) -> f64 {
        let End::Body(i) = end else { return 0.0 };
        let b = &self.bodies[i];
        let lever = cross_z(arm, n);
        1.0 / b.mass + if b.inertia > 0.0 { lever * lever / b.inertia } else { 0.0 }
    }

    fn pull(&mut self, j: &Joint, impulse: V3, start: &Start) {
        for (on, by, arm, impulse) in [(j.a, j.b, j.arm_a, impulse), (j.b, j.a, j.arm_b, -impulse)] {
            if let End::Body(i) = on {
                #[cfg(feature = "sabotage")]
                if self.sabotage == Some(crate::step::Sabotage::OneSided) && on == j.b {
                    continue;
                }
                let new = self.record.pushes.len();
                // Rounds of the solver add up to one push per joint and end.
                let same = self.record.pushes[start.pushes..]
                    .iter()
                    .rposition(|p| p.cause == j.cause && p.on == i && p.by == by && p.arm == arm)
                    .map(|k| k + start.pushes);
                self.push(j.cause, i, by, impulse, arm, start.at_end);
                if let Some(k) = same {
                    self.record.pushes.truncate(new);
                    self.record.pushes[k].impulse += impulse;
                }
            }
        }
    }

    fn start_joints(&self, at_end: bool) -> Start {
        let bodies = self.bodies.iter().map(|b| (b.p, b.spin)).collect();
        Start { bodies, pushes: self.record.pushes.len(), at_end }
    }

    /// Give each joint's total impulse once, from where the bodies started.
    /// Hundreds of small rounds would each leave their own rounding.
    fn finish_joints(&mut self, start: &Start) {
        for (body, &(p, spin)) in self.bodies.iter_mut().zip(&start.bodies) {
            (body.p, body.spin) = (p, spin);
        }
        for push in &self.record.pushes[start.pushes..] {
            let body = &mut self.bodies[push.on];
            body.p += push.impulse;
            if body.inertia > 0.0 {
                body.spin += cross_z(push.arm, push.impulse);
            }
        }
    }

    /// Choose impulses now so that every joint fits after the coming drift.
    pub(crate) fn hold_positions(&mut self) {
        let joints = self.joints();
        let start = self.start_joints(false);
        let h = self.h;
        for _ in 0..MOST_ROUNDS {
            let mut worst = 0.0f64;
            for j in &joints {
                let moved = self.reach(j.a, j.arm_a, h) - self.reach(j.b, j.arm_b, h);
                match j.length {
                    Some(length) => {
                        let next = j.sep + moved;
                        // |next|² − L², halved.
                        let miss = 0.5 * (next.length_squared() - length * length);
                        let ease =
                            self.ease(j.a, j.arm_a, j.sep / length) + self.ease(j.b, j.arm_b, j.sep / length);
                        worst = worst.max(miss.abs() / (length * length));
                        self.pull(j, -j.sep * (miss / (h * ease * next.dot(j.sep))), &start);
                    }
                    None => {
                        let next = j.sep + moved;
                        let size = j.arm_a.length() + j.arm_b.length() + moved.length() + 1e-3;
                        worst = worst.max(next.length() / size);
                        let impulse = self.stop(j, next / h);
                        self.pull(j, impulse, &start);
                    }
                }
            }
            if worst <= TIGHT {
                break;
            }
        }
        self.finish_joints(&start);
    }

    /// Remove any velocity that would break a joint.
    pub(crate) fn hold_velocities(&mut self) {
        let joints = self.joints();
        let start = self.start_joints(true);
        for _ in 0..MOST_ROUNDS {
            let mut worst = 0.0f64;
            for j in &joints {
                let (ua, ub) = (self.end_velocity(j.a, j.arm_a), self.end_velocity(j.b, j.arm_b));
                let u = ua - ub;
                let size = ua.length() + ub.length();
                if size == 0.0 {
                    continue;
                }
                match j.length {
                    Some(_) => {
                        let n = j.sep.normalize();
                        let ease = self.ease(j.a, j.arm_a, n) + self.ease(j.b, j.arm_b, n);
                        worst = worst.max(u.dot(n).abs() / size);
                        self.pull(j, -n * (u.dot(n) / ease), &start);
                    }
                    None => {
                        worst = worst.max(u.length() / size);
                        let impulse = self.stop(j, u);
                        self.pull(j, impulse, &start);
                    }
                }
            }
            if worst <= TIGHT {
                break;
            }
        }
        self.finish_joints(&start);
        // These act at the end, over half a step, like the start ones.
        let h = self.h;
        for k in 0..self.record.pushes.len() {
            let p = self.record.pushes[k];
            if !p.at_end || !self.is_joint(p.cause) {
                continue;
            }
            // The movement over this step, as already entered for the start push.
            let start = self
                .record
                .pushes
                .iter()
                .find(|q| q.cause == p.cause && q.on == p.on && q.by == p.by && !q.at_end)
                .map(|q| q.moved);
            if let Some((mine, other)) = start {
                let p = &mut self.record.pushes[k];
                p.work = p.impulse.dot(mine) / h;
                if matches!(p.by, End::Outside(_)) {
                    p.outside_work = p.impulse.dot(other) / h;
                }
            }
        }
    }

    /// The impulse that changes the ends' relative velocity by −u.
    fn stop(&self, j: &Joint, u: V3) -> V3 {
        // K u: the change in relative velocity for a unit impulse, a 2×2 matrix.
        let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
        for (end, arm) in [(j.a, j.arm_a), (j.b, j.arm_b)] {
            if let End::Body(i) = end {
                let b = &self.bodies[i];
                let (m, k) = (1.0 / b.mass, if b.inertia > 0.0 { 1.0 / b.inertia } else { 0.0 });
                xx += m + k * arm.y * arm.y;
                xy -= k * arm.x * arm.y;
                yy += m + k * arm.x * arm.x;
            }
        }
        let det = xx * yy - xy * xy;
        V3::new(-(yy * u.x - xy * u.y) / det, -(xx * u.y - xy * u.x) / det, 0.0)
    }

    fn is_joint(&self, cause: usize) -> bool {
        matches!(self.forces.get(cause), Some(Force::Rod { .. } | Force::Pivot { .. }))
    }

    /// Work from force and movement for the joint impulses given at the start.
    pub(crate) fn joint_work(&mut self, moved: &Movement) {
        let travel = |w: &World, end: End, arm: V3| match end {
            End::Body(i) => {
                let swing = if moved.turns[i] == 0.0 { V3::ZERO } else { turn(arm, moved.turns[i]) - arm };
                moved.bodies[i] + swing
            }
            End::Outside(id) => w.node_velocity(id) * moved.time,
        };
        for k in 0..self.record.pushes.len() {
            let p = self.record.pushes[k];
            if !self.is_joint(p.cause) {
                continue;
            }
            let mine = travel(self, End::Body(p.on), p.arm);
            let other = travel(self, p.by, V3::ZERO);
            let p = &mut self.record.pushes[k];
            p.moved = (mine, other);
            p.work = p.impulse.dot(mine) / moved.time;
            if matches!(p.by, End::Outside(_)) {
                p.outside_work = p.impulse.dot(other) / moved.time;
            }
        }
    }

    /// Forces that are known only from the motion they allow.
    pub(crate) fn found_from_motion(&self, cause: usize) -> bool {
        self.is_joint(cause) || cause >= self.forces.len()
    }

    pub(crate) fn cause_name(&self, cause: usize) -> &'static str {
        self.forces.get(cause).map_or("Contact", |f| f.name())
    }
}
