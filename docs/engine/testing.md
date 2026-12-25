# Testing with laws

## Four kinds of tolerance

A law cannot simply hold "to 1%". What counts as passing depends on why it might be off.

| Kind | Passes when | Example |
| --- | --- | --- |
| **Rounding** | The error is within a small multiple of 64-bit rounding × number of steps × size of the terms | Momentum from pair forces |
| **Converging** | The error shrinks at the method's known rate when the step halves, and is below the scene's limit | Energy with leapfrog |
| **Statistical** | The result is within 5 standard errors, with a fixed seed and a stated number of samples | Ideal gas pressure |
| **Limiting** | The error is no bigger than the active approximation's own estimate | Constant g against GMm/r² |

Rounding and converging tests catch different mistakes. A wrong equation can still conserve momentum exactly, and a wrong step size can still give a plausible energy.

## Each law is tested five ways

1. **In scope it holds**, in every environment that lists it.
2. **Out of scope it fails, by the right amount.** An inelastic collision must lose ½μ(1 − e²)v², not merely "some energy".
3. **For at least two observers**, one of them moving. For laws that need an inertial observer, an accelerating one must see the failure that the fictitious terms predict.
4. **Under sabotage.** A deliberate bug, such as a force applied to one body only, must make it fail. A law that cannot fail is not a test.
5. **On random scenes** from a fixed seed, not only hand-made ones.

## Other tests

- **Known solutions:** projectile, orbit, oscillator, rolling, uniform-field motion at any speed.
- **Declared symmetries:** shift, turn, delay and mirror each interaction.
- **Two routes:** where a result can be reached two ways, such as force from −dU/dx and force directly, compare them.
- **Replay:** save, restore and rerun; compare every bit, on desktop and in WebAssembly.
- **Rapier:** as a sanity check on stacking behaviour only. It is never the authority on physics.

## How the test for a scene is built

    environment → interactions → declared properties → laws in scope
                                                     → laws out of scope, with expected failure

Adding an interaction brings its laws with it. No one writes the full list by hand. [environments.md](../environments.md) names the main laws each environment must turn up, and a test checks that it does.

## In the app

The same checks run live for the system and observer the learner picks. A law shows one of: holds, holds within a stated approximation, does not apply (and why), or **broken**. Broken means a bug in the engine, and the app offers to save the scene as a report.

## A stage is finished when

- every law listed for its environments passes all five ways,
- the error estimate shown to the learner is at least as large as the true error on the known solutions,
- results match on desktop and in the browser.
