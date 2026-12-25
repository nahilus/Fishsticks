# Rotation and equilibrium

Book chapters 10 to 12. Angular momentum is always *about a named anchor*.

| ID | Law | Equation | Holds when | Outside that | Kind |
| --- | --- | --- | --- | --- | --- |
| ROT-1 | Balance | Στ_ext = dL/dt | Anchor is inertial, or is the centre of mass | A moving anchor adds −v_anchor × p_total; an accelerating observer adds more | Converging |
| ROT-2 | Conservation | ΔL = 0 | No outside torque about that anchor; forces inside act along the line between bodies or at a shared point | Changes by the outside angular impulse | Rounding |
| ROT-3 | Free spin | S constant while ω wanders | 3D, no torque | In 2D ω is constant too | Rounding for S, Converging for energy |
| ROT-4 | Parallel axis | I = I_CM + MD² | Rigid body | | Rounding |
| ROT-5 | Rolling | v_CM = Rω, and no friction heat | Static friction is enough | Slips, and heats by `ENE-5` | Converging |
| ROT-6 | Fixed axis | Στ = Iα | Axis fixed in direction, I constant | Use `ROT-1` | Converging |
| ROT-7 | Gyroscope | ω_p = M g r_CM/(Iω) | Fast spin: spin energy far above M g r_CM; steady precession | The tip nods as well | Limiting |
| ROT-8 | Equilibrium | ΣF = 0 and Στ = 0 | Body at rest for an inertial observer | Moves | Converging |
| ROT-9 | Elastic solids | stress = modulus × strain | Small strain | Bends, yields, breaks | Limiting |

## Notes

- In Minkowski spacetime a push between balls crosses the distance between their centres at one moment for the solver's frame only. For someone passing by, ΔL then differs by Σ r × J over both ends, and `ROT-1` and `ROT-2` fail by exactly that. Tested with fast balls that meet off centre.
- A body moving in a straight line has angular momentum about any anchor off that line. It is constant when no force acts.
- A skater pulling in their arms keeps L and gains K. The gain equals the work done by the arms. `ROT-2` holds and `ENE-3` must fail, unless the arms' stored energy is in the system.
- `ROT-8` must hold about every anchor, so the test picks several at random.
