//! X-rays bounce off electrons, and come away with longer waves.

use super::{BLUE, GOOD, HALF, HIGH, Hand, SUN, big};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, dashes, handle, words};
use crate::waves::slide;
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, StrokeKind, Ui, Vec2};
use fs_core::math::{PI, atan2, cos, sin};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_bounce};
use fs_quantum::compton::{BINS, EACH, OPEN, STEP, Target, longer, rest, round, wave};

const PM: f64 = 1e-12;
const CENTRE: V3 = v3(-2.3, 0.4, 0.0);
/// The way to the detector, and units for each step of light.
const FAR: f64 = 3.1;
const GO: f64 = 0.105;
/// Units for a wavelength of 1 pm.
const LONG: f64 = 0.085;
/// What the detector counts: left, right, foot, top.
const GRAPH: [f64; 4] = [2.3, 6.3, -2.9, 1.7];

#[derive(Clone)]
pub struct Bounce {
    target: Target,
    hand: Hand<()>,
}

pub fn compton() -> Box<dyn Lab> {
    let mut target = Target::new(5.0 * PM, PI / 2.0);
    target.many(1500);
    Box::new(Bounce { target, hand: Hand::default() })
}

impl Bounce {
    /// No eye sees X-rays. Here violet stands for the lamp's own, and red for the
    /// longest that can come back.
    fn tint(&self, wave: f64) -> Color32 {
        let part = ((wave - self.target.wave) / longer(PI)).clamp(0.0, 1.0);
        let mix = |a: f64, b: f64| (a + (b - a) * part) as u8;
        Color32::from_rgb(mix(155.0, 255.0), mix(120.0, 90.0), mix(255.0, 80.0))
    }

    /// A short train of waves with its middle at `at`.
    fn train(&self, p: &Paper, painter: &Painter, at: V3, way: V3, wave: f64) {
        let across = v3(-way.y, way.x, 0.0);
        let half = 0.8;
        let unit = LONG * wave / PM;
        let spot = |i: i32| {
            let x = f64::from(i) / 40.0 * half;
            let shape = cos(0.5 * PI * x / half);
            p.at(at + way * x + across * (0.24 * shape * shape * sin(2.0 * PI * x / unit)))
        };
        painter.line((-40..=40).map(spot).collect(), Stroke::new(2.2, self.tint(wave)));
    }

    fn graph(&self, p: &Paper, painter: &Painter) {
        let [left, right, foot, top] = GRAPH;
        let t = &self.target;
        let at = |w: f64, y: f64| {
            let bin = (w - t.wave) / (t.far() - t.wave) * (BINS - 6) as f64 + 5.5;
            p.at(v3(left + (right - left) * bin / BINS as f64, foot + (top - foot) * y, 0.0))
        };
        let room = Rect::from_two_pos(p.at(v3(left, foot, 0.0)), p.at(v3(right, top, 0.0)));
        painter.rect_stroke(room, 0.0, Stroke::new(1.0, FAINT), StrokeKind::Outside);
        let most = f64::from(t.counts.iter().copied().max().unwrap_or(0)).max(6.0);
        for (i, n) in t.counts.iter().enumerate().filter(|(_, n)| **n > 0) {
            let w = t.wave + (i as f64 - 5.0) / (BINS - 6) as f64 * (t.far() - t.wave);
            let x = |k: f64| left + (right - left) * k / BINS as f64;
            let y = foot + (top - foot) * 0.86 * f64::from(*n) / most;
            let bar =
                Rect::from_two_pos(p.at(v3(x(i as f64), foot, 0.0)), p.at(v3(x(i as f64 + 1.0), y, 0.0)));
            painter.rect_filled(bar, 0.0, self.tint(w));
        }
        dashes(painter, at(t.wave, 0.0), at(t.wave, 1.0), Stroke::new(1.4, self.tint(t.wave)));
        words(
            painter,
            at(t.wave, 1.0) - Vec2::new(0.0, 4.0),
            Align2::CENTER_BOTTOM,
            "lamp",
            self.tint(t.wave),
        );
        let due = t.wave + longer(t.detector);
        words(
            painter,
            room.center_top() - Vec2::new(0.0, 22.0),
            Align2::CENTER_BOTTOM,
            "What the detector counts",
            CHALK,
        );
        words(painter, room.center_bottom() + Vec2::new(0.0, 5.0), Align2::CENTER_TOP, "Wavelength →", FAINT);
        let text = format!("{:.1} pm → {:.1} pm", t.wave / PM, due / PM);
        big(painter, room.center_bottom() + Vec2::new(0.0, 24.0), Align2::CENTER_TOP, text, 18.0, GOOD);
    }
}

impl Lab for Bounce {
    fn about(&self) -> &str {
        "X-rays hit electrons. Light bounces off as a ball does: it gives some of its energy to the electron, \
         and flies on with a longer wave. The more it turns, the longer its wave. Drag the detector round and \
         see. This is how we know that light has momentum."
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            self.target.detector = match s.as_str() {
                "ahead" => 0.0,
                "behind" => 170.0_f64.to_radians(),
                _ => continue,
            };
            self.target.afresh();
            self.target.many(1500);
        }
    }

    fn step(&mut self) {
        self.target.step();
    }

    fn step_size(&self) -> f64 {
        STEP
    }

    fn step_number(&self) -> u64 {
        self.target.steps
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        vec![check_bounce(&self.target)]
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let angle = self.target.detector;
        vec![
            ("Angle of the detector", angle.to_degrees(), "°"),
            ("Wave gets longer by", longer(angle) / PM, "pm"),
            ("Photons counted", f64::from(self.target.seen()), ""),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        40.0 * STEP
    }

    fn observer(&self) -> &str {
        "Lamp"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let a = self.target.detector;
        let at = CENTRE + v3(cos(a), sin(a), 0.0) * FAR;
        Some((camera.to_screen(at), "Drag the detector round. How does the light change?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let t = &self.target;
        let scale = camera.scale;
        // The way round, brighter where more light goes.
        for pair in round(t, 90).windows(2) {
            let [a, b] = [pair[0][0], pair[1][0]].map(|a| p.at(CENTRE + v3(cos(a), sin(a), 0.0) * FAR));
            inside
                .line_segment([a, b], Stroke::new(3.0, CHALK.gamma_multiply(0.06 + 0.4 * pair[0][1] as f32)));
        }
        // The lamp, and its light on the way in.
        let lamp = v3(-HALF.x + 0.5, CENTRE.y, 0.0);
        let body = Rect::from_center_size(p.at(lamp), Vec2::new(0.5, 0.9) * scale as f32);
        inside.rect(
            body,
            4.0,
            Color32::from_rgb(0x55, 0x60, 0x5C),
            Stroke::new(1.4, CHALK),
            StrokeKind::Inside,
        );
        words(&inside, body.center_bottom() + Vec2::new(0.0, 4.0), Align2::CENTER_TOP, "X-rays", FAINT);
        let left = EACH - t.steps % EACH;
        let from = CENTRE - V3::X * (GO * left as f64);
        if from.x > lamp.x + 0.5 {
            self.train(&p, &inside, from, V3::X, t.wave);
        }
        inside.circle(p.at(CENTRE), (0.13 * scale) as f32, BLUE, Stroke::new(1.2, CHALK));
        for h in &t.hits {
            let age = (t.steps - h.step) as f64;
            let way = h.photon.push.normalize();
            let at = CENTRE + way * (GO * age);
            if (at - CENTRE).length() < FAR + 0.4 {
                self.train(&p, &inside, at, way, wave(h.photon.energy));
            }
            // As fast as it is, beside light.
            let quick = h.electron.push * (GO * age / h.electron.energy);
            let at = CENTRE + quick;
            if quick.length() < FAR + 0.4 && age > 0.0 {
                inside.circle(p.at(at), (0.13 * scale) as f32, BLUE, Stroke::new(1.2, CHALK));
                let push = h.electron.push / rest() * 1.1;
                inside.arrow(p.at(at), p.at(at + push) - p.at(at), Stroke::new(2.0, SUN));
            }
        }
        // The detector takes in a part of the circle.
        let a = t.detector;
        let arc = |k: i32| {
            let b = a + OPEN * f64::from(k) / 4.0;
            p.at(CENTRE + v3(cos(b), sin(b), 0.0) * (FAR + 0.12))
        };
        inside.line((-4..=4).map(arc).collect(), Stroke::new(7.0, GOOD));
        handle(&inside, p.at(CENTRE + v3(cos(a), sin(a), 0.0) * (FAR + 0.3)));
        let degrees = a.to_degrees().abs();
        let inner = p.at(CENTRE + v3(cos(a), sin(a), 0.0) * (FAR - 0.45));
        words(&inside, inner, Align2::CENTER_CENTER, format!("{degrees:.0}°"), CHALK);
        self.graph(&p, &inside);
        let at = p.at(v3(-HALF.x + 0.2, -HALF.y + 0.15, 0.0));
        let text = "Violet: as from the lamp. Red: longer waves";
        words(&inside, at, Align2::LEFT_BOTTOM, text, FAINT);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal(|ui| {
            let mut pm = self.target.wave / PM;
            let slid = slide(ui, Icon::Wavelength, "Wavelength of the X-rays", &mut pm, 1.0..=20.0, "pm");
            if slid != Edit::None {
                self.target.wave = pm * PM;
                self.target.afresh();
                self.target.many(1500);
            }
            slid
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let d = touch.at - CENTRE;
                self.hand.down(((d.length() - FAR - 0.2).abs() < 0.4 + touch.reach).then_some(()))
            }
            Phase::Move => {
                self.hand.held?;
                let d = touch.at - CENTRE;
                self.target.detector = atan2(d.y, d.x);
                self.target.afresh();
                self.target.many(1500);
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_quantum::compton::turned;

    #[test]
    fn the_detector_finds_what_the_formula_says() {
        let mut t = Target::new(5.0 * PM, PI / 2.0);
        t.many(6000);
        let top = (0..BINS).max_by_key(|&i| t.counts[i]).unwrap() as f64;
        let found = t.wave + (top - 5.0) / (BINS - 6) as f64 * (t.far() - t.wave);
        assert!((found - t.wave - longer(PI / 2.0)).abs() < 0.3 * PM);
        assert!(turned(&fs_quantum::compton::bounce(1e-14, 1.0)[0]) > 0.0);
    }
}
