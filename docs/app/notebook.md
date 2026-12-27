# The notebook

It has two pages: "Laws and equations", described here, and "Your vectors", described in [measuring.md](measuring.md#your-own-vectors).

Every law and equation in the app, sorted by topic, each with its formula, a short description, what each letter means, when it holds and scenes that show it. The text is in `topics/<topic>/notes.toml`; [topics/README.md](../../topics/README.md) lists the keys and the notation for formulas.

- **In this scene** comes first: the notes that name the open scene. In a scene of one's own, the notes on the laws that are checked.
- **At the corner of each scene** stands its main formula. Opening the description shows two more. During a lesson they are hidden, since they could give an answer away.
- **Topics** follow, in the order to learn them. Search looks through names, text, letters and formulas.
- **Every law leads here.** Clicking one in the Laws panel, at the corner of a scene or in a lesson opens its note, and Back returns.

Formulas are set by `crates/app/src/formula.rs`, everywhere they appear. `crates/session/src/note.rs` reads the notes.

Tests hold it together: every law has exactly one note with the same name, every scene has a note, every formula can be read, and no letter lacks a glyph.
