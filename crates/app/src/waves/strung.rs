//! A string that moves sideways, or the air in a pipe that moves along it.

use super::{label, pressure, slide, toggle};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::{format, theme};
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::math::{PI, exp};
use fs_core::{V3, v3};
use fs_laws::Verdict;
use fs_laws::waves::LineBooks;
use fs_waves::{Air, End, Line, Shake};

const CELLS: usize = 200;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// A soft spring stretched far beyond its own length, on ice. Its tension
    /// grows with its length, so the wave equation is exact for large swings too.
    String {
        /// How much heavier the second half is for its length.
        heavier: f64,
    },
    Pipe,
}

#[derive(Clone)]
pub struct Strung {
    kind: Kind,
    about: &'static str,
    line: Line,
    books: LineBooks,
    /// What the hand does, kept while no end is held by one.
    shake: Shake,
    held: Held,
    fresh: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Held {
    Nothing,
    End(usize),
    At(f64),
}

const TENSION: f64 = 1.6;
const WEIGHT: f64 = 0.1;
/// Radius of the pipe.
const BORE: f64 = 0.02;
/// Drag of the pipe's wall for each metre, so that the loudest tones stay finite.
const PIPE_LOSS: f64 = 200.0 * Air::USUAL.density * PI * BORE * BORE;

fn bump(x: f64, middle: f64, wide: f64) -> f64 {
    exp(-(x - middle) * (x - middle) / (2.0 * wide * wide))
}

impl Strung {
    fn new(kind: Kind, about: &'static str, ends: [End; 2], drag: f64, shake: Shake) -> Self {
        let line = Self::line(kind, ends, drag);
        Self { books: LineBooks::open(&line), kind, about, line, shake, held: Held::Nothing, fresh: false }
    }

    fn line(kind: Kind, [a, b]: [End; 2], drag: f64) -> Line {
        let line = match kind {
            Kind::String { heavier } => {
                let weight = move |x: f64| if x < 2.0 { WEIGHT } else { heavier * WEIGHT };
                Line::new(4.0, CELLS, 0.5, weight, |_| TENSION).stiffness(TENSION)
            }
            Kind::Pipe => {
                let (air, area) = (Air::USUAL, PI * BORE * BORE);
                Line::new(0.5, CELLS, 0.5, move |_| air.density * area, move |_| air.bulk * area)
            }
        };
        line.ends(a, b).drag(drag)
    }

    /// A bump that is already on its way to the right.
    fn with_pulse(mut self) -> Self {
        let v = (TENSION / WEIGHT).sqrt();
        let (size, at, wide) = (0.3, 0.8, 0.15);
        self.line.set_shape(
            |x| size * bump(x, at, wide),
            |x| v * size * (x - at) / (wide * wide) * bump(x, at, wide),
        );
        self.books = LineBooks::open(&self.line);
        self
    }

    pub fn pulse() -> Self {
        let about = "A long soft spring on ice, seen from above. The yellow piece shows what the string \
                     itself does. Pull the string, tap it to knock it, or tap an end to change it.";
        let shake = Shake { amplitude: 0.1, frequency: 1.0, begin: 0.0 };
        Self::new(Kind::String { heavier: 1.0 }, about, [End::Open, End::Fixed], 0.0, shake).with_pulse()
    }

    pub fn joined() -> Self {
        let about = "A light string joined to one four times as heavy. Watch the pulse at the joint. Pull \
                     or tap the string, or tap an end to change it.";
        let shake = Shake { amplitude: 0.1, frequency: 1.0, begin: 0.0 };
        Self::new(Kind::String { heavier: 4.0 }, about, [End::Open, End::Open], 0.0, shake).with_pulse()
    }

    pub fn harmonics() -> Self {
        let about = "A hand shakes the left end a little. At some frequencies the string answers with \
                     large, still loops. Tap an end to change it.";
        let shake = Shake { amplitude: 0.03, frequency: 1.0, begin: 0.0 };
        Self::new(Kind::String { heavier: 1.0 }, about, [End::Moved(shake), End::Fixed], 0.02, shake)
    }

    pub fn pipe() -> Self {
        let about = "Air in a pipe half a metre long. A loudspeaker closes the left end. The dots are air, \
                     drawn with their movement much enlarged. Tap an end to open or close it, or tap the \
                     air to knock it.";
        let shake = Shake { amplitude: 2e-6, frequency: 514.0, begin: 0.0 };
        Self::new(Kind::Pipe, about, [End::Moved(shake), End::Free], PIPE_LOSS, shake)
    }

    fn is_pipe(&self) -> bool {
        self.kind == Kind::Pipe
    }

    /// The middle of the string is the middle of the view.
    fn half(&self) -> f64 {
        self.line.length() / 2.0
    }

    fn changed(&mut self) {
        self.books = LineBooks::open(&self.line);
    }

    /// Fixed, free, going on for ever, moved by hand, and round again.
    fn turn_end(&mut self, side: usize) {
        let mut ends = self.line.both_ends();
        ends[side] = match ends[side] {
            End::Fixed => End::Free,
            End::Free => End::Open,
            End::Open => End::Moved(Shake { begin: self.line.time(), ..self.shake }),
            End::Moved(_) => End::Fixed,
        };
        self.line.set_ends(ends);
        self.changed();
    }

    fn end_icon(&self, side: usize) -> (Icon, &'static str) {
        match (self.line.both_ends()[side], self.is_pipe()) {
            (End::Fixed, false) => (Icon::HeldEnd, "Held still"),
            (End::Free, false) => (Icon::FreeEnd, "A ring on a smooth pole"),
            (End::Moved(_), false) => (Icon::HandEnd, "Shaken by hand"),
            (End::Open, false) => (Icon::OpenEnd, "Goes on for ever"),
            (End::Fixed, true) => (Icon::HeldEnd, "Closed"),
            (End::Free, true) => (Icon::FreeEnd, "Open to the room"),
            (End::Moved(_), true) => (Icon::HandEnd, "A loudspeaker"),
            (End::Open, true) => (Icon::OpenEnd, "Goes on for ever"),
        }
    }

    /// Pull one place aside and hold it there, until everything is at rest.
    fn pull(&mut self, at: f64, height: f64) {
        let [a, b] = self.line.both_ends().map(|e| e == End::Free);
        let (length, wide) = (self.line.length(), 0.12);
        let shape = move |x: f64| {
            // Straight to each end that is held, level to one that is free.
            let left = if a { 1.0 } else { x / at };
            let right = if b { 1.0 } else { (length - x) / (length - at) };
            // A finger is round, so the corner is too.
            let gap = (left - right).abs();
            let round = wide / at.min(length - at).max(wide);
            let cut = if gap < round { (round - gap) * (round - gap) / (4.0 * round) } else { 0.0 };
            left.min(right).min(1.0) - if a && b { 0.0 } else { cut }
        };
        self.line.set_shape(|x| height * shape(x), |_| 0.0);
        self.changed();
    }

    /// Tap it: a short push on a small part, on top of what it does now.
    fn knock(&mut self, at: f64) {
        let (speed, wide) = if self.is_pipe() { (0.08, 0.02) } else { (3.0, 0.12) };
        self.line.knock(|x| speed * bump(x, at, wide));
        self.changed();
    }
}

impl Lab for Strung {
    fn about(&self) -> &str {
        self.about
    }
    fn step(&mut self) {
        self.line.step();
        self.books.enter(&self.line);
    }
    fn step_size(&self) -> f64 {
        self.line.step_size()
    }
    fn step_number(&self) -> u64 {
        self.line.step_number()
    }
    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }
    fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        self.books.check(&self.line, accuracy)
    }
    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let (kinetic, stored) = self.line.energy();
        let quarter = self.line.y_at(self.half() / 2.0);
        vec![
            ("One quarter along", quarter, "m"),
            ("Middle", self.line.y_at(self.half()), "m"),
            ("Kinetic energy", kinetic, "J"),
            ("Stored energy", stored, "J"),
        ]
    }
    fn view(&self) -> (V3, f64) {
        if self.is_pipe() { (V3::ZERO, 0.36) } else { (V3::ZERO, 2.8) }
    }
    fn speed(&self) -> f64 {
        if self.is_pipe() { 1.0 / 500.0 } else { 1.0 }
    }
    fn observer(&self) -> &str {
        if self.is_pipe() { "Pipe" } else { "Ice" }
    }

    fn draw(&mut self, painter: &Painter, _: Rect, camera: &Camera) {
        if self.is_pipe() { self.draw_pipe(painter, camera) } else { self.draw_string(painter, camera) }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let mut edit = Edit::None;
        ui.horizontal_wrapped(|ui| {
            for (side, name) in [(0, "Left"), (1, "Right")] {
                let (icon, what) = self.end_icon(side);
                if toggle(
                    ui,
                    icon,
                    &format!("{name} end: {}. Click to change it", what.to_lowercase()),
                    false,
                ) {
                    self.turn_end(side);
                    edit = Edit::New;
                }
            }
            if let Kind::String { heavier } = self.kind {
                let two = heavier != 1.0;
                if toggle(ui, Icon::Join, "Second half four times as heavy", two) {
                    self.kind = Kind::String { heavier: if two { 1.0 } else { 4.0 } };
                    let (old, drag) = (self.line.clone(), self.line.drag_per_length());
                    let mut line = Self::line(self.kind, old.both_ends(), drag);
                    // The same shape, at rest, with time going on.
                    line.set_time(old.step_number());
                    line.set_shape(|x| old.y_at(x), |_| 0.0);
                    self.line = line;
                    self.changed();
                    edit = Edit::New;
                }
            }
            let usual = if self.is_pipe() { PIPE_LOSS } else { 0.02 };
            let drag = self.line.drag_per_length() > 0.0;
            if toggle(ui, Icon::Wind, "Drag, which turns the wave into heat", drag) {
                self.line.set_drag(if drag { 0.0 } else { usual });
                self.changed();
                edit = Edit::New;
            }
            let ends = self.line.both_ends();
            if ends.iter().any(|e| matches!(e, End::Moved(_))) {
                let (mut f, range) =
                    (self.shake.frequency, if self.is_pipe() { 100.0..=1500.0 } else { 0.2..=3.0 });
                let slid = slide(ui, Icon::Frequency, "Frequency of the shaking", &mut f, range, "Hz");
                if slid != Edit::None {
                    let t = self.line.time();
                    self.shake = self.shake.tuned(f, t);
                    self.line.set_ends(
                        ends.map(|e| if let End::Moved(s) = e { End::Moved(s.tuned(f, t)) } else { e }),
                    );
                    self.changed();
                    edit = slid;
                }
            }
        });
        edit
    }

    fn touch(&mut self, t: Touch) -> Option<Edit> {
        let (half, x) = (self.half(), t.at.x + self.half());
        if t.phase == Phase::Down {
            self.fresh = true;
            let tall = if self.is_pipe() { BORE } else { 0.25 };
            let ends = [0.0, 2.0 * half].map(|e| (x - e).abs() < 2.0 * t.reach);
            let level = t.at.y.abs() < tall + t.reach;
            let on = x > 0.0 && x < 2.0 * half && (t.at.y - self.line.y_at(x)).abs() < 2.0 * t.reach;
            self.held = match ends {
                [true, _] if level => Held::End(0),
                [_, true] if level => Held::End(1),
                _ if on || (self.is_pipe() && level && x > 0.0 && x < 2.0 * half) => Held::At(x),
                _ => Held::Nothing,
            };
            return (self.held != Held::Nothing).then_some(Edit::None);
        }
        if t.phase == Phase::Move {
            let Held::At(_) = self.held else { return Some(Edit::None) };
            if self.is_pipe() {
                return Some(Edit::None);
            }
            self.pull(x.clamp(0.3, 2.0 * half - 0.3), t.at.y.clamp(-1.0, 1.0));
            return Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More });
        }
        match std::mem::replace(&mut self.held, Held::Nothing) {
            Held::End(side) if self.fresh => self.turn_end(side),
            Held::At(x) if self.fresh => self.knock(x),
            _ => return Some(Edit::None),
        }
        Some(Edit::New)
    }
}

// ---- pictures

impl Strung {
    fn draw_string(&self, painter: &Painter, camera: &Camera) {
        let (corner, half, line) = (painter.clip_rect().min, self.half(), &self.line);
        let scale = camera.scale as f32;
        let at = |x: f64, y: f64| {
            let p = camera.to_screen(v3(x - half, y, 0.0));
            corner + Vec2::new(p[0] as f32, p[1] as f32)
        };
        let soft = theme::SOFT_INK.gamma_multiply(0.3);
        painter.line_segment([at(-0.5, 0.0), at(2.0 * half + 0.5, 0.0)], Stroke::new(1.0, soft));
        for (side, sign) in [(0, -1.0), (1, 1.0)] {
            let (x, i) = (side as f64 * 2.0 * half, side * line.cells());
            self.draw_end(painter, side, |out, y| at(x + sign * out, y), line.y()[i], scale);
        }
        // Heavier pieces are drawn thicker.
        let thick = |cell: usize| (0.035 * (line.material(cell).0 / WEIGHT).sqrt()) as f32 * scale;
        let mut from = 0;
        for c in 1..=line.cells() {
            if c == line.cells() || line.material(c) != line.material(from) {
                let points: Vec<Pos2> = (from..=c).map(|i| at(line.x(i), line.y()[i])).collect();
                painter.add(Shape::line(points, Stroke::new(thick(from).max(2.0), theme::INK)));
                from = c;
            }
        }
        // One piece of the string, which only ever moves sideways.
        let (x, r) = (0.6 * half, 0.05 * scale);
        let mark = at(x, line.y_at(x));
        painter.circle(mark, r.max(4.0), theme::YELLOW, Stroke::new(1.5, theme::INK));
        let v = |c: usize| (line.material(c).1 / line.material(c).0).sqrt();
        let names =
            if line.uniform() { vec![(half, 0)] } else { vec![(half / 2.0, 0), (1.5 * half, CELLS - 1)] };
        for (x, c) in names {
            label(
                painter,
                at(x, -0.95),
                &format!("waves go {}", format::quantity(v(c), "m/s")),
                theme::SOFT_INK,
            );
        }
    }

    /// `place` takes metres outwards from the end, and across.
    fn draw_end(&self, painter: &Painter, side: usize, place: impl Fn(f64, f64) -> Pos2, y: f64, scale: f32) {
        let (ink, tall) = (Stroke::new(1.5, theme::INK), 0.25);
        let steel = Color32::from_rgb(0xA9, 0xB5, 0xAC);
        match self.line.both_ends()[side] {
            End::Fixed => {
                let post = Rect::from_two_pos(place(0.0, tall), place(0.14, -tall));
                painter.rect(post, 2.0, steel, ink, eframe::egui::StrokeKind::Middle);
            }
            End::Free => {
                painter.line_segment([place(0.0, 0.8), place(0.0, -0.8)], Stroke::new(0.03 * scale, steel));
                painter.circle_stroke(place(0.0, y), 0.06 * scale, Stroke::new(3.0, theme::INK));
            }
            End::Open => {
                for i in 0..5 {
                    let (a, b) = (f64::from(i) * 0.1, f64::from(i) * 0.1 + 0.06);
                    let pale = theme::INK.gamma_multiply(1.0 - 0.18 * i as f32);
                    let shift = if i == 0 { y } else { 0.0 };
                    painter.line_segment([place(a, shift), place(b, shift)], Stroke::new(3.0, pale));
                }
            }
            End::Moved(_) => {
                let hand = place(0.0, y);
                painter.circle(hand, 0.08 * scale, theme::GREEN, ink);
                for sign in [-1.0, 1.0] {
                    painter.arrow(place(0.18, 0.0), place(0.18, sign * 0.2) - place(0.18, 0.0), ink);
                }
            }
        }
    }

    fn draw_pipe(&self, painter: &Painter, camera: &Camera) {
        let (corner, half, line) = (painter.clip_rect().min, self.half(), &self.line);
        let at = |x: f64, y: f64| {
            let p = camera.to_screen(v3(x - half, y, 0.0));
            corner + Vec2::new(p[0] as f32, p[1] as f32)
        };
        // Tall enough to see the dots; the bore itself is narrower than waves.
        let tall = 2.5 * BORE;
        // Pressure is higher where the air has been squeezed: −B ∂s/∂x.
        let bulk = Air::USUAL.bulk;
        for i in (0..line.cells()).step_by(2) {
            let slope = (line.y()[i + 2] - line.y()[i]) / (2.0 * line.dx());
            let strip = Rect::from_two_pos(at(line.x(i), tall), at(line.x(i + 2) + 0.2 * line.dx(), -tall));
            painter.rect_filled(strip, 0.0, pressure(-bulk * slope / 12.0));
        }
        // Movement is microns, so it is enlarged. All dots by the same amount.
        let enlarge = 1500.0;
        let mut dots = fs_core::Random::new(17);
        for _ in 0..420 {
            let (x, y) = (dots.range(0.0, 2.0 * half), dots.range(-0.92, 0.92) * tall);
            let moved = (x + enlarge * line.y_at(x)).clamp(0.0, 2.0 * half);
            painter.circle_filled(at(moved, y), 1.8, theme::INK.gamma_multiply(0.55));
        }
        // One piece of air to follow.
        let x = 0.6 * half;
        let mark = at(x + enlarge * line.y_at(x), 0.0);
        painter.circle(mark, 6.0, theme::YELLOW, Stroke::new(1.5, theme::INK));
        let wall = Stroke::new(4.0, theme::INK);
        for side in [-1.0, 1.0] {
            painter.line_segment([at(0.0, side * tall), at(2.0 * half, side * tall)], wall);
        }
        for (side, x, out) in [(0, 0.0, -1.0), (1, 2.0 * half, 1.0)] {
            match line.both_ends()[side] {
                End::Fixed => {
                    painter.line_segment([at(x, tall), at(x, -tall)], Stroke::new(7.0, theme::INK));
                }
                End::Free => {}
                End::Open => {
                    for y in [-tall, tall] {
                        painter.add(Shape::dashed_line(&[at(x, y), at(x + out * 0.05, y)], wall, 5.0, 5.0));
                    }
                }
                End::Moved(_) => {
                    let i = side * line.cells();
                    let plate = x + enlarge * line.y()[i];
                    painter.line_segment(
                        [at(plate, 0.95 * tall), at(plate, -0.95 * tall)],
                        Stroke::new(6.0, theme::GREEN),
                    );
                    painter.line_segment([at(plate, 0.0), at(x + out * 0.03, 0.0)], wall);
                }
            }
        }
        let text = format!("movement drawn {} times larger", format::number(enlarge));
        label(painter, at(half, -1.5 * tall), &text, theme::SOFT_INK);
    }
}
