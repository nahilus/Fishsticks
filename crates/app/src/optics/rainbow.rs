//! Sunlight in a drop of rain, and the rainbow that many drops make.

use super::colour::mixed;
use super::{CHALK, FAINT, Paper, Slide, boxed, dashes, handle, light, square, words};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use eframe::egui::{Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::math::{TAU, acos, asin, cos, sin};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_bench};
use fs_optics::{AIR, Bench, Colour, Fans, GLASSES, Kind, Polar, Thing, Trace, split};
use std::rc::Rc;

const DEGREE: f64 = TAU / 360.0;
const ROOM: [f64; 2] = [0.8, 0.45];
/// A real drop is a hundred times smaller. The angles are the same.
const RADIUS: f64 = 0.17;
const DROP: [f64; 2] = [-0.17, 0.02];
const SUN: f64 = -0.72;
const TICK: f64 = 1e-11;
/// The picture of the sky: its left, right, low and high edge.
const SKY: [f64; 4] = [0.2, 0.78, -0.4, 0.4];
/// Degrees of sky from its low edge to its high one, and how far below that
/// edge the point opposite the sun is.
const TALL: f64 = 48.0;
const BELOW: f64 = 12.0;
const BINS: usize = 260;
const BIN: f64 = 0.25;

#[derive(Clone)]
pub struct Rainbow {
    /// Where the beam meets the drop, over its radius.
    high: f64,
    /// Light falls on all of the drop.
    all: bool,
    bench: Bench,
    trace: Trace,
    sky: Rc<Vec<Color32>>,
    picture: Slide,
    step: u64,
    held: bool,
    fresh: bool,
}

pub fn rainbow() -> Box<dyn Lab> {
    boxed(Rainbow::new())
}

/// Angle at which light comes back, against the point opposite the sun, and
/// the part of it that does. It is thrown back once or twice inside.
fn returns(high: f64, wave: f64, twice: bool) -> (f64, f64) {
    let n = GLASSES[1].index(wave);
    let i = asin(high);
    let r = asin(high * AIR / n);
    let (into, inside) = (split(AIR, n.into(), cos(i)), split(n, AIR.into(), cos(r)));
    let part = |k: usize| {
        into.passed[k]
            * if twice { square(inside.reflected[k]) } else { inside.reflected[k] }
            * inside.passed[k]
            / 2.0
    };
    let angle = if twice { TAU / 2.0 + 2.0 * i - 6.0 * r } else { 4.0 * r - 2.0 * i };
    (angle.abs() / DEGREE, part(0) + part(1))
}

const SKY_DOTS: [usize; 2] = [160, 220];

/// The colours of the sky opposite the sun, when rain falls there.
fn sky() -> Vec<Color32> {
    const WAVES: usize = 31;
    const LINES: usize = 1500;
    let table: Vec<Vec<f64>> = (0..WAVES)
        .map(|w| {
            let wave = (400.0 + 10.0 * w as f64) * 1e-9;
            let mut bins = vec![0.0; BINS];
            for k in 0..LINES {
                let high = (k as f64 + 0.5) / LINES as f64;
                for twice in [false, true] {
                    let (angle, part) = returns(high, wave, twice);
                    // The sun is half a degree wide.
                    for spread in [-0.2, -0.1, 0.0, 0.1, 0.2] {
                        if let Some(b) = bins.get_mut(((angle + spread).max(0.0) / BIN) as usize) {
                            *b += part * high / 5.0;
                        }
                    }
                }
            }
            // Over the ring of sky that each bin covers.
            let ring = |i: usize| sin((i as f64 + 0.5) * BIN * DEGREE);
            bins.iter().enumerate().map(|(i, b)| b / ring(i)).collect()
        })
        .collect();
    let most = table[20].iter().skip(100).copied().fold(0.0, f64::max);
    let ring: Vec<[f64; 3]> = (0..BINS)
        .map(|i| {
            mixed(|w| table[(((w * 1e9 - 400.0) / 10.0).round().max(0.0) as usize).min(WAVES - 1)][i] / most)
        })
        .collect();
    let [nx, ny] = SKY_DOTS;
    let wide = TALL * (SKY[1] - SKY[0]) / (SKY[3] - SKY[2]);
    let dot = |k: usize| {
        let x = wide * ((k % nx) as f64 + 0.5) / nx as f64 - wide / 2.0;
        let y = TALL * (1.0 - ((k / nx) as f64 + 0.5) / ny as f64);
        let angle = (x * x + (y + BELOW) * (y + BELOW)).sqrt() / BIN;
        let bow = ring[(angle as usize).min(BINS - 1)];
        let cloud = [0.13, 0.16, 0.20].map(|c| c * (1.2 - 0.5 * y / TALL));
        let hill = 5.0 + 1.6 * sin(x * 0.35) + 0.8 * sin(x * 0.9 + 1.0);
        if y < hill {
            return Color32::from_rgb(0x1E, 0x33, 0x25);
        }
        let to_byte = |c: f64| (255.0 * (1.0 - fs_core::math::exp(-1.9 * c)).clamp(0.0, 1.0).sqrt()) as u8;
        let [r, g, b] = [0, 1, 2].map(|j| to_byte(0.35 * cloud[j] + 0.55 * bow[j].max(0.0)));
        Color32::from_rgb(r, g, b)
    };
    (0..nx * ny).map(dot).collect()
}

impl Rainbow {
    fn new() -> Self {
        let mut lab = Self {
            high: 0.5,
            all: false,
            bench: Bench::new(1.0, vec![]),
            trace: Trace::default(),
            sky: Rc::new(sky()),
            picture: Slide::default(),
            step: 0,
            held: false,
            fresh: false,
        };
        lab.shine();
        lab
    }

    fn shine(&mut self) {
        let [x, y] = DROP;
        let drop = Thing::new(Kind::Drop { radius: RADIUS, glass: GLASSES[1] }, x, y);
        let (fan, at) = if self.all {
            // The upper half. The lower half does the same, upside down.
            (Fans::Level { width: 0.98 * RADIUS, count: 34 }, y + 0.5 * RADIUS)
        } else {
            (Fans::One, y + self.high * RADIUS)
        };
        let lamp = Kind::Lamp { colour: Colour::White, polar: Polar::Mixed, fan };
        self.bench = Bench::new(1.0, vec![drop, Thing::new(lamp, SUN, at)]);
        self.trace = self.bench.trace();
    }

    /// Angles at which red and violet come back.
    fn angles(&self) -> [f64; 2] {
        [660e-9, 430e-9].map(|w| returns(self.high, w, false).0)
    }

    fn sky_at(&self, p: &Paper, angle: f64) -> Pos2 {
        let y = SKY[2] + (angle - BELOW) / TALL * (SKY[3] - SKY[2]);
        p.at(v3((SKY[0] + SKY[1]) / 2.0, y, 0.0))
    }

    fn row(&mut self, ui: &mut Ui) -> Edit {
        for (all, label) in [(false, "One sunbeam"), (true, "All of the sunlight")] {
            if ui.selectable_label(self.all == all, label).clicked() && self.all != all {
                self.all = all;
                self.shine();
                return Edit::New;
            }
        }
        Edit::None
    }
}

impl Lab for Rainbow {
    fn about(&self) -> &str {
        "A rainbow is sunlight that comes back out of drops of rain. Drag the sunbeam up and down, and watch \
         how high in the sky its colours go. They all turn back near 42°."
    }

    fn step(&mut self) {
        self.step += 1;
    }

    fn step_size(&self) -> f64 {
        TICK
    }

    fn step_number(&self) -> u64 {
        self.step
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_bench(&self.bench, &self.trace)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let [red, violet] = self.angles();
        vec![("Red comes back at", red, "°"), ("Violet comes back at", violet, "°")]
    }

    fn view(&self) -> (V3, f64) {
        (v3(0.0, -0.03, 0.0), 1.06)
    }

    fn speed(&self) -> f64 {
        1e-9
    }

    fn observer(&self) -> &str {
        "Drop"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = v3(SUN, DROP[1] + self.high * RADIUS, 0.0);
        Some((camera.to_screen(at), "Drag the sunbeam up and down, and watch the dots in the sky."))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let corner = v3(ROOM[0], ROOM[1], 0.0);
        let inside = p.within(p.night(-corner, corner));
        let [x, y] = DROP;
        let r = (p.at(v3(RADIUS, 0.0, 0.0)) - p.at(V3::ZERO)).x;
        let water = Color32::from_rgba_unmultiplied(0x4C, 0x9F, 0xD0, 60);
        inside.circle(p.at(v3(x, y, 0.0)), r, water, Stroke::new(1.5, CHALK));
        let now = self.step as f64 * TICK;
        let lines = self.trace.rays.iter().filter(|r| r.depth == 0).count() as f64;
        let sun = if self.all { 0.12 } else { 0.42 };
        let bright = |r: &fs_optics::Ray| {
            let part = r.total() * lines;
            // Only the way of the rainbow: in, back once, and out.
            let main = r.depth <= 2 || r.depth == 3 && r.leaves && r.way.x < 0.0;
            Some(if main && part < 0.3 { 3.0 * sun * part.sqrt() } else { sun * part.sqrt() })
        };
        let left = p.within(Rect::from_two_pos(p.at(-corner), p.at(v3(SKY[0] - 0.02, corner.y, 0.0))));
        let left = if self.all { left } else { left.with_clip_rect(left.clip_rect()) };
        light(&p, &left, &self.trace.rays, now, bright);
        let from = p.at(v3(SUN, y + if self.all { 0.5 } else { self.high } * RADIUS, 0.0));
        if !self.all {
            handle(&left, from);
        }
        words(&left, from - Vec2::new(0.0, 14.0), Align2::CENTER_BOTTOM, "Sunlight", CHALK);
        // The angle at which the light of the rainbow comes back.
        let out = self.trace.rays.iter().filter(|r| r.depth == 3 && r.leaves && r.way.x < 0.0);
        if !self.all
            && let Some(ray) = out.max_by(|a, b| a.wave.total_cmp(&b.wave))
        {
            let angle = acos((-ray.way.x).clamp(-1.0, 1.0));
            let turn = ray.way.y.signum();
            let end = |a: f64, far: f64| ray.from + v3(-cos(a), turn * sin(a), 0.0) * far;
            dashes(&left, p.at(ray.from), p.at(end(0.0, 0.3)), Stroke::new(1.2, CHALK));
            let arc = (0..=16).map(|i| p.at(end(angle * f64::from(i) / 16.0, 0.13))).collect();
            left.add(Shape::line(arc, Stroke::new(1.4, CHALK)));
            let text = format!("{:.1}°", angle / DEGREE);
            words(&left, p.at(end(angle / 2.0, 0.19)), Align2::CENTER_CENTER, text, CHALK);
        }
        // The sky.
        let frame = Rect::from_two_pos(p.at(v3(SKY[0], SKY[2], 0.0)), p.at(v3(SKY[1], SKY[3], 0.0)));
        self.picture.show(&inside, frame, SKY_DOTS, self.sky.to_vec());
        inside.rect_stroke(frame, 4.0, Stroke::new(2.0, FAINT), eframe::egui::StrokeKind::Outside);
        words(&inside, frame.center_top() + Vec2::new(0.0, 8.0), Align2::CENTER_TOP, "In the sky", CHALK);
        if !self.all {
            let panel = p.within(frame);
            for wave in fs_optics::WHITE {
                let at = self.sky_at(&p, returns(self.high, wave, false).0);
                let tint = super::colour::shown(super::colour::pure(wave), 1.0);
                panel.circle_filled(at, 4.0, tint);
            }
            let at = self.sky_at(&p, self.angles()[0]);
            words(&panel, at + Vec2::new(10.0, 0.0), Align2::LEFT_CENTER, "this beam", Color32::WHITE);
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| self.row(ui)).inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let y = DROP[1] + self.high * RADIUS;
                let along = touch.at.x > SUN - 0.05 && touch.at.x < DROP[0];
                self.held = !self.all && along && (touch.at.y - y).abs() < 2.0 * touch.reach;
                self.fresh = true;
                self.held.then_some(Edit::None)
            }
            Phase::Move => {
                if !self.held {
                    return None;
                }
                self.high = ((touch.at.y - DROP[1]) / RADIUS).clamp(0.02, 0.985);
                self.shine();
                Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More })
            }
            Phase::Up => std::mem::take(&mut self.held).then_some(Edit::None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bows are where people see them: 42° for red, 40° to 41° for violet,
    /// and the second one near 51° with its colours the other way round.
    #[test]
    fn bows_are_where_they_should_be() {
        let edge = |wave, twice| {
            let all = (1..1000).map(|i| returns(f64::from(i) / 1000.0, wave, twice).0);
            if twice { all.skip(600).fold(f64::MAX, f64::min) } else { all.fold(0.0, f64::max) }
        };
        let [red, violet] = [660e-9, 430e-9].map(|w| edge(w, false));
        assert!((red - 42.4).abs() < 0.3 && (0.9..2.2).contains(&(red - violet)), "{red} {violet}");
        let [red, violet] = [660e-9, 430e-9].map(|w| edge(w, true));
        assert!((red - 50.3).abs() < 0.5 && violet > red, "{red} {violet}");
    }

    /// The formula for the picture agrees with rays that are followed.
    #[test]
    fn the_sky_agrees_with_the_rays() {
        let mut lab = Rainbow::new();
        for high in [0.2, 0.6, 0.86, 0.95] {
            lab.high = high;
            lab.shine();
            let ray =
                lab.trace.rays.iter().find(|r| r.depth == 3 && r.leaves && r.wave == 660e-9 && r.way.x < 0.0);
            let ray = ray.expect("light comes back");
            let (angle, part) = returns(high, 660e-9, false);
            assert!((acos(-ray.way.x) / DEGREE - angle).abs() < 1e-6, "{high}");
            assert!((ray.total() * 9.0 / part - 1.0).abs() < 1e-9, "{high}");
        }
    }
}
