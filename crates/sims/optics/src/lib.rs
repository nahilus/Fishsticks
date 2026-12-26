//! Light where its waves need not be followed in time: rays through glass and
//! off mirrors, patterns behind openings, soap films and polarising filters.
//! Light as a wave in time is in `fs_fields::flat`. See docs/engine/light.md.

pub mod bench;
pub mod film;
pub mod image;
pub mod material;
pub mod moving;
pub mod opening;
pub mod polar;
pub mod shape;
pub mod surface;

#[cfg(feature = "sabotage")]
pub use bench::Sabotage;
pub use bench::{Bench, Colour, Fans, Hit, Kind, Polar, Ray, Thing, Trace, WHITE};
pub use film::Film;
pub use fs_core::complex::{self, Complex};
pub use image::{Focus, Seen};
pub use material::{AIR, GLASSES, Material, SILVER};
pub use opening::{Printer, Round, Slits};
pub use polar::{Filter, Mean, Row};
pub use surface::{Split, split};
