# The app

Fishsticks lets a learner build a scene, run it, and look inside it: every force, field, wave and energy can be drawn, plotted or read as a number, always relative to a chosen observer.

| File | Section |
| --- | --- |
| [scene-editing.md](scene-editing.md) | Hotbar, handles, selection, system boundary |
| [camera.md](camera.md) | Anchoring the view, zoom, moving between observers |
| [timeline.md](timeline.md) | Play, step, rewind, undo |
| [measuring.md](measuring.md) | Arrows, plots, formulas, the live law panel |
| [commands.md](commands.md) | Command line and scripts |
| [catalog.md](catalog.md) | Every scene with a picture, search, scenes by other people |
| [effects.md](effects.md) | Experimental scenes, and a switch for each effect |
| [examples.md](examples.md) | Questions out of a book that a scene answers |
| [lessons.md](lessons.md) | Topics, scenes and predict-run-compare |
| [notebook.md](notebook.md) | Every law and equation, and how formulas are set |
| [ask.md](ask.md) | Questions answered with passages, laws and scenes |
| [updates.md](updates.md) | New versions of the desktop app, and publishing them |
| [labs.md](labs.md) | Plugging in simulations that are not made of bodies |
| [rendering.md](rendering.md) | Drawing, shaders, graphics card use |
| [platforms.md](platforms.md) | Desktop, browser, headless |

Look and feel carried over from the first version: light grid in metres, floating controls at the top left, a shape hotbar at the bottom, round green and yellow buttons on the right, and a dark timeline that compresses towards its edges.

Icons are painted as lines in `crates/app/src/icons.rs`; each has a name shown on hover. Words stay where an icon alone would be a riddle, such as *Relative to Truck*.

Mouse, commands and lessons all send the same edits to the same scene. None has a private way in.
