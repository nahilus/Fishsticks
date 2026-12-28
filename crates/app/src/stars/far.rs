//! How far a star is: from how it shifts as we go round the Sun, and from how
//! faint it is.

use super::{
    Align2, BLUE, CHALK, FAINT, GOOD, HALF, HIGH, Hand, Paper, SUN, Stroke, Vec2, big, dashes, digits,
    handle, round, shine, words,
};
use crate::camera::Camera;
use crate::format::number;
use crate::lab::{Edit, Lab, Phase, Touch};
use eframe::egui::{Color32, Painter, Rect};
use fs_core::{Random, V3, v3};
use fs_laws::{Verdict, check_far};
use fs_stars::sky::{ARCSECOND, Far};
use fs_stars::{AU, LIGHT_YEAR, PARSEC, YEAR};

const STEP: f64 = YEAR / 360.0;
/// Seen from above: the Sun, and how large the path of the Earth is drawn.
const SUN_AT: V3 = v3(-3.3, -2.7, 0.0);
const PATH: f64 = 0.95;
/// Heights in the drawing for the nearest and the furthest place of the star.
const NEAR: [f64; 2] = [-0.9, 2.1];
const LONG: [f64; 2] = [4.0, 34.0];
/// The view through a telescope: middle, radius, and units for one arcsecond.
const VIEW: V3 = v3(3.35, 1.0, 0.0);
const WIDE: f64 = 2.45;
const FINE: f64 = 1.9;

/// Known stars, by their distance in light years.
const KNOWN: [(f64, &str); 5] =
    [(4.37, "Alpha Centauri"), (8.6, "Sirius"), (11.5, "Procyon"), (16.7, "Altair"), (25.0, "Vega")];

#[derive(Clone)]
pub struct Distance {
    far: Far,
    hand: Hand<f64>,
}

pub fn far() -> Box<dyn Lab> {
    Box::new(Distance { far: Far::new(8.6 * LIGHT_YEAR), hand: Hand::default() })
}

impl Distance {
    fn years(&self) -> f64 {
        self.far.distance / LIGHT_YEAR
    }

    fn high(years: f64) -> f64 {
        NEAR[0] + (NEAR[1] - NEAR[0]) * (years - LONG[0]) / (LONG[1] - LONG[0])
    }

    fn star(&self) -> V3 {
        v3(SUN_AT.x, Self::high(self.years()), 0.0)
    }

    /// The same power from everywhere, so that only distance matters.
    fn size(&self) -> f64 {
        0.055 + 0.17 * (self.far.bright() * 2.0).sqrt().min(1.5)
    }

    fn draw_above(&self, p: &Paper, painter: &Painter) {
        let sun = p.at(SUN_AT);
        let unit = p.camera.scale;
        painter.circle_stroke(sun, (PATH * unit) as f32, Stroke::new(1.2, FAINT));
        shine(painter, sun, (0.22 * unit) as f32, 5772.0);
        let star = self.star();
        let earth = SUN_AT + round(self.far.angle) * PATH;
        // The line of sight, on to the far stars behind.
        let far = 3.55;
        let behind = |from: V3| from + (star - from) * ((far - from.y) / (star.y - from.y));
        for side in [-1.0, 1.0] {
            let from = SUN_AT + V3::X * (side * PATH);
            dashes(painter, p.at(from), p.at(behind(from)), Stroke::new(1.0, FAINT.gamma_multiply(0.6)));
        }
        painter.line_segment([p.at(earth), p.at(behind(earth))], Stroke::new(1.6, BLUE));
        painter.circle_filled(p.at(earth), (0.13 * unit) as f32, BLUE);
        words(painter, p.at(earth) + Vec2::new(9.0, 9.0), Align2::LEFT_TOP, "Earth", BLUE);
        for (years, name) in KNOWN {
            let at = p.at(v3(SUN_AT.x + 1.35, Self::high(years), 0.0));
            painter.line_segment([at, at + Vec2::new(6.0, 0.0)], Stroke::new(1.2, FAINT));
            let text = if painter.clip_rect().width() > 420.0 {
                format!("{name}, {} light years", number(years))
            } else {
                name.to_owned()
            };
            words(painter, at + Vec2::new(9.0, 0.0), Align2::LEFT_CENTER, text, FAINT);
        }
        shine(painter, p.at(star), (0.13 * unit) as f32, 7000.0);
        handle(painter, p.at(star));
        let foot = p.at(SUN_AT - V3::Y * 1.15);
        words(painter, foot, Align2::CENTER_TOP, "From above, not to scale", FAINT);
    }

    fn draw_view(&self, p: &Paper, painter: &Painter) {
        let unit = p.camera.scale;
        let middle = p.at(VIEW);
        let r = (WIDE * unit) as f32;
        painter.circle(middle, r, Color32::from_rgb(0x08, 0x0C, 0x14), Stroke::new(2.0, CHALK));
        let mut dice = Random::new(1838);
        for _ in 0..46 {
            let (x, y) = (dice.range(-1.0, 1.0), dice.range(-1.0, 1.0));
            if x * x + y * y < 0.9 {
                let at = p.at(VIEW + v3(x, y, 0.0) * WIDE);
                painter.circle_filled(at, dice.range(0.7, 1.7) as f32, FAINT);
            }
        }
        // Where it stands in the course of a year.
        let spot = |angle: f64| {
            let mut there = self.far.clone();
            there.angle = angle;
            VIEW + V3::X * (there.shift() / ARCSECOND * FINE)
        };
        let [a, b] = [0.0, std::f64::consts::PI].map(|a| p.at(spot(a)));
        painter.line_segment([a, b], Stroke::new(1.0, SUN.gamma_multiply(0.5)));
        for q in [a, b] {
            painter.line_segment(
                [q - Vec2::new(0.0, 7.0), q + Vec2::new(0.0, 7.0)],
                Stroke::new(1.0, SUN.gamma_multiply(0.7)),
            );
        }
        shine(painter, p.at(spot(self.far.angle)), (self.size() * unit) as f32, 7000.0);
        let top = p.at(VIEW + V3::Y * (WIDE + 0.12));
        words(painter, top, Align2::CENTER_BOTTOM, "In your telescope", CHALK);
    }
}

impl Lab for Distance {
    fn about(&self) -> &str {
        "Close one eye, then the other: your finger jumps against the wall behind it. In half a year we move \
         300 million km, and near stars jump against far ones. The nearer, the more. Drag the star."
    }

    fn step(&mut self) {
        self.far.step(STEP);
    }

    fn step_size(&self) -> f64 {
        STEP
    }

    fn step_number(&self) -> u64 {
        self.far.count
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_far(&self.far)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Direction of the star", self.far.shift() / ARCSECOND, "arcseconds"),
            ("Light, against 3.26 light years", 100.0 * self.far.bright(), "%"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        YEAR / 5.0
    }

    fn observer(&self) -> &str {
        "Sun"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(self.star()), "Pull me closer"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "near" => self.far.put(4.37 * LIGHT_YEAR),
                "twice" => self.far.put(8.74 * LIGHT_YEAR),
                _ => {}
            }
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(-HALF, HALF);
        let inside = p.within(room);
        self.draw_above(&p, &inside);
        self.draw_view(&p, &inside);
        let line = |x: f64, name: &str, value: String, ink: Color32| {
            let at = p.at(v3(x, -2.55, 0.0));
            words(&inside, at, Align2::LEFT_BOTTOM, name, FAINT);
            big(&inside, at, Align2::LEFT_TOP, value, 17.0, ink);
        };
        // Half of the whole way, which is what the formula takes.
        let angle = AU / self.far.distance / ARCSECOND;
        // On a phone there is no room for the whole word.
        let unit = if crate::optics::letters(&inside) < 1.0 { "arcsec" } else { "arcseconds" };
        line(0.9, "Shift", format!("{angle:.2} {unit}"), SUN);
        line(3.8, "So it is this far", format!("{} light years", number(digits(self.years(), 3))), GOOD);
        // A coin 2 cm wide that looks as large as this shift.
        let coin = 0.02 / (angle * ARCSECOND) / 1e3;
        let text = format!(
            "Like a coin {coin:.0} km away. Its light: {:.1} % of that at {:.2} light years",
            100.0 * self.far.bright(),
            PARSEC / LIGHT_YEAR
        );
        let at = p.at(v3(0.9, -3.3, 0.0));
        super::lines(&inside, at, p.at(v3(6.6, 0.0, 0.0)).x - at.x, text, FAINT);
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let off = touch.at - self.star();
                self.hand.down((off.length() < 0.5 + touch.reach).then_some(off.y))
            }
            Phase::Move => {
                let gap = self.hand.held?;
                let part = ((touch.at.y - gap - NEAR[0]) / (NEAR[1] - NEAR[0])).clamp(0.0, 1.0);
                let mut years = LONG[0] + (LONG[1] - LONG[0]) * part;
                // Close to a known one, take that one.
                if let Some(k) = KNOWN.iter().find(|k| (k.0 - years).abs() < 0.35) {
                    years = k.0;
                }
                self.far.put(years * LIGHT_YEAR);
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}
