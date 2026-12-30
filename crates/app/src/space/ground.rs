//! The ground of a scene on Earth, and what stands on it. Only the ground pushes
//! back: the rest shows where things are.

use super::SpaceLab;
use super::setups::{Ground, Props};
use crate::camera3::Camera3;
use crate::fields::picture::{Picture, blend};
use crate::icons::Icon;
use crate::theme;
use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke};
use fs_core::constants::EARTH_RADIUS;
use fs_core::math::{TAU, cos, log10_floor, pow, sin};
use fs_core::{V3, v3};
use fs_space::Hold;

const GRASS: Color32 = Color32::from_rgb(0xDC, 0xE8, 0xD2);
const ROAD: Color32 = Color32::from_rgb(0x8E, 0x94, 0x96);
const SEATS: Color32 = Color32::from_rgb(0xB9, 0xC6, 0xD6);
const WOOD: Color32 = Color32::from_rgb(0xC9, 0xA9, 0x7C);

/// How far the ground has curved away at this distance.
fn lower(r: f64) -> f64 {
    -0.5 * r * r / EARTH_RADIUS
}

fn cube(p: &mut Picture, middle: V3, [x, y, z]: [V3; 3], colour: Color32, back: V3) {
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

/// The ground lies under everything, so it is painted first.
pub fn draw(ground: &Ground, painter: &Painter, rect: Rect, camera: &Camera3, from: V3) {
    let middle = camera.centre + from;
    let seen = camera.distance * camera.lens;
    if camera.flat && ground.upright {
        // From the side it is an edge.
        let Some((q, _)) = camera.to_screen(v3(middle.x, 0.0, 0.0) - from) else { return };
        let y = (rect.top() + q[1] as f32).clamp(rect.top(), rect.bottom());
        painter.rect_filled(Rect::from_min_max(Pos2::new(rect.left(), y), rect.max), 0.0, GRASS);
        let edge = Stroke::new(2.0, blend(GRASS, theme::INK, 0.5));
        painter.hline(rect.x_range(), y, edge);
        return;
    }
    if camera.flat {
        painter.rect_filled(rect, 0.0, GRASS);
    }
    let mut p = Picture::new(camera, rect);
    // Squares of 1, 2 or 5 with zeros.
    let ten = pow(10.0, f64::from(log10_floor(seen / 5.0)));
    let square = [1.0, 2.0, 5.0].map(|k| k * ten).into_iter().rfind(|&s| s <= seen / 5.0).unwrap_or(ten);
    let start = v3((middle.x / square).round() * square, 0.0, (middle.z / square).round() * square);
    let at = |i: i32, k: i32| {
        let r = start + v3(f64::from(i) * square, 0.0, f64::from(k) * square);
        r + V3::Y * lower(r.length()) - from
    };
    let pale = blend(GRASS, Color32::WHITE, 0.35);
    const WIDE: i32 = 22;
    for i in -WIDE..WIDE {
        for k in -WIDE..WIDE {
            let corners = [at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)];
            let odd = ((start.x / square).round() + (start.z / square).round()) as i64 + i64::from(i + k);
            p.face(&corners, if odd.rem_euclid(2) == 0 { GRASS } else { pale });
        }
    }
    p.paint(painter);
    if let Props::Bend(far) = ground.props {
        let mut p = Picture::new(camera, rect);
        let half = 6.0f64.max(seen * 0.012);
        let edge = |turn: f64, r: f64| v3(r * cos(turn), lower(r) + 0.02, r * sin(turn)) - from;
        for i in 0..180 {
            let (a, b) = (TAU * f64::from(i) / 180.0, TAU * f64::from(i + 1) / 180.0);
            let corners =
                [edge(a, far - half), edge(b, far - half), edge(b, far + half), edge(a, far + half)];
            p.face(&corners, ROAD);
        }
        p.paint(painter);
    }
}

impl SpaceLab {
    /// What stands around, between the things.
    pub fn draw_props(&self, ground: &Ground, p: &mut Picture, camera: &Camera3, from: V3) {
        let (back, dark) = (camera.back(), theme::SOFT_INK);
        match ground.props {
            Props::Stands(spectator) => {
                // Steps that lead up to the one who waits.
                let (steps, wide) = (9, 2.2);
                for i in 0..steps {
                    let high = (spectator.y - 1.2) * f64::from(i + 1) / f64::from(steps);
                    let x = spectator.x + wide * f64::from(i + 1 - steps);
                    let half = [V3::X * (0.5 * wide), V3::Y * (0.5 * high), V3::Z * 9.0];
                    cube(p, v3(x, 0.5 * high, 0.0) - from, half, SEATS, back);
                }
                p.near = 10.0;
                p.icon(spectator - from, 2.6, Icon::Person, 0.0);
                let left = v3(-4.0, spectator.y, 0.0);
                for i in 0..28 {
                    let x = |k: f64| left + V3::X * ((spectator.x + 2.0) * k / 28.0);
                    let i = f64::from(i);
                    p.path(&[x(i) - from, x(i + 0.5) - from], 1.2, dark);
                }
                p.words(left - from, 9.0, "10 m higher", dark);
                p.near = 0.0;
            }
            Props::Ceiling => {
                for j in self.world.joints() {
                    let hang = self.world.place(j.b).at + j.hook - from;
                    let half = [V3::X * 0.45, V3::Y * 0.04, V3::Z * 0.2];
                    cube(p, hang + V3::Y * 0.04, half, WOOD, back);
                    let Hold::String { length, .. } = j.hold else { continue };
                    for i in 0..10 {
                        let y = |k: f64| hang - V3::Y * (1.15 * length * k / 10.0);
                        p.path(&[y(f64::from(i)), y(f64::from(i) + 0.5)], 1.0, dark);
                    }
                }
            }
            Props::Bend(_) => {}
        }
    }

    /// Strings, from their hooks to the middle of what hangs on them.
    pub fn draw_strings(&self, p: &mut Picture, from: V3) {
        for j in self.world.joints() {
            let (Hold::String { length, .. }, Some((_, at))) = (j.hold, self.seen(j.a)) else { continue };
            let hook = self.world.place(j.b).at + j.hook;
            let long = (at - hook).length();
            // A slack one hangs through.
            let sag = (length * length - long * long).max(0.0).sqrt() * 0.4;
            let point = |k: i32| {
                let t = f64::from(k) / 12.0;
                hook + (at - hook) * t - V3::Y * (4.0 * sag * t * (1.0 - t)) - from
            };
            let line: Vec<V3> = (0..=12).map(point).collect();
            p.path(&line, 2.0, theme::INK);
        }
    }

    /// A car, large enough to see.
    pub fn draw_car(&self, p: &mut Picture, camera: &Camera3, i: usize, at: V3, depth: f64) {
        let least = 30.0 / camera.points(depth);
        let long = 4.4f64.max(least);
        let v = self.world.velocities()[i];
        let ahead = v3(v.x, 0.0, v.z).normalize_or(V3::X);
        let (aside, back) = (ahead.cross(V3::Y), camera.back());
        let ground = at - V3::Y * 0.45;
        let red = Color32::from_rgb(0xD9, 0x4F, 0x3D);
        p.near = long;
        let body = [ahead * (0.5 * long), V3::Y * (0.11 * long), aside * (0.21 * long)];
        cube(p, ground + V3::Y * (0.17 * long), body, red, back);
        p.near = 2.0 * long;
        let cabin = [ahead * (0.24 * long), V3::Y * (0.07 * long), aside * (0.18 * long)];
        let glass = Color32::from_rgb(0x4A, 0x5B, 0x68);
        cube(p, ground + V3::Y * (0.35 * long) - ahead * (0.05 * long), cabin, glass, back);
        p.near = 0.0;
    }
}
