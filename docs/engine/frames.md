# Frames: everything is relative to something

Book sections 4.6, 5.2, 6.3 and 38.1 to 38.6.

## Vocabulary

| Term | Meaning |
| --- | --- |
| Anchor | Something to measure from: a body, a point on a body, the centre of mass of a group, a fixed marker, or an event |
| Observer | An anchor plus axes and a clock. The axes may be fixed in direction or turn with the body |
| Frame | The coordinates an observer uses |
| Solver frame | The private frame the engine calculates in |

## The rule

A vector is always *of* something and *relative to* someone, as in the book's notation u_PA: the velocity of P measured by A. The code has no function that returns a bare position or velocity. The interface always shows the "relative to" part, and changing it is one click.

Two bodies can be compared without mentioning any frame: `relative(P, A)`.

## Anchors form a tree

Each body's position is stored relative to a parent anchor. A ball on a table is stored relative to the table's surface, the table relative to the ground, the ground relative to Earth's centre. Reasons:

- **Precision.** A 64-bit position measured from the Sun resolves only about 0.03 mm at Earth's distance. Measured from the table it resolves far less than an atom.
- **Meaning.** Moving the table moves what is on it only through forces, never through the tree. Parenting is bookkeeping, not attachment.

A body can change parent at any time. Doing so must not change any relative measurement; that is law `REL-1`.

To compare two bodies, walk up to their nearest shared anchor and no further, so large offsets cancel before they are added.

## The solver frame

- It is inertial. In a Galilean scene it follows the centre of mass of everything in the scene, which no internal force can accelerate.
- It is chosen again when a scene is loaded, never exposed, and recorded only so that a replay is exact.
- `REL-2` solves the same scene from a frame moving at another velocity, and requires the same relative results.

If a scene leaves something out, such as the Sun, its solver frame is only approximately inertial. The omission is listed as an approximation with its size.

## Observers who accelerate or turn

The engine never adds fictitious forces to the simulation. It solves in the solver frame and translates for the observer. For an observer with acceleration A, turning at ω, a body at r′ with velocity u′ appears to have

    a′ = a − A − (dω/dt) × r′ − 2 ω × u′ − ω × (ω × r′)

Each term after `a` is shown as its own arrow, drawn differently from real forces, because no second body causes it (book section 6.3). This formula is Galilean. For accelerating observers in special relativity see [spacetime.md](spacetime.md).

## Which quantities change between observers

| Same for everyone | Same for inertial observers in a Galilean scene | Depends on the observer |
| --- | --- | --- |
| Rest mass, charge, proper time, which events happened | Acceleration, force, distance, time, change in internal energy | Position, velocity, momentum, kinetic energy, work, power, path shape |

In a Minkowski scene distance, time, acceleration and force also depend on the observer. What stays the same is the spacetime interval between events and the length of the energy-momentum vector.

A conserved quantity has different values for different observers but is conserved for every inertial one. Law tests therefore run for at least two observers.

## The camera

The camera is an observer with a zoom. It has no position of its own in the world. See [app/camera.md](../app/camera.md).
