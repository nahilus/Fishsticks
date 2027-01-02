//! What lies still on something far heavier is carried along by it.
//!
//! A contact swings a thousand times a second, and a planet takes a year to go round. So
//! nobody can follow both, and nobody needs to: what has come to rest stays where it is
//! on the ground. From then on it is a part of what it lies on, as one rigid body. The
//! push that this takes is worked out at every moment. It acts on both, so momentum,
//! energy and angular momentum are kept, and when it is no longer the push under which
//! the thing came to rest, the thing is let go and its contact is followed again.

use crate::body::Place;
use crate::effect::{Effect, Set};
use crate::force::{CREEP, Rates, Scene, motion_since};
use crate::joint::{Hold, Joint};
use crate::track::{HELD, Space, Track};
use fs_core::V3;

/// What carries must be so many times heavier.
const HEAVIER: f64 = 1e3;
/// It lies still if it speeds up by less than this part of what friction could do.
const STILL: f64 = 0.05;
/// The push may change by this part of what friction can hold.
const CHANGES: f64 = 0.1;
/// Something with edges may be about to tip, which starts as slowly as one likes. So it has
/// to lie still for so many times √(size/pull), in which a fall would grow by e each time.
const TIPS: f64 = 10.0;

/// Let everything that lies still go the way of what it lies on, and push both for that.
pub fn carry(scene: &Scene, turning: impl Fn(usize) -> V3, out: &mut Rates) {
    let Scene { bodies, lies, joints, .. } = *scene;
    out.holds.clear();
    out.holds.resize(joints.len(), V3::ZERO);
    for (first, j) in joints.iter().enumerate().filter(|x| x.1.rests()) {
        let host = j.b;
        if joints[..first].iter().any(|k| k.rests() && k.b == host) {
            continue;
        }
        let all = || joints.iter().enumerate().skip(first).filter(|x| x.1.rests() && x.1.b == host);
        let (ground, w) = (out.all[host], turning(host));
        let (mass, moment) = (bodies[host].mass, bodies[host].moment());
        // How the host speeds up hangs on what it carries, but by a thousandth or less, so
        // this closes in quickly.
        let (mut push, mut twist) = (ground.push, ground.spin);
        let held = |i: usize, arm: V3, push: V3, twist: V3| {
            let faster = twist / moment;
            let speeds = push / mass + faster.cross(arm) + w.cross(w.cross(arm));
            let b = &bodies[i];
            let turns = b.spin(faster, &lies[i]) + w.cross(b.spin(w, &lies[i]));
            (speeds * b.mass - out.all[i].push, turns - out.all[i].spin)
        };
        for _ in 0..6 {
            let (mut p, mut t) = (ground.push, ground.spin);
            for (_, j) in all() {
                let (f, turn) = held(j.a, j.hook, push, twist);
                p -= f;
                t -= j.hook.cross(f) + turn;
            }
            (push, twist) = (p, t);
        }
        let holds: Vec<(usize, V3, V3)> =
            all().map(|(k, j)| (k, held(j.a, j.hook, push, twist))).map(|(k, h)| (k, h.0, h.1)).collect();
        for (k, f, turn) in holds {
            let (i, arm) = (joints[k].a, joints[k].hook);
            out.holds[k] = f;
            out.all[i].at = ground.at + w.cross(arm);
            out.all[i].push += f;
            out.all[i].spin += turn;
            out.all[host].push -= f;
            out.all[host].spin -= arm.cross(f) + turn;
        }
    }
}

impl Track {
    /// What this one lies still on.
    pub fn rests_on(&self, i: usize) -> Option<usize> {
        self.joints.iter().find(|j| j.rests() && j.a == i).map(|j| j.b)
    }

    /// How long each has lain still, by where everything is and how it speeds up now.
    pub(crate) fn note_calm(&mut self, slope: &[f64], on: Set, h: f64) {
        if !self.rides {
            return;
        }
        for i in 0..self.bodies.len() {
            let still = if on.has(Effect::Friction) { self.stillness(slope, i) } else { None };
            let [time, began] = self.calm[i];
            self.calm[i] = match still {
                // What tips gets faster and faster, however slowly it begins.
                Some(speed) if time > 0.0 && speed <= 3.0 * began => [time + h, began],
                Some(speed) => [h, speed.max(1e-3 * CREEP)],
                None => [0.0; 2],
            };
        }
    }

    /// The one that could carry this one: the heaviest that it touches, if only by way of others.
    fn carrier(&self, i: usize, touch: &dyn Fn(usize, usize) -> bool) -> Option<usize> {
        let b = &self.bodies;
        let large = |k: &usize| self.here(*k) && b[*k].solid() && b[*k].shape.half().is_none();
        let mut met = vec![i];
        let mut next = 0;
        while let Some(&a) = met.get(next) {
            let found = (0..b.len()).filter(|k| *k != a && !met.contains(k) && touch(a, *k));
            let found: Vec<usize> = found.collect();
            if let Some(&host) = found
                .iter()
                .filter(|k| large(k) && b[**k].mass > HEAVIER * b[i].mass)
                .max_by(|x, y| b[**x].mass.total_cmp(&b[**y].mass))
            {
                return Some(host);
            }
            met.extend(found);
            next += 1;
        }
        None
    }

    /// How fast it still creeps over the ground below it, if nothing but that is left of its
    /// motion. Friction fades at the lowest speeds, so what it holds creeps on for ever at a
    /// steady speed. Nature holds it still.
    fn stillness(&self, slope: &[f64], i: usize) -> Option<f64> {
        let one = &self.bodies[i];
        if !self.here(i)
            || !one.solid()
            || self.rests_on(i).is_some()
            || self.joints.iter().any(|j| j.a == i || j.b == i)
        {
            return None;
        }
        let host = self.ground_near(i)?;
        let two = &self.bodies[host];
        let (p, q) = (self.place(i), self.place(host));
        let (w, own, arm) = (self.turning(host), self.turning(i), p.at - q.at);
        let drift = p.push / one.mass - q.push / two.mass - w.cross(arm);
        let speed = drift.length().max((own - w).length() * one.reach());
        if speed > 2.0 * CREEP {
            return None;
        }
        let of = |i: usize, k: usize| V3::from_slice(&slope[9 * i + k..9 * i + k + 3]);
        let faster = of(host, 6) / two.moment();
        let ground =
            of(host, 3) / two.mass + faster.cross(arm) + w.cross(w.cross(arm)) + w.cross(drift) * 2.0;
        let gains = (of(i, 3) / one.mass - ground).length();
        let spins = (of(i, 6) - one.spin(faster, &self.lies()[i]) - w.cross(p.spin)).length() * one.reach()
            / one.moment();
        let pull = fs_core::constants::NATURE.g * two.mass / arm.length_squared();
        (gains.max(spins) < STILL * self.grips(i) * pull).then_some(speed)
    }

    /// The heaviest thing whose ground is near.
    fn ground_near(&self, i: usize) -> Option<usize> {
        let one = &self.bodies[i];
        let near = |&k: &usize| {
            let two = &self.bodies[k];
            k != i
                && self.here(k)
                && two.solid()
                && two.shape.half().is_none()
                && two.mass > HEAVIER * one.mass
                && (self.place(i).at - self.place(k).at).length() < 2.0 * two.radius
        };
        let all = (0..self.bodies.len()).filter(near);
        all.max_by(|a, b| self.bodies[*a].mass.total_cmp(&self.bodies[*b].mass))
    }

    /// Seconds for which an error of speed counts. What flies low over the ground soon
    /// lies on it, and then its speed is that of the ground.
    pub(crate) fn count_down(&mut self, on: Set) {
        if !self.rides {
            return;
        }
        for i in 0..self.bodies.len() {
            let free =
                self.here(i) && self.bodies[i].solid() && !self.joints.iter().any(|j| j.a == i || j.b == i);
            let soon = if free && on.has(Effect::Friction) && on.has(Effect::Loss) {
                self.comes_to_rest(i)
            } else {
                None
            };
            let time = soon.unwrap_or(f64::INFINITY).min(self.norm.time);
            let old = self.norm.time(i);
            if self.rests_on(i).is_some() || time > 0.5 * old && time < 2.0 * old {
                continue;
            }
            self.norm.until[i] = time;
            let Some(g) = &mut self.grown else { continue };
            if time > old {
                g.rescale(i, time / old);
            } else {
                g.hurried(i, self.bodies[i].mass * self.norm.metres[i] / time);
            }
        }
    }

    /// Seconds until it lies still, roughly, if it does not get far from the ground.
    fn comes_to_rest(&self, i: usize) -> Option<f64> {
        let host = self.ground_near(i)?;
        let (one, two) = (&self.bodies[i], &self.bodies[host]);
        let (p, q) = (self.place(i), self.place(host));
        let arm = p.at - q.at;
        let pull = fs_core::constants::NATURE.g * two.mass / arm.length_squared();
        let v = p.push / one.mass - q.push / two.mass - self.turning(host).cross(arm);
        let high = (arm.length() - two.radius - one.reach()).max(0.0);
        let fast = (v.length_squared() + 2.0 * pull * high).sqrt();
        let holds = self.grips(i) * pull;
        (fast * fast < 0.02 * pull * two.radius && holds > 0.0).then(|| 1.0 + fast / holds)
    }

    /// The part of its weight with which it is held against sliding or rolling.
    fn grips(&self, i: usize) -> f64 {
        let b = &self.bodies[i];
        let round = b.shape.half().is_none() || b.kind == crate::Kind::Car;
        if round { b.rolls.min(b.friction) } else { b.friction }
    }

    /// What has come to rest becomes part of what it lies on.
    pub(crate) fn settle_down(&mut self, on: Set, space: &mut Space) -> bool {
        if !self.rides || self.calm.iter().all(|c| c[0] == 0.0) {
            return false;
        }
        let (at, lies) = (self.places(), self.lies());
        let n = self.bodies.len();
        let touch = |a: usize, b: usize| {
            self.here(a)
                && self.here(b)
                && self.bodies[a].solid()
                && self.bodies[b].solid()
                && crate::shape::apart([a, b], &self.bodies, &at, &lies) <= 0.0
        };
        let ready = |i: usize, host: usize| {
            let pull = fs_core::constants::NATURE.g * self.bodies[host].mass
                / (at[i].at - at[host].at).length_squared();
            let edges = self.bodies[i].shape.half().is_some();
            self.calm[i][0] > if edges { TIPS * (self.bodies[i].reach() / pull).sqrt() } else { 0.0 }
        };
        let hosts: Vec<Option<usize>> =
            (0..n)
                .map(|i| {
                    if self.calm[i][0] > 0.0 {
                        self.carrier(i, &touch).filter(|&h| ready(i, h))
                    } else {
                        None
                    }
                })
                .collect();
        let mut new = hosts.clone();
        // None of a heap lies still while another in it moves.
        loop {
            let moves = |i: usize, host: usize| {
                let others = (0..n).filter(|&k| k != i && k != host && touch(i, k));
                others.into_iter().any(|k| new[k] != Some(host) && self.rests_on(k) != Some(host))
            };
            let Some(i) = (0..n).find(|&i| new[i].is_some_and(|h| moves(i, h))) else { break };
            new[i] = None;
        }
        let new: Vec<(usize, usize)> =
            new.into_iter().enumerate().filter_map(|(i, h)| Some((i, h?))).collect();
        if new.is_empty() {
            return false;
        }
        self.carried = self.energy_since_base(on);
        self.settle();
        let before = self.base.clone();
        let parts = |t: &Self, i: usize, host: usize| {
            let (p, q) = (t.base[i], t.base[host]);
            let (w, arm) = (t.turning(host), p.at - q.at);
            let push = (q.push / t.bodies[host].mass + w.cross(arm)) * t.bodies[i].mass;
            (arm, Place { at: p.at, push, spin: t.bodies[i].spin(w, &t.lay[i]) })
        };
        // What is left of its motion goes into both. That changes how the host moves, by a
        // thousandth or less, so this closes in quickly.
        for _ in 0..6 {
            for &(i, host) in &new {
                let (arm, to) = parts(self, i, host);
                let (push, spin) = (self.base[i].push - to.push, self.base[i].spin - to.spin);
                self.base[i] = to;
                self.base[host].push += push;
                self.base[host].spin += spin + arm.cross(push);
            }
        }
        // The heat is the work of that blow: half the speed it takes away, times the push.
        for &(i, host) in &new {
            let (one, two) = (&self.bodies[i], &self.bodies[host]);
            let (p, q) = (before[i], before[host]);
            let w = two.turning(q.spin, &self.lay[host]);
            let drift = p.push / one.mass - q.push / two.mass - w.cross(p.at - q.at);
            let turn = one.turning(p.spin, &self.lay[i]) - w;
            let (push, spin) = (p.push - self.base[i].push, p.spin - self.base[i].spin);
            self.heat[1] += 0.5 * (drift.dot(push) + turn.dot(spin));
        }
        let less =
            |(a, b): (&Place, &Place)| Place { at: V3::ZERO, push: a.push - b.push, spin: a.spin - b.spin };
        let by: Vec<Place> = self.base.iter().zip(&before).map(less).collect();
        self.carried += motion_since(&self.bodies, &before, &by, [&self.lay, &self.lay], on);
        for &(i, host) in &new {
            let hook = self.base[i].at - self.base[host].at;
            self.push_joint(Joint::new(i, host, hook, Hold::Rest { load: 0.0, slack: 0.0 }));
            self.calm[i] = [0.0; 2];
        }
        let y = self.now();
        self.look(&y, on, space);
        for &(i, _) in &new {
            let k = self.joints.iter().position(|j| j.rests() && j.a == i).expect("it was just added");
            let f = space.rates.holds[k];
            let load = f.length();
            let slack = CHANGES * self.grips(i) * load;
            self.joints[k].hold = Hold::Rest { load, slack };
            self.joints[k].axes[0] = f / load.max(1e-300);
        }
        self.calm_errors(&new);
        self.loosen();
        self.first = None;
        true
    }

    /// Whether something is pushed otherwise than when it came to rest.
    pub(crate) fn unsettled(&self, holds: &[V3]) -> Vec<usize> {
        let changed = |(j, f): (&Joint, &V3)| match j.hold {
            Hold::Rest { load, slack } => ((*f - j.axes[0] * load).length() > slack).then_some(j.a),
            _ => None,
        };
        let joints = self.joints();
        joints.iter().zip(holds).filter_map(changed).collect()
    }

    /// Follow the contacts of these again.
    pub(crate) fn let_go(&mut self, on: Set, which: impl Fn(&Joint) -> bool) {
        if !self.joints.iter().any(|j| j.rests() && which(j)) {
            return;
        }
        self.carried = self.energy_since_base(on);
        self.settle();
        while let Some(k) = self.joints.iter().position(|j| j.rests() && which(j)) {
            let j = self.joints[k];
            self.base[j.a].at = self.base[j.b].at + j.hook;
            self.joints.remove(k);
            self.hooks.remove(k);
            let from = 9 * self.bodies.len() + 6 + HELD * k;
            if let Some(g) = &mut self.grown {
                g.asides.iter_mut().for_each(|a| drop(a.drain(from..from + HELD)));
            }
        }
        self.calm.fill([0.0; 2]);
        self.loosen();
        self.first = None;
    }

    fn push_joint(&mut self, j: Joint) {
        let end = 9 * self.bodies.len() + 6 + HELD * self.joints.len();
        self.joints.push(j);
        self.hooks.push(Default::default());
        if let Some(g) = &mut self.grown {
            g.asides.iter_mut().for_each(|a| drop(a.splice(end..end, [0.0; HELD])));
        }
    }

    /// An error in how fast they were is gone with their motion. One of where they are stays.
    fn calm_errors(&mut self, new: &[(usize, usize)]) {
        let n = self.bodies.len();
        let Some(mut g) = self.grown.take() else { return };
        for &(i, host) in new {
            let k = self.joints.iter().position(|j| j.rests() && j.a == i).expect("it is at rest");
            let hook = 9 * n + 6 + HELD * k;
            let mut most = 1.0f64;
            for aside in &mut g.asides {
                let arm = read(aside, 9 * i) - read(aside, 9 * host);
                write(aside, hook, arm);
                most = most.max(arm.length() / self.norm.metres[i]);
            }
            g.calmed(i, most);
        }
        self.tie_errors(&mut g.asides);
        self.grown = Some(g);
    }

    /// What lies still is off as its host and its arm are. Worked out from those, it does
    /// not feel the rounding of a far place.
    pub(crate) fn tie_errors(&self, asides: &mut [Vec<f64>; 2]) {
        let joints = self.joints();
        for (k, j) in joints.iter().enumerate().filter(|x| x.1.rests()) {
            let (one, two, w) = (&self.bodies[j.a], &self.bodies[j.b], self.turning(j.b));
            for aside in asides.iter_mut() {
                let arm = read(aside, 9 * self.bodies.len() + 6 + HELD * k);
                let host = [0, 3, 6].map(|c| read(aside, 9 * j.b + c));
                let turn = host[2] / two.moment();
                let speed = host[1] / two.mass + turn.cross(j.hook) + w.cross(arm);
                write(aside, 9 * j.a, host[0] + arm);
                write(aside, 9 * j.a + 3, speed * one.mass);
                write(aside, 9 * j.a + 6, one.spin(turn, &self.lay[j.a]));
            }
        }
    }

    /// What lies still goes where its host goes, whatever that is off by. So only what is
    /// free asks for more care of the host than the host itself.
    pub(crate) fn loosen(&mut self) {
        let rests: Vec<bool> = (0..self.bodies.len()).map(|i| self.rests_on(i).is_some()).collect();
        let old = self.norm.finest.clone();
        self.norm.refine(&rests);
        if let Some(g) = &mut self.grown {
            g.rest(self.joints.iter().filter(|j| j.rests()).fold(vec![None; rests.len()], |mut on, j| {
                on[j.a] = Some(j.b);
                on
            }));
            for (i, old) in old.iter().enumerate().filter(|x| *x.1 < self.norm.finest[x.0]) {
                g.rescale(i, old / self.norm.finest[i]);
            }
        }
    }
}

fn read(row: &[f64], at: usize) -> V3 {
    V3::from_slice(&row[at..at + 3])
}

fn write(row: &mut [f64], at: usize, v: V3) {
    row[at..at + 3].copy_from_slice(&v.to_array());
}
