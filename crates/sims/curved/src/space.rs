//! Spacetimes. Each is one formula: H = ½ g^{μν}(x) p_μ p_ν. How clocks run, how
//! long rulers are, and how things fall all follow from it. See
//! docs/engine/curved.md.
//!
//! Places are x = (ct, x, y, z) in metres. Momenta are for each kilogram, in
//! units of c, so H = −½ for anything with mass and 0 for light.

use crate::dual::{Dual, Num};
use fs_core::constants::NATURE;
use fs_core::math::TAU;
use fs_core::{V3, v3};

/// (ct, x, y, z), or something that has four such parts.
pub type Four = [f64; 4];

/// A round mass in empty space. `spin` is 0 for none and 1 for the most there
/// can be, about the z axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub mass: f64,
    pub spin: f64,
}

/// A ball of the same density all through, with empty space round it. How it
/// slows clocks and how it stretches space can be left out one at a time, to see
/// what each does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    pub mass: f64,
    pub radius: f64,
    pub slows: bool,
    pub stretches: bool,
}

/// Bent surfaces in ordinary space, with lengths in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surface {
    /// A flat sheet, z = 0.
    Sheet,
    /// A tube round the z axis. It looks bent but is not: a sheet rolls up into
    /// one without a crease.
    Tube(f64),
    Ball(f64),
    /// z = (x² − y²)/2L.
    Saddle(f64),
    /// A ring round the z axis: to the middle of the tube, and the tube's radius.
    Ring(f64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Space {
    /// No gravity.
    Flat,
    Hole(Hole),
    Star(Star),
    /// Time as in flat space, and a surface to live on.
    Surface(Surface),
    /// A weak wave of gravity along z that stretches x while it squeezes y. Its
    /// size, and its length in metres.
    Wave {
        size: f64,
        length: f64,
    },
}

impl Hole {
    pub const fn round(mass: f64) -> Self {
        Self { mass, spin: 0.0 }
    }

    pub fn pull(&self) -> f64 {
        NATURE.g * self.mass
    }

    /// 2GM/c². For a hole that does not spin, this is its edge.
    pub fn edge(&self) -> f64 {
        2.0 * self.pull() / (NATURE.c * NATURE.c)
    }

    /// How far out nothing can come back from. Smaller if it spins.
    pub fn horizon(&self) -> f64 {
        0.5 * self.edge() * (1.0 + (1.0 - self.spin * self.spin).sqrt())
    }

    /// 1 − r_s/r.
    pub fn slow(&self, r: f64) -> f64 {
        1.0 - self.edge() / r
    }

    /// The spin as a length.
    pub fn turn(&self) -> f64 {
        0.5 * self.edge() * self.spin
    }

    /// r, which is not quite the distance on the map if the hole spins.
    pub(crate) fn radius<T: Num>(&self, x: &[T; 4]) -> T {
        let a2 = self.turn() * self.turn();
        let far = x[1].square() + x[2].square() + x[3].square();
        if a2 == 0.0 {
            return far.sqrt();
        }
        let b = far - T::of(a2);
        ((b + (b.square() + x[3].square().times(4.0 * a2)).sqrt()).times(0.5)).sqrt()
    }

    /// Kerr and Schild's form: flat, plus one term along the way in. Nothing
    /// blows up at the edge.
    fn energy<T: Num>(&self, x: &[T; 4], p: &[T; 4]) -> T {
        let a = self.turn();
        let r = self.radius(x);
        let one = r.over();
        let (f, along) = if a == 0.0 {
            (one.times(self.edge()), (x[1] * p[1] + x[2] * p[2] + x[3] * p[3]) * one)
        } else {
            let r2 = r.square();
            let under = (r2 + T::of(a * a)).over();
            let kx = (r * x[1] + x[2].times(a)) * under;
            let ky = (r * x[2] - x[1].times(a)) * under;
            let f = (r2 * r).times(self.edge()) * (r2.square() + x[3].square().times(a * a)).over();
            (f, kx * p[1] + ky * p[2] + x[3] * one * p[3])
        };
        flat(p) - (f * (along - p[0]).square()).times(0.5)
    }
}

impl Star {
    pub fn new(mass: f64, radius: f64) -> Self {
        Self { mass, radius, slows: true, stretches: true }
    }

    pub fn edge(&self) -> f64 {
        Hole::round(self.mass).edge()
    }

    /// 2Gm/c²r, with the mass m that is closer in than r. Space is stretched
    /// outwards by 1/√(1 − this).
    fn inside<T: Num>(&self, r2: T) -> T {
        if r2.value() >= self.radius * self.radius {
            r2.sqrt().over().times(self.edge())
        } else {
            r2.times(self.edge() / (self.radius * self.radius * self.radius))
        }
    }

    /// 1 − (dτ/dt)² for a clock at rest, written so that small ones keep their
    /// digits.
    fn lag<T: Num>(&self, r2: T) -> T {
        if r2.value() >= self.radius * self.radius {
            return self.inside(r2);
        }
        // dτ/dt = (3√(1 − X) − √(1 − x))/2, with x as above and X at the surface.
        let less = |x: T| x * (T::of(1.0) + (T::of(1.0) - x).sqrt()).over();
        let top = less(T::of(self.edge() / self.radius));
        let missing = (top.times(3.0) - less(self.inside(r2))).times(0.5);
        missing * (T::of(2.0) - missing)
    }

    fn energy<T: Num>(&self, x: &[T; 4], p: &[T; 4]) -> T {
        let r2 = x[1].square() + x[2].square() + x[3].square();
        let mut h = flat(p);
        if self.slows {
            // −p_t²/(1 − lag) + p_t² = −p_t²·lag/(1 − lag).
            let lag = self.lag(r2);
            h = h - (p[0].square() * lag * (T::of(1.0) - lag).over()).times(0.5);
        }
        if self.stretches && r2.value() > 0.0 {
            let along = x[1] * p[1] + x[2] * p[2] + x[3] * p[3];
            h = h - (self.inside(r2) * r2.over() * along.square()).times(0.5);
        }
        h
    }

    /// Metres on a ruler for each metre of r.
    pub fn stretch(&self, r: f64) -> f64 {
        if self.stretches { 1.0 / (1.0 - self.inside(r * r)).sqrt() } else { 1.0 }
    }

    /// By how much a clock with velocity `v` (in parts of c, by far clocks) falls
    /// behind a far one, as a part of all time. Exact, and good to 10⁻²⁵.
    pub fn behind(&self, r: V3, v: V3) -> f64 {
        let r2 = r.length_squared();
        let mut x = v.length_squared();
        if self.slows {
            x += self.lag(r2);
        }
        if self.stretches && r2 > 0.0 {
            let q = self.inside(r2);
            x += v.dot(r) * v.dot(r) / r2 * q / (1.0 - q);
        }
        x / (1.0 + (1.0 - x).sqrt())
    }

    /// The depth of the surface that is bent as space is round the star, at r:
    /// zero in the middle, and lower than the rim by the difference.
    pub fn depth(&self, r: f64) -> f64 {
        if !self.stretches {
            return 0.0;
        }
        let edge = self.edge();
        // Part of a ball inside, and a parabola on its side beyond.
        let cap = |r: f64| {
            let size = (self.radius * self.radius * self.radius / edge).sqrt();
            r * r / (size + (size * size - r * r).sqrt())
        };
        if r <= self.radius {
            return cap(r);
        }
        let (a, b) = ((r - edge).sqrt(), (self.radius - edge).sqrt());
        cap(self.radius) + 2.0 * edge.sqrt() * (a - b)
    }
}

impl Surface {
    /// Across the surface, of length one.
    fn across<T: Num>(&self, x: &[T; 4]) -> [T; 3] {
        let one = |n: [T; 3]| {
            let size = (n[0].square() + n[1].square() + n[2].square()).sqrt().over();
            n.map(|c| c * size)
        };
        let nil = T::of(0.0);
        match *self {
            Self::Sheet => [nil, nil, T::of(1.0)],
            Self::Tube(_) => one([x[1], x[2], nil]),
            Self::Ball(_) => one([x[1], x[2], x[3]]),
            Self::Saddle(l) => one([-x[1].times(1.0 / l), x[2].times(1.0 / l), T::of(1.0)]),
            Self::Ring(far, _) => {
                let in_part = (x[1].square() + x[2].square()).sqrt().over().times(far);
                one([x[1] - x[1] * in_part, x[2] - x[2] * in_part, x[3]])
            }
        }
    }

    pub fn normal(&self, r: V3) -> V3 {
        let [x, y, z] = self.across(&[0.0, r.x, r.y, r.z]);
        v3(x, y, z)
    }

    /// Bring a place that is close to the surface onto it.
    pub fn onto(&self, r: V3) -> V3 {
        let flat = v3(r.x, r.y, 0.0);
        match *self {
            Self::Sheet => flat,
            Self::Tube(far) => flat.normalize_or(V3::X) * far + V3::Z * r.z,
            Self::Ball(far) => r.normalize_or(V3::Z) * far,
            Self::Saddle(l) => v3(r.x, r.y, (r.x * r.x - r.y * r.y) / (2.0 * l)),
            Self::Ring(far, thick) => {
                let heart = flat.normalize_or(V3::X) * far;
                heart + (r - heart).normalize_or(V3::Z) * thick
            }
        }
    }

    /// Gauss' curvature, in 1/m². Above zero, straight lines that start side by
    /// side meet. Below zero, they part.
    pub fn curvature(&self, r: V3) -> f64 {
        match *self {
            Self::Sheet | Self::Tube(_) => 0.0,
            Self::Ball(far) => 1.0 / (far * far),
            Self::Saddle(l) => {
                let k = 1.0 + (r.x * r.x + r.y * r.y) / (l * l);
                -1.0 / (l * l * k * k)
            }
            Self::Ring(far, thick) => {
                let out = v3(r.x, r.y, 0.0).length();
                (out - far) / (thick * thick * out)
            }
        }
    }

    pub fn size(&self) -> f64 {
        match *self {
            Self::Sheet => 1.0,
            Self::Tube(a) | Self::Ball(a) | Self::Saddle(a) | Self::Ring(_, a) => a,
        }
    }
}

/// ½(−p_t² + p²), as without gravity.
fn flat<T: Num>(p: &[T; 4]) -> T {
    (p[1].square() + p[2].square() + p[3].square() - p[0].square()).times(0.5)
}

impl Space {
    /// H = ½ g^{μν} p_μ p_ν.
    pub fn energy<T: Num>(&self, x: &[T; 4], p: &[T; 4]) -> T {
        match self {
            Self::Flat => flat(p),
            Self::Hole(hole) => hole.energy(x, p),
            Self::Star(star) => star.energy(x, p),
            Self::Surface(s) => {
                let [a, b, c] = s.across(x);
                flat(p) - (a * p[1] + b * p[2] + c * p[3]).square().times(0.5)
            }
            Self::Wave { size, length } => {
                let h = ((x[0] - x[3]).times(TAU / length)).sin().times(*size);
                let one = T::of(1.0);
                // 1/(1 + h) − 1 = −h/(1 + h), which keeps its digits.
                flat(p)
                    + (p[2].square() * h * (one - h).over() - p[1].square() * h * (one + h).over()).times(0.5)
            }
        }
    }

    /// Where it goes, dx/dλ, and how its momentum changes, dp/dλ.
    pub fn flow(&self, x: &Four, p: &Four) -> (Four, Four) {
        let xs: [Dual; 4] = std::array::from_fn(|i| Dual::input(x[i], i));
        let ps: [Dual; 4] = std::array::from_fn(|i| Dual::input(p[i], i + 4));
        let d = self.energy(&xs, &ps).d;
        ([d[4], d[5], d[6], d[7]], [-d[0], -d[1], -d[2], -d[3]])
    }

    /// g^{μν}: from momenta to how things move.
    pub fn upper(&self, x: &Four) -> [Four; 4] {
        std::array::from_fn(|i| {
            let mut p = [0.0; 4];
            p[i] = 1.0;
            self.flow(x, &p).0
        })
    }

    /// g_{μν}: what clocks and rulers measure. A surface has none across itself.
    pub fn metric(&self, x: &Four) -> [Four; 4] {
        if let Self::Surface(_) = self {
            return std::array::from_fn(|i| {
                std::array::from_fn(|k| f64::from(u8::from(i == k)) * if i == 0 { -1.0 } else { 1.0 })
            });
        }
        invert(self.upper(x))
    }

    /// 1 for one with a middle at the origin that everything turns about.
    pub fn round(&self) -> bool {
        matches!(self, Self::Hole(_) | Self::Star(_))
    }

    /// Radians for each metre of own time that things swing with here, at rest.
    pub(crate) fn swing(&self, r: f64) -> f64 {
        match self {
            Self::Hole(h) => (0.5 * h.edge() / (r * r * r)).sqrt(),
            Self::Star(s) => {
                let r = r.max(s.radius);
                (0.5 * s.edge() / (r * r * r)).sqrt()
            }
            _ => 0.0,
        }
    }

    /// Metres over which it changes much, at a distance `r` from the middle.
    pub(crate) fn scale(&self, r: f64) -> f64 {
        match self {
            Self::Flat => f64::INFINITY,
            Self::Hole(_) => r,
            Self::Star(s) => r.max(0.5 * s.radius),
            Self::Surface(Surface::Sheet) => f64::INFINITY,
            Self::Surface(s) => s.size(),
            Self::Wave { length, .. } => length / TAU,
        }
    }
}

/// g(a, b) with g_{μν}.
pub fn product(g: &[Four; 4], a: &Four, b: &Four) -> f64 {
    (0..4).map(|i| (0..4).map(|k| g[i][k] * a[i] * b[k]).sum::<f64>()).sum()
}

/// Lower an index, or raise it.
pub fn through(g: &[Four; 4], a: &Four) -> Four {
    std::array::from_fn(|i| (0..4).map(|k| g[i][k] * a[k]).sum())
}

/// Gauss and Jordan's method, with the largest pivot first.
fn invert(mut a: [Four; 4]) -> [Four; 4] {
    let mut out: [Four; 4] = std::array::from_fn(|i| std::array::from_fn(|k| f64::from(u8::from(i == k))));
    for c in 0..4 {
        let best = (c..4).max_by(|&i, &k| a[i][c].abs().total_cmp(&a[k][c].abs())).unwrap_or(c);
        a.swap(c, best);
        out.swap(c, best);
        let one = 1.0 / a[c][c];
        for k in 0..4 {
            a[c][k] *= one;
            out[c][k] *= one;
        }
        for i in 0..4 {
            if i != c {
                let part = a[i][c];
                for k in 0..4 {
                    a[i][k] -= part * a[c][k];
                    out[i][k] -= part * out[c][k];
                }
            }
        }
    }
    out
}
