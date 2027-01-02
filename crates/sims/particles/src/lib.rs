//! A gas made of molecules, each obeying Newton's second law. Temperature and
//! pressure are measured from them and never put in. See docs/engine/gas.md.

mod cells;
mod gas;
mod measure;
mod start;
mod theory;
mod watch;

#[cfg(feature = "sabotage")]
pub use gas::Sabotage;
pub use gas::{Gas, WALLS};
pub use start::{ARGON, HELIUM, Kind, Setup, Speeds};
pub use watch::{BINS, Mean, PARTS, ROWS, Watch};
