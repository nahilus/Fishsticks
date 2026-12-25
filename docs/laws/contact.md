# Contact

Book sections 5.8, 8.3, 9.4, 9.5. Methods are in [engine/contact.md](../engine/contact.md). These rules describe materials, so their coefficients are inputs. What is tested is that the engine does what the rules say, and that the conservation laws survive.

| ID | Law | Equation | Holds when | Outside that | Kind |
| --- | --- | --- | --- | --- | --- |
| CON-1 | Bounce | v_separation = e v_approach, along the normal | One impact at a time, Galilean | Several at once: order matters, reported | Rounding |
| CON-2 | Impact heat | ΔE_int = ½ μ (1 − e²) v_approach² | Central, no friction | Off-centre: effective mass replaces μ; friction adds its own heat | Rounding |
| CON-3 | Elastic impact | K before = K after | e = 1 and no friction | `CON-2` | Rounding |
| CON-4 | Friction limit | f ≤ μ_s n when stuck, f = μ_k n when sliding, against slip | Always | A block slips where tan θ > μ_s | Converging |
| CON-5 | No sinking, no pulling | gap ≥ 0, n ≥ 0, and n = 0 unless touching | Always | | Converging |
| CON-6 | A stack at rest stays at rest | u = 0 | Supported stack within friction limits | Topples when the weight passes the edge | Converging |

In every contact, `MOM-2` and `ROT-2` hold for the pair during the impact, and `ENE-1` balances.

## How closely

The tests allow these amounts, and no more:

- `CON-1`: rounding for one point of contact. 5 × 10⁻⁷ of the speed when several points share an impact, because round ground bends under a flat block.
- `CON-5`: an overlap of 10⁻⁵ of a shape's size.
- `CON-6`: the heat of settling 2 × 10⁻⁸ m onto round ground in the first step, and none afterwards.
- `ENE-1` in heaps: 2 % of the heat at 1 ms, and at least halved from 2 ms to 0.5 ms. [engine/contact.md](../engine/contact.md) has the measured errors.

In 3D, in `crates/sims/solids`:

- `CON-5`: an overlap of a few hundredths of a millimetre in violent heaps, as [engine/solids.md](../engine/solids.md) lists.
- `ENE-1` in heaps: 0.2 % at 1 ms.

## Traps to test

- A bouncing ball with e < 1 bounces infinitely often in finite time. The engine must settle, not hang.
- A fast small ball must not pass through a thin wall.
- A moving belt does work on what it carries. Friction is not always a loss for the body.
- At high speed `CON-1` contradicts relativity. Minkowski scenes use `REL-7`.
