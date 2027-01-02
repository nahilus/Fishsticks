//! Averages over time, with an honest error for each.

use crate::Gas;
use fs_core::V3;

/// A running mean of numbers that resemble the ones just before them. Its error
/// comes from the scatter of longer and longer blocks: once blocks are longer
/// than the memory, the estimate stops growing.
#[derive(Clone, Debug, Default)]
pub struct Mean {
    /// For blocks of 1, 2, 4… numbers: how many, their sum, the sum of their
    /// squares, and one that waits for its other half.
    levels: Vec<(u64, f64, f64, Option<f64>)>,
}

/// Blocks needed before their scatter says anything.
const ENOUGH: u64 = 24;

impl Mean {
    pub fn add(&mut self, mut x: f64) {
        for level in 0.. {
            if self.levels.len() == level {
                self.levels.push((0, 0.0, 0.0, None));
            }
            let l = &mut self.levels[level];
            *l = (l.0 + 1, l.1 + x, l.2 + x * x, l.3);
            match l.3.take() {
                None => {
                    l.3 = Some(x);
                    return;
                }
                Some(other) => x = (x + other) / 2.0,
            }
        }
    }

    pub fn count(&self) -> u64 {
        self.levels.first().map_or(0, |l| l.0)
    }

    pub fn get(&self) -> f64 {
        self.levels.first().map_or(f64::NAN, |l| l.1 / l.0 as f64)
    }

    /// One standard error. Infinite while there is too little to tell.
    pub fn error(&self) -> f64 {
        let of = |&(n, sum, squares, _): &(u64, f64, f64, Option<f64>)| {
            let (n, mean) = (n as f64, sum / n as f64);
            ((squares / n - mean * mean).max(0.0) / (n - 1.0)).sqrt()
        };
        let known = self.levels.iter().filter(|l| l.0 >= ENOUGH);
        known
            .map(of)
            .fold(None, |most: Option<f64>, e| Some(most.map_or(e, |m| m.max(e))))
            .unwrap_or(f64::INFINITY)
    }
}

/// Ranges of kinetic energy for the spread of speeds, each `WIDTH` × ½k_BT wide.
/// The last one has no end.
pub const BINS: usize = 24;
const WIDTH: f64 = 0.5;

/// Follows a gas from one moment on, and keeps what the laws are about.
#[derive(Clone, Debug)]
pub struct Watch {
    pub from: u64,
    pub energy: f64,
    pub kinetic: f64,
    pub momentum: V3,
    pub impulse: V3,
    pub weight: V3,
    pub heat: f64,
    pub heat_over_t: f64,
    pub work: f64,
    pub room: f64,
    pub disorder: f64,
    /// Fastest piston since the start, in m/s.
    pub piston: f64,
    /// Whether a warm wall was there at any time.
    pub warmed: bool,
    pub divided: bool,
    /// Largest energy that has moved, to compare errors with.
    pub scale: f64,
    /// Steps since something last disturbed the balance.
    pub calm: u64,
    /// Averages since the gas has been calm.
    pub kinetic_mean: Mean,
    /// Pressure times free room, less what the molecules' motion accounts for.
    pub excess: Mean,
    pub pressure: Mean,
    /// Kinetic energy per atom of each kind, less that of the first kind.
    pub unequal: Vec<Mean>,
    bins: Vec<Mean>,
    walls: [f64; 6],
    walls_at: u64,
}

/// Rows and columns for counting entropy.
pub const PARTS: usize = 8;
pub const ROWS: usize = 4;

/// Steps between samples.
const SAMPLE: u64 = 20;

impl Watch {
    pub fn open(gas: &Gas) -> Self {
        let t = gas.temperature();
        let mut watch = Self {
            from: gas.steps,
            energy: gas.kinetic(V3::ZERO) + gas.potential(),
            kinetic: gas.kinetic(V3::ZERO),
            momentum: gas.momentum(V3::ZERO),
            impulse: gas.impulse_from_walls(),
            weight: gas.impulse_from_pull(),
            heat: gas.heat,
            heat_over_t: gas.heat_over_t,
            work: gas.work,
            room: gas.room(t),
            disorder: gas.disorder(PARTS, ROWS),
            piston: 0.0,
            warmed: false,
            divided: gas.divider.is_some(),
            scale: gas.kinetic(V3::ZERO),
            calm: 0,
            kinetic_mean: Mean::default(),
            excess: Mean::default(),
            pressure: Mean::default(),
            unequal: vec![],
            bins: vec![],
            walls: [0.0; 6],
            walls_at: 0,
        };
        watch.settle(gas);
        watch
    }

    fn settle(&mut self, gas: &Gas) {
        self.calm = 0;
        self.kinetic_mean = Mean::default();
        self.excess = Mean::default();
        self.pressure = Mean::default();
        self.unequal = vec![Mean::default(); gas.masses.len()];
        self.bins = vec![Mean::default(); BINS];
        self.start_walls(gas);
    }

    fn start_walls(&mut self, gas: &Gas) {
        self.walls = std::array::from_fn(|w| gas.impulse(w));
        self.walls_at = gas.steps;
    }

    /// Steps for a disturbance to die out: two crossings of the box at the
    /// molecules' speed.
    fn patience(gas: &Gas) -> u64 {
        let m = gas.masses.iter().copied().fold(0.0, f64::max);
        let speed = (gas.boltzmann() * gas.temperature() / m).sqrt();
        let longest = (0..gas.dims).map(|a| gas.side(a)).fold(0.0, f64::max);
        (2.0 * longest / speed / gas.h) as u64
    }

    pub fn is_calm(&self, gas: &Gas) -> bool {
        self.calm > Self::patience(gas)
    }

    /// Call after every step of the gas.
    pub fn enter(&mut self, gas: &Gas) {
        self.piston = self.piston.max((gas.moved as f64 * gas.unit / gas.h).abs());
        self.warmed |= gas.warm.iter().any(|w| w.is_some());
        self.divided |= gas.divider.is_some();
        let warm = || gas.warm[..2 * gas.dims].iter().flatten();
        let uneven = warm().any(|t| Some(t) != warm().next());
        if gas.moved != 0 || gas.divider.is_some() || gas.pull != 0.0 || uneven {
            if self.calm != 0 {
                self.settle(gas);
            }
            return;
        }
        self.calm += 1;
        if !gas.steps.is_multiple_of(SAMPLE) {
            return;
        }
        if !self.is_calm(gas) {
            return self.start_walls(gas);
        }
        self.sample(gas);
    }

    fn sample(&mut self, gas: &Gas) {
        let (n, d, k) = (gas.len() as f64, gas.dims as f64, gas.boltzmann());
        let kinetic = gas.kinetic(V3::ZERO);
        self.kinetic_mean.add(kinetic);
        let kt = 2.0 * kinetic / (n * d);
        let t = kt / k;
        let time = (gas.steps - self.walls_at) as f64 * gas.h;
        if time > 0.0 {
            let room = gas.room(t);
            // The mean over all walls of force × distance to the opposite wall.
            let each =
                |w: usize| (gas.impulse(w) - self.walls[w]) / time * gas.free_side(w / 2, t) / (2.0 * d);
            let pushed: f64 = (0..2 * gas.dims).map(each).sum();
            self.pressure.add(pushed / room);
            self.excess.add(pushed - n * kt);
        }
        self.start_walls(gas);
        if gas.masses.len() > 1 {
            let first = gas.temperature_of(0);
            for (kind, mean) in self.unequal.iter_mut().enumerate().skip(1) {
                mean.add(gas.temperature_of(kind) - first);
            }
        }
        // Energies in units of the present mean per direction.
        let mut count = [0u32; BINS];
        for i in 0..gas.len() {
            count[((gas.kinetic_of(i) / (kt / 2.0) / WIDTH) as usize).min(BINS - 1)] += 1;
        }
        for (mean, c) in self.bins.iter_mut().zip(count) {
            mean.add(f64::from(c) / n);
        }
    }

    /// Edges of a range of kinetic energy, in units of ½k_BT.
    pub fn edges(bin: usize) -> (f64, f64) {
        let low = bin as f64 * WIDTH;
        (low, if bin == BINS - 1 { f64::INFINITY } else { low + WIDTH })
    }

    /// For each range: the share of molecules found in it, and its error.
    pub fn spread(&self) -> Vec<(f64, f64)> {
        self.bins.iter().map(|b| (b.get(), b.error())).collect()
    }
}
