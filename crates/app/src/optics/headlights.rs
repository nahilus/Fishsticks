//! A car at night, far away. Are those two headlights, or one?

use super::colour::{pure, shown};
use super::{CHALK, FAINT, Paper, Slide, boxed, eye, handle, words};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::waves::slide;
use eframe::egui::{Align2, Color32, CornerRadius, Painter, Rect, Stroke, Ui, Vec2};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_round};
use fs_optics::Round;

const WAVE: f64 = 570e-9;
/// From one headlight to the other, in metres.
const APART: f64 = 1.5;
/// The car drives this fast, in metres a second.
const FAST: f64 = 25.0;
/// Where each new car starts.
const AWAY: f64 = 12_000.0;
const NEAREST: f64 = 500.0;
const FURTHEST: f64 = 20_000.0;
const STEP: f64 = 0.1;
const EYE: f64 = 0.003;
const BINOCULARS: f64 = 0.05;
const DOTS: usize = 120;
/// The picture shows this many metres each way from the middle of the car.
const FIELD: f64 = 2.4;
/// Lengths below are those of the drawing. The picture is square.
const HALF: f64 = 3.0;
const ROAD: [f64; 3] = [-2.6, 9.6, -4.3];

#[derive(Clone)]
pub struct Headlights {
    round: Round,
    /// How far away the car was when the drive began.
    from: f64,
    step: u64,
    /// The step at which it was there.
    since: u64,
    picture: Slide,
    held: bool,
    fresh: bool,
}

pub fn headlights() -> Box<dyn Lab> {
    boxed(Headlights::new())
}

impl Headlights {
    fn new() -> Self {
        Self {
            round: Round { diameter: EYE },
            from: AWAY,
            step: 0,
            since: 0,
            picture: Slide::default(),
            held: false,
            fresh: false,
        }
    }

    /// Once it is here, the next car comes from far away.
    fn far(&self) -> f64 {
        let gone = FAST * STEP * (self.step - self.since) as f64;
        let first = self.from - NEAREST;
        if gone <= first { self.from - gone } else { AWAY - (gone - first) % (AWAY - NEAREST) }
    }

    fn put(&mut self, far: f64) {
        (self.from, self.since) = (far.clamp(NEAREST, FURTHEST), self.step);
    }

    /// 1.22 λ/D, in radians.
    fn limit(&self) -> f64 {
        1.22 * WAVE / self.round.diameter
    }

    fn told_apart(&self) -> bool {
        APART / self.far() > self.limit()
    }

    /// Brightness of one headlight, at a place this many metres from it.
    fn glow(&self, gap: f64) -> f64 {
        self.round.far(gap / self.far(), WAVE)
    }

    fn dots(&self) -> Vec<Color32> {
        // The glow depends only on the distance, so it is worked out once.
        const TABLE: usize = 240;
        let reach = 2.0 * FIELD + APART;
        let glow: Vec<f64> = (0..=TABLE).map(|i| self.glow(reach * i as f64 / TABLE as f64)).collect();
        let light = pure(WAVE).map(|c| 0.8 * c + 0.2);
        let at = |x: f64, y: f64| {
            let gap = (x * x + y * y).sqrt();
            // A lamp has a size of its own.
            let own = f64::from(u8::from(gap < 0.09));
            let place = gap / reach * TABLE as f64;
            let i = (place as usize).min(TABLE - 1);
            own.max(glow[i] + (glow[i + 1] - glow[i]) * (place - i as f64).min(1.0))
        };
        let dot = |k: usize| {
            let x = FIELD * (2.0 * ((k % DOTS) as f64 + 0.5) / DOTS as f64 - 1.0);
            let y = FIELD * (1.0 - 2.0 * ((k / DOTS) as f64 + 0.5) / DOTS as f64);
            shown(light, (at(x - APART / 2.0, y) + at(x + APART / 2.0, y)).min(1.0))
        };
        (0..DOTS * DOTS).map(dot).collect()
    }

    /// Where on the drawn road a distance is.
    fn road(far: f64) -> f64 {
        ROAD[0] + 0.7 + (ROAD[1] - ROAD[0] - 0.7) * far / FURTHEST
    }

    fn row(&mut self, ui: &mut Ui) -> Edit {
        let mut edit = Edit::None;
        for (wide, label) in [(EYE, "Eye"), (BINOCULARS, "Binoculars")] {
            let on = self.round.diameter == wide;
            if ui.selectable_label(on, label).clicked() && !on {
                (self.round.diameter, edit) = (wide, Edit::New);
            }
        }
        let mut mm = self.round.diameter * 1000.0;
        let slid = slide(ui, Icon::Telescope, "Width of the opening, D", &mut mm, 1.0..=60.0, "mm");
        if slid != Edit::None {
            (self.round.diameter, edit) = (mm / 1000.0, slid);
        }
        edit
    }
}

impl Lab for Headlights {
    fn about(&self) -> &str {
        "A car comes towards you at night. Far away, its two headlights look like one, because light spreads \
         as it enters your eye. Drag the car, and see when one light becomes two."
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
        vec![check_round(&self.round, WAVE)]
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Distance of the car", self.far() / 1000.0, "km"),
            ("Angle between the lights", 1000.0 * APART / self.far(), "mrad"),
            ("Finest detail, 1.22 λ/D", 1000.0 * self.limit(), "mrad"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (v3(3.5, -1.2, 0.0), 9.6)
    }

    fn speed(&self) -> f64 {
        30.0
    }

    fn observer(&self) -> &str {
        "You"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = v3(Self::road(self.far()), ROAD[2], 0.0);
        Some((camera.to_screen(at), "Drag me nearer. When do you see two lights?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(v3(-3.3, 3.4, 0.0), v3(10.3, -5.4, 0.0)));
        let half = v3(HALF, HALF, 0.0);
        let frame = Rect::from_two_pos(p.at(-half), p.at(half));
        let dots = self.dots();
        self.picture.show(&inside, frame, [DOTS, DOTS], dots);
        // The car itself is too dark to see, so only its outline is drawn.
        let place = |x: f64, y: f64| p.at(v3(x, y, 0.0) * (HALF / FIELD));
        let ink = Stroke::new(1.4, FAINT.gamma_multiply(0.8));
        let body = Rect::from_two_pos(place(-1.0, 0.3), place(1.0, -0.45));
        inside.rect_stroke(body, CornerRadius::same(8), ink, eframe::egui::StrokeKind::Middle);
        let roof = [(-0.85, 0.3), (-0.62, 0.92), (0.62, 0.92), (0.85, 0.3)];
        inside.line(roof.map(|(x, y)| place(x, y)).to_vec(), ink);
        inside.rect_stroke(frame, 0.0, Stroke::new(1.2, FAINT), eframe::egui::StrokeKind::Outside);
        let under = frame.center_bottom() - Vec2::new(0.0, 8.0);
        words(&inside, under, Align2::CENTER_BOTTOM, "What you see", CHALK);
        // Brightness along the line through both.
        let (foot, high, centre) = (-1.7, 2.6, 6.7);
        let spot = |x: f64, y: f64| p.at(v3(centre + x * HALF / FIELD, foot + high * y, 0.0));
        let line = |f: &dyn Fn(f64) -> f64| {
            (0..=300).map(|i| FIELD * (f64::from(i) / 150.0 - 1.0)).map(|x| spot(x, f(x))).collect::<Vec<_>>()
        };
        let one = |x: f64, s: f64| self.glow((x - s * APART / 2.0).abs());
        for s in [-1.0, 1.0] {
            inside.line(line(&|x| one(x, s)), Stroke::new(1.3, FAINT));
        }
        let sum = line(&|x| one(x, -1.0) + one(x, 1.0));
        inside.line(sum, Stroke::new(2.4, shown(pure(WAVE), 0.9)));
        inside.line_segment([spot(-FIELD, 0.0), spot(FIELD, 0.0)], Stroke::new(1.2, CHALK));
        words(&inside, spot(0.0, 0.0) + Vec2::new(0.0, 8.0), Align2::CENTER_TOP, "Brightness", FAINT);
        let chart = Rect::from_two_pos(spot(-FIELD, 1.0), spot(FIELD, 0.0));
        crate::plots::reading(&inside, "headlights", chart, shown(pure(WAVE), 0.9), |q| {
            let x = FIELD * (2.0 * f64::from((q.x - chart.left()) / chart.width()) - 1.0);
            let both = one(x, -1.0) + one(x, 1.0);
            let side = if x < 0.0 { "left" } else { "right" };
            let place = match x.abs() {
                x if x < 0.05 => "in the middle".into(),
                x => format!("{x:.1} m to the {side}"),
            };
            Some((spot(x, both), [format!("{:.0} % of one lamp", 100.0 * both), place]))
        });
        let (text, ink) = if self.told_apart() {
            ("Two lights", Color32::from_rgb(0x7F, 0xE0, 0xA4))
        } else {
            ("One light?", CHALK)
        };
        words(&inside, p.at(v3(centre, 2.6, 0.0)), Align2::CENTER_CENTER, text, ink);
        // The road.
        let at = |far: f64| p.at(v3(Self::road(far), ROAD[2], 0.0));
        inside.line_segment([at(0.0), at(FURTHEST)], Stroke::new(2.0, FAINT));
        for km in [0, 5, 10, 15, 20] {
            let tick = at(1000.0 * f64::from(km));
            inside.line_segment([tick, tick + Vec2::new(0.0, 6.0)], Stroke::new(1.4, FAINT));
            words(&inside, tick + Vec2::new(0.0, 9.0), Align2::CENTER_TOP, format!("{km} km"), FAINT);
        }
        let turn = at(APART / self.limit());
        if APART / self.limit() < FURTHEST {
            let ink = Stroke::new(2.0, Color32::from_rgb(0x7F, 0xE0, 0xA4));
            inside.line_segment([turn - Vec2::new(0.0, 9.0), turn + Vec2::new(0.0, 5.0)], ink);
        }
        eye(&inside, at(0.0) - Vec2::new(18.0, 0.0), Vec2::new(1.0, 0.0));
        let car = at(self.far());
        let hull = Rect::from_center_size(car - Vec2::new(0.0, 7.0), Vec2::new(30.0, 9.0));
        inside.rect_filled(hull, CornerRadius::same(3), CHALK);
        let cabin = Rect::from_center_size(car - Vec2::new(-1.0, 14.0), Vec2::new(16.0, 8.0));
        inside.rect_filled(cabin, CornerRadius::same(3), CHALK);
        handle(&inside, car);
        let text = format!("{:.1} km", self.far() / 1000.0);
        words(&inside, car - Vec2::new(0.0, 21.0), Align2::CENTER_BOTTOM, text, CHALK);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| self.row(ui)).inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let car = v3(Self::road(self.far()), ROAD[2] + 0.1, 0.0);
                self.held = (touch.at - car).length() < 0.3 + touch.reach;
                self.fresh = true;
                self.held.then_some(Edit::None)
            }
            Phase::Move => {
                if !self.held {
                    return None;
                }
                let part = (touch.at.x - Self::road(0.0)) / (Self::road(FURTHEST) - Self::road(0.0));
                self.put(part * FURTHEST);
                Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More })
            }
            Phase::Up => std::mem::take(&mut self.held).then_some(Edit::None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_light_becomes_two_as_the_car_comes_near() {
        let mut lab = Headlights::new();
        assert!(!lab.told_apart());
        let dip = |lab: &Headlights| lab.round.dip(APART / lab.far(), WAVE);
        lab.put(APART / lab.limit());
        assert!((dip(&lab) - 0.735).abs() < 0.01, "{}", dip(&lab));
        // Four minutes of driving, and then the next car.
        (0..2360).for_each(|_| lab.step());
        assert!(lab.told_apart() && lab.far() < 600.0 && dip(&lab) < 0.05, "{}", lab.far());
        (0..100).for_each(|_| lab.step());
        assert!(lab.far() > 11_000.0);
        lab.put(15_000.0);
        assert!(!lab.told_apart());
        lab.round.diameter = BINOCULARS;
        assert!(lab.told_apart());
    }
}
