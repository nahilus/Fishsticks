//! Throw things past a black hole.

use super::{BLUE, HALF, HIGH, Hand, SUN, arrow, big, choose};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, words};
use eframe::egui::{Align2, Color32, Painter, Pos2, Rect, Stroke, Ui, Vec2};
use fs_core::constants::{NATURE, SUN_MASS};
use fs_core::math::{TAU, atan2, cos, sin};
use fs_core::{V3, v3};
use fs_curved::{Hole, Path};
use fs_laws::{Verdict, check_fall};
use std::rc::Rc;

/// The one in the middle of our galaxy.
const HOLE: Hole = Hole { mass: 4.3e6 * SUN_MASS };
const STEP: f64 = 4.0;
/// Units of the drawing for the radius of the hole, and where it is.
const UNIT: f64 = 0.36;
const AT: V3 = v3(0.6, -0.2, 0.0);
/// Drawn length of an arrow for something at half of the speed of light.
const PULL: f64 = 2.6;
const TRAIL: usize = 1400;
const FAR: f64 = 60.0;
/// Seconds of far clocks from one tick of a thing's own clock to the next.
const TICK: f64 = 120.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Ship,
    Light,
}

#[derive(Clone)]
struct Thrown {
    path: Path,
    trail: Rc<Vec<[f32; 2]>>,
    /// The orbit that Newton would give, all of it.
    newton: Rc<Vec<[f32; 2]>>,
}

#[derive(Clone)]
pub struct Around {
    all: Vec<Thrown>,
    what: What,
    step: u64,
    /// Where the finger went down, and where it is.
    hand: Hand<(V3, V3)>,
}

pub fn hole() -> Box<dyn Lab> {
    let mut lab = Around { all: vec![], what: What::Ship, step: 0, hand: Hand::default() };
    lab.throw(v3(9.0, 0.0, 0.0), v3(0.0, 0.246, 0.0), What::Ship);
    Box::new(lab)
}

fn place(r: V3) -> V3 {
    AT + r * (UNIT / HOLE.edge())
}

/// Newton's ellipse, or his open curve, for the same start.
fn newton(r: V3, v: V3) -> Vec<[f32; 2]> {
    let pull = HOLE.pull();
    let spin = r.cross(v).z;
    if spin.abs() < 1e-3 * r.length() * v.length() || spin == 0.0 {
        return vec![];
    }
    // The vector that points to the closest place, as long as e.
    let e = v.cross(V3::Z * spin) / pull - r.normalize();
    let size = spin * spin / pull;
    let (long, turn) = (e.length(), atan2(e.y, e.x));
    let mut out = vec![];
    for i in 0..=240 {
        let angle = TAU * f64::from(i) / 240.0 - TAU / 2.0;
        let under = 1.0 + long * cos(angle);
        if under > 0.02 {
            let far = size / under / HOLE.edge();
            if far < FAR {
                out.push([(far * cos(angle + turn)) as f32, (far * sin(angle + turn)) as f32]);
            }
        }
    }
    out
}

impl Around {
    /// From a place in radii of the hole, with a velocity in parts of c.
    fn throw(&mut self, r: V3, v: V3, what: What) {
        let r = r * HOLE.edge();
        let (path, newton) = match what {
            What::Ship => (Path::thrown(HOLE, r, v * NATURE.c), newton(r, v * NATURE.c)),
            What::Light => (Path::flash(HOLE, r, v), vec![]),
        };
        if self.all.len() >= 6 {
            self.all.remove(0);
        }
        self.all.push(Thrown { path, trail: Rc::default(), newton: Rc::new(newton) });
    }

    /// Velocity that a pull of the finger gives, in parts of c.
    fn speed(from: V3, to: V3) -> V3 {
        let v = (to - from) * (0.5 / PULL);
        v.clamp_length_max(0.95)
    }

    fn latest(&self) -> Option<&Path> {
        self.all.iter().rev().map(|t| &t.path).find(|p| !p.light)
    }
}

impl Lab for Around {
    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "circle" => self.throw(v3(1.5, 0.0, 0.0), V3::Y, What::Light),
                "fall" => self.throw(v3(0.0, -4.0, 0.0), v3(0.2, 0.0, 0.0), What::Ship),
                _ => {}
            }
        }
    }

    fn about(&self) -> &str {
        "Far from a black hole, things fall as they do round the Sun. Close to it, orbits turn into flowers, \
         light goes round corners, and clocks almost stop. Pull anywhere to throw a ship, or a flash of light."
    }

    fn step(&mut self) {
        self.step += 1;
        for t in &mut self.all {
            if t.path.r.length() > FAR * HOLE.edge() {
                continue;
            }
            t.path.advance(STEP);
            let at = t.path.r / HOLE.edge();
            let trail = Rc::make_mut(&mut t.trail);
            if !t.path.fallen() {
                trail.push([at.x as f32, at.y as f32]);
            }
            if trail.len() > TRAIL {
                trail.remove(0);
            }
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
        // The latest says the most. The others are checked for anything broken.
        let mut out: Vec<Verdict> = vec![];
        for t in self.all.iter().rev() {
            for v in check_fall(&t.path) {
                match out.iter_mut().find(|o| o.law == v.law) {
                    Some(old) if v.residual() > v.tolerance => *old = v,
                    Some(_) => {}
                    None => out.push(v),
                }
            }
        }
        out
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let c = NATURE.c;
        let (far, speed, own) = self
            .latest()
            .map_or((0.0, 0.0, 0.0), |p| (p.r.length() / HOLE.edge(), p.speed_here().length() / c, p.own()));
        vec![
            ("Distance, in radii of the hole", far, ""),
            ("Speed, for someone who hovers there", 100.0 * speed, "% of c"),
            ("Clock of the ship", own, "s"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        900.0
    }

    fn observer(&self) -> &str {
        "Hole, by far clocks"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(AT + v3(-3.0, -1.4, 0.0)), "Pull from here and let go, to throw a ship"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let unit = (camera.scale * UNIT) as f32;
        let middle = p.at(AT);
        // Where light can circle, and the last place where a ship can.
        for (r, text) in [(1.5, "light can circle here"), (3.0, "last steady orbit")] {
            let ring: Vec<Pos2> = (0..=90)
                .map(|i| p.at(AT + fs_core::math::turn(V3::X * (r * UNIT), TAU * f64::from(i) / 90.0)))
                .collect();
            let line = Stroke::new(1.0, FAINT.gamma_multiply(0.8));
            inside.extend(eframe::egui::Shape::dashed_line(&ring, line, 4.0, 5.0));
            if r > 2.0 && camera.scale > 40.0 {
                let at = middle + Vec2::new(0.0, r as f32 * unit + 3.0);
                words(&inside, at, Align2::CENTER_TOP, text, FAINT.gamma_multiply(0.9));
            }
        }
        for i in 1..=5 {
            let wide = unit * (1.0 + 0.09 * i as f32);
            inside.circle_filled(middle, wide, Color32::from_rgb(0xFF, 0xB3, 0x5C).gamma_multiply(0.10));
        }
        inside.circle(middle, unit, Color32::BLACK, Stroke::new(1.4, Color32::from_rgb(0xFF, 0xC9, 0x85)));
        let at = |q: &[f32; 2]| p.at(AT + v3(f64::from(q[0]), f64::from(q[1]), 0.0) * UNIT);
        let last = self.all.iter().rposition(|t| !t.path.light);
        for (i, t) in self.all.iter().enumerate() {
            let ink = if t.path.light { SUN } else { BLUE };
            if Some(i) == last && t.newton.len() > 1 {
                let all: Vec<Pos2> = t.newton.iter().map(at).collect();
                inside.extend(eframe::egui::Shape::dashed_line(&all, Stroke::new(1.2, FAINT), 5.0, 6.0));
            }
            let old = if Some(i) == last || t.path.light { 0.85 } else { 0.35 };
            inside.line(t.trail.iter().map(at).collect(), Stroke::new(1.6, ink.gamma_multiply(old)));
            if t.path.fallen() || t.path.r.length() > FAR * HOLE.edge() {
                continue;
            }
            let here = p.at(place(t.path.r));
            if t.path.light {
                inside.circle_filled(here, 4.0, SUN);
                continue;
            }
            // A clock for a ship. Its hand turns once in some minutes of its own.
            inside.circle(here, 9.0, Color32::from_rgb(0xEA, 0xF4, 0xFA), Stroke::new(2.0, BLUE));
            let turn = (t.path.own() / (4.0 * TICK)).fract() as f32 * std::f32::consts::TAU;
            inside.line_segment(
                [here, here + 7.0 * Vec2::angled(turn - 1.571)],
                Stroke::new(1.8, Color32::BLACK),
            );
        }
        if let Some((from, to)) = self.hand.held {
            let v = Self::speed(from, to);
            let ink = if self.what == What::Light { SUN } else { BLUE };
            arrow(&inside, p.at(from), p.at(from + v * (PULL / 0.5)), Stroke::new(3.0, ink));
            let text = match self.what {
                What::Ship => format!("{:.0} % of light speed", 100.0 * v.length()),
                What::Light => "light".into(),
            };
            words(&inside, p.at(from) + Vec2::new(0.0, 14.0), Align2::CENTER_TOP, text, CHALK);
        }
        if let Some(t) = last.map(|i| &self.all[i]) {
            let at = p.at(v3(HALF.x - 0.25, -HALF.y + 0.2, 0.0));
            if t.path.fallen() {
                let text = "From far away, it never quite gets in";
                big(&inside, at, Align2::RIGHT_BOTTOM, text, 14.0, SUN);
            } else {
                let own = 100.0 * t.path.own() / t.path.t.max(1.0);
                let text = format!("Its clock has run at {own:.0} % of ours");
                words(&inside, at, Align2::RIGHT_BOTTOM, text, CHALK);
            }
            let at = p.at(v3(-HALF.x + 0.25, -HALF.y + 0.2, 0.0));
            words(&inside, at, Align2::LEFT_BOTTOM, "Dashed: Newton's orbit", FAINT);
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            // Which one to throw is not a change of the scene.
            choose(ui, &mut self.what, &[(What::Ship, "Ship"), (What::Light, "Light")]);
            ui.separator();
            if ui.button("Many rays").on_hover_text("Light from the left, side by side").clicked() {
                self.all.clear();
                for y in [2.0, 2.65, 3.4, 4.6, 6.5, 9.0] {
                    self.throw(v3(-17.0, y, 0.0), V3::X, What::Light);
                }
                return Edit::New;
            }
            if ui.button("Clear").clicked() && !self.all.is_empty() {
                self.all.clear();
                return Edit::New;
            }
            Edit::None
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let off = (touch.at - AT).length() / UNIT;
                let free = off > 1.6 && touch.at.x.abs() < HALF.x && touch.at.y.abs() < HALF.y;
                self.hand.down(free.then_some((touch.at, touch.at)))
            }
            Phase::Move => {
                let held = self.hand.held.as_mut()?;
                held.1 = touch.at;
                Some(Edit::None)
            }
            Phase::Up => {
                let (from, to) = self.hand.held.take()?;
                if (to - from).length() < 0.12 {
                    return Some(Edit::None);
                }
                self.throw((from - AT) / UNIT, Self::speed(from, to), self.what);
                Some(Edit::New)
            }
        }
    }
}
