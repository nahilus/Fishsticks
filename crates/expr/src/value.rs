use crate::unit::Dim;
use fs_core::V3;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Data {
    Number(f64),
    Vector(V3),
}

/// A number or vector in SI units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Value {
    pub data: Data,
    pub dim: Dim,
}

impl Value {
    pub fn number(x: f64, dim: Dim) -> Self {
        Self { data: Data::Number(x), dim }
    }

    pub fn vector(v: V3, dim: Dim) -> Self {
        Self { data: Data::Vector(v), dim }
    }

    pub fn as_number(&self) -> Option<f64> {
        if let Data::Number(x) = self.data { Some(x) } else { None }
    }

    pub fn as_vector(&self) -> Option<V3> {
        if let Data::Vector(v) = self.data { Some(v) } else { None }
    }

    /// The number, or the length of the vector.
    pub fn size(&self) -> f64 {
        match self.data {
            Data::Number(x) => x.abs(),
            Data::Vector(v) => v.length(),
        }
    }

    pub fn is_finite(&self) -> bool {
        match self.data {
            Data::Number(x) => x.is_finite(),
            Data::Vector(v) => v.is_finite(),
        }
    }
}

/// Every digit, in a form that reads back to the same bits.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.data {
            Data::Number(x) => f.write_str(&exact_number(x))?,
            Data::Vector(v) => {
                write!(f, "({}, {}", exact_number(v.x), exact_number(v.y))?;
                // A zero that carries a minus sign is still a different bit pattern.
                if v.z.to_bits() != 0 {
                    write!(f, ", {}", exact_number(v.z))?;
                }
                f.write_str(")")?;
            }
        }
        if self.dim.is_none() { Ok(()) } else { write!(f, " {}", self.dim) }
    }
}

/// The shortest decimal that reads back to exactly the same bits.
pub fn exact_number(x: f64) -> String {
    let a = x.abs();
    if a == 0.0 || (1e-4..1e9).contains(&a) || !x.is_finite() { format!("{x}") } else { format!("{x:e}") }
}
