//! One space for everything: balls, planets, stars and black holes in the same
//! three dimensions, under the same list of effects. Each effect has a size
//! that is worked out from where things are. The small ones are left out, and a
//! twin that has them all says how much that matters. See docs/engine/space.md.

mod body;
mod effect;
mod force;
mod size;
mod track;
mod world;

pub use body::{Body, Kind, Place, melt};
pub use effect::{Effect, Set, Switch};
pub use force::Sabotage;
pub use size::{Size, Sized, Unmodelled};
pub use track::{Merge, Track};
pub use world::{Event, NewBody, World};
