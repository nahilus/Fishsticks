# Moving forward in time

No method is perfect: with a fixed step, a general system cannot keep energy, momentum and the geometry of its motion all exact at once. The engine picks methods whose errors are known and bounded, then tests that the errors behave as predicted.

## Default: leapfrog in momentum form

    p ← p + ½h F(r)
    r ← r + h u(p)
    p ← p + ½h F(r)

`u(p)` comes from the [spacetime](spacetime.md), so the same three lines cover Newton and Einstein.

| Quantity | Behaviour |
| --- | --- |
| Momentum | exact to rounding, because each force is applied to both bodies |
| Angular momentum, central forces | exact to rounding |
| Energy | wobbles by an amount proportional to h², with no long-term drift |

## Choices by situation

| Situation | Method | Why |
| --- | --- | --- |
| Forces that depend on position | Leapfrog | above |
| Magnetic force | Boris rotation between two half pushes from E | the speed stays constant, as F ⟂ u demands |
| Drag | Split step, with drag solved exactly over the step | cannot reverse the motion |
| Free spin in 3D | Split rotation about each principal axis | keeps the size of the spin, and its energy bounded |
| Rods and pivots | Constraint solved on position and momentum each step | lengths do not creep |
| Smooth reference answers | RK4 or a higher-order adaptive method | more accurate per step, but slowly loses energy |
| Contact | see [contact.md](contact.md) | the motion has jumps |

The learner can choose Euler, leapfrog or RK4 in the solver view to see the difference. In a 1300-orbit test at the same step size, RK4 was more accurate at first but its energy error grew steadily, while leapfrog's stayed bounded and its angular momentum was exact to 15 digits.

## Step size

- Fixed within a scene, so that runs replay exactly.
- Chosen from the fastest thing in the scene: at least 20 steps per shortest oscillation or closest orbit, and within the stability limit of any grid.
- Never tied to the screen's frame rate.
- When bodies come close enough to need finer steps, the step is divided by a power of two. The rule uses only the simulation's own state, so it replays identically. Changing the step weakens leapfrog's bounded energy error, so the energy laws are tested on such scenes separately.
- Events such as impacts are found inside a step and handled at their own time.

## Error is a result

Each run can be repeated at half the step in the background. The difference is the error estimate shown to the learner. Halving the step must shrink a second-order method's error by four; that ratio is itself a test.
