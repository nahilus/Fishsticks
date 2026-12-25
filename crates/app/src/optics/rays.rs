//! An optical bench: lamps, glass, mirrors and black cards to drag about, and
//! the rays that come of it.

use super::colour::{added, name, pure};
use super::{CHALK, FAINT, FLASHES, Paper, boxed, dashes, words};
use crate::camera::Camera;
use crate::format::number;
use crate::icons::{Icon, button_in};
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::theme;
use crate::waves::{slide, toggle};
use eframe::egui::{self, Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::math::{TAU, atan2, turn};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_bench};
use fs_optics::bench::{angle_to, wrapped};
use fs_optics::{Bench, Colour, Fans, GLASSES, Kind, Material, Polar, Thing, Trace, WHITE};
use std::rc::Rc;

const DEGREE: f64 = TAU / 360.0;
/// Half of the dark room.
const ROOM: [f64; 2] = [0.8, 0.45];
const MOST: usize = 14;
const MOST_LAMPS: usize = 4;
const TICK: f64 = 1e-11;

/// What the readings are about.
#[derive(Clone, Copy, Debug, PartialEq)]
enum About {
    Surface,
    Colours,
    Image,
    Telescope,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    Thing(usize),
    /// The knob that turns it.
    Knob(usize),
}

#[derive(Clone)]
pub struct RayLab {
    bench: Bench,
    trace: Rc<Trace>,
    text: &'static str,
    about: About,
    /// The thing to try first, and what to do with it.
    first: (usize, &'static str),
    /// Show the angles where a single ray first meets something.
    angles: bool,
    step: u64,
    picked: Option<usize>,
    held: Option<Held>,
    grip: V3,
    fresh: bool,
}

fn lamp(colour: Colour, fan: Fans, x: f64, y: f64, angle: f64) -> Thing {
    Thing::new(Kind::Lamp { colour, polar: Polar::Mixed, fan }, x, y).turned(angle * DEGREE)
}

fn spread(half: f64) -> Fans {
    Fans::Spread { half, count: 9 }
}

const RED: Colour = Colour::One(640e-9);
const GREEN: Colour = Colour::One(532e-9);

pub fn refraction() -> Box<dyn Lab> {
    let glass = Thing::new(Kind::Block { size: [0.7, 0.36], glass: GLASSES[0] }, 0.1, -0.2);
    boxed(RayLab::new(
        "A laser meets glass. Some light bounces off, and the rest bends as it goes in. Turn the laser \
         by its round knob, or drag it into the glass.",
        About::Surface,
        (1, "Drag the laser about, or tap it and turn it. How far does the light bend?"),
        vec![glass, lamp(RED, Fans::One, -0.42, 0.33, -40.0)],
    ))
}

pub fn fibre() -> Box<dyn Lab> {
    let glass = Thing::new(Kind::Block { size: [1.2, 0.1], glass: GLASSES[0] }, 0.06, 0.0);
    boxed(RayLab::new(
        "Light in a glass rod meets its sides so flatly that none can leave. Turn the laser, or the rod.",
        About::Surface,
        (1, "Tap the laser and turn it. Can you make light leak out of the sides?"),
        vec![glass, lamp(RED, Fans::One, -0.68, -0.11, 40.0)],
    ))
}

pub fn prism() -> Box<dyn Lab> {
    let glass = Thing::new(Kind::Prism { side: 0.34, glass: GLASSES[2] }, -0.08, 0.0);
    boxed(RayLab::new(
        "White light is a mixture. Glass slows violet more than red, and so bends it more.",
        About::Colours,
        (0, "Tap the prism and turn it. Where do the colours go?"),
        vec![glass, lamp(Colour::White, Fans::One, -0.62, -0.2, 25.0)],
    ))
}

pub fn mirror() -> Box<dyn Lab> {
    let mirror = Kind::Mirror { bend: 2.0, high: 0.16 };
    boxed(RayLab::new(
        "A torch is a bulb in front of a hollow mirror. Drag the bulb until the light leaves in a straight \
         beam.",
        About::Image,
        (1, "Drag the bulb. Can you make a straight beam?"),
        vec![Thing::new(mirror, 0.45, 0.0), lamp(Colour::One(580e-9), spread(0.42), 0.08, 0.0, 0.0)],
    ))
}

pub fn telescope() -> Box<dyn Lab> {
    let lens = |bend, high| Kind::Lens { bends: [bend, bend], high, glass: GLASSES[0] };
    let level = Fans::Level { width: 0.11, count: 7 };
    boxed(RayLab::new(
        "Light from a star comes in from the left, all in one direction. The second lens sends it on at a \
         steeper angle, so the star looks further from the middle of the sky.",
        About::Telescope,
        (2, "Tap the light and turn it a little, as if you look at another star."),
        vec![
            Thing::new(lens(1.62, 0.1), -0.38, 0.0),
            Thing::new(lens(6.5, 0.07), 0.38, 0.0),
            lamp(Colour::One(580e-9), level, -0.72, 0.012, -2.0),
        ],
    ))
}

/// From the middle of a thing to its knob, in its own axes.
fn knob(kind: &Kind) -> V3 {
    let gap = 0.05;
    match *kind {
        Kind::Lamp { .. } => v3(0.13, 0.0, 0.0),
        Kind::Block { size, .. } => v3(0.0, size[1] / 2.0 + gap, 0.0),
        Kind::Prism { side, .. } => v3(0.0, 0.58 * side + gap, 0.0),
        Kind::Half { radius: r, .. } | Kind::Drop { radius: r, .. } | Kind::Lens { high: r, .. } => {
            v3(0.0, r + gap, 0.0)
        }
        Kind::Mirror { high, .. } | Kind::Stop { high } => v3(0.0, high + gap, 0.0),
    }
}

/// How round lenses and mirrors get, as a part of what their height allows.
const ROUNDEST: f64 = 0.7;

fn degrees(angle: f64) -> String {
    format!("{:.1}°", angle / DEGREE).replace('-', "−")
}

fn centimetres(x: f64) -> String {
    format!("{} cm", number((x * 1000.0).round() / 10.0))
}

impl RayLab {
    fn new(text: &'static str, about: About, first: (usize, &'static str), things: Vec<Thing>) -> Self {
        let bench = Bench::new(1.0, things);
        Self {
            trace: Rc::new(bench.trace()),
            bench,
            text,
            about,
            first,
            angles: about == About::Surface,
            step: 0,
            picked: None,
            held: None,
            grip: V3::ZERO,
            fresh: false,
        }
    }

    /// Something changed, so follow the light again.
    fn changed(&mut self, edit: Edit) -> Edit {
        self.trace = Rc::new(self.bench.trace());
        edit
    }

    fn lamps(&self) -> usize {
        self.bench.things.iter().filter(|t| matches!(t.kind, Kind::Lamp { .. })).count()
    }

    fn knob_at(&self, i: usize) -> V3 {
        let t = &self.bench.things[i];
        let turned = turn(knob(&t.kind), t.angle);
        // Kept inside the room, where it can be reached.
        let r = t.at + turned;
        let out = r.x.abs() > ROOM[0] || r.y.abs() > ROOM[1];
        if out { t.at - turned } else { r }
    }

    fn find(&self, r: V3, reach: f64) -> Option<Held> {
        if let Some(i) = self.picked
            && (r - self.knob_at(i)).length() < 1.3 * reach
        {
            return Some(Held::Knob(i));
        }
        let touches = |t: &Thing| {
            let own = t.inwards(r);
            match t.kind {
                Kind::Lamp { .. } => own.length() < 0.02 + reach,
                Kind::Mirror { high, .. } | Kind::Stop { high } => {
                    own.x.abs() < reach + 0.01 && own.y.abs() < high + reach
                }
                _ => t.holds(r) || own.length() < reach,
            }
        };
        // Small things lie on top of glass.
        let lamp = |t: &Thing| matches!(t.kind, Kind::Lamp { .. });
        let all = &self.bench.things;
        let found = all.iter().rposition(|t| lamp(t) && touches(t)).or(all.iter().rposition(touches));
        found.map(Held::Thing)
    }

    /// The first surface that the last lamp's first ray meets.
    fn first_hit(&self) -> Option<fs_optics::Hit> {
        let one = |h: &&fs_optics::Hit| self.trace.rays[h.came].depth == 0;
        self.trace.hits.iter().rfind(one).copied()
    }

    /// How much the light of one colour has been turned when it leaves.
    fn turned(&self, red: bool) -> f64 {
        let wave = if red { WHITE[0] } else { WHITE[WHITE.len() - 1] };
        let out = self.trace.rays.iter().filter(|r| r.wave == wave && r.leaves && r.depth > 0);
        let Some(ray) = out.max_by(|a, b| a.total().total_cmp(&b.total())) else { return f64::NAN };
        let lamp = &self.bench.things[ray.lamp];
        wrapped(atan2(ray.way.y, ray.way.x) - lamp.angle).abs() / DEGREE
    }

    /// Angle of the brightest light that comes out, against the bench.
    fn comes_out(&self) -> f64 {
        let out = self.trace.rays.iter().filter(|r| r.leaves && r.depth > 0);
        let ray = out.max_by(|a, b| a.total().total_cmp(&b.total()));
        ray.map_or(f64::NAN, |r| wrapped(atan2(r.way.y, r.way.x)) / DEGREE)
    }

    // ---- drawing

    fn draw_glass(&self, p: &Paper, painter: &Painter, t: &Thing, picked: bool) {
        let fill = match t.kind.glass().map(|g| g.name) {
            Some("Water") => Color32::from_rgba_unmultiplied(0x4C, 0x9F, 0xD0, 70),
            Some("Heavy glass") => Color32::from_rgba_unmultiplied(0xB6, 0xC4, 0xA8, 80),
            Some("Diamond") => Color32::from_rgba_unmultiplied(0xD8, 0xE4, 0xF4, 95),
            _ => Color32::from_rgba_unmultiplied(0x9C, 0xC8, 0xC4, 70),
        };
        let line = Stroke::new(if picked { 2.4 } else { 1.4 }, if picked { theme::YELLOW } else { CHALK });
        let place = |r: V3| p.at(t.outwards(r));
        if let Kind::Lens { bends, high, .. } = t.kind {
            // A hollow lens is no convex shape, so it is filled in slices.
            let faces = Kind::faces(bends, high);
            let mut mesh = Mesh::default();
            for i in 0..=24u32 {
                let y = high * (f64::from(i) / 12.0 - 1.0);
                let sag = |k: usize| fs_optics::shape::sag(bends[k], y);
                mesh.colored_vertex(place(v3(faces[0] + sag(0), y, 0.0)), fill);
                mesh.colored_vertex(place(v3(faces[1] - sag(1), y, 0.0)), fill);
                if i > 0 {
                    let k = 2 * i;
                    mesh.add_triangle(k - 2, k - 1, k);
                    mesh.add_triangle(k - 1, k, k + 1);
                }
            }
            painter.add(Shape::mesh(mesh));
        } else {
            let edges = t.kind.edges();
            // Corners in order. A half disc is its round side, closed.
            let round = matches!(t.kind, Kind::Half { .. });
            let points: Vec<Pos2> = if matches!(t.kind, Kind::Drop { .. }) {
                edges.iter().flat_map(|e| e.points(32)).map(place).collect()
            } else if round {
                edges[1].points(32).into_iter().map(place).collect()
            } else {
                edges.iter().map(|e| place(e.points(1)[0])).collect()
            };
            painter.add(Shape::convex_polygon(points, fill, Stroke::NONE));
        }
        for e in t.kind.edges() {
            painter.line(e.points(24).into_iter().map(place).collect(), line);
        }
    }

    fn draw_thing(&self, p: &Paper, painter: &Painter, i: usize) {
        let (t, picked) = (&self.bench.things[i], self.picked == Some(i));
        let place = |r: V3| p.at(t.outwards(r));
        match t.kind {
            Kind::Lamp { colour, fan, .. } => {
                let tint = match colour {
                    Colour::White => Color32::WHITE,
                    Colour::One(w) => super::colour::shown(pure(w), 1.0),
                };
                let ink = if picked { theme::YELLOW } else { CHALK };
                match fan {
                    Fans::Level { width, .. } => {
                        let end = |s: f64| place(v3(0.0, s * (width / 2.0 + 0.01), 0.0));
                        painter.line_segment([end(-1.0), end(1.0)], Stroke::new(9.0, ink));
                        painter.line_segment([end(-0.97), end(0.97)], Stroke::new(5.0, tint));
                    }
                    Fans::One => {
                        let end = |x: f64| place(v3(x, 0.0, 0.0));
                        painter.line_segment([end(-0.07), end(0.0)], Stroke::new(13.0, ink));
                        painter.line_segment([end(-0.064), end(-0.006)], Stroke::new(9.0, theme::DARK));
                        painter.circle_filled(end(-0.012), 3.0, tint);
                    }
                    Fans::Spread { .. } => {
                        painter.circle(p.at(t.at), 7.0, tint, Stroke::new(2.0, ink));
                    }
                }
            }
            Kind::Mirror { bend, .. } => {
                let points = |shift: f64| -> Vec<Pos2> {
                    let all = t.kind.edges()[0].points(32).into_iter();
                    all.map(|r| place(r + v3(shift, 0.0, 0.0))).collect()
                };
                let silver = Color32::from_rgb(0xB9, 0xC7, 0xCE);
                let ink = if picked { theme::YELLOW } else { silver };
                painter.line(points(0.004 * if bend < 0.0 { -1.0 } else { 1.0 }), Stroke::new(5.0, FAINT));
                painter.line(points(0.0), Stroke::new(2.4, ink));
            }
            Kind::Stop { high } => {
                let ends = [place(v3(0.0, -high, 0.0)), place(v3(0.0, high, 0.0))];
                painter.line_segment(ends, Stroke::new(9.0, if picked { theme::YELLOW } else { FAINT }));
                painter.line_segment(ends, Stroke::new(6.0, Color32::BLACK));
            }
            _ => self.draw_glass(p, painter, t, picked),
        }
        if picked {
            let knob = p.at(self.knob_at(i));
            painter.circle(knob, 11.0, theme::CARD, Stroke::new(1.4, theme::INK));
            Icon::Turn.paint(
                painter,
                Rect::from_center_size(knob, Vec2::splat(15.0)),
                theme::INK,
                theme::INK,
            );
        }
    }

    fn draw_light(&self, p: &Paper, painter: &Painter) {
        let now = self.step as f64 * TICK;
        for r in &self.trace.rays {
            let Kind::Lamp { colour, .. } = self.bench.things[r.lamp].kind else { continue };
            let first = 1.0 / (self.bench.sets_out(&self.bench.things[r.lamp]).len() as f64);
            let part = r.total() / first * colour.waves().len() as f64;
            let light = match colour {
                // Nine colours in one place add up to white.
                Colour::White => pure(r.wave).map(|x| 0.42 * x),
                Colour::One(w) => pure(w),
            };
            // Faint light would hardly show, as an eye also makes up for it.
            let bright = 0.9 * part.min(1.0).sqrt();
            let (a, b) = (p.at(r.from), p.at(r.to));
            painter.line_segment([a, b], Stroke::new(2.2, added(light, bright)));
            let takes = r.takes();
            if part < 0.02 || takes == 0.0 {
                continue;
            }
            // Flashes that are on this piece now.
            let first = ((now - r.start - takes) / FLASHES).ceil().max(0.0);
            let mut left = first * FLASHES;
            while left <= now - r.start {
                let at = a + (b - a) * ((now - r.start - left) / takes) as f32;
                painter.circle_filled(at, 3.6, added(light.map(|x| x * 0.5 + 0.35), bright));
                left += FLASHES;
            }
        }
    }

    /// Images by the thin formula, and where the light really meets.
    fn draw_images(&self, p: &Paper, painter: &Painter) {
        let focuses = self.bench.focuses(&self.trace);
        for (i, t) in self.bench.things.iter().enumerate() {
            let Some(power) = fs_optics::image::power(&t.kind, GREEN.waves()[0], true) else { continue };
            let shown = self.picked == Some(i) || focuses.iter().any(|f| f.glass == i);
            if !shown || self.about != About::Image && self.picked != Some(i) {
                continue;
            }
            let axis = Stroke::new(1.0, FAINT.gamma_multiply(0.7));
            dashes(painter, p.at(t.outwards(v3(-2.0, 0.0, 0.0))), p.at(t.outwards(v3(2.0, 0.0, 0.0))), axis);
            let one_side = matches!(t.kind, Kind::Mirror { .. });
            for side in [-1.0, 1.0] {
                let x = if one_side { -1.0 } else { side } / power;
                if x.abs() < 2.0 && (side < 0.0 || !one_side) {
                    let at = p.at(t.outwards(v3(x, 0.0, 0.0)));
                    painter.circle_filled(at, 3.0, theme::YELLOW);
                    words(painter, at + Vec2::new(0.0, 5.0), Align2::CENTER_TOP, "F", theme::YELLOW);
                }
            }
        }
        if self.about != About::Image {
            return;
        }
        for f in &focuses {
            let Some(seen) = self.bench.seen(f, 1e-3 * f.lit) else { continue };
            if !seen.at.is_finite() || seen.at.length() > 3.0 {
                continue;
            }
            let at = p.at(seen.at);
            let real = seen.inverse > 0.0;
            let ink = Color32::from_rgb(0x7F, 0xE0, 0xA4);
            if !real {
                // Where the light seems to come from.
                let from = |r: &&fs_optics::Ray| {
                    let depth =
                        if matches!(self.bench.things[f.glass].kind, Kind::Mirror { .. }) { 1 } else { 2 };
                    r.lamp == f.lamp && r.depth == depth && r.total() > 0.05
                };
                for r in self.trace.rays.iter().filter(from) {
                    dashes(painter, p.at(r.from), at, Stroke::new(1.0, ink.gamma_multiply(0.45)));
                }
            }
            painter.circle_stroke(at, 9.0, Stroke::new(2.0, ink));
            let text = if real { "Image" } else { "Image, only to be seen" };
            words(painter, at + Vec2::new(0.0, 12.0), Align2::CENTER_TOP, text, ink);
        }
    }

    /// Angles where single rays first meet something.
    fn draw_angles(&self, p: &Paper, painter: &Painter) {
        for h in &self.trace.hits {
            let came = self.trace.rays[h.came];
            let single = matches!(self.bench.things[came.lamp].kind, Kind::Lamp { fan: Fans::One, .. });
            if came.depth > 0 || !single {
                continue;
            }
            let long = 0.13;
            let (from, to) = (h.at + h.normal * long, h.at - h.normal * long);
            dashes(painter, p.at(from), p.at(to), Stroke::new(1.2, CHALK.gamma_multiply(0.8)));
            let mark = |way: V3, square: V3, label: &str| {
                let angle = angle_to(way, square);
                if angle < 0.5 * DEGREE {
                    return;
                }
                let sign = square.cross(way).z.signum();
                let arc = |k: usize| p.at(h.at + turn(square, sign * angle * k as f64 / 16.0) * 0.06);
                painter.line((0..=16).map(arc).collect(), Stroke::new(1.4, CHALK));
                let middle = p.at(h.at + turn(square, sign * angle / 2.0) * 0.105);
                words(painter, middle, Align2::CENTER_CENTER, format!("{label} {}", degrees(angle)), CHALK);
            };
            mark(-came.way, h.normal, "θ₁");
            if let Some(on) = h.on {
                mark(self.trace.rays[on].way, -h.normal, "θ₂");
            }
        }
    }

    /// The moon to the bare eye, and through the telescope.
    fn draw_moons(&self, p: &Paper, painter: &Painter) {
        let times = self.readings()[2].1;
        let lamp = self.bench.things.iter().find(|t| matches!(t.kind, Kind::Lamp { .. }));
        let same_way = lamp.is_some_and(|t| wrapped(t.angle) / DEGREE * self.comes_out() > 0.0);
        if !times.is_finite() {
            return;
        }
        let turned = if same_way { 1.0 } else { -1.0 };
        for (x, size, turned, text) in
            [(-0.3, 1.0, 1.0, "Your eye"), (0.1, times.min(8.0), turned, "Telescope")]
        {
            let (at, r) = (p.at(v3(x, -0.29, 0.0)), ((0.012 * p.camera.scale).min(9.0) * size) as f32);
            painter.circle_filled(at, r, Color32::from_rgb(0xE9, 0xE6, 0xD8));
            for (dx, dy, wide) in
                [(-0.35, -0.4, 0.3), (0.3, -0.15, 0.18), (-0.15, 0.2, 0.14), (0.1, -0.6, 0.12)]
            {
                let spot = at + Vec2::new(dx, dy) * (r * turned);
                painter.circle_filled(spot, wide * r, Color32::from_rgb(0xB9, 0xB6, 0xA8));
            }
            words(painter, p.at(v3(x, -0.4, 0.0)), Align2::CENTER_CENTER, text, CHALK);
        }
    }

    // ---- controls of what is picked

    fn lamp_controls(ui: &mut Ui, kind: &mut Kind, angles: bool) -> Edit {
        let Kind::Lamp { colour, polar, fan } = kind else { return Edit::None };
        let mut edit = Edit::None;
        let white = *colour == Colour::White;
        if ui.selectable_label(white, "White").clicked() {
            *colour = if white { GREEN } else { Colour::White };
            edit = Edit::New;
        }
        if let Colour::One(wave) = colour {
            let mut nm = *wave * 1e9;
            let hint = format!("Wavelength: {}", name(*wave));
            let slid = slide(ui, Icon::Wavelength, &hint, &mut nm, 400.0..=700.0, "nm");
            if slid != Edit::None {
                (*wave, edit) = (nm * 1e-9, slid);
            }
        }
        match fan {
            Fans::Spread { half, .. } => {
                let mut angle = *half / DEGREE;
                let slid = slide(ui, Icon::Lamp, "How far the light spreads", &mut angle, 1.0..=40.0, "°");
                if slid != Edit::None {
                    (*half, edit) = (angle * DEGREE, slid);
                }
            }
            Fans::Level { width, .. } => {
                let mut wide = *width * 100.0;
                let slid = slide(ui, Icon::Beams, "Width of the light", &mut wide, 1.0..=30.0, "cm");
                if slid != Edit::None {
                    (*width, edit) = (wide / 100.0, slid);
                }
            }
            Fans::One => {}
        }
        if angles {
            for (kind, icon, hint) in [
                (Polar::Mixed, Icon::Mixed, "Its field swings every way"),
                (Polar::Across, Icon::Across, "Its field swings towards you and back"),
                (Polar::Along, Icon::Along, "Its field swings in the plane of the picture"),
            ] {
                if toggle(ui, icon, hint, *polar == kind) && *polar != kind {
                    (*polar, edit) = (kind, Edit::New);
                }
            }
        }
        edit
    }

    fn glass_controls(ui: &mut Ui, kind: &mut Kind) -> Edit {
        let mut edit = Edit::None;
        let mut round = |ui: &mut Ui, bend: &mut f64, high: f64| {
            let mut part = *bend * high / ROUNDEST;
            let slid = slide(ui, Icon::Lens, "How round it is", &mut part, -1.0..=1.0, "");
            if slid != Edit::None {
                // Flat is easy to find again.
                (*bend, edit) = (if part.abs() < 0.03 { 0.0 } else { part * ROUNDEST / high }, slid);
            }
        };
        match kind {
            Kind::Lens { bends, high, .. } => {
                let mut bend = bends[0];
                round(ui, &mut bend, *high);
                *bends = [bend; 2];
            }
            Kind::Mirror { bend, high } => round(ui, bend, *high),
            _ => {}
        }
        let (Kind::Block { glass, .. }
        | Kind::Prism { glass, .. }
        | Kind::Half { glass, .. }
        | Kind::Drop { glass, .. }
        | Kind::Lens { glass, .. }) = kind
        else {
            return edit;
        };
        egui::ComboBox::from_id_salt("glass").selected_text(glass.name).show_ui(ui, |ui| {
            for g in GLASSES {
                let text = format!("{}, n = {:.2}", g.name, index(g));
                if ui.selectable_label(g == *glass, text).clicked() && g != *glass {
                    (*glass, edit) = (g, Edit::New);
                }
            }
        });
        edit
    }
}

/// In green light.
fn index(g: Material) -> f64 {
    g.index(550e-9)
}

impl Lab for RayLab {
    fn about(&self) -> &str {
        self.text
    }

    fn step(&mut self) {
        self.step += 1;
    }

    fn step_size(&self) -> f64 {
        TICK
    }

    fn step_number(&self) -> u64 {
        self.step
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_bench(&self.bench, &self.trace)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        match self.about {
            About::Surface => {
                let Some(h) = self.first_hit() else {
                    return ["Arrives at", "Goes on at", "Light thrown back"]
                        .map(|n| (n, f64::NAN, if n == "Light thrown back" { "%" } else { "°" }))
                        .to_vec();
                };
                let came = self.trace.rays[h.came];
                let on = h.on.map(|i| angle_to(self.trace.rays[i].way, h.normal) / DEGREE);
                let back = 100.0 * (h.reflected[0] + h.reflected[1]) / came.total();
                vec![
                    ("Arrives at", angle_to(came.way, h.normal) / DEGREE, "°"),
                    ("Goes on at", on.unwrap_or(f64::NAN), "°"),
                    ("Light thrown back", back, "%"),
                ]
            }
            About::Colours => {
                vec![("Red turned by", self.turned(true), "°"), ("Violet turned by", self.turned(false), "°")]
            }
            About::Image => {
                let f = self.bench.focuses(&self.trace).first().copied();
                let seen = f.and_then(|f| self.bench.seen(&f, 1e-3 * f.lit));
                vec![
                    ("Lamp to lens or mirror, p", f.map_or(f64::NAN, |f| 100.0 * f.object), "cm"),
                    ("Focal length, f", f.map_or(f64::NAN, |f| 100.0 / f.power), "cm"),
                    ("Image, by the formula, q", f.map_or(f64::NAN, |f| 100.0 / f.thin()), "cm"),
                    ("Image, by the rays, q", seen.map_or(f64::NAN, |s| 100.0 / s.inverse), "cm"),
                ]
            }
            About::Telescope => {
                let lamp = self.bench.things.iter().find(|t| matches!(t.kind, Kind::Lamp { .. }));
                let angle = lamp.map_or(f64::NAN, |t| wrapped(t.angle) / DEGREE);
                vec![
                    ("Angle of the star", angle, "°"),
                    ("Angle behind the telescope", self.comes_out(), "°"),
                    ("Times larger", (self.comes_out() / angle).abs(), "times"),
                ]
            }
        }
    }

    fn view(&self) -> (V3, f64) {
        (v3(0.0, -0.03, 0.0), 1.06)
    }

    fn speed(&self) -> f64 {
        1e-9
    }

    fn observer(&self) -> &str {
        "Bench"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let (i, words) = self.first;
        Some((camera.to_screen(self.bench.things.get(i)?.at), words))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let corner = v3(ROOM[0], ROOM[1], 0.0);
        let room = p.night(-corner, corner);
        let inside = p.within(room);
        self.draw_images(&p, &inside);
        for i in 0..self.bench.things.len() {
            if self.bench.things[i].kind.glass().is_some() {
                self.draw_thing(&p, &inside, i);
            }
        }
        self.draw_light(&p, &inside);
        for i in 0..self.bench.things.len() {
            if self.bench.things[i].kind.glass().is_none() {
                self.draw_thing(&p, &inside, i);
            }
        }
        if self.angles {
            self.draw_angles(&p, &inside);
        }
        if self.about == About::Telescope {
            self.draw_moons(&p, &inside);
        }
        // Ten centimetres, to compare with.
        let foot = v3(-ROOM[0] + 0.03, -ROOM[1] + 0.03, 0.0);
        let ends = [p.at(foot), p.at(foot + v3(0.1, 0.0, 0.0))];
        inside.line_segment(ends, Stroke::new(2.0, FAINT));
        let middle = ends[0] + (ends[1] - ends[0]) / 2.0 - Vec2::new(0.0, 3.0);
        words(&inside, middle, Align2::CENTER_BOTTOM, "10 cm", FAINT);
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        vec![
            (Icon::Laser, "Laser"),
            (Icon::Lamp, "Lamp, which shines from one point"),
            (Icon::Beams, "Light from far away, side by side"),
            (Icon::Glass, "Block of glass"),
            (Icon::Prism, "Prism"),
            (Icon::HalfDisc, "Half a disc"),
            (Icon::Lens, "Lens"),
            (Icon::Mirror, "Flat mirror"),
            (Icon::HollowMirror, "Hollow mirror"),
            (Icon::Card, "Black card, which stops light"),
        ]
    }

    fn place(&mut self, slot: usize, at: [f64; 2], camera: &Camera) -> Edit {
        let r = camera.world_at(at);
        let full = self.bench.things.len() >= MOST || slot < 3 && self.lamps() >= MOST_LAMPS;
        if full || r.x.abs() > ROOM[0] || r.y.abs() > ROOM[1] {
            return Edit::None;
        }
        let glass = GLASSES[0];
        let polar = Polar::Mixed;
        let kind = match slot {
            0 => Kind::Lamp { colour: RED, polar, fan: Fans::One },
            1 => Kind::Lamp { colour: GREEN, polar, fan: spread(0.2) },
            2 => Kind::Lamp { colour: GREEN, polar, fan: Fans::Level { width: 0.12, count: 7 } },
            3 => Kind::Block { size: [0.16, 0.3], glass },
            4 => Kind::Prism { side: 0.26, glass },
            5 => Kind::Half { radius: 0.15, glass },
            6 => Kind::Lens { bends: [4.0; 2], high: 0.11, glass },
            7 => Kind::Mirror { bend: 0.0, high: 0.13 },
            8 => Kind::Mirror { bend: 2.0, high: 0.15 },
            _ => Kind::Stop { high: 0.1 },
        };
        self.bench.things.push(Thing::new(kind, r.x, r.y));
        self.picked = Some(self.bench.things.len() - 1);
        self.changed(Edit::New)
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let Some(i) = self.picked else { return Edit::None };
        let mut edit = Edit::None;
        let angles = self.angles;
        ui.horizontal_wrapped(|ui| {
            let kind = &mut self.bench.things[i].kind;
            edit = match kind {
                Kind::Lamp { .. } => Self::lamp_controls(ui, kind, angles),
                _ => Self::glass_controls(ui, kind),
            };
            if let Some(power) = fs_optics::image::power(kind, GREEN.waves()[0], true) {
                let text = if power.abs() < 1e-6 {
                    "flat".into()
                } else {
                    format!("f = {}", centimetres(1.0 / power))
                };
                ui.label(text);
            }
            if button_in(ui, Icon::Bin, "Remove it", theme::INK, true).clicked() {
                self.bench.things.remove(i);
                self.picked = None;
                edit = Edit::New;
            }
        });
        if edit != Edit::None { self.changed(edit) } else { edit }
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                self.held = self.find(touch.at, touch.reach);
                self.picked = match self.held {
                    Some(Held::Thing(i) | Held::Knob(i)) => Some(i),
                    None => None,
                };
                if let Some(Held::Thing(i)) = self.held {
                    self.grip = touch.at - self.bench.things[i].at;
                }
                self.fresh = true;
                self.held.map(|_| Edit::None)
            }
            Phase::Move => {
                match self.held? {
                    Held::Thing(i) => {
                        let r = touch.at - self.grip;
                        self.bench.things[i].at = v3(r.x, r.y, 0.0);
                    }
                    Held::Knob(i) => {
                        let t = &mut self.bench.things[i];
                        let own = knob(&t.kind);
                        let way = touch.at - t.at;
                        // The knob may be on the other side, to stay in the room.
                        let turned = turn(own, t.angle);
                        let way = if way.dot(turned) < 0.0 && self.fresh { -way } else { way };
                        let angle = atan2(way.y, way.x) - atan2(own.y, own.x);
                        // It catches at every 15°.
                        let step = 15.0 * DEGREE;
                        let near = (angle / step).round() * step;
                        t.angle = wrapped(if (angle - near).abs() < 0.8 * DEGREE { near } else { angle });
                    }
                }
                let fresh = std::mem::take(&mut self.fresh);
                Some(self.changed(if fresh { Edit::New } else { Edit::More }))
            }
            Phase::Up => {
                let held = self.held.take()?;
                if let Held::Thing(i) = held {
                    let r = self.bench.things[i].at;
                    // Dragged out of the room, it is gone.
                    if !self.fresh && (r.x.abs() > ROOM[0] || r.y.abs() > ROOM[1]) {
                        self.bench.things.remove(i);
                        self.picked = None;
                        return Some(self.changed(Edit::More));
                    }
                }
                Some(Edit::None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drag(lab: &mut RayLab, from: V3, to: V3) -> Vec<Edit> {
        let touch = |phase, at| Touch { phase, at, reach: 0.015 };
        let all = [touch(Phase::Down, from), touch(Phase::Move, to), touch(Phase::Up, to)];
        all.into_iter().map(|t| lab.touch(t).expect("something is there")).collect()
    }

    fn one() -> RayLab {
        let lens = Thing::new(Kind::Lens { bends: [3.0; 2], high: 0.1, glass: GLASSES[0] }, 0.0, 0.0);
        RayLab::new("", About::Image, (0, ""), vec![lens, lamp(GREEN, spread(0.1), -0.5, 0.0, 0.0)])
    }

    #[test]
    fn things_move_turn_and_leave() {
        let mut lab = one();
        assert_eq!(
            drag(&mut lab, v3(-0.5, 0.0, 0.0), v3(-0.6, 0.1, 0.0)),
            [Edit::None, Edit::New, Edit::None]
        );
        assert_eq!(lab.bench.things[1].at, v3(-0.6, 0.1, 0.0));
        let knob = lab.knob_at(1);
        let to = lab.bench.things[1].at + v3(0.1, 0.1, 0.0);
        drag(&mut lab, knob, to);
        assert!((lab.bench.things[1].angle - TAU / 8.0).abs() < 1e-9);
        drag(&mut lab, v3(-0.6, 0.1, 0.0), v3(-0.6, 0.8, 0.0));
        assert_eq!((lab.bench.things.len(), lab.picked), (1, None));
        assert!(lab.touch(Touch { phase: Phase::Down, at: v3(0.6, 0.3, 0.0), reach: 0.01 }).is_none());
    }

    #[test]
    fn a_telescope_enlarges_by_its_focal_lengths() {
        let lab = telescope();
        let times = lab.readings()[2].1;
        assert!((times - 6.5 / 1.62).abs() < 0.25, "{times}");
    }

    #[test]
    fn violet_turns_more_than_red() {
        let all = prism().readings();
        assert!(all[1].1 > all[0].1 + 1.0, "{all:?}");
    }
}
