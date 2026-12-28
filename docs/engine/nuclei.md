# Nuclei and particles

`crates/sims/nuclei` is one engine: a chamber into which particles, nuclei, sources, shields and quarks are put, and where tracks, decays and hits are seen. Every scene of the topic is a set-up of it. The laws are in [nuclear-particles.md](../laws/nuclear-particles.md), the scenes in `crates/app/src/nuclei`. Muons from the sky (`shower.rs`) keep their own program, because they are a scene of relativity.

| File | Holds |
| --- | --- |
| `particle.rs` | Particles with mass, charge and all counts that reactions keep |
| `nuclide.rs`, `nuclides.txt` | The map: 3473 nuclei with mass, half-life and ways to decay |
| `decay.rs` | How a nucleus on the map decays, and into what |
| `reaction.rs` | What may turn into what, and how the pieces fly |
| `matter.rs` | What air, water, paper and metals do to rays |
| `hill.rs` | The hill of electric force between two nuclei, and the way through it |
| `quarks.rs` | Quarks, what they make, and the strings that hold them |
| `chamber.rs` | All of these together, step by step, with the books |

## The chamber

`Chamber` keeps books of what a hand or a source put in (`put`), what left (`gone`) and what is there (`now`). Energy, charge and the counts of protons and neutrons, electron kind and muon kind are each added up from their own cause, and `off` is what does not fit.

- `add_atom` puts a nucleus at rest, `shoot` sends a particle, `add_bag` puts in a particle with its quarks. `sources`, `slabs`, `counter` and `rules` are lists that a scene fills.
- `step` moves all of it on. `wait` jumps to the next decay, however many years that takes, for scenes about one nucleus.
- The laws find out from the chamber what is at work: it is `fed` or not, has shields or not, has quarks or not.

## The map of nuclei

`tools/nuclides/make.py` makes `nuclides.txt` from NUBASE2020 (Chinese Physics C 45, 030001), a free table of measured values. Nuclei whose half-life is unknown are left out, and so are excited ones, except barium-137m, which gives caesium its gamma ray.

## Decay

- Each nucleus is asked at each step, with a chance of 1 − e^(−λ step). Laws compare this with the half-life, within five standard deviations.
- The table gives one number for decay by a positron and by catching an electron. A positron is made where 0.55 MeV or more would be left for it, and an electron is caught otherwise. The real shares also depend on the charge.
- Masses are those of the atoms less their electrons. The energy that binds those electrons is left out: a few eV for light nuclei, up to about 0.8 MeV in all for uranium, most of which cancels in a reaction.

## Reactions

- `Reaction::wrong` lists every count that does not fit. Spin is counted only as whole or half.
- `Reaction::happen` picks how the pieces fly, evenly over all ways that energy and momentum allow. Forces that prefer some ways are left out.
- The laws add up the momentum and energy of the pieces that flew, so they test the picking.

## Rays in matter

- Charged particles slow down by Bethe's formula, electrons by its form for electrons (Berger and Seltzer). Below its limit the loss is held level. Ranges of electrons are compared with NIST's tables in the tests. Those of alpha particles come out up to 10 % short.
- Left out: how dense matter shields its own far electrons, and the light that fast electrons give off when they turn (about a tenth of the loss of a 1 MeV electron in lead).
- Electrons are turned aside at random, by Rossi's formula for many small turns. Turning back in one hard hit is left out.
- Light is taken out with a chance from NIST's table of attenuation. Light that only bounced counts as gone, so more gets through a real wall than here.
- Everything moves in the plane of the picture.

## Through the hill

The chance is that of a wave through the electric hill down to the distance where the nuclei touch, `e^(−2G)`, with `G` from the exact integral. It is for a head-on hit. Left out: that heavy hydrogen and tritium join more readily near 64 keV, because helium-5 has a level there. So the chance is that of getting through, not the measured rate of fusion.

## Quarks

What quarks make, and what may turn into what, is exact: charge ⅓ by ⅓, and one of each colour. How they move is a model: light quarks at the ends of strings that meet in the middle and pull with 0.98 GeV per fm at any length, a usual value. The model is made to have the measured mass. A string snaps at 1.25 fm, where its energy is enough for a new pair. Real strings snap by chance at about that length.

## The chain reaction

`reactor` is a small, flat model: neutrons fly straight, water swallows some, rods swallow all, and each nucleus is replaced a while after it splits. A nucleus is far larger here than in truth. Real fuel has far more nuclei, and slow neutrons that come late make real reactors easier to steer. The counts of neutrons are exact.

## Not built

Nuclei that are excited (levels, gamma rays after a decay), shells of protons and neutrons, dose and what rays do to living cells, detectors that work by themselves, and the heavy quarks.
