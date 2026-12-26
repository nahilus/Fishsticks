# Simulations beyond bodies

Each is its own crate behind the shared interface in [api.md](api.md), with its own equations, stores in the [ledger](ledger.md) and laws. Bodies come first; this file fixes only what the others need from the foundations.

| Crate | Equation solved | Method | Must keep |
| --- | --- | --- | --- |
| [particles](gas.md) | Newton's second law for each molecule; hard or soft collisions | Leapfrog, sorted cells | Momentum, energy; in equilibrium, the right spread of speeds |
| [waves](waves.md) | ∂²y/∂t² = v² ∇²y | Leapfrog | Wave energy; stable only if vh ≤ Δx/√d |
| grid, light | Maxwell's equations with sources | Staggered grid in space and time (Yee) | ∇·B = 0, charge, energy with outflow |
| grid, quantum | iħ ∂ψ/∂t = −(ħ²/2m)∇²ψ + Uψ | Split-operator or Crank–Nicolson | Total probability; mean energy |
| [grid, heat](heat-and-fluids.md) | ∂T/∂t = α∇²T | Implicit | Energy; no new hot spots |
| fields | Coulomb, Biot–Savart, later fields of moving charges | Direct sums, then tree sums | Gauss's law, no magnetic charge |
| circuits | Kirchhoff's rules with L and C as stores | Network solve, trapezoid rule | Charge at each junction, energy |
| [rays](light.md) | Reflection and Snell's law at each surface | Exact intersections | Frequency, energy split at surfaces |

## Fields carry momentum

Two moving charges do not in general push each other equally and oppositely. Momentum is conserved only when the field's share, ε₀E × B per unit volume, is counted. The ledger therefore has room for momentum in fields from the first version, although pair forces never use it.

E and B are not separate things seen by everyone alike. A moving observer sees a mixture:

    E′∥ = E∥        E′⊥ = γ(E + v × B)⊥
    B′∥ = B∥        B′⊥ = γ(B − v × E/c²)⊥

So a field value, like a position, always names its observer. E·B and E² − c²B² are the same for all; those are laws `REL-8`. The book does not cover this transformation.

## Levels of electromagnetism

1. Charges at rest or slow: Coulomb and Biot–Savart, acting at once. Error about (u/c)².
2. Charges in steady motion: exact field, at any speed.
3. Charges on known paths: field delayed by light travel time.
4. Everything together: Maxwell's equations on a grid.

A scene names its level, and the app shows it. Levels 1, 2 and 4 are built: see [fields.md](fields.md). Level 3 is not.

## Links between simulations

A charged body feels a field; a gas pushes a piston; a current makes a magnetic field; a resistor heats a gas. Every link writes equal and opposite entries in both ledgers, so a linked system is tested as one.

## Repeatable chance

Decay, thermal motion and quantum measurement use random numbers from a generator whose state is saved with the scene. The same seed gives the same history.
