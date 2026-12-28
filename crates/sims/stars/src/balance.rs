//! Stars at rest, where pressure holds up all that lies above: solved from the
//! middle outwards, with Einstein's gravity (Tolman, Oppenheimer and Volkoff).

use crate::matter::{crowded, density};
use fs_core::constants::NATURE;
use fs_core::math::{PI, exp, ln, pow};

/// A star of cold, crowded matter at rest.
#[derive(Clone, Debug, PartialEq)]
pub struct Dead {
    /// Density in the middle, in kg/m³.
    pub middle: f64,
    /// Mass that its gravity shows, in kg.
    pub mass: f64,
    /// Mass of its pieces, if they were far apart.
    pub rest: f64,
    pub radius: f64,
}

/// How that star is built: radius, rest mass inside and density, from the
/// middle outwards.
pub type Layers = Vec<[f64; 3]>;

/// Solve for a density in the middle. `einstein` is false for Newton's gravity.
pub fn dead(middle: f64, einstein: bool) -> (Dead, Layers) {
    let c2 = NATURE.c * NATURE.c;
    let on = if einstein { 1.0 } else { 0.0 };
    // Along the pressure, which is what falls to zero at the surface: d ln r and
    // so on for each step of ln P.
    let slope = |p: f64, [r, m, _]: [f64; 3]| {
        let rho = density(p);
        let all = rho * (1.0 + on * crowded(rho).energy / c2);
        let room = 1.0 - on * 2.0 * NATURE.g * m / (r * c2);
        let falls =
            NATURE.g * (all + on * p / c2) * (m + on * 4.0 * PI * r * r * r * p / c2) / (r * r * room);
        let dr = -p / falls;
        let shell = 4.0 * PI * r * r * dr;
        [dr, shell * all, shell * rho / room.sqrt()]
    };
    let cold = crowded(middle);
    let all = middle * (1.0 + on * cold.energy / c2);
    // A small ball in the middle, by the first term of its series.
    let start = 1e-3;
    let pull =
        2.0 / 3.0 * PI * NATURE.g * (all + on * cold.pressure / c2) * (all + on * 3.0 * cold.pressure / c2);
    let r0 = (cold.pressure * start / pull).sqrt();
    let ball = 4.0 / 3.0 * PI * r0 * r0 * r0;
    let mut y = [r0, ball * all, ball * middle];
    let mut p = cold.pressure * (1.0 - start);
    let mut out = vec![[0.0, 0.0, middle], [y[0], y[2], density(p)]];
    // The surface is where next to nothing is left to push.
    while p > 1e-13 * cold.pressure {
        // Pressure hardly falls near the middle, so the first steps are tiny.
        let step = (0.1 * ln(p / cold.pressure)).max(-0.05);
        let add = |y: [f64; 3], k: [f64; 3], by: f64| [0, 1, 2].map(|i| y[i] + by * k[i]);
        let half = p * exp(0.5 * step);
        let k1 = slope(p, y);
        let k2 = slope(half, add(y, k1, 0.5 * step));
        let k3 = slope(half, add(y, k2, 0.5 * step));
        p *= exp(step);
        let k4 = slope(p, add(y, k3, step));
        y = [0, 1, 2].map(|i| y[i] + step / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]));
        out.push([y[0], y[2], density(p)]);
    }
    (Dead { middle, mass: y[1], rest: y[2], radius: y[0] }, out)
}

/// Every dead star, from one held up by electrons to one of neutrons, by the
/// density in the middle. Those whose mass falls as the middle gets denser are
/// not stable.
pub fn all_dead(count: usize) -> Vec<Dead> {
    let (a, b) = (ln(3e7), ln(4e18));
    let at = |i: usize| exp(a + (b - a) * i as f64 / (count - 1) as f64);
    (0..count).map(|i| dead(at(i), true).0).collect()
}

/// The most that crowded electrons can hold up by Newton's gravity, if there are
/// half as many as protons and neutrons (Chandrasekhar), in kg: 1.46 Suns.
pub fn chandrasekhar() -> f64 {
    let bar = NATURE.h / (2.0 * PI);
    // ω = 2.01824 comes from the balance of a ball with P ~ ρ^(4/3).
    let planck = pow(bar * NATURE.c / NATURE.g, 1.5);
    2.018_24 * (3.0 * PI).sqrt() / 2.0 * planck / pow(crate::matter::ATOM / 0.5, 2.0)
}

/// A ball of gas at rest in which P = K ρ^(1 + 1/n), as parts of its radius:
/// radius, mass inside, density over that in the middle, and pressure over that
/// in the middle. With it, ρ_c over the mean, and P_c R⁴/(GM²).
pub fn ball(n: f64) -> (Vec<[f64; 4]>, f64, f64) {
    // Lane and Emden: θ'' + 2θ'/ξ + θ^n = 0, with q = −ξ²θ'.
    let slope = |x: f64, [t, q]: [f64; 2]| [-q / (x * x), x * x * pow(t.max(0.0), n)];
    let h = 1e-3;
    let (mut x, mut y) = (h, [1.0 - h * h / 6.0, h * h * h / 3.0]);
    let mut all = vec![[0.0, 0.0, 1.0], [x, y[1], y[0]]];
    loop {
        let add = |k: [f64; 2], by: f64| [y[0] + by * k[0], y[1] + by * k[1]];
        let k1 = slope(x, y);
        let k2 = slope(x + 0.5 * h, add(k1, 0.5 * h));
        let k3 = slope(x + 0.5 * h, add(k2, 0.5 * h));
        let k4 = slope(x + h, add(k3, h));
        let next = [0, 1].map(|i| y[i] + h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]));
        if next[0] <= 0.0 {
            // A straight line to the surface.
            x += h * y[0] / (y[0] - next[0]);
            all.push([x, next[1], 0.0]);
            break;
        }
        (x, y) = (x + h, next);
        all.push([x, y[1], y[0]]);
    }
    let (edge, whole) = (x, all[all.len() - 1][1]);
    let out = all.iter().map(|[x, q, t]| [x / edge, q / whole, pow(*t, n), pow(*t, n + 1.0)]).collect();
    let middle = edge * edge * edge / (3.0 * whole);
    // P_c = 4πGρ_c² R²/((n+1) ξ₁²), with ρ_c from the mean.
    let push = 4.0 * PI / ((n + 1.0) * edge * edge) * pow(middle * 3.0 / (4.0 * PI), 2.0);
    (out, middle, push)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_core::constants::SUN_MASS;

    #[test]
    fn balls_of_gas_match_the_tables() {
        for (n, middle, push) in [(1.5, 5.991, 0.770), (3.0, 54.18, 11.05)] {
            let (_, m, p) = ball(n);
            assert!((m / middle - 1.0).abs() < 2e-3 && (p / push - 1.0).abs() < 3e-3, "{n}: {m} {p}");
        }
    }

    #[test]
    fn dead_stars_have_two_limits() {
        assert!((chandrasekhar() / SUN_MASS - 1.456).abs() < 0.003, "{}", chandrasekhar() / SUN_MASS);
        let all = all_dead(150);
        let most = |a: f64, b: f64| {
            let these = all.iter().filter(|d| (a..b).contains(&d.middle));
            these.map(|d| d.mass / SUN_MASS).fold(0.0, f64::max)
        };
        // Electrons by Einstein's gravity: 1.41 Suns, if they alone push.
        assert!((most(0.0, 1e15) - 1.41).abs() < 0.01);
        // The fit for APR4 stays 1.4 % below the 2.21 of the full tables.
        assert!((most(1e17, 1e19) - 2.186).abs() < 0.01);
        let off = |d: &&Dead| (d.mass / SUN_MASS - 1.4).abs();
        let usual = all.iter().filter(|d| d.middle > 5e17).min_by(|a, b| off(a).total_cmp(&off(b)));
        // And 11.4 km for one of 1.4 Suns.
        assert!((usual.unwrap().radius / 1e3 - 11.4).abs() < 0.3);
        // By Newton's gravity, denser and denser matter tends to Chandrasekhar's
        // limit. Capture comes first.
        let near = dead(9.9e12, false).0.mass / chandrasekhar();
        assert!((0.96..1.0).contains(&near), "{near}");
    }
}
