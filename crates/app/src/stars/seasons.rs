//! Why summer is warm: the Earth leans, and carries its lean round the Sun.

use super::{
    Align2, Axis, BLUE, CHALK, Chart, Color32, FAINT, GOOD, HALF, HIGH, Hand, Paper, SUN, Stroke, Vec2,
    arrow, backdrop, big, choose, globe, handle, words, wrapped,
};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::Slide;
use eframe::egui::{Mesh, Painter, Rect, Shape, Ui};
use fs_core::math::{PI, TAU, atan2, cos, sin};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_place};
use fs_stars::YEAR;
use fs_stars::near::{TILT, daylight, height, overhead, warmth};
use std::rc::Rc;

const STEP: f64 = YEAR / 900.0;
const DEGREE: f64 = PI / 180.0;
const AT: V3 = v3(-3.0, -0.2, 0.0);
const UNIT: f64 = 2.15;
/// The Sun over the horizon, in a day.
const DAY: Chart =
    Chart { room: [1.0, 6.3, 0.75, 2.75], x: Axis::plain(0.0, 24.0), y: Axis::plain(0.0, 90.0) };
/// Hours of daylight, in a year from January.
const ALL_YEAR: Chart =
    Chart { room: [1.0, 6.3, -3.3, -0.95], x: Axis::plain(0.0, 12.0), y: Axis::plain(0.0, 24.0) };
/// Months from new year to the March equinox.
const MARCH: f64 = 2.65;
const PLACES: [(f64, &str); 5] =
    [(66.6, "Arctic Circle"), (51.5, "London"), (23.4, "Tropic"), (1.35, "Singapore"), (-33.9, "Sydney")];

#[derive(Clone, Copy, Debug)]
enum Held {
    Place,
    Tilt,
    Season,
}

#[derive(Clone)]
pub struct Seasons {
    /// Radians: north of the equator, since the March equinox, and the tilt.
    latitude: f64,
    season: f64,
    tilt: f64,
    step: u64,
    picture: Slide,
    curve: Rc<Vec<f64>>,
    hand: Hand<Held>,
}

pub fn seasons() -> Box<dyn Lab> {
    let mut one = Seasons {
        latitude: 51.5 * DEGREE,
        season: 0.9,
        tilt: TILT,
        step: 0,
        picture: Slide::default(),
        curve: Rc::default(),
        hand: Hand::default(),
    };
    one.look();
    Box::new(one)
}

fn month(season: f64) -> f64 {
    (season / TAU * 12.0 + MARCH).rem_euclid(12.0)
}

impl Seasons {
    fn look(&mut self) {
        let one = |i: i32| {
            let season = (f64::from(i) / 60.0 - MARCH / 12.0) * TAU;
            daylight(self.latitude, season, self.tilt)
        };
        self.curve = Rc::new((0..=60).map(one).collect());
    }

    /// The axis of the Earth as we see it, with the Sun far on the left.
    fn axis(&self) -> V3 {
        let (s, c) = (sin(self.tilt), cos(self.tilt));
        v3(-s * sin(self.season), c, s * cos(self.season)).normalize()
    }

    /// Hours after midnight, shown much slower than they go.
    fn hour(&self) -> f64 {
        24.0 * (self.step as f64 / 300.0).fract()
    }

    /// The ways to noon and to the east of it, square to the axis.
    fn round(&self) -> [V3; 2] {
        let axis = self.axis();
        let noon = (-V3::X - axis * axis.dot(-V3::X)).normalize_or(V3::Z);
        [noon, axis.cross(noon)]
    }

    fn person(&self, hour: f64) -> V3 {
        let [noon, east] = self.round();
        let turn = TAU * (hour - 12.0) / 24.0;
        self.axis() * sin(self.latitude) + (noon * cos(turn) + east * sin(turn)) * cos(self.latitude)
    }

    fn draw_globe(&mut self, p: &Paper, painter: &Painter) {
        let unit = p.camera.scale;
        for i in -2..=2 {
            let y = 0.95 * f64::from(i) + AT.y;
            arrow(painter, p.at(v3(-6.6, y, 0.0)), p.at(v3(-5.75, y, 0.0)), Stroke::new(2.4, SUN));
        }
        words(painter, p.at(v3(-6.6, -2.65, 0.0)), Align2::LEFT_CENTER, "Sunlight", SUN);
        let axis = self.axis();
        let [noon, east] = self.round();
        // It turns with the person, who stands in the middle of Europe or Africa.
        let turn = TAU * (self.hour() - 12.0) / 24.0 - 0.15;
        let greenwich = noon * cos(turn) + east * sin(turn);
        let axes = [greenwich, axis.cross(greenwich), axis];
        let line = |a: f64, b: f64| [a, b].map(|k| p.at(AT + v3(axis.x, axis.y, 0.0) * (k * UNIT)));
        if axis.z < 0.0 {
            painter.line_segment(line(0.8, 1.32), Stroke::new(2.4, CHALK));
        }
        let at = p.at(AT);
        globe::earth(&mut self.picture, painter, at, (UNIT * unit) as f32, axes, -V3::X);
        let ends = [line(if axis.z >= 0.0 { axis.y.abs() } else { 1.0 }, 1.32), line(-1.0, -1.25)];
        for q in ends {
            painter.line_segment(q, Stroke::new(2.4, CHALK));
        }
        // The way of the person in a day: by day and by night.
        for i in 0..96 {
            let (a, b) = (self.person(f64::from(i) * 0.25), self.person(f64::from(i + 1) * 0.25));
            if a.z > 0.0 && b.z > 0.0 {
                let ink = if a.x < 0.0 { SUN } else { BLUE };
                let flat = |r: V3| p.at(AT + v3(r.x, r.y, 0.0) * UNIT);
                painter.line_segment([flat(a), flat(b)], Stroke::new(2.2, ink));
            }
        }
        let here = self.person(self.hour());
        if here.z > -0.05 {
            painter.circle(
                p.at(AT + v3(here.x, here.y, 0.0) * UNIT),
                6.0,
                super::BAD,
                Stroke::new(1.6, Color32::BLACK),
            );
        }
        handle(painter, p.at(self.tip()));
        let grip = p.at(self.grip());
        handle(painter, grip);
        let north = self.latitude / DEGREE;
        let known = PLACES.iter().find(|k| (k.0 - north).abs() < 0.8).map(|k| k.1);
        let side = if north >= 0.0 { "north" } else { "south" };
        let place = known.map_or_else(|| format!("{:.0}° {side}", north.abs()), str::to_owned);
        words(painter, grip + Vec2::new(11.0, 0.0), Align2::LEFT_CENTER, place, CHALK);
        let tip = p.at(self.tip()) + Vec2::new(11.0, -4.0);
        words(painter, tip, Align2::LEFT_CENTER, format!("Tilt {:.1}°", self.tilt / DEGREE), FAINT);
    }

    /// Where the axis is taken hold of.
    fn tip(&self) -> V3 {
        let a = self.axis();
        AT + v3(a.x, a.y, 0.0) * (1.38 * UNIT)
    }

    /// Where the place is taken hold of: at the right edge of the globe.
    fn grip(&self) -> V3 {
        let up = self.latitude;
        AT + v3(cos(up), sin(up), 0.0) * (1.06 * UNIT)
    }

    fn draw_day(&self, p: &Paper, painter: &Painter) {
        let c = DAY;
        let x = [(0.0, "0 h"), (6.0, "6"), (12.0, "noon"), (18.0, "18"), (24.0, "24")];
        c.axes(p, painter, &x, &[(45.0, "45°"), (90.0, "90°")], ["", "Height of the Sun"]);
        let up = |h: f64| height(self.latitude, self.season, TAU * (h - 12.0) / 24.0, self.tilt) / DEGREE;
        let foot = |h: f64| p.at(c.spot(h, 0.0));
        // Daylight, as one sheet so that no seams show.
        let mut sheet = Mesh::default();
        for i in 0..=120 {
            let h = f64::from(i) * 0.2;
            sheet.colored_vertex(foot(h), SUN.gamma_multiply(0.28));
            sheet.colored_vertex(p.at(c.spot(h, up(h).max(0.0))), SUN.gamma_multiply(0.28));
            if i > 0 {
                let n = 2 * i as u32;
                sheet.add_triangle(n - 2, n - 1, n);
                sheet.add_triangle(n - 1, n, n + 1);
                let before = h - 0.2;
                if up(before) > 0.0 || up(h) > 0.0 {
                    let line = [before, h].map(|h| p.at(c.spot(h, up(h).max(0.0))));
                    painter.line_segment(line, Stroke::new(2.0, SUN));
                }
            }
        }
        painter.add(Shape::mesh(sheet));
        let now = self.hour();
        if up(now) > 0.0 {
            super::shine(painter, p.at(c.spot(now, up(now))), 7.0, 5772.0);
        } else {
            painter.circle_filled(foot(now), 3.0, BLUE);
        }
    }

    fn draw_year(&self, p: &Paper, painter: &Painter) {
        let c = ALL_YEAR;
        let x = [(0.5, "Jan"), (2.5, "Mar"), (4.5, "May"), (6.5, "Jul"), (8.5, "Sep"), (10.5, "Nov")];
        c.axes(p, painter, &x, &[(12.0, "12 h"), (24.0, "24 h")], ["", "Hours of daylight"]);
        let line = self.curve.iter().enumerate().map(|(i, h)| p.at(c.spot(i as f64 / 5.0, *h)));
        painter.line(line.collect(), Stroke::new(2.2, GOOD));
        let now = daylight(self.latitude, self.season, self.tilt);
        handle(painter, p.at(c.spot(month(self.season), now)));
        crate::plots::reading(painter, "seasons", c.frame(p), GOOD, |q| {
            let i = (c.along(p, q) * 5.0).round() as usize;
            let h = *self.curve.get(i)?;
            let names = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
            let day = names[(i / 5).min(11)];
            Some((p.at(c.spot(i as f64 / 5.0, h)), [format!("{h:.1} hours of daylight"), day.into()]))
        });
    }

    fn says(&self) -> (&'static str, Color32) {
        let lean = sin(overhead(self.season, self.tilt)) * self.latitude.signum();
        match lean {
            _ if self.latitude.abs() < 8.0 * DEGREE => ("Near the equator: warm all year", GOOD),
            l if l > 0.16 => ("Summer here: it leans to the Sun", SUN),
            l if l < -0.16 => ("Winter here: it leans away", BLUE),
            _ => ("Spring or autumn here", GOOD),
        }
    }
}

impl Lab for Seasons {
    fn about(&self) -> &str {
        "The axis of the Earth is tilted, and points the same way all year. So for half a year the north leans \
         to the Sun, which then stands higher and stays up longer. Drag the pole upright and the seasons stop."
    }

    fn step(&mut self) {
        self.step += 1;
        if self.hand.held.is_none() {
            self.season = wrapped(self.season + TAU * STEP / YEAR);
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
        check_place(self.latitude, self.season, self.tilt)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Daylight", daylight(self.latitude, self.season, self.tilt), "hours"),
            ("Sunshine on each m² in a day", warmth(self.latitude, self.season, self.tilt) / 1e6, "MJ"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        60.0 * STEP
    }

    fn observer(&self) -> &str {
        "Earth"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(self.grip()), "Drag me to where you live"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "june" => self.season = PI / 2.0,
                "december" => self.season = 1.5 * PI,
                "upright" => self.tilt = 0.0,
                "tilted" => self.tilt = TILT,
                name => {
                    if let Some(k) = PLACES.iter().find(|k| k.1 == name) {
                        self.latitude = k.0 * DEGREE;
                    }
                }
            }
        }
        self.look();
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(-HALF, HALF);
        let inside = p.within(room);
        backdrop(&inside, room, 90);
        self.draw_globe(&p, &inside);
        self.draw_day(&p, &inside);
        self.draw_year(&p, &inside);
        let (text, ink) = self.says();
        big(&inside, p.at(v3(0.8, 3.85, 0.0)), Align2::LEFT_CENTER, text, 17.0, ink);
        let sun = warmth(self.latitude, self.season, self.tilt) / 1e6;
        let foot = p.at(v3(AT.x, -3.85, 0.0));
        let text = format!("Each m² of ground gets {sun:.0} MJ of sunshine a day");
        words(&inside, foot, Align2::CENTER_CENTER, text, FAINT);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let mut place = self.latitude;
            let all = [PLACES[1], PLACES[3], PLACES[4]].map(|(north, name)| (north * DEGREE, name));
            let edit = choose(ui, &mut place, &all);
            if edit != Edit::None {
                self.latitude = place;
                self.look();
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let near = |at: V3| (touch.at - at).length() < 0.4 + touch.reach;
                let [left, right, foot, top] = ALL_YEAR.room;
                let held = if near(self.tip()) {
                    Some(Held::Tilt)
                } else if near(self.grip()) || (touch.at - AT).length() < UNIT {
                    Some(Held::Place)
                } else if (left..right).contains(&touch.at.x) && (foot - 0.4..top + 0.2).contains(&touch.at.y)
                {
                    Some(Held::Season)
                } else {
                    None
                };
                self.hand.down(held)
            }
            Phase::Move => {
                let off = touch.at - AT;
                match self.hand.held? {
                    Held::Place => {
                        let up = atan2(off.y, off.x.abs().max(0.05)).clamp(-1.5, 1.5) / DEGREE;
                        let near = PLACES.iter().find(|k| (k.0 - up).abs() < 1.5);
                        self.latitude = near.map_or(up, |k| k.0) * DEGREE;
                    }
                    Held::Tilt => {
                        // What the picture shows of the tilt depends on the season.
                        let flat = atan2(-off.x, off.y.max(0.05)).abs();
                        self.tilt = flat.min(60.0 * DEGREE);
                        if (self.tilt - TILT).abs() < 2.0 * DEGREE {
                            self.tilt = TILT;
                        }
                        if self.tilt < 2.0 * DEGREE {
                            self.tilt = 0.0;
                        }
                    }
                    Held::Season => {
                        let [left, right, ..] = ALL_YEAR.room;
                        let months = 12.0 * ((touch.at.x - left) / (right - left)).clamp(0.0, 0.999);
                        self.season = wrapped((months - MARCH) / 12.0 * TAU);
                    }
                }
                self.look();
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}
