//! A planet that nobody can see passes in front of its star.

use super::{
    Align2, Axis, BLUE, CHALK, Chart, FAINT, GOOD, HALF, HIGH, Hand, Paper, SUN, Stroke, Vec2, backdrop, big,
    choose, dashes, disc, either, handle, tint, words,
};
use crate::camera::Camera;
use crate::format::number;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::colour::shown;
use crate::waves::slide_far;
use eframe::egui::{Color32, Painter, Rect, Ui};
use fs_core::constants::EARTH_RADIUS;
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_wink};
use fs_stars::sky::{JUPITER_RADIUS, Wink};
use std::rc::Rc;

const STEP: f64 = 1.0 / 60.0;
/// Seconds that go by in a step while it is in front, and on the rest of its way.
const SLOW: f64 = 45.0;
const QUICK: f64 = 700.0;
const AT: V3 = v3(0.2, 1.35, 0.0);
/// The star is drawn this large.
const UNIT: f64 = 1.45;
/// Where the path is taken hold of.
const GRIP: f64 = 3.4;
/// Hours before and after the middle.
const HOURS: f64 = 3.2;
const ROOM: [f64; 4] = [-5.2, 6.3, -3.3, -1.25];

#[derive(Clone)]
pub struct Blink {
    wink: Wink,
    step: u64,
    /// The light at each time, for what is set now.
    curve: Rc<Vec<[f64; 2]>>,
    hand: Hand<f64>,
}

pub fn wink() -> Box<dyn Lab> {
    let mut one = Blink {
        wink: Wink { above: 0.3, angle: -0.2, ..Wink::first() },
        step: 0,
        curve: Rc::default(),
        hand: Hand::default(),
    };
    one.look();
    Box::new(one)
}

impl Blink {
    fn look(&mut self) {
        let turn = std::f64::consts::TAU / self.wink.period();
        let one = |i: i32| {
            let hours = HOURS * (f64::from(i) / 120.0 - 1.0);
            [hours, Wink { angle: hours * 3600.0 * turn, ..self.wink }.light()]
        };
        self.curve = Rc::new((0..=240).map(one).collect());
    }

    fn hours(&self) -> f64 {
        self.wink.angle * self.wink.period() / std::f64::consts::TAU / 3600.0
    }

    /// The lowest light on the chart: a little under the deepest point.
    fn floor(&self) -> f64 {
        let k = self.wink.planet / self.wink.star;
        1.0 - 1.7 * k * k
    }

    fn chart(&self) -> Chart {
        let top = 1.0 + 0.12 * (1.0 - self.floor());
        Chart { room: ROOM, x: Axis::plain(-HOURS, HOURS), y: Axis::plain(self.floor(), top) }
    }

    fn draw_chart(&self, p: &Paper, painter: &Painter) {
        let c = self.chart();
        let drop = 1.0 - self.floor();
        // One round number for the drop.
        let mark = super::digits(0.6 * drop, 1);
        let low = format!("{} %", number(100.0 * (1.0 - mark)));
        let x = [(-2.0, "−2 h"), (0.0, "0"), (2.0, "2 h")];
        c.axes(p, painter, &x, &[(1.0, "100 %"), (1.0 - mark, &low)], ["Time", "Light of the star"]);
        let at = |q: &[f64; 2]| p.at(c.spot(q[0], q[1]));
        painter.line(self.curve.iter().map(at).collect(), Stroke::new(1.4, FAINT));
        let now = self.hours();
        let mut past: Vec<_> = self.curve.iter().filter(|q| q[0] <= now).map(at).collect();
        let dot = at(&[now, self.wink.light()]);
        past.push(dot);
        painter.line(past, Stroke::new(2.4, SUN));
        painter.circle(dot, 5.0, SUN, Stroke::new(1.4, Color32::BLACK));
        crate::plots::reading(painter, "wink", c.frame(p), SUN, |q| {
            let hours = c.along(p, q);
            let near = |a: &&[f64; 2]| (a[0] - hours).abs();
            let q = self.curve.iter().min_by(|a, b| near(a).total_cmp(&near(b)))?;
            let light = format!("{:.3} % of the light", 100.0 * q[1]);
            Some((at(q), [light, format!("at {:.1} h", q[0]).replace('-', "−")]))
        });
    }

    fn draw_path(&self, p: &Paper, painter: &Painter) {
        // From above: the star, the planet and which way we look.
        let middle = v3(5.35, 1.9, 0.0);
        let r = 0.95;
        painter.circle_stroke(p.at(middle), (r * p.camera.scale) as f32, Stroke::new(1.0, FAINT));
        painter.circle_filled(p.at(middle), (0.12 * p.camera.scale) as f32, shown(tint(6070.0), 1.0));
        let turn = self.wink.angle - std::f64::consts::FRAC_PI_2;
        painter.circle_filled(p.at(middle + super::round(turn) * r), 3.5, BLUE);
        let foot = p.at(middle - V3::Y * (r + 0.5));
        super::arrow(painter, foot, p.at(middle - V3::Y * (r + 0.12)), Stroke::new(1.6, CHALK));
        words(painter, foot + Vec2::new(0.0, 2.0), Align2::CENTER_TOP, "We look from here", CHALK);
        let days = self.wink.period() / 86_400.0;
        let top = p.at(middle + V3::Y * (r + 0.12));
        words(painter, top, Align2::CENTER_BOTTOM, format!("Once round: {days:.1} days"), FAINT);
    }
}

impl Lab for Blink {
    fn about(&self) -> &str {
        "This star is so far away that it is only a point of light. A planet in front of it takes a little of \
         that light away, once in each turn. From how much, we know how large the planet is. Try the Earth."
    }

    fn step(&mut self) {
        self.step += 1;
        let at = self.wink.place();
        let front = at.z > 0.0 && at.x.abs() < 2.4;
        self.wink.step(if front { SLOW } else { QUICK });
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
        check_wink(&self.wink)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![("Light of the star", 100.0 * self.wink.light(), "%")]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn observer(&self) -> &str {
        "You, on Earth"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = AT + v3(-GRIP, self.wink.above * UNIT, 0.0);
        Some((camera.to_screen(at), "Move its path up or down"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "earth" => self.wink.planet = EARTH_RADIUS,
                "jupiter" => self.wink.planet = JUPITER_RADIUS,
                "even" => self.wink.dims = [0.0; 2],
                "miss" => self.wink.above = 1.4,
                "middle" => self.wink.above = 0.0,
                _ => {}
            }
        }
        self.look();
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(-HALF, HALF);
        let inside = p.within(room);
        backdrop(&inside, room, 90);
        let unit = UNIT * camera.scale;
        let at = self.wink.place();
        let planet = p.at(AT + v3(at.x, at.y, 0.0) * UNIT);
        let small = ((self.wink.planet / self.wink.star * unit) as f32).max(1.0);
        let body = Color32::from_rgb(0x2B, 0x39, 0x4A);
        let left = AT + v3(-GRIP, self.wink.above * UNIT, 0.0);
        let right = AT + v3(GRIP, self.wink.above * UNIT, 0.0);
        if at.z < 0.0 {
            inside.circle(planet, small, body, Stroke::new(1.0, BLUE));
        }
        let hue = tint(6070.0);
        disc(&inside, p.at(AT), unit as f32, |x| shown(hue, self.wink.glow(x)));
        dashes(&inside, p.at(left), p.at(right), Stroke::new(1.0, FAINT));
        if at.z >= 0.0 {
            inside.circle(planet, small, body, Stroke::new(1.0, BLUE));
        }
        handle(&inside, p.at(left));
        self.draw_path(&p, &inside);
        self.draw_chart(&p, &inside);
        let k = self.wink.planet / self.wink.star;
        let deep = 100.0 * self.wink.depth();
        let (text, ink) = if self.wink.above > 1.0 + k {
            ("It passes by the side. We would never know".into(), FAINT)
        } else {
            (format!("{} % of the light is missing", number(super::digits(deep, 2))), GOOD)
        };
        big(&inside, p.at(v3(AT.x, 3.75, 0.0)), Align2::CENTER_CENTER, text, 17.0, ink);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let mut size = self.wink.planet / EARTH_RADIUS;
            let hint = "Radius of the planet, against the Earth";
            let slid = slide_far(ui, Icon::Resize, hint, &mut size, 0.5..=22.0, "Earths");
            if slid != Edit::None {
                self.wink.planet = size * EARTH_RADIUS;
            }
            let all = [(EARTH_RADIUS, "Earth"), (JUPITER_RADIUS, "Jupiter")];
            super::new_row_if_narrow(ui);
            let sizes = choose(ui, &mut self.wink.planet, &all);
            let edit = either(slid, sizes);
            if edit != Edit::None {
                self.look();
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let y = AT.y + self.wink.above * UNIT;
        match touch.phase {
            Phase::Down => {
                let on = (touch.at.x - AT.x).abs() < GRIP + 0.4 && (touch.at.y - y).abs() < 0.4 + touch.reach;
                self.hand.down(on.then_some(touch.at.y - y))
            }
            Phase::Move => {
                let gap = self.hand.held?;
                self.wink.above = ((touch.at.y - gap - AT.y) / UNIT).clamp(-1.5, 1.5);
                self.look();
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}
