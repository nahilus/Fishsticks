//! What an observer measures: fields at a point, and sums of them over closed
//! surfaces and loops. No field leaves this crate without one.

use crate::lab::{Kind, Lab, Motion};
use crate::mesh::{area, middle, panel};
use crate::quadrature::{circle, disc, sphere};
use crate::shape::Shape;
use fs_core::math::PI;
use fs_core::spacetime::Event;
use fs_core::{Anchor, Axes, Id, Observer, Spacetime, V3};
use glam::DQuat;

/// E and B at one place, for one observer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Field {
    pub e: V3,
    pub b: V3,
}

/// A circle at rest for the observer. Its positive side is where `normal` points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loop {
    pub centre: V3,
    pub normal: V3,
    pub radius: f64,
}

/// An observer at one moment. Every vector it takes and gives is measured from
/// its anchor, along its axes, and at its own present.
#[derive(Clone, Debug)]
pub struct Eye<'a> {
    pub(crate) lab: &'a Lab,
    pub(crate) at: V3,
    pub(crate) u: V3,
    pub(crate) turn: DQuat,
    /// Something whose own field is left out.
    pub(crate) but: Option<usize>,
    /// Panels of metal many times their size away count as points.
    pub(crate) quick: bool,
}

/// A sum over a surface or a loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Total {
    pub value: f64,
    /// How far a coarser sum was from it.
    pub doubt: f64,
    /// The same sum with every part counted as positive.
    pub size: f64,
}

impl Total {
    /// From sums at two finenesses, each with its size.
    fn of(coarse: [f64; 2], fine: [f64; 2]) -> Self {
        Self { value: fine[0], doubt: (coarse[0] - fine[0]).abs(), size: fine[1] }
    }
}

fn add(parts: impl Iterator<Item = f64>) -> [f64; 2] {
    parts.fold([0.0, 0.0], |[sum, size], x| [sum + x, size + x.abs()])
}

impl Lab {
    /// Look from an anchor. Axes that turn follow the anchor's attitude, but the
    /// fields are those for someone who moves with it and does not turn.
    pub fn eye(&self, by: impl Into<Observer>) -> Eye<'_> {
        let by: Observer = by.into();
        let (at, u, turn) = match &by.anchor {
            Anchor::At(id) => {
                let i = id.0 as usize;
                let turn = if by.axes == Axes::Turning { self.things[i].turn } else { DQuat::IDENTITY };
                (self.things[i].at, self.velocity_of(i), turn)
            }
            // The centre of what moves freely; what is held has no say in it.
            Anchor::CentreOfMass(s) => {
                let (mut m, mut r, mut p) = (0.0, V3::ZERO, V3::ZERO);
                for id in s.ids() {
                    let t = &self.things[id.0 as usize];
                    if let Motion::Free { p: own } = t.motion {
                        let w = self.spacetime.energy_weight(own, t.mass);
                        (m, r, p) = (m + w, r + t.at * w, p + own);
                    }
                }
                if m == 0.0 { (V3::ZERO, V3::ZERO, DQuat::IDENTITY) } else { (r / m, p / m, DQuat::IDENTITY) }
            }
        };
        Eye { lab: self, at, u, turn, but: None, quick: false }
    }

    /// The starting point's view, which the solver uses.
    pub(crate) fn solver(&self, but: Option<usize>) -> Eye<'_> {
        Eye { lab: self, at: V3::ZERO, u: V3::ZERO, turn: DQuat::IDENTITY, but, quick: false }
    }
}

impl Eye<'_> {
    /// The same view, but without the field of one thing.
    pub fn without(mut self, id: Id) -> Self {
        self.but = Some(id.0 as usize);
        self
    }

    /// The same view, but with panels of metal taken as points where they are
    /// more than eight times their size away. This is off by less than 0.2 %, and
    /// far quicker. For pictures, and for sums over many places.
    pub fn quick(mut self) -> Self {
        self.quick = true;
        self
    }

    pub fn position(&self, id: Id) -> V3 {
        let t = &self.lab.things[id.0 as usize];
        let there = Event { t: 0.0, r: t.at - self.at };
        let seen = self.lab.spacetime.change_observer(there, self.u);
        // Slide along its path to the observer's present.
        self.turn.inverse() * (seen.r - self.relative_velocity(id.0 as usize) * seen.t)
    }

    pub fn velocity(&self, id: Id) -> V3 {
        self.turn.inverse() * self.relative_velocity(id.0 as usize)
    }

    /// The way its axis points: north for a magnet, and the thumb of the right
    /// hand for a coil.
    pub fn axis(&self, id: Id) -> V3 {
        self.turn.inverse() * (self.lab.things[id.0 as usize].turn * V3::Z)
    }

    /// The turn that takes a thing's own axes to the observer's.
    pub fn attitude(&self, id: Id) -> DQuat {
        self.turn.inverse() * self.lab.things[id.0 as usize].turn
    }

    /// Corners and charge per area of each panel of a piece of metal.
    pub fn panels(&self, id: Id) -> Vec<([V3; 3], f64)> {
        let back = self.turn.inverse();
        let see = |&(p, s): &([V3; 3], f64)| (p.map(|v| back * (v - self.at)), s);
        self.lab.sheet_of(id.0 as usize).iter().map(see).collect()
    }

    fn relative_velocity(&self, i: usize) -> V3 {
        self.lab.spacetime.relative_velocity(self.lab.velocity_of(i), self.u)
    }

    pub fn field(&self, r: V3) -> Field {
        self.field_at(r, 0.0)
    }

    /// The field `t` seconds from now, if everything goes on as it is moving.
    pub fn field_at(&self, r: V3, t: f64) -> Field {
        let here = self.turn * r;
        let mut sum = self.far_away();
        for i in 0..self.lab.things.len() {
            if self.but != Some(i) {
                let f = self.field_of(i, here, t);
                sum.e += f.e;
                sum.b += f.b;
            }
        }
        let back = self.turn.inverse();
        Field { e: back * sum.e, b: back * sum.b }
    }

    fn far_away(&self) -> Field {
        let f = self.lab.uniform;
        let (e, b) = match self.lab.spacetime {
            // The part of B that comes from E is of the size left out here, but
            // keeping it makes the change of observer the same as for the rest.
            Spacetime::Galilean => {
                (f.e + self.u.cross(f.b), f.b - self.u.cross(f.e) / (self.lab.nature.c * self.lab.nature.c))
            }
            _ => self.lab.spacetime.relative_fields(f.e, f.b, self.u),
        };
        Field { e, b }
    }

    /// The field that one thing makes, in axes that do not turn.
    pub(crate) fn field_of(&self, i: usize, r: V3, t: f64) -> Field {
        let (lab, thing) = (self.lab, &self.lab.things[i]);
        let nature = lab.nature;
        if thing.panels() > 0 {
            let at = r + self.at;
            let one = |(p, s): &([V3; 3], f64)| {
                let (away, size) = (at - middle(p), (p[1] - p[0]).length_squared());
                let far = away.length_squared();
                if self.quick && far > 64.0 * size {
                    away * (area(p) * s / (far * far.sqrt()))
                } else {
                    panel(p, at).1 * *s
                }
            };
            let e = lab.sheet_of(i).iter().map(one).sum::<V3>() * nature.k();
            return Field { e, b: V3::ZERO };
        }
        let Some(shape) = thing.shape() else { return Field::default() };
        if lab.is_fast() {
            return self.field_fast(i, shape, r, t);
        }
        // Slow motion: only the motion of the source past the observer counts.
        let u = lab.velocity_of(i) - self.u;
        let spin = lab.spin_of(i);
        let turn = if t == 0.0 { thing.turn } else { thing.turned(spin, t) };
        let d = r - (thing.at - self.at + u * t);
        let unit = shape.unit(turn.inverse() * d);
        let (rate, mut charge) = (lab.now.rate[i], thing.charge());
        let amps = lab.now.current[i] + rate * t;
        let mut out = Field::default();
        if let Kind::Gap { current, .. } = thing.kind {
            charge += current * t;
        }
        if charge != 0.0 {
            let e = turn * unit.e * (nature.k() * charge);
            out.e += e;
            out.b += u.cross(e) / (nature.c * nature.c);
        }
        if amps != 0.0 || rate != 0.0 {
            let scale = nature.km() * thing.turns();
            let b = turn * unit.b * (scale * amps);
            out.b += b;
            out.e -= u.cross(b) + turn * unit.a * (scale * rate);
            if spin != V3::ZERO && amps != 0.0 {
                // Each piece of the winding moves its own way.
                for p in shape.pieces(2 * lab.fineness) {
                    let (at, run) = (turn * p.at, turn * p.run);
                    let away = d - at;
                    let cube = away.length() * away.length_squared();
                    if cube > 0.0 {
                        out.e -= spin.cross(at).cross(run.cross(away) / cube) * (scale * amps);
                    }
                }
            }
        }
        out
    }

    /// The exact field of something in steady motion: found at rest with it, and
    /// changed to this observer by the Lorentz transformation.
    fn field_fast(&self, i: usize, shape: Shape, r: V3, t: f64) -> Field {
        let (lab, thing) = (self.lab, &self.lab.things[i]);
        let (space, v) = (lab.spacetime, lab.velocity_of(i));
        let start = space.change_observer(Event { t, r }, -self.u);
        let from = Event { t: start.t, r: start.r + self.at - thing.at };
        let rest = space.change_observer(from, v).r;
        let unit = shape.unit(thing.turn.inverse() * rest);
        let e = thing.turn * unit.e * (lab.nature.k() * thing.charge());
        let b = thing.turn * unit.b * (lab.nature.km() * thing.turns() * lab.now.current[i]);
        let (e, b) = space.relative_fields(e, b, -v);
        let (e, b) = space.relative_fields(e, b, self.u);
        Field { e, b }
    }

    /// Electric potential against a point far away, or for a line against one
    /// metre from it. Only charge counts, so it means something only while no
    /// magnetic field changes.
    pub fn potential(&self, r: V3) -> f64 {
        let lab = self.lab;
        let at = self.turn * r + self.at;
        let mut v = -lab.uniform.e.dot(at);
        for i in 0..lab.things.len() {
            if self.but != Some(i) {
                v += lab.potential_of(i, at);
            }
        }
        v
    }

    // ---- sums over closed surfaces and loops

    fn over_sphere(&self, centre: V3, radius: f64, n: usize, f: impl Fn(Field) -> V3) -> [f64; 2] {
        let part = |(d, w): (V3, f64)| f(self.field(centre + d * radius)).dot(d) * w * radius * radius;
        add(sphere(n).into_iter().map(part))
    }

    /// ∮E·dA over a sphere (Eq. 23.5).
    pub fn electric_flux(&self, centre: V3, radius: f64, n: usize) -> Total {
        let f = |n| self.over_sphere(centre, radius, n, |f| f.e);
        Total::of(f(n / 2), f(n))
    }

    /// ∮B·dA over a sphere (Eq. 29.20).
    pub fn magnetic_flux(&self, centre: V3, radius: f64, n: usize) -> Total {
        let f = |n| self.over_sphere(centre, radius, n, |f| f.b);
        Total::of(f(n / 2), f(n))
    }

    /// The charge inside a sphere, or `None` if its surface cuts through
    /// something charged other than a ball.
    pub fn charge_inside(&self, centre: V3, radius: f64) -> Option<f64> {
        let mut sum = 0.0;
        for id in self.lab.ids() {
            let t = &self.lab.things[id.0 as usize];
            let charge = self.lab.charge(id);
            let d = (self.position(id) - centre).length();
            match &t.kind {
                Kind::Charged { shape: Shape::Line, charge } if *charge != 0.0 => {
                    let axis = self.axis(id);
                    let off = (self.position(id) - centre).cross(axis).length();
                    if off < radius {
                        return None;
                    }
                }
                Kind::Charged { shape: Shape::Ball { radius: a }, .. } => {
                    sum += charge * shared(d, *a, radius);
                }
                Kind::Charged { shape, .. } => match (d + shape.reach() < radius, d > radius + shape.reach())
                {
                    (true, _) => sum += charge,
                    (_, true) => {}
                    _ => return None,
                },
                Kind::Gap { half, charge, .. } => {
                    for side in [1.0, -1.0] {
                        let end = self.position(id) + self.axis(id) * (side * half);
                        if (end - centre).length() < radius {
                            sum += side * charge;
                        }
                    }
                }
                Kind::Metal { mesh, .. } => {
                    let far = |v: V3| (v - centre).length();
                    let inside =
                        self.panels(id).iter().flat_map(|p| p.0).filter(|&v| far(v) < radius).count();
                    if inside == 3 * mesh.len() {
                        sum += charge;
                    } else if inside > 0 || d < radius {
                        return None;
                    }
                }
                _ => {}
            }
        }
        Some(sum)
    }

    fn round(&self, l: &Loop, n: usize, f: impl Fn(Field) -> V3) -> [f64; 2] {
        let part = |(r, ds): (V3, V3)| f(self.field(l.centre + r)).dot(ds);
        add(circle(l.radius, l.normal.normalize(), n).into_iter().map(part))
    }

    /// ∮E·ds around a loop.
    pub fn electric_round(&self, l: &Loop, n: usize) -> Total {
        let f = |n| self.round(l, n, |f| f.e);
        Total::of(f(n / 2), f(n))
    }

    /// ∮B·ds around a loop.
    pub fn magnetic_round(&self, l: &Loop, n: usize) -> Total {
        let f = |n| self.round(l, n, |f| f.b);
        Total::of(f(n / 2), f(n))
    }

    fn through(&self, l: &Loop, t: f64, n: usize, f: impl Fn(Field) -> V3) -> [f64; 2] {
        let normal = l.normal.normalize();
        let part = |(r, w): (V3, f64)| f(self.field_at(l.centre + r, t)).dot(normal) * w;
        add(disc(l.radius, normal, n).into_iter().map(part))
    }

    /// How long the scene takes to change noticeably near the loop.
    fn moment(&self, l: &Loop) -> f64 {
        let lab = self.lab;
        let mut fastest: f64 = 0.0;
        for i in 0..lab.things.len() {
            let u = self.relative_velocity(i).length();
            let d = (self.position(Id(i as u32)) - l.centre).length().max(l.radius);
            fastest = fastest.max(u / l.radius.min(d)).max(lab.spin_of(i).length());
        }
        if fastest == 0.0 { 1.0 } else { 0.005 / fastest }
    }

    fn change(&self, l: &Loop, n: usize, f: impl Fn(Field) -> V3 + Copy) -> Total {
        let h = self.moment(l);
        let slope = |n: usize| {
            let at = |k: f64| self.through(l, k * h, n, f);
            let (a, b, c, d) = (at(-2.0), at(-1.0), at(1.0), at(2.0));
            // The size is what rounding in the flux can do to its slope.
            [(a[0] - 8.0 * b[0] + 8.0 * c[0] - d[0]) / (12.0 * h), a[1].max(d[1]) / h]
        };
        Total::of(slope(n / 2), slope(n))
    }

    /// dΦ_B/dt through a loop.
    pub fn magnetic_change(&self, l: &Loop, n: usize) -> Total {
        self.change(l, n, |f| f.b)
    }

    /// dΦ_E/dt through a loop.
    pub fn electric_change(&self, l: &Loop, n: usize) -> Total {
        self.change(l, n, |f| f.e)
    }

    /// Current that crosses the flat disc of a loop, counted wire by wire.
    /// Charge that passes through at this very moment is not counted.
    pub fn current_through(&self, l: &Loop) -> f64 {
        let lab = self.lab;
        let normal = l.normal.normalize();
        let mut sum = 0.0;
        for id in lab.ids() {
            let i = id.0 as usize;
            let t = &lab.things[i];
            let (from, axis) = (self.position(id) - l.centre, self.axis(id));
            match t.kind {
                Kind::Wire { current } | Kind::Gap { current, .. } => {
                    let slope = axis.dot(normal);
                    if slope == 0.0 {
                        continue;
                    }
                    let along = -from.dot(normal) / slope;
                    let ends = matches!(t.kind, Kind::Gap { half, .. } if along.abs() > half);
                    if !ends && (from + axis * along).length() < l.radius {
                        sum += current * slope.signum();
                    }
                }
                Kind::Magnet { radius, half, .. }
                | Kind::Coil { radius, half, .. }
                | Kind::Circuit { radius, half, .. } => {
                    let amps = lab.now.current[i] * t.turns();
                    sum += amps * wound(from, axis, radius, half, normal, l.radius);
                }
                _ => {}
            }
        }
        sum
    }
}

/// How much of a ball of radius `a` lies within `b` of a point `d` away.
fn shared(d: f64, a: f64, b: f64) -> f64 {
    if d + a <= b {
        1.0
    } else if d >= a + b {
        0.0
    } else if d + b <= a {
        b * b * b / (a * a * a)
    } else {
        let lens = PI * (a + b - d) * (a + b - d) * (d * d + 2.0 * d * (a + b) - 3.0 * (a - b) * (a - b))
            / (12.0 * d);
        lens / (4.0 / 3.0 * PI * a * a * a)
    }
}

/// The part of a winding's turns that cross a disc about the origin, with sign.
fn wound(from: V3, axis: V3, a: f64, half: f64, normal: V3, radius: f64) -> f64 {
    let across = normal - axis * axis.dot(normal);
    let tilt = across.length();
    if tilt < 1e-12 || from.length() > radius + a + half {
        return 0.0;
    }
    let (steep, level) = (across / tilt, axis.cross(across / tilt));
    // Each turn is a circle, and meets the disc's plane in two points at most.
    let count = |s: f64| {
        let middle = from + axis * s;
        let along = -middle.dot(normal) / tilt;
        if along.abs() >= a {
            return 0;
        }
        let side = (a * a - along * along).sqrt();
        let inside = |w: f64| i32::from((middle + steep * along + level * w).length() < radius);
        // The current runs along axis × r, which crosses upwards where
        // axis × r · normal > 0, that is on the side of −level.
        inside(-side) - inside(side)
    };
    let n = 64;
    let place = |k: i32| half * (2.0 * f64::from(k) / f64::from(n) - 1.0);
    let mut sum = 0.0;
    for k in 0..n {
        let (mut low, mut high) = (place(k), place(k + 1));
        let (first, last) = (count(low), count(high));
        let whole = high - low;
        if first != last {
            for _ in 0..50 {
                let mid = (low + high) / 2.0;
                if count(mid) == first { low = mid } else { high = mid }
            }
        }
        let share = if first == last { 1.0 } else { (low - place(k)) / whole };
        sum += whole * (f64::from(first) * share + f64::from(last) * (1.0 - share));
    }
    sum / (2.0 * half)
}
