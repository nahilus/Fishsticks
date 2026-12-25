# Fluids

Book chapter 14.

| ID | Law | Equation | Holds when | Outside that | Kind |
| --- | --- | --- | --- | --- | --- |
| FLU-1 | Pressure and depth | P = P₀ + ρgh | At rest, constant density, uniform g | Air: density falls with height | Converging |
| FLU-2 | Buoyancy | B = weight of displaced fluid | At rest, fluid reaches underneath | Accelerating container: use effective gravity | Converging |
| FLU-3 | Mass flow | A₁v₁ = A₂v₂ | Steady, incompressible | ρAv is conserved instead | Converging |
| FLU-4 | Bernoulli | P + ½ρv² + ρgy constant along a streamline | Steady, incompressible, no viscosity | Falls along the pipe by viscous loss | Converging |
| FLU-5 | Pipe flow | Flow = πR⁴ΔP/(8ηL) | Slow, smooth, long round pipe | Turbulence | Limiting |
| FLU-6 | Fluid momentum | Force on a bend = rate of change of the flow's momentum | Steady flow | | Converging |

- The buoyant force has a reaction: the fluid is pushed down, and a scale under the tank reads it. `MOM-2` for the whole tank tests this.
- Speeds in `FLU-4` are relative to an observer for whom the flow is steady. Bernoulli fails for others, and the app says why.
- Formula-based flow comes first. A particle fluid must reproduce `FLU-1` to `FLU-4` before it is used in lessons.
