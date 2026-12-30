//! One space in which everything can meet everything: what is drawn, what a
//! hand can do, and the list of effects. The physics is in
//! `crates/sims/space`. See docs/engine/space.md and docs/app/effects.md.

mod effects;
mod net;
mod setups;

use crate::camera::Camera;
use crate::camera3::Camera3;
use crate::fields::picture::{BLUE, Picture, RED, blend};
use crate::fields::steer;
use crate::icons::{self, Icon};
use crate::lab::{Edit, Lab};
use crate::theme;
use eframe::egui::{self, Color32, Painter, PointerButton, Pos2, Rect, Response, Stroke, Ui, Vec2};
use fs_core::math::{TAU, cos, sin};
use fs_core::{Id, V3, v3};
use fs_laws::{Verdict, check_space};
use fs_session::Step;
use fs_space::{Body, Effect, Kind, NewBody, Switch, USUAL, World};
use setups::Setup;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

/// Points of the paths behind things.
const TRAIL: usize = 420;
/// Size of the handle at the tip of the arrow, in points.
const HANDLE: f32 = 12.0;
/// Yaw and pitch of a map.
const FROM_ABOVE: [f64; 2] = [0.0, TAU / 4.0];

#[derive(Clone, Copy, PartialEq)]
enum Hold {
    Nothing,
    View,
    Slide,
    /// A thing, and whether it has moved yet.
    Body(usize, bool),
    /// The tip of its arrow.
    Arrow(usize, bool),
}

/// Shared between copies, so that rewinding does not move the camera.
struct View {
    camera: Camera3,
    /// `None` is the middle of everything.
    by: Option<usize>,
    picked: Option<usize>,
    hold: Hold,
    arrows: bool,
    changing: bool,
    /// The net that shows how spacetime bends.
    net: bool,
    /// Where the pointer is, from the corner of the view.
    at: Option<[f64; 2]>,
}

#[derive(Clone)]
struct Thing {
    name: String,
    /// How far it has turned about its axis, for the picture.
    turned: f64,
}

/// Where everything was, and where it would have been with every effect.
#[derive(Clone)]
struct Was {
    step: u64,
    at: Vec<V3>,
    truth: Option<Vec<V3>>,
    middle: V3,
}

#[derive(Clone)]
pub struct SpaceLab {
    world: World,
    things: Vec<Thing>,
    trail: VecDeque<Was>,
    /// Steps between points of the paths.
    every: u64,
    setup: Rc<Setup>,
    /// Metres of arrow for a metre a second.
    arrow: f64,
    /// How much of the last step is shown.
    part: f64,
    view: Rc<RefCell<View>>,
}

pub fn planets() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::planets()))
}

pub fn dead_stars() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::dead_stars()))
}

pub fn bulge() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::bulge()))
}

pub fn floating() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::floating()))
}

pub fn small_world() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::small_world()))
}

pub fn pool() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::pool()))
}

pub fn eight() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::eight()))
}

/// The colour of its outside.
fn colour(name: &str, body: &Body) -> Color32 {
    let rgb = Color32::from_rgb;
    match body.kind {
        _ if body.charge > 0.0 => RED,
        _ if body.charge < 0.0 => BLUE,
        Kind::Ball if name.starts_with("White") => rgb(0xF8, 0xF6, 0xF0),
        Kind::Ball => rgb(0xF2, 0xC2, 0x3A),
        Kind::Stone => rgb(0x9A, 0x95, 0x8C),
        Kind::Star => rgb(0xFF, 0xC8, 0x3D),
        Kind::Dead => rgb(0x8F, 0xC3, 0xF2),
        Kind::Hole => Color32::BLACK,
        Kind::Planet => match name {
            "Mercury" | "Small world" => rgb(0xA8, 0x9C, 0x8E),
            "Venus" => rgb(0xE3, 0xB8, 0x6A),
            "Mars" => rgb(0xCF, 0x6A, 0x43),
            _ if body.mass > 1e26 => rgb(0xE0, 0xC0, 0x8A),
            _ if name.contains("moon") => rgb(0xB9, 0xBE, 0xC4),
            _ => rgb(0x4C, 0x92, 0xD6),
        },
    }
}

impl SpaceLab {
    fn open(setup: Setup) -> Self {
        let bodies: Vec<NewBody> = setup.things.iter().map(|t| t.1.clone()).collect();
        let world = World::new(&bodies, setup.step, USUAL, setup.ahead);
        let things = setup.things.iter().map(|t| Thing { name: t.0.into(), turned: 0.0 }).collect();
        let mut camera = Camera3::over(Id(0).into(), V3::ZERO, setup.reach);
        [camera.yaw, camera.pitch] = if setup.flat { FROM_ABOVE } else { setup.eye };
        camera.flat = setup.flat;
        let fastest = bodies.iter().map(|b| b.velocity.length()).fold(0.0, f64::max);
        let view = View {
            camera,
            by: None,
            picked: None,
            hold: Hold::Nothing,
            arrows: setup.flat && setup.reach < 10.0,
            changing: false,
            net: false,
            at: None,
        };
        // The paths cover about eight seconds of watching.
        let every = ((8.0 * setup.speed / setup.step) as u64 / TRAIL as u64).max(1);
        let mut lab = Self {
            arrow: 0.32 * setup.reach / fastest.max(1e-300),
            world,
            things,
            part: 1.0,
            trail: VecDeque::new(),
            every,
            setup: Rc::new(setup),
            view: Rc::new(RefCell::new(view)),
        };
        lab.mark();
        lab
    }

    fn middle(&self) -> V3 {
        self.middle_at(1.0)
    }

    fn middle_at(&self, part: f64) -> V3 {
        let all = || (0..self.world.count()).filter_map(|i| self.world.seen(i, part));
        let mass: f64 = all().map(|x| x.0.mass).sum();
        all().map(|(b, at)| at * b.mass).sum::<V3>() / mass.max(1e-300)
    }

    /// Where it is in the picture, if it is still there.
    fn seen(&self, i: usize) -> Option<(Body, V3)> {
        self.world.seen(i, self.part)
    }

    fn seen_ids(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.world.count()).filter(|&i| self.seen(i).is_some())
    }

    /// Everything lies and moves in the level plane, so that it stays there.
    fn is_level(&self) -> bool {
        let v = self.world.velocities();
        let y = self.world.ids().next().map_or(0.0, |i| self.world.place(i).at.y);
        self.world.ids().all(|i| {
            let (p, spin) = (self.world.place(i).at, self.world.turning(i));
            (p.y - y).abs() <= 1e-9 * self.setup.reach
                && v[i].y.abs() <= 1e-9 * v[i].length()
                && v3(spin.x, 0.0, spin.z).length() <= 1e-9 * spin.length()
        })
    }

    /// Where the observer is.
    fn origin(&self, by: Option<usize>) -> V3 {
        let of = |i: usize| self.seen(i).or_else(|| self.seen(self.world.root(i)));
        by.and_then(of).map_or_else(|| self.middle_at(self.part), |x| x.1)
    }

    /// Remember where everything is, for the paths.
    fn mark(&mut self) {
        let n = self.world.count();
        let was = Was {
            step: self.world.step_number(),
            at: (0..n).map(|i| self.world.place(self.world.root(i)).at).collect(),
            truth: (0..n).map(|i| self.world.true_place(i, 1.0)).collect(),
            middle: self.middle(),
        };
        self.trail.push_back(was);
        if self.trail.len() > TRAIL {
            self.trail.pop_front();
        }
    }

    /// Start again from where things are, with something changed.
    fn alter(&mut self, change: impl FnOnce(&mut Vec<Option<NewBody>>)) {
        let mut all = self.world.bodies();
        let was = all.len();
        change(&mut all);
        // Those that are gone leave the list, and paths keep to their things.
        let kept: Vec<usize> = (0..all.len()).filter(|&i| all[i].is_some()).collect();
        let to = |i: usize| kept.iter().position(|&k| k == i);
        let bodies: Vec<NewBody> = kept.iter().filter_map(|&i| all[i].clone()).collect();
        self.things = kept.iter().map(|&i| self.things[i].clone()).collect();
        if kept.len() != was || kept.iter().any(|&i| i >= was) {
            // Something new was always where it is put.
            let pick = |v: &Vec<V3>| -> Vec<V3> {
                let one = |(k, &i): (usize, &usize)| v.get(i).copied().unwrap_or(bodies[k].at);
                kept.iter().enumerate().map(one).collect()
            };
            for w in &mut self.trail {
                w.at = pick(&w.at);
                w.truth = w.truth.as_ref().map(pick);
            }
            let mut view = self.view.borrow_mut();
            view.by = view.by.and_then(to);
            view.picked = view.picked.and_then(to);
            if kept.len() < was {
                view.hold = Hold::Nothing;
            }
        }
        let old = self.middle();
        self.world.fill(&bodies);
        // Another mass moves the middle of everything. What is seen stays put.
        let by = self.middle() - old;
        self.trail.iter_mut().for_each(|w| w.middle += by);
        let mut view = self.view.borrow_mut();
        if view.by.is_none() {
            view.camera.centre -= by;
        }
    }

    /// The switch between the map from above and the view that turns.
    fn dimensions(&self, ui: &mut Ui, view: &mut View) {
        let level = self.is_level();
        for (flat, name, hint) in [(true, "2D", "From straight above"), (false, "3D", "Turn it by hand")] {
            let on = view.camera.flat == flat;
            let text = egui::RichText::new(name).strong();
            let button = egui::Button::selectable(on, text);
            let r = ui.add_enabled(on || !flat || level, button);
            let r = r.on_hover_text(hint);
            let r = r.on_disabled_hover_text("Not everything lies and moves in one level plane");
            if r.clicked() && !on {
                view.camera.flat = flat;
                [view.camera.yaw, view.camera.pitch] = if flat {
                    FROM_ABOVE
                } else if self.setup.flat {
                    [0.45, 0.6]
                } else {
                    self.setup.eye
                };
            }
        }
    }

    fn fresh_name(&self, base: &str) -> String {
        let name = |i: usize| if i == 1 { base.to_owned() } else { format!("{base} {i}") };
        (1..).map(name).find(|n| self.things.iter().all(|t| t.name != *n)).unwrap()
    }

    /// How large it looks, with its smallest size in points.
    fn radius(&self, view: &View, body: &Body, depth: f64) -> f32 {
        let least = match body.kind {
            Kind::Star => 11.0,
            Kind::Hole | Kind::Dead => 8.0,
            Kind::Planet if body.mass > 1e24 => 7.0,
            _ => 5.0,
        };
        ((body.radius * view.camera.points(depth)) as f32).max(least)
    }

    fn on_screen(&self, view: &View, i: usize) -> Option<(Pos2, f32)> {
        let (body, at) = self.seen(i)?;
        let (p, depth) = view.camera.to_screen(at - self.origin(view.by))?;
        Some((Pos2::new(p[0] as f32, p[1] as f32), self.radius(view, &body, depth)))
    }

    fn under(&self, view: &View, p: Pos2) -> Option<usize> {
        let near = |i: usize| {
            let (at, r) = self.on_screen(view, i)?;
            let off = at.distance(p);
            // Small ones in front of large ones can still be taken.
            (off < r.max(14.0)).then_some((r, i))
        };
        self.seen_ids().filter_map(near).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    }

    /// Velocity relative to whoever looks.
    fn moving(&self, view: &View, i: usize) -> V3 {
        let all = self.world.velocities();
        all[i] - view.by.map_or(V3::ZERO, |b| all[self.world.root(b)])
    }

    /// The tip of the arrow of what is picked.
    fn tip(&self, view: &View) -> Option<(usize, V3)> {
        let i = view.picked.filter(|&i| self.world.here(i))?;
        let at = self.seen(i)?.1 - self.origin(view.by);
        let least = self.setup.reach * 0.16;
        let v = self.moving(view, i) * self.arrow;
        // An arrow of nothing still needs a tip to pull.
        let v = if v.length() < 1e-3 * least { V3::X * least } else { v };
        Some((i, at + v))
    }

    /// The plane in which a hand moves things: level if one looks from above.
    fn plane(&self, view: &View) -> V3 {
        let back = view.camera.back();
        if back.y.abs() > 0.4 { V3::Y } else { back }
    }

    // ---- drawing --------------------------------------------------------

    fn draw_paths(&self, p: &mut Picture, view: &View) {
        let from = |w: &Was| view.by.map_or(w.middle, |b| w.at[self.world.root(b)]);
        // The last step may not be shown to its end yet.
        let last = self.world.step_number();
        let trail = || self.trail.iter().filter(move |w| w.step < last || self.part >= 1.0);
        let here = self.origin(view.by);
        for i in 0..self.world.count() {
            let ink = blend(colour(&self.things[i].name, self.world.body(i)), theme::INK, 0.25);
            let paper = theme::ink(theme::PAPER);
            let now = self.seen(i).map(|x| x.1 - here);
            let line: Vec<V3> = trail().map(|w| w.at[i] - from(w)).chain(now).collect();
            // It fades out behind.
            for (k, part) in line.chunks(60).enumerate() {
                let end = line.get(60 * (k + 1)).copied();
                let part: Vec<V3> = part.iter().copied().chain(end).collect();
                let old = 1.0 - (60 * k) as f32 / line.len() as f32;
                // New rounds cover old ones.
                p.near = 1e-3 * self.setup.reach * f64::from(1.0 - old);
                p.path(&part, 1.8, blend(ink, paper, f64::from(0.1 + 0.7 * old)));
            }
            p.near = 0.0;
            // One round of the true path is enough to compare with.
            let truth: Vec<V3> = trail()
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .take(130)
                .filter_map(|w| Some(w.truth.as_ref()?[i] - from(w)))
                .collect();
            for part in truth.chunks(4).step_by(2) {
                p.path(part, 1.5, theme::ink(theme::MOMENTUM).gamma_multiply(0.75));
            }
        }
    }

    /// A ball of stripes, wide by its spin.
    fn draw_globe(&self, p: &mut Picture, view: &View, i: usize, at: V3, ink: Color32) {
        let body = self.world.body(i);
        let spin = self.world.turning(i);
        let turned = self.things[i].turned - (1.0 - self.part) * spin.length() * self.world.step_size();
        let flat = if self.world.kept().has(Effect::Bulge) { body.flat(spin.length()) } else { 0.0 };
        // The same volume, wider and less high.
        let wide = body.radius * (1.0 + flat / 3.0);
        let high = wide * (1.0 - flat);
        let axis = if spin == V3::ZERO { V3::Y } else { spin.normalize() };
        let u = axis.any_orthonormal_vector();
        let w = axis.cross(u);
        let place = |lat: f64, lon: f64| {
            let t = lon + turned;
            (u * cos(t) + w * sin(t)) * (cos(lat) * wide) + axis * (sin(lat) * high)
        };
        let eye = view.camera.eye();
        // Behind the pieces, which leave a gap at the poles.
        p.disc(at, 0.96 * high, ink);
        let (rows, cols) = (18, 32);
        let step = TAU / f64::from(cols);
        let pale = blend(ink, Color32::WHITE, 0.32);
        for r in 0..rows {
            let lat = |k: i32| (f64::from(k) / f64::from(rows) - 0.5) * TAU / 2.0;
            for c in 0..cols {
                let lon = |k: i32| f64::from(k) * step;
                let corners =
                    [(r, c), (r, c + 1), (r + 1, c + 1), (r + 1, c)].map(|(a, b)| place(lat(a), lon(b)) + at);
                let middle = corners.iter().sum::<V3>() / 4.0;
                if (eye - middle).dot(middle - at) <= 0.0 {
                    continue;
                }
                p.face(&corners, if (c / 4) % 2 == 0 { ink } else { pale });
            }
        }
    }

    fn draw_things(&self, painter: &Painter, rect: Rect, view: &View) {
        let from = self.origin(view.by);
        let mut p = Picture::new(&view.camera, rect);
        if view.net {
            net::draw(&self.world, &mut p, &view.camera, from, self.part);
        }
        self.draw_paths(&mut p, view);
        let mut names = vec![];
        for i in self.seen_ids() {
            let Some((body, at)) = self.seen(i) else { continue };
            let (body, at) = (&body, at - from);
            let Some((_, depth)) = view.camera.to_screen(at) else { continue };
            let r = self.radius(view, body, depth);
            let ink = colour(&self.things[i].name, body);
            let size = f64::from(r) / view.camera.points(depth);
            let real = body.radius * view.camera.points(depth) > 13.0;
            match body.kind {
                Kind::Hole => {
                    for k in 1..=4 {
                        let glow = Color32::from_rgb(0xFF, 0xB3, 0x5C).gamma_multiply(0.12);
                        p.disc(at, size * (1.0 + 0.16 * f64::from(k)), glow);
                    }
                    p.disc(at, size, Color32::BLACK);
                }
                Kind::Star | Kind::Dead => {
                    for k in 1..=4 {
                        p.disc(at, size * (1.0 + 0.22 * f64::from(k)), ink.gamma_multiply(0.13));
                    }
                    p.ball(at, size, ink, 0.0);
                }
                _ if real && body.charge == 0.0 => self.draw_globe(&mut p, view, i, at, ink),
                _ => p.ball(at, size, ink, body.charge.signum() * f64::from(u8::from(body.charge != 0.0))),
            }
            names.push((i, at, r));
            if (view.arrows || view.picked == Some(i)) && self.world.here(i) {
                let v = self.moving(view, i) * self.arrow;
                if v.length() > 0.01 * self.setup.reach {
                    p.arrow(at, at + v, 3.2, theme::ink(theme::VELOCITY));
                }
            }
        }
        if self.world.compares() {
            for i in self.world.ids() {
                let Some(at) = self.world.true_place(i, self.part).map(|r| r - from) else { continue };
                let Some((_, depth)) = view.camera.to_screen(at) else { continue };
                let r = f64::from(self.radius(view, self.world.body(i), depth)) / view.camera.points(depth);
                p.bubble(at, r, theme::ink(theme::MOMENTUM));
            }
        }
        for (i, at, r) in names {
            p.words(at, r + 11.0, &self.things[i].name, theme::INK);
        }
        p.paint(painter);
        if let Some(halt) = self.world.halt() {
            // The panel may be closed, and then this is the only place that says it.
            let names: Vec<&str> = self.things.iter().map(|t| t.name.as_str()).collect();
            let text = format!("Stopped. {}", effects::reason(halt, &names));
            net::card(painter, rect, vec![text], |_| theme::ink(theme::ACCELERATION));
        } else if view.net {
            net::words(&self.world, painter, rect, view, from, self.part);
        }
        if let Some((q, r)) =
            view.picked.filter(|&i| self.world.here(i)).and_then(|i| self.on_screen(view, i))
        {
            let ring = Stroke::new(1.8, theme::GREEN);
            painter.circle_stroke(q + rect.min.to_vec2(), r + 5.0, ring);
        }
        if let Some((_, tip)) = self.tip(view)
            && let Some((q, _)) = view.camera.to_screen(tip)
        {
            let q = rect.min + Vec2::new(q[0] as f32, q[1] as f32);
            painter.circle(q, HANDLE * 0.75, theme::CARD, Stroke::new(2.0, theme::ink(theme::VELOCITY)));
        }
    }
}

impl Lab for SpaceLab {
    fn about(&self) -> &str {
        self.setup.about
    }

    fn note(&self) -> Option<&'static str> {
        Some(self.setup.note)
    }

    fn step(&mut self) {
        self.world.step();
        let h = self.world.step_size();
        for i in 0..self.things.len() {
            if self.world.here(i) {
                let more = self.world.turning(i).length() * h;
                self.things[i].turned = (self.things[i].turned + more) % TAU;
            }
        }
        if self.world.step_number().is_multiple_of(self.every) {
            self.mark();
        }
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
        check_space(&self.world, accuracy)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let mut ids = self.world.ids();
        let apart = match (ids.next(), ids.next()) {
            (Some(a), Some(b)) => (self.world.place(a).at - self.world.place(b).at).length(),
            _ => f64::NAN,
        };
        let (_, [bounce, rub, _, inside]) = self.world.energy();
        let may = self.world.ids().next().map_or(f64::NAN, |i| self.world.error() * self.world.allowed(i));
        vec![
            ("Distance of the first two", apart, "m"),
            ("Heat from bouncing, rubbing and merging", bounce + rub + inside, "J"),
            ("First thing may be off by", may, "m"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (V3::ZERO, 2.0 * self.setup.reach)
    }

    fn speed(&self) -> f64 {
        self.setup.speed
    }

    fn observer(&self) -> &str {
        // The name lives in this lab, the choice in what copies share.
        let by = self.view.borrow().by.map(|i| self.world.root(i));
        by.map_or("Middle of everything", |i| &self.things[i].name)
    }

    fn observers(&self) -> Vec<String> {
        let names = self.world.ids().map(|i| self.things[i].name.clone());
        std::iter::once("Middle of everything".into()).chain(names).collect()
    }

    fn look_from(&mut self, index: usize) {
        let by = index.checked_sub(1).and_then(|k| self.world.ids().nth(k));
        let mut view = self.view.borrow_mut();
        view.by = by;
        view.camera.centre = V3::ZERO;
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, _: &Camera) {
        let shared = self.view.clone();
        let mut view = shared.borrow_mut();
        view.camera.size = [f64::from(rect.width()), f64::from(rect.height())];
        self.draw_things(painter, rect, &view);
    }

    fn between(&mut self, part: f64) {
        self.part = part.clamp(0.0, 1.0);
    }

    fn stopped(&self) -> bool {
        self.world.halt().is_some() || self.world.stuck().is_some()
    }

    fn hint(&self, _: &Camera) -> Option<([f64; 2], &'static str)> {
        let i = self.things.iter().position(|t| t.name == self.setup.hint.0)?;
        let (p, _) = self.on_screen(&self.view.borrow(), i)?;
        Some(([f64::from(p.x), f64::from(p.y)], self.setup.hint.1))
    }

    /// `no NAME` switches an effect off, and `all` switches them all on.
    fn stage(&mut self, step: &Step) {
        for word in &step.show {
            for e in Effect::ALL {
                let off = word.strip_prefix("no ").is_some_and(|w| effects::name(e).eq_ignore_ascii_case(w));
                if word == "net" {
                    self.view.borrow_mut().net = true;
                } else if off || word == "all" {
                    self.world.set_switch(e, if off { Switch::Off } else { Switch::Auto });
                }
            }
        }
        if let Some(name) = &step.view
            && let Some(i) = self.observers().iter().position(|n| n == name)
        {
            self.look_from(i);
        }
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        self.setup.slots.iter().map(|s| (s.0, s.1)).collect()
    }

    fn place(&mut self, slot: usize, at: [f64; 2], _: &Camera) -> Edit {
        let Some(&(_, base, make)) = self.setup.slots.get(slot) else { return Edit::None };
        if self.world.count() >= 40 {
            return Edit::None;
        }
        let body = make();
        self.part = 1.0;
        let from = self.origin(self.view.borrow().by);
        let mut at = {
            let view = self.view.borrow();
            let level = view.camera.on_plane(at, V3::ZERO, self.plane(&view));
            let facing = || view.camera.on_plane(at, view.camera.centre, view.camera.back());
            let near = |r: &V3| r.length() < 6.0 * self.setup.reach;
            let Some(at) = level.filter(near).or_else(facing) else { return Edit::None };
            at + from
        };
        // Beside what is already there, not in it.
        for _ in 0..8 {
            for i in self.world.ids().collect::<Vec<_>>() {
                let r = at - self.world.place(i).at;
                let least = 1.02 * (body.radius + self.world.body(i).radius);
                if r.length() < least {
                    let way = if r.length() > 1e-9 * least { r.normalize() } else { V3::Y };
                    at = self.world.place(i).at + way * least;
                }
            }
        }
        // Something light goes round whatever pulls it most. Something heavy, or
        // where nothing pulls, starts at rest.
        let all = self.world.velocities();
        let pull = |i: &usize| self.world.body(*i).mass / (at - self.world.place(*i).at).length_squared();
        let main = self.world.ids().max_by(|a, b| pull(a).total_cmp(&pull(b)));
        let mut velocity = V3::ZERO;
        if self.world.kept().has(Effect::Gravity)
            && let Some(i) = main
        {
            let mass = self.world.body(i).mass;
            if body.mass < 0.05 * mass {
                let r = at - self.world.place(i).at;
                let way = V3::Y.cross(r).normalize_or(V3::X);
                let v = fs_core::constants::NATURE.g * (mass + body.mass) / r.length();
                velocity = all[i] + way * v.sqrt();
            }
        }
        let name = self.fresh_name(base);
        self.things.push(Thing { name, turned: 0.0 });
        // In a flat view everything turns in the plane that is seen.
        let level = self.view.borrow().camera.flat;
        let turning = match body.kind {
            Kind::Planet if body.mass > 1e23 => {
                (if level { V3::Y } else { v3(0.4, 0.9, 0.0) })
                    * if body.mass > 1e26 { 1.7e-4 } else { 7.3e-5 }
            }
            Kind::Star => V3::Y * 2.9e-6,
            Kind::Dead => V3::Y * 200.0,
            _ => V3::ZERO,
        };
        self.alter(|all| all.push(Some(NewBody { body, at, velocity, turning })));
        self.view.borrow_mut().picked = Some(self.things.len() - 1);
        Edit::New
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let shared = self.view.clone();
        let mut view = shared.borrow_mut();
        let mut edit = Edit::None;
        ui.horizontal_wrapped(|ui| {
            let ink =
                if view.arrows { theme::ink(theme::VELOCITY) } else { theme::SOFT_INK.gamma_multiply(0.55) };
            if icons::button_in(ui, Icon::Arrows, "Velocity arrows", ink, true).clicked() {
                view.arrows = !view.arrows;
            }
            let ink =
                if view.net { theme::ink(theme::MOMENTUM) } else { theme::SOFT_INK.gamma_multiply(0.55) };
            if icons::button_in(ui, Icon::Pit, "How spacetime bends", ink, true).clicked() {
                view.net = !view.net;
            }
            self.dimensions(ui, &mut view);
            let Some(i) = view.picked.filter(|&i| self.world.here(i)) else { return };
            ui.separator();
            ui.add(egui::Label::new(egui::RichText::new(&self.things[i].name).strong()).truncate());
            let body = *self.world.body(i);
            let mut number = |ui: &mut Ui, v: &mut f64, hint: &str, unit: &str, speed: f64| {
                let field = crate::format::drag(v).speed(speed).suffix(unit);
                let r = ui.add(field).on_hover_text(hint);
                let still = r.dragged() || r.has_focus();
                if r.changed() {
                    let first = !std::mem::replace(&mut view.changing, still);
                    edit = if first { Edit::New } else { Edit::More };
                } else if !still {
                    view.changing = false;
                }
                r.changed()
            };
            let mut new = body;
            let mut spin = self.world.turning(i);
            let mut changed = number(ui, &mut new.mass, "Mass", " kg", 0.01 * body.mass);
            if changed {
                new.mass = new.mass.clamp(1e-6, 1e40);
                new = match body.kind {
                    Kind::Hole => Body { charge: body.charge, ..Body::hole(new.mass) },
                    _ => new,
                };
            }
            if matches!(body.kind, Kind::Ball | Kind::Stone) {
                let mut micro = body.charge * 1e6;
                if number(ui, &mut micro, "Charge", " µC", 0.01) {
                    new.charge = micro.clamp(-1e6, 1e6) * 1e-6;
                    changed = true;
                }
            }
            if spin != V3::ZERO {
                let day = TAU / spin.length();
                let (unit, name) = if day > 7200.0 { (3600.0, " h a turn") } else { (1.0, " s a turn") };
                let mut turn = day / unit;
                if number(ui, &mut turn, "Time to turn once", name, 0.01 * day / unit) {
                    // Faster than this it would fly apart.
                    let whole = fs_core::constants::NATURE.g * body.mass;
                    let least = 1.2 * TAU * (body.radius * body.radius * body.radius / whole).sqrt();
                    let least =
                        if body.kind == Kind::Ball || body.kind == Kind::Stone { 1e-3 } else { least };
                    spin = spin.normalize() * (TAU / (turn.abs() * unit).max(least));
                    changed = true;
                }
            }
            if changed {
                drop(view);
                self.alter(|all| {
                    if let Some(b) = &mut all[i] {
                        (b.body, b.turning) = (new, spin);
                    }
                });
                return;
            }
            if icons::button(ui, Icon::Eye, "See everything relative to it").clicked() {
                view.by = Some(i);
                view.camera.centre = V3::ZERO;
            }
            if icons::button(ui, Icon::Bin, "Remove").clicked() {
                drop(view);
                self.alter(|all| all[i] = None);
                edit = Edit::New;
            }
        });
        edit
    }

    fn effects(&mut self, ui: &mut Ui) -> Option<Edit> {
        let names: Vec<&str> = self.things.iter().map(|t| t.name.as_str()).collect();
        let look = {
            let view = self.view.borrow();
            view.picked.or(view.by).filter(|&i| self.world.here(i))
        };
        Some(effects::show(&mut self.world, &self.setup, &names, look, ui))
    }

    fn has_effects(&self) -> bool {
        true
    }

    fn pointer(&mut self, ui: &Ui, response: &Response, rect: Rect) -> Option<Edit> {
        let shared = self.view.clone();
        let mut guard = shared.borrow_mut();
        let view = &mut *guard;
        view.camera.size = [f64::from(rect.width()), f64::from(rect.height())];
        let local = |p: Pos2| Pos2::new(p.x - rect.left(), p.y - rect.top());
        let flat = |p: Pos2| [f64::from(p.x), f64::from(p.y)];
        steer(ui, response, rect, &mut view.camera);
        // A finger does not hover, so its last touch stays.
        let at = response.hover_pos().or(response.interact_pointer_pos()).map(local).map(flat);
        view.at = at.or(view.at);
        let tip = |lab: &Self, view: &View, p: Pos2| {
            let (i, at) = lab.tip(view)?;
            let (q, _) = view.camera.to_screen(at)?;
            (Pos2::new(q[0] as f32, q[1] as f32).distance(p) < HANDLE + 6.0).then_some(i)
        };
        if let Some(p) = response.hover_pos().map(local)
            && (tip(self, view, p).is_some() || self.under(view, p).is_some())
        {
            ui.set_cursor_icon(egui::CursorIcon::Grab);
        }
        if response.double_clicked()
            && let Some(i) = response.interact_pointer_pos().and_then(|p| self.under(view, local(p)))
        {
            (view.by, view.camera.centre) = (Some(i), V3::ZERO);
            return Some(Edit::None);
        }
        if response.clicked()
            && let Some(p) = response.interact_pointer_pos().map(local)
            && tip(self, view, p).is_none()
        {
            view.picked = self.under(view, p);
        }
        if response.drag_started()
            && let Some(p) = ui.input(|i| i.pointer.press_origin()).map(local)
        {
            let slide = !response.dragged_by(PointerButton::Primary) || ui.input(|i| i.modifiers.shift);
            view.hold = match (tip(self, view, p), self.under(view, p)) {
                _ if slide => Hold::Slide,
                (Some(i), _) => Hold::Arrow(i, false),
                (None, Some(i)) => {
                    view.picked = Some(i);
                    Hold::Body(i, false)
                }
                (None, None) => Hold::View,
            };
        }
        let mut edit = Edit::None;
        let mut to = None;
        if response.dragged() {
            let d = response.drag_delta();
            let (dx, dy) = (f64::from(d.x), f64::from(d.y));
            let p = response.interact_pointer_pos().map(local).map(flat);
            let moved = d != Vec2::ZERO;
            match view.hold {
                Hold::View if !ui.input(|i| i.multi_touch().is_some()) => view.camera.orbit(dx, dy),
                Hold::Slide => view.camera.pan(dx, dy),
                Hold::Body(i, begun) if moved && self.world.here(i) => {
                    let from = self.origin(view.by);
                    let at = self.world.place(i).at - from;
                    if let Some(r) = p.and_then(|p| view.camera.on_plane(p, at, self.plane(view))) {
                        to = Some((i, Some(r + from), None));
                        edit = if begun { Edit::More } else { Edit::New };
                        view.hold = Hold::Body(i, true);
                    }
                }
                Hold::Arrow(i, begun) if moved && self.world.here(i) => {
                    let at = self.world.place(i).at - self.origin(view.by);
                    let all = self.world.velocities();
                    let mine = view.by.map_or(V3::ZERO, |b| all[self.world.root(b)]);
                    if let Some(r) = p.and_then(|p| view.camera.on_plane(p, at, self.plane(view))) {
                        // Near nothing it is nothing, so that things can be stopped.
                        let v = (r - at) / self.arrow;
                        let v = if (r - at).length() < 0.03 * self.setup.reach { V3::ZERO } else { v };
                        to = Some((
                            i,
                            None,
                            Some(v.clamp_length_max(0.3 * fs_core::constants::NATURE.c) + mine),
                        ));
                        edit = if begun { Edit::More } else { Edit::New };
                        view.hold = Hold::Arrow(i, true);
                    }
                }
                _ => {}
            }
        }
        if response.drag_stopped() {
            view.hold = Hold::Nothing;
        }
        drop(guard);
        if let Some((i, at, velocity)) = to {
            // Never into another: it stops where they touch.
            let mut at = at;
            if let Some(at) = &mut at {
                for k in self.world.ids().filter(|&k| k != i) {
                    let other = self.world.place(k).at;
                    let least = 1.001 * (self.world.body(i).radius + self.world.body(k).radius);
                    if (*at - other).length() < least {
                        *at = other + (*at - other).normalize_or(V3::Y) * least;
                    }
                }
            }
            self.alter(|all| {
                if let Some(b) = &mut all[i] {
                    b.at = at.unwrap_or(b.at);
                    b.velocity = velocity.unwrap_or(b.velocity);
                }
            });
        }
        Some(edit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_laws::State;

    const ALL: [fn() -> Setup; 7] = [
        setups::planets,
        setups::dead_stars,
        setups::bulge,
        setups::floating,
        setups::small_world,
        setups::pool,
        setups::eight,
    ];

    fn open(build: fn() -> Setup) -> SpaceLab {
        let lab = SpaceLab::open(build());
        lab.view.borrow_mut().camera.size = [800.0, 600.0];
        lab
    }

    fn put(lab: &mut SpaceLab, slot: usize, at: [f64; 2]) {
        let size = [800.0, 600.0];
        let (observer, sight) = (Id(0).into(), Default::default());
        let flat = Camera { observer, sight, centre: V3::ZERO, scale: 1.0, size };
        assert_eq!(lab.place(slot, at, &flat), Edit::New);
    }

    fn sound(lab: &SpaceLab, what: &str) {
        for v in lab.laws(1e-3) {
            assert_ne!(v.state(), State::Broken, "{what}: {v:?}");
        }
    }

    #[test]
    fn anything_can_be_dropped_anywhere_and_no_law_breaks() {
        for build in ALL {
            for slot in 0..build().slots.len() {
                let mut lab = open(build);
                (0..40).for_each(|_| lab.step());
                put(&mut lab, slot, [300.0, 330.0]);
                (0..150).for_each(|_| lab.step());
                put(&mut lab, slot, [520.0, 260.0]);
                (0..150).for_each(|_| lab.step());
                sound(&lab, lab.setup.slots[slot].1);
            }
        }
    }

    #[test]
    fn every_effect_can_be_switched_off_and_no_law_breaks() {
        for build in ALL {
            for e in Effect::ALL {
                let mut lab = open(build);
                (0..60).for_each(|_| lab.step());
                lab.world.set_switch(e, Switch::Off);
                (0..200).for_each(|_| lab.step());
                sound(&lab, effects::name(e));
            }
        }
    }

    #[test]
    fn a_flat_scene_stays_flat_whatever_a_hand_puts_in() {
        for build in [setups::pool, setups::eight] {
            for slot in 0..build().slots.len() {
                let mut lab = open(build);
                (0..40).for_each(|_| lab.step());
                put(&mut lab, slot, [300.0, 330.0]);
                (0..200).for_each(|_| lab.step());
                assert!(lab.is_level());
                for i in lab.world.ids() {
                    assert_eq!((lab.world.place(i).at.y, lab.world.place(i).push.y), (0.0, 0.0));
                }
            }
        }
        // And one that is not flat cannot be shown as if it were.
        assert!(!open(setups::bulge).is_level());
    }

    #[test]
    fn slow_motion_has_no_jumps() {
        for build in ALL {
            let mut lab = open(build);
            let at = |lab: &SpaceLab| -> Vec<V3> { lab.seen_ids().map(|i| lab.seen(i).unwrap().1).collect() };
            for _ in 0..60 {
                lab.between(1.0);
                let before = at(&lab);
                lab.step();
                lab.between(0.0);
                assert_eq!(before, at(&lab));
            }
        }
    }

    #[test]
    fn what_is_seen_stays_put_when_something_heavy_comes() {
        let mut lab = open(setups::planets);
        let earth = |lab: &SpaceLab| lab.on_screen(&lab.view.borrow(), 3).unwrap().0;
        let before = earth(&lab);
        let hole = lab.setup.slots.len() - 1;
        put(&mut lab, hole, [250.0, 330.0]);
        assert!(earth(&lab).distance(before) < 0.1);
        let new = lab.on_screen(&lab.view.borrow(), 5).unwrap().0;
        assert!(new.distance(Pos2::new(250.0, 330.0)) < 1.0, "{new:?}");
        // And it stays the thing it was named.
        lab.alter(|all| all[0] = None);
        assert_eq!(lab.things.last().unwrap().name, "Black hole");
        assert_eq!(lab.world.body(4).kind, Kind::Hole);
    }
}
