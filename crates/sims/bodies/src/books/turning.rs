//! Books kept in axes that turn. Everything is measured in those axes, and the
//! terms of a′ = a − A − ω̇ × r − 2ω × u − ω × (ω × r) are entered as the work,
//! impulse and torque of the observer's own motion.

use super::{Books, Last};
use crate::force::End;
use crate::world::World;
use fs_core::math::{cross_z, spin_cross, turn};
use fs_core::{Anchor, Observer};

/// Turning rate and angle of an observer's axes.
pub(super) fn axes(world: &World, observer: &Observer) -> (f64, f64) {
    let m = world.motion(observer);
    (m.omega, m.angle)
}

impl Books {
    pub(super) fn enter_turning(&mut self, world: &World, axes: (f64, f64)) {
        let now = self.look(world);
        let h = world.h;
        let ((w0, a0), (w1, a1)) = (self.axes, axes);
        let (v0, v1) = (self.velocity, world.anchor_velocity(&self.observer.anchor));
        let (v, dv, dw) = ((v0 + v1) / 2.0, v1 - v0, w1 - w0);

        for push in &world.record.pushes {
            let Some(on) = self.slot(world, End::Body(push.on)) else { continue };
            let (omega, angle) = if push.late > 0.0 {
                let part = push.late / h;
                (w1 - dw * part, a1 - (a1 - a0) * part)
            } else if push.at_end {
                (w1, a1)
            } else {
                (w0, a0)
            };
            let at = self.place_of(push, on, &now, v1) + push.arm;
            // Work done on the axes themselves is not work on what they carry.
            let shift = |r| (v + spin_cross(omega, r)).dot(push.impulse);
            let work = push.work - shift(at);
            self.all_work.add(work);
            self.momentum_rounding += 2.0 * f64::EPSILON * push.impulse.length();
            let potential = world.potential_cause(push.cause);
            let inside = self.slot(world, push.by).is_some();
            let cause = &mut self.causes[push.cause];
            if inside {
                if !potential {
                    cause.inner_work.add(work);
                }
                continue;
            }
            cause.impulse.add(turn(push.impulse, -angle));
            match push.by {
                End::Outside(id) if potential => {
                    let mut end = world.between(&Anchor::At(id), &self.observer.anchor);
                    let ago = if push.late > 0.0 { push.late } else { h };
                    if push.late > 0.0 || !push.at_end {
                        end -= (world.node_velocity(id) - v) * ago;
                    }
                    cause.work.add(push.outside_work - shift(end));
                }
                _ => cause.work.add(work),
            }
            self.angular_impulse.add(cross_z(at, push.impulse));
            self.angular_rounding += f64::EPSILON * at.length() * push.impulse.length();
        }
        self.enter_stores(world);

        for ((id, a), b) in self.system.ids().iter().zip(&self.last).zip(&now) {
            let body = world.body(*id);
            let (m, i) = (body.mass, body.inertia);
            // Velocity over the axes, still in directions that do not turn.
            let u0 = a.p / m - v0 - spin_cross(w0, a.r);
            let u1 = b.p / m - v1 - spin_cross(w1, b.r);
            let (q0, q1) = (turn(u0, -a0) * m, turn(u1, -a1) * m);
            self.momentum.add(q1 - q0);
            self.kinetic.add((q1 - q0).dot(q1 + q0) / (2.0 * m));
            for (w, angle, r, u) in [(w0, a0, a.r, u0), (w1, a1, b.r, u1)] {
                let slow = -(dv / h + spin_cross(dw / h, r) + spin_cross(w, spin_cross(w, r))) * m;
                let push = slow - spin_cross(w, u) * (2.0 * m);
                self.fictitious_impulse.add(turn(push, -angle) * (h / 2.0));
                self.fictitious_work.add(slow.dot(u) * (h / 2.0));
                self.fictitious_angular.add(cross_z(r, push) * (h / 2.0));
                self.momentum_scale += push.length() * h / 2.0;
                self.angular_scale += r.length() * push.length() * h / 2.0;
            }
            if i > 0.0 {
                let (s0, s1) = (a.spin / i - w0, b.spin / i - w1);
                self.kinetic.add(i * (s1 - s0) * (s0 + s1) / 2.0);
                self.fictitious_work.add(-i * dw * (s0 + s1) / 2.0);
                self.fictitious_angular.add(-i * dw);
            }
            let about = |l: &Last, u, w: f64| cross_z(l.r, u) * m + l.spin - i * w;
            self.angular.add(about(b, u1, w1) - about(a, u0, w0));
            self.internal.add(b.heat - a.heat);
            let carried = m * (v0.length() + v1.length());
            self.momentum_rounding += 4.0 * f64::EPSILON * (a.p.length() + b.p.length() + carried);
            self.angular_rounding +=
                4.0 * f64::EPSILON * (a.r.length() * q0.length() + b.r.length() * q1.length());
        }
        self.axes = axes;
        self.close(v1, now);
    }
}
