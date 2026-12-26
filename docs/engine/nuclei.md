# Nuclei and particles

`crates/sims/nuclei` holds decay, reactions, muons from the sky and a chain reaction. The laws are in [nuclear-particles.md](../laws/nuclear-particles.md), the scenes in `crates/app/src/modern`.

## Particles and reactions

- `particle.rs` lists 34 of them. Masses are from the Particle Data Group and the atomic mass table of 2020, less the electrons. The energy that binds those electrons is left out: a few eV for light nuclei, up to about 0.8 MeV in all for uranium, most of which cancels in a reaction.
- `Reaction::wrong` lists every count that does not fit. Spin is counted only as whole or half.
- `Reaction::happen` picks how the pieces fly, evenly over all ways that energy and momentum allow. Forces that prefer some ways are left out.
- The laws add up the momentum and energy of the pieces that flew, so they test the picking.

## Decay

- `Sample` asks each nucleus at each step, with a chance of 1 − e^(−λ step). Laws compare it with the half-life, within five standard deviations.
- `Shower` gives each muon a life on its own clock. How fast that clock runs comes from its momentum. A muon is counted when it would have reached the ground, whether it did or not, so that those that decay early do not count first.

## The chain reaction

`Pile` is a small, flat model: neutrons fly straight, water swallows some, rods swallow all, and each nucleus rests a while after it splits. Real fuel has far more nuclei, and slow neutrons that come late make real reactors easier to steer. The counts of neutrons are exact: made = swallowed + left + in flight.
