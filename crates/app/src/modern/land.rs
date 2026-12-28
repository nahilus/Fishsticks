//! The landscape bench in one direction. Every scene here is the same bench with
//! other things on it: ground to draw with a finger, hills and wells from the
//! bar, an electron as a wave, the energies it may have, and an eye to look
//! where it is. See docs/engine/quantum.md.

use super::{BLUE, GOOD, HALF, HIGH, Hand, SUN, big, choose, either, new_row_if_narrow};
use crate::camera::Camera;
use crate::icons::{Icon, button};
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, NIGHT, Paper, dashes, handle, words};
use crate::waves::{slide, toggle};
use eframe::egui::{
    Align2, Color32, Mesh, Painter, Pos2, Rect, Shape as Drawn, Stroke, StrokeKind, Ui, Vec2,
};
use fs_core::constants::{ELECTRON_MASS as M, EV};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_track};
use fs_quantum::track::{Track, bond};
use fs_quantum::{HBAR, Scale, Shape, Start, Thing};
use std::rc::Rc;

const NM: f64 = 1e-9;
/// The picture: half its width, and where its lowest and highest energy are.
const WIDE: f64 = 6.0;
const FOOT: f64 = -4.1;
const TOP: f64 = 3.9;
pub const EARTH: Color32 = Color32::from_rgb(0x3E, 0x4C, 0x48);
/// A nucleus.
const RED: Color32 = Color32::from_rgb(0xE2, 0x57, 0x4C);
/// The panel over the upper part: its foot.
const PANEL: f64 = 0.9;
/// How finely the eye looks.
const FINE: f64 = 0.08 * NM;
/// Pits of a metal: how far apart, how wide, and how deep in eV.
const PITS: [f64; 3] = [0.4 * NM, 0.2 * NM, 14.0];
/// More levels than this have no knobs and no waves of their own.
const FEW: usize = 8;

/// What makes one scene differ from another, besides what stands on the bench.
#[derive(Clone, Copy)]
struct Look {
    about: &'static str,
    /// The scale in the lower left corner.
    size: &'static str,
    hint: &'static str,
    /// Where the hint points: a part of the width, and an energy in eV.
    first: [f64; 2],
    /// Energies at the foot and at the top, in eV.
    range: [f64; 2],
    /// How tall the wave is drawn: units for a chance of 1 per nm.
    tall: f64,
    speed: f64,
    observer: &'static str,
}

/// The upper panel.
#[derive(Clone, Copy, PartialEq)]
enum Panel {
    None,
    /// How fast it may be going, with the spreads.
    Momentum,
    /// The energy of two atoms against their distance.
    Bond,
}

/// Ready-made valleys.
#[derive(Clone, Copy, PartialEq)]
enum Valley {
    Two,
    Box,
    Spring,
    Well,
    Own,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Grip {
    /// The top of a thing: where it is, and how high.
    Top(usize),
    Side(usize),
    /// Where the finger was while it draws: metres and joules.
    Ground(f64, f64),
    /// The electron: its middle, or how wide it is.
    Middle,
    Width,
}

#[derive(Clone)]
pub struct Land {
    track: Track,
    look: Look,
    panel: Panel,
    /// Ready-made valleys are offered.
    valley: Option<Valley>,
    /// Atoms of a metal, and electrons that each of them gives.
    metal: Option<[usize; 2]>,
    /// Where the eye found it, and when.
    seen: Option<(f64, u64)>,
    curve: Rc<Vec<[f64; 2]>>,
    hand: Hand<Grip>,
}

fn land(track: Track, look: Look) -> Land {
    Land {
        track,
        look,
        panel: Panel::None,
        valley: None,
        metal: None,
        seen: None,
        curve: Rc::default(),
        hand: Hand::default(),
    }
}

// ---- the scenes

pub fn trap() -> Box<dyn Lab> {
    let scale = Scale { points: 199, side: 0.01 * NM, step: 2e-17, levels: 6 };
    let start = Start { at: 0.51 * NM, wide: 0.14 * NM, energy: 0.3 * EV };
    let track = Track::new(scale, 0.0, vec![], false, start);
    let look = Look {
        about: "An electron in a trap is a wave, and only waves that fit can stay. So its energy can only have \
                certain values, the lines. Draw your own valley with a finger, or tap a number to put it on a \
                line.",
        size: "2 nm wide, about ten atoms",
        hint: "Draw here with a finger to shape the valley",
        first: [0.78, 0.4],
        range: [-1.2, 4.2],
        tall: 0.65,
        speed: 4e-15,
        observer: "Trap",
    };
    let mut lab = land(track, look);
    lab.valley = Some(Valley::Two);
    lab.shape(Valley::Two);
    lab.track.throw();
    Box::new(lab)
}

/// The middle of the hill at first.
const HILL: f64 = 6.7 * NM;

pub fn tunnel() -> Box<dyn Lab> {
    let scale = Scale { points: 499, side: 0.025 * NM, step: 4e-17, levels: 4 };
    let hill = Thing::new(Shape::Block, HILL, 0.45 * NM, 1.5 * EV);
    let start = Start { at: 2.4 * NM, wide: 0.75 * NM, energy: EV };
    let mut track = Track::new(scale, 0.0, vec![hill], true, start);
    track.roll(true);
    track.throw();
    let look = Look {
        about: "A ball without enough energy rolls back from a hill, always. An electron is a wave, which fades \
                inside the hill but may not be gone at the far side. Phones and USB sticks store data this way. \
                Drag the hill thinner.",
        size: "12 nm wide",
        hint: "Drag this side in. How thin until it gets through?",
        first: [(HILL + 0.225 * NM) / (12.5 * NM), 0.75],
        range: [-0.7, 2.7],
        tall: 4.2,
        speed: 5e-15,
        observer: "Hill",
    };
    Box::new(land(track, look))
}

pub fn squeeze() -> Box<dyn Lab> {
    let scale = Scale { points: 499, side: 0.025 * NM, step: 4e-17, levels: 4 };
    let start = Start { at: 6.25 * NM, wide: 0.8 * NM, energy: 0.0 };
    let track = Track::new(scale, 0.0, vec![], true, start);
    let look = Look {
        about: "The lower wave says where the electron may be. The upper one says how fast it may be going. \
                Squeeze one, and the other gets wider: both at once can never be sharp. Let go, and see how \
                fast it flies apart.",
        size: "12 nm wide",
        hint: "Squeeze the electron, then let go",
        first: [(6.25 + 0.8) / 12.5, 0.6],
        range: [-2.4, 5.0],
        tall: 1.0,
        speed: 5e-15,
        observer: "Lab",
    };
    let mut lab = land(track, look);
    lab.panel = Panel::Momentum;
    Box::new(lab)
}

const MOLECULE: Scale = Scale { points: 299, side: 0.004 * NM, step: 1e-17, levels: 2 };

pub fn molecule() -> Box<dyn Lab> {
    let start = Start { at: 0.6 * NM, wide: 0.08 * NM, energy: 0.0 };
    let atoms = [0.47, 0.73].map(|x| Thing::atom(x * NM));
    let mut track = Track::new(MOLECULE, 0.0, atoms.to_vec(), false, start);
    track.settle(0);
    track.loose = true;
    let look = Look {
        about: "Two hydrogen nuclei push each other away, yet one electron holds them together. Its wave has \
                more room if it is around both, and that takes less energy. Pull the nuclei apart, or press \
                them together, and let go.",
        size: "1.2 nm wide. The nuclei are free to move along it",
        hint: "Pull this nucleus away and let go",
        first: [0.73 / 1.2, 0.0],
        range: [-38.0, 34.0],
        tall: 0.24,
        speed: 5e-15,
        observer: "Lab",
    };
    let mut lab = land(track, look);
    lab.panel = Panel::Bond;
    lab.curve = Rc::new(
        (3..=50)
            .map(|k| {
                let d = f64::from(k) * 0.01 * NM;
                [d, bond(MOLECULE, d)]
            })
            .collect(),
    );
    Box::new(lab)
}

pub fn metal() -> Box<dyn Lab> {
    let scale = Scale { points: 440, side: 0.01 * NM, step: 2e-17, levels: 22 };
    let start = Start { at: 0.0, wide: 0.05 * NM, energy: 0.0 };
    let track = Track::new(scale, 0.0, vec![], false, start);
    let look = Look {
        about: "One atom gives its electron a few sharp energies. Put more atoms beside it, and each energy \
                becomes many, close together: a band. If a band is only half full, the smallest push moves \
                electrons on. That is a metal.",
        size: "Atoms 0.4 nm apart. The cloud is one electron, let go on the first atom",
        hint: "Add atoms one by one. What happens to the lines?",
        first: [0.5, -4.5],
        range: [-15.5, 4.0],
        tall: 0.30,
        speed: 4e-15,
        observer: "Lab",
    };
    let mut lab = land(track, look);
    lab.metal = Some([2, 1]);
    lab.build();
    Box::new(lab)
}

// ---- what they do

impl Land {
    /// Where an energy is drawn, and which energy is drawn there.
    fn high(&self, energy: f64) -> f64 {
        let [low, top] = self.look.range;
        FOOT + (TOP - FOOT) * (energy / EV - low) / (top - low)
    }

    fn energy(&self, y: f64) -> f64 {
        let [low, top] = self.look.range;
        (low + (y - FOOT) / (TOP - FOOT) * (top - low)).clamp(low + 0.02 * (top - low), top) * EV
    }

    fn along(&self, x: f64) -> f64 {
        WIDE * (2.0 * x / self.track.width() - 1.0)
    }

    fn place_at(&self, x: f64) -> f64 {
        ((x / WIDE + 1.0) / 2.0).clamp(0.0, 1.0) * self.track.width()
    }

    /// Ready-made things for the trap.
    fn shape(&mut self, valley: Valley) {
        let wide = self.track.width();
        let one = |shape, w, high| vec![Thing::new(shape, 0.5 * wide, w * wide, high * EV)];
        let (ground, things) = match valley {
            Valley::Two => (0.0, one(Shape::Round, 0.22, 1.6)),
            Valley::Box => (0.0, vec![]),
            Valley::Spring => (0.0, one(Shape::Bowl, 1.0, 4.0)),
            Valley::Well => (2.0, one(Shape::Block, 0.5, -2.0)),
            Valley::Own => return,
        };
        self.track.set_up(ground * EV, things);
        self.valley = Some(valley);
        let left = if valley == Valley::Well { 0.4 } else { 0.255 };
        self.track.start.at = left * wide;
    }

    /// The atoms of the metal.
    fn build(&mut self) {
        let Some([count, _]) = self.metal else { return };
        let [gap, wide, deep] = PITS;
        let first = 0.5 * self.track.width() - 0.5 * gap * (count - 1) as f64;
        let pit = |i: usize| Thing::new(Shape::Block, first + gap * i as f64, wide, -deep * EV);
        self.track.set_up(0.0, (0..count).map(pit).collect());
        self.track.start.at = first;
        self.track.throw();
        if count == 1 {
            self.track.settle(0);
        }
    }

    /// Electrons that sit on the levels from the lowest up, two on each.
    fn crowd(&self) -> usize {
        match (self.metal, self.panel) {
            (Some([_, each]), _) => each * self.track.things().iter().filter(|t| t.high < 0.0).count(),
            (_, Panel::Bond) => 1,
            _ => 0,
        }
    }

    /// Where the grip of a thing is: its top, and its side if it has one.
    fn grips(&self, i: usize) -> [Option<V3>; 2] {
        let t = &self.track.things()[i];
        let at = |x: f64, e: f64| v3(self.along(x), self.high(e), 0.0);
        let ground = self.track.ground();
        let k = (t.at / self.track.scale().side) as usize;
        let floor = ground[k.clamp(1, ground.len()) - 1];
        match t.shape {
            Shape::Atom => [Some(at(t.at, 0.0)), None],
            Shape::Bowl => [Some(at(t.at, floor)), Some(at(t.at + 0.5 * t.wide, floor + t.high))],
            Shape::Block | Shape::Round => {
                let part = if t.shape == Shape::Round { 0.75 } else { 0.5 };
                let side = 0.5 * t.wide * if t.shape == Shape::Round { 0.5 } else { 1.0 };
                [Some(at(t.at, floor + t.high)), Some(at(t.at + side, floor + part * t.high))]
            }
        }
    }

    /// Things of a metal go together, and have no grips of their own.
    fn has_grips(&self) -> bool {
        self.metal.is_none()
    }

    fn cloud_base(&self) -> f64 {
        let line = self.track.line();
        // Of what is still on the bench.
        self.high(line.mean_energy() / line.probability())
    }

    /// The electron's middle and its edge, one spread to the right.
    fn holds(&self) -> [V3; 2] {
        let [middle, wide] = self.track.spread();
        let y = self.cloud_base() - 0.3;
        [v3(self.along(middle), y, 0.0), v3(self.along(middle + wide).min(WIDE + 0.4), y, 0.0)]
    }

    /// Something was changed by hand.
    fn changed(&mut self) {
        self.seen = None;
        if self.track.is_open() {
            // Those that fly are counted afresh.
            self.track.found = [0; 2];
            self.track.throw();
        }
    }

    /// The far side of what is in the way.
    fn far_side(&self) -> Option<f64> {
        let sides = self.track.things().iter().map(|t| t.at + 0.5 * t.wide);
        sides.max_by(f64::total_cmp).filter(|_| self.track.is_open())
    }

    fn draw_ground(&self, p: &Paper, painter: &Painter) {
        let mut ground = Mesh::default();
        let mut line = vec![];
        let bottom = -HALF.y;
        let energy = self.track.energy();
        for i in 0..=energy.len() + 1 {
            let u = energy[i.saturating_sub(1).min(energy.len() - 1)];
            let x = self.along(i as f64 * self.track.scale().side);
            let y = self.high(u).clamp(bottom, 2.0 * TOP);
            ground.colored_vertex(p.at(v3(x, bottom, 0.0)), EARTH);
            ground.colored_vertex(p.at(v3(x, y, 0.0)), EARTH);
            line.push(p.at(v3(x, y, 0.0)));
            if i > 0 {
                let k = 2 * i as u32;
                ground.add_triangle(k - 2, k - 1, k);
                ground.add_triangle(k - 1, k, k + 1);
            }
        }
        painter.add(Drawn::mesh(ground));
        painter.line(line, Stroke::new(2.0, CHALK));
        if !self.track.is_open() {
            for s in [-1.0, 1.0] {
                let a = p.at(v3(s * WIDE, bottom, 0.0));
                let b = p.at(v3(s * (WIDE + 0.09), TOP + 0.4, 0.0));
                painter.rect_filled(Rect::from_two_pos(a, b), 0.0, CHALK);
            }
        }
    }

    fn draw_cloud(&self, p: &Paper, painter: &Painter) {
        let base = self.cloud_base();
        let mut cloud = Mesh::default();
        let mut edge = vec![];
        for (i, z) in self.track.psi().iter().enumerate() {
            let x = self.along(self.track.place(i));
            let y = base + self.look.tall * z.square() * NM;
            cloud.colored_vertex(p.at(v3(x, base, 0.0)), BLUE.gamma_multiply(0.15));
            cloud.colored_vertex(p.at(v3(x, y, 0.0)), BLUE.gamma_multiply(0.7));
            edge.push(p.at(v3(x, y, 0.0)));
            if i > 0 {
                let k = 2 * i as u32;
                cloud.add_triangle(k - 2, k - 1, k);
                cloud.add_triangle(k - 1, k, k + 1);
            }
        }
        painter.add(Drawn::mesh(cloud));
        painter.line(edge, Stroke::new(2.0, BLUE));
    }

    fn shown(&self, energy: f64) -> bool {
        self.high(energy) < TOP + 0.35 && energy < self.look.range[1] * EV * 1.05
    }

    fn draw_levels(&self, p: &Paper, painter: &Painter) {
        if self.track.is_open() {
            return;
        }
        let levels = self.track.levels();
        let few = levels.len() <= FEW;
        let sits = if few { self.track.sits() } else { None };
        let mut left = self.crowd();
        for (k, l) in levels.iter().enumerate() {
            let here = left.min(2);
            left -= here;
            if !self.shown(l.energy) {
                continue;
            }
            let y = self.high(l.energy);
            let ink = match (sits == Some(k), here > 0) {
                (true, _) => SUN,
                (_, true) => BLUE.gamma_multiply(0.8),
                _ => FAINT,
            };
            let ends = [p.at(v3(-WIDE, y, 0.0)), p.at(v3(WIDE, y, 0.0))];
            painter.line_segment(ends, Stroke::new(1.3, ink));
            if few && self.panel != Panel::Bond {
                let wave = |(i, w): (usize, &f64)| {
                    p.at(v3(self.along(self.track.place(i)), y + 0.26 * w / 4e4, 0.0))
                };
                let ink = Stroke::new(1.2, ink.gamma_multiply(0.75));
                painter.line(l.wave.iter().enumerate().map(wave).collect(), ink);
            }
            for e in 0..here {
                let at = p.at(v3(-WIDE + 0.45 + 0.42 * (e + 2 * (k % 3)) as f64, y, 0.0));
                painter.circle(at, (0.11 * p.camera.scale) as f32, BLUE, Stroke::new(1.0, CHALK));
            }
        }
        if !few || self.panel == Panel::Bond {
            return;
        }
        // Knobs, kept apart where levels are close together.
        for (k, at) in self.knobs(|r| p.at(r)) {
            let on = sits == Some(k);
            let fill = if on { SUN } else { Color32::from_rgb(0x2A, 0x35, 0x33) };
            painter.circle(at, 8.5, fill, Stroke::new(1.4, CHALK));
            let ink = if on { Color32::BLACK } else { CHALK };
            words(painter, at, Align2::CENTER_CENTER, format!("{}", k + 1), ink);
        }
    }

    /// Levels with a knob on the right, and where that is on the screen.
    fn knobs(&self, at: impl Fn(V3) -> Pos2) -> Vec<(usize, Pos2)> {
        let mut last = f32::MAX;
        let levels = self.track.levels().iter().enumerate().filter(|(_, l)| self.shown(l.energy));
        levels
            .map(|(k, l)| {
                let mut spot = at(v3(WIDE + 0.4, self.high(l.energy), 0.0));
                spot.y = spot.y.min(last - 19.0);
                last = spot.y;
                (k, spot)
            })
            .collect()
    }

    fn draw_things(&self, p: &Paper, painter: &Painter) {
        let pushes = if self.track.loose { self.track.pushes() } else { vec![] };
        for (i, t) in self.track.things().iter().enumerate() {
            let [top, side] = self.grips(i);
            if t.shape == Shape::Atom {
                let at = p.at(top.unwrap_or_default());
                if let Some(f) = pushes.get(i) {
                    let long = (f / 3e-8).clamp(-1.8, 1.8) * p.camera.scale;
                    if long.abs() > 6.0 {
                        painter.arrow(at, Vec2::new(long as f32, 0.0), Stroke::new(3.0, SUN));
                    }
                }
                painter.circle(at, 11.0, RED, Stroke::new(1.6, CHALK));
                words(painter, at, Align2::CENTER_CENTER, "+", Color32::WHITE);
            } else if self.has_grips() {
                [top, side].into_iter().flatten().for_each(|r| handle(painter, p.at(r)));
            }
        }
        if self.panel == Panel::Momentum {
            let [middle, edge] = self.holds().map(|r| p.at(r));
            let other = middle - (edge - middle);
            painter.line_segment([other, edge], Stroke::new(2.0, BLUE));
            painter.circle(middle, 6.5, BLUE, Stroke::new(1.6, CHALK));
            handle(painter, edge);
            let at = middle + Vec2::new(0.0, 12.0);
            let text = format!("Δx = {:.2} nm", self.track.spread()[1] / NM);
            words(painter, at, Align2::CENTER_TOP, text, CHALK);
        }
        if let Some(b) = self.track.ball() {
            let r = 0.2;
            let ground = self.high(self.track.energy_at(b.at));
            let at = p.at(v3(self.along(b.at), ground + r, 0.0));
            painter.circle(at, (r * p.camera.scale) as f32, RED, Stroke::new(1.4, CHALK));
        }
        if let Some((x, step)) = self.seen {
            let age = (self.track.step_number() - step) as f64 * self.track.scale().step / self.look.speed;
            if age < 1.2 {
                let at = p.at(v3(self.along(x), self.cloud_base(), 0.0));
                let ink = Color32::WHITE.gamma_multiply(1.0 - age as f32 / 1.2);
                painter.circle_stroke(at, 7.0 + 26.0 * age as f32, Stroke::new(2.5, ink));
                words(painter, at - Vec2::new(0.0, 16.0), Align2::CENTER_BOTTOM, "found here", ink);
            }
        }
    }

    fn draw_flights(&self, p: &Paper, painter: &Painter) {
        let Some(edge) = self.far_side() else { return };
        let y = self.high(self.track.start.energy);
        let ends = [p.at(v3(-HALF.x + 0.2, y, 0.0)), p.at(v3(HALF.x - 0.2, y, 0.0))];
        dashes(painter, ends[0], ends[1], Stroke::new(1.2, SUN.gamma_multiply(0.7)));
        let at = ends[0] + Vec2::new(0.0, -4.0);
        words(painter, at, Align2::LEFT_BOTTOM, "Its energy", SUN);
        let past = 100.0 * self.track.past(edge);
        let text = if past < 1.0 && past > 0.0 { format!("{past:.2} %") } else { format!("{past:.0} %") };
        let at = p.at(v3(4.6, 2.7, 0.0));
        big(painter, at, Align2::CENTER_CENTER, text, 24.0, GOOD);
        words(painter, at + Vec2::new(0.0, 17.0), Align2::CENTER_TOP, "chance on this side", CHALK);
        let [left, right] = self.track.found;
        if left + right > 0 {
            let text = format!("found here: {right} of {}", left + right);
            words(painter, at + Vec2::new(0.0, 34.0), Align2::CENTER_TOP, text, FAINT);
        }
        if let [t] = self.track.things() {
            let at = p.at(v3(self.along(t.at), self.high(0.0) - 0.15, 0.0));
            words(painter, at, Align2::CENTER_TOP, format!("{:.2} nm", t.wide / NM), CHALK);
        }
    }

    fn panel_room(&self, p: &Paper, painter: &Painter, left: f64) -> Rect {
        let room = Rect::from_two_pos(p.at(v3(left, TOP + 0.3, 0.0)), p.at(v3(WIDE + 0.55, PANEL, 0.0)));
        painter.rect(room, 6.0, NIGHT.gamma_multiply(0.93), Stroke::new(1.0, EARTH), StrokeKind::Inside);
        room
    }

    /// The same electron, taken apart by how fast it may be going.
    fn draw_momentum(&self, p: &Paper, painter: &Painter) {
        const COUNT: usize = 161;
        let left = -WIDE - 0.55;
        let room = self.panel_room(p, painter, left);
        // Metres per second at the edges.
        let most = 1.0e6;
        let all = self.track.momenta(M * most, COUNT);
        let (foot, wide) = (PANEL + 0.62, WIDE - 0.2);
        let spot = |(i, c): (usize, &f64)| {
            let x = wide * (2.0 * i as f64 / (COUNT - 1) as f64 - 1.0);
            let y = foot + (c * M * 1e6 * 0.38).min(2.5);
            (p.at(v3(x, foot, 0.0)), p.at(v3(x, y, 0.0)))
        };
        let mut cloud = Mesh::default();
        let mut edge = vec![];
        for (low, high) in all.iter().enumerate().map(spot) {
            cloud.colored_vertex(low, GOOD.gamma_multiply(0.12));
            cloud.colored_vertex(high, GOOD.gamma_multiply(0.55));
            edge.push(high);
            let k = cloud.vertices.len() as u32;
            if k > 2 {
                cloud.add_triangle(k - 4, k - 3, k - 2);
                cloud.add_triangle(k - 3, k - 2, k - 1);
            }
        }
        painter.add(Drawn::mesh(cloud));
        painter.line(edge, Stroke::new(2.0, GOOD));
        let axis = [p.at(v3(-wide, foot, 0.0)), p.at(v3(wide, foot, 0.0))];
        painter.line_segment(axis, Stroke::new(1.0, FAINT));
        for (x, name) in [(-1.0, "1000 km/s to the left"), (0.0, "at rest"), (1.0, "1000 km/s to the right")]
        {
            let anchor = [Align2::LEFT_TOP, Align2::CENTER_TOP, Align2::RIGHT_TOP][(x + 1.0) as usize];
            words(painter, p.at(v3(x * wide, foot - 0.08, 0.0)), anchor, name, FAINT);
        }
        let head = Pos2::new(room.right() - 10.0, room.top() + 6.0);
        words(painter, head, Align2::RIGHT_TOP, "How fast it may be going", GOOD);
        let product = self.track.spread()[1] * self.track.line().momentum_spread()[1] / (0.5 * HBAR);
        let spread = self.track.line().momentum_spread()[1] / M / 1000.0;
        let text = format!("Δp/m = {spread:.0} km/s\nΔx Δp = {product:.2} × ħ/2");
        let at = head + Vec2::new(0.0, 17.0);
        painter.text(
            at,
            Align2::RIGHT_TOP,
            text,
            eframe::egui::FontId::proportional(13.0 * crate::optics::letters(painter)),
            CHALK,
        );
    }

    fn draw_bond(&self, p: &Paper, painter: &Painter) {
        let all: Vec<f64> = self.track.atoms().map(|t| t.at).collect();
        let (left, far) = (0.6, 0.5 * NM);
        let room = self.panel_room(p, painter, left);
        let zero = PANEL + 1.75;
        let at = |d: f64, e: f64| {
            let x = left + 0.35 + (WIDE - left - 0.2) * d / far;
            p.at(v3(x, zero + 0.52 * e / EV, 0.0))
        };
        dashes(painter, at(0.0, 0.0), at(far, 0.0), Stroke::new(1.0, FAINT));
        let inside = painter.with_clip_rect(room);
        inside.line(self.curve.iter().map(|&[d, e]| at(d, e)).collect(), Stroke::new(2.0, CHALK));
        words(&inside, room.min + Vec2::new(10.0, 6.0), Align2::LEFT_TOP, "Energy of the two", CHALK);
        let foot = Pos2::new(room.right() - 8.0, room.bottom() - 6.0);
        words(&inside, foot, Align2::RIGHT_BOTTOM, "Distance →", FAINT);
        if let [a, b] = all[..] {
            let d = (a - b).abs();
            let near = |x: &&[f64; 2], y: &&[f64; 2]| (x[0] - d).abs().total_cmp(&(y[0] - d).abs());
            if let Some(&[_, e]) = self.curve.iter().min_by(near).filter(|_| d < far) {
                inside.circle(at(d, e), 6.0, SUN, Stroke::new(1.4, CHALK));
                let text = format!("{:.2} nm, {:+.1} eV", d / NM, e / EV);
                words(&inside, foot - Vec2::new(0.0, 18.0), Align2::RIGHT_BOTTOM, text, SUN);
            }
        } else {
            let at = room.center();
            words(&inside, at, Align2::CENTER_CENTER, "For two nuclei", FAINT);
        }
    }

    /// Whether the electrons of the metal can move on.
    fn draw_metal(&self, p: &Paper, painter: &Painter) {
        let Some([count, each]) = self.metal else { return };
        let crowd = count * each;
        let levels = self.track.levels();
        let full = crowd.div_ceil(2);
        let next = levels[if crowd % 2 == 1 { full - 1 } else { full }].energy - levels[full - 1].energy;
        let at = p.at(v3(0.0, TOP + 0.2, 0.0));
        let (text, ink) = match (count, next / EV) {
            (..3, _) => (String::new(), CHALK),
            (_, gap) if gap < 0.8 => {
                let step = if gap == 0.0 { "right here".into() } else { format!("only {gap:.2} eV up") };
                (format!("Next free place: {step}. It conducts"), GOOD)
            }
            (_, gap) => (format!("Next free place: {gap:.1} eV up. It does not conduct"), SUN),
        };
        if !text.is_empty() {
            // A level may run through the words.
            let under = Rect::from_center_size(
                at + Vec2::new(0.0, 10.0),
                Vec2::new(17.0 * 0.5 * text.len() as f32, 24.0),
            );
            painter.rect_filled(under, 6.0, NIGHT);
        }
        big(painter, at, Align2::CENTER_TOP, text, 16.0, ink);
    }

    fn grab(&self, at: V3, reach: f64) -> Option<Grip> {
        let mut near: Option<(f64, Grip)> = None;
        let mut between = None;
        let mut offer = |r: V3, grip: Grip| {
            let d = (r - at).length();
            if d < 0.3 + reach && near.is_none_or(|n| d < n.0) {
                near = Some((d, grip));
            }
        };
        if self.panel == Panel::Momentum {
            let [middle, edge] = self.holds();
            offer(edge, Grip::Width);
            offer(middle + (middle - edge), Grip::Width);
            offer(middle, Grip::Middle);
            // It moves, so all of the line between its ends will do.
            let (half, off) = (edge.x - middle.x, (at.x - middle.x).abs());
            if off < half + 0.5 && (-0.5..1.0).contains(&(at.y - middle.y)) {
                between = Some(if off > 0.4 * half { Grip::Width } else { Grip::Middle });
            }
        }
        if self.has_grips() {
            for i in 0..self.track.things().len() {
                let [top, side] = self.grips(i);
                side.into_iter().for_each(|r| offer(r, Grip::Side(i)));
                top.into_iter().for_each(|r| offer(r, Grip::Top(i)));
            }
        }
        if let Some(grip) = near.map(|(_, grip)| grip).or(between) {
            return Some(grip);
        }
        let panel = match self.panel {
            Panel::None => TOP + 0.4,
            _ => PANEL,
        };
        let free = at.x.abs() < WIDE && (-HALF.y..panel).contains(&at.y) && self.has_grips();
        // Atoms are not drawn on.
        (free && !self.track.loose).then(|| Grip::Ground(self.place_at(at.x), self.energy(at.y)))
    }

    fn draw_on(&mut self, from: (f64, f64), to: (f64, f64)) {
        let side = self.track.scale().side;
        let ((a, old), (b, new)) = (from, to);
        let last = self.track.scale().points - 1;
        let at = |x: f64| ((x / side - 1.0).round().max(0.0) as usize).min(last);
        // A little beyond the finger, and nothing behind, where the line is drawn.
        let brush = last / 80;
        let (i, k) = (at(a), at(b));
        let (first, end) = if k < i { (k.saturating_sub(brush), i) } else { (i, (k + brush).min(last)) };
        let here = |n: usize| {
            let part = if i == k { 1.0 } else { (n as f64 - i as f64) / (k as f64 - i as f64) };
            old + (new - old) * part.clamp(0.0, 1.0)
        };
        let all: Vec<f64> = (first..=end).map(here).collect();
        self.track.draw(first, &all);
        if self.valley.is_some() {
            self.valley = Some(Valley::Own);
        }
    }

    /// Too flat to see, or carried out of the picture.
    fn gone(&self, i: usize, at: V3) -> bool {
        let [low, top] = self.look.range;
        let t = &self.track.things()[i];
        let flat = t.shape != Shape::Atom && t.high.abs() < 0.03 * (top - low) * EV;
        flat || at.x.abs() > HALF.x || at.y.abs() > HALF.y
    }

    fn kinds(&self) -> Vec<(Icon, &'static str, Shape, f64)> {
        let mut all = vec![];
        if self.metal.is_some() {
            return all;
        }
        if self.panel == Panel::Bond {
            return vec![(Icon::Positive, "Another nucleus", Shape::Atom, 0.0)];
        }
        all.push((Icon::Hill, "A hill", Shape::Block, 0.3));
        all.push((Icon::Pit, "A pit", Shape::Block, -0.14));
        all.push((Icon::Hump, "A round hill", Shape::Round, 0.3));
        if !self.track.is_open() {
            all.push((Icon::Bowl, "A bowl, as a spring makes", Shape::Bowl, 0.5));
        }
        all
    }
}

impl Lab for Land {
    fn about(&self) -> &str {
        self.look.about
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "box" => {
                    self.shape(Valley::Box);
                    self.track.throw();
                }
                "narrow" => {
                    // Walls so high that little of the wave gets in.
                    let wide = self.track.width();
                    let pit = Thing::new(Shape::Block, 0.5 * wide, 0.5 * wide, -4.0 * EV);
                    self.track.set_up(4.0 * EV, vec![pit]);
                    self.track.start.at = 0.5 * wide;
                    self.track.throw();
                    self.valley = Some(Valley::Own);
                }
                "thick" => {
                    self.track.alter(0, |t| (t.at, t.wide) = (HILL + 0.225 * NM, 0.9 * NM));
                    self.changed();
                }
                "squeezed" => {
                    self.track.start.wide = 0.15 * NM;
                    self.changed();
                }
                "wide" => {
                    self.track.start.wide = 0.8 * NM;
                    self.changed();
                }
                "found" => self.seen = Some((self.track.look(FINE), self.track.step_number())),
                "apart" | "close" => {
                    let half = if s == "apart" { 0.16 } else { 0.045 };
                    for (i, side) in [-half, half].into_iter().enumerate() {
                        self.track.alter(i, |t| (t.at, t.speed) = ((0.6 + side) * NM, 0.0));
                    }
                    self.track.settle(0);
                }
                name => {
                    if let (Some([count, each]), Some((n, what))) = (&mut self.metal, name.split_once(' '))
                        && let Ok(n) = n.parse()
                    {
                        *(if what == "atoms" { count } else { each }) = n;
                        self.build();
                    }
                }
            }
        }
    }

    fn step(&mut self) {
        self.track.step();
        if let Some(Grip::Width | Grip::Middle) = self.hand.held {
            // Held as it is until the hand lets go.
            self.track.throw();
        }
    }

    fn step_size(&self) -> f64 {
        self.track.scale().step
    }

    fn step_number(&self) -> u64 {
        self.track.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_track(&self.track)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let [middle, spread] = self.track.spread();
        let past = self.track.past(self.far_side().unwrap_or(0.5 * self.track.width()));
        vec![
            ("Average energy", self.track.line().mean_energy() / EV, "eV"),
            ("Average place", middle / NM, "nm"),
            ("Spread of place, Δx", spread / NM, "nm"),
            ("Spread of speed, Δp/m", self.track.line().momentum_spread()[1] / M / 1000.0, "km/s"),
            ("Lowest level", self.track.levels()[0].energy / EV, "eV"),
            ("Chance on the far side", 100.0 * past, "%"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        self.look.speed
    }

    fn observer(&self) -> &str {
        self.look.observer
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        if self.metal.is_some() {
            // Beside the plus in the bar.
            return Some((camera.to_screen(v3(-2.0, FOOT + 0.6, 0.0)), self.look.hint));
        }
        let at = match self.panel {
            Panel::Momentum => self.holds()[1],
            _ => v3(
                self.along(self.look.first[0] * self.track.width()),
                self.high(self.look.first[1] * EV),
                0.0,
            ),
        };
        Some((camera.to_screen(at), self.look.hint))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        self.track.follow();
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        self.draw_ground(&p, &inside);
        self.draw_levels(&p, &inside);
        self.draw_flights(&p, &inside);
        self.draw_cloud(&p, &inside);
        match self.panel {
            Panel::None => {}
            Panel::Momentum => self.draw_momentum(&p, &inside),
            Panel::Bond => self.draw_bond(&p, &inside),
        }
        self.draw_things(&p, &inside);
        self.draw_metal(&p, &inside);
        let at = p.at(v3(-WIDE, -HALF.y, 0.0)) + Vec2::new(8.0, -5.0);
        words(&inside, at, Align2::LEFT_BOTTOM, self.look.size, CHALK);
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        self.kinds().iter().map(|k| (k.0, k.1)).collect()
    }

    fn place(&mut self, slot: usize, at: [f64; 2], camera: &Camera) -> Edit {
        let (_, _, shape, high) = self.kinds()[slot];
        let r = camera.world_at(at);
        if r.x.abs() > WIDE {
            return Edit::None;
        }
        let x = self.place_at(r.x);
        let [low, top] = self.look.range;
        let wide = self.track.width() * if shape == Shape::Bowl { 0.5 } else { 0.08 };
        let thing = match shape {
            Shape::Atom => Thing::atom(x),
            _ => Thing::new(shape, x, wide, high * (top - low) * EV),
        };
        if !self.track.add(thing) {
            return Edit::None;
        }
        if self.valley.is_some() {
            self.valley = Some(Valley::Own);
        }
        self.changed();
        Edit::New
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let mut edit = Edit::None;
            if let Some(mut valley) = self.valley {
                let all = [
                    (Valley::Two, "Two hollows"),
                    (Valley::Box, "Box"),
                    (Valley::Spring, "Spring"),
                    (Valley::Well, "Low walls"),
                ];
                edit = choose(ui, &mut valley, &all);
                if edit != Edit::None {
                    self.shape(valley);
                    self.track.throw();
                }
                new_row_if_narrow(ui);
            }
            if let Some([count, each]) = &mut self.metal {
                ui.label("Atoms");
                for (sign, by) in [("−", -1), ("+", 1)] {
                    let to = count.saturating_add_signed(by).clamp(1, 10);
                    if ui.button(sign).clicked() && to != *count {
                        (*count, edit) = (to, Edit::New);
                    }
                }
                new_row_if_narrow(ui);
                let all = [(1, "One electron from each"), (2, "Two from each")];
                edit = either(edit, choose(ui, each, &all));
                if edit != Edit::None {
                    self.build();
                }
                return edit;
            }
            if self.panel == Panel::Bond {
                return edit;
            }
            if self.track.is_open() && self.panel == Panel::None {
                let mut energy = self.track.start.energy / EV;
                let slid = slide(ui, Icon::Energy, "Energy of the electron", &mut energy, 0.5..=2.0, "eV");
                if slid != Edit::None {
                    self.track.start.energy = energy * EV;
                    self.changed();
                    edit = slid;
                }
                let ball = self.track.ball().is_some();
                if toggle(ui, Icon::Ball, "A ball with the same energy", ball) {
                    self.track.roll(!ball);
                    self.changed();
                    edit = Edit::New;
                }
            }
            let on = self.panel == Panel::Momentum;
            if toggle(ui, Icon::Spread, "How fast it may be going", on) {
                self.panel = if on { Panel::None } else { Panel::Momentum };
                edit = Edit::New;
            }
            if button(ui, Icon::Eye, "Look where it is").clicked() {
                self.seen = Some((self.track.look(FINE), self.track.step_number()));
                edit = Edit::New;
            }
            if button(ui, Icon::Restart, "Start the electron again").clicked() {
                self.seen = None;
                self.track.throw();
                edit = Edit::New;
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                if touch.at.x > WIDE - 0.05 && self.metal.is_none() && self.panel == Panel::None {
                    let levels = if self.track.is_open() {
                        vec![]
                    } else {
                        self.knobs(|r| Pos2::new(0.0, r.y as f32))
                    };
                    // Points on a screen are not known here, so knobs that were
                    // kept apart are told by their level.
                    let off = |k: usize| (self.high(self.track.levels()[k].energy) - touch.at.y).abs();
                    let near = levels.iter().map(|k| k.0).min_by(|&a, &b| off(a).total_cmp(&off(b)));
                    if let Some(k) = near.filter(|&k| off(k) < 0.4 + touch.reach) {
                        self.hand.down(None);
                        self.track.settle(k);
                        return Some(Edit::New);
                    }
                }
                let grip = self.grab(touch.at, touch.reach);
                if let Some(Grip::Top(i)) = grip
                    && self.track.loose
                {
                    self.track.loose = false;
                    self.track.alter(i, |t| t.speed = 0.0);
                }
                self.hand.down(grip)
            }
            Phase::Move => {
                let grip = self.hand.held?;
                let (x, e) = (self.place_at(touch.at.x), self.energy(touch.at.y));
                let wide = self.track.width();
                match grip {
                    Grip::Ground(a, old) => {
                        self.draw_on((a, old), (x, e));
                        self.hand.held = Some(Grip::Ground(x, e));
                    }
                    Grip::Width => {
                        let middle = self.track.spread()[0];
                        self.track.start.at = middle;
                        self.track.start.wide = (x - middle).abs().clamp(0.15 * NM, 0.09 * wide);
                    }
                    Grip::Middle => {
                        let [_, spread] = self.track.spread();
                        self.track.start.wide = spread.min(0.09 * wide);
                        self.track.start.at = x.clamp(0.2 * wide, 0.8 * wide);
                    }
                    Grip::Top(i) => {
                        let floor = self.grips(i)[0].map_or(0.0, |r| self.energy(r.y));
                        self.track.alter(i, |t| {
                            t.at = x;
                            if matches!(t.shape, Shape::Block | Shape::Round) {
                                t.high += e - floor;
                            }
                        });
                    }
                    Grip::Side(i) => {
                        let floor = self.grips(i)[1].map_or(0.0, |r| self.energy(r.y));
                        let least = 2.0 * self.track.scale().side;
                        self.track.alter(i, |t| match t.shape {
                            // The side moves alone. The other one stays.
                            Shape::Block => {
                                let left = t.at - 0.5 * t.wide;
                                t.wide = (x - left).clamp(least, 0.8 * wide);
                                t.at = left + 0.5 * t.wide;
                            }
                            Shape::Round => t.wide = (4.0 * (x - t.at)).clamp(4.0 * least, wide),
                            _ => {
                                t.wide = (2.0 * (x - t.at)).clamp(0.1 * wide, 2.0 * wide);
                                t.high = (t.high + e - floor).max(0.2 * EV);
                            }
                        });
                    }
                }
                if self.valley.is_some() && matches!(grip, Grip::Top(_) | Grip::Side(_)) {
                    self.valley = Some(Valley::Own);
                }
                if matches!(grip, Grip::Width | Grip::Middle) {
                    self.seen = None;
                    self.track.throw();
                } else {
                    self.changed();
                }
                self.hand.edit()
            }
            Phase::Up => {
                let held = self.hand.held;
                if self.panel == Panel::Bond {
                    self.track.loose = true;
                }
                if let Some(Grip::Top(i)) = held {
                    if self.gone(i, touch.at)
                        && !(self.panel == Panel::Bond && self.track.atoms().count() < 2)
                    {
                        self.track.remove(i);
                        self.changed();
                    }
                    if self.panel == Panel::Bond {
                        // It has had time to settle while the hand moved.
                        self.track.settle(0);
                    }
                }
                self.hand.up()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drag(lab: &mut dyn Lab, from: V3, to: V3) {
        for (phase, at) in [(Phase::Down, from), (Phase::Move, to), (Phase::Up, to)] {
            lab.touch(Touch { phase, at, reach: 0.1 });
        }
    }

    #[test]
    fn a_hill_pulled_flat_is_gone() {
        let mut lab = tunnel();
        assert_eq!(lab.laws(1e-3).iter().filter(|v| v.law.id == "QUA-8").count(), 1);
        let y = |e: f64| FOOT + (TOP - FOOT) * (e + 0.7) / 3.4;
        let x = WIDE * (2.0 * HILL / (12.5 * NM) - 1.0);
        drag(&mut *lab, v3(x, y(1.5), 0.0), v3(x, y(0.0), 0.0));
        assert_eq!(lab.laws(1e-3).iter().filter(|v| v.law.id == "QUA-8").count(), 0);
    }

    #[test]
    fn it_stays_on_a_level_until_it_is_thrown() {
        let scale = Scale { points: 199, side: 0.01 * NM, step: 2e-17, levels: 6 };
        let start = Start { at: 0.5 * NM, wide: 0.14 * NM, energy: 0.3 * EV };
        let bowl = Thing::new(Shape::Bowl, NM, 2.0 * NM, 4.0 * EV);
        let mut t = Track::new(scale, 0.0, vec![bowl], false, start);
        for k in 0..4 {
            t.settle(k);
            (0..500).for_each(|_| t.step());
            assert_eq!(t.sits(), Some(k));
        }
        t.throw();
        assert_eq!(t.sits(), None);
    }

    #[test]
    fn atoms_that_are_let_go_come_back() {
        let mut lab = molecule();
        let far = |l: &dyn Lab| l.readings()[1].1;
        let _ = far(&*lab);
        lab.stage(&fs_session::Step { show: vec!["apart".into()], ..Default::default() });
        let first = lab.readings()[0].1;
        let mut least = first;
        for _ in 0..3000 {
            lab.step();
            least = least.min(lab.readings()[0].1);
        }
        // The electron is held more tightly once they are close.
        assert!(least < first - 1.0, "{least} {first}");
    }

    #[test]
    fn half_a_band_conducts_and_a_full_one_does_not() {
        let mut lab = metal();
        lab.stage(&fs_session::Step { show: vec!["10 atoms".into()], ..Default::default() });
        let energies: Vec<f64> = {
            let scale = Scale { points: 440, side: 0.01 * NM, step: 2e-17, levels: 22 };
            let start = Start { at: 2.2 * NM, wide: 0.05 * NM, energy: 0.0 };
            let pit =
                |i: usize| Thing::new(Shape::Block, (0.4 + 0.4 * i as f64) * NM, PITS[1], -PITS[2] * EV);
            let t = Track::new(scale, 0.0, (0..10).map(pit).collect(), false, start);
            t.levels().iter().map(|l| l.energy / EV).collect()
        };
        println!("{energies:?}");
        assert!(energies[5] - energies[4] < 0.8 && energies[10] - energies[9] > 1.5);
    }
}
