//! Stars of all masses, born together: which one goes out first?

use super::{
    Align2, Axis, BLUE, CHALK, Chart, FAINT, GOOD, HALF, HIGH, Hand, Paper, SUN, Stroke, backdrop, big,
    digits, glow, halo, many, shine, words,
};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use eframe::egui::{Color32, Painter, Rect, Vec2};
use fs_core::math::{cbrt, ln, pow};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_life};
use fs_stars::life::{Life, Moment, Stage};
use std::rc::Rc;

const STEP: f64 = 1.0 / 60.0;
/// Seconds of watching for a whole life, whatever it is.
const LASTS: f64 = 16.0;
/// Parts of that for the long quiet time, and for what is left at the end.
const QUIET: f64 = 0.42;
const DEAD: f64 = 0.86;
/// Where the chosen star is drawn, and where all of them stand in a row.
const AT: V3 = v3(-3.3, 0.35, 0.0);
const ROW: [f64; 3] = [-6.2, -0.75, -3.3];
const CHART: Chart =
    Chart { room: [0.85, 6.35, -2.7, 3.15], x: Axis::times(60_000.0, 2000.0), y: Axis::times(1e-3, 3e6) };

#[derive(Clone)]
pub struct Lives {
    life: Life,
    /// How far through its life, from 0 to 1.
    part: f64,
    step: u64,
    /// Which age belongs to which part, for this star.
    pace: Rc<Vec<[f64; 2]>>,
    hand: Hand<()>,
}

pub fn lives() -> Box<dyn Lab> {
    Box::new(Lives::new(Life::of(1.0)))
}

fn dead(stage: Stage) -> bool {
    matches!(stage, Stage::White | Stage::Neutron | Stage::Hole)
}

/// Slow where much happens: a point on the chart moves about evenly.
fn pace(life: Life) -> Vec<[f64; 2]> {
    let (main, death) = (life.main(), life.death());
    let mut out = vec![[0.0, 0.0], [QUIET, main]];
    let old: Vec<Moment> = life.moments().filter(|m| m.age > main && m.age < death).collect();
    let mut gone = vec![];
    let mut before = life.at(main * 0.9999);
    let mut sum = 0.0;
    for m in &old {
        let moved = (ln(m.heat() / before.heat()) / 1.5).abs() + (ln(m.power / before.power) / 4.0).abs();
        sum += moved + 0.6 * (m.age - before.age) / (death - main);
        gone.push([sum, m.age]);
        before = *m;
    }
    out.extend(gone.iter().map(|[s, age]| [QUIET + (DEAD - QUIET) * s / sum.max(1e-9) * 0.995, *age]));
    out.push([DEAD, death]);
    out.push([1.0, death * 1.02]);
    out
}

/// Radius in the drawing. Sizes are squeezed together, since a giant is a
/// hundred million times as wide as a neutron star.
fn drawn(radius: f64) -> f64 {
    0.42 * pow(radius, 0.21)
}

fn spot(m: &Moment) -> V3 {
    CHART.spot(m.heat(), m.power)
}

impl Lives {
    fn new(life: Life) -> Self {
        Self { life, part: 0.0, step: 0, pace: Rc::new(pace(life)), hand: Hand::default() }
    }

    fn age(&self) -> f64 {
        let i = self.pace.partition_point(|p| p[0] <= self.part).clamp(1, self.pace.len() - 1);
        let ([p, a], [q, b]) = (self.pace[i - 1], self.pace[i]);
        a + (b - a) * ((self.part - p) / (q - p).max(1e-12)).clamp(0.0, 1.0)
    }

    fn seat(i: usize) -> V3 {
        let [left, right, y] = ROW;
        v3(left + (right - left) * i as f64 / (Life::COUNT - 1) as f64, y, 0.0)
    }

    fn choose(&mut self, life: Life) {
        *self = Self { step: self.step, hand: std::mem::take(&mut self.hand), ..Self::new(life) };
    }

    fn draw_star(&self, p: &Paper, painter: &Painter) {
        let now = self.life.at(self.age());
        let at = p.at(AT);
        let unit = p.camera.scale;
        // What is left, a while after its end.
        let after = ((self.part - DEAD) / (1.0 - DEAD)).max(0.0);
        if dead(now.stage) {
            let big_end = now.stage != Stage::White;
            let fade = (1.0 - after) as f32;
            let (reach, ink) = if big_end { (7.0, CHALK) } else { (2.6, GOOD) };
            let from = drawn(self.life.at(self.life.death() * 0.999_99).radius);
            let r = ((from + reach * after.sqrt()) * unit) as f32;
            halo(painter, at, r * 0.2, r, ink.gamma_multiply(0.55 * fade * fade));
            painter.circle_stroke(at, r, Stroke::new(3.0, ink.gamma_multiply(0.7 * fade)));
        }
        let r = (drawn(now.radius) * unit) as f32;
        match now.stage {
            Stage::Hole => {
                painter.circle(at, r.max(5.0), Color32::BLACK, Stroke::new(1.6, SUN));
            }
            Stage::Neutron => shine(painter, at, r.max(4.0), 40_000.0),
            Stage::White => shine(painter, at, r.max(5.0), 25_000.0),
            _ => shine(painter, at, r, now.heat()),
        }
    }

    fn draw_chart(&self, p: &Paper, painter: &Painter) {
        let x = [(30_000.0, "30 000"), (10_000.0, "10 000"), (5000.0, "5000"), (3000.0, "3000")];
        let y = [(0.01, "0.01"), (1.0, "1"), (100.0, "100"), (1e4, "10 000"), (1e6, "1 million")];
        let x = x.map(|(t, text)| (t + 273.0, text));
        CHART.axes(p, painter, &x, &y, ["Temperature of the surface (°C)", "Light, in Suns"]);
        // Where they all begin.
        let first: Vec<_> = (0..Life::COUNT).map(|i| p.at(spot(&Life::new(i).at(0.0)))).collect();
        painter.line(first, Stroke::new(5.0, FAINT.gamma_multiply(0.35)));
        let track: Vec<Moment> = self.life.moments().filter(|m| !dead(m.stage)).collect();
        let whole: Vec<_> = track.iter().map(|m| p.at(spot(m))).collect();
        painter.line(whole, Stroke::new(1.2, FAINT));
        let age = self.age();
        let mut past: Vec<_> = track.iter().filter(|m| m.age <= age).map(|m| p.at(spot(m))).collect();
        let now = self.life.at(age);
        if !dead(now.stage) {
            past.push(p.at(spot(&now)));
        }
        painter.line(past, Stroke::new(2.2, SUN));
        for i in 0..Life::COUNT {
            let m = Life::new(i).at(age);
            if dead(m.stage) {
                continue;
            }
            let mine = i == self.life.index();
            let ring = if mine { Stroke::new(2.0, CHALK) } else { Stroke::NONE };
            painter.circle(p.at(spot(&m)), if mine { 7.0 } else { 3.6 }, glow(m.heat()), ring);
        }
        let frame = CHART.frame(p);
        crate::plots::reading(painter, "lives", frame, SUN, |q| {
            let near = |m: &&Moment| p.at(spot(m)).distance_sq(q);
            let m = track.iter().min_by(|a, b| near(a).total_cmp(&near(b)))?;
            let light = format!("{} Suns of light", many(m.power));
            Some((p.at(spot(m)), [light, format!("after {} years", years(m.age))]))
        });
    }

    fn draw_row(&self, p: &Paper, painter: &Painter) {
        let age = self.age();
        for i in 0..Life::COUNT {
            let life = Life::new(i);
            let m = life.at(age);
            let at = p.at(Self::seat(i));
            let r = (0.07 + 0.035 * cbrt(life.mass())) * p.camera.scale;
            match m.stage {
                Stage::Hole => {
                    painter.circle(at, 4.0, Color32::BLACK, Stroke::new(1.3, SUN));
                }
                Stage::White | Stage::Neutron => {
                    painter.circle_filled(at, 2.0, FAINT);
                }
                _ => {
                    painter.circle_filled(at, r as f32, glow(m.heat()));
                }
            }
            if i == self.life.index() {
                painter.circle_stroke(at, r.max(0.13 * p.camera.scale) as f32 + 5.0, Stroke::new(2.0, SUN));
            }
        }
        let [left, right, y] = ROW;
        let under = |x: f64| p.at(v3(x, y - 0.42, 0.0));
        words(painter, under(left - 0.15), Align2::LEFT_TOP, "Light ones", FAINT);
        words(painter, under(right + 0.15), Align2::RIGHT_TOP, "Heavy ones", FAINT);
    }
}

/// An age, from millions of years.
fn years(age: f64) -> String {
    many(digits(age * 1e6, 3))
}

fn says(m: &Moment) -> &'static str {
    match m.stage {
        Stage::Main => "Turns hydrogen into helium",
        Stage::Swelling | Stage::Giant => "Swells: the middle has run out of hydrogen",
        Stage::Helium => "Turns helium into carbon",
        Stage::Shells => "Its last fires, in shells",
        Stage::Stripped => "Its wind has blown the outside away",
        Stage::White => "The middle is left: a white dwarf",
        Stage::Neutron => "It blows up. A neutron star is left",
        Stage::Hole => "The middle falls in: a black hole",
    }
}

impl Lab for Lives {
    fn about(&self) -> &str {
        "Seventeen stars, born at the same moment. A heavy star has more to burn, but it burns so much faster \
         that it is gone first. Pick one and watch its life. The clock runs slower where much happens."
    }

    fn step(&mut self) {
        self.step += 1;
        self.part += STEP / LASTS;
        if self.part >= 1.0 {
            self.part = 0.0;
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
        vec![check_life(self.life)]
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let m = self.life.at(self.age());
        let (light, hot) = if dead(m.stage) { (0.0, 0.0) } else { (m.power, m.heat()) };
        vec![
            ("Age", m.age, "million years"),
            ("Light", light, "Suns"),
            ("Radius", m.radius, "Suns"),
            ("Temperature of the surface", hot, "K"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn observer(&self) -> &str {
        "You, far away"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(Self::seat(12)), "Pick a heavy star. How long does it last?"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "sun" => self.choose(Life::of(1.0)),
                "light" => self.choose(Life::of(0.2)),
                "heavy" => self.choose(Life::of(15.0)),
                "heaviest" => self.choose(Life::of(40.0)),
                "old" => self.part = 0.9 * QUIET,
                _ => {}
            }
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(-HALF, HALF);
        let inside = p.within(room);
        backdrop(&inside, room, 110);
        let left = p.within(Rect::from_min_max(room.min, p.at(v3(0.0, -HALF.y, 0.0))));
        self.draw_star(&p, &left);
        self.draw_chart(&p, &inside);
        self.draw_row(&p, &inside);
        let now = self.life.at(self.age());
        let mass = format!("{} Suns", crate::format::number(self.life.mass()));
        let mass = if self.life.mass() == 1.0 { "The Sun".to_owned() } else { mass };
        big(&inside, p.at(v3(-2.45, 3.85, 0.0)), Align2::CENTER_CENTER, mass, 18.0, CHALK);
        let age = format!("{} years old", years(now.age));
        big(&inside, p.at(v3(-2.45, 3.2, 0.0)), Align2::CENTER_CENTER, age, 16.0, SUN);
        let foot = p.at(v3(AT.x, -2.0, 0.0));
        words(&inside, foot, Align2::CENTER_CENTER, says(&now), CHALK);
        let size = match now.stage {
            Stage::White => "As large as the Earth".into(),
            Stage::Neutron => "20 km wide".into(),
            Stage::Hole => format!("{:.0} km wide", 2.0 * 2.95 * now.mass),
            _ if now.radius > 215.0 => {
                format!("{} Suns wide: it would swallow the Earth", many(digits(now.radius, 2)))
            }
            _ => {
                let r = digits(now.radius, 2);
                format!("{} {} wide", crate::format::number(r), if r == 1.0 { "Sun" } else { "Suns" })
            }
        };
        let foot = foot + Vec2::new(0.0, 17.0 * crate::optics::letters(&inside));
        words(&inside, foot, Align2::CENTER_CENTER, size, BLUE);
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let [left, right, y] = ROW;
        let pick = |x: f64| {
            let part = ((x - left) / (right - left)).clamp(0.0, 1.0);
            Life::new((part * (Life::COUNT - 1) as f64).round() as usize)
        };
        match touch.phase {
            Phase::Down => {
                let on = (touch.at.y - y).abs() < 0.55 + touch.reach
                    && (left - 0.4..right + 0.5).contains(&touch.at.x);
                self.hand.down(on.then_some(()))?;
            }
            Phase::Move => {
                self.hand.held?;
            }
            Phase::Up => return self.hand.up(),
        }
        let life = pick(touch.at.x);
        if life == self.life {
            return Some(Edit::None);
        }
        self.choose(life);
        self.hand.edit()
    }
}
