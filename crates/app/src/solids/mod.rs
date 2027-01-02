//! Solids in three dimensions: what is drawn, and what a hand can do. The
//! physics is in `crates/sims/solids`. See docs/app/labs.md.

mod look;

use crate::camera::Camera;
use crate::camera3::Camera3;
use crate::fields::picture::{Picture, blend};
use crate::fields::steer;
use crate::icons::{self, Icon};
use crate::lab::{Edit, Lab};
use crate::theme;
use eframe::egui::{self, Color32, Painter, PointerButton, Pos2, Rect, Response, Stroke, Ui, Vec2};
use fs_core::math::{TAU, cos, sin};
use fs_core::{Id, Observer, V3, v3};
use fs_laws::{Verdict, check_solids};
use fs_session::Step;
use fs_solids::presets::{self, Setting};
use fs_solids::{Change, DQuat, NewBody, World};
use look::{Facet, Look, facets};
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

const START: Id = World::START;
/// How strong a hand is, in weights of what it holds.
const GRIP: f64 = 40.0;
/// Distance from an object to its handles, and the size of those, in points.
const PAD: f32 = 16.0;
const HANDLE: f32 = 13.0;

/// What is shown besides the solids.
#[derive(Clone, Copy, PartialEq)]
struct Shown {
    spin: bool,
    presses: bool,
    velocity: bool,
}

/// What the pointer holds.
#[derive(Clone, Copy, PartialEq)]
enum Hold {
    Nothing,
    View,
    Slide,
    /// A body, by a place in its own axes, and whether anything has moved yet.
    Body(Id, V3, bool),
    /// Its handle to turn it.
    Turn(Id, bool),
    /// Its handle to resize it: how far from the middle the pointer was, and the
    /// size so far.
    Size(Id, f64, f64, bool),
}

/// The step, the observer and the solid that laws were last checked for.
type Asked = (u64, Id, Option<Id>);

/// Points on the screen between two places on it.
fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1])).sqrt()
}

/// Shared between copies, so that rewinding does not move the camera.
struct View {
    camera: Camera3,
    by: Id,
    shown: Shown,
    picked: Option<Id>,
    hold: Hold,
    laws: Option<(Asked, Vec<Verdict>)>,
    /// A value is being changed, and undo should take it back as one.
    changing: bool,
    running: bool,
}

/// What a hand wants of a body for the next steps.
#[derive(Clone, Copy)]
enum Hand {
    /// Its place, in its own axes, is to go here.
    Leads(Id, V3, V3),
    /// It is to turn on by this much, in radians, with its centre kept here.
    Turns(Id, V3, V3),
}

/// Where motion was turned into heat a moment ago.
#[derive(Clone, Copy)]
struct Flash {
    step: u64,
    at: V3,
    heat: f64,
}

#[derive(Clone)]
struct Home {
    id: Id,
    at: V3,
    turn: DQuat,
}

#[derive(Clone)]
pub struct SolidLab {
    world: World,
    about: &'static str,
    hint: Option<(&'static str, &'static str)>,
    /// The body that the laws are about when none is picked.
    subject: Option<Id>,
    centre: V3,
    reach: f64,
    speed: f64,
    looks: BTreeMap<Id, (Look, Color32)>,
    homes: Vec<Home>,
    hand: Option<Hand>,
    flashes: VecDeque<Flash>,
    /// The largest spin to begin with, for the length of its arrow.
    most_spin: f64,
    view: Rc<RefCell<View>>,
}

/// A thing to drag in: its icon, name, look, and how to make it.
type Slot = (Icon, &'static str, Look, fn(&str) -> NewBody);

const SLOTS: [Slot; 8] = [
    (Icon::Ball, "Ball", Look::BeachBall, |n| NewBody::new(n, 0.3, fs_solids::Shape::ball(0.07))),
    (Icon::Block, "Block", Look::Plain, |n| NewBody::new(n, 0.5, fs_solids::Shape::block(0.16, 0.12, 0.16))),
    (Icon::Can, "Can", Look::Can, |n| NewBody::new(n, 0.1, fs_solids::Shape::cylinder(0.05, 0.14))),
    (Icon::Top, "Top", Look::Top, presets::top),
    (Icon::Hoop, "Ring", Look::Plain, |n| NewBody::new(n, 0.2, fs_solids::Shape::tube(0.1, 0.07, 0.04))),
    (Icon::Ramp, "Ramp", Look::Plain, presets::ramp),
    (Icon::Domino, "Domino", Look::Domino, presets::domino),
    (Icon::Phone, "Phone", Look::Phone, presets::phone),
];

impl SolidLab {
    pub fn boxed(build: fn() -> Setting) -> Box<dyn Lab> {
        Box::new(Self::open(build))
    }

    fn open(build: fn() -> Setting) -> Self {
        let s = build();
        let mut camera = Camera3::over(START.into(), s.centre, s.reach);
        [camera.yaw, camera.pitch] = s.eye;
        let look = |id: Id| {
            let name = s.world.name(id);
            let is = |what: &str| name.starts_with(what);
            match s.world.shape(id) {
                fs_solids::Shape::Ball { .. } => Look::BeachBall,
                _ if is("Can") => Look::Can,
                _ if is("Domino") => Look::Domino,
                _ if is("Wheel") => Look::Wheel,
                _ if is("Top") => Look::Top,
                _ if name.ends_with("way") => Look::Phone,
                _ => Look::Plain,
            }
        };
        let looks = s.world.bodies().enumerate().map(|(n, i)| (i, (look(i), look::colour(look(i), n))));
        let looks = looks.collect();
        let home = |id| Home { id, at: s.world.position(id, START), turn: s.world.attitude(id) };
        let homes = s.world.bodies().map(home).collect();
        let alone = !s.world.has_floor() || !s.world.pins().is_empty();
        let subject = s.hint.filter(|_| alone).and_then(|h| s.world.find(h.0));
        let view = View {
            camera,
            by: START,
            shown: Shown { spin: s.spin, presses: s.presses, velocity: false },
            picked: None,
            hold: Hold::Nothing,
            laws: None,
            changing: false,
            running: true,
        };
        Self {
            most_spin: s.world.bodies().map(|i| s.world.spin(i).length()).fold(0.0, f64::max),
            about: s.about,
            hint: s.hint,
            subject,
            centre: s.centre,
            reach: s.reach,
            speed: s.speed,
            looks,
            homes,
            hand: None,
            flashes: VecDeque::new(),
            view: Rc::new(RefCell::new(view)),
            world: s.world,
        }
    }

    // ---- hands ----------------------------------------------------------

    fn hung(&self, id: Id) -> bool {
        self.world.pins().iter().any(|p| p.body == id || p.to == id)
    }

    /// Hands act for the next step.
    fn hands(&mut self) {
        let h = self.world.step_size();
        // A hand catches up in about a twentieth of a second of watching.
        let lag = (0.05 * self.speed).max(3.0 * h);
        let id = match self.hand {
            Some(Hand::Leads(id, ..) | Hand::Turns(id, ..)) => id,
            None => return,
        };
        if !self.world.exists(id) {
            self.hand = None;
            return;
        }
        let most = GRIP * 9.8 * self.world.mass(id) * h;
        let fastest = 14.0 * self.reach / self.speed;
        match &mut self.hand {
            Some(Hand::Leads(_, place, to)) => {
                let gap = *to - self.world.point(id, *place, START);
                let velocity = (gap / lag).clamp_length_max(fastest);
                self.world.pull(id, *place, velocity, most);
                // What hangs from a hand soon stops swinging.
                if self.world.has_floor() && !self.world.pins().iter().any(|p| p.body == id) {
                    let spin = self.world.turning(id) * (1.0 - h / (0.12 * self.speed).max(2.0 * h));
                    self.world.change(id, Change::Spin(spin));
                }
            }
            Some(Hand::Turns(_, left, keep)) => {
                let spin = (*left / lag).clamp_length_max(60.0);
                *left -= spin * h;
                if !self.world.pins().iter().any(|p| p.body == id) {
                    let gap = *keep - self.world.position(id, START);
                    self.world.pull(id, V3::ZERO, (gap / lag).clamp_length_max(fastest), most);
                }
                self.world.change(id, Change::Spin(spin));
            }
            None => {}
        }
    }

    /// Bring back what has gone far away, and drop what was added.
    fn bring_back(&mut self) {
        if !self.world.step_number().is_multiple_of(50) || self.hand.is_some() {
            return;
        }
        let far = |w: &World, id| (w.position(id, START) - self.centre).length();
        let away: Vec<Id> = self.world.bodies().filter(|&i| far(&self.world, i) > 3.0 * self.reach).collect();
        for id in away {
            match self.homes.iter().find(|h| h.id == id) {
                Some(home) => {
                    self.world.change(id, Change::Velocity { velocity: V3::ZERO, by: START });
                    self.world.change(id, Change::Spin(V3::ZERO));
                    self.world.change(id, Change::Turn(home.turn));
                    self.world.change(id, Change::Place(home.at));
                }
                None => self.world.remove(id),
            }
        }
    }

    // ---- where things are on the screen ---------------------------------

    /// Its flat pieces as the observer sees them, with only those that face the eye.
    fn seen(&self, view: &View, id: Id) -> Vec<Facet> {
        let (at, turn) = (self.world.position(id, view.by), self.world.attitude(id));
        let (look, colour) = self.looks.get(&id).copied().unwrap_or((Look::Plain, theme::GREEN));
        let eye = view.camera.eye();
        let mut all = facets(self.world.shape(id), look, colour);
        for f in &mut all {
            f.ring.iter_mut().for_each(|r| *r = at + turn * *r);
            f.normal = turn * f.normal;
        }
        all.retain(|f| (eye - f.ring[0]).dot(f.normal) > 0.0);
        all
    }

    /// Where a ray first meets a solid, in metres along it.
    fn meets(&self, view: &View, id: Id, from: V3, way: V3) -> Option<f64> {
        let inside = |f: &Facet, r: V3| {
            let n = f.ring.len();
            let side = |i: usize| (f.ring[(i + 1) % n] - f.ring[i]).cross(r - f.ring[i]).dot(f.normal);
            (0..n).all(|i| side(i) >= -1e-12) || (0..n).all(|i| side(i) <= 1e-12)
        };
        let far = |f: &Facet| {
            let t = (f.ring[0] - from).dot(f.normal) / way.dot(f.normal);
            (t > 0.0 && inside(f, from + way * t)).then_some(t)
        };
        self.seen(view, id).iter().filter_map(far).min_by(f64::total_cmp)
    }

    /// The nearest solid under a point of the screen, and where. Small ones are
    /// caught by a near miss.
    fn under(&self, view: &View, p: [f64; 2]) -> Option<(Id, V3)> {
        let (from, way) = view.camera.ray(p);
        let hits = self.world.bodies().filter_map(|i| Some((self.meets(view, i, from, way)?, i)));
        if let Some((t, id)) = hits.min_by(|a, b| a.0.total_cmp(&b.0)) {
            return Some((id, from + way * t));
        }
        let mut best: Option<(f64, Id, V3)> = None;
        for id in self.world.bodies() {
            let at = self.world.position(id, view.by);
            let Some((q, _)) = view.camera.to_screen(at) else { continue };
            let off = apart(q, p);
            if off < 16.0 && best.is_none_or(|b| off < b.0) {
                best = Some((off, id, at));
            }
        }
        // Something open, such as a wheel, is caught through its hole.
        for id in self.world.bodies() {
            if let fs_solids::Shape::Cylinder { radius, inner, .. } = self.world.shape(id)
                && *inner > 0.0
                && best.is_none()
            {
                let at = self.world.position(id, view.by);
                let on = view.camera.on_plane(p, at, self.world.attitude(id) * V3::Y);
                if let Some(on) = on.filter(|on| (on - at).length() < *radius) {
                    best = Some((0.0, id, on));
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// The middle of a body on the screen, and how far it reaches there.
    fn round(&self, view: &View, id: Id) -> Option<([f64; 2], f64)> {
        let (p, depth) = view.camera.to_screen(self.world.position(id, view.by))?;
        Some((p, self.world.shape(id).reach() * view.camera.points(depth)))
    }

    /// The handles of the picked body: to turn it, and to resize it.
    fn handles(&self, view: &View) -> Option<(Id, [Pos2; 2])> {
        let id = view.picked.filter(|&i| self.world.exists(i) && self.world.is_body(i))?;
        let (p, r) = self.round(view, id)?;
        let far = (r as f32).clamp(14.0, 0.4 * view.camera.size[1] as f32) + PAD;
        let middle = Pos2::new(p[0] as f32, p[1] as f32);
        let diagonal = Vec2::new(far, far) * 0.72;
        Some((id, [middle + Vec2::new(diagonal.x, diagonal.y), middle + Vec2::new(diagonal.x, -diagonal.y)]))
    }

    /// The upright plane in which a hand moves things: along an axis of the
    /// scene if one looks across it, so that a straight throw stays straight.
    fn hand_plane(&self, view: &View) -> V3 {
        let back = view.camera.back();
        if !self.world.has_floor() {
            return back;
        }
        if back.y > 0.85 {
            return V3::Y;
        }
        let level = v3(back.x, 0.0, back.z).normalize();
        let axis = if level.x.abs() > level.z.abs() { V3::X } else { V3::Z };
        if level.dot(axis).abs() > 0.88 { axis } else { level }
    }

    // ---- drawing --------------------------------------------------------

    /// A plane that parts two solids tells which one is in front.
    fn in_order(&self, view: &View) -> Vec<Id> {
        let eye = view.camera.eye() + self.world.position(view.by, START);
        let mut left: Vec<Id> = self.world.bodies().collect();
        let depth = |i: Id| (self.world.position(i, START) - eye).length();
        left.sort_by(|a, b| depth(*b).total_cmp(&depth(*a)));
        let discs: Vec<_> = left.iter().map(|&i| self.round(view, i)).collect();
        let n = left.len();
        // For each, those that have to be painted before it.
        let mut behind: Vec<Vec<usize>> = vec![vec![]; n];
        for i in 0..n {
            for j in 0..i {
                let (Some((p, r)), Some((q, s))) = (discs[i], discs[j]) else { continue };
                if apart(p, q) > r + s {
                    continue;
                }
                let (on, way) = self.world.between(left[i], left[j]);
                if (eye - on).dot(way) > 0.0 { behind[j].push(i) } else { behind[i].push(j) }
            }
        }
        let (mut done, mut out) = (vec![false; n], vec![]);
        while out.len() < n {
            let ready = |&i: &usize| !done[i] && behind[i].iter().all(|&j| done[j]);
            // Three can hide each other in turn, and then the farthest goes first.
            let next = (0..n).find(ready).or_else(|| (0..n).find(|&i| !done[i])).unwrap();
            done[next] = true;
            out.push(left[next]);
        }
        out
    }

    fn draw_solid(&self, painter: &Painter, rect: Rect, view: &View, id: Id) {
        let place =
            |r: V3| view.camera.to_screen(r).map(|(p, _)| rect.min + Vec2::new(p[0] as f32, p[1] as f32));
        let light = (view.camera.back() * 0.5 + v3(0.25, 1.0, 0.1)).normalize();
        let paint = |f: &Facet| {
            let ring: Option<Vec<Pos2>> = f.ring.iter().map(|&r| place(r)).collect();
            let Some(ring) = ring else { return };
            let lit = blend(f.colour, Color32::BLACK, 0.36 * (1.0 - f.normal.dot(light).max(0.0)));
            painter.extend(look::fill(&ring, lit));
        };
        let all = self.seen(view, id);
        all.iter().filter(|f| f.inside).for_each(paint);
        if self.looks.get(&id).is_some_and(|l| l.0 == Look::Wheel)
            && let fs_solids::Shape::Cylinder { inner, half, .. } = *self.world.shape(id)
        {
            let (at, turn) = (self.world.position(id, view.by), self.world.attitude(id));
            let line = |a: V3, b: V3, width: f32, ink: Color32| {
                if let (Some(a), Some(b)) = (place(at + turn * a), place(at + turn * b)) {
                    painter.line_segment([a, b], Stroke::new(width, ink));
                }
            };
            for i in 0..12 {
                let t = TAU * f64::from(i) / 12.0;
                let rim = v3(cos(t), 0.0, sin(t)) * inner;
                // One spoke is bright, to follow how it turns.
                let (width, ink) = if i == 0 { (4.0, theme::YELLOW) } else { (1.6, theme::SOFT_INK) };
                line(V3::Y * (half * if i % 2 == 0 { 1.4 } else { -1.4 }), rim, width, ink);
            }
            let end = self.world.pins().iter().find(|p| p.body == id).map_or(half * 4.0, |p| p.at.y.abs());
            line(V3::Y * -end, V3::Y * end, 5.0, theme::ink(theme::DECOR));
            line(V3::Y * -end, V3::Y * end, 2.0, theme::SOFT_INK);
        }
        all.iter().filter(|f| !f.inside).for_each(paint);
    }

    /// A grid that belongs to the ground, and the shadows on it.
    fn draw_ground(&self, painter: &Painter, rect: Rect, view: &View) {
        let base = -self.world.position(view.by, START);
        let mut p = Picture::new(&view.camera, rect);
        let size = 2.4 * self.reach;
        let ten = fs_core::math::pow(10.0, f64::from(fs_core::math::log10_floor(size)));
        let gap = if size / ten > 4.0 { ten / 2.0 } else { ten / 5.0 };
        let around = view.camera.centre - base;
        let round = |x: f64| (x / gap).round() * gap;
        let middle = base + v3(round(around.x), 0.0, round(around.z));
        let n = (size / gap) as i32;
        let far = f64::from(n) * gap;
        let ink = theme::ink(theme::GRID).gamma_multiply(0.8);
        for i in -n..=n {
            let off = f64::from(i) * gap;
            for (along, across) in [(V3::X, V3::Z), (V3::Z, V3::X)] {
                let at = |k: i32| middle + across * off + along * (far * f64::from(k) / 6.0);
                p.path(&(-6..=6).map(at).collect::<Vec<_>>(), 1.0, ink);
            }
        }
        p.paint(painter);
        for id in self.world.bodies() {
            let (at, turn) = (self.world.position(id, START), self.world.attitude(id));
            let mut flat: Vec<[f64; 2]> = vec![];
            for f in facets(self.world.shape(id), Look::Plain, Color32::BLACK).iter().filter(|f| !f.inside) {
                flat.extend(f.ring.iter().map(|r| {
                    let r = at + turn * *r;
                    [r.x - 0.25 * r.y, r.z - 0.1 * r.y]
                }));
            }
            let high = self.world.clearance(id).max(0.0);
            let dark = (0.24 / (1.0 + 2.0 * high / self.reach)) as f32;
            let ring: Option<Vec<Pos2>> = outline(flat)
                .into_iter()
                .map(|[x, z]| {
                    let (p, _) = view.camera.to_screen(base + v3(x, 0.0, z))?;
                    Some(rect.min + Vec2::new(p[0] as f32, p[1] as f32))
                })
                .collect();
            if let Some(ring) = ring.filter(|r| r.len() > 2) {
                painter.extend(look::fill(&ring, theme::INK.gamma_multiply(dark)));
            }
        }
    }

    /// Arrows for what nobody can see.
    fn draw_unseen(&self, p: &mut Picture, view: &View) {
        let shift = self.world.position(view.by, START);
        for pin in self.world.pins().iter().filter(|p| p.to == START) {
            let hook = pin.there - shift;
            p.path(&[hook, hook + V3::Y * (1.2 * self.reach)], 3.0, theme::ink(theme::EARTH_EDGE));
        }
        let violet = theme::ink(theme::MOMENTUM);
        for id in self.world.bodies().filter(|_| view.shown.spin) {
            let (at, spin) = (self.world.position(id, view.by), self.world.spin(id));
            let own = self.world.shape(id).reach();
            // Long enough to see beside the body, and otherwise in proportion.
            let unit = (1.1 * own + 0.1 * self.reach) / self.most_spin.max(1e-9);
            let arrow = (spin * unit).clamp_length_max(3.0 * own + 0.4 * self.reach);
            if arrow.length() < 0.02 * self.reach {
                continue;
            }
            p.arrow(at, at + arrow, 3.6, violet);
            if let Some(pin) = self.world.pins().iter().find(|p| p.body == id) {
                // How gravity turns it about the hook moves the spin that way.
                let arm = self.world.attitude(id) * -pin.at;
                let twist = arm.cross(V3::NEG_Y) / arm.length().max(1e-9);
                let to = at + arrow;
                p.arrow(to, to + twist * (0.35 * self.reach), 3.2, theme::ink(theme::ACCELERATION));
            } else if !self.world.has_floor() {
                // The axis it turns about at this moment, which wanders.
                let axis = self.world.turning(id).normalize_or_zero() * arrow.length();
                if axis.normalize_or_zero().dot(arrow.normalize()) < 0.9995 {
                    p.path(&[at - axis, at + axis], 1.8, theme::ink(theme::ACCELERATION));
                }
            }
        }
        if view.shown.velocity {
            for id in self.world.bodies() {
                let (at, u) = (self.world.position(id, view.by), self.world.velocity(id, view.by));
                let arrow = u * (0.12 * self.reach / 0.6);
                if arrow.length() > 0.02 * self.reach {
                    let arrow = arrow.clamp_length_max(1.5 * self.reach);
                    p.arrow(at, at + arrow, 3.2, theme::ink(theme::VELOCITY));
                }
            }
        }
        if view.shown.presses {
            let heaviest = self.world.bodies().map(|i| self.world.mass(i)).fold(0.0, f64::max);
            let unit = 0.22 * self.reach / (heaviest * 9.8).max(1e-9);
            // Points of one side of one thing act together.
            let mut sides: Vec<(Option<Id>, Id, V3, V3, f64)> = vec![];
            for c in self.world.contacts() {
                let force = c.normal * c.press + c.rub;
                match sides.iter_mut().find(|s| (s.0, s.1) == (c.a, c.b)) {
                    Some(s) => {
                        s.2 += c.at * c.press;
                        s.3 += force;
                        s.4 += c.press;
                    }
                    None => sides.push((c.a, c.b, c.at * c.press, force, c.press)),
                }
            }
            for (a, _, at, force, press) in sides.into_iter().filter(|s| s.4 > 0.0) {
                let (at, arrow) = (at / press - shift, force * unit);
                let arrow = arrow.clamp_length_max(0.6 * self.reach);
                if arrow.length() < 0.012 * self.reach {
                    continue;
                }
                p.arrow(at, at + arrow, 2.6, theme::ink(theme::FORCE));
                if a.is_some() {
                    p.arrow(at, at - arrow, 2.6, theme::ink(theme::FORCE));
                }
            }
        }
        for f in &self.flashes {
            let age = (self.world.step_number() - f.step) as f64 * self.world.step_size() / self.speed;
            let size = 0.3 * self.reach * (f.heat / (f.heat + 1.0)).sqrt() * (0.5 + 3.0 * age);
            let ink = Color32::from_rgb(0xF0, 0x7A, 0x1E).gamma_multiply((1.0 - age / FLASH).max(0.0) as f32);
            let x = V3::Y.cross(view.camera.back()).normalize();
            let up = view.camera.back().cross(x);
            p.circle(f.at - shift, x * size, up * size, 3.0, ink);
        }
    }

    // ---- editing --------------------------------------------------------

    fn fresh_name(&self, base: &str) -> String {
        let name = |i: usize| if i == 1 { base.to_owned() } else { format!("{base} {i}") };
        (1..).map(name).find(|n| self.world.find(n).is_none()).unwrap()
    }

    /// The same material in another size, and still on the ground if it was.
    fn resize(&mut self, id: Id, by: V3) -> bool {
        let old = self.world.shape(id).clone();
        let new = old.scaled(by);
        let small = new.reach().min(new.extent().min_element());
        if small < 0.004 * self.reach.min(1.0) || new.reach() > 1.2 * self.reach {
            return false;
        }
        let rests = self.world.has_floor() && self.world.clearance(id) < 1e-6 && !self.hung(id);
        // Its mass goes with its volume.
        let grown = |s: &fs_solids::Shape| s.volume();
        let mass = self.world.mass(id) * grown(&new) / grown(&old);
        if !self.world.change(id, Change::Shape(new)) {
            return false;
        }
        self.world.change(id, Change::Mass(mass));
        if rests {
            let low = V3::Y * self.world.clearance(id);
            self.world.change(id, Change::Place(self.world.position(id, START) - low));
        }
        true
    }

    /// Turn it at once, when time does not run.
    fn turn(&mut self, id: Id, by: V3) {
        let turn = DQuat::from_scaled_axis(by) * self.world.attitude(id);
        let rests = self.world.has_floor() && self.world.clearance(id) < 1e-6 && !self.hung(id);
        if self.world.change(id, Change::Turn(turn)) && rests {
            let low = V3::Y * self.world.clearance(id);
            self.world.change(id, Change::Place(self.world.position(id, START) - low));
        }
    }

    fn axle(&self) -> Option<Id> {
        let one = self.world.pins().iter().find(|p| p.to == START)?;
        self.world.shape(one.body).circles().is_some().then_some(one.body)
    }
}

/// Seconds of watching for which a ring shows where heat was made.
const FLASH: f64 = 0.35;

/// The outline of flat points, all the way round.
fn outline(mut all: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    all.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let left = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) > 1e-12
    };
    let half = |points: &mut dyn Iterator<Item = [f64; 2]>| {
        let mut out: Vec<[f64; 2]> = vec![];
        for p in points {
            while out.len() > 1 && !left(out[out.len() - 2], out[out.len() - 1], p) {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
        out
    };
    let mut whole = half(&mut all.iter().copied());
    whole.extend(half(&mut all.iter().rev().copied()));
    whole
}

impl Lab for SolidLab {
    fn about(&self) -> &str {
        self.about
    }

    fn step(&mut self) {
        self.hands();
        self.world.step();
        let step = self.world.step_number();
        for i in self.world.impacts().iter().filter(|i| i.heat > 1e-3) {
            self.flashes.push_back(Flash { step, at: i.at, heat: i.heat });
        }
        let kept = (FLASH * self.speed / self.world.step_size()) as u64;
        while self.flashes.front().is_some_and(|f| f.step + kept < step) || self.flashes.len() > 40 {
            self.flashes.pop_front();
        }
        self.bring_back();
    }

    fn step_size(&self) -> f64 {
        self.world.step_size()
    }

    fn step_number(&self) -> u64 {
        self.world.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        let mut view = self.view.borrow_mut();
        let of = view.picked.or(self.subject).filter(|&i| self.world.exists(i));
        let state = (self.world.digest(), view.by, of);
        if let Some((s, found)) = &view.laws
            && *s == state
        {
            return found.clone();
        }
        let found = check_solids(&self.world, view.by, of, accuracy);
        view.laws = Some((state, found.clone()));
        found
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let w = &self.world;
        let warm: f64 = w.bodies().map(|i| w.internal_energy(i)).sum();
        let mut all = vec![("Energy of motion", w.kinetic_energy(START), "J")];
        if w.has_floor() {
            all.push(("Energy of height", w.potential_energy(), "J"));
            all.push(("Heat in the objects", warm, "J"));
        }
        all
    }

    fn view(&self) -> (V3, f64) {
        (self.centre, 2.0 * self.reach)
    }

    fn speed(&self) -> f64 {
        self.speed
    }

    fn observer(&self) -> &str {
        let by = self.view.borrow().by;
        self.world.name(if self.world.exists(by) { by } else { START })
    }

    fn observers(&self) -> Vec<String> {
        self.world.ids().map(|i| self.world.name(i).to_owned()).collect()
    }

    fn look_from(&mut self, index: usize) {
        let mut view = self.view.borrow_mut();
        let Some(to) = self.world.ids().nth(index) else { return };
        if !self.world.exists(view.by) {
            view.by = START;
        }
        // The picture stays where it is, and only what is at rest changes.
        let shift = self.world.position(to, view.by);
        view.camera.centre -= shift;
        view.camera.observer = Observer::at(to);
        view.by = to;
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, _: &Camera) {
        let shared = self.view.clone();
        let mut view = shared.borrow_mut();
        let view = &mut *view;
        if !self.world.exists(view.by) {
            (view.by, view.camera.observer) = (START, START.into());
        }
        view.picked = view.picked.filter(|&i| self.world.exists(i));
        view.camera.size = [f64::from(rect.width()), f64::from(rect.height())];
        if self.world.has_floor() {
            self.draw_ground(painter, rect, view);
        }
        for id in self.in_order(view) {
            self.draw_solid(painter, rect, view, id);
        }
        let mut p = Picture::new(&view.camera, rect);
        self.draw_unseen(&mut p, view);
        p.paint(painter);
        if let Some((id, [turn, size])) = self.handles(view) {
            let Some((middle, _)) = self.round(view, id) else { return };
            let middle = rect.min + Vec2::new(middle[0] as f32, middle[1] as f32);
            let far = (size - middle + rect.min.to_vec2()).length() - 2.0;
            painter.circle_stroke(middle, far, Stroke::new(1.6, theme::GREEN.gamma_multiply(0.7)));
            for (at, icon) in [(turn, Icon::Turn), (size, Icon::Resize)] {
                let at = at + rect.min.to_vec2();
                painter.circle(at, HANDLE, theme::CARD, Stroke::new(1.6, theme::GREEN));
                icon.paint(
                    painter,
                    Rect::from_center_size(at, Vec2::splat(17.0)),
                    theme::GREEN,
                    theme::GREEN,
                );
            }
        }
    }

    fn hint(&self, _: &Camera) -> Option<([f64; 2], &'static str)> {
        let ((name, words), view) = (self.hint?, self.view.borrow());
        let at = self.world.position(self.world.find(name)?, view.by);
        Some((view.camera.to_screen(at)?.0, words))
    }

    fn running(&mut self, on: bool) {
        self.view.borrow_mut().running = on;
    }

    fn stage(&mut self, step: &Step) {
        if !step.show.is_empty() {
            let on = |name: &str| step.show.iter().any(|s| s == name);
            self.view.borrow_mut().shown =
                Shown { spin: on("spin"), presses: on("forces"), velocity: on("velocity") };
        }
        if let Some(name) = &step.view
            && let Some(i) = self.observers().iter().position(|n| n == name)
        {
            self.look_from(i);
        }
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        SLOTS.iter().map(|s| (s.0, s.1)).collect()
    }

    fn place(&mut self, slot: usize, at: [f64; 2], _: &Camera) -> Edit {
        let shared = self.view.clone();
        let mut view = shared.borrow_mut();
        let Some(&(_, base, look, make)) = SLOTS.get(slot) else { return Edit::None };
        let shift = self.world.position(view.by, START);
        let level = self.world.has_floor().then(|| view.camera.on_plane(at, -shift, V3::Y)).flatten();
        // On whatever is under the pointer: a solid, the ground, or thin air.
        let near = |r: &V3| (*r + shift - self.centre).length() < 2.5 * self.reach;
        let on = self.under(&view, at).map(|u| u.1).or(level.filter(near));
        let on = on.or_else(|| view.camera.on_plane(at, view.camera.centre, view.camera.back()));
        let Some(on) = on.map(|r| r + shift) else { return Edit::None };
        let new = make(&self.fresh_name(base));
        // At rest for whoever looks. Beside others in empty space it is as large as they are.
        let u = self.world.velocity(view.by, START);
        let high = if self.world.has_floor() { new.shape.reach() } else { 0.0 };
        let id = self.world.add(new, START, on + V3::Y * high, u, V3::ZERO);
        if self.world.has_floor() {
            let low = self.world.clearance(id) - on.y.max(0.0) - 1e-4;
            self.world.change(id, Change::Place(self.world.position(id, START) - V3::Y * low));
        }
        if !self.world.fit(id) {
            return Edit::None;
        }
        self.looks.insert(id, (look, look::colour(look, id.0 as usize)));
        view.picked = Some(id);
        Edit::New
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let shared = self.view.clone();
        let mut view = shared.borrow_mut();
        let mut edit = Edit::None;
        ui.horizontal_wrapped(|ui| {
            let switch = |ui: &mut Ui, on: &mut bool, icon, hint, ink| {
                let ink = if *on { ink } else { theme::SOFT_INK.gamma_multiply(0.55) };
                if icons::button_in(ui, icon, hint, ink, true).clicked() {
                    *on = !*on;
                }
            };
            let s = &mut view.shown;
            switch(ui, &mut s.spin, Icon::Spin, "Spin arrows", theme::ink(theme::MOMENTUM));
            if self.world.has_floor() {
                let hint = "Where things press on each other";
                switch(ui, &mut s.presses, Icon::Press, hint, theme::ink(theme::FORCE));
            }
            switch(ui, &mut s.velocity, Icon::Arrows, "Velocity arrows", theme::ink(theme::VELOCITY));
            if let Some(id) = self.axle() {
                ui.separator();
                // Turns each second about its own axle.
                let axis = self.world.attitude(id) * V3::Y;
                let w = self.world.turning(id);
                let mut turns = w.dot(axis) / TAU;
                let new = crate::lab::slide(ui, &mut turns, -8.0..=8.0, " turns/s");
                if new != Edit::None {
                    edit = new;
                    let across = w - axis * w.dot(axis);
                    self.world.change(id, Change::Spin(across + axis * (turns * TAU)));
                }
            }
            let Some(id) = view.picked.filter(|&i| self.world.exists(i)) else { return };
            ui.separator();
            let mut number = |ui: &mut Ui, v: &mut f64, hint: &str, unit: &str, fine: f64| {
                let drag = egui::DragValue::new(v).speed(fine).max_decimals(if fine < 0.02 { 2 } else { 1 });
                let r = ui.add(drag.suffix(unit)).on_hover_text(hint);
                let still = r.dragged() || r.has_focus();
                if r.changed() {
                    let first = !std::mem::replace(&mut view.changing, still);
                    edit = if first { Edit::New } else { Edit::More };
                } else if !still {
                    view.changing = false;
                }
                r.changed()
            };
            let mut mass = self.world.mass(id);
            if number(ui, &mut mass, "Mass", " kg", 0.01) {
                self.world.change(id, Change::Mass(mass.clamp(1e-3, 1e4)));
            }
            let half = self.world.shape(id).extent();
            let names: &[(&str, V3)] = match self.world.shape(id) {
                fs_solids::Shape::Block { .. } => &[("Width", V3::X), ("Height", V3::Y), ("Depth", V3::Z)],
                fs_solids::Shape::Ball { .. } => &[("Across", V3::ONE)],
                fs_solids::Shape::Hull(_) => &[("Size", V3::ONE)],
                _ => &[("Across", V3::new(1.0, 0.0, 1.0)), ("Height", V3::Y)],
            };
            for (name, axes) in names {
                let old = (half * *axes).max_element() * 200.0;
                let mut cm = old;
                if number(ui, &mut cm, name, " cm", 0.1) && cm > 0.0 {
                    self.resize(id, V3::ONE + *axes * (cm / old - 1.0));
                }
            }
            if icons::button(ui, Icon::Eye, "See everything relative to it").clicked() {
                let index = self.world.ids().position(|i| i == id).unwrap_or(0);
                drop(view);
                self.look_from(index);
                return;
            }
            if icons::button(ui, Icon::Copy, "Copy").clicked() {
                let name = self.world.name(id).to_owned();
                let base = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
                let mut new = NewBody::new(&self.fresh_name(base), mass, self.world.shape(id).clone());
                new.turn = self.world.attitude(id);
                let beside = v3(2.1 * self.world.shape(id).reach(), 0.0, 0.0);
                let at = self.world.position(id, START) + beside;
                let copy = self.world.add(new, START, at, V3::ZERO, V3::ZERO);
                if self.world.fit(copy) {
                    let look = self.looks.get(&id).map_or(Look::Plain, |l| l.0);
                    self.looks.insert(copy, (look, look::colour(look, copy.0 as usize)));
                    view.picked = Some(copy);
                    edit = Edit::New;
                }
            }
            if icons::button(ui, Icon::Bin, "Remove").clicked() {
                self.world.remove(id);
                self.homes.retain(|h| h.id != id);
                view.picked = None;
                edit = Edit::New;
            }
        });
        edit
    }

    fn pointer(&mut self, ui: &Ui, response: &Response, rect: Rect) -> Option<Edit> {
        let shared = self.view.clone();
        let mut view = shared.borrow_mut();
        let view = &mut *view;
        view.camera.size = [f64::from(rect.width()), f64::from(rect.height())];
        let local = |p: Pos2| [f64::from(p.x - rect.left()), f64::from(p.y - rect.top())];
        steer(ui, response, rect, &mut view.camera);
        let handle = |lab: &Self, view: &View, p: [f64; 2]| {
            let (id, at) = lab.handles(view)?;
            let p = Pos2::new(p[0] as f32, p[1] as f32);
            let which = at.iter().position(|h| h.distance(p) < HANDLE + 6.0)?;
            Some((id, which))
        };
        if let Some(p) = response.hover_pos().map(local)
            && (handle(self, view, p).is_some() || self.under(view, p).is_some())
        {
            ui.set_cursor_icon(egui::CursorIcon::Grab);
        }
        if response.double_clicked()
            && let Some(p) = response.interact_pointer_pos()
            && let Some((id, _)) = self.under(view, local(p))
        {
            view.camera.centre -= self.world.position(id, view.by);
            view.camera.observer = Observer::at(id);
            view.by = id;
            return Some(Edit::None);
        }
        if response.clicked()
            && let Some(p) = response.interact_pointer_pos().map(local)
            && handle(self, view, p).is_none()
        {
            view.picked = self.under(view, p).map(|u| u.0);
        }
        if response.drag_started()
            && let Some(p) = ui.input(|i| i.pointer.press_origin()).map(local)
        {
            let slide = !response.dragged_by(PointerButton::Primary) || ui.input(|i| i.modifiers.shift);
            view.hold = match (handle(self, view, p), self.under(view, p)) {
                _ if slide => Hold::Slide,
                (Some((id, 0)), _) => Hold::Turn(id, false),
                (Some((id, _)), _) => {
                    let (c, _) = self.round(view, id)?;
                    Hold::Size(id, apart(p, c).max(1.0), 1.0, false)
                }
                (None, Some((id, at))) => {
                    let own = self.world.attitude(id).conjugate() * (at - self.world.position(id, view.by));
                    // Handles would be in the way of a throw, so they go.
                    view.picked = None;
                    Hold::Body(id, own, false)
                }
                (None, None) => Hold::View,
            };
        }
        let mut edit = Edit::None;
        if response.dragged() {
            let d = response.drag_delta();
            let (dx, dy) = (f64::from(d.x), f64::from(d.y));
            let moved = dx != 0.0 || dy != 0.0;
            let kind = |begun: bool| if begun { Edit::More } else { Edit::New };
            let p = response.interact_pointer_pos().map(local);
            match view.hold {
                Hold::View if !ui.input(|i| i.multi_touch().is_some()) => view.camera.orbit(dx, dy),
                Hold::Slide => view.camera.pan(dx, dy),
                Hold::Body(id, own, begun) if moved && self.world.exists(id) => {
                    let at = self.world.point(id, own, view.by);
                    let to = p.and_then(|p| view.camera.on_plane(p, at, self.hand_plane(view)));
                    if let Some(to) = to {
                        let to = to + self.world.position(view.by, START);
                        if view.running {
                            self.hand = Some(Hand::Leads(id, own, to));
                        } else {
                            let shift = to - self.world.point(id, own, START);
                            self.world.change(id, Change::Place(self.world.position(id, START) + shift));
                        }
                        edit = kind(begun);
                        view.hold = Hold::Body(id, own, true);
                    }
                }
                Hold::Turn(id, begun) if moved && self.world.exists(id) => {
                    let back = view.camera.back();
                    let right = V3::Y.cross(back).normalize();
                    let by = (back.cross(right) * dx + right * dy) * 0.012;
                    if view.running {
                        let (left, keep) = match self.hand {
                            Some(Hand::Turns(i, left, keep)) if i == id => (left, keep),
                            _ => (V3::ZERO, self.world.position(id, START)),
                        };
                        self.hand = Some(Hand::Turns(id, left + by, keep));
                    } else {
                        self.turn(id, by);
                    }
                    edit = kind(begun);
                    view.hold = Hold::Turn(id, true);
                }
                Hold::Size(id, from, so_far, begun) if moved && self.world.exists(id) => {
                    if let (Some(p), Some((c, _))) = (p, self.round(view, id)) {
                        let want = apart(p, c) / from;
                        if self.resize(id, V3::splat(want / so_far)) {
                            edit = kind(begun);
                            view.hold = Hold::Size(id, from, want, true);
                        }
                    }
                }
                _ => {}
            }
        }
        if response.drag_stopped() {
            if self.hand.take().is_some() {
                edit = Edit::More;
            }
            view.hold = Hold::Nothing;
        }
        Some(edit)
    }
}
