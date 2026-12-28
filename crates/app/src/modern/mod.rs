//! Modern physics as labs: matter waves, light in packets, nuclei, and gravity
//! as Einstein has it. See docs/engine/quantum.md, nuclei.md and holes.md.

mod atom;
mod bounce;
mod chain;
mod dots;
mod glow;
mod gps;
mod hole;
mod land;
mod magnets;
mod metal;
mod muons;
mod pairs;
mod plain;
mod reactions;
mod ruby;
mod shells;
mod sky;
mod wood;

use crate::lab::Edit;
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Stroke, Ui};
use fs_core::{V3, v3};

pub use atom::atom;
pub use bounce::compton;
pub use chain::chain;
pub use dots::dots;
pub use glow::glow;
pub use gps::gps;
pub use hole::hole;
pub use land::{metal as band, molecule, squeeze, trap, tunnel};
pub use magnets::spin;
pub use metal::metal;
pub use muons::muons;
pub use pairs::bell;
pub use plain::{corral, electrons};
pub use reactions::reactions;
pub use ruby::laser;
pub use shells::shells;
pub use sky::sky;
pub use wood::wood;

pub(crate) const GOOD: Color32 = Color32::from_rgb(0x7F, 0xE0, 0xA4);
pub(crate) const BAD: Color32 = Color32::from_rgb(0xFF, 0x7B, 0x72);
pub(crate) const SUN: Color32 = Color32::from_rgb(0xF2, 0xC2, 0x3A);
/// Electrons, wherever they are.
pub(crate) const BLUE: Color32 = Color32::from_rgb(0x6C, 0xC4, 0xFF);

/// Most scenes here are drawings of this size, from corner to corner.
pub(crate) const HALF: V3 = v3(6.8, 4.4, 0.0);
pub(crate) const HIGH: f64 = 9.4;

/// What a finger holds, and whether it has changed anything yet.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hand<T> {
    pub(crate) held: Option<T>,
    fresh: bool,
}

impl<T> Default for Hand<T> {
    fn default() -> Self {
        Self { held: None, fresh: false }
    }
}

impl<T> Hand<T> {
    pub(crate) fn down(&mut self, what: Option<T>) -> Option<Edit> {
        (self.held, self.fresh) = (what, true);
        self.held.is_some().then_some(Edit::None)
    }

    /// Something changed. One undo takes back a whole drag.
    pub(crate) fn edit(&mut self) -> Option<Edit> {
        Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More })
    }

    pub(crate) fn up(&mut self) -> Option<Edit> {
        self.held.take().map(|_| Edit::None)
    }
}

/// Buttons of which one is on.
pub(crate) fn choose<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, all: &[(T, &str)]) -> Edit {
    let mut edit = Edit::None;
    for &(one, label) in all {
        if ui.selectable_label(*value == one, label).clicked() && *value != one {
            (*value, edit) = (one, Edit::New);
        }
    }
    edit
}

/// Whichever of the two changed something.
pub(crate) fn either(a: Edit, b: Edit) -> Edit {
    if a == Edit::None { b } else { a }
}

/// Larger letters, for what matters most.
pub(crate) fn big(
    painter: &Painter,
    at: Pos2,
    anchor: Align2,
    text: impl Into<String>,
    size: f32,
    colour: Color32,
) {
    let size = (size * crate::optics::letters(painter)).max(size.min(8.0));
    painter.text(at, anchor, text.into(), FontId::proportional(size), colour);
}

/// On a phone, what follows starts a new row of the bar.
pub(crate) fn new_row_if_narrow(ui: &mut Ui) {
    if ui.max_rect().width() < 480.0 {
        ui.end_row();
    }
}

/// A straight arrow.
pub(crate) fn arrow(painter: &Painter, a: Pos2, b: Pos2, stroke: Stroke) {
    painter.arrow(a, b - a, stroke);
}
