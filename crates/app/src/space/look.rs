//! What has edges or wheels, and what is left after a crash, as it is drawn.

use super::SpaceLab;
use crate::camera3::Camera3;
use crate::fields::picture::{Picture, blend};
use eframe::egui::Color32;
use fs_core::V3;
use fs_core::math::{TAU, cos, sin};
use fs_space::{Body, Event, Faces, Kind, Shape, UPRIGHT};

const GLASS: Color32 = Color32::from_rgb(0x4A, 0x5B, 0x68);
const TYRE: Color32 = Color32::from_rgb(0x2E, 0x33, 0x36);

/// A box or a vehicle, as it lies on the body that it belongs to.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    half: V3,
    /// Where its front wheel touches the ground, if it has any.
    wheels: Option<V3>,
    pub at: V3,
    lies: Faces,
    ink: Color32,
}

impl Part {
    pub fn of(body: &Body, ink: Color32) -> Self {
        let wheels = if let Shape::Car { wheels, .. } = body.shape { Some(wheels) } else { None };
        let half = body.shape.half().unwrap_or(V3::splat(body.radius));
        Self { half, wheels, at: V3::ZERO, lies: UPRIGHT, ink }
    }
}

fn out_of(f: &Faces, v: V3) -> V3 {
    f[0] * v.x + f[1] * v.y + f[0].cross(f[1]) * v.z
}

fn into(f: &Faces, v: V3) -> V3 {
    V3::new(v.dot(f[0]), v.dot(f[1]), v.dot(f[0].cross(f[1])))
}

/// The same axes, turned by so many radians about a line.
pub fn turned(f: Faces, by: V3) -> Faces {
    let angle = by.length();
    if angle == 0.0 {
        return f;
    }
    let axis = by / angle;
    let [x, y] =
        f.map(|v| v * cos(angle) + axis.cross(v) * sin(angle) + axis * (axis.dot(v) * (1.0 - cos(angle))));
    let x = x.normalize_or(V3::X);
    [x, (y - x * x.dot(y)).normalize_or(V3::Y)]
}

pub fn cube(p: &mut Picture, middle: V3, [x, y, z]: [V3; 3], colour: Color32, back: V3) {
    for (a, b, c) in [(x, y, z), (y, z, x), (z, x, y)] {
        for side in [-1.0, 1.0] {
            // Only what faces the eye.
            if c.dot(back) * side > 0.0 {
                let at = middle + c * side;
                p.face(&[at + a + b, at - a + b, at - a - b, at + a - b], colour);
            }
        }
    }
}

impl SpaceLab {
    /// How it lies at the moment that is shown.
    pub fn lying(&self, i: usize) -> Faces {
        let late = (1.0 - self.found.at.unwrap_or(self.part)) * self.world.step_size();
        turned(self.world.lies()[i], self.world.turning(i) * -late)
    }

    /// How a new thing stands on what pulls it, or upright if that is far.
    pub fn upright(&self, main: Option<usize>, at: V3) -> Faces {
        let Some(i) = main.filter(|&i| self.world.body(i).solid()) else { return UPRIGHT };
        let (high, up) = self.world.over(i, at, 1.0);
        if self.is_ground(i) || high > 0.5 * self.world.body(i).radius {
            return UPRIGHT;
        }
        let x = (V3::X - up * up.x).normalize_or(V3::Z.cross(up).normalize_or(V3::X));
        [x, up]
    }

    /// Metres from its middle to the lowest corner, for something with edges.
    pub fn lowest(&self, i: usize, up: V3) -> f64 {
        let (body, f) = (self.world.body(i), self.world.lies()[i]);
        let down = into(&f, up).abs();
        let half = match body.shape {
            Shape::Car { half, wheels } => half.max(wheels),
            _ => body.shape.half().unwrap_or(V3::splat(body.radius)),
        };
        half.dot(down)
    }

    /// Things that crashed and locked in the last step go on as one, and keep their
    /// looks. They lay like this before it.
    pub fn lock_up(&mut self, known: usize, lies: &[Faces]) {
        let new: Vec<(usize, usize)> = self.world.events()[known.min(self.world.events().len())..]
            .iter()
            .filter_map(|e| if let Event::One { kept, gone, .. } = e { Some((*kept, *gone)) } else { None })
            .collect();
        for (kept, gone) in new {
            let knots = &self.world.track().knots;
            let Some(k) = knots.iter().position(|k| k.bodies.is_some()) else { continue };
            if self.world.body(kept).kind != Kind::Car || self.world.was(gone).kind != Kind::Car || k == 0 {
                continue;
            }
            let then = &knots[k - 1];
            let middle = knots[k].all[kept][0];
            let mut all = vec![];
            for i in [kept, gone] {
                let ink = super::colour(&self.things[i].name, self.world.was(i));
                let own = std::mem::take(&mut self.things[i].wreck);
                let own = if own.is_empty() { vec![Part::of(self.world.was(i), ink)] } else { own };
                for part in own {
                    let at = then.all[i][0] + out_of(&lies[i], part.at) - middle;
                    let to = |v: V3| into(&lies[kept], out_of(&lies[i], v));
                    all.push(Part { at: into(&lies[kept], at), lies: part.lies.map(to), ..part });
                }
            }
            self.things[kept].wreck = all;
        }
    }

    pub fn draw_part(&self, p: &mut Picture, camera: &Camera3, i: usize, at: V3, part: &Part, depth: f64) {
        let whole = self.lying(i);
        let f = part.lies.map(|v| out_of(&whole, v));
        let (x, y, z) = (f[0], f[1], f[0].cross(f[1]));
        // Never too small to see.
        let big = (15.0 / camera.points(depth) / part.half.max_element()).max(1.0);
        let back = camera.back();
        let middle = at + out_of(&whole, part.at) * big;
        let h = part.half * big;
        let Some(wheels) = part.wheels.map(|w| w * big) else {
            cube(p, middle, [x * h.x, y * h.y, z * h.z], part.ink, back);
            // Boards.
            p.near = 0.01 * h.length();
            let dark = blend(part.ink, Color32::BLACK, 0.35);
            for (a, b, c) in
                [(x * h.x, y * h.y, z * h.z), (y * h.y, z * h.z, x * h.x), (z * h.z, x * h.x, y * h.y)]
            {
                let side = if c.dot(back) > 0.0 { c } else { -c };
                if c.dot(back).abs() > 1e-6 * c.length() {
                    let m = middle + side;
                    p.path(&[m + a + b, m - a + b, m - a - b, m + a - b, m + a + b], 1.2, dark);
                    // A bar has none across it.
                    if a.length().max(b.length()) < 4.0 * a.length().min(b.length()) {
                        p.path(&[m + a + b, m - a - b], 1.2, dark);
                    }
                }
            }
            p.near = 0.0;
            return;
        };
        // A lower body, a cabin on it, and four wheels.
        let truck = part.half.y > 0.7;
        let cube_at = |p: &mut Picture, ahead: f64, up: f64, half: [f64; 3], ink: Color32| {
            let half = [x * (h.x * half[0]), y * (h.y * half[1]), z * (h.z * half[2])];
            cube(p, middle + x * (h.x * ahead) + y * (h.y * up), half, ink, back);
        };
        p.near = 0.0;
        if truck {
            cube_at(p, -0.22, 0.0, [0.78, 1.0, 1.0], blend(part.ink, Color32::WHITE, 0.55));
            p.near = 0.1 * h.x;
            cube_at(p, 0.8, -0.2, [0.2, 0.8, 0.92], part.ink);
        } else {
            cube_at(p, 0.0, -0.45, [1.0, 0.55, 1.0], part.ink);
            p.near = 0.3 * h.x;
            cube_at(p, -0.1, 0.55, [0.5, 0.45, 0.85], GLASS);
        }
        p.near = 0.05 * h.x;
        // As large as leaves its foot where it is.
        let r = 0.55 * (wheels.y - h.y) + 0.18 * h.y;
        for (ahead, aside) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let hub = middle + x * (ahead * wheels.x) - y * (wheels.y - r) + z * (aside * wheels.z);
            let rim: Vec<V3> = (0..14)
                .map(|k| TAU * f64::from(k) / 14.0)
                .map(|t| hub + (x * cos(t) + y * sin(t)) * r + z * (0.1 * aside * r))
                .collect();
            p.face(&rim, TYRE);
        }
        p.near = 0.0;
    }

    /// A wheel with spokes, so that one sees it turn.
    pub fn draw_wheel(&self, p: &mut Picture, i: usize, at: V3, size: f64, ink: Color32) {
        let late = (1.0 - self.found.at.unwrap_or(self.part)) * self.world.step_size();
        let [x, y] = turned(self.things[i].frame, self.world.turning(i) * -late);
        let z = x.cross(y);
        let ring = |r: f64, aside: f64| -> Vec<V3> {
            let one = |k: i32| {
                let t = TAU * f64::from(k) / 32.0;
                at + (x * cos(t) + y * sin(t)) * (r * size) + z * (aside * size)
            };
            (0..=32).map(one).collect()
        };
        let (near, far) = (ring(1.0, 0.35), ring(1.0, -0.35));
        for k in 0..32 {
            p.face(&[near[k], near[k + 1], far[k + 1], far[k]], ink);
        }
        for side in [0.35, -0.35] {
            p.path(&ring(0.97, side), 3.0, blend(ink, Color32::BLACK, 0.3));
            for k in 0..6 {
                let t = TAU * f64::from(k) / 6.0;
                let end = at + (x * cos(t) + y * sin(t)) * (0.95 * size) + z * (side * size);
                p.path(
                    &[at + z * (side * size), end],
                    2.2,
                    blend(ink, Color32::WHITE, if k == 0 { 0.8 } else { 0.25 }),
                );
            }
        }
    }

    /// A beam with wings of solar cells, far larger than it is.
    pub fn draw_station(&self, p: &mut Picture, at: V3, size: f64, ink: Color32) {
        let along = V3::X * size;
        let (up, aside) = (V3::Y * size, V3::Z * size);
        p.near = 3.0 * size;
        let blue = Color32::from_rgb(0x35, 0x5C, 0xA8);
        for x in [-1.25, -0.8, 0.8, 1.25] {
            let m = at + along * x;
            let (a, b) = (along * 0.17, up * 0.8 + aside * 0.5);
            p.face(&[m + a + b, m - a + b, m - a - b, m + a - b], blue);
        }
        p.path(&[at - along * 1.45, at + along * 1.45], 2.5, blend(ink, Color32::BLACK, 0.35));
        p.near = 4.0 * size;
        p.ball(at, 0.3 * size, ink, 0.0);
        p.near = 0.0;
    }
}
