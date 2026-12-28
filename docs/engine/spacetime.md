# Spacetime

A scene has exactly one spacetime. It answers four questions, and nothing else in the engine may answer them: how momentum gives velocity, how energy follows from momentum, how fast a clock runs, and how one observer's events become another's.

| | Galilean | Minkowski | Curved |
| --- | --- | --- | --- |
| Book | 4.6, 38.1 | 38.3 to 38.8 | 38.9, beyond the book |
| Velocity | p/m | p/(γm) | from the metric |
| Kinetic energy | p²/2m | (γ − 1)mc² | from the metric |
| Clock rate dτ/dt | 1 | 1/γ | from the metric |
| Change of observer | r′ = r − vt, t′ = t | Lorentz transformation, Eq. 38.11 | local only |
| Speed limit | none | c | c, locally |
| Build stage | 1 | 4 | 13 |

## Which one a scene uses

Mechanics scenes use Galilean spacetime, declared as an approximation. The engine shows its size, ½(u/c)² for the fastest relative speed, and warns when it passes the scene's tolerance. The learner can switch a compatible scene to Minkowski and see what changes.

Some things cannot exist in Minkowski spacetime, and the engine says so instead of guessing:

- **Rigid bodies.** A push would travel through one faster than light. Extended objects are sets of particles or, when they do not accelerate, rods with a stated rest length.
- **Newton's gravity and other forces that act instantly at a distance.** Use fields, or general relativity.
- **Contact rules based on speed ratios.** Collisions use conservation of the energy-momentum vector.

## Observers in Minkowski spacetime

Two observers in relative motion disagree about which events are simultaneous (Example 38.5). So "the scene now" depends on the observer, and the engine cannot simply shift one snapshot. It keeps each body's **worldline**, the record of its events, and answers two different questions:

- **Now for this observer.** Cut each worldline with the observer's surface of constant t′. Length contraction and time dilation appear by themselves; no code shrinks anything.
- **What this observer sees.** Cut each worldline with the observer's past light cone. This adds the light travel time, the Doppler shift and the visual rotation of fast objects.

The camera offers both, clearly labelled.

An event that is "now" for a moving observer can lie ahead of the solver's own time by up to vL/c², for a scene of half-width L. The solver therefore runs ahead of the display by that much. "What is seen" needs only the past.

An accelerating observer is given, at each moment, the inertial frame moving with them at that moment. Its "now" is not reliable beyond a distance of about c²/a, so the display fades there.

## Light

Light is a particle or a wave moving at c for every observer. In Minkowski scenes, light clocks and signals are ordinary objects, not effects drawn on top.

## Curved spacetime

A curved scene supplies a metric g(x). Free bodies follow geodesics. There are metrics for a round mass, a hole that spins, a star and a wave of gravity, for small test bodies and light. See [curved.md](curved.md). Checks: orbits shift by 6πGM/(c²a(1 − e²)) per turn, light bends by 4GM/(c²b), clocks at rest run at √(1 − 2GM/rc²), and everything approaches Newton far away. Solving for the metric itself is out of scope.

To leave room for this now, code outside the `spacetime` module may not add positions together, assume distances are straight lines, or assume one shared time.
