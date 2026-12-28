//! Constants of nature in SI units. A scene may change them; the scene then
//! carries its own copy and shows it. See docs/engine/state.md.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Constants {
    /// Speed of light, exact by definition.
    pub c: f64,
    /// Gravitational constant, measured to about 2 parts in 100 000.
    pub g: f64,
    /// Planck's constant, exact by definition.
    pub h: f64,
    /// Elementary charge, exact by definition.
    pub e: f64,
    /// Boltzmann's constant, exact by definition.
    pub k_b: f64,
}

pub const NATURE: Constants = Constants {
    c: 299_792_458.0,
    g: 6.674_30e-11,
    h: 6.626_070_15e-34,
    e: 1.602_176_634e-19,
    k_b: 1.380_649e-23,
};

impl Default for Constants {
    fn default() -> Self {
        NATURE
    }
}

/// ε₀, measured to about 2 parts in 10¹⁰ (CODATA 2022).
pub const EPSILON: f64 = 8.854_187_818_8e-12;

pub const EARTH_MASS: f64 = 5.972_2e24;
/// Mean radius.
pub const EARTH_RADIUS: f64 = 6.371_0e6;
/// Turning rate relative to the stars, in radians per second.
pub const EARTH_SPIN: f64 = 7.292_115e-5;
/// Rest mass of an electron, CODATA 2022.
pub const ELECTRON_MASS: f64 = 9.109_383_713_9e-31;
/// Rest mass of a proton, CODATA 2022.
pub const PROTON_MASS: f64 = 1.672_621_925_95e-27;
/// Vacuum permittivity, CODATA 2022.
pub const EPSILON_0: f64 = 8.854_187_818_8e-12;
/// An electronvolt, in joules.
pub const EV: f64 = NATURE.e;
/// The mass of the Sun.
pub const SUN_MASS: f64 = 1.988_4e30;
