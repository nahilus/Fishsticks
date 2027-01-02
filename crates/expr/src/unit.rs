//! Units. Powers of ten are kept apart, so that 7 cm is the same number as
//! 0.07 m to the last bit.

use fs_core::constants::NATURE;
use fs_core::math::PI;
use std::fmt;

/// Powers of metre, kilogram, second, ampere, kelvin and mole.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Dim(pub [i8; 6]);

const BASE: [&str; 6] = ["m", "kg", "s", "A", "K", "mol"];

/// Combinations shown under their usual name. The first match wins.
const NAMED: &[(&str, Dim)] = &[
    ("", Dim::NONE),
    ("m/s", Dim([1, 0, -1, 0, 0, 0])),
    ("m/s^2", Dim([1, 0, -2, 0, 0, 0])),
    ("N", Dim([1, 1, -2, 0, 0, 0])),
    ("J", Dim([2, 1, -2, 0, 0, 0])),
    ("W", Dim([2, 1, -3, 0, 0, 0])),
    ("Pa", Dim([-1, 1, -2, 0, 0, 0])),
    ("kg m/s", Dim([1, 1, -1, 0, 0, 0])),
    ("kg m^2/s", Dim([2, 1, -1, 0, 0, 0])),
    ("N/m", Dim([0, 1, -2, 0, 0, 0])),
    ("C", Dim([0, 0, 1, 1, 0, 0])),
    ("V", Dim([2, 1, -3, -1, 0, 0])),
    ("V/m", Dim([1, 1, -3, -1, 0, 0])),
    ("T", Dim([0, 1, -2, -1, 0, 0])),
];

impl Dim {
    pub const NONE: Dim = Dim([0; 6]);

    pub fn is_none(self) -> bool {
        self == Self::NONE
    }

    /// `None` if a power grows past what can be stored.
    pub fn times(self, other: Dim, power: i32) -> Option<Dim> {
        let mut out = self;
        for (a, b) in out.0.iter_mut().zip(other.0) {
            let sum = i32::from(b).checked_mul(power)?.checked_add(i32::from(*a))?;
            *a = i8::try_from(sum).ok()?;
        }
        Some(out)
    }

    /// Raise to any power that leaves whole numbers.
    pub fn power(self, n: f64) -> Option<Dim> {
        let mut out = self;
        for a in &mut out.0 {
            let p = f64::from(*a) * n;
            if p != p.trunc() || p.abs() > 127.0 {
                return None;
            }
            *a = p as i8;
        }
        Some(out)
    }

    /// For messages: like the unit, but with a word for no unit at all.
    pub fn describe(self) -> String {
        if self.is_none() { "a plain number".into() } else { format!("{self}") }
    }
}

/// Written so that it can be typed back in.
impl fmt::Display for Dim {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let Some((name, _)) = NAMED.iter().find(|(_, d)| d == self) {
            return f.write_str(name);
        }
        let parts = BASE.iter().zip(self.0).filter(|&(_, n)| n != 0);
        let text: Vec<String> =
            parts.map(|(u, n)| if n == 1 { (*u).into() } else { format!("{u}^{n}") }).collect();
        f.write_str(&text.join(" "))
    }
}

/// `num / den` × 10^`tens` SI units of dimension `dim`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unit {
    pub num: f64,
    pub den: f64,
    pub tens: i32,
    pub dim: Dim,
}

const fn unit(num: f64, den: f64, d: [i8; 6]) -> Unit {
    Unit { num, den, tens: 0, dim: Dim(d) }
}

const fn milli(d: [i8; 6]) -> Unit {
    Unit { num: 1.0, den: 1.0, tens: -3, dim: Dim(d) }
}

/// Name, whether it takes prefixes such as k and m, and its size.
const UNITS: &[(&str, bool, Unit)] = &[
    ("m", true, unit(1.0, 1.0, [1, 0, 0, 0, 0, 0])),
    ("kg", false, unit(1.0, 1.0, [0, 1, 0, 0, 0, 0])),
    ("g", true, milli([0, 1, 0, 0, 0, 0])),
    ("s", true, unit(1.0, 1.0, [0, 0, 1, 0, 0, 0])),
    ("A", true, unit(1.0, 1.0, [0, 0, 0, 1, 0, 0])),
    ("K", true, unit(1.0, 1.0, [0, 0, 0, 0, 1, 0])),
    ("mol", false, unit(1.0, 1.0, [0, 0, 0, 0, 0, 1])),
    ("N", true, unit(1.0, 1.0, [1, 1, -2, 0, 0, 0])),
    ("J", true, unit(1.0, 1.0, [2, 1, -2, 0, 0, 0])),
    ("W", true, unit(1.0, 1.0, [2, 1, -3, 0, 0, 0])),
    ("Pa", true, unit(1.0, 1.0, [-1, 1, -2, 0, 0, 0])),
    ("Hz", true, unit(1.0, 1.0, [0, 0, -1, 0, 0, 0])),
    ("C", true, unit(1.0, 1.0, [0, 0, 1, 1, 0, 0])),
    ("V", true, unit(1.0, 1.0, [2, 1, -3, -1, 0, 0])),
    ("T", true, unit(1.0, 1.0, [0, 1, -2, -1, 0, 0])),
    ("eV", true, unit(NATURE.e, 1.0, [2, 1, -2, 0, 0, 0])),
    ("u", false, unit(1.660_539_068_92e-27, 1.0, [0, 1, 0, 0, 0, 0])),
    ("L", true, milli([3, 0, 0, 0, 0, 0])),
    ("atm", false, unit(101_325.0, 1.0, [-1, 1, -2, 0, 0, 0])),
    ("min", false, unit(60.0, 1.0, [0, 0, 1, 0, 0, 0])),
    ("h", false, unit(3600.0, 1.0, [0, 0, 1, 0, 0, 0])),
    ("d", false, unit(86_400.0, 1.0, [0, 0, 1, 0, 0, 0])),
    ("yr", false, unit(31_557_600.0, 1.0, [0, 0, 1, 0, 0, 0])),
    ("au", false, unit(149_597_870_700.0, 1.0, [1, 0, 0, 0, 0, 0])),
    ("ly", false, unit(9_460_730_472_580_800.0, 1.0, [1, 0, 0, 0, 0, 0])),
    ("rad", true, unit(1.0, 1.0, [0; 6])),
    ("deg", false, unit(PI, 180.0, [0; 6])),
    ("°", false, unit(PI, 180.0, [0; 6])),
    ("rev", false, unit(2.0 * PI, 1.0, [0; 6])),
];

const PREFIXES: &[(char, i32)] = &[
    ('T', 12),
    ('G', 9),
    ('M', 6),
    ('k', 3),
    ('c', -2),
    ('m', -3),
    ('µ', -6),
    ('μ', -6),
    ('n', -9),
    ('p', -12),
    ('f', -15),
];

impl Unit {
    pub const ONE: Unit = unit(1.0, 1.0, [0; 6]);

    /// One named unit, such as `km`.
    pub fn named(name: &str) -> Option<Unit> {
        let find = |n: &str| UNITS.iter().find(|(u, ..)| *u == n);
        if let Some((_, _, u)) = find(name) {
            return Some(*u);
        }
        let first = name.chars().next()?;
        let &(_, tens) = PREFIXES.iter().find(|p| p.0 == first)?;
        let (_, _, u) = find(&name[first.len_utf8()..]).filter(|(_, takes, _)| *takes)?;
        Some(Unit { tens: u.tens + tens, ..*u })
    }

    /// Multiply by `other` raised to a whole power.
    pub fn times(self, other: Unit, power: i32) -> Option<Unit> {
        let dim = self.dim.times(other.dim, power)?;
        let (mut num, mut den) = (self.num, self.den);
        let (up, down) = if power >= 0 { (other.num, other.den) } else { (other.den, other.num) };
        for _ in 0..power.unsigned_abs().min(127) {
            num *= up;
            den *= down;
        }
        let tens = other.tens.checked_mul(power)?.checked_add(self.tens).filter(|t| t.abs() <= 300)?;
        let fits = num.is_finite() && den.is_finite() && num > 0.0 && den > 0.0;
        fits.then_some(Unit { num, den, tens, dim })
    }

    /// A computed number of these units, in SI.
    pub fn to_si(self, x: f64) -> f64 {
        let ten = ten_to(self.tens.abs());
        let x = x * self.num / self.den;
        if self.tens < 0 { x / ten } else { x * ten }
    }

    /// A number as typed, in SI. The power of ten joins the digits before they
    /// are rounded to a 64-bit number, so it costs nothing.
    pub fn read(self, digits: &str) -> f64 {
        let (lead, power) = digits.split_once(['e', 'E']).unwrap_or((digits, "0"));
        // Digits the lexer accepted fail here only if the power is hugely negative.
        let power = power.parse::<i32>().unwrap_or(-9999).max(-9999) + self.tens;
        let x: f64 = format!("{lead}e{power}").parse().unwrap_or(f64::NAN);
        x * self.num / self.den
    }

    pub fn names() -> impl Iterator<Item = &'static str> {
        UNITS.iter().map(|u| u.0)
    }
}

fn ten_to(n: i32) -> f64 {
    format!("1e{n}").parse().expect("a power of ten")
}
