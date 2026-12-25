# Systems and the ledger

Book sections 7.1, 8.1 to 8.3, 9.2, 9.3 and 11.1.

## Systems

A law is always about a **system**: a chosen set of bodies and fields, with everything else as its environment. A falling ball does not conserve momentum. The ball and Earth together do. Neither statement is an exception; they are about different systems.

A law check therefore needs four things: a law, a system, an observer and a time interval. The learner draws the system boundary on screen.

## The ledger

During each step every interaction writes what it did. The ledger holds, for each conserved quantity, where it is stored and what crossed each boundary.

    ΔK + ΔU + ΔE_int = W + Q + T_MW + T_MT + T_ET + T_ER        (Eq. 8.2)

The right side is work, heat, mechanical waves, matter transfer, electrical transmission and electromagnetic radiation. The engine uses these same names. In relativistic scenes rest energy mc² joins the left side.

The same shape serves every conserved quantity:

| Quantity | Stored in | Crosses the boundary as |
| --- | --- | --- |
| Energy | motion, interactions, internal energy, fields | the six transfers above |
| Momentum | bodies, fields | impulse, matter, radiation |
| Angular momentum about a named anchor | orbital motion, spin, fields | angular impulse, matter, radiation |
| Charge | bodies, conductors | current |
| Rest mass, Galilean scenes only | bodies | matter |

Balance holds for any system. Conservation is the special case where nothing crosses.

## Entries

Each entry records the cause, the two bodies, the time, the force or impulse on each, the point where it acts, and the energy moved. Three things come from the entries at no extra cost: the free-body diagram, the energy chart and the law checks.

## Independence

The ledger must be able to disagree with the simulation, or it proves nothing.

- Friction heat is force times slip distance (Eq. 8.14). It is never "the kinetic energy that went missing".
- Impact heat is computed from the impulse and the approach and separation speeds.
- Potential energy is computed from positions. Work is computed from force and movement. The two are compared.
- Whatever does not balance is reported as **numerical error**, on its own line, and is never hidden in another one.

## Pushes from outside

When the learner drags an object or turns on a motor, an outside agent acts. The ledger records its work and impulse, so the books still balance and the scene is correctly marked as not isolated.
