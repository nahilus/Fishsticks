# The catalog of scenes

The round *Scenes* button on the left fills the window with every scene in `PRESETS` and `LABS`: a picture and a title each, under their topics in the order to learn them. The open scene waits behind it, and has a green edge in the list. Escape or the cross goes back.

- **Search** looks through titles, topics and the names of the laws and equations that go with a scene in the [notebook](notebook.md). Only if that finds nothing does it look through what the notebook says about them.
- **Topics** at the top show one topic alone.
- **Experimental** holds the scenes of the [shared space](effects.md), with topic `Experimental`. A search under *All scenes* finds them too.
- **By other people** is an empty tab for now. It is kept for scenes that people share. Nothing is sent or fetched yet.

The menu beside the title of a scene is for scenes of one's own: a new one, saving, opening and sharing.

## Pictures

`crates/app/pictures/<id>.png`, 448 by 280, are built into the app by `crates/app/build.rs` and read when they first come into view.

    tools/pictures.sh             all of them
    tools/pictures.sh truck gas   only these

It opens each scene without its controls, runs it for two seconds and keeps what is on screen. A scene that shows little then, or is small in its view, has its own time and zoom in `crates/app/src/pictures.rs`. Look at the picture before committing it.

A test fails for a scene without a picture. Take a new picture when a scene changes its looks.
