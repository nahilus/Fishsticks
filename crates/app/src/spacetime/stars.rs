//! The sky for someone who flies close to the speed of light.

use super::{HALF, HIGH, Hand, big};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::colour::{mixed, shown};
use crate::optics::{CHALK, FAINT, Paper, handle, words};
use crate::waves::slide_far;
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, Ui, Vec2};
use fs_core::math::{TAU, acos, cos, exp, ln, sin};
use fs_core::{Random, V3, v3};
use fs_laws::Verdict;
use fs_laws::curved::{check_seen, seen};
use fs_quantum::glow;
use std::sync::LazyLock;

const STEP: f64 = 1.0 / 60.0;
/// Degrees off the way ahead for a unit of the drawing.
const DEGREES: f64 = 21.0;
const FASTEST: f64 = 0.999;
/// The lever, and its two ends.
const LEVER: [V3; 2] = [v3(5.0, -3.0, 0.0), v3(5.0, 2.6, 0.0)];

struct Star {
    way: V3,
    /// Kelvin.
    heat: f64,
    /// Brightness for one at rest.
    bright: f64,
}

#[derive(Clone)]
pub struct Stars {
    speed: f64,
    /// It speeds up by itself until a hand takes the lever.
    drives: bool,
    /// Where the lever goes by itself in a lesson, from 0 to 1.
    goal: Option<f64>,
    step: u64,
    hand: Hand<()>,
}

pub fn stars() -> Box<dyn Lab> {
    Box::new(Stars { speed: 0.0, drives: true, goal: None, step: 0, hand: Hand::default() })
}

/// Right ascension in hours and declination in degrees of stars that make known
/// pictures, with their heat, and which are joined by lines.
const KNOWN: &[(f64, f64, f64, f64)] = &[
    // Orion: Betelgeuse, Bellatrix, the belt, Saiph, Rigel.
    (5.92, 7.4, 3600.0, 1.0),
    (5.42, 6.3, 22000.0, 0.7),
    (5.68, -1.9, 30000.0, 0.7),
    (5.60, -1.2, 27000.0, 0.7),
    (5.53, -0.3, 29000.0, 0.6),
    (5.80, -9.7, 26000.0, 0.6),
    (5.24, -8.2, 12000.0, 1.1),
    // The Plough.
    (11.06, 61.8, 4700.0, 0.7),
    (11.03, 56.4, 9400.0, 0.6),
    (11.90, 53.7, 9400.0, 0.6),
    (12.26, 57.0, 8600.0, 0.4),
    (12.90, 56.0, 9000.0, 0.7),
    (13.40, 54.9, 9000.0, 0.6),
    (13.79, 49.3, 15500.0, 0.7),
    // The Southern Cross.
    (12.44, -63.1, 24000.0, 0.8),
    (12.52, -57.1, 3600.0, 0.7),
    (12.80, -59.7, 27000.0, 0.8),
    (12.25, -58.7, 22000.0, 0.5),
    // Sirius, on its own.
    (6.75, -16.7, 9900.0, 1.6),
];
const LINES: &[(usize, usize)] = &[
    (0, 1),
    (0, 2),
    (1, 4),
    (2, 3),
    (3, 4),
    (2, 5),
    (4, 6),
    (7, 8),
    (8, 9),
    (9, 10),
    (10, 7),
    (10, 11),
    (11, 12),
    (12, 13),
    (14, 15),
    (16, 17),
];

fn on_sky(hours: f64, degrees: f64) -> V3 {
    // The ship flies towards a place between Orion and the Twins, so that Orion
    // is ahead and the others are at the sides and behind.
    let (turn, up) = (TAU * hours / 24.0, TAU * degrees / 360.0);
    let r = v3(cos(up) * cos(turn), cos(up) * sin(turn), sin(up));
    let (a, d) = (TAU * 6.1 / 24.0, TAU * 6.0 / 360.0);
    let ahead = v3(cos(d) * cos(a), cos(d) * sin(a), sin(d));
    let left = V3::Z.cross(ahead).normalize();
    v3(r.dot(ahead), r.dot(left), r.dot(ahead.cross(left)))
}

static SKY: LazyLock<Vec<Star>> = LazyLock::new(|| {
    let mut all: Vec<Star> =
        KNOWN.iter().map(|&(h, d, heat, bright)| Star { way: on_sky(h, d), heat, bright }).collect();
    let mut dice = Random::new(1905);
    for _ in 0..1500 {
        let (z, turn) = (dice.range(-1.0, 1.0), dice.range(0.0, TAU));
        let flat = (1.0_f64 - z * z).sqrt();
        let heat = 3000.0 * exp(dice.range(0.0, 1.0) * dice.range(0.0, 1.0) * ln(10.0));
        let bright = 0.05 / dice.range(0.08, 1.0);
        all.push(Star { way: v3(z, flat * cos(turn), flat * sin(turn)), heat, bright });
    }
    all
});

/// For glowing things: their colour, and how much of what eyes see they give.
struct Glow {
    colour: [f64; 3],
    seen: f64,
}

const COLDEST: f64 = 200.0;
const TIMES: f64 = 1.06;

static GLOW: LazyLock<Vec<Glow>> = LazyLock::new(|| {
    (0..130)
        .map(|i| {
            let heat = COLDEST * fs_core::math::pow(TIMES, f64::from(i));
            // For an eye, colours count by the share of each wavelength.
            let light = mixed(|wave| glow::glow(wave, heat));
            let most = light.iter().copied().fold(1e-300, f64::max);
            Glow { colour: light.map(|x| x / most), seen: light.iter().sum::<f64>() / 3.0 }
        })
        .collect()
});

fn glowing(heat: f64) -> &'static Glow {
    let i = (ln(heat / COLDEST) / ln(TIMES)).round().max(0.0) as usize;
    &GLOW[i.min(GLOW.len() - 1)]
}

/// The colour of a glow, and its strength over that of one with heat `usual`.
pub(super) fn hot(heat: f64, usual: f64) -> ([f64; 3], f64) {
    let g = glowing(heat);
    (g.colour, g.seen / glowing(usual).seen)
}

impl Stars {
    /// How hard it is pressed, from 0 to 1, by the way that speeds add up.
    fn lever(&self) -> f64 {
        rapidity(self.speed) / rapidity(FASTEST)
    }

    fn set(&mut self, lever: f64) {
        let e = exp(2.0 * lever.clamp(0.0, 1.0) * rapidity(FASTEST));
        self.speed = (e - 1.0) / (e + 1.0);
    }

    /// Where a direction is in the picture. Ahead is the middle, and what is behind
    /// is far out on every side.
    fn spot(way: V3) -> V3 {
        let off = acos(way.x.clamp(-1.0, 1.0)) * 360.0 / TAU;
        v3(-way.y, way.z, 0.0).normalize_or_zero() * (off / DEGREES)
    }

    fn handle_at(&self) -> V3 {
        LEVER[0] + (LEVER[1] - LEVER[0]) * self.lever()
    }
}

fn rapidity(v: f64) -> f64 {
    0.5 * ln((1.0 + v) / (1.0 - v))
}

impl Lab for Stars {
    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "rest" => (self.speed, self.drives, self.goal) = (0.0, false, None),
                "half" => (self.drives, self.goal) = (false, Some(rapidity(0.5) / rapidity(FASTEST))),
                "fast" => (self.drives, self.goal) = (false, Some(rapidity(0.95) / rapidity(FASTEST))),
                _ => {}
            }
        }
    }

    fn about(&self) -> &str {
        "You look ahead from a ship. The faster it flies, the more the stars crowd together in front, even \
         those that are behind you. They also turn blue and bright ahead, and red and dark at the sides, until \
         you cannot see them. Push the lever."
    }

    fn step(&mut self) {
        self.step += 1;
        if let Some(goal) = self.goal {
            let now = self.lever();
            self.set(now + (goal - now).clamp(-0.2 * STEP, 0.2 * STEP));
        }
        if self.drives {
            // Up to nearly light speed, a look around, and to rest again.
            let t = (self.step as f64 * STEP).rem_euclid(18.0);
            let push = if t < 9.0 { (t / 7.0).min(1.0) } else { ((18.0 - t) / 7.0).min(1.0) };
            self.set(0.5 * push * push * (3.0 - 2.0 * push));
        }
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
        check_seen(self.speed, 2.0)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let v = V3::X * self.speed;
        let beside = seen(v, V3::Y).0;
        vec![
            ("Speed", 100.0 * self.speed, "% of c"),
            ("Star that is beside you is seen at", acos(beside.x.clamp(-1.0, 1.0)) * 360.0 / TAU, "°"),
            ("Frequency from ahead, times", seen(v, V3::X).1, ""),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn observer(&self) -> &str {
        "You, in the ship"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(self.handle_at()), "Push the lever up to fly faster"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let v = V3::X * self.speed;
        let place = |way: V3| p.at(Self::spot(seen(v, way).0));
        // Rings that are 30° apart for someone at rest.
        for (deg, name) in [(30.0, ""), (60.0, ""), (90.0, "beside you"), (120.0, ""), (150.0, "")] {
            let a = TAU * deg / 360.0;
            let round = Self::spot(seen(v, v3(cos(a), sin(a), 0.0)).0).length() * camera.scale;
            let ink = FAINT.gamma_multiply(if name.is_empty() { 0.25 } else { 0.6 });
            inside.circle_stroke(p.at(V3::ZERO), round as f32, Stroke::new(1.0, ink));
            if !name.is_empty() {
                let at = p.at(V3::ZERO) + Vec2::new(0.0, round as f32 + 2.0);
                words(&inside, at, Align2::CENTER_TOP, name, FAINT);
            }
        }
        for &(a, b) in LINES {
            let line = [place(SKY[a].way), place(SKY[b].way)];
            inside.line_segment(line, Stroke::new(1.0, CHALK.gamma_multiply(0.35)));
        }
        for s in SKY.iter() {
            let (way, shift) = seen(v, s.way);
            // A glow stays a glow, hotter by the shift, and takes less of the sky.
            let (rest, now) = (glowing(s.heat), glowing(s.heat * shift));
            let light = s.bright * now.seen / rest.seen / (shift * shift);
            if light < 0.012 {
                continue;
            }
            let ink = shown(now.colour, (2.2 * light).min(1.0));
            let size = (1.1 + 1.5 * light.sqrt()).min(7.0) as f32;
            let at = p.at(Self::spot(way));
            if light > 1.0 {
                inside.circle_filled(at, 2.0 * size, ink.gamma_multiply(0.18));
            }
            inside.circle_filled(at, size, ink);
        }
        // The lever.
        let [low, high] = LEVER;
        inside.line_segment([p.at(low), p.at(high)], Stroke::new(5.0, Color32::from_rgb(0x3A, 0x48, 0x4D)));
        inside.line_segment([p.at(low), p.at(self.handle_at())], Stroke::new(5.0, super::BLUE));
        handle(&inside, p.at(self.handle_at()));
        let text = if self.speed > 0.99 {
            format!("{:.2} %", 100.0 * self.speed)
        } else {
            format!("{:.0} %", 100.0 * self.speed)
        };
        big(&inside, p.at(high + v3(0.0, 0.75, 0.0)), Align2::CENTER_CENTER, text, 20.0, CHALK);
        words(&inside, p.at(high + v3(0.0, 0.35, 0.0)), Align2::CENTER_CENTER, "of light speed", FAINT);
        let gamma = 1.0 / (1.0 - self.speed * self.speed).sqrt();
        let text = format!("A year on board is {gamma:.1} years at home");
        words(&inside, p.at(v3(-HALF.x + 0.25, -HALF.y + 0.2, 0.0)), Align2::LEFT_BOTTOM, text, CHALK);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal(|ui| {
            // What is missing to light speed says more than the speed.
            let mut left = 100.0 * (1.0 - self.speed);
            let hint = "How much is missing to the speed of light";
            let edit = slide_far(ui, Icon::Forward, hint, &mut left, 0.1..=100.0, "% below c");
            if edit != Edit::None {
                (self.speed, self.drives, self.goal) =
                    ((1.0 - left / 100.0).clamp(0.0, FASTEST), false, None);
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let [low, high] = LEVER;
                let on = (touch.at.x - low.x).abs() < 0.4 + touch.reach
                    && touch.at.y > low.y - 0.4
                    && touch.at.y < high.y + 0.4;
                self.hand.down(on.then_some(()))
            }
            Phase::Move => {
                self.hand.held?;
                (self.drives, self.goal) = (false, None);
                self.set((touch.at.y - LEVER[0].y) / (LEVER[1].y - LEVER[0].y));
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_come_forward_and_change_colour() {
        // At 0.95 c, a star beside the ship stands 18° from ahead.
        let (way, shift) = seen(V3::X * 0.95, V3::Y);
        assert!((acos(way.x) * 360.0 / TAU - 18.2).abs() < 0.1 && shift > 3.0);
        // Orion is ahead, and the Southern Cross is not.
        assert!(SKY[2].way.x > 0.95 && SKY[14].way.x < 0.3, "{} {}", SKY[2].way, SKY[14].way);
        let (red, blue) = (glowing(3000.0).colour, glowing(20000.0).colour);
        assert!(red[0] == 1.0 && red[2] < 0.5 && blue[2] == 1.0 && blue[0] < 0.8, "{red:?} {blue:?}");
    }
}
