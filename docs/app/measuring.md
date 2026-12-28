# Measuring

## Formulas

One small language drives arrows, plots and commands. Units and vectors are checked as you type.

    m*v                         of the selected ball, by the camera's observer
    v @ truck                   the same ball's velocity, by the truck
    r(ball, bat)                separation, no observer needed
    K(system) @ ground          kinetic energy of a system, by the ground

`@` names the observer. Leaving it out uses the camera's, and the result is labelled so. In relativistic scenes `p` is the actual momentum and `m*v` is not; the panel points out the difference.

| Written | Means |
| --- | --- |
| `r v a p F K L angle omega` | Position, velocity, acceleration, momentum, net force, kinetic energy, angular momentum, angle, turning rate. These depend on the observer |
| `m q I radius heat tau U` | Mass, charge, moment of inertia, radius, internal energy gained, own clock, potential energy. These do not |
| `t @ ball` | The time on an observer's clock |
| `v(ball)`, `K(ball, earth)` | Of one object; of a system |
| `r(a, b)`, `v(a, b)`, `a(a, b)` | Of `a` measured by `b` |
| `F(a, b)` | The force on `a` by `b` |
| `system`, `system(a, b)`, `everything`, `cm(a, b)` | The chosen system, another one, every body, a centre of mass |
| `@ turning(platform)` | Axes that turn with a body |
| `(3, 4) m/s`, `v.x`, `abs(v)`, `dot`, `cross`, `unit`, `turn(v, 30 deg)` | Vectors |
| `sqrt cbrt sin cos tan asin acos atan atan2 exp ln min max mod rem floor` | Functions |
| `G c h e kB pi` | Constants, as the scene has them |

Where the usual notation could be read two ways, the language asks instead of guessing:

- `@` covers everything before it, so `v @ truck - v @ ground` needs brackets around each part.
- A unit stands right after a number or bracket, with no space around its slash. `6 N/m` is a stiffness, and `6 N / m` divides by a mass. Units multiply with a space or `·`, as in `N m`.
- `v*v` is refused in favour of `dot(v, v)` or `v^2`.
- Potential energy belongs to a set of bodies. So far it is known only for `U(everything)`.
- `F` and `a` are not worked out in Minkowski scenes yet.

## Your own vectors

Vectors are made once, in the notebook under "Your vectors": `v.x`, `p = m*v`, `F = m*a`, `r(ball, bat)`. A name before the `=` is optional. The app keeps them from one scene and one visit to the next.

- **Making one does not draw it.** Each object chooses its own: select it, then tick the vectors under the arrows button of the bar above the hotbar, in the object's panel or in the notebook. With several objects selected a tick is for all of them. The ticks belong to the scene, so they can be undone.
- **Each graph chooses too.** "Plot Ball", and the menu for what is along the foot, list the vectors that suit the ball: their size and their parts along x and y. A vector that is one part already, such as `v.x`, is one line with its sign.
- **One that names what it is about**, such as `v(ball)`, is offered on that object, and drawn once. In a scene without a ball it stays in the notebook but is not offered.
- **A part of a vector is a vector along its axis.** So `v.x`, `-v.y` and `m*v.x` can be drawn. `v.x + v.y` is refused, since its parts point in different directions: write `(v.x, v.y)`.
- **One can be made from others.** After `across = v.x` and `up = v.y`, `across + up` is `v` again. Changing one changes those made from it. One that others are made from cannot be removed.
- **The same unit has the same scale**, built-in arrows included, so `v.x` and `v.y` add up to `v` on screen. A place, such as `r`, is drawn in metres from where it is measured.
- **Names keep their meaning.** `p = 2*v` is refused, because `p` is a momentum everywhere else. In other formulas `p` still means the actual momentum, not your definition.
- **A saved scene carries the vectors it draws.** Whoever opens it sees them under "Only in this scene", and Keep adds one to their own list. If both have one of the same name, the scene's is used there.
- What is measured along axes that turn is turned back for whoever is looking. Mixing it with axes that do not turn is refused.
- They are drawn in scenes made of bodies, not in the labs. In flat scenes a vector out of the page has a size in the list but no arrow.

The code is `fs_scene::Vectors` and `crates/app/src/vectors.rs`.

## Reading formulas

The code is the crate `fs-expr`, which knows the language, and `fs_scene::command::Formula`, which ties it to a world. A formula is parsed once, which finds its objects and checks its units, and can then be evaluated at any moment.

## Views

- **Forces:** each force on a body, by cause and by the other body. Fictitious ones dashed.
- **Energy:** the terms of Eq. 8.2 for the chosen system, with numerical error on its own line.
- **Solver** (planned): the same scene under different methods and step sizes.
- **Approximations:** each one in use, what it replaces and its error now.

## Graphs

- Resting the pointer on a graph shows the value and the time of the nearest point. A finger does the same while it slides, and the numbers stay after it is gone.
- **Any graph can be against something other than time.** Its foot is a button with the name of what is there. In a scene of bodies it offers what can be plotted about any body, relative to the camera's observer; in a lab, the other readings. Both numbers are taken at the same step, and a moment at which either has no value is left out. Changing it runs the same steps again, so the graph covers the whole run.
- Against time, a line marks the present moment. Otherwise a yellow dot does, the nearest point on the screen is read, and its time is given too.
- In the field, or as a command: `plot v.y against r.x`.
- A click goes to that moment of the run. A touch only reads, because it would otherwise stop the scene each time.
- The button with two arrows shows one graph large. The scene goes on behind it. Esc, the cross or a click outside closes it.
- Both axes choose units that keep their numbers short, such as ns, or × 10⁻²¹ J. Their lines are at 1, 2 or 5 times a power of ten.
- Graphs that a scene draws itself, such as pressure against volume in the engine, are read the same way: call `plots::reading` where the graph is drawn. A finger that reads one does not move the view.

The code is `crates/app/src/plots.rs`, and `fs_session::Plot` for bodies. What can be along either side is a `plots::Choice`.

## The side panel

- On the right, or below the scene in a narrow window. Its edge can be dragged. The scene zooms so that what was in view stays in view.
- Nothing in it may be wider than its room: one row that is too wide pushes the right side of everything after it out of sight, graphs too. Rows wrap, or use `panels::row`. Tests open every panel in every scene, every lesson step and every note at the narrowest width.

## Law panel

Lists the laws for this system and observer. Each shows one of:

| State | Example |
| --- | --- |
| Holds | Momentum: changes by 0 ± 3 × 10⁻¹⁵ of its size |
| Holds within an approximation | Range formula: 0.0003% off, constant g allows 0.001% |
| Does not apply | In its own section, "Does not apply here", under the laws that hold |
| Broken | A bug in Fishsticks. Offers to save a report |

A law that does not apply gives its reason in whole sentences for a student: what the law needs, then, from the word "Here", what is different in this scene. It has no coloured dot, since nothing is wrong. The reasons are written where each law is checked, in `crates/laws/src`.

Each law shows its formula. Clicking one opens it in the [notebook](notebook.md). Codes such as `MOM-2` are for the code and these documents, and never shown to students.

## How long an arrow is

- One scale for each kind of arrow, so a longer arrow always means more.
- The scale stays the same while things speed up, stop and turn round. An arrow that shrinks to nothing at the top of a throw grows again just as it shrank.
- It changes only when the longest arrow has been under 45 points for 2.5 seconds, or over 240 points for 0.6 seconds. Then it glides.
- For something that starts from rest, the velocity arrow shows where it would be after 0.3 seconds of watching.
- No arrow is drawn longer than 300 points, so a sudden hit does not shrink all the others.
