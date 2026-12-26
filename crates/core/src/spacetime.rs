//! The only place that turns momentum into velocity, or one observer's
//! measurements into another's. See docs/engine/spacetime.md.

use crate::math::V3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Spacetime {
    Galilean,
    Minkowski { c: f64 },
}

/// Something that happened, somewhere, at some time, for one observer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub t: f64,
    pub r: V3,
}

impl Spacetime {
    /// γ = √(1 + (p/mc)²). A massless particle has no γ, so this is infinite.
    pub fn gamma(&self, p: V3, m: f64) -> f64 {
        match *self {
            Self::Galilean => 1.0,
            Self::Minkowski { c } => (1.0 + (p / (m * c)).length_squared()).sqrt(),
        }
    }

    pub fn velocity(&self, p: V3, m: f64) -> V3 {
        match *self {
            Self::Galilean => p / m,
            Self::Minkowski { c } if m == 0.0 => p.normalize_or_zero() * c,
            Self::Minkowski { .. } => p / (m * self.gamma(p, m)),
        }
    }

    pub fn momentum(&self, u: V3, m: f64) -> V3 {
        match *self {
            Self::Galilean => u * m,
            Self::Minkowski { c } => u * (m * gamma_of_speed(u, c)),
        }
    }

    /// K = p²/(m(γ + 1)). Equal to (γ − 1)mc², but keeps its digits when slow.
    pub fn kinetic(&self, p: V3, m: f64) -> f64 {
        match *self {
            Self::Minkowski { c } if m == 0.0 => p.length() * c,
            _ => p.length_squared() / (m * (self.gamma(p, m) + 1.0)),
        }
    }

    /// K(p₁) − K(p₀) without subtracting two large numbers. Without this the
    /// recoil of Earth, seen from a moving car, would vanish in rounding.
    pub fn kinetic_change(&self, p0: V3, p1: V3, m: f64) -> f64 {
        if m == 0.0 {
            return self.kinetic(p1, m) - self.kinetic(p0, m);
        }
        (p1 - p0).dot(p1 + p0) / (m * (self.gamma(p0, m) + self.gamma(p1, m)))
    }

    /// Rest energy plus kinetic energy. Galilean rest energy has no meaning.
    pub fn energy(&self, p: V3, m: f64) -> f64 {
        match *self {
            Self::Galilean => self.kinetic(p, m),
            Self::Minkowski { c } => {
                let (pc, e0) = (p.length() * c, m * c * c);
                (pc * pc + e0 * e0).sqrt()
            }
        }
    }

    /// What a body counts for in a centre of mass: m, or E/c² in Minkowski
    /// spacetime. Total momentum divided by the total of these is the velocity
    /// of the centre.
    pub fn energy_weight(&self, p: V3, m: f64) -> f64 {
        match *self {
            Self::Galilean => m,
            Self::Minkowski { c } => self.energy(p, m) / (c * c),
        }
    }

    /// An impulse and the work done with it, as measured by an observer moving
    /// at `v`. In Minkowski spacetime the two mix, as energy and momentum do.
    pub fn relative_push(&self, impulse: V3, work: f64, v: V3) -> (V3, f64) {
        match *self {
            Self::Galilean => (impulse, work - v.dot(impulse)),
            Self::Minkowski { c } => {
                let v2 = v.length_squared();
                if v2 == 0.0 {
                    return (impulse, work);
                }
                let g = gamma_of_speed(v, c);
                let along = (g - 1.0) * impulse.dot(v) / v2 - g * work / (c * c);
                (impulse + v * along, g * (work - v.dot(impulse)))
            }
        }
    }

    /// dτ/dt, how fast a clock on the body runs.
    pub fn clock_rate(&self, p: V3, m: f64) -> f64 {
        match self {
            Self::Minkowski { .. } if m == 0.0 => 0.0,
            _ => 1.0 / self.gamma(p, m),
        }
    }

    /// Acceleration caused by a force: a = (F − u(u·F)/c²)/(γm).
    pub fn acceleration(&self, p: V3, m: f64, force: V3) -> V3 {
        match *self {
            Self::Galilean => force / m,
            Self::Minkowski { c } => {
                let u = self.velocity(p, m);
                (force - u * (u.dot(force) / (c * c))) / (self.gamma(p, m) * m)
            }
        }
    }

    /// The velocity of something moving at `u`, as measured by an observer
    /// moving at `v`. Eq. 4.30, or Eq. 38.16 and 38.17.
    pub fn relative_velocity(&self, u: V3, v: V3) -> V3 {
        match *self {
            Self::Galilean => u - v,
            Self::Minkowski { c } => {
                let v2 = v.length_squared();
                if v2 == 0.0 {
                    return u;
                }
                let root = (1.0 - v2 / (c * c)).sqrt();
                let along = v * (u.dot(v) / v2);
                let across = u - along;
                (along - v + across * root) / (1.0 - u.dot(v) / (c * c))
            }
        }
    }

    /// Momentum as measured by an observer moving at `v`.
    pub fn relative_momentum(&self, p: V3, m: f64, v: V3) -> V3 {
        match *self {
            Self::Galilean => p - v * m,
            Self::Minkowski { c } => {
                let v2 = v.length_squared();
                if v2 == 0.0 {
                    return p;
                }
                let g = gamma_of_speed(v, c);
                let e = self.energy(p, m);
                p + v * ((g - 1.0) * p.dot(v) / v2 - g * e / (c * c))
            }
        }
    }

    /// Electric and magnetic fields as measured by an observer moving at `v`.
    /// In Galilean spacetime this is the slow-motion limit, in which B is the
    /// same for everyone.
    pub fn relative_fields(&self, e: V3, b: V3, v: V3) -> (V3, V3) {
        match *self {
            Self::Galilean => (e + v.cross(b), b),
            Self::Minkowski { c } => {
                let v2 = v.length_squared();
                if v2 == 0.0 {
                    return (e, b);
                }
                let g = gamma_of_speed(v, c);
                let along = |f: V3| v * ((g - 1.0) * f.dot(v) / v2);
                ((e + v.cross(b)) * g - along(e), (b - v.cross(e) / (c * c)) * g - along(b))
            }
        }
    }

    /// An event's coordinates for an observer moving at `v` who shares the
    /// origin event. Lorentz transformation, Eq. 38.11.
    pub fn change_observer(&self, event: Event, v: V3) -> Event {
        match *self {
            Self::Galilean => Event { t: event.t, r: event.r - v * event.t },
            Self::Minkowski { c } => {
                let v2 = v.length_squared();
                if v2 == 0.0 {
                    return event;
                }
                let g = gamma_of_speed(v, c);
                Event {
                    t: g * (event.t - event.r.dot(v) / (c * c)),
                    r: event.r + v * ((g - 1.0) * event.r.dot(v) / v2 - g * event.t),
                }
            }
        }
    }

    /// Size of what Galilean spacetime leaves out, ½(u/c)².
    pub fn neglected(&self, speed: f64, c: f64) -> f64 {
        match self {
            Self::Galilean => 0.5 * (speed / c) * (speed / c),
            Self::Minkowski { .. } => 0.0,
        }
    }
}

pub fn gamma_of_speed(u: V3, c: f64) -> f64 {
    1.0 / (1.0 - u.length_squared() / (c * c)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::NATURE;
    use crate::v3;

    const M: Spacetime = Spacetime::Minkowski { c: NATURE.c };

    #[test]
    fn slow_kinetic_energy_keeps_its_digits() {
        let k = M.kinetic(M.momentum(v3(1.0, 0.0, 0.0), 1.0), 1.0);
        assert!((k - 0.5).abs() < 1e-15);
    }

    #[test]
    fn kinetic_change_matches_the_difference() {
        let (a, b) = (v3(3e8, 1e8, 0.0), v3(-1e8, 5e8, 0.0));
        let direct = M.kinetic(b, 1.0) - M.kinetic(a, 1.0);
        assert!((M.kinetic_change(a, b, 1.0) / direct - 1.0).abs() < 1e-14);
    }

    #[test]
    fn momentum_and_velocity_undo_each_other() {
        let u = v3(0.6 * NATURE.c, -0.3 * NATURE.c, 0.0);
        assert!((M.velocity(M.momentum(u, 2.0), 2.0) - u).length() < 1e-6);
    }
}
