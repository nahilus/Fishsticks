# State: units, constants and what a body stores

## Units

All engine values are SI in 64-bit floating point. Units are checked where values enter and leave, by the `expr` crate, so inner loops carry plain numbers. Each scene also has a display scale for length and time; it never enters an equation.

## Constants

| Constant | Value | Status |
| --- | --- | --- |
| c | 299 792 458 m/s | exact by definition |
| h | 6.626 070 15 × 10⁻³⁴ J·s | exact by definition |
| e | 1.602 176 634 × 10⁻¹⁹ C | exact by definition |
| k_B | 1.380 649 × 10⁻²³ J/K | exact by definition |
| N_A | 6.022 140 76 × 10²³ /mol | exact by definition |
| G | 6.674 30 × 10⁻¹¹ N·m²/kg² | measured, known to about 2 parts in 10⁵ |
| ε₀, μ₀ | from α, with μ₀ε₀c² = 1 enforced | measured |

g is not a constant of nature and is not in this table. It is computed from a mass and a distance.

A scene may change c, G or h to make an effect visible. The changed value belongs to the scene, is shown on screen, and is used by every equation in it.

## What a body stores

| Stored | Symbol | Notes |
| --- | --- | --- |
| Position | r | relative to its parent anchor, see [frames.md](frames.md) |
| Momentum | p | relative to the solver frame |
| Orientation | angle in 2D, unit quaternion in 3D | |
| Angular momentum about its own centre | S | not ω, because S is what torque changes |
| Rest mass | m | can change only by matter crossing the boundary |
| Charge | q | the same for every observer |
| Internal energy | E_int | raised by friction, inelastic impact, heat |
| Proper time | τ | what a clock on the body reads |

Velocity, kinetic energy and angular velocity are derived. Derived values are never stored beside the values they come from, so they cannot disagree.

## Velocity and kinetic energy from momentum

    u = p / (m √(1 + (p/mc)²))
    γ = √(1 + (p/mc)²)
    K = p² / (m (γ + 1))

The last line equals (γ − 1)mc² exactly, but does not subtract two nearly equal numbers. Written the textbook way, a 1 kg object at 1 m/s loses its kinetic energy entirely to rounding. Written this way it matches ½mv² to the last digit. In a Galilean scene γ is 1 and the formulas become u = p/m and K = p²/2m. See [experiments.md](experiments.md), test 1.

Massless particles use |u| = c and E = |p|c.

## Potential energy

Potential energy belongs to an interaction between bodies, not to a body (book section 7.5). It is stored in the [ledger](ledger.md) under that interaction. Differences are computed directly where the direct subtraction would lose digits: for a height s above a sphere of radius R,

    U(s) − U(0) = G M m s / (R (R + s))
