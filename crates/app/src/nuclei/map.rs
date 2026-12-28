//! The map of all nuclei: protons upwards, neutrons to the right.

use super::lasting;
use crate::modern::SUN;
use crate::optics::{CHALK, FAINT, words};
use eframe::egui::{
    Align2, Color32, CornerRadius, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2,
};
use fs_nuclei::{Nuclide, nuclide, nuclides};

/// A part of the map: neutrons and protons at the lower left corner, and how many
/// of each are in view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub from: [f64; 2],
    pub size: [f64; 2],
}

pub const ALL: Part = Part { from: [-6.0, -5.0], size: [186.0, 128.0] };

impl Part {
    pub fn cell(&self, onto: Rect, n: f64, z: f64) -> Rect {
        let at = |n: f64, z: f64| {
            let x = (n - self.from[0]) / self.size[0];
            let y = (z - self.from[1]) / self.size[1];
            onto.left_bottom() + Vec2::new(x as f32 * onto.width(), -y as f32 * onto.height())
        };
        Rect::from_two_pos(at(n, z), at(n + 1.0, z + 1.0))
    }

    /// The nucleus drawn at this place, or the nearest one.
    pub fn at(&self, onto: Rect, at: Pos2) -> Option<&'static Nuclide> {
        let part = (at - onto.left_bottom()) / onto.size();
        let n = self.from[0] + f64::from(part.x) * self.size[0] - 0.5;
        let z = self.from[1] - f64::from(part.y) * self.size[1] - 0.5;
        let off = |x: &Nuclide| {
            let (a, b) = (f64::from(x.n()) - n, f64::from(x.z) - z);
            a * a + b * b
        };
        let best = nuclides().iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
        (off(best) < 20.0).then_some(best)
    }
}

/// Draw it. `now` is marked, and `past` is a trail.
pub fn draw(painter: &Painter, onto: Rect, part: &Part, now: Option<&Nuclide>, past: &[(u32, u32)]) {
    painter.rect(
        onto,
        6.0,
        Color32::from_rgb(0x14, 0x1B, 0x1E),
        Stroke::new(1.4, FAINT),
        StrokeKind::Outside,
    );
    let inside = painter.with_clip_rect(onto.intersect(painter.clip_rect()));
    let mut mesh = Mesh::default();
    let side = onto.width() / part.size[0] as f32;
    let gap = if side > 5.0 { 0.05 * side } else { 0.0 };
    let mut named = vec![];
    for n in nuclides() {
        let cell = part.cell(onto, f64::from(n.n()), f64::from(n.z));
        if onto.intersects(cell) {
            mesh.add_colored_rect(cell.shrink(gap), lasting(n.half_life));
            if side > 17.0 {
                named.push((cell, n));
            }
        }
    }
    inside.add(Shape::mesh(mesh));
    for (cell, n) in named {
        let size = (0.36 * side).min(15.0);
        inside.text(
            cell.center(),
            Align2::CENTER_CENTER,
            n.what.symbol,
            FontId::proportional(size),
            Color32::BLACK,
        );
    }
    let middle = |&(z, a): &(u32, u32)| part.cell(onto, f64::from(a - z), f64::from(z)).center();
    let trail: Vec<Pos2> = past.iter().map(middle).collect();
    if trail.len() > 1 {
        for pair in trail.windows(2) {
            inside.arrow(pair[0], pair[1] - pair[0], Stroke::new(2.2, Color32::from_rgb(0x1D, 0x4E, 0xD8)));
        }
    }
    if let Some(n) = now {
        let cell = part.cell(onto, f64::from(n.n()), f64::from(n.z));
        let ring = cell.expand((5.0 - 0.2 * side).max(1.0));
        inside.rect(
            ring,
            CornerRadius::same(3),
            Color32::TRANSPARENT,
            Stroke::new(2.6, SUN),
            StrokeKind::Outside,
        );
    }
    if part.size[0] > 100.0 {
        // Names of a few, to find one's way.
        for (z, a, name, down) in [
            (8, 16, "Oxygen", 13.0),
            (26, 56, "Iron", 26.0),
            (50, 120, "Tin", 30.0),
            (82, 208, "Lead", 20.0),
            (92, 238, "Uranium", 13.0),
        ] {
            let n = nuclide(z, a).expect("on the map");
            let at = part.cell(onto, f64::from(n.n()), f64::from(z)).center();
            words(&inside, at + Vec2::new(10.0, down - 2.0), Align2::LEFT_TOP, name, CHALK);
            inside.line_segment([at, at + Vec2::new(9.0, down)], Stroke::new(1.0, CHALK));
        }
    }
    let foot = onto.right_bottom() - Vec2::new(6.0, 4.0);
    words(&inside, foot, Align2::RIGHT_BOTTOM, "more neutrons →", FAINT);
    words(&inside, onto.left_top() + Vec2::new(6.0, 4.0), Align2::LEFT_TOP, "↑ more protons", FAINT);
}
