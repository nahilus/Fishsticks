# Oscillators and waves

`crates/sims/waves` holds three simulations. Everything is measured relative to a medium at rest, which the scene names: the beam, the ice, the pipe, the air.

| Type | Equation solved | Method |
| --- | --- | --- |
| `Driven` | m d²x/dt² = F₀ sin ωt − b dx/dt − kx (Eq. 15.34) | Leapfrog, drag solved exactly over half steps |
| `Line` | w ∂²y/∂t² = ∂/∂x (s ∂y/∂x) | Beads joined by springs, leapfrog |
| `Sheet` | (1/γP) ∂²ψ/∂t² = ∇·(∇ψ/ρ) − flow | Square cells, leapfrog |

## Line

- For a string, w is mass per length and s is tension. For air in a pipe, w is ρA, s is γPA, and y is the movement along the pipe.
- Ends are `Fixed`, `Free`, `Open` (the medium goes on) `Moved` by a machine, or `Led` by a hand at a speed that each step holds steady. The medium beyond an open end answers with a force √(ws) times the speed.
- **Large swings.** A real string stretches, so its tension rises. With `stiffness(EA)` the force along each piece is worked out in full. The wave equation is then an approximation, off by about ½(EA/T − 1)(∂y/∂x)². When EA = T, as for a soft spring stretched far beyond its own length, it is exact at any size. The string scenes use such a spring. Movement along the string is left out.

## Sheet

- The pressure change is −∂ψ/∂t and the velocity of the air is ∇ψ/ρ. Kinetic and stored energy, ½ρu² and ½(ΔP)²/γP, are those of real sound. They are for a layer one metre high.
- A `Room` lists speakers, walls and pockets of warmer or colder air, without a grid, so the processor and the graphics card solve the same room each on its own.
- Pockets have the pressure of the room, so only ρ changes and sound goes √(T/T₀) times as fast. Between two cells the resistances of the halves add; a wall lets nothing through.
- Without outer walls, a soft edge takes in the sound. About half a percent of the energy comes back.
- Left out: the sound's own wind and heating, which matter at pressures near that of the air. Here ΔP/P is about 10⁻⁶.

## What the grid does to waves

A wave of wave number k has sin(ωh/2) = (vh/Δx) sin(kΔx/2) along a row, so short waves lag. At 14 cells to a wave the lag is 0.6 %. `WAV-1` tests this, and the Doppler check adds it to its tolerance.

## On the graphics card

`crates/compute/src/sound.wgsl` runs `Sheet`'s step in 32-bit numbers. In the app it draws a picture four times finer. It follows the recipe of the scene: the room from each step on. So rewinding and undo need nothing from the card's memory. The laws and the listeners always use the processor's grid.

## Speed

    cargo run --release -p fs-compute --example speed

This steps grids of up to 4096² and says whether the desktop target, 60 steps a second at 4096², is met. **It is met.** On a desktop with an NVIDIA GeForce RTX 4070 (Vulkan), 2026-12-26:

| Grid | Steps a second |
| --- | --- |
| 256², processor, one core | 5,889 |
| 1024² | 23,644 |
| 2048² | 2,209 |
| 4096² | 539 |

That is almost 9 steps in each of 60 frames a second. It times the steps alone, without drawing. The browser targets have not been measured.
