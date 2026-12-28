//! A star as shells of matter. Gravity pulls each shell in, and pressure pushes
//! it out. The equations are those of Misner and Sharp, in the form of May and
//! White (1966): Einstein's gravity for anything round. For a star like the Sun
//! they are the same as Newton's to a few parts in a million, and for a cloud
//! to far less, so one engine serves them all.

use crate::balance::{ball, dead};
use crate::matter::{ATOM, Cold, Matter, crowded, radiation};
use fs_core::constants::NATURE;
use fs_core::math::{PI, exp};

const C2: f64 = NATURE.c * NATURE.c;
/// Part of the time that sound takes across a shell.
const COURANT: f64 = 0.3;

/// Deliberate bugs, so tests can prove that the laws catch them.
#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sabotage {
    /// Gravity pulls 20 % harder than it should.
    Heavy,
    /// Squeezing gas costs no work.
    FreeSqueeze,
}

#[derive(Clone, Debug)]
pub struct Star {
    pub matter: Matter,
    /// Mass of each shell, if its pieces were far apart.
    pub rest: Vec<f64>,
    /// Radii between the shells, from the middle to the surface.
    pub r: Vec<f64>,
    /// How fast they move outwards.
    pub u: Vec<f64>,
    /// Energy of each shell per kilogram, besides its mass.
    pub e: Vec<f64>,
    pub rho: Vec<f64>,
    pub p: Vec<f64>,
    /// Friction where matter runs into matter.
    q: Vec<f64>,
    /// What crowded matter of that density does, and the density.
    cold: Vec<(f64, Cold)>,
    /// Rest mass inside each radius.
    inner: Vec<f64>,
    /// All energy inside each radius, besides the rest mass.
    bound: Vec<f64>,
    /// √(1 + u²/c² − 2GM/rc²).
    flat: Vec<f64>,
    /// How fast time goes by at each radius, compared with the surface.
    pub slow: Vec<f64>,
    pull: Vec<f64>,
    /// How much the whole star weighs more if some energy is added inside each
    /// radius: less than that energy, since it also binds what lies above.
    far: Vec<f64>,
    /// So many shells are inside a black hole, or in a young star too small to
    /// follow. They no longer push.
    pub gone: usize,
    /// So many shells have come to rest under others that still fall from far
    /// away. They are left alone until something presses on them, since they
    /// would need tiny steps.
    still: usize,
    /// Shells inside this radius join the young star in the middle.
    pub swallow: f64,
    /// Without it, nothing pushes back.
    pub push: bool,
    /// Where a hand wants the surface, and how fast it gets there, in 1/s.
    pub hand: Option<[f64; 2]>,
    /// How soon each shell comes to rest, against the time it takes to go round
    /// at its distance: 1 is soon. In crowded matter it holds back only what
    /// flies out.
    pub calm: f64,
    /// How soon heat, above that of cold matter, gets out, against the time for
    /// matter of that density to fall in. For a gas, against that of the whole.
    pub cooling: f64,
    /// Fusion makes up for the heat that gets out, just so at this temperature
    /// in the middle, and more when it is hotter.
    pub burns: Option<f64>,
    /// Pressure of what is around it.
    pub outside: f64,
    pub time: f64,
    /// Work by the hand and by what is around, and heat gained, since the books
    /// were opened.
    pub work: f64,
    pub heat: f64,
    start: f64,
    /// The latest step: Σ m r u before and after, how long it took, and the mean
    /// of what the forces and the motion say.
    latest: Option<[f64; 5]>,
    /// When light could last get away from its outermost shell inside a black
    /// hole: how large that was, and the mass inside.
    pub edge: Option<[f64; 2]>,
    /// Steps taken in all.
    pub count: u64,
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<Sabotage>,
}

impl Star {
    pub fn new(matter: Matter, rest: Vec<f64>, r: Vec<f64>, e: Vec<f64>) -> Self {
        let n = rest.len();
        assert!(r.len() == n + 1 && e.len() == n && r[0] == 0.0);
        let mut star = Self {
            matter,
            rest,
            r,
            u: vec![0.0; n + 1],
            e,
            rho: vec![0.0; n],
            p: vec![0.0; n],
            q: vec![0.0; n],
            cold: vec![(0.0, crowded(1.0)); n],
            inner: vec![0.0; n + 1],
            bound: vec![0.0; n + 1],
            flat: vec![0.0; n + 1],
            slow: vec![1.0; n + 1],
            pull: vec![0.0; n + 1],
            far: vec![1.0; n + 1],
            gone: 0,
            still: 0,
            swallow: 0.0,
            push: true,
            hand: None,
            calm: 0.0,
            cooling: 0.0,
            burns: None,
            outside: 0.0,
            time: 0.0,
            work: 0.0,
            heat: 0.0,
            start: 0.0,
            latest: None,
            edge: None,
            count: 0,
            #[cfg(feature = "sabotage")]
            sabotage: None,
        };
        star.weigh();
        star.fill();
        star.look_up();
        star.forces();
        star.open_books();
        star
    }

    /// A ball of hot gas in balance, as dense in the middle as one in which
    /// P ~ ρ^(1 + 1/n). The Sun is close to n = 3.
    pub fn gas(mass: f64, radius: f64, weight: f64, n: f64, shells: usize) -> Self {
        let (table, middle, push) = ball(n);
        let matter = Matter::Gas { weight };
        let dense = middle * mass / (4.0 / 3.0 * PI * radius * radius * radius);
        let press = push * NATURE.g * mass * mass / (radius * radius * radius * radius);
        let at = |x: f64| {
            let i = table.partition_point(|t| t[0] < x).clamp(1, table.len() - 1);
            let (a, b) = (table[i - 1], table[i]);
            let part = (x - a[0]) / (b[0] - a[0]);
            [1, 2, 3].map(|k| a[k] + (b[k] - a[k]) * part)
        };
        let step = 0.78 / (shells - 1) as f64;
        let (mut rest, mut r, mut e) = (vec![], vec![0.0], vec![]);
        for i in 0..shells {
            // The thin gas near the surface goes into one shell.
            let (a, b) = (i as f64 * step, if i + 1 == shells { 1.0 } else { (i + 1) as f64 * step });
            rest.push(mass * (at(b)[0] - at(a)[0]));
            r.push(radius * b);
            let [_, thick, pushes] = at(0.5 * (a + b));
            let (rho, p) = (dense * thick, press * pushes);
            // The temperature at which gas and light together push so hard.
            let (gas, rad) = (rho * NATURE.k_b / (weight * ATOM), radiation() / 3.0);
            let mut t = (p / gas).min((p / rad).sqrt().sqrt());
            for _ in 0..50 {
                t -= (gas * t + rad * t * t * t * t - p) / (gas + 4.0 * rad * t * t * t);
            }
            e.push(matter.energy(rho, t));
        }
        Self::new(matter, rest, r, e)
    }

    /// An even cloud at rest, at so many kelvins, as dark molecular clouds are.
    /// Thin, warm gas around it pushes in from outside.
    pub fn cloud(mass: f64, radius: f64, cold: f64, outside: f64, shells: usize) -> Self {
        let matter = Matter::Cloud { weight: 2.33, cold, dark: 1e-10 };
        let edge = |i: usize| radius * fs_core::math::pow(i as f64 / shells as f64, 0.6);
        let r: Vec<f64> = (0..=shells).map(edge).collect();
        let whole = radius * radius * radius;
        let part = |i: usize| cubes(r[i], r[i + 1]) / whole;
        let rest: Vec<f64> = (0..shells).map(|i| mass * part(i)).collect();
        let rho = mass / (4.0 / 3.0 * PI * whole);
        let mut cloud = Self::new(matter, rest, r, vec![matter.energy(rho, cold); shells]);
        cloud.outside = outside;
        cloud.forces();
        cloud
    }

    /// A dead star of cold matter, held up by crowded electrons, with this
    /// density in the middle.
    pub fn dead(middle: f64, shells: usize) -> Self {
        let (whole, layers) = dead(middle, true);
        let at = |mass: f64| {
            let i = layers.partition_point(|l| l[1] < mass).clamp(1, layers.len() - 1);
            let (a, b) = (layers[i - 1], layers[i]);
            let part = (mass - a[1]) / (b[1] - a[1]);
            // Volume grows evenly with mass.
            let cube = cubes(0.0, a[0]) + cubes(a[0], b[0]) * part.min(1.0);
            [fs_core::math::cbrt(cube), a[2] + (b[2] - a[2]) * part]
        };
        // Thinner and thinner shells towards the surface.
        let edge = |i: usize| {
            let x = 1.0 - i as f64 / shells as f64;
            1.0 - fs_core::math::pow(x, 1.4)
        };
        let (mut rest, mut r, mut e) = (vec![], vec![0.0], vec![]);
        for i in 0..shells {
            let (a, b) = (edge(i), edge(i + 1));
            rest.push(whole.rest * (b - a));
            r.push(at(whole.rest * b)[0]);
            let rho = whole.rest * (b - a) / (4.0 / 3.0 * PI * cubes(r[i], r[i + 1]));
            e.push(crate::matter::crowded(rho).energy);
        }
        Self::new(Matter::Crowded, rest, r, e)
    }

    pub fn shells(&self) -> usize {
        self.rest.len()
    }

    pub fn radius(&self) -> f64 {
        self.r[self.shells()]
    }

    /// Mass that its gravity shows, in kg.
    pub fn mass(&self) -> f64 {
        self.mass_in(self.shells())
    }

    /// The same, for all inside one of the radii.
    pub fn mass_in(&self, i: usize) -> f64 {
        self.inner[i] + self.bound[i] / C2
    }

    pub fn temperature(&self, shell: usize) -> f64 {
        self.matter.temperature(self.rho[shell], self.e[shell])
    }

    /// Mass that has gone out of sight in the middle, and how large it is: a
    /// black hole, or a young star.
    pub fn swallowed(&self) -> Option<f64> {
        (self.gone > 0).then(|| self.mass_in(self.gone))
    }

    /// How fast light on its way out moves away from the middle at a radius, in
    /// parts of c, by the clock of the shell there: below zero, it falls in too.
    fn light_out(&self, i: usize) -> f64 {
        self.u[i] / NATURE.c + self.flat[i]
    }

    /// Time for a loose ball of its density to fall into its middle.
    pub fn falls_in(&self) -> f64 {
        let r = self.radius();
        PI / 2.0 * (r * r * r / (2.0 * NATURE.g * self.mass())).sqrt()
    }

    /// Rest masses change, as when more falls on. Books start again.
    pub fn weigh(&mut self) {
        for i in 0..self.shells() {
            self.inner[i + 1] = self.inner[i] + self.rest[i];
        }
    }

    /// So much more in every shell.
    pub fn grow(&mut self, by: f64) {
        self.still = 0;
        self.edge = self.edge.map(|[r, m]| [r * by, m * by]);
        let heat: Vec<f64> = (0..self.shells()).map(|j| self.e[j] - self.coldest(j)).collect();
        self.rest.iter_mut().for_each(|m| *m *= by);
        self.bound.iter_mut().for_each(|b| *b *= by);
        self.weigh();
        self.fill();
        self.look_up();
        // More matter in the same room is squeezed.
        for (j, heat) in heat.into_iter().enumerate().skip(self.gone) {
            self.e[j] = heat + self.coldest(j);
        }
        self.fill();
        self.forces();
        self.open_books();
    }

    /// Whether anything pushes back.
    pub fn let_push(&mut self, on: bool) {
        self.push = on;
        self.forces();
        self.open_books();
    }

    pub fn open_books(&mut self) {
        (self.work, self.heat, self.latest) = (0.0, 0.0, None);
        self.start = self.energy();
    }

    /// All its energy besides the rest mass: below zero if it holds together.
    pub fn energy(&self) -> f64 {
        self.bound[self.shells()]
    }

    /// All energies of gravity that it has ever had, by which to judge an error.
    pub fn scale(&self) -> f64 {
        let one = |i: usize| NATURE.g * self.inner[i] * self.load(i) / self.r[i];
        self.start.abs() + (1..=self.shells()).map(one).sum::<f64>()
    }

    /// How much energy has come from nowhere since the books were opened.
    pub fn error(&self) -> f64 {
        self.energy() - self.start - self.work - self.heat
    }

    /// Weight that each radius stands for: half of the shells beside it.
    fn load(&self, i: usize) -> f64 {
        let n = self.shells();
        let below = if i > 0 { self.rest[i - 1] } else { 0.0 };
        let above = if i < n { self.rest[i] } else { 0.0 };
        0.5 * (below + above)
    }

    /// Energy of gravity, by Newton. Below zero.
    pub fn depth(&self) -> f64 {
        let one = |i: usize| -NATURE.g * self.inner[i] * self.load(i) / self.r[i];
        (self.gone + 1..=self.shells()).map(one).sum()
    }

    pub fn motion(&self) -> f64 {
        (self.gone + 1..=self.shells()).map(|i| 0.5 * self.load(i) * self.u[i] * self.u[i]).sum()
    }

    /// Three times pressure times volume, over all shells.
    fn pushes(&self) -> f64 {
        let one = |j: usize| {
            let p = if self.loose(j) { 0.0 } else { self.p[j] + self.q[j] };
            4.0 * PI * p * cubes(self.r[j], self.r[j + 1])
        };
        let r = self.radius();
        (self.gone..self.shells()).map(one).sum::<f64>() - 4.0 * PI * r * r * r * self.outside
    }

    /// Gravity against pressure, as parts of the energy of gravity: how far the
    /// two are out of balance, and how far the motion says they must be.
    pub fn balance(&self) -> Option<[f64; 2]> {
        let [before, after, took, forces, motion] = self.latest?;
        let deep = self.depth().abs();
        Some([forces / deep, ((after - before) / took - motion) / deep])
    }

    fn swing(&self) -> f64 {
        (self.gone + 1..=self.shells()).map(|i| self.load(i) * self.r[i] * self.u[i]).sum()
    }

    /// Energy inside each radius, from the inside out, and with it the density
    /// and pressure of each shell.
    fn fill(&mut self) {
        let n = self.shells();
        if self.gone == 0 {
            (self.flat[0], self.bound[0]) = (1.0, 0.0);
        }
        // u²/c² − 2GM/rc², and √(1 + it) − 1 without losing digits.
        let less = |y: f64| y / (1.0 + (1.0 + y).max(0.0).sqrt());
        let mut before = if self.gone == 0 { 0.0 } else { self.flat[self.gone] - 1.0 };
        for j in self.gone..n {
            let i = j + 1;
            let (u, r) = (self.u[i], self.r[i]);
            let mut b = self.bound[i];
            let mut here = 0.0;
            for _ in 0..30 {
                let y = u * u / C2 - 2.0 * NATURE.g * (self.inner[i] + b / C2) / (r * C2);
                here = less(y);
                let mean = 0.5 * (before + here);
                let next = self.bound[j] + self.rest[j] * (self.e[j] * (1.0 + mean) + C2 * mean);
                let near = (next - b).abs() <= 1e-15 * (self.inner[i] * C2 * 1e-3 + next.abs());
                b = next;
                if near {
                    break;
                }
            }
            (self.bound[i], self.flat[i]) = (b, 1.0 + here);
            let space = 4.0 / 3.0 * PI * cubes(self.r[j], r);
            if space > 0.0 {
                self.rho[j] = self.rest[j] * (1.0 + 0.5 * (before + here)) / space;
            }
            before = here;
        }
    }

    /// The shell next to what is gone falls in freely.
    fn loose(&self, j: usize) -> bool {
        !self.push || (j == self.gone && j > 0)
    }

    fn pressure(&self, j: usize) -> f64 {
        if self.loose(j) {
            0.0
        } else if self.matter == Matter::Crowded {
            // Between two looks at the tables, along the slope.
            let (at, cold) = &self.cold[j];
            let heat = (self.e[j] - self.coldest(j)).max(0.0);
            cold.pressure + cold.slope * (self.rho[j] - at) + crate::matter::PUSH * self.rho[j] * heat
        } else {
            self.matter.pressure(self.rho[j], self.e[j])
        }
    }

    /// Energy per kilogram that is left when all heat is out.
    fn coldest(&self, j: usize) -> f64 {
        if self.matter != Matter::Crowded {
            return 0.0;
        }
        let (at, cold) = &self.cold[j];
        cold.energy + cold.pressure * (1.0 / at - 1.0 / self.rho[j])
    }

    fn look_up(&mut self) {
        if self.matter == Matter::Crowded {
            for j in self.gone..self.shells() {
                if !self.loose(j) {
                    self.cold[j] = (self.rho[j], crowded(self.rho[j]));
                }
            }
        }
    }

    fn sound(&self, j: usize) -> f64 {
        if self.loose(j) {
            return 0.0;
        }
        if self.matter != Matter::Crowded {
            return self.matter.sound(self.rho[j], self.p[j], self.e[j]);
        }
        let push = crate::matter::PUSH;
        let heat = (self.e[j] - self.coldest(j)).max(0.0);
        let square = self.cold[j].1.slope + (1.0 + push) * push * heat;
        (square / (1.0 + (self.e[j] + self.p[j] / self.rho[j]) / C2)).sqrt()
    }

    /// Pressures, the speed of time, and what pulls each radius.
    fn forces(&mut self) {
        let n = self.shells();
        for j in self.gone..n {
            self.p[j] = self.pressure(j);
        }
        let all = |s: &Self, j: usize| {
            if j >= n {
                s.outside
            } else if s.loose(j) {
                0.0
            } else {
                s.p[j] + s.q[j]
            }
        };
        // How much energy and pressure weigh, per rest mass.
        let heavy = |s: &Self, j: usize| 1.0 + (s.e[j] + s.p[j] / s.rho[j]) / C2;
        let mut rate = 1.0;
        self.far[n] = 1.0;
        for j in (self.gone + 1..n).rev() {
            let one = |i: usize| NATURE.g / (self.r[i] * self.flat[i].max(1e-3) * C2);
            let binds = self.rest[j] * (1.0 + self.e[j] / C2) * 0.5 * (one(j) + one(j + 1));
            self.far[j] = self.far[j + 1] * (1.0 - binds);
        }
        for i in (self.gone + 1..=n).rev() {
            let (below, above) = (all(self, i - 1), all(self, i));
            let load = self.load(i);
            let (h, rho) = if i < n {
                (0.5 * (heavy(self, i - 1) + heavy(self, i)), 0.5 * (self.rho[i - 1] + self.rho[i]))
            } else {
                (heavy(self, i - 1), self.rho[i - 1])
            };
            // Time runs slower where pressure is higher: from the middle of the
            // shell above to that of the shell below.
            self.slow[i] = if i < n { rate * exp(-0.5 * (below - above) / (rho * h * C2)) } else { 1.0 };
            rate = self.slow[i] * exp(-0.5 * (below - above) / (rho * h * C2));
            let r = self.r[i];
            let mut mass = self.mass_in(i);
            #[cfg(feature = "sabotage")]
            if self.sabotage == Some(Sabotage::Heavy) {
                mass *= 1.2;
            }
            mass += 4.0 * PI * r * r * r * 0.5 * (below + above) / C2;
            let push = self.flat[i] * 4.0 * PI * r * r * (below - above) / (load * h);
            self.pull[i] = push - NATURE.g * mass / (r * r);
        }
        if self.gone == 0 {
            self.slow[0] = self.slow[1];
        }
    }

    /// Let a core that has come to rest be, or wake it.
    fn doze(&mut self) {
        let weight = |i: usize| NATURE.g * self.mass_in(i) / (self.r[i] * self.r[i]);
        let calm = |i: usize, part: f64| self.pull[i].abs() < part * weight(i);
        if self.still > 0 {
            if self.still <= self.gone || !(self.gone + 1..=self.still).all(|i| calm(i, 5e-3)) {
                self.still = 0;
            }
        } else if self.matter == Matter::Crowded && self.count.is_multiple_of(64) {
            let slow = |i: usize| self.u[i] * self.u[i] < 1e-6 * weight(i) * self.r[i];
            let core = (self.gone + 1..self.shells()).take_while(|&i| calm(i, 1e-3) && slow(i)).last();
            // Only if what comes next is far out.
            if let Some(k) = core.filter(|&k| self.r[k + 1] > 1.5 * self.r[k]) {
                self.still = k;
                self.u[..=k].iter_mut().for_each(|u| *u = 0.0);
            }
        }
    }

    /// The first radius that may move, less one.
    fn moves(&self) -> usize {
        self.gone.max(self.still)
    }

    /// The longest step that the shells allow.
    pub fn longest(&self) -> f64 {
        let mut best = f64::INFINITY;
        for j in self.moves()..self.shells() {
            let wide = self.r[j + 1] - self.r[j];
            let sound = self.sound(j);
            let closes = (self.u[j] - self.u[j + 1]).max(0.0);
            // What falls freely must not get far in one step either.
            let falls = (NATURE.g * self.mass_in(j + 1) / self.r[j + 1]).sqrt();
            let fast = self.flat[j + 1] * sound + 4.0 * closes;
            best = best.min((wide / fast).min(0.1 * self.r[j + 1] / falls) / self.slow[j + 1]);
        }
        COURANT * best
    }

    fn own_forces(&self, i: usize) -> f64 {
        let hand = self.hand.map_or(0.0, |[to, rate]| {
            let r = self.radius();
            rate * rate * (to / r - 1.0) * self.r[i] - 2.0 * rate * self.u[i]
        });
        hand - self.friction(i)
    }

    fn friction(&self, i: usize) -> f64 {
        if self.calm == 0.0 || (self.matter == Matter::Crowded && self.u[i] < 0.0) {
            return 0.0;
        }
        let r = self.r[i];
        self.calm * (NATURE.g * self.mass_in(i) / (r * r * r)).sqrt() * self.u[i]
    }

    /// Half of a step for the speeds. Work by the hand is counted, and what is
    /// lost to friction as heat.
    fn kick(&mut self, half: f64) {
        for i in self.moves() + 1..=self.shells() {
            let t = half * self.slow[i];
            let (u, load) = (self.u[i], self.load(i));
            let (own, calm) = (self.own_forces(i), -self.friction(i));
            self.u[i] += t * (self.pull[i] + own);
            if own != 0.0 {
                let far = self.far[i] / self.flat[i];
                let mean = 0.5 * (u + self.u[i]);
                self.work += load * t * mean * (own - calm) * far;
                self.heat += load * t * mean * calm * far;
            }
        }
    }

    pub fn step(&mut self, dt: f64) {
        let n = self.shells();
        let before = [self.swing(), self.pushes() + self.depth() + self.hands(), 2.0 * self.motion()];
        self.kick(0.5 * dt);
        // Friction between shells that run into each other.
        for j in self.moves()..n {
            // Not where all of it shrinks evenly, which is no shock.
            let (a, b) = (self.r[j], self.r[j + 1]);
            let even = (b - a) * (self.u[j] + self.u[j + 1]) / (a + b);
            let closes = self.u[j] - self.u[j + 1] + even;
            let shrinks = a * a * self.u[j] > b * b * self.u[j + 1];
            self.q[j] = if closes > 0.0 && shrinks && !self.loose(j) {
                self.rho[j] * closes * (2.0 * closes + 0.3 * self.sound(j))
            } else {
                0.0
            };
        }
        let old: Vec<f64> = self.rho.clone();
        let light: Vec<[f64; 3]> = (0..=n).map(|i| [self.light_out(i), self.r[i], self.mass_in(i)]).collect();
        let was = self.radius();
        for i in self.moves() + 1..=n {
            self.r[i] += dt * self.slow[i] * self.u[i];
        }
        self.work -= self.outside * 4.0 / 3.0 * PI * cubes(was, self.radius());
        self.fill();
        self.look_up();
        let soon = self.falls_in();
        // Fusion of hydrogen goes with the fourth power of the temperature.
        let fire = self.burns.map_or(0.0, |t| {
            let hot = (self.hottest() / t).min(3.0);
            hot * hot * hot * hot
        });
        let leaks = self.cooling * (1.0 - fire);
        for j in self.moves()..n {
            if j == self.gone && j > 0 {
                (self.p[j], self.q[j]) = (0.0, 0.0);
                continue;
            }
            let squeezed = 1.0 / old[j] - 1.0 / self.rho[j];
            let (was, p0) = (self.e[j], self.p[j]);
            let share = self.rest[j] * 0.5 * (self.flat[j] + self.flat[j + 1]) * self.far[j + 1];
            if let Matter::Cloud { .. } = self.matter {
                let e = self.matter.energy(self.rho[j], 0.0);
                let mean = 0.5 * (p0 + self.matter.pressure(self.rho[j], e));
                if self.push {
                    self.heat += share * (e - was - (mean + self.q[j]) * squeezed);
                    self.e[j] = e;
                }
                continue;
            }
            #[cfg(feature = "sabotage")]
            if self.sabotage == Some(Sabotage::FreeSqueeze) {
                continue;
            }
            for _ in 0..3 {
                let mean = 0.5 * (p0 + self.pressure(j));
                self.e[j] = was + (mean + self.q[j]) * squeezed;
            }
            if leaks != 0.0 {
                let fast = match self.matter {
                    Matter::Crowded => leaks * (NATURE.g * self.rho[j]).sqrt(),
                    _ => leaks / soon,
                };
                let heat = (self.e[j] - self.coldest(j)).max(0.0);
                let more = heat * (exp(-fast * dt * self.slow[j + 1]) - 1.0);
                self.e[j] += more;
                self.heat += share * more;
            }
        }
        self.fill();
        self.forces();
        self.kick(0.5 * dt);
        self.fill();
        self.forces();
        self.time += dt;
        self.count += 1;
        let after = [self.swing(), self.pushes() + self.depth() + self.hands(), 2.0 * self.motion()];
        let mean = |k: usize| 0.5 * (before[k] + after[k]);
        self.latest = Some([before[0], after[0], dt, mean(1), mean(2)]);
        self.swallow(&light);
        self.doze();
    }

    /// What the hand and friction add to the balance.
    fn hands(&self) -> f64 {
        if self.hand.is_none() && self.calm == 0.0 {
            return 0.0;
        }
        (self.gone + 1..=self.shells()).map(|i| self.load(i) * self.r[i] * self.own_forces(i)).sum()
    }

    fn swallow(&mut self, before: &[[f64; 3]]) {
        let lost = |i: &usize| {
            let r = self.r[*i];
            r < self.swallow || 2.0 * NATURE.g * self.mass_in(*i) >= r * C2
        };
        if let Some(i) = (self.gone + 1..=self.shells()).rev().find(lost) {
            let [out, r, mass] = before[i];
            let now = self.light_out(i);
            if self.r[i] >= self.swallow && out > 0.0 {
                // Between the two steps, light stood still.
                let part = (out / (out - now)).clamp(0.0, 1.0);
                self.edge = Some([r + (self.r[i] - r) * part, mass + (self.mass_in(i) - mass) * part]);
            }
            self.gone = i;
            self.latest = None;
        }
    }

    /// Go on for so many seconds, in as many steps as it takes, but at most
    /// `most`. Tells how far it got.
    pub fn go(&mut self, seconds: f64, most: usize) -> f64 {
        let mut left = seconds;
        for _ in 0..most {
            if left <= 0.0 || self.gone == self.shells() {
                break;
            }
            let dt = self.longest().min(left);
            self.step(dt);
            left -= dt;
        }
        if self.gone == self.shells() {
            left = 0.0;
        }
        seconds - left
    }

    /// Wait until it is at rest, without counting the time.
    pub fn settle(&mut self) {
        let (calm, time, count) = (self.calm, self.time, self.count);
        self.calm = 1.5;
        for _ in 0..40 {
            self.go(self.falls_in(), 20_000);
            if self.motion() < 1e-12 * self.depth().abs() {
                break;
            }
        }
        self.u.iter_mut().for_each(|u| *u = 0.0);
        self.q.iter_mut().for_each(|q| *q = 0.0);
        (self.calm, self.time, self.count) = (calm, time, count);
        self.fill();
        self.forces();
        self.open_books();
    }

    /// Temperature in the middle.
    pub fn hottest(&self) -> f64 {
        self.temperature(self.gone.min(self.shells() - 1))
    }
}

/// b³ − a³, without losing digits.
fn cubes(a: f64, b: f64) -> f64 {
    (b - a) * (a * a + a * b + b * b)
}
