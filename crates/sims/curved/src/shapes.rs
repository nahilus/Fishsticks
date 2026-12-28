//! Shapes of whole paths near a mass that does not spin, from exact integrals,
//! and the rules for weak gravity. A second way to what `Path` finds by steps.

use crate::Hole;
use fs_core::constants::NATURE;
use fs_core::math::{TAU, acos, cos};

/// Sum over 0..1 by Simpson's rule.
fn sum(from: f64, to: f64, f: impl Fn(f64) -> f64) -> f64 {
    const N: usize = 400;
    let gap = (to - from) / N as f64;
    let part = |i: usize| {
        let weight = if i == 0 || i == N {
            1.0
        } else if i % 2 == 1 {
            4.0
        } else {
            2.0
        };
        weight * f(from + gap * i as f64)
    };
    (0..=N).map(part).sum::<f64>() * gap / 3.0
}

/// How far the closest point moves on each time round, for an orbit between
/// these distances. Exact: with u = 1/r,
/// (du/dφ)² = (u − u₁)(u₂ − u)(1 − r_s(u₁ + u₂ + u)).
pub fn shift(hole: Hole, near: f64, far: f64) -> f64 {
    let (a, b, edge) = (1.0 / far, 1.0 / near, hole.edge());
    // Even steps over a full circle lose nothing, however smooth the curve.
    const N: usize = 4000;
    let more = |i: usize| {
        let u = 0.5 * (a + b) + 0.5 * (b - a) * cos(TAU * (i as f64 + 0.5) / N as f64);
        let x = edge * (a + b + u);
        // 1/√(1 − x) − 1, which keeps its digits when x is small.
        let root = (1.0 - x).sqrt();
        x / (root * (1.0 + root))
    };
    (0..N).map(more).sum::<f64>() * TAU / N as f64
}

/// 6πGM/(c²a(1 − e²)), for weak gravity.
pub fn shift_weak(hole: Hole, near: f64, far: f64) -> f64 {
    // a(1 − e²) is twice the two distances multiplied over added.
    1.5 * TAU * hole.edge() * (near + far) / (2.0 * near * far)
}

/// The angle at the hole that light sweeps from a distance `r` in to its closest
/// point and out to very far away. `aside` is by how much it would miss the
/// hole if nothing bent it, seen from very far away. `None` if it falls in.
pub fn sweep(hole: Hole, aside: f64, r: f64) -> Option<f64> {
    let near = closest(hole, aside)?;
    let (u0, edge) = (1.0 / near, hole.edge());
    // With u = u₀(1 − s²), nothing blows up at the closest point.
    let part = |s: f64| {
        let u = u0 * (1.0 - s * s);
        2.0 * u0.sqrt() / ((u0 + u) - edge * (u0 * u0 + u0 * u + u * u)).sqrt()
    };
    let from = (1.0 - near / r).max(0.0).sqrt();
    Some(sum(0.0, from, part) + sum(0.0, 1.0, part))
}

/// The closest that such light comes.
pub fn closest(hole: Hole, aside: f64) -> Option<f64> {
    let edge = hole.edge();
    if aside <= edge_of_light(hole) {
        return None;
    }
    // The largest root of r³ − b²r + b²r_s = 0.
    let part = -1.5 * 3.0_f64.sqrt() * edge / aside;
    Some(2.0 * aside / 3.0_f64.sqrt() * cos(acos(part.max(-1.0)) / 3.0))
}

/// How far light from very far away turns off its way.
pub fn bend(hole: Hole, aside: f64) -> Option<f64> {
    Some(sweep(hole, aside, f64::INFINITY)? - TAU / 2.0)
}

/// 4GM/(c²b), for weak gravity.
pub fn bend_weak(hole: Hole, aside: f64) -> f64 {
    2.0 * hole.edge() / aside
}

/// Light aimed closer than this falls in: 3√3·GM/c².
pub fn edge_of_light(hole: Hole) -> f64 {
    1.5 * 3.0_f64.sqrt() * hole.edge()
}

/// By how much a clock runs fast or slow against one very far away, as a part of
/// all time: √(1 − 2GM/rc² − v²/c²) − 1, for one at rest or moving across.
pub fn still(hole: Hole, r: f64, v: f64) -> f64 {
    let x = hole.edge() / r + v * v / (NATURE.c * NATURE.c);
    -x / (1.0 + (1.0 - x).sqrt())
}

/// Speed on a circular orbit, by the time of clocks far away. Newton's formula
/// turns out to be exact.
pub fn circling(hole: Hole, r: f64) -> f64 {
    (hole.pull() / r).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_numbers() {
        let sun = Hole::round(1.988_4e30);
        // Mercury: 43 seconds of arc in a century of 415.2 orbits.
        let one = shift(sun, 4.600e10, 6.982e10);
        let century = one * 415.2 * 360.0 * 3600.0 / TAU;
        assert!((century - 42.98).abs() < 0.05, "{century}");
        // Light past the edge of the Sun: 1.75 seconds of arc.
        let light = bend(sun, 6.957e8).unwrap() * 360.0 * 3600.0 / TAU;
        assert!((light - 1.751).abs() < 0.002, "{light}");
    }
}
