//! Accelerations that an observer adds by accelerating or turning. No body
//! causes them, so they are reported apart from forces (book section 6.3).

use crate::world::World;
use fs_core::math::{spin_cross, turn};
use fs_core::{Id, Observer, Spacetime, V3};

impl World {
    /// The terms after `a` in a′ = a − A − ω̇ × r′ − 2ω × u′ − ω × (ω × r′).
    /// Only those that are not zero are listed. Galilean scenes only.
    pub fn fictitious(&self, of: Id, by: &Observer) -> Vec<(&'static str, V3)> {
        if self.spacetime() != Spacetime::Galilean {
            return vec![];
        }
        let m = self.motion(by);
        let r = self.between(&of.into(), &by.anchor);
        let u = self.node_velocity(of) - m.velocity - spin_cross(m.omega, r);
        let terms = [
            ("Observer accelerates", -self.anchor_acceleration(&by.anchor)),
            ("Observer's turning changes", -spin_cross(self.turning_rate(by), r)),
            ("Coriolis", -spin_cross(m.omega, u) * 2.0),
            ("Centrifugal", -spin_cross(m.omega, spin_cross(m.omega, r))),
        ];
        let seen = terms.into_iter().filter(|t| t.1 != V3::ZERO);
        seen.map(|(name, a)| (name, turn(a, -m.angle))).collect()
    }
}
