//! Why things fall: of all paths up and down again, a ball takes the one on
//! which its clock gains the most.

use super::{BAD, BLUE, GOOD, HALF, HIGH, Hand, SUN, big, broken, choose, clock, either};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, words};
use eframe::egui::{Align2, Color32, Painter, Pos2, Rect, Stroke, Ui, Vec2};
use fs_core::constants::{EARTH_MASS, EARTH_RADIUS, NATURE};
use fs_core::{V3, v3};
use fs_curved::{Path, Space, Star};
use fs_laws::Verdict;
use fs_laws::curved::{check_most_time, gained};
use std::rc::Rc;

const STEP: f64 = 0.02;
const PIECES: usize = 40;
/// Billionths of a billionth.
const ATTO: f64 = 1e18;
/// The chart: ground and throw, units for the whole time, and for a metre.
const FROM: V3 = v3(-6.2, -3.3, 0.0);
const WIDE: f64 = 8.2;
const METRE: f64 = 0.5;
const HIGHEST: f64 = 14.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Where {
    Earth,
    Moon,
    Nowhere,
}

impl Where {
    /// What pulls, and seconds until the clock must be back.
    fn star(self) -> (Star, f64) {
        match self {
            Self::Earth => (Star::new(EARTH_MASS, EARTH_RADIUS), 2.0),
            Self::Moon => (Star::new(7.346e22, 1.7374e6), 4.0),
            Self::Nowhere => (Star::new(0.0, EARTH_RADIUS), 2.0),
        }
    }
}

#[derive(Clone)]
pub struct Throw {
    place: Where,
    /// Metres above the ground, at equal times.
    path: Vec<f64>,
    /// The path that something thrown takes, by the engine.
    free: Rc<Vec<V3>>,
    /// The most that was gained so far, by hand.
    most: f64,
    shown: bool,
    step: u64,
    hand: Hand<usize>,
}

pub fn throw() -> Box<dyn Lab> {
    let mut lab = Throw {
        place: Where::Earth,
        path: vec![0.0; PIECES + 1],
        free: Rc::default(),
        most: 0.0,
        shown: false,
        step: 0,
        hand: Hand::default(),
    };
    lab.go(Where::Earth);
    // A path that a hand might try first.
    lab.pull(PIECES / 2, 1.0);
    Box::new(lab)
}

impl Throw {
    fn go(&mut self, place: Where) {
        self.place = place;
        let (star, time) = place.star();
        let pull = NATURE.g * star.mass / (star.radius * star.radius);
        let mut ball = Path::thrown(Space::Star(star), V3::X * star.radius, V3::X * (0.5 * pull * time));
        ball.fine = 1e-4;
        let mut free = vec![ball.r()];
        for _ in 0..PIECES {
            ball.advance(time / PIECES as f64);
            free.push(ball.r());
        }
        self.free = Rc::new(free);
        self.path.fill(0.0);
        self.most = 0.0;
        self.shown = false;
    }

    fn piece(&self) -> f64 {
        self.place.star().1 / PIECES as f64
    }

    /// Bring one place of the path to a height. The rest follows smoothly, and the
    /// two ends stay.
    fn pull(&mut self, i: usize, to: f64) {
        let more = to - self.path[i];
        for (k, h) in self.path.iter_mut().enumerate() {
            let s = if k <= i { k as f64 / i as f64 } else { (PIECES - k) as f64 / (PIECES - i) as f64 };
            *h = (*h + more * s * (2.0 - s)).max(0.0);
        }
    }

    fn places(&self) -> Vec<V3> {
        let (star, _) = self.place.star();
        self.path.iter().map(|h| V3::X * (star.radius + h)).collect()
    }

    /// What the clock gains on one that stays on the ground, in all.
    fn gain(&self, path: &[V3]) -> f64 {
        let (star, _) = self.place.star();
        gained(&star, V3::X * star.radius, path, self.piece())
    }

    /// The part of it that comes from height alone.
    fn by_height(&self) -> f64 {
        let (star, _) = self.place.star();
        let low = star.behind(V3::X * star.radius, V3::ZERO);
        let one = |r: &V3| low - star.behind(*r, V3::ZERO);
        self.places().iter().map(one).sum::<f64>() * self.piece()
    }

    fn best(&self) -> f64 {
        self.gain(&self.free)
    }

    /// Is this, but for a hair, how a ball flies?
    fn found(&self) -> bool {
        let (star, _) = self.place.star();
        let off = |(h, r): (&f64, &V3)| (h - (r.x - star.radius)).abs();
        let worst = self.path.iter().zip(self.free.iter()).map(off).fold(0.0, f64::max);
        worst < 0.25
    }

    fn at(i: f64, h: f64) -> V3 {
        FROM + v3(i / PIECES as f64 * WIDE, h * METRE, 0.0)
    }

    /// How far along the path the clock is now. It rests a while on the ground.
    fn along(&self) -> f64 {
        let time = self.place.star().1;
        (self.step as f64 * STEP).rem_euclid(1.35 * time).min(time) / time * PIECES as f64
    }

    fn height(&self, along: f64) -> f64 {
        let i = (along as usize).min(PIECES - 1);
        self.path[i] + (self.path[i + 1] - self.path[i]) * (along - i as f64)
    }
}

impl Lab for Throw {
    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "low" => {
                    self.path.fill(0.0);
                }
                "high" => {
                    self.path.fill(0.0);
                    self.pull(PIECES / 2, 12.0);
                }
                "free" => self.follow(),
                _ => {}
            }
        }
    }

    fn about(&self) -> &str {
        "A clock runs a little faster high up, and a little slower while it moves. It must be back in your \
         hand after two seconds. Which way up and down makes it gain the most time? Drag its path and watch \
         the number. A ball that you throw finds the best path by itself: that is what falling is."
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
        let (star, _) = self.place.star();
        vec![check_most_time(&star, &self.free, self.piece(), &self.places())]
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let height = self.by_height();
        vec![
            ("Height of the clock", self.height(self.along()), "m"),
            ("Gained by height", height * ATTO, "as"),
            ("Gained in all", self.gain(&self.places()) * ATTO, "as"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn observer(&self) -> &str {
        "Your hand"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let i = PIECES / 2;
        let at = Self::at(i as f64, self.path[i]);
        Some((camera.to_screen(at), "Pull the path up. How high gains the most?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let (star, time) = self.place.star();
        let ground = Rect::from_two_pos(p.at(-HALF), p.at(v3(FROM.x + WIDE + 0.35, FROM.y, 0.0)));
        let soil = match self.place {
            Where::Earth => Color32::from_rgb(0x3F, 0x66, 0x46),
            Where::Moon => Color32::from_rgb(0x6B, 0x6E, 0x72),
            Where::Nowhere => Color32::from_rgb(0x24, 0x2D, 0x31),
        };
        inside.rect_filled(ground, 0.0, soil);
        for i in 0..=3 {
            let h = 4.0 * f64::from(i);
            let (a, b) = (p.at(Self::at(0.0, h)), p.at(Self::at(PIECES as f64, h)));
            inside.line_segment([a, b], Stroke::new(1.0, FAINT.gamma_multiply(0.3)));
            words(&inside, a - Vec2::new(5.0, 0.0), Align2::RIGHT_CENTER, format!("{h:.0} m"), FAINT);
        }
        for (i, text) in [(0, "thrown".to_owned()), (PIECES, format!("back after {time:.0} s"))] {
            let at = p.at(Self::at(i as f64, 0.0)) + Vec2::new(0.0, 8.0);
            let side = if i == 0 { Align2::LEFT_TOP } else { Align2::RIGHT_TOP };
            words(&inside, at, side, text, CHALK);
        }
        if self.shown {
            let free: Vec<Pos2> = self
                .free
                .iter()
                .enumerate()
                .map(|(i, r)| p.at(Self::at(i as f64, r.x - star.radius)))
                .collect();
            broken(&inside, &free, Stroke::new(1.6, GOOD));
        }
        let found = self.found();
        let line: Vec<Pos2> =
            self.path.iter().enumerate().map(|(i, h)| p.at(Self::at(i as f64, *h))).collect();
        inside.line(line.clone(), Stroke::new(3.0, if found { GOOD } else { BLUE }));
        for i in (5..PIECES).step_by(5) {
            inside.circle(
                line[i],
                5.0,
                Color32::from_rgb(0xF2, 0xC2, 0x3A),
                Stroke::new(1.4, Color32::BLACK),
            );
        }
        let along = self.along();
        clock(&inside, p.at(Self::at(along, self.height(along))), 12.0, along / PIECES as f64 * time, BLUE);

        // What it gains, against the best there is.
        let gain = self.gain(&self.places()) * ATTO;
        let best = self.best() * ATTO;
        self.most = self.most.max(gain);
        let x = 4.75;
        let text = |y: f64, text: String, size: f32, ink: Color32| {
            big(&inside, p.at(v3(x, y, 0.0)), Align2::CENTER_CENTER, text, size, ink);
        };
        text(3.75, "This clock gains".into(), 14.0, FAINT);
        let ink = if found {
            GOOD
        } else if gain < 0.0 {
            BAD
        } else {
            CHALK
        };
        let sign = if gain < -0.5 { "−" } else { "" };
        text(3.15, format!("{sign}{:.0} as", gain.abs()), 24.0, ink);
        text(2.55, "billionths of a billionth".into(), 11.0, FAINT);
        let height = self.by_height() * ATTO;
        text(1.95, format!("+{height:.0} from height"), 13.0, SUN);
        text(1.5, format!("−{:.0} from speed", (height - gain).max(0.0)), 13.0, BLUE);
        // A bar from the worst that is shown to the best.
        let (low, high) = (-1.7, 0.7);
        let most = best.max(100.0);
        let level = |g: f64| low + (high - low) * ((g / most + 1.0) / 2.0).clamp(0.0, 1.0);
        let (a, b) = (x - 0.28, x + 0.28);
        let bar = |from: f64, to: f64| Rect::from_two_pos(p.at(v3(a, from, 0.0)), p.at(v3(b, to, 0.0)));
        inside.rect_filled(bar(low, high), 4.0, Color32::from_rgb(0x2A, 0x35, 0x39));
        inside.rect_filled(bar(level(0.0), level(gain)), 2.0, ink);
        let mark = |g: f64, name: &str, ink: Color32| {
            let y = level(g);
            inside.line_segment(
                [p.at(v3(a - 0.15, y, 0.0)), p.at(v3(b + 0.15, y, 0.0))],
                Stroke::new(1.6, ink),
            );
            words(&inside, p.at(v3(b + 0.25, y, 0.0)), Align2::LEFT_CENTER, name, ink);
        };
        mark(0.0, "ground", FAINT);
        if self.most > 0.02 * most && self.most < 0.985 * best {
            mark(self.most, "best", CHALK);
        }
        let wide = (3.7 * camera.scale) as f32;
        let line = if found {
            "No path gains more. A ball that you let go flies just like this."
        } else if gain < 0.0 {
            "Up so far, it must hurry, and moving clocks lose time."
        } else {
            "Higher clocks run faster. But a high path must be fast."
        };
        let font = eframe::egui::FontId::proportional((14.0 * crate::optics::letters(&inside)).max(8.0));
        let laid = inside.layout(line.into(), font, if found { GOOD } else { CHALK }, wide);
        inside.galley(p.at(v3(2.95, -2.25, 0.0)), laid, CHALK);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let mut place = self.place;
            let all = [(Where::Earth, "Earth"), (Where::Moon, "Moon"), (Where::Nowhere, "No gravity")];
            let moved = choose(ui, &mut place, &all);
            if moved != Edit::None {
                self.go(place);
            }
            ui.separator();
            let hint = "The path of a ball that is thrown, by the engine";
            let mut edit = Edit::None;
            if ui.button("Let it fly").on_hover_text(hint).clicked() {
                self.follow();
                edit = Edit::New;
            }
            either(moved, edit)
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let along = (touch.at.x - FROM.x) / WIDE * PIECES as f64;
        match touch.phase {
            Phase::Down => {
                let i = (along.round().max(0.0) as usize).clamp(2, PIECES - 2);
                let off = (touch.at - Self::at(along, self.height(along.clamp(0.0, PIECES as f64)))).length();
                let on = off < 0.5 + touch.reach && along > -1.0 && along < PIECES as f64 + 1.0;
                self.hand.down(on.then_some(i))
            }
            Phase::Move => {
                let i = self.hand.held?;
                self.pull(i, ((touch.at.y - FROM.y) / METRE).clamp(0.0, HIGHEST));
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}

impl Throw {
    /// Take the path that the engine found for a free ball.
    fn follow(&mut self) {
        let (star, _) = self.place.star();
        self.path = self.free.iter().map(|r| r.x - star.radius).collect();
        self.shown = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_pull_to_the_right_height_is_the_best_there_is() {
        let mut lab = Throw {
            place: Where::Earth,
            path: vec![0.0; PIECES + 1],
            free: Rc::default(),
            most: 0.0,
            shown: false,
            step: 0,
            hand: Hand::default(),
        };
        for (place, best) in [(Where::Earth, 4.9), (Where::Moon, 3.25), (Where::Nowhere, 0.0)] {
            lab.go(place);
            let gain = |lab: &mut Throw, h: f64| {
                lab.path.fill(0.0);
                lab.pull(PIECES / 2, h);
                (lab.gain(&lab.places()), lab.found())
            };
            let (top, found) = gain(&mut lab, best);
            assert!(found, "{place:?}");
            for h in [best + 1.0, best + 5.0, (best - 1.0f64).max(0.3)] {
                let (less, found) = gain(&mut lab, h);
                assert!(less < top && !found, "{place:?} {h}");
            }
            assert!(top <= lab.best() * (1.0 + 1e-3) + 1e-22);
        }
    }
}
