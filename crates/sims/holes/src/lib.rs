//! Free fall and light in the curved spacetime round one spherical mass
//! (Schwarzschild), solved without assuming that gravity is weak. See
//! docs/engine/holes.md.

pub mod path;
pub mod shapes;

#[cfg(feature = "sabotage")]
pub use path::Sabotage;
pub use path::{Hole, Path};
pub use shapes::{bend, bend_weak, circling, closest, edge_of_light, shift, shift_weak, still, sweep};
