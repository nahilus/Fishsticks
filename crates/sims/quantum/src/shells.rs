//! Atoms with many electrons, by Hartree's method: each electron is a wave in the
//! pull of the nucleus and the average push of all the others, until all of them
//! agree. No two are in the same state (Pauli), unless that rule is switched off.
//!
//! Left out: that electrons of the same spin keep apart (exchange), and that any
//! two avoid each other at each moment (correlation). Together they shift the
//! energy to free one electron: for these atoms, the result is up to 40 % too
//! low. Where it jumps from one atom to the next is right.

use crate::HBAR;
use fs_core::constants::{ELECTRON_MASS, EPSILON_0, NATURE};
use fs_core::math::{PI, cbrt, exp, ln};

/// The first 20 elements.
pub const NAMES: [(&str, &str); 20] = [
    ("H", "Hydrogen"),
    ("He", "Helium"),
    ("Li", "Lithium"),
    ("Be", "Beryllium"),
    ("B", "Boron"),
    ("C", "Carbon"),
    ("N", "Nitrogen"),
    ("O", "Oxygen"),
    ("F", "Fluorine"),
    ("Ne", "Neon"),
    ("Na", "Sodium"),
    ("Mg", "Magnesium"),
    ("Al", "Aluminium"),
    ("Si", "Silicon"),
    ("P", "Phosphorus"),
    ("S", "Sulfur"),
    ("Cl", "Chlorine"),
    ("Ar", "Argon"),
    ("K", "Potassium"),
    ("Ca", "Calcium"),
];

/// Energy that frees one electron, measured, in eV (NIST).
pub const MEASURED: [f64; 20] = [
    13.598, 24.587, 5.392, 9.323, 8.298, 11.260, 14.534, 13.618, 17.423, 21.565, 5.139, 7.646, 5.986, 8.152,
    10.487, 10.360, 12.968, 15.760, 4.341, 6.113,
];

/// In the order in which they fill: n and l.
const ORDER: [[usize; 2]; 6] = [[1, 0], [2, 0], [2, 1], [3, 0], [3, 1], [4, 0]];
/// Points along the radius, even in ln r.
const POINTS: usize = 700;

/// All waves with the same n and l.
#[derive(Clone, Debug)]
pub struct Shell {
    pub n: usize,
    pub l: usize,
    pub electrons: usize,
    /// Of one electron, in joules.
    pub energy: f64,
    /// Chance per metre of distance, at each of `Shells::radii`, for one.
    pub chance: Vec<f64>,
}

impl Shell {
    /// How many electrons fit: two for each direction of the wave.
    pub fn room(&self) -> usize {
        2 * (2 * self.l + 1)
    }
}

#[derive(Clone, Debug)]
pub struct Shells {
    pub charge: usize,
    /// No two electrons in one state.
    pub pauli: bool,
    pub radii: Vec<f64>,
    pub shells: Vec<Shell>,
    /// Energy of motion, and of all pulls and pushes, in joules.
    pub motion: f64,
    pub place: f64,
}

/// Bohr's radius, and twice 13.6 eV: with these as units, the equation has no
/// constants.
fn units() -> [f64; 2] {
    let pull = NATURE.e * NATURE.e / (4.0 * PI * EPSILON_0);
    let radius = HBAR * HBAR / (ELECTRON_MASS * pull);
    [radius, pull / radius]
}

impl Shells {
    pub fn new(charge: usize, pauli: bool) -> Self {
        let z = charge as f64;
        let (from, to) = (ln(1e-4 / z), ln(45.0 / cbrt(z)));
        let h = (to - from) / (POINTS - 1) as f64;
        let r: Vec<f64> = (0..POINTS).map(|i| exp(from + h * i as f64)).collect();
        let mut left = charge;
        let mut filled = vec![];
        for [n, l] in ORDER {
            let count = left.min(if pauli { 2 * (2 * l + 1) } else { usize::MAX });
            if count > 0 {
                filled.push((n, l, count));
            }
            left -= count;
        }
        // Begin as if the inner ones hid most of the nucleus.
        let sees = |r: &f64| -(1.0 + (z - 1.0) * exp(-r * cbrt(z))) / r;
        let first: Vec<f64> = r.iter().map(sees).collect();
        let mut pushes = vec![first; filled.len()];
        let mut found: Vec<(f64, Vec<f64>)> = vec![];
        let mut others: Vec<Vec<f64>> = vec![];
        let mut before = f64::MAX;
        for _ in 0..200 {
            found =
                (filled.iter().zip(&pushes)).map(|(&(n, l, _), u)| solve(&r, h, u, l, n - l - 1)).collect();
            // Of one electron from each shell, and what all but itself do to it.
            let each: Vec<Vec<f64>> = found.iter().map(|(_, c)| push(&r, h, c)).collect();
            others = (0..filled.len())
                .map(|k| {
                    let one = |i: usize| {
                        let all =
                            |(m, p): (usize, &Vec<f64>)| (filled[m].2 - usize::from(m == k)) as f64 * p[i];
                        each.iter().enumerate().map(all).sum()
                    };
                    (0..POINTS).map(one).collect()
                })
                .collect();
            for (u, o) in pushes.iter_mut().zip(&others) {
                for i in 0..POINTS {
                    u[i] = 0.5 * u[i] + 0.5 * (o[i] - z / r[i]);
                }
            }
            let sum: f64 = found.iter().map(|f| f.0).sum();
            if (sum - before).abs() < 1e-9 * sum.abs() {
                break;
            }
            before = sum;
        }
        let mean =
            |c: &[f64], u: &dyn Fn(usize) -> f64| (0..POINTS).map(|i| c[i] * u(i) * r[i] * h).sum::<f64>();
        let (mut motion, mut place) = (0.0, 0.0);
        for (k, (e, c)) in found.iter().enumerate() {
            let count = filled[k].2 as f64;
            motion += count * (e - mean(c, &|i| pushes[k][i]));
            // Each push between two electrons counts once.
            place += count * mean(c, &|i| 0.5 * others[k][i] - z / r[i]);
        }
        let [length, energy] = units();
        let shell = |((n, l, electrons), (e, c)): ((usize, usize, usize), (f64, Vec<f64>))| Shell {
            n,
            l,
            electrons,
            energy: e * energy,
            chance: c.iter().map(|x| x / length).collect(),
        };
        Self {
            charge,
            pauli,
            shells: filled.into_iter().zip(found).map(shell).collect(),
            radii: r.iter().map(|x| x * length).collect(),
            motion: motion * energy,
            place: place * energy,
        }
    }

    /// Energy to free the most loosely held electron, in joules.
    pub fn frees(&self) -> f64 {
        self.shells.iter().map(|s| -s.energy).fold(f64::MAX, f64::min)
    }

    /// The distance of the electrons of the outer shell, on average.
    pub fn radius(&self) -> f64 {
        let outer = self.shells.iter().map(|s| s.n).max().unwrap_or(1);
        let step = ln(self.radii[1] / self.radii[0]);
        let of = |s: &Shell| -> f64 { s.chance.iter().zip(&self.radii).map(|(c, r)| c * r * r * step).sum() };
        let all = self.shells.iter().filter(|s| s.n == outer);
        all.map(of).fold(0.0, f64::max)
    }

    /// The most electrons in one state.
    pub fn crowded(&self) -> f64 {
        // Each direction of the wave has two states, for two spins.
        self.shells.iter().map(|s| s.electrons as f64 / s.room() as f64).fold(0.0, f64::max)
    }
}

/// U that one electron spread as `chance` makes for another.
fn push(r: &[f64], h: f64, chance: &[f64]) -> Vec<f64> {
    let mut inside = 0.0;
    let within: Vec<f64> = (0..r.len())
        .map(|i| {
            let part = chance[i] * r[i] * h;
            inside += part;
            (inside - 0.5 * part) / r[i]
        })
        .collect();
    let mut outside = 0.0;
    let mut all = vec![0.0; r.len()];
    for i in (0..r.len()).rev() {
        let part = chance[i] * h;
        outside += part;
        all[i] = within[i] + outside - 0.5 * part;
    }
    all
}

/// The wave with `nodes` zeros along the radius, for U given at points even in
/// ln r: its energy and its chance per length.
fn solve(r: &[f64], h: f64, u: &[f64], l: usize, nodes: usize) -> (f64, Vec<f64>) {
    let n = r.len();
    // With r = eˣ and the wave √r·y, y″ has no first slope beside it. Shared out
    // evenly, the rows are symmetric again.
    let turn = 0.5 * (l as f64 + 0.5) * (l as f64 + 0.5);
    let whole: Vec<f64> = (0..n).map(|i| (1.0 / (h * h) + turn) / (r[i] * r[i]) + u[i]).collect();
    let tie: Vec<f64> = (0..n - 1).map(|i| -0.5 / (h * h * r[i] * r[i + 1])).collect();
    let below = |e: f64| {
        let (mut count, mut pivot) = (0, 1.0);
        for i in 0..n {
            let off = if i > 0 { tie[i - 1] * tie[i - 1] / pivot } else { 0.0 };
            pivot = whole[i] - e - off;
            if pivot == 0.0 {
                pivot = 1e-300;
            }
            count += usize::from(pivot < 0.0);
        }
        count
    };
    // No pull is stronger than that of a bare nucleus of this charge.
    let charge = u.iter().zip(r).map(|(u, r)| -u * r).fold(1.0, f64::max);
    let mut a = -0.6 * charge * charge;
    let mut b = 0.5;
    while b - a > 1e-12 * a.abs() {
        let middle = 0.5 * (a + b);
        if middle <= a || middle >= b {
            break;
        }
        if below(middle) > nodes { b = middle } else { a = middle }
    }
    // Follow it in from both ends to where they fit best.
    let e = 0.5 * (a + b);
    let (mut left, mut right) = (vec![0.0; n], vec![0.0; n]);
    let safe = |x: f64| if x.abs() < 1e-300 { 1e-300 } else { x };
    for i in 0..n {
        let off = if i > 0 { tie[i - 1] * tie[i - 1] / left[i - 1] } else { 0.0 };
        left[i] = safe(whole[i] - e - off);
        let k = n - 1 - i;
        let off = if i > 0 { tie[k] * tie[k] / right[k + 1] } else { 0.0 };
        right[k] = safe(whole[k] - e - off);
    }
    let gap = |i: usize| (left[i] + right[i] - (whole[i] - e)).abs() * r[i] * r[i];
    let join = (0..n).min_by(|&a, &b| gap(a).total_cmp(&gap(b))).unwrap_or(0);
    let mut z = vec![0.0; n];
    z[join] = 1.0;
    (0..join).rev().for_each(|i| z[i] = -z[i + 1] * tie[i] / left[i]);
    (join + 1..n).for_each(|i| z[i] = -z[i - 1] * tie[i - 1] / right[i]);
    // z = r·y, and the wave squared per length is y²·r = z²/r.
    let size: f64 = z.iter().map(|x| x * x * h).sum();
    (e, z.iter().zip(r).map(|(x, r)| x * x / (size * r)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_core::constants::EV;

    #[test]
    fn atoms_hold_their_outer_electron_about_as_measured() {
        for z in 1..=20 {
            let a = Shells::new(z, true);
            let (found, measured) = (a.frees() / EV, MEASURED[z - 1]);
            println!(
                "{:2} {:2} {found:7.2} {measured:7.2} {:4.0}% r {:.3} nm virial {:.1e}",
                z,
                NAMES[z - 1].0,
                100.0 * (found / measured - 1.0),
                a.radius() * 1e9,
                2.0 * a.motion / a.place + 1.0
            );
            assert!((found / measured - 1.0).abs() < 0.4, "{z}: {found} {measured}");
        }
    }

    #[test]
    fn without_paulis_rule_atoms_shrink_and_never_let_go() {
        let (neon, sodium) = (Shells::new(10, false), Shells::new(11, false));
        assert!(sodium.frees() > neon.frees());
        assert!(sodium.radius() < 0.2 * Shells::new(11, true).radius());
    }
}
