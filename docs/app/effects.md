# Effects, and the experimental scenes

*Scenes → Experimental* lists scenes that share [one space](../engine/space.md). In them any object can meet any other, and the round *Effects* button opens a list with a switch for each effect. On a wide window it is open from the start.

- **The line at the top** says how far off the thing that is looked at may be. Green: within what was asked for. Purple: the same, in a world without what was switched off. Orange: no longer, and why.
- **Rough to Fine** sets how far off things may be, as a part of their size. One slider holds for all; the metres beside it are those of what was tapped.
- **Compare with nature** runs every effect beside the scene, as purple outlines with broken paths. It costs as much as the scene, so it runs only when asked for.
- **Each switch** has a line that says how far the effect would move something in the time ahead. Pale means on, but too small to matter, so left out. Off means that nothing is worked out for it.
- *Not built yet* lists effects that are only sized.
- When something comes that this engine cannot tell, time stops and the line says what and why. A warning comes before.

In the bar below:

- **Things to add.** A few are pinned for each scene (`Setup::pins`). The dots open the bar and show everything, in the same groups in every scene (`setups::GROUPS`): anything can be put anywhere.
- **Strings, springs and rods** are dropped like things. On a thing: they tie it to the nearest other one. On nothing, in a scene with a ground: to a nail in the air there. In space: they join the two that are nearest. A tap on one gives its length, its stiffness, the pull at which it breaks, and a bin (`joints.rs`). They get red as they near that pull.
- **A hinge** goes through the thing it is dropped on. It pins that to another thing in the same place, or else to the air. What hangs on a rod or a hinge swings round it when it is dragged, with all that hangs on it.
- **Zoom and speed follow what is added** (`pace.rs`). A ball among planets, or a planet beside a ball, could not be seen, so the view goes to it and time runs as fast as suits it: about what falls across the view in two seconds. *Go to it* does the same for something that was tapped, and *Back to the whole scene* undoes it. It is part of what undo and rewind bring back.
- **2D and 3D.** 2D is a map from straight above, or a view from the side for what is thrown or swings. It is offered while everything lies and moves in one plane; the physics is the same. A `Setup` with `flat` starts so.
- **The net** (`net.rs`) sinks where clocks go slower, by ΣGM/rc². Pointing at it gives what a clock loses in a year there, and how much longer a metre is. It leaves out speed and spin, says so, and is cut off where that part passes a tenth.

- **Clocks** (`einstein.rs`) puts beside each thing how far its clock is ahead of the one that is looked from: a number, and a bar to the right for ahead or to the left for behind. All bars share one scale.
- **Day and night.** With a star in the scene each planet has a lit side and a dark one. Several stars share the work by M³·⁵ over the distance squared, which is only for the look. Nothing throws a shadow on anything else.
- **Starlight** is dropped like a thing: nine rays of a star so far away that they come in straight. Its dot moves it, and the arrow of a picked one turns it. If the bend is too small to see it is drawn larger, by a round number that the card names. The dashed line leads to where the star seems to be. The middle ray is the one that is measured.

Scenes that answer a [question out of a book](examples.md) have a round *Question* button too.

Slow motion is smooth because `Lab::between` tells the scene how much of its last step to show.

The switch and everything else by hand goes through `Lab` in `crates/app/src/space`, so undo and rewind work as elsewhere. `effects.rs` is the panel; `setups.rs` has the scenes. For a new one, add a `Setup`, a function and a line in `LABS` with `Topic::Experimental`, a note, and a picture.

A lesson can use `show = ["no relativity"]`, or `no` with the name of any other effect, `all`, `net` and `clocks`.
