//! Falling into a black hole, with a clock and a lamp.

use super::{BAD, BLUE, GOOD, HALF, HIGH, Hand, SUN, arrow, big, choose, clock, dark, flash};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, handle, words};
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, Ui, Vec2};
use fs_core::constants::{NATURE, SUN_MASS};
use fs_core::math::pow;
use fs_core::{V3, v3};
use fs_curved::{Clock, Frame, Hole, Path};
use fs_laws::curved::{check_tide, tide};
use fs_laws::{Verdict, check_fall};

/// What is worked out is for this hole. A larger one is the same, only larger
/// and slower, so the others are read off from it.
const HOLE: Hole = Hole::round(4.3e6 * SUN_MASS);
const C: f64 = NATURE.c;
/// Units of the drawing for the radius of the hole, and its middle.
const UNIT: f64 = 1.32;
const MIDDLE: V3 = v3(-2.6, -4.0, 0.0);
const HOME: f64 = 5.75;
const START: f64 = 3.0;
/// In r_s/c: a step, and from one flash to the next on the ship's own clock.
const STEP: f64 = 0.02;
const FLASH: f64 = 1.5;
/// Someone 1.8 m tall.
const TALL: f64 = 1.8;
const REST: u64 = 90;

const HOLES: [(f64, &str); 3] =
    [(10.0, "10 Suns"), (4.3e6, "Our galaxy's, 4 million Suns"), (6.5e9, "6.5 billion Suns")];

#[derive(Clone)]
pub struct Fall {
    ship: Path,
    /// Which of the holes.
    which: usize,
    /// Flashes on their way.
    light: Vec<Path>,
    sent: u32,
    /// Those that came home: how many, when the last two came, and how much redder
    /// the last was.
    heard: (u32, [f64; 2], f64),
    /// Time of the map, in r_s/c.
    time: f64,
    rests: u64,
    from: f64,
    step: u64,
    hand: Hand<()>,
}

/// Seconds in r_s/c.
fn unit() -> f64 {
    HOLE.edge() / C
}

pub fn fall() -> Box<dyn Lab> {
    Box::new(Fall::new(START, 1))
}

fn place(r: f64) -> V3 {
    MIDDLE + V3::Y * (r * UNIT)
}

impl Fall {
    fn new(from: f64, which: usize) -> Self {
        let r = V3::X * (from * HOLE.edge());
        let mut ship = if from > 1.02 {
            Path::thrown(HOLE, r, V3::ZERO)
        } else {
            let here = Frame::falling(HOLE, r);
            Path::sent(&here, here.u(), false)
        };
        ship.clock = Clock::Map;
        Self {
            ship,
            which,
            light: vec![],
            sent: 0,
            heard: (0, [0.0; 2], 1.0),
            time: 0.0,
            rests: 0,
            from,
            step: 0,
            hand: Hand::default(),
        }
    }

    fn again(&mut self, from: f64) {
        *self = Self { step: self.step, hand: self.hand, ..Self::new(from, self.which) };
    }

    /// What its own clock shows, in r_s/c.
    fn own(&self) -> f64 {
        self.ship.age / unit()
    }

    fn far(&self) -> f64 {
        self.ship.distance() / HOLE.edge()
    }

    /// How much larger the chosen hole is than the one that is worked out.
    fn scale(&self) -> f64 {
        HOLES[self.which].0 / 4.3e6
    }

    /// How hard its feet are pulled away from its head, in units of g on Earth.
    fn pull(&self) -> f64 {
        let r = self.ship.distance() * self.scale();
        let mass = HOLES[self.which].0 * SUN_MASS;
        2.0 * NATURE.g * mass * TALL / (r * r * r) / 9.81
    }

    /// How fast light goes on the map from here, out and in, in parts of c.
    fn cone(&self) -> [f64; 2] {
        let f = 1.0 / self.far();
        [(1.0 - f) / (1.0 + f), -1.0]
    }

    fn feels(&self) -> (&'static str, Color32) {
        match self.pull() {
            p if p < 0.1 => ("You feel nothing", GOOD),
            p if p < 5.0 => ("You feel stretched", SUN),
            p if p < 100.0 => ("It hurts badly", BAD),
            _ => ("Torn to pieces", BAD),
        }
    }
}

/// A time in words that fit its size.
fn long(seconds: f64) -> String {
    if seconds < 1.0 {
        format!("{:.2} ms", 1000.0 * seconds)
    } else if seconds < 120.0 {
        format!("{seconds:.0} s")
    } else if seconds < 7200.0 {
        format!("{:.0} min", seconds / 60.0)
    } else {
        format!("{:.0} hours", seconds / 3600.0)
    }
}

impl Lab for Fall {
    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "drop" => self.again(START),
                "edge" => self.again(1.25),
                "inside" => self.again(0.95),
                "small" => {
                    self.which = 0;
                    self.again(START);
                }
                "large" => {
                    self.which = 1;
                    self.again(START);
                }
                _ => {}
            }
        }
    }

    fn about(&self) -> &str {
        "You fall in feet first, and send a flash home every time your clock has gone round. Home hears them \
         later and later, and redder. From the edge on, even light that is sent outwards is carried in, so \
         nothing you send can get out. Drag yourself to another place."
    }

    fn step(&mut self) {
        self.step += 1;
        if self.hand.held.is_some() {
            return;
        }
        let dt = STEP * unit();
        self.time += STEP;
        for p in &mut self.light {
            p.advance(dt);
        }
        // What reaches home is heard there, by someone who hovers.
        let home = HOME * HOLE.edge();
        if let Some(i) = self.light.iter().position(|p| p.distance() > home) {
            let p = self.light.remove(i);
            let there = Frame::hovering(HOLE.into(), V3::X * home).expect("home is outside");
            self.heard = (self.heard.0 + 1, [self.heard.1[1], self.time], there.measure(&p.p).0);
        }
        self.light.retain(|p| !p.gone());
        if self.ship.gone() {
            self.rests += 1;
            if self.rests > REST {
                self.again(self.from.max(1.0).max(START));
            }
            return;
        }
        self.ship.advance(dt);
        if self.own() >= f64::from(self.sent) * FLASH && !self.ship.gone() {
            let here = Frame::moving(HOLE.into(), self.ship.x, self.ship.u());
            let mut p = Path::sent(&here, here.flash(V3::X), true);
            p.clock = Clock::Map;
            self.light.push(p);
            self.sent += 1;
        }
    }

    fn step_size(&self) -> f64 {
        STEP * unit()
    }

    fn step_number(&self) -> u64 {
        self.step
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        let mut out = if self.ship.gone() { vec![] } else { check_fall(&self.ship) };
        let r = self.ship.distance();
        if self.far() > 1.2 {
            out.push(check_tide(HOLE, r, tide(HOLE, r, 1e-4 * r, |_| {}), 2e-3));
        }
        out
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Distance, in radii of the hole", self.far(), ""),
            ("Pull from head to foot", self.pull(), "g"),
            ("Flashes heard at home", f64::from(self.heard.0), ""),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    /// Slow enough that the last part, inside, can be watched.
    fn speed(&self) -> f64 {
        0.4 * unit()
    }

    fn observer(&self) -> &str {
        "Hole"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(place(self.far())), "Drag yourself past the edge. Does your light get out?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let unit_px = (UNIT * camera.scale) as f32;
        let middle = p.at(MIDDLE);
        dark(&inside, middle, unit_px);
        // The edge, drawn again so that what is within can be seen.
        inside.circle_filled(middle, unit_px, Color32::from_rgb(0x0B, 0x08, 0x12));
        inside.circle_stroke(middle, unit_px, Stroke::new(2.0, Color32::from_rgb(0xFF, 0xC9, 0x85)));
        let edge = p.at(MIDDLE + v3(-1.15 * UNIT, 0.45 * UNIT, 0.0));
        words(&inside, edge, Align2::RIGHT_CENTER, "the edge", Color32::from_rgb(0xFF, 0xC9, 0x85));
        // Home.
        let home = p.at(place(HOME));
        inside.rect(
            Rect::from_center_size(home, Vec2::new(64.0, 12.0)),
            4.0,
            Color32::from_rgb(0x8F, 0xA3, 0xAD),
            Stroke::new(1.4, CHALK),
            eframe::egui::StrokeKind::Middle,
        );
        words(&inside, home + Vec2::new(40.0, 0.0), Align2::LEFT_CENTER, "Home, hovering", CHALK);
        for l in &self.light {
            flash(&inside, p.at(place(l.distance() / HOLE.edge())), 1.0);
        }
        let at = p.at(place(self.far()));
        if !self.ship.gone() {
            // Someone, feet down, and stretched for the eye.
            let more = pow(1.0 + self.pull(), 0.06).min(2.3) as f32;
            let (tall, thin) = (15.0 * more, 7.0 / more.sqrt());
            let body = Stroke::new(thin.max(2.0), BLUE);
            inside.line_segment([at - Vec2::new(0.0, tall * 0.4), at + Vec2::new(0.0, tall * 0.4)], body);
            for s in [-1.0, 1.0] {
                let hip = at + Vec2::new(0.0, tall * 0.4);
                let foot = hip + Vec2::new(s * thin * 0.7, tall * 0.6);
                inside.line_segment([hip, foot], Stroke::new((thin * 0.6).max(1.5), BLUE));
                let hand = at + Vec2::new(s * (thin + 5.0), 0.0);
                inside.line_segment([at - Vec2::new(0.0, tall * 0.25), hand], Stroke::new(2.0, BLUE));
            }
            let head = at - Vec2::new(0.0, tall * 0.4 + 7.0);
            inside.circle(head, 6.5, Color32::from_rgb(0xF0, 0xD6, 0xBE), Stroke::new(1.6, BLUE));
            clock(&inside, at - Vec2::new(30.0, 0.0), 11.0, self.own() / FLASH, BLUE);
            // Where light can go from here.
            let [out, down] = self.cone();
            let from = at + Vec2::new(34.0, 0.0);
            let reach = 0.62 * unit_px;
            for (v, name) in [(out, "light sent out"), (down, "light sent in")] {
                let to = from - Vec2::new(0.0, v as f32 * reach);
                if v.abs() > 0.03 {
                    arrow(&inside, from, to, Stroke::new(2.2, SUN));
                }
                let gap = if v > 0.0 { -7.0 } else { 7.0 } + if v == down { 6.0 } else { 0.0 };
                words(&inside, to + Vec2::new(7.0, gap), Align2::LEFT_CENTER, name, SUN);
            }
            if self.hand.held.is_some() {
                handle(&inside, at);
            }
        }

        // What it is like, and what is heard.
        let x = 4.55;
        let row = |y: f64, text: String, size: f32, ink: Color32| {
            big(&inside, p.at(v3(x, y, 0.0)), Align2::CENTER_CENTER, text, size, ink);
        };
        row(3.75, "On your body".into(), 13.0, FAINT);
        let (feels, ink) = self.feels();
        row(3.25, feels.into(), 17.0, ink);
        let pull = self.pull();
        let text = if pull < 0.01 {
            "head to foot: under 0.01 g".into()
        } else if pull < 1e4 {
            format!("head to foot: {} g", crate::format::number(pull))
        } else {
            format!("head to foot: {} thousand g", crate::format::number((pull / 1000.0).round()))
        };
        row(2.75, text, 12.0, CHALK);
        row(1.7, "On your clock".into(), 13.0, FAINT);
        row(1.2, long(self.own() * unit() * self.scale()), 17.0, BLUE);
        row(0.15, "At home".into(), 13.0, FAINT);
        let (heard, [before, last], energy) = self.heard;
        row(-0.35, format!("{heard} of {} flashes heard", self.sent), 15.0, CHALK);
        if heard > 1 {
            row(-0.85, format!("the last came {:.1} × as late", (last - before) / FLASH), 12.0, CHALK);
            row(-1.25, format!("and with {:.1} × the wavelength", 1.0 / energy), 12.0, CHALK);
        }
        let (text, ink) = if self.ship.gone() {
            ("In the middle, the laws of physics that we know come to an end", SUN)
        } else if self.far() < 1.0 {
            ("Past the edge. Nothing gets out now", BAD)
        } else {
            ("You could still turn back, with a strong engine", GOOD)
        };
        let wide = (3.6 * camera.scale) as f32;
        let font = eframe::egui::FontId::proportional((14.0 * crate::optics::letters(&inside)).max(8.0));
        let laid = inside.layout(text.into(), font, ink, wide);
        inside.galley(p.at(v3(2.85, -2.2, 0.0)), laid, ink);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let all: Vec<(usize, &str)> = HOLES.iter().enumerate().map(|(i, h)| (i, h.1)).collect();
            let edit = choose(ui, &mut self.which, &all);
            if edit != Edit::None {
                self.again(START);
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let on = !self.ship.gone() && (touch.at - place(self.far())).length() < 0.6 + touch.reach;
                self.hand.down(on.then_some(()))
            }
            Phase::Move => {
                self.hand.held?;
                self.again(((touch.at.y - MIDDLE.y) / UNIT).clamp(0.3, 5.0));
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
    fn flashes_from_outside_get_home_and_those_from_inside_do_not() {
        let mut lab = Fall::new(START, 1);
        let mut inside = 0;
        while !lab.ship.gone() {
            let before = lab.sent;
            lab.step();
            if lab.sent > before && lab.far() < 1.0 {
                inside += 1;
            }
            for v in lab.laws(1e-3) {
                assert_ne!(v.state(), fs_laws::State::Broken, "{v:?} at {}", lab.far());
            }
        }
        let sent = lab.sent;
        // Long enough for the last one that can.
        for _ in 0..1000 {
            lab.time += STEP;
            for p in &mut lab.light {
                p.advance(STEP * unit());
            }
            lab.light.retain(|p| !p.gone() && p.distance() < HOME * HOLE.edge());
        }
        assert!(sent >= 5 && inside >= 1 && lab.light.is_empty(), "{sent} {inside}");
        assert!(lab.heard.0 >= 2 && lab.heard.0 <= sent - inside && lab.heard.2 < 0.9, "{:?}", lab.heard);
    }

    #[test]
    fn a_small_hole_tears_and_a_large_one_does_not() {
        let mut lab = Fall::new(1.0, 0);
        assert!(lab.pull() > 1e6);
        lab.which = 1;
        assert!(lab.pull() < 0.01);
    }
}
