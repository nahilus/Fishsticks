//! Nuclei that each decay by chance.

use fs_core::Random;
use fs_core::math::{Sum, exp, expm1};

#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sabotage {
    /// Old nuclei grow tired.
    Memory,
    /// The chance in a step is a little too high.
    Hasty,
}

#[derive(Clone, Debug)]
pub struct Sample {
    /// Chance of decay in a second, λ.
    pub rate: f64,
    step: f64,
    /// The step in which each was made, or `None` once it has decayed.
    born: Vec<Option<u64>>,
    /// New ones take the place of those that decay, as in something that eats.
    pub fed: bool,
    random: Random,
    steps: u64,
    /// When feeding stopped, and how many there were.
    start: (u64, usize),
    /// Decays, and the sum of all chances, of nuclei younger and older than one
    /// half-life.
    seen: [(u64, Sum); 2],
    latest: Vec<usize>,
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<Sabotage>,
}

impl Sample {
    pub fn new(count: usize, half_life: f64, step: f64, seed: u64) -> Self {
        Self {
            rate: std::f64::consts::LN_2 / half_life,
            step,
            born: vec![Some(0); count],
            fed: false,
            random: Random::new(seed),
            steps: 0,
            start: (0, count),
            seen: Default::default(),
            latest: vec![],
            #[cfg(feature = "sabotage")]
            sabotage: None,
        }
    }

    pub fn half_life(&self) -> f64 {
        std::f64::consts::LN_2 / self.rate
    }

    pub fn step(&mut self) {
        // Exact for a constant chance, however long the step.
        let chance = -expm1(-self.rate * self.step);
        let old = (self.half_life() / self.step) as u64;
        self.steps += 1;
        self.latest.clear();
        for i in 0..self.born.len() {
            let Some(born) = self.born[i] else { continue };
            let is_old = self.steps - born > old;
            #[cfg(feature = "sabotage")]
            let chance = match self.sabotage {
                Some(Sabotage::Memory) if is_old => 1.5 * chance,
                Some(Sabotage::Hasty) => 1.1 * chance,
                _ => chance,
            };
            let (count, chances) = &mut self.seen[usize::from(is_old)];
            chances.add(-expm1(-self.rate * self.step));
            if self.random.range(0.0, 1.0) < chance {
                *count += 1;
                self.latest.push(i);
                self.born[i] = self.fed.then_some(self.steps);
            }
        }
    }

    /// It stops eating, or starts again with every place filled.
    pub fn feed(&mut self, on: bool) {
        self.fed = on;
        if on {
            let now = self.steps;
            self.born.iter_mut().filter(|b| b.is_none()).for_each(|b| *b = Some(now));
        }
        self.start = (self.steps, self.left());
    }

    /// Start again with this many, all new.
    pub fn refill(&mut self, count: usize) {
        self.born = vec![Some(self.steps); count];
        self.start = (self.steps, count);
        self.seen = Default::default();
        self.latest.clear();
    }

    pub fn left(&self) -> usize {
        self.born.iter().flatten().count()
    }

    pub fn places(&self) -> usize {
        self.born.len()
    }

    pub fn is_left(&self, i: usize) -> bool {
        self.born[i].is_some()
    }

    /// Those that decayed in the last step.
    pub fn latest(&self) -> &[usize] {
        &self.latest
    }

    /// Seconds since feeding stopped, and how many there were then.
    pub fn since(&self) -> (f64, usize) {
        ((self.steps - self.start.0) as f64 * self.step, self.start.1)
    }

    /// N₀e^(−λt), and one standard deviation of the scatter about it.
    pub fn says(&self) -> [f64; 2] {
        let (t, n) = self.since();
        if self.fed {
            return [n as f64, 0.0];
        }
        let part = exp(-self.rate * t);
        [n as f64 * part, (n as f64 * part * (1.0 - part)).sqrt()]
    }

    /// For younger and for older nuclei: how many decayed, and how many the
    /// constant chance would give.
    pub fn by_age(&self) -> [(f64, f64); 2] {
        [0, 1].map(|k| (self.seen[k].0 as f64, self.seen[k].1.get()))
    }

    pub fn step_size(&self) -> f64 {
        self.step
    }

    pub fn step_number(&self) -> u64 {
        self.steps
    }
}
