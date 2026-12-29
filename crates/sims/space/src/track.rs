//! One course of events: bodies, where they are, and what has left them. Steps
//! are extrapolated midpoint steps (Gragg, Bulirsch and Stoer), as long as the
//! wanted accuracy allows, and short where things come close.

use crate::body::{Body, Kind, Place, melt};
use crate::effect::Set;
use crate::force::{COULOMB, Rates, Sabotage, Touch, between, motion_since, rates};
use fs_core::constants::NATURE;
use fs_core::math::pow;
use fs_core::{V3, VecSum};

/// Substeps of the midpoint rule, extrapolated to the tenth order.
const PARTS: [usize; 5] = [2, 4, 6, 8, 10];
/// Solids that meet faster than this, in m/s, break and stick instead.
const BREAKS: f64 = 60.0;

/// Two that became one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Merge {
    /// What is left, and what became part of it.
    pub kept: usize,
    pub gone: usize,
    /// Metres a second at which they met.
    pub speed: f64,
}

#[derive(Clone, Debug)]
pub struct Track {
    pub bodies: Vec<Body>,
    base: Vec<Place>,
    /// What has changed since `base`, kept apart so that small changes of large
    /// numbers are not lost.
    by: Vec<Place>,
    /// For each body, the one it has become part of, or itself.
    into: Vec<usize>,
    /// Joules from bounces and from rubbing, and in waves of gravity.
    pub heat: [f64; 2],
    pub waves: f64,
    pub twist: V3,
    next: f64,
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
    pub bug: Option<Sabotage>,
}

/// Places of all bodies in a row, and then the six of `Rates`.
fn flat(all: &[Place], rest: [f64; 6], out: &mut Vec<f64>) {
    out.clear();
    for p in all {
        out.extend([p.at, p.push, p.spin].iter().flat_map(|v| v.to_array()));
    }
    out.extend(rest);
}

fn round(flat: &[f64]) -> impl Iterator<Item = Place> + '_ {
    let v = |c: &[f64]| V3::new(c[0], c[1], c[2]);
    flat.as_chunks::<9>().0.iter().map(move |c| Place { at: v(&c[..3]), push: v(&c[3..6]), spin: v(&c[6..]) })
}

impl Track {
    /// Bodies that start at these places with these velocities and spins.
    pub fn new(bodies: Vec<Body>, at: &[V3], velocity: &[V3], spin: &[V3], on: Set) -> Self {
        let n = bodies.len();
        assert!(n <= 64, "too many bodies");
        let place = |i: usize| Place { at: at[i], push: velocity[i] * bodies[i].mass, spin: spin[i] };
        let base: Vec<Place> = (0..n).map(place).collect();
        let mut new = Self {
            base,
            by: vec![Place::default(); n],
            into: (0..n).collect(),
            heat: [0.0; 2],
            waves: 0.0,
            twist: V3::ZERO,
            next: f64::INFINITY,
            work: 0,
            peak: [0.0; 3],
            fastest: 0.0,
            most: u64::MAX,
            over: false,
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
        for _ in 0..40 {
            rates(&self.bodies, &self.base, on, self.bug, &mut out);
            let mut off = 0.0f64;
            for i in (0..self.bodies.len()).filter(|&i| self.bodies[i].mass > 0.0) {
                let miss = velocity[i] - out.all[i].at;
                self.base[i].push += miss * self.bodies[i].mass;
                off = off.max(miss.length() / (velocity[i].length() + 1e-300));
            }
            if off < 1e-15 {
                break;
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

    pub fn rest_base(&mut self) {
        self.base = self.places();
        self.by.fill(Place::default());
    }

    pub fn here(&self, i: usize) -> bool {
        self.bodies[i].mass > 0.0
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
        rates(&self.bodies, &self.places(), on, self.bug, &mut out);
        out.all.iter().map(|p| p.at).collect()
    }

    pub fn turning(&self, i: usize) -> V3 {
        self.place(i).spin / self.bodies[i].moment()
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
        motion_since(&self.bodies, &self.base, &self.by, on) + between(&self.bodies, &self.places(), on)
            - between(&self.bodies, &self.base, on)
    }

    /// Energies of motion and of what is between bodies, for scale.
    pub fn energies(&self, on: Set) -> [f64; 2] {
        let zero = vec![Place::default(); self.bodies.len()];
        let all = self.places();
        [motion_since(&self.bodies, &zero, &all, on), between(&self.bodies, &all, on)]
    }

    pub fn touching(&self) -> bool {
        let n = self.bodies.len();
        (0..n).any(|a| (a + 1..n).any(|b| self.gap(a, b).is_some_and(|g| g < 0.0)))
    }

    /// Metres between the surfaces of two.
    pub fn gap(&self, a: usize, b: usize) -> Option<f64> {
        let between = (self.place(a).at - self.place(b).at).length();
        (self.here(a) && self.here(b)).then_some(between - reach(&self.bodies[a], &self.bodies[b]))
    }

    /// As one deviates from the other by `by`, but `part` of it.
    pub fn nearer(&mut self, to: &Self, part: f64) {
        let mix = |a: V3, b: V3| b + (a - b) * part;
        for i in 0..self.by.len() {
            let (a, b) = (self.place(i), to.place(i));
            self.base[i] = to.base[i];
            let t = to.by[i];
            self.by[i] = Place {
                at: mix(a.at - b.at + t.at, t.at),
                push: mix(a.push - b.push + t.push, t.push),
                spin: mix(a.spin - b.spin + t.spin, t.spin),
            };
        }
    }

    /// Move one body by a little.
    pub fn nudge(&mut self, i: usize, by: V3) {
        self.by[i].at += by;
    }

    fn now(&self) -> Vec<f64> {
        let t = self.twist;
        let mut y = vec![];
        flat(&self.by, [self.heat[0], self.heat[1], self.waves, t.x, t.y, t.z], &mut y);
        y
    }

    fn set(&mut self, y: &[f64]) {
        let n = self.by.len();
        self.by = round(&y[..9 * n]).collect();
        let r = &y[9 * n..];
        (self.heat, self.waves, self.twist) = ([r[0], r[1]], r[2], V3::new(r[3], r[4], r[5]));
    }

    pub fn note_peak(&mut self) {
        let mut now = [0.0; 3];
        for (i, b) in self.bodies.iter().enumerate().filter(|x| x.1.mass > 0.0) {
            let p = self.place(i);
            now[0] += p.push.length_squared() / (2.0 * b.mass) + p.spin.length_squared() / (2.0 * b.moment());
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
        let n = self.base.len();
        space.at.clear();
        space.at.extend(round(&y[..9 * n]).zip(&self.base).map(|(d, b)| Place {
            at: b.at + d.at,
            push: b.push + d.push,
            spin: b.spin + d.spin,
        }));
        rates(&self.bodies, &space.at, on, self.bug, &mut space.rates);
        let r = &space.rates;
        flat(&r.all, [r.heat[0], r.heat[1], r.waves, r.twist.x, r.twist.y, r.twist.z], &mut space.slope);
        self.work += 1;
    }

    /// The longest step that does not run through anything.
    fn limit(&self, on: Set) -> f64 {
        let n = self.bodies.len();
        let g = if on.has(crate::Effect::Gravity) { NATURE.g } else { 0.0 };
        let mut limit = f64::INFINITY;
        for a in 0..n {
            for b in a + 1..n {
                let (one, two) = (&self.bodies[a], &self.bodies[b]);
                if one.mass == 0.0 || two.mass == 0.0 {
                    continue;
                }
                let (p, q) = (self.place(a), self.place(b));
                let r = p.at - q.at;
                let d = r.length();
                let gap = d - reach(one, two);
                let v = q.push / two.mass - p.push / one.mass;
                let closing = v.dot(r) / d;
                let pull = g * (one.mass + two.mass) / (d * d);
                if bounces(one, two, closing) {
                    let touch = Touch::of(one, two);
                    let short = 0.1 * touch.lasts(closing.abs());
                    if gap <= 0.0 {
                        let stiff = 1.5 * touch.k * (-gap).sqrt();
                        limit = limit.min(short).min(0.7 * (touch.mass / stiff).sqrt());
                    } else {
                        limit = limit.min(meets(gap, closing, pull).max(short));
                    }
                } else if gap > 0.0 {
                    // What they do to others hangs on the moment they become one, so
                    // that is found closely.
                    let short = 1e-6 * (one.radius + two.radius) / v.length().max(1e-300);
                    limit = limit.min(meets(gap, closing, pull).max(short));
                }
            }
        }
        limit
    }

    /// A short part of the quickest swing there is, so that what is worked out
    /// once a step is still right between.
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

    /// Go on by `time`, with the effects in `on`. Those in `small` as well, but
    /// worked out once for each step and not once for each part of it. That is
    /// good as long as they are small. `fine` is the error in metres that a
    /// step may make.
    pub fn advance(&mut self, time: f64, on: Set, small: Set, fine: f64) -> Vec<Merge> {
        let mut merges = vec![];
        let mut left = time;
        let most = self.work.saturating_add(self.most);
        self.over = false;
        let mut space = Space::default();
        let both = on.and(small);
        let extra = both != on;
        while left > 0.0 {
            if self.work > most {
                self.over = true;
                return merges;
            }
            let mut y = self.now();
            let limit = self.limit(both).min(if extra { self.beat() } else { f64::INFINITY });
            let mut h = self.next.min(limit).min(left);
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
                if extra {
                    self.kick(&mut y, on, both, 0.5 * h, &mut space);
                }
                let error = self.leap(&mut y, on, h, fine, time, &mut space);
                let grow = 0.9 * pow(error.max(1e-12), -1.0 / 9.0);
                if error <= 1.0 || h <= 2e-14 * time {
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
            if extra {
                self.kick(&mut y, on, both, 0.5 * h, &mut space);
            }
            self.set(&y);
            self.note_peak();
            left -= h;
            while let Some(m) = self.meet() {
                merges.push(m);
            }
        }
        merges
    }

    fn kick(&mut self, y: &mut [f64], on: Set, both: Set, h: f64, space: &mut Space) {
        self.slope(y, both, space);
        let with = space.slope.clone();
        self.slope(y, on, space);
        for ((y, a), b) in y.iter_mut().zip(&with).zip(&space.slope) {
            *y += h * (a - b);
        }
    }

    /// One extrapolated step. Returns its error over the one that is allowed.
    fn leap(&mut self, y: &mut Vec<f64>, on: Set, h: f64, fine: f64, time: f64, space: &mut Space) -> f64 {
        self.slope(y, on, space);
        let first = space.slope.clone();
        // Columns of the row before: how good each order was with fewer parts.
        let mut table: Vec<Vec<f64>> = vec![];
        for (row, &parts) in PARTS.iter().enumerate() {
            let s = h / parts as f64;
            let mut old = y.clone();
            let mut mid: Vec<f64> = y.iter().zip(&first).map(|(y, f)| y + s * f).collect();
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
        for (i, b) in self.bodies.iter().enumerate().filter(|x| x.1.mass > 0.0) {
            let size =
                |c: usize, v: &[f64]| (0..3).map(|k| v[9 * i + c + k] * v[9 * i + c + k]).sum::<f64>().sqrt();
            let off = |c: usize| {
                let d = |k: usize| new[9 * i + c + k] - change[9 * i + c + k];
                (d(0) * d(0) + d(1) * d(1) + d(2) * d(2)).sqrt()
            };
            let base = &self.base[i];
            let place = fine.max(2e-16 * base.at.length()).max(1e-15 * size(0, &new));
            let push = b.mass * fine / time;
            let push = push.max(1e-15 * base.push.length()).max(1e-15 * size(3, &new));
            let spin = b.inertia * b.mass * b.radius * fine / time;
            let spin = spin.max(1e-14 * base.spin.length()).max(1e-14 * size(6, &new));
            worst = worst.max(off(0) / place).max(off(3) / push).max(off(6) / spin);
            if !(off(0) + off(3) + off(6)).is_finite() {
                worst = f64::INFINITY;
            }
        }
        *y = new;
        worst
    }

    /// The first two that touch and do not bounce become one.
    fn meet(&mut self) -> Option<Merge> {
        let n = self.bodies.len();
        for a in 0..n {
            for b in a + 1..n {
                if self.gap(a, b).is_none_or(|g| g > 0.0) {
                    continue;
                }
                let (one, two) = (&self.bodies[a], &self.bodies[b]);
                let (p, q) = (self.place(a), self.place(b));
                let v = p.push / one.mass - q.push / two.mass;
                let speed = v.length();
                let into = -v.dot((p.at - q.at).normalize());
                if bounces(one, two, into) {
                    continue;
                }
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
                return Some(Merge { kept, gone, speed });
            }
        }
        None
    }
}

/// How close two can be before they touch. Inside the last steady orbit,
/// 6GM/c², nothing keeps them apart any more, and the first order beyond Newton
/// has long stopped being right. So that counts as touching too.
fn reach(one: &Body, two: &Body) -> f64 {
    let last = 6.0 * NATURE.g * (one.mass + two.mass) / (NATURE.c * NATURE.c);
    let touch = one.radius + two.radius;
    if one.solid() && two.solid() { touch } else { touch.max(last) }
}

/// Planets are held together by their weight, not by what they are made of.
fn bounces(one: &Body, two: &Body, closing: f64) -> bool {
    let planets = one.kind == Kind::Planet && two.kind == Kind::Planet;
    one.solid() && two.solid() && !planets && closing < BREAKS
}

/// A share of the time until two surfaces meet.
fn meets(gap: f64, closing: f64, pull: f64) -> f64 {
    let root = (closing * closing + 2.0 * pull * gap).sqrt();
    let under = closing + root;
    if under > 0.0 { 0.4 * 2.0 * gap / under } else { f64::INFINITY }
}

/// Room to work in, kept between steps.
#[derive(Default)]
struct Space {
    at: Vec<Place>,
    rates: Rates,
    slope: Vec<f64>,
}
