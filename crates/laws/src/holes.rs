//! Laws near one round mass, weak gravity or strong. See docs/laws/relativity.md.

use crate::{Verdict, verdict};
use fs_core::math::TAU;
use fs_curved::{Hole, Path, Space, bend, bend_weak, shift, shift_weak, still};

const DEGREE: f64 = TAU / 360.0;

/// Something in free fall: its energy, and how its orbit turns.
pub fn check_fall(path: &Path) -> Vec<Verdict> {
    // Steps are of the fourth order, and there are many of them.
    let step = path.fine * path.fine * path.fine * path.fine;
    let Space::Hole(hole) = path.space else { return vec![] };
    let slow = hole.slow(path.distance()).max(1e-9);
    let tolerance = 100.0 * step * (1.0 + path.turned.abs()) / slow.sqrt();
    let mut out = vec![];
    if !path.fallen() {
        out.push(verdict("REL-15", None, 100.0 * path.energy_error(), 0.0, tolerance, "%"));
    }
    if let (Some(found), Some([near, far])) = (path.shift(), path.ends()) {
        // A circle has no closest point.
        if far - near > 1e-3 * near {
            let (exact, weak) = (shift(hole, near, far), shift_weak(hole, near, far));
            let strong = exact - weak > 0.05 * weak;
            let why = strong.then_some(
                "This formula is for weak gravity. Here the orbit comes so close \
                                        to the black hole that gravity is strong, and the orbit turns \
                                        further than the formula says.",
            );
            // Close to the last orbit there is, a small change of the energy
            // turns the orbit much further.
            let steps = step * exact * exact.max(1.0) + step;
            let (expected, slack) =
                if strong { (exact - weak, steps * 10.0) } else { (0.0, exact - weak + steps) };
            let unit = "° a turn";
            out.push(verdict(
                "REL-12",
                why,
                (found - weak) / DEGREE,
                expected / DEGREE,
                slack / DEGREE,
                unit,
            ));
        }
    }
    out
}

/// Light that passes the hole at `aside`, and was found to turn by `turned`.
pub fn check_bend(hole: Hole, aside: f64, turned: f64) -> Option<Verdict> {
    let (exact, weak) = (bend(hole, aside)?, bend_weak(hole, aside));
    let strong = exact - weak > 0.05 * weak;
    let why = strong.then_some(
        "This formula is for light that passes far away. Here the light passes so \
                                close that it bends more than the formula says.",
    );
    let slack = 1e-3 * exact;
    let (expected, tolerance) = if strong { (exact - weak, slack) } else { (0.0, exact - weak + slack) };
    let unit = "°";
    Some(verdict("REL-13", why, (turned - weak) / DEGREE, expected / DEGREE, tolerance / DEGREE, unit))
}

/// A clock that went round, or that hovered, `behind` far ones by so much after
/// `t` seconds. `v` is its speed by far clocks.
pub fn check_clock(hole: Hole, r: f64, v: f64, behind: f64, t: f64) -> Verdict {
    const DAY: f64 = 86_400e6;
    let (found, says) = (-behind / t, still(hole, r, v));
    let near = 1e-15 + 1e-6 * says.abs();
    verdict("REL-14", None, (found - says) * DAY, 0.0, near * DAY, "µs a day")
}
