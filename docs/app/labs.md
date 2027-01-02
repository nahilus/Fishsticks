# Labs

A lab is a scene that is not made of bodies: a wave on a string, a gas, a field, a circuit, rays. It plugs into the app at one place, `crates/app/src/lab.rs`.

## Adding one

1. Put the simulation in its own crate under `crates/sims/` and its laws under `crates/laws/`, with tests. Neither knows about the app.
2. In `crates/app/src/<topic>.rs`, wrap it in a type that has the trait `Lab`.
3. Add a line to `LABS`: id, title, topic, and how to build it. `#id` in the address then opens it, and it appears in the catalog.
4. Add a lesson under `topics/` with that id as its `scene`, and notes to `topics/<topic>/notes.toml`: every law and every scene needs one. See [topics/README.md](../../topics/README.md).
5. Run `tools/pictures.sh <id>` for its picture. See [catalog.md](catalog.md).

## A good scene

Think as the student: it should click at the first touch.

- **From everyday life**, or it shows something nobody can see: a bicycle pump rather than a piston, a car under a storm cloud rather than a hollow conductor.
- **The main thing can be grabbed** in the picture itself. Sliders come second. What a hand moves must obey the laws too, so it goes through time at the hand's speed, and its work is counted.
- **It answers at once**, in the picture: a bulb glows, a cup fills, a listener hears a higher note.
- **It runs when it opens.** What flies away comes back.
- **One hint** says what to try first. It goes away at the first change, and lessons do not show it.
- The title says what happens, in words from outside physics.

Look at it 390 points wide as well as on a large screen.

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
| `hint` | Where to point first, in points from the corner of the view, and a sentence |
| `running` | Told each frame whether time runs, so that a hand can move things through time or just place them |
| `slots`, `place` | Icons to drag from the bar into the scene |
| `controls` | Other things in the bar at the bottom. Icons first, few words |
| `objects`, `has_objects` | A panel with everything in the scene and all that each thing is. `remove` and `make_another` are its keys |
| `saves` | How many copies to keep for rewinding: 60, or fewer if the lab is large |
| `Edit::New` | The first change of a gesture, so that one undo takes back all of it. The changes after it are `Edit::More` |

Automatic tests open every lab, look for broken laws, and play its lessons.
