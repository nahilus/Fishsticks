//! Charges, currents and their fields in three dimensions: what is drawn, and
//! what a hand can do. The physics is in `crates/sims/fields`.

mod light;
pub mod picture;

pub use light::LightLab;

use crate::camera::Camera;
use crate::camera3::Camera3;
use crate::format;
use crate::icons::{self, Icon};
use crate::lab::{Edit, Lab};
use crate::theme;
use eframe::egui::{self, Color32, Painter, PointerButton, Pos2, Rect, Response, Ui};
use fs_core::math::{TAU, cos, sin};
use fs_core::{Id, Observer, V3, v3};
use fs_fields::presets::{self, Setting};
use fs_fields::{Kind, Line, Loop, NewThing, Rule, Shape};
use fs_laws::{Verdict, check_fields};
use fs_session::Step;
use picture::{BLUE, Picture, RED, warmth};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use web_time::{Duration, Instant};

const ELECTRIC: Color32 = Color32::from_rgb(0xE0, 0x8A, 0x1E);
const MAGNETIC: Color32 = Color32::from_rgb(0x2B, 0x7B, 0xB9);
const COPPER: Color32 = Color32::from_rgb(0xC0, 0x74, 0x3C);
const STEEL: Color32 = Color32::from_rgb(0x9A, 0xA5, 0xA2);

/// What is shown of the fields.
#[derive(Clone, Copy, PartialEq)]
struct Shown {
    electric: bool,
    magnetic: bool,
    arrows: bool,
    map: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Pick {
    Thing(Id),
    Bubble,
}

/// What the pointer holds.
#[derive(Clone, Copy, PartialEq)]
enum Hold {
    Nothing,
    View,
    Slide,
    /// Something, how far its middle is from the pointer, and whether it has
    /// moved yet.
    Move(Pick, V3, bool),
}

/// Field lines and maps take a while, so they are kept until something changes.
struct Drawn {
    state: u64,
    shown: Shown,
    centre: V3,
    reach: f64,
    lines: Vec<(Line, Vec<V3>)>,
    /// Potential, or arrows, over a sheet through the middle.
    sheet: Option<Sheet>,
    at: Instant,
    took: Duration,
}

struct Sheet {
    corner: V3,
    a: V3,
    b: V3,
    volts: Vec<f64>,
    arrows: Vec<(V3, V3, Color32)>,
}

/// How it is looked at. This is shared between copies, so that rewinding does not
/// move the camera.
struct View {
    camera: Camera3,
    by: Id,
    shown: Shown,
    picked: Option<Pick>,
    hold: Hold,
    reach: f64,
    drawn: Option<Drawn>,
    laws: Option<(u64, Vec<Verdict>)>,
    /// A value is being changed, and undo should take it back as one.
    changing: bool,
    /// Whether time runs.
    running: bool,
}

/// Something that a hand leads through the scene, so that whatever answers to
/// motion does.
#[derive(Clone, Copy)]
struct Lead {
    id: Id,
    to: V3,
    /// Its mass, if it is loose again once it is let go.
    free: Option<f64>,
    /// It has been let go, and stops where it was wanted.
    done: bool,
}

/// How something was when the scene opened: place, velocity, and mass if free.
type Home = (Id, V3, V3, Option<f64>);

#[derive(Clone)]
pub struct FieldLab {
    lab: fs_fields::Lab,
    about: &'static str,
    probe: Option<Loop>,
    speed: f64,
    centre: V3,
    reach: f64,
    /// The scene starts with a closed coil, so its current is plotted. The list
    /// of plots has to stay the same from then on.
    coils: bool,
    hint: Option<(&'static str, &'static str)>,
    lead: Option<Lead>,
    /// A coil that is turned by hand, how fast, in radians per second, and how
    /// far a hand has pushed it on, in radians.
    crank: Option<(Id, V3)>,
    turning: f64,
    push: Option<f64>,
    /// What moves by itself. Once all of it has left, it comes back.
    homes: Vec<Home>,
    /// Where everything was, at every few steps, for the trails of loose things.
    past: VecDeque<Vec<V3>>,
    view: Rc<RefCell<View>>,
}

const TILES: usize = 28;
/// Steps between points of a trail, and the most points kept.
const TRAIL: (u64, usize) = (4, 500);

impl FieldLab {
    pub fn boxed(build: fn() -> Setting) -> Box<dyn Lab> {
        Box::new(Self::open(build))
    }

    fn open(build: fn() -> Setting) -> Self {
        let s = build();
        let (mut electric, mut magnetic) = (false, s.lab.far_away().b != V3::ZERO);
        for id in s.lab.ids() {
            match s.lab.kind(id) {
                // A test charge in a magnetic field is not there for its own.
                Kind::Charged { .. } => electric |= s.lab.charge(id).abs() > 1e-12,
                Kind::Metal { .. } => electric = true,
                Kind::Mark | Kind::Gone => {}
                _ => magnetic = true,
            }
        }
        let view = View {
            camera: Camera3::over(fs_fields::Lab::START.into(), s.centre, s.reach),
            by: fs_fields::Lab::START,
            shown: Shown { electric, magnetic, arrows: false, map: false },
            picked: None,
            hold: Hold::Nothing,
            reach: s.reach,
            drawn: None,
            laws: None,
            changing: false,
            running: true,
        };
        let coils = s.lab.ids().any(|i| matches!(s.lab.kind(i), Kind::Circuit { .. }));
        let eye = s.lab.eye(fs_fields::Lab::START);
        let moves = |i: &Id| {
            !matches!(s.lab.kind(*i), Kind::Mark | Kind::Gone)
                && (s.lab.mass(*i).is_some() || eye.velocity(*i) != V3::ZERO)
        };
        let home = |i: Id| (i, eye.position(i), eye.velocity(i), s.lab.mass(i));
        let homes = s.lab.ids().filter(moves).map(home).collect();
        let spins = |i: &Id| s.lab.spin(*i) != V3::ZERO;
        let crank = s.lab.ids().find(spins).map(|i| (i, s.lab.spin(i).normalize()));
        Self {
            turning: crank.map_or(0.0, |(i, _)| s.lab.spin(i).length()),
            crank,
            push: None,
            homes,
            hint: s.hint,
            lead: None,
            coils,
            lab: s.lab,
            about: s.about,
            probe: s.probe,
            speed: s.speed,
            centre: s.centre,
            reach: s.reach,
            past: VecDeque::new(),
            view: Rc::new(RefCell::new(view)),
        }
    }

    /// Changes with anything that can change what is seen or checked.
    fn state(&self, by: Id) -> u64 {
        let mut h = self.lab.digest() ^ u64::from(by.0).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        if let Some(p) = &self.probe {
            for x in p.centre.to_array().into_iter().chain([p.radius]) {
                h = (h ^ x.to_bits()).wrapping_mul(0x0100_0000_01b3);
            }
        }
        h
    }

    fn place_of(&self, by: Id, pick: Pick) -> Option<V3> {
        match pick {
            Pick::Thing(id) => self.exists(id).then(|| self.lab.eye(by).position(id)),
            Pick::Bubble => self.probe.map(|p| p.centre),
        }
    }

    fn exists(&self, id: Id) -> bool {
        self.lab.ids().any(|i| i == id)
    }

    /// Move the middle of something to `to`, as the observer sees it.
    fn move_to(&mut self, by: Id, pick: Pick, to: V3) {
        self.past.clear();
        match pick {
            Pick::Bubble => self.probe.iter_mut().for_each(|p| p.centre = to),
            Pick::Thing(id) => {
                let eye = self.lab.eye(by);
                let shift = to - eye.position(id);
                let at = self.lab.eye(fs_fields::Lab::START).position(id);
                self.lab.set_place(id, at + shift);
            }
        }
    }

    /// Only what is in someone's hand moves through time: loose things, so that they
    /// can be thrown, and everything near a circuit, which answers to motion.
    fn led(&self, id: Id) -> bool {
        let circuit = |i| matches!(self.lab.kind(i), Kind::Circuit { .. });
        self.lab.mass(id).is_some() || (!self.lab.is_fast() && self.lab.ids().any(circuit))
    }

    /// Take hold of something, or lead it on.
    fn lead_to(&mut self, by: Id, id: Id, to: V3) {
        let start = self.lab.eye(fs_fields::Lab::START);
        let to = start.position(id) + to - self.lab.eye(by).position(id);
        match &mut self.lead {
            Some(l) if l.id == id && !l.done => l.to = to,
            _ => {
                self.drop_lead();
                let free = self.lab.mass(id);
                if free.is_some() {
                    self.lab.set_free(id, None);
                }
                self.lead = Some(Lead { id, to, free, done: false });
            }
        }
    }

    /// Let go. Something loose flies on as it was thrown.
    fn let_go(&mut self) {
        if let Some(l) = &mut self.lead {
            l.done = true;
            if l.free.is_some() {
                self.drop_lead();
            }
        }
    }

    fn drop_lead(&mut self) {
        let Some(l) = self.lead.take() else { return };
        if !self.exists(l.id) {
            return;
        }
        match l.free {
            Some(m) => self.lab.set_free(l.id, Some(m)),
            None => self.lab.lead(l.id, V3::ZERO),
        }
    }

    /// Hands move things for the next step.
    fn hands(&mut self) {
        let h = self.lab.step_size();
        // A hand catches up in about a tenth of a second of watching.
        let lag = (0.07 * self.speed).max(2.0 * h);
        if let Some(l) = self.lead {
            if !self.exists(l.id) {
                self.lead = None;
            } else {
                let gap = l.to - self.lab.eye(fs_fields::Lab::START).position(l.id);
                if l.done && gap.length() < 1e-4 * self.reach {
                    self.drop_lead();
                } else {
                    // Nothing is thrown as fast as light.
                    let most = (12.0 * self.reach / self.speed).min(0.5 * self.lab.nature().c);
                    self.lab.lead(l.id, (gap / lag).clamp_length_max(most));
                }
            }
        }
        if let Some((id, axis)) = self.crank.filter(|c| self.exists(c.0)) {
            if let Some(left) = &mut self.push {
                self.turning = (*left / lag).clamp(-25.0, 25.0);
                *left -= self.turning * h;
            }
            self.lab.crank(id, axis * self.turning);
        }
    }

    /// Bring back what has flown away.
    fn bring_back(&mut self) {
        if self.homes.is_empty() || self.lead.is_some() {
            return;
        }
        let eye = self.lab.eye(fs_fields::Lab::START);
        let away =
            |h: &Home| !self.exists(h.0) || (eye.position(h.0) - self.centre).length() > 1.5 * self.reach;
        if !self.homes.iter().all(away) {
            return;
        }
        for &(id, at, u, mass) in &self.homes.clone() {
            if self.exists(id) {
                self.lab.set_free(id, mass);
                self.lab.set_place(id, at);
                self.lab.set_velocity(id, u);
            }
        }
        self.past.clear();
    }

    /// Everyone to look from. Compasses only point.
    fn seers(&self) -> impl Iterator<Item = Id> + '_ {
        self.lab.ids().filter(|&i| !self.is_compass(i))
    }

    fn is_compass(&self, id: Id) -> bool {
        let name = self.lab.name(id);
        matches!(self.lab.kind(id), Kind::Mark) && (name.starts_with("Compass") || name.starts_with("Needle"))
    }

    /// The nearest thing under a point of the screen.
    fn under(&self, view: &View, p: [f64; 2]) -> Option<Pick> {
        let eye = self.lab.eye(view.by);
        let (from, way) = view.camera.ray(p);
        let mut best: Option<(f64, Pick)> = None;
        let mut offer = |at: V3, reach: f64, pick: Pick| {
            let Some((_, depth)) = view.camera.to_screen(at) else { return };
            // Small things are hard to hit, so a near miss counts for them.
            let reach = reach.max(12.0 / view.camera.points(depth));
            let off = (at - from).cross(way).length();
            // What is inside a coil comes before the coil.
            let hollow = |id| matches!(self.lab.kind(id), Kind::Coil { .. } | Kind::Circuit { .. });
            let depth = if matches!(pick, Pick::Thing(id) if hollow(id)) {
                depth + view.camera.distance
            } else {
                depth
            };
            if off <= reach && best.is_none_or(|b| depth < b.0) {
                best = Some((depth, pick));
            }
        };
        for id in self.lab.ids() {
            let (at, axis) = (eye.position(id), eye.axis(id));
            let pick = Pick::Thing(id);
            match self.lab.kind(id) {
                Kind::Mark if self.is_compass(id) => offer(at, 0.09 * self.reach, pick),
                Kind::Mark | Kind::Gone => {}
                Kind::Metal { mesh, .. } if !mesh.closed => {
                    // A plate is caught where the ray meets it.
                    let on = view.camera.on_plane(p, at, axis);
                    if let Some(on) = on.filter(|on| (on - at).length() < mesh.reach()) {
                        offer(on, 0.0, pick);
                    }
                }
                Kind::Metal { mesh, .. } => offer(at, mesh.reach() * 0.8, pick),
                Kind::Wire { .. } | Kind::Charged { shape: Shape::Line, .. } => {
                    // The place on the wire nearest to the ray.
                    let across = axis.cross(way);
                    let along = (from - at).cross(way).dot(across) / across.length_squared().max(1e-12);
                    offer(at + axis * along, 0.0, pick);
                }
                Kind::Charged { shape, .. } => offer(at, shape.reach(), pick),
                Kind::Magnet { radius, half, .. } => offer(at, radius.max(half * 0.8), pick),
                Kind::Gap { half, .. } => offer(at, *half, pick),
                Kind::Coil { radius, .. } | Kind::Circuit { radius, .. } => offer(at, *radius, pick),
            }
        }
        best.map(|b| b.1).or_else(|| {
            // Behind everything else, so that what is inside can be reached.
            let b = self.probe?;
            ((b.centre - from).cross(way).length() < b.radius).then_some(Pick::Bubble)
        })
    }

    /// Work out lines and sheets again if something changed, but not so often
    /// that nothing else gets done.
    fn refresh(&self, view: &mut View) {
        let state = self.state(view.by);
        let (centre, reach) =
            (view.camera.centre, view.reach.max(view.camera.distance * view.camera.lens * 0.7));
        if let Some(d) = &view.drawn {
            let near = (d.centre - centre).length() < 0.4 * reach && (d.reach / reach - 1.0).abs() < 0.3;
            let same = d.state == state && d.shown == view.shown && near;
            let busy = d.at.elapsed() < d.took * 3 && d.shown == view.shown;
            if same || busy {
                return;
            }
        }
        let start = Instant::now();
        let eye = self.lab.eye(view.by).quick();
        let limit = reach * 1.7;
        let mut lines = vec![];
        for (on, line) in [(view.shown.electric, Line::Electric), (view.shown.magnetic, Line::Magnetic)] {
            if on {
                lines.extend(eye.lines(line, 26, centre, limit).into_iter().map(|l| (line, l)));
            }
        }
        let sheet = (view.shown.map || view.shown.arrows).then(|| self.sheet(view, centre, reach));
        let took = start.elapsed();
        view.drawn =
            Some(Drawn { state, shown: view.shown, centre, reach, lines, sheet, at: Instant::now(), took });
    }

    /// Potential and arrows on the level or upright sheet that faces the camera.
    fn sheet(&self, view: &View, centre: V3, reach: f64) -> Sheet {
        let back = view.camera.back().abs();
        let (a, b) = if back.y > back.x.max(back.z) {
            (V3::X, V3::Z)
        } else if back.x > back.z {
            (V3::Z, V3::Y)
        } else {
            (V3::X, V3::Y)
        };
        let (a, b) = (a * (2.4 * reach), b * (2.0 * reach));
        let corner = centre - (a + b) / 2.0;
        let eye = self.lab.eye(view.by).quick();
        let mut volts = vec![];
        if view.shown.map {
            for j in 0..=TILES {
                for i in 0..=TILES {
                    let r = corner + a * (i as f64 / TILES as f64) + b * (j as f64 / TILES as f64);
                    volts.push(eye.potential(r));
                }
            }
        }
        let mut arrows = vec![];
        if view.shown.arrows {
            let n = [12, 10];
            let mut found = vec![];
            for j in 0..n[1] {
                for i in 0..n[0] {
                    let part = |i: usize, n: usize| (i as f64 + 0.5) / n as f64;
                    let r = corner + a * part(i, n[0]) + b * part(j, n[1]);
                    found.push((r, eye.field(r)));
                }
            }
            for (on, colour, magnetic) in
                [(view.shown.electric, ELECTRIC, false), (view.shown.magnetic, MAGNETIC, true)]
            {
                if !on {
                    continue;
                }
                let of = |f: &fs_fields::Field| if magnetic { f.b } else { f.e };
                let mut sizes: Vec<f64> = found.iter().map(|(_, f)| of(f).length()).collect();
                sizes.sort_by(f64::total_cmp);
                let usual = sizes[sizes.len() * 3 / 4];
                for (r, f) in &found {
                    let v = of(f);
                    // Strong fields would cover everything, so length levels off.
                    let long = v.length() / (v.length() + 0.5 * usual) * reach * 0.19;
                    if usual > 0.0 && long > 0.0 {
                        arrows.push((*r, v.normalize() * long, colour));
                    }
                }
            }
        }
        Sheet { corner, a, b, volts, arrows }
    }

    /// Where a loose thing has been, as the observer saw it.
    fn draw_trail(&self, p: &mut Picture, view: &View, id: Id) {
        let (of, by) = (id.0 as usize, view.by.0 as usize);
        let seen = |all: &Vec<V3>| Some(*all.get(of)? - *all.get(by)?);
        let mut points: Vec<V3> = self.past.iter().filter_map(seen).collect();
        points.push(self.lab.eye(view.by).position(id));
        p.path(&points, 2.4, theme::INK.gamma_multiply(0.75));
    }

    fn draw_thing(&self, p: &mut Picture, view: &View, id: Id) {
        let eye = self.lab.eye(view.by);
        let at = eye.position(id);
        let turn = eye.attitude(id);
        let (x, y, z) = (turn * V3::X, turn * V3::Y, turn * V3::Z);
        let current = self.lab.current(id);
        let ring = |p: &mut Picture, r: f64, up: f64, width: f32, colour| {
            p.circle(at + z * up, x * r, y * r, width, colour);
        };
        match self.lab.kind(id) {
            Kind::Mark if self.is_compass(id) => {
                let size = 0.095 * self.reach;
                p.circle(at, V3::X * size, V3::Z * size, 2.0, theme::INK);
                let way = eye.field(at).b.normalize_or_zero() * (size * 0.85);
                p.path(&[at - way, at], 5.0, BLUE);
                p.path(&[at, at + way], 5.0, RED);
                p.head(at + way, way, 13.0, RED);
            }
            Kind::Mark | Kind::Gone => {}
            Kind::Charged { shape: Shape::Ball { radius }, charge } if self.lab.name(id) == "Storm cloud" => {
                let grey = Color32::from_rgb(0x7C, 0x88, 0x92);
                for (x, y, size) in [(-1.3, -0.1, 0.9), (1.3, -0.1, 0.9), (-0.5, 0.5, 1.0), (0.6, 0.45, 0.95)]
                {
                    p.ball(at + v3(x, y, -0.3) * *radius, radius * size, grey, 0.0);
                }
                p.ball(at, *radius, grey, *charge);
            }
            Kind::Charged { shape, charge } => {
                let colour = if *charge > 0.0 {
                    RED
                } else if *charge < 0.0 {
                    BLUE
                } else {
                    STEEL
                };
                match *shape {
                    Shape::Ball { radius } | Shape::Shell { radius } => p.ball(at, radius, colour, *charge),
                    Shape::Ring { radius } => ring(p, radius, 0.0, 5.0, colour),
                    Shape::Rod { half } => p.path(&[at - z * half, at, at + z * half], 6.0, colour),
                    _ => self.draw_long(p, view, at, z, 5.0, colour),
                }
            }
            Kind::Wire { .. } => {
                self.draw_long(p, view, at, z, 5.0, COPPER);
                let way = z * current.signum();
                for i in -3..=3 {
                    if current != 0.0 {
                        p.head(at + z * (f64::from(i) * 0.3 * view.reach), way, 15.0, theme::INK);
                    }
                }
                if view.picked != Some(Pick::Thing(id)) {
                    p.words(at + z * (0.55 * view.reach), 0.0, with_prefix(current, "A"), theme::INK);
                }
            }
            Kind::Gap { half, charge, .. } => {
                p.path(&[at - z * *half, at, at + z * *half], 4.0, COPPER);
                p.ball(at + z * *half, 0.05 * half, RED, *charge);
                p.ball(at - z * *half, 0.05 * half, BLUE, -*charge);
            }
            Kind::Magnet { radius, half, .. } => {
                let n = 20;
                let north = current >= 0.0;
                let side = |i: usize| {
                    let t = TAU * i as f64 / f64::from(n);
                    (x * cos(t) + y * sin(t)) * *radius
                };
                for (low, high, colour) in [(-*half, 0.0, !north), (0.0, *half, north)] {
                    let colour = if colour { RED } else { BLUE };
                    for i in 0..n as usize {
                        let (a, b) = (at + side(i), at + side(i + 1));
                        p.face(&[a + z * low, b + z * low, b + z * high, a + z * high], colour);
                    }
                    let end = if low == 0.0 { high } else { low };
                    let cap: Vec<V3> = (0..n as usize).map(|i| at + side(i) + z * end).collect();
                    p.face(&cap, colour);
                }
            }
            Kind::Coil { radius, half, .. } | Kind::Circuit { radius, half, .. } => {
                let rings = ((half / radius * 12.0) as i32).clamp(1, 6);
                for i in -rings..=rings {
                    ring(p, *radius, half * f64::from(i) / f64::from(rings), 2.6, COPPER);
                }
                let strong = current.abs() > 1e-6;
                if strong {
                    // Which way the current runs, as the right hand curls.
                    for i in 0..3 {
                        let t = TAU * f64::from(i) / 3.0 + 0.4;
                        let r = (x * cos(t) + y * sin(t)) * *radius;
                        p.head(at + r + z * *half, z.cross(r) * current.signum(), 14.0, theme::INK);
                    }
                }
                if matches!(self.lab.kind(id), Kind::Circuit { .. }) {
                    // A bulb above a coil that stands, where nothing passes, and beside one
                    // that lies, wherever it is seen from.
                    let right = V3::Y.cross(view.camera.back()).normalize_or_zero();
                    let right = if z.y.abs() < 0.7 { V3::Y } else { right };
                    let bulb = at + right * (radius + 0.16 * self.reach);
                    p.path(&[at + right * *radius, bulb], 2.0, COPPER);
                    let Kind::Circuit { ohms, .. } = self.lab.kind(id) else { unreachable!() };
                    p.icon(bulb, 0.17 * self.reach, Icon::Bulb, glow(ohms * current * current));
                    if self.homes.iter().all(|h| h.3.is_none()) {
                        let text = with_prefix(if strong { current } else { 0.0 }, "A");
                        p.words(bulb - V3::Y * (0.15 * self.reach), 0.0, text, theme::INK);
                    }
                }
            }
            Kind::Metal { .. } => {
                let panels = eye.panels(id);
                let mut sizes: Vec<f64> = panels.iter().map(|p| p.1.abs()).collect();
                sizes.sort_by(f64::total_cmp);
                let most = sizes[sizes.len() * 9 / 10].max(1e-15);
                // One can look into a car.
                let car = self.lab.name(id) == "Car";
                for (corners, charge) in &panels {
                    let colour = warmth(charge / most * 0.9);
                    p.face(corners, if car { colour.gamma_multiply(0.5) } else { colour });
                }
                if car {
                    self.draw_car(p, &eye, at, (x, y, z));
                } else if let Kind::Metal { rule: Rule::Volts(_), .. } = self.lab.kind(id) {
                    let text = format!("holds {}", with_prefix(self.lab.charge(id), "C"));
                    let up = if at.y >= self.centre.y { 1.0 } else { -1.0 };
                    p.words(at + V3::Y * (up * 0.16 * self.reach), 0.0, text, theme::INK);
                }
            }
        }
    }

    /// Wheels, someone inside, and the field in there and just outside.
    fn draw_car(&self, p: &mut Picture, eye: &fs_fields::Eye, at: V3, (x, y, z): (V3, V3, V3)) {
        for (a, b) in [(-0.28, 0.24), (0.28, 0.24), (-0.28, -0.24), (0.28, -0.24)] {
            let hub = at + x * a - y * 0.2 + z * b;
            for r in [0.03, 0.06, 0.085] {
                p.circle(hub, x * r, y * r, 5.0, theme::INK);
            }
        }
        p.icon(at, 0.3, Icon::Person, 0.0);
        let strength = |r: V3| eye.field(r).e.length();
        // A sum over flat pieces never comes to exactly nothing.
        let (inside, outside) = (strength(at), strength(at + y * 0.24));
        let shown = if inside < 0.02 * outside { 0.0 } else { inside };
        p.words(at + x * 0.72 + y * 0.12, 0.0, format!("roof {}", with_prefix(outside, "V/m")), theme::INK);
        p.words(at + x * 0.72 - y * 0.02, 0.0, format!("inside {}", with_prefix(shown, "V/m")), theme::INK);
    }

    /// The two magnets that a coil turns between.
    fn draw_poles(&self, p: &mut Picture) {
        let (r, size) = (0.55 * self.reach, 0.3 * self.reach);
        for (side, colour) in [(-1.0, RED), (1.0, BLUE)] {
            let (near, far) = (side * 1.05 * r, side * 1.35 * r);
            let at = |x: f64, y: f64, z: f64| v3(x, y * size, z * size);
            let ring = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
            for x in [near, far] {
                p.face(&ring.map(|(y, z)| at(x, y, z)), colour);
            }
            for i in 0..4 {
                let (a, b) = (ring[i], ring[(i + 1) % 4]);
                p.face(
                    &[at(near, a.0, a.1), at(near, b.0, b.1), at(far, b.0, b.1), at(far, a.0, a.1)],
                    colour,
                );
            }
        }
    }

    fn draw_long(&self, p: &mut Picture, view: &View, at: V3, z: V3, width: f32, colour: Color32) {
        // From the place nearest to what the camera looks at, far both ways.
        let near = at + z * (view.camera.centre - at).dot(z);
        let far = view.reach * 1.5;
        let points: Vec<V3> = (-16..=16).map(|i| near + z * (far * f64::from(i) / 16.0)).collect();
        p.path(&points, width, colour);
    }

    /// The closed surface, its equator, and what goes through and around them.
    fn draw_probe(&self, p: &mut Picture, view: &View, probe: &Loop) {
        let eye = self.lab.eye(view.by).quick();
        let picked = view.picked == Some(Pick::Bubble);
        let ink = if picked { theme::GREEN } else { theme::SOFT_INK };
        let (a, b) = fs_fields::quadrature::across(probe.normal.normalize());
        p.circle(probe.centre, a * probe.radius, b * probe.radius, 2.6, ink);
        p.head(probe.centre + a * probe.radius, b, 12.0, ink);
        let mut lines = vec![];
        if view.shown.electric {
            p.bubble(probe.centre, probe.radius, ink);
            let flux = eye.electric_flux(probe.centre, probe.radius, 16);
            // Next to a charge the sum over the surface is too coarse to show.
            if flux.doubt < 0.03 * flux.size {
                let inside = if flux.value.abs() < 0.003 * flux.size { 0.0 } else { flux.value };
                lines.push(format!("ε₀ × flux = {}", with_prefix(inside * self.lab.nature().epsilon, "C")));
            }
        }
        if view.shown.magnetic && !view.shown.electric {
            let round = eye.magnetic_round(probe, 64);
            if round.doubt < 0.03 * round.size {
                let whole = if round.value.abs() < 1e-3 * round.size { 0.0 } else { round.value };
                lines.push(format!(
                    "Around the loop: μ₀ × {}",
                    with_prefix(whole / self.lab.nature().mu(), "A")
                ));
            }
        }
        for (i, l) in lines.into_iter().enumerate() {
            p.words(probe.centre + V3::Y * probe.radius, 16.0 + 20.0 * i as f32, l, theme::INK);
        }
    }

    /// A faint floor that belongs to the observer: others slide over it.
    fn draw_floor(&self, p: &mut Picture, view: &View) {
        let y = self.centre.y - self.reach * 0.95;
        let size = view.reach * 1.5;
        let ten = fs_core::math::pow(10.0, f64::from(fs_core::math::log10_floor(size)));
        let gap = if size / ten > 4.0 { ten } else { ten / 5.0 };
        let round = |x: f64| (x / gap).round() * gap;
        let middle = v3(round(view.camera.centre.x), y, round(view.camera.centre.z));
        let n = (size / gap) as i32;
        let far = f64::from(n) * gap;
        let ink = theme::ink(theme::GRID).gamma_multiply(0.7);
        for i in -n..=n {
            let off = f64::from(i) * gap;
            for (along, across) in [(V3::X, V3::Z), (V3::Z, V3::X)] {
                let line: Vec<V3> =
                    (-4..=4).map(|k| middle + across * off + along * (far * f64::from(k) / 4.0)).collect();
                p.path(&line, 1.0, ink);
            }
        }
        let corner = middle + v3(far, 0.0, far);
        p.words(corner - V3::X * (gap / 2.0), -12.0, with_prefix(gap, "m"), theme::SOFT_INK);
    }

    fn fresh_name(&self, base: &str) -> String {
        let taken = |n: &str| self.lab.find(n).is_some();
        (1..)
            .map(|i| if i == 1 { base.to_owned() } else { format!("{base} {i}") })
            .find(|n| !taken(n))
            .unwrap()
    }

    fn slot_list(&self) -> Vec<(Icon, &'static str)> {
        let mut all = vec![
            (Icon::Positive, "Positive charge"),
            (Icon::Negative, "Negative charge"),
            (Icon::Wire, "Long wire"),
            (Icon::Bubble, "Bubble that measures flux"),
            (Icon::Compass, "Compass"),
        ];
        // Metal and circuits settle at once, which nothing can near light speed.
        if !self.lab.is_fast() {
            all.extend([
                (Icon::Metal, "Metal ball"),
                (Icon::Magnet, "Magnet"),
                (Icon::Coil, "Closed coil with a bulb"),
                (Icon::Electromagnet, "Coil with a steady current"),
            ]);
        }
        all
    }

    /// The number that matters most about something, and how to change it:
    /// value, unit, drag speed, and what the new value makes of its kind.
    fn value(&self, id: Id) -> Option<(f64, &'static str, Turn)> {
        let nature = self.lab.nature();
        Some(match self.lab.kind(id).clone() {
            Kind::Charged { shape, charge } => {
                (charge * 1e6, " µC", Box::new(move |v| Kind::Charged { shape, charge: v * 1e-6 }))
            }
            Kind::Wire { current } => (current, " A", Box::new(|current| Kind::Wire { current })),
            Kind::Gap { half, current, charge } => {
                (current, " A", Box::new(move |current| Kind::Gap { half, current, charge }))
            }
            Kind::Magnet { radius, half, current } => {
                // How strongly it is magnetised, μ₀M.
                let per = nature.mu() / (2.0 * half);
                (current * per, " T", Box::new(move |v| Kind::Magnet { radius, half, current: v / per }))
            }
            Kind::Coil { radius, half, turns, current } => {
                (current, " A", Box::new(move |current| Kind::Coil { radius, half, turns, current }))
            }
            Kind::Circuit { radius, half, turns, ohms, battery, linked } => (
                ohms,
                " Ω",
                Box::new(move |v: f64| Kind::Circuit {
                    radius,
                    half,
                    turns,
                    ohms: v.max(1e-3),
                    battery,
                    linked,
                }),
            ),
            Kind::Metal { mesh, rule: Rule::Volts(v) } => {
                (v, " V", Box::new(move |v| Kind::Metal { mesh: mesh.clone(), rule: Rule::Volts(v) }))
            }
            Kind::Metal { mesh, rule: Rule::Charge(q) } => (
                q * 1e6,
                " µC",
                Box::new(move |v| Kind::Metal { mesh: mesh.clone(), rule: Rule::Charge(v * 1e-6) }),
            ),
            Kind::Mark | Kind::Gone => return None,
        })
    }

    /// Mass for something that is let go, if it can be.
    fn loose_mass(&self, id: Id) -> Option<f64> {
        match self.lab.kind(id) {
            Kind::Charged { shape: Shape::Ball { .. }, .. } => Some(0.002),
            Kind::Magnet { .. } if !self.lab.is_fast() => Some(0.3),
            Kind::Circuit { .. } | Kind::Coil { .. } if !self.lab.is_fast() => Some(0.5),
            _ => None,
        }
    }
}

/// How brightly a bulb glows with this many watts.
fn glow(watts: f64) -> f64 {
    let x = watts / 1.5;
    x / (1.0 + x)
}

type Turn = Box<dyn Fn(f64) -> Kind>;

/// A number with µ, m, k and so on in front of its unit.
fn with_prefix(x: f64, unit: &str) -> String {
    let a = x.abs();
    let (scale, prefix) = match a {
        _ if a == 0.0 => (1.0, ""),
        _ if a < 1e-13 || a >= 1e12 => return format::quantity(x, unit),
        _ if a < 0.9995e-9 => (1e12, "p"),
        _ if a < 0.9995e-6 => (1e9, "n"),
        _ if a < 0.9995e-3 => (1e6, "µ"),
        _ if a < 0.9995 && unit != "m" => (1e3, "m"),
        _ if a < 0.9995 => (100.0, "c"),
        _ if a < 999.5 => (1.0, ""),
        _ if a < 0.9995e6 => (1e-3, "k"),
        _ if a < 0.9995e9 => (1e-6, "M"),
        _ => (1e-9, "G"),
    };
    let x = x * scale;
    let digits = (2 - fs_core::math::log10_floor(x.abs().max(1e-3))).clamp(0, 2) as usize;
    let text = format!("{x:.digits$}");
    let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
    format!("{} {prefix}{unit}", text.replace('-', "−"))
}

impl Lab for FieldLab {
    fn about(&self) -> &str {
        self.about
    }

    fn step(&mut self) {
        // Near light speed, observers disagree about "at the same moment", so
        // one list of places cannot serve them all.
        if self.lab.step_number().is_multiple_of(TRAIL.0) && !self.lab.is_fast() {
            let eye = self.lab.eye(fs_fields::Lab::START);
            let all = (0..=self.lab.ids().last().map_or(0, |i| i.0)).map(|i| eye.position(Id(i))).collect();
            self.past.push_back(all);
            if self.past.len() > TRAIL.1 {
                self.past.pop_front();
            }
        }
        self.hands();
        self.lab.step();
        self.bring_back();
    }

    fn step_size(&self) -> f64 {
        self.lab.step_size()
    }

    fn step_number(&self) -> u64 {
        self.lab.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        let mut view = self.view.borrow_mut();
        let state = self.state(view.by);
        if let Some((s, found)) = &view.laws
            && *s == state
        {
            return found.clone();
        }
        let found = check_fields(&self.lab, view.by, self.probe.as_ref(), accuracy);
        view.laws = Some((state, found.clone()));
        found
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let b = self.lab.books(fs_fields::Lab::START);
        let first = self.lab.ids().find(|&i| matches!(self.lab.kind(i), Kind::Circuit { .. }));
        let mut all = vec![];
        if self.coils {
            all.push(("Current in the first coil", first.map_or(0.0, |i| self.lab.current(i)), "A"));
            all.push(("Heat", b.heat, "J"));
        }
        all.push(("Kinetic energy", b.kinetic_now, "J"));
        all.push(("Energy in the fields", self.lab.stored_energy(), "J"));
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
        self.lab.name(if self.exists(by) { by } else { fs_fields::Lab::START })
    }

    fn observers(&self) -> Vec<String> {
        self.seers().map(|i| self.lab.name(i).to_owned()).collect()
    }

    fn look_from(&mut self, index: usize) {
        let mut view = self.view.borrow_mut();
        let Some(to) = self.seers().nth(index) else { return };
        if !self.exists(view.by) {
            view.by = fs_fields::Lab::START;
        }
        // The picture stays where it is, and only what is at rest changes.
        let shift = self.lab.eye(view.by).position(to);
        view.camera.centre -= shift;
        view.camera.observer = Observer::at(to);
        (view.by, view.drawn) = (to, None);
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, _: &Camera) {
        let shared = self.view.clone();
        let mut view = shared.borrow_mut();
        let view = &mut *view;
        if !self.exists(view.by) {
            (view.by, view.camera.observer) = (fs_fields::Lab::START, fs_fields::Lab::START.into());
        }
        if view.picked.is_some_and(|p| self.place_of(view.by, p).is_none()) {
            view.picked = None;
        }
        view.camera.size = [f64::from(rect.width()), f64::from(rect.height())];
        self.refresh(view);
        let mut p = Picture::new(&view.camera, rect);
        self.draw_floor(&mut p, view);
        if let Some(d) = &view.drawn {
            if let Some(s) = &d.sheet {
                if !s.volts.is_empty() {
                    let mut sizes: Vec<f64> = s.volts.iter().map(|v| v.abs()).collect();
                    sizes.sort_by(f64::total_cmp);
                    let most = sizes[sizes.len() * 9 / 10].max(1e-12);
                    p.tiles(s.corner, s.a, s.b, [TILES; 2], |i, j| {
                        warmth(s.volts[i + (TILES + 1) * j] / most).gamma_multiply(0.75)
                    });
                }
                for &(r, v, colour) in &s.arrows {
                    p.arrow(r - v / 2.0, r + v / 2.0, 2.2, colour);
                }
            }
            for (line, points) in &d.lines {
                let colour = if *line == Line::Electric { ELECTRIC } else { MAGNETIC };
                p.path(points, 1.7, colour);
                if points.len() > 4 {
                    // One arrowhead, about halfway along.
                    let long: f64 = points.windows(2).map(|w| (w[1] - w[0]).length()).sum();
                    let mut sum = 0.0;
                    for w in points.windows(2) {
                        sum += (w[1] - w[0]).length();
                        if sum > 0.45 * long {
                            p.head(w[1], w[1] - w[0], 10.0, colour);
                            break;
                        }
                    }
                }
            }
        }
        if self.crank.is_some() {
            self.draw_poles(&mut p);
        }
        for id in self.lab.ids() {
            if self.lab.mass(id).is_some() {
                self.draw_trail(&mut p, view, id);
            }
            self.draw_thing(&mut p, view, id);
        }
        if let Some(probe) = &self.probe {
            self.draw_probe(&mut p, view, probe);
        }
        if let Some(Pick::Thing(id)) = view.picked {
            let at = self.lab.eye(view.by).position(id);
            let size = match self.lab.kind(id) {
                Kind::Metal { mesh, .. } => mesh.reach(),
                Kind::Charged { shape, .. } => shape.reach(),
                Kind::Magnet { half, .. } => half * 1.1,
                Kind::Coil { radius, .. } | Kind::Circuit { radius, .. } => *radius,
                Kind::Mark => 0.1 * self.reach,
                _ => 0.05 * view.reach,
            };
            let [x, y] = [V3::Y.cross(view.camera.back()).normalize(), V3::Y];
            let up = view.camera.back().cross(x);
            p.circle(at, x * (size * 1.3), up * (size * 1.3), 2.0, theme::GREEN);
            // Above it, or below a coil, which has its bulb there.
            let way = if matches!(self.lab.kind(id), Kind::Circuit { .. }) { -1.0 } else { 1.0 };
            p.words(at + y * (size * 1.3 * way), 14.0 * way as f32, self.lab.name(id), theme::INK);
        }
        p.paint(painter);
    }

    fn hint(&self, _: &Camera) -> Option<([f64; 2], &'static str)> {
        let ((name, words), view) = (self.hint?, self.view.borrow());
        let at = match name {
            "Bubble" => self.probe?.centre,
            _ => self.lab.eye(view.by).position(self.lab.find(name)?),
        };
        Some((view.camera.to_screen(at)?.0, words))
    }

    fn running(&mut self, on: bool) {
        self.view.borrow_mut().running = on;
    }

    fn stage(&mut self, step: &Step) {
        if step.show.is_empty() && step.view.is_none() {
            return;
        }
        if !step.show.is_empty() {
            let on = |name: &str| step.show.iter().any(|s| s == name);
            self.view.borrow_mut().shown = Shown {
                electric: on("electric"),
                magnetic: on("magnetic"),
                arrows: on("arrows"),
                map: on("map"),
            };
        }
        if let Some(name) = &step.view
            && let Some(i) = self.observers().iter().position(|n| n == name)
        {
            self.look_from(i);
        }
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        self.slot_list()
    }

    fn place(&mut self, slot: usize, at: [f64; 2], _: &Camera) -> Edit {
        let shared = self.view.clone();
        let mut view = shared.borrow_mut();
        let camera = &view.camera;
        let Some(r) = camera.on_plane(at, camera.centre, camera.back()) else { return Edit::None };
        let Some(&(icon, _)) = self.slot_list().get(slot) else { return Edit::None };
        if icon == Icon::Bubble {
            let radius = self.reach * 0.3;
            self.probe = Some(Loop { centre: r, normal: V3::Y, radius });
            view.picked = Some(Pick::Bubble);
            return Edit::New;
        }
        let (base, new): (&str, fn(&str) -> NewThing) = match icon {
            Icon::Positive => ("Positive", |n| presets::small_ball(n, 1e-6)),
            Icon::Negative => ("Negative", |n| presets::small_ball(n, -1e-6)),
            Icon::Wire => ("Wire", presets::long_wire),
            Icon::Compass => ("Compass", presets::compass),
            Icon::Metal => ("Metal", presets::metal_ball),
            Icon::Magnet => ("Magnet", presets::bar_magnet),
            Icon::Coil => ("Coil", presets::closed_coil),
            _ => ("Electromagnet", presets::fed_coil),
        };
        // A new thing is at rest for whoever is looking.
        let start = fs_fields::Lab::START;
        let eye = self.lab.eye(start);
        let (here, u) = (eye.position(view.by) + r, eye.velocity(view.by));
        let id = self.lab.add(new(&self.fresh_name(base)).at(here).moving(u));
        view.picked = Some(Pick::Thing(id));
        match self.lab.kind(id) {
            Kind::Charged { .. } | Kind::Metal { .. } => view.shown.electric = true,
            Kind::Mark => {}
            _ => view.shown.magnetic = true,
        }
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
            switch(ui, &mut s.electric, Icon::ElectricLines, "Electric field", ELECTRIC);
            switch(ui, &mut s.magnetic, Icon::MagneticLines, "Magnetic field", MAGNETIC);
            switch(ui, &mut s.arrows, Icon::Arrows, "Arrows on a sheet", theme::INK);
            switch(ui, &mut s.map, Icon::Map, "Map of potential", theme::INK);
            if self.lab.is_fast() {
                let c = self.lab.nature().c;
                let charge = self.lab.ids().find(|&i| matches!(self.lab.kind(i), Kind::Charged { .. }));
                if let Some(id) = charge {
                    let mut part = self.lab.eye(fs_fields::Lab::START).velocity(id).x / c;
                    let new = crate::lab::slide_by(ui, &mut part, 0.0..=0.99, " of light speed", 2);
                    if new != Edit::None {
                        edit = new;
                        self.lab.set_velocity(id, V3::X * (part * c));
                        self.homes.iter_mut().filter(|h| h.0 == id).for_each(|h| h.2 = V3::X * (part * c));
                    }
                }
            }
            let change = |view: &mut View, r: &Response| {
                let first =
                    r.changed() && !std::mem::replace(&mut view.changing, r.dragged() || r.has_focus());
                if !r.dragged() && !r.has_focus() {
                    view.changing = false;
                }
                if first { Edit::New } else { Edit::More }
            };
            match view.picked {
                Some(Pick::Thing(id)) if self.exists(id) => {
                    ui.separator();
                    if let Some((mut v, unit, turn)) = self.value(id) {
                        let speed = (v.abs() * 0.01).max(0.002);
                        let r =
                            ui.add(egui::DragValue::new(&mut v).speed(speed).max_decimals(3).suffix(unit));
                        if r.changed() {
                            edit = change(&mut view, &r);
                            self.lab.set_kind(id, turn(v));
                        } else if !r.dragged() && !r.has_focus() {
                            view.changing = false;
                        }
                    }
                    if let Some(mass) = self.loose_mass(id) {
                        let held = self.lab.mass(id).is_none();
                        let hint = if held { "Held. Let it go" } else { "Loose. Hold it here" };
                        let ink = if held { theme::GREEN } else { theme::SOFT_INK.gamma_multiply(0.55) };
                        if icons::button_in(ui, Icon::Pin, hint, ink, true).clicked() {
                            self.lab.set_free(id, held.then_some(mass));
                            edit = Edit::New;
                        }
                    }
                    let round = matches!(
                        self.lab.kind(id),
                        Kind::Mark | Kind::Charged { shape: Shape::Ball { .. }, .. }
                    );
                    let metal = matches!(self.lab.kind(id), Kind::Metal { .. });
                    if !round && !metal && icons::button(ui, Icon::Turn, "Turn it").clicked() {
                        let axis = self.lab.eye(fs_fields::Lab::START).axis(id);
                        // Upright, across, and towards the eye, one after another.
                        let next = v3(axis.z, axis.x, axis.y);
                        self.lab.set_axis(id, next);
                        edit = Edit::New;
                    }
                    if !self.is_compass(id)
                        && icons::button(ui, Icon::Eye, "See everything relative to it").clicked()
                    {
                        let index = self.seers().position(|i| i == id).unwrap_or(0);
                        drop(view);
                        self.look_from(index);
                        view = shared.borrow_mut();
                    }
                    if icons::button(ui, Icon::Bin, "Remove").clicked() {
                        self.lab.remove(id);
                        view.picked = None;
                        edit = Edit::New;
                    }
                }
                Some(Pick::Bubble) => {
                    ui.separator();
                    if let Some(p) = &mut self.probe {
                        let mut cm = p.radius * 100.0;
                        let range = 1.0..=self.reach * 150.0;
                        let r = ui.add(egui::DragValue::new(&mut cm).speed(0.2).range(range).suffix(" cm"));
                        if r.changed() {
                            edit = change(&mut view, &r);
                            p.radius = cm / 100.0;
                        } else if !r.dragged() && !r.has_focus() {
                            view.changing = false;
                        }
                    }
                    if icons::button(ui, Icon::Bin, "Remove").clicked() {
                        (self.probe, view.picked) = (None, None);
                        edit = Edit::New;
                    }
                }
                _ => {}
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
        if let Some(p) = response.hover_pos()
            && self.under(view, local(p)).is_some()
        {
            ui.set_cursor_icon(egui::CursorIcon::Grab);
        }
        if response.double_clicked()
            && let Some(p) = response.interact_pointer_pos()
            && let Some(Pick::Thing(id)) = self.under(view, local(p))
        {
            let shift = self.lab.eye(view.by).position(id);
            view.camera.centre -= shift;
            view.camera.observer = Observer::at(id);
            (view.by, view.drawn) = (id, None);
            return Some(Edit::None);
        }
        if response.clicked()
            && let Some(p) = response.interact_pointer_pos()
        {
            view.picked = self.under(view, local(p));
        }
        if response.drag_started()
            && let Some(p) = ui.input(|i| i.pointer.press_origin())
        {
            let p = local(p);
            let slide = !response.dragged_by(PointerButton::Primary) || ui.input(|i| i.modifiers.shift);
            view.hold = match self.under(view, p) {
                _ if slide => Hold::Slide,
                Some(pick) => {
                    view.picked = Some(pick);
                    let at = self.place_of(view.by, pick).unwrap_or_default();
                    let on = view.camera.on_plane(p, at, view.camera.back()).unwrap_or(at);
                    Hold::Move(pick, at - on, false)
                }
                None => Hold::View,
            };
        }
        let mut edit = Edit::None;
        if response.dragged() {
            let d = response.drag_delta();
            let (dx, dy) = (f64::from(d.x), f64::from(d.y));
            let two_fingers = ui.input(|i| i.multi_touch().is_some());
            match view.hold {
                Hold::View if !two_fingers => view.camera.orbit(dx, dy),
                Hold::Slide => view.camera.pan(dx, dy),
                Hold::Move(pick, off, moved) if dx != 0.0 || dy != 0.0 => {
                    let at = self.place_of(view.by, pick);
                    if let Pick::Thing(id) = pick
                        && self.crank.is_some_and(|c| c.0 == id)
                    {
                        *self.push.get_or_insert(0.0) += dx * 0.012;
                        edit = if moved { Edit::More } else { Edit::New };
                        view.hold = Hold::Move(pick, off, true);
                    } else if let (Some(at), Some(p)) = (at, response.interact_pointer_pos())
                        && let Some(on) = view.camera.on_plane(local(p), at, view.camera.back())
                    {
                        match pick {
                            Pick::Thing(id) if self.lead.is_some() || (view.running && self.led(id)) => {
                                self.lead_to(view.by, id, on + off);
                            }
                            _ => self.move_to(view.by, pick, on + off),
                        }
                        edit = if moved { Edit::More } else { Edit::New };
                        view.hold = Hold::Move(pick, off, true);
                    }
                }
                _ => {}
            }
        }
        if response.drag_stopped() {
            if self.lead.is_some() || self.push.is_some() {
                self.let_go();
                self.push = None;
                edit = Edit::More;
            }
            view.hold = Hold::Nothing;
        }
        Some(edit)
    }
}

/// Zoom with the wheel or two fingers, which also slide the view.
pub fn steer(ui: &Ui, response: &Response, rect: Rect, camera: &mut Camera3) {
    let Some(p) = response.hover_pos().or(response.interact_pointer_pos()) else { return };
    let (scroll, pinch, touch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta(), i.multi_touch()));
    let factor = f64::from(pinch) * Camera3::wheel(f64::from(scroll));
    if factor != 1.0 {
        camera.zoom(factor, [f64::from(p.x - rect.left()), f64::from(p.y - rect.top())]);
    }
    if let Some(t) = touch {
        camera.pan(f64::from(t.translation_delta.x), f64::from(t.translation_delta.y));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(build: fn() -> Setting) -> FieldLab {
        let lab = FieldLab::open(build);
        lab.view.borrow_mut().camera.size = [800.0, 600.0];
        lab
    }

    fn sound(lab: &FieldLab) {
        for v in lab.laws(1e-3) {
            assert_ne!(v.state(), fs_laws::State::Broken, "{v:?}");
        }
    }

    #[test]
    fn a_magnet_lights_the_bulb_only_while_it_moves() {
        let mut lab = open(presets::magnet_and_coil);
        let (magnet, coil) = (lab.lab.find("Magnet").unwrap(), lab.lab.find("Coil").unwrap());
        let mut brightest = 0.0f64;
        // In a third of a second of watching, a hand pushes it into the coil.
        for i in 1..=170 {
            lab.lead_to(fs_fields::Lab::START, magnet, v3(-0.7 + 0.7 * f64::from(i) / 170.0, 0.0, 0.0));
            lab.step();
            let i = lab.lab.current(coil);
            brightest = brightest.max(glow(2.0 * i * i));
            sound(&lab);
        }
        lab.let_go();
        (0..1500).for_each(|_| lab.step());
        sound(&lab);
        let i = lab.lab.current(coil);
        assert!(brightest > 0.5 && glow(2.0 * i * i) < 0.02, "{brightest} {i}");
    }

    #[test]
    fn a_loose_ball_flies_on_as_it_was_thrown() {
        let mut lab = open(presets::charges);
        let ball = lab.lab.find("Loose").unwrap();
        for i in 1..=60 {
            lab.lead_to(fs_fields::Lab::START, ball, v3(-0.25, 0.3 + 0.004 * f64::from(i), 0.1));
            lab.step();
        }
        lab.let_go();
        let u = lab.lab.eye(fs_fields::Lab::START).velocity(ball);
        assert!((u.y - 2.0).abs() < 0.4 && lab.lab.mass(ball).is_some(), "{u:?}");
        (0..200).for_each(|_| lab.step());
        sound(&lab);
    }

    #[test]
    fn a_quicker_dynamo_is_brighter() {
        let mut lab = open(presets::generator);
        let coil = lab.lab.find("Coil").unwrap();
        let bright = |lab: &mut FieldLab| {
            let most = |lab: &mut FieldLab| {
                lab.step();
                lab.lab.current(coil).abs()
            };
            (0..1000).map(|_| most(lab)).fold(0.0, f64::max)
        };
        let slow = bright(&mut lab);
        for _ in 0..60 {
            *lab.push.get_or_insert(0.0) += 0.25;
            (0..8).for_each(|_| lab.step());
            sound(&lab);
        }
        lab.push = None;
        let quick = bright(&mut lab);
        sound(&lab);
        assert!(quick > 2.0 * slow, "{slow} {quick}");
    }

    #[test]
    fn what_has_fallen_comes_back() {
        let mut lab = open(presets::falling_magnet);
        let magnet = lab.lab.find("Magnet").unwrap();
        let high = |lab: &FieldLab| lab.lab.eye(fs_fields::Lab::START).position(magnet).y;
        let mut last = high(&lab);
        let back = (0..3000).any(|_| {
            lab.step();
            let was = std::mem::replace(&mut last, high(&lab));
            last > was + 1.0
        });
        assert!(back && lab.lab.mass(magnet).is_some(), "{last}");
        sound(&lab);
    }
}
