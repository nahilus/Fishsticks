# Gases made of molecules

`crates/sims/particles`. Temperature and pressure are measured from the molecules and never put in. The laws are in [heat-gases.md](../laws/heat-gases.md).

## What pushes

| Between | Energy |
| --- | --- |
| Two atoms closer than d | ε(1 − r²/d²)³ |
| Two atoms of one molecule | ½ε′(r²/b² − 1)² |
| An atom and a wall closer than w | ε(1 − x/w)³ |

ε is 30 k_BT, so molecules are nearly hard. They do not attract each other, so this gas never becomes a liquid. A box can be planar or in space.

## Whole numbers

Positions and momenta are whole numbers of a very small unit, and every push is rounded alike for both molecules of a pair. So momentum is conserved exactly, threads cannot change a bit, and turning every momentum round brings the gas back bit for bit. Steps are leapfrog: the energy error stays bounded and falls four times when the step is halved.

## Walls

- An insulated wall gives back what it gets. The piston moves at a set pace and does work: force × its velocity.
- A warm wall sends each molecule off as if it had come out of a gas at the wall's temperature. Heat is the energy gained, less the piston's work.
- A divider keeps two halves apart until it is lifted.

## Measuring

`Watch` averages while the gas runs. Neighbouring moments resemble each other, so `Mean` finds its error from averages over longer and longer blocks. Laws allow five of those errors.

Molecules have size, which raises P by a known first-order amount, the second virial coefficient B₂(T), found from the pair energy. `KIN-1` expects that. In a crowded box (more than a tenth taken) the plain law must fail by it.

## On the graphics card

`fs_compute::Crowd` takes over a planar gas of like, single atoms in a box that stays as it is, with 32-bit whole numbers. Momentum is still exact and time still turns round. It follows the processor closely until chaos parts them, then agrees in energy and in the spread of speeds.

It is tested, but no scene uses it yet. Steps a second, from `cargo run --release -p fs-compute --example gas_speed` on a cloud machine with 4 cores and **no graphics card**:

| Molecules | Processor | Shader, run by software |
| --- | --- | --- |
| 1 000 | 14 794 | not tried |
| 10 000 | 1 317 | 1 190 |
| 100 000 | 156 | 160 |
| 1 000 000 | not tried | 26 |

Speed on a real graphics card has not been measured.
