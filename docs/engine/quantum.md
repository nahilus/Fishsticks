# Quantum physics

`crates/sims/quantum` holds waves of matter, levels, atoms and light in packets. The laws are in [quantum.md](../laws/quantum.md), the scenes in `crates/app/src/modern`.

## Models, and what each leaves out

| Model | Equation | Leaves out |
| --- | --- | --- |
| `Line`: a wave on a line | Schrödinger's, by Crank and Nicolson | Speeds near c, a second particle |
| `Sheet`: a wave on a plane, with a wall and a screen | The same, one direction at a time | The third dimension |
| `levels`: energies that a shape allows | The same equation, by halving and counting signs | |
| `Atom`: one electron | Coulomb's pull, in closed form; `solved` finds it again on points | Spin, fine structure (1 part in 100 000) |
| `Tube`: light frees electrons | One photon, one electron; the electron is then followed through the field | Which photons succeed: a fixed part does. How deep each electron starts is drawn by chance |
| `glow`: Planck's law | Exact for a surface that swallows all light | Real surfaces glow less |

## Waves on points

- One step keeps probability to rounding, whatever its size. The average energy on the points is kept too.
- The points themselves are the approximation. A wave that is short beside their spacing moves too slowly. The scenes use at least 8 points for each wavelength.
- Ends of a `Line` are walls, or soak the wave up. What they soak up is counted, on each side. It is not worked out as what is missing.
- Changing the shape while the wave is in it does work on it. `energy_change` compares the change with that work.

## Watching a gap

`Gaps::watched` adds something at the upper gap that changes its own state when the electron passes. The electron and that thing then have two waves, one for each state, and the screen adds up their probabilities. The stripes go away because of this, without any rule about looking.

## Simplifications in the scenes

- One electron at a time: only those that pass the wall are shown on the screen.
- Atom: from each step, all falls are equally likely. Real ones are not.
- Crystals: Brus' formula for cadmium selenide, 1.75 to 4.5 nm in radius, with walls that nothing enters. Real small ones glow a little redder.
