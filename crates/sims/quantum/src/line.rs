//! Schrödinger's equation along a line, with nothing beyond its two ends.
//!
//! Crank–Nicolson steps: the wave halfway through a step solves
//! (1 + iH·dt/2ħ) half = before, and after = 2·half − before. Whatever changes
//! probability, energy or momentum is added up from its own cause at that
//! halfway wave.

use crate::HBAR;
use fs_core::complex::{Complex, complex};
use fs_core::math::{Sum, atan2, exp};

#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sabotage {
    /// Plain steps forward in time, which make probability from nothing.
    Forward,
    /// The slope of U is felt one point too far along.
    Shifted,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub mass: f64,
    side: f64,
    step: f64,
    /// Potential energy at each point, in joules.
    energy: Vec<f64>,
    /// How strongly each point soaks up what reaches it, in joules.
    soak: Vec<f64>,
    psi: Vec<Complex>,
    half: Vec<Complex>,
    /// For the tridiagonal solve: what each row passes on, and one over its pivot.
    solve: Vec<[Complex; 2]>,
    steps: u64,
    begun: Begun,
    books: Books,
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<Sabotage>,
}

/// Averages when the wave was set.
#[derive(Clone, Copy, Debug, Default)]
struct Begun {
    energy: f64,
    momentum: f64,
}

/// What has come in or gone out since then, each from its own cause.
#[derive(Clone, Copy, Debug, Default)]
struct Books {
    /// Probability soaked up in the left and in the right half.
    gone: [Sum; 2],
    /// Energy that went with it, and work done by changing U.
    carried: Sum,
    work: Sum,
    /// Momentum that went with it, and that the slope of U and the ends gave.
    taken: Sum,
    impulse: Sum,
}

impl Line {
    /// `energy` gives U at each point, `side` apart.
    pub fn new(mass: f64, side: f64, step: f64, energy: Vec<f64>) -> Self {
        let n = energy.len();
        let mut line = Self {
            mass,
            side,
            step,
            soak: vec![0.0; n],
            psi: vec![Complex::default(); n],
            half: vec![Complex::default(); n],
            solve: vec![],
            energy,
            steps: 0,
            begun: Begun::default(),
            books: Books::default(),
            #[cfg(feature = "sabotage")]
            sabotage: None,
        };
        line.prepare();
        line
    }

    /// Let the last points at both ends soak up what reaches them.
    pub fn open_ends(mut self, points: usize, strength: f64) -> Self {
        let n = self.soak.len();
        for i in 0..points {
            let deep = (points - i) as f64 / points as f64;
            (self.soak[i], self.soak[n - 1 - i]) = (strength * deep * deep, strength * deep * deep);
        }
        self.prepare();
        self
    }

    pub fn len(&self) -> usize {
        self.psi.len()
    }

    pub fn is_empty(&self) -> bool {
        self.psi.is_empty()
    }

    /// Between two points. The first point is this far from the left end.
    pub fn side(&self) -> f64 {
        self.side
    }

    pub fn place(&self, i: usize) -> f64 {
        (i + 1) as f64 * self.side
    }

    /// The whole length, from wall to wall.
    pub fn width(&self) -> f64 {
        (self.len() + 1) as f64 * self.side
    }

    pub fn step_size(&self) -> f64 {
        self.step
    }

    pub fn step_number(&self) -> u64 {
        self.steps
    }

    pub fn energy(&self) -> &[f64] {
        &self.energy
    }

    pub fn psi(&self) -> &[Complex] {
        &self.psi
    }

    /// ħ²/2m·side², the energy with which neighbours are tied.
    fn tie(&self) -> f64 {
        HBAR * HBAR / (2.0 * self.mass * self.side * self.side)
    }

    fn prepare(&mut self) {
        let turn = self.step / (2.0 * HBAR);
        let tie = self.tie();
        // Off the diagonal of 1 + iH·dt/2ħ stands −i·tie·turn.
        let off = complex(0.0, -tie * turn);
        let mut before = Complex::default();
        self.solve.clear();
        for (u, w) in self.energy.iter().zip(&self.soak) {
            let whole = complex(1.0 + w * turn, (2.0 * tie + u) * turn);
            let pivot = Complex::ONE / (whole - off * before);
            before = off * pivot;
            self.solve.push([before, pivot]);
        }
    }

    // ---- setting it

    /// A new wave, made to have a probability of 1 in all.
    pub fn set(&mut self, wave: impl Fn(f64) -> Complex) {
        self.psi = (0..self.len()).map(|i| wave(self.place(i))).collect();
        let size = 1.0 / self.probability().sqrt();
        self.psi.iter_mut().for_each(|z| *z = *z * size);
        self.half.clone_from(&self.psi);
        self.open_books();
    }

    /// Bell-shaped, `wide` for one standard deviation of |ψ|², moving with
    /// momentum `p`.
    pub fn packet(&mut self, at: f64, wide: f64, p: f64) {
        self.set(|x| {
            let d = (x - at) / (2.0 * wide);
            Complex::turned(p * x / HBAR) * exp(-d * d)
        });
    }

    fn open_books(&mut self) {
        self.books = Books::default();
        self.begun = Begun { energy: self.mean_energy(), momentum: self.momentum() };
    }

    /// Change U by hand. The work that this does is counted.
    pub fn shape(&mut self, energy: Vec<f64>) {
        assert_eq!(energy.len(), self.len());
        let part = |i: usize| (energy[i] - self.energy[i]) * self.psi[i].square() * self.side;
        let work: f64 = (0..self.len()).map(part).sum();
        self.books.work.add(work);
        self.energy = energy;
        self.prepare();
    }

    // ---- going on

    pub fn step(&mut self) {
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(Sabotage::Forward) {
            let h = self.after_h(&self.psi);
            let k = complex(0.0, -self.step / HBAR);
            self.half.clone_from(&self.psi);
            self.psi.iter_mut().zip(h).for_each(|(z, h)| *z = *z + h * k);
            self.count();
            self.steps += 1;
            return;
        }
        let off = complex(0.0, -self.tie() * self.step / (2.0 * HBAR));
        let mut last = Complex::default();
        for ((h, z), [_, pivot]) in self.half.iter_mut().zip(&self.psi).zip(&self.solve) {
            last = (*z - off * last) * *pivot;
            *h = last;
        }
        let mut next = Complex::default();
        for (h, [on, _]) in self.half.iter_mut().zip(&self.solve).rev() {
            next = *h - *on * next;
            *h = next;
        }
        for (z, h) in self.psi.iter_mut().zip(&self.half) {
            *z = *h * 2.0 - *z;
        }
        self.count();
        self.steps += 1;
    }

    /// What the wave halfway through the step gained and lost.
    fn count(&mut self) {
        let n = self.len();
        let (dt, dx) = (self.step, self.side);
        let h = &self.half;
        // Pushes: the slope of U, and the two hard ends.
        #[cfg(feature = "sabotage")]
        let shift = usize::from(self.sabotage == Some(Sabotage::Shifted));
        #[cfg(not(feature = "sabotage"))]
        let shift = 0;
        let mut force = self.tie() * (h[0].square() - h[n - 1].square());
        for i in 0..n - 1 - shift {
            let slope = self.energy[i + 1 + shift] - self.energy[i + shift];
            if slope != 0.0 {
                force -= slope * (h[i].re * h[i + 1].re + h[i].im * h[i + 1].im);
            }
        }
        self.books.impulse.add(force * dt);
        if self.soak.iter().all(|&w| w == 0.0) {
            return;
        }
        let rate = 2.0 * dt * dx / HBAR;
        let soaked = |i: usize| h[i] * self.soak[i];
        let own = self.after_real_h(h);
        let (mut gone, mut carried, mut taken) = ([0.0; 2], 0.0, 0.0);
        for i in (0..n).filter(|&i| self.soak[i] > 0.0) {
            gone[usize::from(i > n / 2)] += rate * self.soak[i] * h[i].square();
            carried += rate * (own[i].conj() * soaked(i)).re;
            // The momentum of what is left counts from both sides of a point.
            let before = if i > 0 { h[i - 1] } else { Complex::default() };
            let after = if i + 1 < n { h[i + 1] } else { Complex::default() };
            let p = (after - before) * complex(0.0, -HBAR / (2.0 * dx));
            taken += rate * (p.conj() * soaked(i)).re;
        }
        (0..2).for_each(|k| self.books.gone[k].add(gone[k]));
        self.books.carried.add(carried);
        self.books.taken.add(taken);
    }

    /// Hψ without what is soaked up.
    fn after_real_h(&self, psi: &[Complex]) -> Vec<Complex> {
        let (n, tie) = (psi.len(), self.tie());
        let at = |i: usize| {
            let before = if i > 0 { psi[i - 1] } else { Complex::default() };
            let after = if i + 1 < n { psi[i + 1] } else { Complex::default() };
            psi[i] * (2.0 * tie + self.energy[i]) - (before + after) * tie
        };
        (0..n).map(at).collect()
    }

    #[cfg(feature = "sabotage")]
    fn after_h(&self, psi: &[Complex]) -> Vec<Complex> {
        let own = self.after_real_h(psi);
        (0..psi.len()).map(|i| own[i] - Complex::I * psi[i] * self.soak[i]).collect()
    }

    // ---- measuring it

    /// Of finding it anywhere on the line.
    pub fn probability(&self) -> f64 {
        self.psi.iter().map(|z| z.square()).sum::<f64>() * self.side
    }

    /// Of finding it between two places.
    pub fn between(&self, from: f64, to: f64) -> f64 {
        let here = |i: &usize| (from..to).contains(&self.place(*i));
        (0..self.len()).filter(here).map(|i| self.psi[i].square()).sum::<f64>() * self.side
    }

    /// Soaked up at the left and at the right end so far.
    pub fn gone(&self) -> [f64; 2] {
        self.books.gone.map(|s| s.get())
    }

    /// Averages below are over all that is left, not divided by its probability.
    pub fn mean_energy(&self) -> f64 {
        let own = self.after_real_h(&self.psi);
        self.psi.iter().zip(own).map(|(z, h)| (z.conj() * h).re).sum::<f64>() * self.side
    }

    pub fn momentum(&self) -> f64 {
        self.link().im * HBAR / self.side
    }

    /// Σψ*ψ of neighbours. Its angle is the momentum, and its size tells how
    /// alike the momenta are.
    fn link(&self) -> Complex {
        let pairs = self.psi.windows(2).map(|w| w[0].conj() * w[1]);
        pairs.fold(Complex::default(), |a, b| a + b) * self.side
    }

    /// Where it is on average, and one standard deviation of that.
    pub fn spread(&self) -> [f64; 2] {
        let all = self.probability();
        let mean = |f: &dyn Fn(f64) -> f64| {
            let one = |(i, z): (usize, &Complex)| f(self.place(i)) * z.square();
            self.psi.iter().enumerate().map(one).sum::<f64>() * self.side / all
        };
        let middle = mean(&|x| x);
        [middle, mean(&|x| (x - middle) * (x - middle)).max(0.0).sqrt()]
    }

    /// The same for its momentum. The spread is right as long as it is small
    /// against ħ/side.
    pub fn momentum_spread(&self) -> [f64; 2] {
        let link = self.link();
        let alike = link.square().sqrt() / self.probability();
        let unit = HBAR / self.side;
        [atan2(link.im, link.re) * unit, (2.0 * (1.0 - alike)).max(0.0).sqrt() * unit]
    }

    // ---- the books

    /// Probability now, plus what was soaked up, less the 1 it began with.
    pub fn probability_error(&self) -> f64 {
        self.probability() + self.gone()[0] + self.gone()[1] - 1.0
    }

    /// Change of the mean energy that no work and no outflow explains, and a
    /// size to compare it with.
    pub fn energy_error(&self) -> [f64; 2] {
        let b = &self.books;
        let now = self.mean_energy();
        let error = now - self.begun.energy + b.carried.get() - b.work.get();
        [error, self.begun.energy.abs().max(now.abs()) + b.work.get().abs()]
    }

    /// Change of the mean energy, and the work done by changing U.
    pub fn energy_change(&self) -> [f64; 2] {
        [
            self.mean_energy() - self.begun.energy + self.books.carried.get(),
            self.books.work.get(),
        ]
    }

    /// Change of the mean momentum that the mean force does not explain, and a
    /// size to compare it with.
    pub fn momentum_error(&self) -> [f64; 2] {
        let b = &self.books;
        let error = self.momentum() - self.begun.momentum + b.taken.get() - b.impulse.get();
        // As much momentum as its kinetic energy could hold.
        let most = (2.0 * self.mass * self.kinetic()).sqrt();
        [error, most.max(self.begun.momentum.abs())]
    }

    pub fn kinetic(&self) -> f64 {
        let u: f64 = self.psi.iter().zip(&self.energy).map(|(z, u)| z.square() * u).sum();
        (self.mean_energy() - u * self.side).max(0.0)
    }
}
