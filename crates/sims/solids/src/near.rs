//! How far apart two convex solids are, and in which direction. Works for flat
//! faces, edges and round sides alike.
//!
//! The gap along a direction n is the least of n·x over one solid less the most
//! over the other. The gap between the solids is the largest over all n. Where
//! they are apart, that n joins their nearest points, which are found by building
//! a simplex in the space of differences (Gilbert, Johnson and Keerthi). Solids
//! that touch have no such line, so one of them is first moved away.

use crate::shape::{Form, Surface};
use fs_core::{V3, v3};
use glam::DMat3;

/// A solid somewhere.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placed<'a> {
    pub form: &'a Form,
    pub at: V3,
    pub turn: DMat3,
}

/// Other directions to start from when solids are found to overlap.
const STARTS: usize = 6;
/// Solids count as touching within this fraction of their size.
pub(crate) const TOUCH: f64 = 1e-9;

/// Cosine of the angle within which a face counts as facing something.
pub(crate) const FACING: f64 = 0.995;

impl Placed<'_> {
    pub fn local(&self, r: V3) -> V3 {
        self.turn.transpose() * (r - self.at)
    }

    pub fn world(&self, r: V3) -> V3 {
        self.at + self.turn * r
    }

    /// Radius of the skin around the solid's core. Only balls have one.
    fn skin(&self) -> f64 {
        if let Surface::Ball(r) = self.form.surface { r } else { 0.0 }
    }

    /// The farthest point of the core along `n`, relative to the centre.
    fn farthest(&self, n: V3) -> V3 {
        let d = self.turn.transpose() * n;
        let local = match &self.form.surface {
            Surface::Ball(_) => return V3::ZERO,
            Surface::Flat { corners, .. } => {
                let mut best = (f64::NEG_INFINITY, V3::ZERO);
                for &c in corners {
                    let far = c.dot(d);
                    if far > best.0 {
                        best = (far, c);
                    }
                }
                best.1
            }
            Surface::Round([low, high]) => {
                let out = v3(d.x, 0.0, d.z).normalize_or(V3::X);
                let end = |c: &[f64; 2]| out * c[1] + V3::Y * c[0];
                let (a, b) = (end(low), end(high));
                if a.dot(d) >= b.dot(d) { a } else { b }
            }
        };
        self.turn * local
    }

    /// How far it reaches from its centre along `n`.
    pub fn reach_along(&self, n: V3) -> f64 {
        self.farthest(n).dot(n) + self.skin()
    }

    /// Directions its surface faces around `n`: of a flat face, or of a slanting
    /// side.
    fn facing(&self, n: V3, mut found: impl FnMut(V3)) {
        match &self.form.surface {
            Surface::Ball(_) => {}
            Surface::Flat { faces, .. } => {
                for f in faces {
                    let normal = self.turn * f.normal;
                    if normal.dot(n) > FACING {
                        found(normal);
                    }
                }
            }
            Surface::Round([low, high]) => {
                let axis = self.turn.y_axis;
                let along = axis.dot(n);
                if along < -FACING {
                    found(-axis);
                } else if along > FACING && high[1] > 0.0 {
                    found(axis);
                } else if let Some(out) = (n - axis * along).try_normalize() {
                    let side = (out * (high[0] - low[0]) + axis * (low[1] - high[1])).normalize();
                    if side.dot(n) > FACING {
                        found(side);
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Near {
    /// From the first solid to the second.
    pub normal: V3,
    /// Negative where they overlap.
    pub gap: f64,
    /// The point of each that is nearest to the other.
    pub points: [V3; 2],
}

/// The gap along one direction.
pub(crate) fn along(a: &Placed, b: &Placed, n: V3) -> f64 {
    (b.at - a.at).dot(n) + b.farthest(-n).dot(n) - a.farthest(n).dot(n) - a.skin() - b.skin()
}

pub(crate) fn near(a: &Placed, b: &Placed) -> Near {
    near_from(a, b, V3::ZERO)
}

/// The same, starting from a way that was right a moment ago. Zero if there is
/// none.
pub(crate) fn near_from(a: &Placed, b: &Placed, way: V3) -> Near {
    let size = a.form.inside.max(b.form.inside).min(a.form.reach).min(b.form.reach);
    let skin = a.skin() + b.skin();
    let apart = b.at - a.at;
    if let Some(found) = simplex(a, b, V3::ZERO)
        && found.0.length() > 1e-2 * size
    {
        return finish(a, b, found.0.normalize(), found.1);
    }
    // Touching or overlapping. Start from the best simple direction, and move
    // the second solid away along it before looking.
    let mut starts: Vec<(f64, V3)> = vec![];
    let mut offer = |n: V3| starts.push((along(a, b, n) + skin, n));
    if way != V3::ZERO {
        offer(way);
    }
    offer(apart.normalize_or(V3::Y));
    for (solid, sign) in [(a, 1.0), (b, -1.0)] {
        match &solid.form.surface {
            Surface::Ball(_) => {}
            Surface::Flat { faces, .. } => faces.iter().for_each(|f| offer(solid.turn * f.normal * sign)),
            Surface::Round([low, high]) => {
                let axis = solid.turn.y_axis;
                offer(-axis * sign);
                offer(axis * sign);
                // Its side, where it faces the other one.
                let to = apart * sign;
                if let Some(out) = (to - axis * axis.dot(to)).try_normalize() {
                    offer((out * (high[0] - low[0]) + axis * (low[1] - high[1])).normalize() * sign);
                }
            }
        }
    }
    // With nothing to go by, overlapping edges need a look of their own.
    if way == V3::ZERO
        && let (Surface::Flat { edges: e, .. }, Surface::Flat { edges: f, .. }) =
            (&a.form.surface, &b.form.surface)
    {
        for e in e {
            let d = a.turn * (e[1] - e[0]);
            for f in f {
                if let Some(n) = d.cross(b.turn * (f[1] - f[0])).try_normalize() {
                    offer(n);
                    offer(-n);
                }
            }
        }
    }
    starts.sort_by(|x, y| y.0.total_cmp(&x.0));
    let mut best = search(a, b, starts[0].1, size);
    // Solids that overlap have several ways out, and the search ends at the one
    // that is nearest to its start.
    if way == V3::ZERO && best.gap + skin < -1e-7 * size {
        for start in starts.iter().skip(1).take(STARTS) {
            let other = search(a, b, start.1, size);
            if other.gap > best.gap {
                best = other;
            }
        }
    }
    best
}

/// Turn a direction until the gap along it grows no more.
fn search(a: &Placed, b: &Placed, mut n: V3, size: f64) -> Near {
    let skin = a.skin() + b.skin();
    let mut points = [a.at, b.at];
    for _ in 0..8 {
        let mut last = along(a, b, n);
        for _ in 0..40 {
            let far = (2.0 * -(along(a, b, n) + skin)).max(0.0) + 0.002 * size;
            let Some((v, at)) = simplex(a, b, n * far) else { break };
            let next = v.normalize();
            points = at;
            // Near the best direction the gap hardly changes, so once it stops
            // growing the direction is as good as it gets.
            let now = along(a, b, next);
            if now > last {
                n = next;
            }
            if now <= last + 1e-14 * size {
                break;
            }
            last = now;
        }
        // No small change of direction does better now, but a large one may.
        // Moving only just far enough shows it.
        let gap = along(a, b, n) + skin;
        if gap > -1e-7 * size {
            break;
        }
        let Some((v, _)) = simplex(a, b, n * (-1.01 * gap)) else { break };
        let other = v.normalize();
        if along(a, b, other) + skin <= 0.9 * gap {
            break;
        }
        n = other;
    }
    finish(a, b, n, points)
}

/// A direction found by searching is only as exact as the search. Where a face
/// is meant, the face says it exactly.
fn finish(a: &Placed, b: &Placed, found: V3, mut points: [V3; 2]) -> Near {
    let mut best = (along(a, b, found), found);
    let slack = 0.1 * TOUCH * a.form.reach.min(b.form.reach);
    let start = best.0 - slack;
    let mut offer = |n: V3| {
        let far = along(a, b, n);
        if far >= start && (far > best.0 || best.1 == found) {
            best = (far, n);
        }
    };
    a.facing(found, &mut offer);
    b.facing(-found, |n| offer(-n));
    points[0] += best.1 * a.skin();
    points[1] -= best.1 * b.skin();
    Near { normal: best.1, gap: best.0, points }
}

/// The shortest way from the core of `a` to that of `b` moved by `shift`, and
/// the point of each where it ends, before moving. `None` if they overlap.
fn simplex(a: &Placed, b: &Placed, shift: V3) -> Option<(V3, [V3; 2])> {
    let apart = b.at - a.at + shift;
    let reach = a.form.reach + b.form.reach;
    // Each corner: the difference, and the two points it is of.
    let (mut corners, mut n) = ([[V3::ZERO; 3]; 4], 0);
    let mut v = shift.try_normalize().unwrap_or(apart.normalize_or(V3::Y)) * (apart.length() + reach);
    let mut weights = [0.0; 4];
    for _ in 0..100 {
        let (p, q) = (a.farthest(v), b.farthest(-v));
        let w = apart + q - p;
        // No other point is nearer by more than rounding.
        let gain = v.dot(v - w);
        if n > 0
            && (gain <= 1e-11 * v.length_squared() || corners[..n].iter().any(|c| c[1] == p && c[2] == q))
        {
            break;
        }
        corners[n] = [w, p, q];
        let (nearest, kept) = nearest(&corners[..=n]);
        if nearest.length_squared() >= v.length_squared() {
            // Rounding allows no better than the last.
            break;
        }
        v = nearest;
        if n == 3 && kept.iter().all(|&k| k > 0.0) || v.length() <= 1e-12 * reach {
            return None;
        }
        let had = n + 1;
        n = 0;
        for i in (0..had).filter(|&i| kept[i] > 0.0) {
            (corners[n], weights[n]) = (corners[i], kept[i]);
            n += 1;
        }
    }
    let mut points = [a.at, b.at];
    for (c, w) in corners[..n].iter().zip(weights) {
        points[0] += c[1] * w;
        points[1] += c[2] * w;
    }
    Some((v, points))
}

/// The point of a simplex nearest to the origin, and how much of each corner is
/// in it.
fn nearest(corners: &[[V3; 3]]) -> (V3, [f64; 4]) {
    let c = |i: usize| corners[i][0];
    match corners.len() {
        1 => (c(0), [1.0, 0.0, 0.0, 0.0]),
        2 => {
            let (p, w) = on_segment(c(0), c(1));
            (p, [w[0], w[1], 0.0, 0.0])
        }
        3 => {
            let (p, w) = on_triangle(c(0), c(1), c(2));
            (p, [w[0], w[1], w[2], 0.0])
        }
        _ => {
            let size = corners.iter().map(|c| c[0].length()).fold(0.0, f64::max);
            let mut best: Option<(V3, [f64; 4])> = None;
            let mut inside = true;
            for [i, j, k, other] in [[0, 1, 2, 3], [0, 1, 3, 2], [0, 2, 3, 1], [1, 2, 3, 0]] {
                let normal = (c(j) - c(i)).cross(c(k) - c(i));
                let (here, there) = ((-c(i)).dot(normal), (c(other) - c(i)).dot(normal));
                // The origin is on the same side as the fourth corner. In a flat
                // simplex rounding decides the side, so then it means nothing.
                if here * there > 0.0 && there.abs() > 1e-9 * normal.length() * size {
                    continue;
                }
                inside = false;
                let (p, w) = on_triangle(c(i), c(j), c(k));
                if best.is_none_or(|b| p.length_squared() < b.0.length_squared()) {
                    let mut all = [0.0; 4];
                    (all[i], all[j], all[k]) = (w[0], w[1], w[2]);
                    best = Some((p, all));
                }
            }
            if inside { (V3::ZERO, [0.25; 4]) } else { best.unwrap() }
        }
    }
}

fn on_segment(a: V3, b: V3) -> (V3, [f64; 2]) {
    let d = b - a;
    let long = d.length_squared();
    let t = if long > 0.0 { (-a.dot(d) / long).clamp(0.0, 1.0) } else { 0.0 };
    // Measured from the nearer end, which rounds less.
    let p = if t < 0.5 { a + d * t } else { b - d * (1.0 - t) };
    (p, [1.0 - t, t])
}

fn on_triangle(a: V3, b: V3, c: V3) -> (V3, [f64; 3]) {
    let n = (b - a).cross(c - a);
    let size = n.length_squared();
    if size > 0.0 {
        // How much of each corner is in the point under the origin.
        let part = |p: V3, q: V3| p.cross(q).dot(n) / size;
        let w = [part(b, c), part(c, a), part(a, b)];
        if w.iter().all(|&w| w > 0.0) {
            return (n * (a.dot(n) / size), w);
        }
    }
    let mut best = (V3::splat(f64::INFINITY), [0.0; 3]);
    for (i, j, p, q) in [(0, 1, a, b), (1, 2, b, c), (2, 0, c, a)] {
        let (at, w) = on_segment(p, q);
        if at.length_squared() < best.0.length_squared() {
            let mut all = [0.0; 3];
            (all[i], all[j]) = (w[0], w[1]);
            best = (at, all);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::Shape;
    use fs_core::Random;
    use glam::DQuat;

    fn any(r: &mut Random, size: f64) -> V3 {
        v3(r.range(-size, size), r.range(-size, size), r.range(-size, size))
    }

    fn shapes() -> Vec<Shape> {
        vec![
            Shape::ball(0.5),
            Shape::block(0.6, 1.0, 0.8),
            Shape::cylinder(0.4, 1.0),
            Shape::cylinder(0.7, 0.1),
            Shape::cone(0.5, 1.0),
            Shape::tetrahedron(0.7),
        ]
    }

    /// The best direction of a great many cannot beat the one that was found,
    /// apart or overlapping a little.
    #[test]
    fn no_direction_does_better() {
        let mut r = Random::new(5);
        let (mut apart, mut over) = (0, 0);
        for round in 0..600 {
            let all = shapes();
            let (f, g) = (all[round % 6].form(), all[(round / 6) % 6].form());
            let place = |form, at, r: &mut Random| {
                let q = DQuat::from_xyzw(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0), 0.3);
                Placed { form, at, turn: DMat3::from_quat(q.normalize()) }
            };
            let a = place(&f, V3::ZERO, &mut r);
            let mut b = place(&g, any(&mut r, 1.0), &mut r);
            // Bring them to a chosen gap, by moving along the normal.
            let want = [0.3, 1e-3, 0.0, -1e-6, -1e-3][round % 5];
            for _ in 0..200 {
                let n = near(&a, &b);
                b.at += n.normal * (want - n.gap);
                if (n.gap - want).abs() < 1e-13 {
                    break;
                }
            }
            let n = near(&a, &b);
            assert!((n.gap - want).abs() < 1e-9, "{round}: {n:?} {want}");
            if want < 0.0 {
                over += 1
            } else {
                apart += 1
            }
            for _ in 0..300 {
                let tilt = [1.0, 0.1, 1e-3][round % 3];
                let d = (n.normal + any(&mut r, tilt)).normalize();
                // Overlapping solids can have a second way out that is shorter.
                if want < 0.0 && tilt == 1.0 {
                    continue;
                }
                assert!(along(&a, &b, d) <= n.gap + 1e-9, "{round}: {} {}", along(&a, &b, d), n.gap);
            }
            let between = (n.points[1] - n.points[0] - n.normal * n.gap).length();
            // Where two rims lie almost flat on each other, a wide area is equally near.
            assert!(between < 1e-3, "{round}: points off by {between} at {want}");
        }
        assert!(apart > 300 && over > 200);
    }
}
