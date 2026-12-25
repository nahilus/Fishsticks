//! Rigid solids in three dimensions: they spin, tumble, hit, slide and roll.
//! State is private: everything read from here is measured by an observer. See
//! docs/engine/rigid-bodies.md and docs/laws/.

mod books;
mod near;
pub mod presets;
mod shape;
mod solver;
mod spin;
mod step;
mod touch;
mod world;

pub use books::{Balance, OwnSpin, Start};
pub use glam::DQuat;
pub use shape::{Face, Hull, Shape};
pub use step::{Contact, Impact};
#[cfg(feature = "sabotage")]
pub use world::Sabotage;
pub use world::{Change, NewBody, Pin, Surface, World};
