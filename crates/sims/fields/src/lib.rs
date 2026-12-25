//! Charges, currents and the fields they make, in three dimensions. State is
//! private: everything read from here is measured by an observer, an `Eye`.
//! See docs/engine/fields.md and docs/laws/electricity-magnetism.md.

mod books;
mod elliptic;
mod eye;
pub mod flat;
mod lab;
mod lines;
pub mod maxwell;
mod mesh;
pub mod presets;
pub mod quadrature;
mod shape;
mod step;

pub use books::Books;
pub use eye::{Eye, Field, Loop, Total};
pub use lab::{Battery, FarAway, Kind, Lab, Nature, NewThing, Rule};
pub use lines::{Line, spread};
pub use mesh::Mesh;
pub use shape::Shape;
#[cfg(feature = "sabotage")]
pub use step::Sabotage;
