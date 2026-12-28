//! Clocks on satellites, and why a map in a phone needs Einstein.

use super::{BAD, BLUE, GOOD, HALF, HIGH, Hand, SUN, big, choose};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, handle, words};
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, Ui, Vec2};
use fs_core::constants::{EARTH_MASS, EARTH_RADIUS, NATURE};
use fs_core::math::turn;
use fs_core::{V3, v3};
use fs_curved::{Hole, Path, circling, still};
use fs_laws::{Verdict, check_clock};

const EARTH: Hole = Hole { mass: EARTH_MASS };
const STEP: f64 = 60.0;
const DAY: f64 = 86_400.0;
/// Units of the drawing for the radius of Earth, and its middle.
const UNIT: f64 = 0.62;
const MIDDLE: V3 = v3(-2.6, -0.25, 0.0);
const LOW: f64 = 1.063;
const HIGHEST: f64 = 6.62;
/// The map: middle and half its size, and kilometres to its edge.
const MAP: V3 = v3(4.5, -1.5, 0.0);
const SIDE: f64 = 1.9;

const KNOWN: [(f64, &str); 3] = [(1.063, "Space station"), (4.169, "GPS satellite"), (6.617, "TV satellite")];

#[derive(Clone)]
pub struct Gps {
    path: Path,
    /// Distance from the middle of Earth, in radii of it.
    far: f64,
    /// Clocks are set to allow for both effects, as real ones are.
    fixed: bool,
    step: u64,
    /// The step at which both clocks were set alike.
    since: u64,
    hand: Hand<()>,
}

pub fn gps() -> Box<dyn Lab> {
    let mut lab =
        Gps { path: orbit(4.169), far: 4.169, fixed: false, step: 0, since: 0, hand: Hand::default() };
    lab.afresh();
    Box::new(lab)
}

fn orbit(far: f64) -> Path {
    let r = far * EARTH_RADIUS;
    let v = circling(EARTH, r) / EARTH.slow(r).sqrt();
    Path::thrown(EARTH, v3(r, 0.0, 0.0), v3(0.0, v, 0.0))
}

/// How far a clock at rest on the ground falls behind one far away, each second.
fn ground() -> f64 {
    -still(EARTH, EARTH_RADIUS, 0.0)
}

impl Gps {
    fn afresh(&mut self) {
        let angle = fs_core::math::atan2(self.path.r.y, self.path.r.x);
        self.path = orbit(self.far);
        self.path.r = turn(self.path.r, angle);
        self.path.w = turn(self.path.w, angle);
        self.since = self.step;
    }

    fn passed(&self) -> f64 {
        (self.step - self.since) as f64 * STEP
    }

    /// Seconds by which the satellite's clock is ahead of one on the ground.
    fn ahead(&self) -> f64 {
        ground() * self.passed() - self.path.behind
    }

    /// The same for a whole day: from gravity, and from speed.
    fn parts(&self) -> [f64; 2] {
        let r = self.far * EARTH_RADIUS;
        let high = still(EARTH, r, 0.0) + ground();
        [high * DAY, (still(EARTH, r, circling(EARTH, r)) - still(EARTH, r, 0.0)) * DAY]
    }

    /// Metres by which the place on a map is wrong.
    fn wrong(&self) -> f64 {
        if self.fixed { 0.0 } else { NATURE.c * self.ahead() }
    }

    fn draw_map(&self, p: &Paper, painter: &Painter) {
        let half = v3(SIDE, SIDE, 0.0);
        let onto = Rect::from_two_pos(p.at(MAP - half), p.at(MAP + half));
        painter.rect_filled(onto, 8.0, Color32::from_rgb(0xE9, 0xEE, 0xE4));
        let inside = painter.with_clip_rect(onto.shrink(1.0).intersect(painter.clip_rect()));
        // Streets, a park and a river, on a map that zooms out as it must.
        let wrong = self.wrong().abs();
        let edge = [0.5, 2.0, 8.0, 30.0, 120.0].into_iter().find(|k| wrong < 700.0 * k).unwrap_or(500.0);
        let at = |x: f64, y: f64| p.at(MAP + v3(x, y, 0.0) * (SIDE / edge));
        let street = Stroke::new(3.0, Color32::WHITE);
        let gap = edge / 4.0;
        inside.rect_filled(
            Rect::from_two_pos(at(-2.0 * gap, gap), at(-gap, 3.0 * gap)),
            0.0,
            Color32::from_rgb(0xBF, 0xDC, 0xB5),
        );
        for k in -4..=4 {
            let k = f64::from(k) * gap;
            inside.line_segment([at(k, -edge), at(k, edge)], street);
            inside.line_segment([at(-edge, k), at(edge, k)], street);
        }
        inside.line_segment(
            [at(-edge, -0.75 * edge), at(edge, -0.35 * edge)],
            Stroke::new(8.0, Color32::from_rgb(0x9C, 0xC6, 0xE8)),
        );
        let home = at(0.0, 0.0);
        let off = self.wrong() / 1000.0;
        let shown = at(0.8 * off, 0.6 * off);
        inside.line_segment([home, shown], Stroke::new(1.6, BAD));
        inside.circle(shown, 7.0, Color32::from_rgb(0x2F, 0x7D, 0xE1), Stroke::new(2.4, Color32::WHITE));
        inside.circle(home, 5.0, Color32::from_rgb(0xC4, 0x2B, 0x45), Stroke::new(1.6, Color32::WHITE));
        inside.text(
            home + Vec2::new(0.0, 7.0),
            Align2::CENTER_TOP,
            "You",
            eframe::egui::FontId::proportional(12.0),
            Color32::BLACK,
        );
        let text = if wrong < 1.0 {
            "Your phone is right".into()
        } else if wrong < 1000.0 {
            format!("Your phone is {wrong:.0} m off")
        } else {
            format!("Your phone is {:.1} km off", wrong / 1000.0)
        };
        let ink = if wrong < 10.0 { GOOD } else { BAD };
        big(painter, onto.center_top() - Vec2::new(0.0, 6.0), Align2::CENTER_BOTTOM, text, 15.0, ink);
        let text = format!("{} km wide", crate::format::number(2.0 * edge));
        words(painter, onto.center_bottom() + Vec2::new(0.0, 4.0), Align2::CENTER_TOP, text, FAINT);
    }
}

impl Lab for Gps {
    fn stage(&mut self, step: &fs_session::Step) {
        if step.show.iter().any(|s| s == "station") {
            self.far = LOW;
            self.afresh();
        }
    }

    fn about(&self) -> &str {
        "High up, gravity is weaker, and clocks run faster. But a satellite also moves fast, which makes its \
         clock run slower. A phone finds its place from the clocks of satellites, so it must allow for both. \
         Drag the satellite."
    }

    fn step(&mut self) {
        self.step += 1;
        self.path.advance(STEP);
        if self.passed() >= 10.0 * DAY {
            self.afresh();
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
        if self.path.t == 0.0 {
            return vec![];
        }
        let r = self.far * EARTH_RADIUS;
        vec![check_clock(EARTH, r, circling(EARTH, r), self.path.behind, self.path.t)]
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let [high, fast] = self.parts();
        vec![
            ("Its clock is ahead by", self.ahead() * 1e6, "µs"),
            ("In a day, from height", high * 1e6, "µs"),
            ("In a day, from speed", fast * 1e6, "µs"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        3600.0
    }

    fn observer(&self) -> &str {
        "Earth"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = MIDDLE + self.path.r * (UNIT / EARTH_RADIUS);
        Some((camera.to_screen(at), "Drag me lower. Does my clock still run fast?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let unit = (camera.scale * UNIT) as f32;
        let middle = p.at(MIDDLE);
        for (far, _) in KNOWN {
            inside.circle_stroke(middle, far as f32 * unit, Stroke::new(1.0, FAINT.gamma_multiply(0.45)));
        }
        // At one and a half radii, height and speed cancel.
        inside.circle_stroke(middle, 1.5 * unit, Stroke::new(1.2, GOOD.gamma_multiply(0.7)));
        inside.circle_stroke(middle, self.far as f32 * unit, Stroke::new(1.6, SUN));
        inside.circle(middle, unit, Color32::from_rgb(0x3C, 0x7D, 0xD9), Stroke::new(1.6, CHALK));
        for (x, y, r) in [(-0.35, 0.3, 0.34), (0.1, -0.35, 0.28), (0.45, 0.35, 0.22), (-0.15, 0.05, 0.26)] {
            inside.circle_filled(
                middle + Vec2::new(x, -y) * unit,
                r * unit,
                Color32::from_rgb(0x5C, 0xA8, 0x62),
            );
        }
        let at = p.at(MIDDLE + self.path.r * (UNIT / EARTH_RADIUS));
        let across = (at - middle).normalized().rot90();
        for s in [-1.0, 1.0] {
            let wing = [at + across * (s * 9.0), at + across * (s * 22.0)];
            inside.line_segment(wing, Stroke::new(8.0, Color32::from_rgb(0x4F, 0x86, 0xC9)));
        }
        handle(&inside, at);
        let near = KNOWN.iter().find(|k| (k.0 / self.far - 1.0).abs() < 0.04);
        if let Some((_, name)) = near {
            words(&inside, at + Vec2::new(0.0, 25.0), Align2::CENTER_TOP, *name, CHALK);
        }
        // Two clocks, with what has built up between them.
        let ahead = self.ahead() * 1e6;
        let x = MAP.x;
        let hours = self.passed() / 3600.0;
        let text = if hours < 48.0 {
            format!("After {hours:.0} hours")
        } else {
            format!("After {:.1} days", hours / 24.0)
        };
        words(&inside, p.at(v3(x, 3.15, 0.0)), Align2::CENTER_CENTER, text, FAINT);
        let (text, ink) = if ahead.abs() < 0.05 {
            ("clocks agree".to_owned(), CHALK)
        } else if ahead > 0.0 {
            (format!("{ahead:.1} µs ahead"), SUN)
        } else {
            (format!("{:.1} µs behind", -ahead), BLUE)
        };
        big(&inside, p.at(v3(x, 2.65, 0.0)), Align2::CENTER_CENTER, text, 19.0, ink);
        let [high, fast] = self.parts().map(|s| s * 1e6);
        let text = format!("µs a day: +{high:.0} height, −{:.0} speed", -fast);
        words(&inside, p.at(v3(x, 2.05, 0.0)), Align2::CENTER_CENTER, text, FAINT);
        self.draw_map(&p, &inside);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            choose(ui, &mut self.fixed, &[(false, "Without Einstein"), (true, "With Einstein")])
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let off = touch.at - MIDDLE - self.path.r * (UNIT / EARTH_RADIUS);
                // It moves fast, so its orbit can be taken too.
                let orbit = ((touch.at - MIDDLE).length() - self.far * UNIT).abs();
                let on = off.length() < 0.7 + touch.reach || orbit < 0.2 + touch.reach;
                self.hand.down(on.then_some(()))
            }
            Phase::Move => {
                self.hand.held?;
                let r = touch.at - MIDDLE;
                self.far = (r.length() / UNIT).clamp(LOW, HIGHEST);
                // Close to a known one, take that one.
                if let Some(k) = KNOWN.iter().find(|k| (k.0 - self.far).abs() < 0.06) {
                    self.far = k.0;
                }
                self.path.r = r;
                self.afresh();
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}
