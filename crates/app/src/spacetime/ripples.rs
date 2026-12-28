//! Two black holes that circle, meet, and shake space.

use super::{BLUE, GOOD, HALF, HIGH, Hand, big, dark, either, new_row_if_narrow};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, words};
use crate::waves::slide;
use eframe::egui::{Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::constants::{NATURE, SUN_MASS};
use fs_core::math::{TAU, atan2, cos, sin};
use fs_core::{V3, v3};
use fs_curved::{Pair, Space};
use fs_laws::Verdict;
use fs_laws::curved::{check_pair, check_ripple};
use std::collections::VecDeque;

/// Seconds. Watching is this much slower than the real thing.
const STEP: f64 = 2.5e-4;
const SPEED: f64 = 0.05;
/// How long before they meet the scene opens, and how long after it goes on.
const BEFORE: f64 = 0.55;
const AFTER: f64 = 0.10;
/// 410 megaparsecs: 1.3 billion light-years.
const FAR: f64 = 410.0 * 3.0857e22;
/// The middle of the pair, the radius of what is drawn round it, and metres for a
/// unit.
const AT: V3 = v3(-2.95, 0.0, 0.0);
const ROUND: f64 = 3.7;
const METRES: f64 = 4.6e5;
/// Waves are drawn far shorter than they are: units that one goes in a second.
const DRAWN: f64 = 32.0;
/// The ring of dust, its radius, and how much more its stretch is drawn.
const DUST: V3 = v3(3.85, 2.1, 0.0);
const RING: f64 = 1.35;
const MORE: f64 = 0.28e21;
/// The curve of the stretch.
const CURVE: [V3; 2] = [v3(1.35, -3.7, 0.0), v3(6.4, -1.0, 0.0)];

#[derive(Clone)]
pub struct Ripples {
    /// Of each, in Suns.
    mass: [f64; 2],
    pair: Pair,
    start: Pair,
    /// Angle and size of the source, at each step so far.
    past: VecDeque<[f32; 2]>,
    /// The stretch at each step of this run.
    curve: Vec<f32>,
    step: u64,
    hand: Hand<usize>,
}

pub fn ripples() -> Box<dyn Lab> {
    let mass = [36.0, 29.0];
    let pair = begin(mass, None);
    let mut lab = Ripples {
        mass,
        pair,
        start: pair,
        past: VecDeque::new(),
        curve: vec![],
        step: 0,
        hand: Hand::default(),
    };
    lab.again(None);
    Box::new(lab)
}

/// Two that meet after `BEFORE`, or that are so far apart.
fn begin(mass: [f64; 2], apart: Option<f64>) -> Pair {
    let mut pair = Pair::new(mass.map(|m| m * SUN_MASS), 1e6);
    // The time that is left grows as the fourth power of the distance.
    pair.apart = apart.unwrap_or_else(|| 1e6 * (BEFORE / pair.left()).sqrt().sqrt());
    pair
}

impl Ripples {
    fn again(&mut self, apart: Option<f64>) {
        self.pair = begin(self.mass, apart);
        self.start = self.pair;
        self.curve.clear();
        // Waves that were sent before.
        let gone = |i: u32| f64::from(i) * STEP * self.pair.turning();
        self.past = (0..512).rev().map(|i| [(-gone(i)) as f32, self.strength()]).collect();
    }

    /// Of the waves now, against the loudest there could be.
    fn strength(&self) -> f32 {
        let loudest = 1.6e-21 * ((self.mass[0] + self.mass[1]) / 65.0);
        (self.pair.stretch(FAR) / loudest).min(1.3) as f32
    }

    /// Metres by which an arm of 4 km changes.
    fn arm(&self) -> f64 {
        0.5 * self.pair.stretch(FAR) * 4000.0
    }

    /// The spiral of waves around the two.
    fn draw_waves(&self, p: &Paper, painter: &Painter) {
        let (across, out) = (96, 60);
        let mut mesh = Mesh::default();
        for k in 0..=out {
            let r = ROUND * f64::from(k) / f64::from(out);
            // What is here now was sent this many steps ago.
            let ago = (r / DRAWN / STEP) as usize;
            let i = self.past.len().saturating_sub(1 + ago);
            let [angle, size] = self.past.get(i).copied().unwrap_or_default();
            let fade = (r / 0.9).min(1.0) * (1.0 - 0.55 * r / ROUND);
            for j in 0..=across {
                let a = TAU * f64::from(j) / f64::from(across);
                let h = cos(2.0 * (a - f64::from(angle))) * f64::from(size) * fade;
                let ink = if h > 0.0 {
                    Color32::from_rgb(0xFF, 0x9A, 0x5C).gamma_multiply((0.75 * h).min(1.0) as f32)
                } else {
                    Color32::from_rgb(0x5C, 0x9C, 0xFF).gamma_multiply((-0.75 * h).min(1.0) as f32)
                };
                mesh.colored_vertex(p.at(AT + v3(r * cos(a), r * sin(a), 0.0)), ink);
            }
        }
        let wide = across as u32 + 1;
        for k in 0..out as u32 {
            for j in 0..across as u32 {
                let i = j + wide * k;
                mesh.add_triangle(i, i + 1, i + wide);
                mesh.add_triangle(i + 1, i + wide, i + wide + 1);
            }
        }
        painter.add(Shape::mesh(mesh));
    }

    fn draw_curve(&self, p: &Paper, painter: &Painter) {
        let [low, high] = CURVE;
        let board = Rect::from_two_pos(p.at(low), p.at(high));
        painter.rect_filled(board, 6.0, Color32::from_rgb(0x1C, 0x25, 0x28));
        let middle = 0.5 * (low.y + high.y);
        painter.line_segment(
            [p.at(v3(low.x, middle, 0.0)), p.at(v3(high.x, middle, 0.0))],
            Stroke::new(1.0, FAINT.gamma_multiply(0.5)),
        );
        let steps = ((BEFORE + AFTER) / STEP) as usize;
        let shown = self.curve.len().min(steps);
        let from = self.curve.len() - shown;
        let line: Vec<Pos2> = self.curve[from..]
            .iter()
            .enumerate()
            .step_by(3)
            .map(|(i, h)| {
                let x = low.x + (high.x - low.x) * i as f64 / steps as f64;
                p.at(v3(x, middle + 0.42 * (high.y - low.y) * f64::from(*h) / 1.6e-21, 0.0))
            })
            .collect();
        painter.with_clip_rect(board.intersect(painter.clip_rect())).line(line, Stroke::new(1.8, GOOD));
        let at = board.left_top() + Vec2::new(7.0, 5.0);
        words(painter, at, Align2::LEFT_TOP, "Stretch measured on Earth", FAINT);
    }
}

impl Lab for Ripples {
    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "again" => self.again(None),
                "light" => {
                    self.mass = [10.0, 8.0];
                    self.again(None);
                }
                _ => {}
            }
        }
    }

    fn about(&self) -> &str {
        "Two black holes circle each other. They stir space itself, and the waves carry energy away, so the two \
         come closer, faster and faster, until they are one. On Earth, a ring of dust would be stretched one \
         way and squeezed the other. This one was heard in 2015. Drag a hole to begin further out."
    }

    fn step(&mut self) {
        self.step += 1;
        if self.hand.held.is_some() {
            return;
        }
        if self.pair.one.is_some_and(|t| t > AFTER) {
            self.again(None);
            return;
        }
        self.pair.advance(STEP);
        self.past.push_back([self.pair.angle.rem_euclid(TAU) as f32, self.strength()]);
        if self.past.len() > 512 {
            self.past.pop_front();
        }
        self.curve.push(self.pair.wave(FAR) as f32);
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
        // A real wave is too weak for the digits of a computer, so this one is
        // stronger by 10¹⁵. The stretch grows in step with it.
        let wave = Space::Wave { size: 1e-6, length: NATURE.c / self.pair.pitch() };
        let mut out: Vec<Verdict> = check_ripple(wave, 4000.0).into_iter().collect();
        if self.pair.one.is_none() {
            out.push(check_pair(&self.start, &self.pair));
        }
        out
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let apart = if self.pair.one.is_some() { 0.0 } else { self.pair.apart / 1000.0 };
        vec![
            ("Between the two", apart, "km"),
            ("Pitch of the waves", self.pair.pitch(), "Hz"),
            ("Stretch, in parts of 10²¹", self.pair.wave(FAR) * 1e21, ""),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        SPEED
    }

    fn observer(&self) -> &str {
        "The middle of the two"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let [x, y] = self.pair.places()[0];
        Some((camera.to_screen(AT + v3(x, y, 0.0) / METRES), "Wait for the end, then drag one further out"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        self.draw_waves(&p, &inside);
        let radius =
            |m: f64| (2.0 * NATURE.g * m * SUN_MASS / (NATURE.c * NATURE.c) / METRES * camera.scale) as f32;
        if self.pair.one.is_some() {
            dark(&inside, p.at(AT), radius(0.95 * (self.mass[0] + self.mass[1])));
        } else {
            for ([x, y], m) in self.pair.places().into_iter().zip(self.mass) {
                dark(&inside, p.at(AT + v3(x, y, 0.0) / METRES), radius(m).max(3.0));
            }
        }
        let now = if self.pair.one.is_some() {
            "They are one".to_owned()
        } else {
            let speed = 100.0 * (self.pair.speeds()[0] + self.pair.speeds()[1]);
            format!("{:.0} km apart, {speed:.0} % of light speed", self.pair.apart / 1000.0)
        };
        big(&inside, p.at(AT - V3::Y * (ROUND + 0.1)), Align2::CENTER_TOP, now, 14.0, CHALK);

        // Dust that rests, as rulers find it while the wave goes by.
        let h = self.pair.wave(FAR);
        let dust: Vec<Pos2> = (0..24)
            .map(|i| {
                let a = TAU * f64::from(i) / 24.0;
                let more = 0.5 * h * MORE;
                p.at(DUST + v3(RING * cos(a) * (1.0 + more), RING * sin(a) * (1.0 - more), 0.0))
            })
            .collect();
        let calm: Vec<Pos2> = (0..=60)
            .map(|i| {
                let a = TAU * f64::from(i) / 60.0;
                p.at(DUST + v3(cos(a), sin(a), 0.0) * RING)
            })
            .collect();
        super::broken(&inside, &calm, Stroke::new(1.0, FAINT.gamma_multiply(0.6)));
        for at in dust {
            inside.circle_filled(at, 4.0, BLUE);
        }
        let above = p.at(DUST + V3::Y * (RING + 0.62));
        words(&inside, above, Align2::CENTER_CENTER, "A ring of dust near Earth", CHALK);
        let proton = 1.68e-15 / self.arm().max(1e-30);
        let text = format!("Truly: 4 km change by 1/{} of a proton", crate::format::number(proton.round()));
        words(&inside, p.at(DUST - V3::Y * (RING + 0.55)), Align2::CENTER_CENTER, text, FAINT);
        self.draw_curve(&p, &inside);
        let pitch = format!("{:.0} waves a second", self.pair.pitch());
        let at = p.at(v3(CURVE[1].x, CURVE[0].y, 0.0)) + Vec2::new(-7.0, -4.0);
        words(&inside, at, Align2::RIGHT_BOTTOM, pitch, GOOD);
        let below = p.at(v3(0.5 * (CURVE[0].x + CURVE[1].x), CURVE[0].y, 0.0)) + Vec2::new(0.0, 6.0);
        let text = "Waves are drawn shorter than they are";
        words(&inside, below, Align2::CENTER_TOP, text, FAINT);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let [a, b] = &mut self.mass;
            let one = slide(ui, Icon::Ball, "Mass of the one, in Suns", a, 5.0..=80.0, "Suns");
            new_row_if_narrow(ui);
            let other = slide(ui, Icon::Disc, "Mass of the other, in Suns", b, 5.0..=80.0, "Suns");
            let edit = either(one, other);
            if edit != Edit::None {
                self.again(None);
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let near = |i: usize| {
                    let [x, y] = self.pair.places()[i];
                    (touch.at - AT - v3(x, y, 0.0) / METRES).length() < 0.45 + touch.reach
                };
                let what = (0..2).filter(|_| self.pair.one.is_none()).find(|&i| near(i));
                self.hand.down(what)
            }
            Phase::Move => {
                let i = self.hand.held?;
                let r = touch.at - AT;
                // Its share of the distance is the other's part of the mass.
                let share = self.mass[1 - i] / (self.mass[0] + self.mass[1]);
                let near = 1.2 * self.start.last();
                let wide = (r.length() * METRES / share).clamp(near, 1.5e6);
                self.again(Some(wide));
                let turn = if i == 0 { 0.0 } else { TAU / 2.0 };
                self.pair.angle = atan2(r.y, r.x) + turn;
                self.start.angle = self.pair.angle;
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
    fn they_meet_and_begin_again() {
        let mut lab = ripples();
        let (mut pitches, mut met) = (vec![], false);
        for i in 0..(0.7 / STEP) as usize {
            lab.step();
            let r = lab.readings();
            met |= r[0].1 == 0.0;
            if i % 400 == 0 && !met {
                pitches.push(r[1].1);
            }
            if i % 100 == 0 {
                for v in lab.laws(1e-3) {
                    assert_eq!(v.state(), fs_laws::State::Holds, "{v:?}");
                }
            }
        }
        // The pitch only goes up.
        assert!(met && pitches.windows(2).all(|w| w[1] > w[0]) && pitches.len() > 4, "{pitches:?}");
    }
}
