//! The Sun, the Earth and the Moon, as seen from the Earth: phases, eclipses,
//! seasons and tides. The Moon goes round on a circle here, at its mean distance.

use crate::{AU, SUN_RADIUS};
use fs_core::constants::{EARTH_MASS, EARTH_RADIUS, NATURE, SUN_MASS};
use fs_core::math::{PI, TAU, acos, asin, cos, sin, tan};
use fs_core::{V3, v3};

pub const MOON_FAR: f64 = 3.844e8;
pub const MOON_RADIUS: f64 = 1.7374e6;
pub const MOON_MASS: f64 = 7.342e22;
/// The Moon's path leans on that of the Earth by 5.1°.
pub const LEAN: f64 = 5.145 * PI / 180.0;
/// And the Earth's axis by 23.4°.
pub const TILT: f64 = 23.44 * PI / 180.0;
pub const DAY: f64 = 86_400.0;
/// From one new moon to the next, and once round against the stars.
pub const MONTH: f64 = 29.530_59 * DAY;
pub const TURN: f64 = 27.321_66 * DAY;

/// The Moon round the Earth. The Sun is far away along x.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    /// How far it has gone round since new moon, in radians.
    pub angle: f64,
    /// Where its path crosses that of the Earth, from the line to the Sun.
    pub node: f64,
    pub lean: f64,
}

/// What the Sun, Earth and Moon do to each other's light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Eclipse {
    None,
    /// The Moon's shadow falls on the Earth. How much of the Sun's width it
    /// hides at best, and how far from the middle of the Earth's disc.
    Sun {
        covers: f64,
        off: f64,
    },
    /// The Earth's shadow falls on the Moon. How much of the Moon's width is in
    /// full shadow.
    Moon {
        inside: f64,
    },
}

impl Near {
    pub fn new(angle: f64, node: f64) -> Self {
        Self { angle, node, lean: LEAN }
    }

    /// Where the Moon is, from the Earth, in metres.
    pub fn moon(&self) -> V3 {
        let along = self.angle - self.node;
        let flat = v3(cos(along), sin(along) * cos(self.lean), sin(along) * sin(self.lean));
        fs_core::math::turn(flat, self.node) * MOON_FAR
    }

    pub fn sun(&self) -> V3 {
        V3::X * AU
    }

    /// Part of the Moon's disc that is lit, as seen from the Earth: found by
    /// looking at the ground all over the side that faces us.
    pub fn lit(&self) -> f64 {
        let moon = self.moon();
        let to_us = -moon.normalize();
        let to_sun = (self.sun() - moon).normalize();
        let side = to_us.cross(to_sun).normalize_or(V3::Z);
        let up = side.cross(to_us);
        const N: i32 = 400;
        // Rows across the disc, along the line from horn to horn: all of them
        // are lit by the same part, so one row in the middle is enough.
        let lit = |i: i32| {
            let x = -1.0 + 2.0 * (f64::from(i) + 0.5) / f64::from(N);
            (up * x + to_us * (1.0 - x * x).sqrt()).dot(to_sun) > 0.0
        };
        f64::from((0..N).filter(|&i| lit(i)).count() as u32) / f64::from(N)
    }

    /// Angle between the Sun and the Moon in the sky.
    pub fn apart(&self) -> f64 {
        acos(self.moon().normalize().dot(self.sun().normalize()).clamp(-1.0, 1.0))
    }

    pub fn eclipse(&self) -> Eclipse {
        let (moon, sun) = (self.moon(), self.sun());
        let way = sun.normalize();
        let along = moon.dot(way);
        let off = (moon - way * along).length();
        if along > 0.0 {
            // From the nearest place on the Earth, how far apart they look.
            let far = AU - along;
            let miss = (off * AU / far - EARTH_RADIUS).max(0.0);
            let (s, m) = (SUN_RADIUS / AU, MOON_RADIUS / MOON_FAR);
            let between = miss / along;
            let covers = ((s + m - between) / (2.0 * s)).clamp(0.0, 1.0);
            if covers > 0.0 {
                return Eclipse::Sun { covers, off: off * AU / far / EARTH_RADIUS };
            }
        } else {
            // The full shadow gets narrower behind the Earth.
            let wide = EARTH_RADIUS + along * (SUN_RADIUS - EARTH_RADIUS) / AU;
            let inside = ((wide + MOON_RADIUS - off) / (2.0 * MOON_RADIUS)).clamp(0.0, 1.0);
            if inside > 0.0 {
                return Eclipse::Moon { inside };
            }
        }
        Eclipse::None
    }
}

/// How high the Sun stands over the horizon, for a latitude, a day of the year as
/// an angle from the March equinox, and an hour angle from noon.
pub fn height(latitude: f64, season: f64, hour: f64, tilt: f64) -> f64 {
    // The axis leans away from the Sun in December. The Earth goes round.
    let axis = v3(sin(tilt), 0.0, cos(tilt));
    let to_sun = v3(sin(season), -cos(season), 0.0);
    // A place on the globe, from the one where the Sun stands highest.
    let noon = (to_sun - axis * to_sun.dot(axis)).normalize_or(V3::X);
    let east = axis.cross(noon);
    let here = axis * sin(latitude) + (noon * cos(hour) + east * sin(hour)) * cos(latitude);
    asin(here.dot(to_sun).clamp(-1.0, 1.0))
}

/// Latitude over which the Sun stands straight at noon.
pub fn overhead(season: f64, tilt: f64) -> f64 {
    asin(sin(tilt) * sin(season))
}

/// Hours between sunrise and sunset, by watching the Sun for a day.
pub fn daylight(latitude: f64, season: f64, tilt: f64) -> f64 {
    const N: i32 = 1440;
    let up = |i: &i32| height(latitude, season, TAU * f64::from(*i) / f64::from(N), tilt) > 0.0;
    24.0 * (0..N).filter(up).count() as f64 / f64::from(N)
}

/// The same from the formula cos h = −tan φ tan δ.
pub fn daylight_formula(latitude: f64, season: f64, tilt: f64) -> f64 {
    let x = -tan(latitude) * tan(overhead(season, tilt));
    24.0 / PI * acos(x.clamp(-1.0, 1.0))
}

/// How much energy the Sun brings to each square metre of ground in a day, in
/// J, if no air were in the way.
pub fn warmth(latitude: f64, season: f64, tilt: f64) -> f64 {
    const N: i32 = 288;
    let at = |i: i32| sin(height(latitude, season, TAU * f64::from(i) / f64::from(N), tilt)).max(0.0);
    let from_sun = crate::SUN_POWER / (4.0 * PI * AU * AU);
    from_sun * DAY * (0..N).map(at).sum::<f64>() / f64::from(N)
}

/// What the pull of something far away does to the sea at `r` from the middle
/// of the Earth: its pull there, less that on the whole Earth.
pub fn tide(mass: f64, far: V3, r: V3) -> V3 {
    let gm = NATURE.g * mass;
    let to = far - r;
    to * (gm / cube(to.length())) - far * (gm / cube(far.length()))
}

fn cube(x: f64) -> f64 {
    x * x * x
}

/// Height of a sea that covers the Earth and has time to settle, above its mean.
/// `at` is the angle from below the Moon, and `sun` that of the Sun, both along
/// the equator.
pub fn sea(at: f64, sun: f64, moon_far: f64, with_sun: bool) -> f64 {
    let one = |mass: f64, far: f64, angle: f64| {
        let c = cos(at - angle);
        let r = EARTH_RADIUS;
        mass / EARTH_MASS * r * r * r * r / (far * far * far) * (1.5 * c * c - 0.5)
    };
    one(MOON_MASS, moon_far, 0.0) + if with_sun { one(SUN_MASS, AU, sun) } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sky_is_as_known() {
        let deg = PI / 180.0;
        // Singapore has 12 hours of day all year, London 8 in December.
        assert!((daylight(1.35 * deg, 1.5 * PI, TILT) - 12.0).abs() < 0.1);
        assert!((daylight(51.5 * deg, 1.5 * PI, TILT) - 7.7).abs() < 0.2);
        assert!((daylight(70.0 * deg, 0.5 * PI, TILT) - 24.0).abs() < 1e-9);
        for (lat, s) in [(0.2, 1.0), (-0.7, 2.5), (0.9, 4.0)] {
            assert!((daylight(lat, s, TILT) - daylight_formula(lat, s, TILT)).abs() < 0.03);
            assert!((height(lat, s, 0.0, TILT) - (PI / 2.0 - (lat - overhead(s, TILT)).abs())).abs() < 1e-9);
        }
        // Tides: 36 cm from the Moon and 16 cm from the Sun, below them.
        assert!((sea(0.0, 0.0, MOON_FAR, false) - 0.358).abs() < 0.01);
        let sun = sea(0.0, 0.0, MOON_FAR, true) - sea(0.0, 0.0, MOON_FAR, false);
        assert!((sun - 0.164).abs() < 0.01);
    }

    #[test]
    fn eclipses_need_all_three_in_line() {
        assert!(matches!(Near::new(0.0, 0.0).eclipse(), Eclipse::Sun { covers, .. } if covers > 0.9));
        assert!(matches!(Near::new(PI, 0.0).eclipse(), Eclipse::Moon { inside } if inside == 1.0));
        // Most months the Moon passes above or below.
        assert_eq!(Near::new(0.0, PI / 2.0).eclipse(), Eclipse::None);
        assert_eq!(Near::new(PI, PI / 2.0).eclipse(), Eclipse::None);
        assert!((Near::new(PI / 2.0, 0.0).lit() - 0.5).abs() < 0.01);
    }
}
