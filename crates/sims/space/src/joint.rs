//! What holds two things together: a string, or the wheels of something that
//! follows a road. Both act between two bodies, with equal and opposite pushes
//! along one line, so momentum and angular momentum are kept.

use crate::body::{Body, Place};
use crate::effect::{Effect, Set};
use crate::force::{CREEP, Rates};
use fs_core::V3;

/// Part of the damping that would just stop a string from trembling.
const STILLS: f64 = 0.05;
/// How much wheels are turned for each metre beside the lane, and at most, in
/// radians.
const STEERS: [f64; 2] = [0.02, 0.3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// It has no mass, pulls like a stiff spring when it is stretched, and does
    /// nothing when it is slack.
    String {
        length: f64,
        /// Newtons for a metre of stretch.
        stiff: f64,
    },
    /// A driver keeps the wheels along a circle round the hook. Wheels roll freely
    /// and only rub sideways, so without an engine it coasts.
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

    pub fn joins(&self, a: usize, b: usize) -> bool {
        (self.a, self.b) == (a, b) || (self.a, self.b) == (b, a)
    }

    /// Metres by which a string is stretched, and the way along it.
    fn stretch(&self, at: &[Place]) -> Option<(f64, V3, f64)> {
        let Hold::String { length, stiff } = self.hold else { return None };
        let r = self.along(at);
        let long = r.length();
        (long > length).then(|| (long - length, r / long, stiff))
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
            let brake = 2.0 * STILLS * (mass * stiff).sqrt();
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

    /// Along the axle, which is the way that wheels do not roll. `up` is away from
    /// the ground.
    fn axle(&self, at: &[Place], velocity: V3, up: V3) -> V3 {
        let Hold::Wheels { bend } = self.hold else { return V3::ZERO };
        let r = self.along(at);
        let r = r - up * r.dot(up);
        let far = r.length();
        let out = r / far.max(1e-300);
        let ahead = up.cross(out);
        let ahead = if velocity.dot(ahead) < 0.0 { -ahead } else { ahead };
        // Inwards if it is too far out.
        let turn = (STEERS[0] * (far - bend)).clamp(-STEERS[1], STEERS[1]);
        (out + ahead * turn).normalize()
    }

    /// The push of the ground on the wheels, if they are pressed on it this hard
    /// and move over it at `slip`.
    pub fn grip(&self, at: &[Place], slip: V3, up: V3, press: f64, rub: f64) -> V3 {
        let axle = self.axle(at, slip, up);
        let aside = axle.dot(slip);
        axle * (-rub * press.max(0.0) * aside / (aside * aside + CREEP * CREEP).sqrt())
    }
}
