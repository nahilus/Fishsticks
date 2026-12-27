//! Draw a valley, and see which energies an electron may have in it.

use super::{BLUE, HALF, HIGH, Hand, SUN, choose, either};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, words};
use eframe::egui::{Align2, Color32, Mesh, Painter, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::constants::{ELECTRON_MASS as M, EV};
use fs_core::{V3, v3};
use fs_laws::{Trap as Known, Verdict, check_levels, check_line};
use fs_quantum::{Level, Line, levels};
use std::rc::Rc;

const POINTS: usize = 199;
const SIDE: f64 = 1e-11;
const STEP: f64 = 2e-17;
/// The picture: half its width, its foot, and electronvolts to its top.
const WIDE: f64 = 6.0;
const FOOT: f64 = -3.7;
const TOP: f64 = 3.9;
const MOST: f64 = 4.0;
const LEVELS: usize = 6;
/// ½mω²x² is 4 eV at the edges.
const OMEGA: f64 = 1.186e15;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Outline {
    Box,
    Spring,
    Two,
    Well,
    Own,
}

#[derive(Clone)]
pub struct Trap {
    line: Line,
    levels: Rc<Vec<Level>>,
    shape: Outline,
    /// Where the finger was, in points along and eV.
    hand: Hand<(f64, f64)>,
}

pub fn trap() -> Box<dyn Lab> {
    let mut lab = Trap {
        line: Line::new(M, SIDE, STEP, valley(Outline::Two)),
        levels: Rc::default(),
        shape: Outline::Two,
        hand: Hand::default(),
    };
    lab.solve();
    lab.throw();
    Box::new(lab)
}

fn valley(shape: Outline) -> Vec<f64> {
    let half = (POINTS + 1) as f64 / 2.0;
    let at = |i: usize| {
        let x = (i + 1) as f64 / half - 1.0;
        let metres = x * half * SIDE;
        EV * match shape {
            Outline::Box | Outline::Own => 0.0,
            Outline::Spring => (0.5 * M * OMEGA * OMEGA * metres * metres / EV).min(MOST),
            // A hump between two hollows.
            Outline::Two => 1.6 * (1.0 - (x / 0.22) * (x / 0.22)).max(0.0),
            Outline::Well => {
                if x.abs() < 0.5 {
                    0.0
                } else {
                    2.0
                }
            }
        }
    };
    (0..POINTS).map(at).collect()
}

fn high(energy: f64) -> f64 {
    FOOT + (TOP - FOOT) * energy / (MOST * EV)
}

impl Trap {
    fn solve(&mut self) {
        self.levels = Rc::new(levels(self.line.energy(), SIDE, M, LEVELS));
    }

    /// An electron on the left, with a push to the right.
    fn throw(&mut self) {
        let energy = self.line.energy();
        // Where it is lowest on the left half.
        let low = (20..90).min_by(|&a, &b| energy[a].total_cmp(&energy[b])).unwrap_or(50);
        let at = if self.shape == Outline::Two { 50 } else { low.max(45) };
        self.line.packet((at + 1) as f64 * SIDE, 1.4e-10, (2.0 * M * 0.3 * EV).sqrt());
    }

    /// Let it sit on one level.
    fn settle(&mut self, k: usize) {
        let level = self.levels[k].clone();
        self.line.set(|x| level.wave[((x / SIDE).round() as usize - 1).min(POINTS - 1)].into());
    }

    /// The level it sits on, if any.
    fn sits(&self) -> Option<usize> {
        self.levels.iter().position(|l| {
            let (mut re, mut im) = (0.0, 0.0);
            for (z, w) in self.line.psi().iter().zip(&l.wave) {
                re += z.re * w * SIDE;
                im += z.im * w * SIDE;
            }
            re * re + im * im > 0.999
        })
    }

    fn known(&self) -> Option<Known> {
        let width = (POINTS + 1) as f64 * SIDE;
        match self.shape {
            Outline::Box => Some(Known::Box { width }),
            Outline::Spring => Some(Known::Spring { omega: OMEGA, top: MOST * EV }),
            Outline::Well => Some(Known::Well { width: 0.5 * width, height: 2.0 * EV }),
            Outline::Two | Outline::Own => None,
        }
    }

    /// The place of the handle of a level, on the right.
    fn knob(&self, k: usize) -> V3 {
        v3(WIDE + 0.4, high(self.levels[k].energy), 0.0)
    }
}

impl Lab for Trap {
    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            let narrow = |i: usize| if (50..POINTS - 50).contains(&i) { 0.0 } else { MOST * EV };
            let energy = match s.as_str() {
                "box" => {
                    self.shape = Outline::Box;
                    valley(self.shape)
                }
                "narrow" => {
                    self.shape = Outline::Own;
                    (0..POINTS).map(narrow).collect()
                }
                _ => continue,
            };
            self.line.shape(energy);
            self.solve();
            self.throw();
        }
    }

    fn about(&self) -> &str {
        "An electron in a trap is a wave, and only waves that fit can stay. So its energy can only have \
         certain values, the lines. Draw your own valley with a finger, or tap a number to put it on a line."
    }

    fn step(&mut self) {
        self.line.step();
    }

    fn step_size(&self) -> f64 {
        STEP
    }

    fn step_number(&self) -> u64 {
        self.line.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        let mut all = check_line(&self.line);
        all.extend(self.known().and_then(|k| check_levels(&self.levels, k, M, SIDE)));
        all
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let [middle, spread] = self.line.spread();
        vec![
            ("Average energy", self.line.mean_energy() / EV, "eV"),
            ("Average place", middle * 1e9, "nm"),
            ("Spread of place, Δx", spread * 1e9, "nm"),
            ("Lowest level", self.levels[0].energy / EV, "eV"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        4e-15
    }

    fn observer(&self) -> &str {
        "Trap"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(v3(1.6, -2.9, 0.0)), "Draw here with a finger to shape the valley"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let along = |i: f64| WIDE * (2.0 * (i + 1.0) / (POINTS + 1) as f64 - 1.0);
        let bottom = -HALF.y;
        // Ground, and the two walls.
        let earth = Color32::from_rgb(0x3E, 0x4C, 0x48);
        let mut ground = Mesh::default();
        let mut line = vec![p.at(v3(-WIDE, high(self.line.energy()[0]), 0.0))];
        for i in 0..=POINTS + 1 {
            let u = self.line.energy()[i.saturating_sub(1).min(POINTS - 1)];
            let x = along(i as f64 - 1.0);
            ground.colored_vertex(p.at(v3(x, bottom, 0.0)), earth);
            ground.colored_vertex(p.at(v3(x, high(u), 0.0)), earth);
            line.push(p.at(v3(x, high(u), 0.0)));
            if i > 0 {
                let k = 2 * i as u32;
                ground.add_triangle(k - 2, k - 1, k);
                ground.add_triangle(k - 1, k, k + 1);
            }
        }
        // The electron, as a cloud: |ψ|².
        let most = 2.6e9;
        let base = high(self.line.mean_energy());
        let mut cloud = Mesh::default();
        let mut edge = vec![];
        for (i, z) in self.line.psi().iter().enumerate() {
            let x = along(i as f64);
            let tall = 1.7 * z.square() / most;
            cloud.colored_vertex(p.at(v3(x, base, 0.0)), BLUE.gamma_multiply(0.15));
            cloud.colored_vertex(p.at(v3(x, base + tall, 0.0)), BLUE.gamma_multiply(0.7));
            edge.push(p.at(v3(x, base + tall, 0.0)));
            if i > 0 {
                let k = 2 * i as u32;
                cloud.add_triangle(k - 2, k - 1, k);
                cloud.add_triangle(k - 1, k, k + 1);
            }
        }
        inside.add(Shape::mesh(ground));
        inside.line(line, Stroke::new(2.0, CHALK));
        for s in [-1.0, 1.0] {
            let side = Rect::from_two_pos(
                p.at(v3(s * WIDE, bottom, 0.0)),
                p.at(v3(s * (WIDE + 0.09), TOP + 0.4, 0.0)),
            );
            inside.rect_filled(side, 0.0, CHALK);
        }
        let sits = self.sits();
        for (k, l) in self.levels.iter().enumerate() {
            if l.energy > 1.06 * MOST * EV {
                continue;
            }
            let y = high(l.energy);
            let ink = if sits == Some(k) { SUN } else { FAINT };
            inside.line_segment([p.at(v3(-WIDE, y, 0.0)), p.at(v3(WIDE, y, 0.0))], Stroke::new(1.3, ink));
            let wave = |(i, w): (usize, &f64)| p.at(v3(along(i as f64), y + 0.26 * w / 4e4, 0.0));
            let ink = Stroke::new(1.2, ink.gamma_multiply(0.75));
            inside.line(l.wave.iter().enumerate().map(wave).collect(), ink);
        }
        inside.add(Shape::mesh(cloud));
        inside.line(edge, Stroke::new(2.0, BLUE));
        // Knobs, kept apart where levels are close together.
        let mut last = f32::MAX;
        for k in 0..self.levels.len() {
            let r = self.knob(k);
            if r.y > TOP + 0.4 {
                continue;
            }
            let mut at = p.at(r);
            at.y = at.y.min(last - 19.0);
            last = at.y;
            let on = sits == Some(k);
            let fill = if on { SUN } else { Color32::from_rgb(0x2A, 0x35, 0x33) };
            inside.circle(at, 8.5, fill, Stroke::new(1.4, CHALK));
            let ink = if on { Color32::BLACK } else { CHALK };
            words(&inside, at, Align2::CENTER_CENTER, format!("{}", k + 1), ink);
        }
        let at = p.at(v3(-WIDE, bottom, 0.0)) + Vec2::new(8.0, -6.0);
        words(&inside, at, Align2::LEFT_BOTTOM, "2 nm wide, about ten atoms", CHALK);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let shapes = [
                (Outline::Two, "Two hollows"),
                (Outline::Box, "Box"),
                (Outline::Spring, "Spring"),
                (Outline::Well, "Low walls"),
            ];
            let edit = choose(ui, &mut self.shape, &shapes);
            if edit != Edit::None {
                self.line.shape(valley(self.shape));
                self.solve();
                self.throw();
            }
            let push = ui.button("Push it").on_hover_text("Start again on the left, moving right").clicked();
            if push {
                self.throw();
            }
            either(edit, if push { Edit::New } else { Edit::None })
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let spot = |r: V3| {
            let i = (r.x / WIDE + 1.0) * (POINTS + 1) as f64 / 2.0 - 1.0;
            let e = (r.y - FOOT) / (TOP - FOOT) * MOST;
            (i, e.clamp(0.0, MOST))
        };
        match touch.phase {
            Phase::Down => {
                if touch.at.x > WIDE - 0.05 {
                    self.hand.down(None);
                    let shown = |k: &usize| self.levels[*k].energy < 1.06 * MOST * EV;
                    let off = |k: &usize| (self.knob(*k) - touch.at).length();
                    let near = (0..self.levels.len()).filter(shown).min_by(|a, b| off(a).total_cmp(&off(b)));
                    let k = near.filter(|k| off(k) < 0.4 + touch.reach)?;
                    self.settle(k);
                    return Some(Edit::New);
                }
                let on = touch.at.x.abs() < WIDE && (-HALF.y..TOP + 0.4).contains(&touch.at.y);
                self.hand.down(on.then(|| spot(touch.at)))
            }
            Phase::Move => {
                let (from, old) = self.hand.held?;
                let (to, new) = spot(touch.at);
                let mut energy = self.line.energy().to_vec();
                // Some points beyond the finger, and none behind, where the line is drawn.
                let (a, b) = if to < from { (to - 2.5, from) } else { (from, to + 2.5) };
                for (i, u) in energy.iter_mut().enumerate() {
                    let i = i as f64;
                    if (a..=b).contains(&i) {
                        let part = if from == to { 1.0 } else { ((i - from) / (to - from)).clamp(0.0, 1.0) };
                        *u = (old + (new - old) * part) * EV;
                    }
                }
                self.line.shape(energy);
                self.shape = Outline::Own;
                self.solve();
                self.hand.held = Some((to, new));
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
    fn it_stays_on_a_level_until_the_valley_changes() {
        let mut lab = Trap {
            line: Line::new(M, SIDE, STEP, valley(Outline::Spring)),
            levels: Rc::default(),
            shape: Outline::Spring,
            hand: Hand::default(),
        };
        lab.solve();
        for k in 0..4 {
            lab.settle(k);
            (0..500).for_each(|_| lab.step());
            assert_eq!(lab.sits(), Some(k));
        }
        lab.throw();
        assert_eq!(lab.sits(), None);
    }
}
