//! Why the sea rises twice a day.

use super::{
    Align2, Axis, BAD, BLUE, CHALK, Chart, Color32, FAINT, GOOD, HALF, HIGH, Hand, Paper, SUN, Stroke, arrow,
    backdrop, big, digits, either, globe, handle, round, words, wrapped,
};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::Slide;
use crate::waves::{slide, toggle};
use eframe::egui::{Painter, Rect, Shape, Ui};
use fs_core::constants::EARTH_RADIUS;
use fs_core::math::{PI, TAU, atan2, cos};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_tide};
use fs_stars::near::{DAY, MONTH, MOON_FAR, MOON_MASS, sea, tide};
use std::collections::VecDeque;

const STEP: f64 = 0.1 * 3600.0;
const AT: V3 = v3(-2.75, -0.35, 0.0);
const UNIT: f64 = 1.2;
/// Where the Moon is drawn, at its real distance and for each part more of it.
const FAR: [f64; 2] = [2.95, 1.6];
/// Metres of water to one unit of the drawing are few, so that they show.
const WATER: f64 = 0.62;
const SHOWS: f64 = 60.0;
const CHART: Chart =
    Chart { room: [1.75, 6.3, -2.6, 1.6], x: Axis::plain(-SHOWS, 0.0), y: Axis::plain(-0.8, 0.8) };

#[derive(Clone)]
pub struct Tides {
    /// Angles of the Moon and of the harbour, from the way to the Sun.
    moon: f64,
    harbour: f64,
    /// Distance of the Moon, against the real one.
    far: f64,
    sun: bool,
    step: u64,
    /// Water at the harbour, step by step.
    past: VecDeque<f64>,
    picture: Slide,
    hand: Hand<()>,
}

/// Round the picture, the Sun is far on the left.
const SUN_WAY: f64 = PI;

pub fn tides() -> Box<dyn Lab> {
    let mut one = Tides {
        moon: 5.0,
        harbour: 0.0,
        far: 1.0,
        sun: true,
        step: 0,
        past: VecDeque::new(),
        picture: Slide::default(),
        hand: Hand::default(),
    };
    // The chart is full from the start.
    for _ in 0..(SHOWS * 3600.0 / STEP) as usize {
        one.go();
    }
    Box::new(one)
}

impl Tides {
    fn go(&mut self) {
        self.harbour = wrapped(self.harbour + TAU * STEP / DAY);
        if self.hand.held.is_none() {
            self.moon = wrapped(self.moon + TAU * STEP / MONTH);
        }
        self.past.push_back(self.water(self.harbour));
        while self.past.len() as f64 * STEP > SHOWS * 3600.0 {
            self.past.pop_front();
        }
    }

    /// Height of the sea in metres, at an angle from the Sun.
    fn water(&self, at: f64) -> f64 {
        sea(at - self.moon, -self.moon, self.far * MOON_FAR, self.sun)
    }

    fn moon_at(&self) -> V3 {
        AT + round(self.moon + SUN_WAY) * (FAR[0] + FAR[1] * (self.far - 1.0))
    }

    fn draw_earth(&mut self, p: &Paper, painter: &Painter) {
        let unit = p.camera.scale;
        let at = p.at(AT);
        let place = |a: f64, high: f64| p.at(AT + round(a + SUN_WAY) * high);
        let level = UNIT + 0.34;
        let ring: Vec<_> = (0..120)
            .map(|i| {
                let a = TAU * f64::from(i) / 120.0;
                place(a, (level + self.water(a) * WATER).max(UNIT))
            })
            .collect();
        painter.add(Shape::convex_polygon(ring, BLUE.gamma_multiply(0.45), Stroke::new(1.6, BLUE)));
        let even = (0..=90).map(|i| place(TAU * f64::from(i) / 90.0, level)).collect::<Vec<_>>();
        painter.extend(Shape::dashed_line(&even, Stroke::new(1.0, FAINT), 4.0, 4.0));
        // From above the north pole, with the harbour near 100° east.
        let turn = self.harbour + SUN_WAY - 100.0 * PI / 180.0;
        let axes = [round(turn), round(turn + TAU / 4.0), V3::Z];
        globe::earth(&mut self.picture, painter, at, (UNIT * unit) as f32, axes, -V3::X);
        // What is left of the Moon's pull, after the Earth has followed it.
        let moon = round(self.moon) * (self.far * MOON_FAR);
        for i in 0..12 {
            let a = self.moon + TAU * f64::from(i) / 12.0;
            let pull = tide(MOON_MASS, moon, round(a) * EARTH_RADIUS);
            // Turned as the picture is.
            let pull = -pull * (0.45 / 1.1e-6);
            let from = AT + round(a + SUN_WAY) * (0.72 * UNIT);
            let long = pull.length();
            let pull = if long > 1.1 { pull * (1.1 / long) } else { pull };
            arrow(painter, p.at(from), p.at(from + pull), Stroke::new(2.0, CHALK));
        }
        let here = place(self.harbour, UNIT + 0.02);
        painter.circle(here, 6.0, BAD, Stroke::new(1.6, Color32::BLACK));
        let moon = p.at(self.moon_at());
        globe::small_moon(painter, moon, (0.3 * unit) as f32, -super::Vec2::X);
        painter.circle_stroke(moon, (0.3 * unit) as f32 + 6.0, Stroke::new(1.6, SUN));
        if self.sun {
            let (a, b) = (v3(-5.95, -3.9, 0.0), v3(-6.6, -3.9, 0.0));
            arrow(painter, p.at(a), p.at(b), Stroke::new(2.4, SUN));
            words(painter, p.at(a) + super::Vec2::new(6.0, 0.0), Align2::LEFT_CENTER, "To the Sun", SUN);
        }
    }

    fn draw_chart(&self, p: &Paper, painter: &Painter) {
        let c = CHART;
        let x = [(-48.0, "−48"), (-24.0, "−24"), (0.0, "now")];
        let y = [(-0.5, "−0.5 m"), (0.0, "0"), (0.5, "0.5 m")];
        c.axes(p, painter, &x, &y, ["Hours", "Water at the harbour, the red dot"]);
        let zero = [p.at(c.spot(-SHOWS, 0.0)), p.at(c.spot(0.0, 0.0))];
        painter.line_segment(zero, Stroke::new(1.0, FAINT.gamma_multiply(0.6)));
        let hours = |i: usize| (i as f64 + 1.0 - self.past.len() as f64) * STEP / 3600.0;
        let line = self.past.iter().enumerate().map(|(i, h)| p.at(c.spot(hours(i), *h)));
        painter.line(line.collect(), Stroke::new(2.4, BLUE));
        if let Some(h) = self.past.back() {
            painter.circle(p.at(c.spot(0.0, *h)), 6.0, BAD, Stroke::new(1.6, Color32::BLACK));
        }
        crate::plots::reading(painter, "tides", c.frame(p), BLUE, |q| {
            let t = c.along(p, q);
            let i = (t * 3600.0 / STEP + self.past.len() as f64 - 1.0).round().max(0.0) as usize;
            let h = *self.past.get(i)?;
            let text = format!("{:.2} m", h + 0.0).replace("-0.00", "0.00").replace('-', "−");
            Some((p.at(c.spot(hours(i), h)), [text, format!("{:.0} hours ago", -hours(i))]))
        });
    }
}

impl Lab for Tides {
    fn about(&self) -> &str {
        "The Moon pulls hardest on the water below it, less on the Earth, and least on the water behind. So \
         the sea is drawn out on both sides, and a harbour turns through two hills of water each day. Drag \
         the Moon."
    }

    fn step(&mut self) {
        self.step += 1;
        self.go();
    }

    fn step_size(&self) -> f64 {
        STEP
    }

    fn step_number(&self) -> u64 {
        self.step
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        vec![check_tide(MOON_MASS, self.far * MOON_FAR)]
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![("Water at the harbour", self.water(self.harbour), "m")]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        60.0 * STEP
    }

    fn observer(&self) -> &str {
        "Earth"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(self.moon_at()), "Move me and watch the water"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "moon only" => self.sun = false,
                "with the sun" => self.sun = true,
                "in line" => self.moon = 0.0,
                "square" => self.moon = PI / 2.0,
                "near" => self.far = 0.7,
                _ => {}
            }
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(-HALF, HALF);
        let inside = p.within(room);
        backdrop(&inside, room, 90);
        self.draw_earth(&p, &inside);
        self.draw_chart(&p, &inside);
        if self.hand.held.is_some() {
            handle(&inside, p.at(self.moon_at()));
        }
        // Twice the angle: a new and a full moon do the same.
        let line = cos(2.0 * self.moon);
        let (text, ink) = match line {
            _ if !self.sun => ("Only the Moon pulls here", CHALK),
            l if l > 0.75 => ("Sun and Moon in line: the largest tides", GOOD),
            l if l < -0.75 => ("At a right angle: the smallest tides", SUN),
            _ => ("The tides change from day to day", CHALK),
        };
        big(&inside, p.at(v3(6.5, 3.6, 0.0)), Align2::RIGHT_CENTER, text, 17.0, ink);
        let far = digits(self.far * MOON_FAR / 1e3, 3);
        let text = format!("The Moon is {} km away", super::many(far));
        words(&inside, p.at(v3(6.5, 2.95, 0.0)), Align2::RIGHT_CENTER, text, FAINT);
        let foot = p.at(v3(6.5, -3.9, 0.0));
        let text = "The water is drawn 3 million times too high";
        words(&inside, foot, Align2::RIGHT_CENTER, text, FAINT);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal(|ui| {
            let mut sun = Edit::None;
            if toggle(ui, Icon::Lamp, "The Sun pulls too", self.sun) {
                self.sun = !self.sun;
                sun = Edit::New;
            }
            let mut far = 100.0 * self.far;
            let slid = slide(ui, Icon::Resize, "Distance of the Moon", &mut far, 60.0..=130.0, "%");
            if slid != Edit::None {
                self.far = far / 100.0;
            }
            either(sun, slid)
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let on = (touch.at - self.moon_at()).length() < 0.55 + touch.reach;
                self.hand.down(on.then_some(()))
            }
            Phase::Move => {
                self.hand.held?;
                let off = touch.at - AT;
                self.moon = wrapped(atan2(off.y, off.x) - SUN_WAY);
                self.far = ((off.length() - FAR[0]) / FAR[1] + 1.0).clamp(0.6, 1.3);
                if (self.far - 1.0).abs() < 0.04 {
                    self.far = 1.0;
                }
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}
