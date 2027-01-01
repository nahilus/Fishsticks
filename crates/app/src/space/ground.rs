//! The ground of a scene on Earth, and what stands on it. Only the ground pushes
//! back: the rest shows where things are.

use super::SpaceLab;
use super::look::cube;
use super::setups::{Ground, Props};
use crate::camera3::Camera3;
use crate::fields::picture::{Picture, blend};
use crate::icons::Icon;
use crate::theme;
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke};
use fs_core::constants::EARTH_RADIUS;
use fs_core::math::{PI, TAU, cos, log10_floor, pow, sin};
use fs_core::{V3, v3};
use fs_space::{Hold, Shape};

const GRASS: Color32 = Color32::from_rgb(0xDC, 0xE8, 0xD2);
const ROAD: Color32 = Color32::from_rgb(0x8E, 0x94, 0x96);
const SEATS: Color32 = Color32::from_rgb(0xB9, 0xC6, 0xD6);

const MARS: Color32 = Color32::from_rgb(0xE3, 0xB9, 0x9B);

/// How high the ground is at this distance, above its lowest place in view.
fn height(shape: Shape, r: f64) -> f64 {
    let bowl = |deep: f64, wide: f64| if r < wide { 0.5 * deep * (1.0 - cos(PI * r / wide)) } else { deep };
    -0.5 * r * r / EARTH_RADIUS + if let Shape::Bowl { deep, wide } = shape { bowl(deep, wide) } else { 0.0 }
}

/// The ground lies under everything, so it is painted first.
pub fn draw(shape: Shape, ground: &Ground, painter: &Painter, rect: Rect, camera: &Camera3, from: V3) {
    let lower = |r: f64| height(shape, r);
    let earth = if ground.props == Props::Basin { MARS } else { GRASS };
    let middle = camera.centre + from;
    let seen = camera.distance * camera.lens;
    if camera.flat && ground.upright {
        // From the side it is an edge, or the cut through a bowl.
        if let Shape::Bowl { .. } = shape {
            let mut line = vec![];
            for k in 0..=160 {
                let x = middle.x + seen * 1.8 * (f64::from(k) / 80.0 - 1.0);
                let Some((q, _)) = camera.to_screen(v3(x, lower(x.abs()), 0.0) - from) else { return };
                line.push(rect.min + egui::vec2(q[0] as f32, q[1] as f32));
            }
            let mut fill = egui::Mesh::default();
            for (k, &p) in line.iter().enumerate() {
                fill.colored_vertex(p, earth);
                fill.colored_vertex(Pos2::new(p.x, rect.bottom().max(p.y)), earth);
                if k > 0 {
                    let k = 2 * k as u32;
                    fill.add_triangle(k - 2, k - 1, k);
                    fill.add_triangle(k - 1, k, k + 1);
                }
            }
            painter.add(egui::Shape::mesh(fill));
            painter.add(egui::Shape::line(line, Stroke::new(2.0, blend(earth, theme::INK, 0.5))));
            return;
        }
        let Some((q, _)) = camera.to_screen(v3(middle.x, 0.0, 0.0) - from) else { return };
        let y = (rect.top() + q[1] as f32).clamp(rect.top(), rect.bottom());
        painter.rect_filled(Rect::from_min_max(Pos2::new(rect.left(), y), rect.max), 0.0, earth);
        let edge = Stroke::new(2.0, blend(earth, theme::INK, 0.5));
        painter.hline(rect.x_range(), y, edge);
        return;
    }
    if camera.flat {
        painter.rect_filled(rect, 0.0, earth);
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
    let pale = blend(earth, Color32::WHITE, 0.35);
    const WIDE: i32 = 22;
    for i in -WIDE..WIDE {
        for k in -WIDE..WIDE {
            let corners = [at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)];
            let odd = ((start.x / square).round() + (start.z / square).round()) as i64 + i64::from(i + k);
            p.face(&corners, if odd.rem_euclid(2) == 0 { earth } else { pale });
        }
    }
    p.paint(painter);
    if ground.props == Props::Crossing {
        let mut p = Picture::new(camera, rect);
        crossing(&mut p, from);
        p.paint(painter);
    }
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

/// Two roads that cross, with a line along the middle of each.
fn crossing(p: &mut Picture, from: V3) {
    let at = |x: f64, z: f64, up: f64| v3(x, height(Shape::Ball, (x * x + z * z).sqrt()) + up, z) - from;
    let strip = |p: &mut Picture, a: [f64; 2], b: [f64; 2], up: f64, turned: bool, ink: Color32| {
        let corners = [[a[0], b[0]], [a[1], b[0]], [a[1], b[1]], [a[0], b[1]]];
        p.face(&corners.map(|[l, w]| if turned { at(w, l, up) } else { at(l, w, up) }), ink);
    };
    for turned in [false, true] {
        for k in -20..20 {
            let l = f64::from(k) * 6.0;
            p.near = 0.0;
            strip(p, [l, l + 6.0], [-4.0, 4.0], 0.01, turned, ROAD);
            if !(-1..=0).contains(&k) {
                p.near = 1.0;
                strip(p, [l + 1.5, l + 4.5], [-0.12, 0.12], 0.02, turned, Color32::WHITE);
            }
        }
    }
    p.near = 0.0;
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
                // Where the ball of the question would hang still.
                for j in self.world.joints().iter().take(self.setup.joints.len()) {
                    let hang = self.world.place(j.b).at + j.hook - from;
                    let (Hold::String { length, .. } | Hold::Rod { length, .. }) = j.hold else { continue };
                    for i in 0..10 {
                        let y = |k: f64| hang - V3::Y * (1.15 * length * k / 10.0);
                        p.path(&[y(f64::from(i)), y(f64::from(i) + 0.5)], 1.0, dark);
                    }
                }
            }
            Props::Basin => {
                // The height from which it comes.
                let far = self.setup.things[1].1.at.x;
                let y = super::examples::BASIN;
                for i in 0..24 {
                    let x = |k: f64| v3(far + 14.0 - (far + 24.0) * k / 24.0, y, 0.0);
                    p.path(&[x(f64::from(i)) - from, x(f64::from(i) + 0.5) - from], 1.2, dark);
                }
                p.words(v3(6.0, y, 0.0) - from, 9.0, "25 m above the bottom", dark);
            }
            Props::Crossing => {}
            Props::Bend(_) => {}
        }
    }
}
