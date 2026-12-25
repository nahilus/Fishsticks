# Solids in three dimensions

Book chapters 9 to 12. The crate is `crates/sims/solids`. It is separate from the flat bodies of [rigid-bodies.md](rigid-bodies.md), and follows the same rules for observers, books and laws.

## Shapes

Balls, blocks, cylinders, tubes, cones and any convex solid with flat faces. Mass, centre and all six moments of inertia are exact for the shape and its density. A tube has the inertia of a tube, but other things meet it as if its hole were filled.

## Spin

What is stored is the spin S and the way the solid points. ω = I⁻¹S is derived, so with nothing to twist a solid S stays the same to rounding while ω wanders. Turning is split into turns about the three principal axes. That bounds the error in energy, which falls with the square of the step.

## Where solids touch

The gap between two convex solids is the largest gap along any direction, and the same search works for faces, edges and round sides. Solids touch at one point, along an edge given by its two ends, or over an area given by its corners. The rim of a round face counts as eight corners.

## Pushes

Everything that touches or is pinned is solved together:

1. Solids that press on each other, directly or through others, form a group. The ground does not join two groups.
2. Rounds over the contacts find which of them press, stick and slide.
3. With that known, the pushes follow from equations with six unknowns for each solid, however many points it touches at. Friction turns with the direction of sliding, so a few Newton steps are needed.
4. If the answer breaks a limit, more rounds follow, and the best answer is kept.

An answer is accepted when going on does not help and it is right to 10⁻⁵ of the speeds plus 10⁻⁶ m/s, a hair's width in a minute. If none is found, friction is left out of that group for the step, and `World::solved()` is false. The app does not show this yet.

## A step

As in [contact.md](contact.md): try the whole step, stop at the moment something new is hit, give the impact its impulse, and go on. A landing too slow to bounce is not located exactly. It is held within the same flight, and the work of holding it is entered as heat.

## How well it does

Measured in 40 heaps of seven different solids falling on each other, 2.5 s each, at 1 ms steps:

| Quantity | Result |
| --- | --- |
| Energy | Balances to 0.02 % on average, and 0.2 % at worst |
| Overlap | At most 0.023 mm, for solids tens of centimetres wide |
| Steps not solved | 2 of 100 000 |
| Time on one processor core | 0.2 to 2.6 s for 2.5 s. One hard step can take 0.2 s |

Of 40 balls thrown at the pile of cans, 38 are computed faster than they happen. The other two settle into a pile that shivers for a while and lag behind. WebAssembly takes about 1.5 times as long.

## Limits

- Everyday speeds only. Nothing rigid exists near the speed of light; see [spacetime.md](spacetime.md).
- Solids do not bend, and nothing goes through a tube.
- Nothing is put to sleep: a heap at rest is solved at every step.
- Air is left out.

## Tests

`crates/laws/tests/solids.rs`: `CON-1` to `CON-6` for all 36 pairs of shapes, at the ground, on slopes and in heaps; `ROT-1`, `ROT-2`, `ROT-3` and `ROT-7`, in and out of scope, for observers that move; and deliberate bugs that must be caught.
