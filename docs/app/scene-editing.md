# Building a scene

- Drag from the hotbar onto the grid. The hotbar changes with the environment.
- Handles resize; right-click opens properties, with units on every field.
- Position and velocity fields say what they are relative to. Typing "3 m/s" for a ball means 3 m/s relative to the observer named beside the field.
- Dropping an object on another makes that one its anchor. This is bookkeeping only and never glues them together.
- Snapping is to the current observer's grid.

## Choosing an environment

A new scene starts near Earth, with a real Earth under it. Changing environment lists what the change does: which objects or forces it cannot keep, and which laws come and go. See [environments.md](../environments.md).

## System boundary

Lasso objects to make a system. Energy, momentum and law readouts are for that system. Dragging Earth into the boundary around a falling ball turns "momentum changes" into "momentum is conserved".

## Edits

Every change is an edit that knows its inverse. Edits during a run are stamped with the step number and entered in the ledger as an outside action.
