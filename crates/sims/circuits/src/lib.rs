//! Electric circuits: batteries, resistors, lamps, switches, capacitors, coils,
//! transformers and diodes joined by copper wire. See docs/engine/circuits.md.

mod circuit;
mod linear;
mod network;
mod part;
pub mod presets;

#[cfg(feature = "sabotage")]
pub use circuit::Sabotage;
pub use circuit::{Circuit, Core, Moment, Tally};
pub use linear::Linear;
pub use part::{Kind, LAMP_HOT, ROOM, SPARK, WARMING};
/// A crossing of the grid that parts are laid on.
pub type Spot = [i32; 2];
