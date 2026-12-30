//! Collects flat pieces of a scene in three dimensions and paints them from the
//! farthest to the nearest.

use crate::camera3::Camera3;
use crate::icons::Icon;
use crate::theme;
use eframe::egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use fs_core::V3;
use fs_core::math::{TAU, cos, sin};

enum Part {
    Path(Vec<Pos2>, Stroke),
    Face(Vec<Pos2>, Color32),
    Ball {
        at: Pos2,
        radius: f32,
        fill: Color32,
        sign: f64,
    },
    Tiles(Mesh),
    Disc(Pos2, f32, Color32),
    /// A small picture, and how brightly it glows.
    Icon(Pos2, f32, Icon, f32),
}

pub struct Picture<'a> {
    camera: &'a Camera3,
    rect: Rect,
    /// Lines and balls that lie on a surface count as this much nearer than they
    /// are, so that the pieces of the surface do not hide them.
    pub near: f64,
    parts: Vec<(f64, Part)>,
    words: Vec<(Pos2, String, Color32)>,
}

/// Between two colours, from 0 to 1.
pub fn blend(a: Color32, b: Color32, t: f64) -> Color32 {
    let t = t.clamp(0.0, 1.0) as f32;
    let mix = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

/// Blue for less than nothing, red for more. `x` runs from -1 to 1.
pub fn warmth(x: f64) -> Color32 {
    let plain = Color32::from_rgb(0xE9, 0xEC, 0xE8);
    let end = if x > 0.0 { RED } else { BLUE };
    blend(plain, end, x.abs())
}

pub const RED: Color32 = Color32::from_rgb(0xE2, 0x57, 0x4C);
pub const BLUE: Color32 = Color32::from_rgb(0x3C, 0x7D, 0xD9);

impl<'a> Picture<'a> {
    pub fn new(camera: &'a Camera3, rect: Rect) -> Self {
        Self { camera, rect, near: 0.0, parts: vec![], words: vec![] }
    }

    fn place(&self, r: V3) -> Option<(Pos2, f64)> {
        let ([x, y], depth) = self.camera.to_screen(r)?;
        (x.abs() < 1e5 && y.abs() < 1e5).then(|| (self.rect.min + Vec2::new(x as f32, y as f32), depth))
    }

    /// Far things pale towards the paper.
    fn faded(&self, colour: Color32, depth: f64) -> Color32 {
        let x = (depth / self.camera.distance - 0.8) * 0.9;
        blend(colour, theme::ink(theme::PAPER), x.clamp(0.0, 0.72))
    }

    /// Follow a line through space. It is cut up so that it can pass in front of
    /// one thing and behind another.
    pub fn path(&mut self, points: &[V3], width: f32, colour: Color32) {
        let mut from = 0;
        while from + 1 < points.len() {
            let to = (from + 4).min(points.len() - 1);
            let part: Vec<_> = points[from..=to].iter().filter_map(|&r| self.place(r)).collect();
            if part.len() > 1 {
                let depth = part.iter().map(|p| p.1).sum::<f64>() / part.len() as f64;
                let stroke = Stroke::new(width, self.faded(colour, depth));
                self.parts
                    .push((depth - self.near, Part::Path(part.into_iter().map(|p| p.0).collect(), stroke)));
            }
            from = to;
        }
    }

    /// An arrowhead at `at`, `size` points long, along `way`.
    pub fn head(&mut self, at: V3, way: V3, size: f32, colour: Color32) {
        let step = way.normalize_or_zero() * (self.camera.distance * 1e-3);
        let (Some((p, depth)), Some((q, _))) = (self.place(at), self.place(at + step)) else { return };
        let on_screen = q - p;
        // Seen end on, an arrow has no direction on the screen.
        let full = (step.length() * self.camera.points(depth)) as f32;
        if on_screen.length() < 0.2 * full || full == 0.0 {
            return;
        }
        let d = on_screen.normalized() * size;
        let side = d.rot90() * 0.42;
        let points = vec![p + d * 0.6, p - d * 0.4 + side, p - d * 0.4 - side];
        self.parts.push((depth * 0.999 - self.near, Part::Face(points, self.faded(colour, depth))));
    }

    pub fn arrow(&mut self, from: V3, to: V3, width: f32, colour: Color32) {
        self.path(&[from, to], width, colour);
        self.head(to, to - from, width * 4.5, colour);
    }

    pub fn circle(&mut self, centre: V3, a: V3, b: V3, width: f32, colour: Color32) {
        let points: Vec<V3> = (0..=64)
            .map(|i| {
                let t = TAU * f64::from(i) / 64.0;
                centre + a * cos(t) + b * sin(t)
            })
            .collect();
        self.path(&points, width, colour);
    }

    /// A flat piece, lit from above. `solid` pieces pale with distance.
    pub fn face(&mut self, corners: &[V3], colour: Color32) {
        let placed: Vec<_> = corners.iter().filter_map(|&r| self.place(r)).collect();
        if placed.len() < corners.len() || corners.len() < 3 {
            return;
        }
        let depth = placed.iter().map(|p| p.1).sum::<f64>() / placed.len() as f64;
        let mut normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or_zero();
        if normal.dot(self.camera.back()) < 0.0 {
            normal = -normal;
        }
        let light = (self.camera.back() * 0.6 + V3::Y).normalize();
        let lit = blend(colour, Color32::BLACK, 0.24 * (1.0 - normal.dot(light)));
        // Corners that fall together, as at the pole of a globe, and faces seen edge
        // on would get spikes from the edge that is drawn round them.
        let mut points: Vec<Pos2> = placed.into_iter().map(|p| p.0).collect();
        points.dedup_by(|a, b| a.distance(*b) < 0.3);
        if points.len() > 2 && points[0].distance(points[points.len() - 1]) < 0.3 {
            points.pop();
        }
        let sides = |i: usize| (points[i], points[(i + 1) % points.len()]);
        let area: f32 = (0..points.len()).map(sides).map(|(a, b)| 0.5 * (a.x * b.y - a.y * b.x)).sum();
        let longest = (0..points.len()).map(sides).map(|(a, b)| a.distance(b)).fold(0.0, f32::max);
        if points.len() < 3 || area.abs() < 0.7 * longest {
            return;
        }
        self.parts.push((depth - self.near, Part::Face(points, self.faded(lit, depth))));
    }

    /// A ball with the sign of its charge on it.
    pub fn ball(&mut self, at: V3, radius: f64, fill: Color32, sign: f64) {
        if let Some((p, depth)) = self.place(at) {
            // Small things stay large enough to see and to take hold of.
            let radius = ((radius * self.camera.points(depth)) as f32).max(5.0);
            self.parts
                .push((depth - self.near, Part::Ball { at: p, radius, fill: self.faded(fill, depth), sign }));
        }
    }

    /// A round spot of one colour that always faces the eye, such as a glow.
    pub fn disc(&mut self, at: V3, radius: f64, fill: Color32) {
        if let Some((p, depth)) = self.place(at) {
            let radius = (radius * self.camera.points(depth)) as f32;
            self.parts.push((depth, Part::Disc(p, radius, fill)));
        }
    }

    /// An icon that always faces the eye, `size` metres high. `glow` runs from 0 to 1.
    pub fn icon(&mut self, at: V3, size: f64, icon: Icon, glow: f64) {
        if let Some((p, depth)) = self.place(at) {
            let size = ((size * self.camera.points(depth)) as f32).max(20.0);
            self.parts.push((depth - self.near, Part::Icon(p, size, icon, glow as f32)));
        }
    }

    /// A clear bubble: only its outline shows, whichever way it is seen.
    pub fn bubble(&mut self, at: V3, radius: f64, colour: Color32) {
        if let Some((p, depth)) = self.place(at) {
            let radius = (radius * self.camera.points(depth)) as f32;
            let ring = |r: f32| {
                let point = |i: i32| p + Vec2::angled(i as f32 / 48.0 * std::f32::consts::TAU) * r;
                (0..=48).map(point).collect()
            };
            self.parts.push((depth, Part::Face(ring(radius), colour.gamma_multiply(0.08))));
            self.parts.push((depth, Part::Path(ring(radius), Stroke::new(1.6, colour))));
        }
    }

    /// Coloured squares over the parallelogram from `corner` along `a` and `b`.
    /// `colour` is asked for each corner of each square.
    pub fn tiles(
        &mut self,
        corner: V3,
        a: V3,
        b: V3,
        n: [usize; 2],
        colour: impl Fn(usize, usize) -> Color32,
    ) {
        let mut mesh = Mesh::default();
        let middle = corner + (a + b) / 2.0;
        let Some((_, depth)) = self.place(middle) else { return };
        for j in 0..=n[1] {
            for i in 0..=n[0] {
                let r = corner + a * (i as f64 / n[0] as f64) + b * (j as f64 / n[1] as f64);
                let Some((p, _)) = self.place(r) else { return };
                mesh.colored_vertex(p, colour(i, j));
            }
        }
        let wide = n[0] as u32 + 1;
        for j in 0..n[1] as u32 {
            for i in 0..n[0] as u32 {
                let k = i + wide * j;
                mesh.add_triangle(k, k + 1, k + wide);
                mesh.add_triangle(k + 1, k + wide, k + wide + 1);
            }
        }
        self.parts.push((depth, Part::Tiles(mesh)));
    }

    /// Words beside a place, always on top. `up` moves them, in points.
    pub fn words(&mut self, at: V3, up: f32, text: impl Into<String>, colour: Color32) {
        if let Some((p, _)) = self.place(at) {
            self.words.push((p - Vec2::new(0.0, up), text.into(), colour));
        }
    }

    pub fn paint(mut self, painter: &Painter) {
        self.parts.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, part) in self.parts {
            match part {
                Part::Path(points, stroke) => {
                    painter.add(Shape::line(points, stroke));
                }
                Part::Face(points, colour) => {
                    // A hair of edge closes the seams between neighbours.
                    let edge = Stroke::new(if colour.a() == 255 { 0.6 } else { 0.0 }, colour);
                    painter.add(Shape::convex_polygon(points, colour, edge));
                }
                Part::Tiles(mesh) => {
                    painter.add(Shape::mesh(mesh));
                }
                Part::Disc(at, radius, fill) => {
                    painter.circle_filled(at, radius, fill);
                }
                Part::Icon(at, size, icon, glow) => {
                    for i in 1..=5u8 {
                        let r = size * (0.35 + 0.28 * f32::from(i) * glow);
                        let light = Color32::from_rgb(0xFF, 0xC8, 0x2E).gamma_multiply(0.16 * glow);
                        painter.circle_filled(at, r, light);
                    }
                    let fill = blend(theme::CARD, Color32::from_rgb(0xFF, 0xD5, 0x3D), f64::from(glow));
                    let rect = Rect::from_center_size(at, Vec2::splat(size));
                    if icon == Icon::Bulb {
                        painter.circle_filled(at - Vec2::new(0.0, size * 0.1), size * 0.27, fill);
                    }
                    icon.paint(painter, rect, theme::INK, fill);
                }
                Part::Ball { at, radius, fill, sign } => {
                    let edge = blend(fill, Color32::BLACK, 0.35);
                    painter.circle(at, radius, fill, Stroke::new(1.2, edge));
                    let shine = Vec2::splat(-0.32 * radius);
                    painter.circle_filled(at + shine, radius * 0.3, blend(fill, Color32::WHITE, 0.45));
                    let (arm, stroke) = (radius * 0.5, Stroke::new((radius * 0.17).max(1.4), Color32::WHITE));
                    if sign != 0.0 {
                        painter.line_segment([at - Vec2::X * arm, at + Vec2::X * arm], stroke);
                    }
                    if sign > 0.0 {
                        painter.line_segment([at - Vec2::Y * arm, at + Vec2::Y * arm], stroke);
                    }
                }
            }
        }
        for (at, text, colour) in self.words {
            let laid = painter.layout_no_wrap(text, FontId::proportional(13.0), colour);
            let spot = Align2::CENTER_CENTER.anchor_size(at, laid.size());
            let spot = crate::lab::kept_in(spot, painter.clip_rect().shrink(10.0), at);
            painter.rect_filled(spot.expand2(Vec2::new(6.0, 2.0)), 6.0, theme::CARD.gamma_multiply(0.88));
            painter.galley(spot.min, laid, colour);
        }
    }
}
