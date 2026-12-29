//! The space itself: it decides which effects are worth the work, follows a
//! twin that has them all, and says how far off it may be.
//!
//! `now` is what is shown. `truth` has every effect; those that are left out of
//! `now` are worked out for it once a step. `near` is like `now`, but started a
//! little aside, and shows how fast small differences grow.

use crate::body::{Body, Place};
use crate::effect::{Effect, Set, Switch};
#[cfg(feature = "sabotage")]
use crate::force::Sabotage;
use crate::size::{Sized, Unmodelled, sizes};
use crate::track::Track;
use fs_core::V3;

/// An effect may shift things by this part of the wanted precision before it is
/// switched on.
const SHARE: f64 = 0.1;
/// Errors in a step, as parts of the wanted precision.
const FINE: f64 = 1e-6;
const TWIN: f64 = 1e-2;
/// How far aside `near` starts, as a part of the wanted precision.
const ASIDE: f64 = 1e-2;

/// How often the effects may be worked out in one step.
const MOST: u64 = 60_000;
/// What the distance to the twin is taken times, for what the twin leaves out.
const MARGIN: f64 = 1.1;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// An effect grew too large to leave out. The energy that the change of
    /// rules added, in joules, is part of the account.
    On { step: u64, effect: Effect, jump: f64 },
    /// Everything was moved onto the twin, this far away.
    Moved { step: u64, by: f64 },
    /// Two became one.
    One { step: u64, kept: usize, gone: usize, speed: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct NewBody {
    pub body: Body,
    pub at: V3,
    pub velocity: V3,
    /// Radians a second about its axis.
    pub turning: V3,
}

/// Energy, momentum and angular momentum at the start, for the laws.
#[derive(Clone, Copy, Debug, Default)]
struct Start {
    momentum: V3,
    spin: V3,
    twist: V3,
    /// Heat and waves up to when the energy account was opened.
    left: [f64; 3],
}

#[derive(Clone, Debug)]
pub struct World {
    now: Track,
    truth: Track,
    near: Track,
    switches: [Switch; 8],
    /// Metres by which things may be off.
    precision: f64,
    /// How far ahead effects are judged, in seconds.
    ahead: f64,
    step_size: f64,
    steps: u64,
    /// The step of the last change by hand.
    since: u64,
    kept: Set,
    /// How much finer than usual.
    finer: f64,
    /// Metres by which the twin itself may be off.
    doubt: f64,
    /// Sums over time of the pulls that are not simulated, and of their time.
    missing: [f64; 5],
    off: f64,
    sizes: Sized,
    start: Start,
    events: Vec<Event>,
    apart: u32,
    /// Two that are too quick to follow. Nothing moves until something is changed.
    stuck: Option<[usize; 2]>,
}

impl World {
    pub fn new(bodies: &[NewBody], step_size: f64, precision: f64, ahead: f64) -> Self {
        let zero = Track::new(vec![], &[], &[], &[], Set::NONE);
        let mut new = Self {
            now: zero.clone(),
            truth: zero.clone(),
            near: zero,
            switches: [Switch::Auto; 8],
            precision,
            ahead,
            step_size,
            steps: 0,
            since: 0,
            kept: Set::ALL,
            finer: 1.0,
            doubt: 0.0,
            missing: [0.0; 5],
            off: 0.0,
            sizes: Sized::default(),
            start: Start::default(),
            events: vec![],
            apart: 0,
            stuck: None,
        };
        new.fill(bodies);
        new
    }

    // ---- what there is

    pub fn count(&self) -> usize {
        self.now.bodies.len()
    }

    /// Those that have not become part of another.
    pub fn ids(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.count()).filter(|&i| self.now.here(i))
    }

    pub fn here(&self, i: usize) -> bool {
        i < self.count() && self.now.here(i)
    }

    pub fn body(&self, i: usize) -> &Body {
        &self.now.bodies[i]
    }

    pub fn place(&self, i: usize) -> Place {
        self.now.place(i)
    }

    pub fn velocities(&self) -> Vec<V3> {
        self.now.velocities(self.kept)
    }

    pub fn turning(&self, i: usize) -> V3 {
        self.now.turning(i)
    }

    /// Where it would be with every effect.
    pub fn true_place(&self, i: usize) -> V3 {
        self.truth.place(self.truth.root(i)).at
    }

    pub fn root(&self, i: usize) -> usize {
        self.now.root(i)
    }

    pub fn step_size(&self) -> f64 {
        self.step_size
    }

    pub fn step_number(&self) -> u64 {
        self.steps
    }

    /// Seconds since the last change by hand.
    pub fn age(&self) -> f64 {
        (self.steps - self.since) as f64 * self.step_size
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn touching(&self) -> bool {
        self.now.touching()
    }

    pub fn track(&self) -> &Track {
        &self.now
    }

    // ---- effects

    pub fn switch(&self, e: Effect) -> Switch {
        self.switches[e as usize]
    }

    /// The effects that act now.
    pub fn kept(&self) -> Set {
        self.kept
    }

    /// How large each effect is, for the time ahead.
    pub fn sizes(&self) -> &Sized {
        &self.sizes
    }

    pub fn set_switch(&mut self, e: Effect, to: Switch) {
        self.switches[e as usize] = to;
        self.changed();
    }

    pub fn precision(&self) -> f64 {
        self.precision
    }

    pub fn set_precision(&mut self, metres: f64) {
        self.precision = metres;
        self.changed();
    }

    /// Effects that a person has taken out although they matter here.
    pub fn missed(&self) -> Set {
        let large = |e: Effect| self.sizes.effects[e as usize].shift > SHARE * self.precision;
        let contact = |e: Effect| matches!(e, Effect::Loss | Effect::Friction);
        let off = |&e: &Effect| self.switch(e) == Switch::Off && (contact(e) || large(e));
        Effect::ALL.into_iter().filter(off).collect()
    }

    // ---- how good it is

    /// How far things are from where every effect would have them, in metres.
    pub fn off(&self) -> f64 {
        self.off
    }

    /// How far the effects that are not simulated may have moved things.
    pub fn unmodelled(&self) -> [(Unmodelled, f64); 5] {
        let t = self.age();
        let now = crate::size::sizes(&self.now.bodies, &self.now.places(), Set::NONE, t);
        let mean = |i: usize| {
            let size = now.others[i];
            let share = if size.pull > 0.0 && t > 0.0 { self.missing[i] / (size.pull * t) } else { 0.0 };
            size.shift * share
        };
        [0, 1, 2, 3, 4].map(|i| (Unmodelled::ALL[i], mean(i)))
    }

    /// How far rounding and steps may have led even the twin astray, with what
    /// has grown out of that.
    pub fn doubt(&self) -> f64 {
        self.doubt
    }

    /// Everything that may be wrong, in metres, but for effects that a person
    /// took out.
    pub fn error(&self) -> f64 {
        // What is left out is worked out once a step, so this is good to a part.
        let off = if self.missed() == Set::NONE { MARGIN * self.off } else { 0.0 };
        off + self.doubt + self.unmodelled().iter().map(|u| u.1).sum::<f64>()
    }

    // ---- laws

    /// Energy now less energy at the start of the account, and what has left it
    /// as heat from bounces, from rubbing, and as waves.
    pub fn energy(&self) -> (f64, [f64; 3]) {
        let now = [self.now.heat[0], self.now.heat[1], self.now.waves];
        let left = [0, 1, 2].map(|i| now[i] - self.start.left[i]);
        (self.now.energy_since_base(self.kept), left)
    }

    /// Of motion, and between bodies. For scale.
    pub fn energies(&self) -> [f64; 2] {
        self.now.energies(self.kept)
    }

    /// Joules, newton seconds and their angular kin that are at play here: of how
    /// things move about their common middle, without the spin of heavy ones.
    pub fn at_play(&self) -> [f64; 3] {
        let all: Vec<usize> = self.ids().collect();
        let mass: f64 = all.iter().map(|&i| self.body(i).mass).sum();
        let mean = |f: &dyn Fn(&Place, f64) -> V3| {
            all.iter().map(|&i| f(&self.place(i), self.body(i).mass)).sum::<V3>() / mass
        };
        let (middle, drift) = (mean(&|p, m| p.at * m), mean(&|p, _| p.push));
        let mut out = [self.energies()[1].abs(), 0.0, 0.0];
        for &i in &all {
            let (p, b) = (self.place(i), self.body(i));
            let push = p.push - drift * b.mass;
            out[0] += push.length_squared() / (2.0 * b.mass);
            out[1] += push.length();
            out[2] += (p.at - middle).cross(push).length();
        }
        out
    }

    /// What rounding may do to the same three.
    pub fn rounding(&self) -> [f64; 3] {
        let [energy, push, round] = self.now.peak;
        [1e-15 * energy, 1e-13 * push, 1e-13 * round].map(|x| x + 1e-300)
    }

    /// Change of the momentum of everything since the last change by hand.
    pub fn momentum_change(&self) -> V3 {
        self.now.momentum() - self.start.momentum
    }

    /// Change of angular momentum, and what the waves took.
    pub fn spin_change(&self) -> (V3, V3) {
        (self.now.spin() - self.start.spin, self.now.twist - self.start.twist)
    }

    // ---- change by hand

    /// Everything as it is, to change and give back to `fill`.
    pub fn bodies(&self) -> Vec<Option<NewBody>> {
        let v = self.velocities();
        let one = |i: usize| {
            let p = self.now.place(i);
            let body = self.now.bodies[i];
            let turning = p.spin / body.moment();
            self.now.here(i).then_some(NewBody { body, at: p.at, velocity: v[i], turning })
        };
        (0..self.count()).map(one).collect()
    }

    /// Start again from here with these.
    pub fn fill(&mut self, bodies: &[NewBody]) {
        let at: Vec<V3> = bodies.iter().map(|b| b.at).collect();
        let v: Vec<V3> = bodies.iter().map(|b| b.velocity).collect();
        let spin: Vec<V3> = bodies.iter().map(|b| b.turning * b.body.moment()).collect();
        let kinds = bodies.iter().map(|b| b.body).collect();
        self.kept = Set::ALL;
        let bug = self.now.bug;
        self.now = Track::new(kinds, &at, &v, &spin, Set::ALL);
        self.now.bug = bug;
        self.now.most = MOST;
        self.events.clear();
        self.changed();
    }

    #[cfg(feature = "sabotage")]
    pub fn sabotage(&mut self, bug: Sabotage) {
        self.now.bug = Some(bug);
        self.changed();
    }

    /// Something is other than it was. Judge every effect again.
    fn changed(&mut self) {
        self.stuck = None;
        self.since = self.steps;
        self.finer = 1.0;
        self.doubt = 0.0;
        self.missing = [0.0; 5];
        self.off = 0.0;
        self.judge();
        let new = self.wanted(Set::NONE);
        self.now = self.now.with(self.kept, new);
        self.kept = new;
        self.open();
        self.now.peak = [0.0; 3];
        self.now.fastest = 0.0;
        self.now.note_peak();
        self.start.momentum = self.now.momentum();
        self.start.spin = self.now.spin();
        self.start.twist = self.now.twist;
        self.twin();
    }

    /// Open the energy account anew.
    fn open(&mut self) {
        self.now.rest_base();
        self.start.left = [self.now.heat[0], self.now.heat[1], self.now.waves];
    }

    fn twin(&mut self) {
        self.truth = self.now.with(self.kept, Set::ALL);
        self.truth.bug = None;
        self.sidestep();
    }

    fn sidestep(&mut self) {
        self.near = self.now.clone();
        let mut way = V3::new(0.36, 0.48, 0.8) * (ASIDE * self.precision);
        for i in 0..self.count() {
            self.near.nudge(i, way);
            way = V3::new(way.z, -way.x, way.y);
        }
    }

    fn judge(&mut self) {
        let off = Effect::ALL.into_iter().filter(|&e| self.switch(e) == Switch::Off).collect();
        self.sizes = sizes(&self.now.bodies, &self.now.places(), off, self.ahead);
    }

    /// The effects that ought to act. What was on stays on until something is
    /// changed by hand.
    fn wanted(&self, before: Set) -> Set {
        let on = |&e: &Effect| match self.switch(e) {
            Switch::On => true,
            Switch::Off => false,
            Switch::Auto => {
                // What happens in a bounce is worked out only in a bounce anyway.
                matches!(e, Effect::Loss | Effect::Friction)
                    || before.has(e)
                    || self.sizes.effects[e as usize].shift > SHARE * self.precision
            }
        };
        Effect::ALL.into_iter().filter(on).collect()
    }

    // ---- time

    pub fn step(&mut self) {
        if self.stuck.is_some() {
            self.steps += 1;
            return;
        }
        let before = self.clone();
        self.go_on();
        if self.now.over || self.truth.over || self.near.over {
            // Back to before, rather than show what is only half worked out.
            let steps = self.steps;
            *self = before;
            (self.steps, self.stuck) = (steps, Some(self.quickest()));
        }
    }

    /// Two that would keep the simulation too busy, if there are any.
    pub fn stuck(&self) -> Option<[usize; 2]> {
        self.stuck
    }

    fn quickest(&self) -> [usize; 2] {
        let mut best = ([0, 0], f64::INFINITY);
        for a in self.ids() {
            for b in self.ids().filter(|&b| b > a) {
                let (p, q) = (self.now.place(a), self.now.place(b));
                let v = p.push / self.body(a).mass - q.push / self.body(b).mass;
                let time = (p.at - q.at).length() / v.length();
                if time < best.1 {
                    best = ([a, b], time);
                }
            }
        }
        best.0
    }

    fn go_on(&mut self) {
        let h = self.step_size;
        self.judge();
        for (sum, size) in self.missing.iter_mut().zip(self.sizes.others) {
            *sum += size.pull * h;
        }
        let new = self.wanted(self.kept);
        if new != self.kept {
            self.shift_to(new);
        }
        let fine = FINE * self.precision * self.finer;
        let before = self.spread();
        let merges = self.now.advance(h, self.kept, Set::NONE, fine);
        let whole = self.kept.and(self.missed());
        let twins = self.truth.advance(h, whole, Set::ALL, fine * TWIN);
        self.near.advance(h, self.kept, Set::NONE, fine);
        self.steps += 1;
        for m in &merges {
            let (kept, gone, speed) = (m.kept, m.gone, m.speed);
            self.events.push(Event::One { step: self.steps, kept, gone, speed });
        }
        if !merges.is_empty() {
            self.open();
        }
        let calm = merges.is_empty() && twins.is_empty() && !self.now.touching() && !self.near.touching();
        if calm && let (Some(a), Some(b)) = (before, self.spread()) {
            self.doubt *= b / a;
        }
        self.doubt += 10.0 * fine * TWIN;
        if self.spread().is_none_or(|s| s > self.precision) || !merges.is_empty() {
            if self.spread().is_some() && merges.is_empty() {
                let part = ASIDE * self.precision / self.spread().unwrap();
                let now = self.now.clone();
                self.near.nearer(&now, part);
            } else {
                self.sidestep();
            }
        }
        self.off = self.far();
        // The two may meet things at slightly different moments.
        let split = (0..self.count()).any(|i| self.now.here(i) != self.truth.here(i));
        self.apart = if split { self.apart + 1 } else { 0 };
        if self.missed() == Set::NONE && (self.off > 0.25 * self.precision || self.apart > 2) {
            self.correct();
        }
    }

    /// Too far from the twin. Take in the largest effect that is left out, or go
    /// in finer steps, and go on from where the twin is.
    fn correct(&mut self) {
        let by = self.off;
        let left = Effect::ALL
            .into_iter()
            .filter(|&e| !self.kept.has(e) && self.switch(e) == Switch::Auto)
            .max_by(|a, b| {
                let size = |e: &Effect| self.sizes.effects[*e as usize].shift;
                size(a).total_cmp(&size(b))
            });
        match left {
            Some(e) if self.sizes.effects[e as usize].shift > 1e-3 * self.precision => {
                self.shift_to(self.kept.with(e));
            }
            _ => {
                self.finer = (0.1 * self.finer).max(1e-4);
                self.shift_to(self.kept);
            }
        }
        self.events.push(Event::Moved { step: self.steps, by });
        self.apart = 0;
    }

    /// Go on with other effects, from where the twin is.
    fn shift_to(&mut self, new: Set) {
        let energy = |t: &Track, on| t.energies(on).iter().sum::<f64>();
        let old = energy(&self.now, self.kept);
        let bug = self.now.bug;
        let (heat, waves) = (self.now.heat, self.now.waves);
        if self.missed() == Set::NONE {
            self.now = self.truth.with(Set::ALL, new);
        } else {
            self.now = self.now.with(self.kept, new);
        }
        self.now.bug = bug;
        (self.now.heat, self.now.waves) = (heat, waves);
        for effect in new.each().filter(|&e| !self.kept.has(e)) {
            let jump = energy(&self.now, new) - old;
            self.events.push(Event::On { step: self.steps, effect, jump });
        }
        self.kept = new;
        self.open();
        self.now.peak = [0.0; 3];
        self.now.fastest = 0.0;
        self.now.note_peak();
        self.start.momentum = self.now.momentum();
        self.start.spin = self.now.spin();
        self.start.twist = self.now.twist;
        self.sidestep();
        self.off = self.far();
    }

    fn far(&self) -> f64 {
        let apart = |i: usize| (self.now.place(self.now.root(i)).at - self.true_place(i)).length();
        (0..self.count()).map(apart).fold(0.0, f64::max)
    }

    /// How far `near` is from `now`, in place and in speed.
    fn spread(&self) -> Option<f64> {
        let mut most = 0.0f64;
        let time = self.ahead / 60.0;
        for i in 0..self.count() {
            if self.now.here(i) != self.near.here(i) {
                return None;
            }
            if self.now.here(i) {
                let (a, b) = (self.now.place(i), self.near.place(i));
                let speed = (a.push - b.push).length() / self.now.bodies[i].mass;
                most = most.max((a.at - b.at).length() + speed * time);
            }
        }
        Some(most)
    }
}
