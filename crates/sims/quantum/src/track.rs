//! The landscape bench in one direction: ground that a hand can draw, things
//! that stand on it, one electron as a wave, and the levels it may have there.
//! A scene is a list of what stands where.

use crate::{Complex, HBAR, Level, Line, levels};
use fs_core::Random;
use fs_core::constants::{ELECTRON_MASS, EPSILON_0, NATURE, PROTON_MASS};
use fs_core::math::{PI, cos, exp};
use std::sync::Arc;

/// How far, how fine and how fast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    /// Points in view, `side` metres apart, and seconds in a step.
    pub points: usize,
    pub side: f64,
    pub step: f64,
    /// Levels to look for.
    pub levels: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Upright sides and a flat top, or a pit if `high` is below zero.
    Block,
    /// A hump, or a dip: a parabola upside down.
    Round,
    /// U = ½mω²x² from its middle, up to `high`.
    Bowl,
    /// The nucleus of a hydrogen atom, a little to the side of the line, so that
    /// the electron can pass it. Alone, it holds its electron with 13.6 eV, as
    /// the real one does.
    Atom,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    pub shape: Shape,
    /// Its middle, from the left end of what is in view.
    pub at: f64,
    pub wide: f64,
    /// In joules. Of no use to an atom.
    pub high: f64,
    /// Only atoms move by themselves.
    pub speed: f64,
}

/// ke².
fn pull() -> f64 {
    NATURE.e * NATURE.e / (4.0 * PI * EPSILON_0)
}

/// How far to the side of the line a nucleus is. With √2 radii of hydrogen, the
/// lowest level on the line is that of hydrogen.
fn aside() -> f64 {
    HBAR * HBAR / (ELECTRON_MASS * pull()) * std::f64::consts::SQRT_2
}

impl Thing {
    pub fn new(shape: Shape, at: f64, wide: f64, high: f64) -> Self {
        Self { shape, at, wide, high, speed: 0.0 }
    }

    pub fn atom(at: f64) -> Self {
        Self::new(Shape::Atom, at, 2.0 * aside(), 0.0)
    }

    /// U at a place, on average over a cell `side` wide.
    fn energy(&self, x: f64, side: f64) -> f64 {
        let d = x - self.at;
        let part = 2.0 * d / self.wide;
        match self.shape {
            Shape::Block => {
                let inside = (0.5 * self.wide + 0.5 * side - d.abs()) / side;
                self.high * inside.clamp(0.0, (self.wide / side).min(1.0))
            }
            Shape::Round => self.high * (1.0 - part * part).max(0.0),
            Shape::Bowl => self.high * (part * part).min(1.0),
            Shape::Atom => -pull() / (d * d + aside() * aside()).sqrt(),
        }
    }

    /// U at every point of a scale.
    pub fn energies(&self, scale: &Scale) -> Vec<f64> {
        (1..=scale.points).map(|i| self.energy(i as f64 * scale.side, scale.side)).collect()
    }

    /// How U at a place changes as the thing moves right.
    fn change(&self, x: f64) -> f64 {
        let d = x - self.at;
        let r2 = d * d + aside() * aside();
        if self.shape == Shape::Atom { -pull() * d / (r2 * r2.sqrt()) } else { 0.0 }
    }

    /// ω of a bowl.
    pub fn swings(&self) -> f64 {
        (8.0 * self.high / (ELECTRON_MASS * self.wide * self.wide)).sqrt()
    }
}

/// How the electron begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    pub at: f64,
    /// One standard deviation of its place.
    pub wide: f64,
    /// Energy of its motion to the right, in joules.
    pub energy: f64,
}

/// A ball with the same mass, start and energy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    pub at: f64,
    speed: f64,
    energy: f64,
}

/// Most of what can stand on it.
pub const MOST: usize = 14;
/// Points beyond each open end, where the wave is soaked up.
const BEYOND: usize = 100;

#[derive(Clone, Debug)]
pub struct Track {
    scale: Scale,
    /// Drawn by hand, in joules at each point.
    ground: Vec<f64>,
    things: Vec<Thing>,
    /// The wave runs out at both ends, rather than against walls.
    open: bool,
    pub start: Start,
    /// Atoms move as they are pushed. They stand while a hand holds one.
    pub loose: bool,
    line: Line,
    levels: Arc<Vec<Level>>,
    ball: Option<Ball>,
    /// Electrons that ran out on the left and on the right.
    pub found: [u32; 2],
    dice: Random,
    steps: u64,
    /// Since the last change by hand: what energy there was in all, and the most
    /// that any one part of it has been.
    begun: f64,
    most: f64,
    #[cfg(feature = "sabotage")]
    /// The nuclei do not feel each other, though their energy counts.
    pub numb: bool,
}

impl Track {
    pub fn new(scale: Scale, ground: f64, things: Vec<Thing>, open: bool, start: Start) -> Self {
        let mut t = Self {
            scale,
            ground: vec![ground; scale.points],
            things,
            open: false,
            start,
            loose: false,
            line: Line::new(ELECTRON_MASS, scale.side, scale.step, vec![0.0; scale.points]),
            levels: Arc::default(),
            ball: None,
            found: [0; 2],
            dice: Random::new(1928),
            steps: 0,
            begun: 0.0,
            most: 0.0,
            #[cfg(feature = "sabotage")]
            numb: false,
        };
        t.open_ends(open);
        t.throw();
        t
    }

    // ---- what it is

    pub fn scale(&self) -> Scale {
        self.scale
    }

    pub fn width(&self) -> f64 {
        (self.scale.points + 1) as f64 * self.scale.side
    }

    pub fn place(&self, i: usize) -> f64 {
        (i + 1) as f64 * self.scale.side
    }

    fn beyond(&self) -> usize {
        if self.open { BEYOND } else { 0 }
    }

    /// U at each point in view.
    pub fn energy(&self) -> &[f64] {
        &self.line.energy()[self.beyond()..][..self.scale.points]
    }

    /// U at a place.
    pub fn energy_at(&self, x: f64) -> f64 {
        let i = (x / self.scale.side).round() as usize;
        self.energy()[i.clamp(1, self.scale.points) - 1]
    }

    pub fn psi(&self) -> &[Complex] {
        &self.line.psi()[self.beyond()..][..self.scale.points]
    }

    pub fn line(&self) -> &Line {
        &self.line
    }

    pub fn ground(&self) -> &[f64] {
        &self.ground
    }

    pub fn things(&self) -> &[Thing] {
        &self.things
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn levels(&self) -> &[Level] {
        &self.levels
    }

    pub fn ball(&self) -> Option<Ball> {
        self.ball
    }

    pub fn step_number(&self) -> u64 {
        self.steps
    }

    /// Where it is on average, and one standard deviation.
    pub fn spread(&self) -> [f64; 2] {
        let [at, wide] = self.line.spread();
        [at - self.beyond() as f64 * self.scale.side, wide]
    }

    /// Chance to find it to the right of a place, with what ran out there.
    pub fn past(&self, x: f64) -> f64 {
        let x = x + self.beyond() as f64 * self.scale.side;
        self.line.gone()[1] + self.line.between(x, self.line.width())
    }

    /// The chance for each momentum, for `count` of them from −most to most, per
    /// kg·m/s: the wave taken apart into even waves.
    pub fn momenta(&self, most: f64, count: usize) -> Vec<f64> {
        let side = self.scale.side;
        let one = |k: usize| {
            let p = most * (2.0 * k as f64 / (count - 1) as f64 - 1.0);
            let turn = Complex::turned(-p * side / HBAR);
            let mut phase = Complex::ONE;
            let mut sum = Complex::default();
            for z in self.line.psi() {
                sum = sum + *z * phase;
                phase = phase * turn;
            }
            sum.square() * side * side / (2.0 * PI * HBAR)
        };
        (0..count).map(one).collect()
    }

    // ---- changing it by hand

    /// What stands there and what was drawn, together.
    fn whole(&self) -> Vec<f64> {
        let side = self.scale.side;
        let here = |i: usize| {
            let x = self.place(i);
            self.ground[i] + self.things.iter().map(|t| t.energy(x, side)).sum::<f64>()
        };
        let mut all: Vec<f64> = (0..self.scale.points).map(here).collect();
        if self.open {
            // It goes on level beyond both ends.
            let ends = [all[0], all[all.len() - 1]];
            let mut long = vec![ends[0]; BEYOND];
            long.append(&mut all);
            long.extend([ends[1]; BEYOND]);
            return long;
        }
        all
    }

    /// After a change by hand. The wave stays, and the work is counted.
    fn changed(&mut self) {
        self.line.shape(self.whole());
        self.solve();
        self.reckon();
    }

    fn solve(&mut self) {
        let s = self.scale;
        self.levels = Arc::new(levels(self.energy(), s.side, ELECTRON_MASS, s.levels));
    }

    pub fn open_ends(&mut self, open: bool) {
        let psi = self.psi().to_vec();
        self.open = open;
        let s = self.scale;
        self.line = Line::new(ELECTRON_MASS, s.side, s.step, self.whole());
        if open {
            // Soaks up best what moves with about this energy.
            let strong = 0.5 * self.start.energy.max(NATURE.e * 0.6);
            self.line = self.line.clone().open_ends(BEYOND, strong);
        }
        if psi.iter().any(|z| z.square() > 0.0) {
            self.put(&psi);
        }
        self.solve();
        self.reckon();
    }

    /// Draw the ground, so that U in all is `energy` at the points `from..`. Things
    /// that are drawn over become ground.
    pub fn draw(&mut self, from: usize, energy: &[f64]) {
        let side = self.scale.side;
        let (a, b) = (self.place(from), self.place(from + energy.len()));
        let (scale, ground) = (self.scale, &mut self.ground);
        self.things.retain(|t| {
            let hit = t.shape != Shape::Atom && t.at + 0.5 * t.wide > a && t.at - 0.5 * t.wide < b;
            if hit {
                ground.iter_mut().zip(t.energies(&scale)).for_each(|(g, u)| *g += u);
            }
            !hit
        });
        for (k, u) in energy.iter().enumerate().filter(|(k, _)| from + k < self.scale.points) {
            let x = self.place(from + k);
            self.ground[from + k] = u - self.things.iter().map(|t| t.energy(x, side)).sum::<f64>();
        }
        self.changed();
    }

    /// Start with other things on even ground.
    pub fn set_up(&mut self, ground: f64, things: Vec<Thing>) {
        self.ground.fill(ground);
        self.things = things;
        self.changed();
    }

    /// Add one, unless it is full.
    pub fn add(&mut self, thing: Thing) -> bool {
        let room = self.things.len() < MOST;
        if room {
            self.things.push(thing);
            self.changed();
        }
        room
    }

    pub fn remove(&mut self, i: usize) {
        self.things.remove(i);
        self.changed();
    }

    pub fn alter(&mut self, i: usize, change: impl FnOnce(&mut Thing)) {
        change(&mut self.things[i]);
        self.changed();
    }

    // ---- the electron

    fn put(&mut self, psi: &[Complex]) {
        let (beyond, side) = (self.beyond(), self.scale.side);
        self.line.set(|x| {
            let i = (x / side).round() as usize - 1;
            i.checked_sub(beyond).and_then(|i| psi.get(i)).copied().unwrap_or_default()
        });
        self.reckon();
    }

    /// Begin again, as `start` says.
    pub fn throw(&mut self) {
        let Start { at, wide, energy } = self.start;
        let shift = self.beyond() as f64 * self.scale.side;
        let p = (2.0 * ELECTRON_MASS * energy).sqrt();
        self.line.packet(at + shift, wide, p);
        if self.ball.is_some() {
            self.roll(true);
        }
        self.reckon();
    }

    /// Let it sit on one level.
    pub fn settle(&mut self, k: usize) {
        let wave: Vec<Complex> = self.levels[k].wave.iter().map(|&w| w.into()).collect();
        self.put(&wave);
    }

    /// The level it sits on, if any.
    pub fn sits(&self) -> Option<usize> {
        let part = |l: &Level| {
            let pairs = self.psi().iter().zip(&l.wave);
            (pairs.fold(Complex::default(), |a, (z, w)| a + *z * *w) * self.scale.side).square()
        };
        self.levels.iter().position(|l| part(l) > 0.995)
    }

    /// Look where it is, with an instrument as fine as `fine`. It is found
    /// somewhere, by the chances. From then on, its wave is only there.
    pub fn look(&mut self, fine: f64) -> f64 {
        let mut left = self.dice.range(0.0, self.line.between(0.0, self.line.width()));
        let psi = self.psi().to_vec();
        let i = psi.iter().position(|z| {
            left -= z.square() * self.scale.side;
            left < 0.0
        });
        let at = self.place(i.unwrap_or(psi.len() / 2));
        let near = |(i, z): (usize, &Complex)| {
            let d = (self.place(i) - at) / (2.0 * fine);
            *z * exp(-d * d)
        };
        let after: Vec<Complex> = psi.iter().enumerate().map(near).collect();
        self.put(&after);
        at
    }

    /// Roll a ball beside it, or take the ball away.
    pub fn roll(&mut self, on: bool) {
        self.ball = on.then(|| {
            let Start { at, energy, .. } = self.start;
            let speed = (2.0 * energy / ELECTRON_MASS).sqrt();
            Ball { at, speed, energy: energy + self.energy_at(at) }
        });
    }

    fn move_ball(&mut self) {
        let Some(mut b) = self.ball else { return };
        let (dt, side) = (self.scale.step, self.scale.side);
        let slope = (self.energy_at(b.at + side) - self.energy_at(b.at - side)) / (2.0 * side);
        let speed = b.speed - slope / ELECTRON_MASS * dt;
        let to = b.at + speed * dt;
        let left = b.energy - self.energy_at(to);
        let out = !self.open && !(side..self.width() - side).contains(&to);
        if left < 0.0 || out {
            // Too steep to climb.
            b.speed = -b.speed;
        } else {
            b.at = to;
            // Its energy stays, however steep the slope is within a step.
            b.speed = (2.0 * left / ELECTRON_MASS).sqrt().copysign(speed);
        }
        self.ball = Some(b);
    }

    // ---- going on

    pub fn step(&mut self) {
        if self.loose && self.atoms().count() > 0 {
            self.drift();
            self.kick();
            self.line.step();
            self.kick();
            self.drift();
            let parts = [self.line.mean_energy(), self.moving(), self.apart()];
            self.most = parts.iter().fold(self.most, |m, p| m.max(p.abs()));
        } else {
            self.line.step();
        }
        self.move_ball();
        self.steps += 1;
        if self.open && self.line.probability() < 0.03 {
            // It has run out on one side or the other. See which.
            let [left, right] = self.line.gone();
            let side = usize::from(self.dice.range(0.0, left + right) < right);
            self.found[side] += 1;
            self.throw();
        }
    }

    // ---- atoms

    pub fn atoms(&self) -> impl Iterator<Item = &Thing> {
        self.things.iter().filter(|t| t.shape == Shape::Atom)
    }

    /// Energy with which the nuclei push each other away.
    pub fn apart(&self) -> f64 {
        let all: Vec<f64> = self.atoms().map(|t| t.at).collect();
        let pairs = all.iter().enumerate().flat_map(|(i, a)| all[i + 1..].iter().map(move |b| (a - b).abs()));
        pairs.map(|d| pull() / d.max(0.2 * aside())).sum()
    }

    /// Energy of motion of the nuclei.
    pub fn moving(&self) -> f64 {
        self.atoms().map(|t| 0.5 * PROTON_MASS * t.speed * t.speed).sum()
    }

    /// The push on each thing to the right: from the electron, by the slope of U
    /// under its wave, and from the other nuclei.
    pub fn pushes(&self) -> Vec<f64> {
        let one = |(i, t): (usize, &Thing)| {
            if t.shape != Shape::Atom {
                return 0.0;
            }
            let part = |(k, z): (usize, &Complex)| z.square() * t.change(self.place(k));
            let electron: f64 = self.psi().iter().enumerate().map(part).sum::<f64>() * self.scale.side;
            let others = self.things.iter().enumerate().filter(|(k, o)| *k != i && o.shape == Shape::Atom);
            let push = |(_, o): (usize, &Thing)| {
                let d = t.at - o.at;
                pull() / (d * d).max(0.04 * aside() * aside()) * d.signum()
            };
            #[cfg(feature = "sabotage")]
            if self.numb {
                return -electron;
            }
            others.map(push).sum::<f64>() - electron
        };
        self.things.iter().enumerate().map(one).collect()
    }

    fn kick(&mut self) {
        let pushes = self.pushes();
        for (t, f) in self.things.iter_mut().zip(pushes) {
            t.speed += f / PROTON_MASS * 0.5 * self.scale.step;
        }
    }

    fn drift(&mut self) {
        let (dt, wide) = (0.5 * self.scale.step, self.width());
        for t in &mut self.things {
            let to = t.at + t.speed * dt;
            // The last of them turn back before the ends.
            if (0.12 * wide..0.88 * wide).contains(&to) || (to - 0.5 * wide) * t.speed < 0.0 {
                t.at = to;
            } else {
                t.speed = -t.speed;
            }
        }
        self.line.shape(self.whole());
    }

    /// Lines follow atoms that moved by themselves. For the picture only.
    pub fn follow(&mut self) {
        if self.loose {
            self.solve();
        }
    }

    /// Of the electron, of moving nuclei and of their push on each other.
    pub fn total(&self) -> f64 {
        self.line.mean_energy() + self.moving() + self.apart()
    }

    fn reckon(&mut self) {
        self.begun = self.total();
        self.most = self.begun.abs();
    }

    /// Change of all energy since the last change by hand, and a size to
    /// compare it with.
    pub fn total_change(&self) -> [f64; 2] {
        [self.total() - self.begun, self.most]
    }
}

/// The lowest energy of an electron with two nuclei some distance apart, and of
/// their push on each other, less that of an atom alone.
pub fn bond(scale: Scale, apart: f64) -> f64 {
    let wide = (scale.points + 1) as f64 * scale.side;
    let solve = |all: &[Thing]| {
        let mut u = vec![0.0; scale.points];
        for t in all {
            u.iter_mut().zip(t.energies(&scale)).for_each(|(u, e)| *u += e);
        }
        levels(&u, scale.side, ELECTRON_MASS, 1)[0].energy
    };
    let two = [Thing::atom(0.5 * (wide - apart)), Thing::atom(0.5 * (wide + apart))];
    solve(&two) + pull() / apart - solve(&[Thing::atom(0.5 * wide)])
}

/// What neighbours that share do to one level: `count` levels between
/// `middle` ± 2·`swap`, for equal pits at equal distances.
pub fn band(count: usize, middle: f64, swap: f64) -> impl Iterator<Item = f64> {
    (1..=count).map(move |k| middle - 2.0 * swap * cos(k as f64 * PI / (count + 1) as f64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_core::constants::EV;

    const SCALE: Scale = Scale { points: 399, side: 4e-12, step: 2e-17, levels: 3 };

    #[test]
    fn an_atom_on_the_line_holds_its_electron_as_hydrogen_does() {
        let start = Start { at: 0.8e-9, wide: 1e-10, energy: 0.0 };
        let t = Track::new(SCALE, 0.0, vec![Thing::atom(0.8e-9)], false, start);
        assert!((t.levels()[0].energy / EV + 13.6).abs() < 0.05, "{}", t.levels()[0].energy / EV);
    }

    #[test]
    fn two_atoms_hold_together_best_at_one_distance() {
        let at = |k: i32| bond(SCALE, f64::from(k) * 1e-11) / EV;
        let best = (4..60).min_by(|&a, &b| at(a).total_cmp(&at(b))).unwrap();
        println!("best at {best} e-11 m, {} eV", at(best));
        assert!((8..30).contains(&best));
        assert!(at(best) < -1.0 && at(4) > 0.0 && at(60).abs() < 0.3, "{} {}", at(best), at(60));
    }

    #[test]
    fn looking_leaves_it_where_it_was_found() {
        let start = Start { at: 0.8e-9, wide: 2e-10, energy: 0.0 };
        let mut t = Track::new(SCALE, 0.0, vec![], false, start);
        let at = t.look(3e-11);
        let [middle, wide] = t.spread();
        assert!((middle - at).abs() < 2e-11 && wide < 3.1e-11, "{middle} {at} {wide}");
        assert!((t.line().probability() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn a_ball_keeps_its_energy_and_rolls_back() {
        let side = 2.5e-11;
        let scale = Scale { points: 400, side, step: 4e-17, levels: 1 };
        let hill = Thing::new(Shape::Block, 6e-9, 5e-10, 1.5 * EV);
        let start = Start { at: 2e-9, wide: 7e-10, energy: EV };
        let mut t = Track::new(scale, 0.0, vec![hill], true, start);
        t.roll(true);
        let furthest = (0..300)
            .map(|_| {
                t.step();
                t.ball().unwrap().at
            })
            .fold(0.0, f64::max);
        assert!((furthest - 5.75e-9).abs() < 0.1e-9, "{furthest}");
        assert!(t.ball().unwrap().at < 4e-9);
        // The wave, though, is partly past it.
        assert!(t.past(6.25e-9) > 0.03);
    }
}
