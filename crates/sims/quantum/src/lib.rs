//! Matter as waves, and light in packets. See docs/engine/quantum.md.

pub mod atom;
pub mod compton;
pub mod glow;
pub mod laser;
pub mod levels;
pub mod line;
pub mod sheet;
pub mod shells;
pub mod spin;
pub mod track;
pub mod tube;

pub use fs_core::Complex;
use fs_core::constants::NATURE;
use fs_core::math::TAU;

/// h/2π.
pub const HBAR: f64 = NATURE.h / TAU;

pub use atom::Atom;
pub use compton::Target;
pub use laser::Laser;
pub use levels::{Level, levels, through};
pub use line::Line;
#[cfg(feature = "sabotage")]
pub use line::Sabotage;
pub use sheet::{Flight, Gaps, Plan, Post, Sheet};
pub use shells::Shells;
pub use spin::{Pairs, Row, Spins, Tie};
pub use track::{Scale, Shape, Start, Thing, Track};
pub use tube::{Metal, Tube};
