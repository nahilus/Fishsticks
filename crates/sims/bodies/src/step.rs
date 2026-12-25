//! Moving forward in time. See docs/engine/integration.md.
//!
//! Every push is written to the record in the same call that applies it, so a
//! force that is not recorded cannot act.

use crate::force::{Drag, End, Force, Pair};
use crate::world::{NodeKind, World};
use fs_core::V3;
use fs_core::math::{cross_z, exp, spin_cross};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Method {
    /// Second order; energy error stays bounded. The default.
    Leapfrog,
    /// First order; gains energy steadily. For comparison only.
    Euler,
    /// Fourth order; very accurate, but loses energy slowly.
    RungeKutta,
}

/// Deliberate bugs. Tests switch one on and require a law to break.
#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sabotage {
    /// Pair forces act on the first body only.
    OneSided,
    /// Gravity falls as 1/r.
    WrongPower,
    /// Friction and drag heat go missing.
    LostHeat,
    /// Everything is pushed slightly, without a record.
    Nudge,
    /// Children are not corrected for their anchor's movement.
    ForgetParent,
    /// Drag acts relative to the solver frame, not the medium.
    WrongFrame,
}

/// An impulse given to one body.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Push {
    pub cause: usize,
    pub on: usize,
    pub by: End,
    pub impulse: V3,
    /// From the body's centre to where it acts.
    pub arm: V3,
    /// Acts at the positions the step ends with, rather than starts with.
    pub at_end: bool,
    /// Force times movement of the point it acts on, by the solver frame.
    pub work: f64,
    /// Force times movement of the other end, if that end is held from outside.
    /// This is the work the outside agent does on a spring it holds.
    pub outside_work: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Stored {
    pub cause: usize,
    pub a: usize,
    pub b: End,
    pub change: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Warmed {
    pub cause: usize,
    pub on: usize,
    /// The body on the other side of the rubbing, if any.
    pub with: End,
    pub heat: f64,
}

/// What one step did.
#[derive(Clone, Debug, Default)]
pub(crate) struct Record {
    pub pushes: Vec<Push>,
    pub stored: Vec<Stored>,
    pub warmed: Vec<Warmed>,
}

// A record describes the past; it is not part of the state.
impl PartialEq for Record {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// How far everything moves in one drift.
struct Movement {
    bodies: Vec<V3>,
    turns: Vec<f64>,
    time: f64,
}

impl World {
    pub fn step(&mut self) {
        self.record = Record::default();
        self.drag(self.h / 2.0, false);
        match self.method {
            Method::Leapfrog => self.leapfrog(),
            Method::Euler => self.euler(),
            Method::RungeKutta => self.runge_kutta(),
        }
        self.drag(self.h / 2.0, true);
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(Sabotage::Nudge) {
            for b in &mut self.bodies {
                b.p.x += 1e-6 * b.mass;
            }
        }
        self.step += 1;
    }

    pub fn run(&mut self, steps: u64) {
        for _ in 0..steps {
            self.step();
        }
    }

    fn pairs(&self) -> Vec<Pair> {
        let mut out = vec![];
        for (cause, force) in self.forces.iter().enumerate() {
            force.evaluate(self, cause, &mut out);
        }
        out
    }

    fn leapfrog(&mut self) {
        let h = self.h;
        let before = self.pairs();
        for p in &before {
            self.kick(p, p.force * (h / 2.0), false);
        }
        let moved = self.movement(h);
        self.drift(&moved);
        let after = self.pairs();
        for p in &after {
            self.kick(p, p.force * (h / 2.0), true);
        }
        self.account(&before, &after, &moved);
    }

    fn euler(&mut self) {
        let before = self.pairs();
        let moved = self.movement(self.h);
        for p in &before {
            self.kick(p, p.force * self.h, false);
        }
        self.drift(&moved);
        let after = self.pairs();
        self.account(&before, &after, &moved);
    }

    fn runge_kutta(&mut self) {
        let h = self.h;
        let start = self.clone();
        // Slopes at the start, twice in the middle, and at the end.
        let mut slopes: Vec<(Vec<Pair>, Movement)> = vec![(self.pairs(), self.movement(1.0))];
        for part in [0.5, 0.5, 1.0] {
            let (pairs, rates) = slopes.last().unwrap();
            let mut trial = start.clone();
            for p in pairs {
                trial.kick(p, p.force * (part * h), false);
            }
            trial.drift(&rates.scaled(part * h));
            slopes.push((trial.pairs(), trial.movement(1.0)));
        }
        let weigh = [h / 6.0, h / 3.0, h / 3.0, h / 6.0];
        let mut moved = slopes[0].1.scaled(0.0);
        moved.time = h;
        for ((pairs, rates), w) in slopes.iter().zip(weigh) {
            for p in pairs {
                self.kick(p, p.force * w, false);
            }
            for (sum, u) in moved.bodies.iter_mut().zip(&rates.bodies) {
                *sum += *u * w;
            }
            for (sum, u) in moved.turns.iter_mut().zip(&rates.turns) {
                *sum += *u * w;
            }
        }
        self.drift(&moved);
        let after = self.pairs();
        self.account(&slopes[0].0, &after, &moved);
    }

    /// Give `impulse` to a, and the reverse to b.
    fn kick(&mut self, pair: &Pair, impulse: V3, at_end: bool) {
        self.push(pair.cause, pair.a, pair.b, impulse, pair.arm_a, at_end);
        if let End::Body(b) = pair.b {
            #[cfg(feature = "sabotage")]
            if self.sabotage == Some(Sabotage::OneSided) {
                return;
            }
            self.push(pair.cause, b, End::Body(pair.a), -impulse, pair.arm_b, at_end);
        }
    }

    pub(crate) fn push(&mut self, cause: usize, on: usize, by: End, impulse: V3, arm: V3, at_end: bool) {
        let body = &mut self.bodies[on];
        body.p += impulse;
        if body.inertia > 0.0 {
            body.spin += cross_z(arm, impulse);
        }
        self.record.pushes.push(Push { cause, on, by, impulse, arm, at_end, work: 0.0, outside_work: 0.0 });
    }

    fn movement(&self, time: f64) -> Movement {
        Movement {
            bodies: (0..self.bodies.len()).map(|i| self.velocity_of(i) * time).collect(),
            turns: self.bodies.iter().map(|b| b.omega() * time).collect(),
            time,
        }
    }

    /// Move everything. Positions are relative to a parent, so each child moves
    /// by the difference between its own movement and its parent's.
    fn drift(&mut self, moved: &Movement) {
        let shift: Vec<V3> = self
            .nodes
            .iter()
            .map(|n| match n.kind {
                NodeKind::Body(i) => moved.bodies[i],
                NodeKind::Free { velocity } => velocity * moved.time,
                NodeKind::Marker { local } => {
                    let i = self.body_index(n.parent.unwrap()).unwrap();
                    let angle = self.bodies[i].angle;
                    let swing = if moved.turns[i] == 0.0 {
                        V3::ZERO
                    } else {
                        fs_core::math::turn(local, angle + moved.turns[i]) - fs_core::math::turn(local, angle)
                    };
                    moved.bodies[i] + swing
                }
                NodeKind::Gone => V3::ZERO,
            })
            .collect();
        for i in 0..self.nodes.len() {
            let Some(parent) = self.nodes[i].parent else { continue };
            if matches!(self.nodes[i].kind, NodeKind::Marker { .. } | NodeKind::Gone) {
                continue;
            }
            #[cfg(feature = "sabotage")]
            if self.sabotage == Some(Sabotage::ForgetParent) {
                self.nodes[i].offset += shift[i];
                continue;
            }
            self.nodes[i].offset += shift[i] - shift[parent.0 as usize];
        }
        for (i, b) in self.bodies.iter_mut().enumerate() {
            b.angle += moved.turns[i];
            b.proper += moved.time * self.spacetime.clock_rate(b.p, b.mass);
        }
    }

    /// Work from force and movement, and stored energy from positions. The laws
    /// compare the two, so neither may be worked out from the other.
    fn account(&mut self, before: &[Pair], after: &[Pair], moved: &Movement) {
        let mut works = Vec::with_capacity(before.len());
        for (p0, p1) in before.iter().zip(after) {
            let force = (p0.force + p1.force) / 2.0;
            let swing = (p1.arm_a - p0.arm_a, p1.arm_b - p0.arm_b);
            let move_a = moved.bodies[p0.a] + swing.0;
            let move_b = match p0.b {
                End::Body(b) => moved.bodies[b] + swing.1,
                End::Outside(id) => self.node_velocity(id) * moved.time,
            };
            let potential = self.forces[p0.cause].has_potential();
            let held = matches!(p0.b, End::Outside(_));
            works.push((p0.cause, p0.a, force.dot(move_a), if held { force.dot(move_b) } else { 0.0 }));
            if let End::Body(b) = p0.b {
                works.push((p0.cause, b, -force.dot(move_b), 0.0));
            }
            if potential {
                let change = self.forces[p0.cause].potential_change(self, p0, p1.sep, move_a - move_b);
                self.record.stored.push(Stored { cause: p0.cause, a: p0.a, b: p0.b, change });
            }
        }
        // Work belongs to the whole step, so it goes on the first push of each.
        let mut next = 0;
        for push in &mut self.record.pushes {
            if next == works.len() {
                break;
            }
            let (cause, on, work, outside) = works[next];
            if push.cause == cause && push.on == on {
                push.work = work;
                push.outside_work = outside;
                next += 1;
            }
        }
    }

    /// Drag alone, solved exactly over `time` for the relative velocity, so it
    /// can never reverse the motion.
    fn drag(&mut self, time: f64, at_end: bool) {
        for cause in 0..self.forces.len() {
            let Force::Drag { on, medium, law } = self.forces[cause] else { continue };
            let Some(a) = self.body_index(on) else { continue };
            let owner = self.owner_index(medium.anchor);
            // The medium moves with its anchor's body, turning included.
            let arm_b = match owner {
                Some(b) => self.separation(on, self.bodies[b].id),
                None => V3::ZERO,
            };
            let mut flow = match owner {
                Some(b) => self.velocity_of(b) + spin_cross(self.bodies[b].omega(), arm_b),
                None => self.node_velocity(medium.anchor),
            };
            #[cfg(feature = "sabotage")]
            if self.sabotage == Some(Sabotage::WrongFrame) {
                flow = V3::ZERO;
            }
            let u = self.velocity_of(a);
            let slip = u - flow;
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

    pub(crate) fn warm(&mut self, cause: usize, on: usize, with: End, heat: f64) {
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(Sabotage::LostHeat) {
            return;
        }
        self.bodies[on].heat += heat;
        self.record.warmed.push(Warmed { cause, on, with, heat });
    }
}

impl Movement {
    fn scaled(&self, by: f64) -> Self {
        Self {
            bodies: self.bodies.iter().map(|v| *v * by).collect(),
            turns: self.turns.iter().map(|v| v * by).collect(),
            time: self.time * by,
        }
    }
}
