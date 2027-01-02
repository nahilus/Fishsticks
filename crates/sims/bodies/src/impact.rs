//! Collisions at their exact moment, between the kicks of a step.
//! See docs/engine/contact.md.

use crate::force::{End, Force};
use crate::step::Movement;
use crate::world::World;
use fs_core::{Spacetime, V3};

/// A step with more collisions than this has got stuck.
const MOST: usize = 10_000;

#[derive(Clone, Copy, Debug)]
struct Hit {
    after: f64,
    cause: usize,
    a: usize,
    b: End,
}

impl World {
    /// Move freely for `h`, stopping at every collision on the way. Returns the
    /// whole movement.
    pub(crate) fn fly(&mut self, h: f64) -> Movement {
        let mut total = self.movement(0.0);
        total.time = h;
        let start = self.record.pushes.len();
        let mut left = h;
        for _ in 0..MOST {
            let hit = self.next_hit(left);
            let moved = self.movement(hit.map_or(left, |x| x.after));
            self.drift(&moved);
            left -= moved.time;
            for (sum, d) in total.bodies.iter_mut().zip(&moved.bodies) {
                *sum += *d;
            }
            for (sum, d) in total.turns.iter_mut().zip(&moved.turns) {
                *sum += *d;
            }
            let Some(hit) = hit else { break };
            let first = self.record.pushes.len();
            self.collide(&hit);
            for p in &mut self.record.pushes[first..] {
                p.late = left;
                // Turned into the movement since the push once that is known.
                p.since = total.bodies[p.on];
            }
        }
        for p in self.record.pushes[start..].iter_mut().filter(|p| p.late > 0.0) {
            p.since = total.bodies[p.on] - p.since;
        }
        total
    }

    fn next_hit(&self, within: f64) -> Option<Hit> {
        let mut best: Option<Hit> = None;
        let mut offer = |hit: Hit| {
            if best.is_none_or(|b| hit.after < b.after) {
                best = Some(hit);
            }
        };
        for (cause, f) in self.forces.iter().enumerate() {
            match *f {
                Force::Collisions { .. } => {
                    for a in 0..self.bodies.len() {
                        for b in a + 1..self.bodies.len() {
                            if let Some(after) = self.meeting(a, b, within) {
                                offer(Hit { after, cause, a, b: End::Body(b) });
                            }
                        }
                    }
                }
                Force::Wall { anchor, normal, half, .. } => {
                    for a in 0..self.bodies.len() {
                        if self.owner_index(anchor) == Some(a) {
                            continue;
                        }
                        let u = self.velocity_of(a) - self.node_velocity(anchor);
                        let approach = -u.dot(normal);
                        if approach <= 0.0 {
                            continue;
                        }
                        let r = self.separation(self.bodies[a].id, anchor);
                        let radius = self.bodies[a].solid.round().unwrap_or(0.0);
                        let after = (r.dot(normal) - radius) / approach;
                        // Slightly behind the wall is rounding; far behind is
                        // the other side.
                        if after > within || after < -1e-9 * (within + radius / approach) {
                            continue;
                        }
                        let along = V3::new(-normal.y, normal.x, 0.0);
                        if (r + u * after).dot(along).abs() <= half {
                            offer(Hit { after: after.max(0.0), cause, a, b: End::Outside(anchor) });
                        }
                    }
                }
                _ => {}
            }
        }
        best
    }

    /// When two round bodies touch, if they do so within the time.
    fn meeting(&self, a: usize, b: usize, within: f64) -> Option<f64> {
        let radius = |i: usize| self.bodies[i].solid.round().unwrap_or(0.0);
        let reach = radius(a) + radius(b);
        let s = self.separation(self.bodies[a].id, self.bodies[b].id);
        let w = self.velocity_of(a) - self.velocity_of(b);
        // |s + w t| = reach
        let closing = -s.dot(w);
        if closing <= 0.0 {
            return None;
        }
        let gap = (s.length() - reach) * (s.length() + reach);
        if gap <= 0.0 {
            return Some(0.0);
        }
        let speed = w.length_squared();
        let under = closing * closing - speed * gap;
        if under < 0.0 {
            return None;
        }
        let t = gap / (closing + under.sqrt());
        (t <= within).then_some(t)
    }

    fn collide(&mut self, hit: &Hit) {
        match (&self.forces[hit.cause], hit.b) {
            (&Force::Collisions { bounce }, End::Body(b)) => self.collide_pair(hit.cause, hit.a, b, bounce),
            (&Force::Wall { anchor, normal, bounce, .. }, _) => {
                let i = hit.a;
                let (p, m) = (self.bodies[i].p, self.bodies[i].mass);
                let v = self.node_velocity(anchor);
                // Turn the motion around in the wall's own frame.
                let seen = self.spacetime.relative_momentum(p, m, v);
                let turned = seen - normal * ((1.0 + bounce) * seen.dot(normal));
                let new = self.spacetime.relative_momentum(turned, m, -v);
                let impulse = if self.spacetime == Spacetime::Galilean { turned - seen } else { new - p };
                let work = self.spacetime.kinetic_change(p, p + impulse, m);
                self.push(hit.cause, i, hit.b, impulse, V3::ZERO, false);
                self.record.pushes.last_mut().unwrap().work = work;
            }
            _ => unreachable!("only walls and collisions have hits"),
        }
    }

    /// Worked out where the pair's total momentum along the line between them is
    /// zero, then taken back.
    fn collide_pair(&mut self, cause: usize, a: usize, b: usize, bounce: f64) {
        let n = self.separation(self.bodies[a].id, self.bodies[b].id).normalize_or_zero();
        let st = self.spacetime;
        let (ma, mb) = (self.bodies[a].mass, self.bodies[b].mass);
        let (pa, pb) = (self.bodies[a].p, self.bodies[b].p);
        let Spacetime::Minkowski { c } = st else {
            let mu = ma * mb / (ma + mb);
            let approach = (pa / ma - pb / mb).dot(n);
            let impulse = -n * ((1.0 + bounce) * mu * approach);
            let works = [(a, pa, ma, impulse), (b, pb, mb, -impulse)];
            for (i, p, m, j) in works {
                let by = End::Body(if i == a { b } else { a });
                self.push(cause, i, by, j, V3::ZERO, false);
                // Force times movement: the mean velocity during the impact.
                self.record.pushes.last_mut().unwrap().work = j.dot(p + j / 2.0) / m;
            }
            // From the impulse and the approach and separation speeds.
            let heat = 0.5 * mu * (1.0 - bounce * bounce) * approach * approach;
            if heat != 0.0 {
                self.warm(cause, a, End::Body(b), heat / 2.0);
                self.warm(cause, b, End::Body(a), heat / 2.0);
            }
            return;
        };
        let (ea, eb) = (st.energy(pa, ma), st.energy(pb, mb));
        // Moving along the line between them as fast as the pair does. There the
        // push is along that line, and so it is for the solver, which makes it
        // turn nothing.
        let v = n * ((pa + pb).dot(n) * (c * c / (ea + eb)));
        for (i, p, m, e) in [(a, pa, ma, ea), (b, pb, mb, eb)] {
            let seen = st.relative_momentum(p, m, v);
            let turned = seen - n * ((1.0 + bounce) * seen.dot(n));
            // Each keeps its energy in this frame. What motion loses becomes
            // rest mass.
            let new_mass = if bounce == 1.0 {
                m
            } else {
                let e_seen = st.energy(seen, m);
                (e_seen * e_seen - turned.length_squared() * c * c).max(0.0).sqrt() / (c * c)
            };
            let new = st.relative_momentum(turned, new_mass, -v);
            if new_mass != m {
                let body = &mut self.bodies[i];
                (body.mass, body.inertia) = (new_mass, body.solid.inertia(new_mass));
            }
            let by = End::Body(if i == a { b } else { a });
            self.push(cause, i, by, new - p, V3::ZERO, false);
            let rest = (new_mass - m) * c * c;
            let push = self.record.pushes.last_mut().unwrap();
            (push.work, push.rest) = (st.energy(new, new_mass) - e - rest, rest);
            if new_mass != m {
                self.warm(cause, i, by, rest);
            }
        }
    }

    pub(crate) fn has_impacts(&self) -> bool {
        self.forces.iter().any(|f| matches!(f, Force::Collisions { .. } | Force::Wall { .. }))
    }

    /// Turn momenta about the magnetic field for a time `t`. The speed stays
    /// the same because the force is always at right angles to the motion.
    pub(crate) fn turn_in_fields(&mut self, t: f64, at_end: bool) {
        for cause in 0..self.forces.len() {
            let Force::Field { anchor, e, b } = self.forces[cause] else { continue };
            let v = self.node_velocity(anchor);
            let (_, b) = self.spacetime.relative_fields(e, b, -v);
            let size = b.length();
            if size == 0.0 {
                continue;
            }
            let axis = b / size;
            for i in 0..self.bodies.len() {
                let body = &self.bodies[i];
                if body.charge == 0.0 {
                    continue;
                }
                let p = body.p;
                let angle = -body.charge * size * t / (self.spacetime.gamma(p, body.mass) * body.mass);
                let along = axis * p.dot(axis);
                let across = p - along;
                let (s, c) = (fs_core::math::sin(angle), fs_core::math::cos(angle));
                let mut new = along + across * c + axis.cross(across) * s;
                new *= p.length() / new.length().max(f64::MIN_POSITIVE);
                #[cfg(feature = "sabotage")]
                if self.sabotage == Some(crate::step::Sabotage::MagneticWork) {
                    new = p + axis.cross(p) * angle;
                }
                // Force times movement, which is at right angles to it.
                let work = (new - p).dot(new + p) / (2.0 * self.spacetime.gamma(p, body.mass) * body.mass);
                let by = self.owner_index(anchor).map_or(End::Outside(anchor), End::Body);
                self.push(cause, i, by, new - p, V3::ZERO, at_end);
                self.record.pushes.last_mut().unwrap().work = work;
            }
        }
    }
}
