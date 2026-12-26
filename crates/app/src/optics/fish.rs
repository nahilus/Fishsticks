//! A fish under water, which is not where it seems to be.

use super::{CHALK, Paper, boxed, dashes, eye, light, words};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::theme;
use eframe::egui::{Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::math::{TAU, atan2, cross_z};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_bench};
use fs_optics::bench::angle_to;
use fs_optics::{AIR, Bench, Colour, Fans, GLASSES, Kind, Polar, Thing, Trace};

const ROOM: [f64; 2] = [1.2, 0.75];
const TICK: f64 = 1e-11;
const GREEN: f64 = 550e-9;
/// Rays this far apart, in radians, reach the two rims of a pupil.
const PUPIL: f64 = 0.003;
/// A spear this close to the middle of the fish hits it.
const BODY: f64 = 0.06;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    Eye,
    Fish,
    Aim,
}

#[derive(Clone)]
pub struct Fish {
    eye: V3,
    fish: V3,
    aim: V3,
    water: bool,
    bench: Bench,
    trace: Trace,
    step: u64,
    held: Option<Held>,
    fresh: bool,
}

pub fn fish() -> Box<dyn Lab> {
    boxed(Fish::new())
}

impl Fish {
    fn new() -> Self {
        let mut lab = Self {
            eye: v3(-0.75, 0.42, 0.0),
            fish: v3(0.5, -0.5, 0.0),
            aim: V3::ZERO,
            water: true,
            bench: Bench::new(2.0, vec![]),
            trace: Trace::default(),
            step: 0,
            held: None,
            fresh: false,
        };
        lab.follow();
        lab.aim = lab.seems();
        lab
    }

    /// Where light from the fish must leave the water to reach the eye.
    fn crossing(&self) -> V3 {
        let n = if self.water { GLASSES[1].index(GREEN) } else { AIR };
        let sine = |at: V3, from: V3| (from.x - at.x) / (from - at).length();
        let (mut a, mut b) = (self.eye.x.min(self.fish.x), self.eye.x.max(self.fish.x));
        for _ in 0..60 {
            let at = v3((a + b) / 2.0, 0.0, 0.0);
            if AIR * sine(at, self.eye) + n * sine(at, self.fish) > 0.0 { a = at.x } else { b = at.x }
        }
        v3((a + b) / 2.0, 0.0, 0.0)
    }

    /// Send light from the fish to the eye.
    fn follow(&mut self) {
        let way = self.crossing() - self.fish;
        let fan = Fans::Spread { half: PUPIL, count: 3 };
        let lamp = Kind::Lamp { colour: Colour::One(GREEN), polar: Polar::Mixed, fan };
        let mut things = vec![];
        if self.water {
            things.push(Thing::new(Kind::Block { size: [40.0, 10.0], glass: GLASSES[1] }, 0.0, -5.0));
        }
        things.push(Thing::new(lamp, self.fish.x, self.fish.y).turned(atan2(way.y, way.x)));
        self.bench = Bench::new(2.0, things);
        self.trace = self.bench.trace();
    }

    /// Where the light that reaches the eye seems to come from.
    fn seems(&self) -> V3 {
        let depth = usize::from(self.water);
        let mut out = self.trace.rays.iter().filter(|r| r.depth == depth && r.leaves && r.way.y > 0.0);
        let (Some(a), Some(b)) = (out.next(), out.next_back()) else { return self.fish };
        let far = cross_z(b.from - a.from, b.way) / cross_z(a.way, b.way);
        a.from + a.way * far
    }

    /// How far a spear from the eye through the aim passes from the fish.
    fn misses(&self) -> f64 {
        let way = (self.aim - self.eye).normalize_or_zero();
        cross_z(way, self.fish - self.eye).abs()
    }

    fn draw_fish(p: &Paper, painter: &Painter, at: V3, real: bool) {
        let size = 0.115;
        let place = |x: f64, y: f64| p.at(at + v3(x, y, 0.0) * size);
        let body: Vec<Pos2> = (0..28)
            .map(|i| {
                let t = TAU * f64::from(i) / 28.0;
                place(fs_core::math::cos(t), 0.5 * fs_core::math::sin(t))
            })
            .collect();
        let tail = vec![place(0.8, 0.0), place(1.5, 0.5), place(1.35, 0.0), place(1.5, -0.5)];
        let orange = Color32::from_rgb(0xF0, 0x8A, 0x3C);
        if real {
            for points in [vec![tail[0], tail[1], tail[2]], vec![tail[0], tail[2], tail[3]], body] {
                painter.add(Shape::convex_polygon(points, orange, Stroke::NONE));
            }
            painter.circle_filled(place(-0.6, 0.12), 2.6, theme::INK);
        } else {
            let line = Stroke::new(1.6, Color32::WHITE);
            for points in [body, tail] {
                let closed: Vec<Pos2> = points.iter().chain([&points[0]]).copied().collect();
                painter.extend(Shape::dashed_line(&closed, line, 4.0, 3.0));
            }
        }
    }

    fn row(&mut self, ui: &mut Ui) -> Edit {
        for (water, label) in [(true, "Water"), (false, "Pond is empty")] {
            if ui.selectable_label(self.water == water, label).clicked() && self.water != water {
                self.water = water;
                self.follow();
                return Edit::New;
            }
        }
        Edit::None
    }
}

impl Lab for Fish {
    fn about(&self) -> &str {
        "You want to spear a fish. Its light bends as it leaves the water, so you see the fish where it is \
         not. Drag the yellow aim until you hit."
    }

    fn step(&mut self) {
        self.step += 1;
    }

    fn step_size(&self) -> f64 {
        TICK
    }

    fn step_number(&self) -> u64 {
        self.step
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_bench(&self.bench, &self.trace)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let up = self.eye - self.crossing();
        vec![
            ("Real depth", -100.0 * self.fish.y, "cm"),
            ("Depth it seems to have", -100.0 * self.seems().y, "cm"),
            ("You look down at", angle_to(up, V3::Y) * 360.0 / TAU, "° from upright"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (v3(0.0, -0.05, 0.0), 1.75)
    }

    fn speed(&self) -> f64 {
        1e-9
    }

    fn observer(&self) -> &str {
        "Lake"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(self.aim), "Drag this aim. Can you hit the fish?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let corner = v3(ROOM[0], ROOM[1], 0.0);
        let inside = p.within(p.night(-corner, corner));
        // An evening sky, so that light still shows, over the water.
        let shade = |low: f64, high: f64, inks: [Color32; 2]| {
            let mut mesh = Mesh::default();
            for (x, y, ink) in [
                (-ROOM[0], low, inks[0]),
                (ROOM[0], low, inks[0]),
                (ROOM[0], high, inks[1]),
                (-ROOM[0], high, inks[1]),
            ] {
                mesh.colored_vertex(p.at(v3(x, y, 0.0)), ink);
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            inside.add(Shape::mesh(mesh));
        };
        shade(0.0, ROOM[1], [Color32::from_rgb(0x4B, 0x5E, 0x74), Color32::from_rgb(0x1E, 0x2B, 0x3C)]);
        if self.water {
            shade(-ROOM[1], 0.0, [Color32::from_rgb(0x0B, 0x2A, 0x38), Color32::from_rgb(0x1C, 0x5C, 0x70)]);
            let ends = [p.at(v3(-ROOM[0], 0.0, 0.0)), p.at(v3(ROOM[0], 0.0, 0.0))];
            inside.line_segment(ends, Stroke::new(2.0, Color32::from_rgb(0x9F, 0xD6, 0xE4)));
        }
        let seems = self.seems();
        // Light on its way to the eye.
        let now = self.step as f64 * TICK;
        let depth = usize::from(self.water);
        let mut rays: Vec<_> =
            self.trace.rays.iter().filter(|r| r.way.y > 0.0 && r.depth <= depth).copied().collect();
        for r in &mut rays {
            if r.leaves {
                r.to = r.from + r.way * (self.eye - r.from).length();
            }
        }
        light(&p, &inside, &rays, now, |r| (r.line == 1).then_some(0.95));
        if self.water {
            let ink = Color32::WHITE.gamma_multiply(0.7);
            dashes(&inside, p.at(self.crossing()), p.at(seems), Stroke::new(1.4, ink));
        }
        Self::draw_fish(&p, &inside, self.fish, true);
        if self.water {
            Self::draw_fish(&p, &inside, seems, false);
            let at = p.at(seems) - Vec2::new(0.0, 20.0);
            words(&inside, at, Align2::CENTER_BOTTOM, "You see it here", Color32::WHITE);
        }
        // The spear flies straight.
        let way = (self.aim - self.eye).normalize_or_zero();
        let hit = self.misses() < BODY;
        let ink = if hit { Color32::from_rgb(0x7F, 0xE0, 0xA4) } else { theme::YELLOW };
        let far = if hit { (self.fish - self.eye).length() } else { 4.0 };
        dashes(&inside, p.at(self.eye), p.at(self.eye + way * far), Stroke::new(2.0, ink));
        let aim = p.at(self.aim);
        inside.circle_stroke(aim, 11.0, Stroke::new(2.0, ink));
        for way in [Vec2::X, Vec2::Y] {
            inside.line_segment([aim - way * 17.0, aim - way * 6.0], Stroke::new(2.0, ink));
            inside.line_segment([aim + way * 6.0, aim + way * 17.0], Stroke::new(2.0, ink));
        }
        let text = if hit { "Hit!" } else { "Miss" };
        words(&inside, aim + Vec2::new(0.0, 19.0), Align2::CENTER_TOP, text, ink);
        let look = p.at(self.crossing()) - p.at(self.eye);
        eye(&inside, p.at(self.eye), look);
        words(&inside, p.at(self.eye) - Vec2::new(0.0, 18.0), Align2::CENTER_BOTTOM, "You", CHALK);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| self.row(ui)).inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let near = |r: V3, more: f64| (touch.at - r).length() < touch.reach + more;
                self.held =
                    [(self.aim, 0.02, Held::Aim), (self.eye, 0.04, Held::Eye), (self.fish, 0.08, Held::Fish)]
                        .into_iter()
                        .find(|h| near(h.0, h.1))
                        .map(|h| h.2);
                self.fresh = true;
                self.held.map(|_| Edit::None)
            }
            Phase::Move => {
                let held = self.held?;
                let x = touch.at.x.clamp(-ROOM[0] + 0.1, ROOM[0] - 0.15);
                let y = touch.at.y;
                match held {
                    Held::Eye => self.eye = v3(x, y.clamp(0.12, ROOM[1] - 0.1), 0.0),
                    Held::Fish => self.fish = v3(x, y.clamp(-ROOM[1] + 0.08, -0.1), 0.0),
                    Held::Aim => self.aim = v3(x, y.clamp(-ROOM[1] + 0.03, ROOM[1] - 0.03), 0.0),
                }
                self.follow();
                Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More })
            }
            Phase::Up => self.held.take().map(|_| Edit::None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_reaches_the_eye_from_a_fish_that_seems_higher() {
        let mut lab = Fish::new();
        let ray = lab.trace.rays.iter().find(|r| r.depth == 1 && r.line == 1 && r.way.y > 0.0).unwrap();
        let past = cross_z(ray.way, lab.eye - ray.from).abs();
        assert!(past < 1e-9, "{past}");
        assert!(lab.seems().y > lab.fish.y + 0.1);
        // Aimed at what it looks like, the spear misses.
        assert!(lab.misses() > BODY);
        lab.aim = lab.fish;
        assert!(lab.misses() < BODY);
        // From right above, the depth seems n times less.
        (lab.eye, lab.fish) = (v3(0.0, 0.5, 0.0), v3(1e-9, -0.5, 0.0));
        lab.follow();
        let n = GLASSES[1].index(GREEN) / AIR;
        assert!((lab.seems().y * n + 0.5).abs() < 1e-3, "{:?}", lab.seems());
        lab.water = false;
        lab.follow();
        assert!((lab.seems() - lab.fish).length() < 1e-9);
    }
}
