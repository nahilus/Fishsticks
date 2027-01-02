//! Light. Waves that are followed in time are in `flat`, and `table` puts lamps,
//! walls, glass and mirrors in their way. Rays through glass and off mirrors,
//! patterns behind openings, soap films and polarising filters need no time. See
//! docs/engine/light.md.

pub mod bench;
pub mod film;
pub mod flat;
pub mod image;
pub mod material;
pub mod moving;
pub mod opening;
pub mod polar;
pub mod scatter;
pub mod shape;
pub mod surface;
pub mod table;

#[cfg(feature = "sabotage")]
pub use bench::Sabotage;
pub use bench::{Bench, Colour, Fans, Hit, Kind, Polar, Ray, Thing, Trace, WHITE};
pub use film::Film;
pub use flat::{Filling, Flat, Glow};
pub use fs_core::complex::{self, Complex};
pub use image::{Focus, Seen};
pub use material::{AIR, GLASSES, Material, SILVER};
pub use opening::{Printer, Round, Slits};
pub use polar::{Filter, Mean, Row};
pub use scatter::rod;
pub use surface::{Split, split};
pub use table::Table;
