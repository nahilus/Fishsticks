//! Equal masses on equal springs, each pushed at its own frequency. Together
//! they draw the resonance curve.

use super::{label, slide, worst};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::{format, theme};
use eframe::egui::{Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::math::{PI, TAU, sin};
use fs_core::{V3, v3};
use fs_laws::Verdict;
use fs_laws::waves::{check_driven, resonance, steady_amplitude};
use fs_waves::Driven;

const COUNT: usize = 17;
const APART: f64 = 0.3;
const MASS: f64 = 1.0;
const PUSH: f64 = 1.0;
const STEP: f64 = 2.5e-3;
/// Where the springs hang from, above where the masses rest.
const BEAM: f64 = 1.0;

#[derive(Clone)]
pub struct Row {
    now: Vec<Driven>,
    /// As they were after the last change by hand.
    start: Vec<Driven>,
    held: Option<usize>,
    /// The drag has not changed anything yet.
    fresh: bool,
}

impl Row {
    pub fn new() -> Self {
        // One swing in a second, if nothing pushes.
        let k = MASS * TAU * TAU;
        let one = |i| Driven::new(MASS, k, 0.8, PUSH, 0.4 + 0.075 * i as f64, STEP);
        let now: Vec<Driven> = (0..COUNT).map(one).collect();
        Self { start: now.clone(), now, held: None, fresh: false }
    }

    fn x(i: usize) -> f64 {
        (i as f64 - (COUNT - 1) as f64 / 2.0) * APART
    }
}

impl Lab for Row {
    fn about(&self) -> &str {
        "Seventeen equal masses on equal springs. Each is pushed just as hard, but at its own frequency. \
         Drag a mass, or change the springs and the drag."
    }
    fn step(&mut self) {
        self.now.iter_mut().for_each(Driven::step);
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
        let each = self.start.iter().zip(&self.now);
        worst(each.flat_map(|(a, b)| check_driven(a, b, accuracy)))
    }
    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Slowest push", self.now[0].x(), "m"),
            ("Pushed at 1 Hz", self.now[8].x(), "m"),
            ("Fastest push", self.now[COUNT - 1].x(), "m"),
        ]
    }
    fn view(&self) -> (V3, f64) {
        (v3(0.0, 0.25, 0.0), 3.2)
    }
    fn observer(&self) -> &str {
        "Beam"
    }

    fn draw(&mut self, painter: &Painter, _: Rect, camera: &Camera) {
        let corner = painter.clip_rect().min;
        let at = |x: f64, y: f64| {
            let p = camera.to_screen(v3(x, y, 0.0));
            corner + Vec2::new(p[0] as f32, p[1] as f32)
        };
        let scale = camera.scale as f32;
        let wide = Row::x(COUNT - 1) + 0.25;
        painter.line_segment([at(-wide, BEAM), at(wide, BEAM)], Stroke::new(0.05 * scale, theme::INK));
        let soft = theme::SOFT_INK.gamma_multiply(0.35);
        painter.line_segment([at(-wide, 0.0), at(wide, 0.0)], Stroke::new(1.0, soft));
        // How far the equation says each will go, and all frequencies between.
        for side in [-1.0, 1.0] {
            let curve = (0..=160).map(|j| {
                let x = Row::x(0) + f64::from(j) / 160.0 * (Row::x(COUNT - 1) - Row::x(0));
                let mut d = self.now[0].clone();
                d.frequency += (x - Row::x(0)) / APART * 0.075;
                at(x, side * steady_amplitude(&d))
            });
            painter.add(Shape::dashed_line(
                &curve.collect::<Vec<Pos2>>(),
                Stroke::new(1.5, theme::GREEN),
                5.0,
                5.0,
            ));
        }
        for (i, d) in self.now.iter().enumerate() {
            let (x, y) = (Row::x(i), d.x());
            // A spring keeps its number of turns.
            let turns = |j: i32| {
                let part = f64::from(j) / 24.0;
                let side = if j == 0 || j == 24 { 0.0 } else { 0.05 * sin(PI * (f64::from(j) - 0.5)) };
                at(x + side, BEAM + (y + 0.1 - BEAM) * part)
            };
            let line = Stroke::new(1.3, theme::SOFT_INK);
            painter.add(Shape::line((0..=24).map(turns).collect(), line));
            let ball = at(x, y);
            let push = d.push_at(d.time()) * 0.25;
            painter.arrow(ball, at(x, y + push) - ball, Stroke::new(2.0, theme::ink(theme::FORCE)));
            painter.circle(ball, 0.09 * scale, theme::YELLOW, Stroke::new(1.5, theme::INK));
            // Room for every second name.
            if i % 2 == 0 {
                label(painter, at(x, -1.05), &format::number(d.frequency), theme::SOFT_INK);
            }
        }
        label(painter, at(0.0, -1.22), "pushes in a second (Hz)", theme::SOFT_INK);
        if let Some(best) = resonance(MASS, self.now[0].k, self.now[0].b) {
            let x = Row::x(0) + (best - self.now[0].frequency) / 0.075 * APART;
            if x.abs() < wide {
                let mark = [at(x, -0.92), at(x, -0.82)];
                painter.line_segment(mark, Stroke::new(3.0, theme::GREEN));
            }
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let (mut b, mut k) = (self.now[0].b, self.now[0].k);
        let edit = ui.horizontal_wrapped(|ui| {
            let one = slide(ui, Icon::Wind, "Drag", &mut b, 0.2..=8.0, "N·s/m");
            let two = slide(ui, Icon::Spring, "Stiffness of the springs", &mut k, 10.0..=90.0, "N/m");
            if one == Edit::None { two } else { one }
        });
        if edit.inner != Edit::None {
            self.now.iter_mut().for_each(|d| (d.b, d.k) = (b, k));
            self.start = self.now.clone();
        }
        edit.inner
    }

    fn touch(&mut self, t: Touch) -> Option<Edit> {
        if t.phase == Phase::Down {
            let near = |i: &usize| (t.at - v3(Row::x(*i), self.now[*i].x(), 0.0)).length();
            let best = (0..COUNT).min_by(|a, b| near(a).total_cmp(&near(b)))?;
            self.held = (near(&best) < 0.1 + t.reach).then_some(best);
            self.fresh = true;
            return self.held.map(|_| Edit::None);
        }
        let i = self.held?;
        if t.phase == Phase::Up {
            self.held = None;
            return Some(Edit::None);
        }
        self.now[i].place(t.at.y.clamp(-0.8, 0.8));
        self.start = self.now.clone();
        Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_laws::waves::steady;

    #[test]
    fn the_masses_come_to_fill_the_curve() {
        let mut r = Row::new();
        (0..12_000).for_each(|_| r.step());
        for d in &r.now {
            assert!((d.x() - steady(d, d.time()).0).abs() < 0.01 * steady_amplitude(d));
        }
    }
}
