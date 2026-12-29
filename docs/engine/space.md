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

- **One energy function.** Places, momenta and spins follow the slopes of one H (`force.rs`). So energy, momentum and angular momentum are kept whichever effects are on. A test holds the slopes against differences of H.
- Heat and waves are worked out from their own causes, and summed beside the motion.
- Solids touch by Hertz's law. Stars, neutron stars and holes become one with what they touch. So do two planets, and solids that meet faster than 60 m/s.

## Which effects are used

- `size.rs` gives the size of each effect from its formula, at every step, also for effects that are off. From it comes how far the effect would shift something in the time ahead: ½at², or 3at/ω once that is more than a turn.
- An effect comes on when that is above a tenth of the wanted precision, in metres. It stays on until something is changed by hand, and then all are judged again.
- **The twin** (`truth`) has every effect. Those that are left out of the picture are worked out for it once a step. The distance between the two is how far off the picture is. At a quarter of the wanted precision everything moves onto the twin, and the largest effect that was left out comes on. `Event` keeps a list.
- **The neighbour** (`near`) starts a hundredth of the precision aside, and shows how fast small differences grow. `doubt` is the twin's own error, grown at that rate. In a chaotic scene it passes the precision, and the scene then says so.
- **Not simulated, but sized**: the second order beyond Newton, tides, starlight's push, the mass that stars lose, and the growth of the universe. They count in `error()`.
- An effect that a person switches off stays in the twin, so that the difference shows.

A fixed gap between checks does not work: in a test with a check each 16th step, 3,520 of 3,772 crossings came late.

## Steps

Extrapolated midpoint steps of the tenth order, as long as the wanted precision allows (`track.rs`). They get short where surfaces come close, so nothing runs through anything. The moment two become one is found to a millionth of their size.

## What it costs

400 steps on one core, release build:

| Scene | Picture alone | With every effect | With twin and neighbour |
| --- | --- | --- | --- |
| Star, planet, visitor | 0.09 ms | 0.12 ms | 10 ms |
| Four spinning stars, close | 2.5 ms | 4.2 ms | 25 ms |

The first row is long steps cut short by the picture. Leaving effects out saves a quarter to two fifths of the work of the picture. The twin costs more than that saves, so with a few dozen things the gain is the promise and the knowledge of what matters, not speed. With 64 bodies at most, both are far below a frame.

## Checked

Mercury 43″ a century, the Hulse–Taylor pair 4.2° a year for a still and for a moving observer, the plane of an orbit turned by Earth's bulge and by a spinning hole, Gravity Probe B's 6.6″ a year, Peters's loss, γ² between charges side by side, 5/7 of the speed left when a ball starts to roll, and the books for all 32 sets of effects. In 60 random visits to a star the true error was never above the reported one; in 1000, tried once by hand, neither.

## Limits

- Only balls. No springs, rods, blocks, air or light yet.
- Stones are taken as softer than they are (10⁸ Pa), so that a bounce takes fewer steps.
- Close to a black hole, or near the speed of light, the first order is not enough. The second order's size then passes the precision, and the scene says so.
- Inside the last steady orbit, 6GM/c², two become one.
- Two that circle each other thousands of times in a step are too much work. The scene then stops and says which two.
- Two that become one keep all their mass. What a merger sends out is not counted.
- A hole swallows a star at once, without tearing it apart.
