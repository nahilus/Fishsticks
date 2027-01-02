# Roadmap

The engine comes first. A stage is finished when its laws pass on desktop and in the browser, as set out in [testing.md](engine/testing.md).

| Stage | Builds | Finished when |
| --- | --- | --- |
| **1. Foundations** | `core`: observers, anchor tree, Galilean spacetime, ledger, law harness, leapfrog, replay. Free particles only. No window | REL-1, REL-2, REL-4, MOT-1 and MOM-2 pass; sabotage is caught; replay is bit-identical |
| **2. Forces** | Gravity with a real Earth, springs, drag, rods and pivots, the approximation list | GRA-1 to 7, OSC-1 to 4, ENE-1 to 4 and 6, MOT-2 to 7, MOM-3 and 4 pass |
| **3. First view** | Window and browser: grid, relative camera, arrows with "relative to", timeline, live laws | A ball in a moving truck can be watched from the truck and the road |
| **4. Observers** | Turning and accelerating observers; Minkowski spacetime, worldlines, light signals, uniform E and B | REL-3 to REL-11 and MAG-1 pass; twins and light-clock scenes work |
| **5. Contact in 2D** | Shapes, impact, friction, stacks | CON-1 to 6, ENE-5, ROT-1, 2, 4 to 6 and 8 pass |
| **6. Lab tools** | Formulas, plots, commands, files, topics, lessons | Chapters 2 to 13 and relativity each have a scene. **First release** |
| **7. Waves** | 1D and 2D grids, first compute shaders | OSC-5, WAV laws; desktop speed target |
| **8. Heat, gases, fluids** | Particles on processor and graphics card | THE, KIN, FLU laws |
| **9. Fields** | Charges, currents, induction, 3D camera | ELE and MAG laws |
| **10. Objects in 3D** | 3D shapes, spin, contact, editing | ROT-3 and ROT-7; CON laws again in 3D |
| **11. Circuits** (on hold, light goes first) | Network solver and builder | CIR laws |
| **12. Light** | Rays, and Maxwell on the grid | OPT laws |
| **13. Modern physics** | Quantum grid, decay, reactions, orbits near a black hole | QUA and NUC laws, REL-12 to REL-15 |

Relativity is stage 4 rather than last on purpose. Building contact, plots and lessons on top of observers is easy; adding observers underneath them later is not.

## Built so far

Stages 1 to 6. In stage 5 the elastic contact method, which gives Newton's cradle its true answer, is still to come.

Stage 7: OSC-5 and WAV-1 to 7 pass, and seven scenes use them. The desktop speed target is met: 539 steps a second at 4096² on an RTX 4070, as [waves.md](engine/waves.md) says.

Stage 8: gases of molecules, conduction, engines, floating, pipes and flowing liquid, with the THE, KIN and FLU laws, six scenes and six lessons. The gas also runs on the graphics card: 1,526 steps a second for a million molecules on an RTX 4070, as [gas.md](engine/gas.md) says. No scene uses that yet. The round pipe has laws but no scene.

Stage 9: charges, currents, metal, magnets, induction and a 3D camera, with the ELE and MAG laws, 12 scenes and 12 lessons. Light on a grid came with it, because MAG-5 to MAG-7 need it. Fields delayed by light travel time for charges on known paths (level 3) are still to come.

Stage 10: solids in 3D that spin, hit, slide, roll and stack, with ROT-3, ROT-7 and the CON laws again in 3D, five scenes and two lessons. [solids.md](engine/solids.md) lists its limits.

Stage 12: rays, lenses, mirrors, films, filters and light waves on a flat grid, with OPT-1 to OPT-12, 15 scenes and 15 lessons. Most scenes start from daily life, such as a fish in a pond, a camera or a rainbow. A 16th, with its lesson, came later: moving slits that draw a dark ring in the light.

One optical table: all scenes of light as a wave are set-ups of one engine, with OPT-13 to OPT-17 and five new scenes: two arms, the ether, a grating, the blue sky and grains in laser light. [light.md](engine/light.md) says which scenes keep a program of their own, and why.

Stage 13: matter waves, light in packets, decay, reactions, and orbits, light and clocks near a black hole, with QUA-1 to QUA-11, NUC-1 to NUC-13, REL-9 and REL-12 to REL-15, 19 scenes and 19 lessons. All scenes of nuclei are set-ups of one chamber. See [quantum.md](engine/quantum.md), [nuclei.md](engine/nuclei.md) and [curved.md](engine/curved.md).

Modern physics, second round ([modern.md](modern.md)): relativity has one engine for any given spacetime, with REL-5, REL-8 and REL-16 to REL-23, and eight more scenes with a lesson each. Light as waves, quantum physics and nuclei have one engine each too. So does astronomy.

Quantum physics on one bench: a landscape that the hand can draw holds the electron in most scenes, and nine scenes joined: uncertainty, a ring of atoms, molecules, metals, shells, spin, pairs, Compton's bounce and the laser, with QUA-12 to QUA-19 and a lesson each. See [quantum.md](engine/quantum.md).

Astronomy: one engine for stars that shine, clouds that fall in and dead cores up to a black hole, and beside it a galaxy, growing space, starlight, planets of other stars, the Moon, seasons and tides, with AST-1 to AST-16, 12 scenes and 12 lessons. [stars.md](engine/stars.md) lists its limits.

Course: Learn leads through 65 lessons in twelve units, from motion to the universe, with general relativity and floating among them. See [lessons.md](app/lessons.md).

Topics and notebook: scenes and lessons are sorted into 19 named topics. The [notebook](app/notebook.md) holds 235 laws and equations. Nothing in the app needs the textbook.

Scenes for a first touch: the 25 scenes of stages 7 to 9 are built around everyday things that can be grabbed, run when they open, and point at the first thing to try. The rules are in [labs.md](app/labs.md).

The [catalog](app/catalog.md): every scene with a picture, sorted by topic, with search. The tab for scenes by other people is empty until sharing is built.

Experimental: one [space for everything](engine/space.md), where balls, boxes, cars, springs, planets, stars and black holes meet under one list of effects, each with a size and a switch. Seventeen scenes. Seven of them, for motion, forces, energy, momentum, rotation, gravity and oscillations, answer a [question out of a book](app/examples.md), and three show what Einstein adds: the oval of Mercury, clocks in orbit, and starlight past the Sun. Tests hold them to the numbers in the books. Next come water, steady fields, heat, and speeds near that of light, and then the older scenes move into it.

The solar system: the Sun, eight planets and the Moon with real masses, sizes and distances, placed for 1 January 2027 and moved by gravity alone. After ten simulated years every planet is within 0.3° of where JPL's elements put it. Orbits are laid flat. `crates/scene/tests/solar_system.rs` checks it.

## Open questions

- Does the interface use egui? Assumed yes, not confirmed.
- ROT-9 (elastic solids) needs deformable bodies. No stage yet.
- Heaps of tumbling shapes lose or gain up to 3 % of their heat at 1 ms steps, as [contact.md](engine/contact.md) says. Is a smaller step enough, or is a better method needed?
