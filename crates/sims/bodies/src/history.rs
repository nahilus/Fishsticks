//! Where everything has been. Kept as events measured by the start marker, so
//! that any observer can be asked about any past moment, even one chosen later.

use crate::world::World;
use fs_core::math::turn;
use fs_core::spacetime::Event;
use fs_core::{Anchor, Axes, Id, Observer, Spacetime, V3};

/// One anchor at one recorded step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sample {
    pub event: Event,
    /// Velocity relative to the start marker.
    pub u: V3,
    pub proper: f64,
    /// How fast its clock runs.
    pub rate: f64,
    pub angle: f64,
}

#[derive(Clone, Debug)]
pub struct History {
    /// Every how many steps a sample is kept. Doubles when the record is full.
    stride: u64,
    limit: usize,
    steps: Vec<u64>,
    samples: Vec<Vec<Sample>>,
}

impl History {
    pub fn new(limit: usize) -> Self {
        Self { stride: 1, limit: limit.max(4), steps: vec![], samples: vec![] }
    }

    /// Call after every step, and once before the first.
    pub fn record(&mut self, world: &World) {
        let step = world.step_number();
        if !step.is_multiple_of(self.stride) || self.steps.last().is_some_and(|&s| s >= step) {
            return;
        }
        self.steps.push(step);
        self.samples.push(world.samples());
        if self.steps.len() > self.limit {
            self.stride *= 2;
            let keep: Vec<bool> = self.steps.iter().map(|s| s.is_multiple_of(self.stride)).collect();
            let mut k = keep.iter();
            self.steps.retain(|_| *k.next().unwrap());
            let mut k = keep.iter();
            self.samples.retain(|_| *k.next().unwrap());
        }
    }

    /// Forget everything after `step`.
    pub fn cut(&mut self, step: u64) {
        let n = self.steps.partition_point(|&s| s <= step);
        self.steps.truncate(n);
        self.samples.truncate(n);
    }

    pub fn len(&self) -> usize {
        self.steps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    pub fn steps(&self) -> &[u64] {
        &self.steps
    }

    pub(crate) fn sample(&self, index: usize, id: Id) -> Option<&Sample> {
        self.samples[index].get(id.0 as usize)
    }

    /// The path of `of` as this observer sees it traced out, up to `step`, in
    /// the observer's own axes. Galilean: one shared time.
    pub fn path(&self, world: &World, of: Id, by: &Observer, step: u64) -> Vec<(u64, V3)> {
        if let (Spacetime::Minkowski { .. }, Anchor::At(eye)) = (world.spacetime(), &by.anchor) {
            return self.events(world, of, *eye, step as f64 * world.step_size());
        }
        let end = self.steps.partition_point(|&s| s <= step);
        let mut out = Vec::with_capacity(end);
        for i in 0..end {
            let Some(target) = self.sample(i, of) else { continue };
            let Some((origin, angle)) = self.place(world, i, by) else { continue };
            out.push((self.steps[i], turn(target.event.r - origin, -angle)));
        }
        out
    }

    /// Past events of `of` in the inertial frame that moves with `eye` at `t`.
    fn events(&self, world: &World, of: Id, eye: Id, t: f64) -> Vec<(u64, V3)> {
        let Some(eye) = self.at_time(eye, t) else { return vec![] };
        let mut out = vec![];
        for i in 0..self.steps.len() {
            let Some(s) = self.sample(i, of) else { continue };
            let event = Event { t: s.event.t - t, r: s.event.r - eye.event.r };
            let seen = world.spacetime().change_observer(event, eye.u);
            if seen.t > 0.0 {
                break;
            }
            out.push((self.steps[i], seen.r));
        }
        out
    }

    /// Where an observer was, and how their axes were turned.
    fn place(&self, world: &World, index: usize, by: &Observer) -> Option<(V3, f64)> {
        match &by.anchor {
            Anchor::At(id) => {
                let s = self.sample(index, *id)?;
                let turning = by.axes == Axes::Turning && world.owner(*id).is_some();
                Some((s.event.r, if turning { s.angle } else { 0.0 }))
            }
            Anchor::CentreOfMass(system) => {
                let (mut total, mut sum) = (0.0, V3::ZERO);
                let first = self.sample(index, *system.ids().first()?)?.event.r;
                for &id in system.ids() {
                    let m = world.mass(id);
                    total += m;
                    sum += (self.sample(index, id)?.event.r - first) * m;
                }
                Some((first + sum / total, 0.0))
            }
        }
    }
}

/// Which events of the past count as the present.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Sight {
    /// Everything that happens at this moment of the observer's time.
    #[default]
    Now,
    /// What the observer sees: light needs time to arrive.
    Seen,
}

/// One body as one observer finds it at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glimpse {
    /// Relative to the observer.
    pub position: V3,
    pub velocity: V3,
    /// What a clock on the body reads there.
    pub proper: f64,
    /// Earlier, or later, than the solver's own moment, by its own clock.
    pub lag: f64,
}

impl History {
    /// An anchor's event at the solver's time `t`: between samples a smooth
    /// curve, and beyond them a straight line at the last known velocity.
    fn at_time(&self, id: Id, t: f64) -> Option<Sample> {
        let n = self.samples.len();
        let time = |i: usize| self.samples[i][0].event.t;
        if n == 0 {
            return None;
        }
        let after = {
            let (mut low, mut high) = (0, n);
            while low < high {
                let mid = (low + high) / 2;
                if time(mid) < t { low = mid + 1 } else { high = mid }
            }
            low
        };
        let carry = |s: &Sample| {
            let dt = t - s.event.t;
            let rate = s.rate;
            Sample { event: Event { t, r: s.event.r + s.u * dt }, proper: s.proper + dt * rate, ..*s }
        };
        if after == 0 {
            return Some(carry(self.sample(0, id)?));
        }
        let a = self.sample(after - 1, id)?;
        if after == n {
            return Some(carry(a));
        }
        let b = self.sample(after, id)?;
        let h = b.event.t - a.event.t;
        let s = (t - a.event.t) / h;
        let (s2, s3) = (s * s, s * s * s);
        let r = a.event.r * (2.0 * s3 - 3.0 * s2 + 1.0)
            + a.u * (h * (s3 - 2.0 * s2 + s))
            + b.event.r * (3.0 * s2 - 2.0 * s3)
            + b.u * (h * (s3 - s2));
        Some(Sample {
            event: Event { t, r },
            u: a.u + (b.u - a.u) * s,
            proper: a.proper + (b.proper - a.proper) * s,
            rate: a.rate + (b.rate - a.rate) * s,
            angle: a.angle + (b.angle - a.angle) * s,
        })
    }

    /// Cut the worldline of `of` where this observer finds it when the
    /// solver's clock at the observer reads `t`. An observer who accelerates is
    /// lent the inertial frame moving with them at that moment.
    pub fn glimpse(&self, spacetime: Spacetime, of: Id, by: Id, t: f64, sight: Sight) -> Option<Glimpse> {
        let eye = self.at_time(by, t)?;
        let v = eye.u;
        let c = match spacetime {
            Spacetime::Minkowski { c } => c,
            Spacetime::Galilean => {
                let s = self.at_time(of, t)?;
                return Some(Glimpse {
                    position: s.event.r - eye.event.r,
                    velocity: s.u - v,
                    proper: s.proper,
                    lag: 0.0,
                });
            }
        };
        // Both conditions have the form g(t) = 0 with g rising, since nothing
        // outruns light. Newton's method settles in a few rounds.
        let mut at = t;
        for _ in 0..60 {
            let s = self.at_time(of, at)?;
            let d = s.event.r - eye.event.r;
            let (miss, slope) = match sight {
                Sight::Now => ((at - t) - v.dot(d) / (c * c), 1.0 - v.dot(s.u) / (c * c)),
                Sight::Seen => {
                    let far = d.length();
                    let outward = if far > 0.0 { d.dot(s.u) / far } else { 0.0 };
                    ((at - t) + far / c, 1.0 + outward / c)
                }
            };
            let next = at - miss / slope.max(1e-6);
            let done = (next - at).abs() <= 1e-15 * (t.abs() + d.length() / c);
            at = next;
            if done {
                break;
            }
        }
        let s = self.at_time(of, at)?;
        let event = Event { t: at - t, r: s.event.r - eye.event.r };
        Some(Glimpse {
            position: spacetime.change_observer(event, v).r,
            velocity: spacetime.relative_velocity(s.u, v),
            proper: s.proper,
            lag: at - t,
        })
    }
}

impl World {
    fn samples(&self) -> Vec<Sample> {
        let start = self.node_velocity(Self::START);
        let t = self.time();
        let one = |id: Id| {
            if self.is_gone(id) {
                return Sample { event: Event::default(), u: V3::ZERO, proper: 0.0, rate: 1.0, angle: 0.0 };
            }
            let owner = self.owner_index(id).map(|i| &self.bodies[i]);
            let u = self.node_velocity(id);
            let rate = owner.map_or_else(
                || self.spacetime.clock_rate(self.spacetime.momentum(u, 1.0), 1.0),
                |b| self.spacetime.clock_rate(b.p, b.mass),
            );
            Sample {
                event: Event { t, r: self.separation(id, Self::START) },
                u: self.spacetime.relative_velocity(self.node_velocity(id), start),
                proper: owner.map_or(t * rate, |b| b.proper),
                rate,
                angle: owner.map_or(0.0, |b| b.angle),
            }
        };
        (0..self.nodes.len()).map(|i| one(Id(i as u32))).collect()
    }
}
