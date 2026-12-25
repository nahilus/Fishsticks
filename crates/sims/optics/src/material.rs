//! What light goes through, and how much slower it is there.

use crate::complex::{Complex, complex};

/// Something clear. Its index comes from Sellmeier's formula, fitted to
/// measurements: n² = 1 + Σ Bλ²/(λ² − C), with λ in vacuum and in micrometres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub name: &'static str,
    terms: &'static [(f64, f64)],
}

/// At 15 °C and one atmosphere. It hardly depends on colour.
pub const AIR: f64 = 1.000_277;

/// Silver in green light, for every colour: Johnson and Christy's measurement
/// at 549 nm. The imaginary part says how quickly light dies out in it.
pub const SILVER: Complex = complex(0.06, 3.586);

/// Things to make blocks and lenses from.
pub const GLASSES: [Material; 4] = [
    // Schott N-BK7
    Material {
        name: "Glass",
        terms: &[
            (1.039_612_12, 0.006_000_698_67),
            (0.231_792_344, 0.020_017_914_4),
            (1.010_469_45, 103.560_653),
        ],
    },
    // At 20 °C, Daimon and Masumura
    Material {
        name: "Water",
        terms: &[
            (0.568_402_756_5, 0.005_101_829_712),
            (0.172_617_739_1, 0.018_211_539_36),
            (0.020_861_895_78, 0.026_207_222_93),
            (0.113_074_868_8, 10.697_927_21),
        ],
    },
    // Schott SF10
    Material {
        name: "Heavy glass",
        terms: &[
            (1.621_539_02, 0.012_224_145_7),
            (0.256_287_842, 0.059_573_677_5),
            (1.644_475_52, 147.468_793),
        ],
    },
    // Peter
    Material { name: "Diamond", terms: &[(0.3306, 0.030_625), (4.3356, 0.011_236)] },
];

impl Material {
    /// Index of refraction for light of this wavelength in vacuum, in metres.
    pub fn index(&self, wave: f64) -> f64 {
        let square = (wave * 1e6) * (wave * 1e6);
        let sum: f64 = self.terms.iter().map(|&(b, c)| b * square / (square - c)).sum();
        (1.0 + sum).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indices_match_the_tables() {
        // At the yellow line of helium, 587.6 nm.
        for (m, n) in GLASSES.iter().zip([1.5168, 1.3334, 1.7283, 2.4175]) {
            let found = m.index(587.6e-9);
            assert!((found - n).abs() < 5e-4, "{}: {found}", m.name);
            assert!(m.index(400e-9) > found && found > m.index(700e-9));
        }
    }
}
