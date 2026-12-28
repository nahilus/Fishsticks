//! Numbers that know their own slopes. A spacetime is written once, as a
//! formula, and its slopes in every direction follow without a second formula
//! that could disagree with it.

use std::ops::{Add, Mul, Neg, Sub};

/// What the formulas of a spacetime are written in.
pub trait Num:
    Copy + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Neg<Output = Self>
{
    fn of(x: f64) -> Self;
    fn value(self) -> f64;
    fn sqrt(self) -> Self;
    fn over(self) -> Self;
    fn sin(self) -> Self;

    fn times(self, k: f64) -> Self {
        self * Self::of(k)
    }
    fn square(self) -> Self {
        self * self
    }
}

impl Num for f64 {
    fn of(x: f64) -> Self {
        x
    }
    fn value(self) -> f64 {
        self
    }
    fn sqrt(self) -> Self {
        f64::sqrt(self)
    }
    fn over(self) -> Self {
        1.0 / self
    }
    fn sin(self) -> Self {
        fs_core::math::sin(self)
    }
}

/// A value and its slopes: four for where, and four for the momentum.
#[derive(Clone, Copy, Debug)]
pub struct Dual {
    pub v: f64,
    pub d: [f64; 8],
}

impl Dual {
    /// The `i`th of the eight things that everything is a function of.
    pub fn input(v: f64, i: usize) -> Self {
        let mut d = [0.0; 8];
        d[i] = 1.0;
        Self { v, d }
    }

    fn with(self, v: f64, slope: f64) -> Self {
        Self { v, d: self.d.map(|x| x * slope) }
    }
}

fn both(a: &[f64; 8], b: &[f64; 8], f: impl Fn(f64, f64) -> f64) -> [f64; 8] {
    std::array::from_fn(|i| f(a[i], b[i]))
}

impl Add for Dual {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self { v: self.v + o.v, d: both(&self.d, &o.d, |a, b| a + b) }
    }
}

impl Sub for Dual {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self { v: self.v - o.v, d: both(&self.d, &o.d, |a, b| a - b) }
    }
}

impl Mul for Dual {
    type Output = Self;
    // The product rule has a sum in it.
    #[allow(clippy::suspicious_arithmetic_impl)]
    fn mul(self, o: Self) -> Self {
        Self { v: self.v * o.v, d: both(&self.d, &o.d, |a, b| a * o.v + self.v * b) }
    }
}

impl Neg for Dual {
    type Output = Self;
    fn neg(self) -> Self {
        self.with(-self.v, -1.0)
    }
}

impl Num for Dual {
    fn of(v: f64) -> Self {
        Self { v, d: [0.0; 8] }
    }
    fn value(self) -> f64 {
        self.v
    }
    fn sqrt(self) -> Self {
        let root = self.v.sqrt();
        self.with(root, 0.5 / root)
    }
    fn over(self) -> Self {
        let one = 1.0 / self.v;
        self.with(one, -one * one)
    }
    fn sin(self) -> Self {
        self.with(fs_core::math::sin(self.v), fs_core::math::cos(self.v))
    }
    fn times(self, k: f64) -> Self {
        self.with(self.v * k, k)
    }
}
