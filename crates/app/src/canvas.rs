//! Turns what the camera's observer measures into shapes.

use crate::app::Shown;
use crate::camera::Camera;
use crate::make::is_part;
use crate::sight::Eye;
use crate::vectors::{self, Seen};
use crate::{format, theme};
use fs_bodies::{Force, Solid, World};
use fs_core::math::{TAU, turn};
use fs_core::{Id, V3, v3};
use fs_render::{Colour, Frame};
use fs_scene::command::{Dim, Quantity};
use fs_scene::{DecorKind, Vectors};
use fs_session::Session;

/// Text is drawn by egui on top of the shapes.
pub struct Label {
    pub at: [f32; 2],
    pub text: String,
    pub colour: Colour,
    pub small: bool,
}

pub struct Picture {
    pub frame: Frame,
    pub labels: Vec<Label>,
    /// Where each body is on screen and how large, for clicking.
    pub targets: Vec<(Id, [f64; 2], f64)>,
}

/// Points per unit for each kind of arrow.
///
/// It stays the same while things speed up, slow down and turn round, so that a
/// longer arrow always means more. Only when the arrows have been too short or
/// too long for a while does it change, and then smoothly.
#[derive(Clone, Copy, Debug, Default)]
pub struct ArrowScale {
    pub now: f64,
    /// Nothing has moved yet, so the first length seen will say little.
    rest: bool,
    /// For how long they have been too short or too long, and the largest value
    /// since then.
    wait: f64,
    most: f64,
    /// On its way to this scale.
    goal: Option<f64>,
}

/// The longest arrow is made this long, and may be anything in between.
const GOOD: f64 = 90.0;
const FINE: std::ops::Range<f64> = 45.0..240.0;
/// The arrow of something that starts from rest shows where it would be after
/// this many seconds of watching.
pub const AHEAD: f64 = 0.3;
/// No arrow is drawn longer than this, such as the force of a sudden hit.
const LONGEST: f64 = 300.0;
/// Things that swing pass through rest, and most hits are over in a moment.
const SHORT_FOR: f64 = 2.5;
const LONG_FOR: f64 = 0.6;

impl ArrowScale {
    pub fn of(now: f64) -> Self {
        Self { now, ..Self::default() }
    }

    /// The scale for values up to `longest`, `since` seconds after the last
    /// picture. `natural` is the scale for things that start from rest.
    fn fit(&mut self, longest: f64, natural: Option<f64>, since: f64) -> f64 {
        if self.now == 0.0 {
            self.rest |= longest == 0.0;
            if longest > 0.0 {
                let fits = |n: &f64| self.rest || FINE.contains(&(longest * n));
                self.now = natural.filter(fits).unwrap_or(GOOD / longest);
            }
            return self.now;
        }
        let long = longest * self.now;
        if FINE.contains(&long) || longest == 0.0 {
            (self.wait, self.most) = (0.0, 0.0);
        } else {
            self.wait += since;
            self.most = self.most.max(longest);
            if self.wait > if long < FINE.start { SHORT_FOR } else { LONG_FOR } {
                self.goal = Some(GOOD / self.most);
            }
        }
        if let Some(goal) = self.goal {
            let left = fs_core::math::ln(goal / self.now);
            let step = (left * (1.0 - fs_core::math::exp(-5.0 * since))).clamp(-3.0 * since, 3.0 * since);
            self.now *= fs_core::math::exp(step);
            if left.abs() < 0.02 {
                (self.now, self.goal, self.wait, self.most) = (goal, None, 0.0, 0.0);
            }
        }
        self.now
    }

    /// Whether it needs another picture to go on.
    pub fn busy(&self) -> bool {
        self.wait > 0.0 || self.goal.is_some()
    }

    /// The arrow for `v`, in points.
    pub fn arrow(&self, v: V3) -> V3 {
        (v * self.now).clamp_length_max(LONGEST)
    }
}

/// The least a body is drawn, in points. When all are too small to see, larger
/// ones still look a little larger.
fn dot(reach: f64, smallest: f64) -> f64 {
    let more = if reach > 0.0 { fs_core::math::pow(reach / smallest, 0.14) } else { 1.0 };
    3.5 * more.clamp(1.0, 2.4)
}

struct Brush<'a> {
    camera: &'a Camera,
    ppp: f64,
    out: Picture,
}

impl Brush<'_> {
    fn point(&self, r: V3) -> [f32; 2] {
        let p = self.camera.to_screen(r);
        [(p[0] * self.ppp) as f32, (p[1] * self.ppp) as f32]
    }

    fn px(&self, points: f64) -> f32 {
        (points * self.ppp) as f32
    }

    fn visible(&self, r: V3, reach: f64) -> bool {
        let p = self.camera.to_screen(r);
        let m = reach * self.camera.scale + 20.0;
        p[0] > -m && p[1] > -m && p[0] < self.camera.size[0] + m && p[1] < self.camera.size[1] + m
    }

    /// A label just past the tip of an arrow.
    fn tip(&mut self, from: V3, tip: V3, text: String, colour: Colour) {
        let along = (tip - from).normalize_or_zero();
        let p = self.camera.to_screen(tip);
        let away = 11.0 + 0.3 * text.len() as f64 * 6.0 * along.x.abs();
        let at = [(p[0] + along.x * away) as f32, (p[1] - along.y * away) as f32];
        self.out.labels.push(Label { at, text, colour, small: true });
    }

    fn label(&mut self, r: V3, up: f64, text: String, colour: Colour, small: bool) {
        let p = self.camera.to_screen(r);
        self.out.labels.push(Label { at: [p[0] as f32, (p[1] - up) as f32], text, colour, small });
    }

    fn round(&mut self, r: V3, radius: f64, least: f64, fill: Colour, edge: Colour) {
        let on_screen = radius * self.camera.scale;
        if on_screen < 4000.0 {
            let at = self.point(r);
            // A full outline would leave no room for the colour of a dot.
            let rim = self.px(if on_screen < least { 0.7 } else { 1.6 });
            self.out.frame.disc(at, self.px(on_screen.max(least)), fill, rim, edge);
            return;
        }
        // Too large for 32-bit pixels: draw only the arc that is in view.
        let half = (self.camera.size[0] + self.camera.size[1]) / self.camera.scale;
        let to_view = self.camera.centre - r;
        let distance = to_view.length();
        if (distance - radius).abs() > half && distance > radius {
            return;
        }
        let towards = if distance > 0.0 { to_view / distance } else { V3::Y };
        let span = (half / radius).min(3.0);
        // From the nearest point of the surface, so that no digits are lost.
        let nearest = r + towards * radius;
        let mut arc: Vec<[f32; 2]> = (0..=96)
            .map(|i| {
                let a = span * (1.0 - f64::from(i) / 48.0);
                let s = fs_core::math::sin(a);
                let half_sine = fs_core::math::sin(a / 2.0);
                let side = v3(-towards.y, towards.x, 0.0) * (radius * s);
                self.point(nearest + side - towards * (2.0 * radius * half_sine * half_sine))
            })
            .collect();
        for w in arc.windows(2) {
            self.out.frame.line(w[0], w[1], 2.0 * self.ppp as f32, edge);
        }
        let deep = towards * (2.0 * half).min(radius);
        let side = v3(-towards.y, towards.x, 0.0) * half;
        arc.push(self.point(nearest - side - deep));
        arc.push(self.point(nearest + side - deep));
        self.out.frame.convex(&arc, fill);
    }
}

pub fn draw(
    session: &Session,
    camera: &Camera,
    shown: &mut Shown,
    own: &Vectors,
    selected: &[Id],
    ppp: f64,
) -> Picture {
    let world = session.world();
    let scene = session.scene();
    let by = &camera.observer;
    let size = [(camera.size[0] * ppp) as f32, (camera.size[1] * ppp) as f32];
    let frame = Frame::new(size, theme::PAPER);
    let mut b = Brush { camera, ppp, out: Picture { frame, labels: vec![], targets: vec![] } };
    let eye = Eye { session, camera };
    let place = |id: Id| eye.place(id);

    if shown.grid {
        let (major, minor) = camera.grid();
        let snap = |x: f64| (x / major).floor() * major;
        let origin = b.point(v3(snap(camera.centre.x), snap(camera.centre.y), 0.0));
        let major = (major * camera.scale * ppp) as f32;
        b.out.frame.grid(origin, [1.0, 0.0], major, minor as f32, theme::GRID);
    }

    // Large bodies first, so that small ones are drawn on top.
    let mut bodies: Vec<(usize, Id)> = world.body_ids().enumerate().collect();
    bodies.sort_by(|x, y| world.solid(y.1).reach().total_cmp(&world.solid(x.1).reach()));

    let sizes = bodies.iter().map(|b| world.solid(b.1).reach()).filter(|&r| r > 0.0);
    let smallest = sizes.fold(f64::MAX, f64::min);
    let crowded = crowded(&b, &bodies, world, selected, &place);

    let mut decorated = false;
    for &(index, id) in &bodies {
        let r = place(id);
        let solid = world.solid(id);
        let reach = solid.reach();
        let huge = reach * camera.scale > 4000.0;
        if !huge && !decorated {
            floors(&mut b, session);
            decorate(&mut b, session);
            decorated = true;
        }
        if !huge && !b.visible(r, reach) {
            continue;
        }
        // Its larger neighbour stands for both.
        let hidden = crowded.iter().find(|c| c.0 == id);
        if hidden.is_some_and(|c| c.1 < 4.0) {
            continue;
        }
        let least = dot(reach, smallest);
        let name = world.name(id);
        let part = is_part(world, id);
        let light = world.mass(id) == 0.0;
        let (fill, edge) = if light {
            (Colour::rgb(0xFFC928), Colour::rgb(0xB07A00))
        } else if name == "Earth" && huge {
            (theme::EARTH, theme::EARTH_EDGE)
        } else {
            (theme::body(name, index), theme::OUTLINE)
        };
        let edge = if selected.contains(&id) { Colour::rgb(0x2F9E5B) } else { edge };
        match solid {
            Solid::Plate { corners } => {
                let angle = world.angle(id).by(by.clone()).value;
                let points: Vec<_> = corners.iter().map(|&c| b.point(r + turn(c, angle))).collect();
                b.out.frame.convex(&points, fill);
                let width = b.px(if selected.contains(&id) { 3.0 } else { 1.6 });
                b.out.frame.outline(&points, width, edge);
            }
            _ if !huge && reach * camera.scale > 6.0 && eye.distorted(id) => {
                let rim = |i: i32| eye.beside(id, turn(V3::X * reach, f64::from(i) * TAU / 48.0));
                let points: Vec<_> = (0..48).map(|i| b.point(rim(i))).collect();
                b.out.frame.convex(&points, fill);
                b.out.frame.outline(&points, b.ppp as f32 * 1.6, edge);
            }
            _ => {
                if matches!(solid, Solid::Hoop { .. }) && !huge {
                    let ring = b.px((reach * camera.scale * 0.12).clamp(2.0, 8.0));
                    b.out.frame.disc(
                        b.point(r),
                        b.px((reach * camera.scale).max(least)),
                        fill.fade(0.12),
                        ring,
                        fill,
                    );
                } else {
                    b.round(r, reach, least, fill, edge);
                }
                if reach * camera.scale > 6.0 && !huge {
                    // A spoke, so that turning can be seen.
                    let angle = world.angle(id).by(by.clone()).value;
                    let rim = b.point(r + turn(V3::X * reach * 0.8, angle));
                    let hub = b.point(r + turn(V3::X * reach * 0.35, angle));
                    let width = b.px(1.6);
                    b.out.frame.line(hub, rim, width, theme::OUTLINE.fade(0.45));
                }
            }
        }
        if selected.contains(&id) && !huge && solid.round().is_some() {
            let (at, ring) = (b.point(r), b.px((reach * camera.scale).max(least) + 5.0));
            b.out.frame.disc(at, ring, Colour::NONE, b.ppp as f32 * 2.0, Colour::rgb(0x2F9E5B));
        }
        if !huge && hidden.is_none() {
            b.out.targets.push((id, camera.to_screen(r), (reach * camera.scale).max(9.0)));
            // The bar below names a selected object, and its handles need the room.
            if shown.names && !(part || selected.contains(&id) && !session.playing) {
                let high = match solid {
                    Solid::Plate { corners } => {
                        let angle = world.angle(id).by(by.clone()).value;
                        corners.iter().map(|&c| turn(c, angle).y).fold(0.0, f64::max)
                    }
                    _ => reach,
                };
                let up = (high * camera.scale).max(least) + 12.0;
                b.label(r, up, name.to_owned(), theme::OUTLINE, false);
            }
            if shown.clocks
                && !light
                && let Some(g) = eye.glimpse(id)
            {
                let down = -(reach * camera.scale).max(least) - 13.0;
                b.label(r, down, format::time(g.proper), theme::MOMENTUM, true);
            }
        }
    }

    for f in world.forces() {
        match *f {
            Force::Spring { a, b: end, rest, .. } => coil(&mut b, place(a), place(end), rest),
            Force::Rod { a, b: end, .. } => {
                let (p, q) = (b.point(place(a)), b.point(place(end)));
                b.out.frame.line(p, q, b.ppp as f32 * 3.0, Colour::rgb(0x55706A));
                b.out.frame.disc(q, b.ppp as f32 * 4.0, theme::PAPER, b.ppp as f32 * 1.6, theme::OUTLINE);
            }
            Force::Pivot { a, .. } => {
                let at = b.point(place(a));
                b.out.frame.disc(at, b.px(4.0), theme::PAPER, b.px(1.6), theme::OUTLINE);
            }
            Force::Wall { anchor, normal, half, .. } => {
                let side = v3(-normal.y, normal.x, 0.0) * half.min(1e3 / camera.scale);
                let (p, q) = (b.point(eye.beside(anchor, side)), b.point(eye.beside(anchor, -side)));
                b.out.frame.line(p, q, b.ppp as f32 * 5.0, Colour::rgb(0x55706A));
            }
            Force::Field { b: field, .. } if field.z != 0.0 => {
                // Dots point out of the page, as in the book's figures.
                let gap = 64.0;
                let (across, down) = ((camera.size[0] / gap) as i32, (camera.size[1] / gap) as i32);
                for (i, j) in (0..=across).flat_map(|i| (0..=down).map(move |j| (i, j))) {
                    let at = [b.px((f64::from(i) + 0.5) * gap), b.px((f64::from(j) + 0.5) * gap)];
                    let blue = Colour::rgb(0x3C7DD9).fade(0.45);
                    if field.z > 0.0 {
                        b.out.frame.disc(at, b.px(2.5), blue, 0.0, blue);
                    } else {
                        let d = b.px(4.0);
                        b.out.frame.line([at[0] - d, at[1] - d], [at[0] + d, at[1] + d], b.px(1.5), blue);
                        b.out.frame.line([at[0] - d, at[1] + d], [at[0] + d, at[1] - d], b.px(1.5), blue);
                    }
                }
            }
            _ => {}
        }
    }

    if shown.paths {
        for (index, id) in world.body_ids().enumerate() {
            if !(scene.traced.contains(&id) || selected.contains(&id)) {
                continue;
            }
            let colour = theme::body(world.name(id), index);
            let mut path = session.history().path(world, id, by, session.step_number());
            if let Some(trail) = shown.trail {
                let from = session.step_number().saturating_sub((trail / world.step_size()) as u64);
                path.retain(|p| p.0 >= from);
            }
            path.push((session.step_number(), Some(place(id))));
            // Skip points closer than 2 pixels.
            let mut last: Option<[f32; 2]> = None;
            let end = path.len() - 1;
            for (i, (_, r)) in path.into_iter().enumerate() {
                let Some(r) = r else {
                    last = None;
                    continue;
                };
                let p = b.point(r);
                if let Some(q) = last {
                    let far = (p[0] - q[0]).abs() + (p[1] - q[1]).abs();
                    if far < 2.0 && i != end {
                        continue;
                    }
                    if far < 1e5 {
                        b.out.frame.line(q, p, b.ppp as f32 * 2.0, colour.fade(0.55));
                    }
                }
                last = Some(p);
            }
        }
    }

    bodies.retain(|b| crowded.iter().all(|c| c.0 != b.1));
    arrows(&mut b, session, shown, own, selected, &bodies);
    b.out
}

/// Bodies too small to see at this zoom and right beside a larger one, with how
/// far apart they are in points. Names and arrows on both could not be read.
fn crowded(
    b: &Brush,
    bodies: &[(usize, Id)],
    world: &World,
    selected: &[Id],
    place: &impl Fn(Id) -> V3,
) -> Vec<(Id, f64)> {
    let mut out: Vec<(Id, f64)> = vec![];
    let reach = |id: Id| world.solid(id).reach();
    for (i, &(_, id)) in bodies.iter().enumerate() {
        if reach(id) * b.camera.scale > 3.5 || selected.contains(&id) {
            continue;
        }
        let near = bodies[..i]
            .iter()
            .filter(|l| reach(l.1) > 2.0 * reach(id) && reach(l.1) * b.camera.scale < 30.0)
            .filter(|l| out.iter().all(|c| c.0 != l.1))
            .map(|l| (place(l.1) - place(id)).length() * b.camera.scale)
            .fold(f64::MAX, f64::min);
        if near < 30.0 {
            out.push((id, near));
        }
    }
    out
}

/// Solid ground, slopes and belts: everything behind their surface.
fn floors(b: &mut Brush, session: &Session) {
    let world = session.world();
    let camera = b.camera;
    let eye = Eye { session, camera };
    let axes = world.axes_angle(&camera.observer);
    let far = (camera.size[0] + camera.size[1]) / camera.scale;
    for f in world.forces() {
        let &Force::Floor { anchor, normal, .. } = f else { continue };
        let body = world.owner(anchor).map_or(0.0, |id| world.angle(id).by(World::START).value);
        let up = turn(normal, body - axes);
        let side = v3(up.y, -up.x, 0.0);
        let foot = eye.place(anchor);
        // The point of the surface nearest to the middle of the view.
        let near = camera.centre + up * (foot - camera.centre).dot(up);
        if (near - camera.centre).length() > far && (camera.centre - foot).dot(up) > 0.0 {
            continue;
        }
        let ends = [near - side * far, near + side * far];
        let deep = up * (2.0 * far);
        let area = [ends[0], ends[1], ends[1] - deep, ends[0] - deep].map(|r| b.point(r));
        b.out.frame.convex(&area, theme::EARTH);
        b.out.frame.line(area[0], area[1], b.px(2.0), theme::EARTH_EDGE);
        if world.owner(anchor).is_none() {
            // Marks that move with the surface.
            let (gap, _) = camera.grid();
            let along = (near - foot).dot(side);
            let first = ((along - far) / gap).ceil() as i64;
            let last = ((along + far) / gap).floor() as i64;
            for i in first..=last.min(first + 400) {
                let top = foot + side * (i as f64 * gap);
                let low = top - (up + side) * (0.25 * gap);
                let (p, q) = (b.point(top), b.point(low));
                b.out.frame.line(p, q, b.px(2.0), theme::EARTH_EDGE);
            }
        }
    }
}

fn decorate(b: &mut Brush, session: &Session) {
    let (scene, camera) = (session.scene(), b.camera);
    let eye = Eye { session, camera };
    let place = |id: Id| eye.place(id);
    for d in &scene.decor {
        let r = place(d.anchor);
        let at = |x: f64, y: f64| r + d.at + v3(x, y, 0.0);
        match d.kind {
            DecorKind::Tree { height } => {
                if b.visible(at(0.0, 0.0), height) && height * camera.scale > 6.0 {
                    let (foot, top) = (b.point(at(0.0, 0.0)), b.point(at(0.0, height * 0.55)));
                    b.out.frame.line(foot, top, b.ppp as f32 * 3.0, theme::DECOR);
                    let (crown, radius) = (b.point(at(0.0, height * 0.7)), b.px(height * 0.2 * camera.scale));
                    let leaf = Colour::rgb(0xC6D8B9);
                    b.out.frame.disc(crown, radius, leaf, 0.0, leaf);
                }
            }
            DecorKind::Post { height } => {
                if b.visible(at(0.0, 0.0), height) {
                    let (foot, top) = (b.point(at(0.0, 0.0)), b.point(at(0.0, height)));
                    b.out.frame.line(foot, top, b.px((0.4 * camera.scale).clamp(3.0, 12.0)), theme::DECOR);
                }
            }
            DecorKind::Truck { length, height } => {
                if !b.visible(at(0.0, 0.0), length) {
                    continue;
                }
                let width = b.px(3.0);
                let steel = Colour::rgb(0x55706A);
                let l = length / 2.0;
                let corners =
                    [(-l, height), (-l, 0.0), (l, 0.0), (l, height)].map(|(x, y)| b.point(at(x, y)));
                for w in corners.windows(2) {
                    b.out.frame.line(w[0], w[1], width, steel);
                }
                let cab = [(l + 0.1, 0.0), (l + 1.5, 0.0), (l + 1.5, 0.9), (l + 1.0, 1.7), (l + 0.1, 1.7)];
                let cab: Vec<_> = cab.iter().map(|&(x, y)| b.point(at(x, y))).collect();
                b.out.frame.convex(&cab, Colour::rgb(0x8FB3A8));
                b.out.frame.outline(&cab, b.ppp as f32 * 1.6, steel);
                for x in [-l + 0.7, l + 0.8] {
                    let (hub, radius) = (b.point(at(x, -0.5)), b.px(0.5 * camera.scale));
                    b.out.frame.disc(hub, radius, Colour::rgb(0x3A4743), 0.0, steel);
                    b.out.frame.disc(hub, radius * 0.4, Colour::rgb(0xC9D3CE), 0.0, steel);
                }
            }
        }
    }
}

fn arrows(
    b: &mut Brush,
    session: &Session,
    shown: &mut Shown,
    own: &Vectors,
    selected: &[Id],
    bodies: &[(usize, Id)],
) {
    let world = session.world();
    let by = &b.camera.observer;
    let chosen: Vec<Id> = bodies
        .iter()
        .map(|&(_, id)| id)
        .filter(|&id| world.solid(id).reach() * b.camera.scale < 4000.0)
        .filter(|id| selected.contains(id) || selected.is_empty() && !is_part(world, *id))
        .collect();
    let eye = Eye { session, camera: b.camera };
    let place = |id: Id| eye.place(id);
    // Something at rest still trembles by rounding. An arrow is drawn only for
    // motion that would shift the picture by a fiftieth of a point in a second
    // of watching.
    let pace = b.camera.scale * session.speed;
    let moves = |id: Id| eye.velocity(id).length() * pace > 0.02;
    let own = vectors::seen(&eye, own);
    // Vectors in the same unit share one scale, so that v.x and v.y add up to v.
    let sized = |b: &Brush, dim: Dim| {
        let same = own.iter().filter(|s| s.dim == dim && b.visible(s.from, 0.0));
        same.map(|s| flat(s.value).length()).fold(0.0, f64::max)
    };
    let kinds = [
        (shown.velocity, theme::VELOCITY, "v", Quantity::Velocity),
        (shown.momentum, theme::MOMENTUM, "p", Quantity::Momentum),
        (shown.acceleration, theme::ACCELERATION, "a", Quantity::Acceleration),
    ];
    for (k, (on, colour, name, quantity)) in kinds.into_iter().enumerate() {
        let also = sized(b, quantity.dim());
        if !on && also == 0.0 {
            continue;
        }
        let value = |id: Id| match k {
            0 => eye.velocity(id),
            1 => world.momentum(id).by(by.clone()).value,
            _ => world.acceleration(id).by(by.clone()).value,
        };
        let seen = |&(id, v): &(Id, V3)| match k {
            0 | 1 => moves(id),
            _ => v.length() * pace * session.speed > 0.02,
        };
        let all: Vec<(Id, V3)> = chosen.iter().map(|&id| (id, value(id))).filter(seen).collect();
        let all = if on { all } else { vec![] };
        // What is out of sight must not shrink the arrows that can be seen.
        let inside = all.iter().filter(|v| b.visible(place(v.0), 0.0));
        let longest = inside.map(|v| v.1.length()).fold(also, f64::max);
        // It keeps still while someone pulls at the tip.
        if !shown.hold {
            let natural = (k == 0).then_some(AHEAD * pace);
            shown.scales[k].fit(longest, natural, shown.since);
        }
        let scale = shown.scales[k];
        for (id, v) in all {
            if let Some(tip) =
                arrow(b, place(id), if shown.hold { v * scale.now } else { scale.arrow(v) }, colour, false)
            {
                b.tip(place(id), tip, name.into(), colour);
            }
        }
    }
    if shown.fictitious {
        let all: Vec<_> = chosen.iter().map(|&id| (id, world.fictitious(id, by))).collect();
        let longest = all.iter().flat_map(|(_, f)| f).map(|f| f.1.length()).fold(0.0, f64::max);
        let real = |id: Id| world.acceleration(id).by(by.clone()).value.length();
        let largest = chosen.iter().map(|&id| real(id)).fold(0.0, f64::max);
        // Such as Earth's recoil from a ball: far too small to draw.
        let mut scale = ArrowScale::default();
        if longest > 1e-9 && longest > 1e-3 * largest {
            shown.scales[4].fit(longest, None, shown.since);
            scale = shown.scales[4];
        }
        for (id, terms) in all {
            for (name, a) in terms {
                if let Some(tip) = arrow(b, place(id), scale.arrow(a), theme::ACCELERATION, true) {
                    b.tip(place(id), tip, name.into(), theme::ACCELERATION);
                }
            }
        }
    }
    let also = sized(b, Quantity::Force.dim());
    if shown.forces {
        for c in world.contacts() {
            let at = b.point(place(c.a) + turn(c.arm, -world.axes_angle(by)));
            b.out.frame.disc(at, b.px(3.5), theme::PAPER, b.px(2.0), theme::FORCE);
        }
        let all: Vec<_> = chosen.iter().map(|&id| (id, world.forces_on(id))).collect();
        let longest = all.iter().flat_map(|(_, f)| f).map(|f| f.force.length()).fold(also, f64::max);
        shown.scales[3].fit(longest, None, shown.since);
        let scale = shown.scales[3];
        let axes = world.axes_angle(by);
        for (id, forces) in all {
            for f in forces {
                let from = place(id) + turn(f.arm, -axes);
                if let Some(tip) = arrow(b, from, scale.arrow(turn(f.force, -axes)), theme::FORCE, false) {
                    let text = match f.by {
                        Some(other) => format!("{} by {}", f.name, world.name(other)),
                        None => f.name.to_owned(),
                    };
                    b.tip(from, tip, text, theme::FORCE);
                }
            }
        }
    } else if also > 0.0 {
        shown.scales[3].fit(also, None, shown.since);
    }
    for s in &own {
        // A place is as long as it is in the scene.
        if vectors::is_place(s.dim) {
            place_arrow(b, s);
            continue;
        }
        let known = kinds.iter().position(|k| k.3.dim() == s.dim);
        let known = known.or((s.dim == Quantity::Force.dim()).then_some(3));
        let v = match known {
            Some(0) if shown.hold => s.value * shown.scales[0].now,
            Some(k) => shown.scales[k].arrow(flat(s.value)),
            None => {
                let i = shown.more_scales.iter().position(|m| m.0 == s.dim).unwrap_or_else(|| {
                    shown.more_scales.push((s.dim, ArrowScale::default()));
                    shown.more_scales.len() - 1
                });
                // Once for each unit, at its first vector.
                if own.iter().find(|o| o.dim == s.dim).is_some_and(|o| std::ptr::eq(o, s)) {
                    shown.more_scales[i].1.fit(sized(b, s.dim), None, shown.since);
                }
                shown.more_scales[i].1.arrow(flat(s.value))
            }
        };
        if let Some(tip) = arrow(b, s.from, v, s.colour, false) {
            b.tip(s.from, tip, s.label.clone(), s.colour);
        }
    }
}

fn flat(v: V3) -> V3 {
    v3(v.x, v.y, 0.0)
}

/// An arrow in metres, such as from the centre of the Earth to a ball. Only the
/// part near the view is drawn, since pixels far away have too few digits.
fn place_arrow(b: &mut Brush, s: &Seen) {
    let v = flat(s.value);
    let centre = b.camera.centre;
    let far = 2.0 * (b.camera.size[0] + b.camera.size[1]) / b.camera.scale;
    let length = v.length();
    if length * b.camera.scale < 3.0 {
        return;
    }
    let along = v / length;
    let near = (centre - s.from).dot(along);
    let (start, end) = ((near - far).clamp(0.0, length), (near + far).clamp(0.0, length));
    let (from, tip) = (s.from + along * start, s.from + along * end);
    if (from + along * (near - start) - centre).length() > far || end <= start {
        return;
    }
    if let Some(tip) = arrow(b, from, (tip - from) * b.camera.scale, s.colour, false) {
        b.tip(from, tip, s.label.clone(), s.colour);
    }
}

/// `v` is in points. Returns the tip, unless the arrow is too short to see.
fn arrow(b: &mut Brush, from: V3, v: V3, colour: Colour, dashed: bool) -> Option<V3> {
    let flat = v3(v.x, v.y, 0.0);
    if flat.length() < 3.0 {
        return None;
    }
    let tip = from + flat / b.camera.scale;
    let (p, q) = (b.point(from), b.point(tip));
    let dash = if dashed { b.px(5.0) } else { 0.0 };
    b.out.frame.arrow(p, q, b.ppp as f32 * 3.0, dash, colour);
    Some(tip)
}

fn coil(b: &mut Brush, from: V3, to: V3, rest: f64) {
    let d = to - from;
    let length = d.length();
    if length == 0.0 {
        return;
    }
    let (along, side) = (d / length, v3(-d.y, d.x, 0.0) / length);
    let turns = 9;
    let half = (rest * 0.09).max(length * 0.01);
    let mut last = b.point(from);
    for i in 1..=turns * 2 + 1 {
        let t = f64::from(i) / f64::from(turns * 2 + 1);
        let swing = if i == turns * 2 + 1 { 0.0 } else { half * if i % 2 == 0 { 1.0 } else { -1.0 } };
        let next = b.point(from + along * (length * t) + side * swing);
        b.out.frame.line(last, next, b.ppp as f32 * 1.8, Colour::rgb(0x55706A));
        last = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays a value over time at 60 pictures a second. Returns the lengths.
    fn play(scale: &mut ArrowScale, seconds: f64, value: impl Fn(f64) -> f64) -> Vec<f64> {
        let show = |i: usize| {
            let v = value(i as f64 / 60.0);
            scale.fit(v, Some(20.0), 1.0 / 60.0);
            scale.arrow(V3::X * v).length()
        };
        (0..(seconds * 60.0) as usize).map(show).collect()
    }

    #[test]
    fn an_arrow_that_passes_through_nothing_does_not_jump() {
        let mut scale = ArrowScale::default();
        let swing = |t: f64| 3.0 * fs_core::math::cos(2.0 * t).abs();
        let long = play(&mut scale, 30.0, swing);
        for (i, x) in long.iter().enumerate() {
            assert!((x - 20.0 * swing(i as f64 / 60.0)).abs() < 1e-9, "{i}: {x}");
        }
    }

    #[test]
    fn from_rest_an_arrow_grows_with_the_speed() {
        let mut scale = ArrowScale::default();
        let long = play(&mut scale, 1.0, |t| 9.8 * t);
        assert!(long.windows(2).all(|w| w[1] > w[0]) && long[59] < 240.0);
    }

    #[test]
    fn arrows_too_short_or_too_long_change_smoothly() {
        for value in [0.05, 400.0] {
            let mut scale = ArrowScale::of(20.0);
            let long = play(&mut scale, 8.0, |_| value);
            assert!((long[479] - GOOD).abs() < 2.0, "{value}: {}", long[479]);
            assert!(long.windows(2).all(|w| (w[1] - w[0]).abs() < 20.0), "{value}");
            assert!(!scale.busy());
        }
        // One hit does not make all other arrows vanish.
        let mut scale = ArrowScale::of(20.0);
        play(&mut scale, 4.0, |t| if (t - 2.0).abs() < 0.02 { 1e5 } else { 3.0 });
        assert_eq!(scale.now, 20.0);
    }

    /// A person's own `v.x` and `v.y` are the sides of the triangle whose long
    /// side is the built-in velocity arrow.
    #[test]
    fn parts_of_a_vector_are_drawn_to_the_same_scale() {
        let text = "scene \"x\"\ncreate ball Ball at (0, 0) m -v (3, 4) m/s -m 2 kg -r 0.1 m\n\
                    arrow Ball v.x\narrow Ball v.y\narrow Ball p.x = m*v.x\narrow Ball r(Ball)\n";
        let scene = fs_scene::command::read_script(text).unwrap();
        let camera = Camera {
            observer: scene.view.clone(),
            sight: Default::default(),
            centre: V3::ZERO,
            scale: 50.0,
            size: [900.0, 600.0],
        };
        let mut shown = Shown { momentum: true, ..Default::default() };
        let picture = draw(&Session::new(scene.clone()), &camera, &mut shown, &scene.vectors, &[], 1.0);
        let tip = |name: &str| {
            let l = picture.labels.iter().find(|l| l.text == name).unwrap_or_else(|| panic!("no {name}"));
            [l.at[0] - 450.0, 300.0 - l.at[1]]
        };
        let ([x, _], [_, y], [p, _]) = (tip("v.x"), tip("v.y"), tip("p.x"));
        let (v, m) = (shown.scales[0].now as f32, shown.scales[1].now as f32);
        assert!(x > 3.0 * v && x < 3.0 * v + 25.0, "{x} for {}", 3.0 * v);
        assert!(y > 4.0 * v && y < 4.0 * v + 25.0, "{y} for {}", 4.0 * v);
        assert!(p > 6.0 * m && p < 6.0 * m + 25.0, "{p} for {}", 6.0 * m);
        assert!(shown.more_scales.is_empty());
    }

    #[test]
    fn no_arrow_jumps_in_any_scene() {
        for p in fs_scene::PRESETS {
            let mut session = Session::new((p.build)());
            let scene = session.scene();
            let camera = Camera {
                observer: scene.view.clone(),
                sight: Default::default(),
                centre: scene.centre,
                scale: 500.0 / scene.height,
                size: [900.0, 600.0],
            };
            let mut shown =
                Shown { momentum: true, acceleration: true, since: 1.0 / 60.0, ..Default::default() };
            session.playing = true;
            for i in 0..600 {
                let before = shown.scales;
                draw(&session, &camera, &mut shown, &Vectors::default(), &[], 1.0);
                let world = session.world();
                for id in world.body_ids().filter(|&id| !is_part(world, id)) {
                    let v = Eye { session: &session, camera: &camera }.velocity(id);
                    let (old, new) = (before[0], shown.scales[0]);
                    let jump = (old.arrow(v) - new.arrow(v)).length();
                    assert!(old.now == 0.0 || jump < 20.0, "{} at {i}: {jump} points", p.id);
                }
                session.advance(1.0 / 60.0, || false);
            }
        }
    }
}
