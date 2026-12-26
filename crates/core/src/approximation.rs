//! Every simplification is a model with a name, the equation it replaces and
//! its size right now. See docs/engine/interactions.md.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Approximation {
    pub name: String,
    pub replaces: String,
    /// Current relative size of the error.
    pub error: f64,
}

impl Approximation {
    pub fn new(name: &str, replaces: &str, error: f64) -> Self {
        Self { name: name.into(), replaces: replaces.into(), error }
    }
}
