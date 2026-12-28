//! What holds a star up: gravity against the pressure of hot gas, and a fire
//! that makes up for the light that gets out.

use super::{
    Align2, BAD, BLUE, CHALK, Color32, FAINT, GOOD, HALF, HIGH, Hand, Paper, Pos2, Rect, SUN, Stroke, Vec2,
    arrow, backdrop, big, digits, disc, halo, handle, many, round, words,
};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::waves::toggle;
use eframe::egui::{Painter, Ui};
use fs_core::constants::SUN_MASS;
use fs_core::math::ln;
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_motion, check_star};
use fs_stars::{SUN_POWER, SUN_RADIUS, Star, YEAR};

const STEP: f64 = 15.0;
const SHELLS: usize = 40;
/// Where it is drawn, and how large the Sun is there.
const AT: V3 = v3(-2.9, 0.0, 0.0);
const UNIT: f64 = 2.2;
/// The surface is drawn here. Beyond is only a thin haze.
const SKIN: usize = SHELLS - 3;
/// How fast heat gets out here, in parts for each time it takes to fall in.
/// Faster without the fire, to see what it does.
const LEAKS: [f64; 2] = [0.03, 0.15];
/// From this temperature on, helium burns too.
const HELIUM: f64 = 1e8;

#[derive(Clone)]
pub struct Squeeze {
    star: Star,
    /// Energy of gravity at rest, and temperature in the middle.
    rest: [f64; 2],
    /// Where the surface is at rest, in metres.
    skin: f64,
    burns: bool,
    /// Since pressure was turned off: from which radius, and when.
    fell: Option<[f64; 2]>,
    step: u64,
    hand: Hand<f64>,
}

pub fn star() -> Box<dyn Lab> {
    Box::new(Squeeze::new())
}

impl Squeeze {
    fn new() -> Self {
        let mut star = Star::gas(SUN_MASS, SUN_RADIUS, 0.61, 3.0, SHELLS);
        star.settle();
        let rest = [star.depth(), star.hottest()];
        star.calm = 0.5;
        star.cooling = LEAKS[0];
        star.burns = Some(rest[1]);
        Self { skin: star.r[SKIN], star, rest, burns: true, fell: None, step: 0, hand: Hand::default() }
    }

    /// Its size against that of the Sun.
    fn size(&self) -> f64 {
        self.star.r[SKIN.max(self.star.gone)] / self.skin
    }

    /// Power of the fire in the middle, in Suns.
    fn fire(&self) -> f64 {
        let hot = (self.star.hottest() / self.rest[1]).min(3.0);
        if self.burns && self.fell.is_none() { hot * hot * hot * hot } else { 0.0 }
    }

    fn all_gone(&self) -> bool {
        self.star.gone >= SKIN
    }

    /// How many times faster than in the Sun heat gets out here.
    fn hurry(&self) -> f64 {
        let heat = 0.5 * self.rest[0].abs();
        LEAKS[1] / self.star.falls_in() * heat / SUN_POWER
    }

    fn draw_star(&self, p: &Paper, painter: &Painter) {
        let at = p.at(AT);
        let r = (self.size() * UNIT * p.camera.scale) as f32;
        if self.all_gone() {
            painter.circle(at, 5.0, Color32::BLACK, Stroke::new(1.6, SUN));
            return;
        }
        halo(painter, at, 0.96 * r, 1.12 * r + 8.0, SUN.gamma_multiply(0.35));
        let s = &self.star;
        disc(painter, at, r, |x| {
            let far = x * self.size() * self.skin;
            let i = s.r[1..].partition_point(|q| *q < far).min(SKIN);
            heat_ink(s.temperature(i.max(s.gone)))
        });
        // Which way each pushes, at a few places.
        let Some([forces, _]) = s.balance() else { return };
        let out = if self.star.push { (1.0 + forces).clamp(0.0, 2.2) } else { 0.0 };
        for k in 0..6 {
            let way = round(std::f64::consts::TAU * (f64::from(k) + 0.5) / 6.0);
            let side = v3(-way.y, way.x, 0.0) * 0.13;
            let ring = AT + way * (0.62 * self.size() * UNIT);
            let long = 0.62;
            let line = |ink| Stroke::new(2.6, ink);
            arrow(painter, p.at(ring + side + way * long), p.at(ring + side), line(BLUE));
            if out > 0.05 {
                arrow(painter, p.at(ring - side), p.at(ring - side + way * (long * out)), line(CHALK));
            }
        }
    }

    fn draw_side(&self, p: &Paper, painter: &Painter) {
        let left = 1.7;
        let wide = 4.6;
        let star = &self.star;
        let pull = star.depth() / self.rest[0];
        let push = match star.balance() {
            Some([forces, _]) if star.push => pull * (1.0 + forces),
            _ => 0.0,
        };
        let bar = |y: f64, value: f64, name: &str, ink: Color32| {
            // One Sun is a little under half of the width.
            let full = (value / 2.2).clamp(0.0, 1.0) * wide;
            let room = Rect::from_two_pos(p.at(v3(left, y, 0.0)), p.at(v3(left + wide, y - 0.34, 0.0)));
            painter.rect_filled(room, 4.0, Color32::from_white_alpha(14));
            let full = Rect::from_two_pos(p.at(v3(left, y, 0.0)), p.at(v3(left + full, y - 0.34, 0.0)));
            painter.rect_filled(full, 4.0, ink);
            words(painter, room.left_top() - Vec2::new(0.0, 4.0), Align2::LEFT_BOTTOM, name, ink);
        };
        bar(2.35, pull, "Gravity pulls in", BLUE);
        bar(1.3, push, "Pressure pushes out", CHALK);
        let one = p.at(v3(left + wide / 2.2, 2.5, 0.0));
        let foot = p.at(v3(left + wide / 2.2, 0.8, 0.0));
        super::dashes(painter, one, foot, Stroke::new(1.0, FAINT));
        words(painter, foot + Vec2::new(0.0, 3.0), Align2::CENTER_TOP, "as in the Sun", FAINT);
        // The middle.
        let line = |y: f64, name: &str, value: String, ink: Color32| {
            words(painter, p.at(v3(left, y, 0.0)), Align2::LEFT_BOTTOM, name, FAINT);
            big(painter, p.at(v3(left, y, 0.0)), Align2::LEFT_TOP, value, 18.0, ink);
        };
        let hot = if self.all_gone() { None } else { Some(star.hottest() / 1e6) };
        let text = hot.map_or("Nothing left to see".into(), |t| format!("{t:.1} million °C"));
        line(-0.35, "In the middle", text, heat_ink(star.hottest()));
        let fire = self.fire();
        let (text, ink) = match () {
            () if fire == 0.0 => ("Out".into(), FAINT),
            () => (format!("{} × the Sun's", crate::format::number(digits(fire, 2))), SUN),
        };
        line(-1.45, "Its fire: hydrogen turns into helium", text, ink);
    }

    fn says(&self) -> (String, Color32) {
        if let Some([_, start]) = self.fell {
            let minutes = (self.star.time - start) / 60.0;
            return if self.all_gone() {
                ("Without pressure it is all over in half an hour".into(), BAD)
            } else {
                (format!("Nothing pushes back: {minutes:.0} minutes"), BAD)
            };
        }
        let motion = self.star.balance().map_or(0.0, |b| b[1]);
        match motion {
            m if m < -0.03 => ("Gravity wins: it is pulled together".into(), BLUE),
            m if m > 0.03 => ("Pressure wins: it is driven apart".into(), CHALK),
            _ if !self.burns && self.star.cooling == 0.0 => ("So hot now that helium would burn".into(), SUN),
            _ if !self.burns => ("No fire: it shrinks, and gets hotter".into(), SUN),
            _ => ("In balance".into(), GOOD),
        }
    }
}

/// From red through white to blue, over the temperatures inside stars.
fn heat_ink(t: f64) -> Color32 {
    let marks: [(f64, [u8; 3]); 6] = [
        (1.0e5, [0x8E, 0x2A, 0x1E]),
        (1.5e6, [0xD9, 0x5B, 0x2B]),
        (5.0e6, [0xF6, 0xB2, 0x4A]),
        (1.3e7, [0xFF, 0xF3, 0xD0]),
        (3.0e7, [0xBF, 0xD6, 0xFF]),
        (9.0e7, [0x7F, 0xA8, 0xFF]),
    ];
    let t = t.clamp(1.01e5, 8.9e7);
    let i = marks.partition_point(|m| m.0 < t);
    let (a, b) = (marks[i - 1], marks[i]);
    let part = (ln(t / a.0) / ln(b.0 / a.0)) as f32;
    let [r, g, b] = [0, 1, 2].map(|k| (f32::from(a.1[k]) * (1.0 - part) + f32::from(b.1[k]) * part) as u8);
    Color32::from_rgb(r, g, b)
}

impl Lab for Squeeze {
    fn about(&self) -> &str {
        "The Sun, cut open. Gravity pulls all of it to the middle, and hot gas pushes back. Squeeze it and it \
         swings back like a spring. Put its fire out and it shrinks, slowly, and gets hotter."
    }

    fn step(&mut self) {
        self.star.go(STEP, 200);
        if !self.burns && self.star.hottest() > HELIUM {
            self.star.cooling = 0.0;
        }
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
        let mut all = check_star(&self.star, accuracy);
        if let Some([from, start]) = self.fell {
            all.extend(check_motion(&self.star, from, self.star.time - start));
        }
        all
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Radius", self.size(), "Suns"),
            ("Temperature in the middle", self.star.hottest() / 1e6, "million K"),
            ("Fire", self.fire(), "Suns"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        60.0 * STEP
    }

    fn observer(&self) -> &str {
        "Middle of the star"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = AT + V3::X * (self.size() * UNIT);
        Some((camera.to_screen(at), "Squeeze me, then let go"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "squeezed" => self.star.hand = Some([0.8 * self.star.radius(), 2e-3]),
                "free" => self.star.hand = None,
                "no fire" => self.put_out(true),
                "no pressure" => self.let_fall(),
                _ => {}
            }
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(-HALF, HALF);
        let inside = p.within(room);
        backdrop(&inside, room, 90);
        self.draw_star(&p, &inside);
        if !self.all_gone() && self.fell.is_none() {
            handle(&inside, p.at(AT + V3::X * (self.size() * UNIT)));
        }
        // How large the Sun is.
        let ring: Vec<Pos2> =
            (0..=90).map(|i| p.at(AT + round(std::f64::consts::TAU * f64::from(i) / 90.0) * UNIT)).collect();
        inside.extend(eframe::egui::Shape::dashed_line(&ring, Stroke::new(1.2, FAINT), 5.0, 6.0));
        self.draw_side(&p, &inside);
        let (text, ink) = self.says();
        big(&inside, p.at(v3(1.7, 3.55, 0.0)), Align2::LEFT_CENTER, text, 17.0, ink);
        if !self.burns && self.fell.is_none() {
            let years = many(digits(self.hurry(), 1));
            let text = format!("Shown {years} times too fast: heat needs {} years", many(self.real_years()));
            let at = p.at(v3(1.7, -2.95, 0.0));
            let room = p.at(v3(6.6, 0.0, 0.0)).x - at.x;
            super::lines(&inside, at, room, text, FAINT);
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal(|ui| {
            if toggle(ui, Icon::Flame, "The fire in the middle", self.burns) && self.fell.is_none() {
                self.put_out(self.burns);
                return Edit::New;
            }
            let (text, hint) = if self.fell.is_some() {
                ("Start again", "The Sun as it is")
            } else {
                ("No pressure", "What if nothing pushed back?")
            };
            if ui.button(text).on_hover_text(hint).clicked() {
                if self.fell.is_some() {
                    self.renew()
                } else {
                    self.let_fall()
                }
                return Edit::New;
            }
            Edit::None
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let r = self.size() * UNIT;
        match touch.phase {
            Phase::Down => {
                let off = touch.at - AT;
                let on = off.length() < r + 0.6 + touch.reach && !self.all_gone() && self.fell.is_none();
                self.hand.down(on.then(|| r - off.length()))
            }
            Phase::Move => {
                let gap = self.hand.held?;
                let want = ((touch.at - AT).length() + gap) / UNIT;
                self.star.hand = Some([self.star.radius() / self.size() * want.clamp(0.7, 1.45), 3e-3]);
                self.hand.edit()
            }
            Phase::Up => {
                self.star.hand = None;
                self.hand.up().map(|_| Edit::More)
            }
        }
    }
}

impl Squeeze {
    fn put_out(&mut self, out: bool) {
        self.burns = !out;
        self.star.cooling = LEAKS[usize::from(out)];
        self.star.burns = self.burns.then_some(self.rest[1]);
        self.star.open_books();
    }

    fn let_fall(&mut self) {
        self.renew();
        self.star.cooling = 0.0;
        self.star.calm = 0.0;
        self.star.swallow = 0.03 * SUN_RADIUS;
        self.star.let_push(false);
        self.fell = Some([self.star.radius(), self.star.time]);
    }

    /// The Sun again, but time goes on.
    fn renew(&mut self) {
        let time = self.star.time;
        *self = Self { hand: std::mem::take(&mut self.hand), step: self.step, ..Self::new() };
        self.star.time = time;
    }

    /// Years in which the Sun would lose its heat.
    fn real_years(&self) -> f64 {
        digits(0.5 * self.rest[0].abs() / SUN_POWER / YEAR, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_swings_back_and_shrinks_without_its_fire() {
        let show = |what: &str, s: &Squeeze| {
            if std::env::var("SHOW").is_ok() {
                println!(
                    "{what} t{} r{:.3} T{:.2} fire{:.2} b{:?} n{} gone{} err{:.1e}",
                    s.star.time,
                    s.size(),
                    s.star.hottest() / 1e6,
                    s.fire(),
                    s.star.balance(),
                    s.star.count,
                    s.star.gone,
                    s.star.error() / s.star.scale()
                );
            }
        };
        let mut s = Squeeze::new();
        for i in 0..900 {
            if i == 60 {
                s.star.hand = Some([0.75 * s.star.radius(), 3e-3]);
            }
            if i == 240 {
                s.star.hand = None;
            }
            s.step();
            if i % 20 == 0 {
                show("squeeze", &s);
            }
        }
        assert!((s.size() - 1.0).abs() < 0.1);
        let (r, t) = (s.size(), s.star.hottest());
        s.put_out(true);
        for i in 0..900 {
            s.step();
            if i % 60 == 0 {
                show("out", &s);
            }
        }
        assert!(s.size() < 0.8 * r && s.star.hottest() > 5.0 * t);
        s.let_fall();
        for i in 0..160 {
            s.step();
            if i % 10 == 0 {
                show("fall", &s);
            }
        }
        assert!(s.all_gone());
    }
}
