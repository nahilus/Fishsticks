//! One space for everything: balls, boxes, cars, planets, stars and black holes in the same
//! three dimensions, under the same list of effects. Each effect has a size
//! that is worked out from where things are. The small ones are left out, and
//! what that may do is added up. See docs/engine/space.md.

mod body;
mod effect;
mod force;
mod grow;
mod joint;
mod light;
mod rest;
mod shape;
mod size;
mod track;
mod world;

pub use body::{AIR_HIGH, Body, Kind, Place, ROLLS, melt};
pub use effect::{Effect, Set, Switch};
pub use force::{COULOMB, Sabotage};
pub use joint::{Hold, Joint};
pub use light::{End, Mark, Ray};
pub use shape::{Faces, Shape, UPRIGHT};
pub use size::{Size, Sized, Unmodelled};
pub use track::{Busy, Halt, Merge, Track};
pub use world::{Event, Exact, NewBody, RANGE, USUAL, World};
