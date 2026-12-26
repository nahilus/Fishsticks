//! Outlines of glass, mirrors and stops, seen from the side. They reach far
//! towards and away from the viewer, so rays stay in the plane.

use fs_core::math::{cos, sin};
use fs_core::{V3, math, v3};

/// A piece of an outline, in the thing's own axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    Line {
        a: V3,
        b: V3,
    },
    /// The part of a circle that is within `high` of the axis, on the side of
    /// its centre that `side` says: -1 for left and 1 for right.
    Arc {
        centre: f64,
        radius: f64,
        side: f64,
        high: f64,
    },
}

/// How far a curved face has fallen back at height `y`. `bend` is 1/radius.
pub fn sag(bend: f64, y: f64) -> f64 {
    let x = bend * y;
    x * y / (1.0 + (1.0 - x * x).max(0.0).sqrt())
}

impl Edge {
    /// A face that crosses the axis at `x`, with its bulge to the `side`.
    pub fn face(x: f64, side: f64, bend: f64, high: f64) -> Self {
        if bend == 0.0 {
            return Self::Line { a: v3(x, -high, 0.0), b: v3(x, high, 0.0) };
        }
        Self::Arc { centre: x - side / bend, radius: 1.0 / bend.abs(), side: side * bend.signum(), high }
    }

    /// The first crossing further than `near` along a ray: how far, and the
    /// direction square to the surface there.
    pub fn cross(&self, from: V3, way: V3, near: f64) -> Option<(f64, V3)> {
        match *self {
            Self::Line { a, b } => {
                let along = b - a;
                let across = math::cross_z(way, along);
                if across == 0.0 {
                    return None;
                }
                let far = math::cross_z(a - from, along) / across;
                let part = math::cross_z(a - from, way) / across;
                let normal = v3(along.y, -along.x, 0.0).normalize();
                (far > near && (0.0..=1.0).contains(&part)).then_some((far, normal))
            }
            Self::Arc { centre, radius, side, high } => {
                let gap = from - v3(centre, 0.0, 0.0);
                let middle = -gap.dot(way);
                // The square of how far the ray passes from the centre.
                let past = (gap + way * middle).length_squared();
                let half = radius * radius - past;
                if half < 0.0 {
                    return None;
                }
                let half = half.sqrt();
                let good = |&far: &f64| {
                    let r = gap + way * far;
                    far > near && r.y.abs() <= high && r.x * side > 0.0
                };
                let far = [middle - half, middle + half].into_iter().find(good)?;
                Some((far, (gap + way * far) / radius))
            }
        }
    }

    /// Points along it, to draw.
    pub fn points(&self, n: usize) -> Vec<V3> {
        match *self {
            Self::Line { a, b } => vec![a, b],
            Self::Arc { centre, radius, side, high } => {
                let most = math::asin((high / radius).min(1.0));
                let one = |i: usize| {
                    let t = most * (2.0 * i as f64 / n as f64 - 1.0);
                    v3(centre + side * radius * cos(t), radius * sin(t), 0.0)
                };
                (0..=n).map(one).collect()
            }
        }
    }
}
