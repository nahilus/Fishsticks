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
    /// The student's own hand, at the left end of a rope.
    hand: Hand,
    /// How fast the air at the far end of the pipe has moved lately.
    loud: f64,
}

/// A hand that goes after the pointer, as smoothly as a hand does.
#[derive(Clone, Copy, Default, PartialEq)]
struct Hand {
    to: f64,
    y: f64,
    u: f64,
    /// Shakes in a second, once there have been some, and when the last one began.
    rate: Option<f64>,
    began: Option<f64>,
}

impl Hand {
    fn step(&mut self, h: f64, t: f64) {
        const QUICK: f64 = 35.0;
        let was = self.y;
        self.u += h * (QUICK * QUICK * (self.to - self.y) - 2.0 * QUICK * self.u);
        self.y += h * self.u;
        if was < 0.0 && self.y >= 0.0 {
            self.rate = self.began.map(|b| 1.0 / (t - b)).filter(|f| *f > 0.15);
            self.began = Some(t);
        }
    }

    fn at_rest(&self) -> bool {
        self.to == 0.0 && self.y.abs() < 1e-3 && self.u.abs() < 0.01
    }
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

/// How fast the air at the open end moves when the pipe sings, in m/s.
const LOUD: f64 = 0.05;
/// Length of the rope, of a cell of air, and the lengths a pipe can have.
const ROPE: f64 = 4.0;
const AIR_CELL: f64 = 2.5e-3;
const PIPE: [f64; 2] = [0.15, 0.8];
/// How far a hand goes to either side.
const ARM: f64 = 0.7;

fn bump(x: f64, middle: f64, wide: f64) -> f64 {
    exp(-(x - middle) * (x - middle) / (2.0 * wide * wide))
}

impl Strung {
    fn new(kind: Kind, about: &'static str, ends: [End; 2], drag: f64, shake: Shake) -> Self {
        let line = Self::line(kind, ends, drag, if kind == Kind::Pipe { 0.5 } else { ROPE });
        let hand = Hand::default();
        let books = LineBooks::open(&line);
        Self { books, kind, about, line, shake, held: Held::Nothing, fresh: false, hand, loud: 0.0 }
    }

    fn line(kind: Kind, [a, b]: [End; 2], drag: f64, length: f64) -> Line {
        let line = match kind {
            Kind::String { heavier } => {
                let weight = move |x: f64| if x < 2.0 { WEIGHT } else { heavier * WEIGHT };
                Line::new(length, CELLS, 0.5, weight, |_| TENSION).stiffness(TENSION)
            }
            Kind::Pipe => {
                let (air, area) = (Air::USUAL, PI * BORE * BORE);
                // An even number of cells, all of the same length, so that the
                // steps stay the same when the pipe is pulled out.
                let cells = 2 * (length / AIR_CELL / 2.0).round() as usize;
                let length = cells as f64 * AIR_CELL;
                Line::new(length, cells, 0.5, move |_| air.density * area, move |_| air.bulk * area)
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
        let about = "A springy rope on smooth ice, seen from above, tied to a post. Drag the green hand to \
                     flick it. The yellow piece shows what the rope itself does. Tap the post to change it.";
        let shake = Shake { amplitude: 0.1, frequency: 1.0, begin: 0.0 };
        Self::new(Kind::String { heavier: 1.0 }, about, [End::Open, End::Fixed], 0.0, shake).with_pulse()
    }

    pub fn joined() -> Self {
        let about = "A thin rope joined to a thick one, four times as heavy. Drag the green hand to flick \
                     it, and watch the pulse at the joint. Or tap the thick rope.";
        let shake = Shake { amplitude: 0.1, frequency: 1.0, begin: 0.0 };
        Self::new(Kind::String { heavier: 4.0 }, about, [End::Open, End::Open], 0.0, shake).with_pulse()
    }

    pub fn harmonics() -> Self {
        let about = "A skipping rope on ice, seen from above. A machine shakes the left end a little. Take over \
                     by dragging that end up and down. In the right rhythm the rope makes large, still loops.";
        let shake = Shake { amplitude: 0.03, frequency: 1.0, begin: 0.0 };
        Self::new(Kind::String { heavier: 1.0 }, about, [End::Moved(shake), End::Fixed], 0.02, shake)
    }

    pub fn pipe() -> Self {
        let about = "The inside of a trombone, straightened out. Lips buzz on the left, always at the same \
                     note. Pull the slide on the right to find the lengths that sing. The dots are air, drawn with \
                     their movement much enlarged. Tap the open end to close it.";
        let shake = Shake { amplitude: 2e-6, frequency: 343.0, begin: 0.0 };
        Self::new(Kind::Pipe, about, [End::Moved(shake), End::Free], PIPE_LOSS, shake)
    }

    fn is_pipe(&self) -> bool {
        self.kind == Kind::Pipe
    }

    fn half(&self) -> f64 {
        self.line.length() / 2.0
    }

    /// The place along it that is drawn at x = 0.
    fn middle(&self) -> f64 {
        if self.is_pipe() { PIPE[1] / 2.0 } else { ROPE / 2.0 }
    }

    /// Whether a hand holds this end of a rope, or is ready to.
    fn has_hand(&self, side: usize) -> bool {
        let end = self.line.both_ends()[side];
        !self.is_pipe() && side == 0 && matches!(end, End::Open | End::Led(_) | End::Moved(_))
    }

    /// Pull the slide: a longer or shorter pipe, with the same air moving in it.
    fn slide_to(&mut self, length: f64) {
        let old = self.line.clone();
        let mut line = Self::line(self.kind, old.both_ends(), old.drag_per_length(), length);
        if line.cells() == old.cells() {
            return;
        }
        let near = |x: f64| ((x / old.dx()).round() as usize).min(old.cells());
        line.set_time(old.step_number());
        line.set_shape(|x| old.y()[near(x)], |x| old.u(near(x)));
        self.line = line;
        self.changed();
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
            End::Moved(_) | End::Led(_) => End::Fixed,
        };
        self.line.set_ends(ends);
        self.changed();
    }

    fn end_icon(&self, side: usize) -> (Icon, &'static str) {
        let (icons, string, pipe) = match self.line.both_ends()[side] {
            End::Fixed => ([Icon::HeldEnd, Icon::HeldRight], "held still", "closed"),
            End::Free => ([Icon::FreeEnd, Icon::FreeRight], "a ring on a smooth pole", "open to the room"),
            End::Moved(_) | End::Led(_) => ([Icon::HandEnd, Icon::HandRight], "shaken", "a buzzing sound"),
            End::Open => ([Icon::OpenEnd, Icon::OpenRight], "goes on for ever", "goes on for ever"),
        };
        (icons[side], if self.is_pipe() { pipe } else { string })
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
        if let End::Led(_) = self.line.both_ends()[0] {
            self.hand.step(self.line.step_size(), self.line.time());
            if self.held != Held::End(0) && self.hand.at_rest() && self.line.drag_per_length() == 0.0 {
                // A hand that does nothing gives way, and what comes back to it
                // is gone. Otherwise old pulses would run about for ever.
                self.hand = Hand::default();
                self.line.set_ends([End::Open, self.line.both_ends()[1]]);
                self.changed();
            } else {
                self.line.follow([End::Led(self.hand.y), self.line.both_ends()[1]]);
            }
        }
        self.line.step();
        self.books.enter(&self.line);
        if self.is_pipe() {
            let fade = 1.0 - self.line.step_size() / 6e-3;
            self.loud = (self.loud * fade).max(self.line.u(self.line.cells()).abs());
        }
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
        if self.is_pipe() { (V3::ZERO, 0.56) } else { (V3::ZERO, 2.8) }
    }
    fn speed(&self) -> f64 {
        if self.is_pipe() { 1.0 / 500.0 } else { 1.0 }
    }
    fn observer(&self) -> &str {
        if self.is_pipe() { "Pipe" } else { "Ice" }
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let (x, y, words) = match (self.is_pipe(), self.line.drag_per_length() > 0.0) {
            (true, _) => (self.line.length(), 0.0, "Pull the slide in and out. Where does it sing?"),
            (_, true) => (
                0.0,
                self.line.y()[0],
                "Shake this end yourself, up and down. Find a rhythm that makes loops.",
            ),
            _ => (0.0, self.line.y()[0], "Flick this end up and back."),
        };
        Some((camera.to_screen(v3(x - self.middle(), y, 0.0)), words))
    }

    fn draw(&mut self, painter: &Painter, _: Rect, camera: &Camera) {
        if self.is_pipe() { self.draw_pipe(painter, camera) } else { self.draw_string(painter, camera) }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let mut edit = Edit::None;
        ui.horizontal_wrapped(|ui| {
            for (side, name) in [(0, "Left"), (1, "Right")] {
                let (icon, what) = self.end_icon(side);
                if toggle(ui, icon, &format!("{name} end: {}. Click to change it", what), false) {
                    self.turn_end(side);
                    edit = Edit::New;
                }
            }
            if let Kind::String { heavier } = self.kind {
                let two = heavier != 1.0;
                if toggle(ui, Icon::Join, "Second half four times as heavy", two) {
                    self.kind = Kind::String { heavier: if two { 1.0 } else { 4.0 } };
                    let (old, drag) = (self.line.clone(), self.line.drag_per_length());
                    let mut line = Self::line(self.kind, old.both_ends(), drag, ROPE);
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
            // In the loops scene the machine can always take over again.
            let shaken = |e: &End| matches!(e, End::Moved(_)) || (drag && matches!(e, End::Led(_)));
            if ends.iter().any(shaken) {
                let (mut f, range) =
                    (self.shake.frequency, if self.is_pipe() { 100.0..=1500.0 } else { 0.2..=3.0 });
                let slid = slide(ui, Icon::Frequency, "Frequency of the shaking", &mut f, range, "Hz");
                if slid != Edit::None {
                    let t = self.line.time();
                    self.shake = self.shake.tuned(f, t);
                    self.line.set_ends(ends.map(|e| match e {
                        End::Moved(s) => End::Moved(s.tuned(f, t)),
                        End::Led(_) => End::Moved(Shake { begin: t, ..self.shake }),
                        e => e,
                    }));
                    self.changed();
                    edit = slid;
                }
            }
        });
        edit
    }

    fn touch(&mut self, t: Touch) -> Option<Edit> {
        let (half, x) = (self.half(), t.at.x + self.middle());
        if t.phase == Phase::Down {
            self.fresh = true;
            let tall = if self.is_pipe() { BORE } else { 0.25 };
            let ends = [0.0, 2.0 * half].map(|e| (x - e).abs() < 2.0 * t.reach);
            let y = if self.has_hand(0) && x < half { self.line.y()[0] } else { 0.0 };
            let level = (t.at.y - y).abs() < tall + t.reach;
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
            let edit = if self.fresh { Edit::New } else { Edit::More };
            match self.held {
                Held::End(0) if self.has_hand(0) => {
                    if !matches!(self.line.both_ends()[0], End::Led(_)) {
                        let y = self.line.y()[0];
                        self.hand = Hand { y, ..Hand::default() };
                        self.line.set_ends([End::Led(y), self.line.both_ends()[1]]);
                        self.changed();
                    }
                    self.fresh = false;
                    self.hand.to = t.at.y.clamp(-ARM, ARM);
                    return Some(edit);
                }
                Held::End(1) if self.is_pipe() => {
                    self.fresh = false;
                    self.slide_to(x.clamp(PIPE[0], PIPE[1]));
                    return Some(edit);
                }
                Held::At(_) if !self.is_pipe() => {}
                _ => return Some(Edit::None),
            }
            self.pull(x.clamp(0.3, 2.0 * half - 0.3), t.at.y.clamp(-1.0, 1.0));
            return Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More });
        }
        match std::mem::replace(&mut self.held, Held::Nothing) {
            Held::End(0) if self.has_hand(0) => {
                self.hand.to = 0.0;
                return Some(if self.fresh { Edit::None } else { Edit::More });
            }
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
            let p = camera.to_screen(v3(x - self.middle(), y, 0.0));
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
        if let (End::Led(_), Some(rate)) = (line.both_ends()[0], self.hand.rate) {
            let text = format!("You shake it {rate:.1} times a second");
            label(painter, at(half, 0.95), &text, theme::INK);
        }
    }

    /// `place` takes metres outwards from the end, and across.
    fn draw_end(&self, painter: &Painter, side: usize, place: impl Fn(f64, f64) -> Pos2, y: f64, scale: f32) {
        let (ink, tall) = (Stroke::new(1.5, theme::INK), 0.25);
        let steel = Color32::from_rgb(0xA9, 0xB5, 0xAC);
        if self.has_hand(side) {
            // A fist, seen from above, with the arm it belongs to.
            let (hand, skin) = (place(0.02, y), theme::GREEN);
            painter.line_segment([hand, place(0.42, y * 0.5)], Stroke::new(0.1 * scale, skin));
            painter.circle(hand, 0.1 * scale, skin, ink);
            for sign in [-1.0, 1.0] {
                painter.arrow(place(0.0, y + sign * 0.16), Vec2::new(0.0, sign as f32 * -20.0), ink);
            }
            return;
        }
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
            End::Moved(_) | End::Led(_) => {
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
            let p = camera.to_screen(v3(x - self.middle(), y, 0.0));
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
                End::Moved(_) | End::Led(_) => {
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
        // The slide: a second tube over the first, with a bow to pull.
        let scale = camera.scale as f32;
        let (long, sleeve) = (line.length(), 1.22 * tall);
        for side in [-1.0, 1.0] {
            let brass = Stroke::new(5.0, theme::YELLOW);
            painter.line_segment([at(long - 0.13, side * sleeve), at(long, side * sleeve)], brass);
        }
        let grip = Rect::from_two_pos(at(long - 0.012, 1.7 * tall), at(long, sleeve));
        painter.rect(
            grip,
            3.0,
            theme::YELLOW,
            Stroke::new(1.5, theme::INK),
            eframe::egui::StrokeKind::Middle,
        );
        for way in [-1.0, 1.0] {
            let from = at(long - 0.006 + way * 0.012, 1.45 * tall);
            painter.arrow(from, Vec2::new(way as f32 * 18.0, 0.0), Stroke::new(2.0, theme::INK));
        }
        // Sound that comes out: more and stronger arcs when it is louder.
        let loud = (self.loud / LOUD).min(1.0) as f32;
        if line.both_ends()[1] == End::Free {
            for i in 1..=4u8 {
                let strong = (loud * 4.0 - f32::from(i) + 1.0).clamp(0.0, 1.0);
                let r = (0.02 + 0.018 * f32::from(i)) * scale;
                let arc = (-8..=8).map(|j| at(long, 0.0) + Vec2::angled(j as f32 * 0.11) * r).collect();
                painter.add(Shape::line(
                    arc,
                    Stroke::new(4.0, theme::GREEN.gamma_multiply(0.12 + 0.88 * strong)),
                ));
            }
        }
        let word = if loud > 0.6 {
            "It sings!"
        } else if loud > 0.25 {
            "Getting louder"
        } else {
            "Quiet"
        };
        let text = format!("{:.0} cm long. {word}", long * 100.0);
        label(painter, at(PIPE[1] / 2.0, -1.55 * tall), &text, theme::INK);
        let text = format!("movement drawn {} times larger", format::number(enlarge));
        label(painter, at(PIPE[1] / 2.0, -1.55 * tall) + Vec2::new(0.0, 17.0), &text, theme::SOFT_INK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_laws::State;

    fn drag(s: &mut Strung, way: impl Fn(f64) -> V3, seconds: f64) {
        let touch = |phase, at| Touch { phase, at, reach: 0.05 };
        s.touch(touch(Phase::Down, way(0.0)));
        // Sixty times a second, as a screen would tell it.
        let frames = (seconds * 60.0) as u32;
        for i in 1..=frames {
            s.touch(touch(Phase::Move, way(f64::from(i) / 60.0)));
            let steps = (s.speed() / 60.0 / s.step_size()).round() as u32;
            for _ in 0..steps {
                s.step();
                assert!(s.laws(1e-3).iter().all(|v| v.state() != State::Broken), "{:?}", s.laws(1e-3));
            }
        }
        s.touch(touch(Phase::Up, way(seconds)));
    }

    #[test]
    fn a_hand_in_the_right_rhythm_makes_loops() {
        let most = |rate: f64| {
            let mut s = Strung::harmonics();
            drag(&mut s, |t| v3(-2.0, 0.03 * fs_core::math::sin(fs_core::math::TAU * rate * t), 0.0), 12.0);
            s.line.y().iter().fold(0.0, |m: f64, y| m.max(y.abs()))
        };
        let (right, wrong) = (most(1.0), most(1.25));
        assert!(right > 3.0 * wrong, "{right} {wrong}");
    }

    #[test]
    fn a_flick_leaves_and_the_rope_comes_to_rest() {
        let mut s = Strung::pulse();
        s.line.set_shape(|_| 0.0, |_| 0.0);
        drag(&mut s, |t| v3(-2.0, 0.5 * fs_core::math::sin(fs_core::math::TAU * t).max(0.0), 0.0), 0.5);
        assert!(s.line.energy().0 > 1e-3);
        (0..4000).for_each(|_| s.step());
        let (k, u) = s.line.energy();
        assert!(k + u < 1e-6, "{k} {u}");
    }

    #[test]
    fn the_pipe_sings_at_one_and_three_quarters_of_a_quarter_wave() {
        let loud = |length: f64| {
            let mut s = Strung::pipe();
            drag(&mut s, |t| v3(0.1 + (length - 0.5) * (t / 0.5).min(1.0), 0.0, 0.0), 1.0);
            (0..12_000).for_each(|_| s.step());
            println!("{length} {}", s.loud);
            s.loud
        };
        let (quarter, half, three) = (loud(0.25), loud(0.5), loud(0.75));
        assert!(quarter > 4.0 * half && three > 4.0 * half, "{quarter} {half} {three}");
        assert!(quarter > 0.8 * LOUD && half < 0.25 * LOUD, "{quarter} {half} {three}");
    }
}
