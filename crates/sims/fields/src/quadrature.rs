//! Points and weights for integrals over lines, spheres and discs.

use fs_core::math::{PI, TAU, cos, sin};
use fs_core::{V3, v3};

/// Gauss and Legendre's points and weights on -1..1. Exact for polynomials of
/// degree 2n − 1.
pub fn gauss(n: usize) -> Vec<(f64, f64)> {
    let mut out = vec![(0.0, 0.0); n];
    for i in 0..n.div_ceil(2) {
        let mut x = cos(PI * (i as f64 + 0.75) / (n as f64 + 0.5));
        let mut slope = 1.0;
        for _ in 0..12 {
            let (mut p0, mut p1) = (1.0, x);
            for k in 2..=n {
                let k = k as f64;
                (p0, p1) = (p1, ((2.0 * k - 1.0) * x * p1 - (k - 1.0) * p0) / k);
            }
            slope = n as f64 * (x * p1 - p0) / (x * x - 1.0);
            x -= p1 / slope;
        }
        if n % 2 == 1 && i == n / 2 {
            x = 0.0;
        }
        let w = 2.0 / ((1.0 - x * x) * slope * slope);
        out[i] = (-x, w);
        out[n - 1 - i] = (x, w);
    }
    out
}

/// Two unit vectors at right angles to `n` and to each other, right-handed.
pub fn across(n: V3) -> (V3, V3) {
    let seed = if n.z.abs() < 0.9 { V3::Z } else { V3::X };
    let a = seed.cross(n).normalize();
    (a, n.cross(a))
}

/// Outward directions over a sphere and the solid angle each stands for.
pub fn sphere(n: usize) -> Vec<(V3, f64)> {
    let mut out = Vec::with_capacity(2 * n * n);
    let round = 2 * n;
    for (z, w) in gauss(n) {
        let flat = (1.0 - z * z).sqrt();
        for i in 0..round {
            let a = TAU * (i as f64 + 0.5) / round as f64;
            out.push((v3(flat * cos(a), flat * sin(a), z), w * TAU / round as f64));
        }
    }
    out
}

/// Points of a flat disc about the origin facing `normal`, each with its area.
pub fn disc(radius: f64, normal: V3, n: usize) -> Vec<(V3, f64)> {
    let (a, b) = across(normal);
    let mut out = Vec::with_capacity(2 * n * n);
    let round = 2 * n;
    for (x, w) in gauss(n) {
        let r = radius * (x + 1.0) / 2.0;
        for i in 0..round {
            let t = TAU * (i as f64 + 0.5) / round as f64;
            out.push(((a * cos(t) + b * sin(t)) * r, w * radius / 2.0 * r * TAU / round as f64));
        }
    }
    out
}

/// Points of a circle facing `normal`, each with its piece of length, turning
/// right-handed about the normal.
pub fn circle(radius: f64, normal: V3, n: usize) -> Vec<(V3, V3)> {
    let (a, b) = across(normal);
    (0..n)
        .map(|i| {
            let t = TAU * (i as f64 + 0.5) / n as f64;
            let ds = TAU * radius / n as f64;
            ((a * cos(t) + b * sin(t)) * radius, (b * cos(t) - a * sin(t)) * ds)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_and_lengths() {
        for n in [1, 2, 5, 16, 33] {
            assert!((gauss(n).iter().map(|p| p.1).sum::<f64>() - 2.0).abs() < 1e-13);
        }
        let x4: f64 = gauss(3).iter().map(|(x, w)| x * x * x * x * w).sum();
        assert!((x4 - 0.4).abs() < 1e-14);
        assert!((sphere(6).iter().map(|p| p.1).sum::<f64>() - 4.0 * PI).abs() < 1e-12);
        assert!((disc(2.0, V3::Y, 6).iter().map(|p| p.1).sum::<f64>() - 4.0 * PI).abs() < 1e-12);
        let turn: V3 = circle(1.0, V3::Y, 8).iter().map(|(r, d)| r.cross(*d)).sum();
        assert!((turn - V3::Y * TAU).length() < 1e-12);
    }
}
