# Relativity and observers

Book sections 4.6, 6.3 and chapter 38. The method is in [frames.md](../engine/frames.md) and [spacetime.md](../engine/spacetime.md).

| ID | Law | Equation | Holds when | Outside that | Kind |
| --- | --- | --- | --- | --- | --- |
| REL-1 | Anchors are only bookkeeping | Changing a body's parent changes no relative measurement | Always | | Rounding |
| REL-2 | Principle of relativity | Solving from any inertial frame gives the same relative results | Everything that matters is in the scene | An outside medium or field must be carried into the new frame as well | Converging |
| REL-3 | Accelerating observers | a′ = a − A − ω̇ × r′ − 2ω × u′ − ω × (ω × r′) | Galilean | | Converging |
| REL-4 | Galilean velocities | u_PA = u_PB + v_BA (4.30) | Galilean | Minkowski: `REL-6` | Rounding |
| REL-5 | Speed of light | c for every inertial observer | Minkowski, in vacuum | Galilean scenes give c ± v, which is wrong, and is shown so in a lesson | Rounding |
| REL-6 | Velocity transformation | u′_x = (u_x − v)/(1 − u_x v/c²) (38.16) | Minkowski | | Rounding |
| REL-7 | Energy-momentum | E² = p²c² + m²c⁴; total E and p conserved together | Minkowski, isolated | Rest mass alone is not conserved: it can turn into K | Rounding |
| REL-8 | Same for all observers | Δs², m, q, τ, E·B, E² − c²B² | Minkowski | | Rounding |
| REL-9 | Time dilation | Δt = γ Δt_p (38.7) | Clock at rest in one inertial frame | Accelerated clock: add up dτ = dt/γ along its path | Rounding |
| REL-10 | Length contraction | L = L_p/γ (38.9) | Both ends measured at once by the observer; rod not accelerating | What the observer *sees* differs, from light travel time | Rounding |
| REL-11 | Newton's limit | Minkowski results approach Galilean ones | u ≪ c | Difference grows as (u/c)² | Limiting |
| REL-12 | Orbits turn | 6πGM/(c²a(1 − e²)) each time round | Small body, one round mass, weak field | Larger: the integral over the orbit | Limiting |
| REL-13 | Gravity bends light | 4GM/(c²b) | Light that passes far away | Larger: the integral along the path; none returns below b = 2.6 radii | Limiting |
| REL-14 | Clocks near a mass | Δτ = Δt √(1 − 2GM/rc² − v²/c²) | At rest or moving across | Moving in or out: add up along the path | Limiting |
| REL-15 | Energy in free fall | (1 − r_s/r) dt/dτ is constant | Only gravity, one round mass | Changes by the work of other forces | Converging |
| REL-16 | Free paths take the most time | ∫dτ is greatest | Only gravity, events not too far apart | Another path gains less, by the square of how far it is off | Converging |
| REL-17 | Straight lines on a bent surface | d²ξ/ds² = −Kξ | Two close together | Further apart: the bending differs from the one to the other | Converging |
| REL-18 | Dragging | ω = 2GMar/c(r⁴ + a²r² + a²r·r_s) | Dropped without a turn, above the equator | | Converging |
| REL-19 | Tides | 2GML/r³ | Short things in free fall | | Limiting |
| REL-20 | Aberration | cos θ′ = (cos θ + v/c)/(1 + (v/c) cos θ) | Steady speed | | Rounding |
| REL-21 | Waves of gravity | ΔL = hL/2 | Lengths short beside the wave | | Limiting |
| REL-22 | Orbits shrink | P = 32G⁴m₁²m₂²(m₁ + m₂)/5c⁵a⁵ | Round orbits, well below c | Close to the end it is an estimate | Converging |
| REL-23 | One time for all (Newton) | Δt′ = Δt | Observers at rest with each other | Fails by the predicted (γ − 1)Δt − γvΔx/c² | Limiting |

## Must-have scenes

- A ball thrown up in a moving truck: vertical for the passenger, a parabola from the road (Figure 38.1).
- A ball crossing a turning platform: straight for one observer, curved for the other (Figure 6.11).
- Two lightning strikes that are simultaneous for one observer only.
- The twins: the traveller's clock is behind because their worldline is different, not because they are "moving".
- A moving medium: a boat on a river, sound in wind. `REL-2` holds only if the medium is moved too.
