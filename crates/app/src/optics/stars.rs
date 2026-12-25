//! Two stars seen through a telescope. Light arrives in small portions, and
//! each adds a dot to the picture.

use super::colour::{name, pure, shown};
use super::{CHALK, FAINT, Paper, Slide, boxed, words};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab};
use crate::waves::slide;
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, Ui, Vec2};
use fs_core::math::{TAU, cos, sin};
use fs_core::{Random, V3, v3};
use fs_laws::{Verdict, check_round};
use fs_optics::Round;

/// One second of arc, 1/3600 of a degree, in radians.
const ARC: f64 = TAU / 360.0 / 3600.0;
/// The picture shows this many seconds of arc each way from its middle.
const FIELD: f64 = 3.0;
const DOTS: usize = 90;
/// Portions of light in each step.
const PORTIONS: usize = 60;
const STEP: f64 = 0.01;
/// Places in the table of how likely light is to land within a radius.
const TABLE: usize = 400;
/// Light that lands further out than this misses the picture anyway.
const OUT: f64 = 1.6 * FIELD * ARC;

#[derive(Clone)]
pub struct Stars {
    round: Round,
    wave: f64,
    /// Between the stars, in seconds of arc.
    apart: f64,
    step: u64,
    dice: Random,
    landed: Vec<u32>,
    count: u64,
    /// Share of a star's light that lands within each radius up to `OUT`.
    within: Vec<f64>,
    picture: Slide,
}

pub fn stars() -> Box<dyn Lab> {
    boxed(Stars::new())
}

impl Stars {
    fn new() -> Self {
        let mut lab = Self {
            round: Round { diameter: 0.10 },
            wave: 550e-9,
            apart: 1.0,
            step: 0,
            dice: Random::new(8),
            landed: vec![],
            count: 0,
            within: vec![],
            picture: Slide::default(),
        };
        lab.open();
        lab
    }

    /// Begin a new picture.
    fn open(&mut self) {
        self.landed = vec![0; DOTS * DOTS];
        self.count = 0;
        let ring = |i: usize| {
            let r = OUT * (i as f64 + 0.5) / TABLE as f64;
            self.round.far(r, self.wave) * r
        };
        let mut sum = 0.0;
        self.within = (0..TABLE)
            .map(|i| {
                sum += ring(i);
                sum
            })
            .collect();
        self.within.iter_mut().for_each(|x| *x /= sum);
    }

    /// 1.22 λ/D, in seconds of arc.
    fn limit(&self) -> f64 {
        1.22 * self.wave / self.round.diameter / ARC
    }

    /// Brightness along the line through both stars, over that of one star.
    fn along(&self, x: f64) -> [f64; 2] {
        [-0.5, 0.5].map(|s| self.round.far((x - s * self.apart) * ARC, self.wave))
    }
}

impl Lab for Stars {
    fn about(&self) -> &str {
        "Two stars close together, seen through a telescope in space. Even a perfect telescope makes a small \
         disc of each star, because light spreads at its opening. A wider one can tell them apart."
    }

    fn step(&mut self) {
        self.step += 1;
        for _ in 0..PORTIONS {
            let star = if self.dice.range(0.0, 1.0) < 0.5 { -0.5 } else { 0.5 };
            let pick = self.dice.range(0.0, 1.0);
            let i = self.within.partition_point(|&x| x < pick).min(TABLE - 1);
            let r = OUT / ARC * (i as f64 + self.dice.range(0.0, 1.0)) / TABLE as f64;
            let turn = self.dice.range(0.0, TAU);
            let place = [star * self.apart + r * cos(turn), r * sin(turn)];
            let cell = place.map(|x| ((x / FIELD + 1.0) / 2.0 * DOTS as f64).floor());
            if cell.iter().all(|&c| c >= 0.0 && c < DOTS as f64) {
                self.landed[cell[0] as usize + DOTS * cell[1] as usize] += 1;
            }
            self.count += 1;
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
        vec![check_round(&self.round, self.wave)]
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let dip = 100.0 * self.round.dip(self.apart * ARC, self.wave);
        vec![
            ("Between the stars", self.apart, "arc seconds"),
            ("Finest detail, 1.22 λ/D", self.limit(), "arc seconds"),
            ("Brightness in the middle, over the brightest", dip, "%"),
        ]
    }

    /// Lengths in the picture stand for seconds of arc.
    fn view(&self) -> (V3, f64) {
        (v3(3.6, -0.25, 0.0), 7.9)
    }

    fn observer(&self) -> &str {
        "Telescope"
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(v3(-3.3, 3.5, 0.0), v3(10.5, -3.6, 0.0));
        let inside = p.within(room);
        let light = pure(self.wave);
        let most = f64::from(self.landed.iter().copied().max().unwrap_or(0).max(6));
        let table: Vec<Color32> = (0..=64).map(|i| shown(light, f64::from(i) / 64.0)).collect();
        let dot = |n: &u32| table[(64.0 * f64::from(*n) / most) as usize];
        let dots = self.landed.iter().map(dot).collect();
        let half = v3(FIELD, FIELD, 0.0);
        let all = Rect::from_two_pos(p.at(-half), p.at(half));
        self.picture.show(&inside, all, [DOTS, DOTS], dots);
        inside.rect_stroke(all, 0.0, Stroke::new(1.2, FAINT), eframe::egui::StrokeKind::Outside);
        // One second of arc.
        let ends = [p.at(v3(-2.8, -2.75, 0.0)), p.at(v3(-1.8, -2.75, 0.0))];
        inside.line_segment(ends, Stroke::new(2.0, CHALK));
        let middle = ends[0] + (ends[1] - ends[0]) / 2.0;
        words(&inside, middle - Vec2::new(0.0, 4.0), Align2::CENTER_BOTTOM, "1″", CHALK);
        // Brightness along the line through both.
        let (foot, high, centre) = (-2.2, 2.2, 6.9);
        let spot = |x: f64, y: f64| p.at(v3(centre + x, foot + high * y, 0.0));
        let line = |f: &dyn Fn(f64) -> f64| {
            (0..=240).map(|i| f64::from(i) / 40.0 - 3.0).map(|x| spot(x, f(x))).collect::<Vec<_>>()
        };
        for k in 0..2 {
            inside.line(line(&|x| self.along(x)[k]), Stroke::new(1.3, FAINT));
        }
        inside.line(line(&|x| self.along(x).iter().sum()), Stroke::new(2.4, shown(light, 0.9)));
        inside.line_segment([spot(-3.0, 0.0), spot(3.0, 0.0)], Stroke::new(1.2, CHALK));
        let title = spot(0.0, 0.0) + Vec2::new(0.0, 8.0);
        words(&inside, title, Align2::CENTER_TOP, "Brightness along the middle", FAINT);
        let apart = self.apart / self.limit();
        let text = if apart >= 1.0 {
            "Further apart than 1.22 λ/D: two stars can be told"
        } else {
            "Closer than 1.22 λ/D: they melt into one"
        };
        words(&inside, p.at(v3(centre, 3.0, 0.0)), Align2::CENTER_CENTER, text, CHALK);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let mut edit = Edit::None;
        ui.horizontal_wrapped(|ui| {
            let mut wide = self.round.diameter * 100.0;
            let slid = slide(ui, Icon::Telescope, "Width of the telescope, D", &mut wide, 4.0..=40.0, "cm");
            if slid != Edit::None {
                (self.round.diameter, edit) = (wide / 100.0, slid);
            }
            let slid = slide(ui, Icon::Stars, "Angle between the stars", &mut self.apart, 0.0..=4.0, "″");
            if slid != Edit::None {
                edit = slid;
            }
            let mut nm = self.wave * 1e9;
            let hint = format!("Wavelength: {}", name(self.wave));
            let slid = slide(ui, Icon::Wavelength, &hint, &mut nm, 400.0..=700.0, "nm");
            if slid != Edit::None {
                (self.wave, edit) = (nm * 1e-9, slid);
            }
        });
        if edit != Edit::None {
            self.open();
        }
        edit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dots gather as brightly as the theory of the opening says.
    #[test]
    fn dots_land_where_the_light_goes() {
        let mut lab = Stars { apart: 0.0, ..Stars::new() };
        lab.open();
        (0..3000).for_each(|_| lab.step());
        let n = lab.count as f64;
        // Light inside the first dark ring, 84% of all.
        let cell = 2.0 * FIELD / DOTS as f64;
        let inside: f64 = (0..DOTS * DOTS)
            .filter(|i| {
                let [x, y] = [i % DOTS, i / DOTS].map(|c| (c as f64 + 0.5) * cell - FIELD);
                x * x + y * y < lab.limit() * lab.limit()
            })
            .map(|i| f64::from(lab.landed[i]))
            .sum();
        // `within` leaves out what lands beyond the table.
        assert!((inside / n - 0.86).abs() < 0.03, "{}", inside / n);
    }
}
