# Building a scene

The hotbar is the row of icons at the bottom: seven shapes, then a spring, a rod and a pin.

- **Drag** one onto the scene, or tap it (keys 1 to 0) and tap a place. A new object starts at rest for the current observer, and moves to the nearest free place if something is in the way.
- **Join** by dragging from one end to the other, or tapping each. An end on an empty place moves with the camera's anchor. A pin holds the point it is put on.
- What a scene cannot have is grey, and tapping it says why. Joins act instantly and nothing is rigid near light speed, so only balls are offered there.
- In a narrow window an open panel takes the hotbar's place.

## Handles

Selecting an object while paused shows its handles. Drag the object itself to move it.

| Handle | Does |
| --- | --- |
| Corner | Resizes evenly. The opposite corner stays |
| Side | Changes one dimension. The opposite side stays |
| Round arrow | Turns it. Catches at every 15° |
| Straight arrow | Throws it: the arrow is its velocity, as this observer measures it |

- The number that changes is shown while dragging, in steps that suit the zoom. Mass stays the same.
- One gesture is one undo. Dragging back to the start changes nothing.
- An edit is made completely or not at all. It never leaves two solid objects overlapping or a rod stretched: what is joined comes along, and a pendulum swings on its rod. The rules are in `crates/sims/bodies/src/arrange.rs`.
- Dragging an object while the scene plays pauses it.

The bar above the hotbar names the selection: mass, all its values, see everything relative to it, make another, choose [vectors](measuring.md#your-own-vectors) to show, remove.

- Position and velocity fields say what they are relative to. Typing "3 m/s" for a ball means 3 m/s relative to the observer named beside the field.
- Planned: a hotbar that changes with the environment, and dropping an object on another to make that one its anchor.

## Choosing an environment

A new scene starts near Earth, with a real Earth under it. Changing environment lists what the change does: which objects or forces it cannot keep, and which laws come and go. See [environments.md](../environments.md).

## System boundary

Tick objects in the Laws or Energy panel to make a system. Energy, momentum and law readouts are for that system. Adding Earth to the system around a falling ball turns "momentum changes" into "momentum is conserved".

## Surfaces

An object's values end with the bounce and friction of everything that can touch. Objects in a new scene are solid. Adding something to a scene without contact makes it solid, unless things there already overlap.

## Edits

Every change is an edit that knows its inverse. Edits during a run are stamped with the step number and entered in the ledger as an outside action.
