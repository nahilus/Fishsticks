# Questions out of a book

A scene of the [shared space](../engine/space.md) can answer a question from a textbook by itself. The round *Question* button opens a card with the question, what was measured in the scene beside the book's answer, and the solution one step at a time.

| Scene | Section | Book's answer |
| --- | --- | --- |
| `into-the-stands` | 4.3, a tennis ball | 3.79 s, 26.5 m/s |
| `flat-bend` | 6.3, a car in a flat bend | 1125 N, 0.13 |
| `let-go` | 8.3, a pendulum | 1.62 m/s |

- **The book** is University Physics, volume 1, by OpenStax, in the edition of 2016, which is under CC BY 4.0. Only the question is quoted, word for word but for what points to figures, with section, link and licence. The solution is in our own words. The current edition and Serway are not to be copied.
- **Two worlds.** *As in the book* has no air. *With air* adds it. Both start the scene again. The ground is the real Earth, round and pulling from its middle, made as heavy as 9.80 m/s² asks for. That moves the answers by about a part in a hundred thousand.
- **Measured** means read off the simulation (`SpaceLab::measure`): the moment within a step at which the ball passes 10 m, the push on the tyres, the speed at the lowest point. Never the formula.
- **Tested** in `crates/app/src/space/mod.rs`. In the world of the book the scene must agree with the exact formula and round to what is printed. With air it must differ in the way it should. The least friction for the car is found by trying, not by asking for the force.
- If something was changed by hand, the card says that the book's answer may not fit any more.

Books have mistakes. The 2016 edition gives 53.1° below level for the ball, but 15.9 m/s down and 21.2 m/s along make 36.9°. `Answer::slip` strikes such a number out and says why.

For a new one: write an `Example` in `examples.rs`, a `Setup` that starts it, what to measure, and a test.
