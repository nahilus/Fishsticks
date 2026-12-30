//! What holds two things together: a string or a spring, with equal and opposite
//! pushes along one line, so momentum and angular momentum are kept. And the lane
//! that the driver of a car keeps to.

use crate::body::{Body, Place};
use crate::effect::{Effect, Set};
use crate::force::Rates;
use fs_core::V3;

/// Parts of the damping that would just stop a string or a spring from trembling.
const STILLS: [f64; 2] = [0.05, 0.001];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// It has no mass, pulls like a stiff spring when it is stretched, and does
    /// nothing when it is slack.
    String {
        length: f64,
        /// Newtons for a metre of stretch.
        stiff: f64,
    },
    /// The same, but it pushes when it is pressed together too.
    Spring { length: f64, stiff: f64 },
    /// `a` is a car, and its driver steers along a circle round the hook. It has no
    /// engine, so it coasts.
    Wheels { bend: f64 },
}

/// `a` is held at its middle, `b` at a hook that turns with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint {
    pub a: usize,
    pub b: usize,
    /// From the middle of `b`.
    pub hook: V3,
    pub hold: Hold,
}

impl Joint {
    /// From the hook to the middle of `a`. The hook is worked out first, so that
    /// nothing is lost when it is a long way from the middle of `b`.
    pub fn along(&self, at: &[Place]) -> V3 {
        at[self.a].at - (at[self.b].at + self.hook)
    }

    /// Metres by which it is stretched, the way along it, and how stiff it is.
    fn stretch(&self, at: &[Place]) -> Option<(f64, V3, f64)> {
        let r = self.along(at);
        let long = r.length();
        let (length, stiff) = match self.hold {
            Hold::String { length, stiff } if long > length => (length, stiff),
            Hold::Spring { length, stiff } if long > 0.0 => (length, stiff),
            _ => return None,
        };
        Some((long - length, r / long, stiff))
    }

    pub fn energy(&self, at: &[Place]) -> f64 {
        self.stretch(at).map_or(0.0, |(x, _, stiff)| 0.5 * stiff * x * x)
    }

    /// What it does by itself. `turning` is how fast each spins.
    pub fn pull(
        &self,
        bodies: &[Body],
        at: &[Place],
        turning: impl Fn(usize) -> V3,
        on: Set,
        out: &mut Rates,
    ) {
        let Some((x, way, stiff)) = self.stretch(at) else { return };
        let (a, b) = (self.a, self.b);
        let mut pull = stiff * x;
        if on.has(Effect::Loss) {
            let mass = bodies[a].mass * bodies[b].mass / (bodies[a].mass + bodies[b].mass);
            let hook = out.all[b].at + turning(b).cross(self.hook);
            let speed = way.dot(out.all[a].at - hook);
            let still = STILLS[usize::from(matches!(self.hold, Hold::Spring { .. }))];
            let brake = 2.0 * still * (mass * stiff).sqrt();
            pull += brake * speed;
            out.heat[0] += brake * speed * speed;
        }
        let f = way * -pull;
        out.all[a].push += f;
        out.all[b].push -= f;
        // It acts along the line through the middle of `a`, so the arm may go
        // there from the middle of `b`.
        out.all[b].spin -= (self.hook + self.along(at)).cross(f);
    }
}
