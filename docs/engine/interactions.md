# Interactions and approximations

## What an interaction declares

An interaction is code that changes momentum, angular momentum or internal energy. Each one declares its properties, and the engine uses them to decide which laws are in scope. These are the symmetries behind the conservation laws:

| Declared property | Law it brings into scope |
| --- | --- |
| Does not depend explicitly on time | Energy is conserved once every store is counted |
| Depends only on relative positions, and acts equally and oppositely | Momentum is conserved |
| Unchanged when the scene is turned about an anchor | Angular momentum about that anchor is conserved |
| Has a potential energy | Mechanical energy is conserved |
| Allowed spacetimes | Whether it may be used in the scene at all |

Declarations are themselves tested: the test suite shifts, turns and delays each interaction and checks that the declared symmetry is real.

## First interactions

| Interaction | Equation used | Potential | Spacetime |
| --- | --- | --- | --- |
| Gravity between masses | F = G m₁m₂/r², between every pair | yes | Galilean |
| Spring | F = −k(L − L₀) along the spring | yes | Galilean |
| Rod, rope, pivot | whatever force keeps the length or joint | none needed | Galilean |
| Contact and friction | see [contact.md](contact.md) | no | Galilean |
| Drag | R = −bv or ½DρAv², v relative to the *medium* | no | Galilean |
| Buoyancy | ρ_fluid V g, reaction on the fluid | yes | Galilean |
| Charge in E and B fields | dp/dt = q(E + u × B) | electric part only | both |
| Coulomb force | k_e q₁q₂/r² | yes | Galilean; static charges in Minkowski |

Drag shows why relative matters: a boat drifting with the river feels none.

## Approximations are models with a name

| Model | Replaces | Good when | Error shown |
| --- | --- | --- | --- |
| Uniform gravity | GMm/r² | height s ≪ R | about 2s/R |
| Fixed Earth | Earth recoiling | m ≪ M | m/M |
| Non-rotating Earth | an Earth that turns | short, slow motion | Ω²R/g ≈ 0.3% at the equator, plus 2Ωu/g |
| Galilean spacetime | Minkowski | u ≪ c | ½(u/c)² |
| Newtonian gravity | general relativity | GM/(rc²) ≪ 1, u ≪ c | GM/(rc²) |
| Rigid body | elastic solid | contact lasts much longer than sound takes to cross | crossing time ÷ contact time |
| Point mass | extended body | size a ≪ distance r | (a/r)² |
| Instant Coulomb force | fields travelling at c | u ≪ c, low accelerations | (u/c)² |
| Small-angle pendulum | the full pendulum | θ ≪ 1 | θ²/16 in the period |
| Thin lens, small angles | tracing each ray | rays near the axis | spread at the focus |
| Ideal gas | molecules with size and attraction | dilute gas | molecule volume × number density |

The last three are used only to draw a prediction to compare with the simulation. The simulation itself uses the full equation.

**Default for a dropped ball:** Earth is a real body with mass and radius, gravity is GMm/r² between it and the ball, and Earth recoils. Tests show this costs nothing in accuracy even though Earth moves only 10⁻²⁴ m. See [experiments.md](experiments.md), test 3.

## Empirical laws

Friction coefficients, bounciness, drag coefficients and resistivity are measurements about materials, not laws of nature. They are marked as such, and lessons can show where they break down.
