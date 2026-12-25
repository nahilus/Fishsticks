# Topics and lessons

One folder per textbook chapter, for example `topics/04-motion-in-two-dimensions/`, holding `topic.toml`, `scenes/` and `lessons/`.

`topic.toml` names the environment, the laws the topic teaches by ID, and what to learn first.

## Shape of a lesson

1. **Predict.** Draw the arrow or path, or choose which law will hold.
2. **Run.**
3. **Compare.** The guess is drawn over the result, with the numbers.
4. **Change observer.** Where it helps, watch it again from another anchor and ask what stayed the same.

A lesson can require that a law holds or fails. That is checked by the engine and by the automated tests, so a lesson cannot teach something the engine contradicts.

Text and figures are our own. Cite the book by section number only.
