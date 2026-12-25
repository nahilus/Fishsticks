# Contact, impact and friction

Book sections 5.8, 8.3, 9.4 and 9.5.

Contact is where most engines trade physics for stability. Ours keeps three methods and says which is active.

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

## Lasting contact

The solver finds impulses so that surfaces do not pass through each other, contact only pushes, and friction stays within its limit. It iterates until the residual is below a set tolerance, not for a fixed number of rounds. If it cannot converge it reports so.

Correcting leftover overlap moves bodies without a real force. That change in energy is written to the numerical error line. Overlap correction never adds momentum.

## Several contacts at once

Rigid bodies touching at several points do not always have a unique answer; Newton's cradle is the famous case. The laws of energy and momentum alone allow many outcomes. The rigid methods treat the impacts one after another in contact order and say so. The elastic method gives the answer that real steel balls give, and the two can be compared side by side.

## High speeds

In Minkowski scenes, particles collide at a point. The outcome is computed in the frame where total momentum is zero and transformed back. Applying the everyday bounce rule to a collision at 0.8c and −0.5c predicts a rebound faster than light; see [experiments.md](experiments.md), test 9.

## Tests

`CON-1` to `CON-6` in [laws/contact.md](../laws/contact.md). A stack at rest must stay at rest, a block must slip at tan θ = μ_s, and heat must match the loss of mechanical energy without being derived from it.
