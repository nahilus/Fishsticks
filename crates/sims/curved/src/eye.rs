//! What someone sees: light that arrives is followed back to where it set out.

use crate::frame::Frame;
use crate::path::{Clock, Path};
use crate::space::{Four, Hole, Space, product};
use fs_core::V3;
use fs_core::math::{acos, atan2, cos};

/// Glowing gas that circles above the equator of a hole, between two distances.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disc {
    pub inner: f64,
    pub outer: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seen {
    /// The light would have to come from a hole, and none does.
    Dark,
    /// From the sky far away, in this direction.
    Sky(V3),
    /// From gas at this distance from the middle and this angle round it.
    /// `shift` is the frequency that arrives, over the one that set out.
    Gas { r: f64, angle: f64, shift: f64 },
}

/// Look from `here` in the direction `way`.
pub fn look(here: &Frame, way: V3, disc: Option<Disc>) -> Seen {
    let mut p = Path::sent(here, here.flash(-way), true);
    p.clock = Clock::Map;
    p.fine = 0.12;
    let start = p.distance();
    let (edge, far) = match here.space {
        Space::Hole(h) => (h.horizon(), (80.0 * h.edge()).max(1.5 * start)),
        _ => (0.0, 40.0 * start.max(1.0)),
    };
    for _ in 0..600 {
        let (before, z) = (p, p.x[3]);
        p.stride_back();
        let r = p.distance();
        if let (Some(d), Space::Hole(hole)) = (disc, here.space)
            && z * p.x[3] < 0.0
        {
            // Between the two, as near as a straight line tells.
            let part = z / (z - p.x[3]);
            let mix = |a: &Four, b: &Four| -> Four { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part) };
            let (x, q) = (mix(&before.x, &p.x), mix(&before.p, &p.p));
            let r = hole.radius(&x);
            if r > d.inner && r < d.outer {
                let u = circling_round(hole, &x);
                // The photon has energy 1 for the one who sees it.
                let sent = -(0..4).map(|i| q[i] * u[i]).sum::<f64>();
                return Seen::Gas { r, angle: atan2(x[2], x[1]), shift: 1.0 / sent };
            }
        }
        if r < 1.002 * edge {
            return Seen::Dark;
        }
        // Where it came from, so against its way.
        let w = p.w();
        if r > far && p.r().dot(w) < 0.0 {
            return Seen::Sky(-w.normalize());
        }
        if here.space == Space::Flat {
            return Seen::Sky(way.normalize());
        }
    }
    Seen::Dark
}

/// dx/dτ of something on a circle above the equator, the way the hole spins.
pub fn circling_round(hole: Hole, x: &Four) -> Four {
    let (m, a, r) = (0.5 * hole.edge(), hole.turn(), hole.radius(x));
    let rate = m.sqrt() / (r * r.sqrt() + a * m.sqrt());
    let u = [1.0, -rate * x[2], rate * x[1], 0.0];
    let g = Space::Hole(hole).metric(x);
    let size = (-product(&g, &u, &u)).sqrt();
    u.map(|c| c / size)
}

/// The closest steady circle for a ship or gas that goes the way of the spin:
/// 3 r_s without a spin, down to half of r_s with the most.
pub fn last_circle(hole: Hole) -> f64 {
    // Bardeen, Press and Teukolsky (1972), as one root of a cubic.
    let a = hole.spin;
    let cube = fs_core::math::cbrt;
    let z1 = 1.0 + cube(1.0 - a * a) * (cube(1.0 + a) + cube(1.0 - a));
    let z2 = (3.0 * a * a + z1 * z1).sqrt();
    0.5 * hole.edge() * (3.0 + z2 - ((3.0 - z1) * (3.0 + z1 + 2.0 * z2)).max(0.0).sqrt())
}

/// Where light can circle the way of the spin, and against it.
pub fn circles_of_light(hole: Hole) -> [f64; 2] {
    [-1.0, 1.0].map(|s| hole.edge() * (1.0 + cos(2.0 / 3.0 * acos(s * hole.spin))))
}
