# Contact, impact and friction

Book sections 5.8, 8.3, 9.4 and 9.5.

Solids in 3D have their own page, [solids.md](solids.md). This one is about flat scenes, and the ideas are the same.

Contact is where most engines trade physics for stability. Ours keeps three methods and says which is active. The first two are built. The elastic one is not yet.

| Method | Used for | What it computes |
| --- | --- | --- |
| Impact at its exact time | Few bodies, clean collisions | The moment of touching, then one impulse |
| Lasting contact | Resting, sliding, stacks | Forces for the whole step, solved together |
| Elastic contact | Watching *inside* a collision | Force from squeezing, over many tiny steps |

## Impact

Approach speed and separation speed along the contact normal are related by the bounciness e:

    separation speed = e × approach speed

With the reduced mass μ = m₁m₂/(m₁ + m₂), a central, frictionless impact gives

    impulse = (1 + e) μ v_approach
    heat    = ½ μ (1 − e²) v_approach²

Speeds are relative speeds between the two surfaces, so every observer agrees on them. Off-centre impacts use the effective mass at the contact point, which includes rotation.

Impulses are equal and opposite and act at one shared point. That alone conserves momentum and angular momentum.

## Friction

- Sliding: f = μ_k n, against the *relative* slip of the surfaces.
- Sticking: whatever force prevents slip, up to μ_s n.
- Heat: f × slip distance, shared between the two bodies. Static friction makes no heat.

## How a step goes

1. Try the whole step, with everything that touches held by the solver.
2. If two surfaces would meet on the way, go only up to that moment, with a full leapfrog step of that length.
3. Give the impact its impulse, then do the same for what is left of the step.

Each part uses the forces at its own start and end, so an impact costs no accuracy. Bodies that only fly and hit keep their energy to rounding.

A bounce too low to last two steps is not followed. The surfaces then land without rebound, solved together with everything that touches. `Impact::used` gives the bounciness that was used. This is what lets a bouncing ball settle. After 64 impacts in one step nothing bounces for the rest of it. After 1000 the engine gives up and `contact_solved()` says so.

## Lasting contact

The solver finds impulses so that surfaces do not pass through each other, contact only pushes, and friction stays within its limit. Rounds over all contacts alternate with a direct solution for the ones that push. It goes on until nothing changes by more than rounding, not for a fixed number of rounds, and starts from the impulses of the last step. Rods and pins are part of the same solution, so a beam can be hit on its pin. If it cannot converge, `contact_solved()` is false.

A plate that spins fast sweeps far in one step, so the step is divided until it turns less than 0.05 rad in each part. A `Floor` on a body stands for that body's whole surface.

A block with more points of contact than it has ways to move can be asked for speeds that disagree, by as much as places are known or as round ground bends under it. After 120 rounds an answer that agrees to that amount is accepted.

Places are followed in steps, so a push that changes within a step leaves an overlap that shrinks with the square of the step. It is under a millionth of a metre in heaps of half-metre shapes at 1 ms. It is undone gently, by a real push that does work and is entered like any other. Nothing is moved without a force.

## Accuracy

| Situation | Energy error |
| --- | --- |
| Impacts only | Rounding |
| Sliding, rolling, pressing while turning | Falls with the square of the step |
| Heaps of eight tumbling shapes | Under 3 % of the heat at 1 ms, 0.3 % on average. Falls with the step, but not as its square, as each new touch starts at any moment |

Momentum and angular momentum are exact to rounding in all of them.

## Several contacts at once

Rigid bodies touching at several points do not always have a unique answer; Newton's cradle is the famous case. The laws of energy and momentum alone allow many outcomes. The rigid method treats impacts one after another, the fastest approach first, and `Impact::points` says when several shared one. The elastic method will give the answer that real steel balls give, and the two can then be compared side by side.

Friction in an impact can turn a body into the surface, and the bounce rule could then ask for energy from nowhere. Friction is weakened in that impact until it does not.

## Round ground

A plate over 100 000 times smaller than the round body it rests on, such as a block on Earth, touches with its corners only. The ground is flat under it, and `approximations()` lists how far that is off.

## High speeds

In Minkowski scenes only balls collide, because nothing else can be rigid. The outcome is computed in the frame where the pair has no momentum along the line between them, and transformed back. The push is then along that line for the solver too, which keeps angular momentum when they meet off centre. Applying the everyday bounce rule to a collision at 0.8c and −0.5c predicts a rebound faster than light; see [experiments.md](experiments.md), test 9.

## Tests

`CON-1` to `CON-6` in [laws/contact.md](../laws/contact.md). A stack at rest must stay at rest, a block must slip at tan θ = μ_s, and heat must match the loss of mechanical energy without being derived from it. `crates/laws/tests/collisions.rs` throws every shape in the hotbar at every other, at the ground, and at things on springs, rods and pins, and allows no overlap above a millionth of a metre.
