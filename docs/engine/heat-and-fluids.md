# Heat, engines and liquids

Laws: [heat-gases.md](../laws/heat-gases.md) and [fluids.md](../laws/fluids.md). Gases made of molecules are in [gas.md](gas.md).

## Heat: `crates/sims/heat`

| Part | Equation | Method |
| --- | --- | --- |
| `Plate` | ∂T/∂t = ∇·(k∇T)/(ρc) | Backward Euler on square cells, so no new hottest spot can appear. Heat leaves one cell and enters the next |
| `Cylinder` | P = Nk_BT/V, E = (d/2)Nk_BT, heat in = G(T_body − T) | The gas as a whole, with one temperature |

- Edges are insulated or held at a temperature. A flame or ice is a held cell.
- Conductivity and capacity are those near room temperature, at every temperature.
- A hand can set the pace of the cylinder's wheel, and turn it backwards. Then it takes work and moves heat from cold to hot, as a refrigerator does.
- Heat needs a difference in temperature to flow, so a real engine is never quite reversible. Carnot's comes as close to 1 − T_c/T_h as you like when it turns slowly. Stirling's has no regenerator. Otto's here is heated by touch, so if it squeezes too hard it runs backwards, as a heat pump.

## Liquids: `crates/sims/fluids`

| Part | Equation | Left out |
| --- | --- | --- |
| `Column` | dP/dy = −ρg, summed layer by layer, for water or air | |
| `Tank` | Pressure on every part of a surface. Buoyancy is what it adds up to | The liquid's own inertia and waves. `quiet_liquid` estimates the error live |
| `Pipe` | ρ ∂v/∂t = ΔP/L + friction, ring by ring | Eddies come from a model fitted to measurements (mixing length), above Reynolds number 2300 |
| `Flow` | Navier–Stokes in the plane, by the lattice Boltzmann method | The liquid can be squeezed a little. `squeeze` estimates it live |

`Tank` finds the weight on the scale from pressure on the floor, so the reaction to buoyancy is tested, not assumed. In a lift the effective gravity is used.

`Pipe` has laws but no scene. The channel scene is planar, where the smooth profile is also a parabola but the flow grows with the cube of the width, not the fourth power of a radius.

## Checking a flow

- `Flow::follow` walks along a streamline and adds up what the pump, viscosity and changing speed do on the way. `FLU-4` must fail by exactly their sum.
- `Flow::between` compares two cross-sections and what lies between them, for `FLU-3` and `FLU-6`.

Both work at the middle of a step. A change by hand sends sound through the liquid, which is only a few cells long. The change during the last step is then added to the tolerance; in steady flow it is zero.
