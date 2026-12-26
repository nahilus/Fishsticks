//! The energies that a trapped wave can have, and what passes a barrier.

use crate::HBAR;
use fs_core::Complex;
use fs_core::math::{acos, sin};

/// A wave that keeps its shape. Its probability adds up to 1.
#[derive(Clone, Debug)]
pub struct Level {
    pub energy: f64,
    pub wave: Vec<f64>,
}

/// The lowest levels of a potential energy given at points `side` apart, with
/// hard walls just beyond both ends.
pub fn levels(energy: &[f64], side: f64, mass: f64, count: usize) -> Vec<Level> {
    let tie = HBAR * HBAR / (2.0 * mass * side * side);
    let whole: Vec<f64> = energy.iter().map(|u| u / tie + 2.0).collect();
    let low = whole.iter().copied().fold(f64::MAX, f64::min) - 2.0;
    let high = whole.iter().copied().fold(f64::MIN, f64::max) + 2.0;
    let one = |k: usize| {
        let (mut a, mut b) = (low, high);
        // Halve until no number lies between.
        loop {
            let middle = 0.5 * (a + b);
            if middle <= a || middle >= b {
                break;
            }
            if below(&whole, middle) > k { b = middle } else { a = middle }
        }
        Level { energy: a * tie, wave: shape(&whole, a, side) }
    };
    (0..count.min(energy.len())).map(one).collect()
}

/// How many levels lie below `e`, from the signs of the pivots (Sturm).
fn below(whole: &[f64], e: f64) -> usize {
    let (mut count, mut before) = (0, 0.0);
    for w in whole {
        let pivot = w - e - before;
        before = 1.0 / if pivot == 0.0 { 1e-300 } else { pivot };
        count += usize::from(pivot < 0.0);
    }
    count
}

/// Follow the wave in from both ends, and join where it is largest.
fn shape(whole: &[f64], e: f64, side: f64) -> Vec<f64> {
    let n = whole.len();
    let safe = |x: f64| if x.abs() < 1e-300 { 1e-300 } else { x };
    let (mut from_left, mut from_right) = (vec![0.0; n], vec![0.0; n]);
    for i in 0..n {
        let before = if i > 0 { 1.0 / from_left[i - 1] } else { 0.0 };
        from_left[i] = safe(whole[i] - e - before);
        let k = n - 1 - i;
        let after = if i > 0 { 1.0 / from_right[k + 1] } else { 0.0 };
        from_right[k] = safe(whole[k] - e - after);
    }
    let gap = |i: usize| (from_left[i] + from_right[i] - (whole[i] - e)).abs();
    let join = (0..n).min_by(|&a, &b| gap(a).total_cmp(&gap(b))).unwrap();
    let mut wave = vec![0.0; n];
    wave[join] = 1.0;
    (0..join).rev().for_each(|i| wave[i] = wave[i + 1] / from_left[i]);
    (join + 1..n).for_each(|i| wave[i] = wave[i - 1] / from_right[i]);
    let size = (wave.iter().map(|x| x * x).sum::<f64>() * side).sqrt();
    // The first hump points up.
    let most = wave.iter().fold(0.0_f64, |a, x| a.max(x.abs()));
    let sign = wave.iter().find(|x| x.abs() > 0.1 * most).map_or(1.0, |x| x.signum());
    wave.iter_mut().for_each(|x| *x *= sign / size);
    wave
}

/// n²h²/8mL²: a box with walls that nothing enters. `n` counts from 1.
pub fn in_box(n: usize, width: f64, mass: f64) -> f64 {
    let k = n as f64 * std::f64::consts::PI / width;
    HBAR * HBAR * k * k / (2.0 * mass)
}

/// The same with walls of a certain height, from the condition that the wave
/// joins smoothly. `None` if there is no such level.
pub fn in_well(n: usize, width: f64, height: f64, mass: f64) -> Option<f64> {
    // k·L = nπ − 2·asin(k/k_most)
    let most = (2.0 * mass * height).sqrt() / HBAR;
    let miss = |k: f64| k * width - n as f64 * std::f64::consts::PI + 2.0 * fs_core::math::asin(k / most);
    if miss(most) < 0.0 {
        return None;
    }
    let (mut a, mut b) = (0.0, most);
    for _ in 0..200 {
        let middle = 0.5 * (a + b);
        if miss(middle) < 0.0 { a = middle } else { b = middle }
    }
    Some(HBAR * HBAR * a * a / (2.0 * mass))
}

/// Chance that a steady wave of energy `e` passes what `energy` puts in its way.
/// Both ends are taken to go on at U = 0.
pub fn through(energy: &[f64], side: f64, mass: f64, e: f64) -> f64 {
    let tie = HBAR * HBAR / (2.0 * mass * side * side);
    // On points, a wave of this energy turns by this angle from one to the next.
    let turn = acos((1.0 - e / (2.0 * tie)).clamp(-1.0, 1.0));
    let (mut after, mut here) = (Complex::turned(turn), Complex::ONE);
    for u in energy.iter().rev() {
        let before = here * (2.0 + (u - e) / tie) - after;
        (after, here) = (here, before);
    }
    let came = (after - here * Complex::turned(-turn)) * (0.5 / sin(turn));
    1.0 / came.square()
}

/// The same for a flat top of `height` above `e` and a thickness, solved by
/// joining the waves.
pub fn through_flat(height: f64, thick: f64, mass: f64, e: f64) -> f64 {
    let over = height - e;
    let k = (2.0 * mass * over.abs()).sqrt() / HBAR * thick;
    if over == 0.0 {
        let q = (2.0 * mass * e).sqrt() / HBAR * thick;
        return 1.0 / (1.0 + q * q / 4.0);
    }
    let wave = if over > 0.0 {
        let grown = fs_core::math::exp(k);
        0.5 * (grown - 1.0 / grown)
    } else {
        sin(k)
    };
    1.0 / (1.0 + height * height * wave * wave / (4.0 * e * over.abs()))
}

/// C in e^(−2CL), one over metres.
pub fn fading(height: f64, mass: f64, e: f64) -> f64 {
    (2.0 * mass * (height - e)).max(0.0).sqrt() / HBAR
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_core::constants::{ELECTRON_MASS as M, EV};

    #[test]
    fn levels_of_a_box_count_from_one() {
        let (n, width) = (400, 1e-9);
        let found = levels(&vec![0.0; n], width / (n + 1) as f64, M, 5);
        for (i, l) in found.iter().enumerate() {
            let says = in_box(i + 1, width, M);
            assert!((l.energy / says - 1.0).abs() < 2e-4, "{i}: {} {}", l.energy / EV, says / EV);
            let turns = l.wave.windows(2).filter(|w| w[0] * w[1] < 0.0).count();
            assert_eq!(turns, i);
        }
    }

    #[test]
    fn a_flat_top_passes_what_the_joined_waves_say() {
        let side = 2e-12;
        for (e, thick) in [(1.0, 0.2e-9), (3.0, 0.4e-9), (6.0, 0.3e-9)] {
            let hill = vec![5.0 * EV; (thick / side) as usize];
            let (a, b) = (through(&hill, side, M, e * EV), through_flat(5.0 * EV, thick, M, e * EV));
            assert!((a / b - 1.0).abs() < 0.02, "{a} {b}");
        }
    }
}
