//! Stars, dead stars, galaxies and the universe. See docs/engine/stars.md.
//!
//! `shells` is the engine: gravity against pressure in shells of matter, for a
//! star that shines, a cloud that falls in and a core that dies. The rest is
//! what one sees of stars from here.

pub mod balance;
pub mod galaxy;
pub mod life;
pub mod matter;
pub mod near;
pub mod shells;
pub mod sky;
mod tracks;
pub mod universe;

pub use galaxy::Galaxy;
pub use matter::Matter;
pub use near::Near;
#[cfg(feature = "sabotage")]
pub use shells::Sabotage;
pub use shells::Star;
pub use universe::Universe;

/// Of the Sun: the mean radius, power and surface temperature that the
/// International Astronomical Union agreed on in 2015.
pub const SUN_RADIUS: f64 = 6.957e8;
pub const SUN_POWER: f64 = 3.828e26;
pub const SUN_HEAT: f64 = 5772.0;
/// From the Earth to the Sun, on average.
pub const AU: f64 = 1.495_978_707e11;
pub const LIGHT_YEAR: f64 = 9.460_730_472_580_8e15;
/// Where the radius of the Earth's orbit looks an arcsecond wide.
pub const PARSEC: f64 = 3.085_677_581_49e16;
pub const YEAR: f64 = 3.155_76e7;
