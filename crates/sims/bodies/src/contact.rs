//! Impact, friction and resting contact between solid shapes.
//! See docs/engine/contact.md.
//!
//! A step is divided at every impact, so that each part is a whole leapfrog
//! step that ends when two surfaces meet. Contacts that last are solved
//! together: once so that no gap closes during the drift, and once so that no
//! surfaces approach at the end of it, as for rods.

use crate::force::{End, Force, Pair, Surface};
use crate::joint::Joint;
use crate::step::{Movement, Record};
use crate::touch::{Feature, Features, Key, Pace, first_meeting, halve, swing, touching};
use crate::world::World;
use fs_core::math::spin_cross;
use fs_core::{Id, V3, v3};
use serde::{Deserialize, Serialize};

/// After this many impacts in one step the rest are treated as not bouncing,
/// and all bodies that touch are solved together.
const MANY: usize = 64;
/// After this many, the step gives up looking for more and says so.
const MOST: usize = 1000;
const MOST_ROUNDS: usize = 20_000;
/// Solved until surfaces move by less than this fraction of the speeds at play.
const TIGHT: f64 = 1e-13;

/// The force of a lasting contact at the end of the last step. The next step
/// starts its search from here, so it is part of the state.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grip {
    key: Key,
    normal: f64,
    along: f64,
}

/// One point where two bodies pressed on each other in the last step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    /// Index of the force in `World::forces`.
    pub cause: usize,
    pub a: Id,
    /// The other body, or the anchor of a floor held from outside.
    pub b: Id,
    /// From a's centre to the point.
    pub arm: V3,
    /// Points from b to a.
    pub normal: V3,
    /// Average force on `a` over the step, without impacts.
    pub force: V3,
    pub gap: f64,
    /// Speed of a's surface over b's, along the normal turned by −90°.
    pub slip: f64,
    /// Static friction holds it.
    pub stuck: bool,
}

/// One point of an impact in the last step. Everything here is about the two
/// surfaces relative to each other, so all observers agree on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    pub cause: usize,
    pub a: Id,
    pub b: Id,
    pub arm: V3,
    pub normal: V3,
    /// Speeds along the normal, measured before and after.
    pub approach: f64,
    pub separation: f64,
    /// Slip before and after.
    pub slip: (f64, f64),
    /// Impulse on `a` along the normal and along the surface.
    pub impulse: f64,
    pub rub: f64,
    /// Mass that resists the push at this point, turning included.
    pub effective_mass: f64,
    /// Heat from the bounce, and from friction.
    pub heat: f64,
    pub friction_heat: f64,
    /// What the surface asked for, and what was used. They differ when the
    /// next bounce would be too short for the time step.
    pub bounce: f64,
    pub used: f64,
    /// Points solved together with this one, itself included.
    pub points: usize,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Held {
    f: Feature,
    n: V3,
    t: V3,
    arm_a: V3,
    arm_b: V3,
    ease_n: f64,
    ease_t: f64,
    jn: f64,
    jt: f64,
    stuck: bool,
    /// Approach speed at which this counts as an impact.
    limit: f64,
    /// Speed of opening that the solver must reach.
    target: f64,
}

#[derive(Clone, Copy)]
enum Stage {
    /// No gap may close during a drift of this length.
    Place(f64),
    /// No surfaces may approach now.
    Pace,
}

struct Hit {
    after: f64,
    key: Key,
    /// Acceleration of every body, contact included.
    rates: Vec<Pace>,
}

impl World {
    pub(crate) fn paces(&self) -> Vec<Pace> {
        (0..self.bodies.len()).map(|i| (self.velocity_of(i), self.bodies[i].omega())).collect()
    }

    fn pace_in(&self, paces: &[Pace], end: End) -> Pace {
        match end {
            End::Body(i) => paces[i],
            End::Outside(id) => (self.node_velocity(id), 0.0),
        }
    }

    fn pace_of(&self, end: End) -> Pace {
        match end {
            End::Body(i) => (self.velocity_of(i), self.bodies[i].omega()),
            End::Outside(id) => (self.node_velocity(id), 0.0),
        }
    }

    // ---- one step -------------------------------------------------------

    /// Everything between the two half steps of drag.
    pub(crate) fn contact_step(&mut self) {
        let h = self.h;
        let mut left = h;
        let mut total = self.movement(0.0);
        let mut impacts = 0;
        loop {
            let start = self.paces();
            let before = self.pairs();
            let saved: Vec<(V3, f64)> = self.bodies.iter().map(|b| (b.p, b.spin)).collect();
            let mark = self.record.mark();
            let grips = self.grips.clone();

            let striking = self.set_off(&before, left, &start);
            let hit = if impacts < MOST { self.next_impact(left, &start, striking) } else { None };
            let Some(hit) = hit else {
                self.go(&before, left, h - left, h, &mut total);
                break;
            };
            self.record.back_to(mark);
            for (b, (p, spin)) in self.bodies.iter_mut().zip(saved) {
                (b.p, b.spin) = (p, spin);
            }
            self.grips = grips;
            let mut span = hit.after;
            if left - span <= 1e-12 * h {
                span = left;
            }
            let ends = h - (left - span);
            if span > 0.0 {
                self.set_off(&before, span, &start);
                self.go(&before, span, h - left, ends, &mut total);
                let from = self.record.pushes.len();
                self.hold(Stage::Pace, Some(hit.key), None);
                self.stamp(from, ends, &total);
            }
            left -= span;
            impacts += 1;
            if impacts == MOST {
                self.record.unsolved = true;
            }
            let from = self.record.pushes.len();
            self.strike(&hit, impacts > MANY);
            self.stamp(from, ends, &total);
            if left <= 0.0 {
                break;
            }
        }
        for p in self.record.pushes.iter_mut().filter(|p| p.late > 0.0) {
            p.since = total.bodies[p.on] - p.since;
        }
    }

    /// The first half of a leapfrog step of length `span`. Returns touching
    /// features that approach too fast to be held.
    fn set_off(&mut self, before: &[Pair], span: f64, start: &[Pace]) -> Features {
        self.record.from = self.record.pushes.len();
        self.record.span = span;
        for p in before {
            self.kick(p, p.force * (span / 2.0), false);
        }
        self.turn_in_fields(span / 2.0, false);
        self.hold(Stage::Place(span), None, Some(start))
    }

    /// The rest of it, except for holding velocities at the end.
    fn go(&mut self, before: &[Pair], span: f64, starts: f64, ends: f64, total: &mut Movement) {
        let from = self.record.from;
        self.stamp(from, starts, total);
        self.record.drift = self.paces();
        let flying = self.record.pushes.len();
        let moved = self.fly(span);
        for (sum, d) in total.bodies.iter_mut().zip(&moved.bodies) {
            *sum += *d;
        }
        for p in &mut self.record.pushes[flying..] {
            // Collisions of other kinds were timed within this part only.
            p.since = total.bodies[p.on] - if p.late > 0.0 { p.since } else { V3::ZERO };
            p.late += self.h - ends;
            p.at_end = p.late == 0.0;
        }
        self.joint_work(&moved);
        let after = self.pairs();
        let ending = self.record.pushes.len();
        self.turn_in_fields(span / 2.0, true);
        for p in &after {
            self.kick(p, p.force * (span / 2.0), true);
        }
        self.stamp(ending, ends, total);
        self.account(before, &after, &moved);
    }

    /// Say when pushes happened, if not at either end of the step.
    fn stamp(&mut self, from: usize, elapsed: f64, total: &Movement) {
        let h = self.h;
        for p in &mut self.record.pushes[from..] {
            p.at_end = elapsed > 0.0;
            if elapsed > 0.0 && elapsed < h {
                p.late = h - elapsed;
                p.since = total.bodies[p.on];
            }
        }
    }

    /// When and where surfaces next meet, if both keep accelerating as now.
    fn next_impact(&self, span: f64, start: &[Pace], striking: Features) -> Option<Hit> {
        let now = self.paces();
        let rates: Vec<Pace> = now
            .iter()
            .zip(start)
            .map(|(b, a)| ((b.0 - a.0) * (2.0 / span), (b.1 - a.1) * (2.0 / span)))
            .collect();
        let approach = |f: &Feature| -f.opening(start[f.a], self.pace_in(start, f.b), 0.0);
        if let Some(f) = striking.iter().reduce(|x, y| if approach(y) > approach(x) { y } else { x }) {
            return Some(Hit { after: 0.0, key: f.key(), rates });
        }
        let mut best = None::<crate::touch::Meeting>;
        for all in self.features(span, &now) {
            let within = best.as_ref().map_or(span, |m| m.after);
            let skip = |f: &Feature| self.record.holding.contains(&f.key());
            if let Some(m) = first_meeting(&all, |e| self.pace_in(&now, e), within, skip)
                && best.as_ref().is_none_or(|b| m.after < b.after)
            {
                best = Some(m);
            }
        }
        let m = best?;
        // The drift takes the mean velocity of its own length, so a part that
        // ends at the impact has a different one. Find the length that fits.
        let f = m.feature;
        let mean = |e: End, t: f64| match e {
            End::Body(i) => (start[i].0 + rates[i].0 * (t / 2.0), start[i].1 + rates[i].1 * (t / 2.0)),
            End::Outside(_) => self.pace_of(e),
        };
        let gap = |t: f64| f.gap_at(mean(End::Body(f.a), t), mean(f.b, t), t);
        let after = if gap(span) <= 0.0 { halve(0.0, span, |t| gap(t) > 0.0).0 } else { m.after };
        Some(Hit { after, key: f.key(), rates })
    }

    // ---- lasting contact ------------------------------------------------

    fn grasp(&self, f: Feature, before: &[Pace], kicked: &[Pace], span: f64) -> Held {
        let n = f.normal();
        let t = v3(n.y, -n.x, 0.0);
        let (arm_a, arm_b) = (f.arm_a(), f.arm_b());
        let a = End::Body(f.a);
        let at = |paces: &[Pace]| {
            let ((ua, wa), (ub, wb)) = (self.pace_in(paces, a), self.pace_in(paces, f.b));
            (ua + spin_cross(wa, arm_a)) - (ub + spin_cross(wb, arm_b))
        };
        let (u0, u1) = (at(before), at(kicked));
        // Turning alone changes the approach speed by this much in a step.
        let ((ua, wa), (ub, wb)) = (self.pace_in(before, a), self.pace_in(before, f.b));
        let swings = if f.rolls_a() { 0.0 } else { wa * wa * arm_a.length() }
            + if f.rolls_b() { 0.0 } else { wb * wb * arm_b.length() + 2.0 * wb.abs() * (ua - ub).length() }
            + f.curve() * (ua - ub).length_squared();
        let pull = if span > 0.0 { (u1 - u0).length() * (2.0 * self.h / span) } else { 0.0 };
        let noise = f64::EPSILON * (ua.length() + ub.length());
        let limit = 1e-9 * ((ua - ub).length() + wa.abs() * arm_a.length())
            + 1e-6 * pull
            + 64.0 * noise
            + swings * span;
        let grip = self.grips.iter().find(|g| g.key == f.key());
        let (jn, jt) = grip.map_or((0.0, 0.0), |g| (g.normal * span / 2.0, g.along * span / 2.0));
        Held {
            f,
            n,
            t,
            arm_a,
            arm_b,
            ease_n: self.ease(a, arm_a, n) + self.ease(f.b, arm_b, n),
            ease_t: self.ease(a, arm_a, t) + self.ease(f.b, arm_b, t),
            jn,
            jt,
            stuck: u0.dot(t).abs() <= limit,
            limit,
            target: 0.0,
        }
    }

    /// Keep lasting contacts and joints together. `but` names a pair that is
    /// about to collide. Returns features that approach too fast.
    fn hold(&mut self, stage: Stage, but: Option<Key>, start: Option<&[Pace]>) -> Features {
        let span = self.record.span;
        let now = self.paces();
        // Velocities before the push that is to be resisted.
        let before = start.map_or_else(|| self.record.drift.clone(), <[Pace]>::to_vec);
        let mut held: Vec<Held> = vec![];
        let mut striking = vec![];
        let skip = {
            #[cfg(feature = "sabotage")]
            let skip = self.sabotage == Some(crate::step::Sabotage::SoftGround);
            #[cfg(not(feature = "sabotage"))]
            let skip = false;
            skip
        };
        if !skip {
            for all in self.features(0.0, &now) {
                for f in touching(&all, |e| self.pace_in(&before, e)) {
                    if but.is_some_and(|b| pair(b) == pair(f.key())) {
                        continue;
                    }
                    let one = self.grasp(f, &before, &now, span);
                    let opening = f.opening(before[f.a], self.pace_in(&before, f.b), 0.0);
                    if -opening > one.limit {
                        striking.push(f);
                    } else {
                        held.push(one);
                    }
                }
            }
        }
        // A little of any overlap is undone in each step, by no more than the
        // forces at play could do. It is a real push and is entered as one.
        if let Stage::Place(t) = stage {
            for k in &mut held {
                let kick = self.point_speed(k, &now) - self.point_speed(k, &before);
                k.target = ((k.f.gap + 0.1 * kick.length() * t).min(0.0) - k.f.gap) / t;
            }
        }
        let joints = self.joints();
        self.solve(&mut held, stage, &joints, 1.0);
        if let Stage::Pace = stage {
            self.end_joint_work();
        }
        if let Stage::Place(_) = stage {
            self.record.holding = held.iter().map(|k| k.f.key()).collect();
        }
        let drift = match stage {
            Stage::Place(_) => self.paces(),
            Stage::Pace => self.record.drift.clone(),
        };
        let back = matches!(stage, Stage::Pace);
        self.grips.clear();
        for k in &held {
            let (a, b) = (self.pace_in(&drift, End::Body(k.f.a)), self.pace_in(&drift, k.f.b));
            let mean_a = mean(a, k.arm_a, k.f.rolls_a(), span, back);
            let mean_b = mean(b, k.arm_b, k.f.rolls_b(), span, back);
            self.enter_push(k, back, mean_a, mean_b, false);
            let slip = (mean_a - mean_b).dot(k.t);
            if !k.stuck {
                self.share_heat(k, -k.jt * slip);
            }
            self.record.contacts.push((*k, slip));
            if span > 0.0 {
                let (normal, along) = (k.jn * 2.0 / span, k.jt * 2.0 / span);
                self.grips.push(Grip { key: k.f.key(), normal, along });
            }
        }
        striking
    }

    /// Hold at the end of the whole step, once drag is done.
    pub(crate) fn hold_at_end(&mut self) {
        self.hold(Stage::Pace, None, None);
    }

    fn point_now(&self, k: &Held) -> V3 {
        let ((ua, wa), (ub, wb)) = (self.pace_of(End::Body(k.f.a)), self.pace_of(k.f.b));
        (ua + spin_cross(wa, k.arm_a)) - (ub + spin_cross(wb, k.arm_b))
    }

    fn point_speed(&self, k: &Held, paces: &[Pace]) -> V3 {
        let ((ua, wa), (ub, wb)) = (self.pace_in(paces, End::Body(k.f.a)), self.pace_in(paces, k.f.b));
        (ua + spin_cross(wa, k.arm_a)) - (ub + spin_cross(wb, k.arm_b))
    }

    /// Apply the total impulse of one contact, with its work.
    fn enter_push(&mut self, k: &Held, at_end: bool, mean_a: V3, mean_b: V3, brief: bool) {
        let j = k.n * k.jn + k.t * k.jt;
        if j == V3::ZERO {
            return;
        }
        self.push(k.f.cause, k.f.a, k.f.b, j, k.arm_a, at_end);
        let p = self.record.pushes.last_mut().unwrap();
        (p.work, p.outside_work, p.brief) = (j.dot(mean_a), j.dot(mean_b), brief);
        if let End::Body(b) = k.f.b {
            #[allow(unused_mut)]
            let mut arm = k.arm_b;
            #[cfg(feature = "sabotage")]
            match self.sabotage {
                Some(crate::step::Sabotage::OneSided) => return,
                Some(crate::step::Sabotage::SplitPoint) => arm *= 0.9,
                _ => {}
            }
            self.push(k.f.cause, b, End::Body(k.f.a), -j, arm, at_end);
            let p = self.record.pushes.last_mut().unwrap();
            (p.work, p.brief) = (-j.dot(mean_b), brief);
        }
    }

    /// Half to each side. What is outside keeps its half to itself.
    fn share_heat(&mut self, k: &Held, heat: f64) {
        if heat == 0.0 {
            return;
        }
        self.warm(k.f.cause, k.f.a, k.f.b, heat / 2.0);
        if let End::Body(b) = k.f.b {
            self.warm(k.f.cause, b, End::Body(k.f.a), heat / 2.0);
        }
    }

    // ---- the solver -----------------------------------------------------

    fn nudge(&mut self, k: &Held, j: V3) {
        for (end, arm, j) in [(End::Body(k.f.a), k.arm_a, j), (k.f.b, k.arm_b, -j)] {
            if let End::Body(i) = end {
                let b = &mut self.bodies[i];
                b.p += j;
                if b.inertia > 0.0 {
                    b.spin += fs_core::math::cross_z(arm, j);
                }
            }
        }
    }

    /// Find impulses so that surfaces do not pass through each other, contact
    /// only pushes, and friction stays within its limit. Goes over the contacts
    /// again and again until nothing changes. Leaves momenta as they were: the
    /// totals are in `held`, and are applied when they are recorded.
    fn solve(&mut self, held: &mut [Held], stage: Stage, joints: &[Joint], rough: f64) {
        if held.is_empty() {
            match stage {
                Stage::Place(h) => self.hold_positions(h),
                Stage::Pace => self.settle_joints(),
            }
            return;
        }
        let saved: Vec<(V3, f64)> = self.bodies.iter().map(|b| (b.p, b.spin)).collect();
        let now = self.paces();
        let mut scale = 0.0f64;
        let mut fastest = 0.0f64;
        for k in held.iter() {
            let warm = k.jn.abs() * k.ease_n;
            scale = scale.max(self.point_speed(k, &now).length() + k.target.abs() + warm);
            fastest = fastest.max(self.pace_of(End::Body(k.f.a)).0.length() + self.pace_of(k.f.b).0.length());
        }
        // Nothing can be told apart below rounding.
        let least = TIGHT * scale + 8.0 * f64::EPSILON * fastest;
        let (slide_only, glue, pull) = self.solver_bugs();
        for k in held.iter() {
            self.nudge(k, k.n * k.jn + k.t * k.jt);
        }
        let mut rounds = 0;
        loop {
            // First to a rest, then see which grips were too weak.
            loop {
                rounds += 1;
                let mut worst = match stage {
                    Stage::Place(h) => self.place_round(joints, h),
                    Stage::Pace => self.pace_round(joints),
                } / (10.0 * crate::joint::TIGHT);
                for k in held.iter_mut() {
                    let (a, b) = (self.pace_of(End::Body(k.f.a)), self.pace_of(k.f.b));
                    let opening = match stage {
                        Stage::Place(h) => k.f.gap_change(a, b, h) / h,
                        Stage::Pace => self.point_now(k).dot(k.n),
                    };
                    let mut jn = k.jn - (opening - k.target) / k.ease_n;
                    if !pull {
                        jn = jn.max(0.0);
                    }
                    let dn = jn - k.jn;
                    self.nudge(k, k.n * dn);
                    k.jn = jn;
                    worst = worst.max(dn.abs() * k.ease_n / least);

                    let s = k.f.surface;
                    let most = if glue {
                        f64::INFINITY
                    } else {
                        rough * if k.stuck && !slide_only { s.stick } else { s.slide } * k.jn.max(0.0)
                    };
                    if most == 0.0 && k.jt == 0.0 {
                        continue;
                    }
                    let (a, b) = (self.pace_of(End::Body(k.f.a)), self.pace_of(k.f.b));
                    let slip = match stage {
                        Stage::Place(h) => {
                            mean(a, k.arm_a, k.f.rolls_a(), h, false)
                                - mean(b, k.arm_b, k.f.rolls_b(), h, false)
                        }
                        Stage::Pace => self.point_now(k),
                    }
                    .dot(k.t);
                    let jt = (k.jt - slip / k.ease_t).clamp(-most, most);
                    let dt = jt - k.jt;
                    self.nudge(k, k.t * dt);
                    k.jt = jt;
                    worst = worst.max(dt.abs() * k.ease_t / least);
                }
                // Also false for a number that is not one.
                if worst <= 1.0 {
                    break;
                }
                if rounds >= MOST_ROUNDS {
                    self.record.unsolved = true;
                    break;
                }
            }
            let mut slipped = false;
            for k in held.iter_mut().filter(|k| k.stuck && !glue) {
                let most = rough * k.f.surface.stick * k.jn;
                if k.jt.abs() >= most * (1.0 - 1e-9) && (k.jn > 0.0 || k.jt != 0.0) {
                    let slides = match stage {
                        Stage::Place(h) => {
                            let (a, b) = (self.pace_of(End::Body(k.f.a)), self.pace_of(k.f.b));
                            mean(a, k.arm_a, k.f.rolls_a(), h, false)
                                - mean(b, k.arm_b, k.f.rolls_b(), h, false)
                        }
                        Stage::Pace => self.point_now(k),
                    }
                    .dot(k.t);
                    if slides.abs() > 1e-9 * scale + 100.0 * least {
                        k.stuck = false;
                        slipped = true;
                    }
                }
            }
            if !slipped || rounds >= MOST_ROUNDS {
                break;
            }
        }
        if joints.is_empty() {
            for (b, (p, spin)) in self.bodies.iter_mut().zip(saved) {
                (b.p, b.spin) = (p, spin);
            }
        } else {
            // Joints have entered their own pushes. Take back only contact's.
            for k in held.iter() {
                self.nudge(k, -(k.n * k.jn + k.t * k.jt));
            }
        }
    }

    /// Whether friction is always kinetic, has no limit, or contact can pull.
    fn solver_bugs(&self) -> (bool, bool, bool) {
        #[cfg(feature = "sabotage")]
        {
            use crate::step::Sabotage;
            let is = |s| self.sabotage == Some(s);
            (is(Sabotage::WeakGrip), is(Sabotage::Glue), is(Sabotage::Sticky))
        }
        #[cfg(not(feature = "sabotage"))]
        (false, false, false)
    }

    // ---- impact ---------------------------------------------------------

    /// One pair collides, or everything that touches does if `together`.
    fn strike(&mut self, hit: &Hit, together: bool) {
        self.record.from = self.record.pushes.len();
        let now = self.paces();
        let mut held: Vec<Held> = vec![];
        for all in self.features(0.0, &now) {
            let Some(first) = all.first() else { continue };
            if !together && pair(first.key()) != pair(hit.key) {
                continue;
            }
            let mut found = touching(&all, |e| self.pace_in(&now, e));
            // The one that was aimed for may still be a hair apart.
            if let Some(f) = all.iter().find(|f| f.key() == hit.key)
                && !found.iter().any(|g| g.key() == hit.key)
                && !found.iter().any(|g| {
                    let place = if g.a == f.a { g.arm_a() } else { g.arm_b() };
                    (place - f.arm_a()).length() < 100.0 * f.slop
                })
            {
                found.push(*f);
            }
            for f in found {
                let mut k = self.grasp(f, &now, &now, 0.0);
                (k.jn, k.jt) = (0.0, 0.0);
                if self.point_speed(&k, &now).dot(k.n) <= k.limit {
                    held.push(k);
                }
            }
        }
        if held.is_empty() {
            return;
        }
        let zero = (V3::ZERO, 0.0);
        let rate = |e: End| if let End::Body(i) = e { hit.rates[i] } else { zero };
        let mut soft = together;
        for k in &held {
            let approach = -self.point_speed(k, &now).dot(k.n);
            let ((ga, aa), (gb, ab)) = (rate(End::Body(k.f.a)), rate(k.f.b));
            let closing = -((ga + spin_cross(aa, k.arm_a)) - (gb + spin_cross(ab, k.arm_b))).dot(k.n);
            // The next flight would last 2 e v / a: less than two steps.
            soft |= k.f.surface.bounce * approach <= closing * self.h;
        }
        for k in &mut held {
            let bounce = if soft { 0.0 } else { k.f.surface.bounce };
            #[cfg(feature = "sabotage")]
            let bounce =
                if self.sabotage == Some(crate::step::Sabotage::WrongBounce) { 0.9 * bounce } else { bounce };
            k.target = bounce * (-self.point_speed(k, &now).dot(k.n)).max(0.0);
        }
        let joints = self.joints();
        let fresh = held.clone();
        let saved: Vec<(V3, f64)> = self.bodies.iter().map(|b| (b.p, b.spin)).collect();
        let mark = self.record.mark();
        // The bounce rule and friction together can ask for energy from nowhere
        // when a push along the surface also turns the body into it (Kane's
        // paradox). Friction is then as strong as it can be without that.
        let mut rough = 1.0;
        let after = loop {
            self.solve(&mut held, Stage::Pace, &joints, rough);
            for k in &held {
                self.nudge(k, k.n * k.jn + k.t * k.jt);
            }
            let after = self.paces();
            for k in &held {
                self.nudge(k, -(k.n * k.jn + k.t * k.jt));
            }
            let heat = |k: &Held| {
                let u = (self.point_speed(k, &now) + self.point_speed(k, &after)) / 2.0;
                -(k.n * k.jn + k.t * k.jt).dot(u)
            };
            let made: f64 = held.iter().map(heat).sum();
            let size: f64 = held.iter().map(|k| k.jn * self.point_speed(k, &now).length()).sum();
            if made >= -1e-12 * size || rough == 0.0 {
                break after;
            }
            rough = if rough > 1e-3 { rough / 2.0 } else { 0.0 };
            held.clone_from(&fresh);
            self.record.back_to(mark);
            for (b, (p, spin)) in self.bodies.iter_mut().zip(&saved) {
                (b.p, b.spin) = (*p, *spin);
            }
        };
        // Joints push back at the same moment.
        for i in self.record.from..self.record.pushes.len() {
            let p = self.record.pushes[i];
            let mean = |e: End, arm: V3| {
                let (a, b) = (self.pace_in(&now, e), self.pace_in(&after, e));
                (a.0 + b.0) / 2.0 + spin_cross((a.1 + b.1) / 2.0, arm)
            };
            let (work, outside) =
                (p.impulse.dot(mean(End::Body(p.on), p.arm)), p.impulse.dot(mean(p.by, V3::ZERO)));
            let p = &mut self.record.pushes[i];
            (p.work, p.outside_work, p.brief) = (work, outside, true);
        }
        let points = held.len();
        for k in &held {
            let mean = |e: End, arm: V3| {
                let (a, b) = (self.pace_in(&now, e), self.pace_in(&after, e));
                (a.0 + b.0) / 2.0 + spin_cross((a.1 + b.1) / 2.0, arm)
            };
            let (mean_a, mean_b) = (mean(End::Body(k.f.a), k.arm_a), mean(k.f.b, k.arm_b));
            self.enter_push(k, true, mean_a, mean_b, true);
            let u = mean_a - mean_b;
            let (heat, friction_heat) = (-k.jn * u.dot(k.n), -k.jt * u.dot(k.t));
            self.share_heat(k, heat + friction_heat);
            let (u0, u1) = (self.point_speed(k, &now), self.point_speed(k, &after));
            self.record.impacts.push(Impact {
                cause: k.f.cause,
                a: self.bodies[k.f.a].id,
                b: self.end_id(k.f.b),
                arm: k.arm_a,
                normal: k.n,
                approach: -u0.dot(k.n),
                separation: u1.dot(k.n),
                slip: (u0.dot(k.t), u1.dot(k.t)),
                impulse: k.jn,
                rub: k.jt,
                effective_mass: 1.0 / k.ease_n,
                heat,
                friction_heat,
                bounce: k.f.surface.bounce,
                used: if soft { 0.0 } else { k.f.surface.bounce },
                points,
            });
        }
    }

    // ---- reading --------------------------------------------------------

    fn end_id(&self, end: End) -> Id {
        match end {
            End::Body(i) => self.bodies[i].id,
            End::Outside(id) => id,
        }
    }

    /// Where bodies pressed on each other during the last step.
    pub fn contacts(&self) -> Vec<Contact> {
        let mut out: Vec<(Key, Contact)> = vec![];
        for (k, slip) in &self.record.contacts {
            let force = (k.n * k.jn + k.t * k.jt) / self.h;
            let new = Contact {
                cause: k.f.cause,
                a: self.bodies[k.f.a].id,
                b: self.end_id(k.f.b),
                arm: k.arm_a,
                normal: k.n,
                force,
                gap: k.f.gap,
                slip: *slip,
                stuck: k.stuck,
            };
            match out.iter_mut().find(|(key, _)| *key == k.f.key()) {
                Some((_, old)) => {
                    let force = old.force + new.force;
                    *old = Contact { force, stuck: old.stuck && new.stuck, ..new };
                }
                None => out.push((k.f.key(), new)),
            }
        }
        out.into_iter().map(|(_, c)| c).collect()
    }

    /// Impacts during the last step, in the order they were worked out. Several
    /// pairs that meet at the same moment are taken one after another, and the
    /// result can depend on that order.
    pub fn impacts(&self) -> &[Impact] {
        &self.record.impacts
    }

    /// False if contact in the last step could not be solved to the usual
    /// tolerance, or there were too many impacts to follow.
    pub fn contact_solved(&self) -> bool {
        !self.record.unsolved
    }

    /// What the contact solver carries from step to step. A saved scene needs
    /// it to continue with the same bits, like `Exact`.
    pub fn exact_grips(&self) -> &[Grip] {
        &self.grips
    }

    pub fn set_exact_grips(&mut self, grips: Vec<Grip>) {
        self.grips = grips;
    }

    /// The gap between the surfaces of body `a` and another, or an outside floor
    /// named by its anchor. Negative if they overlap. `None` if nothing
    /// makes them touch or they are farther apart than `within`.
    pub fn gap(&self, a: Id, b: Id, within: f64) -> Option<f64> {
        // Look as far as `a` would get at this speed in one second.
        let mut paces = vec![(V3::ZERO, 0.0); self.bodies.len()];
        paces[self.body_index(a)?].0 = V3::X * within;
        let all = self.features(1.0, &paces);
        let found = all.iter().find(|all| {
            all.first().is_some_and(|f| {
                let ends = (self.bodies[f.a].id, self.end_id(f.b));
                ends == (a, b) || ends == (b, a)
            })
        })?;
        Some(crate::touch::apart(found)).filter(|g| *g <= within)
    }
}

/// The force and the two bodies. Which of the two owns the tip differs from
/// feature to feature.
fn pair(k: Key) -> (usize, Option<usize>, Option<usize>) {
    (k.0, Some(k.1).min(k.2), Some(k.1).max(k.2))
}

/// Mean velocity of a point of a body over a drift. On something round the
/// point that touches is a new one at every moment.
fn mean(pace: Pace, arm: V3, rolls: bool, span: f64, back: bool) -> V3 {
    if rolls || span == 0.0 || pace.1 == 0.0 {
        return pace.0 + spin_cross(pace.1, arm);
    }
    let turned = if back { -swing(arm, -pace.1 * span) } else { swing(arm, pace.1 * span) };
    pace.0 + turned / span
}

impl Record {
    fn mark(&self) -> [usize; 5] {
        [self.pushes.len(), self.stored.len(), self.warmed.len(), self.contacts.len(), self.impacts.len()]
    }

    fn back_to(&mut self, mark: [usize; 5]) {
        self.pushes.truncate(mark[0]);
        self.stored.truncate(mark[1]);
        self.warmed.truncate(mark[2]);
        self.contacts.truncate(mark[3]);
        self.impacts.truncate(mark[4]);
    }
}

impl Surface {
    /// No friction.
    pub const fn smooth(bounce: f64) -> Self {
        Self { bounce, stick: 0.0, slide: 0.0 }
    }

    /// The same coefficient at rest and sliding.
    pub const fn rough(bounce: f64, friction: f64) -> Self {
        Self { bounce, stick: friction, slide: friction }
    }
}

impl Force {
    /// Contact of every kind that is solved here.
    pub(crate) fn is_contact(&self) -> bool {
        matches!(self, Force::Contact { .. } | Force::Floor { .. })
    }
}
