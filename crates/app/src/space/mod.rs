//! One space in which everything can meet everything: what is drawn, what a
//! hand can do, and the list of effects. The physics is in
//! `crates/sims/space`. See docs/engine/space.md and docs/app/effects.md.

mod effects;
mod einstein;
mod examples;
mod ground;
mod joints;
mod look;
mod net;
mod number;
mod pace;
mod properties;
mod setups;
mod ties;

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
use fs_space::{Body, Effect, Hold as Held, Joint, Kind, NewBody, Shape, Switch, UPRIGHT, USUAL, World};
use look::Part;
use number::Number;
use pace::Pace;
use properties::What;
use setups::{Item, Light, Setup};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

/// Things that a scene can hold.
const MOST: usize = 40;
/// Points of the paths behind things.
const TRAIL: usize = 420;
/// Size of the handle at the tip of the arrow, in points.
const HANDLE: f32 = 12.0;
/// Yaw and pitch of a map, and of a view from the side.
const FROM_ABOVE: [f64; 2] = [0.0, TAU / 4.0];
const FROM_ASIDE: [f64; 2] = [0.0, 0.0];

#[derive(Clone, Copy, PartialEq)]
enum Hold {
    Nothing,
    View,
    Slide,
    /// A thing, and whether it has moved yet.
    Body(usize, bool),
    /// The tip of its arrow.
    Arrow(usize, bool),
    /// A light, whether it is held at its tip, and whether it has moved yet.
    Light(usize, bool, bool),
}

/// Shared between copies, so that rewinding does not move the camera.
struct View {
    camera: Camera3,
    /// `None` is the middle of everything.
    by: Option<usize>,
    picked: Option<usize>,
    /// The string or spring that is picked.
    joint: Option<usize>,
    light: Option<usize>,
    /// How far it was zoomed for the pace it had. Another pace zooms again.
    fitted: f64,
    hold: Hold,
    arrows: bool,
    /// The net that shows how spacetime bends.
    net: bool,
    /// The clock of each thing.
    clocks: bool,
    /// Where the pointer is, from the corner of the view.
    at: Option<[f64; 2]>,
    /// Steps of the solution that are shown.
    solved: usize,
    /// The panel with all that things are was asked for.
    details: bool,
}

#[derive(Clone)]
struct Thing {
    name: String,
    /// What it was called at first. That tells how it looks, and a question finds it so.
    made: String,
    /// A colour that a person chose.
    paint: Option<Color32>,
    /// How far it has turned about its axis, for the picture.
    turned: f64,
    /// How a wheel lies, for the same.
    frame: fs_space::Faces,
    /// What is left of things that crashed and locked.
    wreck: Vec<Part>,
}

impl Thing {
    fn new(name: &str) -> Self {
        Self { name: name.into(), made: name.into(), paint: None, turned: 0.0, frame: UPRIGHT, wreck: vec![] }
    }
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
    lights: Vec<Light>,
    /// Steps between points of the paths.
    every: u64,
    setup: Rc<Setup>,
    /// How far one looks and how fast time runs: the last is the one that holds.
    paces: Vec<Pace>,
    /// Metres of arrow for a metre a second, now and at first.
    arrow: f64,
    first_arrow: f64,
    /// How much of the last step is shown.
    part: f64,
    /// What the question of a book asks for.
    found: examples::Found,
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

pub fn stands() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::stands()))
}

pub fn bend() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::bend()))
}

pub fn swing() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::swing()))
}

pub fn crash() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::crash()))
}

pub fn wheel() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::wheel()))
}

pub fn mercury() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::mercury()))
}

pub fn starlight() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::starlight()))
}

pub fn clocks() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::clocks()))
}

pub fn station() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::station()))
}

pub fn measure() -> Box<dyn Lab> {
    Box::new(SpaceLab::open(setups::measure()))
}

/// Steps between points of the paths, which cover so many seconds of watching.
fn points_apart(tail: f64, speed: f64, step: f64) -> u64 {
    ((tail * speed / step) as u64 / TRAIL as u64).max(1)
}

/// Drawn with wings of solar cells.
fn is_station(name: &str) -> bool {
    name.starts_with("Space station") || name.starts_with("GPS")
}

/// The colour of its outside.
fn colour(name: &str, body: &Body) -> Color32 {
    let rgb = Color32::from_rgb;
    match body.kind {
        Kind::Ball | Kind::Stone if body.charge > 0.0 => RED,
        Kind::Ball | Kind::Stone if body.charge < 0.0 => BLUE,
        Kind::Ball if name.starts_with("Tennis") => rgb(0xC9, 0xDF, 0x3C),
        Kind::Car if name.starts_with("Truck") => rgb(0x3F, 0x7F, 0xB5),
        Kind::Car => rgb(0xD9, 0x4F, 0x3D),
        Kind::Box => rgb(0xC9, 0xA0, 0x6A),
        Kind::Wheel => rgb(0x55, 0x5B, 0x60),
        Kind::Ball if is_station(name) => rgb(0xE4, 0xE7, 0xEA),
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
        let mut world = World::held_by(&setup.joints, &bodies, setup.step, USUAL, setup.ahead);
        for &e in setup.example.iter().filter(|x| !x.starts_real).flat_map(|x| x.leaves) {
            world.set_switch(e, Switch::Off);
        }
        let things = setup.things.iter().map(|t| Thing::new(t.0)).collect();
        let mut camera = Camera3::over(Id(0).into(), V3::ZERO, setup.reach);
        [camera.yaw, camera.pitch] = if setup.flat { setup.from() } else { setup.eye };
        camera.flat = setup.flat;
        let mut fastest = bodies.iter().map(|b| b.velocity.length()).fold(0.0, f64::max);
        if let Some(g) = &setup.ground {
            camera.centre = g.middle - bodies[0].at;
            // As fast as something that falls through the picture.
            fastest = fastest.max((bodies[0].body.surface_pull() * setup.reach).sqrt());
        }
        let view = View {
            camera,
            by: setup.first_view(),
            picked: None,
            joint: None,
            light: None,
            fitted: setup.reach,
            hold: Hold::Nothing,
            arrows: setup.flat && setup.reach < 10.0,
            net: false,
            clocks: setup.clocks,
            at: None,
            solved: 0,
            details: false,
        };
        let every = points_apart(setup.tail, setup.speed, setup.step);
        let arrow = 0.32 * setup.reach / fastest.max(1e-300);
        let mut lab = Self {
            arrow,
            first_arrow: arrow,
            world,
            things,
            part: 1.0,
            found: examples::Found::default(),
            trail: VecDeque::new(),
            lights: setup.lights.clone(),
            every,
            paces: vec![Pace::of(&setup)],
            setup: Rc::new(setup),
            view: Rc::new(RefCell::new(view)),
        };
        lab.mark();
        lab.measure_light();
        lab
    }

    fn ink_of(&self, i: usize) -> Color32 {
        self.things[i].paint.unwrap_or_else(|| colour(&self.things[i].made, self.world.body(i)))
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
        // Something that was caught stays where that was.
        self.world.seen(i, self.found.at.unwrap_or(self.part))
    }

    fn seen_ids(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.world.count()).filter(|&i| self.seen(i).is_some())
    }

    /// The first thing is the ground that everything stands on.
    fn is_ground(&self, i: usize) -> bool {
        i == 0 && self.setup.ground.is_some()
    }

    /// What a view of this one looks at, from its middle.
    fn home(&self, by: Option<usize>) -> V3 {
        match &self.setup.ground {
            Some(g) if by == Some(0) => g.middle + self.foot(),
            _ => V3::ZERO,
        }
    }

    /// Start as at first, in the world of the book or in the real one.
    pub fn begin_again(&mut self, real: bool) {
        let bodies: Vec<NewBody> = self.setup.things.iter().map(|t| t.1.clone()).collect();
        self.things = self.setup.things.iter().map(|t| Thing::new(t.0)).collect();
        self.take_pace(Pace::of(&self.setup.clone()));
        self.world.fill(&bodies, &self.setup.joints);
        for &e in self.setup.example.iter().flat_map(|x| x.leaves) {
            self.world.set_switch(e, if real { Switch::Auto } else { Switch::Off });
        }
        (self.found, self.part) = (examples::Found { again: true, ..self.nothing_found(false) }, 1.0);
        self.lights.clone_from(&self.setup.lights);
        self.trail.clear();
        self.mark();
        self.measure_light();
        let mut view = self.view.borrow_mut();
        (view.by, view.picked, view.joint) = (self.setup.first_view(), None, None);
        (view.light, view.hold) = (None, Hold::Nothing);
    }

    /// For a car that follows a road. That is part of the question, not a change.
    pub fn set_friction(&mut self, i: usize, to: f64) {
        self.alter(|all| {
            if let Some(b) = &mut all[i] {
                b.body.friction = to;
            }
        });
        self.found.changed = false;
    }

    /// Everything lies and moves in the plane that a flat view shows, so that it
    /// stays there.
    fn is_level(&self) -> bool {
        let v = self.world.velocities();
        let n = self.setup.normal();
        let y = self.world.ids().next().map_or(0.0, |i| self.world.place(i).at.dot(n));
        self.world.ids().all(|i| {
            let (p, spin) = (self.world.place(i).at, self.world.turning(i));
            if self.setup.ground.is_some_and(|g| !g.upright) {
                // On the ground it is a map, whatever is thrown up.
                return true;
            }
            (p.dot(n) - y).abs() <= 1e-9 * self.setup.reach
                && v[i].dot(n).abs() <= 1e-9 * v[i].length()
                && (spin - n * spin.dot(n)).length() <= 1e-9 * spin.length()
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
        self.alter_all(|all, _| change(all));
    }

    fn alter_all(&mut self, change: impl FnOnce(&mut Vec<Option<NewBody>>, &mut Vec<Joint>)) {
        let mut all = self.world.bodies();
        let was = all.len();
        let mut joints = self.world.joints();
        // A ball that flies on while something else changes was thrown when it was.
        let asked = self.asked().filter(|_| self.found.at.is_none());
        let way = |all: &[Option<NewBody>]| all[asked?].as_ref().map(|b| (b.at, b.velocity));
        let before = way(&all);
        change(&mut all, &mut joints);
        let thrown = self.found.thrown;
        self.found = self.nothing_found(true);
        // A clock is read anew from here, as its rate may be another one now.
        let clocks = self.setup.example.is_some_and(|e| e.name == examples::CLOCKS.name);
        if before.is_some() && way(&all) == before && !clocks {
            self.found.thrown = thrown;
        }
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
            if view.joint.is_some_and(|j| j >= joints.len()) || kept.len() < was {
                view.joint = None;
            }
            if kept.len() < was {
                view.hold = Hold::Nothing;
            }
        }
        let old = self.middle();
        // What is new sets its clock by the one that is looked from.
        let by = self.view.borrow().by.filter(|&b| b < self.world.count());
        let new_clock = by.map_or(0.0, |b| self.world.clocks()[self.world.root(b)]);
        let clocks: Vec<f64> =
            kept.iter().map(|&i| self.world.clocks().get(i).copied().unwrap_or(new_clock)).collect();
        joints.retain_mut(|j| match (to(j.a), to(j.b)) {
            (Some(a), Some(b)) => {
                (j.a, j.b) = (a, b);
                true
            }
            _ => false,
        });
        self.world.fill(&bodies, &joints);
        self.world.set_clocks(&clocks);
        self.measure_light();
        // Another mass moves the middle of everything. What is seen stays put.
        let by = self.middle() - old;
        self.trail.iter_mut().for_each(|w| w.middle += by);
        let mut view = self.view.borrow_mut();
        if view.by.is_none() {
            view.camera.centre -= by;
        }
        drop(view);
        if let Some(i) = self.pace().by {
            match to(i) {
                Some(new) => self.paces.last_mut().expect("there is always one").by = Some(new),
                None => self.go_home(),
            }
        }
    }

    /// The switch between the map from above and the view that turns.
    fn dimensions(&self, ui: &mut Ui, view: &mut View) {
        let level = self.is_level();
        for (flat, name, hint) in [(true, "2D", "Without depth"), (false, "3D", "Turn it by hand")] {
            let on = view.camera.flat == flat;
            let text = egui::RichText::new(name).strong();
            let button = egui::Button::selectable(on, text);
            let r = ui.add_enabled(on || !flat || level, button);
            let r = r.on_hover_text(hint);
            let r = r.on_disabled_hover_text("Not everything lies and moves in one plane");
            if r.clicked() && !on {
                self.show_flat(view, flat);
            }
        }
    }

    fn show_flat(&self, view: &mut View, flat: bool) {
        view.camera.flat = flat;
        [view.camera.yaw, view.camera.pitch] = if flat {
            self.setup.from()
        } else if self.setup.flat {
            if self.setup.ground.is_some() { self.setup.eye } else { [0.45, 0.6] }
        } else {
            self.setup.eye
        };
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
            Kind::Car => 15.0,
            Kind::Wheel => 13.0,
            Kind::Ball if body.mass > 1e5 => 9.0,
            _ => 5.0,
        };
        let size = if body.kind == Kind::Car { 0.6 * body.reach() } else { body.radius };
        ((size * view.camera.points(depth)) as f32).max(least)
    }

    fn on_screen(&self, view: &View, i: usize) -> Option<(Pos2, f32)> {
        let (body, at) = self.seen(i)?;
        let (p, depth) = view.camera.to_screen(at - self.origin(view.by))?;
        Some((Pos2::new(p[0] as f32, p[1] as f32), self.radius(view, &body, depth)))
    }

    fn under(&self, view: &View, p: Pos2) -> Option<usize> {
        let from = self.origin(view.by);
        let inside = self.pointed(view, [f64::from(p.x), f64::from(p.y)]).map(|r| r + from);
        let near = |i: usize| {
            let (at, r) = self.on_screen(view, i)?;
            if self.world.here(i) && matches!(self.world.body(i).shape, Shape::Box(_)) {
                // A long one is not round at all.
                let off = self.world.over(i, inside?, 0.0).0 * view.camera.points(view.camera.distance);
                if off < 8.0 {
                    return Some((r, i));
                }
            }
            let off = at.distance(p);
            // Small ones in front of large ones can still be taken.
            (off < r.max(14.0)).then_some((r, i))
        };
        self.seen_ids()
            .filter(|&i| !self.is_ground(i))
            .filter_map(near)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    }

    /// Where a point of the view is in space, as seen from whoever looks.
    fn pointed(&self, view: &View, at: [f64; 2]) -> Option<V3> {
        let home = self.home(view.by);
        let near = |r: &V3| (*r - home).length() < 6.0 * self.pace().reach;
        let level = view.camera.on_plane(at, home, self.plane(view)).filter(near);
        level.or_else(|| view.camera.on_plane(at, view.camera.centre, view.camera.back()))
    }

    /// Velocity relative to whoever looks.
    fn moving(&self, view: &View, i: usize) -> V3 {
        let all = self.world.velocities();
        all[i] - view.by.map_or(V3::ZERO, |b| all[self.world.root(b)])
    }

    /// The tip of the arrow of what is picked.
    fn tip(&self, view: &View) -> Option<(usize, V3)> {
        let i = view.picked.filter(|&i| self.world.here(i) && !self.is_ground(i))?;
        let at = self.seen(i)?.1 - self.origin(view.by);
        let least = self.pace().reach * 0.16;
        let v = self.moving(view, i) * self.arrow;
        // An arrow of nothing still needs a tip to pull.
        let v = if v.length() < 1e-3 * least { V3::X * least } else { v };
        Some((i, at + v))
    }

    /// The plane in which a hand moves things: level if one looks from above.
    fn plane(&self, view: &View) -> V3 {
        let back = view.camera.back();
        if self.setup.ground.is_some_and(|g| g.upright) && back.z.abs() > 0.2 {
            return V3::Z;
        }
        if back.y.abs() > 0.4 { V3::Y } else { back }
    }

    // ---- drawing --------------------------------------------------------

    fn draw_paths(&self, p: &mut Picture, view: &View) {
        let from = |w: &Was| view.by.map_or(w.middle, |b| w.at[self.world.root(b)]);
        // The last step may not be shown to its end yet.
        let last = self.world.step_number();
        let trail = || self.trail.iter().filter(move |w| w.step < last || self.part >= 1.0);
        let here = self.origin(view.by);
        for i in (0..self.world.count()).filter(|&i| !self.is_ground(i)) {
            let ink = blend(self.ink_of(i), theme::INK, 0.25);
            let paper = theme::ink(theme::PAPER);
            let now = self.seen(i).map(|x| x.1 - here);
            let line: Vec<V3> = trail().map(|w| w.at[i] - from(w)).chain(now).collect();
            // It fades out behind.
            for (k, part) in line.chunks(60).enumerate() {
                let end = line.get(60 * (k + 1)).copied();
                let part: Vec<V3> = part.iter().copied().chain(end).collect();
                let old = 1.0 - (60 * k) as f32 / line.len() as f32;
                // New rounds cover old ones.
                p.near = 1e-3 * self.pace().reach * f64::from(1.0 - old);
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

    /// Ways to the stars that light a place, and what part of its light each gives.
    /// Only for the look: a star of more mass is taken as brighter, as M³·⁵.
    fn lamps(&self, i: usize, at: V3, from: V3) -> Vec<(V3, f64)> {
        let star = |k: &usize| *k != i && self.world.body(*k).kind == Kind::Star;
        let mut lamps: Vec<(V3, f64)> = self
            .seen_ids()
            .filter(star)
            .filter_map(|k| {
                let (body, place) = self.seen(k)?;
                let way = place - from - at;
                Some((
                    way.normalize_or_zero(),
                    fs_core::math::pow(body.mass / 2e30, 3.5) / way.length_squared(),
                ))
            })
            .collect();
        let all: f64 = lamps.iter().map(|l| l.1).sum();
        lamps.iter_mut().for_each(|l| l.1 /= all);
        lamps
    }

    /// A ball of stripes, wide by its spin, with a night side if there is a star.
    fn draw_globe(&self, p: &mut Picture, view: &View, i: usize, (at, size): (V3, f64), ink: Color32) {
        let lamps = self.lamps(i, at, self.origin(view.by));
        let dark = |colour: Color32, out: V3| {
            if lamps.is_empty() {
                return colour;
            }
            let light: f64 = lamps.iter().map(|(way, part)| part * way.dot(out).max(0.0)).sum();
            // Dusk is short, so that the edge of the night is seen.
            blend(colour, theme::INK, 0.72 * (1.0 - (2.5 * light).min(1.0)))
        };
        let body = self.world.body(i);
        let spin = self.world.turning(i);
        let turned = self.things[i].turned - (1.0 - self.part) * spin.length() * self.world.step_size();
        let flat = if self.world.kept().has(Effect::Bulge) { body.flat(spin.length()) } else { 0.0 };
        // The same volume, wider and less high.
        let wide = size * (1.0 + flat / 3.0);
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
        p.disc(at, 0.96 * high, dark(ink, (eye - at).normalize_or_zero()));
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
                let stripe = if (c / 4) % 2 == 0 { ink } else { pale };
                p.face(&corners, dark(stripe, (middle - at).normalize_or_zero()));
            }
        }
    }

    fn draw_things(&self, painter: &Painter, rect: Rect, view: &View) {
        let from = self.origin(view.by);
        if let Some(g) = &self.setup.ground {
            ground::draw(self.world.body(0), g, painter, rect, &view.camera, from);
        }
        let mut p = Picture::new(&view.camera, rect);
        if let Some(g) = &self.setup.ground {
            self.draw_props(g, &mut p, &view.camera, from);
        }
        self.draw_joints(&mut p, view, from);
        if view.net {
            net::draw(&self.world, &mut p, &view.camera, from, self.part);
        }
        self.draw_paths(&mut p, view);
        let mut words = self.draw_oval(&mut p, from);
        words.extend(self.draw_lights(&mut p, view, from));
        let mut names = vec![];
        for i in self.seen_ids().filter(|&i| !self.is_ground(i)) {
            let Some((body, at)) = self.seen(i) else { continue };
            let (body, at) = (&body, at - from);
            let Some((_, depth)) = view.camera.to_screen(at) else { continue };
            let r = self.radius(view, body, depth);
            let ink = self.things[i].paint.unwrap_or_else(|| colour(&self.things[i].made, body));
            let size = f64::from(r) / view.camera.points(depth);
            let real = body.radius * view.camera.points(depth) > 13.0;
            match body.kind {
                _ if !self.things[i].wreck.is_empty() => {
                    self.things[i]
                        .wreck
                        .iter()
                        .for_each(|w| self.draw_part(&mut p, &view.camera, i, at, w, depth));
                }
                Kind::Car | Kind::Box => {
                    self.draw_part(&mut p, &view.camera, i, at, &Part::of(body, ink), depth);
                }
                Kind::Wheel => self.draw_wheel(&mut p, i, at, size, ink),
                Kind::Ball if is_station(&self.things[i].made) => {
                    self.draw_station(&mut p, at, size, ink);
                }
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
                _ if (real || body.kind == Kind::Planet) && body.charge == 0.0 => {
                    self.draw_globe(&mut p, view, i, (at, size), ink)
                }
                _ => p.ball(at, size, ink, body.charge.signum() * f64::from(u8::from(body.charge != 0.0))),
            }
            names.push((i, at, r));
            if (view.arrows || view.picked == Some(i)) && self.world.here(i) {
                let v = self.moving(view, i) * self.arrow;
                if v.length() > 0.01 * self.pace().reach {
                    p.arrow(at, at + v, 3.2, theme::ink(theme::VELOCITY));
                }
            }
        }
        if self.world.compares() {
            for i in self.world.ids().filter(|&i| !self.is_ground(i)) {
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
        } else if let Some(text) = effects::slower(&self.world, |i| &self.things[i].name) {
            net::card(painter, rect, vec![text], |_| theme::INK);
        } else if view.clocks {
            let one = |i: usize| {
                let (at, r) = self.on_screen(view, i)?;
                Some(einstein::Dial { at: at + Vec2::new(0.0, r), lead: self.lead(view, i)? })
            };
            let dials: Vec<_> = self.seen_ids().filter_map(one).collect();
            self.draw_clocks(painter, rect, view, &dials);
        } else if !words.is_empty() && !view.net {
            net::card(painter, rect, words, |i| if i == 0 { theme::INK } else { theme::SOFT_INK });
        } else if view.net {
            net::words(&self.world, painter, rect, view, from, self.part);
        }
        if let Some((q, r)) = view
            .picked
            .filter(|&i| self.world.here(i) && !self.is_ground(i))
            .and_then(|i| self.on_screen(view, i))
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
        if self.found.at.is_some() {
            return self.world.rest();
        }
        let before = self.asked().filter(|_| self.setup.example.is_some());
        let before = before.map(|i| (self.world.place(i).at, self.world.velocities()[i]));
        let first = (self.world.place(0).at, self.world.velocities()[0]);
        let (known, lies) = (self.world.events().len(), self.world.lies());
        let from = self.world.step_number();
        self.world.step();
        self.follow_steps(from);
        self.lock_up(known, &lies);
        self.measure(before, first);
        let h = self.world.step_size();
        for i in 0..self.things.len() {
            if self.world.here(i) {
                let more = self.world.turning(i).length() * h;
                self.things[i].turned = (self.things[i].turned + more) % TAU;
                if self.world.body(i).kind == Kind::Wheel {
                    self.things[i].frame = look::turned(self.things[i].frame, self.world.turning(i) * h);
                }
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

    fn time_of(&self, step: f64) -> f64 {
        pace::time_of(&self.paces, step)
    }

    fn step_at(&self, time: f64) -> f64 {
        pace::step_at(&self.paces, time)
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
        self.pace().speed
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
        view.camera.centre = self.home(by);
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, _: &Camera) {
        self.fit_view();
        let shared = self.view.clone();
        let mut view = shared.borrow_mut();
        view.camera.size = [f64::from(rect.width()), f64::from(rect.height())];
        self.draw_things(painter, rect, &view);
    }

    fn between(&mut self, part: f64) {
        self.part = part.clamp(0.0, 1.0);
    }

    fn stopped(&self) -> bool {
        self.found.at.is_some() || self.world.halt().is_some() || self.world.stuck().is_some()
    }

    fn begins(&mut self) -> bool {
        std::mem::take(&mut self.found.again)
    }

    fn hint(&self, _: &Camera) -> Option<([f64; 2], &'static str)> {
        let view = self.view.borrow();
        if self.setup.hint.0 == "Starlight" {
            let at = self.lights.first()?.at - self.origin(view.by);
            return Some((view.camera.to_screen(at)?.0, self.setup.hint.1));
        }
        let i = self.things.iter().position(|t| t.name == self.setup.hint.0)?;
        let (p, _) = self.on_screen(&view, i)?;
        Some(([f64::from(p.x), f64::from(p.y)], self.setup.hint.1))
    }

    /// `no NAME` switches an effect off, and `all` switches them all on.
    fn stage(&mut self, step: &Step) {
        for word in &step.show {
            for e in Effect::ALL {
                let off = word.strip_prefix("no ").is_some_and(|w| effects::name(e).eq_ignore_ascii_case(w));
                if word == "clocks" {
                    self.view.borrow_mut().clocks = true;
                } else if word == "net" {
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
        setups::slots().map(|s| (s.0, s.1)).collect()
    }

    fn groups(&self) -> Vec<(&'static str, usize)> {
        setups::GROUPS.iter().map(|g| (g.0, g.1.len())).collect()
    }

    fn pins(&self) -> Vec<usize> {
        let of = |name: &&str| setups::slots().position(|s| s.1 == *name);
        self.setup.pins.iter().filter_map(of).collect()
    }

    fn place(&mut self, slot: usize, at: [f64; 2], _: &Camera) -> Edit {
        let Some(&(_, base, item)) = setups::slots().nth(slot) else { return Edit::None };
        if self.world.count() >= MOST {
            return Edit::None;
        }
        let make = match item {
            Item::Thing(make) => make,
            Item::Starlight => return self.place_light(at),
            Item::String | Item::Spring | Item::Rod | Item::Hinge => return self.place_joint(item, at),
        };
        let body = make();
        self.part = 1.0;
        let from = self.origin(self.view.borrow().by);
        let mut at = {
            let view = self.view.borrow();
            let Some(at) = self.pointed(&view, at) else { return Edit::None };
            at + from
        };
        // Beside what is already there, not in it.
        for _ in 0..8 {
            for i in self.world.ids().collect::<Vec<_>>() {
                let r = at - self.world.place(i).at;
                let two = self.world.body(i);
                if two.solid() && two.radius > 20.0 * body.reach() {
                    // On the ground, with its lowest part.
                    let (high, up) = self.world.over(i, at, body.reach());
                    at += up * (1.02 * body.stands() - high).max(0.0);
                    continue;
                }
                let least = body.reach() + two.reach() + 0.02 * body.radius.min(two.radius);
                if r.length() < least {
                    let way = r.normalize_or(V3::X);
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
            && self.setup.ground.is_none()
            && let Some(i) = main
        {
            let mass = self.world.body(i).mass;
            if body.mass < 0.05 * mass {
                let r = at - self.world.place(i).at;
                let way = V3::Y.cross(r).normalize_or(V3::X);
                let v = fs_core::constants::NATURE.g * (mass + body.mass) / r.length();
                velocity = all[i] + way * v.sqrt();
                let two = self.world.body(i);
                if two.solid() && self.world.over(i, at, body.reach()).0 < 4.0 * body.reach() {
                    // It lies there, or falls the last bit.
                    velocity = all[i] + self.world.turning(i).cross(r);
                }
            }
        }
        let name = self.fresh_name(base);
        self.things.push(Thing::new(&name));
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
        let lies = self.upright(main, at);
        let very_different = self.is_another_size(&body);
        self.alter(|all| all.push(Some(NewBody { body, at, velocity, turning, lies })));
        let new = self.things.len() - 1;
        {
            let mut view = self.view.borrow_mut();
            (view.picked, view.light) = (Some(new), None);
        }
        if very_different {
            self.go_to(new);
        }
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
            if self.setup.example.is_some()
                && icons::button(ui, Icon::Restart, "Once more from the start").clicked()
            {
                let left = self.setup.example.and_then(|x| x.leaves.first());
                let air = left.is_some_and(|&e| self.world.switch(e) != Switch::Off);
                drop(view);
                self.begin_again(air);
                edit = Edit::New;
                return;
            }
            let ink =
                if view.net { theme::ink(theme::MOMENTUM) } else { theme::SOFT_INK.gamma_multiply(0.55) };
            if self.setup.ground.is_none()
                && icons::button_in(ui, Icon::Pit, "How spacetime bends", ink, true).clicked()
            {
                view.net = !view.net;
            }
            let ink =
                if view.clocks { theme::ink(theme::VELOCITY) } else { theme::SOFT_INK.gamma_multiply(0.55) };
            if self.setup.ground.is_none() && icons::button_in(ui, Icon::Clock, "Clocks", ink, true).clicked()
            {
                view.clocks = !view.clocks;
            }
            self.dimensions(ui, &mut view);
            if self.pace().by.is_some() && icons::button(ui, Icon::Map, "Back to the whole scene").clicked() {
                drop(view);
                self.go_home();
                edit = Edit::New;
                return;
            }
            if let Some(j) = view.joint.filter(|&j| j < self.world.joints().len()) {
                drop(view);
                edit = self.joint_controls(ui, j);
                return;
            }
            if let Some(l) = view.light.filter(|&l| l < self.lights.len()) {
                drop(view);
                edit = self.light_controls(ui, l);
                return;
            }
            let Some(i) = view.picked.filter(|&i| self.world.here(i)) else { return };
            ui.separator();
            ui.add(egui::Label::new(egui::RichText::new(&self.things[i].name).strong()).truncate());
            let ground = self.is_ground(i);
            let (mass, limits) = (self.world.body(i).mass, self.limits(i, What::Mass));
            let hint = "Mass: drag sideways, or tap to type";
            let field =
                Number { name: "Mass", hint, family: &number::MASS, limits, pace: 0.01 * mass, told: false };
            if let Some((to, e)) = ui.push_id(i, |ui| field.field(ui, mass)).inner {
                drop(view);
                self.set(i, What::Mass, to);
                edit = e;
                return;
            }
            if icons::button(ui, Icon::Details, "All that it is, to change").clicked() {
                view.details = true;
            }
            if self.pace().by != Some(i)
                && self.is_far_too_small(&view, i)
                && icons::button(ui, Icon::Enlarge, "Go to it, at a speed that suits it").clicked()
            {
                drop(view);
                self.go_to(i);
                edit = Edit::New;
                return;
            }
            if icons::button(ui, Icon::Eye, "See everything relative to it").clicked() {
                view.by = Some(i);
                view.camera.centre = self.home(Some(i));
            }
            if ground {
                return;
            }
            drop(view);
            if icons::button(ui, Icon::Copy, "Make another (Ctrl D)").clicked() {
                edit = self.copy_picked();
            }
            if icons::button(ui, Icon::Bin, "Remove (Delete)").clicked() {
                edit = self.remove_picked();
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

    fn objects(&mut self, ui: &mut Ui) -> Option<Edit> {
        Some(self.show_objects(ui))
    }

    fn has_objects(&self) -> bool {
        true
    }

    fn wants_objects(&mut self) -> bool {
        std::mem::take(&mut self.view.borrow_mut().details)
    }

    fn remove(&mut self) -> Edit {
        self.remove_picked()
    }

    fn make_another(&mut self) -> Edit {
        self.copy_picked()
    }

    fn question(&mut self, ui: &mut Ui) -> Option<Edit> {
        let mut open = self.view.borrow().solved;
        let edit = examples::show(self, &mut open, ui);
        self.view.borrow_mut().solved = open;
        Some(edit)
    }

    fn has_question(&self) -> bool {
        self.setup.example.is_some()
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
            (view.by, view.camera.centre) = (Some(i), self.home(Some(i)));
            return Some(Edit::None);
        }
        if response.clicked()
            && let Some(p) = response.interact_pointer_pos().map(local)
            && tip(self, view, p).is_none()
        {
            let pin = self.pin_under(view, p);
            view.picked = if pin.is_some() { None } else { self.under(view, p) };
            view.joint = if view.picked.is_none() { self.joint_under(view, p) } else { None };
            view.light = self.light_under(view, p).map(|x| x.0);
            if view.light.is_some() {
                (view.picked, view.joint) = (None, None);
            }
        }
        if response.drag_started()
            && let Some(p) = ui.input(|i| i.pointer.press_origin()).map(local)
        {
            let slide = !response.dragged_by(PointerButton::Primary) || ui.input(|i| i.modifiers.shift);
            view.hold = match (tip(self, view, p), self.under(view, p)) {
                _ if slide => Hold::Slide,
                _ if let Some((i, tip)) = self.light_under(view, p) => {
                    (view.picked, view.joint, view.light) = (None, None, Some(i));
                    Hold::Light(i, tip, false)
                }
                (Some(i), _) => Hold::Arrow(i, false),
                (None, Some(i)) => {
                    (view.picked, view.joint, view.light) = (Some(i), None, None);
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
                Hold::Light(i, tip, begun) if moved && i < self.lights.len() => {
                    let from = self.origin(view.by);
                    let through = self.lights[i].at - from;
                    if let Some(r) = p.and_then(|p| view.camera.on_plane(p, through, self.plane(view))) {
                        view.hold = Hold::Light(i, tip, true);
                        drop(guard);
                        self.move_light(i, r + from, tip);
                        return Some(if begun { Edit::More } else { Edit::New });
                    }
                }
                Hold::Arrow(i, begun) if moved && self.world.here(i) => {
                    let at = self.world.place(i).at - self.origin(view.by);
                    let all = self.world.velocities();
                    let mine = view.by.map_or(V3::ZERO, |b| all[self.world.root(b)]);
                    if let Some(r) = p.and_then(|p| view.camera.on_plane(p, at, self.plane(view))) {
                        // Near nothing it is nothing, so that things can be stopped.
                        let v = (r - at) / self.arrow;
                        let v = if (r - at).length() < 0.03 * self.pace().reach { V3::ZERO } else { v };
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
        if let Some((i, Some(at), None)) = to
            && self.drag_held(i, at)
        {
            return Some(edit);
        }
        if let Some((i, at, mut velocity)) = to {
            // Never into another: it stops where they touch.
            let mut at = at;
            if let Some(at) = &mut at {
                for k in self.world.ids().filter(|&k| k != i) {
                    let other = self.world.place(k).at;
                    let (body, ground) = (self.world.body(i), self.world.body(k));
                    if ground.solid() && ground.radius > 20.0 * body.reach() {
                        let (high, up) = self.world.over(k, *at, body.reach());
                        let low = if body.shape.half().is_some() { self.lowest(i, up) } else { body.radius };
                        *at += up * (1.001 * low - high).max(0.0);
                        continue;
                    }
                    let (one, two) = (body.reach(), ground.reach());
                    let least = one + two + 1e-3 * one.min(two);
                    if (*at - other).length() < least {
                        *at = other + (*at - other).normalize_or(V3::X) * least;
                    }
                }
            }
            // What hangs on a string stays on it, and starts from rest.
            let hangs = matches!(self.setup.ground, Some(g) if g.props == setups::Props::Ceiling);
            let string = self.world.joints().into_iter().find(|j| j.a == i || j.b == i);
            if let (true, Some(at), Some(Joint { b, hook, hold: Held::String { length, stiff }, .. })) =
                (hangs, &mut at, string.filter(|j| j.a == i))
            {
                let hang = self.world.place(b).at + hook;
                let way = (*at - hang).normalize_or(-V3::Y);
                let pull = self.world.body(i).mass * setups::PULL * -way.y;
                *at = hang + way * (length + pull.max(0.0) / stiff);
                velocity = Some(V3::ZERO);
            } else if let (Some(at), Some(j)) = (&mut at, string)
                && let Held::String { length, .. } = j.hold
            {
                let other = if j.a == i {
                    self.world.place(j.b).at + j.hook
                } else {
                    self.world.place(j.a).at - j.hook
                };
                *at = other + (*at - other).clamp_length_max(length);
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
pub mod tests {
    use super::*;
    use fs_laws::State;

    const ALL: [fn() -> Setup; 17] = [
        setups::measure,
        setups::planets,
        setups::dead_stars,
        setups::bulge,
        setups::floating,
        setups::small_world,
        setups::pool,
        setups::eight,
        setups::stands,
        setups::bend,
        setups::swing,
        setups::crash,
        setups::wheel,
        setups::station,
        setups::mercury,
        setups::starlight,
        setups::clocks,
    ];

    pub fn open(build: fn() -> Setup) -> SpaceLab {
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
        // Each scene on its own thread, or this takes a while.
        std::thread::scope(|all| {
            for build in ALL {
                all.spawn(move || {
                    for slot in 0..setups::slots().count() {
                        let mut lab = open(build);
                        let ties =
                            !matches!(setups::slots().nth(slot).unwrap().2, Item::Thing(_) | Item::Starlight);
                        if ties && lab.things.len() < 2 {
                            continue;
                        }
                        (0..40).for_each(|_| lab.step());
                        put(&mut lab, slot, [300.0, 330.0]);
                        (0..150).for_each(|_| lab.step());
                        put(&mut lab, slot, [520.0, 260.0]);
                        (0..150).for_each(|_| lab.step());
                        sound(&lab, setups::slots().nth(slot).unwrap().1);
                    }
                });
            }
        });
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
            for slot in 0..setups::slots().count() {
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
        put(&mut lab, slot("Black hole"), [250.0, 330.0]);
        assert!(earth(&lab).distance(before) < 0.1);
        let new = lab.on_screen(&lab.view.borrow(), 5).unwrap().0;
        assert!(new.distance(Pos2::new(250.0, 330.0)) < 1.0, "{new:?}");
        // And it stays the thing it was named.
        lab.alter(|all| all[0] = None);
        assert_eq!(lab.things.last().unwrap().name, "Black hole");
        assert_eq!(lab.world.body(4).kind, Kind::Hole);
    }

    // ---- questions out of a book

    /// Run until everything that is asked was measured.
    fn answered(lab: &mut SpaceLab, count: usize) -> Vec<f64> {
        for _ in 0..3000 {
            if lab.found.values.len() == count {
                break;
            }
            lab.step();
        }
        sound(lab, lab.setup.example.unwrap().name);
        assert!(lab.world.error() < 1.0 && lab.world.halt().is_none());
        lab.found.values.clone()
    }

    fn printed(value: f64, lab: &SpaceLab, k: usize) {
        let book = lab.setup.example.unwrap().answers[k].book;
        let digits = book.split_once('.').map_or(0, |x| x.1.len());
        assert_eq!(format!("{value:.digits$}"), book, "{value}");
    }

    fn near(found: f64, formula: f64, part: f64) {
        assert!((found / formula - 1.0).abs() < part, "{found} is not {formula}");
    }

    #[test]
    fn the_ball_into_the_stands_takes_the_time_of_the_book() {
        let mut lab = open(setups::stands);
        let found = answered(&mut lab, 3);
        let (g, up) = (setups::PULL, 30.0 * 0.5f64.sqrt());
        let time = (up + (up * up - 20.0 * g).sqrt()) / g;
        let down = g * time - up;
        near(found[0], time, 2e-5);
        near(found[1], (up * up + down * down).sqrt(), 2e-5);
        printed(found[0], &lab, 0);
        printed(found[1], &lab, 1);
        // The book says 53.1° below level. That is its angle from straight down.
        near(found[2], fs_core::math::atan2(down, up) * 360.0 / TAU, 2e-5);
        printed(90.0 - found[2], &lab, 2);
        assert!(lab.stopped());
        // Where it was caught, someone waits.
        let at = lab.seen(1).unwrap().1;
        assert!((at.x - 80.4).abs() < 0.1 && (at.y - 11.0).abs() < 1e-6, "{at}");

        // Real air brings it down sooner, slower and shorter.
        lab.begin_again(true);
        let real = answered(&mut lab, 3);
        assert!(real[0] < 0.9 * found[0] && real[1] < 0.7 * found[1], "{real:?}");
        assert!(lab.seen(1).unwrap().1.x < 60.0);
    }

    #[test]
    fn the_car_needs_the_friction_of_the_book() {
        let mut lab = open(setups::bend);
        let found = answered(&mut lab, 2);
        near(found[0], 1125.0, 1e-3);
        near(found[1], 625.0 / (500.0 * setups::PULL), 1e-3);
        printed(found[0], &lab, 0);
        assert_eq!(format!("{:.2}", found[1]), lab.setup.example.unwrap().answers[1].book);
        // What it can do without is found by trying, as a student would.
        let slides = |rub: f64, air: bool| {
            let mut lab = open(setups::bend);
            lab.begin_again(air);
            lab.set_friction(1, rub);
            let slid = (0..600).any(|_| {
                lab.step();
                lab.world.age() > 1.0 && lab.slides()
            });
            sound(&lab, "bend");
            slid
        };
        let (mut low, mut high) = (0.05, 0.3);
        assert!(slides(low, false) && !slides(high, false));
        while high - low > 5e-4 {
            let middle = 0.5 * (low + high);
            if slides(middle, false) { low = middle } else { high = middle }
        }
        assert_eq!(format!("{high:.2}"), "0.13");
        // On ice it leaves its lane.
        let mut ice = open(setups::bend);
        ice.set_friction(1, 0.08);
        (0..1000).for_each(|_| ice.step());
        assert!(ice.outside() > 20.0, "{}", ice.outside());
        // A tyre has to creep to hold, so it needs a little more than the least.
        near(high, 0.1276, 0.015);
        // A real car that coasts gets slower in air, and then needs less.
        lab.begin_again(true);
        (0..1500).for_each(|_| lab.step());
        assert!(lab.found.values[1] < 0.8 * found[1], "{:?}", lab.found.values);
    }

    #[test]
    fn the_pendulum_is_as_fast_as_in_the_book() {
        let mut lab = open(setups::swing);
        let found = answered(&mut lab, 1);
        near(found[0], (2.0 * setups::PULL * (1.0 - cos(TAU / 12.0))).sqrt(), 3e-4);
        printed(found[0], &lab, 0);
        // In air each pass is a little slower than the one before.
        lab.begin_again(true);
        let mut passes = vec![];
        for _ in 0..2000 {
            lab.step();
            if lab.found.values.first() != passes.last() {
                passes.extend(lab.found.values.first());
            }
        }
        assert!(passes.len() > 15 && passes.is_sorted_by(|a, b| a > b), "{passes:?}");
        assert!(passes[0] < found[0] && passes[passes.len() - 1] < 0.995 * found[0], "{passes:?}");
    }

    #[test]
    fn a_hand_cannot_pull_a_ball_off_its_string() {
        let mut lab = open(setups::swing);
        let asked = lab.asked().unwrap();
        lab.alter(|all| all[asked].as_mut().unwrap().velocity = V3::ZERO);
        assert!(lab.found.changed);
        assert_eq!(lab.world.joints().len(), 1);
        // Without the ball there is nothing to hold.
        lab.alter(|all| all[asked] = None);
        assert!(lab.world.joints().is_empty() && lab.asked().is_none());
        (0..50).for_each(|_| lab.step());
        lab.begin_again(false);
        assert!(lab.asked().is_some() && lab.world.joints().len() == 1);
    }

    #[test]
    fn the_wreck_flies_as_in_the_book() {
        let mut lab = open(setups::crash);
        let found = answered(&mut lab, 2);
        let (east, north): (f64, f64) = (1200.0 * 60.0 / 4200.0, 3000.0 * 40.0 / 4200.0);
        near(found[0], (east * east + north * north).sqrt(), 1e-4);
        near(found[1], fs_core::math::atan2(east, north) * 360.0 / TAU, 1e-3);
        printed(found[0], &lab, 0);
        // The book says 59° east of north. That is its angle from due east.
        printed(90.0 - found[1], &lab, 1);
        // The road stops the wreck, and both can still be seen in it.
        (0..1200).for_each(|_| lab.step());
        sound(&lab, "crash");
        assert!(lab.world.velocities()[1].length() < 1e-3 && lab.world.error() < 1.0);
        assert_eq!(lab.world.ids().count(), 2);
        let [truck, car] = &lab.things[1].wreck[..] else { panic!("two") };
        // The front of the car is at the left side of the truck.
        let apart = car.at - truck.at;
        assert!((apart.z + 2.2 + 1.2).abs() < 0.1 && apart.x.abs() < 3.3, "{apart}");
        // With air both come a little slower.
        lab.begin_again(true);
        assert!(lab.things[1].wreck.is_empty());
        let real = answered(&mut lab, 2);
        assert!(real[0] < found[0] && real[0] > 0.98 * found[0], "{real:?}");
    }

    #[test]
    fn the_lost_wheel_is_as_fast_as_in_the_book() {
        let mut lab = open(setups::wheel);
        near(lab.world.place(1).at.y, examples::BASIN + 0.25, 1e-9);
        let found = answered(&mut lab, 1);
        near(found[0], (3.71 * examples::BASIN).sqrt(), 5e-4);
        printed(found[0], &lab, 0);
        lab.begin_again(true);
        let real = answered(&mut lab, 1);
        assert!(real[0] < found[0] && real[0] > 0.9 * found[0], "{real:?}");
        // On ice it slides, and then all of the height goes into its speed.
        let mut ice = open(setups::wheel);
        ice.set_friction(1, 0.0);
        near(answered(&mut ice, 1)[0], (2.0 * 3.71 * examples::BASIN).sqrt(), 5e-4);
    }

    #[test]
    fn the_space_station_goes_round_as_in_the_book() {
        let mut lab = open(setups::station);
        let found = answered(&mut lab, 2);
        let (pull, r) = (fs_core::constants::NATURE.g * 5.96e24, 6.76e6);
        near(found[0] * 1000.0, (pull / r).sqrt(), 1e-5);
        near(found[1], TAU * (r * r * r / pull).sqrt(), 1e-5);
        printed(found[0], &lab, 0);
        // The book takes 10 km more for this one.
        let larger = found[1] * fs_core::math::pow(6.77 / 6.76, 1.5);
        assert!((larger - 5550.0).abs() < 2.0, "{larger}");
        lab.begin_again(true);
        let real = answered(&mut lab, 2);
        assert!((real[1] - found[1]).abs() > 1.0 && (real[1] - found[1]).abs() < 30.0, "{real:?}");
    }

    #[test]
    fn the_ball_counts_from_the_throw_whatever_else_changes() {
        let mut lab = open(setups::stands);
        let still = answered(&mut lab, 3)[0];
        let mut lab = open(setups::stands);
        (0..150).for_each(|_| lab.step());
        // A box far off changes nothing for the ball, and neither does a switch.
        put(&mut lab, slot("Box"), [60.0, 500.0]);
        (0..50).for_each(|_| lab.step());
        lab.world.set_switch(Effect::Loss, Switch::Off);
        near(answered(&mut lab, 3)[0], still, 1e-6);
        // Another throw starts another count.
        let mut lab = open(setups::stands);
        (0..150).for_each(|_| lab.step());
        lab.alter(|all| all[1].as_mut().unwrap().velocity = v3(5.0, 25.0, 0.0));
        let high = lab.world.place(1).at.y - examples::HAND;
        let time = (25.0 + (625.0 - 2.0 * setups::PULL * (10.0 - high)).sqrt()) / setups::PULL;
        near(answered(&mut lab, 3)[0], time, 1e-4);
    }

    // ---- what Einstein adds

    #[test]
    fn the_oval_of_mercury_turns_by_43_seconds_in_a_century() {
        let mut lab = open(setups::mercury);
        near(answered(&mut lab, 1)[0], 42.98, 0.02);
        // Twenty rounds.
        (0..20 * 190).for_each(|_| lab.step());
        near(lab.found.values[0], 42.98, 2e-3);
        printed(lab.found.values[0], &lab, 0);
        sound(&lab, "mercury");
        assert!(lab.world.error() < 1.0, "{}", lab.world.error());
        // By Newton alone it lies still.
        lab.begin_again(false);
        answered(&mut lab, 1);
        (0..5 * 190).for_each(|_| lab.step());
        assert!(lab.found.values[0].abs() < 0.05, "{:?}", lab.found.values);
        // Another planet turns it much more.
        lab.begin_again(true);
        put(&mut lab, slot("Giant planet"), [700.0, 280.0]);
        answered(&mut lab, 1);
        (0..5 * 190).for_each(|_| lab.step());
        assert!((lab.found.values[0] - 43.0).abs() > 5.0, "{:?}", lab.found.values);
    }

    #[test]
    fn the_clock_of_a_gps_satellite_gains_38_millionths_a_day() {
        let mut lab = open(setups::clocks);
        let found = answered(&mut lab, 1);
        // Three days.
        (0..3 * 1440).for_each(|_| lab.step());
        near(lab.found.values[0], found[0], 1e-3);
        assert_eq!(format!("{:.0}", found[0]), "38");
        assert!(lab.world.error() < 1.0, "{}", lab.world.error());
        let view = lab.view.borrow();
        assert!(lab.lead(&view, 1).unwrap() > 1.1e-4 && lab.lead(&view, 2).unwrap() < -7e-5);
        assert!(lab.lead(&view, 0).is_none());
        drop(view);
        // What a hand changes does not set the clocks back.
        let before = lab.world.clocks().to_vec();
        lab.alter(|all| all[2] = None);
        assert_eq!(lab.world.clocks(), &before[..2]);
        (0..100).for_each(|_| lab.step());
        near(lab.found.values[0], found[0], 1e-3);
        lab.begin_again(false);
        near(answered(&mut lab, 1)[0] + 1.0, 1.0, 1e-12);
    }

    #[test]
    fn starlight_bends_as_in_the_book() {
        let mut lab = open(setups::starlight);
        printed(lab.found.values[0], &lab, 0);
        near(lab.found.values[0], 1.75, 2e-3);
        // Twice as far from the middle it bends half as much.
        let at = lab.lights[0].at;
        lab.move_light(0, v3(at.x, 0.0, 2.0 * at.z), false);
        near(lab.found.values[0], 0.875, 2e-3);
        assert!(lab.found.changed);
        lab.begin_again(false);
        assert_eq!(lab.found.values, [0.0]);
        lab.begin_again(true);
        printed(lab.found.values[0], &lab, 0);
        // More light, and a black hole in it.
        put(&mut lab, slot("Starlight"), [200.0, 150.0]);
        assert_eq!(lab.lights.len(), 2);
        let view = lab.view.borrow();
        let p = view.camera.to_screen(lab.lights[1].at).unwrap().0;
        assert_eq!(lab.light_under(&view, Pos2::new(p[0] as f32, p[1] as f32)), Some((1, false)));
        drop(view);
        put(&mut lab, slot("Black hole"), [300.0, 420.0]);
        (0..50).for_each(|_| lab.step());
        sound(&lab, "starlight");
        // In place of the Sun, a hole bends it so much that nothing is drawn larger.
        lab.begin_again(true);
        lab.alter(|all| all[0] = None);
        put(&mut lab, slot("Black hole"), [400.0, 276.0]);
        (0..50).for_each(|_| lab.step());
        sound(&lab, "a hole for the Sun");
        assert!(lab.world.halt().is_none() && lab.found.values[0] > 10.0, "{:?}", lab.found.values);
    }

    // ---- springs, strings, and things of other sizes from the bar

    fn slot(name: &str) -> usize {
        setups::slots().position(|s| s.1 == name).unwrap()
    }

    #[test]
    fn a_spring_and_a_string_hold_what_is_nearest() {
        for (name, build) in [
            ("Spring", setups::swing as fn() -> Setup),
            ("String", setups::swing),
            ("Spring", setups::floating),
            ("String", setups::pool),
            ("Spring", setups::small_world),
        ] {
            let mut lab = open(build);
            let had = lab.world.joints().len();
            put(&mut lab, slot(name), [420.0, 60.0]);
            assert_eq!(lab.world.joints().len(), had + 1, "{name}");
            assert_eq!(lab.view.borrow().joint, Some(had));
            (0..300).for_each(|_| lab.step());
            sound(&lab, name);
            assert!(lab.world.halt().is_none());
            // It can be tapped in the middle.
            let j = lab.world.joints()[had];
            let view = lab.view.borrow();
            let from = lab.origin(view.by);
            let middle = 0.5 * (lab.seen(j.a).unwrap().1 + lab.seen(j.b).unwrap().1 + j.hook) - from;
            let at = view.camera.to_screen(middle).unwrap().0;
            assert!(lab.joint_under(&view, Pos2::new(at[0] as f32, at[1] as f32)).is_some());
        }
    }

    #[test]
    fn time_and_view_follow_what_is_added() {
        // A tennis ball beside planets, and a planet beside a tennis ball.
        for (name, build, smaller) in
            [("Tennis ball", setups::planets as fn() -> Setup, true), ("Planet", setups::stands, false)]
        {
            let mut lab = open(build);
            let first = lab.pace().clone();
            (0..50).for_each(|_| lab.step());
            let before = lab.world.age();
            put(&mut lab, slot(name), [500.0, 200.0]);
            let new = lab.pace().clone();
            assert_eq!(new.reach < 1e-3 * first.reach, smaller, "{new:?}");
            assert_eq!(new.speed < 1e-2 * first.speed, smaller, "{new:?}");
            assert_eq!(lab.time_of(50.0), before);
            (0..50).for_each(|_| lab.step());
            let age = lab.world.age();
            // A planet that lifts the ball off its ground takes shorter steps.
            assert!(age > 2.0 * new.step && (!smaller || (age - 50.0 * new.step).abs() < 1e-9 * new.step));
            assert!((lab.time_of(100.0) - before - age).abs() < 1e-9 * new.step + 1e-9);
            assert!((lab.step_at(lab.time_of(77.0)) - 77.0).abs() < 1e-6);
            sound(&lab, name);
            assert!(!smaller || lab.world.error() < 0.1, "{}", lab.world.error());
            // It is in the middle and large enough to see.
            let i = lab.things.len() - 1;
            let (at, size) = lab.on_screen(&lab.view.borrow(), i).unwrap();
            assert!(size > 8.0 && at.x > 0.0 && at.x < 800.0 && at.y > 0.0 && at.y < 600.0, "{at:?} {size}");
            lab.go_home();
            assert_eq!((lab.pace().reach, lab.pace().speed), (first.reach, first.speed));
            // Without the thing nobody needs its pace.
            lab.go_to(i);
            lab.alter(|all| all[i] = None);
            assert!(lab.pace().by.is_none());
        }
        // Something of a usual size changes nothing.
        let mut lab = open(setups::stands);
        for name in ["Box", "Car", "Stone"] {
            put(&mut lab, slot(name), [500.0, 400.0]);
        }
        assert_eq!(lab.paces.len(), 1);
    }

    #[test]
    fn a_box_and_a_car_stand_where_they_are_put() {
        for name in ["Box", "Car", "Truck", "Wheel"] {
            let mut lab = open(setups::crash);
            lab.alter(|all| (all[1], all[2]) = (None, None));
            put(&mut lab, slot(name), [500.0, 420.0]);
            let i = lab.things.len() - 1;
            let at = lab.world.place(i).at;
            (0..600).for_each(|_| lab.step());
            sound(&lab, name);
            let now = lab.world.place(i).at;
            assert!((now - at).length() < 0.08, "{name} {at} {now}");
            assert!((lab.world.lies()[i][1] - V3::Y).length() < 1e-3, "{name}");
        }
    }

    #[test]
    fn a_pendulum_measures_gravity_as_in_the_book() {
        let mut lab = open(setups::measure);
        (0..400).for_each(|_| lab.step());
        let [time, g] = lab.found.values[..] else { panic!("{:?}", lab.found) };
        // At 2.5° a swing takes 1 + θ²/16 times as long as the formula for small ones.
        assert!((time - 1.7357).abs() < 3e-4, "{time}");
        assert!((g - 9.8281).abs() < 4e-3, "{g}");
        sound(&lab, "pendulum");
        // The bar swings along, and after four seconds it is still beside the ball.
        let tilt = |i: usize| {
            let j = lab.world.joints()[i - 1];
            let r = lab.world.place(i).at - lab.world.place(0).at - j.hook;
            r.x / -r.y
        };
        assert!((tilt(1) - tilt(2)).abs() < 4e-4, "{} {}", tilt(1), tilt(2));
        // A heavier ball takes as long, and a shorter rod does not.
        lab.alter(|all| all[1].as_mut().unwrap().body.mass = 5.0);
        (0..400).for_each(|_| lab.step());
        assert!((lab.found.values[0] - time).abs() < 2e-4, "{:?}", lab.found.values);
    }

    #[test]
    fn what_is_on_a_rod_or_a_hinge_swings_round_when_it_is_dragged() {
        let mut lab = open(setups::measure);
        let hang = |lab: &SpaceLab, i: usize| {
            lab.world.place(0).at + lab.world.joints()[i - 1].hook - lab.world.place(i).at
        };
        for i in [1, 2] {
            let long = hang(&lab, i).length();
            let to = lab.world.place(i).at + v3(-0.4, 0.3, 0.0);
            assert!(lab.drag_held(i, to));
            let after = hang(&lab, i);
            assert!((after.length() - long).abs() < 1e-3, "{after}");
            assert!(after.x > 0.3, "{after}");
        }
        let arm = lab.world.joints()[1].arm;
        assert!((arm - hang(&lab, 2)).length() < 1e-9, "{arm}");
        (0..200).for_each(|_| lab.step());
        assert!(lab.world.joints().iter().all(|j| !j.broken));
        sound(&lab, "dragged");
    }

    #[test]
    fn a_rod_bursts_under_something_too_heavy() {
        let mut lab = open(setups::measure);
        lab.alter(|all| all[1].as_mut().unwrap().body.mass = 60.0);
        (0..30).for_each(|_| lab.step());
        assert!(lab.world.joints()[0].broken && !lab.world.joints()[1].broken);
        sound(&lab, "burst");
    }

    #[test]
    fn time_runs_fast_with_a_ball_on_the_ground() {
        for (name, build) in [
            ("planets", setups::planets as fn() -> Setup),
            ("station", setups::station),
            ("clocks", setups::clocks),
        ] {
            let mut lab = open(build);
            let fast = lab.pace().step;
            let earth = lab.things.iter().position(|t| t.name == "Earth").unwrap();
            let p = lab.on_screen(&lab.view.borrow(), earth).unwrap().0;
            put(&mut lab, slot("Ball"), [f64::from(p.x), f64::from(p.y)]);
            let new = lab.things.len() - 1;
            lab.go_home();
            let began = lab.time_of(lab.step_number() as f64);
            let mut before = began;
            while lab.world.rests_on(new) != Some(earth) || lab.world.slowed().is_some() {
                lab.step();
                let now = lab.time_of(lab.step_number() as f64);
                assert!(now > before && !lab.stopped() && lab.step_number() < 1000, "{name}");
                before = now;
            }
            // The clock of the app and the world agree, whatever steps it took.
            assert!((before - began - lab.world.age()).abs() < 1e-9 * lab.world.age(), "{name}");
            assert_eq!((lab.pace().step, lab.world.step_size()), (fast, fast), "{name}");
            (0..50).for_each(|_| lab.step());
            assert!(lab.world.error() < 1.0, "{name}: {}", lab.world.error());
            assert_eq!(lab.world.rests_on(new), Some(earth), "{name}");
            sound(&lab, name);
        }
    }
}
