//! Two nuclei push each other away, which is a hill that they must climb to
//! touch. Lengths are in metres, energies in MeV.

use crate::particle::Particle;
use fs_core::constants::{EPSILON_0, NATURE};
use fs_core::math::cbrt;

/// e²/4πε₀ in MeV·m.
pub const PUSH: f64 = NATURE.e / (4.0 * std::f64::consts::PI * EPSILON_0) * 1e-6;
/// ħc in MeV·m.
pub const HBAR_C: f64 = NATURE.h * NATURE.c / (2.0 * std::f64::consts::PI) / NATURE.e * 1e-6;

/// The energy it takes to bring them from far away to this distance.
pub fn height(a: &Particle, b: &Particle, r: f64) -> f64 {
    let both = a.charge * b.charge;
    if both == 0 { 0.0 } else { f64::from(both) * PUSH / r }
}

/// The distance at which they touch, and the pull between their protons and
/// neutrons takes over.
pub fn touch(a: &Particle, b: &Particle) -> f64 {
    1.2e-15 * (cbrt(f64::from(a.baryon)) + cbrt(f64::from(b.baryon)))
}

/// Mass that counts when two move about each other.
pub fn reduced(a: &Particle, b: &Particle) -> f64 {
    a.mass * b.mass / (a.mass + b.mass)
}

/// The chance to get through what is left of the hill, for two that turn back at
/// distance `near`, with `spin` = angular momentum times c, in MeV·m: the method
/// of Wentzel, Kramers and Brillouin, summed up in slices.
pub fn through(a: &Particle, b: &Particle, near: f64, spin: f64) -> f64 {
    let (inner, m) = (touch(a, b), reduced(a, b));
    if near <= inner {
        return 1.0;
    }
    let hill = |r: f64| height(a, b, r) + spin * spin / (2.0 * m * r * r);
    let energy = hill(near);
    // Slices that get fine towards the turning point, where a root begins.
    const SLICES: usize = 2000;
    let slice = |i: usize| {
        let s = (i as f64 + 0.5) / SLICES as f64;
        let r = near - (near - inner) * s * s;
        (2.0 * m * (hill(r) - energy).max(0.0)).sqrt() * 2.0 * s
    };
    let sum: f64 = (0..SLICES).map(slice).sum::<f64>() * (near - inner) / SLICES as f64;
    fs_core::math::exp(-2.0 * sum / HBAR_C)
}

/// How hot a gas is in which this is the mean energy of two that meet, in kelvin.
pub fn as_hot_as(energy: f64) -> f64 {
    energy * 1e6 * NATURE.e / (1.5 * NATURE.k_b)
}
