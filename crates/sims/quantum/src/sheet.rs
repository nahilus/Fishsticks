//! The landscape bench seen from above: Schrödinger's equation on a flat sheet,
//! with a wall that has gaps, posts, hills, and a screen that soaks up the wave.
//! Each step goes along x and then along y, both as in `line`, so probability is
//! kept to rounding.

use crate::HBAR;
use fs_core::Random;
use fs_core::complex::{Complex, complex};
use fs_core::math::{Sum, exp};

/// Two gaps in the wall, or one if `both` is false.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gaps {
    pub width: f64,
    /// From the middle of one to the middle of the other.
    pub apart: f64,
    /// Which are open: upper, lower.
    pub open: [bool; 2],
    /// Something at the upper gap changes its own state when the electron passes.
    pub watched: bool,
}

/// Something round. Places are measured from the middle of the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Post {
    pub at: [f64; 2],
    pub radius: f64,
    /// U on it, in joules. Without it, nothing gets in.
    pub high: Option<f64>,
}

/// How the electron begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub at: [f64; 2],
    /// One standard deviation of its place, along x and y.
    pub wide: [f64; 2],
    /// Its velocity, as a part of the speed that the sheet was made for.
    pub way: [f64; 2],
}

/// What stands on the sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub gaps: Option<Gaps>,
    pub posts: Vec<Post>,
    /// The screen is there. Without it, the right edge is as the others.
    pub screen: bool,
    pub flight: Flight,
}

/// Points along x and y. The wall and the screen stand at these columns.
pub const SIZE: [usize; 2] = [240, 180];
pub const WALL: [usize; 2] = [78, 82];
/// The screen soaks up the wave over some cells from `SOAKS` on, as a hard one
/// would throw part of it back. On average, that happens at `SCREEN`.
pub const SCREEN: usize = 212;
const SOAKS: usize = 200;
/// Cells at the other three edges that soak up what misses.
const EDGE: usize = 24;

#[derive(Clone, Debug)]
pub struct Sheet {
    pub mass: f64,
    side: f64,
    step: f64,
    speed: f64,
    plan: Plan,
    solid: Vec<bool>,
    /// What half a step on the hills does to the wave, if there are any.
    hills: Vec<Complex>,
    /// The wave while the watcher has seen nothing, and while it has.
    waves: [Vec<Complex>; 2],
    along: Vec<[Complex; 2]>,
    athwart: Vec<[Complex; 2]>,
    soak: [Vec<f64>; 2],
    /// Probability that the screen took in, row by row, in this step and so far.
    caught: Vec<f64>,
    now: Vec<f64>,
    missed: Sum,
    steps: u64,
}

impl Plan {
    /// A wall with gaps, a screen, and an electron that flies at them, for cells
    /// of this size.
    pub fn wall(gaps: Gaps, side: f64) -> Self {
        let at = [(44.0 - (SIZE[0] - 1) as f64 / 2.0) * side, 0.0];
        let flight = Flight { at, wide: [9.0 * side, 30.0 * side], way: [1.0, 0.0] };
        Self { gaps: Some(gaps), posts: vec![], screen: true, flight }
    }
}

impl Sheet {
    /// An electron, or something else with a mass, of a given wavelength. A
    /// wavelength is `per` cells long.
    pub fn new(mass: f64, wave: f64, per: f64, plan: Plan) -> Self {
        let side = wave / per;
        let speed = fs_core::constants::NATURE.h / (wave * mass);
        let mut s = Self {
            mass,
            side,
            // It moves on by this part of a cell in a step.
            step: 0.6 * side / speed,
            speed,
            plan,
            solid: vec![],
            hills: vec![],
            waves: [vec![], vec![]],
            along: vec![],
            athwart: vec![],
            soak: [vec![0.0; SIZE[0]], vec![0.0; SIZE[1]]],
            caught: vec![0.0; SIZE[1]],
            now: vec![0.0; SIZE[1]],
            missed: Sum::default(),
            steps: 0,
        };
        let energy = 0.5 * mass * speed * speed;
        let ramp = |i: usize, deep: usize| {
            let part = (deep - i.min(deep)) as f64 / deep as f64;
            0.6 * energy * part * part
        };
        let right = if s.plan.screen { SIZE[0] - SOAKS } else { EDGE };
        s.soak[0] = (0..SIZE[0]).map(|x| ramp(x, EDGE).max(ramp(SIZE[0] - 1 - x, right))).collect();
        s.soak[1] = (0..SIZE[1]).map(|y| ramp(y, EDGE).max(ramp(SIZE[1] - 1 - y, EDGE))).collect();
        s.build();
        s.fire();
        s
    }

    /// Nothing gets into this cell.
    pub fn solid(&self, x: usize, y: usize) -> bool {
        self.solid[y * SIZE[0] + x]
    }

    fn blocks(&self, x: usize, y: usize) -> bool {
        let wall = self.plan.gaps.is_some() && (WALL[0]..WALL[1]).contains(&x) && self.gap(y).is_none();
        wall || self.plan.posts.iter().any(|p| p.high.is_none() && self.on(p, x, y))
    }

    fn on(&self, p: &Post, x: usize, y: usize) -> bool {
        let (dx, dy) = (self.across(x) - p.at[0], self.height(y) - p.at[1]);
        dx * dx + dy * dy < p.radius * p.radius
    }

    /// Which gap this row goes through: 0 is the upper one.
    pub fn gap(&self, y: usize) -> Option<usize> {
        let gaps = self.plan.gaps?;
        let high = self.height(y);
        let near = |centre: f64| (high - centre).abs() < 0.5 * gaps.width;
        let half = 0.5 * gaps.apart;
        (0..2).find(|&k| gaps.open[k] && near([half, -half][k]))
    }

    /// Of a column to the right of the middle, in metres.
    pub fn across(&self, x: usize) -> f64 {
        (x as f64 - (SIZE[0] - 1) as f64 / 2.0) * self.side
    }

    /// Of a row above the middle, in metres.
    pub fn height(&self, y: usize) -> f64 {
        (y as f64 - (SIZE[1] - 1) as f64 / 2.0) * self.side
    }

    fn build(&mut self) {
        let turn = self.step / (2.0 * HBAR);
        let tie = HBAR * HBAR / (2.0 * self.mass * self.side * self.side) * turn;
        let [w, h] = SIZE;
        self.solid = (0..w * h).map(|i| self.blocks(i % w, i / w)).collect();
        let solid = &self.solid;
        let hills: Vec<Post> = self.plan.posts.iter().filter(|p| p.high.is_some()).copied().collect();
        if !hills.is_empty() {
            let high = |i: usize| {
                let here = hills.iter().filter(|p| self.on(p, i % w, i / w));
                here.map(|p| p.high.unwrap_or(0.0)).sum::<f64>()
            };
            self.hills = (0..w * h).map(|i| Complex::turned(-high(i) * turn)).collect();
        }
        for way in 0..2 {
            let mut all = vec![[Complex::default(); 2]; w * h];
            let back = [1, w][way];
            for i in 0..w * h {
                if solid[i] {
                    // Nothing gets in, and nothing passes on.
                    continue;
                }
                let place = [i % w, i / w][way];
                let whole = complex(1.0 + self.soak[way][place] * turn, 2.0 * tie);
                let first = place == 0 || solid[i - back];
                let before = if first { Complex::default() } else { all[i - back][0] };
                let pivot = Complex::ONE / (whole - complex(0.0, -tie) * before);
                all[i] = [complex(0.0, -tie) * pivot, pivot];
            }
            *[&mut self.along, &mut self.athwart][way] = all;
        }
    }

    /// Start the next one.
    pub fn fire(&mut self) {
        let [w, h] = SIZE;
        let k = self.mass * self.speed / HBAR;
        let Flight { at, wide, way } = self.plan.flight;
        let one = |i: usize| {
            if self.solid[i] {
                return Complex::default();
            }
            let (x, y) = (self.across(i % w) - at[0], self.height(i / w) - at[1]);
            let (a, b) = (x / (2.0 * wide[0]), y / (2.0 * wide[1]));
            Complex::turned(k * (way[0] * x + way[1] * y)) * exp(-a * a - b * b)
        };
        let mut wave: Vec<Complex> = (0..w * h).map(one).collect();
        let all = wave.iter().map(|z| z.square()).sum::<f64>() * self.side * self.side;
        wave.iter_mut().for_each(|z| *z = *z * (1.0 / all.sqrt()));
        let empty = if self.watched() { vec![Complex::default(); w * h] } else { vec![] };
        self.waves = [wave, empty];
        self.caught.fill(0.0);
        self.now.fill(0.0);
        self.missed = Sum::default();
    }

    fn watched(&self) -> bool {
        self.plan.gaps.is_some_and(|g| g.watched)
    }

    pub fn step(&mut self) {
        self.now.fill(0.0);
        self.climb();
        self.go_along();
        self.go_across();
        self.climb();
        self.steps += 1;
    }

    /// Half a step of the hills alone.
    fn climb(&mut self) {
        for wave in self.waves.iter_mut().filter(|v| !v.is_empty()) {
            wave.iter_mut().zip(&self.hills).for_each(|(z, turn)| *z = *z * *turn);
        }
    }

    /// The upper gap leads to the sheet on which the watcher has seen it.
    fn cross(&mut self) {
        if !self.watched() {
            return;
        }
        let w = SIZE[0];
        let middle = WALL[0].midpoint(WALL[1]);
        let rows: Vec<usize> = (0..SIZE[1]).filter(|&y| self.gap(y) == Some(0)).collect();
        let [a, b] = &mut self.waves;
        for y in rows {
            let right = y * w + middle..(y + 1) * w;
            a[right.clone()].swap_with_slice(&mut b[right]);
        }
    }

    fn go_along(&mut self) {
        self.cross();
        let w = SIZE[0];
        let off = self.off();
        let rate = 2.0 * self.step * self.side * self.side / HBAR;
        let mut half = vec![Complex::default(); w];
        for wave in self.waves.iter_mut().filter(|v| !v.is_empty()) {
            for (y, (row, solve)) in wave.chunks_exact_mut(w).zip(self.along.chunks_exact(w)).enumerate() {
                let mut last = Complex::default();
                for ((h, z), [_, pivot]) in half.iter_mut().zip(&*row).zip(solve) {
                    last = (*z - off * last) * *pivot;
                    *h = last;
                }
                let mut next = Complex::default();
                for (h, [on, _]) in half.iter_mut().zip(solve).rev() {
                    next = *h - *on * next;
                    *h = next;
                }
                for (z, h) in row.iter_mut().zip(&half) {
                    *z = *h * 2.0 - *z;
                }
                let soaked = |x: usize| rate * self.soak[0][x] * half[x].square();
                self.missed.add((0..EDGE).map(soaked).sum());
                if self.plan.screen {
                    self.now[y] += (SOAKS..w).map(soaked).sum::<f64>();
                } else {
                    self.missed.add((w - EDGE..w).map(soaked).sum());
                }
            }
        }
        for (all, now) in self.caught.iter_mut().zip(&self.now) {
            *all += now;
        }
        self.cross();
    }

    fn go_across(&mut self) {
        let [w, h] = SIZE;
        let off = self.off();
        let rate = 2.0 * self.step * self.side * self.side / HBAR;
        for wave in self.waves.iter_mut().filter(|v| !v.is_empty()) {
            // All columns at once, row by row, which suits the memory.
            let mut half = wave.clone();
            for y in 0..h {
                let (done, rest) = half.split_at_mut(y * w);
                let solve = &self.athwart[y * w..(y + 1) * w];
                for x in 0..w {
                    let last = if y > 0 { done[(y - 1) * w + x] } else { Complex::default() };
                    rest[x] = (rest[x] - off * last) * solve[x][1];
                }
            }
            for y in (0..h - 1).rev() {
                let (here, after) = half.split_at_mut((y + 1) * w);
                let solve = &self.athwart[y * w..(y + 1) * w];
                for x in 0..w {
                    here[y * w + x] = here[y * w + x] - solve[x][0] * after[x];
                }
            }
            for (z, h) in wave.iter_mut().zip(&half) {
                *z = *h * 2.0 - *z;
            }
            for y in (0..EDGE).chain(h - EDGE..h) {
                let row: f64 = half[y * w..(y + 1) * w].iter().map(|z| z.square()).sum();
                self.missed.add(rate * self.soak[1][y] * row);
            }
        }
    }

    fn off(&self) -> Complex {
        complex(0.0, -HBAR / (2.0 * self.mass * self.side * self.side) * self.step / 2.0)
    }

    // ---- measuring it

    pub fn side(&self) -> f64 {
        self.side
    }

    pub fn step_size(&self) -> f64 {
        self.step
    }

    pub fn speed(&self) -> f64 {
        self.speed
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// Chance per square metre of finding it in this cell.
    pub fn density(&self, i: usize) -> f64 {
        self.waves.iter().map(|w| w.get(i).map_or(0.0, |z| z.square())).sum()
    }

    /// Chance of finding it anywhere on the sheet.
    pub fn probability(&self) -> f64 {
        self.waves.iter().flatten().map(|z| z.square()).sum::<f64>() * self.side * self.side
    }

    /// Chance that it has hit each row of the screen by now.
    pub fn caught(&self) -> &[f64] {
        &self.caught
    }

    /// The part of that from the last step.
    pub fn caught_now(&self) -> &[f64] {
        &self.now
    }

    pub fn missed(&self) -> f64 {
        self.missed.get()
    }

    pub fn probability_error(&self) -> f64 {
        self.probability() + self.missed() + self.caught.iter().sum::<f64>() - 1.0
    }

    /// Steps since the start, over all that were fired.
    pub fn step_number(&self) -> u64 {
        self.steps
    }
}

/// A row, picked with the chances given. `None` if the pick is beyond them all.
pub fn pick(chances: &[f64], random: &mut Random, of: f64) -> Option<usize> {
    let mut left = random.range(0.0, of);
    chances.iter().position(|c| {
        left -= c;
        left < 0.0
    })
}
