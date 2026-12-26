//! Matter as waves, and light in packets. See docs/engine/quantum.md.

pub mod atom;
pub mod glow;
pub mod levels;
pub mod line;
pub mod sheet;
pub mod tube;

use fs_core::constants::NATURE;
use fs_core::math::TAU;

/// h/2π.
pub const HBAR: f64 = NATURE.h / TAU;

pub use atom::Atom;
pub use levels::{Level, levels, through};
pub use line::Line;
#[cfg(feature = "sabotage")]
pub use line::Sabotage;
pub use sheet::{Gaps, Sheet};
pub use tube::{Metal, Tube};
