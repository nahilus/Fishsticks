# Engine principles

The engine computes what the equations say and then proves it with physical laws. Five ideas shape everything else.

## 1. Laws are the tests

A law is an object in the code with an equation, a scope and a measured residual. See [testing.md](testing.md) and [the law list](../laws/README.md).

- Every law states when it applies. The engine works out whether the conditions are met from the scene, rather than trusting a label.
- A law outside its scope is also tested: it must fail, and by the amount theory predicts. Kinetic energy must *not* survive an inelastic collision.
- The same laws run in automated tests and live in the app, where the learner can watch them.

## 2. Everything is relative

There is no absolute position, velocity, rest or energy, so the engine has no way to ask for one. Every measurement names what is measured and who is measuring. The camera is one more observer. See [frames.md](frames.md).

The computer still has to pick some coordinates to calculate in. That choice is called the solver frame. It is private, it has no physical meaning, and a test proves it does not matter: the same scene solved in another inertial frame must give the same relative results.

## 3. Actual equations, named approximations

The default is the most complete equation the engine supports for that environment. Every simplification is a named model that carries:

- the equation it replaces,
- the condition under which it is good,
- an estimate of its error, evaluated from the current state.

Examples: constant g replaces GMm/r²; p = mu replaces p = γmu; a rigid body replaces a deformable one. The app can list every approximation active in a scene and its current size. See [interactions.md](interactions.md).

## 4. Momentum first

A body stores momentum, not velocity. Velocity is derived from momentum by the spacetime in use. This one choice lets the same stepping code serve Newton and Einstein, and lets mass change as it does in a rocket. See [state.md](state.md).

## 5. Room for advanced physics from the first commit

| Seam | First version | Later, without redesign |
| --- | --- | --- |
| Spacetime | Galilean, then Minkowski | Curved spacetime given by a metric |
| Dimensions | 2D motion of 3D things | Full 3D |
| Interactions | Pair forces | Fields that carry energy and momentum and travel at c |
| Conserved quantities | Energy, momentum, angular momentum, charge | Baryon and lepton number, probability |
| State | Particles and rigid bodies | Fields on grids, wave functions |
| Time | One shared time | Each clock keeps its own proper time |

## What the engine does not claim

It is not a theory of everything. Quantum mechanics and general relativity are separate environments, and the engine refuses to combine models whose assumptions contradict each other. [environments.md](../environments.md) lists the allowed combinations.
