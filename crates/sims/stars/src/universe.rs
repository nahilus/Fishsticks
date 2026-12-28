//! A universe that grows: Friedmann's equation for space that is filled evenly.

use crate::YEAR;
use fs_core::constants::NATURE;

/// Kilometres per second for each million parsecs, in 1/s.
pub const HUBBLE_UNIT: f64 = 1e3 / (1e6 * crate::PARSEC);
/// The speed of growth now, as the Planck satellite found it in 2018.
pub const NOW: f64 = 67.4 * HUBBLE_UNIT;

#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sabotage {
    /// Gravity of matter counts double when it slows the growth.
    Heavy,
}

#[derive(Clone, Debug)]
pub struct Universe {
    /// Matter, dark matter included, and dark energy, as parts of the density
    /// that makes space flat today.
    pub matter: f64,
    pub dark: f64,
    /// Size, with 1 for now, and how fast it changes, in 1/s.
    pub a: f64,
    pub speed: f64,
    /// In seconds since the start, when the size was `FIRST`.
    pub time: f64,
    start: [f64; 2],
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<Sabotage>,
}

/// The size at which it is taken up. Before, light mattered more than matter.
pub const FIRST: f64 = 0.02;

impl Universe {
    /// `matter` and `dark` as parts of today's critical density.
    pub fn new(matter: f64, dark: f64) -> Self {
        let mut u = Self {
            matter,
            dark,
            a: FIRST,
            speed: 0.0,
            time: 0.0,
            start: [0.0; 2],
            #[cfg(feature = "sabotage")]
            sabotage: None,
        };
        u.speed = (NOW * NOW * u.square(FIRST)).max(0.0).sqrt();
        // The time before: a ~ t^(2/3) while matter rules.
        u.time = 2.0 / 3.0 * FIRST / u.speed;
        u.start = [u.a, u.speed];
        u
    }

    /// As it is measured to be: 32 % matter and 68 % dark energy.
    pub fn ours() -> Self {
        Self::new(0.315, 0.685)
    }

    /// (da/dt)² in units of today's, by Friedmann: matter thins out as space
    /// grows, and dark energy does not. The rest is how space is bent.
    pub fn square(&self, a: f64) -> f64 {
        self.matter / a + self.dark * a * a + (1.0 - self.matter - self.dark)
    }

    /// How the growth speeds up or slows down, by the other of Einstein's
    /// equations.
    fn pull(&self, a: f64) -> f64 {
        #[cfg(feature = "sabotage")]
        let more = if self.sabotage == Some(Sabotage::Heavy) { 2.0 } else { 1.0 };
        #[cfg(not(feature = "sabotage"))]
        let more = 1.0;
        NOW * NOW * (self.dark * a - 0.5 * more * self.matter / (a * a))
    }

    /// One step of the fourth order (Runge and Kutta).
    pub fn step(&mut self, dt: f64) {
        // Small universes change fast.
        let parts = (dt * (self.speed.abs() / self.a + NOW) * 60.0).ceil().clamp(1.0, 400.0);
        let h = dt / parts;
        for _ in 0..parts as usize {
            let (a, v) = (self.a, self.speed);
            let k1 = [v, self.pull(a)];
            let k2 = [v + 0.5 * h * k1[1], self.pull(a + 0.5 * h * k1[0])];
            let k3 = [v + 0.5 * h * k2[1], self.pull(a + 0.5 * h * k2[0])];
            let k4 = [v + h * k3[1], self.pull(a + h * k3[0])];
            self.a += h / 6.0 * (k1[0] + 2.0 * k2[0] + 2.0 * k3[0] + k4[0]);
            self.speed += h / 6.0 * (k1[1] + 2.0 * k2[1] + 2.0 * k3[1] + k4[1]);
            self.time += h;
            if self.a < 0.5 * FIRST {
                break;
            }
        }
    }

    /// It has fallen together again.
    pub fn crunched(&self) -> bool {
        self.speed < 0.0 && self.a <= FIRST
    }

    /// Growth in 1/s: how much faster things recede for each metre.
    pub fn hubble(&self) -> f64 {
        self.speed / self.a
    }

    /// How far Friedmann's equation is off, as a part of its largest term.
    pub fn error(&self) -> f64 {
        let says = NOW * NOW * self.square(self.a);
        let first = NOW * NOW * (self.matter / self.a + self.dark * self.a * self.a + 1.0);
        (self.speed * self.speed - says) / first
    }

    /// Distance that light covers from now until space has grown to `until`, as
    /// it is measured at size 1, by adding up c dt/a.
    pub fn reach(&self, from: f64, until: f64) -> f64 {
        let n = 400;
        let step = (until - from) / f64::from(n);
        let one = |i: i32| {
            let a = from + step * (f64::from(i) + 0.5);
            NATURE.c * step / (a * NOW * self.square(a).max(1e-12).sqrt())
        };
        (0..n).map(one).sum()
    }

    /// Follow two crests of light, sent one short time after the other when
    /// space had the size `from`, to someone `far` away. By how much the time
    /// between them has grown when they arrive, and the size of space then.
    pub fn stretched(&self, from: f64, far: f64) -> Option<[f64; 2]> {
        let journey = |start: f64| {
            let mut u =
                Self { a: start, speed: NOW * self.square(start).max(0.0).sqrt(), time: 0.0, ..self.clone() };
            let mut gone = 0.0;
            for _ in 0..200_000 {
                let dt = 2e-4 * u.a / u.speed.abs().max(NOW * u.a);
                let (a, t) = (u.a, u.time);
                u.step(dt);
                let part = NATURE.c * dt * 0.5 * (1.0 / a + 1.0 / u.a);
                if gone + part >= far {
                    let share = (far - gone) / part;
                    return Some([t + share * dt, a + (u.a - a) * share]);
                }
                gone += part;
                if u.a <= 0.0 {
                    return None;
                }
            }
            None
        };
        // The second crest leaves a million years later, which is short here.
        let gap = 1e6 * YEAR;
        let mut later =
            Self { a: from, speed: NOW * self.square(from).max(0.0).sqrt(), time: 0.0, ..self.clone() };
        later.step(gap);
        let (first, second) = (journey(from)?, journey(later.a)?);
        Some([(second[0] + gap - first[0]) / gap, first[1]])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ours_is_as_old_as_it_should_be() {
        let mut u = Universe::ours();
        while u.a < 1.0 {
            u.step(1e7 * YEAR);
        }
        let age = u.time / YEAR / 1e9;
        // Planck 2018: 13.8 thousand million years.
        assert!((age - 13.8).abs() < 0.03, "{age} {}", u.error());
        assert!(u.error().abs() < 1e-6);
        assert!((u.hubble() / NOW - 1.0).abs() < 1e-3);
    }

    #[test]
    fn light_is_stretched_as_space_is() {
        let u = Universe::ours();
        let far = u.reach(0.4, 1.0);
        let [longer, a] = u.stretched(0.4, far).unwrap();
        assert!((a - 1.0).abs() < 1e-3 && (longer * 0.4 / a - 1.0).abs() < 2e-3, "{longer} {a}");
    }
}
