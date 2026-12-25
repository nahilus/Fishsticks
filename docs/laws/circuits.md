# Circuits

Book chapters 26, 27, 31 and 32.

| ID | Law | Equation | Holds when | Outside that | Kind |
| --- | --- | --- | --- | --- | --- |
| CIR-1 | Junctions | ΣI = 0 | No charge builds up at the junction | Capacitor plates store it | Rounding |
| CIR-2 | Loops | ΣΔV = 0 | Changing magnetic flux is confined to inductors | Loop in a changing field: `MAG-4` | Rounding |
| CIR-3 | Ohm | ΔV = IR | Ohmic material, constant temperature | R changes with T; diodes and lamps | Rounding |
| CIR-4 | Energy | Source work = heat + change in ½CV² + ½LI² | Small circuit, no radiation | Antennas radiate | Converging |
| CIR-5 | RC and RL | τ = RC, τ = L/R, exponential approach | Constant source | | Converging |
| CIR-6 | LC and RLC | ω = √(1/LC − (R/2L)²) | R small enough to oscillate | Dies away without oscillating | Converging |
| CIR-7 | AC | Z = √(R² + (X_L − X_C)²) | Steady sine wave, linear parts | Start-up current on top | Converging |
| CIR-8 | Mechanical twin | L→m, 1/C→k, R→b, q→x gives the same motion | Linear parts | | Rounding |

- Joining two capacitors with an ideal wire seems to lose half the energy. The scene must include resistance or inductance, however small, and then `CIR-4` accounts for all of it.
- A circuit is a "lumped" approximation: good when it is much smaller than the wavelength, size × frequency / c.
- `CIR-8` runs one solver against another and tests both.
