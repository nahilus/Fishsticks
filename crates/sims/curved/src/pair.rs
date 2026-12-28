//! Two heavy things that circle each other, and the waves of gravity they send.
//!
//! An approximation with a name: Newton's circles, which shrink by the energy
//! that Einstein's formula for weak waves carries off (Peters, 1964). It is good
//! while they move well below the speed of light. From the last steady orbit on
//! they fall together, and the hole they make rings and falls silent: its pitch
//! and how fast it fades are Berti, Cardoso and Will's fits (2006) for a hole
//! with 0.69 of the most spin.

use fs_core::constants::NATURE;
use fs_core::math::{PI, cos, exp, pow, sin};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    pub mass: [f64; 2],
    /// Metres between their middles.
    pub apart: f64,
    /// How far round they are, in radians.
    pub angle: f64,
    /// Seconds since they became one.
    pub one: Option<f64>,
    /// Joules that the waves carried off, added up step by step.
    pub sent: f64,
}

impl Pair {
    pub fn new(mass: [f64; 2], apart: f64) -> Self {
        Self { mass, apart, angle: 0.0, one: None, sent: 0.0 }
    }

    pub fn all(&self) -> f64 {
        self.mass[0] + self.mass[1]
    }

    /// GM/c², in metres.
    fn size(&self) -> f64 {
        NATURE.g * self.all() / (NATURE.c * NATURE.c)
    }

    /// m₁m₂/M².
    fn share(&self) -> f64 {
        self.mass[0] * self.mass[1] / (self.all() * self.all())
    }

    /// Radians a second.
    pub fn turning(&self) -> f64 {
        (NATURE.g * self.all() / (self.apart * self.apart * self.apart)).sqrt()
    }

    /// Of each, in parts of c, as they circle their common middle.
    pub fn speeds(&self) -> [f64; 2] {
        let v = self.turning() * self.apart / NATURE.c;
        [v * self.mass[1] / self.all(), v * self.mass[0] / self.all()]
    }

    /// Waves in a second. The picture repeats twice in each round.
    pub fn pitch(&self) -> f64 {
        if self.one.is_some() { self.ringing().0 } else { self.turning() / PI }
    }

    /// Pitch of the hole they make, and the seconds in which its ringing falls to
    /// a third.
    pub fn ringing(&self) -> (f64, f64) {
        let left = 1.0 - 0.69;
        let speed = 1.525_1 - 1.156_8 * pow(left, 0.129_2);
        let good = 0.700_0 + 1.418_7 * pow(left, -0.499_0);
        let pitch = speed * NATURE.c / self.size() / (2.0 * PI);
        (pitch, good / (PI * pitch))
    }

    /// Kinetic energy and that of their pull, −Gm₁m₂/2a in all.
    pub fn energy(&self) -> f64 {
        -NATURE.g * self.mass[0] * self.mass[1] / (2.0 * self.apart)
    }

    /// Watts that the waves carry off: 32/5 · G⁴m₁²m₂²M/c⁵a⁵.
    pub fn power(&self) -> f64 {
        let x = self.size() / self.apart;
        let five = pow(NATURE.c, 5.0) / NATURE.g;
        6.4 * five * self.share() * self.share() * x * x * x * x * x
    }

    /// Seconds until they are one, as Peters' formula has it.
    pub fn left(&self) -> f64 {
        let x = self.apart / self.size();
        5.0 / 256.0 * self.size() / NATURE.c * x * x * x * x / self.share()
    }

    /// The last steady orbit, 6GM/c².
    pub fn last(&self) -> f64 {
        6.0 * self.size()
    }

    /// Greatest stretch, as a part of all lengths, of the wave seen from right
    /// above at a distance `far`.
    pub fn stretch(&self, far: f64) -> f64 {
        let near = 4.0 * self.share() * self.size() * self.size() / (self.apart * far);
        self.one.map_or(near, |t| near * exp(-t / self.ringing().1))
    }

    /// That stretch now, along x. It is a squeeze along y at the same moment.
    pub fn wave(&self, far: f64) -> f64 {
        self.stretch(far) * cos(2.0 * self.angle)
    }

    /// da/dt from the power, by the chain rule.
    fn shrinks(&self, apart: f64) -> f64 {
        let at = Self { apart, ..*self };
        -at.power() * apart / -at.energy()
    }

    pub fn advance(&mut self, dt: f64) {
        let mut left = dt;
        while left > 0.0 {
            if let Some(t) = &mut self.one {
                *t += left;
                self.angle += PI * self.ringing().0 * left;
                return;
            }
            // Small beside a round, and beside the time that is left.
            let h = left.min(0.02 / self.turning()).min(0.02 * self.left());
            let before = *self;
            let a = self.shrinks(self.apart);
            let b = self.shrinks(self.apart + 0.5 * h * a);
            let c = self.shrinks(self.apart + 0.5 * h * b);
            let d = self.shrinks(self.apart + h * c);
            self.apart += h / 6.0 * (a + 2.0 * b + 2.0 * c + d);
            let middle = Self { apart: before.apart + 0.5 * h * b, ..before };
            self.angle += h / 6.0 * (before.turning() + 4.0 * middle.turning() + self.turning());
            self.sent += h / 6.0 * (before.power() + 4.0 * middle.power() + self.power());
            left -= h;
            if self.apart <= 0.5 * self.last() {
                // They touch.
                self.one = Some(0.0);
            }
        }
    }

    /// Where the two are, from their common middle.
    pub fn places(&self) -> [[f64; 2]; 2] {
        let (c, s) = (cos(self.angle), sin(self.angle));
        let part = [self.mass[1] / self.all(), -self.mass[0] / self.all()];
        part.map(|k| [k * self.apart * c, k * self.apart * s])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_core::constants::SUN_MASS;

    #[test]
    fn the_first_one_ever_heard() {
        // GW150914: 36 and 29 Suns, 410 Mpc away. Heard for 0.2 s from 35 Hz,
        // loudest near 150 Hz, with a stretch of 1.0 × 10⁻²¹.
        let mut p = Pair::new([36.0 * SUN_MASS, 29.0 * SUN_MASS], 1e6);
        while p.pitch() < 35.0 {
            p.advance(1e-3);
        }
        assert!((p.left() - 0.2).abs() < 0.05, "{}", p.left());
        while p.pitch() < 150.0 {
            p.advance(1e-4);
        }
        let h = p.stretch(410.0 * 3.086e22);
        assert!(h > 0.9e-21 && h < 2.2e-21, "{h}");
        // The hole after it rang at about 250 Hz for 4 ms.
        let (pitch, fades) = p.ringing();
        assert!((pitch - 260.0).abs() < 25.0 && (fades - 0.004).abs() < 0.001, "{pitch} {fades}");
    }
}
