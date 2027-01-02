//! Exact fields of simple shapes, each measured by an observer at rest with the
//! shape, whose axis is z. Results are divided by k_e or μ₀/4π, so that they
//! depend on geometry alone. Book sections 22.4, 23.2, 24.5, 29.1 and 29.4.

use crate::elliptic::cel;
use crate::quadrature::{gauss, sphere};
use fs_core::math::{PI, TAU, cos, ln, sin};
use fs_core::{V3, v3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    /// Charge spread evenly through a ball.
    Ball {
        radius: f64,
    },
    /// Charge spread evenly over a sphere.
    Shell {
        radius: f64,
    },
    Ring {
        radius: f64,
    },
    Rod {
        half: f64,
    },
    /// Straight and without end: charge or current per length.
    Line,
    /// A straight wire that ends on two points, which its current charges.
    Gap {
        half: f64,
    },
    /// Current that circles a cylinder in a thin even layer. A bar magnet that
    /// is magnetised evenly makes the same field (section 29.6).
    Coil {
        radius: f64,
        half: f64,
    },
}

/// What a shape does at one point, per unit of charge and of current.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Unit {
    /// E and V per charge.
    pub e: V3,
    pub v: f64,
    /// B and the vector potential A per current. For a coil, per ampere-turn.
    pub b: V3,
    pub a: V3,
}

/// A piece of a shape: its place, its share of the charge, and its length along
/// the current for one ampere-turn.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub at: V3,
    pub charge: f64,
    pub run: V3,
}

impl Shape {
    pub fn unit(&self, r: V3) -> Unit {
        match *self {
            Self::Ball { radius } => {
                let d = r.length();
                if d >= radius {
                    point(r)
                } else {
                    let cube = radius * radius * radius;
                    let v = (3.0 * radius * radius - d * d) / (2.0 * cube);
                    Unit { e: r / cube, v, ..Unit::default() }
                }
            }
            Self::Shell { radius } if r.length() < radius => Unit { v: 1.0 / radius, ..Unit::default() },
            Self::Shell { .. } => point(r),
            Self::Ring { radius } => ring(radius, r),
            Self::Rod { half } => {
                let (v, e) = rod(half, r);
                Unit { e: e / (2.0 * half), v: v / (2.0 * half), ..Unit::default() }
            }
            Self::Line => {
                let flat = v3(r.x, r.y, 0.0);
                let d2 = flat.length_squared();
                if d2 == 0.0 {
                    return Unit::default();
                }
                // Potentials are measured from one metre away.
                let log = -ln(d2);
                Unit { e: flat * (2.0 / d2), v: log, b: V3::Z.cross(flat) * (2.0 / d2), a: V3::Z * log }
            }
            Self::Gap { half } => {
                let (log, slope) = rod(half, r);
                let (to, from) = (point(r - V3::Z * half), point(r + V3::Z * half));
                // Of the slope of A only the part across the wire makes B.
                Unit { e: to.e - from.e, v: to.v - from.v, b: V3::Z.cross(slope), a: V3::Z * log }
            }
            Self::Coil { radius, half } => {
                Unit { b: coil_b(radius, half, r), a: coil_a(radius, half, r), ..Unit::default() }
            }
        }
    }

    /// Pieces to add a force, a flux or a torque over. `n` sets how many.
    pub fn pieces(&self, n: usize) -> Vec<Piece> {
        let still = |at, charge| Piece { at, charge, run: V3::ZERO };
        match *self {
            // The mean of an outside field over a sphere is its value at the
            // middle, because outside its sources it has no divergence or curl.
            Self::Ball { .. } => vec![still(V3::ZERO, 1.0)],
            Self::Shell { radius } => {
                let part = 1.0 / (4.0 * PI);
                sphere(n / 2 + 1).into_iter().map(|(d, w)| still(d * radius, w * part)).collect()
            }
            Self::Ring { radius } => {
                let part = 1.0 / (4 * n) as f64;
                (0..4 * n).map(|i| still(around(radius, i, 4 * n), part)).collect()
            }
            Self::Rod { half } => {
                gauss(2 * n).into_iter().map(|(x, w)| still(V3::Z * (x * half), w / 2.0)).collect()
            }
            // The force on something without end is without end.
            Self::Line => vec![],
            Self::Gap { half } => {
                let run = |(x, w)| Piece { at: V3::Z * (x * half), charge: 0.0, run: V3::Z * (w * half) };
                let mut all: Vec<_> = gauss(2 * n).into_iter().map(run).collect();
                all.extend([still(V3::Z * half, 1.0), still(V3::Z * -half, -1.0)]);
                all
            }
            Self::Coil { radius, half } => {
                let round = 4 * n;
                let mut all = Vec::with_capacity(round * n);
                for (x, w) in gauss(along(radius, half, n)) {
                    all.extend(
                        (0..round).map(|i| wound(around(radius, i, round), x * half, w / round as f64)),
                    );
                }
                all
            }
        }
    }

    /// One piece for each height of a coil, standing for the whole way round. This
    /// is enough where everything is the same all around the axis.
    pub fn heights(&self, n: usize) -> Vec<Piece> {
        let Self::Coil { radius, half } = *self else { return vec![] };
        gauss(2 * along(radius, half, n))
            .into_iter()
            .map(|(x, w)| wound(V3::X * radius, x * half, w))
            .collect()
    }

    /// Distance from the middle that holds all of it, or 0 for one without end.
    pub fn reach(&self) -> f64 {
        match *self {
            Self::Ball { radius } | Self::Shell { radius } | Self::Ring { radius } => radius,
            Self::Rod { half } | Self::Gap { half } => half,
            Self::Line => 0.0,
            Self::Coil { radius, half } => (radius * radius + half * half).sqrt(),
        }
    }
}

/// How many heights a coil is cut into. A long one needs more.
fn along(radius: f64, half: f64, n: usize) -> usize {
    ((n as f64 * (0.25 + 0.5 * half / radius)).ceil() as usize).clamp(2, 4 * n)
}

/// The part `w` of 2 of the winding, at `side` from the axis and this height.
fn wound(side: V3, height: f64, w: f64) -> Piece {
    Piece { at: side + V3::Z * height, charge: 0.0, run: V3::Z.cross(side) * (TAU * w / 2.0) }
}

fn around(radius: f64, i: usize, n: usize) -> V3 {
    let t = TAU * (i as f64 + 0.5) / n as f64;
    v3(radius * cos(t), radius * sin(t), 0.0)
}

fn point(r: V3) -> Unit {
    let d = r.length();
    // Nothing pushes itself.
    if d == 0.0 { Unit::default() } else { Unit { e: r / (d * d * d), v: 1.0 / d, ..Unit::default() } }
}

/// ∫dz/|r − z| along the rod, and minus its gradient.
fn rod(half: f64, r: V3) -> (f64, V3) {
    let (below, above) = (r.z + half, r.z - half);
    let flat = v3(r.x, r.y, 0.0);
    let d2 = flat.length_squared();
    let (far, near) = ((d2 + below * below).sqrt(), (d2 + above * above).sqrt());
    if far + near <= 2.0 * half {
        return (0.0, V3::ZERO);
    }
    // Written for the end the point is beyond, so that nothing cancels.
    let log = ln((far + near + 2.0 * half) / (far + near - 2.0 * half));
    let pull = if d2 == 0.0 {
        0.0
    } else if below * above > 0.0 {
        // below/far − above/near with the common part taken out.
        let (b, a) = (below * below, above * above);
        let sum = below / far + above / near;
        (b * near * near - a * far * far) / (far * far * near * near) / sum / d2
    } else {
        (below / far - above / near) / d2
    };
    (log, flat * pull + V3::Z * (1.0 / near - 1.0 / far))
}

/// Split into the distance from the axis and the direction away from it.
fn polar(r: V3) -> (f64, V3) {
    let rho = r.x * r.x + r.y * r.y;
    if rho == 0.0 { (0.0, V3::X) } else { (rho.sqrt(), v3(r.x, r.y, 0.0) / rho.sqrt()) }
}

fn ring(a: f64, r: V3) -> Unit {
    let (rho, out) = polar(r);
    let far2 = (a + rho) * (a + rho) + r.z * r.z;
    let k2 = ((a - rho) * (a - rho) + r.z * r.z) / far2;
    if k2 == 0.0 {
        return Unit::default();
    }
    let (far, k) = (far2.sqrt(), k2.sqrt());
    let scale = 2.0 / (PI * far2 * far);
    let e = out * (scale * cel(k, k2, rho + a, rho - a)) + V3::Z * (scale * r.z * cel(k, k2, 1.0, 1.0));
    Unit { e, v: 2.0 / (PI * far) * cel(k, 1.0, 1.0, 1.0), ..Unit::default() }
}

/// Derby and Olbert's form for a cylinder of current, per ampere-turn.
fn coil_b(a: f64, half: f64, r: V3) -> V3 {
    let (mut rho, out) = polar(r);
    if rho == a {
        rho = a * (1.0 + 1e-12);
    }
    let g = (a - rho) / (a + rho);
    let end = |z: f64| {
        let far2 = z * z + (rho + a) * (rho + a);
        let k = ((z * z + (rho - a) * (rho - a)) / far2).sqrt();
        let far = far2.sqrt();
        (a / far * cel(k, 1.0, 1.0, -1.0), z / far * cel(k, g * g, 1.0, g))
    };
    let (top, bottom) = (end(r.z + half), end(r.z - half));
    // (μ₀/4π) · 4 · (turns per length)
    let scale = 4.0 / (2.0 * half);
    out * (scale * (top.0 - bottom.0)) + V3::Z * (scale * a / (a + rho) * (top.1 - bottom.1))
}

/// The vector potential of the same coil. It circles the axis.
fn coil_a(a: f64, half: f64, r: V3) -> V3 {
    let (rho, out) = polar(r);
    if rho == 0.0 {
        return V3::ZERO;
    }
    // A = a²ρ/(2b) · [ζ ∮ sin²φ/(q²R) dφ] between the two ends, with
    // q² = ρ² + a² − 2aρ cos φ and R² = q² + ζ².
    let m = 4.0 * a * rho / ((a + rho) * (a + rho));
    let end = |z: f64| {
        if m < 0.6 {
            // Far from the winding the integrand is smooth, and equal steps
            // around the circle converge to rounding.
            let n = 64;
            let sum: f64 = (0..n)
                .map(|i| {
                    let t = PI * (f64::from(i) + 0.5) / f64::from(n);
                    let q2 = rho * rho + a * a - 2.0 * a * rho * cos(t);
                    sin(t) * sin(t) / (q2 * (q2 + z * z).sqrt())
                })
                .sum();
            return z * sum * TAU / f64::from(n);
        }
        let g = ((a - rho) / (a + rho)).abs().max(1e-150);
        let p = g * g;
        let far2 = z * z + (rho + a) * (rho + a);
        let k = ((z * z + (rho - a) * (rho - a)) / far2).sqrt().max(1e-150);
        // sin²cos²/(cos² + p sin²) = sin²/m + p/m² − (p/m²)/(cos² + p sin²)
        let rest = p / (m * m);
        let whole = cel(k, 1.0, rest, rest + 1.0 / m) - rest * cel(k, p, 1.0, 1.0);
        z * 16.0 * whole / ((a + rho) * (a + rho) * far2.sqrt())
    };
    let size = a * a * rho / (2.0 * half) * (end(r.z + half) - end(r.z - half));
    V3::Z.cross(out) * size
}

/// Self-inductance of a coil of one turn spread along its length, over μ₀/4π.
/// Lorenz's formula. Multiply by the number of turns squared.
pub fn inductance(a: f64, half: f64) -> f64 {
    let l = 2.0 * half;
    let far = (4.0 * a * a + l * l).sqrt();
    let (k, kc) = (2.0 * a / far, l / far);
    let (first, second) = (cel(kc, 1.0, 1.0, 1.0), cel(kc, 1.0, 1.0, kc * kc));
    let sum = ((2.0 * k * k - 1.0) * second + kc * kc * first) / (k * k * k) - 1.0;
    4.0 * PI * 8.0 / 3.0 * a * a * a / (l * l) * sum
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPES: [Shape; 7] = [
        Shape::Ball { radius: 0.7 },
        Shape::Shell { radius: 0.7 },
        Shape::Ring { radius: 0.8 },
        Shape::Rod { half: 0.9 },
        Shape::Line,
        Shape::Gap { half: 0.6 },
        Shape::Coil { radius: 0.6, half: 0.4 },
    ];

    fn places() -> Vec<V3> {
        let mut r = fs_core::Random::new(5);
        let mut all: Vec<V3> =
            (0..60).map(|_| v3(r.range(-2.0, 2.0), r.range(-2.0, 2.0), r.range(-2.0, 2.0))).collect();
        all.extend([v3(0.01, 0.0, 0.2), v3(0.0, 0.05, 1.5), v3(0.2, 0.1, -0.1), v3(30.0, -20.0, 10.0)]);
        all
    }

    fn slope(f: impl Fn(V3) -> f64, r: V3) -> V3 {
        let h = 1e-3 * r.length().max(0.1);
        let along = |d: V3| {
            (8.0 * (f(r + d * h) - f(r - d * h)) - (f(r + d * (2.0 * h)) - f(r - d * (2.0 * h)))) / (12.0 * h)
        };
        v3(along(V3::X), along(V3::Y), along(V3::Z))
    }

    #[test]
    fn e_is_minus_the_slope_of_v_and_b_is_the_curl_of_a() {
        for s in SHAPES {
            for r in places() {
                let u = s.unit(r);
                let size = u.e.length() + u.b.length();
                let from_v = -slope(|p| s.unit(p).v, r);
                let row = |i: usize| slope(|p| s.unit(p).a[i], r);
                let (x, y, z) = (row(0), row(1), row(2));
                let curl = v3(z.y - y.z, x.z - z.x, y.x - x.y);
                let near = 1e-5 * size + 1e-9;
                assert!((from_v - u.e).length() < near, "{s:?} at {r}: {from_v} {}", u.e);
                assert!((curl - u.b).length() < near, "{s:?} at {r}: {curl} {}", u.b);
            }
        }
    }

    #[test]
    fn fields_are_sums_over_the_pieces() {
        for s in SHAPES {
            if matches!(s, Shape::Line | Shape::Ball { .. }) {
                continue;
            }
            for r in places().into_iter().filter(|r| r.length() > 1.6) {
                let (mut e, mut b) = (V3::ZERO, V3::ZERO);
                for p in s.pieces(24) {
                    let d = r - p.at;
                    let cube = d.length() * d.length_squared();
                    e += d * (p.charge / cube);
                    b += p.run.cross(d) / cube;
                }
                let u = s.unit(r);
                let near = 1e-9 * (u.e.length() + u.b.length() + 1e-6);
                assert!((e - u.e).length() < near && (b - u.b).length() < near, "{s:?} at {r}");
            }
        }
    }

    #[test]
    fn a_long_coil_has_the_field_and_inductance_of_the_book() {
        let s = Shape::Coil { radius: 0.01, half: 50.0 };
        // Eq. 29.17 and 31.4, with μ₀ = 4π here.
        assert!((s.unit(V3::ZERO).b.z / (4.0 * PI / 100.0) - 1.0).abs() < 1e-7);
        let ideal = 4.0 * PI * PI * 1e-4 / 100.0;
        assert!((inductance(0.01, 50.0) / ideal - 1.0).abs() < 1e-3);
    }

    #[test]
    fn inductance_is_the_flux_a_coil_sends_through_itself() {
        for (a, half) in [(1.0, 0.5), (0.3, 1.0)] {
            let s = Shape::Coil { radius: a, half };
            let flux = |n: usize| -> f64 {
                gauss(n).iter().map(|&(x, w)| w / 2.0 * TAU * a * s.unit(v3(a, 0.0, x * half)).a.y).sum()
            };
            assert!(
                (flux(200) / inductance(a, half) - 1.0).abs() < 1e-5,
                "{} {}",
                flux(200),
                inductance(a, half)
            );
        }
    }
}
