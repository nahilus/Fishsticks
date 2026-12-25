//! Laws of circuits. See docs/laws/circuits.md.

use crate::{Scope, Verdict, law};
use fs_circuits::{Circuit, Kind, Linear, ROOM, WARMING};
use fs_core::math::{PI, TAU, atan2};

/// What the laws need to remember of a circuit when checking begins.
#[derive(Clone, Copy, Debug)]
pub struct CircuitStart {
    energy: f64,
    /// Work of sources, work around a changing magnet, heat, light.
    tally: [f64; 4],
}

impl CircuitStart {
    pub fn of(c: &Circuit) -> Self {
        Self { energy: c.energy(), tally: tally(c) }
    }
}

fn tally(c: &Circuit) -> [f64; 4] {
    let t = &c.tally;
    [t.work.get(), t.induced.get(), t.heat.get(), t.light.get()]
}

fn verdict(
    id: &str,
    scope: Scope,
    measured: Vec<f64>,
    expected: Vec<f64>,
    tolerance: f64,
    unit: &'static str,
) -> Verdict {
    Verdict { law: law(id).unwrap(), scope, measured, expected, tolerance, unit }
}

fn not(reason: &str) -> Scope {
    Scope::DoesNotApply { reason: reason.into() }
}

fn largest(all: impl Iterator<Item = f64>) -> f64 {
    all.fold(0.0, |m, x| m.max(x.abs()))
}

pub fn check_circuit(start: &CircuitStart, c: &Circuit, accuracy: f64) -> Vec<Verdict> {
    if c.is_empty() {
        return vec![];
    }
    let mut out = vec![junctions(c), loops(c)];
    out.extend(ohm(c));
    out.push(energy(start, c, accuracy));
    out.extend(in_time(c, accuracy));
    out.extend(transformers(c));
    out
}

/// CIR-1 at every joint.
fn junctions(c: &Circuit) -> Verdict {
    let mut left = vec![0.0; c.joints().len()];
    for p in 0..c.len() {
        let [a, b] = c.ends(p);
        left[a] -= c.flow(p);
        left[b] += c.flow(p);
    }
    let most = largest((0..c.len()).map(|p| c.flow(p)));
    let none = vec![0.0; left.len()];
    verdict("CIR-1", Scope::Applies, left, none, 1e-14 * c.len() as f64 * most + 1e-25, "A")
}

/// CIR-1 for one plate of a capacitor, where charge does build up.
pub fn check_one_plate(c: &Circuit, p: usize, before: f64) -> Verdict {
    let gathered = (c.held(p) - before) / c.now().length;
    let tolerance = 1e-9 * c.flow(p).abs() + 1e-15 * before.abs() / c.now().length;
    let scope = not("Charge builds up on a capacitor's plate");
    verdict("CIR-1", scope, vec![c.flow(p)], vec![gathered], tolerance, "A")
}

/// CIR-2 around every loop: voltages by each part's own equation. The loops are
/// those that close when one more part is added to a tree of the others.
fn loops(c: &Circuit) -> Verdict {
    let n = c.joints().len();
    // From the first joint of each piece: volts by the parts' own equations, and
    // the angle turned about a magnet core.
    let mut found: Vec<Option<(f64, f64)>> =
        (0..n).map(|j| (c.piece(j) == j).then_some((0.0, 0.0))).collect();
    let mut tree = vec![false; c.len()];
    let turn = |p: usize| {
        c.core().map_or(0.0, |core| {
            let [a, b] = c.spots(p).map(|s| [f64::from(s[0]) - core.at[0], f64::from(s[1]) - core.at[1]]);
            atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1])
        })
    };
    loop {
        let mut grew = false;
        for (p, used) in tree.iter_mut().enumerate() {
            let [a, b] = c.ends(p);
            let (drop, angle) = (c.own_drop(p), turn(p));
            match (found[a], found[b]) {
                (Some((v, t)), None) => found[b] = Some((v - drop, t + angle)),
                (None, Some((v, t))) => found[a] = Some((v + drop, t - angle)),
                _ => continue,
            }
            (*used, grew) = (true, true);
        }
        if !grew {
            break;
        }
    }
    let (mut sums, mut changing) = (vec![], vec![]);
    let mut size = largest(c.now().volts.iter().copied());
    for p in (0..c.len()).filter(|&p| !tree[p]) {
        let [a, b] = c.ends(p);
        let (Some((va, ta)), Some((vb, tb))) = (found[a], found[b]) else { continue };
        sums.push(va - vb - c.own_drop(p));
        let turns = ((ta + turn(p) - tb) / TAU).round();
        changing.push(c.core().map_or(0.0, |core| core.rate * turns));
        size = size.max(c.own_drop(p).abs()).max(va.abs());
    }
    let scope = if changing.iter().any(|v| *v != 0.0) {
        not("A loop goes round a changing magnetic field")
    } else {
        Scope::Applies
    };
    // Potentials are only as sharp as the largest of them.
    verdict("CIR-2", scope, sums, changing, 1e-10 * size + 1e-20, "V")
}

/// CIR-3 for everything called a resistor, and for the filaments of lamps.
fn ohm(c: &Circuit) -> Vec<Verdict> {
    let across = |p: usize| c.drop(p) + c.around(p);
    let size = largest(c.now().volts.iter().copied());
    let mut out = vec![];
    let plain = |p: &usize| matches!(c.kind(*p), Kind::Resistor { .. } | Kind::Ammeter | Kind::Voltmeter);
    let off = |p: usize| Some(across(p) - c.flow(p) * c.kind(p).resistance(c.cells(p))?);
    let all: Vec<f64> = (0..c.len()).filter(plain).filter_map(off).collect();
    if !all.is_empty() {
        let none = vec![0.0; all.len()];
        out.push(verdict("CIR-3", Scope::Applies, all, none, 1e-11 * size + 1e-20, "V"));
    }
    let (mut measured, mut expected) = (vec![], vec![]);
    for p in 0..c.len() {
        if let Kind::Lamp { cold, .. } = c.kind(p) {
            measured.push(across(p) - c.flow(p) * cold);
            expected.push(c.flow(p) * cold * WARMING * (c.warmth(p) - ROOM));
        }
    }
    if !measured.is_empty() {
        let scope = not("A lamp's filament gets hot, and its resistance grows");
        out.push(verdict("CIR-3", scope, measured, expected, 1e-9 * size + 1e-20, "V"));
    }
    out
}

fn energy(start: &CircuitStart, c: &Circuit, accuracy: f64) -> Verdict {
    let now = tally(c);
    let [work, induced, heat, light] = std::array::from_fn(|i| now[i] - start.tally[i]);
    let stored = c.energy() - start.energy;
    let off = stored + heat + light - work - induced;
    let size = work.abs() + induced.abs() + heat + light.abs() + stored.abs();
    let tolerance = accuracy * size + 1e-12 * start.energy.abs() + 1e-25;
    verdict("CIR-4", Scope::Applies, vec![off], vec![0.0], tolerance, "J")
}

/// CIR-5 to CIR-7: what is held, against the exact solution since the last change.
fn in_time(c: &Circuit, accuracy: f64) -> Vec<Verdict> {
    let mut out: Vec<Verdict> = vec![];
    if c.sparked() {
        return out;
    }
    let mut seen = vec![];
    let (begin, held) = c.since();
    let t = c.time() - begin;
    for p in (0..c.len()).filter(|&p| c.kind(p).stores()) {
        if seen.contains(&p) {
            continue;
        }
        let Some(line) = Linear::of(c, p) else { continue };
        seen.extend(&line.parts);
        // Past this the exact solution itself is lost in rounding.
        if t <= 0.0 || line.fastest() * t > 1e9 {
            continue;
        }
        let new = match (line.supply, line.parts.len()) {
            (Some(s), _) => alternating(c, &line, s, held, begin, t, accuracy),
            (None, 1) => approach(c, &line, held, t, accuracy),
            (None, 2) => swinging(c, &line, held, t, accuracy),
            _ => None,
        };
        if let Some(v) = new.filter(|v| out.iter().all(|o| o.law.id != v.law.id)) {
            out.push(v);
        }
    }
    out
}

/// What steps of this length may be off by after a time, as a share, when
/// something swings at ω: the middle rule is late by (ωh)²/12 of an angle.
fn late(c: &Circuit, omega: f64, t: f64) -> f64 {
    let h = c.now().length;
    omega * t * (omega * h) * (omega * h) / 12.0
}

fn unit(c: &Circuit, p: usize) -> &'static str {
    if matches!(c.kind(p), Kind::Coil { .. }) { "A" } else { "V" }
}

fn approach(c: &Circuit, line: &Linear, held: &[f64], t: f64, accuracy: f64) -> Option<Verdict> {
    let (tau, end) = line.time_constant()?;
    let (from, now) = (line.read(c, held)[0], line.read(c, c.all_held())[0]);
    let expected = end + (from - end) * fs_core::math::exp(-t / tau);
    let tolerance = accuracy * (from.abs() + end.abs()) + 1e-20;
    let unit = unit(c, line.parts[0]);
    Some(verdict("CIR-5", Scope::Applies, vec![now - expected], vec![0.0], tolerance, unit))
}

fn swinging(c: &Circuit, line: &Linear, held: &[f64], t: f64, accuracy: f64) -> Option<Verdict> {
    let charge = line.parts.iter().position(|&p| matches!(c.kind(p), Kind::Capacitor { .. }))?;
    line.parts.iter().position(|&p| matches!(c.kind(p), Kind::Coil { .. }))?;
    let (_, square) = line.swing()?;
    let (from, now) = (line.read(c, held), line.read(c, c.all_held())[charge]);
    let exact = line.exact(&from, 0.0, t)?[charge];
    let energy = |x: &[f64]| {
        let one = |(&p, x): (&usize, &f64)| match c.kind(p) {
            Kind::Capacitor { farads } => farads * x * x,
            Kind::Coil { henries, .. } => henries * x * x,
            _ => 0.0,
        };
        line.parts.iter().zip(x).map(one).sum::<f64>()
    };
    let Kind::Capacitor { farads } = c.kind(line.parts[charge]) else { return None };
    // The voltage the capacitor would have with all of the energy.
    let most = (energy(&from) / farads).sqrt() + exact.abs() + now.abs();
    let tolerance = |omega| most * (accuracy + late(c, omega, t)) + 1e-20;
    if square > 0.0 {
        let formula = line.swung(&from, t, square)?[charge];
        let tolerance = tolerance(square.sqrt());
        return Some(verdict("CIR-6", Scope::Applies, vec![now - formula], vec![0.0], tolerance, "V"));
    }
    // The nearest the formula can come is ω = 0.
    let formula = line.swung(&from, t, 0.0)?[charge];
    let scope = not("So much resistance that it dies away without swinging");
    Some(verdict("CIR-6", scope, vec![now - formula], vec![exact - formula], tolerance(0.0), "V"))
}

/// The current from an alternating source, against the steady one that Z gives.
fn alternating(
    c: &Circuit,
    line: &Linear,
    supply: usize,
    held: &[f64],
    begin: f64,
    t: f64,
    accuracy: f64,
) -> Option<Verdict> {
    let Kind::Supply { frequency, .. } = c.kind(supply) else { return None };
    let time = c.time();
    let current = |x: &[f64], time: f64| c.flow_if(&line.held(c, x), time)[supply];
    let steady = |time: f64| Some(current(&line.steady(time)?, time));
    let quarter = 0.25 / frequency;
    let usual = steady(time)?;
    let next = steady(time + quarter)?;
    let most = (usual * usual + next * next).sqrt();
    let now = current(&line.read(c, c.all_held()), time);
    let exact = current(&line.exact(&line.read(c, held), begin, t)?, time);
    let on_top = exact - usual;
    let omega = TAU * frequency;
    let tolerance = (most + on_top.abs()) * (3.0 * accuracy + late(c, omega, omega.recip() * PI)) + 1e-20;
    if on_top.abs() <= 0.1 * tolerance {
        return Some(verdict("CIR-7", Scope::Applies, vec![now - usual], vec![0.0], tolerance, "A"));
    }
    let scope = not("The start is still dying away");
    Some(verdict("CIR-7", scope, vec![now - usual], vec![on_top], tolerance, "A"))
}

/// CIR-9. The windings' own resistance is left out: this is about their emf.
fn transformers(c: &Circuit) -> Option<Verdict> {
    let (mut measured, mut slack) = (vec![], 0.0);
    for p in 0..c.len() {
        let Some((q, share)) = c.mate(p).filter(|m| m.0 > p) else { continue };
        let (Kind::Coil { henries: l1, ohms: r1 }, Kind::Coil { henries: l2, ohms: r2 }) =
            (c.kind(p), c.kind(q))
        else {
            continue;
        };
        let turns = (l2 / l1).sqrt();
        let emf = |p: usize, r: f64| c.drop(p) + c.around(p) - c.flow(p) * r;
        let (v1, v2) = (emf(p, r1), emf(q, r2));
        measured.push(v2 - turns * v1);
        slack += (1.0 - share) * ((l2 * c.rate(q)).abs() + (turns * l1 * c.rate(p)).abs());
        slack += 1e-9 * (v2.abs() + turns * v1.abs());
    }
    let none = vec![0.0; measured.len()];
    (!measured.is_empty()).then(|| verdict("CIR-9", Scope::Applies, measured, none, slack + 1e-15, "V"))
}

/// CIR-8: a charge in a loop of L, R and C against a mass on a spring with
/// m = L, b = R and k = 1/C. `swings` is how often it has swung.
pub fn check_twin(charge: f64, x: f64, largest: f64, swings: f64, share: f64, accuracy: f64) -> Verdict {
    // Each solver is late by its own share of an angle.
    let angle = TAU * share;
    let tolerance = largest * (accuracy + TAU * swings * angle * angle / 6.0);
    verdict("CIR-8", Scope::Applies, vec![charge - x], vec![0.0], tolerance, "C")
}
