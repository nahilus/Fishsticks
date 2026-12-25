//! Moving forward in time. See docs/engine/integration.md and
//! docs/engine/contact.md.
//!
//! A step is a leapfrog step: half of every push, free flight, the other half.
//! What touches is held by pushes that keep every gap open at the end of the
//! flight, and stop surfaces that approach after it. If something new would be
//! hit on the way, the step stops at that moment, and the rest is a step of its
//! own.

use crate::near::{Placed, TOUCH, along, near};
use crate::shape::{Form, Surface as Shell};
use crate::solver::{CREEP, FAIR, Motion, Outcome, Row, solve};
use crate::spin::{rate, turned};
use crate::touch::{Kind, Side, Touch, between, on_floor};
use crate::world::{Part, Surface, World};
use fs_core::{Id, V3};
use glam::{DMat3, DQuat};

/// Overlap that is let pass, as a fraction of size. It comes from the ways in
/// which a point of contact can move within a step.
const PASS: f64 = 1e-6;
/// Surfaces that meet more slowly than this are at rest against each other.
const REST: f64 = 1e-9;
/// Impacts in one step before nothing bounces for the rest of it.
const MANY: usize = 256;
/// Parts of one step before the engine gives up on finding every impact.
const PARTS: usize = 400;
/// Parts of one step in which impacts are found exactly.
const FINE: usize = 60;
/// Times that a flight is repeated for what lands slowly in it.
const LOOKS: usize = 10;
/// Angle that something may turn in one flight while it touches something, rad.
const SWING: f64 = 0.01;
/// Angle by which a point of contact may run round a rim in one flight, rad.
const RUN: f64 = 0.1;
/// Below this tilt, in rad, it may run further.
const LOW: f64 = 0.01;

/// A push on one side of a contact, a pin or gravity.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Push {
    /// `None` is Earth.
    pub on: Option<usize>,
    pub j: V3,
    pub at: V3,
    /// Whether the other side is Earth.
    pub from_earth: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum When {
    /// Half of a lasting push, before the flight.
    Before,
    /// The other half, after it.
    After,
    /// An impact.
    Hit,
}

/// A moment when velocities change. Between them everything flies freely.
#[derive(Clone, Debug)]
pub(crate) struct Moment {
    pub when: When,
    pub at: Vec<V3>,
    pub before: Vec<Motion>,
    pub after: Vec<Motion>,
    pub pushes: Vec<Push>,
    /// Friction heat, by the two sides.
    pub rubbed: Vec<(Option<usize>, Option<usize>, f64)>,
}

/// A lasting contact, as it was held.
#[derive(Clone, Debug)]
pub struct Contact {
    /// `None` is the ground.
    pub a: Option<Id>,
    pub b: Id,
    /// From the start mark.
    pub at: V3,
    /// From `a` to `b`.
    pub normal: V3,
    pub gap: f64,
    /// Forces on `b`: along the normal, and along the surface.
    pub press: f64,
    pub rub: V3,
    /// How `b` slides over `a`.
    pub slip: V3,
    /// Nothing slid when the step began.
    pub gripped: bool,
    pub surface: Surface,
}

/// One point of an impact.
#[derive(Clone, Debug)]
pub struct Impact {
    pub a: Option<Id>,
    pub b: Id,
    pub at: V3,
    pub normal: V3,
    /// Speeds along the normal, before and after.
    pub approach: f64,
    pub separation: f64,
    /// Along the normal, and along the surface, on `b`.
    pub impulse: f64,
    pub rub: V3,
    /// How `b` slides over `a`, before and after.
    pub slip: [V3; 2],
    /// Impulse for a change of 1 m/s along the normal, with nothing else acting.
    pub effective_mass: f64,
    /// The bounce of the surfaces, and the one that was used.
    pub bounce: f64,
    pub used: f64,
    /// How many points shared it, or pins that were pulled.
    pub points: usize,
    pub heat: f64,
}

/// What the last step did.
#[derive(Clone, Debug, Default)]
pub(crate) struct Did {
    pub moments: Vec<Moment>,
    pub contacts: Vec<Contact>,
    pub impacts: Vec<Impact>,
    pub unsolved: bool,
    /// What touches now.
    pub touches: Option<Vec<Touch>>,
    /// Pushes to begin the next search with: where, and force.
    grips: Vec<(Option<usize>, usize, V3, V3)>,
    pins: Vec<V3>,
    /// What was held in the last flight.
    held: Vec<Touch>,
    /// What will land slowly in this flight, as it is when the flight begins.
    landing: Vec<Touch>,
    /// Pairs that bounced since the last flight.
    bounced: Vec<(Option<usize>, usize)>,
}

/// Enough to go back to.
struct Saved {
    things: Vec<crate::world::Thing>,
    moments: usize,
    earth: crate::world::Earth,
    touches: Option<Vec<Touch>>,
    contacts: Vec<Contact>,
    unsolved: bool,
}

impl World {
    pub fn step(&mut self) {
        let old = std::mem::take(&mut self.did);
        self.did = Did {
            touches: old.touches,
            grips: old.grips,
            pins: old.pins,
            bounced: old.bounced,
            ..Did::default()
        };
        let (mut left, mut parts, mut hits) = (self.h, 0, 0);
        loop {
            self.meet(&mut hits);
            if left <= 1e-12 * self.h {
                break;
            }
            let saved = self.save();
            let mut span = left.min(self.careful());
            if left - span < 0.1 * span {
                span = left;
            }
            self.did.landing.clear();
            self.go(span);
            let mut looks = 0;
            while parts < PARTS {
                looks += 1;
                let (lands, late) = self.landings(&saved, span);
                if looks <= LOOKS && lands {
                    self.back(&saved);
                    self.go(span);
                    continue;
                }
                // Something can rattle ever faster. From some point on it is
                // followed in parts of a hundredth of a step.
                let least = if parts < FINE { (1e-6 * span).max(1e-9 * self.h) } else { 0.01 * self.h };
                let Some(sooner) = self.crossing(&saved, span, least, looks <= LOOKS && !late) else { break };
                parts += 1;
                span = sooner;
                self.back(&saved);
                self.go(span);
            }
            self.did.unsolved |= parts >= PARTS;
            self.did.bounced.clear();
            left -= span;
        }
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(crate::world::Sabotage::TiredSpin) {
            self.things.iter_mut().filter_map(|t| t.loose_mut()).for_each(|b| b.s *= 1.0 - 1e-6);
        }
        self.step += 1;
        let mut tally = std::mem::take(&mut self.tally);
        tally.absorb(self);
        self.tally = tally;
        self.did.moments.clear();
    }

    pub fn run(&mut self, steps: u64) {
        for _ in 0..steps {
            self.step();
        }
    }

    /// The impacts of the last step.
    pub fn impacts(&self) -> &[Impact] {
        &self.did.impacts
    }

    /// Everything that was held at the end of the last step.
    pub fn contacts(&self) -> &[Contact] {
        &self.did.contacts
    }

    /// Whether every push of the last step was found.
    pub fn solved(&self) -> bool {
        !self.did.unsolved
    }

    /// How long a flight may last where things touch: what turns fast is followed
    /// in shorter parts, because its point of contact runs over its surface.
    fn careful(&mut self) -> f64 {
        let (mut turn, mut run) = (0.0_f64, 0.0_f64);
        for t in self.touches() {
            for i in [t.a, Some(t.b)].into_iter().flatten() {
                let (swing, round) = self.swing(i, &t);
                (turn, run) = (turn.max(swing), run.max(round));
            }
        }
        (SWING / turn.max(1e-9)).min((RUN / run.max(1e-9)).max(self.h / 32.0))
    }

    /// How fast the shape of a thing turns, and how fast its point of contact runs
    /// round its rim, which is far faster when it lies almost flat. Spinning about
    /// its own axis leaves a round thing as it is.
    fn swing(&self, i: usize, t: &Touch) -> (f64, f64) {
        let (Some(b), w) = (self.things[i].body(), self.things[i].motion().w) else { return (0.0, 0.0) };
        match b.form.surface {
            Shell::Ball(_) => (0.0, 0.0),
            Shell::Round(_) => {
                let axis = b.turn * V3::Y;
                let across = w.cross(axis).length();
                // Round the rim only what turns relative to the other side counts.
                let rim = match t.kind {
                    Kind::Rim { face: Side::A, .. } => t.b == i,
                    Kind::Rim { face: Side::B, .. } => t.a == Some(i),
                    _ => false,
                };
                if !rim {
                    return (across, 0.0);
                }
                let other = if t.b == i { t.a } else { Some(t.b) };
                let past = w - other.map_or(V3::ZERO, |k| self.things[k].motion().w);
                let tilt = axis.cross(t.normal).length().max(1e-6);
                // Running round by an angle a misplaces the rim by its tilt times
                // a²/2, so one that is almost flat may run further.
                let further = (LOW / tilt).sqrt().clamp(1.0, 10.0);
                (across, past.cross(axis).length() / (tilt * further))
            }
            Shell::Flat { .. } => (w.length(), 0.0),
        }
    }

    fn save(&self) -> Saved {
        Saved {
            things: self.things.clone(),
            moments: self.did.moments.len(),
            earth: self.earth.clone(),
            touches: self.did.touches.clone(),
            contacts: self.did.contacts.clone(),
            unsolved: self.did.unsolved,
        }
    }

    fn back(&mut self, saved: &Saved) {
        self.things.clone_from(&saved.things);
        self.did.moments.truncate(saved.moments);
        self.earth = saved.earth.clone();
        self.did.touches.clone_from(&saved.touches);
        self.did.contacts.clone_from(&saved.contacts);
        self.did.unsolved = saved.unsolved;
    }

    pub(crate) fn motions(&self) -> Vec<Motion> {
        self.things.iter().map(|t| t.motion()).collect()
    }

    fn places(&self) -> Vec<V3> {
        self.things.iter().map(|t| t.at).collect()
    }

    /// Everything that touches or overlaps now.
    fn touches(&mut self) -> Vec<Touch> {
        if let Some(t) = &self.did.touches {
            return t.clone();
        }
        let (mut out, mut ways) = (vec![], std::mem::take(&mut self.ways));
        for j in 0..self.things.len() {
            let Some(b) = self.things[j].placed() else { continue };
            let loose = self.things[j].loose().is_some();
            if self.floor && loose {
                on_floor(j, &b, &mut out);
            }
            for i in 0..j {
                let Some(a) = self.things[i].placed() else { continue };
                if (loose || self.things[i].loose().is_some()) && !self.joined(Id(i as u32), Id(j as u32)) {
                    // Most pairs are still apart in the direction found last.
                    let way = ways.entry((i, j)).or_insert(V3::ZERO);
                    let limit = 1e-6 * a.form.reach.min(b.form.reach);
                    if *way == V3::ZERO || along(&a, &b, *way) < limit {
                        *way = between(i, &a, j, &b, *way, &mut out);
                    }
                }
            }
        }
        self.ways = ways;
        self.did.touches = Some(out.clone());
        out
    }

    fn surface_between(&self, t: &Touch) -> Surface {
        let own = |i: usize| self.things[i].body().and_then(|b| b.surface);
        own(t.b).or(t.a.and_then(own)).unwrap_or(self.surface)
    }

    fn row(&self, t: &Touch, at: &[V3], target: V3) -> Row {
        let s = self.surface_between(t);
        #[allow(unused_mut)]
        let mut row = Row {
            a: t.a,
            b: Some(t.b),
            arm_a: t.a.map_or(V3::ZERO, |a| t.at - at[a]),
            arm_b: t.at - at[t.b],
            normal: t.normal,
            target,
            stick: s.stick,
            slide: s.slide,
            grips: false,
            j: V3::ZERO,
        };
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(crate::world::Sabotage::Glue) {
            (row.stick, row.slide) = (1e6, 1e6);
        }
        row
    }

    fn pin_rows(&self, at: &[V3]) -> Vec<Row> {
        let one = |p: &crate::world::Pin| {
            let place = self.pin_place(p.body, p.at);
            let to = self.thing(p.to).body().map(|_| p.to.0 as usize);
            Row {
                a: to,
                b: Some(p.body.0 as usize),
                arm_a: to.map_or(V3::ZERO, |a| place - at[a]),
                arm_b: place - at[p.body.0 as usize],
                normal: V3::ZERO,
                target: V3::ZERO,
                stick: 0.0,
                slide: 0.0,
                grips: true,
                j: V3::ZERO,
            }
        };
        self.pins.iter().map(one).collect()
    }

    // ---- impacts --------------------------------------------------------

    /// Everything that meets now, one pair after another, fastest first.
    fn meet(&mut self, hits: &mut usize) {
        // Joints that pull tight stop at once, as in an impact without a bounce.
        let (all, at) = (self.motions(), self.places());
        if self.pin_rows(&at).iter().any(|r| r.motion(&all).length() > 1e-6) {
            let touches = self.touches();
            self.hit(&touches, 0.0, all, at);
        }
        // What is left of an impact is no new one, as pushes are found this closely.
        let mut rest = REST;
        for _ in 0..4 * MANY {
            let touches = self.touches();
            if touches.is_empty() {
                return;
            }
            let (all, at) = (self.motions(), self.places());
            let speed = |t: &Touch| -self.row(t, &at, V3::ZERO).motion(&all).dot(t.normal);
            let first = touches.iter().map(|t| (speed(t), t)).filter(|t| t.0 > rest);
            let Some((fast, hit)) = first.max_by(|a, b| a.0.total_cmp(&b.0)) else { return };
            *hits += 1;
            let e = self.surface_between(hit).bounce;
            // A bounce too low to last two steps is not followed.
            let used = if *hits > MANY || e * fast < 2.0 * self.gravity * self.h { 0.0 } else { e };
            let pair = (hit.a, hit.b);
            // What lands is solved with everything it lands on.
            let which: Vec<Touch> =
                touches.iter().filter(|t| used == 0.0 || (t.a, t.b) == pair).cloned().collect();
            if used == 0.0 {
                let fastest = all.iter().fold(0.0_f64, |m, x| m.max(x.v.length()));
                rest = rest.max(2.0 * (CREEP + FAIR * fastest));
            }
            self.hit(&which, used, all, at);
        }
        self.did.unsolved = true;
    }

    fn hit(&mut self, touches: &[Touch], used: f64, before: Vec<Motion>, at: Vec<V3>) {
        #[allow(unused_mut)]
        let mut bounce = used;
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(crate::world::Sabotage::WrongBounce) {
            bounce *= 0.9;
        }
        let pins = self.pin_rows(&at);
        let mut rows: Vec<Row> = touches.iter().map(|t| self.row(t, &at, V3::ZERO)).chain(pins).collect();
        let n = touches.len();
        let first: Vec<V3> = rows.iter().map(|r| r.motion(&before)).collect();
        for (r, u) in rows.iter_mut().zip(&first).take(n) {
            r.target = r.normal * (-bounce * u.dot(r.normal)).max(0.0);
        }
        let mut after = before.clone();
        let mut outcome = Outcome { solved: false };
        for tries in 0..12 {
            after.clone_from(&before);
            outcome = solve(&mut after, &mut rows);
            // Friction can turn a solid into the surface, and the bounce would
            // then ask for energy from nowhere. Friction is weakened until not.
            let given = |(r, u): (&Row, &V3)| r.j.dot(*u + r.motion(&after)) / 2.0;
            let gained: f64 = rows.iter().zip(&first).map(given).sum();
            let size: f64 = rows.iter().zip(&first).map(|(r, u)| r.j.length() * u.length()).sum();
            if gained <= 1e-12 * size {
                break;
            }
            for r in &mut rows {
                let less = if tries < 9 { 0.5 } else { 0.0 };
                (r.stick, r.slide, r.j) = (r.stick * less, r.slide * less, V3::ZERO);
                if tries > 9 {
                    r.target = V3::ZERO;
                }
            }
        }
        self.did.unsolved |= !outcome.solved;
        for (t, _) in touches.iter().zip(&rows).filter(|(_, r)| r.j != V3::ZERO) {
            self.did.bounced.retain(|p| *p != (t.a, t.b));
            if used > 0.0 {
                self.did.bounced.push((t.a, t.b));
            }
        }
        let shared = rows.iter().filter(|r| r.j != V3::ZERO).count();
        let mut rubbed = vec![];
        for (k, (t, r)) in touches.iter().zip(&rows).enumerate() {
            let (u, v) = (first[k], r.motion(&after));
            let (press, along) = (r.j.dot(t.normal), |x: V3| x - t.normal * x.dot(t.normal));
            let heat = -r.j.dot(u + v) / 2.0;
            let mut one = vec![Motion::default(); before.len()];
            for (m, b) in one.iter_mut().zip(&before) {
                (m.light, m.ease) = (b.light, b.ease);
            }
            r.push(&mut one, t.normal);
            rubbed.push((t.a, Some(t.b), heat));
            self.did.impacts.push(Impact {
                a: t.a.map(|a| Id(a as u32)),
                b: Id(t.b as u32),
                at: t.at,
                normal: t.normal,
                approach: -u.dot(t.normal),
                separation: v.dot(t.normal),
                impulse: press,
                rub: along(r.j),
                slip: [along(u), along(v)],
                effective_mass: 1.0 / r.motion(&one).dot(t.normal),
                bounce: self.surface_between(t).bounce,
                used,
                points: shared,
                heat,
            });
        }
        for (r, u) in rows.iter().zip(&first).skip(n) {
            rubbed.push((r.a, r.b, -r.j.dot(*u + r.motion(&after)) / 2.0));
        }
        self.give(When::Hit, at, before, &rows, vec![], rubbed);
    }

    /// Hand out the pushes that were found, and write them down.
    fn give(
        &mut self,
        when: When,
        at: Vec<V3>,
        before: Vec<Motion>,
        rows: &[Row],
        mut pushes: Vec<Push>,
        rubbed: Vec<(Option<usize>, Option<usize>, f64)>,
    ) {
        let loose = |i: Option<usize>| i.filter(|&i| self.things[i].loose().is_some());
        for r in rows.iter().filter(|r| r.j != V3::ZERO) {
            for (on, arm, j, other) in [(r.a, r.arm_a, -r.j, r.b), (r.b, r.arm_b, r.j, r.a)] {
                let place = match (on, r.b) {
                    (Some(i), _) => at[i] + arm,
                    (None, Some(b)) => at[b] + r.arm_b,
                    _ => unreachable!("a push has a body on one side"),
                };
                pushes.push(Push { on: loose(on), j, at: place, from_earth: loose(other).is_none() });
            }
        }
        for p in &mut pushes {
            #[cfg(feature = "sabotage")]
            {
                use crate::world::Sabotage;
                if self.sabotage == Some(Sabotage::OneSided) && p.on.is_none() {
                    p.j = V3::ZERO;
                }
                if self.sabotage == Some(Sabotage::SplitPoint) && p.on.is_some() && p.at != at[p.on.unwrap()]
                {
                    p.at.x += 1e-3;
                }
            }
            match p.on {
                Some(i) => {
                    let b = self.things[i].loose_mut().unwrap();
                    b.p += p.j;
                    b.s += (p.at - at[i]).cross(p.j);
                }
                None => {
                    self.earth.p.add(p.j);
                    self.earth.l.add(p.at.cross(p.j));
                }
            }
        }
        for &(a, b, heat) in &rubbed {
            #[cfg(feature = "sabotage")]
            if self.sabotage == Some(crate::world::Sabotage::LostHeat) {
                continue;
            }
            for side in [a, b] {
                match side.and_then(|i| self.things[i].loose_mut()) {
                    Some(b) => b.heat += heat / 2.0,
                    None => self.earth.heat += heat / 2.0,
                }
            }
        }
        let after = self.motions();
        self.did.moments.push(Moment { when, at, before, after, pushes, rubbed });
    }

    // ---- lasting pushes -------------------------------------------------

    /// Half of gravity's push for a time `t`, on everything and on Earth.
    fn weights(&self, at: &[V3], t: f64) -> Vec<Push> {
        let mut out = vec![];
        if self.gravity != 0.0 {
            for (i, t0) in self.things.iter().enumerate() {
                if let Some(b) = t0.loose() {
                    let j = V3::NEG_Y * (b.mass * self.gravity * t / 2.0);
                    out.push(Push { on: Some(i), j, at: at[i], from_earth: true });
                    out.push(Push { on: None, j: -j, at: at[i], from_earth: false });
                }
            }
        }
        out
    }

    fn pulled(&self, mut all: Vec<Motion>, weights: &[Push]) -> Vec<Motion> {
        for p in weights {
            if let Some(i) = p.on {
                let light = all[i].light;
                all[i].v += p.j * light;
            }
        }
        all
    }

    /// One leapfrog step of length `t`, with what touches held.
    fn go(&mut self, t: f64) {
        let mut start = self.touches();
        // What has just bounced or moves apart fast flies. If it comes back, that
        // is another impact.
        let (now, place) = (self.motions(), self.places());
        start.retain(|c| !self.did.bounced.contains(&(c.a, c.b)) && !self.fast(c, &now, &place, t, 1.0));
        start.extend(self.did.landing.iter().cloned());
        self.did.held.clone_from(&start);
        let (before, at) = (self.motions(), self.places());
        let weights = self.weights(&at, t);
        let pulled = self.pulled(before.clone(), &weights);
        let mut rows = self.held_rows(&start, &at, &before, t);
        self.keep_open(&start, &mut rows, &pulled, &at, t);
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(crate::world::Sabotage::SoftGround) {
            rows.iter_mut().for_each(|r| r.j = V3::ZERO);
        }
        let mut after = pulled;
        rows.iter().for_each(|r| r.push(&mut after, r.j));
        let rubbed = self.rub(&start, &rows, &after, [&before, &after]);
        self.give(When::Before, at, before, &rows, weights, rubbed);

        // Free flight.
        self.earth.shift += self.earth.p.get() * t;
        for thing in &mut self.things {
            match &mut thing.part {
                Part::Mark { velocity } => thing.at += *velocity * t,
                Part::Body(b) if !b.held => {
                    thing.at += b.p / b.mass * t;
                    b.turn = turned(b.turn, b.s, b.inertia, t);
                    #[cfg(feature = "sabotage")]
                    if self.sabotage == Some(crate::world::Sabotage::WrongTurn) {
                        let own = b.turn.conjugate() * b.s / b.inertia;
                        b.turn = (b.turn * crate::spin::about(V3::X, own.x * t)).normalize();
                    }
                }
                _ => {}
            }
        }
        self.did.touches = None;

        let end = self.touches();
        let (before, at) = (self.motions(), self.places());
        let lands = |e: &Touch| start.iter().any(|s| s.lands && self.goes_on(s, e));
        let end: Vec<Touch> = end
            .into_iter()
            .map(|e| Touch { lands: lands(&e), ..e })
            .filter(|e| start.iter().any(|s| self.goes_on(s, e)) && !self.fast(e, &before, &at, t, -1.0))
            .collect();
        let weights = self.weights(&at, t);
        let mut next = self.held_rows(&end, &at, &before, t);
        // What did not slide in the flight still has the firmer grip.
        for (r, e) in next.iter_mut().zip(&end) {
            r.grips = start.iter().zip(&rows).any(|(s, r)| r.grips && self.goes_on(s, e));
        }
        let mut rows = next;
        let mut after = self.pulled(before.clone(), &weights);
        self.did.unsolved |= !solve(&mut after, &mut rows).solved;
        // Heat is force times slip, and the slip was that of the flight.
        let rubbed = self.rub(&end, &rows, &before, [&before, &after]);
        self.remember(&end, &rows, &after, t);
        self.give(When::After, at, before, &rows, weights, rubbed);
    }

    /// Rows for contacts and pins, starting from the last forces.
    fn held_rows(&self, touches: &[Touch], at: &[V3], before: &[Motion], t: f64) -> Vec<Row> {
        let mut rows: Vec<Row> = touches.iter().map(|t| self.row(t, at, V3::ZERO)).collect();
        for (r, touch) in rows.iter_mut().zip(touches) {
            let u = r.motion(before);
            r.grips = (u - r.normal * u.dot(r.normal)).length() < REST;
            let near = 0.05 * self.things[touch.b].body().unwrap().form.reach;
            let last = self
                .did
                .grips
                .iter()
                .find(|g| (g.0, g.1) == (touch.a, touch.b) && (g.2 - touch.at).length() < near);
            r.j = last.map_or(V3::ZERO, |g| g.3 * (t / 2.0));
        }
        let mut pins = self.pin_rows(at);
        for (r, f) in pins.iter_mut().zip(&self.did.pins) {
            r.j = *f * (t / 2.0);
        }
        rows.append(&mut pins);
        rows
    }

    fn remember(&mut self, touches: &[Touch], rows: &[Row], after: &[Motion], t: f64) {
        let force = 2.0 / t;
        self.did.grips = touches.iter().zip(rows).map(|(t, r)| (t.a, t.b, t.at, r.j * force)).collect();
        self.did.pins = rows[touches.len()..].iter().map(|r| r.j * force).collect();
        self.did.contacts.clear();
        for (t, r) in touches.iter().zip(rows) {
            let along = |x: V3| x - t.normal * x.dot(t.normal);
            self.did.contacts.push(Contact {
                a: t.a.map(|a| Id(a as u32)),
                b: Id(t.b as u32),
                at: t.at,
                normal: t.normal,
                gap: t.gap,
                press: r.j.dot(t.normal) * force,
                rub: along(r.j) * force,
                slip: along(r.motion(after)),
                gripped: r.grips,
                surface: self.surface_between(t),
            });
        }
    }

    /// Friction heat of each contact: force times the slip during the flight.
    /// What lands also gives up its speed towards the other side.
    fn rub(
        &self,
        touches: &[Touch],
        rows: &[Row],
        flight: &[Motion],
        [before, after]: [&[Motion]; 2],
    ) -> Vec<(Option<usize>, Option<usize>, f64)> {
        let heat = |(t, r): (&Touch, &Row)| {
            let press = t.normal * r.j.dot(t.normal);
            let mean = if t.lands { (r.motion(before) + r.motion(after)) / 2.0 } else { V3::ZERO };
            (t.a, Some(t.b), -(r.j - press).dot(r.motion(flight)) - press.dot(mean))
        };
        touches.iter().zip(rows).map(heat).collect()
    }

    /// Find the pushes after which no gap has closed and no pin has come apart
    /// at the end of a flight of length `t`.
    fn keep_open(&mut self, touches: &[Touch], rows: &mut [Row], pulled: &[Motion], at: &[V3], t: f64) {
        if rows.is_empty() {
            return;
        }
        // Overlap left by rounding is undone gently, and not at once.
        let part = (0.2 * t / self.h).min(1.0);
        let want: Vec<V3> = touches
            .iter()
            .map(|c| match c.lands {
                true => c.normal * -c.gap,
                false => c.normal * ((-c.gap).clamp(0.0, 1e-3 * self.size(c)) * part),
            })
            .chain(self.pins.iter().map(|p| {
                (self.pin_place(p.to, p.there) - self.pin_place(p.body, p.at)) * (t / self.h).min(1.0)
            }))
            .collect();
        for (r, w) in rows.iter_mut().zip(&want) {
            r.target = *w / t;
        }
        // A flight this short bends nothing, and rounding would look like speed.
        let bends = t > 1e-3 * self.h;
        let forms: Vec<Option<&Form>> = self.things.iter().map(|t| t.body().map(|b| &*b.form)).collect();
        let mut solved = true;
        let mut best: (f64, Vec<V3>) = (f64::INFINITY, vec![]);
        for _ in 0..if bends { 8 } else { 1 } {
            let mut all = pulled.to_vec();
            solved = solve(&mut all, rows).solved;
            if !bends {
                break;
            }
            // Where everything would be.
            let ends: Vec<(V3, DQuat, V3)> = self
                .things
                .iter()
                .enumerate()
                .map(|(i, thing)| match thing.loose() {
                    None => (thing.at, thing.body().map_or(DQuat::IDENTITY, |b| b.turn), V3::ZERO),
                    Some(b) => {
                        let twist = rows.iter().fold(b.s, |s, r| {
                            let on = |k: Option<usize>, arm: V3, j: V3| {
                                if k == Some(i) { arm.cross(j) } else { V3::ZERO }
                            };
                            s + on(r.a, r.arm_a, -r.j) + on(r.b, r.arm_b, r.j)
                        });
                        let turn = turned(b.turn, twist, b.inertia, t);
                        (at[i] + all[i].v * t, turn, rate(DMat3::from_quat(turn), twist, b.inertia))
                    }
                })
                .collect();
            let placed = |i: usize| {
                forms[i].map(|form| Placed { form, at: ends[i].0, turn: DMat3::from_quat(ends[i].1) })
            };
            let mut worst = 0.0_f64;
            for (k, r) in rows.iter_mut().enumerate() {
                let u = r.motion(&all);
                // How far the true end is from where a straight line would lead.
                let bend = match touches.get(k) {
                    Some(c) => {
                        let b = placed(c.b).unwrap();
                        let a =
                            c.a.map_or(Placed { form: b.form, at: V3::ZERO, turn: DMat3::IDENTITY }, |a| {
                                placed(a).unwrap()
                            });
                        // What is nearest can jump to the far side of a solid. That
                        // is another contact, and not for this one to hold.
                        let next = c.kind.place(&a, &b);
                        let jumps = matches!(c.kind, Kind::Nearest(_))
                            && next.is_some_and(|p| (p - c.at).length() > 0.1 * self.size(c));
                        if jumps {
                            continue;
                        }
                        // The same along the surface. Where the contact moves over
                        // the solid, the mean of both ends stands for the way.
                        let way = match next {
                            Some(place) => {
                                let at = |i: usize| all[i].v + ends[i].2.cross(place - ends[i].0);
                                (at(c.b) - c.a.map_or(V3::ZERO, at) + u) * (t / 2.0)
                            }
                            None => {
                                let from = |i: usize, now: &Placed| {
                                    now.world(self.things[i].placed().unwrap().local(c.at)) - c.at
                                };
                                from(c.b, &b) - c.a.map_or(V3::ZERO, |i| from(i, &a))
                            }
                        };
                        let bent = way - u * t;
                        c.normal * (c.kind.gap(&a, &b) - c.gap - u.dot(c.normal) * t) + bent
                            - c.normal * bent.dot(c.normal)
                    }
                    None => {
                        let p = &self.pins[k - touches.len()];
                        let place = |on: Id, local: V3| {
                            placed(on.0 as usize).map_or(self.thing(on).at + local, |p| p.world(local))
                        };
                        let start = self.pin_place(p.body, p.at) - self.pin_place(p.to, p.there);
                        place(p.body, p.at) - place(p.to, p.there) - start - u * t
                    }
                };
                let target = (want[k] - bend) / t;
                // Edges that turn out parallel no longer cross at a place.
                if !target.is_finite() {
                    continue;
                }
                // What is far from touching at the end asks for nothing.
                let counts =
                    touches.get(k).is_none() || r.j != V3::ZERO || u.dot(r.normal) < target.dot(r.normal);
                if counts {
                    worst = worst.max((target - r.target).length() * t);
                }
                r.target = target;
            }
            // It can also lead away from the answer, so the closest one counts.
            let slow = worst > 0.7 * best.0;
            if worst < best.0 {
                best = (worst, rows.iter().map(|r| r.j).collect());
            }
            if worst <= 1e-13 || slow {
                rows.iter_mut().zip(&best.1).for_each(|(r, j)| r.j = *j);
                break;
            }
        }
        self.did.unsolved |= !solved;
    }

    // ---- finding impacts ------------------------------------------------

    /// The time at which something is first hit, if that is before `span`. It is
    /// now, with the step already taken.
    fn crossing(&mut self, saved: &Saved, span: f64, least: f64, soft: bool) -> Option<f64> {
        if span <= least {
            return None;
        }
        if let Some(part) = self.passed_through(saved) {
            return Some((part * span).max(least));
        }
        let start = self.did.held.clone();
        let mut time = span;
        let (mut stride, mut last) = (1.0, f64::NEG_INFINITY);
        // From the far side: go back by as long as it took to get this deep, and
        // in longer strides where the depth grew ever faster.
        for _ in 0..40 {
            let Some((gap, speed, size)) = self.newest(&start, time, soft) else { break };
            let deep = if time == span { -PASS * size } else { -TOUCH * size };
            if gap >= deep {
                break;
            }
            stride = if gap < 0.25 * last { 2.0 * stride } else { 1.0 };
            last = gap;
            let sooner = time + stride * gap / speed.max(1e-9);
            // What was there from the start is dealt with right after it.
            time = if sooner > least { sooner } else { (time / 16.0).max(least) };
            self.back(saved);
            self.go(time);
            if time <= least {
                break;
            }
        }
        // It may have gone back too far, and then the next part finds it again.
        (time < span).then_some(time)
    }

    /// The deepest of what was not touching when the step began: its gap, how
    /// fast it closes, and its size. With `soft`, what lands slowly is left out.
    fn newest(&mut self, start: &[Touch], span: f64, soft: bool) -> Option<(f64, f64, f64)> {
        let new = self.arrived(start, span);
        let of = new.iter().filter(|(_, speed, slow)| !(soft && *slow && *speed > 0.0));
        let (t, speed, _) = of.min_by(|a, b| a.0.gap.total_cmp(&b.0.gap))?;
        Some((t.gap, *speed, self.size(t)))
    }

    /// What was not touching when the step began, how fast it closes, and whether
    /// that is too slow for a bounce that could be followed.
    fn arrived(&mut self, start: &[Touch], span: f64) -> Vec<(Touch, f64, bool)> {
        let touches = self.touches();
        let n = self.did.moments.len();
        if n < 2 {
            return vec![];
        }
        let (first, flight) = (&self.did.moments[n - 2].before, &self.did.moments[n - 1].before);
        let at = self.places();
        // A later end would also have a stronger first kick, so that the end
        // moves as fast as if all of the push had been given. With less than
        // that the search would stop short of touching, time and again.
        let full = |(f, b): (&Motion, &Motion)| Motion { v: f.v * 2.0 - b.v, w: f.w * 2.0 - b.w, ..*f };
        let end: Vec<Motion> = flight.iter().zip(first).map(full).collect();
        // An overlap that was there already is let out gently instead.
        let known = |t: &Touch| {
            start
                .iter()
                .any(|s| (s.a, s.b) == (t.a, t.b) && s.gap < -TOUCH * self.size(s) && s.gap <= 0.5 * t.gap)
        };
        let mut out = vec![];
        for t in touches {
            let fast = self.fast(&t, flight, &at, span, -1.0);
            if (start.iter().any(|s| self.goes_on(s, &t)) && !fast) || known(&t) {
                continue;
            }
            let speed = -self.row(&t, &at, V3::ZERO).motion(&end).dot(t.normal);
            let low = self.surface_between(&t).bounce * speed < 2.0 * self.gravity * self.h;
            out.push((t, speed, low && !fast));
        }
        out
    }

    /// Whether something else lands slowly in the flight that was just made. It is
    /// noted as it was when the flight began, for another try that holds it. Also
    /// whether something overlapped too much by then to be held that way.
    fn landings(&mut self, saved: &Saved, span: f64) -> (bool, bool) {
        let start = self.did.held.clone();
        let (mut found, mut late) = (vec![], false);
        for (t, speed, slow) in self.arrived(&start, span) {
            if !slow || speed <= 0.0 || t.gap >= -TOUCH * self.size(&t) {
                continue;
            }
            let was = |i: usize| saved.things[i].placed().unwrap();
            let now = |i: usize| self.things[i].placed().unwrap();
            let ground = Placed { form: now(t.b).form, at: V3::ZERO, turn: DMat3::IDENTITY };
            let a = t.a.map_or(ground, was);
            let gap = t.kind.gap(&a, &was(t.b));
            if gap.is_nan() || gap < -TOUCH * self.size(&t) {
                late = true;
                continue;
            }
            let at = t.kind.place(&a, &was(t.b)).unwrap_or_else(|| was(t.b).world(now(t.b).local(t.at)));
            let normal = t.a.map_or(t.normal, |i| was(i).turn * (now(i).turn.transpose() * t.normal));
            found.push(Touch { at, normal, gap, lands: true, ..t.clone() });
        }
        self.did.landing.extend(found.iter().cloned());
        (!found.is_empty(), late)
    }

    /// The size of the smaller of two things that touch.
    fn size(&self, t: &Touch) -> f64 {
        let of = |i: usize| self.things[i].body().unwrap().form.reach;
        t.a.map_or(f64::INFINITY, of).min(of(t.b))
    }

    /// Whether a point parts (`way` 1) or closes (−1) faster than the bending of
    /// its path during `span` explains. What closes so fast has just arrived.
    fn fast(&self, t: &Touch, all: &[Motion], at: &[V3], span: f64, way: f64) -> bool {
        let bend = |i: usize| {
            let (swing, run) = self.swing(i, t);
            all[i].w.length_squared().max(swing * run) * self.things[i].body().unwrap().form.reach
        };
        let most = 4.0 * (self.gravity + bend(t.b) + t.a.map_or(0.0, bend)) * span + 1e-6;
        way * self.row(t, at, V3::ZERO).motion(all).dot(t.normal) > most
    }

    /// Whether a contact is one that was already held, further along.
    fn goes_on(&self, old: &Touch, new: &Touch) -> bool {
        if (old.a, old.b) != (new.a, new.b) {
            return false;
        }
        match (&old.kind, &new.kind) {
            (Kind::Rim { height: h, .. }, Kind::Rim { height: k, .. }) if h == k => true,
            (Kind::Point { point: p, .. }, Kind::Point { point: q, .. }) if p == q => true,
            _ => (old.at - new.at).length() < 0.1 * self.size(new),
        }
    }

    /// Fast things could pass through each other between two steps. If any did,
    /// the part of the way after which they overlapped.
    fn passed_through(&self, saved: &Saved) -> Option<f64> {
        let mut first: Option<f64> = None;
        for (j, (b0, b1)) in saved.things.iter().zip(&self.things).enumerate() {
            let Some(b) = b0.body() else { continue };
            for (i, (a0, a1)) in saved.things.iter().zip(&self.things).enumerate().take(j) {
                let Some(a) = a0.body() else { continue };
                let shift = (b1.at - b0.at) - (a1.at - a0.at);
                let thin = a.form.inside.max(b.form.inside).min(a.form.reach).min(b.form.reach);
                let thin = thin.min(a.form.inside + b.form.inside);
                let far = shift.length();
                if far < 0.5 * thin || self.joined(Id(i as u32), Id(j as u32)) {
                    continue;
                }
                let start = b0.at - a0.at;
                let t = (-start.dot(shift) / (far * far)).clamp(0.0, 1.0);
                if (start + shift * t).length() > a.form.reach + b.form.reach {
                    continue;
                }
                let parts = (far / (0.5 * thin)).ceil().min(1000.0);
                let pose = |x: &crate::world::Thing, y: &crate::world::Thing, f: f64| {
                    let (p, q) = (x.body().unwrap(), y.body().unwrap());
                    (x.at + (y.at - x.at) * f, DMat3::from_quat(p.turn.lerp(q.turn, f)))
                };
                let overlaps = |f: f64| {
                    let ((pa, ta), (pb, tb)) = (pose(a0, a1, f), pose(b0, b1, f));
                    let a = Placed { form: &a.form, at: pa, turn: ta };
                    let b = Placed { form: &b.form, at: pb, turn: tb };
                    near(&a, &b).gap < 0.0
                };
                if overlaps(0.0) {
                    continue;
                }
                let hit = (1..parts as usize).map(|k| k as f64 / parts).find(|&f| overlaps(f));
                if let Some(f) = hit {
                    first = Some(first.map_or(f, |g: f64| g.min(f)));
                }
            }
        }
        first
    }
}
