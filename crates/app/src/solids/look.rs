//! How a solid looks: flat pieces of its surface, in its own axes. Patterns make
//! its spin visible.

use crate::fields::picture::blend;
use crate::theme;
use eframe::egui::{self, Color32, Pos2};
use fs_core::math::{PI, TAU, cos, sin};
use fs_core::{V3, v3};
use fs_solids::Shape;

/// What it is a picture of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Plain,
    BeachBall,
    Can,
    Domino,
    Phone,
    Wheel,
    Top,
}

pub struct Facet {
    pub ring: Vec<V3>,
    pub normal: V3,
    pub colour: Color32,
    /// The wall of a hole, which hides nothing.
    pub inside: bool,
}

const PALE: Color32 = Color32::from_rgb(0xFB, 0xFA, 0xF4);
const DARK: Color32 = Color32::from_rgb(0x2B, 0x35, 0x31);
const TIN: Color32 = Color32::from_rgb(0xC9, 0xD0, 0xCD);
const SIDES: usize = 32;

/// Colours are given in turn to what is added.
pub fn colour(look: Look, n: usize) -> Color32 {
    match look {
        Look::Domino => PALE,
        Look::Wheel => DARK,
        _ => theme::ink(theme::body("", n)),
    }
}

pub fn facets(shape: &Shape, look: Look, colour: Color32) -> Vec<Facet> {
    match shape {
        Shape::Ball { radius, .. } => ball(*radius, colour),
        Shape::Cylinder { inner, .. } => round(shape, *inner, look, colour),
        Shape::Cone { .. } => round(shape, 0.0, look, colour),
        _ => flat(shape, look, colour),
    }
}

/// Six stripes from pole to pole, like a beach ball.
fn ball(radius: f64, colour: Color32) -> Vec<Facet> {
    let (around, up) = (24, 12);
    let at = |i: usize, j: usize| {
        let (t, p) = (TAU * i as f64 / around as f64, PI * j as f64 / up as f64);
        v3(sin(p) * cos(t), -cos(p), sin(p) * sin(t)) * radius
    };
    let mut out = vec![];
    for i in 0..around {
        for j in 0..up {
            let mut ring = vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            // At a pole two corners are the same.
            if j == 0 {
                ring.remove(1);
            } else if j + 1 == up {
                ring.remove(3);
            }
            let normal = (ring[2] - ring[0]).cross(ring[1] - ring[0]).normalize();
            let normal = normal * normal.dot(ring[0]).signum();
            let colour = if i / 4 % 2 == 0 { colour } else { PALE };
            out.push(Facet { ring, normal, colour, inside: false });
        }
    }
    out
}

/// Between two circles on the y axis.
fn round(shape: &Shape, inner: f64, look: Look, colour: Color32) -> Vec<Facet> {
    let [low, high] = shape.circles().expect("it is round");
    let at = |i: usize, [y, r]: [f64; 2]| {
        let t = TAU * i as f64 / SIDES as f64;
        v3(r * cos(t), y, r * sin(t))
    };
    let along = |f: f64| [low[0] + (high[0] - low[0]) * f, low[1] + (high[1] - low[1]) * f];
    // Bands from the lower end to the upper one, and whether they are coloured.
    let bands: &[(f64, bool)] = match look {
        Look::Can => &[(0.12, false), (0.88, true), (1.0, false)],
        Look::Top => &[(0.45, true), (0.7, false), (1.0, true)],
        _ => &[(1.0, true)],
    };
    let mut out = vec![];
    for i in 0..SIDES {
        let mut from = 0.0;
        for &(to, coloured) in bands {
            let (a, b) = (along(from), along(to));
            let mut ring = vec![at(i, a), at(i + 1, a), at(i + 1, b), at(i, b)];
            if b[1] == 0.0 {
                ring.pop();
            }
            let across = v3(cos(TAU * (i as f64 + 0.5) / SIDES as f64), 0.0, {
                sin(TAU * (i as f64 + 0.5) / SIDES as f64)
            });
            let normal = (across * (high[0] - low[0]) + V3::Y * (low[1] - high[1])).normalize();
            // A pale label on one side shows how it turns.
            let label = look != Look::Wheel && i % SIDES < SIDES / 4;
            let colour = match (coloured, look) {
                (false, Look::Can) => TIN,
                (false, _) => PALE,
                (true, _) if label => blend(colour, PALE, 0.75),
                (true, _) => colour,
            };
            out.push(Facet { ring, normal, colour, inside: false });
            from = to;
        }
        for (end, sign) in [(low, -1.0), (high, 1.0)] {
            if inner == 0.0 {
                continue;
            }
            let hole = [end[0], inner];
            let ring = vec![at(i, end), at(i + 1, end), at(i + 1, hole), at(i, hole)];
            out.push(Facet { ring, normal: V3::Y * sign, colour, inside: false });
        }
        if inner > 0.0 {
            let (a, b) = ([low[0], inner], [high[0], inner]);
            let ring = vec![at(i, a), at(i + 1, a), at(i + 1, b), at(i, b)];
            let normal = -(ring[0] + ring[1] + ring[2] + ring[3]).normalize();
            let colour = blend(colour, Color32::WHITE, 0.25);
            out.push(Facet { ring, normal, colour, inside: true });
        }
    }
    for (end, sign) in [(low, -1.0), (high, 1.0)] {
        if inner > 0.0 || end[1] == 0.0 {
            continue;
        }
        let ring = |k: f64| (0..SIDES).map(|i| at(i, [end[0], end[1] * k])).collect::<Vec<_>>();
        let whole = if look == Look::Can { TIN } else { colour };
        out.push(Facet { ring: ring(1.0), normal: V3::Y * sign, colour: whole, inside: false });
        if look == Look::Can {
            let colour = blend(TIN, Color32::BLACK, 0.12);
            out.push(Facet { ring: ring(0.82), normal: V3::Y * sign, colour, inside: false });
        }
    }
    out
}

fn flat(shape: &Shape, look: Look, colour: Color32) -> Vec<Facet> {
    let mut out = vec![];
    for (i, f) in shape.faces().into_iter().enumerate() {
        let shade = match look {
            Look::Phone => blend(DARK, colour, if f.normal.z < -0.5 { 1.0 } else { 0.35 }),
            // Neighbouring sides differ a little, so that a turn shows.
            Look::Plain => blend(colour, Color32::WHITE, [0.0, 0.0, 0.18, 0.18, 0.34, 0.34][i % 6]),
            _ => colour,
        };
        out.push(Facet { ring: f.ring, normal: f.normal, colour: shade, inside: false });
    }
    let Shape::Block { half } = *shape else { return out };
    // Marks lie on a side, given by its axis and sign, and two more axes.
    let mut mark = |n: V3, a: V3, b: V3, points: Vec<[f64; 2]>, colour| {
        let ring = points.iter().map(|p| (n + a * p[0] + b * p[1]) * half).collect();
        out.push(Facet { ring, normal: n, colour, inside: false });
    };
    let square =
        |x: f64, y: f64, w: f64, h: f64| vec![[x - w, y - h], [x + w, y - h], [x + w, y + h], [x - w, y + h]];
    match look {
        Look::Phone => {
            let screen = Color32::from_rgb(0x8F, 0xD3, 0xE8);
            mark(V3::Z, V3::X, V3::Y, square(0.0, 0.03, 0.86, 0.84), screen);
            mark(V3::Z, V3::X, V3::Y, square(0.0, 0.55, 0.55, 0.09), PALE);
            mark(V3::Z, V3::X, V3::Y, square(0.0, -0.93, 0.2, 0.02), PALE);
            mark(V3::NEG_Z, V3::X, V3::Y, square(0.5, 0.72, 0.32, 0.17), DARK);
        }
        Look::Domino => {
            for n in [V3::X, V3::NEG_X] {
                mark(n, V3::Y, V3::Z, square(0.0, 0.0, 0.02, 0.8), DARK);
                for (y, z) in [(0.5, 0.0), (-0.25, 0.45), (-0.5, 0.0), (-0.75, -0.45)] {
                    let dot = |i: usize| {
                        let t = TAU * i as f64 / 10.0;
                        [y + 0.09 * cos(t), z + 0.18 * sin(t)]
                    };
                    mark(n, V3::Y, V3::Z, (0..10).map(dot).collect(), DARK);
                }
            }
        }
        _ => {}
    }
    out
}

/// A filled convex shape with soft edges, a little larger than `ring` so that
/// neighbours leave no seam. egui's own puts long spikes on sharp corners, and
/// a face seen from the side has them.
pub fn fill(ring: &[Pos2], colour: Color32) -> Option<egui::Shape> {
    let mut points: Vec<Pos2> = vec![];
    for &p in ring {
        if points.last().is_none_or(|&q| q.distance(p) > 0.2) {
            points.push(p);
        }
    }
    while points.len() > 1 && points[0].distance(points[points.len() - 1]) <= 0.2 {
        points.pop();
    }
    let n = points.len();
    if n < 3 {
        return None;
    }
    let twice: f32 = (1..n - 1)
        .map(|i| {
            let (a, b) = (points[i] - points[0], points[i + 1] - points[0]);
            a.x * b.y - a.y * b.x
        })
        .sum();
    if twice.abs() < 0.2 {
        return None;
    }
    let out = |i: usize| (points[(i + 1) % n] - points[i]).normalized().rot90() * twice.signum();
    let mut mesh = egui::Mesh::default();
    for (i, &p) in points.iter().enumerate() {
        let (a, b) = (out((i + n - 1) % n), out(i));
        let both = (a + b) / (1.0 + a.dot(b)).max(0.5);
        mesh.colored_vertex(p + both * 0.35, colour);
        mesh.colored_vertex(p + both * 1.1, Color32::TRANSPARENT);
        let (here, next) = (2 * i as u32, 2 * ((i + 1) % n) as u32);
        mesh.add_triangle(here, here + 1, next + 1);
        mesh.add_triangle(here, next + 1, next);
        if i > 1 {
            mesh.add_triangle(0, here - 2, here);
        }
    }
    Some(egui::Shape::mesh(mesh))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_filled_shape_stays_near_its_corners() {
        let thin = [Pos2::new(0.0, 0.0), Pos2::new(100.0, 0.0), Pos2::new(50.0, 0.5)];
        for ring in [thin, [thin[2], thin[1], thin[0]]] {
            let Some(egui::Shape::Mesh(mesh)) = fill(&ring, Color32::RED) else { panic!("nothing drawn") };
            for v in &mesh.vertices {
                assert!(ring.iter().any(|p| p.distance(v.pos) < 5.0), "{:?}", v.pos);
            }
        }
        // On a square the soft edge lies outside, all the way round.
        let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]].map(|[x, y]| Pos2::new(x, y));
        let Some(egui::Shape::Mesh(mesh)) = fill(&square, Color32::RED) else { panic!("nothing drawn") };
        let outside = egui::Rect::from_min_max(square[0], square[2]).expand(0.5);
        let soft: Vec<_> = mesh.vertices.iter().filter(|v| v.color == Color32::TRANSPARENT).collect();
        assert!(soft.len() == 4 && soft.iter().all(|v| !outside.contains(v.pos)));
        assert!(fill(&[Pos2::ZERO; 4], Color32::RED).is_none());
    }

    #[test]
    fn every_piece_faces_out_of_its_solid() {
        let shapes = [
            (Shape::ball(0.1), Look::BeachBall),
            (Shape::cylinder(0.1, 0.3), Look::Can),
            (Shape::tube(0.3, 0.2, 0.05), Look::Wheel),
            (Shape::cone(0.1, 0.2), Look::Top),
            (Shape::block(0.07, 0.15, 0.01), Look::Phone),
            (Shape::block(0.02, 0.1, 0.05), Look::Domino),
            (Shape::wedge(0.5, 0.2, 0.3), Look::Plain),
        ];
        for (shape, look) in shapes {
            for f in facets(&shape, look, Color32::RED) {
                let middle = f.ring.iter().copied().sum::<V3>() / f.ring.len() as f64;
                assert!(f.ring.len() > 2 && (f.normal.length() - 1.0).abs() < 1e-9);
                assert_eq!(middle.dot(f.normal) < 0.0, f.inside, "{look:?} {middle}");
                for r in &f.ring {
                    assert!((*r - middle).dot(f.normal).abs() < 1e-3 * shape.reach().max(0.1), "{look:?}");
                }
            }
        }
    }
}
