# Topics and lessons

One folder per topic, for example `topics/motion/`, with one `.toml` file per lesson and a `notes.toml` for the [notebook](notebook.md). [topics/README.md](../../topics/README.md) lists the keys. The topics and their names are in `crates/core/src/topic.rs`.

Students do not have the textbook. Never send them to it: name the topic, write the formula out, and explain each letter. The scenes are built in `crates/scene/src/presets.rs`.

## Shape of a lesson

1. **Predict.** Choose an answer. Drawing the arrow or path comes later.
2. **Run.**
3. **Compare.** The reason, and what the engine measures for the law in question.
4. **Change observer.** Where it helps, watch it again from another anchor and ask what stayed the same.

A lesson can require that a law holds or fails. That is checked by the engine and by the automated tests, so a lesson cannot teach something the engine contradicts.

Text and figures are our own. `sections` says which sections of the book a lesson goes with. It is for us and never shown.
