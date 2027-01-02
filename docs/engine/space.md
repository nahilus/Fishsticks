# One space for everything

`crates/sims/space` holds balls, boxes, wheels, cars, stones, planets, stars, neutron stars and black holes in one space of three dimensions, all under the same list of effects. Nothing in it is made for one scene: a scene is only a list of things and a zoom (`crates/app/src/space/setups.rs`). It is experimental. The tests are in `crates/laws/tests/space.rs`, `held.rs`, `boxes.rs`, `clocks.rs` and `rest.rs`.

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
| Friction | Coulomb's, fading below 1 cm/s, and rolling resistance: what presses on something round or on a wheel brakes its rolling by a part of that push (`Body::rolls`, 0.01 at first) |
| Air | Drag ½ρCAv² against the air of a planet, which turns with it and thins by a factor e every 8.5 km, or what `Body::thins` says, and lift by the weight of the air in its place |

- **One energy function.** Places, momenta and spins follow the slopes of one H (`force.rs`). So energy, momentum and angular momentum are kept whichever effects are on. A test holds the slopes against differences of H.
- Heat and waves are worked out from their own causes, and summed beside the motion.
- Solids touch by Hertz's law. Stars, neutron stars and holes become one with what they touch. So do two planets, and solids that meet faster than 60 m/s.
- What a merger takes from motion and from between things is worked out from both, kept as `inside`, and has mass, E/c². So the energy law runs through a merger.

## Shapes and how they touch

`shape.rs` gives every place where two bodies touch (`Contact`): how deep, which way, and the arm from the middle of each. The push is the slope of an energy that depends only on the depth, so a bounce without loss keeps all energy.

| Shape | How it touches |
| --- | --- |
| Ball | One point, by Hertz's law |
| Box | Its edges push along the part that is inside the other, at two points each. It slides, tips and stacks |
| Car | A box on four wheels. Wheels rub sideways only. Cars that crash lock and go on as one box |
| Bowl | A planet with one round valley in it, a wave of a cosine deep |

How a body with edges lies is its own x and y axis, part of what is worked out. A box turns by its own three moments, so it tumbles like a real one.

## Strings, springs, rods, hinges and the ground

`joint.rs` has ways to hold a body to a hook on another. The hook turns with its body and is part of what is worked out.

- **A string** pulls as a stiff spring when stretched, and does nothing when slack.
- **A spring** pulls when long and pushes when short, F = kx. It does not bend and has no mass.
- **A rod** is a spring so stiff that its length hardly changes. It has no mass, and its ends turn freely.
- **A hinge** is a pin that holds a point of one body (`arm`) on a point of the other (`hook`). In 3D they turn about the pin only: half of it is carried along in both bodies (`axes`), and a push brings the two together. Two on one hinge go through each other, as scissors do. It turns without friction.
- **Breaking.** `Joint::most` is the pull or push at which one breaks, in newtons. The step is cut so that this moment is met to a part in a billion, and steps are short while it may be near. What the joint held as a spring, ½kx², turns into heat. A tiny error moves the moment, and with it all that follows, so it is carried over the break too (`snap` in `track.rs`). A broken one stays in the list, as `broken`, and does nothing.
- **A driver** (`Wheels`) turns the front wheels to follow a circle. Without one a car rolls straight on. Cars have no engine and coast.

All push on both bodies at one point or along one line, so momentum, energy and angular momentum are kept. `crates/laws/tests/held.rs` checks that, for a string and a hinge on two bodies of about the same size.

The ground is a planet. How far a small thing is above it is worked out from the end of the nearest axis (`above` in `shape.rs`): from the middle, rounding would shake it by a nanometre, and that is a lot for a stiff contact.

## Which effects are used

- **Switched off by hand** means that this world does not have it: nothing is worked out for it, not even its size.
- **Left out because small.** `size.rs` gives the pull of each effect from its formula at every step. From it comes how far the effect would shift something in the time ahead: ½at², or 3at/ω once that is more than a turn, but for waves of gravity, which take energy for good.
- An effect comes on when that is above a hundredth of what any one thing may be off. It stays on until something is changed by hand. If something came so close within a step that a left-out effect mattered, the step is taken again with it.

## Lying still

A contact swings a thousand times a second, and a planet takes a year to go round. No step follows both. So with steps of 0.1 s or more, what has come to rest on something a thousand times heavier becomes a part of it, as one rigid body (`rest.rs`, `World::rests_on`).

- **When.** Its contact is followed exactly until nothing is left of its motion but the creep that friction allows, and it speeds up by less than a twentieth of what friction could do. Something with edges has to lie like that for ten times the time in which it would tip. In a heap all have to lie still.
- **What holds it.** The push and the twist that it takes to go round with its host are worked out at every moment, and act on both. So momentum, energy and angular momentum are kept. What was left of its motion turns into heat, counted as the work of that last small blow.
- **When it is let go.** If that push changes by a tenth of what friction can hold, the step is taken again with its contact: something hit it, gravity was switched off, or the ground spins faster. A merger of anything lets all go.
- **How far off.** Its place is its arm on the host, so the rounding of a far place does not reach it. It has its own account in `Grown`: what it was off when it came to rest, its arm since, and the turning of its host. After 100 days a ball of 5 cm was 0.02 mm from where the ground had taken it, and 1 mm is allowed.
- While something falls or rolls to rest, an error of its speed counts only until then (`Norm::until`), and the error that is followed has its real size. In ever smaller bounces the tiniest one would grow without end, yet two balls that lie still are not far apart.

Real friction holds still what creeps in the exact contact, at up to 1 cm/s. So on ground that leans, such as that of a ball that spins, the carried one is the better of the two.

## Clocks

Each thing carries a clock, `World::clocks`: how many seconds it is ahead of one far away, which is always less than nothing. It lies on the surface, at a pole, so a planet's own mass counts and its spin does not. The rate is √(1 − 2ΣGM/rc² − v²/c²), which is right to the first order for masses and to all orders for speed. It is worked out in the same steps as the motion and changes nothing that moves. Without relativity all clocks agree. A black hole has none.

## Light

`light.rs` follows a ray past everything, for `World::light`. It moves nothing. Masses slow it as glass would, by the index (1 + x/2)³/(1 − x/2) with x = ΣGM/rc². Beside one mass at rest that is exact, down to the light that circles a black hole. Beside several it is right to the first order, and `Ray::rough` says how large the rest may be. A mass that flies along or against the light counts to the first order in v/c. While light crosses the scene, each mass is taken to fly on straight.

It tells the angle, how late the light comes, what it passes closest, and where it lands.

## How far off it may be

- **Each thing by its own size**: a part of its radius (`Norm` in `grow.rs`), as seen from the large thing that it belongs to. That is the one that pulls hardest across it, so Earth for the Moon. The start is 1/50: 1 mm for a ball of 5 cm, 127 km for Earth, 240 m for a neutron star.
- **Added up** (`Added`): errors of the steps, what each left-out effect may have done, and what is not simulated at all (the second order beyond Newton, tides, starlight's push, the mass that stars lose, the growth of the universe).
- **Grown** (`Grown`): two tiny errors are carried along under all effects, one of place and one of speed. How much they have grown is what the sum is multiplied by, twice over for the ways that nobody follows.
- `error()` is a part of what is allowed: above 1 the scene says that it is no longer sure.
- `compare(true)` runs nature with every effect beside it, only while a person asks for it.

Changes since the last touch by hand are kept apart from places (`base` and `by`), so the rounding of a far place does not add up. For a ball near a star, the app counts metres from the ball.

In 400 random scenes the true error was never above the reported one. It is often far below: the sum takes every push as if it always pointed the worst way.

## Steps

Extrapolated midpoint steps of the tenth order inside a fixed main step (`track.rs`). They get short where surfaces come close, so nothing runs through anything. The moment two become one is found to a millionth of their size.

Between steps `seen(i, part)` follows a curve through the places and speeds of all moments that were worked out (`Knot`). How far the curve may be off counts in the error. A test compares it with smaller steps.

## When something is too quick for the step

A step may look at the effects 60 000 to 400 000 times, fewer where there are many things. If that is not enough, nothing is shown that is only half worked out: the step is taken again, ten times shorter or more (`World::slow_down`). So time runs slower, and nothing is skipped. Once a step was easy, the next is ten times longer, up to the one that was asked for. `slowed()` says what it was: two that touch, something stiff that holds two together, or two that go past each other. Only if a hundred-millionth of the step is still too long does it stop, and `stuck()` says why.

What a crash buries deep in something far larger becomes a part of it.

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

Release build, one core, computing time for a second of watching: 2 to 10 ms where nothing touches, 15 to 20 ms for a wheel that rolls, 40 to 150 ms for cars, and up to 200 ms while a box falls, tips and settles. A browser needs several times that. Following the errors is up to two thirds of it, since where things touch the errors go the very same way as the things.

What lies on something takes steps of up to half a swing of the contact. Every step looks at the push thirty times on the way, so nothing slips through, and its error decides whether it must be shorter. About to touch, steps stay ten times shorter.

## Checked

Mercury 43″ a century, the Hulse–Taylor pair 4.2° a year for a still and for a moving observer, the plane of an orbit turned by Earth's bulge and by a spinning hole, Gravity Probe B's 6.6″ a year, Peters's loss, γ² between charges side by side, clocks in orbit (+38 µs a day for GPS, −25 µs for the space station), a clock at 0.6 c, starlight at the edge of the Sun (1.75″), radio to Mars and back (247 µs late), light that nearly circles a black hole against the integral for its spacetime (2 parts in 10 000), the edge of its shadow, a pendulum of 75 cm (1.7357 s at 9.8281 m/s²) and a bar on a hinge that swings with it, a rod that breaks where 3mg·cos θ says, 5/7 of the speed left when a ball starts to roll, the books for all 32 sets of effects and through three kinds of merger, and that a scene that starts in a plane never leaves it.

## Limits

- Rods do not bend, and a hinge has no end stops and no motor. Light bends, but does not push, and nothing is warmed by it. The lit side of a planet is only drawn.
- A wheel is a ball with the turning mass of a ring: it stands upright and cannot fall over. The wheels of a car have no mass of their own.
- With steps under 0.1 s, a box on a slope that holds still creeps, by less than 1 cm/s. Gravity pulls on its middle only, so a long one in orbit does not turn to the planet.
- A wreck is one box as large as the heavier car, though both are drawn.
- Air has one drag coefficient for each thing, no wind and no lift from spin. It does not heat what falls through it.
- Stones are taken as softer than they are (10⁸ Pa), so that a bounce takes fewer steps.
- Close to a black hole, or near the speed of light, the first order is not enough. The second order's size then passes the precision, and the scene says so.
- What never comes to rest, such as a pendulum or two that circle each other thousands of times in a step, makes time run as slowly as it needs.
- The heat of a merger stays inside. It is not sent out as light, and no pieces fly off.
- Rocks that settle on the ground with ever smaller bounces make the reported error far larger than the true one.
