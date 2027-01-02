//! Where two solids touch: at one point, along an edge, or over an area. An edge
//! is given by its ends and an area by its corners, because pushes there can make
//! up any push in between.

use crate::near::{FACING, Near, Placed, TOUCH, near_from};
use crate::shape::{Surface, around};
use fs_core::{V3, v3};

/// Points round the edge of a flat round end, which stand for all of it.
const RIM: usize = 8;

/// One point of contact. The normal points from `a` to `b`. The floor is always
/// `a`, and is `None`.
#[derive(Clone, Debug)]
pub(crate) struct Touch {
    pub a: Option<usize>,
    pub b: usize,
    pub at: V3,
    pub normal: V3,
    pub gap: f64,
    pub kind: Kind,
    /// Still open, but about to close slowly in this flight.
    pub lands: bool,
}

/// What touches what, so that the gap can be followed as both move. Places are
/// in the axes of the solid they are on.
#[derive(Clone, Debug)]
pub(crate) enum Kind {
    /// A point, or the middle of a ball with radius `skin`, over a flat face.
    Point { face: Side, on: V3, normal: V3, point: V3, skin: f64 },
    /// The lowest point of a circle on the y axis, over a flat face. Which point
    /// that is changes as it rolls.
    Rim { face: Side, on: V3, normal: V3, height: f64, radius: f64 },
    /// A circle on the y axis of one, beside a line on the other with radius
    /// `skin`.
    Beside { line: Side, on: V3, along: V3, skin: f64, height: f64, radius: f64 },
    /// Two straight edges that cross, each given by a point and a direction. The
    /// normal is along ± the product of the directions.
    Cross { on: [V3; 2], along: [V3; 2], sign: f64 },
    /// Whatever is nearest, and in which direction it was.
    Nearest(V3),
}

/// Which of the two solids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    A,
    B,
}

impl Kind {
    pub fn gap(&self, a: &Placed, b: &Placed) -> f64 {
        let sides = |s: Side| if s == Side::A { (a, b) } else { (b, a) };
        match *self {
            Kind::Point { face, on, normal, point, skin } => {
                let (p, o) = sides(face);
                (o.world(point) - p.world(on)).dot(p.turn * normal) - skin
            }
            Kind::Rim { face, on, normal, height, radius } => {
                let (p, o) = sides(face);
                let n = p.turn * normal;
                let axis = o.turn.y_axis;
                let along = axis.dot(n);
                let lean = (1.0 - along * along).max(0.0).sqrt();
                (o.world(V3::Y * height) - p.world(on)).dot(n) - radius * lean
            }
            Kind::Beside { line, on, along, skin, height, radius } => {
                let (l, o) = sides(line);
                let r = o.world(V3::Y * height) - l.world(on);
                r.cross(l.turn * along).length() - skin - radius
            }
            Kind::Cross { on, along, sign } => {
                let n = (a.turn * along[0]).cross(b.turn * along[1]).normalize_or_zero() * sign;
                (b.world(on[1]) - a.world(on[0])).dot(n)
            }
            Kind::Nearest(way) => near_from(a, b, way).gap,
        }
    }

    /// Where the contact is now, if it is at a new place on the solid at every
    /// moment. `None` if it stays with a point of the solid.
    pub fn place(&self, a: &Placed, b: &Placed) -> Option<V3> {
        let sides = |s: Side| if s == Side::A { (a, b) } else { (b, a) };
        match *self {
            Kind::Point { skin: 0.0, .. } => None,
            Kind::Point { face, normal, point, skin, .. } => {
                let (p, o) = sides(face);
                Some(o.world(point) - p.turn * normal * skin)
            }
            Kind::Rim { face, normal, height, radius, .. } => {
                let (p, o) = sides(face);
                let (n, axis) = (p.turn * normal, o.turn.y_axis);
                let down = (axis * axis.dot(n) - n).normalize_or_zero();
                Some(o.world(V3::Y * height) + down * radius)
            }
            Kind::Beside { line, on, along, skin, height, .. } => {
                let (l, o) = sides(line);
                let (d, c) = (l.turn * along, o.world(V3::Y * height));
                let r = c - l.world(on);
                let out = r - d * r.dot(d);
                Some(c - out + out.normalize_or_zero() * skin)
            }
            Kind::Cross { on, along, .. } => {
                let (p, q) = (a.world(on[0]), b.world(on[1]));
                let (d, g) = (a.turn * along[0], b.turn * along[1]);
                Some(crossing(p, d, q, g))
            }
            Kind::Nearest(way) => {
                let [p, q] = near_from(a, b, way).points;
                Some((p + q) / 2.0)
            }
        }
    }
}

/// The middle of the shortest way between two lines that are not parallel.
fn crossing(p: V3, d: V3, q: V3, g: V3) -> V3 {
    let (n, r) = (d.cross(g), q - p);
    let size = n.length_squared();
    if size < 1e-20 {
        return (p + q) / 2.0;
    }
    (p + d * (r.cross(g).dot(n) / size) + q + g * (r.cross(d).dot(n) / size)) / 2.0
}

/// The part of a solid that faces something.
enum Part {
    Face {
        ring: Vec<V3>,
        normal: V3,
        round: Option<[f64; 2]>,
    },
    /// Two ends. For a round solid also their heights and radii.
    Line {
        ends: [V3; 2],
        round: Option<[[f64; 2]; 2]>,
    },
    Point {
        at: V3,
        round: Option<[f64; 2]>,
    },
    Ball {
        centre: V3,
        radius: f64,
    },
}

/// `flat` says whether a face may be meant, or else only its edges.
fn facing(s: &Placed, n: V3, flat: bool) -> Part {
    let d = s.turn.transpose() * n;
    match &s.form.surface {
        Surface::Ball(radius) => Part::Ball { centre: s.at, radius: *radius },
        Surface::Flat { corners, faces, edges } => {
            let best = faces.iter().max_by(|f, g| f.normal.dot(d).total_cmp(&g.normal.dot(d))).unwrap();
            if best.normal.dot(d) > if flat { FACING } else { 2.0 } {
                let ring = best.ring.iter().map(|&r| s.world(r)).collect();
                return Part::Face { ring, normal: s.turn * best.normal, round: None };
            }
            let top = corners.iter().map(|c| c.dot(d)).fold(f64::NEG_INFINITY, f64::max);
            let level = edges
                .iter()
                .filter(|e| e[0].dot(d).max(e[1].dot(d)) > top - 1e-6 * s.form.reach)
                .map(|e| ((e[1] - e[0]).normalize().dot(d).abs(), e))
                .filter(|e| e.0 < 0.1)
                .min_by(|e, f| e.0.total_cmp(&f.0));
            match level {
                Some((_, e)) => Part::Line { ends: e.map(|r| s.world(r)), round: None },
                None => {
                    let at = corners.iter().find(|c| c.dot(d) == top).unwrap();
                    Part::Point { at: s.world(*at), round: None }
                }
            }
        }
        Surface::Round([low, high]) => {
            for (end, sign) in [(low, -1.0), (high, 1.0)] {
                if flat && sign * d.y > FACING && end[1] > 0.0 {
                    let ring = rim(s, end, sign);
                    return Part::Face { ring, normal: s.turn.y_axis * sign, round: Some(*end) };
                }
            }
            let out = v3(d.x, 0.0, d.z).normalize_or(V3::X);
            let on = |c: &[f64; 2]| out * c[1] + V3::Y * c[0];
            let slope = (on(high) - on(low)).normalize();
            if slope.dot(d).abs() < 0.1 {
                return Part::Line { ends: [low, high].map(|c| s.world(on(c))), round: Some([*low, *high]) };
            }
            let end = if on(low).dot(d) >= on(high).dot(d) { low } else { high };
            Part::Point { at: s.world(on(end)), round: Some(*end) }
        }
    }
}

/// Points round a flat end, anticlockwise when seen from outside.
fn rim(s: &Placed, end: &[f64; 2], up: f64) -> Vec<V3> {
    let mut ring: Vec<V3> = around(end[0], end[1], 0.0, RIM).map(|r| s.world(r)).collect();
    if up > 0.0 {
        ring.reverse();
    }
    ring
}

/// The part of a convex outline inside another. Both run anticlockwise around
/// normals that are nearly opposite or the same, so only `by` says which side is
/// inside. Works for a line of two points too.
fn clipped(mut shape: Vec<V3>, by: &[V3], normal: V3) -> Vec<V3> {
    for (i, &p) in by.iter().enumerate() {
        let edge = by[(i + 1) % by.len()] - p;
        let inward = normal.cross(edge).normalize();
        let size = 1e-9 * edge.length();
        let depth: Vec<f64> = shape.iter().map(|&r| (r - p).dot(inward)).collect();
        let n = shape.len();
        let mut left = vec![];
        for k in 0..n {
            if depth[k] >= -size {
                left.push(shape[k]);
            }
            let next = (k + 1) % n;
            // The two ends of a line are joined once, not there and back.
            if (n > 2 || k == 0) && n > 1 && (depth[k] < -size) != (depth[next] < -size) {
                let t = depth[k] / (depth[k] - depth[next]);
                left.push(shape[k] + (shape[next] - shape[k]) * t);
            }
        }
        shape = left;
    }
    shape
}

/// A flat face as a region of its plane: a polygon, or a circle around `ring`.
struct Area<'a> {
    ring: &'a [V3],
    normal: V3,
    round: Option<(V3, f64)>,
}

impl Area<'_> {
    fn has(&self, r: V3) -> bool {
        match self.round {
            Some((centre, radius)) => {
                let d = r - centre;
                (d - self.normal * d.dot(self.normal)).length() <= radius * (1.0 + 1e-9)
            }
            None => clipped(vec![r], self.ring, self.normal).len() == 1,
        }
    }

    /// The same place in this plane, along `way`.
    fn onto(&self, r: V3, way: V3) -> V3 {
        r + way * ((self.ring[0] - r).dot(self.normal) / way.dot(self.normal))
    }

    /// Where a line in this plane crosses the circle.
    fn cuts(&self, p: V3, q: V3, mut found: impl FnMut(V3)) {
        let Some((centre, radius)) = self.round else { return };
        let (d, r) = (q - p, p - centre);
        let r = r - self.normal * r.dot(self.normal);
        let (a, b, c) = (d.length_squared(), r.dot(d), r.length_squared() - radius * radius);
        let under = b * b - a * c;
        if under > 0.0 {
            for t in [(-b - under.sqrt()) / a, (-b + under.sqrt()) / a] {
                if (0.0..=1.0).contains(&t) {
                    found(p + d * t);
                }
            }
        }
    }
}

/// The corners of what a flat face `mine` shares with one that it lies on, as
/// points of `mine`. For a round edge a few points stand for the arc.
fn shared(mine: &Area, under: &Area) -> Vec<V3> {
    if mine.round.is_none() && under.round.is_none() {
        return clipped(mine.ring.to_vec(), under.ring, under.normal);
    }
    let n = under.normal;
    let mut out: Vec<V3> = mine.ring.iter().copied().filter(|&r| under.has(r)).collect();
    out.extend(under.ring.iter().map(|&r| mine.onto(r, n)).filter(|&r| mine.has(r)));
    let sides = |a: &Area| -> Vec<(V3, V3)> {
        (0..a.ring.len()).map(|i| (a.ring[i], a.ring[(i + 1) % a.ring.len()])).collect()
    };
    match (mine.round, under.round) {
        (None, Some(_)) => {
            for (p, q) in sides(mine) {
                under.cuts(p, q, |r| out.push(r));
            }
        }
        (Some(_), None) => {
            for (p, q) in sides(under) {
                mine.cuts(mine.onto(p, n), mine.onto(q, n), |r| out.push(r));
            }
        }
        (Some((c, r)), Some((d, s))) => {
            // Where two circles cross. If one leans, its lowest point counts more.
            let to = d - c;
            let (to, far) = (to - n * to.dot(n), (to - n * to.dot(n)).length());
            if far > 1e-9 && mine.normal.dot(n).abs() > 1.0 - 1e-12 {
                let along = (far * far + r * r - s * s) / (2.0 * far);
                let half = r * r - along * along;
                if half > 0.0 {
                    let to = to / far;
                    let side = n.cross(to) * half.sqrt();
                    out.extend([c + to * along + side, c + to * along - side]);
                }
            }
        }
        _ => {}
    }
    out
}

/// Every point where a solid touches the floor, or is in it.
pub(crate) fn on_floor(b: usize, s: &Placed, out: &mut Vec<Touch>) {
    let limit = TOUCH * s.form.reach;
    let n = V3::Y;
    if s.at.y - s.form.reach > limit {
        return;
    }
    let mut touch = |at: V3, gap: f64, kind: Kind| {
        if gap <= limit {
            out.push(Touch { a: None, b, at, normal: n, gap, kind, lands: false });
        }
    };
    let point = |point: V3, skin: f64| Kind::Point { face: Side::A, on: V3::ZERO, normal: n, point, skin };
    match &s.form.surface {
        Surface::Ball(r) => touch(s.at - n * *r, s.at.y - r, point(V3::ZERO, *r)),
        Surface::Flat { corners, .. } => {
            for &c in corners {
                let at = s.world(c);
                touch(at, at.y, point(c, 0.0));
            }
        }
        Surface::Round(ends) => {
            let axis = s.turn.y_axis;
            for &[height, radius] in ends {
                let centre = s.world(V3::Y * height);
                let down = axis * axis.y - n;
                let lean = down.length();
                if radius > 0.0 && lean > 1e-9 {
                    let kind = Kind::Rim { face: Side::A, on: V3::ZERO, normal: n, height, radius };
                    touch(centre + down * (radius / lean), centre.y - radius * lean, kind);
                }
                if radius == 0.0 {
                    touch(centre, centre.y, point(V3::Y * height, 0.0));
                } else if axis.y.abs() > FACING {
                    for r in around(height, radius, 0.0, RIM) {
                        let at = s.world(r);
                        touch(at, at.y, point(r, 0.0));
                    }
                }
            }
        }
    }
}

/// Every point where two solids touch or overlap. Returns the way from one to the
/// other, if they are near.
pub(crate) fn between(ia: usize, a: &Placed, ib: usize, b: &Placed, way: V3, out: &mut Vec<Touch>) -> V3 {
    let reach = a.form.reach + b.form.reach;
    let limit = TOUCH * a.form.reach.min(b.form.reach);
    if (b.at - a.at).length_squared() > (reach + limit) * (reach + limit) {
        return V3::ZERO;
    }
    let found = near_from(a, b, way);
    if found.gap > limit {
        return found.normal;
    }
    let n = found.normal;
    let start = out.len();
    let mut touch = |at: V3, gap: f64, kind: Kind| {
        let double = out[start..].iter().any(|t| (t.at - at).length() < 1e-6 * reach);
        if gap <= limit && !double {
            out.push(Touch { a: Some(ia), b: ib, at, normal: n, gap, kind, lands: false });
        }
    };
    let middle = (found.points[0] + found.points[1]) / 2.0;
    let (mut pa, mut pb) = (facing(a, n, true), facing(b, -n, true));
    let exact = |p: &Part, n: V3| matches!(p, Part::Face { normal, .. } if normal.dot(n) > 1.0 - 1e-14);
    let sides = if exact(&pa, n) {
        Some((Side::A, a, b, &pa, &pb, n))
    } else if exact(&pb, -n) {
        Some((Side::B, b, a, &pb, &pa, -n))
    } else {
        None
    };
    if let Some((face, p, o, flat, other, normal)) = sides {
        let Part::Face { ring, round: edge, .. } = flat else { unreachable!() };
        let round = |s: &Placed, c: &Option<[f64; 2]>| c.map(|c| (s.world(V3::Y * c[0]), c[1]));
        let under = Area { ring, normal, round: round(p, edge) };
        let (on, local) = (p.local(ring[0]), p.turn.transpose() * normal);
        let over = |r: V3| (r - ring[0]).dot(normal);
        let point = |r: V3, skin: f64| Kind::Point { face, on, normal: local, point: o.local(r), skin };
        let rolling = |height: f64, radius: f64| Kind::Rim { face, on, normal: local, height, radius };
        match other {
            Part::Ball { centre, radius } => {
                touch(*centre - normal * *radius, over(*centre) - radius, point(*centre, *radius));
            }
            Part::Point { at, round: None } => touch(*at, over(*at), point(*at, 0.0)),
            Part::Point { at, round: Some(c) } => touch(*at, over(*at), rolling(c[0], c[1])),
            Part::Line { ends, round } => {
                let mut on: Vec<V3> = vec![];
                if under.round.is_some() {
                    on.extend(ends.iter().filter(|&&r| under.has(r)));
                    under.cuts(ends[0], ends[1], |r| on.push(r));
                } else {
                    on = clipped(ends.to_vec(), ring, normal);
                }
                for at in on {
                    let kind = match round {
                        None => point(at, 0.0),
                        Some([low, high]) => {
                            let t = (at - ends[0]).length() / (ends[1] - ends[0]).length();
                            rolling(low[0] + (high[0] - low[0]) * t, low[1] + (high[1] - low[1]) * t)
                        }
                    };
                    touch(at, over(at), kind);
                }
            }
            Part::Face { ring: mine, normal: out, round: rolls } => {
                if let Some(c) = rolls {
                    let down = *out * out.dot(normal) - normal;
                    let lean = down.length();
                    if lean > 1e-9 {
                        let at = o.world(V3::Y * c[0]) + down * (c[1] / lean);
                        if under.has(at) {
                            touch(at, over(at), rolling(c[0], c[1]));
                        }
                    }
                }
                let mine = Area { ring: mine, normal: *out, round: round(o, rolls) };
                for at in shared(&mine, &under) {
                    touch(at, over(at), point(at, 0.0));
                }
            }
        }
        finish(out, start, ia, ib, &found);
        return n;
    }
    // Neither face is meant exactly, so what touches is an edge or a corner.
    if matches!(pa, Part::Face { .. }) {
        pa = facing(a, n, false);
    }
    if matches!(pb, Part::Face { .. }) {
        pb = facing(b, -n, false);
    }
    if let (Part::Line { ends: e, round: re }, Part::Line { ends: f, round: rf }) = (&pa, &pb) {
        let (d, g) = (e[1] - e[0], f[1] - f[0]);
        let (long, wide) = (d.length(), g.length());
        let (d, g) = (d / long, g / wide);
        let cross = d.cross(g).length();
        if cross > 1e-3 && re.is_none() && rf.is_none() {
            let kind = Kind::Cross {
                on: [a.local(e[0]), b.local(f[0])],
                along: [a.turn.transpose() * d, b.turn.transpose() * g],
                sign: d.cross(g).dot(n).signum(),
            };
            touch(crossing(e[0], d, f[0], g), kind.gap(a, b), kind);
        } else if cross > 1e-9 {
            touch(middle, found.gap, Kind::Nearest(n));
        }
        if cross < 0.1 {
            // Side by side. What they share runs between two of the four ends.
            let place = |r: V3| (r - e[0]).dot(d);
            let (u, v) = (place(f[0]), place(f[1]));
            for t in [u.min(v).max(0.0), u.max(v).min(long)] {
                let at = e[0] + d * t;
                let s = (at - f[0]).dot(g).clamp(0.0, wide);
                let there = f[0] + g * s;
                let kind = beside(a, b, n, (t / long, re, e), (s / wide, rf, f));
                touch((at + there) / 2.0, kind.gap(a, b), kind);
            }
        }
    }
    finish(out, start, ia, ib, &found);
    n
}

/// If no point was named that is as deep as the solids are, the nearest one is
/// added.
fn finish(out: &mut Vec<Touch>, start: usize, a: usize, b: usize, found: &Near) {
    let deepest = out[start..].iter().map(|t| t.gap).fold(f64::INFINITY, f64::min);
    if deepest > found.gap + 1e-9 {
        let at = (found.points[0] + found.points[1]) / 2.0;
        out.push(Touch {
            a: Some(a),
            b,
            at,
            normal: found.normal,
            gap: found.gap,
            kind: Kind::Nearest(found.normal),
            lands: false,
        });
    }
}

type Along<'a> = (f64, &'a Option<[[f64; 2]; 2]>, &'a [V3; 2]);

/// Follow a point where two long things lie side by side.
fn beside(a: &Placed, b: &Placed, n: V3, (s, ra, ea): Along, (t, rb, eb): Along) -> Kind {
    let on = |r: &[[f64; 2]; 2], t: f64| [0, 1].map(|i| r[0][i] + (r[1][i] - r[0][i]) * t);
    let straight = |r: &[[f64; 2]; 2]| r[0][1] == r[1][1];
    match (ra, rb) {
        // Two cylinders, or a cylinder and the edge of something flat.
        (Some(r), Some(q)) if straight(r) && straight(q) => {
            let c = on(r, s);
            Kind::Beside {
                line: Side::B,
                on: V3::ZERO,
                along: V3::Y,
                skin: q[0][1],
                height: c[0],
                radius: c[1],
            }
        }
        (Some(r), None) if straight(r) => {
            let c = on(r, s);
            let (p, d) = (b.local(eb[0]), b.turn.transpose() * (eb[1] - eb[0]).normalize());
            Kind::Beside { line: Side::B, on: p, along: d, skin: 0.0, height: c[0], radius: c[1] }
        }
        (None, Some(q)) if straight(q) => {
            let c = on(q, t);
            let (p, d) = (a.local(ea[0]), a.turn.transpose() * (ea[1] - ea[0]).normalize());
            Kind::Beside { line: Side::A, on: p, along: d, skin: 0.0, height: c[0], radius: c[1] }
        }
        _ => Kind::Nearest(n),
    }
}
