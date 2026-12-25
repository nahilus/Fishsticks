# Rigid bodies, 2D first

Book chapters 10, 11 and 12.

## What "2D" means

A flat scene still describes three-dimensional things, and it has to say how. Every 2D scene declares one of two meanings:

| Meaning | The scene shows | Consequences |
| --- | --- | --- |
| **Planar** (default) | 3D objects whose centres stay in one plane | Gravity and Coulomb forces fall as 1/r². A ball is a sphere |
| **Extruded** | A cross-section of something very long | Fields fall as 1/r. Mass, charge and energy are per metre of depth |

A drawn circle is not enough to give a moment of inertia. Each body names its solid: a disk has ½mr², a sphere ⅖mr², a hoop mr². Rolling races depend on it.

A 2D gas has two directions of motion, not three, so its heat capacity and speed curve differ from the book's. The laws account for this through the number of directions d.

## State

| | 2D | 3D |
| --- | --- | --- |
| Orientation | angle | unit quaternion |
| Spin angular momentum S | one number, out of the plane | vector |
| Angular velocity | ω = S/I | ω = I⁻¹S, with I turning with the body |
| Free spin | ω constant | ω changes direction even with no torque |

S is stored and ω is derived, because S is the conserved quantity. This matters in 3D, where a tossed book tumbles while S stays fixed.

## Mass properties

Mass, centre and moment of inertia are integrated from the shape and density. The parallel-axis rule combines parts of a compound body and is checked against direct integration.

## One crate, two halves

`shared/` holds force laws, the contact solver loop and ledger entries. `flat/` holds 2D shapes and collision detection. `solid/` holds the 3D versions. Vectors that leave the crate always have three components, with z = 0 for flat scenes.

## Collision detection

Broad phase: a sorted grid. Narrow phase: direct formulas for circles and boxes, and closest-point search for convex shapes. Fast bodies are swept along their path, so nothing passes through a wall between steps. Pairs are always visited in the same order.

## Limits of "rigid"

Real bodies pass on a push at the speed of sound. The approximation list shows sound's crossing time against the contact time. Rigid bodies are not available in Minkowski scenes; see [spacetime.md](spacetime.md).
