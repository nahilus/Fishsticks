# Light

`crates/sims/optics` holds rays, films, filters and openings. Light as a wave on a flat grid is `crates/sims/fields/src/flat.rs`. The laws are in [light.md](../laws/light.md), the scenes in `crates/app/src/optics`.

## Models, and what each leaves out

| Model | Equation | Leaves out |
| --- | --- | --- |
| Rays: `Bench` | Reflection, Snell and Fresnel at exact crossings of lines and circles | Waves: spreading, colours of films |
| Flat grid: `flat::Flat` | Maxwell's equations with E out of the plane, on a staggered grid | Detail finer than a cell; light that swings in the plane |
| Openings: `Slits`, `Round` | Huygens' wavelets, summed | What metal edges do to the light close by |
| Film: `Film` | All reflections between two flat faces | Curved films |
| Filters: `Row` | Fields through ideal filters, averaged for lamps | Light that a real filter scatters |

## Rays

- A `Bench` lists things. Where two overlap, the one put there last counts.
- A lamp sends 1 W. At each surface, `surface::split` divides it, with a complex index for silver. Light is followed until it is fainter than `Bench::faintest`, and what is dropped is counted in `Trace::faint`.
- Books: sent = left the view + heat + faint. Heat comes from what enters metal or a stop, not from the rest.
- The index of glass and water depends on wavelength by Sellmeier's formula, with published constants.

## Images

`Bench::focuses` finds each lamp and lens or mirror that form an image, and `seen` finds where neighbouring rays really cross. OPT-5 compares that with 1/p + 1/q = 1/f. The expected miss has two known parts: the thickness of the lens, and the blur of a round surface, which grows as the square of the height. `Focus::doubt` bounds the rest. Where that bound is too wide, nothing is claimed.

## Waves on the flat grid

- A line of small antennas sends a flat wave to the right. Layers at the sides soak light up.
- The energy books are exact on the grid, layer included: the error is rounding.
- `watch` records a column, and `swing` gives size and phase there. `optics::opening::far_from` turns that into the pattern very far away.
- `undisturbed` says for how long nothing has been changed. The laws about steady patterns wait until light has crossed the grid.

A step of the scene's 360 × 240 cells takes about 0.5 ms on one core.

## Why bright places move inwards

Each slit alone sends less light to the side, by the pattern of its width and by cos² θ, since E vanishes along metal. This pulls the bright places inwards. Where the pull is more than 6 % of λ/d, OPT-6 is out of scope, and must fail by that amount.
