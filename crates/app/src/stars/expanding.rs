//! Space that grows: every galaxy sees all others move away.

use super::{
    Align2, Axis, BLUE, CHALK, Chart, Color32, GOOD, HALF, HIGH, Paper, SUN, Stroke, Vec2, arrow, big,
    digits, either, new_row_if_narrow, words,
};
use crate::camera::Camera;
use crate::format::number;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::colour::{pure, shown};
use crate::waves::slide;
use eframe::egui::{Painter, Rect, Ui};
use fs_core::constants::NATURE;
use fs_core::math::{TAU, cos, exp, sin};
use fs_core::{Random, V3, v3};
use fs_laws::{Verdict, check_growth, check_stretch};
use fs_stars::{LIGHT_YEAR, Universe, YEAR};
use std::rc::Rc;
use std::sync::LazyLock;

const GYR: f64 = 1e9 * YEAR;
const STEP: f64 = GYR / 60.0;
/// Metres at the size of today for one unit of the drawing.
const UNIT: f64 = 3.2e9 * LIGHT_YEAR;
/// The scene begins at this size of space, and starts over after so long.
const BEGIN: f64 = 0.25;
const LAST: f64 = 32.0 * GYR;
/// Light sets out as blue as this.
const BLUE_LIGHT: f64 = 440e-9;
const CHART: Chart =
    Chart { room: [3.15, 6.35, -3.05, -1.0], x: Axis::plain(0.0, 32.0), y: Axis::plain(0.0, 3.0) };

/// Galaxies, by where they are at the size of today, in units of the drawing.
static ALL: LazyLock<Vec<V3>> = LazyLock::new(|| {
    let mut dice = Random::new(1929);
    let mut all = vec![V3::ZERO];
    for i in -17..=17 {
        for k in -11..=11 {
            if (i, k) != (0, 0) {
                let mut off = || dice.range(-0.42, 0.42);
                all.push(v3(f64::from(i) + off(), f64::from(k) + off(), 0.0) * 1.55);
            }
        }
    }
    all
});

/// Light on its way to us.
#[derive(Clone, Copy, Debug)]
struct Flash {
    from: usize,
    /// The size of space when it set out, and how far it has come since, as
    /// measured at the size of today, in units of the drawing.
    size: f64,
    gone: f64,
}

#[derive(Clone)]
pub struct Growing {
    space: Universe,
    home: usize,
    /// The middle of the picture, on its way to the new home.
    look: V3,
    flash: Option<Flash>,
    /// The wavelength of the latest light that arrived, against that when it set
    /// out.
    longer: Option<f64>,
    step: u64,
    /// Time in thousand million years and size, from the start to the end.
    course: Rc<Vec<[f64; 2]>>,
}

pub fn expanding() -> Box<dyn Lab> {
    Box::new(Growing::new(0.315, 0.685))
}

fn begin(matter: f64, dark: f64) -> Universe {
    let mut space = Universe::new(matter, dark);
    while space.a < BEGIN && !space.crunched() && space.time < LAST {
        space.step(STEP / 4.0);
    }
    space
}

fn course(matter: f64, dark: f64) -> Vec<[f64; 2]> {
    let mut u = Universe::new(matter, dark);
    let mut out = vec![[0.0, 0.0]];
    while u.time < LAST && !u.crunched() {
        out.push([u.time / GYR, u.a]);
        u.step(0.15 * GYR);
    }
    out.push([u.time / GYR, u.a.max(0.0)]);
    out
}

/// What light covers in a step in which space goes from one size to another, at
/// the size of today and in units of the drawing.
fn covered(before: f64, after: f64) -> f64 {
    NATURE.c * STEP * 0.5 * (1.0 / before + 1.0 / after.max(1e-3)) / UNIT
}

impl Growing {
    fn new(matter: f64, dark: f64) -> Self {
        Self {
            space: begin(matter, dark),
            home: 0,
            look: V3::ZERO,
            flash: None,
            longer: None,
            step: 0,
            course: Rc::new(course(matter, dark)),
        }
    }

    fn again(&mut self) {
        let (matter, dark) = (self.space.matter, self.space.dark);
        *self = Self { home: self.home, look: self.look, step: self.step, ..Self::new(matter, dark) };
    }

    /// Where a galaxy is in the picture now.
    fn seat(&self, i: usize) -> V3 {
        (ALL[i] - self.look) * self.space.a
    }

    /// How far light gets, at the size of today and in units of the drawing,
    /// until space has doubled or some seconds went by.
    fn range(&self) -> f64 {
        let (mut space, mut gone) = (self.space.clone(), 0.0);
        for _ in 0..420 {
            let before = space.a;
            space.step(STEP);
            if space.a > 2.1 * self.space.a || space.crunched() {
                break;
            }
            gone += covered(before, space.a);
        }
        gone
    }

    /// The furthest galaxy in the picture whose light gets here in time.
    fn sender(&self) -> Option<usize> {
        let fits = |&i: &usize| {
            let r = (ALL[i] - ALL[self.home]) * self.space.a;
            i != self.home
                && r.x.abs() < 0.9 * HALF.x
                && r.y.abs() < 0.62 * HALF.y
                && !(r.x > 2.6 && r.y < -0.8)
        };
        let far = |i: usize| (ALL[i] - ALL[self.home]).length();
        let range = self.range();
        // From the left, where nothing is in the way.
        let left = |i: &usize| ALL[*i].x < ALL[self.home].x - 1.0;
        (0..ALL.len())
            .filter(fits)
            .filter(left)
            .filter(|&i| far(i) < range)
            .max_by(|a, b| far(*a).total_cmp(&far(*b)))
    }

    fn send(&mut self) {
        self.flash = self.sender().map(|from| Flash { from, size: self.space.a, gone: 0.0 });
    }

    fn draw_flash(&self, p: &Paper, painter: &Painter) {
        let Some(f) = self.flash else { return };
        let (from, to) = (ALL[f.from], ALL[self.home]);
        let way = (to - from).normalize_or(V3::X);
        let side = v3(-way.y, way.x, 0.0);
        let longer = self.space.a / f.size;
        let tint = wave_ink(BLUE_LIGHT * longer);
        // A few waves, drawn far too long. They stretch as space does.
        let wave = 0.3 * longer;
        let head = (from + way * f.gone - self.look) * self.space.a;
        let line = (0..=120).map(|i| {
            let back = 4.0 * wave * f64::from(i) / 120.0;
            let part = f64::from(i) / 120.0;
            let high = 0.24 * sin(TAU * back / wave) * sin(TAU * 0.5 * part);
            p.at(head - way * back + side * high)
        });
        painter.line(line.collect(), Stroke::new(3.0, tint));
    }

    fn draw_chart(&self, p: &Paper, painter: &Painter) {
        let back = Rect::from_two_pos(p.at(v3(2.3, -0.35, 0.0)), p.at(v3(HALF.x, -HALF.y, 0.0)));
        painter.rect_filled(back, 8.0, crate::optics::NIGHT.gamma_multiply(0.94));
        let x = [(0.0, "0"), (10.0, "10"), (20.0, "20"), (30.0, "30")];
        let names = ["Time, in thousand million years", "Size of space, against today"];
        CHART.axes(p, painter, &x, &[(1.0, "1"), (2.0, "2"), (3.0, "3")], names);
        let inside = |q: &&[f64; 2]| q[1] <= 3.0;
        let line = self.course.iter().take_while(inside).map(|q| p.at(CHART.spot(q[0], q[1])));
        painter.line(line.collect(), Stroke::new(2.0, BLUE));
        let now = p.at(CHART.spot(self.space.time / GYR, self.space.a));
        painter.circle(now, 5.0, GOOD, Stroke::new(1.4, Color32::BLACK));
        crate::plots::reading(painter, "space", CHART.frame(p), BLUE, |q| {
            let t = CHART.along(p, q);
            let near = |a: &&[f64; 2]| (a[0] - t).abs();
            let q = self.course.iter().min_by(|a, b| near(a).total_cmp(&near(b)))?;
            let size = format!("{} times today's size", number(digits(q[1], 2)));
            Some((p.at(CHART.spot(q[0], q[1])), [size, format!("after {:.1} thousand million years", q[0])]))
        });
    }
}

/// The colour of a wavelength. Infrared is a dull, dark red here.
fn wave_ink(wave: f64) -> Color32 {
    if wave < 700e-9 { shown(pure(wave), 1.0) } else { Color32::from_rgb(0x86, 0x3A, 0x34) }
}

impl Lab for Growing {
    fn about(&self) -> &str {
        "Space itself grows, and carries the galaxies apart. The arrows show how fast each one moves away from \
         the yellow one. It looks like the middle of everything. Tap any other galaxy and look from there."
    }

    fn step(&mut self) {
        self.step += 1;
        let before = self.space.a;
        self.space.step(STEP);
        let far = covered(before, self.space.a);
        if let Some(f) = &mut self.flash {
            f.gone += far;
            if f.gone >= (ALL[f.from] - ALL[self.home]).length() {
                self.longer = Some(self.space.a / f.size);
                self.flash = None;
            }
        }
        if self.flash.is_none() {
            self.send();
        }
        self.look += (ALL[self.home] - self.look) * (1.0 - exp(-0.12));
        if self.space.time > LAST || self.space.crunched() || self.space.a > 6.0 {
            self.again();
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
        let mut soon = self.space.clone();
        let took = 1e-3 * GYR;
        soon.step(took);
        let far = |i: usize| (ALL[i] - ALL[self.home]).length() * UNIT;
        let near = || (0..ALL.len()).filter(|&i| i != self.home).step_by(9);
        let apart: Vec<f64> = near().map(|i| far(i) * self.space.a).collect();
        let later: Vec<f64> = near().map(|i| far(i) * soon.a).collect();
        let mut all = check_growth(&self.space, &apart, &later, took);
        // The light that is on its way now, from its start to its end.
        if let Some(f) = self.flash {
            all.extend(check_stretch(&self.space, f.size, far(f.from)));
        }
        all
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let per = fs_stars::universe::HUBBLE_UNIT;
        vec![
            ("Size of space, against today", self.space.a, ""),
            ("Speed for each million parsecs", self.space.hubble() / per, "km/s"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        GYR
    }

    fn observer(&self) -> &str {
        if self.home == 0 { "Our galaxy" } else { "Another galaxy" }
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let near = |i: &usize| (self.seat(*i) - v3(-2.6, -1.4, 0.0)).length();
        let i = (1..ALL.len()).min_by(|a, b| near(a).total_cmp(&near(b)))?;
        Some((camera.to_screen(self.seat(i)), "Are we in the middle? Tap another galaxy"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            let set = |lab: &mut Self, matter: f64, dark: f64| {
                *lab = Self { home: lab.home, look: lab.look, step: lab.step, ..Self::new(matter, dark) };
            };
            match s.as_str() {
                "ours" => set(self, 0.315, 0.685),
                "heavy" => set(self, 3.0, 0.0),
                "elsewhere" => self.home = 9,
                "home" => self.home = 0,
                _ => {}
            }
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(-HALF, HALF);
        let inside = p.within(room);
        let rate = self.space.hubble();
        for i in 0..ALL.len() {
            let r = self.seat(i);
            if r.x.abs() > HALF.x + 0.4 || r.y.abs() > HALF.y + 0.4 {
                continue;
            }
            let at = p.at(r);
            if i == self.home {
                inside.circle_stroke(at, 11.0, Stroke::new(1.6, SUN));
                galaxy(&inside, at, i, SUN);
                continue;
            }
            // How far it would get in so many years at its speed now.
            let away = (ALL[i] - ALL[self.home]) * self.space.a * (rate * 1.2 * GYR);
            if away.length() > 0.12 {
                let ink = if rate < 0.0 { BLUE } else { CHALK }.gamma_multiply(0.55);
                arrow(&inside, at, p.at(r + away), Stroke::new(1.3, ink));
            }
            galaxy(&inside, at, i, CHALK);
        }
        self.draw_flash(&p, &inside);
        self.draw_chart(&p, &inside);
        let age = self.space.time / GYR;
        let text = format!("{age:.1} thousand million years after the start");
        let top = p.at(v3(0.9, 4.0, 0.0));
        let back = Rect::from_center_size(top, Vec2::new((8.0 * camera.scale) as f32, 26.0));
        inside.rect_filled(back, 8.0, crate::optics::NIGHT.gamma_multiply(0.85));
        big(&inside, top, Align2::CENTER_CENTER, text, 17.0, CHALK);
        if let Some(longer) = self.longer {
            let text =
                format!("The light that just arrived is stretched {} times", number(digits(longer, 2)));
            let foot = p.at(v3(-6.5, -4.0, 0.0));
            words(&inside, foot, Align2::LEFT_CENTER, text, wave_ink(BLUE_LIGHT * longer).max_light());
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let (mut matter, mut dark) = (100.0 * self.space.matter, 100.0 * self.space.dark);
            let hint = "Matter, dark matter too: 100 % is just enough to keep space flat";
            let a = slide(ui, Icon::Ball, hint, &mut matter, 5.0..=400.0, "%");
            new_row_if_narrow(ui);
            let hint = "Dark energy, which drives space apart";
            let b = slide(ui, Icon::Enlarge, hint, &mut dark, 0.0..=120.0, "%");
            let edit = either(a, b);
            if edit != Edit::None {
                (self.space.matter, self.space.dark) = (matter / 100.0, dark / 100.0);
                self.again();
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        if touch.phase != Phase::Down {
            return None;
        }
        // Not under the chart.
        if touch.at.x > 2.3 && touch.at.y < -0.35 {
            return None;
        }
        let near = |i: &usize| (self.seat(*i) - touch.at).length();
        let i = (0..ALL.len()).min_by(|a, b| near(a).total_cmp(&near(b)))?;
        if near(&i) > 0.35 + touch.reach || i == self.home {
            return None;
        }
        self.home = i;
        (self.flash, self.longer) = (None, None);
        Some(Edit::New)
    }
}

/// A small galaxy. They do not grow with space: gravity holds each together.
fn galaxy(painter: &Painter, at: eframe::egui::Pos2, seed: usize, ink: Color32) {
    let turn = seed as f64 * 2.4;
    painter.circle_filled(at, 2.2, ink);
    for side in [0.0, TAU / 2.0] {
        let arm = (0..7).map(|i| {
            let part = f64::from(i) / 6.0;
            let a = turn + side + 2.6 * part;
            at + Vec2::new(cos(a) as f32, sin(a) as f32) * (1.5 + 5.0 * part) as f32
        });
        painter.line(arm.collect(), Stroke::new(1.3, ink.gamma_multiply(0.8)));
    }
}

trait Light {
    fn max_light(self) -> Self;
}

impl Light for Color32 {
    /// Light enough to read.
    fn max_light(self) -> Self {
        Color32::from_rgb(self.r().max(0x90), self.g().max(0x70), self.b().max(0x70))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_arrives_with_longer_waves() {
        let mut s = Growing::new(0.315, 0.685);
        for _ in 0..500 {
            s.step();
        }
        let longer = s.longer.expect("light has arrived by now");
        assert!((1.5..2.2).contains(&longer), "{longer}");
    }
}
