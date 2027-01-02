//! Heat spreading through solids, and engines that turn heat into work.
//! See docs/engine/heat-and-fluids.md.

mod cylinder;
mod plate;

pub use cylinder::{Cycle, Cylinder, Engine, Lap};
#[cfg(feature = "sabotage")]
pub use plate::Sabotage;
pub use plate::{AIR, Edge, Material, Pin, Plate, SOLIDS};
