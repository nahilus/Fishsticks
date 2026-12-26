# Near a black hole

`crates/sims/holes` follows things and light near one round mass that does not spin. The laws are REL-12 to REL-15 in [relativity.md](../laws/relativity.md), the scenes in `crates/app/src/modern`.

- `Path` solves the geodesic equations of Schwarzschild's spacetime in the time of far clocks, by Runge and Kutta's method, with smaller steps closer in. The same code serves for a planet, a satellite and light.
- Energy is not used to make a step. REL-15 checks it afterwards.
- A clock's lag is summed by itself (`behind`), since for a satellite it is a ten-billionth of the time.
- `shapes.rs` has the same answers as integrals: how far an orbit turns, and how far light turns. The laws compare the two. Far out, both must approach the simple formulas.
- `Sabotage::Newton` leaves out Einstein's part, and the laws then fail.

## What is drawn

- Places use Schwarzschild's r and angle, seen from above. Distances measured on the spot are longer than drawn close to the hole.
- For far clocks nothing ever crosses the edge. A path that is within a hair of it counts as fallen in.
- The sky behind a hole is worked out for someone who hovers. Changes in brightness and colour are left out, and the sky is made up.
- Satellites: the clock on the ground is taken to be at a pole, so that Earth's spin does not enter.
- Not built: holes that spin, two holes, waves of gravity.
