//! Directions of many texts, in one byte a number.

use crate::mind::unit;
use serde::{Deserialize, Serialize};

/// How many of the model's 768 numbers are kept. It is trained so that the
/// first ones say the most.
pub const WIDE: usize = 256;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Vectors {
    /// What each belongs to.
    names: Vec<String>,
    numbers: Vec<i8>,
}

fn shorten(direction: &[f32]) -> Vec<f32> {
    unit(direction[..WIDE].to_vec())
}

impl Vectors {
    pub fn push(&mut self, name: &str, direction: &[f32]) {
        let v = shorten(direction);
        let most = v.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        self.names.push(name.into());
        self.numbers.extend(v.iter().map(|x| (x / most * 127.0).round() as i8));
    }

    /// How alike each is to a direction: 1 if the same.
    pub fn alike(&self, direction: &[f32]) -> impl Iterator<Item = (&str, f32)> {
        let to = shorten(direction);
        self.names.iter().zip(self.numbers.as_chunks::<WIDE>().0).map(move |(name, row)| {
            let size = row.iter().map(|&x| f32::from(x).powi(2)).sum::<f32>().sqrt();
            let along: f32 = row.iter().zip(&to).map(|(&x, y)| f32::from(x) * y).sum();
            (name.as_str(), along / size)
        })
    }

    pub fn pack(&self) -> Vec<u8> {
        postcard::to_stdvec(self).expect("numbers are plain data")
    }

    /// `None` if these are not the bytes of vectors.
    pub fn unpack(bytes: &[u8]) -> Option<Self> {
        let v: Self = postcard::from_bytes(bytes).ok()?;
        (v.numbers.len() == v.names.len() * WIDE).then_some(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_direction_is_most_like_itself() {
        let turned = |a: f32| (0..768).map(|i| (a + i as f32).sin()).collect::<Vec<_>>();
        let mut v = Vectors::default();
        ["a", "b"].iter().zip([0.0, 1.0]).for_each(|(n, a)| v.push(n, &turned(a)));
        let v = Vectors::unpack(&v.pack()).expect("what was packed");
        let alike: Vec<_> = v.alike(&turned(1.0)).collect();
        assert!(alike[1].1 > 0.999 && alike[0].1 < 0.9, "{alike:?}");
        assert!(Vectors::unpack(&[1, 2, 3]).is_none());
    }
}
