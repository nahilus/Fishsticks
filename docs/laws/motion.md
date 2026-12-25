# Motion

Book chapters 2 to 6. All observers here are inertial unless stated.

| ID | Law | Equation | Holds when | Outside that | Kind |
| --- | --- | --- | --- | --- | --- |
| MOT-1 | Inertia | p constant | No net force; inertial observer | An accelerating observer sees −A and rotation terms, see `REL-3` | Rounding |
| MOT-2 | Second law | ΣF = dp/dt | Always, for an inertial observer | With changing mass, include momentum carried by the matter; ma alone is wrong | Converging |
| MOT-3 | Third law | F₁₂ = −F₂₁ | Pair forces at rest or acting at once | Moving charges: the field holds the difference, see `MAG-5` | Rounding |
| MOT-4 | Constant acceleration | r = r₀ + u₀t + ½at² | Uniform gravity model active, no drag | Real gravity differs by about 2s/R; drag bends the path short | Limiting |
| MOT-5 | Projectile range | R = v₀² sin 2θ / g | As `MOT-4`, and same launch and landing height | Longer or shorter range | Limiting |
| MOT-6 | Circular motion | a = v²/r towards the centre, plus dv/dt along the path | Always, r being the radius of curvature | | Converging |
| MOT-7 | Terminal speed | v_T = mg/b, or √(2mg/DρA) | Uniform gravity and medium, after a long fall | Still speeding up | Converging |

## Notes

- `MOT-4` and `MOT-5` are the textbook's formulas, not what the engine calculates with. They are compared with the full solution and must agree within the approximation's own error estimate.
- Drag uses velocity relative to the medium. In a wind, `MOT-7` gives the speed relative to the air.
