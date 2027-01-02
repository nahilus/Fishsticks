//! One course of events: bodies, where they are, and what has left them. Steps
//! are extrapolated midpoint steps (Gragg, Bulirsch and Stoer), as long as the
//! wanted accuracy allows, and short where things come close.

use crate::body::{Body, Kind, Place, melt};
use crate::effect::{Effect, Set};
use crate::force::{COULOMB, Rates, Sabotage, Scene, Touch, between, clocks, motion_since, rates};
use crate::grow::{Grown, Norm};
use crate::joint::{Hold, Joint, Turns};
use crate::shape::{Faces, Shape, UPRIGHT, apart, contacts, pinned, rest_together};
use crate::size::{pulls, shift};
use fs_core::constants::{NATURE, SUN_MASS};
use fs_core::math::{cbrt, pow};
use fs_core::{V3, VecSum};

/// Substeps of the midpoint rule, extrapolated to the tenth order.
const PARTS: [usize; 5] = [2, 4, 6, 8, 10];
/// What lies on something may take steps this much longer than what is about to touch
/// it. That is half a swing, at which each step still looks thirty times.
const PRESSED: f64 = 10.0;

/// What breaks is found to this part of the pull that it takes.
const JUST: f64 = 1e-9;

/// The most mass that neutrons can hold up.
pub const HEAVIEST_DEAD: f64 = 2.2 * SUN_MASS;

/// Why a scene cannot go on: what comes next is not in this engine, and would
/// be a guess.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Halt {
    /// Two holes or neutron stars are inside their last steady orbit.
    Merger(usize, usize),
    /// The first is torn apart by the second.
    Torn(usize, usize),
    /// A neutron star has more on it than it can hold.
    Heavy(usize),
    /// Too small for its mass to be held up by anything.
    Inside(usize),
    /// The first is so fast so deep beside the second that the first step beyond
    /// Newton is more than what it corrects.
    Beyond(usize, usize),
}

/// A moment in a step: seconds since it began, and places and velocities.
#[derive(Clone, Debug, PartialEq)]
pub struct Knot {
    pub time: f64,
    pub all: Vec<[V3; 2]>,
    /// The bodies from here on, where some became one.
    pub bodies: Option<Vec<Body>>,
    /// What lies still on what, from where it lies and how fast that turns.
    pub rests: Vec<Ride>,
}

/// The first lies still on the second, at the end of this arm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ride {
    pub on: [usize; 2],
    pub arm: V3,
    pub turning: V3,
}

/// Two that became one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Merge {
    /// What is left, and what became part of it.
    pub kept: usize,
    pub gone: usize,
    /// Metres a second at which they met.
    pub speed: f64,
}

/// What asks for the shortest steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    /// These touch, or are about to.
    Touch(usize, usize),
    /// Something stiff holds the first to the second.
    Held(usize, usize),
    /// These go round or past each other.
    Round(usize, usize),
}

#[derive(Clone, Debug)]
pub struct Track {
    pub bodies: Vec<Body>,
    pub(crate) base: Vec<Place>,
    /// What has changed since `base`, kept apart so that small changes of large
    /// numbers are not lost.
    by: Vec<Place>,
    /// What holds two together, as it was at `base`, and how the hooks have moved.
    pub(crate) joints: Vec<Joint>,
    pub(crate) hooks: Vec<Turns>,
    /// How each body lies, as it was at `base`, and what has changed since.
    pub(crate) lay: Vec<Faces>,
    leans: Vec<Faces>,
    /// For each body, the one it has become part of, or itself.
    into: Vec<usize>,
    /// Joules from bounces and from rubbing, and in waves of gravity.
    pub heat: [f64; 2],
    pub waves: f64,
    pub twist: V3,
    /// Seconds by which the clock of each is ahead of one far away, so less than
    /// nothing. It lies on its surface, at a pole.
    pub clocks: Vec<f64>,
    /// Energy that a merger took from motion and from between the two, and that
    /// is inside the new body now: heat, and what holds it together.
    pub inside: f64,
    /// What a merger may have changed that these sums leave out.
    pub fuzz: f64,
    /// Change of energy up to when the base was set.
    pub(crate) carried: f64,
    pub next: f64,
    /// Rates at this moment, if they are known.
    pub(crate) first: Option<Vec<f64>>,
    /// How large an error counts for each body.
    pub norm: Norm,
    /// How small errors grow. Only the shown course of events needs it.
    pub grown: Option<Grown>,
    /// Effects that are left out because they are small.
    pub left: Set,
    /// Effects that this world does not have. Nothing is worked out for them.
    pub gone: Set,
    /// Seconds that lie behind, for stars that fade.
    pub age: f64,
    /// Moments of the last call of `advance`, if they are to be kept.
    pub knots: Vec<Knot>,
    pub keep: bool,
    /// How far a curve through the knots is off, as a part of what is allowed.
    pub curve: f64,
    pub halt: Option<Halt>,
    /// How often the effects were worked out.
    pub work: u64,
    /// The most energy of motion, momentum and angular momentum that bodies had
    /// at any moment. Rounding goes with those.
    pub peak: [f64; 3],
    /// The most speed there was, as v²/c².
    pub fastest: f64,
    /// How often the effects may be worked out in one call of `advance`.
    pub most: u64,
    /// The last `advance` was given up, since it took too much work.
    pub over: bool,
    /// Seconds that it came, and how often it worked the effects out.
    pub came: f64,
    pub did: u64,
    /// Joints that broke in the last `advance`, and the newtons that did it.
    pub snapped: Vec<(usize, f64)>,
    /// What lies still may be carried along, see `rest.rs`.
    pub rides: bool,
    /// Seconds for which each has lain still, and how fast it crept at first.
    pub(crate) calm: Vec<[f64; 2]>,
    /// The two whose contact asked for the shortest steps.
    tight: Option<[usize; 2]>,
    pub bug: Option<Sabotage>,
}

/// Places of all bodies in a row, then the six of `Rates`, the hooks, and how those
/// lie for which it matters, and the clocks.
fn flat(
    all: &[Place],
    rest: [f64; 6],
    hooks: &[Turns],
    lies: &[Faces],
    bodies: &[Body],
    clocks: &[f64],
    out: &mut Vec<f64>,
) {
    out.clear();
    for p in all {
        out.extend([p.at, p.push, p.spin].iter().flat_map(|v| v.to_array()));
    }
    out.extend(rest);
    out.extend(hooks.iter().flatten().flat_map(|v| v.to_array()));
    let lies = lies.iter().zip(bodies).filter(|x| x.1.shape.lies());
    out.extend(lies.flat_map(|(f, _)| f.iter().flat_map(|v| v.to_array())));
    out.extend(clocks);
}

fn round(flat: &[f64]) -> impl Iterator<Item = Place> + '_ {
    let v = |c: &[f64]| V3::new(c[0], c[1], c[2]);
    flat.as_chunks::<9>().0.iter().map(move |c| Place { at: v(&c[..3]), push: v(&c[3..6]), spin: v(&c[6..]) })
}

impl Track {
    /// Bodies that start at these places with these velocities and spins.
    pub fn new(bodies: Vec<Body>, at: &[V3], velocity: &[V3], spin: &[V3], on: Set) -> Self {
        let lies = vec![UPRIGHT; bodies.len()];
        Self::held_by(vec![], bodies, at, velocity, spin, &lies, on)
    }

    /// The same with strings and lanes between them, and in any pose.
    pub fn held_by(
        joints: Vec<Joint>,
        bodies: Vec<Body>,
        at: &[V3],
        velocity: &[V3],
        spin: &[V3],
        lies: &[Faces],
        on: Set,
    ) -> Self {
        let n = bodies.len();
        assert!(n <= 64, "too many bodies");
        let place = |i: usize| Place { at: at[i], push: velocity[i] * bodies[i].mass, spin: spin[i] };
        let base: Vec<Place> = (0..n).map(place).collect();
        let mut new = Self {
            base,
            by: vec![Place::default(); n],
            hooks: vec![Turns::default(); joints.len()],
            joints,
            lay: lies.iter().map(square).collect(),
            leans: vec![[V3::ZERO; 2]; n],
            into: (0..n).collect(),
            heat: [0.0; 2],
            waves: 0.0,
            twist: V3::ZERO,
            clocks: vec![0.0; n],
            inside: 0.0,
            fuzz: 0.0,
            carried: 0.0,
            next: f64::INFINITY,
            first: None,
            norm: Norm::even(n),
            grown: None,
            left: Set::NONE,
            gone: Set::NONE,
            age: 0.0,
            knots: vec![],
            keep: false,
            curve: 0.0,
            halt: None,
            work: 0,
            peak: [0.0; 3],
            fastest: 0.0,
            most: u64::MAX,
            over: false,
            came: 0.0,
            did: 0,
            snapped: vec![],
            rides: false,
            calm: vec![[0.0; 2]; n],
            tight: None,
            bug: None,
            bodies,
        };
        new.push_for(velocity, on);
        new
    }

    /// The momenta that go with these velocities. With Newton that is mv. Beyond
    /// him what others do counts too, so it is found by closing in on it.
    fn push_for(&mut self, velocity: &[V3], on: Set) {
        let mut out = Rates::default();
        let mut most = 0.0f64;
        for _ in 0..40 {
            let base = Scene { bodies: &self.bodies, at: &self.base, lies: &self.lay, joints: &self.joints };
            rates(&base, on, self.bug, &mut out);
            let mut off = 0.0f64;
            most = 0.0;
            for i in (0..self.bodies.len()).filter(|&i| self.bodies[i].mass > 0.0) {
                let miss = velocity[i] - out.all[i].at;
                self.base[i].push += miss * self.bodies[i].mass;
                off = off.max(miss.length() / (velocity[i].length() + 1e-300));
                most = most.max(miss.length());
            }
            if off < 1e-15 {
                return;
            }
            if most > 1e3 * NATURE.c {
                break;
            }
        }
        if most > 1e-3 * NATURE.c {
            // So fast beside something so heavy that the first order has no answer. The
            // next step sees that and stops the scene.
            for (i, b) in self.bodies.iter().enumerate() {
                self.base[i].push = velocity[i] * b.mass;
            }
        }
    }

    /// The same places and velocities, for another set of effects.
    pub fn with(&self, from: Set, to: Set) -> Self {
        let mut new = self.clone();
        new.rest_base();
        if from != to {
            let velocity: Vec<V3> = self.velocities(from);
            new.push_for(&velocity, to);
        }
        new.next = f64::INFINITY;
        new
    }

    /// Begin to follow how errors grow.
    pub fn watch_errors(&mut self) {
        let mut new = Grown::new(&self.bodies, &self.norm);
        let long = self.now().len();
        new.asides.iter_mut().for_each(|a| a.resize(long, 0.0));
        for (i, added) in new.added.iter_mut().enumerate() {
            added.slip += 1e-16 * self.place(i).at.length() / self.norm.finest[i];
        }
        self.grown = Some(new);
    }

    pub fn rest_base(&mut self) {
        self.first = None;
        self.carried = 0.0;
        self.settle();
    }

    /// Take where everything is as the base.
    pub(crate) fn settle(&mut self) {
        (self.base, self.joints) = (self.places(), self.joints());
        self.lay = self.lies();
        self.leans.fill([V3::ZERO; 2]);
        self.by.fill(Place::default());
        self.hooks.fill(Turns::default());
    }

    /// How everything lies now.
    pub fn lies(&self) -> Vec<Faces> {
        self.lay.iter().zip(&self.leans).map(|(f, by)| [f[0] + by[0], f[1] + by[1]]).collect()
    }

    /// Do something with everything as it is now.
    fn seeing<T>(&self, look: impl FnOnce(&Scene) -> T) -> T {
        let (at, lies, joints) = (self.places(), self.lies(), self.joints());
        look(&Scene { bodies: &self.bodies, at: &at, lies: &lies, joints: &joints })
    }

    /// Strings, springs and lanes, with their hooks where they are now.
    pub fn joints(&self) -> Vec<Joint> {
        self.joints.iter().zip(&self.hooks).map(|(j, by)| j.moved(by)).collect()
    }

    pub fn here(&self, i: usize) -> bool {
        self.bodies[i].mass > 0.0
    }

    /// What keeps it so busy, by what swings fastest.
    pub fn busy(&self) -> Option<Busy> {
        let near = self.tight.filter(|&[a, b]| {
            let small = self.bodies[a].reach().min(self.bodies[b].reach());
            self.gap(a, b).is_some_and(|g| g < 10.0 * small)
        });
        let beat = |[a, b]: [usize; 2]| {
            let t = Touch::of(&self.bodies[a], &self.bodies[b]);
            if self.boxy(a, b) { t.flat_beat() } else { t.lasts(0.01) }
        };
        let touch = near.map(|p| (beat(p), Busy::Touch(p[0], p[1])));
        let stiff = self.joints.iter().filter(|j| !j.broken && j.hold.stiff() > 0.0);
        let held = stiff.map(|j| ((j.mass(&self.bodies) / j.hold.stiff()).sqrt(), Busy::Held(j.a, j.b)));
        let n = self.bodies.len();
        let pairs = (0..n).flat_map(|a| (a + 1..n).map(move |b| (a, b)));
        let round =
            pairs.filter(|&(a, b)| self.here(a) && self.here(b) && !self.pinned(a, b)).map(|(a, b)| {
                let (one, two) = (&self.bodies[a], &self.bodies[b]);
                let (p, q) = (self.place(a), self.place(b));
                let d = (p.at - q.at).length();
                let fast = (p.push / one.mass - q.push / two.mass).length() / d;
                let fall = (NATURE.g * (one.mass + two.mass) / (d * d * d)).sqrt();
                (1.0 / fast.max(fall), Busy::Round(a, b))
            });
        touch.into_iter().chain(held).chain(round).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    }

    /// The body this one has become part of.
    pub fn root(&self, mut i: usize) -> usize {
        while self.into[i] != i {
            i = self.into[i];
        }
        i
    }

    pub fn place(&self, i: usize) -> Place {
        let (a, b) = (self.base[i], self.by[i]);
        Place { at: a.at + b.at, push: a.push + b.push, spin: a.spin + b.spin }
    }

    pub fn places(&self) -> Vec<Place> {
        (0..self.bodies.len()).map(|i| self.place(i)).collect()
    }

    pub fn velocities(&self, on: Set) -> Vec<V3> {
        let mut out = Rates::default();
        self.seeing(|s| rates(s, on, self.bug, &mut out));
        out.all.iter().map(|p| p.at).collect()
    }

    pub fn turning(&self, i: usize) -> V3 {
        let lies = self.lay[i];
        let lies = [0, 1].map(|k| lies[k] + self.leans[i][k]);
        self.bodies[i].turning(self.place(i).spin, &lies)
    }

    pub fn momentum(&self) -> V3 {
        let mut sum = VecSum::default();
        self.base.iter().chain(&self.by).for_each(|p| sum.add(p.push));
        sum.get()
    }

    /// About the origin, spin included.
    pub fn spin(&self) -> V3 {
        let mut sum = VecSum::default();
        for (a, b) in self.base.iter().zip(&self.by) {
            for v in [a.spin, b.spin, a.at.cross(a.push), a.at.cross(b.push), b.at.cross(a.push + b.push)] {
                sum.add(v);
            }
        }
        sum.get()
    }

    /// Energy of the whole since the base was set.
    pub fn energy_since_base(&self, on: Set) -> f64 {
        self.carried
            + motion_since(&self.bodies, &self.base, &self.by, [&self.lay, &self.lies()], on)
            + self.fell(on)
    }

    /// Change of what is between bodies since the base was set.
    pub fn fell(&self, on: Set) -> f64 {
        let base = Scene { bodies: &self.bodies, at: &self.base, lies: &self.lay, joints: &self.joints };
        self.seeing(|s| between(s, on)) - between(&base, on)
    }

    /// Energies of motion and of what is between bodies, for scale.
    pub fn energies(&self, on: Set) -> [f64; 2] {
        let zero = vec![Place::default(); self.bodies.len()];
        self.seeing(|s| [motion_since(s.bodies, &zero, s.at, [s.lies, s.lies], on), between(s, on)])
    }

    pub fn touching(&self) -> bool {
        self.touches(&self.places(), &self.lies())
    }

    /// How heavy a car is on its road, and how hard the road pushes its wheels
    /// sideways, in newtons.
    pub fn grip(&self, car: usize, on: Set) -> Option<[f64; 2]> {
        let j = *self.joints.iter().find(|j| j.a == car && matches!(j.hold, Hold::Wheels { .. }))?;
        // What the wheels do is what is missing without friction.
        let mut out = [Rates::default(), Rates::default()];
        let all = [on, on.without(Effect::Friction)];
        for (out, on) in out.iter_mut().zip(all) {
            self.seeing(|s| rates(s, on, self.bug, out));
        }
        let side = (out[0].all[car].push - out[1].all[car].push).length();
        let pull = self.bodies[car].mass * self.bodies[j.b].surface_pull();
        Some([pull, side])
    }

    /// Metres between the surfaces of two.
    pub fn gap(&self, a: usize, b: usize) -> Option<f64> {
        (self.here(a) && self.here(b)).then(|| gap([a, b], &self.bodies, &self.places(), &self.lies()))
    }

    pub(crate) fn now(&self) -> Vec<f64> {
        let t = self.twist;
        let mut y = vec![];
        flat(
            &self.by,
            [self.heat[0], self.heat[1], self.waves, t.x, t.y, t.z],
            &self.hooks,
            &self.leans,
            &self.bodies,
            &self.clocks,
            &mut y,
        );
        y
    }

    fn set(&mut self, y: &[f64]) {
        let n = self.by.len();
        self.by = round(&y[..9 * n]).collect();
        let r = &y[9 * n..];
        let hooks = HELD * self.joints.len();
        self.hooks = r[6..6 + hooks].chunks(HELD).map(held).collect();
        lying(&self.bodies, &r[6 + hooks..], |i, by| self.leans[i] = by);
        self.clocks.copy_from_slice(&y[y.len() - n..]);
        (self.heat, self.waves, self.twist) = ([r[0], r[1]], r[2], V3::new(r[3], r[4], r[5]));
        // Places far out are rounded at every step. So where something lies still is known
        // best from its arm.
        for (j, by) in self.joints.iter().zip(&self.hooks).filter(|x| x.0.rests()) {
            let (from, to) = (self.base[j.a].at, self.base[j.b].at);
            self.by[j.a].at = self.by[j.b].at + by[0] + (to - from + j.hook);
        }
    }

    pub fn note_peak(&mut self) {
        let mut now = [0.0; 3];
        for (i, b) in self.bodies.iter().enumerate().filter(|x| x.1.mass > 0.0) {
            let p = self.place(i);
            now[0] += p.push.length_squared() / (2.0 * b.mass) + b.spinning(p.spin, &self.lay[i]);
            now[1] += p.push.length();
            let c2 = NATURE.c * NATURE.c;
            self.fastest = self.fastest.max(p.push.length_squared() / (b.mass * b.mass * c2));
            now[2] += p.at.length() * p.push.length() + p.spin.length();
        }
        for (peak, now) in self.peak.iter_mut().zip(now) {
            *peak = peak.max(now);
        }
    }

    fn slope(&mut self, y: &[f64], on: Set, space: &mut Space) {
        self.look(y, on, space);
        self.work += 1;
    }

    pub(crate) fn look(&self, y: &[f64], on: Set, space: &mut Space) {
        let n = self.base.len();
        space.at.clear();
        space.at.extend(round(&y[..9 * n]).zip(&self.base).map(|(d, b)| Place {
            at: b.at + d.at,
            push: b.push + d.push,
            spin: b.spin + d.spin,
        }));
        space.joints.clear();
        let rest = &y[9 * n + 6..];
        let (hooks, leans) = rest.split_at(HELD * self.joints.len());
        space.joints.extend(self.joints.iter().zip(hooks.chunks(HELD)).map(|(j, by)| j.moved(&held(by))));
        space.lies.clone_from(&self.lay);
        lying(&self.bodies, leans, |i, by| (0..2).for_each(|k| space.lies[i][k] += by[k]));
        let scene = Scene { bodies: &self.bodies, at: &space.at, lies: &space.lies, joints: &space.joints };
        rates(&scene, on, self.bug, &mut space.rates);
        let r = &space.rates;
        let rest = [r.heat[0], r.heat[1], r.waves, r.twist.x, r.twist.y, r.twist.z];
        space.clocks.clear();
        space.clocks.resize(n, 0.0);
        if !self.gone.has(Effect::Relativity) {
            let weighs = !self.gone.has(Effect::Gravity);
            clocks(&self.bodies, &space.at, &r.all, weighs, &mut space.clocks);
        }
        flat(&r.all, rest, &r.hooks, &r.lies, &self.bodies, &space.clocks, &mut space.slope);
    }

    /// The longest step that does not run through anything.
    fn limit(&mut self, on: Set) -> f64 {
        let n = self.bodies.len();
        let g = if on.has(crate::Effect::Gravity) { NATURE.g } else { 0.0 };
        let (places, lies) = (self.places(), self.lies());
        let mut limit = f64::INFINITY;
        let mut touch = vec![];
        let mut tight = None;
        for j in self.joints.iter().zip(&self.hooks).filter(|x| x.0.breaks()).map(|(j, by)| j.moved(by)) {
            // It may be about to break, and the moment of that has to be found.
            let turning = |i: usize| self.bodies[i].turning(places[i].spin, &lies[i]);
            let speed = |i: usize, arm: V3| places[i].push / self.bodies[i].mass + turning(i).cross(arm);
            let v = speed(j.a, j.arm) - speed(j.b, j.hook);
            // All but a hinge feel only what goes along them.
            let hinge = matches!(j.hold, Hold::Hinge { .. });
            let v = if hinge { v.length() } else { v.dot(j.along(&places).normalize_or_zero()).abs() };
            let swing = (j.mass(&self.bodies) * j.hold.stiff()).sqrt();
            let load = j.load(&places);
            if (load * load + swing * swing * v * v).sqrt() > 0.7 * j.most {
                let short = 0.1 * swing / j.hold.stiff();
                limit = limit.min(short.max(0.5 * j.loose(&places) / v));
            }
        }
        for a in 0..n {
            for b in a + 1..n {
                let (one, two) = (&self.bodies[a], &self.bodies[b]);
                if one.mass == 0.0 || two.mass == 0.0 {
                    continue;
                }
                if self.pinned(a, b) {
                    continue;
                }
                let before = limit;
                let (p, q) = (places[a], places[b]);
                let r = p.at - q.at;
                let d = r.length();
                let gap = gap([a, b], &self.bodies, &places, &lies);
                let v = -self.passing(a, b, &places);
                let mut closing = v.dot(r) / d;
                let pull = g * (one.mass + two.mass) / (d * d);
                if [one, two].iter().any(|b| matches!(b.shape, Shape::Bowl { .. })) {
                    // The side of a valley does not face away from the middle.
                    contacts([a, b], &self.bodies, &places, &lies, &[], &mut touch);
                    closing = touch.first().map_or(v.length(), |c| v.dot(c.way));
                }
                let edges = one.shape.half().is_some() || two.shape.half().is_some();
                if edges {
                    // A corner may come round, or it slides past.
                    let near = gap < 2.0 * one.reach().min(two.reach());
                    let round = |i: usize| self.bodies[i].turning(places[i].spin, &lies[i]).length();
                    let most = if near { v.length() } else { closing };
                    let small = if one.reach() < two.reach() { a } else { b };
                    closing = most + round(small) * self.bodies[small].reach();
                }
                if bounces(one, two, closing) && edges {
                    let beat = Touch::of(one, two).flat_beat();
                    limit = limit.min(if gap > 0.0 {
                        meets(gap, closing, pull).max(beat)
                    } else {
                        PRESSED * beat
                    });
                } else if bounces(one, two, closing) {
                    let touch = Touch::of(one, two);
                    let short = 0.1 * touch.lasts(closing.abs());
                    if gap <= 0.0 {
                        limit = limit.min(short).min(touch.beat(-gap));
                    } else {
                        limit = limit.min(meets(gap, closing, pull).max(short));
                    }
                } else if gap > 0.0 {
                    // What they do to others hangs on the moment they become one, so
                    // that is found closely.
                    let short = 1e-6 * (one.radius + two.radius) / v.length().max(1e-300);
                    limit = limit.min(meets(gap, closing, pull).max(short));
                }
                if limit < before {
                    tight = Some([a, b]);
                }
            }
        }
        self.tight = tight;
        limit
    }

    /// Whether these would press into none of the others if they were there.
    pub fn fits(&self, moved: &[(usize, V3, Faces)]) -> bool {
        let (mut at, mut lies) = (self.places(), self.lies());
        for &(i, to, way) in moved {
            (at[i].at, lies[i]) = (to, way);
        }
        let is_moved = |i: usize| moved.iter().any(|m| m.0 == i);
        let free = |a: usize, b: usize| !self.pinned(a, b);
        let rest =
            || (0..self.bodies.len()).filter(|&k| !is_moved(k) && self.here(k) && self.bodies[k].solid());
        moved
            .iter()
            .all(|m| rest().all(|k| !free(m.0, k) || apart([m.0, k], &self.bodies, &at, &lies) >= 0.0))
    }

    /// Whether one holds the other so near that they may be in each other.
    pub fn pinned(&self, a: usize, b: usize) -> bool {
        self.joints.iter().any(|j| pinned(j, [a, b], &self.bodies)) || rest_together(&self.joints, [a, b])
    }

    /// Whether two solids press on each other.
    fn touches(&self, at: &[Place], lies: &[Faces]) -> bool {
        let n = self.bodies.len();
        let solid = |i: usize| self.here(i) && self.bodies[i].solid();
        let free = |a: usize, b: usize| !self.pinned(a, b);
        let press = |a: usize, b: usize| free(a, b) && apart([a, b], &self.bodies, at, lies) < 0.0;
        (0..n).any(|a| solid(a) && (a + 1..n).any(|b| solid(b) && press(a, b)))
    }

    /// A short part of the quickest swing there is.
    fn beat(&self) -> f64 {
        let n = self.bodies.len();
        let mut most = 0.0f64;
        for a in (0..n).filter(|&a| self.here(a)) {
            for b in (a + 1..n).filter(|&b| self.here(b)) {
                let (p, q) = (self.place(a).at, self.place(b).at);
                let d = (p - q).length();
                let (one, two) = (&self.bodies[a], &self.bodies[b]);
                let charge = COULOMB * (one.charge * two.charge).abs() / (one.mass * two.mass);
                most = most.max((NATURE.g + charge) * (one.mass + two.mass) / (d * d * d));
            }
        }
        0.1 / most.sqrt()
    }

    /// Go on by `time`, with the effects in `on`. `fine` is the error that a step
    /// may make, as a part of what is allowed to each body.
    pub fn advance(&mut self, time: f64, on: Set, fine: f64) -> Vec<Merge> {
        let mut merges = vec![];
        let mut left = time;
        let began = self.work;
        let most = self.work.saturating_add(self.most);
        self.over = false;
        self.snapped.clear();
        let mut space = Space::default();
        let watched = self.grown.is_some();
        // It may have been pulled too hard by hand.
        self.snap(on, &mut space);
        self.count_down(on);
        self.curve = 0.0;
        self.knots.clear();
        while left > 0.0 {
            (self.came, self.did) = (time - left, self.work - began);
            if self.work > most {
                self.over = true;
                return merges;
            }
            if self.settle_down(on, &mut space) && self.keep && !self.knots.is_empty() {
                let y = self.now();
                self.slope(&y, on, &mut space);
                self.first = Some(space.slope.clone());
                let knot = self.knot(time - left, &space.slope);
                self.knots.push(knot);
            }
            let mut y = self.now();
            let first = self.first.take().unwrap_or_else(|| {
                self.slope(&y, on, &mut space);
                space.slope.clone()
            });
            if self.knots.is_empty() && self.keep {
                self.knots.push(self.knot(0.0, &first));
            }
            let mut h = self.next.min(self.limit(on)).min(left);
            // No sliver at the end.
            if left - h < 0.1 * h {
                h = left;
            } else if h > 0.5 * left && h < left {
                h = 0.5 * left;
            }
            if h.is_nan() || h <= 1e-14 * time {
                h = (1e-14 * time).min(left);
            }
            let start = y.clone();
            loop {
                let (error, slip) = self.leap(&mut y, on, h, fine, &first, &mut space);
                let grow = 0.9 * pow(error.max(1e-12), -1.0 / 9.0);
                if error <= 1.0 || h <= 2e-14 * time {
                    if let Some(part) = self.too_far(&start, &y).filter(|_| h > 1e-12 * time) {
                        // Something would break on the way. Go only as far as that.
                        y.copy_from_slice(&start);
                        h *= part;
                        continue;
                    }
                    let joints = &self.joints;
                    let rests = |i: usize| joints.iter().any(|j| j.rests() && j.a == i);
                    if let Some(g) = &mut self.grown {
                        for (i, slip) in slip.into_iter().enumerate() {
                            if rests(i) { g.slide(i, slip) } else { g.added[i].slip += slip }
                        }
                    }
                    // A step cut short by the end of `time` says nothing against longer ones.
                    self.next = (h * grow.clamp(0.3, 3.0)).max(if h < self.next && grow > 1.0 {
                        self.next
                    } else {
                        0.0
                    });
                    break;
                }
                y.copy_from_slice(&start);
                h *= if grow.is_finite() { grow.clamp(0.1, 0.8) } else { 0.1 };
                self.next = h;
            }
            let before = if watched { self.places() } else { vec![] };
            let lay = if watched { self.lies() } else { vec![] };
            self.set(&y);
            self.note_peak();
            self.slope(&y, on, &mut space);
            let moved = self.unsettled(&space.rates.holds);
            if !moved.is_empty() {
                // Something else holds it now. Take the step again, and follow its contact.
                self.set(&start);
                (self.first, self.next) = (None, f64::INFINITY);
                self.let_go(on, |j| moved.contains(&j.a));
                continue;
            }
            left -= h;
            self.age += h;
            let end = space.slope.clone();
            self.note_calm(&end, on, h);
            if watched {
                self.watch((&before, &lay), &start, &first, &y, &end, on, h, &mut space);
            }
            if self.keep {
                let knot = self.knot(time - left, &end);
                self.knots.push(knot);
            }
            self.first = Some(end);
            self.did = self.work - began;
            let met = merges.len();
            while let Some(m) = self.meet(on) {
                merges.push(m);
            }
            if merges.len() > met && self.keep {
                let y = self.now();
                self.slope(&y, on, &mut space);
                let knot = Knot { bodies: Some(self.bodies.clone()), ..self.knot(time - left, &space.slope) };
                self.knots.push(knot);
                self.first = Some(space.slope.clone());
            }
            self.snap(on, &mut space);
            if self.halt.is_none() && on.has(Effect::Relativity) && on.has(Effect::Gravity) {
                self.halt = self.beyond();
            }
            if self.halt.is_some() {
                return merges;
            }
        }
        merges
    }

    /// The load of each joint that can break, over the most that it bears.
    fn strains(&self, y: &[f64]) -> Vec<f64> {
        if !self.joints.iter().any(Joint::breaks) {
            return vec![];
        }
        let n = self.base.len();
        let add = |(d, b): (Place, &Place)| Place { at: b.at + d.at, ..*b };
        let at: Vec<Place> = round(&y[..9 * n]).zip(&self.base).map(add).collect();
        let hooks = y[9 * n + 6..].chunks(HELD);
        let one = |(j, by): (&Joint, &[f64])| {
            if j.breaks() { j.moved(&held(by)).load(&at) / j.most } else { 0.0 }
        };
        self.joints.iter().zip(hooks).map(one).collect()
    }

    /// The part of a step after which the first joint breaks, if it goes beyond that.
    fn too_far(&self, start: &[f64], y: &[f64]) -> Option<f64> {
        let was = self.strains(start);
        let now = self.strains(y);
        let parts = was.into_iter().zip(now).filter(|&(a, b)| a < 1.0 && b > 1.0 + 2.0 * JUST);
        let part = parts.map(|(a, b)| (1.0 + JUST - a) / (b - a)).fold(f64::INFINITY, f64::min);
        part.is_finite().then(|| part.clamp(0.02, 0.98))
    }

    /// What is pulled too hard breaks. What it held as a spring turns into heat.
    fn snap(&mut self, on: Set, space: &mut Space) {
        let y = self.now();
        let strains = self.strains(&y);
        let broken: Vec<usize> = (0..strains.len()).filter(|&j| strains[j] >= 1.0).collect();
        if broken.is_empty() {
            return;
        }
        let before = self.first.take().unwrap_or_else(|| {
            self.look(&y, on, space);
            space.slope.clone()
        });
        let (places, joints) = (self.places(), self.joints());
        self.carried = self.energy_since_base(on);
        self.settle();
        for &j in &broken {
            let energy = joints[j].energy(&places);
            self.heat[0] += energy;
            self.carried -= energy;
        }
        // An error that pulls harder breaks it sooner, by its strain over how fast that
        // grows. From then on it goes the other way.
        let moved = self.now();
        let j = broken[0];
        let strain = |lab: &Self, by: &[f64], scale: f64| {
            let y: Vec<f64> = moved.iter().zip(by).map(|(y, b)| y + b * scale).collect();
            (lab.strains(&y)[j] - strains[j]) / scale
        };
        let beat = (joints[j].mass(&self.bodies) / joints[j].hold.stiff()).sqrt();
        let grows = strain(self, &before, 1e-4 * beat);
        let asides = self.grown.as_ref().map(|g| g.asides.clone());
        let sooner =
            asides.map(|all| all.map(|aside| strain(self, &aside, self.small(&aside)) / grows.max(1e-300)));
        broken.iter().for_each(|&j| self.joints[j].broken = true);
        self.look(&moved, on, space);
        if let (Some(g), Some(sooner)) = (&mut self.grown, sooner) {
            for (aside, sooner) in g.asides.iter_mut().zip(sooner) {
                let change = space.slope.iter().zip(&before);
                aside.iter_mut().zip(change).for_each(|(a, (new, old))| *a += (new - old) * sooner);
            }
        }
        self.first = Some(space.slope.clone());
        let loads = broken.iter().map(|&j| (j, joints[j].load(&places)));
        self.snapped.extend(loads);
    }

    /// Where the correction to a speed, 3GMγ/rc² of it, is all of it, the rules turn
    /// it round, and it would gain energy out of nothing.
    fn beyond(&self) -> Option<Halt> {
        let c = NATURE.c;
        let n = self.bodies.len();
        for a in (0..n).filter(|&a| self.here(a)) {
            let (one, p) = (&self.bodies[a], self.place(a));
            let fast = p.push.length() / (one.mass * c);
            let fast = (1.0 + fast * fast).sqrt();
            for b in (0..n).filter(|&b| b != a && self.here(b)) {
                let d = (p.at - self.place(b).at).length();
                if 3.0 * NATURE.g * self.bodies[b].mass * fast > d * c * c {
                    return Some(Halt::Beyond(a, b));
                }
            }
        }
        None
    }

    fn knot(&self, time: f64, slope: &[f64]) -> Knot {
        let all = (0..self.bodies.len()).map(|i| [self.place(i).at, speed(slope, i)]).collect();
        let rest = |(j, by): (&Joint, &Turns)| Ride {
            on: [j.a, j.b],
            arm: j.hook + by[0],
            turning: self.turning(j.b),
        };
        let rests = self.joints.iter().zip(&self.hooks).filter(|x| x.0.rests()).map(rest).collect();
        Knot { time, all, bodies: None, rests }
    }

    /// Follow how errors grow, and what is left out adds to them.
    #[allow(clippy::too_many_arguments)]
    fn watch(
        &mut self,
        (before, lay): (&[Place], &[Faces]),
        start: &[f64],
        first: &[f64],
        y: &[f64],
        end: &[f64],
        on: Set,
        h: f64,
        space: &mut Space,
    ) {
        let after = self.places();
        let mut grown = self.grown.take().unwrap();
        let ends = |at: &[Place], slope: &[f64]| -> Vec<[V3; 2]> {
            at.iter().enumerate().map(|(i, p)| [p.at, speed(slope, i)]).collect()
        };
        let (from, to) = (ends(before, first), ends(&after, end));
        grown.time += h;
        if !grown.hopeless() {
            let boxes = self.bodies.iter().any(|b| b.shape.half().is_some());
            if boxes || !self.joints.is_empty() || self.touches(before, lay) || self.touching() {
                // What acts changes at once where surfaces meet, so the errors go
                // the very same way as the things.
                // Of ever smaller bounces each would stretch the tiniest error more than the
                // last, yet two balls that lie still are not far apart. So there an error of its
                // real size is followed, and that stays as small as the bounces are.
                let real = grown.take_real(&self.bodies, &self.norm);
                for aside in &mut grown.asides {
                    let scale = self.small(aside).max(real);
                    let mut near: Vec<f64> = start.to_vec();
                    near.iter_mut().zip(&*aside).for_each(|(y, o)| *y += o * scale);
                    self.look(&near, on, space);
                    let first = space.slope.clone();
                    self.leap(&mut near, on, h, 1.0, &first, space);
                    aside.iter_mut().enumerate().for_each(|(i, a)| *a = (near[i] - y[i]) / scale);
                }
                self.tie_errors(&mut grown.asides);
                grown.note(&self.bodies, &self.norm, self.touching());
            } else {
                // As many parts as a tenth of the quickest swing needs.
                let parts = (h / (2.0 * self.beat())).ceil().clamp(1.0, 64.0) as usize;
                for k in 0..parts {
                    self.carry(&mut grown.asides, [start, first, y, end], on, h, [k, parts], space);
                    grown.note(&self.bodies, &self.norm, false);
                }
            }
        }
        let now = pulls(&self.bodies, &after, self.gone, 2.0 * self.age);
        let was = if grown.pulls.len() == now.len() { std::mem::take(&mut grown.pulls) } else { now.clone() };
        let rests: Vec<bool> = (0..self.bodies.len()).map(|i| self.rests_on(i).is_some()).collect();
        // The ground holds what lies still against any small pull.
        for (i, sum) in grown.added.iter_mut().enumerate().filter(|x| !rests[x.0]) {
            let (a, b, part) = (&was[i], &now[i], self.norm.time(i) * h / self.norm.finest[i]);
            // What pulls the same way each time round shifts the round. That is as
            // much as a push of a/ω once would do, with room for ovals.
            let turning = a.turning().min(b.turning());
            let most = if turning > 0.0 { 3.0 / (turning * h) } else { f64::INFINITY };
            for e in self.left.each() {
                let k = e as usize;
                let more = a.effects[k].max(b.effects[k]) * part;
                sum.left[k] += more;
                let most = if e == Effect::Waves { f64::INFINITY } else { most };
                sum.left_most[k] = sum.left_most[k].max(if more > 0.0 { more * most } else { 0.0 });
            }
            for k in 0..5 {
                let more = a.others[k].max(b.others[k]) * part;
                sum.others[k] += more;
                sum.others_most[k] = sum.others_most[k].max(if more > 0.0 { more * most } else { 0.0 });
            }
        }
        grown.pulls = now;
        // A curve of the third order through both ends misses what the pull
        // changes by on the way.
        for (i, b) in self.bodies.iter().enumerate().filter(|x| x.1.mass > 0.0 && !rests[x.0]) {
            let pull = V3::new(first[9 * i + 3], first[9 * i + 4], first[9 * i + 5]) / b.mass;
            let bend = (to[i][0] - from[i][0]) * (6.0 / (h * h)) - (from[i][1] * 4.0 + to[i][1] * 2.0) / h;
            self.curve = self.curve.max((bend - pull).length() * h * h / 32.0 / self.norm.metres[i]);
        }
        self.grown = Some(grown);
    }

    /// What to take an error times, so that it is small enough that twice the error
    /// does twice as much.
    fn small(&self, aside: &[f64]) -> f64 {
        let one = |i: usize| {
            // As seen from what it belongs to, which may be off by far more.
            let read = |i: usize, k: usize| V3::from_slice(&aside[9 * i + k..9 * i + k + 3]);
            let above = self.norm.above[i].filter(|_| self.rides);
            let off = |k: usize| (read(i, k) - above.map_or(V3::ZERO, |a| read(a, k))).length();
            let mass = self.bodies[i].mass;
            let speed = |i: usize| read(i, 3) / self.bodies[i].mass;
            let fast = (speed(i) - above.map_or(V3::ZERO, speed)).length();
            let size = off(0).max(fast * self.norm.time(i)) / self.norm.metres[i];
            // What lies still takes its error from its host, and that has no bend in it.
            if mass > 0.0 && self.rests_on(i).is_none() { size } else { 0.0 }
        };
        1e-5 / (0..self.bodies.len()).map(one).fold(1e-300, f64::max)
    }

    /// Carry small errors through a part of a step, by the rule of Runge and Kutta.
    /// What acts on an error is the difference it makes.
    fn carry(
        &self,
        asides: &mut [Vec<f64>; 2],
        [a, va, b, vb]: [&[f64]; 4],
        on: Set,
        h: f64,
        [part, parts]: [usize; 2],
        space: &mut Space,
    ) {
        let n = a.len();
        let short = h / parts as f64;
        // Where everything is meanwhile, and what acts there.
        let known = |space: &mut Space, k: f64| {
            let t = (part as f64 + k) / parts as f64;
            let (s, u) = (t * t * (3.0 - 2.0 * t), 1.0 - t);
            let at = |i: usize| a[i] + (b[i] - a[i]) * s + (va[i] * u - vb[i] * t) * (h * t * u);
            let y: Vec<f64> = (0..a.len()).map(at).collect();
            self.look(&y, on, space);
            (y, space.slope.clone())
        };
        let ways = [0.0, 0.5, 1.0].map(|k| known(space, k));
        for aside in asides {
            let scale = self.small(aside);
            let mut acts = |way: &(Vec<f64>, Vec<f64>), off: &[f64]| -> Vec<f64> {
                let mut y = way.0.clone();
                y.iter_mut().zip(off).for_each(|(y, o)| *y += o * scale);
                self.look(&y, on, space);
                (0..n).map(|i| (space.slope[i] - way.1[i]) / scale).collect()
            };
            let with = |k: &[f64], by: f64| -> Vec<f64> { (0..n).map(|i| aside[i] + k[i] * by).collect() };
            let one = acts(&ways[0], aside);
            let two = acts(&ways[1], &with(&one, 0.5 * short));
            let three = acts(&ways[1], &with(&two, 0.5 * short));
            let four = acts(&ways[2], &with(&three, short));
            for i in 0..n {
                aside[i] += (one[i] + 2.0 * (two[i] + three[i]) + four[i]) * (short / 6.0);
            }
        }
    }

    /// Newtons by which rounding of places shakes each that is pressed against another.
    fn shakes(&self, h: f64) -> Vec<f64> {
        let n = self.bodies.len();
        let mut out = vec![0.0f64; n];
        if !self.touching() {
            return out;
        }
        let (at, lies) = (self.places(), self.lies());
        for a in 0..n {
            for b in (a + 1..n).filter(|&b| self.here(a) && self.here(b) && !self.pinned(a, b)) {
                if !self.bodies[a].solid() || !self.bodies[b].solid() {
                    continue;
                }
                let deep = -apart([a, b], &self.bodies, &at, &lies);
                if deep > 0.0 {
                    let firm = Touch::of(&self.bodies[a], &self.bodies[b]).firm(deep, self.boxy(a, b));
                    // What does not move is rounded the same way each time. Going to the limit
                    // of ever shorter steps makes that some ten times more, which is all that
                    // is left to see once steps are far shorter than the contact swings.
                    let mass = self.bodies[a].mass.min(self.bodies[b].mass);
                    let digits = if h < 1e-3 * (mass / firm).sqrt() { 4e-15 } else { 2e-16 };
                    let off = |i: usize| (digits * at[i].at.length()).min(self.by[i].at.length());
                    let f = firm * off(a).max(off(b));
                    (out[a], out[b]) = (out[a].max(f), out[b].max(f));
                }
            }
        }
        out
    }

    /// One extrapolated step. Returns its error over the one that is allowed, and
    /// as a part of what bodies may be off.
    fn leap(
        &mut self,
        y: &mut Vec<f64>,
        on: Set,
        h: f64,
        fine: f64,
        first: &[f64],
        space: &mut Space,
    ) -> (f64, Vec<f64>) {
        // Columns of the row before: how good each order was with fewer parts.
        let mut table: Vec<Vec<f64>> = vec![];
        for (row, &parts) in PARTS.iter().enumerate() {
            let s = h / parts as f64;
            let mut old = y.clone();
            let mut mid: Vec<f64> = y.iter().zip(first).map(|(y, f)| y + s * f).collect();
            for _ in 1..parts {
                self.slope(&mid, on, space);
                for ((o, m), f) in old.iter_mut().zip(&mut mid).zip(&space.slope) {
                    let new = *o + 2.0 * s * f;
                    *o = *m;
                    *m = new;
                }
            }
            self.slope(&mid, on, space);
            let ends = old.iter().zip(&mid).zip(&space.slope).map(|((o, m), f)| 0.5 * (o + m + s * f));
            let mut now = vec![ends.collect::<Vec<f64>>()];
            // Aitken and Neville, in the square of the step.
            for (col, before) in table.iter().enumerate() {
                let ratio = parts as f64 / PARTS[row - col - 1] as f64;
                let w = 1.0 / (ratio * ratio - 1.0);
                let better = now[col].iter().zip(before).map(|(n, o)| n + (n - o) * w).collect();
                now.push(better);
            }
            table = now;
        }
        let (new, change) = (table.pop().unwrap(), table.pop().unwrap());
        let mut worst = 0.0f64;
        let mut slip = vec![0.0; self.bodies.len()];
        let stiff = self.touching() || self.joints.iter().any(|j| !j.rests());
        let shakes = self.shakes(h);
        let rests: Vec<bool> = (0..self.bodies.len()).map(|i| self.rests_on(i).is_some()).collect();
        for (i, b) in self.bodies.iter().enumerate().filter(|x| x.1.mass > 0.0) {
            let size =
                |c: usize, v: &[f64]| (0..3).map(|k| v[9 * i + c + k] * v[9 * i + c + k]).sum::<f64>().sqrt();
            let off = |c: usize| {
                let d = |k: usize| new[9 * i + c + k] - change[9 * i + c + k];
                (d(0) * d(0) + d(1) * d(1) + d(2) * d(2)).sqrt()
            };
            let base = &self.base[i];
            let time = self.norm.time(i);
            let fine = fine * self.norm.finest[i];
            let place = fine.max(2e-16 * base.at.length()).max(1e-15 * size(0, &new));
            let push = b.mass * fine / time;
            let push = push.max(1e-15 * base.push.length()).max(1e-15 * size(3, &new)).max(shakes[i] * h);
            let spin = b.moment() / b.radius * fine / time;
            let spin = spin.max(1e-14 * base.spin.length()).max(1e-14 * size(6, &new));
            let spin = spin.max(shakes[i] * h * b.reach());
            if !rests[i] {
                worst = worst.max(off(0) / place).max(off(3) / push).max(off(6) / spin);
            }
            // With what rounding does.
            // Changes are kept apart from places. So the rounding of a far place does
            // not add up, except where a stiff contact or string feels it, and then no
            // more than it moves: what lies still is rounded the same way each time.
            let moves = (0..3).map(|k| new[9 * i + k] - y[9 * i + k]);
            let moves = moves.map(|d| d * d).sum::<f64>().sqrt();
            let far = if stiff { (1e-16 * base.at.length()).min(moves) } else { 0.0 };
            let moved = off(0) + 1e-16 * size(0, &new) + far;
            let pushed = off(3) + 1e-16 * base.push.length();
            slip[i] = (moved + pushed / b.mass * time) / self.norm.finest[i];
            if !(off(0) + off(3) + off(6)).is_finite() {
                worst = f64::INFINITY;
            }
        }
        // A hook or a corner may be off as far as its body.
        let mut turned = 9 * self.bodies.len() + 6;
        // What lies still is off by what its arm is off, and its push need not be exact.
        for (k, j) in self.joints.iter().enumerate().filter(|x| x.1.rests()) {
            let at = turned + HELD * k;
            let off = |from: usize| {
                let d = |k: usize| new[from + k] - change[from + k];
                (d(0) * d(0) + d(1) * d(1) + d(2) * d(2)).sqrt()
            };
            let (long, metres) = (j.hook.length(), self.norm.finest[j.a]);
            worst = worst.max(off(at) / (fine * metres).max(1e-15 * long)).max(off(at + 6) / 1e-9);
            slip[j.a] = (off(at) + 1e-16 * long) / metres;
        }
        let hooks = self.joints.iter().flat_map(|j| {
            let far = if j.rests() { 0.0 } else { 1.0 };
            [(j.b, far, 1), (j.a, far, 1), (j.b, far, 1), (j.a, far, 1)]
        });
        let lies = self.bodies.iter().enumerate().filter(|x| x.1.shape.lies());
        for (i, far, count) in hooks.chain(lies.map(|(i, b)| (i, b.reach(), 2))) {
            for k in turned..turned + 3 * count {
                let least = (fine * self.norm.finest[i]).max(1e-15 * far);
                worst = worst.max((new[k] - change[k]).abs() * far / least);
            }
            turned += 3 * count;
        }
        *y = new;
        (worst, slip)
    }

    /// The first two that touch and do not bounce become one.
    fn meet(&mut self, on: Set) -> Option<Merge> {
        let n = self.bodies.len();
        for a in 0..n {
            for b in a + 1..n {
                let Some(gap) = self.gap(a, b).filter(|&g| g <= 0.0) else { continue };
                let (one, two) = (&self.bodies[a], &self.bodies[b]);
                // What a crash has buried in something far larger is a part of it from now on.
                let (small, large) = (one.reach().min(two.reach()), one.reach().max(two.reach()));
                let buried = gap < -2.0 * small && large > 20.0 * small && !self.pinned(a, b);
                let (p, q) = (self.place(a), self.place(b));
                let v = p.push / one.mass - q.push / two.mass;
                let speed = self.passing(a, b, &self.places()).length();
                let into = -v.dot((p.at - q.at).normalize());
                if !buried && bounces(one, two, if self.boxy(a, b) { speed } else { into }) {
                    continue;
                }
                if let Some(halt) = self.unknown(a, b, speed) {
                    self.halt = Some(halt);
                    return None;
                }
                if self.joints.iter().any(Joint::rests) {
                    // What lies still feels that its ground changes. It may come to rest again.
                    self.let_go(on, |_| true);
                    return self.meet(on);
                }
                let old = self.energies(on).iter().sum::<f64>();
                self.carried = self.energy_since_base(on);
                let (one, two) = (self.bodies[a], self.bodies[b]);
                let (one, two) = (&one, &two);
                let (brought, held) = (self.brought(a, b, v), self.held(on));
                let (kept, gone) = if one.mass >= two.mass { (a, b) } else { (b, a) };
                let new = melt(one, two);
                let (ma, mb) = (one.mass, two.mass);
                let mass = ma + mb;
                let at = (p.at * ma + q.at * mb) / mass;
                // The turning of the two about each other becomes spin.
                let round = (p.at - at).cross(p.push) + (q.at - at).cross(q.push);
                let place = Place { at, push: p.push + q.push, spin: p.spin + q.spin + round };
                (self.base[kept], self.by[kept]) = (place, Place::default());
                (self.base[gone], self.by[gone]) = (Place { at, ..Place::default() }, Place::default());
                (self.bodies[kept], self.bodies[gone].mass) = (new, 0.0);
                self.bodies[gone].charge = 0.0;
                self.into[gone] = kept;
                // What was held by the one that is gone is let go.
                self.joints = self.joints();
                self.joints.retain(|j| j.a != gone && j.b != gone);
                self.hooks = vec![Turns::default(); self.joints.len()];
                // What they brought turns into heat, but for the spin of the new
                // one. What is between them, and what the others feel of two as of
                // one, turns into what holds it together.
                let turned = new.spinning(place.spin, &self.lies()[kept]);
                let inside = brought - turned + held - self.held(on);
                self.inside += inside;
                if on.has(Effect::Relativity) {
                    // That has mass as well, E/c². It is of the first order beyond
                    // Newton, and the rest of that order is not counted here.
                    let c2 = NATURE.c * NATURE.c;
                    self.bodies[kept].mass += inside / c2;
                    let deep = NATURE.g * mass / ((p.at - q.at).length() * c2);
                    self.fuzz += 10.0 * (brought + turned + held.abs()) * (self.fastest + deep);
                }
                // The rest of the books goes on from here.
                self.settle();
                self.carried += self.energies(on).iter().sum::<f64>() - old;
                self.first = None;
                if let Some(g) = &mut self.grown {
                    let mass = if kept == a { [ma, mb] } else { [mb, ma] };
                    g.join(kept, gone, mass, &self.norm);
                    let long = self.now().len();
                    let g = self.grown.as_mut().expect("it is here");
                    g.asides.iter_mut().for_each(|a| {
                        a.truncate(9 * self.bodies.len());
                        a.resize(long, 0.0);
                    });
                }
                for above in &mut self.norm.above {
                    *above = above.map(|a| if a == gone { kept } else { a });
                }
                self.norm.above[kept] = self.norm.above[kept].filter(|&a| a != kept);
                if new.kind == Kind::Dead && new.mass > HEAVIEST_DEAD {
                    self.halt = Some(Halt::Heavy(kept));
                }
                return Some(Merge { kept, gone, speed });
            }
        }
        None
    }
}

impl Track {
    /// Energy of motion about each other and of spin that two bring along when
    /// they meet.
    fn brought(&self, a: usize, b: usize, v: V3) -> f64 {
        let (one, two) = (&self.bodies[a], &self.bodies[b]);
        let small = one.mass * two.mass / (one.mass + two.mass);
        let lies = self.lies();
        let turn = |i: usize| self.bodies[i].spinning(self.place(i).spin, &lies[i]);
        0.5 * small * v.length_squared() + turn(a) + turn(b)
    }

    /// Energy between all, by the rules that do not hang on speed.
    fn held(&self, on: Set) -> f64 {
        let on = on.without(Effect::Relativity).without(Effect::Dragging);
        self.seeing(|s| between(s, on))
    }

    /// How fast `a` goes past `b`. The ground of a planet goes round with it, and what lies
    /// there does too.
    fn passing(&self, a: usize, b: usize, at: &[Place]) -> V3 {
        let v = at[a].push / self.bodies[a].mass - at[b].push / self.bodies[b].mass;
        let (big, small) = if self.bodies[a].mass >= self.bodies[b].mass { (a, b) } else { (b, a) };
        if !self.boxy(a, b) || self.bodies[big].reach() < 20.0 * self.bodies[small].reach() {
            return v;
        }
        v - self.bodies[big].turning(at[big].spin, &self.lay[big]).cross(at[a].at - at[b].at)
    }

    fn boxy(&self, a: usize, b: usize) -> bool {
        [a, b].iter().any(|&i| self.bodies[i].shape.half().is_some())
    }

    /// Whether nobody can say here what comes of two that meet. What may fly off
    /// is known only roughly, so that is taken as an error. If it is too large
    /// for the others, the scene has to stop.
    fn unknown(&mut self, a: usize, b: usize, speed: f64) -> Option<Halt> {
        let (halt, big, small, error) = self.may_miss(a, b, speed)?;
        let grown = self.grown.as_mut()?;
        if grown.error_but(Some(small), error) > 0.5 {
            return Some(halt);
        }
        grown.added[big].slip += error;
        None
    }

    /// What will stop the scene soon: two that come close and will meet like that.
    pub fn soon(&self) -> Option<Halt> {
        self.stops(|far, reach, closing| far < 3.0 * reach && closing)
    }

    /// Two that were put so close that it stops before it begins.
    pub fn at_once(&self) -> Option<Halt> {
        self.stops(|far, _, _| far <= 0.0)
    }

    /// By how far apart their edges are, how far they reach, and whether they
    /// come closer.
    fn stops(&self, near: impl Fn(f64, f64, bool) -> bool) -> Option<Halt> {
        let n = self.bodies.len();
        let pairs = (0..n).flat_map(|a| (a + 1..n).map(move |b| (a, b)));
        pairs.into_iter().find_map(|(a, b)| {
            let reach = reach(&self.bodies[a], &self.bodies[b]);
            let v = self.place(a).push / self.bodies[a].mass - self.place(b).push / self.bodies[b].mass;
            let closing = v.dot(self.place(a).at - self.place(b).at) < 0.0;
            if !self.gap(a, b).is_some_and(|gap| near(gap, reach, closing)) {
                return None;
            }
            let (halt, _, small, error) = self.may_miss(a, b, v.length())?;
            (self.grown.as_ref()?.error_but(Some(small), error) > 0.5).then_some(halt)
        })
    }

    /// The reason, the heavier and the lighter one, and the error.
    fn may_miss(&self, a: usize, b: usize, speed: f64) -> Option<(Halt, usize, usize, f64)> {
        let (big, small) = if self.bodies[a].mass >= self.bodies[b].mass { (a, b) } else { (b, a) };
        let (one, two) = (self.bodies[big], self.bodies[small]);
        if !one.compact() && !two.compact() {
            return None;
        }
        let part = two.mass / one.mass;
        // Mass that may go, and the push that may give to what is left.
        let (halt, lost, kick) = if one.compact() && two.compact() {
            // Up to a tenth of all of it goes in waves for two alike, and holes
            // were found to be kicked by up to 5000 km/s.
            (Halt::Merger(big, small), 0.25 * two.mass, 2e7 * part * part)
        } else if two.compact() {
            (Halt::Torn(big, small), 0.5 * one.mass, speed)
        } else {
            // Half of what is torn flies off, with the speed that the difference
            // of the pull across it gives.
            let d = (self.place(a).at - self.place(b).at).length();
            let fling = (2.0 * NATURE.g * one.mass * two.radius).sqrt() / d;
            (Halt::Torn(small, big), 0.5 * two.mass, 0.5 * part * fling)
        };
        let ahead = 60.0 * self.norm.time;
        let mut error = kick * self.norm.time / self.norm.metres[big];
        for c in (0..self.bodies.len()).filter(|&c| c != a && c != b && self.here(c)) {
            let r = (self.place(c).at - self.place(big).at).length();
            let turning = (NATURE.g * one.mass / (r * r * r)).sqrt();
            error = error.max(shift(NATURE.g * lost / (r * r), turning, ahead) / self.norm.metres[c]);
        }
        Some((halt, big, small, error))
    }
}

/// Numbers in a row for each joint, and how to read them.
pub(crate) const HELD: usize = 12;

fn held(c: &[f64]) -> Turns {
    [0, 3, 6, 9].map(|k| V3::from_slice(&c[k..k + 3]))
}

/// The velocity of a body in a row of rates.
fn speed(slope: &[f64], i: usize) -> V3 {
    V3::new(slope[9 * i], slope[9 * i + 1], slope[9 * i + 2])
}

/// How close two can be before they touch. Inside the last steady orbit,
/// 6GM/c², nothing keeps them apart any more, and the first order beyond Newton
/// has long stopped being right. So that counts as touching too. And so does
/// where the pull of something heavy tears apart what only its own weight holds
/// together.
fn reach(one: &Body, two: &Body) -> f64 {
    let last = 6.0 * NATURE.g * (one.mass + two.mass) / (NATURE.c * NATURE.c);
    let touch = one.reach() + two.reach();
    if one.solid() && two.solid() {
        return touch;
    }
    let (big, small) = if one.mass >= two.mass { (one, two) } else { (two, one) };
    let tears = big.compact() && matches!(small.kind, Kind::Planet | Kind::Star);
    let torn = if tears { small.radius * cbrt(big.mass / small.mass) } else { 0.0 };
    touch.max(last).max(torn)
}

/// Metres until two touch.
fn gap([a, b]: [usize; 2], bodies: &[Body], at: &[Place], lies: &[Faces]) -> f64 {
    let (one, two) = (&bodies[a], &bodies[b]);
    if one.solid() && two.solid() {
        apart([a, b], bodies, at, lies)
    } else {
        (at[a].at - at[b].at).length() - reach(one, two)
    }
}

/// The x and y axes of a body, made square to each other.
fn square(lies: &Faces) -> Faces {
    let x = lies[0].normalize_or(V3::X);
    [x, (lies[1] - x * x.dot(lies[1])).normalize_or(x.any_orthonormal_vector())]
}

/// Read how those bodies lie for which it matters.
fn lying(bodies: &[Body], from: &[f64], mut to: impl FnMut(usize, Faces)) {
    let all = bodies.iter().enumerate().filter(|x| x.1.shape.lies());
    for ((i, _), v) in all.zip(from.as_chunks::<6>().0) {
        to(i, [V3::from_slice(&v[..3]), V3::from_slice(&v[3..])]);
    }
}

/// Planets are held together by their weight, not by what they are made of.
fn bounces(one: &Body, two: &Body, closing: f64) -> bool {
    let planets = one.kind == Kind::Planet && two.kind == Kind::Planet;
    one.solid() && two.solid() && !planets && closing < one.sticks.max(two.sticks)
}

/// A share of the time until two surfaces meet.
fn meets(gap: f64, closing: f64, pull: f64) -> f64 {
    let root = (closing * closing + 2.0 * pull * gap).sqrt();
    let under = closing + root;
    if under > 0.0 { 0.4 * 2.0 * gap / under } else { f64::INFINITY }
}

/// Room to work in, kept between steps.
#[derive(Default)]
pub(crate) struct Space {
    at: Vec<Place>,
    lies: Vec<Faces>,
    joints: Vec<Joint>,
    pub(crate) rates: Rates,
    clocks: Vec<f64>,
    slope: Vec<f64>,
}
