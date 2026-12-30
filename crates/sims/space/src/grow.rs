//! How small errors grow. Two tiny errors are carried along with everything
//! else: one in where things are, one in how fast they go. All effects act on
//! them as on the things themselves. They need far fewer looks at the effects
//! than a second copy of everything, because they need not be exact.

use crate::body::{Body, Kind, Place};
use crate::size::Pulls;
use fs_core::V3;

/// Beyond this nothing can be said any more.
const HOPELESS: f64 = 1e30;

/// How large an error counts.
#[derive(Clone, Debug, PartialEq)]
pub struct Norm {
    /// Metres by which each body may be off.
    pub metres: Vec<f64>,
    /// The same, but no more than for anything that is measured from it.
    pub finest: Vec<f64>,
    /// What each is measured from. `None` is where nothing moves.
    pub above: Vec<Option<usize>>,
    /// An error of speed counts as what it does in this many seconds.
    pub time: f64,
}

impl Norm {
    /// Each may be off by this part of its radius, as seen from the large thing
    /// that it belongs to.
    pub fn of(bodies: &[Body], at: &[Place], part: f64, time: f64) -> Self {
        let n = bodies.len();
        // A number of a computer has sixteen digits, so far out it is less exact.
        let metres: Vec<f64> =
            (0..n).map(|i| (part * bodies[i].radius).max(1e-14 * at[i].at.length())).collect();
        let above: Vec<Option<usize>> = (0..n)
            .map(|i| {
                // What pulls hardest at the two ends of its surroundings: for the
                // Moon that is Earth, though the Sun pulls more.
                let holds = |b: &usize| {
                    let d = (at[*b].at - at[i].at).length();
                    bodies[*b].mass / (d * d * d)
                };
                let large = |b: &usize| {
                    !matches!(bodies[*b].kind, Kind::Ball | Kind::Box | Kind::Wheel | Kind::Car)
                        && bodies[*b].mass > 10.0 * bodies[i].mass
                };
                (0..n).filter(|&b| b != i).filter(large).max_by(|a, b| holds(a).total_cmp(&holds(b)))
            })
            .collect();
        let mut finest = metres.clone();
        for i in 0..n {
            let mut up = above[i];
            while let Some(b) = up {
                finest[b] = finest[b].min(metres[i]);
                up = above[b];
            }
        }
        Self { metres, finest, above, time }
    }

    /// A metre for each.
    pub fn even(n: usize) -> Self {
        Self { metres: vec![1.0; n], finest: vec![1.0; n], above: vec![None; n], time: 1.0 }
    }
}

/// Errors as parts of what is allowed: by the steps, by effects that are left
/// out, and by what is not simulated.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Added {
    pub slip: f64,
    pub left: [f64; 9],
    pub others: [f64; 5],
    /// The most that each can come to where it does not take or give energy for
    /// good: then it changes how a thing goes round, but does not add up.
    pub left_most: [f64; 9],
    pub others_most: [f64; 5],
}

impl Added {
    fn sum(&self) -> f64 {
        self.slip + self.left.iter().sum::<f64>() + self.others.iter().sum::<f64>()
    }

    /// The most of each.
    fn or(mut self, other: &Self, part: f64) -> Self {
        self.slip = self.slip.max(part * other.slip);
        self.left.iter_mut().zip(other.left).for_each(|(a, b)| *a = a.max(part * b));
        self.others.iter_mut().zip(other.others).for_each(|(a, b)| *a = a.max(part * b));
        self.left_most.iter_mut().zip(other.left_most).for_each(|(a, b)| *a = a.max(part * b));
        self.others_most.iter_mut().zip(other.others_most).for_each(|(a, b)| *a = a.max(part * b));
        self
    }

    /// Each sum, but no more than it can come to.
    fn bounded(mut self) -> Self {
        self.left.iter_mut().zip(self.left_most).for_each(|(a, b)| *a = a.min(b));
        self.others.iter_mut().zip(self.others_most).for_each(|(a, b)| *a = a.min(b));
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grown {
    /// Errors in a row: of place, momentum and spin for each body.
    pub asides: [Vec<f64>; 2],
    /// The most that either has grown to for each body, in times.
    grown: Vec<f64>,
    /// What was added to the error of each on the way.
    pub added: Vec<Added>,
    pub pulls: Vec<Pulls>,
    /// The one that everything else is measured from, if there is just one. An
    /// error of its own moves everything alike, so it grows only with time, and
    /// is not carried along.
    root: Option<usize>,
    /// Seconds so far.
    pub time: f64,
}

impl Grown {
    pub fn new(bodies: &[Body], norm: &Norm) -> Self {
        let n = bodies.len();
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| bodies[b].mass.total_cmp(&bodies[a].mass));
        let mut roots = (0..n).filter(|&i| bodies[i].mass > 0.0 && norm.above[i].is_none());
        let root = roots.next().filter(|_| roots.next().is_none());
        let mut asides = [vec![[V3::ZERO; 2]; n], vec![[V3::ZERO; 2]; n]];
        let mut way = V3::new(0.36, 0.48, 0.8);
        for i in order {
            for (k, aside) in asides.iter_mut().enumerate() {
                let own = way * if k == 0 { norm.metres[i] } else { norm.metres[i] / norm.time };
                let own = if root == Some(i) { V3::ZERO } else { own };
                aside[i][k] = own + norm.above[i].map_or(V3::ZERO, |a| aside[a][k]);
            }
            way = V3::new(way.z, -way.x, way.y);
        }
        let asides = asides.map(|a| {
            let one = |(a, b): (&[V3; 2], &Body)| [a[0], a[1] * b.mass, V3::ZERO];
            a.iter().zip(bodies).flat_map(one).flat_map(|v| v.to_array()).collect()
        });
        Self { asides, grown: vec![1.0; n], added: vec![Added::default(); n], root, ..Self::default() }
    }

    /// The most that an error has grown to for any but this one.
    pub fn most_but(&self, gone: Option<usize>) -> f64 {
        self.grown.iter().enumerate().filter(|x| Some(x.0) != gone).map(|x| *x.1).fold(1.0, f64::max)
    }

    pub fn most(&self) -> f64 {
        self.most_but(None)
    }

    /// The most that was added to any but this one.
    pub fn added_but(&self, gone: Option<usize>) -> Added {
        let all = self.added.iter().enumerate().filter(|x| Some(x.0) != gone);
        all.fold(Added::default(), |sum, x| sum.or(&x.1.bounded(), 1.0))
    }

    /// How far anything but this one may be off by now, with this error more.
    pub fn error_but(&self, gone: Option<usize>, more: f64) -> f64 {
        self.most_but(gone) * (self.added_but(gone).sum() + more)
    }

    /// Nothing can be said any more, so there is nothing to follow.
    pub fn hopeless(&self) -> bool {
        self.most() > HOPELESS
    }

    /// Take note of how large the errors are. In the middle of a bounce speeds are
    /// far off for a moment, if one of two is a little ahead. That says nothing
    /// about later, so only places count then.
    pub fn note(&mut self, bodies: &[Body], norm: &Norm, touching: bool) {
        if let Some(i) = self.root {
            self.grown[i] = self.grown[i].max(1.0 + self.time / norm.time);
        }
        for aside in &self.asides {
            for i in (0..bodies.len()).filter(|&i| bodies[i].mass > 0.0) {
                self.grown[i] =
                    self.grown[i].max(size(aside, bodies, i, norm, if touching { 0.0 } else { norm.time }));
            }
        }
    }

    /// Two become one, and so do their errors. The first of the masses is that of
    /// the one that is kept.
    pub fn join(&mut self, kept: usize, gone: usize, mass: [f64; 2], norm: &Norm) {
        let share = mass[0] / (mass[0] + mass[1]);
        let part = (1.0 - share) * norm.metres[gone] / norm.metres[kept];
        self.grown[kept] = self.grown[kept].max(part * self.grown[gone]);
        self.added[kept] = self.added[kept].or(&self.added[gone], part);
        self.added[gone] = Added::default();
        self.grown[gone] = 1.0;
        for a in &mut self.asides {
            for k in 0..3 {
                let (one, two) = (a[9 * kept + k], a[9 * gone + k]);
                let middle = one * share + two * (1.0 - share);
                (a[9 * kept + k], a[9 * gone + k]) = (middle, middle);
            }
            for k in 3..9 {
                a[9 * kept + k] += std::mem::take(&mut a[9 * gone + k]);
            }
        }
        self.pulls.clear();
    }
}

/// The place on the curve that leaves `a` and reaches `b` with their velocities,
/// at this part of the time between.
pub fn curve(a: [V3; 2], b: [V3; 2], h: f64, t: f64) -> V3 {
    let (s, u) = (t * t * (3.0 - 2.0 * t), 1.0 - t);
    a[0] + (b[0] - a[0]) * s + (a[1] * u - b[1] * t) * (h * t * u)
}

fn size(aside: &[f64], bodies: &[Body], i: usize, norm: &Norm, time: f64) -> f64 {
    let read = |i: usize, k: usize| V3::from_slice(&aside[9 * i + k..9 * i + k + 3]);
    let of = |i: usize| [read(i, 0), read(i, 3) / bodies[i].mass];
    let from = norm.above[i].map_or([V3::ZERO; 2], of);
    let [at, speed] = of(i);
    let size = ((at - from[0]).length() + (speed - from[1]).length() * time) / norm.metres[i];
    if size.is_finite() { size } else { 1e3 * HOPELESS }
}
