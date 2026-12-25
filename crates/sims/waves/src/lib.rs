//! Things that swing and media that carry waves: a driven mass on a spring, a
//! string or an air column, and a flat room full of air. Everything is measured
//! relative to the support or to the medium at rest, which the caller names.
//! See docs/engine/waves.md and docs/laws/oscillations-waves.md.

mod driven;
mod ear;
mod line;
mod room;
mod sheet;

pub use driven::Driven;
pub use ear::Ear;
pub use line::{Buzzer, End, Line, Shake};
pub use room::{Air, COURANT, Pocket, Room, Speaker, Wall};
pub use sheet::Sheet;

/// Energy that crossed the edge of the medium or left the motion, each worked
/// out from its own cause. In joules.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Work done on it from outside.
    pub work: fs_core::Sum,
    /// Carried away through open ends.
    pub out: fs_core::Sum,
    /// Turned into heat by drag.
    pub heat: fs_core::Sum,
}

/// Deliberate bugs. Tests switch one on and require a law to break.
#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sabotage {
    /// The medium pulls back a tenth too hard.
    WrongPull,
    /// Drag and open ends take energy without a record.
    LostHeat,
    /// The force from a neighbour acts on one side only.
    OneSided,
    /// The medium answers with a little of its displacement squared.
    Uneven,
    /// The second half of a string pulls less than it says.
    WeakHalf,
    /// The source stands still while it says that it moves.
    StuckSource,
}

/// A wave that starts from nothing at t = 0 and has its full size after one
/// period, without a jump in value or speed.
pub(crate) fn swing(frequency: f64, phase: f64, t: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    let cycles = t * frequency;
    let grown = if cycles < 1.0 { cycles * cycles * (3.0 - 2.0 * cycles) } else { 1.0 };
    grown * fs_core::math::sin(fs_core::math::TAU * cycles + phase)
}
