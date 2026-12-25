# Time, saving and replay

## Three kinds of time

| Time | Meaning |
| --- | --- |
| Step number | Whole number counted by the solver. The only time used for storage |
| Coordinate time | Step number × step size, in the solver frame |
| Proper time | What a clock on a body reads. Kept per body |

The timeline on screen shows the camera observer's own time. In a Galilean scene all three agree. In a Minkowski scene moving the camera to another observer changes which events are "now"; see [spacetime.md](spacetime.md).

## A run is a recipe

A run is a starting state, a seed, the engine version, and the learner's edits stamped with step numbers. Replaying the recipe on the processor gives bit-identical results on every machine. Rewinding loads the last saved state and steps forward.

A saved state includes everything the next step reads: bodies, contact impulses kept from the last step, random generator, anchor tree and solver frame, ledger totals. A missing item shows up as a failed replay test.

## Exactness rules

- `libm` for sine, cosine and roots of other orders; no fused multiply-add unless written explicitly.
- Fixed visiting order for bodies and pairs. Threads split the work but never change the order of a sum.
- Graphics card simulations replay closely, not exactly. They are tested on averages.

Bit-identical means the same recipe in the same solver frame. Two different frames agree only within the method's error, which `REL-2` measures.

## Worldlines

Minkowski scenes also record each body's path as events with position, momentum and proper time, joined by smooth curves. This record is what observers cut through. It is rebuilt from the recipe, so it need not be saved in files.

## Rewind and laws

A law check covers an interval. If the learner rewinds and edits, the ledger rewinds too, and checks restart from the edit. The edit itself is entered as an outside action.
