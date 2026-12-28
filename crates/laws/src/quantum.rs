//! Laws of matter waves and of light in packets. See docs/laws/quantum.md.

use crate::{Verdict, verdict};
use fs_core::constants::{EV, NATURE};
use fs_quantum::levels::{fading, in_box, in_well, through, through_flat};
use fs_quantum::{HBAR, Level, Line, Sheet, Tube, glow};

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
                    let turn = (i + 1) as f64 * std::f64::consts::PI * side / width;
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
                    let tolerance = 100.0 * (coarse / 8.0 + 1e-3);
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
