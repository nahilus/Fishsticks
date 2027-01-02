//! The molecules and how they move.
//!
//! Positions and momenta are whole numbers of a very small unit. Every push is
//! rounded the same way for both molecules of a pair, so momentum is conserved
//! exactly, sums do not depend on their order, and turning every momentum round
//! brings the gas back bit for bit.

use crate::cells::Cells;
use crate::start::{Setup, Speeds, bell, places};
use fs_core::math::{TAU, cos, ln, sin};
use fs_core::{Constants, Random};
use serde::{Deserialize, Serialize};

/// Units of position in a molecule's diameter.
const FINE: f64 = (1u64 << 32) as f64;
/// Units of momentum in the momentum that crosses one unit of position a step.
const FINER: f64 = 256.0;
/// Left, right (the piston), bottom, top, back, front.
pub const WALLS: usize = 6;
pub(crate) const NOBODY: u32 = u32::MAX;

/// Whole-number rounding that treats both directions alike, so that
/// `whole(-x) == -whole(x)`.
fn whole(x: f64) -> i64 {
    (x + 0.5f64.copysign(x)) as i64
}

/// Deliberate bugs, to prove that the laws catch them.
#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sabotage {
    /// Only one of each pair is pushed.
    OneSided,
    /// The piston's work is written down as half of what it is.
    LostWork,
    /// Heat from the walls is not written down.
    LostHeat,
    /// Molecules leave a warm wall with a plain bell-shaped normal speed.
    WrongWall,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Divider {
    pub at: i64,
}

#[derive(Clone, Debug)]
pub struct Gas {
    pub(crate) dims: usize,
    pub(crate) constants: Constants,
    /// Seconds in a step.
    pub(crate) h: f64,
    /// Metres in a unit of position.
    pub(crate) unit: f64,
    /// kg·m/s in a unit of momentum.
    pub(crate) grain: f64,
    pub(crate) diameter: f64,
    pub(crate) hardness: f64,
    /// Mass of an atom of each kind.
    pub(crate) masses: Vec<f64>,
    pub(crate) kind: Vec<u8>,
    pub(crate) r: Vec<[i64; 3]>,
    pub(crate) p: Vec<[i64; 3]>,
    /// Half a step's push at the present place.
    push: Vec<[i64; 3]>,
    /// Each atom's share of the energy of the pairs it is in.
    share: Vec<f64>,
    /// The other atom of a molecule made of two.
    pub(crate) partner: Vec<u32>,
    pub(crate) size: [i64; 3],
    /// Where the piston is going, and how far it moves in a step.
    aim: i64,
    pace: i64,
    /// How far it moved in the last step.
    pub(crate) moved: i64,
    pub(crate) divider: Option<Divider>,
    /// Which side of the divider, or of where it was, each atom started on.
    pub(crate) right: Vec<bool>,
    /// Temperature of each wall that is kept warm. The others only reflect.
    pub(crate) warm: [Option<f64>; WALLS],
    /// Which walls each atom was touching.
    touching: Vec<u8>,
    /// A pull on everything, in m/s², along −y.
    pub(crate) pull: f64,
    random: Random,
    cells: Cells,
    pub(crate) steps: u64,
    /// The last half step's push by each wall on the gas.
    press: [i64; WALLS],
    /// Impulse by each wall on the gas since the start, along its inward normal.
    pub(crate) impulse: [i64; WALLS],
    /// Impulse on the gas along the walls, from warm ones.
    pub(crate) rubbed: [i64; 3],
    /// Impulse of the pull, along −y, and its half step's push.
    pub(crate) fallen: i64,
    press_down: i64,
    /// Impulse by the divider along x, and its last half step's push.
    pub(crate) across: i64,
    press_across: i64,
    /// Heat into the gas through the walls.
    pub(crate) heat: f64,
    /// The same, divided by the temperature of the wall it came from.
    pub(crate) heat_over_t: f64,
    /// Work done on the gas by the piston.
    pub(crate) work: f64,
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<Sabotage>,
}

/// What the forces are made of, in the units of the store.
struct Rule {
    /// Diameter squared.
    reach2: f64,
    /// Push per unit of distance.
    pair: f64,
    bond_length2: f64,
    bond: f64,
    bond_energy: f64,
    hardness: f64,
}

/// Length of the bond in a molecule of two atoms, in diameters.
const BOND: f64 = 0.6;
/// Energy scale of the bond, in units of the hardness.
const BOND_STIFFNESS: f64 = 0.5;
/// A wall begins to push at this distance, in diameters.
pub(crate) const SKIN: f64 = 0.5;

impl Gas {
    pub(crate) fn new(setup: &Setup) -> Self {
        let constants = Constants::default();
        let mut random = Random::new(setup.seed);
        let dims = if setup.size[2] > 0.0 { 3 } else { 2 };
        let unit = setup.diameter / FINE;
        let heaviest = setup.kinds.iter().map(|k| k.mass).fold(0.0, f64::max);
        let size = setup.size.map(|s| whole(s / unit));
        let mut gas = Self {
            dims,
            constants,
            h: setup.step,
            unit,
            grain: heaviest * unit / setup.step / FINER,
            diameter: setup.diameter,
            hardness: setup.hardness,
            masses: setup.kinds.iter().map(|k| k.mass).collect(),
            kind: vec![],
            r: vec![],
            p: vec![],
            push: vec![],
            share: vec![],
            partner: vec![],
            size,
            aim: size[0],
            pace: 0,
            moved: 0,
            divider: None,
            right: vec![],
            warm: [None; WALLS],
            touching: vec![],
            pull: 0.0,
            random,
            cells: Cells::default(),
            steps: 0,
            press: [0; WALLS],
            impulse: [0; WALLS],
            rubbed: [0; 3],
            fallen: 0,
            press_down: 0,
            across: 0,
            press_across: 0,
            heat: 0.0,
            heat_over_t: 0.0,
            work: 0.0,
            #[cfg(feature = "sabotage")]
            sabotage: None,
        };
        let edge = SKIN * setup.diameter;
        for (k, kind) in setup.kinds.iter().enumerate() {
            let low = [kind.from * setup.size[0] + edge, edge, edge];
            let high = [kind.to * setup.size[0] - edge, setup.size[1] - edge, setup.size[2] - edge];
            let gap = setup.diameter * if kind.pair { 1.0 + BOND } else { 1.0 };
            for at in places(&mut random, kind.count, low, high, dims, gap) {
                if !kind.pair {
                    gas.insert(k, at);
                    continue;
                }
                let angle = random.range(0.0, TAU);
                let half = [cos(angle), sin(angle), 0.0].map(|c| c * BOND * setup.diameter / 2.0);
                let first = gas.r.len() as u32;
                gas.insert(k, std::array::from_fn(|a| at[a] + half[a]));
                gas.insert(k, std::array::from_fn(|a| at[a] - half[a]));
                gas.partner[first as usize] = first + 1;
                gas.partner[first as usize + 1] = first;
            }
        }
        gas.random = random;
        gas.feel();
        gas.set_speeds(setup.temperature, setup.speeds);
        gas
    }

    fn insert(&mut self, kind: usize, at: [f64; 3]) {
        self.kind.push(kind as u8);
        self.r.push(at.map(|x| whole(x / self.unit)));
        self.p.push([0; 3]);
        self.push.push([0; 3]);
        self.share.push(0.0);
        self.partner.push(NOBODY);
        self.right.push(false);
        self.touching.push(0);
    }

    /// Give every molecule a new velocity, so that the mean energy is exactly
    /// what the temperature asks for.
    pub fn set_speeds(&mut self, temperature: f64, speeds: Speeds) {
        let kt = self.constants.k_b * temperature;
        let dims = self.dims;
        let mut fresh: Vec<[f64; 3]> = Vec::with_capacity(self.len());
        for i in 0..self.len() {
            let width = (self.mass(i) * kt).sqrt();
            let ([a, b], [c, _]) = (bell(&mut self.random), bell(&mut self.random));
            let mut p = [a, b, if dims == 3 { c } else { 0.0 }];
            if speeds == Speeds::Alike {
                let long = (p.iter().map(|x| x * x).sum::<f64>()).sqrt();
                p = p.map(|x| x / long * (dims as f64).sqrt());
            }
            fresh.push(p.map(|x| x * width));
        }
        let twice: f64 =
            fresh.iter().enumerate().map(|(i, p)| p.iter().map(|x| x * x).sum::<f64>() / self.mass(i)).sum();
        let scale = ((self.len() * dims) as f64 * kt / twice).sqrt();
        for (p, q) in self.p.iter_mut().zip(fresh) {
            *p = q.map(|x| whole(x * scale / self.grain));
        }
    }

    pub fn len(&self) -> usize {
        self.r.len()
    }

    pub fn is_empty(&self) -> bool {
        self.r.is_empty()
    }

    pub(crate) fn mass(&self, i: usize) -> f64 {
        self.masses[self.kind[i] as usize]
    }

    // ---- by hand

    /// Send the piston to `length` metres from the far wall, at `speed`.
    /// It stops where the molecules would fill 0.4 of the space.
    pub fn move_piston(&mut self, length: f64, speed: f64) {
        let across: f64 = (1..self.dims).map(|a| self.size[a] as f64 * self.unit).product();
        let least = self.len() as f64 * self.volume_of_one() / 0.4 / across;
        self.aim = whole(length.max(least).max(4.0 * self.diameter) / self.unit);
        self.pace = whole(speed.abs() * self.h / self.unit).max(1);
    }

    /// Keep a wall at a temperature, or let it only reflect.
    pub fn warm(&mut self, wall: usize, temperature: Option<f64>) {
        self.warm[wall] = temperature;
        self.touch();
    }

    pub fn warm_all(&mut self, temperature: Option<f64>) {
        self.warm = std::array::from_fn(|w| temperature.filter(|_| w < 2 * self.dims));
        self.touch();
    }

    /// Note who touches a warm wall now, so that only those can leave it.
    fn touch(&mut self) {
        let skin = whole(SKIN * FINE);
        for i in 0..self.len() {
            let near = |w: &usize| self.warm[*w].is_some() && self.gap_to(i, *w) < skin;
            self.touching[i] = (0..2 * self.dims).filter(near).fold(0, |bits, w| bits | 1 << w);
        }
    }

    /// Put a wall across the box, or take it away. Taking it away does no work
    /// if nothing touches it.
    pub fn divide(&mut self, at: Option<f64>) {
        self.divider = at.map(|x| Divider { at: whole(x / self.unit) });
        if let Some(d) = self.divider {
            for (right, r) in self.right.iter_mut().zip(&self.r) {
                *right = r[0] > d.at;
            }
        }
        self.feel();
    }

    /// A pull on every molecule along −y, in m/s².
    pub fn set_pull(&mut self, g: f64) {
        self.pull = g;
        self.feel();
    }

    /// Turn every momentum round. The gas then runs its past backwards.
    pub fn reverse(&mut self) {
        for p in &mut self.p {
            *p = p.map(|x| -x);
        }
    }

    // ---- moving on

    pub fn step(&mut self) {
        self.kick();
        self.drift();
        self.feel();
        self.kick();
        if self.warm.iter().any(|w| w.is_some()) {
            self.exchange_heat();
        }
        self.steps += 1;
    }

    pub fn run(&mut self, steps: u64) {
        for _ in 0..steps {
            self.step();
        }
    }

    fn kick(&mut self) {
        for (p, f) in self.p.iter_mut().zip(&self.push) {
            for a in 0..3 {
                p[a] += f[a];
            }
        }
        for w in 0..WALLS {
            self.impulse[w] += self.press[w];
        }
        self.across += self.press_across;
        self.fallen += self.press_down;
        // Only the piston moves, so only it does work.
        #[allow(unused_mut)]
        let mut work = -self.press[1] as f64 * self.grain * self.piston_speed();
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(Sabotage::LostWork) {
            work *= 0.5;
        }
        self.work += work;
    }

    /// In m/s, positive outwards.
    pub fn piston_speed(&self) -> f64 {
        self.step_of_piston() as f64 * self.unit / self.h
    }

    fn step_of_piston(&self) -> i64 {
        (self.aim - self.size[0]).clamp(-self.pace, self.pace)
    }

    fn drift(&mut self) {
        let heaviest = self.masses.iter().copied().fold(0.0, f64::max);
        for i in 0..self.r.len() {
            let ease = heaviest / self.masses[self.kind[i] as usize] / FINER;
            for a in 0..self.dims {
                self.r[i][a] += whole(self.p[i][a] as f64 * ease);
            }
        }
        self.moved = self.step_of_piston();
        self.size[0] += self.moved;
    }

    fn rule(&self) -> Rule {
        let reach2 = FINE * FINE;
        // Half a step's impulse, in units of momentum, per unit of distance.
        let half = 0.5 * self.h / self.grain / self.unit;
        Rule {
            reach2,
            pair: 6.0 * self.hardness * half / reach2,
            bond_length2: BOND * BOND * reach2,
            bond: 4.0 * BOND_STIFFNESS * self.hardness * half / (BOND * BOND * reach2),
            bond_energy: BOND_STIFFNESS * self.hardness,
            hardness: self.hardness,
        }
    }

    /// Work out every push at the present places.
    ///
    /// Two atoms r apart have energy ε(1 − r²/d²)³ when closer than d, and a
    /// molecule's bond has ½ε(r²/b² − 1)².
    fn feel(&mut self) {
        let size = self.size.map(|s| s as f64);
        self.cells.sort(&self.r, size, self.dims, FINE);
        let rule = self.rule();
        let (cells, partner) = (&self.cells, &self.partner);
        #[cfg(feature = "sabotage")]
        let one_sided = self.sabotage == Some(Sabotage::OneSided);
        #[cfg(not(feature = "sabotage"))]
        let one_sided = false;
        let find = |from: usize, out: &mut [([i64; 3], f64)]| {
            for (k, out) in out.iter_mut().enumerate() {
                let k = from + k;
                let (me, at) = (cells.order[k], cells.at[k]);
                let mate = partner[me as usize];
                let (mut f, mut u) = ([0i64; 3], 0.0);
                cells.near(at, |run| {
                    for j in run {
                        let d: [f64; 3] = std::array::from_fn(|a| at[a] - cells.at[j][a]);
                        let far2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                        if far2 >= rule.reach2 || j == k || cells.order[j] == mate {
                            continue;
                        }
                        let s = 1.0 - far2 / rule.reach2;
                        u += 0.5 * rule.hardness * s * s * s;
                        if one_sided && me > cells.order[j] {
                            continue;
                        }
                        for a in 0..3 {
                            f[a] += whole(rule.pair * s * s * d[a]);
                        }
                    }
                });
                *out = (f, u);
            }
        };
        let mut found = vec![([0i64; 3], 0.0); self.r.len()];
        let workers = workers(self.r.len());
        if workers == 1 {
            find(0, &mut found);
        } else {
            let part = self.r.len().div_ceil(workers);
            std::thread::scope(|s| {
                for (n, out) in found.chunks_mut(part).enumerate() {
                    let find = &find;
                    s.spawn(move || find(n * part, out));
                }
            });
        }
        for (k, found) in found.into_iter().enumerate() {
            let i = self.cells.order[k] as usize;
            (self.push[i], self.share[i]) = found;
        }
        self.feel_bonds(&rule);
        self.feel_walls();
    }

    fn feel_bonds(&mut self, rule: &Rule) {
        for i in 0..self.r.len() {
            let j = self.partner[i] as usize;
            if self.partner[i] == NOBODY || j < i {
                continue;
            }
            let d: [f64; 3] = std::array::from_fn(|a| (self.r[i][a] - self.r[j][a]) as f64);
            let long = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) / rule.bond_length2 - 1.0;
            for a in 0..3 {
                let f = whole(-rule.bond * long * d[a]);
                self.push[i][a] += f;
                self.push[j][a] -= f;
            }
            let u = 0.5 * rule.bond_energy * long * long;
            self.share[i] += u;
            self.share[j] += u;
        }
    }

    /// Distance from a wall, in units.
    fn gap_to(&self, i: usize, wall: usize) -> i64 {
        let x = self.r[i][wall / 2];
        if wall.is_multiple_of(2) { x } else { self.size[wall / 2] - x }
    }

    /// A wall at distance x has energy ε(1 − x/w)³ when x < w.
    fn feel_walls(&mut self) {
        let skin = SKIN * FINE;
        let half = 0.5 * self.h / self.grain;
        let strength = 3.0 * self.hardness / (skin * self.unit) * half;
        (self.press, self.press_across, self.press_down) = ([0; WALLS], 0, 0);
        for i in 0..self.r.len() {
            let press = |gas: &mut Self, x: f64, axis: usize, inward: i64| {
                let s = 1.0 - x / skin;
                if s <= 0.0 {
                    return 0;
                }
                let f = whole(strength * s * s);
                gas.push[i][axis] += inward * f;
                gas.share[i] += gas.hardness * s * s * s;
                f
            };
            for w in 0..2 * self.dims {
                let x = self.gap_to(i, w);
                let f = press(self, x as f64, w / 2, if w.is_multiple_of(2) { 1 } else { -1 });
                self.press[w] += f;
            }
            if let Some(d) = self.divider {
                let side = if self.right[i] { 1 } else { -1 };
                let f = press(self, ((self.r[i][0] - d.at) * side) as f64, 0, side);
                self.press_across += side * f;
            }
            if self.pull != 0.0 {
                let f = whole(self.mass(i) * self.pull * half);
                self.push[i][1] -= f;
                self.press_down += f;
            }
        }
    }

    /// Whoever leaves the skin of a warm wall does so as if it had come out of a
    /// gas at the wall's temperature.
    fn exchange_heat(&mut self) {
        let skin = whole(SKIN * FINE);
        let speed = self.moved as f64 * self.unit / self.h;
        for i in 0..self.r.len() {
            let before = self.touching[i];
            let mut now = 0;
            for w in 0..2 * self.dims {
                let Some(t) = self.warm[w] else { continue };
                if self.gap_to(i, w) < skin {
                    now |= 1 << w;
                } else if before & (1 << w) != 0 {
                    self.leave(i, w, t, if w == 1 { speed } else { 0.0 });
                }
            }
            self.touching[i] = now;
        }
    }

    fn leave(&mut self, i: usize, wall: usize, temperature: f64, wall_speed: f64) {
        let (axis, inward) = (wall / 2, if wall.is_multiple_of(2) { 1.0 } else { -1.0 });
        let m = self.mass(i);
        let width = (m * self.constants.k_b * temperature).sqrt();
        let along = bell(&mut self.random);
        #[allow(unused_mut)]
        let mut out = (-2.0 * ln(1.0 - self.random.range(0.0, 1.0))).sqrt();
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(Sabotage::WrongWall) {
            out = along[0].abs();
        }
        let old = self.p[i];
        let mut others = along.into_iter();
        for a in 0..self.dims {
            let p = if a == axis {
                inward * out * width + m * wall_speed
            } else {
                others.next().unwrap_or(0.0) * width
            };
            self.p[i][a] = whole(p / self.grain);
            if a != axis {
                self.rubbed[a] += self.p[i][a] - old[a];
            }
        }
        let square = |p: [i64; 3]| p.iter().map(|&x| x as f64 * x as f64).sum::<f64>();
        let gained = (square(self.p[i]) - square(old)) * self.grain * self.grain / (2.0 * m);
        let turned = self.p[i][axis] - old[axis];
        let work = turned as f64 * self.grain * wall_speed;
        self.impulse[wall] += turned * inward as i64;
        self.work += work;
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(Sabotage::LostHeat) {
            return;
        }
        self.heat += gained - work;
        self.heat_over_t += (gained - work) / temperature;
    }

    /// Energy of everything that pushes: pairs, bonds, walls and the pull.
    pub fn potential(&self) -> f64 {
        let mut sum = fs_core::Sum::default();
        self.share.iter().for_each(|&u| sum.add(u));
        if self.pull != 0.0 {
            for i in 0..self.len() {
                sum.add(self.mass(i) * self.pull * self.r[i][1] as f64 * self.unit);
            }
        }
        sum.get()
    }

    /// A digest of every bit that the next step reads.
    pub fn digest(&self) -> u64 {
        let mut d = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |x: u64| d = (d ^ x).wrapping_mul(0x0100_0000_01b3).rotate_left(23);
        for q in self.r.iter().chain(&self.p) {
            q.iter().for_each(|&x| eat(x as u64));
        }
        self.size.iter().for_each(|&x| eat(x as u64));
        [self.heat, self.work].iter().for_each(|x| eat(x.to_bits()));
        eat(self.random.clone().bits());
        d
    }
}

/// Threads worth starting for this many molecules. The answer does not change
/// the result, only how soon it comes.
fn workers(molecules: usize) -> usize {
    if cfg!(target_arch = "wasm32") || molecules < 6000 {
        return 1;
    }
    std::thread::available_parallelism().map_or(1, |n| n.get().min(8)).min(molecules / 2000)
}
