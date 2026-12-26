//! A ball rolls back from a hill that is too high. An electron may get through.

use super::{BLUE, GOOD, HALF, HIGH, Hand, SUN, big};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, dashes, handle, words};
use crate::waves::slide;
use eframe::egui::{Align2, Color32, Mesh, Painter, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::constants::{ELECTRON_MASS as M, EV};
use fs_core::{Random, V3, v3};
use fs_laws::{Verdict, check_barrier, check_line};
use fs_quantum::Line;

const NM: f64 = 1e-9;
const SIDE: f64 = 0.025 * NM;
const STEP: f64 = 4e-17;
/// Points of the whole line, of each soaking end, and up to the hill.
const POINTS: usize = 760;
const SOAK: usize = 140;
const HILL: usize = 400;
const WIDEST: f64 = 0.9 * NM;
const TALLEST: f64 = 2.2;
/// Units of the drawing for a nanometre along, and for an eV up.
const ALONG: f64 = 1.08;
const UP: f64 = 1.05;
/// Feet of the two pictures: the ball's and the electron's.
const FEET: [f64; 2] = [0.75, -3.5];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Grip {
    Top,
    Side,
}

#[derive(Clone)]
pub struct Tunnel {
    line: Line,
    /// In eV and metres.
    height: f64,
    thick: f64,
    /// In eV.
    energy: f64,
    flight: u64,
    /// How many were found on the far side, and how many flew.
    through: u32,
    flown: u32,
    dice: Random,
    hand: Hand<Grip>,
}

pub fn tunnel() -> Box<dyn Lab> {
    let mut lab = Tunnel {
        line: Line::new(M, SIDE, STEP, vec![0.0; POINTS]).open_ends(SOAK, 0.5 * EV),
        height: 1.5,
        thick: 0.45 * NM,
        energy: 1.0,
        flight: 0,
        through: 0,
        flown: 0,
        dice: Random::new(1928),
        hand: Hand::default(),
    };
    lab.fire();
    Box::new(lab)
}

fn hill(height: f64, thick: f64) -> Vec<f64> {
    // The last point is as high as the part of it that is covered.
    let at = |i: usize| {
        let part = if i < HILL { 0.0 } else { (thick / SIDE - (i - HILL) as f64).clamp(0.0, 1.0) };
        height * EV * part
    };
    (0..POINTS).map(at).collect()
}

fn across(x: f64) -> f64 {
    (x / NM - (HILL as f64 * SIDE / NM)) * ALONG
}

impl Tunnel {
    fn fire(&mut self) {
        self.line.shape(hill(self.height, self.thick));
        let p = (2.0 * M * self.energy * EV).sqrt();
        self.line.packet((HILL as f64 - 165.0) * SIDE, 0.75 * NM, p);
        self.flight = 0;
    }

    fn afresh(&mut self) {
        (self.through, self.flown) = (0, 0);
        self.fire();
    }

    /// Chance of being past the hill by now.
    fn past(&self) -> f64 {
        let edge = HILL as f64 * SIDE + self.thick;
        self.line.gone()[1] + self.line.between(edge, POINTS as f64 * SIDE + SIDE)
    }

    /// A ball with the same energy, on a hill with the same height, whose sides
    /// are not quite upright. Its place, and whether it came back.
    fn ball(&self) -> f64 {
        let t = self.flight as f64 * STEP;
        let speed = (2.0 * self.energy * EV / M).sqrt();
        let (from, edge) = (across((HILL as f64 - 165.0) * SIDE), -0.24);
        let gone = speed * t / NM * ALONG;
        if self.energy >= self.height {
            return from + gone;
        }
        let way = edge - from;
        if gone < way { from + gone } else { edge - (gone - way) }
    }
}

impl Lab for Tunnel {
    fn about(&self) -> &str {
        "A ball without enough energy rolls back from a hill, always. An electron is a wave, which fades \
         inside the hill but may not be gone at the far side. Phones and USB sticks store data this way. \
         Drag the hill thinner."
    }

    fn step(&mut self) {
        self.line.step();
        self.flight += 1;
        if self.line.probability() < 0.03 {
            // By now it is on one side or the other. Look which.
            let [back, on] = self.line.gone();
            self.flown += 1;
            self.through += u32::from(self.dice.range(0.0, back + on) < on);
            self.fire();
        }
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
        // Finer points than those of the moving wave, for a sharper answer.
        let side = 0.005 * NM;
        let flat = |l: f64| vec![self.height * EV; (l / side).round() as usize];
        all.extend(check_barrier(flat, side, M, self.height * EV, self.thick, self.energy * EV));
        all
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Chance past the hill", 100.0 * self.past(), "%"),
            ("Average energy", self.line.mean_energy() / EV, "eV"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        5e-15
    }

    fn stage(&mut self, step: &fs_session::Step) {
        if step.show.iter().any(|s| s == "thick") {
            self.thick = WIDEST;
            self.afresh();
        }
    }

    fn observer(&self) -> &str {
        "Hill"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = v3(self.thick / NM * ALONG, FEET[1] + 0.5 * UP * self.height, 0.0);
        Some((camera.to_screen(at), "Drag this side in. How thin until it gets through?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let earth = Color32::from_rgb(0x4B, 0x5A, 0x55);
        let wide = self.thick / NM * ALONG;
        for foot in FEET {
            let ground = Rect::from_two_pos(p.at(v3(-HALF.x, foot, 0.0)), p.at(v3(HALF.x, foot - 0.12, 0.0)));
            inside.rect_filled(ground, 0.0, earth);
            let top = foot + UP * self.height;
            let slope = if foot == FEET[0] { 0.1 } else { 0.0 };
            let all = [(-slope, foot), (0.0, top), (wide, top), (wide + slope, foot)];
            let all = all.map(|(x, y)| p.at(v3(x, y, 0.0))).to_vec();
            inside.add(Shape::convex_polygon(all, earth, Stroke::new(1.4, CHALK)));
            // How high its energy could take it.
            let y = foot + UP * self.energy;
            let ends = [p.at(v3(-HALF.x + 0.2, y, 0.0)), p.at(v3(HALF.x - 0.2, y, 0.0))];
            dashes(&inside, ends[0], ends[1], Stroke::new(1.2, SUN.gamma_multiply(0.7)));
        }
        let at = p.at(v3(HALF.x - 0.2, FEET[0] + UP * self.energy, 0.0)) - Vec2::new(0.0, 4.0);
        words(&inside, at, Align2::RIGHT_BOTTOM, "Its energy", SUN);
        let r = 0.2;
        let ball = p.at(v3(self.ball(), FEET[0] + r, 0.0));
        inside.circle(
            ball,
            (r * camera.scale) as f32,
            Color32::from_rgb(0xE2, 0x57, 0x4C),
            Stroke::new(1.4, CHALK),
        );
        // The electron: the chance of finding it at each place.
        let mut cloud = Mesh::default();
        let mut edge = vec![];
        let foot = FEET[1];
        for i in SOAK / 2..POINTS - SOAK / 2 {
            let x = across(self.line.place(i));
            let y = foot + 2.1 * self.line.psi()[i].square() / 5.6e8;
            cloud.colored_vertex(p.at(v3(x, foot, 0.0)), BLUE.gamma_multiply(0.2));
            cloud.colored_vertex(p.at(v3(x, y, 0.0)), BLUE.gamma_multiply(0.65));
            edge.push(p.at(v3(x, y, 0.0)));
            let k = cloud.vertices.len() as u32;
            if k > 2 {
                cloud.add_triangle(k - 4, k - 3, k - 2);
                cloud.add_triangle(k - 3, k - 2, k - 1);
            }
        }
        inside.add(Shape::mesh(cloud));
        inside.line(edge, Stroke::new(2.0, BLUE));
        let past = 100.0 * self.past();
        let text = if past < 1.0 && past > 0.0 { format!("{past:.2} %") } else { format!("{past:.0} %") };
        big(&inside, p.at(v3(4.6, -1.5, 0.0)), Align2::CENTER_CENTER, text, 24.0, GOOD);
        let at = p.at(v3(4.6, -1.5, 0.0)) + Vec2::new(0.0, 17.0);
        words(&inside, at, Align2::CENTER_TOP, "chance on this side", CHALK);
        if self.flown > 0 {
            let at = at + Vec2::new(0.0, 17.0);
            let text = format!("found here: {} of {}", self.through, self.flown);
            words(&inside, at, Align2::CENTER_TOP, text, FAINT);
        }
        let name = |foot: f64, text: &str| {
            let at = p.at(v3(-HALF.x + 0.2, foot - 0.17, 0.0));
            words(&inside, at, Align2::LEFT_TOP, text, CHALK);
        };
        name(FEET[0], "A ball");
        name(FEET[1], "An electron");
        handle(&inside, p.at(v3(wide, foot + 0.5 * UP * self.height, 0.0)));
        handle(&inside, p.at(v3(wide / 2.0, foot + UP * self.height, 0.0)));
        let at = p.at(v3(wide / 2.0, foot - 0.17, 0.0));
        words(&inside, at, Align2::CENTER_TOP, format!("{:.2} nm", self.thick / NM), FAINT);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal(|ui| {
            let slid = slide(ui, Icon::Energy, "Energy of the electron", &mut self.energy, 0.5..=2.0, "eV");
            if slid != Edit::None {
                self.afresh();
            }
            slid
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let wide = self.thick / NM * ALONG;
        match touch.phase {
            Phase::Down => {
                let top = FEET[1] + UP * self.height;
                let near = |x: f64, y: f64| (touch.at - v3(x, y, 0.0)).length();
                let (a, b) = (near(wide / 2.0, top), near(wide, FEET[1] + 0.5 * UP * self.height));
                let grip = if a < b { Grip::Top } else { Grip::Side };
                self.hand.down((a.min(b) < 0.3 + touch.reach).then_some(grip))
            }
            Phase::Move => {
                match self.hand.held? {
                    Grip::Top => self.height = ((touch.at.y - FEET[1]) / UP).clamp(0.2, TALLEST),
                    Grip::Side => self.thick = (touch.at.x / ALONG * NM).clamp(0.05 * NM, WIDEST),
                }
                self.afresh();
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}
