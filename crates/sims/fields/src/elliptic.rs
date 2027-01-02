//! Complete elliptic integrals, which give the exact fields of rings and coils.

use fs_core::math::PI;

/// Bulirsch's general complete integral,
/// ∫₀^(π/2) (c cos² + s sin²) / ((cos² + p sin²) √(cos² + k² sin²)) dθ, for p > 0.
/// It converges in a handful of rounds.
pub fn cel(k: f64, p: f64, c: f64, s: f64) -> f64 {
    let mut k = k.abs();
    let mut pp = p.sqrt();
    let mut cc = c;
    let mut ss = s / pp;
    let mut em = 1.0;
    let mut kk = k;
    for _ in 0..40 {
        let f = cc;
        cc += ss / pp;
        let g = kk / pp;
        ss = 2.0 * (ss + f * g);
        pp += g;
        let last = em;
        em += k;
        if (last - k).abs() <= last * 1e-8 {
            break;
        }
        k = 2.0 * kk.sqrt();
        kk = k * em;
    }
    PI / 2.0 * (ss + cc * em) / (em * (em + pp))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_core::math::{cos, sin};

    #[test]
    fn matches_the_integral() {
        for (k, p, c, s) in
            [(0.3, 0.7, 1.0, -1.0), (0.9, 0.2, 2.0, 0.5), (0.05, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 1.0)]
        {
            let n = 4000;
            let sum: f64 = (0..n)
                .map(|i| {
                    let a = (f64::from(i) + 0.5) * PI / 2.0 / f64::from(n);
                    let (s2, c2) = (sin(a) * sin(a), cos(a) * cos(a));
                    (c * c2 + s * s2) / ((c2 + p * s2) * (c2 + k * k * s2).sqrt())
                })
                .sum();
            let direct = sum * PI / 2.0 / f64::from(n);
            assert!((cel(k, p, c, s) / direct - 1.0).abs() < 1e-12, "{} {direct}", cel(k, p, c, s));
        }
    }
}
