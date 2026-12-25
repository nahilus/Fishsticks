//! What becomes of light at a surface: Fresnel's equations, which follow from
//! Maxwell's. Metal is included, as something with a complex index.

use crate::complex::Complex;

/// Parts of the arriving power. First for E across the plane that the rays lie
/// in, then for E in that plane.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Split {
    pub reflected: [f64; 2],
    /// Power that crosses. In metal it soon becomes heat.
    pub passed: [f64; 2],
}

/// The cosine beyond the surface, from Snell's law. Beyond the critical angle
/// it is imaginary, and light only leaks a little way.
pub fn cos_beyond(n1: f64, n2: Complex, cos1: f64) -> Complex {
    let sin = Complex::from(n1 * (1.0 - cos1 * cos1).max(0.0).sqrt()) / n2;
    (Complex::ONE - sin * sin).sqrt()
}

/// How much E is thrown back and passed on, over the E that arrives.
pub fn amplitudes(n1: f64, n2: Complex, cos1: f64) -> [(Complex, Complex); 2] {
    let cos2 = cos_beyond(n1, n2, cos1);
    let (a, b) = (Complex::from(n1 * cos1), n2 * cos2);
    let (c, d) = (n2 * cos1, cos2 * n1);
    let twice = Complex::from(2.0 * n1 * cos1);
    [((a - b) / (a + b), twice / (a + b)), ((c - d) / (c + d), twice / (c + d))]
}

/// From an index of `n1` to one of `n2`, at an angle whose cosine is `cos1`.
/// The two parts are worked out apart, and add up to 1 only because the
/// equations are right.
pub fn split(n1: f64, n2: Complex, cos1: f64) -> Split {
    if cos1 <= 0.0 {
        return Split { reflected: [1.0; 2], passed: [0.0; 2] };
    }
    let cos2 = cos_beyond(n1, n2, cos1);
    let [(r_across, t_across), (r_along, t_along)] = amplitudes(n1, n2, cos1);
    let flow = 1.0 / (n1 * cos1);
    Split {
        reflected: [r_across.square(), r_along.square()],
        passed: [t_across.square() * (n2 * cos2).re * flow, t_along.square() * (n2 * cos2.conj()).re * flow],
    }
}
