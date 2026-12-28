# Astronomy

Book sections 13.4 and 13.6, and beyond the book: chapters of OpenStax *Astronomy 2e*. The method is in [stars.md](../engine/stars.md). Planets on their paths are in [gravity.md](gravity.md), and light near a black hole in [relativity.md](relativity.md).

| ID | Law | Equation | Holds when | Outside that | Kind |
| --- | --- | --- | --- | --- | --- |
| AST-1 | Gravity against pressure | 3 ∫P dV = Σ GMm/r | A star at rest | While it moves: off by the push that is left over | Converging |
| AST-2 | How long it takes to fall in | t = √(3π/(32Gρ)) | Nothing pushes back | With pressure it does not fall freely | Converging |
| AST-3 | Size of a dead star | dP/dr = −Gmρ/r², with Einstein's corrections | Cold and at rest | Beyond the limit there is no size at which it can rest | Converging |
| AST-4 | Size of a black hole | r_s = 2GM/c² | It does not spin | | Converging |
| AST-5 | Light thins out with distance | I = P/(4πd²) | Nothing between dims it | | Statistical |
| AST-6 | Distance from a shift | d = 1 AU/p | p is small | Off by about p²/3 | Limiting |
| AST-7 | What a star lives on | P t = 0.0071 f M_H c² | While hydrogen burns in the middle, with f between 0.1 and 0.6 | | Limiting |
| AST-8 | Depth of a planet's wink | drop = (R_planet/R_star)² | The star looks equally bright all over | Darker near its edge: scaled by how bright the star is behind the planet | Limiting |
| AST-9 | Weigh a galaxy by its turn | v² = GM/r | Round paths | For a flat disc: off by the difference between the pull of a disc and of a ball | Converging |
| AST-10 | Everything recedes (Hubble) | v = Hd | Space grows evenly | | Converging |
| AST-11 | How space grows (Friedmann) | (da/dt)² = H₀²(Ω_m/a + Ω_Λa² + Ω_k) | Matter is spread evenly | | Converging |
| AST-12 | Light stretches with space | λ_seen/λ_sent = a_now/a_then | Always | | Converging |
| AST-13 | The Sun at noon | height = 90° − \|φ − δ\| | Always | | Rounding |
| AST-14 | Length of a day | cos h = −tan φ tan δ | The Sun as a point, and no air | | Limiting |
| AST-15 | How much of the Moon is lit | lit = (1 − cos θ)/2 | The Sun is far away | Off by up to the Moon's distance over the Sun's | Limiting |
| AST-16 | Tides | Δg = 2GMr/d³ | r is much smaller than d | Off by about 3r/2d | Limiting |

`crates/laws/tests/stars.rs` runs them. These scenes also use ENE-1 (stars), ROT-2 (galaxy), WAV-7 and QUA-11 (starlight).
