//! Two claps, and what everyone agrees on: the interval between them.

use super::{BAD, BLUE, GOOD, HALF, HIGH, Hand, SUN, big, broken};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, handle, words};
use crate::waves::slide;
use eframe::egui::{Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::constants::NATURE;
use fs_core::math::{expm1, sin};
use fs_core::spacetime::{Event, Spacetime};
use fs_core::{V3, v3};
use fs_curved::Space;
use fs_laws::Verdict;
use fs_laws::curved::{check_interval, check_light};

const C: f64 = NATURE.c;
const STEP: f64 = 0.02;
/// Where your own clap is, and units of the drawing for a second.
const HERE: V3 = v3(-2.0, -1.7, 0.0);
const UNIT: f64 = 0.8;
/// The right edge of the diagram. Words stand beyond.
const EDGE: f64 = 2.75;
const FASTEST: f64 = 0.95;
/// Seconds up the line of the rocket, to its handle.
const LONG: f64 = 5.2;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    Clap,
    Rocket,
}

#[derive(Clone)]
pub struct Interval {
    /// The other clap: light-seconds away, and seconds later.
    clap: [f64; 2],
    /// Speed of the rocket, in parts of c.
    speed: f64,
    /// It speeds up and slows down by itself until a hand takes it.
    sways: bool,
    step: u64,
    hand: Hand<Held>,
}

pub fn interval() -> Box<dyn Lab> {
    Box::new(Interval { clap: [1.6, 3.2], speed: 0.0, sways: true, step: 0, hand: Hand::default() })
}

/// From light-seconds and seconds to the drawing.
fn place([x, t]: [f64; 2]) -> V3 {
    HERE + v3(x, t, 0.0) * UNIT
}

fn event([x, t]: [f64; 2]) -> Event {
    Event { t, r: V3::X * (x * C) }
}

impl Interval {
    /// The same clap for the rocket.
    fn other(&self) -> [f64; 2] {
        let e = Spacetime::Minkowski { c: C }.change_observer(event(self.clap), V3::X * (self.speed * C));
        [e.r.x / C, e.t]
    }

    /// (Δt)² − (Δx)², in s².
    fn square(&self) -> f64 {
        let [x, t] = self.clap;
        (t - x) * (t + x)
    }

    fn near_light(&self) -> bool {
        self.square().abs() < 0.12
    }

    /// Everywhere that the clap could be for someone who passes by.
    fn curve(&self) -> Vec<V3> {
        let (s, [x, t]) = (self.square(), self.clap);
        let size = s.abs().sqrt();
        let all = (-60..=60).map(|i| {
            // cosh and sinh, by way of the rapidity.
            let e = expm1(f64::from(i) * 0.05) + 1.0;
            let (long, short) = (0.5 * size * (e + 1.0 / e), 0.5 * size * (e - 1.0 / e));
            if s > 0.0 { [short, long * t.signum()] } else { [long * x.signum(), short] }
        });
        all.map(place).collect()
    }

    fn words(&self) -> (&'static str, Color32) {
        if self.near_light() {
            ("Only light can link the two claps", SUN)
        } else if self.square() < 0.0 {
            if (self.clap[1] > 0.0) == (self.other()[1] > 0.0) {
                ("Too far apart for any signal. Which came first depends on who you ask", BAD)
            } else {
                ("For the rocket, they came in the other order!", BAD)
            }
        } else if self.clap[1] > 0.0 {
            ("Your clap can cause the other. It comes first for everyone", GOOD)
        } else {
            ("The other clap can cause yours. It comes first for everyone", GOOD)
        }
    }
}

impl Lab for Interval {
    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "near" => (self.clap, self.speed, self.sways) = ([1.6, 3.2], 0.0, true),
                "rocket" => (self.speed, self.sways) = (0.6, false),
                "far" => (self.clap, self.speed, self.sways) = ([3.8, 1.2], 0.6, false),
                _ => {}
            }
        }
    }

    fn about(&self) -> &str {
        "You clap, and later someone far away claps. A rocket that flies past you measures another time and \
         another distance between the two. But one number comes out the same for everyone: time squared less \
         distance squared. Drag the other clap, or the rocket."
    }

    fn step(&mut self) {
        self.step += 1;
        if self.sways {
            self.speed = 0.75 * sin(0.6 * self.step as f64 * STEP);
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
        let v = V3::X * self.speed;
        let mut out = check_interval(Event::default(), event(self.clap), v * C);
        out.extend(check_light(Space::Flat, V3::ZERO, V3::X, v));
        out
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Time between the claps, for you", self.clap[1], "s"),
            ("Time between the claps, for the rocket", self.other()[1], "s"),
            ("Interval, squared", self.square(), "s²"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn observer(&self) -> &str {
        "You"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(place(self.clap)), "Drag this clap. Can you make the order change?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(-HALF, HALF);
        let inside = p.within(room);
        let sheet = Rect::from_two_pos(p.at(-HALF), p.at(v3(EDGE, HALF.y, 0.0)));
        let chart = inside.with_clip_rect(sheet.intersect(inside.clip_rect()));
        let at = |q: [f64; 2]| p.at(place(q));
        for i in -8..=8 {
            let k = f64::from(i);
            let ink = Stroke::new(1.0, FAINT.gamma_multiply(if i == 0 { 0.7 } else { 0.18 }));
            chart.line_segment([at([k, -9.0]), at([k, 9.0])], ink);
            chart.line_segment([at([-9.0, k]), at([9.0, k])], ink);
        }
        // What a signal from your clap can reach, and what could have reached you.
        for up in [1.0, -1.0] {
            let cone = vec![at([0.0, 0.0]), at([-9.0, 9.0 * up]), at([9.0, 9.0 * up])];
            chart.add(Shape::convex_polygon(cone, GOOD.gamma_multiply(0.10), Stroke::NONE));
            for side in [-9.0, 9.0] {
                chart.line_segment([at([0.0, 0.0]), at([side, 9.0 * up])], Stroke::new(1.6, SUN));
            }
        }
        words(&chart, at([-3.9, 4.2]) - Vec2::new(8.0, 0.0), Align2::RIGHT_CENTER, "light", SUN);
        let curve: Vec<Pos2> = self.curve().iter().map(|r| p.at(*r)).collect();
        chart.line(curve, Stroke::new(1.6, CHALK.gamma_multiply(0.55)));
        // You stay in place, so your line goes straight up. The rocket's leans.
        chart.line_segment([at([0.0, -9.0]), at([0.0, 9.0])], Stroke::new(2.4, CHALK));
        let v = self.speed;
        chart.line_segment([at([-9.0 * v, -9.0]), at([9.0 * v, 9.0])], Stroke::new(2.4, BLUE));
        if v.abs() > 0.02 {
            let now = [at([-9.0, -9.0 * v]), at([9.0, 9.0 * v])];
            broken(&chart, &now, Stroke::new(1.2, BLUE.gamma_multiply(0.7)));
            let end = at([-4.3, -4.3 * v]);
            words(&chart, end, Align2::LEFT_BOTTOM, "“now” for the rocket", BLUE.gamma_multiply(0.9));
        }
        let nose = at([LONG * v, LONG]);
        handle(&chart, nose);
        words(&chart, nose + Vec2::new(13.0, 0.0), Align2::LEFT_CENTER, "Rocket", BLUE);
        words(&chart, at([0.0, -2.6]) + Vec2::new(7.0, 0.0), Align2::LEFT_CENTER, "You", CHALK);
        chart.circle(at([0.0, 0.0]), 7.0, CHALK, Stroke::new(1.6, Color32::BLACK));
        words(&chart, at([0.0, 0.0]) + Vec2::new(12.0, 14.0), Align2::LEFT_CENTER, "Your clap", CHALK);
        let other = self.other();
        if v.abs() > 0.02 {
            let there = at(other);
            chart.line_segment([at(self.clap), there], Stroke::new(1.0, BLUE.gamma_multiply(0.5)));
            chart.circle(there, 6.5, BLUE, Stroke::new(1.6, Color32::WHITE));
            words(&chart, there + Vec2::new(-10.0, 0.0), Align2::RIGHT_CENTER, "for the rocket", BLUE);
        }
        handle(&chart, at(self.clap));
        let above = at(self.clap) - Vec2::new(0.0, 12.0);
        words(&chart, above, Align2::CENTER_BOTTOM, "Other clap", CHALK);
        let foot = at([-5.8, -3.2]);
        words(&chart, foot, Align2::LEFT_BOTTOM, "Up: time in seconds. Across: light-seconds", FAINT);

        // The numbers, side by side.
        inside.rect_filled(
            Rect::from_two_pos(p.at(v3(EDGE, HALF.y, 0.0)), p.at(v3(HALF.x, -HALF.y, 0.0))),
            0.0,
            Color32::from_rgb(0x1C, 0x25, 0x28),
        );
        let x = 0.5 * (EDGE + HALF.x);
        let row = |y: f64, text: String, size: f32, ink: Color32| {
            big(&inside, p.at(v3(x, y, 0.0)), Align2::CENTER_CENTER, text, size, ink);
        };
        for (y, who, [far, late], ink) in
            [(3.6, "For you", self.clap, CHALK), (1.7, "For the rocket", other, BLUE)]
        {
            let order = if late < 0.0 { "earlier" } else { "later" };
            row(y, who.into(), 13.0, FAINT);
            row(y - 0.5, format!("{:.2} s {order}", late.abs()), 17.0, ink);
            row(y - 0.98, format!("{:.2} light-seconds away", far.abs()), 14.0, ink);
        }
        let size = self.square().abs().sqrt();
        row(-0.45, "For everyone".into(), 13.0, FAINT);
        let text = if self.near_light() {
            "interval 0".into()
        } else if self.square() > 0.0 {
            format!("interval {size:.2} s")
        } else {
            format!("interval {size:.2} light-s")
        };
        row(-1.0, text, 20.0, SUN);
        let (text, ink) = self.words();
        let wide = ((HALF.x - EDGE - 0.4) * camera.scale) as f32;
        let font = eframe::egui::FontId::proportional((14.0 * crate::optics::letters(&inside)).max(8.0));
        let laid = inside.layout(text.into(), font, ink, wide);
        inside.galley(p.at(v3(EDGE + 0.2, -1.9, 0.0)), laid, ink);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal(|ui| {
            let mut speed = 100.0 * self.speed;
            let hint = "Speed of the rocket, in parts of the speed of light";
            let range = -100.0 * FASTEST..=100.0 * FASTEST;
            let edit = slide(ui, Icon::Forward, hint, &mut speed, range, "% of c");
            if edit != Edit::None {
                (self.speed, self.sways) = (speed / 100.0, false);
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let at = (touch.at - HERE) / UNIT;
        match touch.phase {
            Phase::Down => {
                let near = |q: [f64; 2]| (touch.at - place(q)).length() < 0.35 + touch.reach;
                let what = if near(self.clap) {
                    Some(Held::Clap)
                } else {
                    near([LONG * self.speed, LONG]).then_some(Held::Rocket)
                };
                if what == Some(Held::Rocket) {
                    self.sways = false;
                }
                self.hand.down(what)
            }
            Phase::Move => {
                match self.hand.held? {
                    Held::Clap => self.clap = [at.x.clamp(-5.6, 5.4), at.y.clamp(-2.9, 7.0)],
                    Held::Rocket => {
                        self.speed = (at.x / at.y.max(1.0)).clamp(-FASTEST, FASTEST);
                    }
                }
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
    fn the_clap_stays_on_its_curve_for_every_rocket() {
        for clap in [[1.6, 3.2], [3.8, 1.2], [-2.0, -4.0]] {
            for speed in [-0.9, -0.3, 0.5, 0.95] {
                let lab = Interval { clap, speed, sways: false, step: 0, hand: Hand::default() };
                let [x, t] = lab.other();
                assert!((t * t - x * x - lab.square()).abs() < 1e-9);
            }
        }
        // The lesson says that the order turns round.
        let lab = Interval { clap: [3.8, 1.2], speed: 0.6, sways: false, step: 0, hand: Hand::default() };
        assert!(lab.other()[1] < 0.0 && lab.words().1 == BAD);
    }
}
