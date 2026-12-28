//! An optical table for waves: lamps, walls with slits, glass, mirrors and more,
//! on one grid that solves Maxwell's equations. Every scene of light as a wave is
//! a list of what stands on it.
//!
//! Light that does not keep in step, such as two colours or two spots of a wide
//! lamp, does not make lasting patterns with each other. Each such part is a
//! `Strand` with a grid of its own, and an eye adds up their brightness.
//!
//! Places are measured from the lower left corner, in metres.

use crate::bench::{Bench, Colour, Fans, Kind, Polar, Ray, Thing, Trace};
use crate::flat::{Filling, Flat, Glow};
use crate::material::{AIR, GLASSES};
use crate::opening::{Printer, Slits, far_from};
use fs_core::complex::complex;
use fs_core::constants::NATURE;
use fs_core::math::{TAU, atan2, cos, exp, sin, turn};
use fs_core::random::Random;
use fs_core::{V3, v3};
use std::ops::Range;

const UM: f64 = 1e-6;
/// Side of a cell. Eight of them make the shortest wave.
pub const CELL: f64 = 0.05 * UM;
/// Cells in the layer at every side that soaks up light.
pub const LAYER: usize = 30;
/// From the middle of a wall or a mirror's silver to its face.
pub const THIN: f64 = 0.1 * UM;
/// Half as thick as a black card. It needs some depth to throw nothing back.
pub const CARD: f64 = 0.4 * UM;
/// The coat of a half mirror, and how thick it is so that half of the green light
/// goes through at 45° with its field along the coat.
const COAT: f64 = 2.0;
const COAT_THICK: f64 = 0.096 * UM;
/// A plate of rough glass is this thick where it is thickest.
pub const PLATE: f64 = 2.4 * UM;
/// Lamps get weaker at their edges over this much, so that a beam stays a beam.
const SOFT: f64 = 2.0 * UM;
/// What a point of light is as wide as.
const POINT: f64 = 0.08 * UM;
/// From a round wall out to the lamp around it.
pub const AROUND: f64 = 0.55 * UM;
/// Spots that stand for a wide lamp.
const SPOTS: usize = 7;
/// Most strands that a table takes.
pub const MOST_STRANDS: usize = 8;

/// Wavelengths that together stand for white light.
pub const WHITE: [f64; 7] = [430e-9, 465e-9, 500e-9, 535e-9, 570e-9, 610e-9, 655e-9];

/// A lamp filled with a gas, which sends out only some colours. How strong each
/// is differs from lamp to lamp, so these are rough.
#[derive(Debug, PartialEq)]
pub struct Gas {
    pub name: &'static str,
    /// Wavelengths, and their brightness beside the others.
    pub lines: &'static [(f64, f64)],
}

pub const GASES: [Gas; 5] = [
    Gas { name: "Hydrogen", lines: &[(656.3e-9, 1.0), (486.1e-9, 0.7), (434.0e-9, 0.5)] },
    Gas { name: "Helium", lines: &[(667.8e-9, 0.5), (587.6e-9, 1.0), (501.6e-9, 0.5), (447.1e-9, 0.6)] },
    Gas { name: "Neon", lines: &[(585.2e-9, 0.5), (614.3e-9, 0.8), (640.2e-9, 1.0), (703.2e-9, 0.4)] },
    Gas { name: "Sodium", lines: &[(589.3e-9, 1.0)] },
    Gas { name: "Mercury", lines: &[(578.0e-9, 0.6), (546.1e-9, 1.0), (435.8e-9, 0.8)] },
];

/// The colours in a lamp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shine {
    One(f64),
    White,
    /// Which of `GASES`.
    Gas(usize),
}

impl Shine {
    /// Wavelengths and their shares, which add up to 1.
    pub fn tones(self) -> Vec<(f64, f64)> {
        match self {
            Self::One(w) => vec![(w, 1.0)],
            Self::White => WHITE.iter().map(|&w| (w, 1.0 / WHITE.len() as f64)).collect(),
            Self::Gas(i) => {
                let all: f64 = GASES[i].lines.iter().map(|l| l.1).sum();
                GASES[i].lines.iter().map(|&(w, part)| (w, part / all)).collect()
            }
        }
    }
}

/// What a thing on the table is. In its own axes light usually comes from the
/// left. `half` is half of its height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    /// Sends a beam to the right. Where it is `wide`, an angle seen from where the
    /// light arrives, its spots do not keep step. A laser is not wide.
    Beam { shine: Shine, wide: f64, half: f64 },
    /// A point that sends round waves. It keeps step with nothing else.
    Point { wave: f64 },
    /// Metal with slits.
    Wall { slits: Slits, half: f64 },
    /// Of the kinds on a bench of rays, those of glass. Metal goes on for `frame`
    /// above and below a lens.
    Glass { kind: Kind, frame: f64 },
    /// Metal that shines on its left.
    Mirror { half: f64 },
    /// Lets half of the light through.
    Coat { half: f64 },
    /// Black.
    Card { half: f64 },
    /// Glass that is flat on the left and rough on the right, by `deep`.
    Rough { half: f64, deep: f64, seed: u64 },
    /// Bits of dust, spread at random over a box.
    Dust { half: [f64; 2], count: usize, radius: f64, seed: u64 },
    /// Tells how bright it is where it stands, and touches nothing.
    Meter { half: f64 },
    /// Slits all around a circle, in light that comes from every side.
    Ring { radius: f64, count: usize, width: f64, wave: f64 },
    /// A wall whose slits move.
    Moving(Printer),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub what: What,
    pub at: V3,
    /// Turned to the left by this much, in radians.
    pub angle: f64,
}

/// Rough glass changes its thickness from one place to the next one this far on.
const GRAIN: f64 = 0.45 * UM;

impl Piece {
    /// With its middle here, in micrometres.
    pub fn new(what: What, x: f64, y: f64) -> Self {
        Self { what, at: v3(x, y, 0.0) * UM, angle: 0.0 }
    }

    pub fn turned(self, angle: f64) -> Self {
        Self { angle, ..self }
    }

    pub fn inwards(&self, r: V3) -> V3 {
        turn(r - self.at, -self.angle)
    }

    pub fn outwards(&self, r: V3) -> V3 {
        self.at + turn(r, self.angle)
    }

    /// Whether light starts here.
    pub fn shines(&self) -> bool {
        matches!(self.what, What::Beam { .. } | What::Point { .. } | What::Ring { .. })
    }

    /// Half of a box in its own axes that holds all of it that light meets.
    pub fn half_box(&self) -> [f64; 2] {
        match self.what {
            What::Beam { .. } | What::Point { .. } | What::Meter { .. } => [0.0; 2],
            What::Wall { half, .. } | What::Coat { half } => [THIN, half],
            What::Glass { kind, frame } => {
                let points = kind.edges().into_iter().flat_map(|e| e.points(8));
                let size =
                    points.fold([THIN, 0.0], |s: [f64; 2], p| [s[0].max(p.x.abs()), s[1].max(p.y.abs())]);
                [size[0], size[1] + frame]
            }
            What::Mirror { half } => [2.0 * THIN, half],
            What::Card { half } => [CARD, half],
            What::Rough { half, .. } => [PLATE / 2.0, half],
            What::Dust { half: [w, h], radius, .. } => [w + radius, h + radius],
            What::Ring { radius, .. } => [radius + THIN; 2],
            What::Moving(p) => [THIN, p.tall / 2.0],
        }
    }

    /// Lower left and upper right corner of an upright box around it.
    fn bounds(&self) -> [V3; 2] {
        let [w, h] = self.half_box();
        let (c, s) = (cos(self.angle).abs(), sin(self.angle).abs());
        let half = v3(c * w + s * h, s * w + c * h, 0.0);
        [self.at - half, self.at + half]
    }

    /// Where the bits of dust are, in its own axes.
    pub fn bits(&self) -> Vec<V3> {
        let What::Dust { half: [w, h], count, seed, .. } = self.what else { return vec![] };
        let mut dice = Random::new(seed);
        (0..count).map(|_| v3(dice.range(-w, w), dice.range(-h, h), 0.0)).collect()
    }

    /// The rough face of glass from the bottom up, in its own axes.
    pub fn face(&self) -> Vec<V3> {
        let What::Rough { half, deep, seed } = self.what else { return vec![] };
        let mut dice = Random::new(seed);
        let count = (2.0 * half / GRAIN).ceil() as usize;
        let at = |i: usize| -half + 2.0 * half * i as f64 / count as f64;
        (0..=count).map(|i| v3(PLATE / 2.0 - dice.range(0.0, deep), at(i), 0.0)).collect()
    }
}

/// A piece with what takes a while to work out.
struct Solid {
    piece: Piece,
    bits: Vec<V3>,
    face: Vec<V3>,
}

impl Solid {
    /// What it puts at a place, for light of this wavelength.
    fn filling(&self, r: V3, wave: f64) -> Option<Filling> {
        let own = self.piece.inwards(r);
        let glass = || Filling::Clear(GLASSES[0].index(wave) / AIR);
        match self.piece.what {
            What::Beam { .. } | What::Point { .. } | What::Meter { .. } | What::Moving(_) => None,
            What::Wall { slits, half } => {
                (own.x.abs() < THIN && own.y.abs() < half && !slits.open(own.y)).then_some(Filling::Metal)
            }
            What::Glass { kind, frame } => {
                if Thing::new(kind, 0.0, 0.0).holds(own) {
                    return kind.glass().map(|g| Filling::Clear(g.index(wave) / AIR));
                }
                let Kind::Lens { high, .. } = kind else { return None };
                let framed = own.x.abs() < THIN && (high..high + frame).contains(&own.y.abs());
                framed.then_some(Filling::Metal)
            }
            What::Mirror { half } => {
                ((0.0..2.0 * THIN).contains(&own.x) && own.y.abs() < half).then_some(Filling::Metal)
            }
            What::Coat { half } => {
                (own.x.abs() < COAT_THICK / 2.0 && own.y.abs() < half).then_some(Filling::Clear(COAT))
            }
            What::Card { half } => {
                if own.x.abs() >= CARD || own.y.abs() >= half {
                    return None;
                }
                // Metal in the middle, under black that begins gently.
                let deep = 1.0 - own.x.abs() / CARD;
                let dark = Filling::Dark(16.0 / UM * deep * deep);
                Some(if own.x.abs() < 0.5 * THIN { Filling::Metal } else { dark })
            }
            What::Rough { half, .. } => {
                if own.y.abs() >= half || own.x < -PLATE / 2.0 {
                    return None;
                }
                let place = (own.y + half) / (2.0 * half) * (self.face.len() - 1) as f64;
                let i = (place as usize).min(self.face.len() - 2);
                let part = place - i as f64;
                let edge = self.face[i].x * (1.0 - part) + self.face[i + 1].x * part;
                (own.x < edge).then(glass)
            }
            What::Dust { radius, .. } => {
                let near = |b: &V3| (own - *b).length_squared() < radius * radius;
                self.bits.iter().any(near).then(glass)
            }
            What::Ring { radius, count, width, .. } => {
                if (own.length() - radius).abs() > 0.8 * THIN {
                    return None;
                }
                let each = TAU / count as f64;
                let turns = atan2(own.y, own.x) / each;
                let off = (turns - turns.round()).abs() * each * radius;
                (off > width / 2.0).then_some(Filling::Metal)
            }
        }
    }

    /// Boxes around its parts.
    fn boxes(&self) -> Vec<[V3; 2]> {
        let What::Dust { radius, .. } = self.piece.what else { return vec![self.piece.bounds()] };
        let half = v3(radius, radius, 0.0);
        self.bits.iter().map(|&b| self.piece.outwards(b)).map(|b| [b - half, b + half]).collect()
    }
}

/// Light that keeps in step with itself, and with no other strand.
#[derive(Clone, Debug)]
pub struct Strand {
    pub flat: Flat,
    /// Its share of the light. An eye sees the sum of share times brightness.
    pub share: f64,
    from: Source,
}

#[derive(Clone, Debug, PartialEq)]
struct Source {
    wave: f64,
    share: f64,
    /// Lamps in it, and how far off straight ahead a beam goes.
    lamps: Vec<usize>,
    tilt: f64,
}

impl Strand {
    pub fn wave(&self) -> f64 {
        self.from.wave
    }

    /// Angle from straight ahead at which a beam sets out.
    pub fn tilt(&self) -> f64 {
        self.from.tilt
    }

    /// Brightness very far to the right, in the direction whose sine is given. A
    /// beam of size 1 and height h gives h² straight ahead.
    pub fn far(&self) -> impl Fn(f64) -> f64 + use<> {
        let line: Vec<_> = self.flat.swing(0).iter().map(|&[a, b]| complex(a, b)).collect();
        let (step, wave) = (self.flat.side(), self.flat.glow.wave);
        move |sin| far_from(&line, step, wave, sin).square()
    }
}

/// A wall whose slits move: how far light had gone when the middle of the first
/// ring was written, and how open each height is now.
#[derive(Clone, Debug)]
struct Mover {
    first: f64,
    open: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct Table {
    cells: [usize; 2],
    things: Vec<Piece>,
    strands: Vec<Strand>,
    step: u64,
    /// The step of the last change by hand.
    since: u64,
    mover: Option<Mover>,
    /// Where rays through the first lens are closest together.
    focus: Option<V3>,
    /// Lamps send longer waves than they say, for the tests to catch.
    #[cfg(feature = "sabotage")]
    sabotage: bool,
}

/// Width over which a moving wall goes from shut to open. A sharper edge would
/// send out waves too short for the grid.
pub const SHUTS: f64 = 0.6 * UM;
/// How much more open it can get in a step. A hand changes the ring at once, and
/// a wall that jumps leaves ripples as small as the grid's cells.
const FASTEST: f64 = 0.1;
/// Least light between one ring and the next.
const GAP: f64 = 3.0 * UM;

impl Table {
    pub fn new(cells: [usize; 2], things: Vec<Piece>) -> Self {
        let mut table = Self {
            cells,
            things,
            strands: vec![],
            step: 0,
            since: 0,
            mover: None,
            focus: None,
            #[cfg(feature = "sabotage")]
            sabotage: false,
        };
        table.lay();
        table
    }

    #[cfg(feature = "sabotage")]
    pub fn sabotage(mut self) -> Self {
        self.sabotage = true;
        self.lay();
        self
    }

    /// The wavelength that a lamp really sends.
    fn sent(&self, wave: f64) -> f64 {
        #[cfg(feature = "sabotage")]
        if self.sabotage {
            return 1.2 * wave;
        }
        wave
    }

    pub fn things(&self) -> &[Piece] {
        &self.things
    }

    /// Change what stands there. The light goes on.
    pub fn change<T>(&mut self, how: impl FnOnce(&mut Vec<Piece>) -> T) -> T {
        let before = self.things.clone();
        let answer = how(&mut self.things);
        // Meters touch nothing, so moving one lets everything else be.
        let real = |all: &[Piece]| -> Vec<Piece> {
            all.iter().filter(|p| !matches!(p.what, What::Meter { .. })).copied().collect()
        };
        if real(&before) != real(&self.things) || before.len() != self.things.len() {
            self.lay();
        }
        answer
    }

    /// Every strand of light that the lamps send.
    fn sources(&self) -> Vec<Source> {
        let mut all: Vec<Source> = vec![];
        for (i, piece) in self.things.iter().enumerate() {
            let own = |wave: f64, share: f64, tilt: f64| Source { wave, share, tilt, lamps: vec![i] };
            match piece.what {
                What::Beam { shine: Shine::One(wave), wide, .. } if wide > 0.0 => {
                    for k in 0..SPOTS {
                        let tilt = wide * ((k as f64 + 0.5) / SPOTS as f64 - 0.5);
                        all.push(own(wave, 1.0 / SPOTS as f64, tilt));
                    }
                }
                // Lasers of the same colour keep step.
                What::Beam { shine: Shine::One(wave), .. } | What::Ring { wave, .. } => {
                    let steady = |s: &&mut Source| {
                        s.wave == wave && s.tilt == 0.0 && s.lamps.iter().all(|&l| self.keeps_step(l))
                    };
                    match all.iter_mut().find(steady) {
                        Some(s) => s.lamps.push(i),
                        None => all.push(own(wave, 1.0, 0.0)),
                    }
                }
                What::Beam { shine, .. } => {
                    all.extend(shine.tones().into_iter().map(|(w, s)| own(w, s, 0.0)))
                }
                What::Point { wave } => all.push(own(wave, 1.0, 0.0)),
                _ => {}
            }
        }
        if all.is_empty() {
            all.push(Source { wave: 0.6 * UM, share: 1.0, lamps: vec![], tilt: 0.0 });
        }
        all.truncate(MOST_STRANDS);
        all
    }

    fn keeps_step(&self, lamp: usize) -> bool {
        match self.things[lamp].what {
            What::Beam { shine: Shine::One(_), wide, .. } => wide == 0.0,
            What::Ring { .. } => true,
            _ => false,
        }
    }

    /// Whether there is room for the strands of one more piece.
    pub fn takes(&self, piece: Piece) -> bool {
        let mut more = self.things.clone();
        more.push(piece);
        let count = |things: &[Piece]| -> usize {
            let one = |p: &Piece| match p.what {
                What::Beam { shine: Shine::One(_), wide, .. } => {
                    if wide > 0.0 {
                        SPOTS
                    } else {
                        1
                    }
                }
                What::Beam { shine, .. } => shine.tones().len(),
                What::Point { .. } | What::Ring { .. } => 1,
                _ => 0,
            };
            things.iter().map(one).sum()
        };
        !piece.shines() || count(&more) <= MOST_STRANDS
    }

    /// Put everything on the grids.
    fn lay(&mut self) {
        let sources = self.sources();
        let peak = 1.0;
        let blank = |wave: f64| Flat::new(self.cells, CELL, LAYER, Glow { at: 0.0, wave, peak });
        let old = std::mem::take(&mut self.strands);
        let solid = |p: &Piece| Solid { piece: *p, bits: p.bits(), face: p.face() };
        let solids: Vec<Solid> = self.things.iter().filter(|p| p.half_box()[1] > 0.0).map(solid).collect();
        let boxes: Vec<[V3; 2]> = solids.iter().flat_map(Solid::boxes).collect();
        let behind = self.behind();
        self.focus = self.narrowest();
        for (i, from) in sources.into_iter().enumerate() {
            // Light that is on its way stays on its way, whatever comes after it.
            let mut flat = old.get(i).or(old.first()).map_or_else(|| blank(from.wave), |s| s.flat.clone());
            flat.shine(Glow { at: 0.0, wave: self.sent(from.wave), peak });
            flat.light(self.currents(&from));
            // What lies on top counts.
            flat.fill_near(&boxes, |r| {
                let on = solids.iter().rev().find_map(|s| s.filling(r, from.wave));
                on.unwrap_or(Filling::Clear(1.0))
            });
            flat.forget();
            flat.watch(behind);
            if let Some(focus) = self.focus {
                flat.watch(focus.x);
            }
            self.strands.push(Strand { flat, share: from.share, from });
        }
        self.since = self.step;
        let moves = self.printer().is_some();
        if !moves {
            self.mover = None;
            self.strands.iter_mut().for_each(|s| s.flat.leave_open());
        } else if self.mover.is_none() {
            self.mover = Some(Mover { first: 0.0, open: vec![0.0; self.cells[1]] });
        }
    }

    /// Currents for each cell of the lamps in a strand.
    fn currents(&self, from: &Source) -> Vec<Vec<(usize, [f64; 2])>> {
        let [nx, ny] = self.cells;
        let mut rows = vec![vec![]; ny];
        let k = TAU / self.sent(from.wave);
        for &l in &from.lamps {
            let piece = self.things[l];
            for (j, row) in rows.iter_mut().enumerate() {
                for i in 1..nx - 1 {
                    let own = piece.inwards(v3(i as f64, j as f64, 0.0) * CELL);
                    let mut both = [0.0; 2];
                    let mut add = |size: f64, phase: f64| {
                        both[0] += size * cos(phase);
                        both[1] += size * sin(phase);
                    };
                    // A sheet about a cell thick, whose parts add up to one but for
                    // what they lose by being a little out of step.
                    let full = exp(k * CELL * k * CELL / 4.0) / (TAU / 2.0).sqrt();
                    let sheet = |off: f64| exp(-(off / CELL) * (off / CELL)) * full;
                    match piece.what {
                        What::Beam { half, .. } => {
                            if own.x.abs() > from.wave / 8.0 + 4.0 * CELL || own.y.abs() >= half {
                                continue;
                            }
                            let soft = SOFT.min(half);
                            let edge = ((half - own.y.abs()) / soft).min(1.0);
                            let size = edge * edge * (3.0 - 2.0 * edge);
                            // Two sheets a quarter of a wave apart add up on one
                            // side, and cancel on the other.
                            for side in [-1.0, 1.0] {
                                let share = 0.5 * size * sheet(own.x - side * from.wave / 8.0);
                                add(share, k * own.y * sin(from.tilt) - side * TAU / 8.0);
                            }
                        }
                        What::Ring { radius, .. } => add(sheet(own.length() - radius - AROUND), 0.0),
                        What::Point { .. } => {
                            let part = own.length() / POINT;
                            // As bright as a beam some 2 µm away.
                            add(3.2 * exp(-part * part), 0.0);
                        }
                        _ => {}
                    }
                    if both[0].abs() + both[1].abs() > 1e-6 {
                        row.push((i, both));
                    }
                }
            }
        }
        rows
    }

    /// Just behind all that light meets.
    fn behind(&self) -> f64 {
        let solid = self.things.iter().filter(|p| p.half_box()[1] > 0.0);
        let last = solid.map(|p| p.bounds()[1].x).fold(0.0, f64::max);
        let lamp = self.things.iter().filter(|p| p.shines()).map(|p| p.at.x + 0.3 * UM).fold(0.0, f64::max);
        (last.max(lamp) + 0.2 * UM).min((self.cells[0] - LAYER) as f64 * CELL)
    }

    // ---- time

    pub fn step(&mut self) {
        if let (Some(mut mover), Some((at, printer))) = (self.mover.take(), self.printer()) {
            let way = self.way_since(mover.first);
            for (j, open) in mover.open.iter_mut().enumerate() {
                let wanted = printer.open(way, j as f64 * CELL - at.y, SHUTS);
                *open += (wanted - *open).clamp(-FASTEST, FASTEST);
            }
            let columns = Self::columns(at.x);
            self.strands.iter_mut().for_each(|s| s.flat.shutter(columns.clone(), mover.open.clone()));
            self.mover = Some(mover);
        }
        self.strands.iter_mut().for_each(|s| s.flat.step());
        self.step += 1;
    }

    pub fn run(&mut self, steps: u64) {
        (0..steps).for_each(|_| self.step());
    }

    pub fn step_size(&self) -> f64 {
        self.strands[0].flat.step_size()
    }

    pub fn step_number(&self) -> u64 {
        self.step
    }

    /// How far light has gone since the table was made.
    pub fn gone(&self) -> f64 {
        self.step as f64 * self.step_size() * NATURE.c
    }

    /// How far light has gone since something was last changed by hand.
    pub fn since(&self) -> f64 {
        (self.step - self.since) as f64 * self.step_size() * NATURE.c
    }

    /// Whether light has crossed the table since the last change, and more than
    /// once if something can throw it back.
    pub fn settled(&self) -> bool {
        let size = self.size();
        let back = |p: &Piece| matches!(p.what, What::Mirror { .. } | What::Coat { .. } | What::Ring { .. });
        let ways = if self.things.iter().any(back) { 1.6 } else { 0.87 };
        self.since() > ways * (size.x + size.y)
    }

    // ---- a wall that moves

    /// The wall whose slits move, if there is one, and where it stands.
    pub fn printer(&self) -> Option<(V3, Printer)> {
        self.things.iter().find_map(|p| match p.what {
            What::Moving(printer) => Some((p.at, printer)),
            _ => None,
        })
    }

    /// The shutter is three cells thick.
    fn columns(x: f64) -> Range<usize> {
        let middle = (x / CELL).round() as usize;
        middle - 1..middle + 2
    }

    /// From one ring to the next: whole steps, and as nearly as possible whole
    /// waves. The slits then meet the same part of the wave each time, and draw the
    /// same ring.
    pub fn every(&self) -> f64 {
        let Some((_, printer)) = self.printer() else { return f64::INFINITY };
        let (step, wave) = (self.step_size() * NATURE.c, self.strands[0].wave());
        let least = ((2.0 * printer.half() + GAP) / wave).ceil();
        let steps = |more: u32| (least + f64::from(more)) * wave / step;
        let off = |more: &u32| (steps(*more) - steps(*more).round()).abs();
        let best = (0..8).min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or(0);
        steps(best).round() * step
    }

    fn way_since(&self, first: f64) -> f64 {
        let half = self.every() / 2.0;
        (self.gone() - first + half).rem_euclid(self.every()) - half
    }

    /// Way of light since the middle of the present ring was written. Below zero
    /// it is still to come.
    pub fn way(&self) -> f64 {
        self.way_since(self.first())
    }

    /// How far light had gone when the middle of the first ring was written.
    pub fn first(&self) -> f64 {
        self.mover.as_ref().map_or(0.0, |m| m.first)
    }

    /// Write the middle of the first ring when light has gone this far.
    pub fn start_ring(&mut self, first: f64) {
        self.mover.iter_mut().for_each(|m| m.first = first);
    }

    // ---- reading

    pub fn cells(&self) -> [usize; 2] {
        self.cells
    }

    pub fn size(&self) -> V3 {
        v3((self.cells[0] - 1) as f64, (self.cells[1] - 1) as f64, 0.0) * CELL
    }

    /// Width of the layer at the sides that soaks up light.
    pub fn margin(&self) -> f64 {
        LAYER as f64 * CELL
    }

    pub fn strands(&self) -> &[Strand] {
        &self.strands
    }

    pub fn energy(&self) -> f64 {
        self.strands.iter().map(|s| s.share * s.flat.energy()).sum()
    }

    /// Brightness everywhere, all strands together, over that of a lamp.
    pub fn brightness(&self) -> Vec<f64> {
        let mut all = vec![0.0; self.cells[0] * self.cells[1]];
        for s in &self.strands {
            all.iter_mut().zip(s.flat.brightness()).for_each(|(a, b)| *a += s.share * b);
        }
        all
    }

    /// What a meter shows of each strand, over what a beam has.
    pub fn meter(&self, piece: &Piece) -> Vec<f64> {
        let What::Meter { half } = piece.what else { return vec![] };
        let [nx, ny] = self.cells;
        let count = (half / CELL).round() as i32;
        let cell = |i: i32| {
            let r = piece.outwards(v3(0.0, f64::from(i) * CELL, 0.0)) / CELL;
            let inside = |x: f64, n: usize| (x.round().max(1.0) as usize).min(n - 2);
            inside(r.x, nx) + nx * inside(r.y, ny)
        };
        let cells: Vec<usize> = (-count..=count).map(cell).collect();
        let one = |s: &Strand| {
            let bright = s.flat.bright();
            cells.iter().map(|&c| bright(c)).sum::<f64>() / cells.len() as f64
        };
        self.strands.iter().map(one).collect()
    }

    /// The same table for rays: what they would do if light had no waves.
    pub fn rays(&self) -> Trace {
        let mut things = vec![];
        for p in &self.things {
            let own = |x: f64, y: f64| p.outwards(v3(x, y, 0.0));
            let mut put = |kind, at| things.push(Thing { kind, at, angle: p.angle });
            let mut stop = |from: f64, to: f64| {
                put(Kind::Stop { high: (to - from) / 2.0 }, own(0.0, (from + to) / 2.0));
            };
            match p.what {
                What::Beam { shine, half, .. } => {
                    let high = half.min(self.size().y / 2.0 - self.margin());
                    let fan = Fans::Level { width: 1.9 * high, count: 11 };
                    let wave = shine.tones()[0].0;
                    put(Kind::Lamp { colour: Colour::One(wave), polar: Polar::Across, fan }, p.at);
                }
                What::Wall { slits, half } => {
                    let mut from = -half;
                    for i in 0..slits.count {
                        stop(from, slits.middle(i) - slits.width / 2.0);
                        from = slits.middle(i) + slits.width / 2.0;
                    }
                    stop(from, half);
                }
                What::Glass { kind, frame } => {
                    if let (Kind::Lens { high, .. }, true) = (kind, frame > 0.0) {
                        stop(-high - frame, -high);
                        stop(high, high + frame);
                    }
                    put(kind, p.at);
                }
                What::Mirror { half } => put(Kind::Mirror { bend: 0.0, high: half }, p.at),
                What::Card { half } => stop(-half, half),
                _ => {}
            }
        }
        Bench::new(1e-5, things).trace()
    }

    /// Where the rays through the first lens are closest together. Light passes
    /// there through the second watched column.
    pub fn focus(&self) -> Option<V3> {
        self.focus
    }

    fn narrowest(&self) -> Option<V3> {
        let is_lens = |p: &&Piece| matches!(p.what, What::Glass { kind: Kind::Lens { .. }, .. });
        let lens = self.things.iter().find(is_lens).filter(|p| p.angle == 0.0)?;
        let trace = self.rays();
        // The least sum of squares of y = a + bx over the rays that went through.
        let (mut n, mut a, mut b, mut ab, mut bb) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let near = |r: &&Ray| {
            r.leaves && r.depth == 2 && r.way.x > 0.0 && r.from.x > lens.at.x && r.from.x < lens.at.x + PLATE
        };
        for r in trace.rays.iter().filter(near) {
            let slope = r.way.y / r.way.x;
            let height = r.from.y - lens.at.y - slope * (r.from.x - lens.at.x);
            (n, a, b) = (n + 1.0, a + height, b + slope);
            (ab, bb) = (ab + height * slope, bb + slope * slope);
        }
        if n < 3.0 {
            return None;
        }
        let away = -(ab - a * b / n) / (bb - b * b / n);
        let last = self.size().x - self.margin() - lens.at.x;
        (away > UM && away < last).then(|| lens.at + v3(away, (a + b * away) / n, 0.0))
    }

    /// The two arms of Michelson's instrument, if that is what stands here.
    pub fn arms(&self) -> Option<Arms> {
        let one = |is: fn(&What) -> bool| {
            let mut all = self.things.iter().filter(|p| is(&p.what));
            all.next().filter(|_| all.next().is_none())
        };
        let lamp = one(|w| matches!(w, What::Beam { .. }))?;
        let coat = one(|w| matches!(w, What::Coat { .. }))?;
        let meter = one(|w| matches!(w, What::Meter { .. }))?;
        let mirrors: Vec<&Piece> =
            self.things.iter().filter(|p| matches!(p.what, What::Mirror { .. })).collect();
        // Nothing else in the way.
        if self.things.len() != 5 || mirrors.len() != 2 {
            return None;
        }
        let near = |a: f64, b: f64| (a - b).abs() < 1e-3;
        let level = |a: f64, b: f64| (a - b).abs() < 0.5 * UM;
        let across = |p: &&&Piece| near(p.angle, 0.0) && level(p.at.y, coat.at.y) && p.at.x > coat.at.x;
        let up = |p: &&&Piece| near(p.angle, TAU / 4.0) && level(p.at.x, coat.at.x) && p.at.y > coat.at.y;
        let (across, up) = (mirrors.iter().find(across)?, mirrors.iter().find(up)?);
        let right = near(lamp.angle, 0.0) && level(lamp.at.y, coat.at.y) && lamp.at.x < coat.at.x;
        let below =
            level(meter.at.x, coat.at.x) && meter.at.y < coat.at.y && near(meter.angle.abs(), TAU / 4.0);
        (right && below && near(coat.angle, -TAU / 8.0)).then_some(Arms {
            across: across.at.x - coat.at.x,
            up: up.at.y - coat.at.y,
            meter: *meter,
        })
    }
}

/// From the half mirror to the mirror to the right of it and above it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arms {
    pub across: f64,
    pub up: f64,
    pub meter: Piece,
}

impl Arms {
    /// How many waves further light goes in the arm to the right. With `wind`, in
    /// parts of the speed of light, this is what an ether would do that blows
    /// through the table and carries light along, as air does with sound.
    pub fn ahead(&self, wave: f64, wind: V3) -> f64 {
        // To and fro along x: light keeps its course against a wind from the side,
        // and gains less with the wind than it loses against it.
        let time = |long: f64, along: f64| {
            let (all, side) = (wind.length_squared(), wind.length_squared() - along * along);
            2.0 * long * (1.0 - side).sqrt() / (1.0 - all)
        };
        (time(self.across, wind.x) - time(self.up, wind.y)) / wave
    }
}
