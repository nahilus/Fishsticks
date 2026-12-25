# Labs

A lab is a scene that is not made of bodies: a wave on a string, a gas, a field, a circuit, rays. It plugs into the app at one place, `crates/app/src/lab.rs`.

## Adding one

1. Put the simulation in its own crate under `crates/sims/` and its laws under `crates/laws/`, with tests. Neither knows about the app.
2. In `crates/app/src/<topic>.rs`, wrap it in a type that has the trait `Lab`.
3. Add a line to `LABS`: id, title, topic, and how to build it. `#id` in the address then opens it, and it appears in the scene menu.
4. Add a lesson under `topics/` with that id as its `scene`, and notes to `topics/<topic>/notes.toml`: every law and every scene needs one. See [topics/README.md](../../topics/README.md).

## What the app does for a lab

Play, step, speed, rewind, undo, zoom and pan, the timeline, the Laws panel, plots of its `readings`, and lessons. Rewinding copies the lab now and then and steps on from a copy, so a step must give the same bits each time.

## What a lab does

| Part | Rule |
| --- | --- |
| `laws` | Every law since the last change by hand, each with its scope, as in [testing.md](../engine/testing.md) |
| `observer`, `observers`, `look_from` | Whom everything is relative to, by name, and the others to choose from |
| `draw` | `camera` turns metres into points from the corner of the view. Drawing on the graphics card goes in as a paint callback |
| `touch` | Return `Some` when the pointer holds something of yours. Otherwise the view moves. A drag begins after a few points of movement, with `Down` where the pointer first went down. A tap is `Down` and `Up` |
| `pointer` | For a lab with a camera of its own, such as a 3D one: it sees everything the pointer does first, and `Some` keeps the app from panning or zooming. Such a lab ignores `camera` |
| `slots`, `place` | Icons to drag from the bar into the scene |
| `controls` | Other things in the bar at the bottom. Icons first, few words |
| `Edit::New` | The first change of a gesture, so that one undo takes back all of it. The changes after it are `Edit::More` |

Automatic tests open every lab, look for broken laws, and play its lessons.
