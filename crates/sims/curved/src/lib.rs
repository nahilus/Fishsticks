//! Things, light, clocks and rulers in any spacetime that can be written down:
//! empty space, round masses with or without spin, bent surfaces, and waves of
//! gravity. One solver follows them all. See docs/engine/curved.md.

pub mod dual;
pub mod eye;
pub mod frame;
pub mod pair;
pub mod path;
pub mod shapes;
pub mod space;

pub use eye::{Disc, Seen, circles_of_light, last_circle, look};
pub use frame::Frame;
#[cfg(feature = "sabotage")]
pub use path::Sabotage;
pub use pair::Pair;
pub use path::{Clock, Path};
pub use shapes::{bend, bend_weak, circling, closest, edge_of_light, shift, shift_weak, still, sweep};
pub use space::{Four, Hole, Space, Star, Surface};
