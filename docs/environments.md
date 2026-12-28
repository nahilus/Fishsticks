# Environments

An environment fixes the spacetime, the interactions on offer and the approximations in force. The engine works out the laws from those. The table lists the main ones it must find; a test checks that it does.

`ENE-1`, `MOM-1`, `ROT-1`, `ELE-1`, `REL-1` and `REL-2` are checked everywhere they are defined, so they are not repeated.

| Environment | Spacetime | Interactions | Main laws in scope | Must fail, and why | Chapters |
| --- | --- | --- | --- | --- | --- |
| Empty space | Galilean | none, or contact | MOT-1, MOM-2, ENE-3, ROT-2 | nothing | 2, 9 |
| Near Earth | Galilean | Gravity to a real Earth, contact, springs | MOT-2, ENE-3, MOM-2 with Earth, CON-1 to 6 | MOM-2 without Earth | 3 to 12 |
| Near Earth, with air | Galilean | as above, drag, buoyancy | ENE-2 with air's heat, MOT-7, FLU-2 | ENE-3, by the drag heat | 6, 14 |
| Rough surfaces | Galilean | as Near Earth, friction | ENE-5, CON-4, ROT-5 | ENE-3, by the friction heat | 5, 8, 10 |
| Turning platform | Galilean | contact, friction | REL-3, ROT-2 with the platform | MOT-1 for the rider | 6, 11 |
| Orbits | Galilean | Gravity between all bodies | GRA-1 to 7, ENE-3, ROT-2 | GRA-3 with a third body | 13 |
| Oscillators | Galilean | Springs, drag, driving force | OSC-1 to 5 | ENE-2 when driven | 15 |
| Strings and air | Galilean, medium at rest somewhere | Wave grid | WAV-1 to 6 | WAV-7 | 16, 17 |
| Fluid | Galilean | Pressure, viscosity | FLU-1 to 6 | FLU-4 with viscosity | 14 |
| Gas in a box | Galilean | Molecule collisions, walls, piston | THE-1 to 5, KIN-1 to 5 | ENE-2 with a moving piston, by its work | 18 to 21 |
| Charges at rest or slow | Galilean | Coulomb, given E and B | ELE-1 to 6, MAG-1, 2 | ELE-4 near a changing magnet | 22 to 25, 28 |
| Currents and induction | Galilean | Biot–Savart, Faraday | MAG-1 to 4 | MOT-3 for moving charges | 28 to 30 |
| Circuits | Galilean, lumped | Components | CIR-1 to 8 | CIR-2 in a changing field | 26, 27, 31, 32 |
| Light on a grid | Minkowski | Maxwell | MAG-2 to 7, WAV-2, 3, 7, OPT-6, 7, 10 | OPT-2 at small openings | 33, 36, 37 |
| Rays | Media at rest | Surfaces | OPT-1 to 5, 9, 11, 12 | OPT-5 away from the axis | 34, 35 |
| High speed | Minkowski | Point collisions, given E and B, light | REL-5 to 11, MOM-2 | REL-4, CON-1 | 38, 39 |
| Quantum | Galilean | Potential U | QUA-1 to 9 | Classical path in tunnelling | 40 to 42 |
| Decay and reactions | Minkowski | Reactions, chance | NUC-1 to 13, REL-7, QUA-10 | Rest mass alone | 39, 43, 44 |
| Curved spacetime: a hole, a star, a wave | Curved, given | Free fall, light | REL-5, REL-12 to 23 | GRA-3 | 38, beyond |
| Inside a star | Galilean; dead stars curved | Own gravity, pressure, heat, fusion | AST-1 to 4, ENE-1 | AST-1 while it moves | 13, beyond |
| The universe | Growing space | Matter, dark energy | AST-10 to 12 | None | Beyond |

Chapter 1 (units) is part of every environment.

## Combinations the engine refuses

| Asked for | Why not | Offered instead |
| --- | --- | --- |
| Rigid bodies in Minkowski | Would carry signals faster than light | Particles, or rods that do not accelerate |
| Newton's gravity in Minkowski | Acts instantly | Curved spacetime, or Galilean |
| Bounce coefficient in Minkowski | Contradicts energy-momentum | Collision with a stated outgoing rest mass |
| Schrödinger equation near light speed | It is a slow-motion equation | Warning with the size of (u/c)² |

Every refusal explains itself, because the reason is a lesson.

## Adding an environment

Pick a spacetime, list interactions and approximations, and let the engine print the laws it finds. If that list surprises you, one of the declarations is wrong. Fix that, never the list.
