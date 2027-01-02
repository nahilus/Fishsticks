//! What holds two things together: a string, a spring, a rod or a hinge, with equal
//! and opposite pushes, so momentum and angular momentum are kept. And the lane that
//! the driver of a car keeps to.

use crate::body::{Body, Place};
use crate::effect::{Effect, Set};
use crate::force::Rates;
use fs_core::V3;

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
    /// A spring so stiff that its length hardly changes. Its ends turn freely.
    Rod { length: f64, stiff: f64 },
    /// A pin that holds a point of `a` on a point of `b`. They turn freely about the
    /// pin, and if `axes` is not nothing, about no other axis.
    Hinge { stiff: f64 },
    /// `a` is a car, and its driver steers along a circle round the hook. It has no
    /// engine, so it coasts.
    Wheels { bend: f64 },
    /// `a` lies still on `b`, which carries it round. The engine makes these itself, see
    /// `rest.rs`. `load` is the push that held it up when it came to rest, and it is let
    /// go when that changes by more than `slack` newtons.
    Rest { load: f64, slack: f64 },
}

impl Hold {
    /// Part of the damping that would just stop it from trembling.
    fn still(&self) -> f64 {
        if matches!(self, Self::Spring { .. }) { 0.001 } else { 0.05 }
    }

    /// Newtons for a metre.
    pub fn stiff(&self) -> f64 {
        match *self {
            Self::String { stiff, .. } | Self::Spring { stiff, .. } => stiff,
            Self::Rod { stiff, .. } | Self::Hinge { stiff } => stiff,
            Self::Wheels { .. } | Self::Rest { .. } => 0.0,
        }
    }
}

/// `a` is held at the end of its arm, `b` at its hook. Both turn with their bodies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint {
    pub a: usize,
    pub b: usize,
    /// From the middle of `b`.
    pub hook: V3,
    /// From the middle of `a`.
    pub arm: V3,
    /// Half of the pin of a hinge, as it lies in `b` and in `a`.
    pub axes: [V3; 2],
    pub hold: Hold,
    /// It breaks when it is pulled or pushed with more newtons than this.
    pub most: f64,
    pub broken: bool,
}

/// What turns with the bodies: hook and arm, and the pin in `b` and in `a`.
pub type Turns = [V3; 4];

impl Joint {
    /// It holds the middle of `a`, and never breaks.
    pub fn new(a: usize, b: usize, hook: V3, hold: Hold) -> Self {
        Self { a, b, hook, arm: V3::ZERO, axes: [V3::ZERO; 2], hold, most: f64::INFINITY, broken: false }
    }

    /// A hinge at the end of `arm`, about a pin with this half.
    pub fn hinge([a, b]: [usize; 2], hook: V3, arm: V3, pin: V3, stiff: f64) -> Self {
        Self { arm, axes: [pin; 2], ..Self::new(a, b, hook, Hold::Hinge { stiff }) }
    }

    pub fn moved(&self, by: &Turns) -> Self {
        let axes = [self.axes[0] + by[2], self.axes[1] + by[3]];
        Self { hook: self.hook + by[0], arm: self.arm + by[1], axes, ..*self }
    }

    /// How fast those change.
    pub(crate) fn turns(&self, turning: impl Fn(usize) -> V3) -> Turns {
        let (a, b) = (turning(self.a), turning(self.b));
        [b.cross(self.hook), a.cross(self.arm), b.cross(self.axes[0]), a.cross(self.axes[1])]
    }

    /// From the hook to the end of the arm. The hook is worked out first, so that
    /// nothing is lost when it is a long way from the middle of `b`.
    pub fn along(&self, at: &[Place]) -> V3 {
        at[self.a].at - (at[self.b].at + self.hook) + self.arm
    }

    /// Metres by which it is stretched, the way along it, and how stiff it is.
    fn stretch(&self, at: &[Place]) -> Option<(f64, V3, f64)> {
        let r = self.along(at);
        let long = r.length();
        let (length, stiff) = match self.hold {
            _ if self.broken => return None,
            Hold::String { length, stiff } if long > length => (length, stiff),
            Hold::Spring { length, stiff } | Hold::Rod { length, stiff } if long > 0.0 => (length, stiff),
            _ => return None,
        };
        Some((long - length, r / long, stiff))
    }

    /// How stiff a hinge is, how far its two points are apart, and its two pins.
    fn slack(&self, at: &[Place]) -> Option<(f64, V3, V3)> {
        match self.hold {
            Hold::Hinge { stiff } if !self.broken => {
                Some((stiff, self.along(at), self.axes[1] - self.axes[0]))
            }
            _ => None,
        }
    }

    pub fn energy(&self, at: &[Place]) -> f64 {
        if let Some((stiff, r, twist)) = self.slack(at) {
            return 0.5 * stiff * (r.length_squared() + twist.length_squared());
        }
        self.stretch(at).map_or(0.0, |(x, _, stiff)| 0.5 * stiff * x * x)
    }

    /// Newtons with which it pulls or pushes now.
    pub fn load(&self, at: &[Place]) -> f64 {
        if let Some((stiff, r, twist)) = self.slack(at) {
            return stiff * (r.length() + twist.length());
        }
        self.stretch(at).map_or(0.0, |(x, _, stiff)| stiff * x.abs())
    }

    pub(crate) fn breaks(&self) -> bool {
        !self.broken && self.most.is_finite()
    }

    /// Whether `a` lies still on `b`.
    pub(crate) fn rests(&self) -> bool {
        matches!(self.hold, Hold::Rest { .. })
    }

    /// Metres that a slack string has left.
    pub(crate) fn loose(&self, at: &[Place]) -> f64 {
        match self.hold {
            Hold::String { length, .. } => (length - self.along(at).length()).max(0.0),
            _ => 0.0,
        }
    }

    /// Mass that swings on it, if both could only go along it.
    pub(crate) fn mass(&self, bodies: &[Body]) -> f64 {
        let (a, b) = (bodies[self.a].mass, bodies[self.b].mass);
        a * b / (a + b)
    }

    /// What it does by itself. `turning` is how fast each spins.
    pub(crate) fn pull(
        &self,
        bodies: &[Body],
        at: &[Place],
        turning: impl Fn(usize) -> V3,
        on: Set,
        out: &mut Rates,
    ) {
        let (a, b) = (self.a, self.b);
        let brake = |stiff: f64| 2.0 * self.hold.still() * (self.mass(bodies) * stiff).sqrt();
        // How fast the end of the arm goes, as seen from this point of `b`.
        let speed = |out: &Rates, hook: V3| {
            let hook = out.all[b].at + turning(b).cross(hook);
            out.all[a].at - hook + turning(a).cross(self.arm)
        };
        if let Some((stiff, r, twist)) = self.slack(at) {
            // Where the points of the two are not quite one, both are pushed at that of
            // `a`, or the two pushes would turn the whole.
            let (hook, pin) = (self.hook + r, self.axes[1]);
            let (mut f, mut g) = (r * -stiff, twist * -stiff);
            if on.has(Effect::Loss) {
                let brake = brake(stiff);
                let v = speed(out, hook);
                let w = (turning(a) - turning(b)).cross(pin);
                f -= v * brake;
                g -= w * brake;
                out.heat[0] += brake * (v.length_squared() + w.length_squared());
            }
            out.all[a].push += f;
            out.all[b].push -= f;
            out.all[a].spin += self.arm.cross(f) + pin.cross(g);
            out.all[b].spin -= hook.cross(f) + pin.cross(g);
            return;
        }
        let Some((x, way, stiff)) = self.stretch(at) else { return };
        let mut pull = stiff * x;
        if on.has(Effect::Loss) {
            let (speed, brake) = (way.dot(speed(out, self.hook)), brake(stiff));
            pull += brake * speed;
            out.heat[0] += brake * speed * speed;
        }
        let f = way * -pull;
        out.all[a].push += f;
        out.all[b].push -= f;
        out.all[a].spin += self.arm.cross(f);
        // It acts along the line to the end of the arm, so the lever may go there
        // from the middle of `b`.
        out.all[b].spin -= (self.hook + self.along(at)).cross(f);
    }
}
