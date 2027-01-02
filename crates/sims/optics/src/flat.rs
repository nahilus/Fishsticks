//! Maxwell's equations where nothing changes along one direction, so that a
//! picture holds it all: light through slits, glass and lenses, with E towards
//! the viewer. Yee's method, as in `fs_fields::maxwell`. Energies are for each metre of
//! height towards the viewer.
//!
//! Everything is measured by the sheet itself, from its lower left corner.

use fs_core::constants::{EPSILON, NATURE};
use fs_core::math::{TAU, asin, cos, exp, sin};
use fs_core::{Sum, V3, v3};
use std::ops::Range;
use std::sync::Arc;

/// What fills a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filling {
    /// Clear, with this index of refraction. 1 is empty space.
    Clear(f64),
    /// Perfect metal.
    Metal,
    /// Empty, but it takes in light: a wave shrinks by e over one part of a metre
    /// in this many.
    Dark(f64),
}

/// A sheet of current that swings up and down all along a line, and so sends
/// flat waves to both sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    /// How far from the left side.
    pub at: f64,
    /// Wavelength in empty space.
    pub wave: f64,
    /// Strength of E in the wave.
    pub peak: f64,
}

/// What sits still. Copies share it.
#[derive(Clone, Debug, PartialEq)]
struct Scene {
    /// 1/n² at each place, and zero in metal.
    ease: Vec<f64>,
    /// What a step leaves of the fields near the sides, across and up: for E and
    /// then for B, which sits half a cell on.
    keep: [[Vec<f64>; 2]; 2],
    /// Cells of each row that take in light, and what a step leaves of E there.
    /// None of them is in the layer. Empty if there are none at all.
    dark: Vec<Vec<(usize, f64)>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Flat {
    nx: usize,
    ny: usize,
    d: f64,
    h: f64,
    step: u64,
    /// The step at which something last changed by hand.
    since: u64,
    scene: Arc<Scene>,
    layer: usize,
    e: Vec<f64>,
    /// c times B, half a step ahead of E: across, half a cell up, and up, half a
    /// cell across.
    bx: Vec<f64>,
    by: Vec<f64>,
    pub glow: Glow,
    /// Where in its swing the current is, and how far it has come on.
    phase: f64,
    grown: f64,
    /// Columns that open and close, and what part of E each step leaves there,
    /// from the bottom up.
    shutter: Option<(Range<usize>, Vec<f64>)>,
    /// A lamp of another shape than a line.
    lamp: Option<Arc<Lamp>>,
    /// Columns where E is remembered from one step to the next.
    watched: Vec<(usize, Vec<f64>)>,
    start: f64,
    driven: Sum,
    soaked: Sum,
    /// Energy that has moved, whichever way.
    traffic: f64,
    /// Light runs 2% too fast one way, for the tests to catch.
    #[cfg(feature = "sabotage")]
    pub sabotage: bool,
}

/// For each row, the cells of a lamp and how much of the current each has: the
/// part that swings as the sine of the lamp's phase, and as its cosine.
pub type Lamp = Vec<Vec<(usize, [f64; 2])>>;

/// Swings until the current has its full strength.
const GROWS: f64 = 3.0;

impl Flat {
    /// Cells of side `d`, with a layer at every side that soaks up light.
    pub fn new(cells: [usize; 2], d: f64, layer: usize, glow: Glow) -> Self {
        let [nx, ny] = cells;
        // The most that stability allows, with a little to spare.
        let h = 0.98 * d / (NATURE.c * 2f64.sqrt());
        // Enough for a wave to lose all but e⁻⁸ of its size on the way in and out.
        let rate = 16.0 * NATURE.c / (layer as f64 * d) * h;
        let side = |n: usize, shift: f64| -> Vec<f64> {
            let one = |i: usize| {
                let x = i as f64 + shift;
                let deep = (1.0 - x.min(n as f64 - 1.0 - x) / (layer - 1) as f64).clamp(0.0, 1.0);
                exp(-rate * deep * deep * deep)
            };
            (0..n).map(one).collect()
        };
        let keep = [0.0, 0.5].map(|s| [side(nx, s), side(ny, s)]);
        let blank = vec![0.0; nx * ny];
        Self {
            nx,
            ny,
            d,
            h,
            step: 0,
            since: 0,
            scene: Arc::new(Scene { ease: vec![1.0; nx * ny], keep, dark: vec![] }),
            layer,
            e: blank.clone(),
            bx: blank.clone(),
            by: blank,
            glow,
            phase: 0.0,
            grown: 0.0,
            shutter: None,
            lamp: None,
            watched: vec![],
            start: 0.0,
            driven: Sum::default(),
            soaked: Sum::default(),
            traffic: 0.0,
            #[cfg(feature = "sabotage")]
            sabotage: false,
        }
    }

    /// Fill the sheet anew, while the light in it goes on. Each cell takes the
    /// mean n² of a few places in it, which suits E along its surfaces.
    pub fn fill(&mut self, at: impl Fn(V3) -> Filling) {
        self.fill_near(&[[V3::ZERO, self.size()]], at);
    }

    /// The same where nothing but empty space is outside some boxes, each given by
    /// its lower left and its upper right corner.
    pub fn fill_near(&mut self, boxes: &[[V3; 2]], at: impl Fn(V3) -> Filling) {
        const PARTS: usize = 4;
        let mut ease = vec![1.0; self.nx * self.ny];
        let mut dark: Vec<Vec<(usize, f64)>> = vec![];
        let mut done = vec![false; self.nx * self.ny];
        for [low, high] in boxes {
            let cells = |from: f64, to: f64, n: usize| {
                let first = ((from / self.d).floor().max(0.0) as usize).min(n);
                first..(((to / self.d).ceil() + 1.0).max(0.0) as usize).min(n).max(first)
            };
            for j in cells(low.y, high.y, self.ny) {
                for i in cells(low.x, high.x, self.nx) {
                    let c = i + self.nx * j;
                    if std::mem::replace(&mut done[c], true) {
                        continue;
                    }
                    let (mut square, mut metal, mut loss) = (0.0, 0, 0.0);
                    for k in 0..PARTS * PARTS {
                        let part = |k: usize| (k as f64 + 0.5) / PARTS as f64 - 0.5;
                        let r = v3(i as f64 + part(k % PARTS), j as f64 + part(k / PARTS), 0.0) * self.d;
                        match at(r) {
                            Filling::Clear(n) => square += n * n,
                            Filling::Metal => metal += 1,
                            Filling::Dark(rate) => (square, loss) = (square + 1.0, loss + rate),
                        }
                    }
                    let count = PARTS * PARTS;
                    ease[c] = if 2 * metal >= count { 0.0 } else { (count - metal) as f64 / square };
                    let inside = |i: usize, n: usize| (self.layer..n - self.layer).contains(&i);
                    if loss > 0.0 && ease[c] > 0.0 && inside(i, self.nx) && inside(j, self.ny) {
                        dark.resize(self.ny, vec![]);
                        let left = exp(-loss / count as f64 * NATURE.c * self.h);
                        dark[j].push((i, left));
                    }
                }
            }
        }
        for (e, k) in self.e.iter_mut().zip(&ease) {
            if *k == 0.0 {
                *e = 0.0;
            }
        }
        self.scene = Arc::new(Scene { ease, keep: self.scene.keep.clone(), dark });
        self.open_books();
    }

    /// Change the light, without a jump in its swing.
    pub fn shine(&mut self, glow: Glow) {
        self.glow = glow;
        self.open_books();
    }

    fn open_books(&mut self) {
        self.since = self.step;
        self.start = self.energy();
        (self.driven, self.soaked, self.traffic) = (Sum::default(), Sum::default(), 0.0);
    }

    /// Watch no column any more.
    pub fn forget(&mut self) {
        self.watched.clear();
    }

    /// Remember E at this distance from the left side, for `swing`.
    pub fn watch(&mut self, x: f64) -> usize {
        let i = ((x / self.d).round() as usize).min(self.nx - 1);
        self.watched.push((i, vec![0.0; self.ny]));
        self.watched.len() - 1
    }

    /// Put the lamp around a circle instead of on a line. It then sends round waves
    /// inwards and outwards.
    pub fn light_round(&mut self, middle: V3, radius: f64) {
        // The sheet is about a cell thick, and its parts add up to one sheet.
        let share = |i: usize, j: usize| {
            let r = v3(i as f64, j as f64, 0.0) * self.d - middle;
            let off = (r.length() - radius) / self.d;
            exp(-off * off) / (TAU / 2.0).sqrt()
        };
        let row = |j| (1..self.nx - 1).map(|i| (i, [share(i, j), 0.0])).filter(|c| c.1[0] > 1e-6).collect();
        self.light((0..self.ny).map(row).collect());
    }

    /// Put currents of any shape in place of the lamp: rows from the bottom up.
    /// A sheet one cell thick whose parts add up to 1 sends flat waves of size
    /// `peak` to both sides.
    pub fn light(&mut self, lamp: Lamp) {
        assert_eq!(lamp.len(), self.ny);
        self.lamp = Some(Arc::new(lamp));
        self.open_books();
    }

    /// Set how open these columns are at each height, from 0 to 1, until the next
    /// call. They act as a thin sheet that conducts at will: at 0 it is metal, and
    /// what it takes from the light counts as soaked up. This is part of the
    /// scene's motion, not a change by hand, so the books stay open.
    ///
    /// The columns must be clear and not dark, and outside the layers at the left
    /// and right.
    pub fn shutter(&mut self, columns: Range<usize>, open: Vec<f64>) {
        assert!(columns.start >= self.layer && columns.end + self.layer <= self.nx);
        assert_eq!(open.len(), self.ny);
        self.shutter = Some((columns, open));
    }

    /// Take that sheet away.
    pub fn leave_open(&mut self) {
        self.shutter = None;
    }

    pub fn step(&mut self) {
        let (nx, k) = (self.nx, NATURE.c * self.h / self.d);
        #[allow(unused_mut)]
        let mut across = k;
        #[cfg(feature = "sabotage")]
        if self.sabotage {
            across *= 1.02;
        }
        for (i, old) in &mut self.watched {
            old.iter_mut().enumerate().for_each(|(j, o)| *o = self.e[*i + nx * j]);
        }
        // The current, in the middle of the step.
        let omega = TAU * NATURE.c / self.glow.wave;
        self.grown = (self.grown + omega * self.h / TAU / GROWS).min(1.0);
        let gentle = self.grown * self.grown * (3.0 - 2.0 * self.grown);
        // A sheet of current makes half of E/(cμ₀) on either side.
        let most = 2.0 * k * self.glow.peak * gentle;
        let turned = self.phase + omega * self.h / 2.0;
        let jump = [most * sin(turned), most * cos(turned)];
        self.phase = (self.phase + omega * self.h) % TAU;
        let lit = (self.glow.at / self.d).round() as usize;
        let (mut given, mut lost) = (0.0, 0.0);
        let scene = self.scene.clone();
        let [on, half] = &scene.keep;
        let mut old = vec![0.0; nx];
        for j in 1..self.ny - 1 {
            let row = j * nx;
            let e = &mut self.e[row..row + nx];
            let (up, down) = (&self.bx[row..row + nx], &self.bx[row - nx..row]);
            let by = &self.by[row..row + nx];
            let ease = &scene.ease[row..row + nx];
            old.copy_from_slice(e);
            for i in 1..nx - 1 {
                e[i] += ease[i] * (across * (by[i] - by[i - 1]) - k * (up[i] - down[i]));
            }
            let mut shine = |i: usize, jump: f64| {
                if ease[i] > 0.0 {
                    e[i] += ease[i] * jump;
                    given += jump * (e[i] + old[i]) / 2.0;
                    // The rest of the change is what B did.
                    old[i] += ease[i] * jump;
                }
            };
            match &self.lamp {
                Some(rows) => {
                    rows[j].iter().for_each(|&(i, [a, b])| shine(i, jump[0] * a + jump[1] * b));
                }
                None => shine(lit, jump[0]),
            }
            // The shutter is outside the layers at the left and right, so only at
            // the top and bottom does a cell lose to both, and then at once.
            let gate = self.shutter.as_ref().map(|(columns, open)| (columns.clone(), open[j]));
            let part = |i: usize| match &gate {
                Some((columns, open)) if columns.contains(&i) => *open,
                _ => 1.0,
            };
            let row_in_layer = j < self.layer || j + self.layer >= self.ny;
            let between = match &gate {
                Some((columns, _)) if !row_in_layer => columns.clone(),
                _ => 0..0,
            };
            let layer = sides(self.layer, [nx, self.ny], j).chain(between);
            let layer = layer.map(|i| (i, on[0][i] * on[1][j] * part(i)));
            let dark = scene.dark.get(j).into_iter().flatten().copied();
            layer.chain(dark).for_each(|(i, part)| {
                let left = e[i] * part;
                // This much leaves, counting what it no longer gives to B.
                lost += if ease[i] > 0.0 { (e[i] - left) * (left + old[i]) / ease[i] } else { 0.0 };
                e[i] = left;
            });
        }
        let cell = EPSILON * self.d * self.d;
        self.driven.add(given * cell);
        self.traffic += given.abs() * cell;
        for j in 0..self.ny {
            let row = j * nx;
            let e = &self.e[row..row + nx];
            let by = &mut self.by[row..row + nx];
            old.copy_from_slice(by);
            for (b, w) in by.iter_mut().zip(e.windows(2)) {
                *b += k * (w[1] - w[0]);
            }
            let mut damp = |b: &mut [f64], old: &[f64], i: usize, left: f64| {
                lost += b[i] * (1.0 - left) * (old[i] + left * b[i]);
                b[i] *= left;
            };
            let near = sides(self.layer, [nx, self.ny], j);
            near.clone().for_each(|i| damp(by, &old, i, half[0][i] * on[1][j]));
            if j + 1 < self.ny {
                let bx = &mut self.bx[row..row + nx];
                old.copy_from_slice(bx);
                let above = &self.e[row + nx..row + 2 * nx];
                for ((b, a), e) in bx.iter_mut().zip(above).zip(e) {
                    *b -= k * (a - e);
                }
                near.for_each(|i| damp(bx, &old, i, on[0][i] * half[1][j]));
            }
        }
        let lost = 0.5 * lost * cell;
        self.soaked.add(lost);
        self.traffic += lost;
        self.step += 1;
    }

    pub fn run(&mut self, steps: u64) {
        (0..steps).for_each(|_| self.step());
    }

    // ---- reading

    pub fn cells(&self) -> [usize; 2] {
        [self.nx, self.ny]
    }

    pub fn side(&self) -> f64 {
        self.d
    }

    pub fn size(&self) -> V3 {
        v3(self.nx as f64 - 1.0, self.ny as f64 - 1.0, 0.0) * self.d
    }

    /// Width of the layer that soaks up light.
    pub fn margin(&self) -> f64 {
        self.layer as f64 * self.d
    }

    pub fn step_size(&self) -> f64 {
        self.h
    }

    pub fn step_number(&self) -> u64 {
        self.step
    }

    pub fn time(&self) -> f64 {
        self.step as f64 * self.h
    }

    /// Time since something was last changed by hand.
    pub fn undisturbed(&self) -> f64 {
        (self.step - self.since) as f64 * self.h
    }

    /// E towards the viewer, row by row from the lower left.
    pub fn electric(&self) -> &[f64] {
        &self.e
    }

    pub fn is_metal(&self, cell: usize) -> bool {
        self.scene.ease[cell] == 0.0
    }

    /// E along a watched column as a size and a phase: E(t) is the real part of
    /// (a + ib) e^(−iωt), with t = 0 now. Right once the light has settled.
    pub fn swing(&self, watched: usize) -> Vec<[f64; 2]> {
        let (i, old) = &self.watched[watched];
        let turn = TAU * NATURE.c / self.glow.wave * self.h;
        let (c, s) = (cos(turn), sin(turn));
        let one = |(j, old): (usize, &f64)| {
            let now = self.e[i + self.nx * j];
            [now, (now * c - old) / s]
        };
        old.iter().enumerate().map(one).collect()
    }

    /// The square of the size of the swing of E everywhere, row by row from the
    /// lower left. In steady light this does not change with time.
    pub fn brightness(&self) -> Vec<f64> {
        let at = self.bright();
        let mut all = vec![0.0; self.nx * self.ny];
        for j in 1..self.ny - 1 {
            let row = j * self.nx;
            let inner = &mut all[row + 1..row + self.nx - 1];
            inner.iter_mut().enumerate().for_each(|(i, b)| *b = at(row + 1 + i));
        }
        all
    }

    /// The same for one cell that is not at the very edge.
    pub fn bright(&self) -> impl Fn(usize) -> f64 + '_ {
        let (nx, k) = (self.nx, NATURE.c * self.h / self.d);
        let turn = TAU * k * self.d / self.glow.wave;
        let (c, s) = (cos(turn), sin(turn));
        move |i| {
            // E now and one step on give its size and phase, as in `swing`.
            let curl = self.by[i] - self.by[i - 1] - self.bx[i] + self.bx[i - nx];
            let (now, next) = (self.e[i], self.e[i] + self.scene.ease[i] * k * curl);
            (now * now + next * next - 2.0 * now * next * c) / (s * s)
        }
    }

    /// Where a watched column is.
    pub fn watched_at(&self, watched: usize) -> f64 {
        self.watched[watched].0 as f64 * self.d
    }

    /// Energy in the fields. B is taken at the time of E, as the mean of the two
    /// half steps beside it.
    pub fn energy(&self) -> f64 {
        let k = NATURE.c * self.h / self.d;
        let mut sum = 0.0;
        for j in 0..self.ny {
            for i in 0..self.nx {
                let c = i + self.nx * j;
                if self.scene.ease[c] > 0.0 {
                    sum += self.e[c] * self.e[c] / self.scene.ease[c];
                }
                if j + 1 < self.ny {
                    sum += self.bx[c] * (self.bx[c] + k * (self.e[c + self.nx] - self.e[c]));
                }
                if i + 1 < self.nx {
                    sum += self.by[c] * (self.by[c] - k * (self.e[c + 1] - self.e[c]));
                }
            }
        }
        0.5 * EPSILON * self.d * self.d * sum
    }

    /// Work done by the current since the last change by hand.
    pub fn driven(&self) -> f64 {
        self.driven.get()
    }

    /// Energy soaked up at the sides since then.
    pub fn soaked(&self) -> f64 {
        self.soaked.get()
    }

    /// What is there now, less what was, less what came in, plus what was soaked
    /// up; and the size of what should cancel.
    pub fn energy_error(&self) -> (f64, f64) {
        let now = self.energy();
        (now - self.start - self.driven.get() + self.soaked.get(), now + self.start + self.traffic)
    }

    /// The largest ∮B·dA over a cell outside the layer, and the largest flux
    /// through one side.
    pub fn magnetic_leak(&self) -> (f64, f64) {
        let (mut worst, mut most): (f64, f64) = (0.0, 0.0);
        let m = self.layer + 1;
        for j in m..self.ny - m {
            for i in m..self.nx - m {
                // Corners are where E sits, half a cell off: bx is on upright
                // sides there and by on level ones.
                let c = i + self.nx * j;
                let out = self.bx[c + 1] - self.bx[c] + self.by[c + self.nx] - self.by[c];
                worst = worst.max(out.abs());
                most = most.max(self.bx[c].abs()).max(self.by[c].abs());
            }
        }
        let area = self.d / NATURE.c;
        (worst * area, most * area)
    }

    /// Speed of this light along a row of the grid, over that of light.
    pub fn lag(&self) -> f64 {
        let k = NATURE.c * self.h / self.d;
        let half = TAU / 2.0 * self.d / self.glow.wave;
        half / asin(sin(half * k) / k)
    }

    /// Mixes every bit (FNV-1a over whole words).
    pub fn digest(&self) -> u64 {
        let mix = |hash: u64, v: &f64| {
            let mixed = (hash ^ v.to_bits()).wrapping_mul(0x0000_0100_0000_01b3);
            mixed ^ (mixed >> 29)
        };
        self.e.iter().chain(&self.bx).chain(&self.by).fold(0xcbf2_9ce4_8422_2325, mix)
    }
}

/// Cells of row `j` that are in the layer.
fn sides(layer: usize, [nx, ny]: [usize; 2], j: usize) -> impl Iterator<Item = usize> + Clone {
    let first = if j < layer || j + layer >= ny { nx } else { layer };
    (0..first).chain((nx - layer).max(first)..nx)
}
