//! Throw things past a black hole.

use super::{
    BLUE, HALF, HIGH, Hand, SUN, arrow, big, broken, choose, clock, dark, either, flash, new_row_if_narrow,
};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, words};
use crate::waves::slide;
use eframe::egui::{Align2, Color32, Painter, Pos2, Rect, Stroke, Ui, Vec2};
use fs_core::constants::{NATURE, SUN_MASS};
use fs_core::math::{TAU, atan2, cos, sin};
use fs_core::{V3, v3};
use fs_curved::{Frame, Hole, Path, circles_of_light, last_circle};
use fs_laws::curved::check_dragging;
use fs_laws::{Verdict, check_fall};
use std::rc::Rc;

/// The one in the middle of our galaxy, but without a spin.
const HOLE: Hole = Hole::round(4.3e6 * SUN_MASS);
/// The most spin that the slider gives. 1 is out of reach for real ones too.
const FASTEST: f64 = 0.98;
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
    hole: Hole,
    step: u64,
    /// Where the finger went down, and where it is.
    hand: Hand<(V3, V3)>,
}

pub fn hole() -> Box<dyn Lab> {
    let mut lab = Around { all: vec![], what: What::Ship, hole: HOLE, step: 0, hand: Hand::default() };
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
        // Close to a hole that spins, nobody can stand still to throw.
        if r.length() < 1.02 * self.hole.edge() || Frame::hovering(self.hole.into(), r).is_none() {
            return;
        }
        let (path, newton) = match what {
            What::Ship => (Path::thrown(self.hole, r, v * NATURE.c), newton(r, v * NATURE.c)),
            What::Light => (Path::flash(self.hole, r, v), vec![]),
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

    /// The mass stays, and all that flew is gone, as it flew round another hole.
    fn set_spin(&mut self, spin: f64) {
        self.hole.spin = spin;
        self.all.clear();
    }

    /// From r to the distance on the map, in radii of a hole that does not spin.
    fn on_map(&self, r: f64) -> f64 {
        (r * r + self.hole.turn() * self.hole.turn()).sqrt() / HOLE.edge()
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
                "spin" => {
                    self.set_spin(0.95);
                    self.throw(v3(4.0, 0.0, 0.0), V3::ZERO, What::Ship);
                }
                _ => {}
            }
        }
    }

    fn about(&self) -> &str {
        "Far from a black hole, things fall as they do round the Sun. Close to it, orbits turn into flowers, \
         light goes round corners, and clocks almost stop. If the hole spins, it drags everything round with it. \
         Pull anywhere to throw a ship, or a flash of light."
    }

    fn step(&mut self) {
        self.step += 1;
        for t in &mut self.all {
            if t.path.r().length() > FAR * HOLE.edge() {
                continue;
            }
            t.path.advance(STEP);
            let at = t.path.r() / HOLE.edge();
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
            for v in check_fall(&t.path).into_iter().chain(check_dragging(&t.path)) {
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
        let (far, speed, own) = self.latest().map_or((0.0, 0.0, 0.0), |p| {
            (p.r().length() / HOLE.edge(), p.speed_here().map_or(0.0, |v| v.length() / c), p.own())
        });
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
        let [near, far] = circles_of_light(self.hole);
        let spins = self.hole.spin > 0.0;
        let light = if spins { "light can circle here, against the spin" } else { "light can circle here" };
        let rings = [(near, ""), (far, light), (last_circle(self.hole), "last steady orbit")];
        for (i, (r, text)) in rings.into_iter().enumerate() {
            if i == 0 && !spins {
                continue;
            }
            let r = self.on_map(r);
            let ring: Vec<Pos2> = (0..=90)
                .map(|i| p.at(AT + fs_core::math::turn(V3::X * (r * UNIT), TAU * f64::from(i) / 90.0)))
                .collect();
            broken(&inside, &ring, Stroke::new(1.0, FAINT.gamma_multiply(0.8)));
            if (r > 2.4 || (spins && i == 1)) && camera.scale > 40.0 {
                let at = middle + Vec2::new(0.0, r as f32 * unit + 3.0);
                words(&inside, at, Align2::CENTER_TOP, text, FAINT.gamma_multiply(0.9));
            }
        }
        if spins {
            // In here, nothing can keep from going round.
            let wide = self.on_map(HOLE.edge()) as f32 * unit;
            inside.circle_filled(middle, wide, Color32::from_rgb(0x8A, 0x6C, 0xD8).gamma_multiply(0.35));
        }
        let size = self.on_map(self.hole.horizon()) as f32 * unit;
        dark(&inside, middle, size);
        if spins {
            // How fast it turns, slowed down as all here is.
            let turn = self.hole.spin * 0.5 * NATURE.c / self.hole.horizon() * self.step as f64 * STEP;
            for k in 0..3 {
                let from = turn + TAU * f64::from(k) / 3.0;
                let arc: Vec<Pos2> = (0..=8)
                    .map(|i| {
                        let a = (from + 0.09 * f64::from(i)) as f32;
                        middle + size * 0.72 * Vec2::new(a.cos(), -a.sin())
                    })
                    .collect();
                inside.line(arc, Stroke::new(2.0, Color32::from_rgb(0xB8, 0xA0, 0xF0)));
            }
        }
        let at = |q: &[f32; 2]| p.at(AT + v3(f64::from(q[0]), f64::from(q[1]), 0.0) * UNIT);
        let last = self.all.iter().rposition(|t| !t.path.light);
        for (i, t) in self.all.iter().enumerate() {
            let ink = if t.path.light { SUN } else { BLUE };
            if Some(i) == last && t.newton.len() > 1 {
                let all: Vec<Pos2> = t.newton.iter().map(at).collect();
                broken(&inside, &all, Stroke::new(1.2, FAINT));
            }
            let old = if Some(i) == last || t.path.light { 0.85 } else { 0.35 };
            inside.line(t.trail.iter().map(at).collect(), Stroke::new(1.6, ink.gamma_multiply(old)));
            if t.path.fallen() || t.path.r().length() > FAR * HOLE.edge() {
                continue;
            }
            let here = p.at(place(t.path.r()));
            if t.path.light {
                flash(&inside, here, 1.0);
                continue;
            }
            // A clock for a ship. Its hand turns once in some minutes of its own.
            clock(&inside, here, 9.0, t.path.own() / (4.0 * TICK), BLUE);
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
            let mut edit = Edit::None;
            if ui.button("Many rays").on_hover_text("Light from the left, side by side").clicked() {
                self.all.clear();
                for y in [2.0, 2.65, 3.4, 4.6, 6.5, 9.0] {
                    self.throw(v3(-17.0, y, 0.0), V3::X, What::Light);
                }
                edit = Edit::New;
            }
            if ui.button("Clear").clicked() && !self.all.is_empty() {
                self.all.clear();
                edit = Edit::New;
            }
            new_row_if_narrow(ui);
            let mut spin = 100.0 * self.hole.spin;
            let hint = "How fast the hole spins, of the most that is possible";
            let turned = slide(ui, Icon::Spin, hint, &mut spin, 0.0..=100.0 * FASTEST, "%");
            if turned != Edit::None {
                self.set_spin(spin / 100.0);
            }
            either(edit, turned)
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
