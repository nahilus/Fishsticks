//! Vectors, sums that do not lose small terms, and functions that give the
//! same bits on every machine.

use serde::{Deserialize, Serialize};

pub type V3 = glam::DVec3;

pub const fn v3(x: f64, y: f64, z: f64) -> V3 {
    V3::new(x, y, z)
}

pub use libm::{acos, asin, atan, atan2, cbrt, cos, exp, expm1, log as ln, log1p, pow, sin, tan};
pub use std::f64::consts::{PI, TAU};

/// The power of ten just below `x`, for labels and grids.
pub fn log10_floor(x: f64) -> i32 {
    let n = libm::floor(libm::log10(x)) as i32;
    if pow(10.0, f64::from(n + 1)) <= x { n + 1 } else { n }
}

/// Turn a vector about the z axis.
pub fn turn(v: V3, angle: f64) -> V3 {
    if angle == 0.0 {
        return v;
    }
    let (s, c) = (sin(angle), cos(angle));
    v3(c * v.x - s * v.y, s * v.x + c * v.y, v.z)
}

/// ω × r for a rotation ω about the z axis.
pub fn spin_cross(omega: f64, r: V3) -> V3 {
    v3(-omega * r.y, omega * r.x, 0.0)
}

/// The z component of a × b.
pub fn cross_z(a: V3, b: V3) -> f64 {
    a.x * b.y - a.y * b.x
}

/// A running total that remembers what rounding dropped (Neumaier's method).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sum {
    total: f64,
    lost: f64,
}

impl Sum {
    pub fn add(&mut self, x: f64) {
        let t = self.total + x;
        self.lost += if self.total.abs() >= x.abs() { (self.total - t) + x } else { (x - t) + self.total };
        self.total = t;
    }

    pub fn get(&self) -> f64 {
        self.total + self.lost
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VecSum {
    x: Sum,
    y: Sum,
    z: Sum,
}

impl VecSum {
    pub fn add(&mut self, v: V3) {
        self.x.add(v.x);
        self.y.add(v.y);
        self.z.add(v.z);
    }

    pub fn get(&self) -> V3 {
        v3(self.x.get(), self.y.get(), self.z.get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sum_keeps_small_terms() {
        let mut s = Sum::default();
        s.add(1e20);
        s.add(1.0);
        s.add(-1e20);
        assert_eq!(s.get(), 1.0);
    }
}
