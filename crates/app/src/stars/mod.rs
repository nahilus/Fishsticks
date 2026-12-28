//! Astronomy as labs: the Moon and the Sun in our sky, what starlight tells, how
//! stars live and die, galaxies, and space that grows. See docs/engine/stars.md.

mod cloud;
mod collapse;
mod expanding;
mod far;
mod galaxy;
mod globe;
mod light;
mod lives;
mod moon;
mod seasons;
mod star;
mod tides;
mod wink;

use crate::modern::{BAD, BLUE, GOOD, HALF, HIGH, Hand, SUN, arrow, big, choose, either, new_row_if_narrow};
use crate::optics::colour::{mixed, shown};
use crate::optics::{CHALK, FAINT, Paper, dashes, handle, words};
use eframe::egui::{Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use fs_core::math::{TAU, cos, exp, ln, sin};
use fs_core::{Random, V3, v3};

pub use cloud::cloud;
pub use collapse::collapse;
pub use expanding::expanding;
pub use far::far;
pub use galaxy::galaxy;
pub use light::light;
pub use lives::lives;
pub use moon::moon;
pub use seasons::seasons;
pub use star::star;
pub use tides::tides;
pub use wink::wink;

/// The colour that an eye sees in something so hot, at full brightness.
fn tint(heat: f64) -> [f64; 3] {
    let most = fs_quantum::glow::glow(5e-7, heat);
    let all = mixed(|w| fs_quantum::glow::glow(w, heat) / most);
    let top = all.iter().copied().fold(1e-300, f64::max);
    all.map(|x| x / top)
}

fn glow(heat: f64) -> Color32 {
    shown(tint(heat), 1.0)
}

/// A star as an eye would see it, with a little light around it.
fn shine(painter: &Painter, at: Pos2, radius: f32, heat: f64) {
    let tint = tint(heat);
    let ink = shown(tint, 1.0);
    let wide = radius + (0.35 * radius).clamp(2.0, 26.0);
    halo(painter, at, radius * 0.9, wide, ink.gamma_multiply(0.45));
    disc(painter, at, radius, |x| {
        let edge = 1.0 - (1.0 - x * x).max(0.0).sqrt();
        shown(tint.map(|c| c + (1.0 - c) * 0.35 * (1.0 - x)), 1.0 - 0.55 * edge)
    });
}

/// Light that fades from one circle to a wider one.
fn halo(painter: &Painter, at: Pos2, from: f32, to: f32, ink: Color32) {
    const N: u32 = 48;
    let mut mesh = Mesh::default();
    for i in 0..=N {
        let way = Vec2::angled(std::f32::consts::TAU * i as f32 / N as f32);
        for k in 0..5 {
            let part = k as f32 / 4.0;
            let fade = (1.0 - part) * (1.0 - part);
            mesh.colored_vertex(at + way * (from + (to - from) * part), ink.gamma_multiply(fade));
            if i > 0 && k > 0 {
                let j = 5 * i + k;
                mesh.add_triangle(j, j - 1, j - 5);
                mesh.add_triangle(j - 1, j - 5, j - 6);
            }
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// A round thing whose colour depends on how far out one looks, from 0 to 1.
fn disc(painter: &Painter, at: Pos2, radius: f32, ink: impl Fn(f64) -> Color32) {
    if radius < 1.6 {
        painter.circle_filled(at, radius.max(0.8), ink(0.0));
        return;
    }
    let (n, rings) = (if radius > 40.0 { 96 } else { 32 }, if radius > 40.0 { 24 } else { 8 });
    let mut mesh = Mesh::default();
    mesh.colored_vertex(at, ink(0.0));
    for k in 1..=rings {
        let part = f64::from(k) / f64::from(rings);
        let tint = ink(part);
        for i in 0..n {
            let way = Vec2::angled(std::f32::consts::TAU * i as f32 / n as f32);
            mesh.colored_vertex(at + way * radius * part as f32, tint);
            let (a, b) = (1 + (k - 1) * n + i, 1 + (k - 1) * n + (i + 1) % n);
            if k == 1 {
                mesh.add_triangle(0, a, b);
            } else {
                mesh.add_triangle(a, b, a - n);
                mesh.add_triangle(b, a - n, b - n);
            }
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// Stars far behind everything, always the same.
fn backdrop(painter: &Painter, room: Rect, count: usize) {
    let mut dice = Random::new(1610);
    for _ in 0..count {
        let at = room.lerp_inside(Vec2::new(dice.range(0.0, 1.0) as f32, dice.range(0.0, 1.0) as f32));
        let bright = dice.range(0.05, 0.4) as f32;
        painter.circle_filled(at, 0.9, CHALK.gamma_multiply(bright));
    }
}

/// One axis of a chart: its values at both ends, and whether each step multiplies.
#[derive(Clone, Copy)]
struct Axis {
    ends: [f64; 2],
    times: bool,
}

impl Axis {
    const fn plain(a: f64, b: f64) -> Self {
        Self { ends: [a, b], times: false }
    }

    const fn times(a: f64, b: f64) -> Self {
        Self { ends: [a, b], times: true }
    }

    fn part(self, x: f64) -> f64 {
        let [a, b] = self.ends;
        if self.times { ln(x / a) / ln(b / a) } else { (x - a) / (b - a) }
    }

    fn value(self, part: f64) -> f64 {
        let [a, b] = self.ends;
        if self.times { a * exp(ln(b / a) * part) } else { a + (b - a) * part }
    }
}

/// A chart in the drawing: left, right, foot and top.
#[derive(Clone, Copy)]
struct Chart {
    room: [f64; 4],
    x: Axis,
    y: Axis,
}

impl Chart {
    /// A value, kept inside.
    fn spot(&self, x: f64, y: f64) -> V3 {
        let [left, right, foot, top] = self.room;
        let (a, b) = (self.x.part(x).clamp(0.0, 1.0), self.y.part(y).clamp(0.0, 1.0));
        v3(left + (right - left) * a, foot + (top - foot) * b, 0.0)
    }

    fn frame(&self, p: &Paper) -> Rect {
        let [left, right, foot, top] = self.room;
        Rect::from_two_pos(p.at(v3(left, foot, 0.0)), p.at(v3(right, top, 0.0)))
    }

    /// The value along x under a point on the screen.
    fn along(&self, p: &Paper, q: Pos2) -> f64 {
        let frame = self.frame(p);
        self.x.value(f64::from((q.x - frame.left()) / frame.width()).clamp(0.0, 1.0))
    }

    /// Two lines with marks and names. `x` and `y` are values to write down.
    fn axes(&self, p: &Paper, painter: &Painter, x: &[(f64, &str)], y: &[(f64, &str)], names: [&str; 2]) {
        let frame = self.frame(p);
        let line = Stroke::new(1.4, CHALK);
        painter.line_segment([frame.left_bottom(), frame.right_bottom()], line);
        painter.line_segment([frame.left_bottom(), frame.left_top()], line);
        let start = self.y.value(0.0);
        for (at, text) in x {
            let at = p.at(self.spot(*at, start));
            painter.line_segment([at, at + Vec2::new(0.0, 4.0)], Stroke::new(1.2, CHALK));
            words(painter, at + Vec2::new(0.0, 6.0), Align2::CENTER_TOP, *text, FAINT);
        }
        let start = self.x.value(0.0);
        for (at, text) in y {
            let at = p.at(self.spot(start, *at));
            painter.line_segment([at, at - Vec2::new(4.0, 0.0)], Stroke::new(1.2, CHALK));
            words(painter, at - Vec2::new(6.0, 0.0), Align2::RIGHT_CENTER, *text, FAINT);
        }
        let under = frame.center_bottom() + Vec2::new(0.0, 22.0 * crate::optics::letters(painter));
        words(painter, under, Align2::CENTER_TOP, names[0], FAINT);
        words(painter, frame.left_top() - Vec2::new(0.0, 5.0), Align2::LEFT_BOTTOM, names[1], FAINT);
    }
}

/// A large number in words.
fn many(x: f64) -> String {
    let (size, name) = match x.abs() {
        a if a >= 0.9995e12 => (1e12, " million million"),
        a if a >= 0.9995e9 => (1e9, " thousand million"),
        a if a >= 0.9995e6 => (1e6, " million"),
        _ => (1.0, ""),
    };
    let x = x / size;
    if size == 1.0 && x.abs() >= 1000.0 {
        let whole = (x / 10.0).round() as i64 * 10;
        // A thin gap between thousands, from 10 000 on.
        return if whole >= 10_000 {
            format!("{} {:03}", whole / 1000, whole % 1000)
        } else {
            whole.to_string()
        };
    }
    format!("{}{name}", crate::format::number(digits(x, 3)))
}

/// To so many digits.
fn digits(x: f64, count: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let power = fs_core::math::log10_floor(x.abs()) + 1 - count;
    let unit = fs_core::math::pow(10.0, f64::from(power.abs()));
    if power < 0 { (x * unit).round() / unit } else { (x / unit).round() * unit }
}

/// A length on the scale of cities and stars.
fn length(metres: f64) -> String {
    match metres / 1e3 {
        km if km < 1.0 => format!("{} m", many(metres)),
        km => format!("{} km", many(km)),
    }
}

fn round(angle: f64) -> V3 {
    v3(cos(angle), sin(angle), 0.0)
}

fn wrapped(angle: f64) -> f64 {
    angle.rem_euclid(TAU)
}

/// Words that go on in the next line where the room ends.
fn lines(painter: &Painter, at: Pos2, room: f32, text: impl Into<String>, ink: Color32) {
    let font = eframe::egui::FontId::proportional(13.0 * crate::optics::letters(painter));
    let text = painter.layout(text.into(), font, ink, room);
    painter.galley(at, text, ink);
}
