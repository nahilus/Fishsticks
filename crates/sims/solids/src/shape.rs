//! Solids in three dimensions: their mass, how it is spread, and the pieces of
//! surface that can touch something. See docs/engine/rigid-bodies.md.

use fs_core::math::{PI, TAU, cos, sin};
use fs_core::{V3, v3};

/// A convex solid, with its centre of mass at the origin of its own axes. Those
/// axes are the ones it can spin about steadily. Round ones stand on their y axis.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// `inner` is the radius of the hollow inside, or 0.
    Ball {
        radius: f64,
        inner: f64,
    },
    Block {
        half: V3,
    },
    /// `inner` is the radius of a hole along the axis, or 0. Nothing can go
    /// through the hole.
    Cylinder {
        radius: f64,
        inner: f64,
        half: f64,
    },
    /// Its point is up.
    Cone {
        radius: f64,
        height: f64,
    },
    /// Flat faces only. Made by `Shape::hull`.
    Hull(Hull),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hull {
    corners: Vec<V3>,
    /// Moment of inertia for each kilogram.
    inertia: V3,
    volume: f64,
}

/// A flat face, with its corners anticlockwise when seen from outside.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub normal: V3,
    pub ring: Vec<V3>,
}

/// The surface of a solid, worked out once from its shape.
#[derive(Clone, Debug)]
pub(crate) enum Surface {
    Ball(f64),
    Flat {
        corners: Vec<V3>,
        faces: Vec<Face>,
        edges: Vec<[V3; 2]>,
    },
    /// Two circles on the y axis, each a height and a radius, lower one first.
    Round([[f64; 2]; 2]),
}

#[derive(Clone, Debug)]
pub(crate) struct Form {
    pub surface: Surface,
    /// From the centre to the farthest point.
    pub reach: f64,
    /// Radius of a ball around the centre that fits inside.
    pub inside: f64,
}

impl Shape {
    pub fn ball(radius: f64) -> Self {
        Self::Ball { radius, inner: 0.0 }
    }

    /// Width, height and depth.
    pub fn block(x: f64, y: f64, z: f64) -> Self {
        Self::Block { half: v3(x, y, z) / 2.0 }
    }

    pub fn cylinder(radius: f64, length: f64) -> Self {
        Self::Cylinder { radius, inner: 0.0, half: length / 2.0 }
    }

    pub fn tube(radius: f64, inner: f64, length: f64) -> Self {
        Self::Cylinder { radius, inner, half: length / 2.0 }
    }

    pub fn cone(radius: f64, height: f64) -> Self {
        Self::Cone { radius, height }
    }

    /// Everything between these points. `None` if they lie in a plane.
    pub fn hull(points: &[V3]) -> Option<Self> {
        let size = points.iter().map(|p| p.length()).fold(0.0, f64::max);
        let faces = faces(points, 1e-9 * size);
        let (volume, centre, second) = solid_sums(&faces);
        if faces.len() < 4 || volume <= 1e-12 * size * size * size {
            return None;
        }
        // About the centre of mass, for each unit of volume.
        let c = centre;
        let mean = |i: usize, j: usize| second[i][j] / volume - c[i] * c[j];
        let trace = mean(0, 0) + mean(1, 1) + mean(2, 2);
        let mut m = [[0.0; 3]; 3];
        for (i, row) in m.iter_mut().enumerate() {
            for (j, x) in row.iter_mut().enumerate() {
                *x = if i == j { trace } else { 0.0 } - mean(i, j);
            }
        }
        let (inertia, axes) = principal(m);
        let mut corners: Vec<V3> = vec![];
        for p in faces.iter().flat_map(|f| &f.ring) {
            let p = *p - c;
            let p = v3(p.dot(axes[0]), p.dot(axes[1]), p.dot(axes[2]));
            if !corners.iter().any(|q| (*q - p).length() < 1e-9 * size) {
                corners.push(p);
            }
        }
        Some(Self::Hull(Hull { corners, inertia, volume }))
    }

    /// A pyramid with four equal faces.
    pub fn tetrahedron(reach: f64) -> Self {
        let r = reach / 3.0_f64.sqrt();
        Self::hull(&[v3(r, r, r), v3(r, -r, -r), v3(-r, r, -r), v3(-r, -r, r)]).expect("it has a volume")
    }

    /// A wedge: a block of this width, height and depth cut from edge to edge,
    /// so that its slope rises along x.
    pub fn wedge(x: f64, y: f64, z: f64) -> Self {
        let (z, o) = (z / 2.0, 0.0);
        Self::hull(&[v3(o, o, z), v3(o, o, -z), v3(x, o, z), v3(x, o, -z), v3(x, y, z), v3(x, y, -z)])
            .expect("it has a volume")
    }

    pub fn volume(&self) -> f64 {
        match self {
            Self::Ball { radius: r, inner: i } => 4.0 / 3.0 * PI * (r * r * r - i * i * i),
            Self::Block { half } => 8.0 * half.x * half.y * half.z,
            Self::Cylinder { radius: r, inner: i, half } => TAU * half * (r * r - i * i),
            Self::Cone { radius, height } => PI * radius * radius * height / 3.0,
            Self::Hull(h) => h.volume,
        }
    }

    /// Moments of inertia about the solid's own x, y and z axes.
    pub fn inertia(&self, mass: f64) -> V3 {
        let round = |along: f64, across: f64| v3(across, along, across) * mass;
        match *self {
            Self::Ball { radius: r, inner: i } if i >= r => V3::splat(2.0 / 3.0 * mass * r * r),
            Self::Ball { radius: r, inner: i } => {
                let (r3, i3) = (r * r * r, i * i * i);
                V3::splat(0.4 * mass * (r3 * r * r - i3 * i * i) / (r3 - i3))
            }
            Self::Block { half: h } => {
                let (x, y, z) = (h.x * h.x, h.y * h.y, h.z * h.z);
                v3(y + z, z + x, x + y) * (mass / 3.0)
            }
            Self::Cylinder { radius: r, inner: i, half } => {
                let s = r * r + i * i;
                round(s / 2.0, s / 4.0 + half * half / 3.0)
            }
            Self::Cone { radius: r, height: h } => round(0.3 * r * r, 0.15 * r * r + 0.0375 * h * h),
            Self::Hull(ref h) => h.inertia * mass,
        }
    }

    /// Flat faces, for shapes that have only those.
    pub fn faces(&self) -> Vec<Face> {
        match self {
            Self::Block { half: h } => {
                let mut out = vec![];
                for axis in 0..3 {
                    for sign in [1.0, -1.0] {
                        let mut normal = V3::ZERO;
                        normal[axis] = sign;
                        let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
                        let corner = |a: f64, b: f64| {
                            let mut c = V3::ZERO;
                            (c[axis], c[i], c[j]) = (sign * h[axis], a * h[i], sign * b * h[j]);
                            c
                        };
                        let ring = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
                        out.push(Face { normal, ring: ring.map(|(a, b)| corner(a, b)).to_vec() });
                    }
                }
                out
            }
            Self::Hull(h) => faces(&h.corners, 1e-9 * self.reach()),
            _ => vec![],
        }
    }

    /// The circles of a round solid: height on the y axis and radius, the lower
    /// one first.
    pub fn circles(&self) -> Option<[[f64; 2]; 2]> {
        match *self {
            Self::Cylinder { radius, half, .. } => Some([[-half, radius], [half, radius]]),
            Self::Cone { radius, height } => Some([[-0.25 * height, radius], [0.75 * height, 0.0]]),
            _ => None,
        }
    }

    pub fn reach(&self) -> f64 {
        match self {
            Self::Ball { radius, .. } => *radius,
            Self::Block { half } => half.length(),
            Self::Hull(h) => h.corners.iter().map(|c| c.length()).fold(0.0, f64::max),
            _ => {
                self.circles().unwrap().iter().map(|c| (c[0] * c[0] + c[1] * c[1]).sqrt()).fold(0.0, f64::max)
            }
        }
    }

    /// The same solid, longer by these factors along its own axes. Round things
    /// stay round, so the larger factor counts for x and z.
    pub fn scaled(&self, by: V3) -> Self {
        let wide = if (by.x - 1.0).abs() > (by.z - 1.0).abs() { by.x } else { by.z };
        match self {
            Self::Ball { radius, inner } => {
                let all = [by.x, by.y, by.z];
                let k = all.into_iter().max_by(|a, b| (a - 1.0).abs().total_cmp(&(b - 1.0).abs())).unwrap();
                Self::Ball { radius: radius * k, inner: inner * k }
            }
            Self::Block { half } => Self::Block { half: *half * by },
            Self::Cylinder { radius, inner, half } => {
                Self::Cylinder { radius: radius * wide, inner: inner * wide, half: half * by.y }
            }
            Self::Cone { radius, height } => Self::Cone { radius: radius * wide, height: height * by.y },
            Self::Hull(h) => {
                // Its steady axes would change with its proportions, so it keeps them.
                let k = [by.x, by.y, by.z].into_iter().fold(1.0, |k, b| if b == 1.0 { k } else { b });
                Self::Hull(Hull {
                    corners: h.corners.iter().map(|c| *c * k).collect(),
                    inertia: h.inertia * k * k,
                    volume: h.volume * k * k * k,
                })
            }
        }
    }

    /// Half the size along its own axes.
    pub fn extent(&self) -> V3 {
        match self {
            Self::Ball { radius, .. } => V3::splat(*radius),
            Self::Block { half } => *half,
            Self::Cylinder { radius, half, .. } => v3(*radius, *half, *radius),
            Self::Cone { radius, height } => v3(*radius, height / 2.0, *radius),
            Self::Hull(h) => h.corners.iter().fold(V3::ZERO, |m, c| m.max(c.abs())),
        }
    }

    pub(crate) fn form(&self) -> Form {
        let reach = self.reach();
        if let Self::Ball { radius, .. } = *self {
            return Form { surface: Surface::Ball(radius), reach, inside: radius };
        }
        if let Some([low, high]) = self.circles() {
            // From the axis at the centre to the slanting side.
            let slope = v3(high[1] - low[1], high[0] - low[0], 0.0);
            let side = (low[1] * slope.y - low[0] * slope.x) / slope.length();
            let inside = side.min(-low[0]).min(high[0]);
            return Form { surface: Surface::Round([low, high]), reach, inside };
        }
        let faces = self.faces();
        let inside = faces.iter().map(|f| f.normal.dot(f.ring[0])).fold(f64::INFINITY, f64::min);
        let (mut corners, mut edges): (Vec<V3>, Vec<[V3; 2]>) = (vec![], vec![]);
        for f in &faces {
            for (i, &a) in f.ring.iter().enumerate() {
                let b = f.ring[(i + 1) % f.ring.len()];
                if !corners.contains(&a) {
                    corners.push(a);
                }
                if !edges.contains(&[b, a]) {
                    edges.push([a, b]);
                }
            }
        }
        Form { surface: Surface::Flat { corners, faces, edges }, reach, inside }
    }
}

/// The faces of the smallest convex solid around some points.
fn faces(points: &[V3], near: f64) -> Vec<Face> {
    let mut out: Vec<Face> = vec![];
    let n = points.len();
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                let (a, b, c) = (points[i], points[j], points[k]);
                let normal = (b - a).cross(c - a);
                if normal.length() <= near * near {
                    continue;
                }
                let mut normal = normal.normalize();
                let sides = points.iter().map(|p| (*p - a).dot(normal));
                let (low, high) = sides.fold((0.0_f64, 0.0_f64), |(l, h), s| (l.min(s), h.max(s)));
                if low < -near && high > near {
                    continue;
                }
                if high > near {
                    normal = -normal;
                }
                if out.iter().any(|f| f.normal.dot(normal) > 1.0 - 1e-12) {
                    continue;
                }
                let on: Vec<V3> =
                    points.iter().copied().filter(|p| (*p - a).dot(normal).abs() <= near).collect();
                out.push(Face { normal, ring: ring(on, normal, near) });
            }
        }
    }
    out
}

/// The outline of points in a plane, anticlockwise around the normal.
fn ring(points: Vec<V3>, normal: V3, near: f64) -> Vec<V3> {
    let u = normal.any_orthonormal_vector();
    let v = normal.cross(u);
    // Start at an end, and always take the one that leaves all others to the left.
    let first = (0..points.len())
        .max_by(|&a, &b| {
            let key = |i: usize| (points[i].dot(u), points[i].dot(v));
            key(a).partial_cmp(&key(b)).unwrap()
        })
        .unwrap();
    let (mut out, mut at) = (vec![points[first]], first);
    loop {
        let mut next = usize::MAX;
        for i in 0..points.len() {
            let to = points[i] - points[at];
            if to.length() <= near {
                continue;
            }
            if next == usize::MAX {
                next = i;
                continue;
            }
            let best = points[next] - points[at];
            let side = best.cross(to).dot(normal) / best.length();
            if side < -near || (side <= near && to.length() > best.length()) {
                next = i;
            }
        }
        if next == usize::MAX || next == first || out.len() > points.len() {
            return out;
        }
        out.push(points[next]);
        at = next;
    }
}

/// Volume, centre, and ∫ xᵢxⱼ dV, summed over pyramids from the origin.
fn solid_sums(faces: &[Face]) -> (f64, V3, [[f64; 3]; 3]) {
    let (mut volume, mut first, mut second) = (0.0, V3::ZERO, [[0.0; 3]; 3]);
    for f in faces {
        for w in f.ring[1..].windows(2) {
            let (a, b, c) = (f.ring[0], w[0], w[1]);
            let v = a.dot(b.cross(c)) / 6.0;
            let sum = a + b + c;
            volume += v;
            first += sum * (v / 4.0);
            for (i, row) in second.iter_mut().enumerate() {
                for (j, x) in row.iter_mut().enumerate() {
                    *x += v / 20.0 * (a[i] * a[j] + b[i] * b[j] + c[i] * c[j] + sum[i] * sum[j]);
                }
            }
        }
    }
    (volume, first / volume, second)
}

/// The axes about which a solid spins steadily, and its moments about them
/// (Jacobi's method).
fn principal(mut m: [[f64; 3]; 3]) -> (V3, [V3; 3]) {
    let mut axes = [V3::X, V3::Y, V3::Z];
    let size = m[0][0].abs() + m[1][1].abs() + m[2][2].abs();
    for _ in 0..30 {
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            // Rounding alone must not turn something that is already straight.
            if m[p][q].abs() < 1e-14 * size {
                continue;
            }
            let theta = (m[q][q] - m[p][p]) / (2.0 * m[p][q]);
            let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
            let c = 1.0 / (t * t + 1.0).sqrt();
            let s = t * c;
            for row in &mut m {
                (row[p], row[q]) = (c * row[p] - s * row[q], s * row[p] + c * row[q]);
            }
            let (a, b) = (m[p], m[q]);
            for k in 0..3 {
                (m[p][k], m[q][k]) = (c * a[k] - s * b[k], s * a[k] + c * b[k]);
            }
            let (a, b) = (axes[p], axes[q]);
            (axes[p], axes[q]) = (a * c - b * s, a * s + b * c);
        }
    }
    axes[2] = axes[0].cross(axes[1]);
    (v3(m[0][0], m[1][1], m[2][2]), axes)
}

/// Points evenly round a circle on the y axis.
pub(crate) fn around(height: f64, radius: f64, from: f64, n: usize) -> impl Iterator<Item = V3> {
    (0..n).map(move |i| {
        let t = from + TAU * i as f64 / n as f64;
        v3(radius * cos(t), height, radius * sin(t))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hull_of_a_block_is_the_block() {
        let half = v3(0.5, 1.0, 1.5);
        let mut corners = vec![v3(3.1, 1.0, -2.0)];
        for i in 0..8 {
            let s = |b: usize| if i & b == 0 { -1.0 } else { 1.0 };
            corners.push(v3(s(1), s(2), s(4)) * half + v3(3.0, 1.0, -2.0));
        }
        let h = Shape::hull(&corners).unwrap();
        let b = Shape::Block { half };
        assert_eq!(h.faces().len(), 6);
        assert!(h.faces().iter().all(|f| f.ring.len() == 4));
        assert!((h.volume() - b.volume()).abs() < 1e-12);
        let mut got = h.inertia(2.0).to_array();
        let mut want = b.inertia(2.0).to_array();
        got.sort_by(f64::total_cmp);
        want.sort_by(f64::total_cmp);
        assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-12));
    }

    /// Every formula against a sum over many small pieces.
    #[test]
    fn inertia_matches_a_direct_sum() {
        let shapes = [
            Shape::Ball { radius: 0.7, inner: 0.4 },
            Shape::block(0.4, 1.0, 0.7),
            Shape::tube(0.6, 0.3, 0.8),
            Shape::cone(0.5, 1.1),
            Shape::tetrahedron(0.8),
            Shape::wedge(1.0, 0.6, 0.5),
        ];
        for s in shapes {
            let n = 90;
            let r = s.reach();
            let faces = s.faces();
            let inside = |p: V3| match s {
                Shape::Ball { radius, inner } => (inner..radius).contains(&p.length()),
                Shape::Cylinder { radius, inner, half } => {
                    p.y.abs() < half && (inner..radius).contains(&(p.x * p.x + p.z * p.z).sqrt())
                }
                Shape::Cone { radius, height } => {
                    let up = p.y / height + 0.25;
                    up > 0.0 && (p.x * p.x + p.z * p.z).sqrt() < radius * (1.0 - up)
                }
                _ => faces.iter().all(|f| f.normal.dot(p - f.ring[0]) < 0.0),
            };
            let (mut count, mut first, mut second) = (0.0, V3::ZERO, V3::ZERO);
            for i in 0..n * n * n {
                let at = |i: usize| ((i % n) as f64 + 0.5) / n as f64 * 2.0 * r - r;
                let p = v3(at(i), at(i / n), at(i / n / n));
                if inside(p) {
                    count += 1.0;
                    first += p;
                    second += V3::splat(p.length_squared()) - p * p;
                }
            }
            assert!((first / count).length() < 5e-3 * r, "{s:?}: centre {}", first / count);
            let (got, want) = (second / count, s.inertia(1.0));
            assert!((got - want).length() < 0.02 * want.length(), "{s:?}: {got} {want}");
            let cell = 2.0 * r / n as f64;
            assert!((count * cell * cell * cell / s.volume() - 1.0).abs() < 0.02, "{s:?}");
        }
    }

    #[test]
    fn nothing_sticks_out_of_the_inside_ball() {
        assert!((Shape::block(1.0, 0.2, 2.0).form().inside - 0.1).abs() < 1e-15);
        let cone = Shape::cone(3.0, 4.0).form().inside;
        // Height 1 of 4 up, the side is 2.25 across at 3/5 of a right angle.
        assert!((cone - 1.0).abs() < 1e-12, "{cone}");
    }
}
