//! A cold cloud between the stars, and whether it falls together.

use super::{
    Align2, BAD, BLUE, CHALK, FAINT, GOOD, HALF, HIGH, Hand, Paper, SUN, Stroke, Vec2, backdrop, big, digits,
    either, glow, halo, handle, many, shine, words,
};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::waves::slide;
use eframe::egui::{Color32, Painter, Rect, Ui};
use fs_core::constants::SUN_MASS;
use fs_core::math::{TAU, cbrt, cos, sin};
use fs_core::{Random, V3, v3};
use fs_laws::{Verdict, check_star};
use fs_stars::{LIGHT_YEAR, Star, YEAR};
use std::sync::LazyLock;

/// Seconds in a step, and of the cloud in a second of watching.
const STEP: f64 = 150.0 * YEAR;
const SPEED: f64 = 60.0 * STEP;
const SHELLS: usize = 40;
const RADIUS: f64 = 1e15;
/// Thin, warm gas around it pushes so hard, in Pa.
const OUTSIDE: f64 = 1.7e-11;
/// Inside this, a new star is made that is too small to follow here.
const YOUNG: f64 = 3e12;
const AT: V3 = v3(-1.4, 0.0, 0.0);
const UNIT: f64 = 2.7;
const SPECKS: usize = 900;

/// Where each speck of dust belongs: the part of the mass inside it, and a
/// direction, as seen from the front.
static DUST: LazyLock<Vec<(f64, V3)>> = LazyLock::new(|| {
    let mut dice = Random::new(1902);
    (0..SPECKS)
        .map(|i| {
            let (z, turn) = (dice.range(-1.0, 1.0), dice.range(0.0, TAU));
            let flat = (1.0_f64 - z * z).sqrt();
            ((i as f64 + 0.5) / SPECKS as f64, v3(flat * cos(turn), flat * sin(turn), z))
        })
        .collect()
});

#[derive(Clone)]
pub struct Cloud {
    star: Star,
    cold: f64,
    mass: f64,
    step: u64,
    hand: Hand<f64>,
}

pub fn cloud() -> Box<dyn Lab> {
    Box::new(Cloud::new(17.0, 1.0))
}

fn fresh(cold: f64, mass: f64) -> Star {
    let mut star = Star::cloud(mass * SUN_MASS, RADIUS * cbrt(mass), cold, OUTSIDE, SHELLS);
    star.swallow = YOUNG;
    star
}

impl Cloud {
    fn new(cold: f64, mass: f64) -> Self {
        Self { star: fresh(cold, mass), cold, mass, step: 0, hand: Hand::default() }
    }

    fn young(&self) -> f64 {
        self.star.swallowed().unwrap_or(0.0) / SUN_MASS
    }

    fn done(&self) -> bool {
        self.star.gone + 2 >= SHELLS
    }

    /// The radius within which this part of the mass lies.
    fn holds(&self, part: f64) -> f64 {
        let s = &self.star;
        let all: f64 = s.rest.iter().sum();
        let mut inside = 0.0;
        for j in 0..SHELLS {
            if inside + s.rest[j] >= part * all {
                let share = (part * all - inside) / s.rest[j];
                let cube = |x: f64| x * x * x;
                let (a, b) = (cube(s.r[j]), cube(s.r[j + 1]));
                return if j < s.gone { 0.0 } else { cbrt(a + (b - a) * share) };
            }
            inside += s.rest[j];
        }
        s.radius()
    }

    fn says(&self) -> (String, Color32) {
        let young = self.young();
        if self.done() {
            return ("A star is born".into(), SUN);
        }
        if young > 0.0 {
            return ("A star grows in the middle".into(), SUN);
        }
        let motion = self.star.balance().map_or(0.0, |b| b[1]);
        match motion {
            m if m < -0.08 => ("Gravity wins: it falls together".into(), BLUE),
            m if m > 0.08 => ("Pressure wins: it spreads out".into(), BAD),
            _ => ("In balance".into(), GOOD),
        }
    }
}

impl Lab for Cloud {
    fn about(&self) -> &str {
        "Between the stars float dark clouds, colder than any freezer. Gravity would pull one together, and its \
         little warmth pushes back. A small nudge can decide it. Squeeze it, or make it colder or heavier."
    }

    fn step(&mut self) {
        self.star.go(STEP, 160);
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

    fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        check_star(&self.star, accuracy)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Radius of the cloud", self.star.radius() / LIGHT_YEAR, "light years"),
            ("Mass of the new star", self.young(), "Suns"),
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
        "Middle of the cloud"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = AT + V3::X * (self.star.radius() / RADIUS * UNIT);
        Some((camera.to_screen(at), "Push me in"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            let (cold, mass) = match s.as_str() {
                "cold" => (10.0, 1.0),
                "warm" => (50.0, 1.0),
                "heavy" => (17.0, 3.0),
                _ => continue,
            };
            *self = Self { step: self.step, ..Self::new(cold, mass) };
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(-HALF, HALF);
        let inside = p.within(room);
        backdrop(&inside, room, 130);
        let unit = UNIT / RADIUS;
        let at = p.at(AT);
        let r = (self.star.radius() * unit * camera.scale) as f32;
        let young = self.young();
        let dusk = Color32::from_rgb(0x9A, 0x6A, 0x58);
        halo(&inside, at, 0.0, r * 1.15, dusk.gamma_multiply(if self.done() { 0.0 } else { 0.30 }));
        // Denser gas looks brighter. Each speck keeps the same mass with it.
        for (part, way) in DUST.iter() {
            let far = self.holds(*part) * unit;
            if far <= 0.0 {
                continue;
            }
            let ink = if way.z > 0.0 { 0.75 } else { 0.4 };
            let warm = Color32::from_rgb(0xD9, 0xA0, 0x7C);
            inside.circle_filled(p.at(AT + v3(way.x, way.y, 0.0) * far), 1.7, warm.gamma_multiply(ink));
        }
        if young > 0.0 {
            // A young star is cool and swollen. Its size here is not to scale.
            let size = (0.12 + 0.24 * cbrt(young / self.mass)) * camera.scale;
            halo(&inside, at, 0.0, size as f32 * 4.0, glow(3800.0).gamma_multiply(0.35));
            shine(&inside, at, size as f32, 3800.0);
        } else {
            let edge = AT + V3::X * (self.star.radius() * unit);
            if self.star.radius() * unit > 0.3 {
                handle(&inside, p.at(edge));
            }
        }
        let side = |y: f64| p.at(v3(2.45, y, 0.0));
        let (text, ink) = self.says();
        big(&inside, side(3.3), Align2::LEFT_CENTER, text, 17.0, ink);
        let line = |y: f64, name: &str, value: String| {
            words(&inside, side(y), Align2::LEFT_BOTTOM, name, FAINT);
            big(&inside, side(y), Align2::LEFT_TOP, value, 17.0, CHALK);
        };
        line(2.2, "Went by", format!("{} years", many(digits(self.star.time / YEAR, 2))));
        line(1.1, "Its warmth", format!("−{:.0} °C", 273.15 - self.cold));
        if young > 0.0 {
            line(0.0, "In the new star", format!("{young:.2} Suns"));
        } else {
            // Parts of gravity's pull that pressure and motion make up for.
            let Some([forces, _]) = self.star.balance() else { return };
            let wide = 3.9;
            for (k, (name, value, ink)) in
                [("Gravity pulls in", 1.0, BLUE), ("Pressure pushes out", 1.0 + forces, CHALK)]
                    .into_iter()
                    .enumerate()
            {
                let y = -0.3 - 1.0 * k as f64;
                words(&inside, side(y), Align2::LEFT_BOTTOM, name, ink);
                let to = v3(2.45 + wide * (value / 2.0).clamp(0.0, 1.0), y - 0.36, 0.0);
                let y = y - 0.06;
                inside.rect_filled(Rect::from_two_pos(side(y), p.at(to)), 4.0, ink);
            }
        }
        // How large all this is.
        let long = 0.1 * LIGHT_YEAR * unit;
        let foot = v3(-6.4, -3.75, 0.0);
        let (a, b) = (p.at(foot), p.at(foot + V3::X * long));
        inside.line_segment([a, b], Stroke::new(1.6, CHALK));
        words(&inside, a - Vec2::new(0.0, 5.0), Align2::LEFT_BOTTOM, "0.1 light years", CHALK);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let cold = slide(ui, Icon::Cold, "Warmth of the cloud", &mut self.cold, 5.0..=60.0, "K");
            super::new_row_if_narrow(ui);
            let mass = slide(ui, Icon::Ball, "Mass of the cloud, in Suns", &mut self.mass, 0.3..=4.0, "Suns");
            let edit = either(cold, mass);
            if edit != Edit::None {
                self.star = fresh(self.cold, self.mass);
            } else if ui.button("Start again").clicked() {
                self.star = fresh(self.cold, self.mass);
                return Edit::New;
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let r = self.star.radius() / RADIUS * UNIT;
        match touch.phase {
            Phase::Down => {
                let off = (touch.at - AT).length();
                let on = off < r + 0.5 + touch.reach && self.star.gone == 0;
                self.hand.down(on.then_some(r - off))
            }
            Phase::Move => {
                let gap = self.hand.held?;
                let want = ((touch.at - AT).length() + gap).clamp(0.45 * UNIT, 1.5 * UNIT) / UNIT * RADIUS;
                self.star.hand = Some([want, 25.0 / self.star.falls_in()]);
                self.hand.edit()
            }
            Phase::Up => {
                self.star.hand = None;
                self.hand.up().map(|_| Edit::More)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_push_decides_it() {
        let run = |cold: f64, mass: f64, push: Option<f64>| {
            let mut c = Cloud::new(cold, mass);
            for i in 0..1100 {
                if let Some(to) = push {
                    let on = (60..200).contains(&i);
                    c.star.hand = on.then(|| [to * c.star.radius().max(RADIUS), 25.0 / c.star.falls_in()]);
                }
                c.step();
                if i % 100 == 0 && std::env::var("SHOW").is_ok() {
                    let b = c.star.balance();
                    println!(
                        "{cold} {mass} {push:?} {i} r{:.3} {b:?} {} n{} {:?}",
                        c.star.radius() / RADIUS,
                        c.young(),
                        c.star.count,
                        check_star(&c.star, 1e-3)[0].measured
                    );
                }
            }
            c.young()
        };
        assert!(run(17.0, 1.0, None) == 0.0);
        assert!(run(17.0, 1.0, Some(0.6)) > 0.5);
        assert!(run(10.0, 1.0, None) > 0.9);
        assert!(run(50.0, 1.0, None) == 0.0);
        assert!(run(17.0, 2.5, None) > 0.9);
    }
}
