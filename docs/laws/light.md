# Light

Book chapters 34 to 37.

| ID | Law | Equation | Holds when | Outside that | Kind |
| --- | --- | --- | --- | --- | --- |
| OPT-1 | Reflection | θ₁′ = θ₁ | Mirror at rest for the observer, smooth | Moving mirror: angle and frequency change | Rounding |
| OPT-2 | Refraction (Snell) | n₁ sin θ₁ = n₂ sin θ₂ | Media at rest, objects ≫ wavelength | Waves spread at small openings | Rounding |
| OPT-3 | Total reflection | sin θ_c = n₂/n₁ | From higher n to lower | | Rounding |
| OPT-4 | Light splits at a surface | reflected + passed + absorbed = arriving | Always | | Rounding |
| OPT-5 | Images from lenses and mirrors | 1/p + 1/q = 1/f | Rays near the axis, thin lens | Misses by the known blur and thickness | Limiting |
| OPT-6 | Two slits | bright at d sin θ = mλ | Light in step, distant screen | Near screen: where the paths really differ by λ. Close to the wavelength: pulled in | Limiting |
| OPT-7 | One slit | dark at sin θ = mλ/a | Distant screen | | Limiting |
| OPT-8 | Finest detail (Rayleigh) | θ ≈ 1.22 λ/D | Round opening | Slit: λ/a | Limiting |
| OPT-9 | Polarising filters (Malus) | I = I_max cos²θ | Ideal polariser, polarised light | Unpolarised: half passes | Rounding |
| OPT-10 | Rays stand in for waves | spot width → 0 | wavelength ÷ size → 0 | Spot is 0.886 λq/D wide | Limiting |
| OPT-11 | Thin films | bright at 2nt = (m + ½)λ | One of the two surfaces turns the wave over | Both or neither turn: dark there | Limiting |
| OPT-12 | Glare (Brewster) | tan θ_B = n₂/n₁, nothing reflected | E in the plane of the rays, clear things | | Rounding |
| OPT-13 | Two arms (Michelson) | bright at 2(L₁ − L₂) = mλ | One colour, mirrors square to the light | | Converging |
| OPT-14 | Small bits scatter blue (Rayleigh) | I ∝ 1/λ⁴, and 1/λ³ in a flat world | Bits ≪ wavelength, few enough that light meets one | Larger bits: the power falls, by the exact sum of round waves | Limiting |
| OPT-15 | Grains in laser light (speckle) | σ/mean = 1/√M | Rough by more than a wave, M parts out of step | | Limiting |
| OPT-16 | Telling colours apart (grating) | λ/Δλ = mN | Light in step at all N slits, distant screen | | Limiting |
| OPT-17 | Stripes need light in step | V = \|sin x / x\|, x = πdα/λ | Evenly bright lamp of width α | | Limiting |

`OPT-10` is run with the ray simulation and the wave grid on the same scene. It decides when the app may use rays. How it is built: [engine/light.md](../engine/light.md).
