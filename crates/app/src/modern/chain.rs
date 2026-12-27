//! Hold back a chain reaction with rods.

use super::{BAD, BLUE, GOOD, HALF, HIGH, Hand, SUN, arrow, big};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, handle, words};
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, Ui, Vec2};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_pile};
use fs_nuclei::Pile;
use fs_nuclei::chain::{RADIUS, ROD};

const SIZE: [usize; 2] = [18, 12];
const RODS: usize = 5;
/// Units of the drawing for the space between two nuclei, and the lower corner.
const CELL: f64 = 0.53;
const CORNER: V3 = v3(-6.4, -4.0, 0.0);
/// The meter: left, right, foot, top.
const METER: [f64; 4] = [4.3, 5.1, -3.4, 2.9];
/// Splits in a unit of time that fill the meter, and the band to aim for.
const FULL: f64 = 160.0;
const BAND: [f64; 2] = [0.25, 0.6];
/// Above this for a while, the rods drop by themselves.
const DANGER: f64 = 0.85;

#[derive(Clone)]
pub struct Chain {
    pile: Pile,
    /// How far in the rods are meant to be. They follow at a certain speed.
    aim: f64,
    /// Steps for which it has been too hot, and the step at which rods dropped.
    hot: u32,
    dropped: Option<u64>,
    /// Splits lately, smoothed.
    power: f64,
    last: u64,
    /// Steps in a row in the green band.
    good: u32,
    hand: Hand<f64>,
}

pub fn chain() -> Box<dyn Lab> {
    let mut pile = Pile::new(SIZE, RODS, 1942);
    pile.rods.fill(0.85);
    let mut lab =
        Chain { pile, aim: 0.85, hot: 0, dropped: None, power: 0.0, last: 0, good: 0, hand: Hand::default() };
    for i in 0..8 {
        lab.pile.add(v3(2.0 + 2.0 * f64::from(i), 6.0, 0.0));
    }
    Box::new(lab)
}

fn place(r: V3) -> V3 {
    CORNER + r * CELL
}

impl Chain {
    /// The bar that carries all rods.
    fn bar(&self) -> f64 {
        let high = self.pile.high();
        place(V3::Y * (high * (1.0 - self.pile.rods[0]) + 0.92 * high)).y.min(HALF.y - 0.35)
    }
}

impl Lab for Chain {
    fn stage(&mut self, step: &fs_session::Step) {
        if step.show.iter().any(|s| s == "out") {
            self.aim = 0.0;
        }
    }

    fn about(&self) -> &str {
        "A neutron splits a nucleus of uranium, which frees three more neutrons, which split three more. Rods \
         that swallow neutrons hold it back. Pull them out until the meter is green, and keep it there."
    }

    fn step(&mut self) {
        let speed = if self.dropped.is_some() { 0.02 } else { 0.004 };
        for r in &mut self.pile.rods {
            *r += (self.aim - *r).clamp(-speed, speed);
        }
        self.pile.step();
        // Real reactors have a small source too, so that there is always one to begin with.
        if self.pile.step_number().is_multiple_of(180) && self.pile.neutrons().len() < 6 {
            let k = (self.pile.step_number() / 180) as f64;
            let part = |x: f64| 0.1 + 0.8 * (k * x).fract();
            self.pile.add(v3(self.pile.wide() * part(0.618), self.pile.high() * part(0.414), 0.0));
        }
        let splits = (self.pile.used - self.last) as f64 / self.pile.step_size();
        self.last = self.pile.used;
        self.power += (splits / FULL - self.power) * 0.012;
        self.hot = if self.power > DANGER { self.hot + 1 } else { 0 };
        self.good = if (BAND[0]..BAND[1]).contains(&self.power) { self.good + 1 } else { 0 };
        if self.hot > 120 {
            (self.aim, self.dropped) = (1.0, Some(self.pile.step_number()));
        }
        if self.dropped.is_some_and(|at| self.pile.step_number() > at + 500) {
            self.dropped = None;
        }
    }

    fn step_size(&self) -> f64 {
        // As long as a slow neutron takes from one place to the next, or so.
        1e-6
    }

    fn step_number(&self) -> u64 {
        self.pile.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_pile(&self.pile)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Power", 100.0 * self.power, "%"),
            ("Neutrons in flight", self.pile.neutrons().len() as f64, ""),
            ("Rods in", 100.0 * self.pile.rods[0], "%"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        1.2e-4
    }

    fn observer(&self) -> &str {
        "Reactor"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = v3(place(V3::X * 9.0).x, self.bar(), 0.0);
        Some((camera.to_screen(at), "Pull the rods up, a little at a time"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let unit = (camera.scale * CELL) as f32;
        let (w, h) = (self.pile.wide(), self.pile.high());
        let tank = Rect::from_two_pos(p.at(place(V3::ZERO)), p.at(place(v3(w, h, 0.0))));
        let glow = (self.power * 90.0).min(90.0) as u8;
        inside.rect(
            tank,
            4.0,
            Color32::from_rgb(0x12, 0x30 + glow / 2, 0x44 + glow),
            Stroke::new(1.4, FAINT),
            eframe::egui::StrokeKind::Outside,
        );
        let in_tank = inside.with_clip_rect(tank.intersect(inside.clip_rect()));
        for i in 0..self.pile.nuclei() {
            let ink = if self.pile.is_ready(i) { SUN } else { Color32::from_rgb(0x55, 0x60, 0x50) };
            in_tank.circle_filled(p.at(place(self.pile.nucleus(i))), RADIUS as f32 * unit, ink);
        }
        for f in self.pile.flashes() {
            let age = (self.pile.step_number() - f.step) as f32 / 40.0;
            let ring = Stroke::new(2.0, Color32::WHITE.gamma_multiply(0.8 * (1.0 - age)));
            in_tank.circle_stroke(p.at(place(f.r)), (0.2 + 0.5 * age) * unit, ring);
        }
        for n in self.pile.neutrons() {
            in_tank.circle_filled(p.at(place(n.r)), 2.2, BLUE);
        }
        // The rods hang from one bar.
        let (top, steel) = (self.bar(), Color32::from_rgb(0xB4, 0xBC, 0xB8));
        for (k, deep) in self.pile.rods.iter().enumerate() {
            let x = self.pile.rod(k);
            let foot = place(V3::Y * (h * (1.0 - deep))).y;
            let half = 0.5 * ROD * CELL;
            let rod = Rect::from_two_pos(
                p.at(v3(place(V3::X * x).x - half, foot, 0.0)),
                p.at(v3(place(V3::X * x).x + half, top, 0.0)),
            );
            inside.rect(
                rod,
                2.0,
                Color32::from_rgb(0x4A, 0x52, 0x50),
                Stroke::new(1.0, steel),
                eframe::egui::StrokeKind::Inside,
            );
        }
        let ends = [self.pile.rod(0), self.pile.rod(RODS - 1)].map(|x| place(V3::X * x).x);
        inside.line_segment(
            [p.at(v3(ends[0], top, 0.0)), p.at(v3(ends[1], top, 0.0))],
            Stroke::new(5.0, steel),
        );
        handle(&inside, p.at(v3(place(V3::X * 9.0).x, top, 0.0)));
        // The meter.
        let [left, right, foot, high] = METER;
        let level = |part: f64| foot + (high - foot) * part.clamp(0.0, 1.0);
        let band = |a: f64, b: f64| {
            Rect::from_two_pos(p.at(v3(left, level(a), 0.0)), p.at(v3(right, level(b), 0.0)))
        };
        inside.rect_filled(band(0.0, 1.0), 4.0, Color32::from_white_alpha(18));
        inside.rect_filled(band(BAND[0], BAND[1]), 0.0, GOOD.gamma_multiply(0.35));
        inside.rect_filled(band(DANGER, 1.0), 0.0, BAD.gamma_multiply(0.4));
        let at = p.at(v3(right + 0.75, level(self.power), 0.0));
        arrow(&inside, at, p.at(v3(right + 0.08, level(self.power), 0.0)), Stroke::new(3.0, CHALK));
        let head = p.at(v3((left + right) / 2.0, high, 0.0)) - Vec2::new(0.0, 6.0);
        words(&inside, head, Align2::CENTER_BOTTOM, "Power", CHALK);
        let (text, ink) = if self.dropped.is_some() {
            ("Too hot! The rods drop", BAD)
        } else if self.good > 1200 {
            ("Steady. Well done!", GOOD)
        } else if self.power > DANGER {
            ("Too hot!", BAD)
        } else if self.power < 0.08 {
            ("It dies out", FAINT)
        } else {
            return;
        };
        let at = p.at(v3(0.5 * (left + right) + 0.1, foot - 0.2, 0.0));
        big(&inside, at, Align2::CENTER_TOP, text, 14.0, ink);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal(|ui| {
            if ui.button("Add a neutron").clicked() {
                self.pile.add(v3(self.pile.wide() / 2.0 + 0.3, self.pile.high() * 0.2, 0.0));
                return Edit::New;
            }
            Edit::None
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let ends = [self.pile.rod(0), self.pile.rod(RODS - 1)].map(|x| place(V3::X * x).x);
                let on = (ends[0] - 0.4..ends[1] + 0.4).contains(&touch.at.x)
                    && (touch.at.y - self.bar()).abs() < 0.35 + touch.reach;
                self.hand.down(on.then_some(touch.at.y))
            }
            Phase::Move => {
                let from = self.hand.held?;
                // A long way for the hand is a short one for the rods.
                let gap = (from - touch.at.y) / (self.pile.high() * CELL);
                self.aim = (self.aim + gap).clamp(0.0, 1.0);
                self.hand.held = Some(touch.at.y);
                self.dropped = None;
                self.pile.rods.fill(self.aim);
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}
