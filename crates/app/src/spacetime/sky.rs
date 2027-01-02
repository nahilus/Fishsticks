//! What a black hole does to the stars behind it.

use super::{HALF, HIGH, Hand};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, Paper, Slide, words};
use crate::waves::slide;
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, Ui, Vec2};
use fs_core::constants::SUN_MASS;
use fs_core::math::{TAU, acos, asin, atan2, cos, exp, sin};
use fs_core::{Random, V3, v3};
use fs_curved::{Hole, bend, edge_of_light, sweep};
use fs_laws::{Verdict, check_bend};
use std::sync::LazyLock;

const HOLE: Hole = Hole::round(4.3e6 * SUN_MASS);
const DOTS: [usize; 2] = [340, 220];
/// Radians to each side of the middle of the view.
const WIDE: f64 = 0.52;
/// The map of the whole sky.
const MAP: [usize; 2] = [2048, 1024];
const TABLE: usize = 1200;
const STEP: f64 = 0.02;
/// Where the bright galaxy is, in the picture, in radians.
const GALAXY: [f64; 2] = [0.07, 0.02];

#[derive(Clone)]
pub struct Behind {
    /// How far away the hole is, in radii of it.
    far: f64,
    /// Where it stands in the picture, in radians.
    at: [f64; 2],
    /// It drifts by itself until a hand takes it.
    drifts: bool,
    step: u64,
    shown: Option<([f64; 3], Vec<Color32>)>,
    picture: Slide,
    hand: Hand<[f64; 2]>,
}

pub fn sky() -> Box<dyn Lab> {
    Box::new(Behind {
        far: 30.0,
        at: [-0.30, -0.10],
        drifts: true,
        step: 0,
        shown: None,
        picture: Slide::default(),
        hand: Hand::default(),
    })
}

/// A direction from two angles. The middle of the picture is along x.
fn way(across: f64, up: f64) -> V3 {
    v3(1.0, -across, up).normalize()
}

/// Colours of the whole sky: stars, a band of the galaxy that we are in, and one
/// large galaxy to look through. All of it is made up.
static STARS: LazyLock<Vec<[f32; 3]>> = LazyLock::new(|| {
    let [w, h] = MAP;
    let mut map = vec![[0.0_f32; 3]; w * h];
    let mut dice = Random::new(1919);
    // Clouds for the band: a few waves with random phases.
    let waves: Vec<[f64; 4]> = (0..14)
        .map(|i| {
            let fine = 2.0 + 1.6 * f64::from(i);
            [dice.range(-fine, fine), dice.range(-fine, fine), dice.range(-fine, fine), dice.range(0.0, TAU)]
        })
        .collect();
    let pole = v3(0.35, 0.45, 0.82).normalize();
    let (heart, tilt) = (way(GALAXY[0], GALAXY[1]), v3(0.0, 0.5, 0.866));
    let side = heart.cross(tilt).normalize();
    for y in 0..h {
        for x in 0..w {
            let d = direction(x as f64 + 0.5, y as f64 + 0.5);
            let off = d.dot(pole);
            let cloud: f64 = waves
                .iter()
                .map(|q| sin(d.x * q[0] * 3.0 + d.y * q[1] * 3.0 + d.z * q[2] * 3.0 + q[3]))
                .sum::<f64>()
                / 14.0;
            let band = exp(-off * off / 0.03) * (0.30 + 0.9 * cloud).max(0.0);
            let mut c = [0.75 * band + 0.012, 0.66 * band + 0.014, 0.80 * band + 0.03];
            // The large galaxy: a warm middle and blue arms.
            let (a, b) = (d.dot(side), d.dot(tilt) * 1.8);
            if d.dot(heart) > 0.0 && a * a + b * b < 0.02 {
                let r = (a * a + b * b).sqrt();
                let arms = 0.5 + 0.5 * cos(2.0 * atan2(b, a) + 70.0 * r);
                let (core, disc) = (1.6 * exp(-r * r / 0.00035), exp(-r / 0.035) * (0.25 + 0.9 * arms));
                c[0] += core + 0.55 * disc;
                c[1] += 0.85 * core + 0.62 * disc;
                c[2] += 0.55 * core + 1.0 * disc;
            }
            map[y * w + x] = c.map(|x| x as f32);
        }
    }
    for _ in 0..9000 {
        let z = dice.range(-1.0, 1.0);
        let turn = dice.range(0.0, TAU);
        let flat = (1.0 - z * z).sqrt();
        let [x, y] = spot(v3(flat * cos(turn), flat * sin(turn), z));
        // Few are bright. Hot ones are blue, and cool ones orange.
        let bright = 0.16 / dice.range(0.06, 1.0);
        let warm = dice.range(-0.3, 0.3);
        let tint = [1.0 + warm, 1.0, 1.0 - warm].map(|t| (t * bright) as f32);
        for (dx, dy, part) in [(0, 0, 1.0), (1, 0, 0.45), (0, 1, 0.45), (1, 1, 0.2)] {
            let (x, y) = ((x as usize + dx) % w, (y as usize + dy).min(h - 1));
            for k in 0..3 {
                map[y * w + x][k] += part * tint[k];
            }
        }
    }
    map
});

fn direction(x: f64, y: f64) -> V3 {
    let (turn, up) = (TAU * (x / MAP[0] as f64 - 0.5), TAU / 2.0 * (0.5 - y / MAP[1] as f64));
    v3(cos(up) * cos(turn), cos(up) * sin(turn), sin(up))
}

fn spot(d: V3) -> [f64; 2] {
    let (turn, up) = (atan2(d.y, d.x), asin(d.z.clamp(-1.0, 1.0)));
    [(turn / TAU + 0.5) * MAP[0] as f64, (0.5 - 2.0 * up / TAU) * MAP[1] as f64]
}

pub(super) fn colour(d: V3) -> [f32; 3] {
    let [x, y] = spot(d);
    let [w, h] = MAP;
    let (x, y) = ((x - 0.5).max(0.0), (y - 0.5).clamp(0.0, h as f64 - 1.001));
    let (i, k) = (x as usize, y as usize);
    let (a, b) = ((x - i as f64) as f32, (y - k as f64) as f32);
    let at = |i: usize, k: usize| STARS[k.min(h - 1) * w + i % w];
    let (p, q, r, s) = (at(i, k), at(i + 1, k), at(i, k + 1), at(i + 1, k + 1));
    [0, 1, 2].map(|c| (p[c] * (1.0 - a) + q[c] * a) * (1.0 - b) + (r[c] * (1.0 - a) + s[c] * a) * b)
}

impl Behind {
    fn stands(&self) -> [f64; 2] {
        self.at
    }

    /// How far from its middle the hole blots out the sky, in radians.
    fn dark(&self) -> f64 {
        let slow = HOLE.slow(self.far * HOLE.edge()).sqrt();
        asin(edge_of_light(HOLE) * slow / (self.far * HOLE.edge()))
    }

    /// For an angle from the hole, the angle at which that light set out. It may
    /// be below zero: then it comes from the other side.
    fn table(&self, most: f64) -> Vec<Option<f64>> {
        let far = self.far * HOLE.edge();
        let slow = HOLE.slow(far).sqrt();
        let one = |i: usize| {
            let angle = most * i as f64 / TABLE as f64;
            sweep(HOLE, far * sin(angle) / slow, far).map(|swept| TAU / 2.0 - swept)
        };
        (0..=TABLE).map(one).collect()
    }

    fn dots(&self) -> Vec<Color32> {
        let [w, h] = DOTS;
        let hole = way(self.stands()[0], self.stands()[1]);
        let most = 1.35;
        let table = self.table(most);
        let high = WIDE * h as f64 / w as f64;
        let dot = |k: usize| {
            let across = WIDE * (2.0 * ((k % w) as f64 + 0.5) / w as f64 - 1.0);
            let up = high * (1.0 - 2.0 * ((k / w) as f64 + 0.5) / h as f64);
            let d = way(across, up);
            let near = d.dot(hole).clamp(-1.0, 1.0);
            let angle = acos(near);
            let place = angle / most * TABLE as f64;
            let i = (place as usize).min(TABLE - 1);
            let (Some(a), Some(b)) = (table[i], table[i + 1]) else { return Color32::BLACK };
            let from = a + (b - a) * (place - i as f64);
            let side = (d - hole * near).normalize_or_zero();
            let light = colour(hole * cos(from) + side * sin(from));
            let [r, g, b] = light.map(|x| (255.0 * x.clamp(0.0, 1.0).sqrt()) as u8);
            Color32::from_rgb(r, g, b)
        };
        (0..w * h).map(dot).collect()
    }

    /// From radians in the picture to the drawing.
    fn spot(at: [f64; 2]) -> V3 {
        v3(at[0], at[1], 0.0) * (HALF.x / WIDE)
    }
}

impl Lab for Behind {
    fn stage(&mut self, step: &fs_session::Step) {
        if step.show.iter().any(|s| s == "ring") {
            (self.at, self.drifts) = (GALAXY, false);
        }
    }

    fn about(&self) -> &str {
        "A black hole gives no light, but it bends the light that passes. What is behind it moves aside, \
         shows up twice, or spreads into a ring. Drag the hole across the galaxy."
    }

    fn step(&mut self) {
        self.step += 1;
        if self.drifts {
            // Slowly to the right, and in again from the left.
            self.at[0] += 0.0006;
            if self.at[0] > WIDE + 0.15 {
                self.at[0] = -WIDE - 0.15;
            }
        }
    }

    fn step_size(&self) -> f64 {
        STEP
    }

    fn step_number(&self) -> u64 {
        self.step
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(Self { shown: None, ..self.clone() })
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        // Light that passes three times as far out as the dark disc is wide.
        let aside = 3.0 * edge_of_light(HOLE);
        bend(HOLE, aside)
            .and_then(|_| {
                // The same turn, by following the light to a far place and back.
                let far = 4000.0 * aside;
                let mut p = fs_curved::Path::flash(HOLE, v3(-far, aside, 0.0), V3::X);
                p.advance(2.0 * far / fs_core::constants::NATURE.c);
                let w = p.w();
                check_bend(HOLE, aside, atan2(-w.y, w.x).rem_euclid(TAU))
            })
            .into_iter()
            .collect()
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Distance, in radii of the hole", self.far, ""),
            ("Width of the dark disc", 2.0 * self.dark() * 360.0 / TAU, "°"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn observer(&self) -> &str {
        "You, hovering"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(Self::spot(self.stands())), "Drag the hole in front of the galaxy"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(-HALF, HALF);
        let inside = p.within(room);
        let key = [self.at[0], self.at[1], self.far];
        if self.shown.as_ref().is_none_or(|(k, _)| *k != key) {
            self.shown = Some((key, self.dots()));
        }
        let dots = self.shown.as_ref().expect("just made").1.clone();
        self.picture.show(&inside, room, DOTS, dots);
        let at = p.at(Self::spot(self.stands()));
        let wide = (self.dark() * HALF.x / WIDE * camera.scale) as f32;
        if self.hand.held.is_some() {
            inside.circle_stroke(at, wide, Stroke::new(1.4, CHALK));
        }
        let foot = room.left_bottom() + Vec2::new(10.0, -8.0);
        words(&inside, foot, Align2::LEFT_BOTTOM, "The sky is made up. Its bending is not.", CHALK);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal(|ui| {
            slide(
                ui,
                Icon::Telescope,
                "Your distance, in radii of the hole",
                &mut self.far,
                8.0..=100.0,
                "radii",
            )
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let finger = [touch.at.x * WIDE / HALF.x, touch.at.y * WIDE / HALF.x];
        match touch.phase {
            Phase::Down => {
                let off = touch.at - Self::spot(self.at);
                let on = off.length() < self.dark() * HALF.x / WIDE + 0.5 + touch.reach;
                self.hand.down(on.then_some([self.at[0] - finger[0], self.at[1] - finger[1]]))
            }
            Phase::Move => {
                let gap = self.hand.held?;
                self.at = [finger[0] + gap[0], finger[1] + gap[1]];
                self.at[0] = self.at[0].clamp(-WIDE, WIDE);
                self.at[1] = self.at[1].clamp(-0.33, 0.33);
                self.drifts = false;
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
    fn far_from_the_hole_the_sky_stays_and_behind_it_there_is_a_ring() {
        let lab = Behind {
            far: 100.0,
            at: [0.0; 2],
            drifts: false,
            step: 0,
            shown: None,
            picture: Slide::default(),
            hand: Hand::default(),
        };
        let table = lab.table(1.35);
        let last = table[TABLE].unwrap();
        assert!((last - 1.35).abs() < 0.03, "{last}");
        // Light from right behind it comes from all round: √(2r_s/D), or so.
        let ring = table.iter().position(|b| b.is_some_and(|b| b > 0.0)).unwrap();
        let ring = 1.35 * ring as f64 / TABLE as f64;
        assert!((ring / (2.0_f64 / 100.0).sqrt() - 1.0).abs() < 0.12, "{ring}");
    }
}
