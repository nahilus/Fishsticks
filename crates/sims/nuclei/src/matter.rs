//! What matter does to things that fly through it. Lengths are in metres,
//! energies in MeV.
//!
//! Fast charges push electrons aside and lose energy to them (Bethe, and Berger
//! and Seltzer for electrons), and nuclei turn them a little (Rossi and Greisen).
//! Left out: that dense matter shields itself, and that electrons brake with
//! X-rays, which costs them a tenth more in lead at 2 MeV. Light is lost at one
//! blow or goes on untouched: what is scattered counts as lost.

use crate::particle::{ELECTRON, Particle};
use fs_core::math::{exp, ln};

#[derive(Debug, PartialEq)]
pub struct Stuff {
    pub id: &'static str,
    pub name: &'static str,
    /// Grams in a cubic centimetre.
    pub density: f64,
    /// Protons for each proton or neutron.
    pub z_over_a: f64,
    /// Mean energy that shakes up one of its atoms, in eV.
    pub shake: f64,
    /// Radiation length, in g/cm².
    pub turning: f64,
    /// How fast light fades, in cm²/g, at the energies in `LIGHT`.
    fade: [f64; 20],
    /// Part of slow neutrons (2200 m/s) that a metre swallows, as a rate.
    swallow: f64,
    /// It has so much hydrogen that fast neutrons are slow after a few hits.
    pub slows: bool,
}

/// Energies of light for the tables below, in MeV. From NIST's tables of X-ray
/// mass attenuation coefficients. The two at 0.088 are the edge in lead.
const LIGHT: [f64; 20] = [
    0.01, 0.02, 0.03, 0.05, 0.06, 0.08, 0.088, 0.088_01, 0.1, 0.15, 0.2, 0.3, 0.5, 0.8, 1.0, 1.5, 2.0, 3.0,
    5.0, 10.0,
];

const NONE: [f64; 20] = [0.0; 20];
const IN_AIR: [f64; 20] = [
    5.120, 0.7779, 0.3538, 0.2080, 0.1875, 0.1662, 0.1609, 0.1609, 0.1541, 0.1356, 0.1233, 0.1067, 0.08712,
    0.07074, 0.06358, 0.05175, 0.04447, 0.03581, 0.02751, 0.02045,
];
const IN_WATER: [f64; 20] = [
    5.329, 0.8096, 0.3756, 0.2269, 0.2059, 0.1837, 0.1779, 0.1779, 0.1707, 0.1505, 0.1370, 0.1186, 0.09687,
    0.07865, 0.07072, 0.05754, 0.04942, 0.03969, 0.03031, 0.02219,
];
const IN_ALUMINIUM: [f64; 20] = [
    26.23, 3.441, 1.128, 0.3681, 0.2778, 0.2018, 0.1880, 0.1880, 0.1704, 0.1378, 0.1223, 0.1042, 0.08445,
    0.06841, 0.06146, 0.05006, 0.04324, 0.03541, 0.02836, 0.02318,
];
const IN_LEAD: [f64; 20] = [
    130.6, 86.36, 30.32, 8.041, 5.021, 2.419, 1.910, 7.683, 5.549, 2.014, 0.9985, 0.4031, 0.1614, 0.08870,
    0.07102, 0.05222, 0.04606, 0.04234, 0.04272, 0.04972,
];

const fn stuff(
    id: &'static str,
    name: &'static str,
    numbers: [f64; 5],
    fade: [f64; 20],
    slows: bool,
) -> Stuff {
    let [density, z_over_a, shake, turning, swallow] = numbers;
    Stuff { id, name, density, z_over_a, shake, turning, fade, swallow, slows }
}

pub static VACUUM: Stuff = stuff("vacuum", "Nothing", [0.0, 0.5, 100.0, 1.0, 0.0], NONE, false);
pub static AIR: Stuff = stuff("air", "Air", [1.205e-3, 0.499_19, 85.7, 36.62, 0.0], IN_AIR, false);
pub static WATER: Stuff = stuff("water", "Water", [1.0, 0.555_09, 79.7, 36.08, 2.2], IN_WATER, true);
/// It fades light as water does, which is right to a few parts in a hundred.
pub static PAPER: Stuff = stuff("paper", "Paper", [0.8, 0.530_40, 77.7, 41.8, 1.4], IN_WATER, false);
pub static ALUMINIUM: Stuff =
    stuff("aluminium", "Aluminium", [2.699, 0.481_81, 166.0, 24.01, 1.4], IN_ALUMINIUM, false);
pub static LEAD: Stuff = stuff("lead", "Lead", [11.35, 0.395_75, 823.0, 6.37, 0.56], IN_LEAD, false);
/// Boron carbide, as in the rods of a reactor, thinned out here.
pub static BORON: Stuff = stuff("boron", "Boron", [2.52, 0.470_58, 84.7, 50.13, 70.0], IN_WATER, false);

/// A neutron at room temperature, in m/s.
pub const SLOW: f64 = 2200.0;
/// Bethe's formula says how much a fast charge loses, in MeV cm²/g.
const BETHE: f64 = 0.307_075;

impl Stuff {
    /// Energy lost in a metre, in MeV. `None` once it hardly moves, and there it
    /// stops. The formula fails for the last few millimetres of an alpha particle
    /// in air. There, the loss is taken to stay as high as it was.
    pub fn loss(&self, what: &Particle, kinetic: f64) -> Option<f64> {
        if kinetic < 0.01 {
            return None;
        }
        let m = what.mass;
        // As fast as the electrons in the atoms, or so.
        let least = if m > 2.0 * ELECTRON { 1.1 * self.shake * 1e-6 / (2.0 * ELECTRON) * m } else { 0.0 };
        let kinetic = kinetic.max(least);
        let gamma = 1.0 + kinetic / m;
        let fast = 1.0 - 1.0 / (gamma * gamma);
        let shake = self.shake * 1e-6;
        let bracket = if m < 2.0 * ELECTRON {
            let t = kinetic / m;
            let round = if what.charge < 0 {
                (t * t / 8.0 - (2.0 * t + 1.0) * std::f64::consts::LN_2) / ((t + 1.0) * (t + 1.0)) + 1.0
                    - fast
            } else {
                let u = t + 2.0;
                2.0 * std::f64::consts::LN_2
                    - fast / 12.0 * (23.0 + 14.0 / u + 10.0 / (u * u) + 4.0 / (u * u * u))
            };
            0.5 * (ln(t * t * (t + 2.0) / (2.0 * (shake / m) * (shake / m))) + round)
        } else {
            let part = ELECTRON / m;
            let push = 2.0 * ELECTRON * fast * gamma * gamma;
            let most = push / (1.0 + 2.0 * gamma * part + part * part);
            0.5 * ln(push * most / (shake * shake)) - fast
        };
        let z = f64::from(what.charge);
        let loss = BETHE * z * z * self.z_over_a / fast * bracket.max(0.7);
        Some(100.0 * self.density * loss)
    }

    /// Part of the light that a metre takes, as a rate: in depth x, e^(−μx) is
    /// left.
    pub fn fade(&self, energy: f64) -> f64 {
        let e = energy.clamp(LIGHT[0], LIGHT[19]);
        let i = LIGHT.partition_point(|&x| x < e).clamp(1, 19);
        if self.fade[i] == 0.0 {
            return 0.0;
        }
        // Straight lines on paper with powers of ten both ways.
        let part = ln(e / LIGHT[i - 1]) / ln(LIGHT[i] / LIGHT[i - 1]);
        100.0 * self.density * self.fade[i - 1] * exp(part * ln(self.fade[i] / self.fade[i - 1]))
    }

    /// The same for neutrons at this speed in m/s. Slower ones stay longer near
    /// each nucleus, and are taken more easily.
    pub fn swallow(&self, speed: f64) -> f64 {
        self.swallow * SLOW / speed
    }

    /// How much a metre turns a charge, as the mean square of the angle in the
    /// plane. `pushed` is its momentum times its speed as a part of c, in MeV.
    pub fn bend(&self, charge: i32, pushed: f64) -> f64 {
        let one = 13.6 * f64::from(charge) / pushed;
        one * one * 100.0 * self.density / self.turning
    }
}
