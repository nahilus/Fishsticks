# Questions out of a book

A scene of the [shared space](../engine/space.md) can answer a question from a textbook by itself. The round *Question* button opens a card with the question, what was measured in the scene beside the book's answer, and the solution one step at a time.

| Scene | Section | Book's answer |
| --- | --- | --- |
| `into-the-stands` | 4.3, a tennis ball | 3.79 s, 26.5 m/s |
| `flat-bend` | 6.3, a car in a flat bend | 1125 N, 0.13 |
| `let-go` | 8.3, a pendulum | 1.62 m/s |
| `crossing` | 9.5, a car and a truck that lock | 33.3 km/h |
| `lost-wheel` | 11.1, a wheel that rolls into a basin on Mars | 9.63 m/s |
| `space-station` | 13.4, the space station | 7.67 km/s, 5550 s |
| `measure-gravity` | 15.4, gravity from a pendulum | 9.83 m/s² |
| `mercury` | Astronomy 24.3, the oval of Mercury | 43″ a century |
| `orbit-clocks` | Astronomy 24.4, a GPS clock | 38 µs a day |
| `past-the-sun` | Astronomy 24.3, light at the edge of the Sun | 1.75″ |

- **The book** is University Physics, volume 1, by OpenStax, in the edition of 2016, which is under CC BY 4.0. Only the question is quoted, word for word but for what points to figures, with section, link and licence. The solution is in our own words. The current edition and Serway are not to be copied.
- **For relativity** the numbers are from Astronomy, by OpenStax, in the edition of 2017 under CC BY 4.0. It has no worked questions on them, so the question is ours, and the card says so. These scenes start with Einstein, and the other button leaves relativity out (`Example::starts_real`).
- **Two worlds.** *As in the book* leaves out what the book does (`Example::leaves`): air, or for the space station the bulge of Earth. The other button puts it back. Both start the scene again. The ground is the real Earth, round and pulling from its middle, made as heavy as 9.80 m/s² asks for. That moves the answers by about a part in a hundred thousand.
- **Measured** means read off the simulation (`SpaceLab::measure`): the moment within a step at which the ball passes 10 m, the push on the tyres, the speed at the lowest point. Never the formula.
- **Tested** in `crates/app/src/space/mod.rs`. In the world of the book the scene must agree with the exact formula and round to what is printed. In the real world it must differ in the way it should. The least friction for the car is found by trying, not by asking for the force.
- If something was changed by hand, the card says that the book's answer may not fit any more.

Books have mistakes. The 2016 edition gives 53.1° below level for the ball, but 15.9 m/s down and 21.2 m/s along make 36.9°. For the crash it gives 59° east of north, but that is north of east. For the space station it takes Earth 10 km larger for the time than for the speed: 5550 s where the same size gives 5540 s. `Answer::slip` strikes such a number out and says why.

For a new one: write an `Example` in `examples.rs`, a `Setup` that starts it, what to measure, and a test.
