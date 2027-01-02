//! What three-dimensional thing a flat shape stands for.
//! See docs/engine/rigid-bodies.md.

use fs_core::V3;
use fs_core::math::cross_z;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Solid {
    /// No size, so it cannot spin or be touched.
    Point,
    Sphere {
        radius: f64,
    },
    Disk {
        radius: f64,
    },
    Hoop {
        radius: f64,
    },
    /// A convex plate. Corners run anticlockwise around the centre of mass.
    Plate {
        corners: Vec<V3>,
    },
}

impl Solid {
    pub fn rectangle(width: f64, height: f64) -> Self {
        let (x, y) = (width / 2.0, height / 2.0);
        Self::Plate {
            corners: vec![V3::new(-x, -y, 0.0), V3::new(x, -y, 0.0), V3::new(x, y, 0.0), V3::new(-x, y, 0.0)],
        }
    }

    /// A plate from any convex outline, moved so that its centre is the origin.
    pub fn plate(mut corners: Vec<V3>) -> Self {
        let (area, centre, _) = outline(&corners);
        if area < 0.0 {
            corners.reverse();
        }
        for c in &mut corners {
            *c -= centre;
        }
        Self::Plate { corners }
    }

    pub fn regular(sides: usize, radius: f64) -> Self {
        let step = fs_core::math::TAU / sides as f64;
        let up = fs_core::math::PI / 2.0;
        let corner = |i| fs_core::math::turn(V3::X * radius, up + step * i as f64);
        Self::plate((0..sides).map(corner).collect())
    }

    /// Radius of a round solid.
    pub fn round(&self) -> Option<f64> {
        match *self {
            Self::Sphere { radius } | Self::Disk { radius } | Self::Hoop { radius } => Some(radius),
            _ => None,
        }
    }

    /// Distance from the centre to the farthest point.
    pub fn reach(&self) -> f64 {
        match self {
            Self::Plate { corners } => corners.iter().fold(0.0, |m, c| c.length().max(m)),
            _ => self.round().unwrap_or(0.0),
        }
    }

    /// Moment of inertia about the centre, for turning in the plane.
    pub fn inertia(&self, mass: f64) -> f64 {
        match self {
            Self::Point => 0.0,
            Self::Sphere { radius } => 0.4 * mass * radius * radius,
            Self::Disk { radius } => 0.5 * mass * radius * radius,
            Self::Hoop { radius } => mass * radius * radius,
            Self::Plate { corners } => {
                let (area, _, second) = outline(corners);
                mass * second / area
            }
        }
    }
}

/// Area, centroid and ∫r² dA about the origin of an outline.
fn outline(corners: &[V3]) -> (f64, V3, f64) {
    let (mut area, mut first, mut second) = (0.0, V3::ZERO, 0.0);
    for (i, &a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % corners.len()];
        let w = cross_z(a, b);
        area += w / 2.0;
        first += (a + b) * (w / 6.0);
        second += w * (a.dot(a) + a.dot(b) + b.dot(b)) / 12.0;
    }
    (area, first / area, second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_inertia_matches_the_formula() {
        let i = Solid::rectangle(2.0, 3.0).inertia(6.0);
        assert!((i - 6.0 * (4.0 + 9.0) / 12.0).abs() < 1e-14);
    }

    #[test]
    fn many_sided_plate_approaches_a_disk() {
        let i = Solid::regular(1000, 2.0).inertia(1.0);
        assert!((i - 2.0).abs() < 1e-4);
    }
}
