//! Laws of matter waves and of light in packets. See docs/laws/quantum.md.

use crate::{Verdict, verdict};
use fs_core::constants::{ELECTRON_MASS, EV, NATURE};
use fs_core::math::PI;
use fs_quantum::levels::{fading, in_box, in_well, through, through_flat};
use fs_quantum::spin::ANGLES;
use fs_quantum::track::band;
use fs_quantum::{HBAR, Laser, Level, Line, Pairs, Row, Shape, Sheet, Shells, Target, Thing, Tie, Track};
use fs_quantum::{Tube, glow, laser};

/// What rounding may add up to, for a wave on points with a strong tie.
fn rounding(steps: u64, points: usize) -> f64 {
    1e-16 * (1000.0 + steps as f64) * (points as f64).sqrt()
}

/// A wave on a line: probability, energy, momentum and uncertainty.
pub fn check_line(line: &Line) -> Vec<Verdict> {
    let mut out = vec![];
    let near = rounding(line.step_number(), line.len());
    out.push(verdict("QUA-1", None, 100.0 * line.probability_error(), 0.0, 100.0 * near, "%"));
    // The largest energy that the points can hold, against which it is rounded.
    let most = line.energy().iter().copied().fold(0.0, f64::max);
    let steep = 2.0 * HBAR * HBAR / (line.mass * line.side() * line.side()) + most;
    let ([error, _], [change, work]) = (line.energy_error(), line.energy_change());
    let tolerance = near * steep / EV;
    out.push(if work == 0.0 {
        verdict("QUA-2", None, error / EV, 0.0, tolerance, "eV")
    } else {
        let why = Some(
            "The average energy stays the same only while the potential energy is left alone. \
                        Here it was changed, which added or took away energy.",
        );
        verdict("QUA-2", why, change / EV, work / EV, tolerance, "eV")
    });
    // In units of the momentum that the kinetic energy could hold.
    let [error, size] = line.momentum_error();
    if size > 0.0 {
        let steps = near * HBAR / (line.side() * size);
        out.push(verdict("QUA-4", None, 100.0 * error / size, 0.0, 100.0 * steps, "%"));
    }
    // Of a wave that is nearly gone, nothing is claimed.
    if line.probability() > 1e-3 {
        let (place, momentum) = (line.spread()[1], line.momentum_spread()[1]);
        let short = (1.0 - place * momentum / (HBAR / 2.0)).max(0.0);
        let coarse = momentum * line.side() / HBAR;
        out.push(verdict("QUA-3", None, short, 0.0, coarse * coarse / 4.0 + 1e-6, "ħ/2"));
    }
    out
}

/// What holds a particle, if it has a shape whose levels are known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trap {
    /// Between two walls that nothing enters.
    Box { width: f64 },
    /// The same with walls of a certain height, in joules.
    Well { width: f64, height: f64 },
    /// U = ½mω²x², cut off where it is this high.
    Spring { omega: f64, top: f64 },
}

/// The levels that were found, on points `side` apart, against the formulas.
/// Only the worst one is given.
pub fn check_levels(found: &[Level], trap: Trap, mass: f64, side: f64) -> Option<Verdict> {
    let worst = |all: Vec<Verdict>| {
        all.into_iter().max_by(|a, b| (a.residual() / a.tolerance).total_cmp(&(b.residual() / b.tolerance)))
    };
    match trap {
        Trap::Box { width } => worst(
            (found.iter().enumerate())
                .map(|(i, l)| {
                    let turn = (i + 1) as f64 * PI * side / width;
                    let off = 100.0 * (l.energy / in_box(i + 1, width, mass) - 1.0);
                    verdict("QUA-5", None, off, 0.0, 100.0 * (turn * turn / 10.0 + 1e-9), "%")
                })
                .collect(),
        ),
        Trap::Well { width, height } => {
            // The lowest one shows it best.
            let (l, hard) = (found.first()?, in_box(1, width, mass));
            let says = in_well(1, width, height, mass)?;
            let why = Some(
                "This formula is for walls that nothing can enter. Here the wave reaches a little way \
                 into the walls, so it has more room and less energy.",
            );
            let expected = 100.0 * (says / hard - 1.0);
            // A wall on points may stand half a gap away from where it is said.
            let tolerance = 100.0 * 3.0 * side / width;
            Some(verdict("QUA-5", why, 100.0 * (l.energy / hard - 1.0), expected, tolerance, "%"))
        }
        Trap::Spring { omega, top } => worst(
            (found.iter().enumerate())
                .filter(|(_, l)| l.energy < 0.4 * top)
                .map(|(i, l)| {
                    let says = (i as f64 + 0.5) * HBAR * omega;
                    let coarse = mass * omega * side * side / HBAR * (i + 1) as f64;
                    // The wave feels a little that the spring ends.
                    let ends = 20.0 * fs_core::math::exp(-2.0 * top / (HBAR * omega));
                    let tolerance = 100.0 * (coarse / 8.0 + ends + 1e-3);
                    verdict("QUA-6", None, 100.0 * (l.energy / says - 1.0), 0.0, tolerance, "%")
                })
                .collect(),
        ),
    }
}

/// How quickly the chance of getting through falls as a barrier gets thicker,
/// by letting steady waves through it. `barrier` gives U on points `side` apart
/// for a thickness.
pub fn check_barrier(
    barrier: impl Fn(f64) -> Vec<f64>,
    side: f64,
    mass: f64,
    height: f64,
    thick: f64,
    energy: f64,
) -> Option<Verdict> {
    if energy >= height || thick < 2.0 * side {
        return None;
    }
    let c = fading(height, mass, energy);
    // Per thickness, the logarithm should fall by 2C.
    let more = 2.0 * side;
    let slope =
        |t: &dyn Fn(f64) -> f64| fs_core::math::ln(t(thick) / t(thick + more)) / (2.0 * c * more) - 1.0;
    let measured = slope(&|l| through(&barrier(l), side, mass, energy));
    let expected = slope(&|l| through_flat(height, l, mass, energy));
    // On points, the wave fades a little differently.
    let coarse = c * side * c * side + 0.01;
    let thin = expected.abs() > 0.05;
    let why = thin.then_some(
        "This formula is for a barrier so thick that the wave almost dies out inside \
                              it. Here the barrier is too thin for that.",
    );
    let (expected, tolerance) = if thin { (expected, coarse) } else { (0.0, expected.abs() + coarse) };
    Some(verdict("QUA-8", why, measured, expected, tolerance, "2C"))
}

/// Probability on a sheet.
pub fn check_sheet(sheet: &Sheet) -> Verdict {
    let near = rounding(sheet.step_number(), 200);
    verdict("QUA-1", None, 100.0 * sheet.probability_error(), 0.0, 100.0 * near, "%")
}

/// Where things were found, against the chance of each place. Both are lists by
/// place. The test is Pearson's χ², over groups in which at least 8 are due.
pub fn check_screen(found: &[u32], chances: &[f64]) -> Option<Verdict> {
    let (all, whole) = (f64::from(found.iter().sum::<u32>()), chances.iter().sum::<f64>());
    let (mut sum, mut groups, mut due, mut here) = (0.0, 0, 0.0, 0.0);
    for (n, p) in found.iter().zip(chances) {
        due += p / whole * all;
        here += f64::from(*n);
        if due >= 8.0 {
            sum += (here - due) * (here - due) / due;
            (groups, due, here) = (groups + 1, 0.0, 0.0);
        }
    }
    let free = f64::from(groups - 1);
    (groups > 3).then(|| {
        let off = sum / free - 1.0;
        // It scatters by √(2/f). With so few groups, its tail is long.
        verdict("QUA-9", None, off.max(0.0), 0.0, 5.0 * (2.0 / free).sqrt() + 10.0 / free, "of the scatter")
    })
}

/// A level of an atom, solved on points, against −13.6 eV/n².
pub fn check_atom(formula: f64, [solved, doubt]: [f64; 2]) -> Verdict {
    let off = 100.0 * (solved / formula - 1.0);
    verdict("QUA-7", None, off, 0.0, 100.0 * (1e-5 + (doubt / formula).abs()), "%")
}

/// Every freed electron took all of one photon.
pub fn check_tube(tube: &Tube) -> Option<Verdict> {
    (tube.count() > 0).then(|| {
        let over = (tube.fastest() / tube.photon() - tube.left_over() / tube.photon()).max(0.0);
        verdict("QUA-10", None, 100.0 * tube.worst().max(over), 0.0, 1e-7, "%")
    })
}

/// The colour in which something hot is brightest.
pub fn check_glow(temperature: f64) -> Verdict {
    // Wien's constant follows from h, c and k: x = 5(1 − e^(−x)).
    let mut x = 5.0;
    (0..60).for_each(|_| x = 5.0 * (1.0 - fs_core::math::exp(-x)));
    let wien = NATURE.h * NATURE.c / (NATURE.k_b * x);
    let off = glow::brightest(temperature) * temperature / wien - 1.0;
    verdict("QUA-11", None, 100.0 * off, 0.0, 1e-4, "%")
}

// ---- the bench: it finds out by itself which laws apply

/// All laws of a landscape in one direction. What stands on it decides which
/// formulas for levels and barriers are checked.
pub fn check_track(track: &Track) -> Vec<Verdict> {
    let mut out = check_line(track.line());
    if track.loose && track.atoms().count() > 0 {
        let [change, size] = track.total_change();
        // Steps are of the second order. The electron turns fastest.
        let turn = size * track.scale().step / HBAR;
        out.push(verdict("ENE-2", None, change / EV, 0.0, 1e-4 * turn * turn * size / EV + 1e-7, "eV"));
    }
    let ground = track.ground()[0];
    if track.ground().iter().any(|u| (u - ground).abs() > 1e-6 * EV) {
        // Drawn by hand: no formula knows it.
        return out;
    }
    let (m, side) = (ELECTRON_MASS, track.scale().side);
    let above = |floor: f64| -> Vec<Level> {
        let less = |l: &Level| Level { energy: l.energy - floor, wave: l.wave.clone() };
        track.levels().iter().take(6).map(less).collect()
    };
    let levels = |trap: Trap, floor: f64| check_levels(&above(floor), trap, m, side);
    let things = track.things();
    out.extend(match (things, track.is_open()) {
        ([], false) => levels(Trap::Box { width: track.width() }, ground),
        ([t], false) if t.shape == Shape::Bowl => {
            // A bowl that holds its levels by itself, well away from the walls.
            let deep = t.high > 4.5 * HBAR * t.swings();
            let inside = t.at >= 0.49 * t.wide && t.at + 0.49 * t.wide <= track.width();
            (deep && inside)
                .then(|| levels(Trap::Spring { omega: t.swings(), top: t.high }, ground))
                .flatten()
        }
        ([t], false) if t.shape == Shape::Block && t.high < 0.0 => {
            let first = in_well(1, t.wide, -t.high, m).unwrap_or(-t.high);
            let margin = (t.at.min(track.width() - t.at) - 0.5 * t.wide) * fading(-t.high, m, first);
            let trap = Trap::Well { width: t.wide, height: -t.high };
            (margin > 2.5).then(|| levels(trap, ground + t.high)).flatten()
        }
        ([t], true) if t.shape == Shape::Block && t.high > 0.0 && ground == 0.0 => {
            // Finer points than those of the moving wave, for a sharper answer.
            let fine = 0.2 * side;
            let flat = |l: f64| vec![t.high; (l / fine).round() as usize];
            check_barrier(flat, fine, m, t.high, t.wide, track.start.energy)
        }
        (all, false) if all.len() > 2 => check_neighbours(track, all, ground),
        _ => None,
    });
    out
}

/// Equal pits at equal distances: the lowest level becomes as many as there are
/// pits. From what two pits do, the formula says where all of them lie.
fn check_neighbours(track: &Track, all: &[Thing], ground: f64) -> Option<Verdict> {
    let mut places: Vec<f64> = all.iter().map(|t| t.at).collect();
    places.sort_by(f64::total_cmp);
    let gap = places[1] - places[0];
    let near = |a: f64, b: f64| (a - b).abs() < 1e-3 * b.abs();
    let same =
        all.iter().all(|t| t.shape == all[0].shape && near(t.wide, all[0].wide) && near(t.high, all[0].high));
    let even = places.windows(2).all(|w| near(w[1] - w[0], gap));
    if !same || !even || all[0].high >= 0.0 || gap < all[0].wide || all.len() > track.levels().len() {
        return None;
    }
    let s = track.scale();
    let mut two = all[0];
    let mut pair = |at: f64, other: f64| {
        two.at = at;
        let one = two.energies(&s);
        two.at = other;
        let both: Vec<f64> = one.iter().zip(two.energies(&s)).map(|(a, b)| a + b + ground).collect();
        fs_quantum::levels(&both, s.side, ELECTRON_MASS, 2)
    };
    let found = pair(places[0], places[1]);
    let (low, high) = (found[0].energy, found[1].energy);
    let (middle, swap) = (0.5 * (low + high), 0.5 * (high - low));
    // Held too loosely, an electron belongs to no pit.
    let tight = swap / (ground - middle);
    if tight.is_nan() || !(0.0..0.06).contains(&tight) {
        return None;
    }
    let says = band(all.len(), middle, swap);
    let off = track.levels().iter().zip(says).map(|(l, e)| (l.energy - e) / swap);
    let worst = off.max_by(|a, b| a.abs().total_cmp(&b.abs()))?;
    Some(verdict("QUA-17", None, 100.0 * worst, 0.0, 100.0 * (12.0 * tight + 0.02), "% of a step"))
}

// ---- spins and pairs

/// Share of tries that came out one way, against the chance: the difference in
/// percent, and five standard deviations of it.
fn share(count: f64, all: f64, due: f64) -> [f64; 2] {
    [100.0 * (count / all - due), 100.0 * (5.0 * (due * (1.0 - due) / all).max(0.0).sqrt() + 5.0 / all)]
}

/// How magnets in a row sort the atoms. The worst one is given.
pub fn check_magnets(row: &Row) -> Option<Verdict> {
    let one = |(k, m): (usize, &fs_quantum::spin::Magnet)| {
        let all = f64::from(m.out[0] + m.out[1]);
        (all > 10.0).then(|| share(f64::from(m.out[0]), all, row.chance(k)))
    };
    let all = row.magnets.iter().enumerate().filter_map(one);
    let [off, tolerance] = all.max_by(|a, b| (a[0].abs() / a[1]).total_cmp(&(b[0].abs() / b[1])))?;
    Some(verdict("QUA-12", None, off, 0.0, tolerance, "%"))
}

/// Pairs: how often their answers are opposite, and Bell's limit.
pub fn check_pairs(pairs: &Pairs) -> Vec<Verdict> {
    let mut out = vec![];
    let shared = pairs.tie == Tie::Shared;
    let at = |k: usize| k as f64 / (ANGLES - 1) as f64 * PI;
    let one = |k: usize| {
        let [opposite, all] = pairs.seen[k].map(f64::from);
        (all >= 10.0).then(|| {
            let due = Pairs::due(Tie::Shared, at(k));
            let expected = 100.0 * (Pairs::due(pairs.tie, at(k)) - due);
            let [off, tolerance] = share(opposite, all, due);
            [off, expected, tolerance]
        })
    };
    // Lists differ most at some angles. Of the rest, the worst.
    let weight = |v: &[f64; 3]| if shared { (v[0] / v[2]).abs() } else { v[1].abs() / v[2] };
    let worst = (0..ANGLES).filter_map(one).max_by(|a, b| weight(a).total_cmp(&weight(b)));
    if let Some([off, expected, tolerance]) = worst {
        let why = (!shared && expected.abs() > 1e-9).then_some(
            "This law is for two particles with one state between them. Here each particle carries a list of \
             its own answers, so they agree less often at some angles.",
        );
        out.push(verdict("QUA-13", why, off, expected, tolerance, "%"));
    }
    if let Some([sum, scatter, due]) = pairs.sum().filter(|_| pairs.test) {
        let beyond = |s: f64| (s.abs() - 2.0).max(0.0);
        let why = shared.then_some(
            "This limit is for particles that carry all their answers with them from the start. Here the two \
             share one state, and neither has an answer before it is measured.",
        );
        let expected = if shared { beyond(due) } else { 0.0 };
        out.push(verdict("QUA-14", why, beyond(sum), expected, 5.0 * scatter, "above 2"));
    }
    out
}

// ---- light and electrons

/// Every photon that bounced got longer by what its angle says.
pub fn check_bounce(target: &Target) -> Verdict {
    verdict("QUA-15", None, target.worst(), 0.0, 1e-8, "h/mc")
}

/// An atom with many electrons: how full its states are, and its energies.
pub fn check_shells(atom: &Shells) -> [Verdict; 2] {
    let beyond = (atom.crowded() - 1.0).max(0.0);
    let expected = if atom.pauli { 0.0 } else { (atom.charge as f64 / 2.0 - 1.0).max(0.0) };
    let why = (expected > 0.0).then_some(
        "No two electrons are ever in the same state. Here that rule is switched off, to show what the world \
         would be without it.",
    );
    let half = 100.0 * (2.0 * atom.motion / -atom.place - 1.0);
    [
        verdict("QUA-16", why, beyond, expected, 1e-9, "too many"),
        // Points are a fiftieth of r apart, and the error goes as its square.
        verdict("QUA-18", None, half, 0.0, 0.05, "%"),
    ]
}

/// Light that is copied, light that is swallowed, and all portions of energy.
pub fn check_laser(laser: &Laser) -> Vec<Verdict> {
    let c = &laser.counts;
    let mut out = vec![verdict("ENE-1", None, laser.balance(), 0.0, 0.0, "photons")];
    let [lifted, rest] = c.met.map(|n| n as f64);
    if lifted.min(rest) > 30.0 {
        let off = c.copied as f64 / lifted - c.swallowed as f64 / rest;
        let p = laser::CHANCE;
        let scatter = (p * (1.0 - p) * (1.0 / lifted + 1.0 / rest)).sqrt();
        out.push(verdict("QUA-19", None, 100.0 * off, 0.0, 500.0 * scatter, "%"));
    }
    out
}
