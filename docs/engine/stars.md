# Stars, galaxies and the universe

`crates/sims/stars`. The laws are AST-1 to AST-16 in [astronomy.md](../laws/astronomy.md), the scenes in `crates/app/src/stars`.

## The engine: shells of matter

`shells::Star` is one ball, cut into shells of fixed mass. Gravity pulls each shell inward, the pressure below pushes it outward, and heat leaks from shell to shell. The same code runs a star that shines, a cloud that falls in and a dead core that is fed. Only the matter differs (`matter::Matter`):

| Matter | What pushes |
| --- | --- |
| Hot gas | Heat of the particles, and light |
| Cold cloud | Gas that stays at one temperature |
| Dead | Crowded electrons, then crowded neutrons |

- A step moves the shells by their forces. Shells that rush together are stopped by an artificial pressure, which turns motion into heat, as in a shock.
- A dead core uses the gravity of Einstein for matter at rest (Tolman, Oppenheimer and Volkoff). Once a mass is inside 2GM/c², the shells there are frozen and count as the hole.
- The energy in the books is added up from motion, heat, gravity, fusion and light, each by itself. ENE-1 compares them.
- A core that has settled sleeps while thin outer shells still fall. It wakes when something changes.

## The other parts

| File | What it does |
| --- | --- |
| `balance.rs` | Stars at rest, straight from the equations of balance. The engine is checked against them |
| `life.rs`, `tracks.rs` | Brightness, size and heat of 17 stars through their lives, from tables made by COSMIC with the formulas of Hurley, Pols and Tout (2000) |
| `galaxy.rs` | Stars that move in the pull of a disc, gas and unseen matter, fitted to NGC 3198 |
| `universe.rs` | The size of space through time, and light on its way |
| `sky.rs` | Shift and faintness of a star, lines in its light, and planets that pass in front |
| `near.rs` | Sun, Moon and Earth: phases, eclipses, height of the Sun, tides |

## Limits

- A star here is a perfect ball. It does not turn or boil, and has no magnetic field.
- "Squeeze the Sun" lets heat out far faster than it really gets out, or nothing would be seen. The scene says so.
- "A cloud becomes a star" leaves out turning and magnetic fields, so there is no disc and there are no planets.
- "Make a black hole" shows the bare core. The gas around it, and so the supernova, is not worked out.
- How hard crowded neutrons push is known only roughly. We use a fit to one model, called APR4, whose heaviest star has 2.19 Suns. Measured ones reach 2.0 to 2.1.
- The unseen matter of the galaxy is a smooth ball that does not move.
- The sea in "Why the sea rises twice a day" follows the pull at once and covers the whole Earth. Real tides run round the coasts.
- Not built: stars that turn, pairs of stars, how planets are made, waves of gravity.

## Sources

The numbers are measured ones or from open papers: Asplund and others 2009 (what the Sun is made of), Hurley, Pols and Tout 2000 (lives), Read and others 2009 (neutron matter), Heger and others 2003 (how stars end), Karukes and others 2015 (NGC 3198), Knutson and others 2007 (HD 209458), Planck 2018 (the universe). The method for shells follows May and White 1966. Collins, *The Fundamentals of Stellar Astrophysics*, is a free book for more. The choice of topics follows OpenStax *Astronomy 2e*, cited by chapter only.
