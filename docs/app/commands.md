# Commands

Press `/` and type. Anything the mouse can do has a command. A list of commands saved as a file is a script, and saved scenes are scripts.

    create ball here -r 0.25 -m 1
    set ball1 v = (3 m/s, 4 m/s) @ truck
    view truck
    vector p = m*v
    arrow ball1 v.x
    plot K(system) @ ground
    plot v.y against r.x
    law "Momentum is conserved" system(ball1, earth) @ ground
    run 10 s

The code is `fs_scene::command`. Its table `COMMANDS` lists every command with an example. Values are written in the language of [measuring.md](measuring.md).

## Rules

- **A command happens completely or not at all.** An error says what is wrong and where, and suggests the nearest known word.
- **SI is assumed only when a command states no unit.** `-r 0.25 -m 1` is fine. `-r 25 cm -m 1` is refused, because the 1 was probably forgotten. Zero never needs a unit.
- **The echo is a command too.** It shows every value with its unit and observer, and typing it again does the same thing.
- **`@` in a new value says what it is relative to.** `-v (3, 0) m/s @ Truck` sets the velocity Truck will measure, also near the speed of light. Without `@` it is the camera, unless the camera's axes turn. Position and velocity may name different observers. `@ cm(Gold, Red)` places something relative to a centre of mass.
- **`here`** is the pointer, relative to the camera's anchor.
- **A setting is a minus right before a name**, after a space. To subtract, put a space on both sides: `r - x`.
- **Names** with spaces, or that mean something else, go in double quotes: `"Red ball"`, `"m"`.

## Building

| Command | Notes |
| --- | --- |
| `scene "Title" minkowski -step 1 ms` | Empties everything. Galilean if not said |
| `topic relativity` | The part of physics it is about, by the name of its folder in `topics/` |
| `create earth` | A real Earth, and a marker called Ground |
| `create ball Red at (0, 2) m @ Ground -v … -m … -r …` | Also `disk`, `hoop`, `box`, `polygon`, `plate`, `particle`. Optional: `-q`, `-angle`, `-omega` |
| `create particle Light at … -p (1e-27, 0) kg m/s @ Start -m 0 kg` | No mass, so it has a momentum instead of a velocity. Minkowski only |
| `create observer Truck at … -v …` | Moves freely and has no mass |
| `create point Hook on Earth at (0, 5) m` | Fixed to a body, in the body's own axes |
| `gravity`, `spring`, `rod`, `pivot`, `drag`, `field`, `collisions`, `wall` | One command for each kind of force |
| `contact -bounce 0.2 -stick 0.5 -slide 0.4` | Solid things touch and rub. `contact a to b …` sets one pair apart from the rest. `-stick` and `-slide` are the coefficients of static and kinetic friction |
| `floor on Belt -normal (0, 1) -bounce 0 -stick 0.5 -slide 0.4` | Solid ground without end, moving with its anchor |
| `settle` | Chooses the solver frame again. The last step of building a Galilean scene |

Masses and sizes are never filled in silently. A missing one is an error.

## Views

`look "All planets" at Sun -height 9.4e12 m -speed 3e7` puts a button at the corner of the scene that goes to that observer, zoom and speed. With `-trail 7e7 s` only that much of each path is drawn. It is for scenes that hold very different sizes, such as the solar system.

## Vectors

`vector p = m*v` makes a vector, and `arrow ball1 p` draws it on one object. `arrow ball1 v.x` does both. The same name again replaces it. See [your own vectors](measuring.md#your-own-vectors).

## Scripts

- One command on each line. `#` starts a comment, and `\` at the end of a line continues it.
- `let far = 2.4e11 m` names a value.
- `for i in -20 to 20: decorate tree at (12*i, 0) m @ Ground -height 3 m` repeats a command, at most 2000 times. `for y in -10, 10:` takes a list, and loops can be put inside each other.
- `run 5 s` in a script simulates before the scene is shown, up to a million steps in all.

The preset scenes are written as scripts in `crates/scene/scripts`. A test checks that each makes the same world, bit for bit, as the preset in code.

## Saving

`write_script` turns any scene, as it is at that moment, into a script that continues with the same bits. Rounding makes that impossible from measured values alone, so it adds lines such as

    state Ball -p (3.9999999999999996, 0) kg m/s

Contacts that last add `state grip` lines, with the forces the solver starts its next step from. These are the solver's private values. They are relative to its own frame, so they are not measurements, and nothing else shows them. A scene with two things of the same name cannot be saved until one is renamed.
