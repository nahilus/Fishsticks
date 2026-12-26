//! Numbers with a size and a phase.

use crate::math::{cos, sin};
use std::ops::{Add, Div, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

pub const fn complex(re: f64, im: f64) -> Complex {
    Complex { re, im }
}

impl Complex {
    pub const ONE: Self = complex(1.0, 0.0);

    pub const I: Self = complex(0.0, 1.0);

    /// e^(i·phase)
    pub fn turned(phase: f64) -> Self {
        complex(cos(phase), sin(phase))
    }

    pub fn conj(self) -> Self {
        complex(self.re, -self.im)
    }

    /// The square of its size.
    pub fn square(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    /// The root that grows no wave from nothing: its imaginary part is not
    /// below zero.
    pub fn sqrt(self) -> Self {
        let size = self.square().sqrt();
        let re = ((size + self.re) / 2.0).max(0.0).sqrt();
        let im = ((size - self.re) / 2.0).max(0.0).sqrt();
        complex(if self.im < 0.0 { -re } else { re }, im)
    }
}

impl From<f64> for Complex {
    fn from(re: f64) -> Self {
        complex(re, 0.0)
    }
}

impl Add for Complex {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        complex(self.re + o.re, self.im + o.im)
    }
}

impl Sub for Complex {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        complex(self.re - o.re, self.im - o.im)
    }
}

impl Mul for Complex {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        complex(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}

impl Mul<f64> for Complex {
    type Output = Self;
    fn mul(self, k: f64) -> Self {
        complex(self.re * k, self.im * k)
    }
}

impl Div for Complex {
    type Output = Self;
    fn div(self, o: Self) -> Self {
        (self * o.conj()) * (1.0 / o.square())
    }
}
