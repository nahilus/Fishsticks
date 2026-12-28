//! The scenes: what stands on the table when they open.

use super::hands::Held;
use super::{About, Setup, Shown, TableLab, UM, WHOLE};
use crate::lab::Lab;
use crate::optics::boxed;
use fs_core::v3;
use fs_optics::table::{CELL, Piece, Shine, Table, What};
use fs_optics::{GLASSES, Kind, Slits};
use std::f64::consts::PI;

/// How wide a lamp looks from the table, where a lesson asks for one.
pub(super) const LAMP: f64 = 0.45;
const USUAL: f64 = 1.5e-14;

/// The scene opens this many steps after the lamp was lit, when the first waves
/// are behind the wall.
const LEAD: u64 = 300;

fn beam(nm: f64, half: f64, x: f64, y: f64) -> Piece {
    Piece::new(What::Beam { shine: Shine::One(nm * 1e-9), wide: 0.0, half: half * UM }, x, y)
}

/// Light over the whole height of the table.
fn flood(shine: Shine, x: f64, y: f64) -> Piece {
    Piece::new(What::Beam { shine, wide: 0.0, half: WHOLE }, x, y)
}

fn wall(count: usize, width: f64, apart: f64, x: f64, y: f64) -> Piece {
    let slits = Slits { count, width: width * UM, apart: apart * UM };
    Piece::new(What::Wall { slits, half: WHOLE }, x, y)
}

fn meter(half: f64, x: f64, y: f64) -> Piece {
    Piece::new(What::Meter { half: half * UM }, x, y)
}

/// Half of the height of a table with so many cells.
fn middle(cells: [usize; 2]) -> f64 {
    (cells[1] as f64 - 1.0) * CELL / 2.0 / UM
}

fn behind_a_wall(text: &'static str, slits: Piece, first: (Held, &'static str)) -> Setup {
    let cells = [360, 240];
    let lamp = flood(Shine::One(0.6 * UM), 1.9, middle(cells));
    Setup {
        text,
        table: Table::new(cells, vec![lamp, slits]),
        first,
        main: vec![0, 1],
        about: About::Slits,
        shown: Shown::Waves,
        far: true,
        speed: USUAL,
        lead: LEAD,
        gain: 1.0,
    }
}

pub fn one_slit() -> Box<dyn Lab> {
    boxed(TableLab::new(behind_a_wall(
        "A gap a few waves wide. Drag its edges: the narrower the gap, the wider the light spreads behind it.",
        wall(1, 2.4, 2.4, 4.0, middle([360, 240])),
        (Held::Edge(1, 0), "Drag this edge to make the gap narrower."),
    )))
}

pub(super) fn two_slits_setup() -> Setup {
    behind_a_wall(
        "Light goes through two narrow slits. Behind them the waves cross: in some directions they add up, \
         in others they cancel. The strip on the right shows what a screen far away would. Drag the slits, \
         or tap the light and swap the laser for a lamp.",
        wall(2, 0.8, 2.4, 4.0, middle([360, 240])),
        (Held::Slit(1, 1), "Drag this slit. What do the stripes do?"),
    )
}

pub fn two_slits() -> Box<dyn Lab> {
    boxed(TableLab::new(two_slits_setup()))
}

pub(super) fn lens_setup() -> Setup {
    let cells = [360, 240];
    let y = middle(cells);
    let kind = Kind::Lens { bends: [0.19 / UM, 0.0], high: 3.0 * UM, glass: GLASSES[0] };
    Setup {
        text: "Rays meet in a point, but light is a wave, and makes a spot. The spot shrinks when the waves are \
               shorter, or the lens is larger.",
        table: Table::new(
            cells,
            vec![flood(Shine::One(0.6 * UM), 1.9, y), Piece::new(What::Glass { kind, frame: WHOLE }, 4.2, y)],
        ),
        first: (Held::Rim(1), "Drag the rim. A smaller lens makes a wider spot."),
        main: vec![0, 1],
        about: About::Spot,
        shown: Shown::Waves,
        far: false,
        speed: USUAL,
        lead: LEAD,
        gain: 1.0,
    }
}

pub fn lens_waves() -> Box<dyn Lab> {
    let mut lab = TableLab::new(lens_setup());
    lab.rays = Some(std::rc::Rc::new(lab.table.rays()));
    boxed(lab)
}

/// A half mirror sends light into two arms, and brings it together again.
pub(super) fn arms_setup() -> Setup {
    let (x, y) = (5.5, 5.0);
    let table = Table::new(
        [300, 290],
        vec![
            beam(600.0, 3.0, 2.3, y),
            Piece::new(What::Coat { half: 3.4 * UM }, x, y).turned(-PI / 4.0),
            Piece::new(What::Mirror { half: 2.6 * UM }, x + 6.0, y),
            Piece::new(What::Mirror { half: 2.6 * UM }, x, y + 6.0).turned(PI / 2.0),
            meter(1.6, x, 1.9).turned(PI / 2.0),
        ],
    );
    Setup {
        text: "A half mirror splits a beam in two. Each half runs to a mirror and back, and then they meet. If \
               their ways differ by half a wave, no light is left for the meter. Drag a mirror by a hair: this \
               is how a length is measured to a small part of a wave.",
        table,
        first: (Held::Thing(2), "Drag this mirror a tiny bit. Watch the meter below."),
        main: vec![0],
        about: About::Arms,
        shown: Shown::Waves,
        far: false,
        speed: 4e-14,
        lead: 900,
        gain: 1.0,
    }
}

pub fn two_arms() -> Box<dyn Lab> {
    boxed(TableLab::new(arms_setup()))
}

pub(super) fn ether_setup() -> Setup {
    Setup {
        text: "Sound is carried by air, and wind changes how fast it goes. People once thought that light is \
               carried too, by an ether that fills space. The Earth flies through it, so there should be a \
               wind. Drag the arrow: an ether would make the two arms differ. In 1887 Michelson and Morley \
               looked for this, and saw nothing.",
        first: (Held::Wind, "Drag this arrow to let an ether wind blow. Compare the two meters."),
        about: About::Ether,
        ..arms_setup()
    }
}

pub fn ether() -> Box<dyn Lab> {
    let mut lab = TableLab::new(ether_setup());
    lab.wind = Some(v3(0.12, 0.0, 0.0));
    boxed(lab)
}

pub(super) fn grating_setup() -> Setup {
    let cells = [210, 280];
    let y = middle(cells);
    Setup {
        text: "Many slits side by side send each colour its own way. Every gas shines in colours of its own, so \
               the lines tell what is in a lamp, or in a star. Add slits, and the lines get sharper.",
        table: Table::new(cells, vec![flood(Shine::Gas(0), 2.0, y), wall(8, 0.5, 1.05, 3.0, y)]),
        first: (Held::Thing(0), "Tap the light and put another gas in the lamp."),
        main: vec![0, 1],
        about: About::Colours,
        shown: Shown::Waves,
        far: true,
        speed: USUAL,
        lead: LEAD,
        gain: 1.0,
    }
}

pub fn grating() -> Box<dyn Lab> {
    boxed(TableLab::new(grating_setup()))
}

pub(super) fn blue_sky_setup() -> Setup {
    let cells = [260, 220];
    let y = 5.5;
    let dust = What::Dust { half: [2.6 * UM, 1.2 * UM], count: 45, radius: 0.04 * UM, seed: 3 };
    let sun = What::Beam { shine: Shine::White, wide: 0.0, half: 2.2 * UM };
    Setup {
        text: "White sunlight meets air. Tiny bits throw short, blue waves aside far more than long, red ones. \
               Look from the side, and the air is blue. Look at the Sun through a lot of air, and it is red. \
               These bits are much larger than molecules of air, so that a few are enough, and the picture is \
               softened, as an eye far away would see it.",
        table: Table::new(
            cells,
            vec![
                Piece::new(sun, 2.0, y),
                Piece::new(dust, 5.8, y),
                meter(1.0, 6.4, 2.1).turned(PI / 2.0),
                meter(1.0, 10.6, y),
            ],
        ),
        first: (Held::Thing(3), "The colour in this ring is what an eye here would see. Drag it about."),
        main: vec![1],
        about: About::Sky,
        shown: Shown::Bright,
        far: false,
        speed: 2e-14,
        lead: LEAD,
        gain: 6.0,
    }
}

pub fn blue_sky() -> Box<dyn Lab> {
    boxed(TableLab::new(blue_sky_setup()))
}

pub(super) fn speckle_setup() -> Setup {
    let cells = [300, 240];
    let y = middle(cells);
    let rough = What::Rough { half: WHOLE, deep: 1.6 * UM, seed: 2 };
    Setup {
        text: "A laser spot on a wall sparkles with grains, and lamplight does not. Rough things send light on \
               from many places at once. With a laser all of it keeps step, and adds up here and cancels there. \
               A lamp shines from many spots that do not keep step, and their patterns wash each other out.",
        table: Table::new(cells, vec![flood(Shine::One(0.55 * UM), 1.9, y), Piece::new(rough, 3.7, y)]),
        first: (Held::Thing(0), "Tap the light, and swap the laser for a lamp."),
        main: vec![0, 1],
        about: About::Grains,
        shown: Shown::Bright,
        far: true,
        speed: 2e-14,
        lead: LEAD,
        gain: 1.0,
    }
}

pub fn speckle() -> Box<dyn Lab> {
    boxed(TableLab::new(speckle_setup()))
}
