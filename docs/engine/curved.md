# Any spacetime

`crates/sims/curved` follows things and light through a spacetime that is given. It is the one engine of the relativity scenes, which are in `crates/app/src/spacetime`. The laws are REL-5, REL-8 and REL-12 to REL-23 in [relativity.md](../laws/relativity.md).

- **One formula makes a spacetime.** `space.rs` gives half of g^{μν}p_μp_ν for flat space, holes with and without a spin, a star, a wave of gravity, and surfaces such as a ball or a saddle. Its slopes are taken by dual numbers (`dual.rs`), so nobody works them out by hand.
- `Path` steps a geodesic by Runge and Kutta's method, with smaller steps closer in. It counts by a far clock, the clock of the map, or its own clock. The same code serves for a satellite, a ball, light, and a beetle on a saddle.
- Holes use Kerr and Schild's coordinates, which go on through the edge. That is why someone can fall in, and light from inside can be followed.
- `Frame` is one observer with a clock and three rulers. It turns what they measure into numbers of the map and back: `hovering`, `moving`, `falling`, `boosted`.
- `eye.rs` follows light back from an eye, to the sky, to glowing gas, or to nothing.
- `pair.rs` is two holes that circle and lose energy to waves, by Peters's formula. It is not a solution for the spacetime of two holes, which would take a large computer.
- Energy is not used to make a step. REL-15 checks it afterwards.
- A clock's lag is summed by itself (`behind`), since for a satellite it is a ten-billionth of the time.
- `shapes.rs` has some of the answers as integrals: how far an orbit turns, and how far light turns. The laws compare the two.
- `Sabotage` leaves out Einstein's part, or half of it, and the laws then fail.

## What is drawn

- Places near a hole use the r of the map, seen from above. Distances measured on the spot are longer.
- For far clocks nothing ever crosses the edge. In `black-hole`, a path within a hair of it counts as fallen in. In `fall-in` the clock of the map is used, and the path goes on to the middle.
- `fast-sky` has 37 real stars in the well-known figures, and the rest are made up. Their light is that of a glowing body, so its colour follows from the shift.
- `hole-picture` cools the colours of the gas down to what an eye can see. Light is followed for each dot, first in coarse squares. Streaks in the gas are made up, but turn at the right speed. Light that goes round the hole more than once is followed too.
- `dark-sky` leaves out changes in brightness and colour.
- `bent-space` draws a slice through the star as a sheet on which lengths are right. The star has the same density all through, and cannot be smaller than 9/8 of its hole's radius.
- `ripples` stretches the ring of dust by about 3 · 10²⁰ times more than is true, and says how much it truly is. After the two meet, the wave dies away as a hole of their joint mass rings. The last moment is an estimate.
- `why-fall` shows the difference between clocks in billionths of a billionth of a second. It is worked out from height and speed, since a clock's reading has too few digits.
- Satellites: the clock on the ground is taken to be at a pole, so that Earth's spin does not enter.

Not built: charged holes. Things that are all heavy, and pull on each other beyond Newton, are in [space.md](space.md), as long as gravity is weak between them.
