# Electricity and magnetism

Book chapters 22 to 25, 28 to 30 and 33. The level of theory in use is stated in every scene, see [other-simulations.md](../engine/other-simulations.md). Field values name their observer.

| ID | Law | Equation | Holds when | Outside that | Kind |
| --- | --- | --- | --- | --- | --- |
| ELE-1 | Charge | Change inside = current in | Always, for every observer | | Rounding |
| ELE-2 | Coulomb | F = k_e q₁q₂/r² | Charges at rest, vacuum | Moving charges: about (u/c)² different | Rounding |
| ELE-3 | Gauss | ∮E·dA = q_in/ε₀ | Always, any closed surface | Extruded scenes: charge per length, closed loop | Converging |
| ELE-4 | Potential | ∮E·ds = 0 | Nothing magnetic is changing | Equals −dΦ_B/dt | Converging |
| ELE-5 | Conductors | E = 0 inside, V the same throughout | Equilibrium | While charge is still moving | Converging |
| ELE-6 | Capacitor energy | U = ½CV² = energy in the field | Plates large against the gap, or full field counted | Edge field adds some | Limiting |
| MAG-1 | Magnetic force does no work | Speed constant when only B acts | B steady for this observer | Another observer also sees E, which does work | Rounding |
| MAG-2 | No magnetic charge | ∮B·dA = 0 | Always | | Rounding |
| MAG-3 | Ampère–Maxwell | ∮B·ds = μ₀I + μ₀ε₀ dΦ_E/dt | Always | Without the last term, only steady currents | Converging |
| MAG-4 | Faraday, Lenz | ℰ = −dΦ_B/dt | Always | Wrong sign would create energy: the sabotage test | Converging |
| MAG-5 | Momentum with fields | Bodies + ε₀∫E × B dV conserved | Isolated | Bodies alone do not conserve it | Converging |
| MAG-6 | Field energy | Change in field energy + work on charges + outflow S·A = 0 | Always | | Converging |
| MAG-7 | Light from fields | Waves travel at 1/√(μ₀ε₀), E = cB | Vacuum | Grid waves lag slightly, by a known amount | Converging |

## One effect, two descriptions

Move a magnet towards a coil, or the coil towards the magnet: the same current flows. One observer says B is changing, the other says charges move through B. `REL-2` applied to this scene is the historical doorway to relativity, and a required test. In the slow-motion level it holds to about (v/c)².
