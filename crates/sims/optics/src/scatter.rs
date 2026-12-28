//! Light thrown aside by a round bit in a flat world, that is, by a thin long
//! rod seen end on, with E along it. Exact, from Maxwell's equations: the field
//! outside and inside is a sum of round waves that must join at the surface.

use crate::complex::{Complex, complex};
use fs_core::math::{PI, TAU, cos, ln, sin};

/// Bessel's functions J₀ to J₍count₎ and Y₀ to Y₍count₎.
fn bessel(count: usize, x: f64) -> (Vec<f64>, Vec<f64>) {
    // The mean of cos(nt − x sin t) over a turn. Evenly spaced points give every
    // digit once there are more of them than n + x.
    let points = 32 + 4 * count + 2 * x as usize;
    let j = |n: usize| {
        let one = |i: usize| {
            let t = TAU * i as f64 / points as f64;
            cos(n as f64 * t - x * sin(t))
        };
        (0..points).map(one).sum::<f64>() / points as f64
    };
    let js: Vec<f64> = (0..=count).map(j).collect();
    // Neumann's series, then the relation between neighbours.
    const EULER: f64 = std::f64::consts::EULER_GAMMA;
    let mut y0 = 2.0 / PI * (ln(x / 2.0) + EULER) * js[0];
    for k in 1..12 + x as usize {
        let sign = if k % 2 == 0 { -1.0 } else { 1.0 };
        y0 += 4.0 / PI * sign * j(2 * k) / k as f64;
    }
    let y1 = (js[1] * y0 - 2.0 / (PI * x)) / js[0];
    let mut ys = vec![y0, y1];
    for n in 1..count {
        ys.push(2.0 * n as f64 / x * ys[n] - ys[n - 1]);
    }
    (js, ys)
}

/// Brightness thrown into a direction, over that of the light that arrives, times
/// the distance from the bit. `angle` is from straight ahead.
pub fn rod(radius: f64, index: f64, wave: f64, angle: f64) -> f64 {
    let x = TAU * radius / wave;
    let count = 4 + (1.5 * x) as usize;
    let ((j, y), (inside, _)) = (bessel(count + 1, x), bessel(count + 1, index * x));
    let slope = |f: &[f64], n: usize, x: f64| if n == 0 { -f[1] } else { f[n - 1] - n as f64 / x * f[n] };
    let mut sum = Complex::default();
    for n in 0..=count {
        let (a, b) = (index * slope(&inside, n, index * x), inside[n]);
        let real = b * slope(&j, n, x) - a * j[n];
        let other = b * slope(&y, n, x) - a * y[n];
        let part = Complex::from(real) / complex(real, other);
        sum = sum + part * if n == 0 { 1.0 } else { 2.0 * cos(n as f64 * angle) };
    }
    2.0 / PI * sum.square() * wave / TAU
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bessel_functions_match_the_tables() {
        let (j, y) = bessel(3, 1.0);
        for (found, table) in
            [(j[0], 0.765_197_69), (j[1], 0.440_050_59), (y[0], 0.088_256_96), (y[1], -0.781_212_82)]
        {
            assert!((found - table).abs() < 1e-8, "{found} {table}");
        }
        assert!((y[2] + 1.650_682_61).abs() < 1e-7, "{}", y[2]);
    }

    /// Rayleigh in a flat world: as the cube of the frequency, and the same to all
    /// sides when E is along the rod.
    #[test]
    fn small_bits_throw_short_waves_aside_most() {
        let of = |wave: f64, angle: f64| rod(5e-9, 1.5, wave, angle);
        let times = of(400e-9, 1.0) / of(800e-9, 1.0);
        assert!((times / 8.0 - 1.0).abs() < 0.05, "{times}");
        assert!((of(500e-9, 0.1) / of(500e-9, 3.0) - 1.0).abs() < 0.03);
        let (k, a) = (TAU / 500e-9, 5e-9);
        // (π/8) k³ a⁴ (n² − 1)²
        let formula = PI / 8.0 * k * k * k * a * a * a * a * 1.25 * 1.25;
        assert!((of(500e-9, 1.0) / formula - 1.0).abs() < 0.02, "{} {formula}", of(500e-9, 1.0));
    }
}
