//! A galaxy that turns too fast for the matter that shines in it.

use super::{
    Align2, Axis, BAD, BLUE, CHALK, Chart, FAINT, GOOD, HALF, HIGH, Hand, Paper, SUN, Stroke, Vec2, backdrop,
    big, digits, halo, handle, many, words,
};
use crate::camera::Camera;
use crate::format::number;
use crate::lab::{Edit, Lab, Phase, Touch};
use eframe::egui::{Color32, Painter, Rect, Ui};
use fs_core::{Random, V3, v3};
use fs_laws::{Verdict, check_galaxy};
use fs_stars::galaxy::{KPC, MEASURED, light_years};
use fs_stars::{Galaxy, YEAR};

const STEP: f64 = 1.6e6 * YEAR;
const COUNT: usize = 620;
const AT: V3 = v3(-3.05, -0.15, 0.0);
/// Metres for one unit of the drawing.
const UNIT: f64 = 10.5 * KPC;
/// The chart goes this far out.
const OUT: f64 = 32.0 * KPC;
const MOST: f64 = 2.5;
/// Thousands of light years along, and km/s up.
const CHART: Chart =
    Chart { room: [1.55, 6.3, -2.55, 2.75], x: Axis::plain(0.0, 105.0), y: Axis::plain(0.0, 240.0) };

#[derive(Clone)]
pub struct Turning {
    galaxy: Galaxy,
    hand: Hand<f64>,
}

pub fn galaxy() -> Box<dyn Lab> {
    Box::new(Turning { galaxy: Galaxy::new(COUNT), hand: Hand::default() })
}

fn spot(r: f64, speed: f64) -> V3 {
    CHART.spot(light_years(r) / 1e3, speed / 1e3)
}

impl Turning {
    fn draw_galaxy(&self, p: &Paper, painter: &Painter) {
        let at = p.at(AT);
        let unit = p.camera.scale / UNIT;
        let far = |r: f64| (r * unit) as f32;
        // What nobody sees, shown.
        let haze = (0.10 * self.galaxy.unseen.sqrt()).min(0.2) as f32;
        halo(painter, at, 0.0, far(42.0 * KPC), BLUE.gamma_multiply(haze * 2.0));
        halo(painter, at, 0.0, far(13.0 * KPC), Color32::from_rgb(0xE8, 0xD0, 0xA8).gamma_multiply(0.45));
        halo(painter, at, 0.0, far(3.2 * KPC), Color32::from_rgb(0xFF, 0xE6, 0xB8).gamma_multiply(0.8));
        let mut dice = Random::new(3);
        for s in &self.galaxy.stars {
            let hot = dice.range(0.0, 1.0);
            let ink = if hot > 0.7 { Color32::from_rgb(0xA9, 0xC8, 0xFF) } else { CHALK };
            let size = dice.range(1.0, 1.9) as f32;
            painter.circle_filled(p.at(AT + s.r / UNIT), size, ink.gamma_multiply(0.85));
        }
    }

    fn draw_chart(&self, p: &Paper, painter: &Painter) {
        let c = CHART;
        let x = [(30.0, "30 000"), (60.0, "60 000"), (90.0, "90 000")];
        let y = [(100.0, "100"), (200.0, "200")];
        c.axes(p, painter, &x, &y, ["Light years from the middle", "Speed, in km/s"]);
        let curve = |speed: &dyn Fn(f64) -> f64| {
            (1..=90).map(|i| OUT * f64::from(i) / 90.0).map(|r| p.at(spot(r, speed(r)))).collect::<Vec<_>>()
        };
        let seen = curve(&|r| self.galaxy.speed_seen(r));
        painter.extend(eframe::egui::Shape::dashed_line(&seen, Stroke::new(1.8, SUN), 6.0, 4.0));
        painter.line(curve(&|r| self.galaxy.speed(r)), Stroke::new(2.4, BLUE));
        for [r, v, off] in MEASURED {
            let at = |v: f64| p.at(spot(r * KPC, v * 1e3));
            painter.line_segment([at(v - off), at(v + off)], Stroke::new(1.0, CHALK));
            painter.circle_filled(at(v), 2.6, CHALK);
        }
        let end = p.at(spot(OUT, self.galaxy.speed(OUT)));
        handle(painter, end);
        let low = p.at(spot(0.72 * OUT, self.galaxy.speed_seen(0.9 * OUT))) + Vec2::new(0.0, 8.0);
        words(painter, low, Align2::CENTER_TOP, "If only what shines had weight", SUN);
        let high = p.at(v3(CHART.room[1], CHART.room[2] + 0.3, 0.0));
        words(painter, high, Align2::RIGHT_CENTER, "White dots: measured", CHALK);
        let frame = c.frame(p);
        crate::plots::reading(painter, "galaxy", frame, BLUE, |q| {
            let r = c.along(p, q) * 1e3 * fs_stars::LIGHT_YEAR;
            let r = r.clamp(OUT / 90.0, OUT);
            let v = self.galaxy.speed(r);
            let where_to = format!("{} light years out", many(digits(light_years(r), 2)));
            Some((p.at(spot(r, v)), [format!("{:.0} km/s", v / 1e3), where_to]))
        });
    }
}

impl Lab for Turning {
    fn about(&self) -> &str {
        "How fast stars go round tells how much matter pulls them. Far out, this galaxy turns much faster than \
         all its stars and gas can explain. Something heavy must be there that gives no light. Drag the \
         yellow dot down to take it away."
    }

    fn step(&mut self) {
        self.galaxy.step(STEP);
    }

    fn step_size(&self) -> f64 {
        STEP
    }

    fn step_number(&self) -> u64 {
        self.galaxy.count
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        check_galaxy(&self.galaxy, accuracy)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![("Stars that have flown off", 100.0 * self.galaxy.lost(), "%")]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        60.0 * STEP
    }

    fn observer(&self) -> &str {
        "Middle of the galaxy"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = spot(OUT, self.galaxy.speed(OUT));
        Some((camera.to_screen(at), "Pull me down: take away what nobody sees"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "only what shines" => self.galaxy.unseen = 0.0,
                "all" => {
                    self.galaxy.unseen = 1.0;
                    self.again();
                }
                _ => {}
            }
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(-HALF, HALF);
        let inside = p.within(room);
        backdrop(&inside, room, 60);
        let left = p.within(Rect::from_min_max(room.min, p.at(v3(0.8, -HALF.y, 0.0))));
        self.draw_galaxy(&p, &left);
        self.draw_chart(&p, &inside);
        let g = &self.galaxy;
        let ratio = g.unseen_in(OUT) / g.seen_in(OUT);
        let (text, ink) = match g.misses() {
            _ if g.unseen == 0.0 => ("Too slow: the stars would fly off".into(), BAD),
            m if m < 1.5 => {
                (format!("Fits, with {} times more unseen matter", number(digits(ratio, 2))), GOOD)
            }
            _ => (format!("Does not fit: {} times more unseen matter", number(digits(ratio, 2))), BAD),
        };
        big(&inside, p.at(v3(6.55, 3.7, 0.0)), Align2::RIGHT_CENTER, text, 16.0, ink);
        let foot = p.at(v3(-6.5, -3.95, 0.0));
        let years = many(digits(g.time / YEAR, 2));
        words(&inside, foot, Align2::LEFT_CENTER, format!("{years} years went by"), FAINT);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal(|ui| {
            let hint = "All stars back on round paths, for the matter there is now";
            if ui.button("Stars back").on_hover_text(hint).clicked() {
                self.again();
                return Edit::New;
            }
            Edit::None
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let end = spot(OUT, self.galaxy.speed(OUT));
        match touch.phase {
            Phase::Down => {
                let off = touch.at - end;
                self.hand.down((off.length() < 0.45 + touch.reach).then_some(off.y))
            }
            Phase::Move => {
                let gap = self.hand.held?;
                let [_, _, foot, top] = CHART.room;
                let speed = CHART.y.value((touch.at.y - gap - foot) / (top - foot)).max(0.0) * 1e3;
                // v² of what shines and of what does not add up.
                let one = Galaxy { unseen: 1.0, stars: vec![], ..self.galaxy.clone() };
                let (seen, whole) = (one.speed_seen(OUT), one.speed(OUT));
                let part = (speed * speed - seen * seen) / (whole * whole - seen * seen);
                self.galaxy.unseen = part.clamp(0.0, MOST);
                if (self.galaxy.unseen - 1.0).abs() < 0.04 {
                    self.galaxy.unseen = 1.0;
                }
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}

impl Turning {
    fn again(&mut self) {
        let (time, count) = (self.galaxy.time, self.galaxy.count);
        self.galaxy.fill(COUNT);
        (self.galaxy.time, self.galaxy.count) = (time, count);
    }
}
