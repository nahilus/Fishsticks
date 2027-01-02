//! Shapes, and where two of them press on each other. How deep they do is a
//! function of where they are, so what a push gives and takes is the same.

use crate::body::{Body, Place};
use crate::joint::{Hold, Joint};
use fs_core::V3;
use fs_core::math::{PI, atan2, cos, sin};

/// The way a body lies: where its own x and y axes point.
pub type Faces = [V3; 2];

/// A body that lies as it was made.
pub const UPRIGHT: Faces = [V3::X, V3::Y];

/// Something this much larger than a box is a ground for it.
const GROUND: f64 = 20.0;
/// Edges lie this far inside when a box meets a box. Of two that stand exactly on
/// each other, it would not be clear otherwise if one is above or beside the other.
const INSET: f64 = 0.99;
/// How much front wheels turn for each metre beside the lane, for each radian that
/// the car points away from it, and at most.
const STEERS: [f64; 3] = [0.02, 0.5, 0.5];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Ball,
    /// Half of its length, height and width, along its own axes.
    Box(V3),
    /// A box on four wheels, that looks along its own x axis.
    Car {
        half: V3,
        /// How far ahead, below and aside of the middle a front wheel touches the
        /// ground. Those at the back are as far behind.
        wheels: V3,
    },
    /// A ball with a round bowl dug into it, at the end of its own y axis.
    Bowl {
        deep: f64,
        /// From the middle of the bowl to its rim.
        wide: f64,
    },
}

/// A place where two press on each other.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    /// From the middle of the first, and from that of the second. Both are kept, since
    /// one may be a planet and the other a pebble.
    pub at: [V3; 2],
    /// The way in which the first is pushed.
    pub way: V3,
    pub deep: f64,
    pub spring: Spring,
    /// Of a wheel, which rubs only along its axle.
    pub axle: Option<V3>,
}

/// How hard it pushes back.
#[derive(Clone, Copy, Debug)]
pub enum Spring {
    /// Round against something: Hertz, F = Kδ^1.5.
    Round(f64),
    /// Flat against flat, or a tyre: F = Kδ.
    Flat(f64),
}

impl Contact {
    pub fn push(&self) -> f64 {
        match self.spring {
            Spring::Round(k) => k * self.deep * self.deep.sqrt(),
            Spring::Flat(k) => k * self.deep,
        }
    }

    pub fn energy(&self) -> f64 {
        match self.spring {
            Spring::Round(k) => 0.4 * k * self.deep * self.deep * self.deep.sqrt(),
            Spring::Flat(k) => 0.5 * k * self.deep * self.deep,
        }
    }

    /// The same, as the other one of the two feels it.
    fn turned(self) -> Self {
        Self { at: [self.at[1], self.at[0]], way: -self.way, ..self }
    }
}

impl Shape {
    /// The half lengths of what has edges.
    pub fn half(&self) -> Option<V3> {
        match *self {
            Self::Box(half) | Self::Car { half, .. } => Some(half),
            _ => None,
        }
    }

    /// Whether it matters how it lies.
    pub fn lies(&self) -> bool {
        *self != Self::Ball
    }
}

fn third(f: &Faces) -> V3 {
    f[0].cross(f[1])
}

/// How a vector looks from a body that lies like this, and back.
pub fn into(f: &Faces, v: V3) -> V3 {
    V3::new(v.dot(f[0]), v.dot(f[1]), v.dot(third(f)))
}

pub fn out_of(f: &Faces, v: V3) -> V3 {
    f[0] * v.x + f[1] * v.y + third(f) * v.z
}

/// Metres from the surface of a ball. For a large one they are taken from the end
/// of an axis of it, not from its middle, or rounding would shake what lies there.
pub fn above(radius: f64, from: V3, at: V3, large: bool) -> f64 {
    let r = at - from;
    if !large {
        return r.length() - radius;
    }
    let size = r.abs();
    let axis = if size.y >= size.x && size.y >= size.z {
        V3::Y * r.y.signum()
    } else if size.x >= size.z {
        V3::X * r.x.signum()
    } else {
        V3::Z * r.z.signum()
    };
    let near = at - (from + axis * radius);
    (2.0 * radius * axis.dot(near) + near.length_squared()) / (r.length() + radius)
}

/// Metres from a point to the surface of a body, less than none inside, and the way
/// out. `size` is how large what is there is.
pub fn surface(body: &Body, lies: &Faces, from: V3, at: V3, size: f64) -> (f64, V3) {
    let r = at - from;
    if let Some(half) = body.shape.half() {
        let p = into(lies, r);
        let near = p.clamp(-half, half);
        if near != p {
            let off = p - near;
            let far = off.length();
            return (far, out_of(lies, off / far));
        }
        let deep = half - p.abs();
        let k = if deep.x <= deep.y && deep.x <= deep.z {
            0
        } else if deep.y <= deep.z {
            1
        } else {
            2
        };
        let mut way = V3::ZERO;
        way[k] = if p[k] < 0.0 { -1.0 } else { 1.0 };
        return (-deep[k], out_of(lies, way));
    }
    let up = r.normalize_or(V3::Y);
    let high = above(body.radius, from, at, body.radius > 1e3 * size);
    let Shape::Bowl { deep, wide } = body.shape else { return (high, up) };
    let axis = lies[1];
    let near = at - (from + axis * body.radius);
    let aside = near - axis * axis.dot(near);
    let far = aside.length();
    if axis.dot(r) < 0.0 || far > 2.0 * wide {
        return (high, up);
    }
    // The ground there is s(q) high, and it is q from the middle to the nearest
    // point of it.
    let turn = PI / wide;
    let ground = |q: f64| {
        if q.abs() >= wide {
            return [0.0; 3];
        }
        let (c, s) = (cos(q * turn), sin(q * turn));
        [-0.5 * deep * (1.0 + c), 0.5 * deep * turn * s, 0.5 * deep * turn * turn * c]
    };
    let mut q = far;
    // Far above there may be more than one, so look around first.
    if (high - ground(far)[0]).abs() * deep * turn * turn > 0.2 {
        let off = |q: f64| (far - q) * (far - q) + (high - ground(q)[0]) * (high - ground(q)[0]);
        let all = (-32..=32).map(|k| f64::from(k) / 32.0 * wide).chain([far]);
        q = all.min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap_or(far);
    }
    for _ in 0..12 {
        let [s, slope, bend] = ground(q);
        let off = q - far - (high - s) * slope;
        let by = off / (1.0 + slope * slope - (high - s) * bend).max(0.2);
        q -= by;
        if by.abs() < 1e-15 * wide {
            break;
        }
    }
    let [s, slope, _] = ground(q);
    let steep = (1.0 + slope * slope).sqrt();
    let distance = ((high - s) - slope * (far - q)) / steep;
    let out = if far > 0.0 { aside / far } else { V3::ZERO };
    (distance, (up - out * slope) / steep)
}

/// Newtons a metre squared with which an edge pushes back, for each metre that it is
/// deep. With four edges that is what a flat stamp of the same size meets.
fn edge_stiffness(one: &Body, two: &Body) -> f64 {
    0.25 * one.stiff * two.stiff / (one.stiff + two.stiff)
}

/// Newtons a metre of a tyre, which gives way by 3 cm under a car on Earth.
fn tyre(car: &Body) -> f64 {
    car.mass * 9.8 / (4.0 * 0.03)
}

/// Newtons for a metre if a side of it lies flat on something, or if a car stands on
/// its wheels.
pub fn flat_stiffness(one: &Body, two: &Body) -> f64 {
    let sides = |b: &Body| b.shape.half().map(|h| 8.0 / 3.0 * (h.x + h.y + h.z));
    let least = [sides(one), sides(two)].into_iter().flatten().fold(f64::INFINITY, f64::min);
    edge_stiffness(one, two) * least
}

/// The edges of a box, as a start and a way.
fn edges(half: V3, lies: &Faces) -> [[V3; 2]; 12] {
    let axes = [lies[0] * half.x, lies[1] * half.y, third(lies) * half.z];
    let mut all = [[V3::ZERO; 2]; 12];
    let mut k = 0;
    for i in 0..3 {
        let (a, b, c) = (axes[i], axes[(i + 1) % 3], axes[(i + 2) % 3]);
        for (s, t) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            all[k] = [b * s + c * t - a, a * 2.0];
            k += 1;
        }
    }
    all
}

/// Where Gauss looks between the two ends of a line.
const LOOKS: [f64; 2] = [0.211_324_865_405_187_1, 0.788_675_134_594_812_9];

/// Edges of a box that are inside another box. How deep a point of an edge is changes
/// evenly along it, but for where another side is nearer.
fn edges_in_box(one: &Body, lies: &Faces, r: V3, two: &Body, other: &Faces, out: &mut Vec<Contact>) {
    let (Some(half), Some(room)) = (one.shape.half(), two.shape.half()) else { return };
    let k = edge_stiffness(one, two);
    for [start, along] in edges(half * INSET, lies) {
        let (p, v) = (into(other, r + start), into(other, along));
        // Six sides: how deep under each at the start, and how that changes.
        let mut sides = [[0.0; 2]; 6];
        for i in 0..3 {
            sides[2 * i] = [room[i] - p[i], -v[i]];
            sides[2 * i + 1] = [room[i] + p[i], v[i]];
        }
        let (mut from, mut to) = (0.0f64, 1.0f64);
        for [d, by] in sides {
            if by > 0.0 {
                from = from.max(-d / by);
            } else if by < 0.0 {
                to = to.min(-d / by);
            } else if d <= 0.0 {
                to = -1.0;
            }
        }
        let long = along.length();
        for _ in 0..6 {
            if to - from <= 1e-15 {
                break;
            }
            // The side that is nearest just after here, and how far that lasts.
            let deep = |s: usize, t: f64| sides[s][0] + sides[s][1] * t;
            let least = (0..6).map(|s| deep(s, from)).fold(f64::INFINITY, f64::min);
            let slack = 1e-14 * (room.x + room.y + room.z);
            let near = (0..6)
                .filter(|&s| deep(s, from) <= least + slack)
                .min_by(|&a, &b| sides[a][1].total_cmp(&sides[b][1]))
                .unwrap_or(0);
            let mut end = to;
            for s in (0..6).filter(|&s| sides[s][1] < sides[near][1]) {
                let meet = (sides[s][0] - sides[near][0]) / (sides[near][1] - sides[s][1]);
                if meet > from {
                    end = end.min(meet);
                }
            }
            let mut way = V3::ZERO;
            way[near / 2] = if near % 2 == 0 { 1.0 } else { -1.0 };
            let way = out_of(other, way);
            for look in LOOKS {
                let t = from + (end - from) * look;
                let deep = deep(near, t);
                if deep > 0.0 {
                    let spring = Spring::Flat(k * long * (end - from) * 0.5);
                    let at = start + along * t;
                    out.push(Contact { at: [at, r + at], way, deep, spring, axle: None });
                }
            }
            from = end;
        }
    }
}

/// Edges of a box that are under a ground that hardly bends along them.
fn edges_in_ground(
    one: &Body,
    lies: &Faces,
    at: V3,
    two: &Body,
    other: &Faces,
    from: V3,
    out: &mut Vec<Contact>,
) {
    let Some(half) = one.shape.half() else { return };
    let (k, size) = (edge_stiffness(one, two), one.reach());
    let look = |p: V3| surface(two, other, from, at + p, size);
    let r = at - from;
    // A round ground bends away from the plane that touches it, so what is above that
    // plane is above the ground.
    let (high, up) = look(V3::ZERO);
    // A valley bends up from it, by κr²/2 or less.
    let bends = match two.shape {
        Shape::Bowl { deep, wide } => 0.5 * deep * (PI / wide) * (PI / wide),
        _ => 0.0,
    };
    let clear = high - size * (1e-6 + bends * size);
    let known = bends * size < 0.2;
    if clear > size || known && clear > half.dot(into(lies, up).abs()) {
        return;
    }
    for [start, along] in edges(half, lies) {
        if known && clear + start.dot(up).min((start + along).dot(up)) > 0.0 {
            continue;
        }
        let [a, b, c] = [0.0, 0.5, 1.0].map(|t| -look(start + along * t).0);
        if a <= 0.0 && b <= 0.0 && c <= 0.0 {
            continue;
        }
        // Through the three goes a + pt + qt².
        let (p, q) = (4.0 * b - 3.0 * a - c, 2.0 * (a + c - 2.0 * b));
        let zero = {
            let root = (p * p - 4.0 * q * a).max(0.0).sqrt();
            let s = -0.5 * (p + if p < 0.0 { -root } else { root });
            [if s == 0.0 { f64::NAN } else { a / s }, if q == 0.0 { f64::NAN } else { s / q }]
        };
        let inside = |t: &f64| *t > 0.0 && *t < 1.0;
        let (mut from, mut to) = (0.0, 1.0);
        if a <= 0.0 {
            from = zero.into_iter().filter(inside).fold(f64::INFINITY, f64::min);
        }
        if c <= 0.0 {
            to = zero.into_iter().filter(inside).fold(f64::NEG_INFINITY, f64::max);
        }
        // Rounding may hide a zero just at an end.
        if to.is_nan() || from.is_nan() || to <= from {
            continue;
        }
        let long = along.length() * (to - from);
        for t in LOOKS.map(|t| from + (to - from) * t) {
            let p = start + along * t;
            let (far, way) = look(p);
            if far < 0.0 {
                let spring = Spring::Flat(0.5 * k * long);
                out.push(Contact { at: [p, r + p], way, deep: -far, spring, axle: None });
            }
        }
    }
}

/// The wheels of a car, and which way they roll.
#[allow(clippy::too_many_arguments)]
fn wheels(
    car: &Body,
    lies: &Faces,
    at: V3,
    two: &Body,
    other: &Faces,
    from: V3,
    lane: Option<&Joint>,
    out: &mut Vec<Contact>,
) {
    let Shape::Car { wheels, .. } = car.shape else { return };
    let turn = lane.map_or(0.0, |j| steer(j, lies, at, from, 2.0 * wheels.x));
    let front = third(lies) * cos(turn) + lies[0] * sin(turn);
    for (ahead, aside) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let p = out_of(lies, V3::new(ahead * wheels.x, -wheels.y, aside * wheels.z));
        let (far, way) = surface(two, other, from, at + p, car.reach());
        if far < 0.0 {
            let axle = if ahead > 0.0 { front } else { third(lies) };
            let axle = (axle - way * axle.dot(way)).normalize_or(V3::ZERO);
            out.push(Contact {
                at: [p, at - from + p],
                way,
                deep: -far,
                spring: Spring::Flat(tyre(car)),
                axle: Some(axle),
            });
        }
    }
}

/// How far a driver turns the front wheels to keep to the lane, to the left seen from
/// above.
fn steer(lane: &Joint, lies: &Faces, at: V3, from: V3, long: f64) -> f64 {
    let Hold::Wheels { bend } = lane.hold else { return 0.0 };
    let r = at - (from + lane.hook);
    let up = lies[1];
    let r = r - up * r.dot(up);
    let far = r.length();
    let left = up.cross(r / far.max(1e-300));
    let round = if left.dot(lies[0]) < 0.0 { -1.0 } else { 1.0 };
    let lane = left * round;
    let off = atan2(lane.cross(lies[0]).dot(up), lane.dot(lies[0]));
    (round * (long / bend + STEERS[0] * (far - bend)) - STEERS[1] * off).clamp(-STEERS[2], STEERS[2])
}

/// Whether two lie still on the same thing, or one on the other.
pub fn rest_together(joints: &[Joint], [a, b]: [usize; 2]) -> bool {
    let on = |i: usize| joints.iter().find(|j| j.rests() && j.a == i).map(|j| j.b);
    let (one, two) = (on(a), on(b));
    one == Some(b) || two == Some(a) || one.is_some() && one == two
}

/// Two on one hinge go through each other, as a blade goes past its handle. Something on
/// a hinge that stands on the ground still falls on that ground.
pub fn pinned(j: &Joint, [a, b]: [usize; 2], bodies: &[Body]) -> bool {
    let (one, two) = (bodies[a].reach(), bodies[b].reach());
    matches!(j.hold, Hold::Hinge { .. })
        && !j.broken
        && ((j.a, j.b) == (a, b) || (j.a, j.b) == (b, a))
        && one.max(two) <= GROUND * one.min(two)
}

/// Everywhere that two solids press on each other.
pub fn contacts(
    [a, b]: [usize; 2],
    bodies: &[Body],
    at: &[Place],
    lies: &[Faces],
    joints: &[Joint],
    out: &mut Vec<Contact>,
) {
    out.clear();
    let (one, two) = (&bodies[a], &bodies[b]);
    let (p, q) = (at[a].at, at[b].at);
    if !one.solid() || !two.solid() || bounds(one, two, p, q) > 0.0 {
        return;
    }
    if joints.iter().any(|j| pinned(j, [a, b], bodies)) || rest_together(joints, [a, b]) {
        return;
    }
    let r = p - q;
    let lane = |car: usize, on: usize| {
        joints.iter().find(|j| matches!(j.hold, Hold::Wheels { .. }) && (j.a, j.b) == (car, on))
    };
    let ground = |box_: &Body, b: &Body| {
        b.shape.half().is_none()
            && (matches!(b.shape, Shape::Bowl { .. }) || b.radius > GROUND * box_.reach())
    };
    match (one.shape.half(), two.shape.half()) {
        (Some(_), Some(_)) => {
            edges_in_box(one, &lies[a], r, two, &lies[b], out);
            wheels(one, &lies[a], p, two, &lies[b], q, lane(a, b), out);
            let mine = out.len();
            edges_in_box(two, &lies[b], -r, one, &lies[a], out);
            wheels(two, &lies[b], q, one, &lies[a], p, lane(b, a), out);
            out[mine..].iter_mut().for_each(|c| *c = c.turned());
        }
        (Some(_), None) if ground(one, two) => {
            edges_in_ground(one, &lies[a], p, two, &lies[b], q, out);
            wheels(one, &lies[a], p, two, &lies[b], q, lane(a, b), out);
        }
        (None, Some(_)) if ground(two, one) => {
            edges_in_ground(two, &lies[b], q, one, &lies[a], p, out);
            wheels(two, &lies[b], q, one, &lies[a], p, lane(b, a), out);
            out.iter_mut().for_each(|c| *c = c.turned());
        }
        _ => {
            // One of them is a ball for the other.
            let first = one.shape.half().is_none() && (two.shape.lies() || one.radius <= two.radius);
            let (ball, far, way) = if first {
                let (far, way) = surface(two, &lies[b], q, p, one.radius);
                (one, far - one.radius, way)
            } else {
                let (far, way) = surface(one, &lies[a], p, q, two.radius);
                (two, far - two.radius, way)
            };
            if far < 0.0 {
                let spring = Spring::Round(round_stiffness(one, two));
                let arm = way * -(ball.radius + 0.5 * far);
                let r = if first { r } else { -r };
                let c = Contact { at: [arm, r + arm], way, deep: -far, spring, axle: None };
                out.push(if first { c } else { c.turned() });
            }
        }
    }
}

/// K of F = Kδ^1.5.
pub fn round_stiffness(one: &Body, two: &Body) -> f64 {
    let radius = match (one.shape.half(), two.shape.half()) {
        (None, None) => one.radius * two.radius / (one.radius + two.radius),
        (Some(_), _) => two.radius,
        _ => one.radius,
    };
    4.0 / 3.0 * one.stiff * two.stiff / (one.stiff + two.stiff) * radius.sqrt()
}

/// Metres between balls that hold all of each. Two cannot touch while that is more
/// than none.
pub fn bounds(one: &Body, two: &Body, a: V3, b: V3) -> f64 {
    let (m, n) = (one.reach(), two.reach());
    if m >= n { above(m, a, b, m > 1e3 * n) - n } else { above(n, b, a, n > 1e3 * m) - m }
}

/// Metres between two solids. If they press on each other it is less than none, by as
/// much as they do. If not, they are at least so far apart.
pub fn apart([a, b]: [usize; 2], bodies: &[Body], at: &[Place], lies: &[Faces]) -> f64 {
    let (one, two) = (&bodies[a], &bodies[b]);
    let (p, q) = (at[a].at, at[b].at);
    let far = bounds(one, two, p, q);
    if far > 0.0 || !(one.shape.lies() || two.shape.lies()) {
        return far;
    }
    let mut all = vec![];
    contacts([a, b], bodies, at, lies, &[], &mut all);
    if let Some(deep) = all.iter().map(|c| c.deep).max_by(f64::total_cmp) {
        return -deep;
    }
    let least = 1e-9 * one.reach().min(two.reach());
    match (one.shape.half(), two.shape.half()) {
        (Some(m), Some(n)) => {
            // As far as the edges of one still have to go to the other.
            let gap = |half| between_boxes(half, [&lies[a], &lies[b]], p - q);
            gap([m * INSET, n]).min(gap([m, n * INSET])).max(least)
        }
        (None, None) => {
            let (one, two, p, q, other) =
                if two.shape.lies() { (one, two, p, q, &lies[b]) } else { (two, one, q, p, &lies[a]) };
            (surface(two, other, q, p, one.radius).0 - one.radius).max(least)
        }
        (half, _) => {
            let (one, two, p, q, lie, other) = if half.is_some() {
                (one, two, p, q, &lies[a], &lies[b])
            } else {
                (two, one, q, p, &lies[b], &lies[a])
            };
            if two.radius <= GROUND * one.reach() && !two.shape.lies() {
                return (surface(one, lie, p, q, two.radius).0 - two.radius).max(least);
            }
            let half = one.shape.half().unwrap_or_default();
            let mut far = f64::INFINITY;
            for k in 0..8 {
                let side = |bit: i32| if k & bit == 0 { -1.0 } else { 1.0 };
                let corner = out_of(lie, half * V3::new(side(1), side(2), side(4)));
                far = far.min(surface(two, other, q, p + corner, one.reach()).0);
                if let Shape::Car { wheels, .. } = one.shape {
                    let foot = out_of(lie, wheels * V3::new(side(1), -1.0, side(4)));
                    far = far.min(surface(two, other, q, p + foot, one.reach()).0);
                }
            }
            far.max(least)
        }
    }
}

/// The widest gap that can be seen between two boxes along any side of them, or
/// across an edge of each.
fn between_boxes(half: [V3; 2], lies: [&Faces; 2], r: V3) -> f64 {
    let axes = lies.map(|f| [f[0], f[1], third(f)]);
    let gap = |way: V3| {
        let long = way.length();
        if long < 1e-6 {
            return f64::NEG_INFINITY;
        }
        let shade = |b: usize| (0..3).map(|i| (axes[b][i].dot(way) * half[b][i]).abs()).sum::<f64>();
        (r.dot(way).abs() - shade(0) - shade(1)) / long
    };
    let sides = axes.iter().flatten().map(|&w| gap(w));
    let across = axes[0].iter().flat_map(|a| axes[1].iter().map(move |b| a.cross(*b)));
    sides.chain(across.map(gap)).fold(f64::NEG_INFINITY, f64::max)
}
