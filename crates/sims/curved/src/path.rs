//! Following something that falls freely, or a flash of light: a geodesic, the
//! straightest way there is.
//!
//! With H = ½ g^{μν}(x) p_μ p_ν, dx/dλ = ∂H/∂p and dp/dλ = −∂H/∂x. That is
//! exact in any spacetime. What is stepped is one of three clocks.

use crate::frame::Frame;
use crate::space::{Four, Hole, Space, product};
use fs_core::V3;
use fs_core::constants::NATURE;
use fs_core::math::{TAU, acos, atan2, cos};

#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sabotage {
    /// Only clocks are bent and space is not, much as with Newton.
    Newton,
    /// Momentum changes by a tenth less than it should.
    Weak,
}

/// By which clock `advance` goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// One at rest, very far away. For it, nothing ever crosses an edge.
    Far,
    /// That of the map, which goes on through the edge of a hole. Elsewhere it is
    /// the same as `Far`.
    Map,
    /// The one that comes along. Light has none, and takes that of the map.
    Own,
}

/// A thing that falls freely, or a flash of light.
#[derive(Clone, Copy, Debug)]
pub struct Path {
    pub space: Space,
    /// (ct, x, y, z) on the map, in metres.
    pub x: Four,
    /// For each kilogram, in units of c. For light only the ratios matter.
    pub p: Four,
    pub light: bool,
    pub clock: Clock,
    /// Seconds of clocks far away, and how many of them its own clock missed.
    pub t: f64,
    pub behind: f64,
    /// Seconds that its own clock counted. Unlike `t`, this goes on inside a hole.
    pub age: f64,
    /// Angle swept in all, about the z axis.
    pub turned: f64,
    /// Closest approaches: how many, and the angles of the first and the last.
    nearest: (u32, f64, f64),
    /// Largest part of a turn, in radians, that one inner step may take.
    pub fine: f64,
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<Sabotage>,
}

/// Closer to the edge than this, far clocks see it stand still.
const FROZEN: f64 = 1e-6;
/// The middle of a hole, for all that this can tell, in parts of its edge.
const GONE: f64 = 1e-2;

/// Everything that changes along the way, for each metre of λ.
#[derive(Clone, Copy)]
struct Rates {
    x: Four,
    p: Four,
    /// Far clocks, in metres of light's way.
    far: f64,
}

impl Path {
    /// Something thrown from `r`, with velocity `v` as measured by someone who
    /// hovers there.
    pub fn thrown(space: impl Into<Space>, r: V3, v: V3) -> Self {
        let here = Frame::hovering(space.into(), r).expect("nobody can hover there");
        Self::sent(&here, here.thrown(v / NATURE.c), false)
    }

    /// A flash of light that leaves `r` in the direction `way`, as seen there.
    pub fn flash(space: impl Into<Space>, r: V3, way: V3) -> Self {
        let here = Frame::hovering(space.into(), r).expect("nobody can hover there");
        Self::sent(&here, here.flash(way), true)
    }

    /// From an observer, with dx/dλ = `u`: see `Frame::thrown` and `flash`.
    pub fn sent(from: &Frame, u: Four, light: bool) -> Self {
        Self {
            space: from.space,
            x: from.at,
            p: from.momentum(&u),
            light,
            clock: Clock::Far,
            t: 0.0,
            behind: 0.0,
            age: 0.0,
            turned: 0.0,
            nearest: (0, 0.0, 0.0),
            fine: 0.02,
            #[cfg(feature = "sabotage")]
            sabotage: None,
        }
    }

    pub fn r(&self) -> V3 {
        V3::new(self.x[1], self.x[2], self.x[3])
    }

    /// dr/dτ: metres for each second of its own clock. For light, only the
    /// direction means something.
    pub fn w(&self) -> V3 {
        let u = self.u();
        V3::new(u[1], u[2], u[3]) * NATURE.c
    }

    /// dx/dλ.
    pub fn u(&self) -> Four {
        self.rates(&self.x, &self.p).x
    }

    /// Distance from the middle, as r is counted round a mass.
    pub fn distance(&self) -> f64 {
        match self.space {
            Space::Hole(h) => h.radius(&self.x),
            _ => self.r().length(),
        }
    }

    /// Seconds on its own clock, with all the digits of `behind`.
    pub fn own(&self) -> f64 {
        self.t - self.behind
    }

    /// Velocity as measured by someone who hovers where it is. `None` where
    /// nobody can.
    pub fn speed_here(&self) -> Option<V3> {
        let here = Frame::hovering(self.space, self.r())?;
        Some(here.measure(&self.p).1 * NATURE.c)
    }

    /// Has it reached the edge, as far as anyone outside can tell?
    pub fn fallen(&self) -> bool {
        match self.space {
            Space::Hole(h) => lapse(&h, h.radius(&self.x)) < FROZEN,
            _ => false,
        }
    }

    /// Has it come to the middle of a hole, where the equations end?
    pub fn gone(&self) -> bool {
        match self.space {
            Space::Hole(h) => h.radius(&self.x) < GONE * h.edge(),
            _ => false,
        }
    }

    /// The energy that its motion through space says it has, over the one that
    /// it began with, less 1. Its momentum along t, which is not used, never
    /// changes where nothing else does.
    pub fn energy_error(&self) -> f64 {
        let (g, u) = (self.space.metric(&self.x), self.u());
        // Solve g(u, u) = −1 for how fast the map's clock runs.
        let still = [0.0, u[1], u[2], u[3]];
        let rest = if self.light { 0.0 } else { 1.0 };
        let mixed: f64 = (1..4).map(|i| g[0][i] * u[i]).sum();
        let energy = (mixed * mixed - g[0][0] * (product(&g, &still, &still) + rest)).max(0.0).sqrt();
        energy / -self.p[0] - 1.0
    }

    fn rates(&self, x: &Four, p: &Four) -> Rates {
        #[cfg(feature = "sabotage")]
        if let (Some(Sabotage::Newton), Space::Hole(h)) = (self.sabotage, self.space) {
            let r = V3::new(x[1], x[2], x[3]);
            let (far, f) = (r.length(), h.edge() / r.length());
            let pull = r * (-0.5 * f * p[0] * p[0] / (far * far));
            let time = -p[0] * (1.0 + f);
            return Rates { x: [time, p[1], p[2], p[3]], p: [0.0, pull.x, pull.y, pull.z], far: time };
        }
        let (dx, dp) = self.space.flow(x, p);
        #[cfg(feature = "sabotage")]
        let dp = if self.sabotage == Some(Sabotage::Weak) { dp.map(|c| 0.9 * c) } else { dp };
        let far = match self.space {
            Space::Hole(h) => {
                let r = h.radius(x);
                let in_out = slope(&h, x, &dx);
                dx[0] - in_out * h.edge() / (r * lapse(&h, r))
            }
            _ => dx[0],
        };
        Rates { x: dx, p: dp, far }
    }

    /// How fast the clock it is stepped by runs, for each metre of λ.
    fn ticks(&self, k: &Rates) -> f64 {
        match self.clock {
            Clock::Far => k.far,
            Clock::Own if !self.light => 1.0,
            _ => k.x[0],
        }
    }

    /// One step of the usual fourth-order kind (Runge–Kutta), with `h` in metres
    /// of light's way on the clock it is stepped by. Also gives what far clocks
    /// count, how much more that is than its own clock, and its own.
    fn moved(&self, h: f64) -> (Four, Four, [f64; 3]) {
        let go = |a: &Four, k: &Four, h: f64| -> Four { std::array::from_fn(|i| a[i] + h * k[i]) };
        let own = if self.light { 0.0 } else { 1.0 };
        let at = |x: &Four, p: &Four| {
            let k = self.rates(x, p);
            let one = 1.0 / self.ticks(&k);
            (k.x.map(|c| c * one), k.p.map(|c| c * one), [k.far * one, (k.far - own) * one, own * one])
        };
        let a = at(&self.x, &self.p);
        let b = at(&go(&self.x, &a.0, h / 2.0), &go(&self.p, &a.1, h / 2.0));
        let c = at(&go(&self.x, &b.0, h / 2.0), &go(&self.p, &b.1, h / 2.0));
        let d = at(&go(&self.x, &c.0, h), &go(&self.p, &c.1, h));
        let mean = |a: f64, b: f64, c: f64, d: f64| (a + (b + c) * 2.0 + d) / 6.0;
        let all = |a: &Four, b: &Four, c: &Four, d: &Four| -> Four {
            std::array::from_fn(|i| mean(a[i], b[i], c[i], d[i]))
        };
        (
            go(&self.x, &all(&a.0, &b.0, &c.0, &d.0), h),
            go(&self.p, &all(&a.1, &b.1, &c.1, &d.1), h),
            std::array::from_fn(|i| h * mean(a.2[i], b.2[i], c.2[i], d.2[i])),
        )
    }

    /// How long a step may be here, by the clock it is stepped by.
    fn reach(&self) -> f64 {
        let k = self.rates(&self.x, &self.p);
        let far = self.distance();
        let speed = V3::new(k.x[1], k.x[2], k.x[3]).length();
        let swing = if self.light { 0.0 } else { self.space.swing(far) };
        // A wave of gravity goes by even something that rests.
        let passes = if matches!(self.space, Space::Wave { .. }) { k.x[0].abs() } else { 0.0 };
        let mut hurry = (speed + passes) / self.space.scale(far) + swing;
        if let (Space::Hole(h), Clock::Far) = (self.space, self.clock) {
            // Near the edge, how far clocks run changes quickly.
            hurry += h.edge() * slope(&h, &self.x, &k.x).abs() / (far * far * lapse(&h, far).abs());
        }
        if hurry == 0.0 { f64::INFINITY } else { self.fine * self.ticks(&k).abs() / hurry }
    }

    /// Go on by `dt` seconds of the clock that it is stepped by.
    pub fn advance(&mut self, dt: f64) {
        let mut left = dt * NATURE.c;
        while left > 0.0 {
            if self.clock == Clock::Far && self.fallen() {
                self.t += left / NATURE.c;
                self.behind += left / NATURE.c;
                return;
            }
            if self.gone() {
                return;
            }
            let h = self.reach().min(left);
            self.step(h);
            left -= h;
        }
    }

    /// Go back into its past, by one step as long as its surroundings allow.
    pub(crate) fn stride_back(&mut self) {
        let (x, p, ..) = self.moved(-self.reach());
        (self.x, self.p) = (x, p);
    }

    fn step(&mut self, h: f64) {
        let (x, p, [far, behind, own]) = self.moved(h);
        let place = |x: &Four| V3::new(x[1], x[2], x[3]);
        let (from, to) = (place(&self.x), place(&x));
        let angle = |b: V3| atan2(from.cross(b).z, from.dot(b));
        let closing = |x: &Four, p: &Four| place(x).dot(place(&self.rates(x, p).x));
        if self.space.round() && closing(&self.x, &self.p) < 0.0 && closing(&x, &p) >= 0.0 {
            // Find where it stopped coming closer.
            let (mut a, mut b) = (0.0, h);
            for _ in 0..50 {
                let middle = 0.5 * (a + b);
                let (x, p, ..) = self.moved(middle);
                if closing(&x, &p) < 0.0 { a = middle } else { b = middle }
            }
            let at = self.turned + angle(place(&self.moved(b).0));
            let first = if self.nearest.0 == 0 { at } else { self.nearest.1 };
            self.nearest = (self.nearest.0 + 1, first, at);
        }
        self.turned += angle(to);
        (self.x, self.p) = (x, p);
        if let Space::Surface(s) = self.space {
            // Steps leave the surface by their own small error.
            let r = s.onto(to);
            (self.x[1], self.x[2], self.x[3]) = (r.x, r.y, r.z);
        }
        self.t += far / NATURE.c;
        self.behind += behind / NATURE.c;
        self.age += own / NATURE.c;
    }

    /// How much further than a full turn it goes from one closest approach to
    /// the next, on average. `None` before the second.
    pub fn shift(&self) -> Option<f64> {
        let (count, first, last) = self.nearest;
        (count > 1).then(|| (last - first).abs() / f64::from(count - 1) - TAU)
    }

    /// The closest and the furthest it gets round a hole that does not spin, from
    /// its energy and spin. `None` if it falls in or never comes back.
    pub fn ends(&self) -> Option<[f64; 2]> {
        let Space::Hole(hole) = self.space else { return None };
        if self.light || hole.spin != 0.0 {
            return None;
        }
        let edge = hole.edge();
        let spin = self.r().cross(V3::new(self.p[1], self.p[2], self.p[3])).length();
        // E² − (1 − r_s·u)(1 + L²u²) = 0, with u = 1/r. Its three roots add up
        // to 1/r_s.
        let (a2, a1) = (-1.0 / edge, 1.0 / (spin * spin));
        let a0 = (self.p[0] * self.p[0] - 1.0) / (edge * spin * spin);
        let (q, p) = (a1 - a2 * a2 / 3.0, a2 * (2.0 * a2 * a2 - 9.0 * a1) / 27.0 + a0);
        if q >= 0.0 {
            return None;
        }
        let size = 2.0 * (-q / 3.0).sqrt();
        let part = 3.0 * p / (q * size);
        if part.abs() > 1.0 {
            return None;
        }
        let root = |k: f64| size * cos((acos(part) - k * TAU) / 3.0) - a2 / 3.0;
        let mut all = [root(0.0), root(1.0), root(2.0)];
        all.sort_by(f64::total_cmp);
        let u = 1.0 / self.distance();
        (all[0] > 0.0 && u < all[1] * (1.0 + 1e-6)).then(|| [1.0 / all[1], 1.0 / all[0]])
    }
}

/// 1 − r_s/r + a²/r²: zero at the edge.
fn lapse(h: &Hole, r: f64) -> f64 {
    let a = h.turn() / r;
    h.slow(r) + a * a
}

/// dr/dλ for something that moves with dx/dλ = `u`.
fn slope(h: &Hole, x: &Four, u: &Four) -> f64 {
    let r = h.radius(x);
    let a2 = h.turn() * h.turn();
    // From r⁴ − (|x|² − a²)r² − a²z² = 0.
    let along = x[1] * u[1] + x[2] * u[2] + x[3] * u[3];
    let r2 = r * r;
    (r2 * along + a2 * x[3] * u[3]) * r / (r2 * r2 + a2 * x[3] * x[3])
}

impl From<Hole> for Space {
    fn from(h: Hole) -> Self {
        Self::Hole(h)
    }
}
