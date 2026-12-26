//! Finds things where the camera's observer finds them, in either spacetime.

use crate::camera::Camera;
use fs_bodies::{Glimpse, Sight, World};
use fs_core::math::turn;
use fs_core::{Anchor, Id, Spacetime, V3};
use fs_session::Session;

pub struct Eye<'a> {
    pub session: &'a Session,
    pub camera: &'a Camera,
}

impl Eye<'_> {
    fn world(&self) -> &World {
        self.session.world()
    }

    /// Speed of light, if this scene has a limit.
    fn limit(&self) -> Option<f64> {
        match self.world().spacetime() {
            Spacetime::Minkowski { c } => Some(c),
            Spacetime::Galilean => None,
        }
    }

    pub fn glimpse(&self, id: Id) -> Option<Glimpse> {
        self.limit()?;
        let Anchor::At(eye) = self.camera.observer.anchor else { return None };
        let w = self.world();
        self.session.history().glimpse(w.spacetime(), id, eye, w.time(), self.camera.sight)
    }

    pub fn place(&self, id: Id) -> V3 {
        match self.glimpse(id) {
            Some(g) => g.position,
            None => self.world().position(id).by(self.camera.observer.clone()).value,
        }
    }

    pub fn velocity(&self, id: Id) -> V3 {
        match self.glimpse(id) {
            Some(g) => g.velocity,
            None => self.world().velocity(id).by(self.camera.observer.clone()).value,
        }
    }

    /// A point that keeps its place beside an anchor, `offset` away for whoever
    /// moves with it. It has a worldline of its own, cut in the same way.
    pub fn beside(&self, id: Id, offset: V3) -> V3 {
        let (Some(c), Some(g)) = (self.limit(), self.glimpse(id)) else {
            let axes = self.world().axes_angle(&self.camera.observer);
            return self.place(id) + turn(offset, -axes);
        };
        let u = g.velocity;
        let speed = u.length();
        if speed == 0.0 {
            return g.position + offset;
        }
        let along = u / speed;
        let short = (1.0 - (speed / c) * (speed / c)).max(0.0).sqrt();
        let offset = offset + along * (offset.dot(along) * (short - 1.0));
        match self.camera.sight {
            Sight::Now => g.position + offset,
            Sight::Seen => {
                // The centre's light left at −|r|/c. Find when this point's did:
                // |q + ut| = −ct.
                let q = g.position + offset + u * (g.position.length() / c);
                let (a, b) = (c * c - speed * speed, q.dot(u));
                let t = (b - (b * b + a * q.length_squared()).sqrt()) / a;
                q + u * t
            }
        }
    }

    /// Whether shapes look different enough from their rest shape to matter.
    pub fn distorted(&self, id: Id) -> bool {
        match (self.limit(), self.glimpse(id)) {
            (Some(c), Some(g)) => g.velocity.length() > 0.03 * c,
            _ => false,
        }
    }
}
