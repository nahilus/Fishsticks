//! Atoms with one electron, two, three and so on, and what comes of the rule
//! that no two may be alike.

use super::{BAD, BLUE, GOOD, HALF, HIGH, Hand, SUN, big, choose, new_row_if_narrow};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, handle, words};
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, StrokeKind, Ui, Vec2};
use fs_core::constants::EV;
use fs_core::math::{TAU, cos, sin};
use fs_core::{Random, V3, v3};
use fs_laws::{Verdict, check_shells};
use fs_quantum::Shells;
use fs_quantum::shells::{MEASURED, NAMES};
use std::rc::Rc;

const NM: f64 = 1e-9;
const ALL: usize = NAMES.len();
const CENTRE: V3 = v3(-3.6, 0.5, 0.0);
/// Units for a nanometre.
const SCALE: f64 = 7.6;
/// The graph: left, right, foot, and units for an eV.
const GRAPH: [f64; 4] = [0.3, 6.3, -3.6, 0.082];
/// The boxes: left, lowest row, and from one row to the next.
const BOXES: [f64; 3] = [1.3, -0.35, 0.72];
const STEP: f64 = 0.02;
/// Steps from one picture of the electrons to the next.
const SNAP: u64 = 24;
const TINTS: [Color32; 4] = [BLUE, GOOD, SUN, BAD];

type Table = Rc<Vec<Option<Rc<Shells>>>>;

#[derive(Clone)]
pub struct Atoms {
    /// Electrons, and as many protons.
    count: usize,
    pauli: bool,
    /// Worked out so far, without the rule and with it.
    known: [Table; 2],
    step: u64,
    hand: Hand<()>,
}

pub fn shells() -> Box<dyn Lab> {
    let mut lab = Atoms { count: 3, pauli: true, known: Default::default(), step: 0, hand: Hand::default() };
    lab.know(3);
    Box::new(lab)
}

impl Atoms {
    fn know(&mut self, count: usize) -> Rc<Shells> {
        let pauli = self.pauli;
        let table = Rc::make_mut(&mut self.known[usize::from(pauli)]);
        table.resize(ALL, None);
        table[count - 1].get_or_insert_with(|| Rc::new(Shells::new(count, pauli))).clone()
    }

    fn atom(&self) -> Rc<Shells> {
        self.known[usize::from(self.pauli)][self.count - 1]
            .clone()
            .expect("it was worked out when it was chosen")
    }

    fn choose(&mut self, count: usize) {
        self.count = count.clamp(1, ALL);
        self.know(self.count);
    }

    fn draw_atom(&self, p: &Paper, painter: &Painter, atom: &Shells) {
        let unit = SCALE / NM;
        let middle = p.at(CENTRE);
        // Rings as bright as it is likely to find an electron at that distance.
        const RINGS: usize = 110;
        let far = 0.39 * NM;
        let wide = (far / RINGS as f64 * unit * p.camera.scale) as f32;
        let step = fs_core::math::ln(atom.radii[1] / atom.radii[0]);
        for i in 0..RINGS {
            let r = (i as f64 + 0.5) / RINGS as f64 * far;
            let k = (fs_core::math::ln(r / atom.radii[0]) / step) as usize;
            for s in &atom.shells {
                let chance = s.electrons as f64 * s.chance.get(k).copied().unwrap_or(0.0) * NM;
                let bright = (chance / 14.0).min(1.0) as f32 * 0.75;
                if bright > 0.01 {
                    let tint = TINTS[s.n - 1].gamma_multiply(bright);
                    painter.circle_stroke(
                        middle,
                        (r * unit * p.camera.scale) as f32,
                        Stroke::new(wide + 0.6, tint),
                    );
                }
            }
        }
        // Where they might be found just now.
        let mut dice = Random::new(self.step / SNAP * 977 + self.count as u64);
        for s in &atom.shells {
            for _ in 0..s.electrons {
                let mut left = dice.range(0.0, 1.0);
                let k = s.chance.iter().zip(&atom.radii).position(|(c, r)| {
                    left -= c * r * step;
                    left < 0.0
                });
                let r = k.map_or(0.0, |k| atom.radii[k]) * unit;
                // Seen from the front, some are nearer to the middle.
                let (a, up) = (dice.range(0.0, TAU), dice.range(-1.0, 1.0));
                let r = r * (1.0 - up * up).sqrt();
                let at = p.at(CENTRE + v3(cos(a), sin(a), 0.0) * r);
                painter.circle(at, 3.4, TINTS[s.n - 1], Stroke::new(1.0, CHALK));
            }
        }
        painter.circle(middle, 4.0, Color32::from_rgb(0xE2, 0x57, 0x4C), Stroke::new(1.0, CHALK));
        let edge = (atom.radius() * unit * p.camera.scale) as f32;
        painter.circle_stroke(middle, edge, Stroke::new(1.0, CHALK.gamma_multiply(0.5)));
        let (short, long) = NAMES[self.count - 1];
        let at = p.at(CENTRE + v3(0.0, 3.5, 0.0));
        big(painter, at, Align2::CENTER_CENTER, format!("{long} ({short})"), 20.0, CHALK);
        let at = p.at(CENTRE - v3(0.0, 3.25, 0.0));
        let text = format!("{} electrons, outer shell {:.2} nm away", self.count, atom.radius() / NM);
        let text = if self.count == 1 {
            text.replace("electrons, outer shell", "electron, on average")
        } else {
            text
        };
        words(painter, at, Align2::CENTER_TOP, text, CHALK);
    }

    /// Every state is half a box: one electron with spin up, one with spin down.
    fn draw_boxes(&self, p: &Paper, painter: &Painter, atom: &Shells) {
        let [left, foot, step] = BOXES;
        let side = 0.52;
        words(painter, p.at(v3(left - 0.9, 4.15, 0.0)), Align2::LEFT_CENTER, "Places for electrons", CHALK);
        for (row, (n, l)) in [(1, 0), (2, 0), (2, 1), (3, 0), (3, 1), (4, 0)].into_iter().enumerate() {
            let y = foot + step * row as f64;
            let shell = atom.shells.iter().find(|s| (s.n, s.l) == (n, l));
            let has = shell.map_or(0, |s| s.electrons);
            let ink = if has > 0 { TINTS[n - 1] } else { FAINT.gamma_multiply(0.6) };
            let label = format!("{n}{}", ["s", "p"][l]);
            words(painter, p.at(v3(left - 0.3, y, 0.0)), Align2::RIGHT_CENTER, label, ink);
            for k in 0..2 * l + 1 {
                let at = v3(left + side * (k as f64 + 0.5), y, 0.0);
                let square =
                    Rect::from_center_size(p.at(at), Vec2::splat(side as f32 * p.camera.scale as f32));
                painter.rect_stroke(square, 0.0, Stroke::new(1.3, ink), StrokeKind::Inside);
                if !self.pauli {
                    if has > 0 {
                        words(painter, square.center(), Align2::CENTER_CENTER, format!("{has}"), SUN);
                    }
                    continue;
                }
                // Each direction of the wave takes one before any takes two.
                for (spin, first) in [(1.0, k), (-1.0, 2 * l + 1 + k)] {
                    if has > first {
                        let x = at + v3(-0.1 * spin, -0.16 * spin, 0.0);
                        let long = p.at(x + v3(0.0, 0.32 * spin, 0.0)) - p.at(x);
                        painter.arrow(p.at(x), long, Stroke::new(1.8, SUN));
                    }
                }
            }
            if let Some(s) = shell {
                let at = p.at(v3(left + side * (2 * l + 1) as f64 + 0.2, y, 0.0));
                words(painter, at, Align2::LEFT_CENTER, format!("{:.1} eV", s.energy / EV), FAINT);
            }
        }
    }

    fn draw_graph(&self, p: &Paper, painter: &Painter) {
        let [left, right, foot, unit] = GRAPH;
        // Without the rule, atoms hold on much more tightly.
        let unit = if self.pauli { unit } else { unit * 0.0165 };
        let across = |k: usize| left + (right - left) * k as f64 / (ALL - 1) as f64;
        let at = |k: usize, e: f64| p.at(v3(across(k), foot + unit * e, 0.0));
        let ends = [p.at(v3(left - 0.15, foot, 0.0)), p.at(v3(right + 0.15, foot, 0.0))];
        painter.line_segment(ends, Stroke::new(1.0, FAINT));
        if self.pauli {
            let real = MEASURED.iter().enumerate().map(|(k, &e)| at(k, e)).collect();
            painter.line(real, Stroke::new(1.2, FAINT));
        }
        let table = &self.known[usize::from(self.pauli)];
        let dots: Vec<_> = table.iter().map_while(|a| a.as_ref()).enumerate().collect();
        let line = dots.iter().map(|(k, a)| at(*k, a.frees() / EV)).collect();
        painter.line(line, Stroke::new(1.8, SUN));
        for (k, a) in table.iter().enumerate().filter_map(|(k, a)| Some((k, a.as_ref()?))) {
            let spot = at(k, a.frees() / EV);
            if k + 1 == self.count {
                handle(painter, spot);
            } else {
                painter.circle_filled(spot, 3.0, SUN);
            }
        }
        for (k, (short, _)) in NAMES.iter().enumerate() {
            let ink = if k + 1 == self.count { SUN } else { FAINT };
            words(
                painter,
                at(k, 0.0) + Vec2::new(0.0, 3.0 + 11.0 * (k % 2) as f32),
                Align2::CENTER_TOP,
                *short,
                ink,
            );
        }
        let head = p.at(v3(left - 0.1, BOXES[1] - 0.55, 0.0));
        words(painter, head, Align2::LEFT_CENTER, "Energy to pull one electron off", CHALK);
        if self.pauli {
            let head = head + Vec2::new(0.0, 15.0);
            words(painter, head, Align2::LEFT_CENTER, "yellow: worked out here, grey: measured", FAINT);
        }
    }
}

impl Lab for Atoms {
    fn about(&self) -> &str {
        "Electrons are so alike that no two may do the same thing. Two fit on the lowest level, one with each \
         spin, and the next must go further out. So atoms have shells, and the outer one makes sodium wild and \
         neon calm. Slide along the elements, then switch the rule off."
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            if s == "no rule" || s == "rule" {
                self.pauli = s == "rule";
                self.know(self.count);
            } else if let Some(k) = NAMES.iter().position(|n| n.1.eq_ignore_ascii_case(s)) {
                self.choose(k + 1);
            }
        }
    }

    fn step(&mut self) {
        self.step += 1;
        // One more atom for the graph, until it has them all.
        let table = &self.known[usize::from(self.pauli)];
        if let Some(k) = (0..ALL).find(|&k| table.get(k).is_none_or(Option::is_none)) {
            self.know(k + 1);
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
        check_shells(&self.atom()).to_vec()
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let atom = self.atom();
        vec![
            ("Electrons", self.count as f64, ""),
            ("Energy to free one", atom.frees() / EV, "eV"),
            ("Distance of the outer shell", atom.radius() / NM, "nm"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn observer(&self) -> &str {
        "Nucleus"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let [left, right, foot, unit] = GRAPH;
        let k = self.count - 1;
        let y = foot + unit * self.atom().frees() / EV;
        let at = v3(left + (right - left) * k as f64 / (ALL - 1) as f64, y, 0.0);
        Some((camera.to_screen(at), "Slide this along to add electrons, one by one"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let atom = self.atom();
        self.draw_atom(&p, &inside, &atom);
        self.draw_boxes(&p, &inside, &atom);
        self.draw_graph(&p, &inside);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let mut to = self.count;
            ui.label("Electrons");
            if ui.button("−").clicked() {
                to -= 1;
            }
            if ui.button("+").clicked() {
                to += 1;
            }
            let to = to.clamp(1, ALL);
            let mut edit = Edit::None;
            if to != self.count {
                self.choose(to);
                edit = Edit::New;
            }
            new_row_if_narrow(ui);
            let rule =
                choose(ui, &mut self.pauli, &[(true, "No two alike"), (false, "What if they could be?")]);
            if rule != Edit::None {
                self.know(self.count);
                edit = rule;
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let [left, right, ..] = GRAPH;
        let under = |x: f64| {
            let k = (x - left) / (right - left) * (ALL - 1) as f64;
            k.round().clamp(0.0, (ALL - 1) as f64) as usize + 1
        };
        match touch.phase {
            Phase::Down => {
                let on = touch.at.x > left - 0.3 && touch.at.y < BOXES[1] - 0.4 && touch.at.y > -HALF.y;
                if !on {
                    return self.hand.down(None);
                }
                self.hand.down(Some(()));
                if under(touch.at.x) == self.count {
                    return Some(Edit::None);
                }
                self.choose(under(touch.at.x));
                self.hand.edit()
            }
            Phase::Move => {
                self.hand.held?;
                if under(touch.at.x) == self.count {
                    return Some(Edit::None);
                }
                self.choose(under(touch.at.x));
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}
