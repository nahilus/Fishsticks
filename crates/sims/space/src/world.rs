//! The space itself: it decides which effects are worth the work, and says how
//! far off it may be.
//!
//! What a person switches off is not part of this world, and nothing is worked
//! out for it. What is left out because it is small is still sized at every
//! step, and all that was left out is added up, with how errors grow. So the
//! promise holds without a second run beside the first. See `grow.rs`.

use crate::body::{Body, Kind, Place};
use crate::effect::{Effect, Set, Switch};
#[cfg(feature = "sabotage")]
use crate::force::Sabotage;
use crate::grow::{Grown, Norm, curve};
use crate::joint::Joint;
use crate::light::{Mass, Ray, ray};
use crate::shape::{Faces, UPRIGHT, surface};
use crate::size::{Pulls, Sized, Unmodelled, pulls, sizes};
use crate::track::{Busy, HEAVIEST_DEAD, Halt, Track};
use fs_core::V3;
use fs_core::constants::NATURE;
use fs_core::math::{cos, sin};

/// An effect may shift things by this part of what they may be off, before it
/// is switched on.
const SHARE: f64 = 0.01;
/// Errors in a step, as parts of the same.
const FINE: f64 = 1e-7;
/// Nobody knows which way an error points, and some ways grow faster than the
/// ones that are followed.
const CAUTION: f64 = 2.0;
/// How often the effects may be worked out in one step: less where many things
/// make each time dearer.
fn most(count: usize) -> u64 {
    (2_000_000 / (count * count).max(1) as u64).clamp(60_000, 400_000)
}
/// From this step on, in seconds, what lies still is carried along. Shorter ones follow
/// each contact.
const RIDES: f64 = 0.1;
/// The shortest step, as a part of the one that was asked for.
const SHORTEST: f64 = 1e-8;
/// A step ten times longer is tried once one took this many times less than the most.
const EASY: u64 = 40;
/// Parts of its radius by which a thing may be off: at the start, and the range
/// that a person can choose.
pub const USUAL: f64 = 0.02;
pub const RANGE: [f64; 2] = [1e-5, 1.0];

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// An effect grew too large to leave out. The energy that the change of
    /// rules added, in joules, is not part of the account.
    On { step: u64, effect: Effect, jump: f64 },
    /// A joint broke, when it was pulled or pushed with so many newtons.
    Broke { step: u64, joint: usize, load: f64 },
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
    /// Where its own x and y axes point.
    pub lies: Faces,
}

impl NewBody {
    /// Upright, and still.
    pub fn new(body: Body, at: V3) -> Self {
        Self { body, at, velocity: V3::ZERO, turning: V3::ZERO, lies: UPRIGHT }
    }
}

/// Momentum and angular momentum at the start, for the laws.
#[derive(Clone, Copy, Debug, Default)]
struct Start {
    momentum: V3,
    spin: V3,
    twist: V3,
    /// Change of energy up to when the effects last changed.
    energy: f64,
    /// What had left it by then: heat, waves, and what is inside.
    left: [f64; 4],
}

/// The same things under a set of effects of its own, in finer steps.
#[derive(Clone, Debug)]
pub struct Exact {
    pub track: Track,
    on: Set,
}

impl Exact {
    /// Go on by this many seconds.
    pub fn advance(&mut self, time: f64) {
        self.track.advance(time, self.on, 0.1 * FINE);
    }
}

#[derive(Clone, Debug)]
pub struct World {
    now: Track,
    /// The same with every effect of nature, only while a person compares.
    truth: Option<Exact>,
    switches: [Switch; 9],
    /// Parts of its radius by which each thing may be off.
    part: f64,
    /// How far ahead effects are judged, in seconds.
    ahead: f64,
    step_size: f64,
    steps: u64,
    /// The step of the last change by hand.
    since: u64,
    kept: Set,
    sizes: Sized,
    start: Start,
    events: Vec<Event>,
    /// The bodies before the last step.
    was: Vec<Body>,
    /// The step that was asked for. `step_size` is shorter while something is too quick for
    /// that, and what it is.
    wanted: f64,
    slowed: Option<Busy>,
    /// Seconds from the last change by hand to step `since`.
    lived: f64,
    /// What even the shortest step is too long for. Nothing moves until something is changed.
    stuck: Option<Busy>,
}

impl World {
    /// Each thing may be off by `part` of its radius.
    pub fn new(bodies: &[NewBody], step_size: f64, part: f64, ahead: f64) -> Self {
        Self::held_by(&[], bodies, step_size, part, ahead)
    }

    /// The same with strings and wheels between them.
    pub fn held_by(joints: &[Joint], bodies: &[NewBody], step_size: f64, part: f64, ahead: f64) -> Self {
        let mut new = Self {
            now: Track::new(vec![], &[], &[], &[], Set::NONE),
            truth: None,
            switches: [Switch::Auto; 9],
            part,
            ahead,
            step_size,
            steps: 0,
            since: 0,
            kept: Set::ALL,
            sizes: Sized::default(),
            start: Start::default(),
            events: vec![],
            was: vec![],
            wanted: step_size,
            slowed: None,
            lived: 0.0,
            stuck: None,
        };
        new.fill(bodies, joints);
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

    /// What it was before the last step.
    pub fn was(&self, i: usize) -> &Body {
        self.was.get(i).unwrap_or(&self.now.bodies[i])
    }

    pub fn place(&self, i: usize) -> Place {
        self.now.place(i)
    }

    pub fn velocities(&self) -> Vec<V3> {
        self.now.velocities(self.kept)
    }

    /// Seconds by which the clock of each is ahead of one far away since they were set
    /// alike: less than nothing. Without relativity all clocks agree.
    pub fn clocks(&self) -> &[f64] {
        &self.now.clocks
    }

    /// Set them, since `fill` sets all alike.
    pub fn set_clocks(&mut self, to: &[f64]) {
        self.now.clocks.copy_from_slice(to);
    }

    pub fn turning(&self, i: usize) -> V3 {
        self.now.turning(i)
    }

    /// Where it is at a part of the last step, from 0 at its start to 1 at its
    /// end, and what it was by then. `None` if it had become part of another.
    ///
    /// The curve leaves and reaches every moment that was worked out with the
    /// speeds of that moment. How far it may be off counts in `error`.
    pub fn seen(&self, i: usize, part: f64) -> Option<(Body, V3)> {
        let bodies =
            &self.now.knots.iter().rev().find(|k| k.bodies.is_some() && k.time <= part * self.step_size);
        let before = if self.now.knots.is_empty() { &self.now.bodies } else { &self.was };
        let body = *bodies.and_then(|k| k.bodies.as_ref()).unwrap_or(before).get(i)?;
        let at = || on_curve(&self.now, i, part * self.step_size);
        (body.mass > 0.0).then(|| (body, at()))
    }

    /// Where it would be with every effect, at the same part of the last step.
    pub fn true_place(&self, i: usize, part: f64) -> Option<V3> {
        let t = &self.truth.as_ref()?.track;
        Some(on_curve(t, t.root(i), part * self.step_size))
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
        self.lived + (self.steps - self.since) as f64 * self.step_size
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Metres from the surface of `i` to a point beside something this large, and the
    /// way up there.
    pub fn over(&self, i: usize, at: V3, size: f64) -> (f64, V3) {
        surface(self.body(i), &self.now.lies()[i], self.place(i).at, at, size)
    }

    /// Whether these could be put there without pressing into anything else.
    pub fn fits(&self, moved: &[(usize, V3, Faces)]) -> bool {
        self.now.fits(moved)
    }

    /// Whether a hinge lets these two be in each other.
    pub fn pinned(&self, a: usize, b: usize) -> bool {
        self.now.pinned(a, b)
    }

    /// How everything lies: its own x and y axes.
    pub fn lies(&self) -> Vec<Faces> {
        self.now.lies()
    }

    /// Strings, springs and lanes, with their hooks where they are now.
    pub fn joints(&self) -> Vec<Joint> {
        self.now.joints().into_iter().filter(|j| !j.rests()).collect()
    }

    /// The newtons with which each of them pulls or pushes now.
    pub fn loads(&self) -> Vec<f64> {
        let at = self.now.places();
        self.joints().iter().map(|j| j.load(&at)).collect()
    }

    /// How heavy a car is on its road, and how hard the road pushes its wheels
    /// sideways, in newtons.
    pub fn grip(&self, car: usize) -> Option<[f64; 2]> {
        self.now.grip(car, self.kept)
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

    /// Parts of its radius by which each thing may be off.
    pub fn part(&self) -> f64 {
        self.part
    }

    pub fn set_part(&mut self, part: f64) {
        self.part = part.clamp(RANGE[0], RANGE[1]);
        self.changed();
    }

    /// Metres by which this one may be off, as seen from what it belongs to.
    pub fn allowed(&self, i: usize) -> f64 {
        self.now.norm.metres[i]
    }

    /// The large thing that this one is measured from.
    pub fn above(&self, i: usize) -> Option<usize> {
        self.now.norm.above[i]
    }

    /// Effects that a person has taken out of this world.
    pub fn missed(&self) -> Set {
        Effect::ALL.into_iter().filter(|&e| self.switch(e) == Switch::Off).collect()
    }

    // ---- how good it is

    /// Run nature with every effect beside this world, from now on.
    pub fn compare(&mut self, on: bool) {
        self.truth = on.then(|| self.exact(Set::ALL));
    }

    pub fn compares(&self) -> bool {
        self.truth.is_some()
    }

    /// The same things from here on with these effects, all of them at work.
    pub fn exact(&self, on: Set) -> Exact {
        let mut track = self.now.with(self.kept, on);
        (track.grown, track.bug) = (None, None);
        (track.left, track.gone) = (Set::NONE, Set::NONE);
        Exact { track, on }
    }

    /// The one that is farthest from where another run has it, as a part of what
    /// it may be off, and in metres.
    pub fn apart(&self, other: &Exact) -> (usize, f64, f64) {
        let t = &other.track;
        let off = |i: usize| self.now.place(self.now.root(i)).at - t.place(t.root(i)).at;
        let one = |i: usize| {
            let metres = (off(i) - self.above(i).map_or(V3::ZERO, off)).length();
            (i, metres / self.allowed(i), metres)
        };
        (0..self.count()).map(one).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or_default()
    }

    /// How far things are from nature, if that is compared.
    pub fn off(&self) -> Option<(usize, f64, f64)> {
        self.truth.as_ref().map(|t| self.apart(t))
    }

    /// How far what is not built may have moved things. This and the next are
    /// parts of what each thing may be off: 1 is as far as it may be.
    pub fn unmodelled(&self) -> [(Unmodelled, f64); 5] {
        let g = self.grown();
        let (most, added) = (g.most(), g.added_but(None));
        [0, 1, 2, 3, 4].map(|i| (Unmodelled::ALL[i], CAUTION * most * added.others[i]))
    }

    /// How far rounding, steps and effects that were left out may have led
    /// things astray, with what has grown out of that.
    pub fn doubt(&self) -> f64 {
        let g = self.grown();
        let added = g.added_but(None);
        CAUTION * g.most() * (added.slip + added.left.iter().sum::<f64>())
            + CAUTION * g.borne()
            + self.now.curve
    }

    /// Everything that may be wrong in this world.
    pub fn error(&self) -> f64 {
        self.doubt() + self.unmodelled().iter().map(|u| u.1).sum::<f64>()
    }

    fn grown(&self) -> &Grown {
        self.now.grown.as_ref().expect("the shown course is always watched")
    }

    /// How much slower a clock at rest goes here than far away, and how much
    /// longer a metre is, both as parts: Σ GM/rc². What moves and spins adds a
    /// little that is not counted. Inside a thing it is as in a ball that is the
    /// same all through.
    pub fn bent(&self, at: V3, part: f64) -> f64 {
        let one = |i: usize| {
            let (body, place) = self.seen(i, part)?;
            let (r, size) = ((at - place).length(), body.radius);
            let far = if r > size { 1.0 / r } else { (1.5 - 0.5 * r * r / (size * size)) / size };
            Some(NATURE.g * body.mass * far / (NATURE.c * NATURE.c))
        };
        (0..self.count()).filter_map(one).sum()
    }

    /// The way of light that would pass `through` this way if nothing bent it, from
    /// `back` metres before that to `ahead` metres behind.
    pub fn light(&self, through: V3, way: V3, [back, ahead]: [f64; 2], part: f64) -> Ray {
        let speeds = self.velocities();
        let one = |i: usize| self.seen(i, part).map(|(body, at)| Mass { body, at, velocity: speeds[i] });
        let all: Vec<Option<Mass>> = (0..self.count()).map(one).collect();
        let off = |e| self.switch(e) == Switch::Off;
        let bends = !off(Effect::Relativity) && !off(Effect::Gravity);
        ray(&all, bends, through, way, back, ahead)
    }

    // ---- laws

    /// Energy now less energy at the start of the account, and what has left it
    /// as heat from bounces, from rubbing, as waves, and into what merged.
    pub fn energy(&self) -> (f64, [f64; 4]) {
        let now = self.gone();
        let left = [0, 1, 2, 3].map(|i| now[i] - self.start.left[i]);
        (self.start.energy + self.now.energy_since_base(self.kept), left)
    }

    fn gone(&self) -> [f64; 4] {
        [self.now.heat[0], self.now.heat[1], self.now.waves, self.now.inside]
    }

    /// Joules that a merger may have moved without a place in the account.
    pub fn fuzz(&self) -> f64 {
        self.now.fuzz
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
        let mut out = [0.0; 3];
        for &i in &all {
            let (p, b) = (self.place(i), self.body(i));
            let push = p.push - drift * b.mass;
            out[0] += push.length_squared() / (2.0 * b.mass);
            out[1] += push.length();
            out[2] += (p.at - middle).cross(push).length();
        }
        // A ball on a planet is bound to it by far more energy than it ever moves.
        // What counts is the part that was turned over.
        let held = self.energies()[1].abs();
        out[0] += held.min(out[0] + self.now.fell(self.kept).abs()) + 1e-12 * held;
        out
    }

    /// What rounding may do to the same three.
    pub fn rounding(&self) -> [f64; 3] {
        let [mut energy, push, round] = self.now.peak;
        // A hook far from the middle of its body is known only to some digits, and what
        // hangs there is pulled along that little way.
        for (j, load) in self.joints().iter().zip(self.loads()) {
            energy += load * (j.hook.length() + j.arm.length());
        }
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
        let (v, lies) = (self.velocities(), self.now.lies());
        let one = |i: usize| {
            let p = self.now.place(i);
            let body = self.now.bodies[i];
            let (turning, lies) = (body.turning(p.spin, &lies[i]), lies[i]);
            self.now.here(i).then_some(NewBody { body, at: p.at, velocity: v[i], turning, lies })
        };
        (0..self.count()).map(one).collect()
    }

    /// Start again from here with these.
    pub fn fill(&mut self, bodies: &[NewBody], joints: &[Joint]) {
        let at: Vec<V3> = bodies.iter().map(|b| b.at).collect();
        let v: Vec<V3> = bodies.iter().map(|b| b.velocity).collect();
        let spin: Vec<V3> = bodies.iter().map(|b| b.body.spin(b.turning, &b.lies)).collect();
        let lies: Vec<Faces> = bodies.iter().map(|b| b.lies).collect();
        let kinds = bodies.iter().map(|b| b.body).collect();
        self.kept = Set::ALL;
        let bug = self.now.bug;
        self.now = Track::held_by(joints.to_vec(), kinds, &at, &v, &spin, &lies, Set::ALL);
        self.now.bug = bug;
        (self.now.most, self.now.keep) = (most(self.now.bodies.len()), true);
        self.events.clear();
        self.changed();
    }

    /// Seconds for which effects are judged.
    pub fn ahead(&self) -> f64 {
        self.ahead
    }

    /// Go on in steps of another size, for things of another size. Effects are judged
    /// anew, for so many seconds ahead.
    pub fn set_pace(&mut self, step: f64, ahead: f64) {
        (self.step_size, self.wanted, self.ahead) = (step, step, ahead);
        self.changed();
    }

    #[cfg(feature = "sabotage")]
    pub fn sabotage(&mut self, bug: Sabotage) {
        self.now.bug = Some(bug);
        self.changed();
    }

    /// Something is other than it was. Judge every effect again.
    fn changed(&mut self) {
        (self.stuck, self.slowed) = (None, None);
        self.step_size = self.wanted;
        (self.since, self.lived) = (self.steps, 0.0);
        self.now.rides = self.wanted >= RIDES;
        if !self.now.rides {
            self.now.let_go(self.kept, |_| true);
        }
        self.now.halt = None;
        self.now.knots.clear();
        self.now.curve = 0.0;
        (self.now.age, self.now.fuzz) = (0.0, 0.0);
        let places = self.now.places();
        self.now.norm = Norm::of(&self.now.bodies, &places, self.part, self.ahead / 60.0);
        self.now.grown = None;
        self.now.loosen();
        self.now.watch_errors();
        self.now.gone = self.missed();
        let pulls = pulls(&self.now.bodies, &places, self.now.gone, self.ahead);
        self.judge(&pulls);
        let new = self.wanted(Set::NONE);
        self.now = self.now.with(self.kept, new);
        self.keep(new);
        self.now.peak = [0.0; 3];
        self.now.fastest = 0.0;
        self.now.note_peak();
        let (momentum, spin) = (self.now.momentum(), self.now.spin());
        self.start = Start { momentum, spin, twist: self.now.twist, energy: 0.0, left: self.gone() };
        self.now.halt = self.impossible().or_else(|| self.now.at_once());
        if self.truth.is_some() {
            self.compare(true);
        }
    }

    fn keep(&mut self, new: Set) {
        self.kept = new;
        let small = |e: &Effect| !new.has(*e) && self.switch(*e) == Switch::Auto;
        self.now.left = Effect::ALL.into_iter().filter(small).collect();
    }

    /// Something that nothing could hold up.
    fn impossible(&self) -> Option<Halt> {
        self.ids().find_map(|i| {
            let b = self.body(i);
            // Buchdahl: whatever it is made of, it needs 9/8 of the radius that a
            // hole of its mass has.
            let least = 2.25 * NATURE.g * b.mass / (NATURE.c * NATURE.c);
            match b.kind {
                Kind::Hole => None,
                Kind::Dead if b.mass > HEAVIEST_DEAD => Some(Halt::Heavy(i)),
                _ => (b.radius < least).then_some(Halt::Inside(i)),
            }
        })
    }

    fn judge(&mut self, pulls: &[Pulls]) {
        self.sizes = sizes(pulls, self.ahead, &self.now.norm.finest);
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
                    || self.sizes.effects[e as usize].weight > SHARE
            }
        };
        Effect::ALL.into_iter().filter(on).collect()
    }

    // ---- time

    pub fn step(&mut self) {
        self.now.knots.clear();
        if self.stuck.is_some() || self.now.halt.is_some() {
            self.steps += 1;
            return;
        }
        self.hurry();
        loop {
            let before = self.clone();
            self.go_on();
            if self.now.over {
                // Back to before, and only as far as it came.
                let (busy, came) = (self.now.busy(), self.now.came);
                *self = before;
                self.slow_down(busy, came);
                if self.stuck.is_some() {
                    self.steps += 1;
                    return;
                }
                continue;
            }
            // Something came so close within this step that what was left out
            // mattered after all. Then take the step again with it.
            let g = self.grown();
            let (most, left) = (g.most(), g.added_but(None).left);
            let late = self.now.left.each().find(|&e| CAUTION * most * left[e as usize] > SHARE);
            let Some(e) = late.filter(|&e| !self.kept.has(e)) else { return };
            *self = before;
            self.shift_to(self.kept.with(e));
        }
    }

    /// Let a step go by in which nothing happens.
    pub fn rest(&mut self) {
        self.steps += 1;
    }

    /// Why nothing goes on, if what comes next would be a guess.
    pub fn halt(&self) -> Option<Halt> {
        self.now.halt
    }

    /// What is so quick that nothing can go on, if there is such a thing.
    pub fn stuck(&self) -> Option<Busy> {
        self.stuck
    }

    /// What is too quick for the step that was asked for, so that steps are shorter now.
    pub fn slowed(&self) -> Option<Busy> {
        self.slowed
    }

    /// The step that was asked for.
    pub fn asked_step(&self) -> f64 {
        self.wanted
    }

    /// What this one lies still on, and is carried round by.
    pub fn rests_on(&self, i: usize) -> Option<usize> {
        self.now.rests_on(i)
    }

    fn pace_to(&mut self, step: f64) {
        self.lived = self.age();
        (self.since, self.step_size) = (self.steps, step);
    }

    /// Shorter steps, by tens, so that one of them can be worked out.
    fn slow_down(&mut self, busy: Option<Busy>, came: f64) {
        let mut step = 0.1 * self.step_size;
        while step > 0.5 * came && step > SHORTEST * self.wanted {
            step *= 0.1;
        }
        if step < SHORTEST * self.wanted {
            self.stuck = busy.or(Some(Busy::Round(0, 0)));
            return;
        }
        self.pace_to(step);
        self.slowed = busy;
    }

    /// Longer steps again, once the last one was easy.
    fn hurry(&mut self) {
        if self.slowed.is_none() || self.now.did > self.now.most / EASY {
            return;
        }
        let step = 10.0 * self.step_size;
        if step > 0.5 * self.wanted {
            self.pace_to(self.wanted);
            self.slowed = None;
        } else {
            self.pace_to(step);
        }
    }

    /// What will stop it soon, so that a person is warned.
    pub fn soon(&self) -> Option<Halt> {
        self.now.soon()
    }

    fn go_on(&mut self) {
        let h = self.step_size;
        let known = &mut self.now.grown.as_mut().expect("always watched").pulls;
        if !known.is_empty() {
            let known = std::mem::take(known);
            self.judge(&known);
            self.now.grown.as_mut().expect("always watched").pulls = known;
        }
        let new = self.wanted(self.kept);
        if new != self.kept {
            self.shift_to(new);
        }
        self.was.clone_from(&self.now.bodies);
        let merges = self.now.advance(h, self.kept, FINE);
        self.steps += 1;
        for m in &merges {
            let (kept, gone, speed) = (m.kept, m.gone, m.speed);
            self.events.push(Event::One { step: self.steps, kept, gone, speed });
        }
        for &(joint, load) in &self.now.snapped {
            self.events.push(Event::Broke { step: self.steps, joint, load });
        }
        if let Some(t) = &mut self.truth {
            t.advance(h);
            if t.track.over || t.track.halt.is_some() {
                self.truth = None;
            }
        }
    }

    /// Go on with other effects, from the same places and velocities.
    fn shift_to(&mut self, new: Set) {
        let energy = |t: &Track, on| t.energies(on).iter().sum::<f64>();
        let old = energy(&self.now, self.kept);
        let (momentum, spin) = (self.now.momentum(), self.now.spin());
        self.start.energy += self.now.energy_since_base(self.kept);
        self.now = self.now.with(self.kept, new);
        for effect in new.each().filter(|&e| !self.kept.has(e)) {
            let jump = energy(&self.now, new) - old;
            self.events.push(Event::On { step: self.steps, effect, jump });
        }
        self.keep(new);
        self.now.note_peak();
        self.start.momentum += self.now.momentum() - momentum;
        self.start.spin += self.now.spin() - spin;
    }
}

fn on_curve(t: &Track, i: usize, time: f64) -> V3 {
    let after = t.knots.iter().position(|k| k.time > time);
    match after {
        Some(k) if k > 0 => {
            let (a, b) = (&t.knots[k - 1], &t.knots[k]);
            let h = b.time - a.time;
            let part = (time - a.time) / h;
            let Some(ride) = a.rests.iter().find(|r| r.on[0] == i) else {
                return curve(a.all[i], b.all[i], h, part);
            };
            let host = ride.on[1];
            let (w, t) = (ride.turning, time - a.time);
            let axis = w.normalize_or_zero();
            let along = axis * axis.dot(ride.arm);
            let angle = w.length() * t;
            let arm = along + (ride.arm - along) * cos(angle) + axis.cross(ride.arm) * sin(angle);
            curve(a.all[host], b.all[host], h, part) + arm
        }
        _ => t.place(i).at,
    }
}
