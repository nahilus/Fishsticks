# One space for everything

`crates/sims/space` holds balls, stones, planets, stars, neutron stars and black holes in one space of three dimensions, all under the same list of effects. Nothing in it is made for one scene: a scene is only a list of things and a zoom (`crates/app/src/space/setups.rs`). It is experimental. The tests are in `crates/laws/tests/space.rs`.

## Effects

| Effect | What it is |
| --- | --- |
| Gravity | Newton, between every two |
| Electric | Coulomb, charge spread evenly |
| Relativity | The whole first order beyond Newton, for any number of bodies, and Darwin's magnetism between moving charges. One group, never split |
| Bulge | J₂ from the spin and the Love number; S²/Mc² for a hole |
| Dragging | Spin with orbit, and spin with spin |
| Waves | Loss to waves of gravity, order 1/c⁵ |
| Loss | A bounce keeps a fixed part of the speed |
| Friction | Coulomb's, fading below 1 cm/s |
| Air | Drag ½ρCAv² against the air of a planet, which turns with it and thins by a factor e every 8.5 km, and lift by the weight of the air in its place |

- **One energy function.** Places, momenta and spins follow the slopes of one H (`force.rs`). So energy, momentum and angular momentum are kept whichever effects are on. A test holds the slopes against differences of H.
- Heat and waves are worked out from their own causes, and summed beside the motion.
- Solids touch by Hertz's law. Stars, neutron stars and holes become one with what they touch. So do two planets, and solids that meet faster than 60 m/s.
- What a merger takes from motion and from between things is worked out from both, kept as `inside`, and has mass, E/c². So the energy law runs through a merger.

## Strings, wheels and the ground

`joint.rs` has two ways to hold a body to a hook on another. The hook turns with its body and is part of what is worked out.

- **A string** pulls as a stiff spring when stretched, and does nothing when slack.
- **Wheels** roll freely and rub only sideways. A driver steers along a circle, a little inwards when too far out. The push of the ground goes through the middle of the car, so it never tips over. It has no engine and coasts.

Both push on both bodies along one line, so momentum, energy and angular momentum are kept. `crates/laws/tests/held.rs` checks that, for a string on two bodies of about the same size.

The ground is a planet. How far a small thing is above it is worked out from the end of the nearest axis (`apart` in `force.rs`): from the middle, rounding would shake it by a nanometre, and that is a lot for a stiff contact.

## Which effects are used

- **Switched off by hand** means that this world does not have it: nothing is worked out for it, not even its size.
- **Left out because small.** `size.rs` gives the pull of each effect from its formula at every step. From it comes how far the effect would shift something in the time ahead: ½at², or 3at/ω once that is more than a turn, but for waves of gravity, which take energy for good.
- An effect comes on when that is above a hundredth of what any one thing may be off. It stays on until something is changed by hand. If something came so close within a step that a left-out effect mattered, the step is taken again with it.

## How far off it may be

- **Each thing by its own size**: a part of its radius (`Norm` in `grow.rs`), as seen from the large thing that it belongs to. That is the one that pulls hardest across it, so Earth for the Moon. The start is 1/50: 1 mm for a ball of 5 cm, 127 km for Earth, 240 m for a neutron star.
- **Added up** (`Added`): errors of the steps, what each left-out effect may have done, and what is not simulated at all (the second order beyond Newton, tides, starlight's push, the mass that stars lose, the growth of the universe).
- **Grown** (`Grown`): two tiny errors are carried along under all effects, one of place and one of speed. How much they have grown is what the sum is multiplied by, twice over for the ways that nobody follows.
- `error()` is a part of what is allowed: above 1 the scene says that it is no longer sure.
- `compare(true)` runs nature with every effect beside it, only while a person asks for it.

In 400 random scenes the true error was never above the reported one. It is often far below: the sum takes every push as if it always pointed the worst way.

## Steps

Extrapolated midpoint steps of the tenth order inside a fixed main step (`track.rs`). They get short where surfaces come close, so nothing runs through anything. The moment two become one is found to a millionth of their size.

Between steps `seen(i, part)` follows a curve through the places and speeds of all moments that were worked out (`Knot`). How far the curve may be off counts in the error. A test compares it with smaller steps.

## Where it stops

`Halt` says why. It never goes on with a guess:

| Reason | When |
| --- | --- |
| Merger | Two holes or neutron stars are inside their last steady orbit, 6GM/c² |
| Torn | A planet or star comes so close to one of those that its own weight holds it together no more |
| Heavy | A neutron star above about 2.2 Suns |
| Inside | Anything smaller than 9/8 of the radius of a hole with its mass |
| Beyond | Something so fast and so deep that the first order takes away all of its speed |

If what may fly off is too little to matter to anything else, it goes on and counts that as an error. `soon()` warns before.

## What it costs

Release or test build, one core, for a second of watching: 2 to 7 ms in the scenes of the app, and 30 ms where rocks lie on a small world. Following the errors is about a third of that. Before, the twin and the neighbour were 70% of it.

## Checked

Mercury 43″ a century, the Hulse–Taylor pair 4.2° a year for a still and for a moving observer, the plane of an orbit turned by Earth's bulge and by a spinning hole, Gravity Probe B's 6.6″ a year, Peters's loss, γ² between charges side by side, 5/7 of the speed left when a ball starts to roll, the books for all 32 sets of effects and through three kinds of merger, and that a scene that starts in a plane never leaves it.

## Limits

- Only balls, and a car that is one with wheels. No springs, rods, blocks or light yet.
- Air has one drag coefficient for each thing, no wind and no lift from spin. It does not heat what falls through it.
- Stones are taken as softer than they are (10⁸ Pa), so that a bounce takes fewer steps.
- Close to a black hole, or near the speed of light, the first order is not enough. The second order's size then passes the precision, and the scene says so.
- Two that circle each other thousands of times in a step are too much work. The scene then stops and says which two.
- The heat of a merger stays inside. It is not sent out as light, and no pieces fly off.
- Rocks that settle on the ground with ever smaller bounces make the reported error far larger than the true one.
