# Topics and lessons

One folder per topic, for example `topics/motion/`, with one `.toml` file per lesson and a `notes.toml` for the [notebook](notebook.md). [topics/README.md](../../topics/README.md) lists the keys. The topics and their names are in `crates/core/src/topic.rs`.

Students do not have the textbook. Never send them to it: name the topic, write the formula out, and explain each letter. The scenes are built in `crates/scene/src/presets.rs`.

## The course

`topics/course.toml` is what Learn shows: twelve units in order, from motion to the universe, with 53 lessons on the ideas that matter most. It is written for high school students, so it takes nothing for granted that no earlier lesson has said.

A lesson that is not in the course is still there. Learn offers it while its scene is open, under "Questions about the open scene".

Finished lessons get a tick, which the app remembers between visits.

To add a lesson to the course, give it the keys that [topics/README.md](../../topics/README.md) lists for the summary, and add its id to a unit. A test checks that every lesson in the course is complete.

## Shape of a lesson

1. **Predict.** Choose an answer. Drawing the arrow or path comes later.
2. **Run.**
3. **Compare.** The reason, and what the engine measures for the law in question.
4. **Change observer.** Where it helps, watch it again from another anchor and ask what stayed the same.

5. **Remember.** The last page has two to four sentences to keep, an example with numbers, the formulas, and something to try by hand.

Each answer must be visible. When the scene does not show it by itself, `then` sets the scene up once the question is answered, and `see` moves the picture. Go through a new lesson in the app and look, because no test can tell.

A lesson can require that a law holds or fails. That is checked by the engine and by the automated tests, so a lesson cannot teach something the engine contradicts.

Text and figures are our own. `sections` says which sections of the book a lesson goes with. It is for us and never shown.
