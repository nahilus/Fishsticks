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
| **11. Circuits** | Network solver and builder | CIR laws |
| **12. Light** | Rays, and Maxwell on the grid | OPT laws |
| **13. Modern physics** | Quantum grid, decay, reactions, orbits near a black hole | QUA and NUC laws, REL-12 |

Relativity is stage 4 rather than last on purpose. Building contact, plots and lessons on top of observers is easy; adding observers underneath them later is not.

## Built so far

Stages 1 to 3, and the engine half of stage 4. Still to do in stage 4: the Minkowski camera (`History::glimpse`) in the app, and the twins and light-clock scenes.

## Open questions

- Does the interface use egui? Assumed yes, not confirmed.
- ROT-9 (elastic solids) needs deformable bodies. No stage yet.
- How well do contact stacks hold up under the strict solver? Untested until stage 5.
