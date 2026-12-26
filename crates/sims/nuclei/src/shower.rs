//! Muons made high in the air, on their way down.

use crate::particle::find;
use fs_core::constants::NATURE;
use fs_core::math::{exp, log1p};
use fs_core::spacetime::{Spacetime, gamma_of_speed};
use fs_core::{Random, V3};

/// Mean life of a muon at rest, in seconds (Particle Data Group).
pub const LIFE: f64 = 2.196_981_1e-6;
const SPACE: Spacetime = Spacetime::Minkowski { c: NATURE.c };

#[derive(Clone, Copy, Debug)]
pub struct Muon {
    /// Sideways, only to tell them apart, from 0 to 1.
    pub place: f64,
    /// Seconds of the ground's clocks since it was made.
    pub age: f64,
    /// Seconds on its own clock.
    pub own: f64,
    /// What its own clock will show when it decays.
    pub fate: f64,
    /// Its speed as a part of c.
    pub speed: f64,
    pub state: State,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Flying,
    Decayed,
    Landed,
}

#[derive(Clone, Debug)]
pub struct Shower {
    pub height: f64,
    /// Of those made from now on, as a part of c.
    pub speed: f64,
    /// Made in a second.
    pub often: f64,
    muons: Vec<Muon>,
    random: Random,
    step: f64,
    steps: u64,
    owed: f64,
    made: u64,
    /// How many ended, how many of them on the ground, how many there should be
    /// on average, and the variance of that.
    ended: (u64, u64, f64, f64),
    /// Those that wait to be counted: the time at which each would land, whether
    /// it did, and its chance.
    due: Vec<(f64, bool, f64)>,
}

impl Shower {
    pub fn new(height: f64, speed: f64, often: f64, step: f64, seed: u64) -> Self {
        Self {
            height,
            speed,
            often,
            muons: vec![],
            random: Random::new(seed),
            step,
            steps: 0,
            owed: 1.0,
            made: 0,
            ended: (0, 0, 0.0, 0.0),
            due: vec![],
        }
    }

    pub fn gamma(&self) -> f64 {
        gamma_of_speed(V3::X * self.speed, 1.0)
    }

    /// Part that should reach the ground.
    pub fn chance(&self) -> f64 {
        exp(-self.height / (self.speed * NATURE.c * self.gamma() * LIFE))
    }

    /// The same, if moving clocks did not run slow.
    pub fn chance_without(&self) -> f64 {
        exp(-self.height / (self.speed * NATURE.c * LIFE))
    }

    /// Count again from none.
    pub fn afresh(&mut self) {
        self.muons.clear();
        self.ended = (0, 0, 0.0, 0.0);
        self.due.clear();
        self.owed = 1.0;
    }

    pub fn step(&mut self) {
        self.steps += 1;
        let mass = find("muon").expect("listed").mass;
        for m in self.muons.iter_mut().filter(|m| m.state == State::Flying) {
            // How fast its clock runs comes from its momentum.
            let u = V3::X * (m.speed * NATURE.c);
            let slow = SPACE.clock_rate(SPACE.momentum(u, mass), mass);
            let lands = self.height / u.x;
            let ends = m.fate / slow;
            m.age += self.step;
            m.own += self.step * slow;
            if m.age < lands.min(ends) {
                continue;
            }
            m.state = if ends < lands { State::Decayed } else { State::Landed };
            (m.age, m.own) = (lands.min(ends), lands.min(ends) * slow);
            let p = exp(-lands * slow / LIFE);
            // Those that decay end sooner. Counted right away, they would make the
            // part that lands look too small at first.
            let now = self.steps as f64 * self.step;
            self.due.push((now + (lands - m.age).max(0.0), m.state == State::Landed, p));
        }
        let (now, ended) = (self.steps as f64 * self.step, &mut self.ended);
        self.due.retain(|&(at, landed, p)| {
            if at <= now {
                ended.0 += 1;
                ended.1 += u64::from(landed);
                ended.2 += p;
                ended.3 += p * (1.0 - p);
            }
            at > now
        });
        self.owed += self.often * self.step;
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            self.made += 1;
            let place = self.random.range(0.0, 1.0);
            let fate = -LIFE * log1p(-self.random.range(0.0, 1.0));
            let speed = self.speed;
            let new = Muon { place, age: 0.0, own: 0.0, fate, speed, state: State::Flying };
            self.muons.push(new);
        }
        // Those that ended stay for a while, to be seen.
        let most = 160;
        while self.muons.len() > most {
            match self.muons.iter().position(|m| m.state != State::Flying) {
                Some(i) => drop(self.muons.remove(i)),
                None => break,
            }
        }
    }

    pub fn muons(&self) -> &[Muon] {
        &self.muons
    }

    /// How many ended so far, and how many of them on the ground.
    pub fn ended(&self) -> (u64, u64) {
        (self.ended.0, self.ended.1)
    }

    /// How many should have landed, and one standard deviation of that.
    pub fn says(&self) -> [f64; 2] {
        [self.ended.2, self.ended.3.sqrt()]
    }

    pub fn step_size(&self) -> f64 {
        self.step
    }

    pub fn step_number(&self) -> u64 {
        self.steps
    }
}
