//! Laws of conduction and heat engines. See docs/laws/heat-gases.md.

use crate::{Scope, Verdict, law};
use fs_heat::{Cylinder, Edge, Plate};

/// What the laws need to remember of a plate when checking begins.
#[derive(Clone, Copy, Debug)]
pub struct PlateStart {
    energy: f64,
    entropy: f64,
    heat: (f64, f64),
}

impl PlateStart {
    pub fn of(plate: &Plate) -> Self {
        Self { energy: plate.energy(), entropy: plate.entropy(), heat: plate.heat() }
    }
}

fn verdict(id: &str, scope: Scope, found: f64, expected: f64, tolerance: f64, unit: &'static str) -> Verdict {
    let law = law(id).unwrap();
    Verdict { law, scope, measured: vec![found], expected: vec![expected], tolerance, unit }
}

pub fn check_plate(start: &PlateStart, plate: &Plate, accuracy: f64) -> Vec<Verdict> {
    let (heat, over_t) = plate.heat();
    let (heat, over_t) = (heat - start.heat.0, over_t - start.heat.1);
    let gained = plate.energy() - start.energy;
    // Differences of energies counted from absolute zero lose the last digits.
    let rounding = 1e-13 * start.energy;
    let mut out =
        vec![verdict("THE-1", Scope::Applies, gained - heat, 0.0, accuracy * heat.abs() + rounding, "J")];
    let made = plate.entropy() - start.entropy - over_t;
    let rounding = 1e-12 * start.entropy.abs();
    let tolerance = 1e-3 * accuracy * over_t.abs() + rounding;
    out.push(verdict("THE-2", Scope::Applies, (-made).max(0.0), 0.0, tolerance, "J/K"));
    if let (Some((resistance, storing)), [Edge::Held(a), Edge::Held(b), ..]) =
        (plate.resistance(), plate.edges())
        && plate.step_number() > 0
    {
        let steady = (a - b) / resistance;
        let scale = steady.abs() + plate.power(0).abs() + storing.abs();
        let tolerance = accuracy * scale;
        let scope = if storing.abs() <= tolerance {
            Scope::Applies
        } else {
            Scope::DoesNotApply {
                reason:
                    "This formula is for a bar whose temperatures have stopped changing. Here the bar is \
                 still warming up or cooling down, so more heat goes in at one end than comes out at the \
                 other."
                        .into(),
            }
        };
        out.push(verdict("THE-4", scope, plate.power(0) - steady, storing, tolerance, "W"));
    }
    out
}

/// `energy` and `entropy` are the gas's own when the cylinder was built.
pub fn check_cylinder(c: &Cylinder, energy: f64, entropy: f64, accuracy: f64) -> Vec<Verdict> {
    let [hot, cold] = c.heat();
    let moved = hot.abs() + cold.abs() + c.work().abs();
    let mut out = vec![verdict(
        "THE-1",
        Scope::Applies,
        c.energy() - energy - hot - cold - c.work(),
        0.0,
        accuracy * (moved + energy),
        "J",
    )];
    let bodies = -(hot / c.cycle.hot + cold / c.cycle.cold);
    let gas = c.entropy() - entropy;
    let scale = hot.abs() / c.cycle.hot + cold.abs() / c.cycle.cold + c.amount;
    let slack = accuracy * scale;
    out.push(verdict("THE-2", Scope::Applies, (-(gas + bodies)).max(0.0), 0.0, slack, "J/K"));
    out.push(verdict("THE-5", Scope::Applies, gas - c.heat_over_own_t(), 0.0, slack, "J/K"));
    if let Some(lap) = c.last_lap()
        && lap.heat[0] > 0.0
        && lap.stored.abs() < accuracy * lap.heat[0]
    {
        let over = (lap.efficiency() - c.cycle.carnot_limit()).max(0.0);
        out.push(verdict("THE-3", Scope::Applies, over, 0.0, accuracy, ""));
    }
    out
}
