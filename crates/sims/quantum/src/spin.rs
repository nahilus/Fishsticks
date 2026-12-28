//! Spins of ½: magnets that sort them, and pairs that share one state.
//!
//! All directions lie in one plane, so real numbers are enough. A spin that
//! points at an angle θ from upright is cos(θ/2)·up + sin(θ/2)·down.

use fs_core::Random;
use fs_core::math::{PI, TAU, cos, sin};

/// One or two spins with one state. For two, the numbers go with up-up, up-down,
/// down-up and down-down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spins {
    parts: [f64; 4],
    pair: bool,
}

impl Spins {
    /// One that points this way.
    pub fn along(angle: f64) -> Self {
        Self { parts: [cos(angle / 2.0), sin(angle / 2.0), 0.0, 0.0], pair: false }
    }

    /// Two that are opposite whichever way they are measured. Neither has a
    /// direction of its own.
    pub fn pair() -> Self {
        let half = std::f64::consts::FRAC_1_SQRT_2;
        Self { parts: [0.0, half, -half, 0.0], pair: true }
    }

    /// The part in which spin `which` points along `angle`, if `along`, or
    /// against it.
    fn part(&self, which: usize, angle: f64, along: bool) -> Self {
        let turn = angle / 2.0 + if along { 0.0 } else { PI / 2.0 };
        let way = [cos(turn), sin(turn)];
        // How far apart up and down of this spin are in the list.
        let gap = if self.pair && which == 0 { 2 } else { 1 };
        let mut out = *self;
        for i in (0..4).filter(|i| i & gap == 0) {
            let both = way[0] * self.parts[i] + way[1] * self.parts[i + gap];
            (out.parts[i], out.parts[i + gap]) = (both * way[0], both * way[1]);
        }
        out
    }

    fn size(&self) -> f64 {
        self.parts.iter().map(|x| x * x).sum()
    }

    /// Of finding spin `which` along `angle` rather than against it.
    pub fn chance(&self, which: usize, angle: f64) -> f64 {
        self.part(which, angle, true).size()
    }

    /// Measure one. There are only two answers, and from then on the state is
    /// what goes with the answer: also for the other one of a pair.
    pub fn measure(&mut self, which: usize, angle: f64, dice: &mut Random) -> bool {
        let along = dice.range(0.0, 1.0) < self.chance(which, angle);
        *self = self.part(which, angle, along);
        let size = 1.0 / self.size().sqrt();
        self.parts.iter_mut().for_each(|x| *x *= size);
        along
    }
}

// ---- magnets in a row, as Stern and Gerlach had one

/// Silver, out of an oven: mass, speed, and the pull on its spin in each tesla
/// per metre (Bohr's magneton).
const SILVER: f64 = 1.791e-25;
const SPEED: f64 = 550.0;
const MAGNETON: f64 = 9.274_010_065_7e-24;
/// Tesla per metre in a magnet, its length, and the way to the next one.
const GRADIENT: f64 = 1.0e3;
pub const LONG: f64 = 0.035;
pub const NEXT: f64 = 0.10;
/// How far off the middle line a beam is there.
pub fn offset() -> f64 {
    let a = MAGNETON * GRADIENT / SILVER;
    let t = LONG / SPEED;
    0.5 * a * t * t + a * t * (NEXT - LONG) / SPEED
}

pub const MAGNETS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Magnet {
    /// From upright.
    pub angle: f64,
    /// Which beam goes on to the next magnet: along, or against.
    pub keeps: bool,
    /// Atoms that came out along and against.
    pub out: [u32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flyer {
    /// The magnet that it is in or behind, and metres from its front.
    pub stage: usize,
    pub gone: f64,
    /// Which way it is pushed, once it is in one.
    pub along: bool,
    pub spin: Spins,
}

impl Flyer {
    /// Off the line of its magnet, towards the way it is pushed.
    pub fn off(&self) -> f64 {
        let a = MAGNETON * GRADIENT / SILVER;
        let (inside, after) = (self.gone.clamp(0.0, LONG) / SPEED, (self.gone - LONG).max(0.0) / SPEED);
        let off = 0.5 * a * inside * inside + a * inside * after;
        if self.along { off } else { -off }
    }
}

/// Seconds in a step, and steps from one atom to the next.
pub const STEP: f64 = 4e-6;
const EACH: u64 = 9;

#[derive(Clone, Debug)]
pub struct Row {
    pub magnets: Vec<Magnet>,
    pub flyers: Vec<Flyer>,
    dice: Random,
    pub steps: u64,
    #[cfg(feature = "sabotage")]
    /// The chances are nearer to a half than they should be.
    pub blurred: bool,
}

impl Row {
    pub fn new(angles: &[f64]) -> Self {
        let one = |&angle: &f64| Magnet { angle, keeps: true, out: [0; 2] };
        Self {
            magnets: angles.iter().map(one).collect(),
            flyers: vec![],
            dice: Random::new(1922),
            steps: 0,
            #[cfg(feature = "sabotage")]
            blurred: false,
        }
    }

    /// Count afresh, since something was changed.
    pub fn afresh(&mut self) {
        self.magnets.iter_mut().for_each(|m| m.out = [0; 2]);
        self.flyers.clear();
    }

    /// The chance that atoms from the magnet before come out of this one along.
    pub fn chance(&self, stage: usize) -> f64 {
        if stage == 0 {
            // Out of the oven they point anywhere.
            return 0.5;
        }
        let from = self.magnets[stage - 1];
        let was = Spins::along(from.angle + if from.keeps { 0.0 } else { PI });
        was.chance(0, self.magnets[stage].angle)
    }

    pub fn step(&mut self) {
        self.steps += 1;
        if self.steps.is_multiple_of(EACH) && !self.magnets.is_empty() {
            self.launch();
        }
        self.move_on();
    }

    fn launch(&mut self) {
        let spin = Spins::along(self.dice.range(0.0, TAU));
        let mut f = Flyer { stage: 0, gone: -NEXT * 0.4, along: true, spin };
        self.enter(&mut f);
        self.flyers.push(f);
    }

    fn enter(&mut self, f: &mut Flyer) {
        let angle = self.magnets[f.stage].angle;
        #[cfg(feature = "sabotage")]
        if self.blurred {
            let chance = 0.5 + 0.5 * (2.0 * f.spin.chance(0, angle) - 1.0) * 0.6;
            f.along = self.dice.range(0.0, 1.0) < chance;
            f.spin = Spins::along(angle + if f.along { 0.0 } else { PI });
            return;
        }
        f.along = f.spin.measure(0, angle, &mut self.dice);
    }

    fn move_on(&mut self) {
        let mut all = std::mem::take(&mut self.flyers);
        all.retain_mut(|f| {
            let before = f.gone;
            f.gone += SPEED * STEP;
            let m = &mut self.magnets[f.stage];
            // Out of the magnet: it is seen on one side or the other.
            if before < LONG && f.gone >= LONG {
                m.out[usize::from(!f.along)] += 1;
            }
            // The one beam meets a stop halfway.
            let last = f.stage + 1 == self.magnets.len();
            let stopped = !last && f.along != self.magnets[f.stage].keeps && f.gone > 0.8 * NEXT;
            if stopped {
                return false;
            }
            if f.gone >= NEXT {
                if last {
                    return false;
                }
                (f.stage, f.gone) = (f.stage + 1, f.gone - NEXT);
                self.enter(f);
            }
            true
        });
        self.flyers = all;
    }
}

// ---- pairs, and Bell's test

/// What a pair takes along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tie {
    /// One state for both, as nature has it.
    Shared,
    /// Each has a list of all its answers, made out at the start: an arrow, of
    /// which the detector tells the nearer end. No signal goes between them.
    Lists,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Result {
    /// The two dials, and whether each particle was found along its dial.
    pub angles: [f64; 2],
    pub along: [bool; 2],
}

/// Pairs that are counted by the angle between the dials, in steps of 15°.
pub const ANGLES: usize = 13;
/// Seconds in a step, and steps of a flight from the source to both detectors.
pub const TICK: f64 = 2e-9;
pub const FLIGHT: u64 = 40;

#[derive(Clone, Debug)]
pub struct Pairs {
    pub tie: Tie,
    pub dials: [f64; 2],
    /// Each detector picks, while the pair is on its way, between its dial and a
    /// quarter turn from it.
    pub test: bool,
    /// Which of the two each one uses for the pair in flight.
    pub picks: [usize; 2],
    pub flown: u64,
    pub last: Option<Result>,
    /// By angle between the dials: opposite answers, and all.
    pub seen: [[u32; 2]; ANGLES],
    /// By picks of the left and the right one: same answers, and opposite ones.
    pub table: [[[u32; 2]; 2]; 2],
    dice: Random,
    pub steps: u64,
}

impl Pairs {
    pub fn new(dials: [f64; 2]) -> Self {
        Self {
            tie: Tie::Shared,
            dials,
            test: false,
            picks: [0; 2],
            flown: 0,
            last: None,
            seen: [[0; 2]; ANGLES],
            table: [[[0; 2]; 2]; 2],
            dice: Random::new(1964),
            steps: 0,
        }
    }

    /// The angle that a detector has for one of its picks. The quarter turns go
    /// opposite ways, which makes the most of the test.
    pub fn angle(&self, side: usize, pick: usize) -> f64 {
        self.dials[side] + [1.0, -1.0][side] * pick as f64 * PI / 2.0
    }

    /// Between two directions, 0 to π.
    pub fn between(a: f64, b: f64) -> f64 {
        let d = (a - b).rem_euclid(TAU);
        d.min(TAU - d)
    }

    pub fn afresh(&mut self) {
        self.table = [[[0; 2]; 2]; 2];
        (self.flown, self.last) = (0, None);
    }

    /// Forget all that was counted.
    pub fn forget(&mut self) {
        self.seen = [[0; 2]; ANGLES];
        self.afresh();
    }

    pub fn step(&mut self) {
        self.steps += 1;
        self.flown += 1;
        if self.test && self.flown == FLIGHT / 2 {
            // Too late for one side to hear of the other's choice.
            self.picks = [0, 1].map(|_| usize::from(self.dice.range(0.0, 1.0) < 0.5));
        }
        if !self.test {
            self.picks = [0; 2];
        }
        if self.flown == FLIGHT {
            self.last = Some(self.arrive());
        }
        if self.flown >= FLIGHT + 14 {
            self.flown = 0;
        }
    }

    fn arrive(&mut self) -> Result {
        let angles = [0, 1].map(|s| self.angle(s, self.picks[s]));
        let along = match self.tie {
            Tie::Shared => {
                let mut state = Spins::pair();
                [0, 1].map(|s| state.measure(s, angles[s], &mut self.dice))
            }
            Tie::Lists => {
                let arrow = self.dice.range(0.0, TAU);
                [cos(angles[0] - arrow) > 0.0, cos(angles[1] - arrow) <= 0.0]
            }
        };
        let opposite = usize::from(along[0] != along[1]);
        let [a, b] = self.picks;
        self.table[a][b][opposite] += 1;
        let k = Self::between(angles[0], angles[1]) / PI * (ANGLES - 1) as f64;
        let k = (k.round() as usize).min(ANGLES - 1);
        self.seen[k][0] += opposite as u32;
        self.seen[k][1] += 1;
        Result { angles, along }
    }

    /// Many more, without showing their flights.
    pub fn many(&mut self, count: usize) {
        for _ in 0..count {
            if self.test {
                self.picks = [0, 1].map(|_| usize::from(self.dice.range(0.0, 1.0) < 0.5));
            }
            self.last = Some(self.arrive());
        }
    }

    /// The part of pairs with opposite answers that is due.
    pub fn due(tie: Tie, between: f64) -> f64 {
        match tie {
            Tie::Shared => cos(between / 2.0) * cos(between / 2.0),
            Tie::Lists => 1.0 - between / PI,
        }
    }

    /// Bell's sum S, one standard deviation of it, and what is due. For answers
    /// from lists it is never above 2. `None` before every choice has come up.
    pub fn sum(&self) -> Option<[f64; 3]> {
        let (mut sum, mut scatter, mut due) = (0.0, 0.0, 0.0);
        for a in 0..2 {
            for b in 0..2 {
                let [same, opposite] = self.table[a][b].map(f64::from);
                let all = same + opposite;
                if all < 8.0 {
                    return None;
                }
                let sign = if a + b == 2 { -1.0 } else { 1.0 };
                let alike = (opposite - same) / all;
                let says = 2.0 * Self::due(self.tie, Self::between(self.angle(0, a), self.angle(1, b))) - 1.0;
                sum += sign * alike;
                due += sign * says;
                scatter += (1.0 - says * says).max(1.0 / all) / all;
            }
        }
        Some([sum, scatter.sqrt(), due])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pair_is_opposite_along_any_direction() {
        let mut dice = Random::new(1);
        for i in 0..200 {
            let angle = f64::from(i) * 0.1;
            let mut pair = Spins::pair();
            assert!((pair.chance(0, angle) - 0.5).abs() < 1e-12);
            assert!((pair.chance(1, angle) - 0.5).abs() < 1e-12);
            let first = pair.measure(0, angle, &mut dice);
            assert_eq!(pair.measure(1, angle, &mut dice), !first);
        }
    }

    #[test]
    fn a_measured_spin_gives_the_same_answer_again() {
        let mut dice = Random::new(2);
        let mut spin = Spins::along(1.0);
        let first = spin.measure(0, 0.4, &mut dice);
        for _ in 0..20 {
            assert_eq!(spin.measure(0, 0.4, &mut dice), first);
        }
    }

    #[test]
    fn silver_is_pushed_aside_by_less_than_a_millimetre() {
        assert!((0.2e-3..1.0e-3).contains(&offset()), "{}", offset());
    }
}
