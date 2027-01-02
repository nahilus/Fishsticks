//! Crystals so small that their size sets their colour, as in many TVs.

use super::land::EARTH;
use super::{BLUE, HALF, HIGH, Hand, SUN, big};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::colour::{name, pure, shown};
use crate::optics::{CHALK, FAINT, Paper, handle, words};
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, Vec2};
use fs_core::constants::{ELECTRON_MASS, EPSILON_0, EV, NATURE};
use fs_core::math::{PI, cos, sin};
use fs_core::{V3, v3};
use fs_laws::{Trap, Verdict, check_levels};
use fs_quantum::levels;
use fs_quantum::levels::in_box;

const NM: f64 = 1e-9;
/// Cadmium selenide: the gap of a large crystal in eV, how heavy an electron and
/// the hole it leaves seem in it, and how it weakens electric fields.
const GAP: f64 = 1.74;
const LIGHT: f64 = 0.13 * ELECTRON_MASS;
const HOLE: f64 = 0.45 * ELECTRON_MASS;
const WEAKER: f64 = 10.6;
const RANGE: [f64; 2] = [1.75 * NM, 4.5 * NM];
/// Units of the drawing for a nanometre.
const SCALE: f64 = 0.62;
const CENTRE: V3 = v3(-2.6, -0.4, 0.0);
/// The landscape: left, right, where the hole's begins, and units for an eV.
const LADDER: [f64; 4] = [1.7, 6.3, -2.35, 1.3];
/// Units for a nanometre there, and how high its walls are drawn.
const ACROSS: f64 = 0.42;
const WALL: f64 = 1.35;
const LAMP: f64 = 450e-9;
const STEP: f64 = 2e-10;
/// It takes about 20 ns to shine, so this many steps go by between flashes.
const TURN: u64 = 100;
/// Vials to compare, by radius.
const VIALS: [f64; 5] = [1.85 * NM, 2.15 * NM, 2.45 * NM, 2.85 * NM, 3.9 * NM];

#[derive(Clone)]
pub struct Dots {
    radius: f64,
    step: u64,
    hand: Hand<()>,
}

pub fn dots() -> Box<dyn Lab> {
    Box::new(Dots { radius: 3.9 * NM, step: 0, hand: Hand::default() })
}

/// Energy of the light, by Brus's formula. An electron in a ball has the levels
/// of one in a box as long as the radius; so has the hole. Their pull on each
/// other takes a little off.
fn energy(radius: f64) -> f64 {
    let pull = 1.786 * NATURE.e * NATURE.e / (4.0 * PI * EPSILON_0 * WEAKER * radius);
    GAP * EV + in_box(1, radius, LIGHT) + in_box(1, radius, HOLE) - pull
}

fn wave(radius: f64) -> f64 {
    NATURE.h * NATURE.c / energy(radius)
}

fn tint(radius: f64) -> Color32 {
    shown(pure(wave(radius)), 1.0)
}

impl Dots {
    /// 0 to 1 over a turn: light comes in, the electron is up, light goes out.
    fn part(&self) -> f64 {
        (self.step % TURN) as f64 / TURN as f64
    }

    /// The landscape through the middle of the crystal, as on the bench: above for
    /// the electron, and below, upside down, for the hole that it leaves.
    fn draw_ladder(&self, p: &Paper, painter: &Painter) {
        let [left, right, foot, unit] = LADDER;
        let x = 0.5 * (left + right);
        let half = self.radius / NM * ACROSS;
        let y = |e: f64| foot + unit * e;
        let block = |a: [f64; 2], b: [f64; 2]| {
            let room = Rect::from_two_pos(p.at(v3(a[0], a[1], 0.0)), p.at(v3(b[0], b[1], 0.0)));
            painter.rect_filled(room, 0.0, EARTH);
        };
        let up = in_box(1, self.radius, LIGHT) / EV;
        let down = in_box(1, self.radius, HOLE) / EV;
        let lifted = (0.2..0.62).contains(&self.part());
        for (s, floor, level) in [(1.0, GAP, up), (-1.0, 0.0, down)] {
            let (floor, top) = (y(floor), y(floor) + s * WALL);
            block([left, floor], [right, floor - s * 0.14]);
            block([left, floor], [x - half, top]);
            block([x + half, floor], [right, top]);
            let (a, b) = (x - half, x + half);
            let edge = [(left, top), (a, top), (a, floor), (b, floor), (b, top), (right, top)];
            painter.line(edge.map(|(x, y)| p.at(v3(x, y, 0.0))).to_vec(), Stroke::new(2.0, CHALK));
            let line = floor + s * unit * level;
            let ends = [p.at(v3(a, line, 0.0)), p.at(v3(b, line, 0.0))];
            painter.line_segment(ends, Stroke::new(1.6, SUN));
            let wave = |i: i32| {
                let d = f64::from(i) / 30.0;
                let high = if i == 0 { 1.0 } else { sin(PI * d) / (PI * d) };
                p.at(v3(x + d * half, line + s * 0.5 * high * high, 0.0))
            };
            let ink = if lifted { BLUE } else { FAINT.gamma_multiply(0.6) };
            painter.line((-30..=30).map(wave).collect(), Stroke::new(2.0, ink));
        }
        let (high, low) = (y(GAP + up), y(-down));
        let at = v3(x, if lifted { high } else { low }, 0.0);
        painter.circle(p.at(at), 6.5, BLUE, Stroke::new(1.4, CHALK));
        if (0.62..0.9).contains(&self.part()) {
            let (a, b) = (p.at(v3(x, high - 0.1, 0.0)), p.at(v3(x, low + 0.2, 0.0)));
            painter.arrow(a, b - a, Stroke::new(3.0, tint(self.radius)));
        }
        let text = format!("{:.2} eV", energy(self.radius) / EV);
        words(painter, p.at(v3(x + 0.2, y(0.5 * GAP), 0.0)), Align2::LEFT_CENTER, text, CHALK);
        let under = p.at(v3(x, y(0.0) - WALL, 0.0)) + Vec2::new(0.0, 6.0);
        words(painter, under, Align2::CENTER_TOP, "Energy, straight through the crystal", FAINT);
    }
}

impl Lab for Dots {
    fn about(&self) -> &str {
        "Every crystal here is made of the same stuff. Only its size sets the colour of its light: squeeze \
         the electron into less room, and its energy goes up. Screens use such crystals for pure colours."
    }

    fn step(&mut self) {
        self.step += 1;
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
        const N: usize = 160;
        let side = self.radius / (N + 1) as f64;
        let found = levels(&[0.0; N], side, LIGHT, 3);
        check_levels(&found, Trap::Box { width: self.radius }, LIGHT, side).into_iter().collect()
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Width of the crystal", 2.0 * self.radius / NM, "nm"),
            ("Energy of its light", energy(self.radius) / EV, "eV"),
            ("Wavelength of its light", wave(self.radius) / NM, "nm"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        1e-8
    }

    fn observer(&self) -> &str {
        "Crystal"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = CENTRE + v3(self.radius / NM * SCALE, 0.0, 0.0);
        Some((camera.to_screen(at), "Drag the edge in. What colour does it turn?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let unit = (camera.scale * SCALE) as f32;
        let r = self.radius / NM;
        let (middle, ink, part) = (p.at(CENTRE), tint(self.radius), self.part());
        let lit = if (0.62..1.0).contains(&part) { 1.0 - (part - 0.62) / 0.38 } else { 0.0 };
        for i in 1..=5 {
            let wide = (r as f32 + 0.16 * i as f32) * unit;
            inside.circle_filled(middle, wide, ink.gamma_multiply(0.05 + 0.10 * lit as f32));
        }
        inside.circle(middle, r as f32 * unit, Color32::from_rgb(0x1E, 0x28, 0x2A), Stroke::new(2.0, ink));
        // Atoms, 0.3 nm apart or so, two kinds by turns.
        let gap = 0.42;
        let count = (r / gap) as i32 + 1;
        for i in -count..=count {
            for k in -count..=count {
                let shift = if k % 2 == 0 { 0.0 } else { 0.5 };
                let at = v3((f64::from(i) + shift) * gap, f64::from(k) * gap * 0.866, 0.0);
                if at.length() > r - 0.12 {
                    continue;
                }
                let kind = if (i + k).rem_euclid(2) == 0 { 0x7A } else { 0x55 };
                let at = p.at(CENTRE + at * SCALE);
                inside.circle_filled(at, 0.10 * unit, Color32::from_gray(kind).gamma_multiply(0.7));
            }
        }
        // The lowest wave in a ball, sin(πr/R)/r, squared.
        for i in (1..=24).rev() {
            let x = f64::from(i) / 24.0;
            let high = sin(PI * x) / (PI * x);
            inside.circle_filled(
                middle,
                (x * r) as f32 * unit,
                BLUE.gamma_multiply(0.09 * (high * high) as f32),
            );
        }
        // Blue light in, light of its own out.
        let wiggle = |from: V3, way: V3, tint: Color32| {
            let across = v3(-way.y, way.x, 0.0);
            let spot = |i: i32| {
                let x = f64::from(i) / 40.0;
                let tall = 0.13 * sin(26.0 * x) * sin(PI * x);
                p.at(from + way * (1.3 * x) + across * tall)
            };
            inside.line((0..=40).map(spot).collect(), Stroke::new(2.4, tint));
        };
        let edge = r * SCALE;
        if part < 0.2 {
            let x = -3.6 + (3.6 - edge) * (part / 0.2);
            wiggle(CENTRE + v3(x - 1.0, -1.2 * (1.0 - part / 0.2), 0.0), V3::X, shown(pure(LAMP), 1.0));
        }
        if part > 0.66 {
            let turn = 0.6 + 2.2 * (self.step / TURN) as f64;
            let way = v3(cos(turn), sin(turn), 0.0);
            wiggle(CENTRE + way * (edge + 5.0 * (part - 0.66)), way, ink);
        }
        let grip = p.at(CENTRE + v3(edge, 0.0, 0.0));
        handle(&inside, grip);
        let nm = wave(self.radius) / NM;
        let at = p.at(CENTRE + v3(0.0, 2.75, 0.0));
        big(
            &inside,
            at,
            Align2::CENTER_BOTTOM,
            name(wave(self.radius)),
            20.0,
            ink.lerp_to_gamma(Color32::WHITE, 0.35),
        );
        let under = p.at(CENTRE - v3(0.0, 2.85, 0.0));
        words(
            &inside,
            under,
            Align2::CENTER_TOP,
            format!("{:.1} nm wide, light of {nm:.0} nm", 2.0 * r),
            CHALK,
        );
        self.draw_ladder(&p, &inside);
        // The same stuff in five sizes.
        for (i, v) in VIALS.iter().enumerate() {
            let at = p.at(v3(2.0 + 0.95 * i as f64, 2.95, 0.0));
            let glass = Rect::from_center_size(at, Vec2::new(0.55, 1.35) * camera.scale as f32);
            let mut full = glass.shrink(2.0);
            full.min.y += 0.3 * camera.scale as f32;
            inside.rect_filled(full, 4.0, tint(*v));
            inside.rect_stroke(glass, 5.0, Stroke::new(1.4, CHALK), eframe::egui::StrokeKind::Middle);
        }
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                for (i, v) in VIALS.iter().enumerate() {
                    let off = touch.at - v3(2.0 + 0.95 * i as f64, 2.95, 0.0);
                    if off.x.abs() < 0.45 && off.y.abs() < 0.9 {
                        self.radius = *v;
                        self.hand.down(None);
                        return Some(Edit::New);
                    }
                }
                let off = (touch.at - CENTRE).length() - self.radius / NM * SCALE;
                self.hand.down((off.abs() < 0.3 + touch.reach).then_some(()))
            }
            Phase::Move => {
                self.hand.held?;
                let r = (touch.at - CENTRE).length() / SCALE * NM;
                self.radius = r.clamp(RANGE[0], RANGE[1]);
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
    fn smaller_crystals_are_bluer() {
        let colours = VIALS.map(|v| name(wave(v)));
        assert_eq!(colours[0], "blue", "{:?}", VIALS.map(|v| wave(v) / NM));
        assert_eq!(colours[4], "red");
        assert!(RANGE.map(|r| (420.0..700.0).contains(&(wave(r) / NM))) == [true; 2]);
    }
}
