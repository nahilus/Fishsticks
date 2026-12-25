//! Model towers on a table that shakes. Each has a rhythm of its own, and only
//! the one that is shaken in its rhythm sways far.

use super::{label, slide, worst};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::{format, theme};
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2};
use fs_core::math::{TAU, sin};
use fs_core::{V3, v3};
use fs_laws::Verdict;
use fs_laws::waves::{check_driven, resonance, steady_amplitude};
use fs_waves::Driven;

const COUNT: usize = 5;
/// Height, and how often each sways in a second if left alone.
const TOWERS: [(f64, f64); COUNT] = [(1.75, 0.5), (1.4, 0.75), (1.1, 1.0), (0.8, 1.5), (0.55, 2.0)];
const APART: f64 = 0.85;
const WIDE: f64 = 0.3;
const MASS: f64 = 1.0;
/// How far the table goes to either side.
const SHAKE: f64 = 0.04;
const STEP: f64 = 2.5e-3;
/// How far a tower can be pulled aside.
const FAR: f64 = 0.45;

#[derive(Clone)]
pub struct Row {
    /// The top of each tower, relative to the table. The table speeds up and
    /// slows down, so relative to it a force pushes each tower.
    now: Vec<Driven>,
    /// As they were after the last change by hand.
    start: Vec<Driven>,
    held: Option<usize>,
    /// The drag has not changed anything yet.
    fresh: bool,
}

/// The force for each kilogram that the table's own motion seems to make.
fn push(frequency: f64) -> f64 {
    MASS * SHAKE * TAU * frequency * TAU * frequency
}

impl Row {
    pub fn new() -> Self {
        let one = |(_, own): (f64, f64)| {
            let w = TAU * own;
            Driven::new(MASS, MASS * w * w, 0.15 * MASS * w, push(1.0), 1.0, STEP)
        };
        let now: Vec<Driven> = TOWERS.into_iter().map(one).collect();
        Self { start: now.clone(), now, held: None, fresh: false }
    }

    fn x(i: usize) -> f64 {
        (i as f64 - (COUNT - 1) as f64 / 2.0) * APART
    }

    /// Where the table is in the room.
    fn table(&self) -> f64 {
        let d = &self.now[0];
        SHAKE * sin(d.turned(d.time()))
    }

    fn shake(&mut self, frequency: f64) {
        self.now.iter_mut().for_each(|d| d.tune(frequency, push(frequency)));
        self.start = self.now.clone();
    }
}

impl Lab for Row {
    fn about(&self) -> &str {
        "Model towers on a table that shakes, as in an earthquake. Pull one aside and let go to see how it \
         sways by itself. Tap one to shake the table in its rhythm. The green marks show how far each will go."
    }
    fn step(&mut self) {
        self.now.iter_mut().for_each(Driven::step);
        if let Some(i) = self.held {
            // A hand holds it where it is.
            let x = self.start[i].x();
            self.now[i].place(x);
        }
    }
    fn step_size(&self) -> f64 {
        STEP
    }
    fn step_number(&self) -> u64 {
        self.now[0].step_number()
    }
    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }
    fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        let each = self.start.iter().zip(&self.now).enumerate().filter(|e| Some(e.0) != self.held);
        worst(each.flat_map(|(_, (a, b))| check_driven(a, b, accuracy)))
    }
    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Tallest tower", self.now[0].x(), "m"),
            ("Middle tower", self.now[COUNT / 2].x(), "m"),
            ("Lowest tower", self.now[COUNT - 1].x(), "m"),
        ]
    }
    fn view(&self) -> (V3, f64) {
        (v3(0.0, 0.8, 0.0), 2.7)
    }
    fn observer(&self) -> &str {
        "Room"
    }
    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = v3(Row::x(3) + self.table() + self.now[3].x(), TOWERS[3].0, 0.0);
        Some((
            camera.to_screen(at),
            "Pull me aside and let go. Or tap a tower to shake the table in its rhythm.",
        ))
    }

    fn draw(&mut self, painter: &Painter, _: Rect, camera: &Camera) {
        let (corner, table) = (painter.clip_rect().min, self.table());
        let at = |x: f64, y: f64| {
            let p = camera.to_screen(v3(x, y, 0.0));
            corner + Vec2::new(p[0] as f32, p[1] as f32)
        };
        let far = Row::x(COUNT - 1) + 0.45;
        let ink = Stroke::new(1.5, theme::INK);
        let top = Rect::from_two_pos(at(table - far, 0.0), at(table + far, -0.09));
        painter.rect(top, 4.0, theme::YELLOW, ink, StrokeKind::Inside);
        // Two arrows say that the table goes to and fro, not the towers.
        for way in [-1.0, 1.0] {
            let from = at(way * (far + 0.06), -0.045);
            painter.arrow(from, Vec2::new(way as f32 * 16.0, 0.0), Stroke::new(2.0, theme::SOFT_INK));
        }
        let shaken = self.now[0].frequency;
        let text = match (shaken * 100.0).round() / 100.0 {
            1.0 => "The table shakes once a second".to_owned(),
            2.0 => "The table shakes twice a second".to_owned(),
            f => format!("The table shakes {} times a second", format::number(f)),
        };
        label(painter, at(0.0, -0.16) + Vec2::new(0.0, 38.0), &text, theme::INK);
        for (i, (d, (high, own))) in self.now.iter().zip(TOWERS).enumerate() {
            let foot = Row::x(i) + table;
            // Bent as a beam that is held at its foot.
            let bend = |part: f64| d.x() * part * part * (3.0 - part) / 2.0;
            let side = |way: f64| (0..=12).map(move |j| (way, f64::from(j) / 12.0));
            let place = |(way, part): (f64, f64)| at(foot + bend(part) + way * WIDE / 2.0, high * part);
            let near = (own / shaken - 1.0).abs() < 0.12;
            let wall =
                if near { Color32::from_rgb(0xF2, 0xA0, 0x7B) } else { Color32::from_rgb(0xCF, 0xDD, 0xE3) };
            let (left, right): (Vec<Pos2>, Vec<Pos2>) =
                (side(-1.0).map(place).collect(), side(1.0).map(place).collect());
            for (l, r) in left.windows(2).zip(right.windows(2)) {
                painter.add(Shape::convex_polygon(
                    vec![l[0], l[1], r[1], r[0]],
                    wall,
                    Stroke::new(0.6, wall),
                ));
            }
            // A row of windows on each floor.
            let floors = (high / 0.16) as i32;
            for f in 0..floors {
                let part = (f64::from(f) + 0.5) / f64::from(floors);
                for w in [-0.5, 0.0, 0.5] {
                    let size = Vec2::new(0.045, 0.06) * camera.scale as f32;
                    painter.rect_filled(Rect::from_center_size(place((w, part)), size), 1.0, theme::CARD);
                }
            }
            let outline = left.iter().chain(right.iter().rev()).copied().collect();
            painter.add(Shape::closed_line(outline, ink));
            // How far the equation says it will go once the shaking has lasted.
            let reach = steady_amplitude(d);
            for way in [-1.0, 1.0] {
                let x = foot + way * (WIDE / 2.0 + reach);
                painter
                    .line_segment([at(x, high - 0.05), at(x, high + 0.07)], Stroke::new(3.0, theme::GREEN));
            }
            let foot = at(Row::x(i), -0.16);
            label(painter, foot, &own.to_string(), theme::INK);
            label(painter, foot + Vec2::new(0.0, 15.0), "a second", theme::SOFT_INK);
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let mut f = self.now[0].frequency;
        let edit = ui.horizontal(|ui| {
            slide(ui, Icon::Frequency, "How often the table shakes", &mut f, 0.3..=2.5, "Hz")
        });
        if edit.inner != Edit::None {
            self.shake(f);
        }
        edit.inner
    }

    fn touch(&mut self, t: Touch) -> Option<Edit> {
        let foot = |i: usize| Row::x(i) + self.table();
        if t.phase == Phase::Down {
            let on = |&i: &usize| {
                let (high, half) = (TOWERS[i].0, WIDE / 2.0 + t.reach);
                let part = (t.at.y / high).clamp(0.0, 1.0);
                let bent = self.now[i].x() * part * part * (3.0 - part) / 2.0;
                t.at.y > 0.0 && t.at.y < high + t.reach && (t.at.x - foot(i) - bent).abs() < half
            };
            self.held = (0..COUNT).find(on);
            self.fresh = true;
            self.start = self.now.clone();
            return self.held.map(|_| Edit::More);
        }
        let i = self.held?;
        if t.phase == Phase::Up {
            self.held = None;
            self.start = self.now.clone();
            if !self.fresh {
                return Some(Edit::More);
            }
            let d = &self.now[i];
            self.shake(resonance(d.mass, d.k, d.b).unwrap_or(TOWERS[i].1));
            return Some(Edit::New);
        }
        let x = (t.at.x - foot(i)).clamp(-FAR, FAR);
        self.now[i].place(x);
        self.start = self.now.clone();
        Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_laws::waves::steady;

    #[test]
    fn the_towers_come_to_reach_their_marks() {
        let mut r = Row::new();
        (0..14_000).for_each(|_| r.step());
        for d in &r.now {
            assert!((d.x() - steady(d, d.time()).0).abs() < 0.01 * steady_amplitude(d));
        }
    }

    #[test]
    fn a_tap_shakes_the_table_in_the_towers_own_rhythm() {
        let mut r = Row::new();
        (0..333).for_each(|_| r.step());
        let was = r.table();
        for phase in [Phase::Down, Phase::Up] {
            let at = v3(Row::x(4), 0.2, 0.0);
            r.touch(Touch { phase, at, reach: 0.05 });
        }
        assert!((r.now[0].frequency - 2.0).abs() < 0.02 && (r.table() - was).abs() < 1e-12);
        let most = |r: &Row, i: usize| steady_amplitude(&r.now[i]);
        assert!((0..4).all(|i| most(&r, 4) > 2.5 * most(&r, i)));
    }
}
