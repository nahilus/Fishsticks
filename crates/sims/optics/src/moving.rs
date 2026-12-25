//! Light off a mirror that moves. The mirror's own observer sees plain
//! reflection; everyone else sees what that looks like from where they are.

use fs_core::V3;

/// Light as one observer sees it: where it goes, and its frequency.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    pub way: V3,
    pub frequency: f64,
}

impl Beam {
    /// As seen by someone who moves at `beta` times c relative to the first
    /// observer. Light in vacuum.
    pub fn seen_by(self, beta: V3) -> Self {
        let gamma = 1.0 / (1.0 - beta.length_squared()).sqrt();
        let k = self.way * self.frequency;
        let along = beta.dot(k);
        let frequency = gamma * (self.frequency - along);
        let k = k + beta * (gamma * gamma / (gamma + 1.0) * along - gamma * self.frequency);
        Self { way: k.normalize(), frequency }
    }

    /// Off a mirror that faces `normal` and moves at `beta` along it.
    pub fn off_mirror(self, normal: V3, beta: f64) -> Self {
        let own = self.seen_by(normal * beta);
        let back = Self { way: own.way - normal * (2.0 * own.way.dot(normal)), ..own };
        back.seen_by(normal * -beta)
    }
}
