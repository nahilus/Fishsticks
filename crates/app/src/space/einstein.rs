//! What Einstein adds that can be seen: clocks that do not agree, light that bends,
//! and an oval that turns. The bend and the turn are so small that they are drawn
//! larger, and the picture says by how much.

use super::effects::length;
use super::examples::{OVAL, STARLIGHT};
use super::net::{card, round_up};
use super::number::{LENGTH, Number};
use super::setups::Light;
use super::{SpaceLab, View};
use crate::fields::picture::{Picture, blend};
use crate::icons::{self, Icon};
use crate::lab::Edit;
use crate::theme;
use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke, Ui, Vec2};
use fs_core::V3;
use fs_core::constants::NATURE;
use fs_core::math::{TAU, atan2, cos, log10_floor, sin};
use fs_space::{End, Kind, Ray};

/// Rays of a light. The middle one is measured.
const RAYS: i32 = 9;
/// Radians that the largest bend is drawn with, if it is smaller than that.
const SHOWN: f64 = 0.15;
/// How much too large the turn of an oval is drawn.
const LARGER: f64 = 10_000.0;
/// Seconds of arc in a radian.
pub const ARC: f64 = 360.0 * 3600.0 / TAU;
const CENTURY: f64 = 36_525.0 * 86_400.0;
const LIGHT: Color32 = Color32::from_rgb(0xE8, 0x9B, 0x10);

/// So many of something, with spaces between the thousands.
fn many(x: f64) -> String {
    let digits = format!("{x:.0}");
    let mut out = String::new();
    for (k, c) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

fn angle(turned: f64) -> String {
    let degrees = turned * 360.0 / TAU;
    match turned * ARC {
        s if s < 1e-6 => "less than a millionth of a second of arc".into(),
        s if s < 0.01 => format!("{} millionths of a second of arc", (s * 1e6).round()),
        s if s < 3600.0 => format!("{s:.2} seconds of arc"),
        _ => format!("{degrees:.1}°"),
    }
}

/// How far a clock is ahead.
fn ahead(s: f64) -> String {
    let (size, unit) = match s.abs() {
        x if x < 5e-13 => return "same time".into(),
        x if x < 1e-6 => (1e9, "ns"),
        x if x < 1e-3 => (1e6, "µs"),
        x if x < 1.0 => (1e3, "ms"),
        _ => (1.0, "s"),
    };
    let x = (s * size).abs();
    let digits = (2 - log10_floor(x)).clamp(0, 3) as usize;
    format!("{}{x:.digits$} {unit}", if s < 0.0 { '−' } else { '+' })
}

/// A clock beside a thing: where it is in the view, and how far it is ahead.
pub struct Dial {
    pub at: Pos2,
    pub lead: f64,
}

impl SpaceLab {
    // ---- clocks

    /// Seconds by which its clock is ahead of the one that is looked from, or of one
    /// far away. Nothing keeps time in a hole.
    pub(super) fn lead(&self, view: &View, i: usize) -> Option<f64> {
        let clocks = self.world.clocks();
        let by = view.by.map(|b| self.world.root(b));
        let hole = |i: usize| self.world.body(i).kind == Kind::Hole;
        if hole(i) || by == Some(i) {
            return None;
        }
        Some(clocks[i] - by.filter(|&b| !hole(b)).map_or(0.0, |b| clocks[b]))
    }

    /// A bar to the right for a clock that is ahead, and to the left for one behind.
    pub(super) fn draw_clocks(&self, painter: &Painter, rect: Rect, view: &View, dials: &[Dial]) {
        let most = dials.iter().map(|d| d.lead.abs()).fold(1e-12, f64::max);
        let (full, half) = (round_up(most), 30.0);
        for d in dials {
            let at = rect.min + d.at.to_vec2();
            let ink = theme::ink(if d.lead < 0.0 { theme::ACCELERATION } else { theme::VELOCITY });
            let font = eframe::egui::FontId::proportional(12.5);
            let text = painter.layout_no_wrap(ahead(d.lead), font, ink);
            let wide = text.size().x.max(2.0 * half) + 10.0;
            let box_ = Rect::from_center_size(at + Vec2::new(0.0, 14.0), Vec2::new(wide, 30.0));
            painter.rect_filled(box_, 6.0, theme::CARD.gamma_multiply(0.9));
            painter.galley(Pos2::new(at.x - 0.5 * text.size().x, at.y + 1.0), text, ink);
            let line = Pos2::new(at.x, at.y + 22.0);
            let pale = Stroke::new(3.0, theme::SOFT_INK.gamma_multiply(0.25));
            painter.line_segment([line - Vec2::X * half, line + Vec2::X * half], pale);
            let end = line + Vec2::X * (half * (d.lead / full) as f32);
            painter.line_segment([line, end], Stroke::new(5.0, ink));
            painter.line_segment([line - Vec2::Y * 4.0, line + Vec2::Y * 4.0], Stroke::new(1.2, theme::INK));
        }
        let whose = view.by.map(|b| self.world.root(b)).map_or("one far away", |b| &self.things[b].name);
        let mut lines = vec![format!("Clocks, against that of {whose}: + is ahead, − is behind.")];
        if view.by.is_some_and(|b| self.world.body(self.world.root(b)).kind == Kind::Planet) {
            lines.push("A planet's clock lies on its ground.".into());
        }
        card(painter, rect, lines, |i| if i == 0 { theme::INK } else { theme::SOFT_INK });
    }

    // ---- light

    fn aside(&self, l: &Light) -> V3 {
        self.setup.normal().cross(l.way).normalize_or(l.way.any_orthonormal_vector())
    }

    /// Metres along a light that can be seen.
    fn span(&self, view: &View, l: &Light) -> f64 {
        let from = self.origin(view.by) + view.camera.centre;
        2.0 * view.camera.distance * view.camera.lens + (l.at - from).length()
    }

    /// The star is so far away that its light comes in straight.
    pub(super) fn ray(&self, l: &Light, off: f64, span: f64) -> Ray {
        let far = |i: usize| (self.world.place(i).at - l.at).length();
        let far = 1e3 * self.world.ids().map(far).fold(span, f64::max);
        self.world.light(l.at + self.aside(l) * off, l.way, [far, far], self.part)
    }

    /// Where the tip of its arrow is.
    fn aim(&self, l: &Light) -> V3 {
        l.at + l.way * (0.22 * self.pace().reach)
    }

    /// A light under a point of the view, and whether that is its tip.
    pub(super) fn light_under(&self, view: &View, p: Pos2) -> Option<(usize, bool)> {
        let from = self.origin(view.by);
        let near = |r: V3| {
            let (q, _) = view.camera.to_screen(r - from)?;
            Some(Pos2::new(q[0] as f32, q[1] as f32).distance(p) < 18.0)
        };
        let tip = view.light.filter(|&i| i < self.lights.len());
        if let Some(i) = tip
            && near(self.aim(&self.lights[i])) == Some(true)
        {
            return Some((i, true));
        }
        (0..self.lights.len()).find(|&i| near(self.lights[i].at) == Some(true)).map(|i| (i, false))
    }

    /// Put its middle there, or its tip.
    pub(super) fn move_light(&mut self, i: usize, to: V3, tip: bool) {
        let l = &mut self.lights[i];
        if tip {
            l.way = (to - l.at).normalize_or(l.way);
        } else {
            l.at = to;
        }
        self.light_changed();
    }

    pub(super) fn light_changed(&mut self) {
        self.found = self.nothing_found(true);
        self.measure_light();
    }

    pub(super) fn place_light(&mut self, at: [f64; 2]) -> Edit {
        let shared = self.view.clone();
        let mut view = shared.borrow_mut();
        let Some(r) = self.pointed(&view, at) else { return Edit::None };
        // Across the view, in the plane in which things move.
        let right = view.camera.right();
        let n = self.setup.normal();
        let way = (right - n * n.dot(right)).normalize_or(V3::X);
        let wide = 0.5 * self.pace().reach;
        self.lights.push(Light { at: r + self.origin(view.by), way, wide });
        (view.picked, view.joint, view.light) = (None, None, Some(self.lights.len() - 1));
        drop(view);
        self.light_changed();
        Edit::New
    }

    pub(super) fn light_controls(&mut self, ui: &mut Ui, which: usize) -> Edit {
        let mut edit = Edit::None;
        ui.separator();
        ui.strong("Starlight");
        let wide = self.lights[which].wide;
        let row = Number {
            name: "Width",
            hint: "Width: drag sideways, or tap to type",
            family: &LENGTH,
            limits: [1e-3, 1e15],
            pace: 0.01 * wide,
            told: false,
        };
        if let Some((wide, e)) = ui.push_id(("light", which), |ui| row.field(ui, wide)).inner {
            self.lights[which].wide = wide;
            self.light_changed();
            return e;
        }
        if icons::button(ui, Icon::Details, "All that it is, to change").clicked() {
            self.view.borrow_mut().details = true;
        }
        if icons::button(ui, Icon::Bin, "Remove").clicked() {
            self.lights.remove(which);
            self.view.borrow_mut().light = None;
            self.light_changed();
            edit = Edit::New;
        }
        edit
    }

    /// Every light, bent as much larger as it takes to see it.
    pub(super) fn draw_lights(&self, p: &mut Picture, view: &View, from: V3) -> Vec<String> {
        let mut out = vec![];
        for (which, l) in self.lights.iter().enumerate() {
            let span = self.span(view, l);
            let rays: Vec<(f64, Ray)> = (0..RAYS)
                .map(|k| l.wide * (f64::from(k) / f64::from(RAYS - 1) - 0.5))
                .map(|off| (off, self.ray(l, off, span)))
                .collect();
            let bends =
                rays.iter().filter(|r| r.1.end == End::Away).map(|r| r.1.turned()).fold(0.0, f64::max);
            // 1, 2 or 5 with zeros.
            let larger =
                if bends > 0.5 * SHOWN || bends <= 0.0 { 1.0 } else { round_up(0.4 * SHOWN / bends) };
            let larger = if larger > 1e9 { 1.0 } else { larger };
            let picked = view.light == Some(which);
            for (k, (off, ray)) in rays.iter().enumerate() {
                let through = l.at + self.aside(l) * *off;
                let place = |at: V3| {
                    let along = l.way * (at - through).dot(l.way);
                    through + along + (at - through - along) * larger - from
                };
                let line: Vec<V3> = ray
                    .marks
                    .windows(2)
                    .filter(|m| m.iter().any(|m| (m.at - through).dot(l.way).abs() < span))
                    .flat_map(|m| {
                        // Long steps far out end where the picture does.
                        let cut = |a: V3, b: V3| {
                            let (s, t) = ((a - through).dot(l.way), (b - through).dot(l.way));
                            let to = s.clamp(-span, span);
                            if s == t { a } else { a + (b - a) * ((to - s) / (t - s)) }
                        };
                        [cut(m[0].at, m[1].at), cut(m[1].at, m[0].at)]
                    })
                    .map(place)
                    .collect();
                let middle = k as i32 == RAYS / 2;
                let ink = if middle { LIGHT } else { LIGHT.gamma_multiply(0.55) };
                p.path(&line, if middle { 2.6 } else { 1.6 }, ink);
                if !middle {
                    continue;
                }
                let text = match ray.end {
                    End::Away => {
                        // Back along the way it comes in, to where the star seems to be.
                        if let [.., a, b] = line[..]
                            && larger * ray.turned() > 0.02
                            && ray.turned() < 1.0
                        {
                            let back = (a - b).normalize_or(-l.way);
                            let step = 0.02 * span;
                            let dash = |k: i32| {
                                let at = b + back * (step * f64::from(2 * k));
                                [at, at + back * step]
                            };
                            let soft = blend(theme::SOFT_INK, theme::ink(theme::PAPER), 0.35);
                            (0..50).for_each(|k| p.path(&dash(k), 1.3, soft));
                        }
                        format!("The middle ray turns by {}.", angle(ray.turned()))
                    }
                    End::On(i) => format!("The middle ray ends on {}.", self.things[i].name),
                    End::Into(i) => format!("The middle ray falls into {}.", self.things[i].name),
                };
                if picked || self.setup.example.is_some_and(|x| x.name == STARLIGHT.name) || out.is_empty() {
                    out = vec![text];
                    if let (End::Away, Some((i, near))) = (ray.end, ray.nearest)
                        && ray.turned() * ARC > 1e-6
                    {
                        out.push(format!(
                            "Closest to {}: {} from its middle.",
                            self.things[i].name,
                            length(near)
                        ));
                        let seen = |m: &&fs_space::Mark| (m.at - through).dot(l.way).abs() < span;
                        let mut seen = ray.marks.iter().filter(seen);
                        if let (Some(a), Some(b)) = (seen.next(), seen.next_back()) {
                            let late = (b.behind - a.behind) / NATURE.c;
                            out.push(format!(
                                "It comes {} late through this picture.",
                                ahead(late).trim_start_matches('+')
                            ));
                        }
                        if ray.rough > 1e-3 {
                            out.push("So close to more than one, this is only rough.".into());
                        }
                    }
                    if larger > 1.0 {
                        out.push(format!("All bends are drawn {} times too large.", many(larger)));
                        out.push("Dashed: where the star seems to be.".into());
                    }
                }
            }
            p.near = 0.02 * view.camera.distance;
            let size = 7.0 / view.camera.points(view.camera.distance);
            p.disc(l.at - from, 1.5 * size, theme::CARD);
            p.disc(l.at - from, size, if picked { theme::GREEN } else { LIGHT });
            if picked {
                p.arrow(l.at - from, self.aim(l) - from, 3.2, theme::GREEN);
            }
            p.near = 0.0;
        }
        out
    }

    pub(super) fn measure_light(&mut self) {
        if self.setup.example.is_none_or(|x| x.name != STARLIGHT.name) {
            return;
        }
        let Some(l) = self.lights.first() else { return };
        let ray = self.ray(l, 0.0, self.setup.reach);
        self.found.values = if ray.end == End::Away { vec![ray.turned() * ARC] } else { vec![] };
    }

    // ---- an oval that turns

    /// Where the closest point of the oval lies on which these two are, as a vector as
    /// long as the oval is stretched, and half its length.
    fn oval(&self, r: V3, v: V3) -> (V3, f64) {
        let all = NATURE.g * (self.world.body(0).mass + self.world.body(1).mass);
        let e = v.cross(r.cross(v)) / all - r.normalize();
        (e, 1.0 / (2.0 / r.length() - v.length_squared() / all))
    }

    /// Each time round, when it is closest: how far that point has turned.
    pub(super) fn measure_oval(&mut self, from: [V3; 2], to: [V3; 2]) {
        let (a, b) = (from[0].dot(from[1]), to[0].dot(to[1]));
        if !(a < 0.0 && b >= 0.0) {
            return;
        }
        let part = a / (a - b);
        let way = |x: [V3; 2]| self.oval(x[0], x[1]).0.normalize();
        // It wobbles a little within each round, so it is taken at that very moment.
        let now = way(from) * (1.0 - part) + way(to) * part;
        let time = self.time() - (1.0 - part) * self.world.step_size();
        let Some([first, up]) = self.found.start else {
            (self.found.start, self.found.last) = (Some([now, from[0].cross(from[1]).normalize()]), time);
            return;
        };
        self.found.turned = atan2(first.cross(now).dot(up), first.dot(now));
        self.found.values = vec![self.found.turned * ARC * CENTURY / (time - self.found.last)];
    }

    /// The oval of the first round, and how it has turned since, much larger.
    pub(super) fn draw_oval(&self, p: &mut Picture, from: V3) -> Vec<String> {
        let (Some(example), Some([first, up])) = (self.setup.example, self.found.start) else {
            return vec![];
        };
        if example.name != OVAL.name || !(self.world.here(0) && self.world.here(1)) {
            return vec![];
        }
        let v = self.world.velocities();
        let (e, a) = self.oval(self.world.place(1).at - self.world.place(0).at, v[1] - v[0]);
        let (e, sun) = (e.length(), self.world.place(0).at - from);
        if e >= 1.0 || a <= 0.0 {
            return vec![];
        }
        let turn = self.found.turned * LARGER;
        let oval = |turn: f64| -> Vec<V3> {
            let x = first * cos(turn) + up.cross(first) * sin(turn);
            let y = up.cross(x);
            let one = |k: i32| {
                let t = TAU * f64::from(k) / 96.0;
                sun + x * (a * (cos(t) - e)) + y * (a * (1.0 - e * e).sqrt() * sin(t))
            };
            (0..=96).map(one).collect()
        };
        let green = theme::ink(theme::VELOCITY);
        let line = oval(turn);
        p.path(&[sun, line[0]], 2.2, green);
        p.path(&line, 1.6, green.gamma_multiply(0.8));
        p.path(&[sun, oval(0.0)[0]], 1.6, theme::SOFT_INK);
        p.words(line[0], -16.0, "Closest point", green);
        vec![
            format!("The closest point has turned by {}.", angle(self.found.turned.abs())),
            format!("Green: the oval, with that turn drawn {} times too large.", many(LARGER)),
        ]
    }

    /// How much more than the first the clock of what is asked for counts, in
    /// millionths of a second a day.
    pub(super) fn measure_clocks(&mut self) {
        let Some(i) = self.asked() else { return };
        let time = self.time() - self.found.thrown;
        if time > 0.0 {
            let lead = self.clock_lead(i) - self.found.lead;
            self.found.values = vec![lead / time * 86_400.0 * 1e6];
        }
    }

    pub(super) fn clock_lead(&self, i: usize) -> f64 {
        self.world.clocks()[i] - self.world.clocks()[0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_numbers_can_be_read() {
        assert_eq!([38.4e-6, -2.4e-9, 0.0, 1.5].map(ahead), ["+38.4 µs", "−2.40 ns", "same time", "+1.50 s"]);
        assert_eq!(angle(8.49e-6), "1.75 seconds of arc");
        assert_eq!((angle(0.5), many(20_000.0)), ("28.6°".into(), "20 000".into()));
    }
}
