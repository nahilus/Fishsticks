//! Light from hot things that throw back none (Planck).

use fs_core::constants::NATURE;
use fs_core::math::{PI, expm1};

/// Power through each square metre of surface, per metre of wavelength.
pub fn glow(wave: f64, temperature: f64) -> f64 {
    let n = NATURE;
    let x = n.h * n.c / (wave * n.k_b * temperature);
    let w5 = wave * wave * wave * wave * wave;
    2.0 * PI * n.h * n.c * n.c / (w5 * expm1(x))
}

/// The wavelength at which it is strongest, found by looking.
pub fn brightest(temperature: f64) -> f64 {
    let (mut a, mut b) = (1e-4 / temperature, 1e-1 / temperature);
    // The curve has one hump, so a third of the range can go each time.
    for _ in 0..120 {
        let (p, q) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
        if glow(p, temperature) < glow(q, temperature) { a = p } else { b = q }
    }
    0.5 * (a + b)
}

/// All of it, in watts for each square metre.
pub fn power(temperature: f64) -> f64 {
    // Over ln λ, where the curve is smooth and falls off fast at both ends.
    const N: i32 = 400;
    let middle = brightest(temperature);
    let gap = 12.0 / f64::from(N);
    let part = |i: i32| {
        let wave = middle * fs_core::math::exp(f64::from(i) * gap - 3.0);
        wave * glow(wave, temperature)
    };
    (0..=N).map(part).sum::<f64>() * gap
}

/// Of all light given off, the part that eyes can see.
pub fn seen(temperature: f64) -> f64 {
    let gap = 5e-9;
    let sum: f64 = (0..64).map(|i| glow(380e-9 + gap * (f64::from(i) + 0.5), temperature)).sum();
    sum * gap / power(temperature)
}
