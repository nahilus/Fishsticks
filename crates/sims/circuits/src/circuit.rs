//! The parts on their grid, and how they go on in time.

use crate::Spot;
use crate::network::{Network, Pair};
use crate::part::{Edge, Kind, SPARK};
use fs_core::constants::NATURE;
use fs_core::math::{TAU, atan2};
use fs_core::{Approximation, Sum, V3, v3};

/// Metres between two crossings of the grid.
pub const SIDE: f64 = 0.05;
/// So short that nothing moves, in seconds. It asks what flows at this moment.
const INSTANT: f64 = 1e-15;
/// A step is cut at most this many times in half.
const DEEPEST: u32 = 45;

/// A long thin magnet core that stands on the table. Its flux grows steadily and
/// stays inside it, yet it drives charge along any wire around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Core {
    /// In cells of the grid.
    pub at: [f64; 2],
    /// dΦ/dt out of the table, in volts.
    pub rate: f64,
}

/// Running totals since the beginning, each counted from its own cause.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// emf × charge, in every source.
    pub work: Sum,
    /// The same for the emf around a changing magnet.
    pub induced: Sum,
    /// I²R, and the heat in diodes and sparks.
    pub heat: Sum,
    /// Radiated by filaments.
    pub light: Sum,
}

/// The middle of the latest step.
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub time: f64,
    /// How long the step was. It may have been cut into shorter ones.
    pub length: f64,
    /// Current in each part, from its first end to its second.
    pub flow: Vec<f64>,
    /// Potential of each joint, relative to the first joint of its piece.
    pub volts: Vec<f64>,
    /// What each part held at the start of it.
    held: Vec<f64>,
    /// How far currents were above what coils carried at the start.
    more: Vec<f64>,
    guess: Vec<f64>,
}

#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sabotage {
    /// A little of the current in part 1 is lost on the way.
    Leak,
    /// Coils push back too weakly.
    WeakCoil,
    /// Resistors resist more than they say.
    WrongOhms,
    /// Heat from the current at the wrong moment.
    LateHeat,
}

#[derive(Clone, Debug)]
pub struct Circuit {
    kinds: Vec<Kind>,
    spots: Vec<[Spot; 2]>,
    /// The other coil on the same core, and how much of the field they share.
    mates: Vec<Option<(usize, f64)>>,
    /// Charge on a capacitor, current in a coil, temperature of a filament.
    held: Vec<f64>,
    guess: Vec<f64>,
    passed: Vec<f64>,
    core: Option<Core>,
    /// Steps are cut until halving them again changes voltages and currents by
    /// less than this share. None: every step is taken whole.
    pub care: Option<f64>,
    h: f64,
    step: u64,
    // Worked out from the parts when they change.
    joints: Vec<Spot>,
    ends: Vec<[usize; 2]>,
    roots: Vec<usize>,
    now: Moment,
    since: (u64, Vec<f64>),
    sparked: bool,
    quick: f64,
    pub tally: Tally,
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<Sabotage>,
}

struct Middle {
    flow: Vec<f64>,
    volts: Vec<f64>,
    more: Vec<f64>,
    guess: Vec<f64>,
    settled: bool,
}

impl Circuit {
    /// Nothing yet. `h` is the time between two steps.
    pub fn new(h: f64) -> Self {
        let now = Moment {
            time: 0.0,
            length: INSTANT,
            flow: vec![],
            volts: vec![],
            held: vec![],
            more: vec![],
            guess: vec![],
        };
        Self {
            kinds: vec![],
            spots: vec![],
            mates: vec![],
            held: vec![],
            guess: vec![],
            passed: vec![],
            core: None,
            care: Some(1e-6),
            h,
            step: 0,
            joints: vec![],
            ends: vec![],
            roots: vec![],
            now,
            since: (0, vec![]),
            sparked: false,
            quick: 0.0,
            tally: Tally::default(),
            #[cfg(feature = "sabotage")]
            sabotage: None,
        }
    }

    // ---- building

    /// Lay a part from one crossing to another. Ends at the same crossing are
    /// joined. Returns its number, which stays until a part is removed.
    pub fn add(&mut self, kind: Kind, a: Spot, b: Spot) -> usize {
        self.push(kind, a, b);
        self.rebuilt();
        self.spots.iter().rposition(|&s| s == [a, b]).unwrap_or(0)
    }

    /// Many at once.
    pub fn with(mut self, parts: &[(Kind, Spot, Spot)]) -> Self {
        parts.iter().for_each(|&(k, a, b)| self.push(k, a, b));
        self.rebuilt();
        self
    }

    fn push(&mut self, kind: Kind, a: Spot, b: Spot) {
        assert_ne!(a, b, "a part needs two ends");
        self.kinds.push(kind);
        self.spots.push([a, b]);
        self.mates.push(None);
        self.held.push(kind.fresh());
        self.guess.push(kind.fresh());
        self.passed.push(0.0);
    }

    /// Put two coils on one core. `share` is the part of the field that passes
    /// through both, below 1.
    pub fn couple(&mut self, a: usize, b: usize, share: f64) {
        assert!(a != b && (0.0..1.0).contains(&share), "two coils share less than all of their field");
        self.mates[a] = Some((b, share));
        self.mates[b] = Some((a, share));
        self.rebuilt();
    }

    pub fn remove(&mut self, p: usize) {
        self.kinds.remove(p);
        self.spots.remove(p);
        self.mates.remove(p);
        self.held.remove(p);
        self.guess.remove(p);
        self.passed.remove(p);
        for m in &mut self.mates {
            *m = match *m {
                Some((q, _)) if q == p => None,
                Some((q, s)) if q > p => Some((q - 1, s)),
                m => m,
            };
        }
        self.rebuilt();
    }

    pub fn place(&mut self, p: usize, a: Spot, b: Spot) {
        assert_ne!(a, b, "a part needs two ends");
        self.spots[p] = [a, b];
        self.rebuilt();
    }

    /// Change its values. A new kind of part starts empty.
    pub fn set(&mut self, p: usize, mut kind: Kind) {
        let t = self.time();
        if let (Kind::Supply { frequency: old, phase, .. }, Kind::Supply { frequency, phase: new, .. }) =
            (self.kinds[p], &mut kind)
            && *new == phase
        {
            // It goes on from where it is in its swing.
            *new = (phase + TAU * (old - *frequency) * t) % TAU;
        }
        if std::mem::discriminant(&kind) != std::mem::discriminant(&self.kinds[p]) {
            (self.held[p], self.guess[p]) = (kind.fresh(), kind.fresh());
        }
        self.kinds[p] = kind;
        self.rebuilt();
    }

    /// What a part holds: charge on the plate at its first end, or current, or
    /// temperature.
    pub fn hold(&mut self, p: usize, value: f64) {
        self.held[p] = value;
        self.rebuilt();
    }

    pub fn set_core(&mut self, core: Option<Core>) {
        self.core = core;
        self.rebuilt();
    }

    /// Open or close a switch. Unlike the other changes this is part of what
    /// happens in the circuit: a current that is cut off makes a spark.
    pub fn flip(&mut self, p: usize) {
        if let Kind::Switch { closed } = &mut self.kinds[p] {
            *closed = !*closed;
            self.guess[p] = 0.0;
            self.look();
        }
    }

    /// Find the joints and pieces again.
    fn rebuilt(&mut self) {
        self.split();
        self.joints.clear();
        self.ends.clear();
        for s in &self.spots {
            let ends = s.map(|spot| {
                self.joints.iter().position(|&j| j == spot).unwrap_or_else(|| {
                    self.joints.push(spot);
                    self.joints.len() - 1
                })
            });
            self.ends.push(ends);
        }
        self.roots = (0..self.joints.len()).collect();
        for &[a, b] in &self.ends {
            let (a, b) = (self.roots[a], self.roots[b]);
            self.roots.iter_mut().filter(|r| **r == a.max(b)).for_each(|r| *r = a.min(b));
        }
        // A hand has pulled wires off coils: their currents settle at once to
        // what can flow, with the magnetic flux around every loop kept.
        let mid = self.solve(&self.held, self.time(), INSTANT, true);
        for p in 0..self.kinds.len() {
            if matches!(self.kinds[p], Kind::Coil { .. }) {
                self.held[p] += mid.more[p];
            }
        }
        self.look();
    }

    /// A joint on the way of a wire is joined to it.
    fn split(&mut self) {
        let mut p = 0;
        while p < self.kinds.len() {
            let [a, b] = self.spots[p];
            let (d, wire) = ([b[0] - a[0], b[1] - a[1]], self.kinds[p] == Kind::Wire);
            let inside = |s: &&Spot| {
                let e = [s[0] - a[0], s[1] - a[1]];
                let along = e[0] * d[0] + e[1] * d[1];
                e[0] * d[1] == e[1] * d[0] && along > 0 && along < d[0] * d[0] + d[1] * d[1]
            };
            let joint = self.spots.iter().flatten().find(inside).copied();
            if let (Some(joint), true) = (joint, wire) {
                self.spots[p] = [a, joint];
                self.push(Kind::Wire, joint, b);
            } else {
                p += 1;
            }
        }
    }

    /// Start counting again from this moment, and see what flows.
    fn look(&mut self) {
        let mid = self.solve(&self.held, self.time(), INSTANT, false);
        self.note(mid, self.time(), INSTANT);
        self.since = (self.step, self.held.clone());
        (self.sparked, self.quick) = (false, 0.0);
    }

    fn note(&mut self, mid: Middle, time: f64, length: f64) {
        self.guess.clone_from(&mid.guess);
        let Middle { flow, volts, more, guess, .. } = mid;
        self.now = Moment { time, length, flow, volts, held: self.held.clone(), more, guess };
    }

    // ---- going on

    /// L and M of each coil, turned into the slope of current against voltage.
    fn pairs(&self, slack: f64, edges: &mut [Edge], held: &[f64]) -> Vec<Pair> {
        let mut pairs = vec![];
        for (p, k) in self.kinds.iter().enumerate() {
            let Kind::Coil { henries, ohms } = *k else { continue };
            #[cfg(feature = "sabotage")]
            let henries = if self.sabotage == Some(Sabotage::WeakCoil) { 0.9 * henries } else { henries };
            edges[p] = Edge { g: 1.0 / (ohms + henries / slack), push: -ohms * held[p], base: held[p] };
            if let Some((q, share)) = self.mates[p]
                && let Kind::Coil { henries: other, ohms: r } = self.kinds[q]
            {
                let across = share * (henries * other).sqrt() / slack;
                let (x, y) = (ohms + henries / slack, r + other / slack);
                let whole = x * y - across * across;
                edges[p].g = y / whole;
                if p < q {
                    pairs.push((p, q, -across / whole));
                }
            }
        }
        pairs
    }

    /// The middle of a step from `held`, or its end if `last`.
    fn solve(&self, held: &[f64], start: f64, dt: f64, last: bool) -> Middle {
        let slack = if last { dt } else { dt / 2.0 };
        let t = start + slack;
        let mut guess = self.guess.clone();
        for round in 0.. {
            let mut edges: Vec<Edge> = (0..self.kinds.len())
                .map(|p| {
                    if matches!(self.kinds[p], Kind::Coil { .. }) {
                        return Edge::default();
                    }
                    let edge = self.kinds[p].edge(self.cells(p), t, slack, held[p], guess[p]);
                    #[cfg(feature = "sabotage")]
                    if self.sabotage == Some(Sabotage::WrongOhms)
                        && matches!(self.kinds[p], Kind::Resistor { .. })
                    {
                        return Edge { g: edge.g / 1.01, ..edge };
                    }
                    edge
                })
                .collect();
            let pairs = self.pairs(slack, &mut edges, held);
            for (p, e) in edges.iter_mut().enumerate() {
                e.push += self.around(p);
            }
            let net = Network { ends: &self.ends, roots: &self.roots, edges: &edges, pairs: &pairs };
            let (volts, more) = net.solve();
            let flow: Vec<f64> = edges.iter().zip(&more).map(|(e, m)| e.base + m).collect();
            #[cfg(feature = "sabotage")]
            let flow = self.leak(flow);
            let mut settled = true;
            for p in (0..guess.len()).filter(|&p| self.kinds[p].needs_guess()) {
                let drop = volts[self.ends[p][0]] - volts[self.ends[p][1]] + self.around(p);
                let (new, good) = self.kinds[p].guess(drop, flow[p], slack, held[p], guess[p]);
                settled &= good;
                if !good {
                    guess[p] = new;
                }
            }
            if settled || round == 200 {
                return Middle { flow, volts, more, guess, settled };
            }
        }
        unreachable!()
    }

    #[cfg(feature = "sabotage")]
    fn leak(&self, mut flow: Vec<f64>) -> Vec<f64> {
        if self.sabotage == Some(Sabotage::Leak) && flow.len() > 1 {
            flow[1] *= 0.999;
        }
        flow
    }

    /// The emf along a part around the magnet core: its flux, times the share of
    /// a turn that the part makes about it.
    pub fn around(&self, p: usize) -> f64 {
        let Some(core) = self.core else { return 0.0 };
        let [a, b] = self.spots[p].map(|s| [f64::from(s[0]) - core.at[0], f64::from(s[1]) - core.at[1]]);
        let turn = atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1]);
        -core.rate * turn / TAU
    }

    /// What everything holds after a step.
    fn after(&self, held: &[f64], mid: &Middle, dt: f64) -> Vec<f64> {
        let next = |p: usize| match self.kinds[p] {
            Kind::Capacitor { .. } => held[p] + mid.flow[p] * dt,
            Kind::Coil { .. } => held[p] + 2.0 * mid.more[p],
            Kind::Lamp { .. } => 2.0 * mid.guess[p] - held[p],
            _ => held[p],
        };
        (0..held.len()).map(next).collect()
    }

    /// How much two results of the same step differ, as a share.
    fn differ(&self, a: &[f64], b: &[f64], mid: &Middle) -> f64 {
        let volts = |p: usize, q: f64| match self.kinds[p] {
            Kind::Capacitor { farads } => (q / farads).abs(),
            _ => 0.0,
        };
        let each = || 0..a.len();
        let drops = self.ends.iter().map(|e| (mid.volts[e[0]] - mid.volts[e[1]]).abs());
        let most_volts = each().map(|p| volts(p, b[p])).chain(drops).fold(1e-12, f64::max);
        let coils = each().filter(|&p| matches!(self.kinds[p], Kind::Coil { .. })).map(|p| b[p].abs());
        let most_flow = mid.flow.iter().map(|i| i.abs()).chain(coils).fold(1e-15, f64::max);
        each()
            .map(|p| match self.kinds[p] {
                Kind::Capacitor { .. } => volts(p, a[p] - b[p]) / most_volts,
                Kind::Coil { .. } => (a[p] - b[p]).abs() / most_flow,
                Kind::Lamp { .. } => (a[p] - b[p]).abs() / b[p],
                _ => 0.0,
            })
            .fold(0.0, f64::max)
    }

    pub fn step(&mut self) {
        self.advance(self.time(), self.h, 0);
        self.step += 1;
    }

    pub fn run(&mut self, steps: u64) {
        (0..steps).for_each(|_| self.step());
    }

    fn advance(&mut self, start: f64, dt: f64, depth: u32) {
        let whole = self.solve(&self.held, start, dt, false);
        let half = dt / 2.0;
        let whole_enough = self.care.is_none() || !self.kinds.iter().any(Kind::stores);
        if whole_enough && (whole.settled || depth == DEEPEST) {
            return self.commit(whole, start, dt);
        }
        let first = self.solve(&self.held, start, half, false);
        let middle = self.after(&self.held, &first, half);
        let second = self.solve(&middle, start + half, half, false);
        let settled = whole.settled && first.settled && second.settled;
        let one = self.after(&self.held, &whole, dt);
        let two = self.after(&middle, &second, half);
        let good = settled && self.care.is_none_or(|care| self.differ(&one, &two, &second) <= care);
        if good || depth == DEEPEST {
            self.commit(first, start, half);
            self.commit(second, start + half, half);
        } else {
            self.advance(start, half, depth + 1);
            self.advance(start + half, half, depth + 1);
        }
    }

    /// Accept a step, and count what each part did.
    fn commit(&mut self, mid: Middle, start: f64, dt: f64) {
        let t = start + dt / 2.0;
        let next = self.after(&self.held, &mid, dt);
        for p in 0..self.kinds.len() {
            let (k, i) = (self.kinds[p], mid.flow[p]);
            self.passed[p] += i * dt;
            self.tally.work.add(k.emf(t) * i * dt);
            self.tally.induced.add(self.around(p) * i * dt);
            #[cfg(feature = "sabotage")]
            let i = if self.sabotage == Some(Sabotage::LateHeat) { self.now.flow[p] } else { i };
            let heat = match k {
                Kind::Lamp { .. } => {
                    self.tally.light.add(k.light(mid.guess[p]) * dt);
                    0.0
                }
                _ => match k.resistance(self.cells(p)) {
                    Some(r) => i * i * r,
                    None => i * k.own_drop(self.cells(p), t, dt / 2.0, self.held[p], i, mid.guess[p]),
                },
            };
            self.tally.heat.add(heat * dt);
            self.sparked |= matches!(k, Kind::Switch { closed: false }) && mid.guess[p] != 0.0;
        }
        if self.now.length > INSTANT {
            let most = mid.flow.iter().fold(1e-15, |m: f64, i| m.max(i.abs()));
            let jump = mid.flow.iter().zip(&self.now.flow).fold(0.0, |m: f64, (a, b)| m.max((a - b).abs()));
            self.quick = jump / most / ((dt + self.now.length) / 2.0);
        }
        self.note(mid, t, dt);
        self.held = next;
    }

    // ---- reading

    pub fn len(&self) -> usize {
        self.kinds.len()
    }

    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }

    pub fn kind(&self, p: usize) -> Kind {
        self.kinds[p]
    }

    pub fn spots(&self, p: usize) -> [Spot; 2] {
        self.spots[p]
    }

    pub fn mate(&self, p: usize) -> Option<(usize, f64)> {
        self.mates[p]
    }

    pub fn core(&self) -> Option<Core> {
        self.core
    }

    /// Where a crossing is, in metres.
    pub fn at(spot: Spot) -> V3 {
        v3(f64::from(spot[0]), f64::from(spot[1]), 0.0) * SIDE
    }

    /// Length of a part, in cells.
    pub fn cells(&self, p: usize) -> f64 {
        let [a, b] = self.spots[p];
        let (x, y) = (f64::from(b[0] - a[0]), f64::from(b[1] - a[1]));
        (x * x + y * y).sqrt()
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

    /// Begin at another step number, for a clock that goes on.
    pub fn set_step_number(&mut self, step: u64) {
        self.step = step;
        self.rebuilt();
    }

    pub fn joints(&self) -> &[Spot] {
        &self.joints
    }

    /// The joints at the ends of a part.
    pub fn ends(&self, p: usize) -> [usize; 2] {
        self.ends[p]
    }

    /// Which piece of the circuit a joint belongs to.
    pub fn piece(&self, joint: usize) -> usize {
        self.roots[joint]
    }

    pub fn now(&self) -> &Moment {
        &self.now
    }

    /// Current from its first end to its second, A.
    pub fn flow(&self, p: usize) -> f64 {
        self.now.flow[p]
    }

    /// Potential at its first end less that at its second, V.
    pub fn drop(&self, p: usize) -> f64 {
        let [a, b] = self.ends[p];
        self.now.volts[a] - self.now.volts[b]
    }

    /// Potential of one crossing relative to another. None if nothing joins them.
    pub fn potential(&self, of: Spot, relative_to: Spot) -> Option<f64> {
        let joint = |s| self.joints.iter().position(|&j| j == s);
        let (a, b) = (joint(of)?, joint(relative_to)?);
        (self.roots[a] == self.roots[b]).then(|| self.now.volts[a] - self.now.volts[b])
    }

    /// The voltage across a part by its own equation (Ohm's law, q/C, L di/dt and
    /// so on), without looking at the potentials.
    pub fn own_drop(&self, p: usize) -> f64 {
        let now = &self.now;
        if let Kind::Coil { henries, ohms } = self.kinds[p] {
            // More is the change over half the step.
            let rate = |p: usize| 2.0 * now.more[p] / now.length;
            let shared = self.mates[p].map_or(0.0, |(q, share)| match self.kinds[q] {
                Kind::Coil { henries: other, .. } => share * (henries * other).sqrt() * rate(q),
                _ => 0.0,
            });
            return now.flow[p] * ohms + henries * rate(p) + shared;
        }
        let slack = now.length / 2.0;
        self.kinds[p].own_drop(self.cells(p), now.time, slack, now.held[p], now.flow[p], now.guess[p])
    }

    /// Rate of change of a coil's current, A/s.
    pub fn rate(&self, p: usize) -> f64 {
        2.0 * self.now.more[p] / self.now.length
    }

    /// Energy that goes into a part each second, W. Negative for one that gives.
    pub fn power(&self, p: usize) -> f64 {
        (self.drop(p) + self.around(p)) * self.flow(p)
    }

    /// Light from a lamp, W.
    pub fn light(&self, p: usize) -> f64 {
        self.kinds[p].light(self.held[p])
    }

    /// Charge, current or temperature, as `hold` sets it.
    pub fn held(&self, p: usize) -> f64 {
        self.held[p]
    }

    /// The same of every part.
    pub fn all_held(&self) -> &[f64] {
        &self.held
    }

    /// Temperature of a filament in the middle of the latest step, K.
    pub fn warmth(&self, p: usize) -> f64 {
        self.now.guess[p]
    }

    /// Charge that has gone through since the beginning, C.
    pub fn passed(&self, p: usize) -> f64 {
        self.passed[p]
    }

    /// A spark jumps across an open switch.
    pub fn sparks(&self, p: usize) -> bool {
        matches!(self.kinds[p], Kind::Switch { closed: false }) && self.now.guess[p] != 0.0
    }

    /// Energy in fields and in warm filaments, J.
    pub fn energy(&self) -> f64 {
        self.energy_of(&self.held)
    }

    fn energy_of(&self, held: &[f64]) -> f64 {
        let coil = |p: usize| {
            let Kind::Coil { henries, .. } = self.kinds[p] else { return 0.0 };
            let shared = self.mates[p].map_or(0.0, |(q, share)| match self.kinds[q] {
                Kind::Coil { henries: other, .. } => share * (henries * other).sqrt() * held[q],
                _ => 0.0,
            });
            (henries * held[p] + shared) * held[p] / 2.0
        };
        (0..self.len()).map(|p| self.kinds[p].energy(held[p]) + coil(p)).sum()
    }

    /// The time of the last change or switch, and what everything held then.
    pub fn since(&self) -> (f64, &[f64]) {
        (self.since.0 as f64 * self.h, &self.since.1)
    }

    pub fn sparked(&self) -> bool {
        self.sparked
    }

    /// This circuit at a moment when its parts hold something else.
    pub(crate) fn frozen(&self, held: &[f64], time: f64) -> Vec<f64> {
        let mid = self.solve(held, time, INSTANT, false);
        let rate = |p: usize| match self.kinds[p] {
            Kind::Capacitor { .. } => mid.flow[p],
            Kind::Coil { .. } => 2.0 * mid.more[p] / INSTANT,
            _ => 0.0,
        };
        (0..self.len()).map(rate).collect()
    }

    /// The current in each part, if they held this at time t.
    pub fn flow_if(&self, held: &[f64], time: f64) -> Vec<f64> {
        self.solve(held, time, INSTANT, false).flow
    }

    pub fn approximations(&self) -> Vec<Approximation> {
        let far = |axis: usize| {
            let all = || self.joints.iter().map(|j| j[axis]);
            f64::from(all().max().unwrap_or(0) - all().min().unwrap_or(0)) * SIDE
        };
        let size = far(0).max(far(1));
        let mut list = vec![Approximation::new(
            "The whole circuit reacts at once",
            "Fields that cross it at the speed of light",
            size * self.quick / NATURE.c,
        )];
        let open = |p: &usize| matches!(self.kinds[*p], Kind::Switch { closed: false });
        if let Some(most) = (0..self.len()).filter(open).map(|p| self.drop(p).abs()).reduce(f64::max) {
            let name = "Air lets nothing through up to 1000 V, and a spark holds that voltage";
            list.push(Approximation::new(name, "The physics of a spark", (most / SPARK).min(1.0)));
        }
        list
    }

    /// Every bit of the state, in one number.
    pub fn digest(&self) -> u64 {
        let all = self.held.iter().chain(&self.passed).chain(&self.now.flow).chain(&self.now.volts);
        let t = &self.tally;
        let sums = [t.work.get(), t.induced.get(), t.heat.get(), t.light.get()];
        all.copied().chain(sums).fold(0xcbf2_9ce4_8422_2325, |d: u64, x| {
            (d ^ x.to_bits()).wrapping_mul(0x0100_0000_01b3).rotate_left(23)
        })
    }
}
