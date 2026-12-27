//! Atoms of carbon-14 as a clock: how old is old wood?

use super::{GOOD, HALF, HIGH, SUN, big};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, dashes, words};
use crate::waves::slide;
use eframe::egui::{Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::math::exp;
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_sample};
use fs_nuclei::Sample;
use std::rc::Rc;

const YEAR: f64 = 3.155_76e7;
const HALF_LIFE: f64 = 5700.0 * YEAR;
const STEP: f64 = 30.0 * YEAR;
/// The chart ends here.
const LONG: f64 = 30_000.0 * YEAR;
/// The chart: left, right, foot, top.
const CHART: [f64; 4] = [0.9, 6.2, -3.1, 2.6];
/// The lens: middle and radius.
const LENS: V3 = v3(-2.35, 0.2, 0.0);
const WIDE: f64 = 2.45;
const TREE: V3 = v3(-5.5, -3.7, 0.0);

/// Old things, by their age before our time.
const THINGS: [(f64, &str); 3] =
    [(2100.0, "Dead Sea Scrolls"), (5300.0, "Ötzi, the man in the ice"), (17_000.0, "Lascaux cave")];

#[derive(Clone)]
pub struct Wood {
    sample: Sample,
    count: usize,
    /// How many are left, at each step since it was cut.
    past: Rc<Vec<u32>>,
    /// Those that decayed lately, and when.
    pops: Vec<(usize, u64)>,
}

pub fn wood() -> Box<dyn Lab> {
    let mut sample = Sample::new(300, HALF_LIFE, STEP, 1949);
    sample.feed(true);
    Box::new(Wood { sample, count: 300, past: Rc::default(), pops: vec![] })
}

fn along(t: f64) -> f64 {
    CHART[0] + (CHART[1] - CHART[0]) * t / LONG
}

impl Wood {
    /// Places in the lens, spread evenly, as seeds in a sunflower.
    fn seat(&self, i: usize) -> V3 {
        let r = WIDE * 0.95 * ((i as f64 + 0.5) / self.count as f64).sqrt();
        fs_core::math::turn(V3::X * r, 2.399_963 * i as f64)
    }

    fn plant(&mut self) {
        self.sample.refill(self.count);
        self.sample.feed(true);
        self.past = Rc::default();
        self.pops.clear();
    }

    fn cut(&mut self) {
        self.sample.feed(false);
        self.past = Rc::new(vec![self.sample.left() as u32]);
    }

    fn draw_tree(&self, p: &Paper, painter: &Painter) {
        let at = |x: f64, y: f64| p.at(TREE + v3(x, y, 0.0));
        let bark = Color32::from_rgb(0x8A, 0x5A, 0x3A);
        let shape = |all: &[(f64, f64)], ink| {
            let all: Vec<Pos2> = all.iter().map(|&(x, y)| at(x, y)).collect();
            painter.add(Shape::convex_polygon(all, ink, Stroke::NONE));
        };
        shape(&[(-1.0, 0.0), (1.0, 0.0), (1.0, -0.08), (-1.0, -0.08)], Color32::from_rgb(0x3E, 0x5C, 0x40));
        let unit = p.camera.scale as f32;
        if self.sample.fed {
            shape(&[(-0.17, 0.0), (0.17, 0.0), (0.12, 1.3), (-0.12, 1.3)], bark);
            for (x, y, r) in [(-0.38, 1.6, 0.5), (0.38, 1.6, 0.5), (0.0, 2.1, 0.58)] {
                painter.circle_filled(at(x, y), r * unit, Color32::from_rgb(0x3F, 0x9A, 0x57));
            }
        } else {
            shape(&[(-0.19, 0.0), (0.19, 0.0), (0.17, 0.3), (-0.17, 0.3)], bark);
            // A stool made of it.
            shape(&[(-0.65, 0.95), (0.65, 0.95), (0.65, 0.8), (-0.65, 0.8)], bark);
            for x in [-0.5, 0.5] {
                shape(&[(x - 0.05, 0.8), (x + 0.05, 0.8), (x + 0.08, 0.0), (x - 0.02, 0.0)], bark);
            }
        }
        let text = if self.sample.fed { "Tap to cut" } else { "Tap to plant" };
        words(painter, at(0.0, -0.16), Align2::CENTER_TOP, text, SUN);
    }

    fn draw_chart(&self, p: &Paper, painter: &Painter) {
        let [left, right, foot, top] = CHART;
        let spot = |t: f64, part: f64| p.at(v3(along(t), foot + (top - foot) * part, 0.0));
        let axis = Stroke::new(1.4, CHALK);
        painter.line_segment([p.at(v3(left, foot, 0.0)), p.at(v3(right, foot, 0.0))], axis);
        painter.line_segment([p.at(v3(left, foot, 0.0)), p.at(v3(left, top + 0.2, 0.0))], axis);
        for k in 1..=5 {
            let t = f64::from(k) * HALF_LIFE;
            let part = exp(-self.sample.rate * t);
            let ink = Stroke::new(1.0, FAINT.gamma_multiply(0.6));
            dashes(painter, spot(t, 0.0), spot(t, part), ink);
            dashes(painter, spot(0.0, part), spot(t, part), ink);
            if k <= 3 {
                let text = ["½", "¼", "⅛"][k as usize - 1];
                words(painter, spot(0.0, part) - Vec2::new(5.0, 0.0), Align2::RIGHT_CENTER, text, FAINT);
            }
        }
        for k in [10_000.0, 20_000.0, 30_000.0] {
            let at = spot(k * YEAR, 0.0) + Vec2::new(0.0, 5.0);
            words(painter, at, Align2::CENTER_TOP, format!("{:.0} 000", k / 1000.0), FAINT);
        }
        let under = p.at(v3((left + right) / 2.0, foot, 0.0)) + Vec2::new(0.0, 21.0);
        words(painter, under, Align2::CENTER_TOP, "Years since it was cut", FAINT);
        let curve = |i: i32| {
            let t = LONG * f64::from(i) / 100.0;
            spot(t, exp(-self.sample.rate * t))
        };
        painter.line((0..=100).map(curve).collect(), Stroke::new(1.6, CHALK));
        for (i, (age, name)) in THINGS.iter().enumerate() {
            let at = spot(age * YEAR, exp(-self.sample.rate * age * YEAR));
            painter.circle_filled(at, 3.5, SUN);
            let to = Vec2::new(9.0, -6.0 - 2.0 * i as f32);
            words(painter, at + to, Align2::LEFT_CENTER, *name, SUN);
        }
        let first = f64::from(self.past.first().copied().unwrap_or(1));
        let real = |(i, n): (usize, &u32)| spot((i as f64 * STEP).min(LONG), f64::from(*n) / first);
        painter.line(self.past.iter().enumerate().map(real).collect(), Stroke::new(2.4, GOOD));
        if let Some(n) = self.past.last() {
            let at = real((self.past.len() - 1, n));
            painter.circle(at, 5.0, GOOD, Stroke::new(1.4, Color32::BLACK));
        }
        let frame = Rect::from_two_pos(spot(0.0, 1.0), spot(LONG, 0.0));
        crate::plots::reading(painter, "wood", frame, GOOD, |q| {
            let t = LONG * f64::from((q.x - frame.left()) / frame.width()).clamp(0.0, 1.0);
            let expected = exp(-self.sample.rate * t);
            let years = format!("after {:.0} years", (t / YEAR / 10.0).round() * 10.0);
            let step = (t / STEP).round() as usize;
            Some(match self.past.get(step) {
                Some(&n) => {
                    let part = f64::from(n) / first;
                    let words = format!("{:.0} % left", 100.0 * part);
                    (spot(t, part), [words, format!("{years}, {:.0} % expected", 100.0 * expected)])
                }
                None => (spot(t, expected), [format!("{:.0} % expected", 100.0 * expected), years]),
            })
        });
    }
}

impl Lab for Wood {
    fn about(&self) -> &str {
        "A living tree takes in carbon, and a little of it is carbon-14, which decays. Once the tree is cut, \
         no more comes in, and the clock starts. Nobody can say when one atom goes. Of many, half are gone \
         after 5700 years."
    }

    fn step(&mut self) {
        // Beyond the chart, nothing is left to see.
        if !self.sample.fed && self.sample.since().0 >= LONG {
            self.plant();
        }
        self.sample.step();
        let now = self.sample.step_number();
        self.pops.extend(self.sample.latest().iter().map(|&i| (i, now)));
        self.pops.retain(|(_, at)| now - at < 8);
        if !self.sample.fed {
            Rc::make_mut(&mut self.past).push(self.sample.left() as u32);
        }
    }

    fn step_size(&self) -> f64 {
        STEP
    }

    fn step_number(&self) -> u64 {
        self.sample.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_sample(&self.sample)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Atoms of carbon-14 left", self.sample.left() as f64, ""),
            ("What half-lives say", self.sample.says()[0], ""),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        900.0 * YEAR
    }

    fn observer(&self) -> &str {
        "Tree"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(TREE + v3(0.0, 1.7, 0.0)), "Cut the tree, and its clock starts"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        if step.show.iter().any(|s| s == "cut") && self.sample.fed {
            self.cut();
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        self.draw_tree(&p, &inside);
        let unit = camera.scale as f32;
        let lens = p.at(LENS);
        let from = p.at(TREE + v3(0.1, if self.sample.fed { 1.2 } else { 0.87 }, 0.0));
        for s in [-1.0_f32, 1.0] {
            let edge = lens + Vec2::new(-0.75 * s.max(-0.2), 0.75 * s) * WIDE as f32 * unit;
            inside.line_segment([from, edge], Stroke::new(1.0, FAINT.gamma_multiply(0.5)));
        }
        let back = Color32::from_rgb(0x1C, 0x25, 0x27);
        inside.circle(lens, WIDE as f32 * unit, back, Stroke::new(2.0, CHALK));
        let size = (0.62 * WIDE * (1.0 / self.count as f64).sqrt()) as f32 * unit;
        for i in 0..self.count {
            let at = p.at(LENS + self.seat(i));
            if self.sample.is_left(i) {
                inside.circle_filled(at, size, GOOD);
            } else {
                inside.circle_filled(at, size * 0.6, FAINT.gamma_multiply(0.35));
            }
        }
        for (i, born) in &self.pops {
            let age = (self.sample.step_number() - born) as f32 / 8.0;
            let ring = Stroke::new(2.0, SUN.gamma_multiply(1.0 - age));
            inside.circle_stroke(p.at(LENS + self.seat(*i)), size + 14.0 * age, ring);
        }
        let under = lens + Vec2::new(0.0, WIDE as f32 * unit + 6.0);
        words(&inside, under, Align2::CENTER_TOP, "Its atoms of carbon-14", CHALK);
        self.draw_chart(&p, &inside);
        let (t, first) = self.sample.since();
        let text = if self.sample.fed {
            "Alive: new carbon keeps coming in".to_owned()
        } else {
            let part = 100.0 * self.sample.left() as f64 / first as f64;
            format!("{part:.0} % left after {:.0} years", t / YEAR)
        };
        let at = p.at(v3((CHART[0] + CHART[1]) / 2.0 - 0.6, 3.5, 0.0));
        big(&inside, at, Align2::CENTER_CENTER, text, 16.0, GOOD);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal(|ui| {
            let mut count = self.count as f64;
            let edit = slide(ui, Icon::Fine, "How many atoms", &mut count, 10.0..=1500.0, "atoms");
            if edit != Edit::None {
                self.count = count.round() as usize;
                self.plant();
                self.cut();
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let off = touch.at - TREE;
        if touch.phase != Phase::Down || off.x.abs() > 1.1 || !(-0.6..2.9).contains(&off.y) {
            return None;
        }
        if self.sample.fed {
            self.cut();
        } else {
            self.plant();
        }
        Some(Edit::New)
    }
}
