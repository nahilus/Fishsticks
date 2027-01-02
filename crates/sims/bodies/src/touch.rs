//! Where bodies touch, and when they will. A pair is described by features: a
//! tip of one body (a corner, or the centre of something round) against a face
//! or a rounded tip of the other. Two convex shapes always meet at a feature.
//! See docs/engine/contact.md.

use crate::force::{End, Force, Surface, arm};
use crate::solid::Solid;
use crate::world::{NodeKind, World};
use fs_core::math::{sin, spin_cross, turn};
use fs_core::{Id, V3, v3};

/// Bodies count as touching within this fraction of the smaller one's size.
const CLOSE: f64 = 1e-9;

/// A plate this many times smaller than a round body rests on it as on a flat
/// one. The middle of its face then dips into the ground by width² / 8R.
pub(crate) const FLAT: f64 = 1e5;

/// How one body moves during a drift: velocity and angular velocity.
pub(crate) type Pace = (V3, f64);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Against {
    /// A face starting at the end of `Feature::q` and running anticlockwise.
    Face { normal: V3, length: f64 },
    /// A corner, or a round body around its centre.
    Round { radius: f64 },
}

/// The names of a feature: the force, both bodies and a number.
pub(crate) type Key = (usize, usize, Option<usize>, u32);

#[derive(Clone, Copy, Debug)]
pub(crate) struct Feature {
    pub cause: usize,
    pub surface: Surface,
    /// Owner of the tip. The normal points towards it.
    pub a: usize,
    pub b: End,
    pub number: u32,
    /// From a's centre to its tip, and the radius around it.
    c: V3,
    r: f64,
    /// From b's centre to its point.
    q: V3,
    /// From b's point to a's tip, as a large part that stays the same and a
    /// small one that is known precisely.
    base: V3,
    e: V3,
    against: Against,
    pub gap: f64,
    pub slop: f64,
    /// Which face of which body this is. A floor has only one.
    side: Option<(bool, u32)>,
}

/// turn(v, angle) − v without losing small angles.
pub(crate) fn swing(v: V3, angle: f64) -> V3 {
    if angle == 0.0 {
        return V3::ZERO;
    }
    let half = sin(angle / 2.0);
    let (s, k) = (sin(angle), 2.0 * half * half);
    v3(-k * v.x - s * v.y, s * v.x - k * v.y, 0.0)
}

impl Feature {
    pub fn key(&self) -> Key {
        let b = if let End::Body(b) = self.b { Some(b) } else { None };
        (self.cause, self.a, b, self.number)
    }

    pub fn normal(&self) -> V3 {
        match self.against {
            Against::Face { normal, .. } => normal,
            Against::Round { .. } => (self.base + self.e).try_normalize().unwrap_or(V3::Y),
        }
    }

    /// From a's centre to the point where the two touch.
    pub fn arm_a(&self) -> V3 {
        self.c - self.normal() * self.r
    }

    /// The same point from b's centre, or from the anchor of an outside floor.
    pub fn arm_b(&self) -> V3 {
        self.q + self.base + (self.e - self.normal() * self.r)
    }

    /// Change in the tip's place relative to b's point after a time `t`.
    fn shift(&self, a: Pace, b: Pace, t: f64) -> V3 {
        (a.0 - b.0) * t + swing(self.c, a.1 * t) - swing(self.q, b.1 * t)
    }

    /// Gap after a time `t`, if both keep their pace.
    pub fn gap_at(&self, a: Pace, b: Pace, t: f64) -> f64 {
        self.gap + self.gap_change(a, b, t)
    }

    pub fn gap_change(&self, a: Pace, b: Pace, t: f64) -> f64 {
        let d = self.shift(a, b, t);
        match self.against {
            Against::Face { normal, .. } => {
                let turned = swing(normal, b.1 * t);
                d.dot(normal + turned) + self.e.dot(turned)
            }
            Against::Round { .. } => {
                let s = self.base + self.e;
                let size = (s + d).length() + s.length();
                if size > 0.0 { d.dot(s * 2.0 + d) / size } else { 0.0 }
            }
        }
    }

    /// How fast the gap opens at a time `t`.
    pub fn opening(&self, a: Pace, b: Pace, t: f64) -> f64 {
        let d = self.shift(a, b, t);
        let u = a.0 - b.0 + spin_cross(a.1, self.c + swing(self.c, a.1 * t))
            - spin_cross(b.1, self.q + swing(self.q, b.1 * t));
        match self.against {
            Against::Face { normal, .. } => {
                let n = normal + swing(normal, b.1 * t);
                u.dot(n) + (self.e + d).dot(spin_cross(b.1, n))
            }
            Against::Round { .. } => u.dot((self.base + (self.e + d)).try_normalize().unwrap_or(V3::Y)),
        }
    }

    /// Whether a new point of a touches at every moment, as on a wheel.
    pub fn rolls_a(&self) -> bool {
        self.r > 0.0
    }

    pub fn rolls_b(&self) -> bool {
        matches!(self.against, Against::Round { radius } if radius > 0.0)
    }

    /// One over the distance at which the tip would circle b's point.
    pub fn curve(&self) -> f64 {
        match self.against {
            Against::Round { radius } if radius + self.r > 0.0 => 1.0 / (radius + self.r),
            _ => 0.0,
        }
    }

    /// How fast the opening speed falls because the bodies turn, with no force
    /// at work, over about a time `h`.
    pub fn bends(&self, a: Pace, b: Pace, h: f64) -> f64 {
        let t = h / 16.0;
        (self.opening(a, b, 0.0) - self.opening(a, b, t)) / t
    }

    /// Where along the face the tip is, and the face's length.
    fn along(&self, a: Pace, b: Pace, t: f64) -> Option<(f64, f64)> {
        let Against::Face { normal, length } = self.against else { return None };
        let n = normal + swing(normal, b.1 * t);
        Some(((self.e + self.shift(a, b, t)).dot(v3(-n.y, n.x, 0.0)), length))
    }

    /// Whether the gap can close within `time`: a quick look before the exact one.
    fn closes(&self, a: Pace, b: Pace, time: f64) -> bool {
        let far = self.c.length() + self.q.length() + self.e.length();
        self.gap <= ((a.0 - b.0).length() + (a.1.abs() + b.1.abs()) * far) * time
    }
}

/// Narrow down where `early` stops being true, to the last bit.
pub(crate) fn halve(mut t0: f64, mut t1: f64, early: impl Fn(f64) -> bool) -> (f64, f64) {
    loop {
        let middle = 0.5 * (t0 + t1);
        if middle <= t0 || middle >= t1 {
            return (t0, t1);
        }
        if early(middle) {
            t0 = middle;
        } else {
            t1 = middle;
        }
    }
}

/// Everything two bodies could touch with.
pub(crate) type Features = Vec<Feature>;

/// Whether a feature really is where the two shapes touch at time `t`, and not
/// a corner passing the line of a face somewhere beyond its end.
fn real(all: &[Feature], f: &Feature, a: Pace, b: Pace, t: f64, blur: f64) -> bool {
    let slop = f.slop + blur;
    let Some((x, length)) = f.along(a, b, t) else { return true };
    let Some(side) = f.side else { return true };
    if x < -slop || x > length + slop {
        return false;
    }
    // Shapes are apart along the normal of the face that separates them most.
    // Features of the other plate's faces have the two bodies swapped.
    let depth = |s: (bool, u32)| {
        let same = all.iter().filter(|g| g.side == Some(s));
        same.map(|g| if g.a == f.a { g.gap_at(a, b, t) } else { g.gap_at(b, a, t) }).fold(f64::MAX, f64::min)
    };
    let mine = depth(side);
    let mut sides: Vec<(bool, u32)> = all.iter().filter_map(|g| g.side).collect();
    sides.dedup();
    // Two faces that lie on each other overlap by nearly the same.
    let close = 2.0 * slop + 0.25 * mine.abs();
    if sides.iter().any(|&s| depth(s) > mine + close) {
        return false;
    }
    if x > slop && x < length - slop {
        return true;
    }
    // At the very end of a face the next face may claim the same corner. The
    // one being approached more slowly is the one it rests or slides on.
    let twin = |g: &&Feature| g.side != f.side && g.a == f.a && (g.c - f.c).length() < f.slop;
    !all.iter().filter(twin).any(|g| {
        let near = g.along(a, b, t).is_some_and(|(y, l)| y > -slop && y < l + slop);
        near && depth(g.side.unwrap()) > mine - close
            && -g.opening(a, b, t) < -f.opening(a, b, t) - 1e-12 * (a.0 - b.0).length()
    })
}

/// How far apart two bodies are now, or minus how deep they overlap.
pub(crate) fn apart(all: &[Feature]) -> f64 {
    parting(all).map_or(f64::MAX, |p| p.0)
}

/// The same, with the feature along whose normal they are nearest to being
/// apart.
pub(crate) fn parting(all: &[Feature]) -> Option<(f64, &Feature)> {
    let round = |f: &&Feature| matches!(f.against, Against::Round { .. });
    let least = |x: (f64, &'_ Feature), y: (f64, &'_ Feature)| y.0 < x.0;
    let nearest = |of: &dyn Fn(&&Feature) -> bool| {
        all.iter().filter(of).map(|f| (f.gap, f)).reduce(|x, y| if least(x, y) { y } else { x })
    };
    let still = (V3::ZERO, 0.0);
    let deepest = all
        .iter()
        .filter(|f| f.side.is_some())
        .filter_map(|f| nearest(&|g| g.side == f.side))
        .reduce(|x, y| if y.0 > x.0 { y } else { x });
    match deepest {
        Some((_, f)) if all.iter().any(|f| round(&f)) && !real(all, f, still, still, 0.0, 0.0) => {
            nearest(&round)
        }
        Some(found) => Some(found),
        None => nearest(&|_| true),
    }
}

pub(crate) struct Meeting {
    pub feature: Feature,
    pub after: f64,
}

/// The first new touch between two bodies. `skip` says which features are
/// already looked after.
pub(crate) fn first_meeting(
    all: &[Feature],
    pace: impl Fn(End, f64) -> Pace,
    time: f64,
    skip: impl Fn(&Feature) -> bool,
    leaves: impl Fn(&Feature) -> bool,
) -> Option<Meeting> {
    let mut best: Option<Meeting> = None;
    for f in all {
        if skip(f) {
            continue;
        }
        if f.gap <= f.slop && !leaves(f) {
            if let Some(after) = takes_over(all, f, &pace, time)
                && best.as_ref().is_none_or(|m| after < m.after)
            {
                best = Some(Meeting { feature: *f, after });
            }
            continue;
        }
        // One that leaves meets again when it is back where it started.
        let g = Feature { gap: f.gap.max(0.0), ..*f };
        let (a, b) = (End::Body(f.a), f.b);
        let whole = (pace(a, time), pace(b, time));
        if !g.closes(pace(a, 0.0), pace(b, 0.0), time) && !g.closes(whole.0, whole.1, time) {
            continue;
        }
        // Touches that last are held at the end of the whole, not halfway. So
        // while one does, places are only known to within this distance. It
        // matters when a corner slides off a face and the next one takes over.
        let start = (pace(a, 0.0), pace(b, 0.0));
        let blur = if all.iter().any(&skip) {
            let bent = |x: Pace, y: Pace, arm: f64| (x.0 - y.0).length() + (x.1 - y.1).abs() * arm;
            (bent(start.0, whole.0, f.c.length()) + bent(start.1, whole.1, f.q.length())) * time
        } else {
            0.0
        };
        if let Some(after) = first_zero(|t| g.gap_at(pace(a, t), pace(b, t), t), time, f.slop)
            && best.as_ref().is_none_or(|m| after < m.after)
            && real(all, f, pace(a, after), pace(b, after), after, blur)
        {
            best = Some(Meeting { feature: *f, after });
        }
    }
    best
}

/// When a tip that is already behind the line of a face starts to press on it.
/// It does so when a wheel rolls off a corner onto the face, or when the face
/// that keeps two plates apart changes.
fn takes_over(all: &[Feature], f: &Feature, pace: impl Fn(End, f64) -> Pace, time: f64) -> Option<f64> {
    const LOOKS: u32 = 16;
    let presses = |t: f64| {
        let (a, b) = (pace(End::Body(f.a), t), pace(f.b, t));
        f.gap_at(a, b, t) < -f.slop && f.opening(a, b, t) < 0.0 && real(all, f, a, b, t, 0.0)
    };
    let (a, b) = (pace(End::Body(f.a), time), pace(f.b, time));
    if !(Feature { gap: -f.gap, ..*f }).closes(a, b, time) || !presses(time) || presses(0.0) {
        return None;
    }
    let at = |k: u32| time * f64::from(k) / f64::from(LOOKS);
    let k = (1..=LOOKS).find(|&k| presses(at(k)))?;
    Some(halve(at(k - 1), at(k), |t| !presses(t)).1)
}

/// The first moment when a gap is gone. A dip between two looks counts when it
/// is deeper than `slop`.
fn first_zero(gap: impl Fn(f64) -> f64, time: f64, slop: f64) -> Option<f64> {
    const LOOKS: u32 = 16;
    let at = |k: u32| time * f64::from(k) / f64::from(LOOKS);
    let (mut older, mut old) = (f64::MAX, gap(0.0));
    for k in 1..=LOOKS {
        let new = gap(at(k));
        if new > 0.0 && new > old && older >= old {
            let (mut t0, mut t1) = (at(k.saturating_sub(2)), at(k));
            for _ in 0..40 {
                let third = (t1 - t0) / 3.0;
                if gap(t0 + third) < gap(t1 - third) { t1 -= third } else { t0 += third }
            }
            if gap(t0) < -slop {
                return Some(halve(at(k.saturating_sub(2)), t0, |t| gap(t) > 0.0).0);
            }
        }
        if new <= 0.0 {
            return Some(halve(at(k - 1), at(k), |t| gap(t) > 0.0).0);
        }
        (older, old) = (old, new);
    }
    None
}

/// The features at which two bodies touch now.
pub(crate) fn touching(all: &[Feature], pace: impl Fn(End) -> Pace) -> Features {
    let mut out: Features = vec![];
    for f in all.iter().filter(|f| f.gap <= f.slop) {
        if !real(all, f, pace(End::Body(f.a)), pace(f.b), 0.0, 0.0) {
            continue;
        }
        // Two corners at the same place are one point.
        let place = |g: &Feature| if g.a == f.a { g.arm_a() } else { g.arm_b() };
        if !out.iter().any(|g| (place(g) - f.arm_a()).length() < 4.0 * f.slop) {
            out.push(*f);
        }
    }
    out
}

impl World {
    pub(crate) fn has_contacts(&self) -> bool {
        self.forces.iter().any(|f| matches!(f, Force::Contact { .. } | Force::Floor { .. }))
    }

    /// Corners of every plate, turned to where they are now.
    fn outlines(&self) -> Vec<Vec<V3>> {
        let corners = |b: &crate::world::Body| match &b.solid {
            Solid::Plate { corners } => corners.iter().map(|&c| turn(c, b.angle)).collect(),
            _ => vec![],
        };
        self.bodies.iter().map(corners).collect()
    }

    /// The features of every pair that could meet within `time`, in a fixed
    /// order. `paces` are the fastest that bodies may be moving.
    pub(crate) fn features(&self, time: f64, paces: &[Pace]) -> Vec<Features> {
        let outlines = self.outlines();
        let mut out = vec![];
        for (cause, force) in self.forces.iter().enumerate() {
            match *force {
                Force::Floor { anchor, normal, surface } => {
                    let owner = self.owner_index(anchor);
                    let normal = turn(normal.normalize(), owner.map_or(0.0, |o| self.bodies[o].angle));
                    for a in (0..self.bodies.len()).filter(|&a| Some(a) != owner) {
                        let f = self.on_floor(cause, surface, a, anchor, normal, &outlines[a]);
                        let u =
                            (paces[a].0 - owner.map_or(self.node_velocity(anchor), |o| paces[o].0)).length();
                        let turning = paces[a].1.abs() * self.bodies[a].solid.reach();
                        if owner.is_some() || f.iter().any(|f| f.gap <= f.slop + (u + turning) * time) {
                            out.push(f);
                        }
                    }
                }
                Force::Contact { between: Some((a, b)), surface } => {
                    if let (Some(a), Some(b)) = (self.body_index(a), self.body_index(b)) {
                        out.extend(self.pair_features(
                            cause,
                            surface,
                            a.min(b),
                            a.max(b),
                            &outlines,
                            time,
                            paces,
                        ));
                    }
                }
                Force::Contact { between: None, surface } => {
                    for (a, b) in self.near_pairs(time, paces) {
                        if !self.spoken_for(self.bodies[a].id, self.bodies[b].id) {
                            out.extend(self.pair_features(cause, surface, a, b, &outlines, time, paces));
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Pairs with their own contact force, or joined by a pivot. A floor stands
    /// for the whole surface of the body it is on, which would otherwise hold
    /// things twice at places that differ by a hair.
    fn spoken_for(&self, a: Id, b: Id) -> bool {
        self.forces.iter().any(|f| match *f {
            Force::Contact { between: Some(p), .. } => p == (a, b) || p == (b, a),
            Force::Pivot { a: p, b: q } => {
                let owners = (self.owner(p), self.owner(q));
                owners == (Some(a), Some(b)) || owners == (Some(b), Some(a))
            }
            Force::Floor { anchor, .. } => self.owner(anchor).is_some_and(|o| o == a || o == b),
            _ => false,
        })
    }

    /// Sort by the left edge and sweep, so that far pairs are never compared.
    fn near_pairs(&self, time: f64, paces: &[Pace]) -> Vec<(usize, usize)> {
        let Some(first) = self.bodies.first() else { return vec![] };
        let mut spans: Vec<(f64, f64, usize)> = (0..self.bodies.len())
            .map(|i| {
                let b = &self.bodies[i];
                let x = self.separation(b.id, first.id).x;
                // Room for rounding when something as large as Earth is about.
                let reach = b.solid.reach() * (1.0 + 1e-12) + (paces[i].0 - paces[0].0).length() * time;
                let room = 1e-9 * b.solid.reach().min(1.0) + 4.0 * f64::EPSILON * x.abs();
                (x - reach - room, x + reach + room, i)
            })
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        let mut out = vec![];
        for (k, s) in spans.iter().enumerate() {
            for t in spans[k + 1..].iter().take_while(|t| t.0 <= s.1) {
                out.push((s.2.min(t.2), s.2.max(t.2)));
            }
        }
        out.sort_unstable();
        out
    }

    fn on_floor(
        &self,
        cause: usize,
        surface: Surface,
        a: usize,
        anchor: Id,
        normal: V3,
        outline: &[V3],
    ) -> Features {
        let body = &self.bodies[a];
        let b = crate::force::end(self, anchor);
        let q = arm(self, anchor);
        let s = self.separation(body.id, anchor);
        let slop = CLOSE * body.solid.reach() + 4.0 * f64::EPSILON * s.length();
        let one = |number: usize, c: V3, r: f64| {
            let e = s + c;
            Feature {
                cause,
                surface,
                a,
                b,
                number: number as u32,
                c,
                r,
                q,
                base: V3::ZERO,
                e,
                against: Against::Face { normal, length: f64::INFINITY },
                gap: e.dot(normal) - r,
                slop,
                side: None,
            }
        };
        if outline.is_empty() {
            vec![one(0, V3::ZERO, body.solid.reach())]
        } else {
            outline.iter().enumerate().map(|(i, &c)| one(i, c, 0.0)).collect()
        }
    }

    /// Where a is from b, as a large part and a small one. A marker on b's
    /// surface near a makes the split, so that a ball on Earth is not placed
    /// from Earth's centre.
    fn split(&self, a: usize, b: usize) -> Option<(V3, V3)> {
        let (from, on) = (self.bodies[a].id, self.bodies[b].id);
        let radius = self.bodies[b].solid.round()?;
        let mut up = Some(from);
        while let Some(id) = up {
            let node = self.node(id);
            if let NodeKind::Marker { local } = node.kind
                && node.parent == Some(on)
                && (local.length() - radius).abs() <= 1e-9 * radius
            {
                return Some((turn(local, self.bodies[b].angle), self.separation(from, id)));
            }
            up = node.parent;
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn pair_features(
        &self,
        cause: usize,
        surface: Surface,
        a: usize,
        b: usize,
        outlines: &[Vec<V3>],
        time: f64,
        paces: &[Pace],
    ) -> Option<Features> {
        // The one that is measured from the other's surface goes first.
        let (a, b, base, d) = match (self.split(a, b), self.split(b, a)) {
            (Some((base, d)), _) => (a, b, base, d),
            (_, Some((base, d))) => (b, a, base, d),
            _ => (a, b, V3::ZERO, self.separation(self.bodies[a].id, self.bodies[b].id)),
        };
        let (sa, sb) = (&self.bodies[a].solid, &self.bodies[b].solid);
        let (ra, rb) = (sa.reach(), sb.reach());
        let small = if ra > 0.0 && rb > 0.0 { ra.min(rb) } else { ra.max(rb) };
        if small == 0.0 {
            return None; // Two points never touch.
        }
        let slop = CLOSE * small + 4.0 * f64::EPSILON * d.length();
        let far = size_less(base, d, rb) - ra;
        if far > slop + (paces[a].0 - paces[b].0).length() * time {
            return None;
        }

        let template =
            |a: usize, b: usize, c: V3, r: f64, q: V3, base: V3, e: V3, against: Against| Feature {
                cause,
                surface,
                a,
                b: End::Body(b),
                number: 0,
                c,
                r,
                q,
                base,
                e,
                against,
                gap: match against {
                    Against::Face { normal, .. } => (base + e).dot(normal) - r,
                    Against::Round { radius } => size_less(base, e, radius) - r,
                },
                slop,
                side: None,
            };
        let faces = |corners: &[V3]| {
            let n = corners.len();
            let face = |i: usize| {
                let edge = corners[(i + 1) % n] - corners[i];
                let length = edge.length();
                (corners[i], Against::Face { normal: v3(edge.y, -edge.x, 0.0) / length, length })
            };
            (0..n).map(face).collect::<Vec<_>>()
        };
        let mut out: Features = vec![];
        let (pa, pb) = (&outlines[a], &outlines[b]);
        match (pa.is_empty(), pb.is_empty()) {
            (true, true) => {
                let against = Against::Round { radius: rb };
                out.push(template(a, b, V3::ZERO, ra, V3::ZERO, base, d, against));
            }
            (false, true) => {
                for &c in pa {
                    let against = Against::Round { radius: rb };
                    out.push(template(a, b, c, 0.0, V3::ZERO, base, d + c, against));
                }
                if rb < FLAT * ra {
                    for (j, (q, face)) in faces(pa).into_iter().enumerate() {
                        let mut f = template(b, a, V3::ZERO, rb, q, V3::ZERO, -(base + d) - q, face);
                        f.side = Some((true, j as u32));
                        out.push(f);
                    }
                }
            }
            (true, false) => {
                for (j, (q, face)) in faces(pb).into_iter().enumerate() {
                    let mut f = template(a, b, V3::ZERO, ra, q, V3::ZERO, d - q, face);
                    f.side = Some((false, j as u32));
                    out.push(f);
                }
                for &q in pb {
                    let against = Against::Round { radius: 0.0 };
                    out.push(template(a, b, V3::ZERO, ra, q, V3::ZERO, d - q, against));
                }
            }
            (false, false) => {
                for (on_a, s, tips, tops) in [(false, d, pa, pb), (true, -d, pb, pa)] {
                    let (a, b) = if on_a { (b, a) } else { (a, b) };
                    for (j, (q, face)) in faces(tops).into_iter().enumerate() {
                        for &c in tips {
                            let mut f = template(a, b, c, 0.0, q, V3::ZERO, s + c - q, face);
                            f.side = Some((on_a, j as u32));
                            out.push(f);
                        }
                    }
                }
            }
        }
        for (i, f) in out.iter_mut().enumerate() {
            f.number = i as u32;
        }
        Some(out)
    }

    /// Largest dip of a flat-bottomed plate into round ground, as a fraction of
    /// its width: see `FLAT`.
    pub(crate) fn sagging(&self) -> f64 {
        let round = self.bodies.iter().filter_map(|b| b.solid.round()).fold(0.0, f64::max);
        let plates = self.bodies.iter().filter(|b| matches!(b.solid, Solid::Plate { .. }));
        let widest = plates.map(|b| b.solid.reach()).filter(|r| round >= FLAT * r).fold(0.0, f64::max);
        if widest > 0.0 { widest / (4.0 * round) } else { 0.0 }
    }

    /// The surface between two bodies, if anything makes them touch.
    pub fn surface_between(&self, a: Id, b: Id) -> Option<Surface> {
        let mut found = None;
        for f in &self.forces {
            match *f {
                Force::Contact { between: Some(p), surface } if p == (a, b) || p == (b, a) => {
                    return Some(surface);
                }
                Force::Contact { between: None, surface } => found = Some(surface),
                _ => {}
            }
        }
        found
    }
}

/// |base + e| − radius, precise even when base is as large as Earth.
fn size_less(base: V3, e: V3, radius: f64) -> f64 {
    let long = base.length();
    if long == 0.0 {
        return e.length() - radius;
    }
    let total = (base + e).length();
    (2.0 * base.dot(e) + e.dot(e) + (long - radius) * (long + radius)) / (total + radius)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NewBody;
    use fs_core::Spacetime;

    fn plates(at: V3, angle: f64) -> World {
        let mut w = World::new(Spacetime::Galilean, 1.0);
        let base =
            w.add(NewBody::new("base", 1.0, Solid::rectangle(2.0, 1.0)), World::START, V3::ZERO, V3::ZERO);
        w.add(NewBody::new("top", 1.0, Solid::rectangle(1.0, 1.0)).angle(angle), base, at, V3::ZERO);
        w.add_force(Force::Contact { between: None, surface: Surface::rough(0.0, 0.5) });
        w
    }

    fn found(w: &World) -> Features {
        let still = |_| (V3::ZERO, 0.0);
        w.features(0.0, &[(V3::ZERO, 0.0); 2]).iter().flat_map(|f| touching(f, still)).collect()
    }

    #[test]
    fn a_box_on_a_box_touches_at_two_corners() {
        for (x, places) in [(0.2, [-0.3, 0.7]), (0.9, [0.4, 1.0]), (-0.5, [-1.0, 0.0])] {
            let f = found(&plates(v3(x, 1.0, 0.0), 0.0));
            assert_eq!(f.len(), 2, "{x}");
            let mut at: Vec<f64> =
                f.iter().map(|f| if f.a == 1 { f.arm_b().x } else { f.arm_a().x }).collect();
            at.sort_by(f64::total_cmp);
            assert!((at[0] - places[0]).abs() + (at[1] - places[1]).abs() < 1e-12, "{at:?}");
            assert!(f.iter().all(|f| f.normal().x.abs() < 1e-12));
        }
        assert!(found(&plates(v3(0.2, 1.1, 0.0), 0.0)).is_empty());
    }

    #[test]
    fn a_turning_corner_meets_a_face_when_geometry_says_so() {
        // The corner is √½ from the centre and points straight down at 45°.
        let w = plates(v3(0.0, 0.5 + 0.7, 0.0), 0.0);
        let turning = |e| if e == End::Body(1) { (V3::ZERO, 1.0) } else { (V3::ZERO, 0.0) };
        let all = w.features(1.0, &[(V3::ZERO, 0.0), (V3::ZERO, 1.0)]);
        let hit = first_meeting(&all[0], |e, _| turning(e), 1.0, |_| false, |_| false).unwrap();
        // Its lowest point is √½ cos(π/4 − θ) below the centre.
        let exact = fs_core::math::PI / 4.0 - fs_core::math::acos(0.7 * 2.0f64.sqrt());
        assert!((hit.after - exact).abs() < 1e-14, "{} {exact}", hit.after);
    }

    #[test]
    fn nothing_passes_through_a_thin_wall() {
        let mut w = World::new(Spacetime::Galilean, 1.0);
        let wall = NewBody::new("wall", 1.0, Solid::rectangle(1e-3, 2.0));
        let wall = w.add(wall, World::START, V3::ZERO, V3::ZERO);
        let ball = NewBody::new("ball", 1.0, Solid::Sphere { radius: 1e-3 });
        w.add(ball, wall, v3(-50.0, 0.1, 0.0), V3::ZERO);
        w.add_force(Force::Contact { between: None, surface: Surface::smooth(1.0) });
        let paces = [(V3::ZERO, 0.0), (v3(1e4, 0.0, 0.0), 0.0)];
        let all = w.features(1.0, &paces);
        let pace = |e| if e == End::Body(1) { paces[1] } else { paces[0] };
        let hit = first_meeting(&all[0], |e, _| pace(e), 1.0, |_| false, |_| false).unwrap();
        assert!((hit.after * 1e4 - (50.0 - 1.5e-3)).abs() < 1e-10);
    }

    #[test]
    fn a_ball_on_earth_is_placed_from_the_ground() {
        let mut w = World::new(Spacetime::Galilean, 1.0);
        let (_, ground) = w.add_earth();
        let ball = NewBody::new("ball", 1.0, Solid::Sphere { radius: 0.1 });
        w.add(ball, ground, v3(0.0, 0.1 + 1e-13, 0.0), V3::ZERO);
        w.add_force(Force::Contact { between: None, surface: Surface::smooth(1.0) });
        let gap = w.features(0.0, &[(V3::ZERO, 0.0); 2])[0][0].gap;
        assert!((gap - 1e-13).abs() < 1e-16, "{gap:e}");
    }
}
