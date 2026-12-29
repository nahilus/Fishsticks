# Effects, and the experimental scenes

*Scenes → Experimental* lists scenes that share [one space](../engine/space.md). In them any object can meet any other, and the round *Effects* button opens a list with a switch for each effect. On a wide window it is open from the start.

- **The line at the top** says how far off the picture may be. Green: within what was asked for. Orange: no longer, and why. Purple: someone switched off an effect that matters here.
- **How exact?** sets the wanted precision in metres.
- **Each switch** has a line that says how far the effect would move something in the time ahead. Pale means on, but too small to matter, so left out.
- **Purple outlines** show where things would be with every effect, once one that matters is switched off. Their paths are broken lines.
- *Not built yet* lists effects that are only sized.

The switch and everything else by hand goes through `Lab` in `crates/app/src/space`, so undo and rewind work as elsewhere. `effects.rs` is the panel; `setups.rs` has the scenes. For a new one, add a `Setup`, a function and a line in `LABS` with `Topic::Experimental`, a note, and a picture.

A lesson can use `show = ["no relativity"]`, or `no` with the name of any other effect, and `all`.
