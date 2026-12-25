//! Turning with nothing to twist it. The spin S stays the same, while the
//! solid, and with it ω, wanders around it. See docs/engine/integration.md.

use fs_core::V3;
use fs_core::math::{TAU, cos, sin};
use glam::{DMat3, DQuat};

/// Turning by an angle about a unit axis.
pub(crate) fn about(axis: V3, angle: f64) -> DQuat {
    let half = (angle % TAU) / 2.0;
    let r = axis * sin(half);
    DQuat::from_xyzw(r.x, r.y, r.z, cos(half))
}

/// ω = I⁻¹S.
pub(crate) fn rate(turn: DMat3, spin: V3, inertia: V3) -> V3 {
    turn * (turn.transpose() * spin / inertia)
}

/// How something with spin `s` has turned after a time `t`.
///
/// The energy S²/2I splits into parts that are each a plain turn. One is about S
/// itself, and goes with every other in any order. What is left is a turn about
/// two of the solid's own axes, done half, whole, half. For anything with an axis
/// of symmetry only one is left, and the result is exact.
pub(crate) fn turned(turn: DQuat, s: V3, inertia: V3, t: f64) -> DQuat {
    let size = s.length();
    if size == 0.0 {
        return turn;
    }
    let ease = V3::ONE / inertia;
    // Measured from one of the two axes that are most alike.
    let apart = |i: usize, j: usize| (ease[i] - ease[j]).abs();
    let (base, small, large) = if apart(0, 1) <= apart(1, 2).min(apart(0, 2)) {
        (0, 1, 2)
    } else if apart(1, 2) <= apart(0, 2) {
        (1, 2, 0)
    } else {
        (0, 2, 1)
    };
    let mut q = about(s / size, size * ease[base] * t) * turn;
    // The turn about S leaves S as the solid sees it, so its place in the order
    // does not matter.
    for (axis, t) in [(small, t / 2.0), (large, t), (small, t / 2.0)] {
        let more = ease[axis] - ease[base];
        if more != 0.0 {
            let own = V3::AXES[axis];
            q *= about(own, more * s.dot(q * own) * t);
        }
    }
    q.normalize()
}
