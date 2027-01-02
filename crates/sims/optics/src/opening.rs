//! What light does behind openings: every spot of an opening sends out a wavelet
//! (Huygens), and they are added up, phase and all. The formulas of the laws
//! are not used here.

use crate::complex::Complex;
use fs_core::math::{PI, TAU, cos, sin};

/// Equal slits side by side in a wall, lit straight from behind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slits {
    pub count: usize,
    pub width: f64,
    /// Between the middles of neighbours.
    pub apart: f64,
}

/// Wavelets for each slit. Simpson's rule needs an even number of gaps.
const SPOTS: usize = 64;

impl Slits {
    /// Middle of a slit, from the middle of them all.
    pub fn middle(&self, i: usize) -> f64 {
        (i as f64 - (self.count as f64 - 1.0) / 2.0) * self.apart
    }

    /// Whether the wall is open at this height.
    pub fn open(&self, y: f64) -> bool {
        (0..self.count).any(|i| (y - self.middle(i)).abs() < self.width / 2.0)
    }

    /// Add up what each spot gives.
    fn sum(&self, wavelet: impl Fn(f64) -> Complex) -> Complex {
        let mut all = Complex::default();
        for i in 0..self.count {
            for j in 0..=SPOTS {
                let y = self.middle(i) + self.width * (j as f64 / SPOTS as f64 - 0.5);
                let weight = if j == 0 || j == SPOTS { 1.0 } else { 2.0 + 2.0 * (j % 2) as f64 };
                all = all + wavelet(y) * weight;
            }
        }
        all * (1.0 / (3 * SPOTS * self.count) as f64)
    }

    /// Brightness in a direction, very far away. It is 1 straight ahead.
    pub fn far(&self, sin: f64, wave: f64) -> f64 {
        self.sum(|y| Complex::turned(-TAU / wave * y * sin)).square()
    }

    /// Brightness on a screen this far behind the wall, at height `at`, over
    /// what the middle would have if every wavelet arrived in step.
    pub fn near(&self, screen: f64, at: f64, wave: f64) -> f64 {
        let wavelet = |y: f64| {
            let r = (screen * screen + (at - y) * (at - y)).sqrt();
            // It weakens as it spreads, and is strongest straight ahead.
            let size = (screen / r).sqrt() * screen / r;
            Complex::turned(TAU / wave * (r - screen)) * size
        };
        self.sum(wavelet).square()
    }

    /// sin θ of the first dark place beside the bright middle of one slit.
    pub fn first_dark(&self, wave: f64) -> f64 {
        let one = Self { count: 1, ..*self };
        lowest(|s| one.far(s, wave), 0.5 * wave / self.width, 1.5 * wave / self.width)
    }
}

/// A wall whose slits move so that the light behind it carries a dark ring.
/// Light leaves each slit at c, so what the wall does at one moment is found
/// `c × time` further on, side by side with what it does later. The wall writes
/// the ring column by column, as a printer does.
///
/// Way is how far light has gone since the middle of the ring was written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Printer {
    /// To the middle of the dark line.
    pub radius: f64,
    /// Width of the dark line.
    pub thick: f64,
    /// How long the slits take, over what a round ring needs.
    pub slower: f64,
    /// From the bottom to the top of what can open.
    pub tall: f64,
}

impl Printer {
    /// Way that light goes while half of the ring is written.
    pub fn half(&self) -> f64 {
        (self.radius + self.thick / 2.0) * self.slower
    }

    /// How open the wall is at this height, from 0 to 1. Over the width `soft`
    /// it goes from shut to open.
    pub fn open(&self, way: f64, y: f64, soft: f64) -> f64 {
        if y.abs() >= self.tall / 2.0 {
            return 0.0;
        }
        let u = way / self.slower;
        let past = ((u * u + y * y).sqrt() - self.radius).abs() - self.thick / 2.0;
        let x = (past / soft + 0.5).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    }

    /// Each slit, from its lower edge to its upper one, from the bottom up.
    pub fn slits(&self, way: f64) -> Vec<[f64; 2]> {
        let u = way / self.slower;
        // Half of the height of a circle at this place.
        let high = |r: f64| (r * r - u * u).max(0.0).sqrt();
        let (outer, inner) = (high(self.radius + self.thick / 2.0), high(self.radius - self.thick / 2.0));
        let end = self.tall / 2.0;
        if outer == 0.0 {
            vec![[-end, end]]
        } else if inner == 0.0 {
            vec![[-end, -outer], [outer, end]]
        } else {
            vec![[-end, -outer], [-inner, inner], [outer, end]]
        }
    }
}

/// A round opening, as of an eye or a telescope.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub diameter: f64,
}

impl Round {
    /// Brightness at a small angle from a star, very far away. 1 in the middle.
    pub fn far(&self, sin_angle: f64, wave: f64) -> f64 {
        // Strips across the opening, each as strong as it is long. With y = R sin u
        // the sum closes on itself, and so converges at once.
        let x = PI * self.diameter * sin_angle / wave;
        let n = 32 + 2 * x.abs() as usize;
        let strip = |i: usize| {
            let u = PI * (i as f64 + 0.5) / n as f64 - PI / 2.0;
            cos(u) * cos(u) * cos(x * sin(u))
        };
        let sum = (0..n).map(strip).sum::<f64>() * 2.0 / n as f64;
        sum * sum
    }

    /// sin θ of the first dark ring.
    pub fn first_dark(&self, wave: f64) -> f64 {
        lowest(|s| self.far(s, wave), wave / self.diameter, 1.5 * wave / self.diameter)
    }

    /// How far the brightness falls between two equal stars at this angle from
    /// each other, over that at each star. 1 means that they look like one.
    pub fn dip(&self, apart: f64, wave: f64) -> f64 {
        let at = |x: f64| self.far(x - apart / 2.0, wave) + self.far(x + apart / 2.0, wave);
        let most = (0..=200).map(|i| at(apart * f64::from(i) / 200.0)).fold(0.0, f64::max);
        at(0.0) / most
    }
}

/// Where a function is lowest between two places, if it falls and then rises.
fn lowest(f: impl Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    let part = (5f64.sqrt() - 1.0) / 2.0;
    for _ in 0..60 {
        let (c, d) = (b - (b - a) * part, a + (b - a) * part);
        if f(c) < f(d) { b = d } else { a = c }
    }
    (a + b) / 2.0
}

/// Sum wavelets from a line of known field, `step` apart and centred on zero,
/// into directions far away.
pub fn far_from(line: &[Complex], step: f64, wave: f64, sin: f64) -> Complex {
    // Each step along the line turns the phase by as much as the one before.
    let turn = -TAU / wave * sin * step;
    let middle = (line.len() as f64 - 1.0) / 2.0;
    let (mut phase, each) = (Complex::turned(-turn * middle), Complex::turned(turn));
    let mut all = Complex::default();
    for &a in line {
        all = all + a * phase;
        phase = phase * each;
    }
    all * (step * (1.0 - sin * sin).max(0.0).sqrt())
}
