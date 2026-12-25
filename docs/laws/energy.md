# Energy

Book chapters 7 and 8. The books are described in [ledger.md](../engine/ledger.md).

| ID | Law | Equation | Holds when | Outside that | Kind |
| --- | --- | --- | --- | --- | --- |
| ENE-1 | Balance | ΔK + ΔU + ΔE_int = W + Q + T_MW + T_MT + T_ET + T_ER | Every system, every inertial observer | An accelerating observer must add work by fictitious forces | Converging |
| ENE-2 | Conservation | ΔE_system = 0 | Nothing crosses the boundary | Changes by exactly what crossed | Converging |
| ENE-3 | Mechanical energy | ΔK + ΔU = 0 | `ENE-2`, and every force inside has a potential or does no work | Falls by friction, impact and drag heat | Converging |
| ENE-4 | Work and kinetic energy | W_net = ΔK | A point mass, or a rigid body with rotation counted | Deformable bodies and friction: use `ENE-1` | Converging |
| ENE-5 | Friction heat | ΔE_int = f_k d | Sliding, d being slip between the surfaces | Sticking makes none | Converging |
| ENE-6 | Force from potential | F = −∇U | Forces with a potential | Friction and drag have none; a closed loop does net work | Converging |

## What depends on the observer

K, W and power differ between inertial observers. ΔE_int does not. A train passenger and someone on the platform disagree about the work done on a pushed box, and both find that `ENE-1` balances. Test 8 in [experiments.md](../engine/experiments.md) shows this for friction.

## Traps to test

- A static normal or friction force can change a body's kinetic energy for one observer and do no work for another.
- Dragging an object with the pointer is work from outside.
- Changing gravity or a spring's stiffness mid-run adds or removes energy. That is the time-dependence condition behind `ENE-2`, and the change must equal ΔU at that moment.
- Overlap correction in contact goes to the numerical line.
