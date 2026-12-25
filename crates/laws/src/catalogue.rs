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

use Tolerance::{Converging, Limiting, Rounding, Statistical};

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
    entry(
        "ENE-5",
        "Friction heat",
        "ΔE_int = f_k d",
        "Sliding; d is slip between the surfaces",
        "8.3",
        Converging,
    ),
    entry("ROT-4", "Parallel axis", "I = I_CM + MD²", "Rigid body", "10.6", Rounding),
    entry(
        "ROT-5",
        "Rolling",
        "v_CM = Rω, and no friction heat",
        "Static friction is enough",
        "10.9",
        Converging,
    ),
    entry(
        "ROT-6",
        "Turning about a fixed axis",
        "Στ = Iα",
        "The axis keeps its direction and I is constant",
        "10.5",
        Converging,
    ),
    entry(
        "ROT-8",
        "Equilibrium",
        "ΣF = 0 and Στ = 0",
        "At rest for an inertial observer",
        "12.1",
        Converging,
    ),
    entry("CON-1", "Bounce", "v_separation = e v_approach", "One impact at a time", "9.4", Rounding),
    entry(
        "CON-2",
        "Impact heat",
        "ΔE_int = ½ μ (1 − e²) v²",
        "No friction; μ is the effective mass where they touch",
        "9.4",
        Rounding,
    ),
    entry("CON-3", "Elastic impact", "K before = K after", "e = 1 and no friction", "9.4", Rounding),
    entry("CON-4", "Friction limit", "f ≤ μ_s n stuck, f = μ_k n sliding", "Always", "5.8", Converging),
    entry("CON-5", "No sinking and no pulling", "gap ≥ 0 and n ≥ 0", "Always", "5.7", Converging),
    entry(
        "CON-6",
        "A stack at rest stays at rest",
        "u = 0",
        "Supported, and within the friction limit",
        "12.3",
        Converging,
    ),
    entry("THE-1", "First law", "ΔE_int = Q + W", "Always, for a gas at rest as a whole", "19.5", Converging),
    entry("THE-2", "Second law", "ΔS_total ≥ 0", "Large isolated systems, on average", "21.7", Statistical),
    entry(
        "THE-3",
        "Engine limit",
        "e ≤ 1 − T_c/T_h",
        "Any engine between two temperatures",
        "21.4",
        Limiting,
    ),
    entry("THE-4", "Conduction", "P = kA ΔT/L", "Temperatures have stopped changing", "19.6", Converging),
    entry("THE-5", "Entropy change", "ΔS = ∫dQ_r/T", "Along a reversible path", "21.6", Converging),
    entry("KIN-1", "Ideal gas", "PV = Nk_BT", "Dilute, in equilibrium", "18.5", Statistical),
    entry(
        "KIN-2",
        "Meaning of temperature",
        "K_avg = (d/2) k_BT",
        "Equilibrium, in the gas's own rest frame",
        "20.1",
        Statistical,
    ),
    entry("KIN-3", "Spread of speeds", "Maxwell–Boltzmann", "Equilibrium", "20.5", Statistical),
    entry("KIN-4", "Heat capacity", "C_V = (d/2) Nk_B", "Molecules of one atom", "20.2", Statistical),
    entry("KIN-5", "Adiabatic change", "TV^(γ−1) is constant", "No heat, slow change", "20.4", Statistical),
    entry("FLU-1", "Pressure and depth", "P = P₀ + ρgh", "At rest, constant density", "14.2", Converging),
    entry("FLU-2", "Buoyancy", "B = ρ_fluid V_disp g", "At rest", "14.4", Converging),
    entry("FLU-3", "Mass flow", "A₁v₁ = A₂v₂", "Steady and incompressible", "14.5", Converging),
    entry(
        "FLU-4",
        "Bernoulli",
        "P + ½ρv² + ρgy is constant",
        "Steady, incompressible, no viscosity",
        "14.6",
        Converging,
    ),
    entry("FLU-5", "Pipe flow", "I_V = πr⁴ΔP/(8ηL)", "Smooth, slow flow in a round pipe", "14.7", Limiting),
    entry(
        "FLU-6",
        "Fluid momentum",
        "F = rate of change of the flow's momentum",
        "Steady flow",
        "9.3",
        Converging,
    ),
    entry(
        "ELE-1",
        "Charge is conserved",
        "ΔQ = charge that came in",
        "Always, for every observer",
        "22.1",
        Rounding,
    ),
    entry("ELE-2", "Coulomb's law", "F = k_e q₁q₂/r²", "Charges at rest, in vacuum", "22.3", Rounding),
    entry("ELE-3", "Gauss's law", "∮E·dA = q_in/ε₀", "Always, any closed surface", "23.4", Converging),
    entry("ELE-4", "Electric potential", "∮E·ds = 0", "Nothing magnetic is changing", "24.1", Converging),
    entry("ELE-5", "Metal", "E = 0 inside", "Its charge has settled", "24.6", Converging),
    entry("ELE-6", "Capacitor energy", "U = ½CV²", "Plates wide against the gap", "25.4", Limiting),
    entry(
        "MAG-1",
        "A magnetic force does no work",
        "ΔK = 0",
        "Only a steady B acts, for this observer",
        "28.1",
        Rounding,
    ),
    entry("MAG-2", "No magnetic charge", "∮B·dA = 0", "Always", "29.5", Rounding),
    entry("MAG-3", "Ampère and Maxwell", "∮B·ds = μ₀I + μ₀ε₀ dΦ_E/dt", "Always", "33.1", Converging),
    entry("MAG-4", "Faraday and Lenz", "∮E·ds = −dΦ_B/dt", "Always", "30.4", Converging),
    entry("MAG-5", "Fields carry momentum", "Δp + Δ∫ε₀E × B dV = 0", "Isolated", "33.5", Converging),
    entry("MAG-6", "Field energy", "ΔU = −work on charges − outflow", "Always", "33.4", Converging),
    entry("MAG-7", "Light from fields", "c = 1/√(μ₀ε₀), E = cB", "Vacuum", "33.3", Converging),
];
