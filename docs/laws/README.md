# Laws

Each law has an equation, a scope, a predicted failure outside its scope, and a tolerance kind from [testing.md](../engine/testing.md). Open only the file for the topic at hand.

| File | Laws | Book chapters |
| --- | --- | --- |
| [motion.md](motion.md) | Newton's laws, kinematics | 2 to 6 |
| [energy.md](energy.md) | Balance, conservation, work, friction heat | 7, 8 |
| [momentum.md](momentum.md) | Balance, conservation, centre of mass, rockets | 9 |
| [rotation.md](rotation.md) | Torque, angular momentum, rolling, equilibrium | 10 to 12 |
| [contact.md](contact.md) | Impact, friction, resting contact | 5, 8, 9 |
| [gravity.md](gravity.md) | Inverse square, Kepler, free fall | 13 |
| [relativity.md](relativity.md) | Change of observer, light speed, energy-momentum | 4, 6, 38 |
| [oscillations-waves.md](oscillations-waves.md) | Oscillators, waves, Doppler | 15 to 17 |
| [fluids.md](fluids.md) | Pressure, buoyancy, flow | 14 |
| [heat-gases.md](heat-gases.md) | First and second laws, kinetic theory | 18 to 21 |
| [electricity-magnetism.md](electricity-magnetism.md) | Charge, Gauss, Faraday, Maxwell | 22 to 25, 28 to 30, 33 |
| [circuits.md](circuits.md) | Kirchhoff, RC, RL, RLC | 26, 27, 31, 32 |
| [light.md](light.md) | Reflection, refraction, interference | 34 to 37 |
| [quantum.md](quantum.md) | Probability, energy levels, uncertainty | 39 to 42 |
| [nuclear-particles.md](nuclear-particles.md) | Decay, reactions, conserved numbers | 43, 44 |
| [astronomy.md](astronomy.md) | Stars, black holes, galaxies, the universe, Moon, seasons, tides | 13, beyond |

## Reading a table

- **Holds when** is checked by the engine from the scene, using what each [interaction declares](../engine/interactions.md).
- **Outside that** is what must happen instead. It is tested too.
- **Kind** is Rounding, Converging, Statistical or Limiting.

"Isolated" is always about one quantity. A system may be isolated for momentum and not for energy, as the book points out in section 11.3.

## Three levels of law

1. **Balances** hold for every system and every inertial observer: `ENE-1`, `MOM-1`, `ROT-1`, `ELE-1`.
2. **Conservation laws** are balances with nothing crossing the boundary. They need conditions.
3. **Results** such as Kepler's third law follow from the equations in a particular situation. Their scope is narrow, and testing them checks the whole chain.

## Adding a law

Give it the next number in its file, and fill every column. Then add a scene where it holds, a scene where it must fail, and a sabotage that breaks it. IDs are never reused.
