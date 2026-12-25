//! Glare on a lake, and the sunglasses that take it away.

use super::{CHALK, Paper, Slide, boxed, eye, light, square, words};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::theme;
use eframe::egui::{Align2, Color32, Painter, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::math::{TAU, atan2, cos, sin};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_bench};
use fs_optics::{AIR, Bench, Colour, Fans, GLASSES, Kind, Polar, Thing, Trace, split};

const DEGREE: f64 = TAU / 360.0;
const ROOM: [f64; 2] = [0.8, 0.45];
const GREEN: f64 = 550e-9;
const TICK: f64 = 1e-11;
/// Where the light meets the water, seen from the side.
const MEET: V3 = V3::new(-0.38, -0.1, 0.0);
const AWAY: f64 = 0.34;
/// The round view: its middle, and its radius.
const SEEN: V3 = V3::new(0.4, 0.0, 0.0);
const WIDE: f64 = 0.33;
/// The sky is this many times brighter than what is in the water.
const SKY: f64 = 24.0;
const DOTS: usize = 140;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    Sun,
    Glasses,
}

#[derive(Clone)]
pub struct Lake {
    /// Between the light and the line square to the water.
    angle: f64,
    /// How far the lines of the glasses are turned from upright.
    glasses: Option<f64>,
    bench: Bench,
    trace: Trace,
    picture: Slide,
    step: u64,
    held: Option<Held>,
    grip: f64,
    fresh: bool,
}

pub fn lake() -> Box<dyn Lab> {
    boxed(Lake::new())
}

impl Lake {
    fn new() -> Self {
        let mut lab = Self {
            angle: 53.0 * DEGREE,
            glasses: None,
            bench: Bench::new(1.0, vec![]),
            trace: Trace::default(),
            picture: Slide::default(),
            step: 0,
            held: None,
            grip: 0.0,
            fresh: false,
        };
        lab.shine();
        lab
    }

    fn sun(&self) -> V3 {
        MEET + v3(-sin(self.angle), cos(self.angle), 0.0) * AWAY
    }

    fn eye(&self) -> V3 {
        MEET + v3(sin(self.angle), cos(self.angle), 0.0) * AWAY
    }

    fn shine(&mut self) {
        let lamp = Kind::Lamp { colour: Colour::One(GREEN), polar: Polar::Mixed, fan: Fans::One };
        let water = Thing::new(Kind::Block { size: [40.0, 10.0], glass: GLASSES[1] }, 0.0, MEET.y - 5.0);
        let sun = self.sun();
        let lamp = Thing::new(lamp, sun.x, sun.y).turned(self.angle - TAU / 4.0);
        self.bench = Bench::new(1.0, vec![water, lamp]);
        self.trace = self.bench.trace();
    }

    /// Parts of the light from the sky and from the fish that reach the eye.
    fn arrives(&self) -> [f64; 2] {
        let back = split(AIR, GLASSES[1].index(GREEN).into(), cos(self.angle)).reflected;
        // Level swings first, then those that go up and down.
        let through = self.glasses.map_or([1.0; 2], |g| [sin(g) * sin(g), cos(g) * cos(g)]);
        let sum = |part: [f64; 2]| (part[0] * through[0] + part[1] * through[1]) / 2.0;
        [sum(back), sum(back.map(|r| 1.0 - r))]
    }

    fn dots(&self) -> Vec<Color32> {
        let [glare, water] = self.arrives();
        // An eye opens until the picture is about as bright as before.
        let open = if self.glasses.is_some() { 2.0 } else { 1.0 };
        let time = self.step as f64 / 260.0;
        let swim = 0.10 * sin(time * 0.7);
        let dot = |k: usize| {
            let x = 2.0 * ((k % DOTS) as f64 + 0.5) / DOTS as f64 - 1.0;
            let y = 1.0 - 2.0 * ((k / DOTS) as f64 + 0.5) / DOTS as f64;
            if x * x + y * y > 1.03 {
                return super::NIGHT;
            }
            let fish = |fx: f64, fy: f64, size: f64| {
                let (u, v) = ((x - fx) / size, (y - fy) / size);
                let tail = u > 0.75 && u < 1.45 && v.abs() < 0.75 * (u - 0.65);
                let spot = square(u + 0.55) + square(v - 0.12) < 0.008;
                (u * u + 5.0 * v * v < 1.0 || tail).then_some(if spot {
                    [0.02; 3]
                } else {
                    [0.95, 0.42, 0.12]
                })
            };
            let stones = 0.5 + 0.5 * sin(9.0 * x + 3.0 * sin(5.0 * y)) * sin(11.0 * y + 2.0 * sin(4.0 * x));
            let ground = [0.10, 0.30, 0.28].map(|c| c * (0.7 + 0.6 * stones));
            let below =
                fish(-0.1 + swim, 0.1, 0.42).or(fish(0.35 - 0.7 * swim, -0.5, 0.24)).unwrap_or(ground);
            let ripple = 1.0 + 0.55 * sin(26.0 * y + 3.0 * sin(3.0 * x + time) + 2.0 * time);
            let sky = [0.88, 0.96, 1.0].map(|c| c * SKY * ripple);
            let [r, g, b] = [0, 1, 2].map(|j| {
                let c = open * (glare * sky[j] + water * below[j]);
                (255.0 * (c / (0.5 + c) * 1.2).clamp(0.0, 1.0)) as u8
            });
            Color32::from_rgb(r, g, b)
        };
        (0..DOTS * DOTS).map(dot).collect()
    }

    fn row(&mut self, ui: &mut Ui) -> Edit {
        for (on, label) in [(false, "Bare eyes"), (true, "Sunglasses")] {
            if ui.selectable_label(self.glasses.is_some() == on, label).clicked()
                && self.glasses.is_some() != on
            {
                self.glasses = on.then_some(0.0);
                return Edit::New;
            }
        }
        if let Some(g) = self.glasses {
            ui.label(format!("turned by {:.0}°", (g / DEGREE).rem_euclid(180.0).round() % 180.0));
        }
        Edit::None
    }
}

impl Lab for Lake {
    fn about(&self) -> &str {
        "The sky glares off a lake and hides the fish. Put on the sunglasses, and turn them by dragging the \
         round view."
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
        let best = fs_core::math::atan(GLASSES[1].index(GREEN) / AIR) / DEGREE;
        vec![
            ("Light arrives at", self.angle / DEGREE, "°"),
            ("Best angle against glare", best, "°"),
            ("Light of the sky that reaches your eye", 100.0 * self.arrives()[0], "%"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (v3(0.0, -0.03, 0.0), 1.06)
    }

    fn speed(&self) -> f64 {
        5e-9
    }

    fn observer(&self) -> &str {
        "Lake"
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for word in &step.show {
            match word.as_str() {
                "bare" => self.glasses = None,
                "glasses" => self.glasses = Some(0.0),
                _ => {}
            }
        }
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(SEEN), "Can you see the fish? Put on the sunglasses below."))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let corner = v3(ROOM[0], ROOM[1], 0.0);
        let inside = p.within(p.night(-corner, corner));
        // From the side.
        let left = p.within(Rect::from_two_pos(p.at(-corner), p.at(v3(0.05, corner.y, 0.0))));
        let water = Rect::from_two_pos(p.at(v3(-0.8, MEET.y, 0.0)), p.at(v3(0.05, -corner.y, 0.0)));
        left.rect_filled(water, 0.0, Color32::from_rgb(0x17, 0x47, 0x58));
        let eye_at = self.eye();
        let mut rays = self.trace.rays.clone();
        for r in &mut rays {
            if r.leaves && r.way.y > 0.0 {
                r.to = r.from + r.way * (eye_at - r.from).length();
            }
        }
        let now = self.step as f64 * TICK;
        light(&p, &left, &rays, now, |r| Some(0.9 * r.total().sqrt()));
        let upright = [MEET + v3(0.0, 0.2, 0.0), MEET - v3(0.0, 0.1, 0.0)].map(|r| p.at(r));
        super::dashes(&left, upright[0], upright[1], Stroke::new(1.2, CHALK));
        let arc = |k: i32| {
            let a = self.angle * f64::from(k) / 16.0;
            p.at(MEET + v3(-sin(a), cos(a), 0.0) * 0.09)
        };
        left.add(Shape::line((0..=16).map(arc).collect(), Stroke::new(1.4, CHALK)));
        let half = self.angle / 2.0;
        let label = p.at(MEET + v3(-sin(half), cos(half), 0.0) * 0.14);
        words(&left, label, Align2::CENTER_CENTER, format!("{:.0}°", self.angle / DEGREE), CHALK);
        let sun = p.at(self.sun());
        left.circle(sun, 13.0, theme::YELLOW, Stroke::new(2.0, theme::INK));
        words(&left, sun - Vec2::new(0.0, 17.0), Align2::CENTER_BOTTOM, "Sky", CHALK);
        eye(&left, p.at(eye_at), p.at(MEET) - p.at(eye_at));
        if self.glasses.is_some() {
            let way = (MEET - eye_at).normalize();
            let side = v3(-way.y, way.x, 0.0) * 0.032;
            let middle = eye_at + way * 0.045;
            left.line_segment([p.at(middle - side), p.at(middle + side)], Stroke::new(5.0, theme::GREEN));
        }
        words(&left, p.at(eye_at) - Vec2::new(0.0, 18.0), Align2::CENTER_BOTTOM, "You", CHALK);
        // What the eye sees.
        let half = v3(WIDE, WIDE, 0.0);
        let frame = Rect::from_two_pos(p.at(SEEN - half), p.at(SEEN + half));
        let dots = self.dots();
        self.picture.show(&inside, frame, [DOTS, DOTS], dots);
        let (at, r) = (frame.center(), frame.width() / 2.0);
        let ink = if self.glasses.is_some() { theme::GREEN } else { CHALK };
        inside.circle_stroke(at, r, Stroke::new(if self.glasses.is_some() { 7.0 } else { 3.0 }, ink));
        if let Some(g) = self.glasses {
            let along = Vec2::new(sin(g) as f32, -cos(g) as f32);
            let across = Vec2::new(-along.y, along.x);
            for k in -4..=4 {
                let off = k as f32 / 5.0;
                let half = (1.0 - off * off).sqrt() * r;
                let middle = at + across * (off * r);
                let faint = Stroke::new(1.0, Color32::from_black_alpha(70));
                inside.line_segment([middle - along * half, middle + along * half], faint);
            }
            super::handle(&inside, at + along * r);
        }
        words(&inside, at + Vec2::new(0.0, r + 14.0), Align2::CENTER_TOP, "What you see", CHALK);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| self.row(ui)).inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let around = |r: V3| atan2(r.x - SEEN.x, r.y - SEEN.y);
        match touch.phase {
            Phase::Down => {
                self.held = if (touch.at - self.sun()).length() < 0.03 + touch.reach
                    || (touch.at - self.eye()).length() < 0.03 + touch.reach
                {
                    Some(Held::Sun)
                } else if (touch.at - SEEN).length() < WIDE + touch.reach && self.glasses.is_some() {
                    self.grip = around(touch.at) - self.glasses.unwrap_or(0.0);
                    Some(Held::Glasses)
                } else {
                    None
                };
                self.fresh = true;
                self.held.map(|_| Edit::None)
            }
            Phase::Move => {
                match self.held? {
                    Held::Sun => {
                        let r = touch.at - MEET;
                        self.angle = atan2(r.x.abs(), r.y.max(0.0)).clamp(12.0 * DEGREE, 80.0 * DEGREE);
                        self.shine();
                    }
                    Held::Glasses => self.glasses = Some(around(touch.at) - self.grip),
                }
                Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More })
            }
            Phase::Up => self.held.take().map(|_| Edit::None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upright_glasses_stop_the_glare_but_not_the_fish() {
        let mut lab = Lake::new();
        let [bare, _] = lab.arrives();
        lab.glasses = Some(0.0);
        let [glare, fish] = lab.arrives();
        assert!(glare < 0.001 * bare && fish > 0.49, "{glare} {fish}");
        lab.glasses = Some(90.0 * DEGREE);
        assert!((lab.arrives()[0] - bare).abs() < 0.001 * bare);
        // What the formula says is what the rays carry.
        let back = lab.trace.rays.iter().find(|r| r.depth == 1 && r.way.y > 0.0).unwrap();
        assert!((back.total() - bare).abs() < 1e-12);
    }
}
