//! A gas in a cylinder, taken through a cycle by its piston while it touches a
//! hot body, a cold one, or neither.
//!
//! The gas is treated as a whole, with one temperature: P = Nk_BT/V and
//! E = (d/2)Nk_BT. The heat that enters, G(T_body − T), needs a difference in
//! temperature, so a real engine is never quite reversible.

use fs_core::math::{exp, ln, pow};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Carnot,
    Stirling,
    Otto,
}

/// One part of the cycle: how long, to what volume, touching which body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub part: f64,
    pub to: f64,
    pub touch: Option<usize>,
}

/// A cycle between a hot body (0) and a cold one (1).
#[derive(Clone, Debug, PartialEq)]
pub struct Cycle {
    pub engine: Engine,
    pub hot: f64,
    pub cold: f64,
    /// Smallest volume, in m³, and how many times it grows while touching the
    /// hot body, or in all for an Otto engine.
    pub least: f64,
    pub ratio: f64,
    /// Seconds for one turn.
    pub period: f64,
}

impl Cycle {
    pub fn carnot_limit(&self) -> f64 {
        1.0 - self.cold / self.hot
    }

    /// Strokes, for a gas whose molecules move in `d` directions.
    pub fn strokes(&self, d: f64) -> [Stroke; 4] {
        let (a, b) = (self.least, self.least * self.ratio);
        let stroke = |part, to, touch| Stroke { part, to, touch };
        match self.engine {
            Engine::Carnot => {
                // An adiabat takes the gas from one temperature to the other.
                let more = pow(self.hot / self.cold, d / 2.0);
                [
                    stroke(0.35, b, Some(0)),
                    stroke(0.15, b * more, None),
                    stroke(0.35, a * more, Some(1)),
                    stroke(0.15, a, None),
                ]
            }
            Engine::Stirling => [
                stroke(0.3, b, Some(0)),
                stroke(0.2, b, Some(1)),
                stroke(0.3, a, Some(1)),
                stroke(0.2, a, Some(0)),
            ],
            Engine::Otto => {
                [stroke(0.3, a, Some(0)), stroke(0.2, b, None), stroke(0.3, b, Some(1)), stroke(0.2, a, None)]
            }
        }
    }
}

/// What one turn of the engine did.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lap {
    /// Heat in from the hot body and from the cold one.
    pub heat: [f64; 2],
    /// Work done on the gas.
    pub work: f64,
    /// Change in the gas's own energy, which is zero once the engine has settled.
    pub stored: f64,
    /// Entropy made by heat crossing a difference in temperature.
    pub made: f64,
}

impl Lap {
    /// Work out over heat taken in. Only the hot body counts as the source.
    pub fn efficiency(&self) -> f64 {
        -self.work / self.heat[0]
    }
}

#[derive(Clone, Debug)]
pub struct Cylinder {
    /// Nk_B, in J/K.
    pub amount: f64,
    /// Directions in which molecules can move.
    pub directions: f64,
    /// W/K between the gas and a body it touches.
    pub contact: f64,
    pub cycle: Cycle,
    h: f64,
    steps: u64,
    volume: f64,
    t: f64,
    /// Which stroke, how much of it is done, and the volume it began with.
    stroke: usize,
    done: f64,
    from: f64,
    /// How fast it is turned, where 1 is one turn in `cycle.period`. Below zero it
    /// runs backwards, as a refrigerator.
    pace: f64,
    /// Which way it last passed the start of a turn: 1, −1, or 0 for not yet.
    passed: i8,
    /// Since the start: heat from each body, work, ∫dQ/T of the gas, entropy
    /// made, and turns completed.
    heat: [f64; 2],
    work: f64,
    over_t: f64,
    made: f64,
    laps: u64,
    /// Totals when the present turn began.
    opened: Lap,
    energy_opened: f64,
    last: Option<Lap>,
}

impl Cylinder {
    /// `amount` is Nk_B: 8.314 J/K for a mole.
    pub fn new(amount: f64, contact: f64, cycle: Cycle, h: f64) -> Self {
        let mut c = Self {
            amount,
            directions: 3.0,
            contact,
            h,
            steps: 0,
            volume: cycle.least,
            t: cycle.hot,
            stroke: 0,
            done: 0.0,
            from: cycle.least,
            pace: 1.0,
            passed: 1,
            cycle,
            heat: [0.0; 2],
            work: 0.0,
            over_t: 0.0,
            made: 0.0,
            laps: 0,
            opened: Lap::default(),
            energy_opened: 0.0,
            last: None,
        };
        c.energy_opened = c.energy();
        c
    }

    pub fn step(&mut self) {
        let strokes = self.cycle.strokes(self.directions);
        let now = strokes[self.stroke];
        let whole = now.part * self.cycle.period;
        self.warm(now.touch, self.h / 2.0);
        self.done = (self.done + self.pace * self.h / whole).clamp(0.0, 1.0);
        // A smooth start and stop, evenly in ln V.
        let eased = self.done * self.done * (3.0 - 2.0 * self.done);
        self.press(self.from * exp(eased * ln(now.to / self.from)));
        self.warm(now.touch, self.h / 2.0);
        self.steps += 1;
        // A stroke lasts a whole number of steps.
        if self.done >= 1.0 - 1e-9 {
            (self.stroke, self.done, self.from) = ((self.stroke + 1) % 4, 0.0, now.to);
            if self.stroke == 0 {
                self.finish_lap(1);
            }
        } else if self.pace < 0.0 && self.done <= 1e-9 {
            if self.stroke == 0 {
                self.finish_lap(-1);
            }
            let last = (self.stroke + 3) % 4;
            (self.stroke, self.done, self.from) = (last, 1.0, strokes[(last + 3) % 4].to);
        }
    }

    pub fn set_pace(&mut self, pace: f64) {
        self.pace = pace;
    }

    pub fn pace(&self) -> f64 {
        self.pace
    }

    /// How much of a turn is done, from 0 to 1.
    pub fn turned(&self) -> f64 {
        let strokes = self.cycle.strokes(self.directions);
        strokes[..self.stroke].iter().map(|s| s.part).sum::<f64>() + self.done * strokes[self.stroke].part
    }

    pub fn run(&mut self, steps: u64) {
        for _ in 0..steps {
            self.step();
        }
    }

    fn capacity(&self) -> f64 {
        self.directions / 2.0 * self.amount
    }

    /// No heat: TV^(2/d) stays the same.
    fn press(&mut self, to: f64) {
        let before = self.pressure();
        let was = self.volume;
        self.t *= pow(was / to, 2.0 / self.directions);
        self.volume = to;
        self.work -= (before + self.pressure()) / 2.0 * (to - was);
    }

    /// Volume fixed: the gas approaches the body's temperature.
    fn warm(&mut self, touch: Option<usize>, time: f64) {
        let Some(body) = touch else { return };
        let source = [self.cycle.hot, self.cycle.cold][body];
        let was = self.t;
        self.t = source + (was - source) * exp(-self.contact * time / self.capacity());
        let flow = |t: f64| self.contact * (source - t);
        let mean = |f: &dyn Fn(f64) -> f64| (f(was) + f(self.t)) / 2.0 * time;
        let (q, over, made) =
            (mean(&flow), mean(&|t| flow(t) / t), mean(&|t| flow(t) * (source - t) / (source * t)));
        self.heat[body] += q;
        self.over_t += over;
        self.made += made;
    }

    /// A turn counts once it comes back to its start from the other side. Rocking
    /// to and fro over the start is no turn.
    fn finish_lap(&mut self, way: i8) {
        let total = Lap { heat: self.heat, work: self.work, stored: 0.0, made: self.made };
        let o = self.opened;
        let lap = Lap {
            heat: [total.heat[0] - o.heat[0], total.heat[1] - o.heat[1]],
            work: total.work - o.work,
            stored: self.energy() - self.energy_opened,
            made: total.made - o.made,
        };
        if self.passed == way {
            self.last = Some(lap);
            self.laps += 1;
        }
        self.passed = way;
        (self.opened, self.energy_opened) = (total, self.energy());
    }

    // ---- what can be read

    pub fn step_size(&self) -> f64 {
        self.h
    }

    pub fn step_number(&self) -> u64 {
        self.steps
    }

    /// Let the clock of a new engine go on from an old one's.
    pub fn set_step_number(&mut self, steps: u64) {
        self.steps = steps;
    }

    pub fn volume(&self) -> f64 {
        self.volume
    }

    pub fn temperature(&self) -> f64 {
        self.t
    }

    pub fn pressure(&self) -> f64 {
        self.amount * self.t / self.volume
    }

    pub fn energy(&self) -> f64 {
        self.capacity() * self.t
    }

    /// Entropy of the gas, up to a constant. It depends only on the state.
    pub fn entropy(&self) -> f64 {
        self.capacity() * ln(self.t) + self.amount * ln(self.volume)
    }

    /// The body it touches now: 0 hot, 1 cold.
    pub fn touching(&self) -> Option<usize> {
        self.cycle.strokes(self.directions)[self.stroke].touch
    }

    /// Heat in from the hot body and from the cold one since the start.
    pub fn heat(&self) -> [f64; 2] {
        self.heat
    }

    /// Work done on the gas since the start.
    pub fn work(&self) -> f64 {
        self.work
    }

    /// ∫dQ/T since the start, with the gas's own temperature.
    pub fn heat_over_own_t(&self) -> f64 {
        self.over_t
    }

    /// Entropy made since the start, from each flow of heat and the two
    /// temperatures it ran between.
    pub fn made(&self) -> f64 {
        self.made
    }

    pub fn laps(&self) -> u64 {
        self.laps
    }

    pub fn last_lap(&self) -> Option<Lap> {
        self.last
    }
}
