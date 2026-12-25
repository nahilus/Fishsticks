//! The laws the engine can check so far. Full tables are in docs/laws/.

/// Why a law may be slightly off, and so what counts as passing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tolerance {
    Rounding,
    Converging,
    Statistical,
    Limiting,
}

#[derive(Debug, PartialEq)]
pub struct Law {
    pub id: &'static str,
    pub name: &'static str,
    pub equation: &'static str,
    pub holds_when: &'static str,
    /// Section of Serway, Jewett and Peroomian, 11th edition.
    pub section: &'static str,
    pub kind: Tolerance,
}

/// Look a law up by its ID, such as `"MOM-2"`.
pub fn law(id: &str) -> Option<&'static Law> {
    CATALOGUE.iter().find(|l| l.id == id)
}

const fn entry(
    id: &'static str,
    name: &'static str,
    equation: &'static str,
    holds_when: &'static str,
    section: &'static str,
    kind: Tolerance,
) -> Law {
    Law { id, name, equation, holds_when, section, kind }
}

use Tolerance::{Converging, Rounding};

pub static CATALOGUE: &[Law] = &[
    entry("MOT-1", "Inertia", "p is constant", "No net force, inertial observer", "5.2", Rounding),
    entry("MOM-1", "Momentum balance", "Δp = impulse from outside", "Always", "9.3", Rounding),
    entry("MOM-2", "Momentum is conserved", "Δp = 0", "No net force from outside", "9.2", Rounding),
    entry("ENE-1", "Energy balance", "ΔK + ΔU + ΔE_int = W + Q", "Always", "8.1", Converging),
    entry("ENE-2", "Energy is conserved", "ΔE = 0", "Nothing crosses the boundary", "8.2", Converging),
    entry(
        "ENE-3",
        "Mechanical energy is conserved",
        "ΔK + ΔU = 0",
        "No friction, drag or outside work",
        "8.2",
        Converging,
    ),
    entry(
        "ENE-4",
        "Work and kinetic energy",
        "W_net = ΔK",
        "A single point mass or rigid body",
        "7.5",
        Converging,
    ),
    entry(
        "ROT-1",
        "Angular momentum balance",
        "ΔL = angular impulse from outside",
        "Always, about the observer's anchor",
        "11.2",
        Rounding,
    ),
    entry(
        "ROT-2",
        "Angular momentum is conserved",
        "ΔL = 0",
        "No torque from outside about this anchor",
        "11.4",
        Rounding,
    ),
];
