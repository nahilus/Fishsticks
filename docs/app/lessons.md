# Topics and lessons

One folder per textbook chapter, for example `topics/04-motion-in-two-dimensions/`, with one `.toml` file per lesson. [topics/README.md](../../topics/README.md) lists the keys. The scenes are built in `crates/scene/src/presets.rs`.

## Shape of a lesson

1. **Predict.** Choose an answer. Drawing the arrow or path comes later.
2. **Run.**
3. **Compare.** The reason, and what the engine measures for the law in question.
4. **Change observer.** Where it helps, watch it again from another anchor and ask what stayed the same.

A lesson can require that a law holds or fails. That is checked by the engine and by the automated tests, so a lesson cannot teach something the engine contradicts.

Text and figures are our own. Cite the book by section number only.
