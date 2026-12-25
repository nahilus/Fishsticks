# Building a scene

- **Add** puts a ball, box, beam, disc, hoop, triangle or hexagon where you click, at rest for the current observer.
- **Join** connects two points with a spring or rod, or pins one point. An end on an empty place moves with the camera's anchor. Joins act instantly, so they are not offered near light speed.
- Drag to move while paused. Click for properties, with units on every field.
- Position and velocity fields say what they are relative to. Typing "3 m/s" for a ball means 3 m/s relative to the observer named beside the field.
- Planned: handles to resize, and a hotbar that changes with the environment.
- Planned: dropping an object on another makes that one its anchor. This is bookkeeping only and never glues them together.
- Planned: snapping is to the current observer's grid.

## Choosing an environment

A new scene starts near Earth, with a real Earth under it. Changing environment lists what the change does: which objects or forces it cannot keep, and which laws come and go. See [environments.md](../environments.md).

## System boundary

Tick objects in the Laws or Energy panel to make a system. Energy, momentum and law readouts are for that system. Adding Earth to the system around a falling ball turns "momentum changes" into "momentum is conserved".

## Surfaces

With nothing selected, the Object panel lists the bounce and friction of everything that can touch. A scene without contact offers to make its objects solid.

## Edits

Every change is an edit that knows its inverse. Edits during a run are stamped with the step number and entered in the ledger as an outside action.
