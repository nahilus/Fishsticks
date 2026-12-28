//! How a black hole forms: the dead core of a star that gets more and more on it.

use super::{
    Axis, BAD, CHALK, Chart, FAINT, GOOD, HALF, HIGH, Paper, SUN, backdrop, big, disc, halo, length, many,
    round, words,
};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use eframe::egui::{Align2, Color32, Painter, Pos2, Rect, Stroke, Ui, Vec2};
use fs_core::constants::{EARTH_RADIUS, NATURE, SUN_MASS};
use fs_core::math::{TAU, exp, ln};
use fs_core::{Random, V3, v3};
use fs_laws::{Verdict, check_dead, check_star};
use fs_stars::Star;
use fs_stars::balance::{Dead, all_dead};
use std::sync::LazyLock;

const STEP: f64 = 1.0 / 60.0;
const SHELLS: usize = 24;
/// Where the core is drawn, and how large it should look.
const CORE: V3 = v3(-3.0, 0.1, 0.0);
const LOOKS: f64 = 1.6;
/// Suns of matter that rain down in a second of watching, by itself and while a
/// finger pours.
const TRICKLE: f64 = 0.03;
const POUR: f64 = 0.22;
/// Denser in the middle than this, it is made of neutrons.
const NEUTRONS: f64 = 1e17;
/// No more than this.
const MOST: f64 = 3.6;
const CHART: Chart =
    Chart { room: [2.0, 6.35, -2.9, 3.3], x: Axis::plain(0.0, 3.6), y: Axis::times(2.0, 30_000.0) };

/// All dead stars at rest: Suns of matter and radius in km, and whether they can
/// stand.
static ALL: LazyLock<Vec<(f64, f64, bool)>> = LazyLock::new(|| {
    let all = all_dead(170);
    // Between the two kinds, electrons go into the nuclei, and nothing can stand:
    // below twice this density, crowded neutrons do not push hard enough yet.
    let kind = |d: &Dead| !(fs_stars::matter::CAPTURE..2.0 * NEUTRONS).contains(&d.middle);
    let one = |w: &[Dead]| {
        (w[0].rest / SUN_MASS, w[0].radius / 1e3, w[1].rest > w[0].rest && kind(&w[0]) && kind(&w[1]))
    };
    all.windows(2).map(one).collect()
});

#[derive(Clone)]
pub struct Collapse {
    star: Star,
    /// Everything has gone into the hole: how much matter that was, and what it
    /// weighs now, in kg. Some of it left as neutrinos.
    hole: Option<[f64; 2]>,
    pours: bool,
    falls: bool,
    /// Metres for one unit of the drawing.
    scale: f64,
    step: u64,
    /// Seconds that went by for the star in the latest step.
    took: f64,
    /// How much light of neutrinos is on its way out, between 0 and 1.
    flash: f64,
    heat: f64,
}

pub fn collapse() -> Box<dyn Lab> {
    Box::new(Collapse::new())
}

/// Radius of a black hole of so many kilograms.
fn edge(mass: f64) -> f64 {
    2.0 * NATURE.g * mass / (NATURE.c * NATURE.c)
}

impl Collapse {
    fn new() -> Self {
        let mut star = Star::dead(1.5e10, SHELLS);
        star.settle();
        (star.calm, star.cooling) = (2.0, 2.0);
        let mut one = Self {
            star,
            hole: None,
            pours: false,
            falls: false,
            scale: 1.0,
            step: 0,
            took: 0.0,
            flash: 0.0,
            heat: 0.0,
        };
        one.scale = one.radius() / LOOKS;
        one
    }

    /// Matter that has come together, in Suns.
    fn matter(&self) -> f64 {
        self.hole.map_or_else(|| self.star.rest.iter().sum(), |h| h[0]) / SUN_MASS
    }

    /// Radius within which nearly all of it is. The last thin shells may still
    /// be on their way down.
    fn radius(&self) -> f64 {
        match self.hole {
            Some([_, weighs]) => edge(weighs),
            None => {
                let n = self.star.shells();
                let out = self.star.r[n - 2];
                self.star.swallowed().map_or(out, |m| out.max(edge(m)))
            }
        }
    }

    /// Whether it falls in now. While it does, nothing is poured on.
    fn look(&mut self) {
        let s = &self.star;
        let (middle, n) = (s.rho[0], s.shells());
        let moves = s.motion() / s.depth().abs();
        self.falls = if self.hole.is_some() || s.gone > 0 {
            true
        } else if middle < NEUTRONS {
            // Electrons have begun to go into the nuclei.
            middle > 1.3 * fs_stars::matter::CAPTURE
        } else if self.falls {
            moves > 3e-3 || s.r[n - 2] > 1.8 * s.r[n / 2]
        } else {
            moves > 6e-3
        };
    }

    fn kind(&self) -> &'static str {
        if self.hole.is_some() || self.star.gone > 0 {
            "Black hole"
        } else if self.star.rho[0] > NEUTRONS {
            "Neutron star"
        } else if self.falls {
            "Falling in"
        } else {
            "White dwarf"
        }
    }

    fn pour(&mut self) {
        let more = if self.pours { POUR } else { TRICKLE } * STEP;
        // Slower near the first limit, so that it has time to give way.
        let more = if self.star.rho[0] < NEUTRONS { 0.5 * more } else { more };
        let now = self.matter();
        if now >= MOST {
            return;
        }
        if let Some(all) = &mut self.hole {
            all.iter_mut().for_each(|m| *m += more * SUN_MASS);
        } else if !self.falls {
            self.star.grow(1.0 + more / now);
        }
    }

    fn draw_core(&self, p: &Paper, painter: &Painter) {
        let at = p.at(CORE);
        let unit = p.camera.scale / self.scale;
        let far = |r: f64| (r * unit) as f32;
        let ink = if self.star.rho[0] > NEUTRONS {
            Color32::from_rgb(0x9A, 0xB8, 0xFF)
        } else {
            Color32::from_rgb(0xDD, 0xE8, 0xFF)
        };
        if self.hole.is_none() {
            let n = self.star.shells();
            let r = far(self.radius());
            halo(painter, at, r * 0.95, r * 1.25, ink.gamma_multiply(0.3));
            disc(painter, at, r, |x| {
                let dim = 1.0 - 0.5 * (1.0 - (1.0 - x * x).max(0.0).sqrt());
                ink.gamma_multiply(dim as f32)
            });
            // The shells, so that the fall can be seen.
            for i in (1..=n).step_by(3).chain([n]) {
                let r = far(self.star.r[i]);
                if r > 1.0 && r < 900.0 {
                    let line = if self.star.r[i] > self.radius() { ink } else { super::BLUE };
                    painter.circle_stroke(at, r, Stroke::new(1.0, line.gamma_multiply(0.45)));
                }
            }
        }
        let dark = self.hole.map(|h| h[1]).or_else(|| self.star.swallowed()).map(edge);
        if let Some(r) = dark {
            let r = far(r);
            halo(painter, at, r, r + 16.0, SUN.gamma_multiply(0.55));
            painter.circle(at, r, Color32::BLACK, Stroke::new(1.6, SUN));
        }
    }

    /// Matter that rains down on it.
    fn draw_rain(&self, p: &Paper, painter: &Painter) {
        if self.falls && self.hole.is_none() || self.matter() >= MOST {
            return;
        }
        let r = self.radius() / self.scale;
        let mut dice = Random::new(7);
        for _ in 0..if self.pours { 170 } else { 26 } {
            let (angle, start) = (dice.range(0.0, TAU), dice.range(0.0, 1.0));
            let part = (start + self.step as f64 / 80.0).fract();
            // Faster and faster on its way down.
            let far = 3.6 - (3.6 - r) * part * part;
            let (a, b) = (CORE + round(angle) * far, CORE + round(angle) * (far + 0.05 + 0.25 * part));
            painter.line_segment([p.at(a), p.at(b)], Stroke::new(1.6, SUN.gamma_multiply(part as f32)));
        }
    }

    /// Something of known size beside it.
    fn draw_scale(&self, p: &Paper, painter: &Painter) {
        let foot = v3(-6.4, -3.5, 0.0);
        // The largest round number that fits.
        let room = 1.6 * self.scale;
        let ten = exp(fs_core::math::log10_floor(room) as f64 * ln(10.0));
        let long = [5.0, 2.0, 1.0].map(|k| k * ten).into_iter().find(|l| *l <= room).unwrap_or(ten);
        let (a, b) = (p.at(foot), p.at(foot + V3::X * (long / self.scale)));
        let line = Stroke::new(1.6, CHALK);
        painter.line_segment([a, b], line);
        for q in [a, b] {
            painter.line_segment([q - Vec2::new(0.0, 4.0), q + Vec2::new(0.0, 4.0)], line);
        }
        words(painter, a + Vec2::new(0.0, 6.0), Align2::LEFT_TOP, length(long), CHALK);
        if self.scale < 3e4 {
            let at = b + Vec2::new(12.0, 0.0);
            words(painter, at, Align2::LEFT_CENTER, "No wider than a city", FAINT);
        }
        // The Earth would be as large as this.
        let earth = EARTH_RADIUS / self.scale;
        if (0.1..3.2).contains(&earth) {
            let line = Stroke::new(1.6, Color32::from_rgb(0x5B, 0xB0, 0x86));
            let ring: Vec<Pos2> =
                (0..=90).map(|i| p.at(CORE + round(TAU * f64::from(i) / 90.0) * earth)).collect();
            painter.extend(eframe::egui::Shape::dashed_line(&ring, line, 7.0, 6.0));
            let at = p.at(CORE + round(0.9) * earth) + Vec2::new(8.0, -2.0);
            words(painter, at, Align2::LEFT_BOTTOM, "The Earth", line.color);
        }
    }

    fn draw_chart(&self, p: &Paper, painter: &Painter) {
        let c = CHART;
        // No light gets out of anything smaller than this.
        let hole = |m: f64| c.spot(m, edge(m * SUN_MASS) / 1e3);
        let foot = p.frame_foot(c);
        for i in 0..60 {
            let m = |i: i32| 0.05 + 3.55 * f64::from(i) / 60.0;
            let (a, b) = (p.at(hole(m(i))), p.at(hole(m(i + 1))));
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(a.x, b.y), Pos2::new(b.x + 0.5, foot)),
                0.0,
                Color32::BLACK,
            );
            painter.line_segment([a, b], Stroke::new(1.6, SUN));
        }
        for w in ALL.windows(2) {
            let [a, b] = [w[0], w[1]].map(|(m, r, _)| p.at(c.spot(m, r)));
            if w[0].0 > 0.15 && w[0].2 {
                painter.line_segment([a, b], Stroke::new(2.2, super::BLUE));
            }
        }
        let y = [(10.0, "10 km"), (100.0, "100"), (1000.0, "1000"), (10_000.0, "10 000")];
        c.axes(p, painter, &[(1.0, "1"), (2.0, "2"), (3.0, "3")], &y, ["Matter, in Suns", "Radius"]);
        let name =
            |m: f64, r: f64, side, text: &str, ink| words(painter, p.at(c.spot(m, r)), side, text, ink);
        name(1.25, 6_000.0, Align2::LEFT_BOTTOM, "White dwarfs", super::BLUE);
        name(2.3, 17.0, Align2::CENTER_BOTTOM, "Neutron stars", super::BLUE);
        name(3.5, 3.2, Align2::RIGHT_CENTER, "Black holes", SUN);
        let at = p.at(c.spot(self.matter(), self.radius() / 1e3));
        painter.circle(at, 6.0, GOOD, Stroke::new(1.5, Color32::BLACK));
        crate::plots::reading(painter, "dead stars", c.frame(p), super::BLUE, |q| {
            let near = |s: &&(f64, f64, bool)| p.at(c.spot(s.0, s.1)).distance_sq(q);
            let stand = ALL.iter().filter(|s| s.2 && s.0 > 0.15);
            let s = stand.min_by(|a, b| near(a).total_cmp(&near(b)))?;
            Some((p.at(c.spot(s.0, s.1)), [length(1e3 * s.1), format!("with {:.2} Suns of matter", s.0)]))
        });
    }
}

impl Paper<'_> {
    fn frame_foot(&self, c: Chart) -> f32 {
        c.frame(self).bottom()
    }
}

impl Lab for Collapse {
    fn about(&self) -> &str {
        "This is the burnt-out core of a star. No fire holds it up, only electrons that cannot be packed any \
         closer. Pour more matter on it. Twice it gives way, and the second time nothing can stop the fall."
    }

    fn step(&mut self) {
        self.step += 1;
        self.pour();
        self.took = 0.0;
        if self.hole.is_none() {
            let n = self.star.shells();
            let r = if self.star.gone > 0 { self.star.radius() } else { self.radius() };
            let swings = (r * r * r / (NATURE.g * self.star.mass())).sqrt();
            // As fast as the machine can follow, which makes the fall slow.
            let part = if self.falls && self.star.rho[0] > NEUTRONS { 0.04 } else { 0.1 };
            self.took = self.star.go(part * swings, 400);
            let lost = (self.heat - self.star.heat).max(0.0) / self.star.depth().abs();
            self.heat = self.star.heat;
            self.flash = (0.97 * self.flash).max((lost * 60.0).min(1.0));
            if self.star.gone == n {
                self.hole = Some([self.star.rest.iter().sum(), self.star.mass()]);
            }
        } else {
            self.flash *= 0.97;
        }
        self.look();
        let gap = ln(self.radius() / LOOKS / self.scale);
        self.scale *= exp((0.08 * gap).clamp(-0.07, 0.07));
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
        if !self.falls {
            all.extend(check_dead(&self.star));
        }
        all
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Matter", self.matter(), "Suns"),
            ("Radius", self.radius() / 1e3, "km"),
            ("Clock on its surface, against ours", if self.hole.is_some() { 0.0 } else { self.clock() }, "%"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn observer(&self) -> &str {
        "You, far away"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(CORE), "Hold me to pour matter on"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "pour" => self.pours = true,
                "wait" => self.pours = false,
                "neutrons" => {
                    // As after the first fall.
                    *self = Self::new();
                    while self.kind() != "Neutron star" || self.falls {
                        self.pours = self.kind() == "White dwarf";
                        self.step();
                    }
                    (self.pours, self.step) = (false, 0);
                }
                _ => {}
            }
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(-HALF, HALF);
        let inside = p.within(room);
        backdrop(&inside, room, 90);
        // The rest of the drawing is for the chart.
        let left =
            p.within(Rect::from_min_max(room.min, Pos2::new(p.at(v3(0.75, 0.0, 0.0)).x, room.bottom())));
        self.draw_rain(&p, &left);
        self.draw_core(&p, &left);
        if self.flash > 0.03 {
            for k in 0..3 {
                let part = (self.step as f64 / 40.0 + f64::from(k) / 3.0).fract();
                let r = (LOOKS + 3.0 * part) * camera.scale;
                let ink = GOOD.gamma_multiply((self.flash * (1.0 - part)) as f32 * 0.6);
                left.circle_stroke(p.at(CORE), r as f32, Stroke::new(2.0, ink));
            }
        }
        self.draw_scale(&p, &left);
        self.draw_chart(&p, &inside);
        let top = p.at(v3(CORE.x, 4.0, 0.0));
        big(&inside, top, Align2::CENTER_TOP, self.kind(), 19.0, CHALK);
        let under = p.at(v3(CORE.x, -2.55, 0.0));
        let size = format!("{:.2} Suns, radius {}", self.matter(), length(self.radius()));
        big(&inside, under, Align2::CENTER_TOP, size, 15.0, CHALK);
        let slow = self.took / STEP;
        let (text, ink) = match (self.kind(), self.falls) {
            ("Black hole", _) => ("Not even light gets out".into(), SUN),
            ("White dwarf", false) => ("Crowded electrons hold it up".into(), super::BLUE),
            ("Neutron star", false) => ("Crowded neutrons hold it up".into(), super::BLUE),
            _ if slow > 0.0 && slow < 0.7 => {
                let times = many(super::digits(1.0 / slow, 1).max(2.0));
                (format!("Electrons gave way. Shown about {times} times slower"), BAD)
            }
            _ => ("Electrons gave way".into(), BAD),
        };
        let line = under + Vec2::new(0.0, 21.0 * crate::optics::letters(&inside));
        words(&inside, line, Align2::CENTER_TOP, text, ink);
        if self.flash > 0.03 {
            let at = p.at(v3(CORE.x, 3.35, 0.0));
            words(&inside, at, Align2::CENTER_TOP, "A flood of neutrinos flies out", GOOD);
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal(|ui| {
            if ui.button("Start again").clicked() {
                *self = Self { step: self.step, ..Self::new() };
                return Edit::New;
            }
            Edit::None
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                if (touch.at - CORE).length() > LOOKS + 0.8 + touch.reach {
                    return None;
                }
                self.pours = true;
                Some(Edit::New)
            }
            Phase::Move => Some(Edit::None),
            Phase::Up => {
                self.pours = false;
                Some(Edit::More)
            }
        }
    }
}

impl Collapse {
    /// How fast a clock on its surface goes, in percent.
    fn clock(&self) -> f64 {
        100.0 * (1.0 - edge(self.star.mass_in(self.star.shells() - 2)) / self.radius()).max(0.0).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_gives_way_twice() {
        let mut c = Collapse::new();
        c.pours = true;
        let mut kinds: Vec<(&str, usize, f64)> = vec![];
        for i in 0..3000_usize {
            c.step();
            if kinds.last().is_none_or(|(k, ..)| *k != c.kind()) {
                kinds.push((c.kind(), i, c.matter()));
            }
            if i % 30 == 0 && std::env::var("SHOW").is_ok() {
                println!(
                    "{i} {} {:.3} {:.3e} {:.3e} {:.2} n{} {}",
                    c.kind(),
                    c.matter(),
                    c.radius(),
                    c.took,
                    c.flash,
                    c.star.count,
                    c.falls
                );
            }
        }
        let names: Vec<_> = kinds.iter().map(|k| k.0).collect();
        assert_eq!(names, ["White dwarf", "Falling in", "Neutron star", "Black hole"], "{kinds:?}");
        assert!((1.35..1.5).contains(&kinds[1].2) && (2.4..2.9).contains(&kinds[3].2), "{kinds:?}");
    }
}
