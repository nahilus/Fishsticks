//! What a black hole looks like, with glowing gas around it. Every dot is a ray
//! of light, followed back from the eye.

use super::stars::hot;
use super::{BAD, HALF, HIGH, Hand};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::colour::shown;
use crate::optics::{CHALK, Paper, Slide, words};
use crate::waves::{slide, toggle};
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, Ui, Vec2};
use fs_core::constants::{NATURE, SUN_MASS};
use fs_core::math::{TAU, cos, pow, sin};
use fs_core::{Random, V3, v3};
use fs_curved::{Disc, Frame, Hole, Seen, last_circle, look};
use fs_laws::Verdict;
use fs_laws::curved::check_light;
use std::rc::Rc;
use std::sync::LazyLock;
use web_time::Instant;

const MASS: f64 = 4.3e6 * SUN_MASS;
const DOTS: [usize; 2] = [288, 186];
/// The coarsest picture has squares of this many dots, and each next one half.
const COARSE: usize = 8;
/// Distance of the eye, and the rim of the gas, in radii of the hole.
const AWAY: f64 = 26.0;
const RIM: f64 = 9.0;
/// Tangent of half the width of the view.
const WIDE: f64 = 0.46;
/// Seconds of far clocks.
const STEP: f64 = 4.0;
/// Heat of the gas where it is hottest, in kelvin. Real gas is far hotter, and
/// shines in X-rays.
const HEAT: f64 = 6200.0;
/// The gas is drawn in this many rings, each of which turns at its own speed.
const RINGS: usize = 40;

#[derive(Clone)]
pub struct Look {
    /// How far the eye is above the gas, in degrees.
    above: f64,
    spin: f64,
    names: bool,
    /// What each dot is of, from the coarsest squares on.
    dots: Rc<Vec<Seen>>,
    /// Size of the squares now, and how many of them are done.
    square: usize,
    done: usize,
    step: u64,
    picture: Slide,
    hand: Hand<[f64; 2]>,
}

pub fn disc() -> Box<dyn Lab> {
    let mut lab = Look {
        above: 8.0,
        spin: 0.0,
        names: true,
        dots: Rc::default(),
        square: COARSE,
        done: 0,
        step: 0,
        picture: Slide::default(),
        hand: Hand::default(),
    };
    lab.afresh();
    Box::new(lab)
}

/// Brighter and darker streaks: how strong each of a few waves round a ring is,
/// and where it begins.
static STREAKS: LazyLock<Vec<[[f64; 2]; 4]>> = LazyLock::new(|| {
    let mut dice = Random::new(2019);
    let mut wave = || [dice.range(0.3, 1.0), dice.range(0.0, TAU)];
    (0..=RINGS).map(|_| [wave(), wave(), wave(), wave()]).collect()
});

impl Look {
    fn hole(&self) -> Hole {
        Hole { mass: MASS, spin: self.spin }
    }

    fn gas(&self) -> Disc {
        let hole = self.hole();
        Disc { inner: last_circle(hole), outer: RIM * hole.edge() }
    }

    fn eye(&self) -> V3 {
        let up = self.above * TAU / 360.0;
        v3(-cos(up), 0.0, sin(up)) * (AWAY * self.hole().edge())
    }

    fn afresh(&mut self) {
        self.dots = Rc::new(vec![Seen::Dark; DOTS[0] * DOTS[1]]);
        (self.square, self.done) = (COARSE, 0);
        self.trace(None);
    }

    /// Follow light back for more dots: all of the coarsest picture, or for as many
    /// thousandths of a second.
    fn trace(&mut self, limit: Option<u128>) {
        let began = Instant::now();
        let here = Frame::hovering(self.hole().into(), self.eye()).expect("the eye is far away");
        let gas = Some(self.gas());
        let ahead = -self.eye().normalize();
        let right = ahead.cross(V3::Z).normalize();
        let up = right.cross(ahead);
        let [w, h] = DOTS;
        let dots = Rc::make_mut(&mut self.dots);
        while self.square > 0 {
            let s = self.square;
            let (nx, ny) = (w.div_ceil(s), h.div_ceil(s));
            while self.done < nx * ny {
                let (i, k) = (self.done % nx * s, self.done / nx * s);
                self.done += 1;
                // The coarser picture has every second one of these.
                if s < COARSE && i % (2 * s) == 0 && k % (2 * s) == 0 {
                    continue;
                }
                let middle = 0.5 * s as f64;
                let across = WIDE * (2.0 * (i as f64 + middle) / w as f64 - 1.0);
                let high = WIDE / w as f64 * (h as f64 - 2.0 * (k as f64 + middle));
                let seen = look(&here, ahead + right * across + up * high, gas);
                for y in k..(k + s).min(h) {
                    dots[y * w + i..y * w + (i + s).min(w)].fill(seen);
                }
                if self.done.is_multiple_of(16) && limit.is_some_and(|l| began.elapsed().as_millis() >= l) {
                    return;
                }
            }
            (self.square, self.done) = (s / 2, 0);
            if limit.is_none() {
                return;
            }
        }
    }

    /// Radians a second, by far clocks, for gas on a circle.
    fn turning(hole: Hole, r: f64) -> f64 {
        let (m, a) = (0.5 * hole.edge(), hole.turn());
        NATURE.c * m.sqrt() / (r * r.sqrt() + a * m.sqrt())
    }

    fn colours(&self) -> Vec<Color32> {
        let (hole, gas) = (self.hole(), self.gas());
        let time = self.step as f64 * STEP;
        let width = (gas.outer - gas.inner) / RINGS as f64;
        let turned: Vec<f64> =
            (0..=RINGS).map(|i| time * Self::turning(hole, gas.inner + width * i as f64)).collect();
        let streak = |i: usize, angle: f64| {
            let s = &STREAKS[i];
            let sum: f64 =
                (0..4).map(|k| s[k][0] * cos((k + 1) as f64 * (angle - turned[i]) + s[k][1])).sum();
            1.0 + 0.22 * sum
        };
        let one = |seen: &Seen| match *seen {
            Seen::Dark => Color32::BLACK,
            Seen::Sky(way) => {
                let [r, g, b] =
                    super::sky::colour(way).map(|x| (200.0 * f64::from(x).clamp(0.0, 1.0).sqrt()) as u8);
                Color32::from_rgb(r, g, b)
            }
            Seen::Gas { r, angle, shift } => {
                let at = ((r - gas.inner) / width).clamp(0.0, RINGS as f64 - 1e-9);
                let (i, part) = (at as usize, at.fract());
                let light = streak(i, angle) * (1.0 - part) + streak(i + 1, angle) * part;
                // Heat falls outwards as in a thin disc that rubs against itself.
                let heat = HEAT * pow(gas.inner / r, 0.75);
                let (colour, strength) = hot(heat * shift, HEAT);
                let edge =
                    ((r - gas.inner) / (0.4 * width)).min((gas.outer - r) / (0.4 * width)).clamp(0.35, 1.0);
                shown(colour, 0.85 * pow(strength, 0.6) * light.max(0.05) * edge)
            }
        };
        self.dots.iter().map(one).collect()
    }
}

impl Lab for Look {
    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "above" => self.above = 60.0,
                "level" => self.above = 8.0,
                "spin" => self.spin = 0.95,
                "still" => self.spin = 0.0,
                "bare" => self.names = false,
                _ => {}
            }
        }
        if !step.show.is_empty() {
            self.afresh();
        }
    }

    fn about(&self) -> &str {
        "A black hole gives no light, but gas that circles it glows. Light from the back of the ring bends over \
         the hole, so you see the back above it, and even below. The side that comes towards you is brighter. \
         Drag up and down to look from higher or lower."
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
        let far = 2.0 * self.hole().edge();
        check_light(self.hole().into(), v3(0.0, far, 0.0), V3::Z, V3::X * 0.5).into_iter().collect()
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let (hole, gas) = (self.hole(), self.gas());
        let r = gas.inner;
        vec![
            ("Inner edge of the gas, in radii of a still hole", r / hole.edge(), ""),
            ("Once round at the inner edge", TAU / Self::turning(hole, r) / 60.0, "min"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        240.0
    }

    fn observer(&self) -> &str {
        "You, hovering"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(v3(3.4, -1.2, 0.0)), "Drag up to rise above the ring of gas"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(-HALF, HALF);
        let inside = p.within(room);
        if self.square > 0 {
            self.trace(Some(if self.hand.held.is_some() { 6 } else { 14 }));
            painter.ctx().request_repaint();
        }
        let dots = self.colours();
        self.picture.show(&inside, room, DOTS, dots);
        if self.names {
            let gas = |r: f64| r / AWAY / WIDE * HALF.x;
            let low = self.above < 30.0;
            let line = Stroke::new(1.0, CHALK.gamma_multiply(0.7));
            let tell = |at: V3, to: V3, text: &str| {
                inside.line_segment([p.at(at), p.at(to)], line);
                let side = if at.x < to.x { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
                let off = Vec2::new(if at.x < to.x { -4.0 } else { 4.0 }, 0.0);
                words(&inside, p.at(at) + off, side, text, CHALK);
            };
            tell(v3(1.9, 3.6, 0.0), v3(0.15, 0.35, 0.0), "No light from here");
            if low {
                tell(v3(2.9, 2.7, 0.0), v3(0.9, gas(3.0), 0.0), "The back of the ring");
                // With the spin towards us on the one side.
                let near = v3(-gas(5.5), 0.0, 0.0);
                tell(v3(-2.7, -2.7, 0.0), near + v3(0.0, -0.1, 0.0), "This side comes at you");
            }
        }
        if self.square > 1 {
            let at = room.right_bottom() + Vec2::new(-10.0, -8.0);
            words(&inside, at, Align2::RIGHT_BOTTOM, "following light back…", BAD);
        } else {
            let at = room.left_bottom() + Vec2::new(10.0, -8.0);
            let text = "Colours are cooled down for your eyes. Real gas shines in X-rays";
            words(&inside, at, Align2::LEFT_BOTTOM, text, CHALK.gamma_multiply(0.8));
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let mut spin = 100.0 * self.spin;
            let hint = "How fast the hole spins, of the most that is possible";
            let edit = slide(ui, Icon::Spin, hint, &mut spin, 0.0..=98.0, "%");
            if edit != Edit::None {
                self.spin = spin / 100.0;
                self.afresh();
            }
            if toggle(ui, Icon::Details, "What am I looking at?", self.names) {
                self.names = !self.names;
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let on = touch.at.x.abs() < HALF.x && touch.at.y.abs() < HALF.y;
                self.hand.down(on.then_some([touch.at.y, self.above]))
            }
            Phase::Move => {
                let [from, above] = self.hand.held?;
                self.above = (above + 14.0 * (touch.at.y - from)).clamp(1.5, 88.0);
                self.afresh();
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
    fn the_back_shows_above_the_hole_and_one_side_is_brighter() {
        let hole = Hole::round(MASS);
        let up = 8.0 * TAU / 360.0;
        let eye = v3(-cos(up), 0.0, sin(up)) * (AWAY * hole.edge());
        let here = Frame::hovering(hole.into(), eye).unwrap();
        let ahead = -eye.normalize();
        let right = ahead.cross(V3::Z).normalize();
        let gas = Some(Disc { inner: 3.0 * hole.edge(), outer: RIM * hole.edge() });
        let at = |x: f64, y: f64| look(&here, ahead + right * x + right.cross(ahead) * y, gas);
        assert_eq!(at(0.0, 0.05), Seen::Dark);
        // Over the hole, gas from behind it: its angle is on the far side. (Right at
        // the dark disc is a thin ring of light that went round further.)
        let above = at(0.0, 0.17);
        assert!(matches!(above, Seen::Gas { angle, .. } if angle.abs() < 0.5), "{above:?}");
        // The label says which side is brighter.
        let shift = |x: f64| match at(x, 0.0) {
            Seen::Gas { shift, .. } => shift,
            other => panic!("{other:?}"),
        };
        assert!(shift(-0.2) > shift(0.2), "{} {}", shift(-0.2), shift(0.2));
    }
}
