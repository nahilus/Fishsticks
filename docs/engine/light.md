# Light

`crates/sims/optics` holds rays, films, filters, openings, light as a wave on a flat grid (`flat.rs`) and the optical table that stands on that grid (`table.rs`). The laws are in [light.md](../laws/light.md), the scenes in `crates/app/src/optics`.

## Models, and what each leaves out

| Model | Equation | Leaves out |
| --- | --- | --- |
| Rays: `Bench` | Reflection, Snell and Fresnel at exact crossings of lines and circles | Waves: spreading, colours of films |
| Flat grid: `flat::Flat` | Maxwell's equations with E out of the plane, on a staggered grid | Detail finer than a cell; light that swings in the plane |
| Optical table: `table::Table` | The flat grid, once for every part of the light that is out of step | The same, and light that swings in the plane |
| Moving slits: `Printer` with `Flat::shutter` | Maxwell's equations, with a sheet that conducts at will | What such a sheet is made of. No solid edge moves this fast |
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

## The optical table

Every scene of light as a wave is one engine, `Table`, and a list of what stands on it: `one-slit`, `two-slits`, `lens-waves`, `dark-ring`, `grating`, `speckle`, `blue-sky`, `two-arms` and `ether`. A scene only says what it opens with (`crates/app/src/optics/table/setups.rs`). Anything from the bar can be added to any of them.

- **Lamps:** a wide beam, a point, or a ring all around. A lamp is two sheets of current a quarter of a wave apart, so that it shines one way only.
- **Strands:** light that is out of step never adds up as waves, only as brightness. So each colour, each of 7 spots of a wide lamp and each point lamp has a grid of its own, a `Strand`, and an eye sees the sum of their brightness, each times its share. A table holds 8 strands at most. The app slows time down where there are many.
- **Things:** a wall with slits, glass (lens, prism, ball, plate), mirror, half mirror, black card, rough glass, small bits, and the two walls of the ring. Glass has its true index for each colour. A half mirror is a coat of index 2 that is 96 nm thick. A meter only looks.
- **What is claimed:** `check_table` in `crates/laws/src/optics.rs` looks at what stands where. A law about slits is claimed only when nothing else is in the way, and all of them wait until light has crossed the table.

Measured on it, by `crates/laws/tests/table.rs`:

| | Found |
| --- | --- |
| OPT-13 | The meter follows cos² within 3 % of the lamp, and is 98 % darker where the arms differ by half a wave |
| OPT-14 | The power of 1/λ is 3 in a flat world, where waves from a bit spread in a plane, and 4 in space. Where the bits happen to stand makes grains, so one cloud is off by 0.5 on average, and the law allows 1.5 |
| OPT-15 | Grains vary by the whole mean in laser light, and by 1/√7 of it for a lamp of 7 spots |
| OPT-16 | The first bright line of N slits is dark again 1/N of the way to the next |
| OPT-17 | Stripes fade as sin x / x with the width of the lamp |

The ether scene moves nothing: Maxwell's equations know of no ether. It works out from the two arms what one would have done, and draws that beside what the meter shows.

The scene of the sky softens its picture over about 1 µm, as an eye far away would, since a few bits in seven pure colours make coloured grains that real air does not show.

### What keeps its own program

- `soap`: a film is thinner than a wave and centimetres high. A grid that fits it would need a million cells one way. `Film` sums all its reflections exactly, and a test on the table agrees with it within 2 %.
- `headlights`, and the round opening of a telescope: these need three dimensions.
- `filters` and `glare`: light that swings both ways, while the table has E out of the plane only.
- `antenna` and `light-pushes`: the grid in space, with charges.

## Why bright places move inwards

Each slit alone sends less light to the side, by the pattern of its width and by cos² θ, since E vanishes along metal. This pulls the bright places inwards. Where the pull is more than 6 % of λ/d, OPT-6 is out of scope, and must fail by that amount.

## Slits that draw a ring

Can slits that change in width, number and distance make the dark places form a circle?

- **Switched faster than an eye, but slowly for light:** no. The patterns then add up, and a place stays dark only if it is dark in all of them. The best mix of 903 settings of the slit scene, each shown for a time of its own, leaves circles of 0.4 µm radius at 82 % of the brightness beside them, and no larger circle came out darker than what is beside it. This was a search outside the engine, at 600 nm, with wavelets and a linear programme.
- **On a distant screen:** no. Long slits make stripes along themselves, and any sum of them is stripes. Turning the slits, or a round hole, gives rings.
- **As fast as light goes past:** yes. This is the scene `dark-ring`. The wall writes the ring column by column, so the time for a ring is its width over c, about 20 fs. The slits then differ in width.

`Flat::shutter` sets E in the wall to a part of itself at each step. What it takes is counted as soaked up, from the fields before and after, so MAG-6 covers it. The edges are soft over 0.6 µm, since a sharp one sends out waves too short for the grid. A test in `crates/app/src/optics/table/ring.rs` checks how dark the ring is, that slower slits do not give one, and that the mean over time does not show it.

The scene opens with a strobe. Rings fly in dim light, and a flash lights each one when it is just clear of the wall, at the yellow line. The flash fades on the watcher's clock. A slider speeds up time. When flashes come less than 1 s apart they are shown as steady light, both because an eye melts them and because fast flicker can cause a seizure. The ring then seems to stand still. The slits repeat after a whole number of steps that is also close to a whole number of waves, so ring after ring looks the same there and seems to stand still. A test checks that rings differ by less than 1 % of the light, from the third on: until then, light from before the change is in view. Nothing stands still: the ring flies on at c, and an eye without such a flash sees the mean.

### A ring that really stands still

The same scene has a second wall, `crates/app/src/optics/table/round.rs`: slits all the way around a circle, inside a round lamp. Waves from all sides add up to E ∝ J₀(2πr/λ), which is dark at every moment where J₀ is zero: at r = 0.38 λ, 0.88 λ, 1.38 λ and so on. N slits in step add only waves of order N, which are weak where 2πr/λ is well below N, so more slits make more round rings. Reflections inside the wall keep the same shape.

A test finds the fifth dark ring within 2 % of its place from 450 to 750 nm with 36 or 40 slits, at one moment and in the mean over time, and finds none with 8 slits. The ring is 6 to 13 % as bright as the next bright one. Rings are only 5 to 8 cells apart, which fills them in a little. Where slits are narrower than half a wave, the inside takes longer to fill.

`Flat::brightness` is the size of the swing at each place, squared, from the fields of one moment.
