# Quantum physics

`crates/sims/quantum` holds waves of matter, levels, atoms and light in packets. The laws are in [quantum.md](../laws/quantum.md), the scenes in `crates/app/src/modern`.

## One bench, in two sizes

Most scenes are one landscape with one electron in it. Height is potential energy, the cloud is |ψ|², and everything that can be put on it comes from the same bar.

| Bench | Holds | Scenes |
| --- | --- | --- |
| `Track`: a line | Ground drawn by hand, blocks, humps, bowls, atoms, open or closed ends, the levels, a ball of the same energy to compare with | `trap`, `tunnel`, `squeeze`, `molecule`, `metal`, and the crystal's own landscape in `dots` |
| `Sheet` with a `Plan`: seen from above | A wall with gaps, atoms as posts, soft hills, a screen | `electrons`, `corral` |

A new scene on the bench is a list of things and a panel to read, in `land.rs` or `plain.rs`. Things that the hand draws over become ground.

These have a program of their own, because they are not one electron in a landscape:

| Scene | Why |
| --- | --- |
| `photoelectric`, `glow`, `compton` | Light in packets, each worked out as a hit or as a sum over all colours |
| `atom` | Three dimensions, where the exact answer is known |
| `shells` | Many electrons at once |
| `spin`, `bell` | Spin has two answers and no place |
| `laser` | Hundreds of atoms and packets of light, by chance |

## Models, and what each leaves out

| Model | Equation | Leaves out |
| --- | --- | --- |
| `Line`: a wave on a line | Schrödinger's, by Crank and Nicolson | Speeds near c, a second particle |
| `Sheet`: a wave on a plane, with a wall and a screen | The same, one direction at a time | The third dimension |
| `levels`: energies that a shape allows | The same equation, by halving and counting signs | |
| `Atom`: one electron | Coulomb's pull, in closed form; `solved` finds it again on points | Spin, fine structure (1 part in 100 000) |
| `Track`, with loose atoms | The electron as a wave, the nuclei as Newton's bodies pulled by the mean force of the cloud | One direction only, so the pull is softened near a nucleus. The bond is 0.19 nm and 1.9 eV here; the real one of H₂⁺ is 0.106 nm and 2.8 eV |
| `Spins`: atoms through magnets | cos²(θ/2) at each magnet; the spin then points where it was found | The path inside a magnet, which is drawn and not solved |
| `Pairs`: two spins, one state | The whole state of both, cut down by the first answer. `Tie::Lists` gives each its answers in advance instead | Lost pairs and noise |
| `compton::bounce` | Energy and momentum with special relativity; Klein and Nishina's formula for the angles | The hold of the atom on its electron |
| `shells`: atoms from H to Ca | Schrödinger's equation in the mean field of the others, until it no longer changes (Hartree) | Exchange, and how electrons dodge each other. The energy to pull one off comes out up to 40 % too low, so measured values are drawn beside it |
| `Laser`: ruby | Each packet flies, is swallowed, copied or lost | Phase, and the real number of atoms: this rod has 210, so the sizes are not those of a real one |
| `Tube`: light frees electrons | One photon, one electron; the electron is then followed through the field | Which photons succeed: a fixed part does. How deep each electron starts is drawn by chance |
| `glow`: Planck's law | Exact for a surface that swallows all light | Real surfaces glow less |

## Waves on points

- One step keeps probability to rounding, whatever its size. The average energy on the points is kept too.
- The points themselves are the approximation. A wave that is short beside their spacing moves too slowly. The scenes use at least 8 points for each wavelength.
- Ends of a `Line` are walls, or soak the wave up. What they soak up is counted, on each side. It is not worked out as what is missing.
- Changing the shape while the wave is in it does work on it. `energy_change` compares the change with that work.

## The uncertainty of a found electron

`Track::look` finds the electron: a place is drawn by |ψ|², and the wave becomes a narrow packet there. The narrower the look, the more momenta that packet holds. `momenta` reads them from the wave itself, so Δx Δp is measured, not set.

## Watching a gap

`Gaps::watched` adds something at the upper gap that changes its own state when the electron passes. The electron and that thing then have two waves, one for each state, and the screen adds up their probabilities. The stripes go away because of this, without any rule about looking.

## Simplifications in the scenes

- One electron at a time: only those that pass the wall are shown on the screen.
- Atom: from each step, all falls are equally likely. Real ones are not.
- Crystals: Brus' formula for cadmium selenide, 1.75 to 4.5 nm in radius, with walls that nothing enters. Real small ones glow a little redder.
