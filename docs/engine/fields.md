# Electric and magnetic fields

`crates/sims/fields`. Everything is in three dimensions, in SI units. The laws are in [electricity-magnetism.md](../laws/electricity-magnetism.md).

## Three levels, named by the scene

| Level | Equations | Left out |
| --- | --- | --- |
| Slow: `Lab::new` | Coulomb, Biot–Savart, Faraday. Newton's mechanics | Effects of size (u/c)² |
| Fast: `Lab::fast` | The exact field of steady motion, by changing observer from the charge's own. Relativistic momentum | Radiation, and the delay after a change of motion |
| Light: `maxwell::Grid` | All of Maxwell's equations on a staggered grid | Detail finer than a cell |

`Lab::approximations` lists what is left out, with a live estimate. Metal and circuits settle at once, so the fast level does not accept them.

## Things

| Kind | Field from |
| --- | --- |
| Charged ball, shell, ring, rod, line | Closed forms; elliptic integrals (`elliptic.rs`) for the ring |
| Wire, magnet, steady coil | Biot–Savart. A magnet is the sheet of current around it |
| Circuit | The same, with a current found from its flux |
| Gap in a wire | Charge gathers at its ends, for the displacement current |
| Metal ball, plate, box | Charge on flat triangles, solved so that each piece is at one potential |

Each is held, led by a hand at a steady velocity or turn, or free with a mass. In the scenes a hand leads things through time (`lead`, `crank`), so moving a magnet by hand induces a current, and letting go throws it. `Lab::eye` gives an `Eye`: the fields, potential, fluxes and loop sums that one observer finds.

## One step

1. Half a move.
2. Charge settles on metal. The currents are found for the middle of the step from L I + Φ = flux held by the circuit, less what resistance uses. All circuits are solved together.
3. Forces and torques. Charges turn about B by Boris's method, so a magnetic field alone never changes a speed.
4. Half a move.

The error falls four times when the step is halved. Where L/R is shorter than a step, the current is reported from the middles of steps.

## Books

Heat is I²R summed, battery work is emf × charge, and the hand's work is force × velocity against what it feels. None is found from what the others leave over. A coil that starts to turn has moved almost no energy in its first step, so the tolerance also counts what one step could carry.

## The grid

The magnetic field sits half a cell and half a step from the electric field, which keeps ∇·B at zero to rounding. Charge on moving clouds is spread so that charge is conserved in every cell. A side repeats, is metal, or soaks light up; in the soaking layer the laws are not checked, because it is not vacuum.

Waves on the grid lag a little behind light, by an amount known from the cell size, and `MAG-7` expects exactly that.
