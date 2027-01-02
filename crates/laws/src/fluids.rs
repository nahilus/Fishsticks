//! Laws of liquids at rest and in motion. See docs/laws/fluids.md.

use crate::{Scope, Verdict, law};
use fs_core::V3;
use fs_core::math::PI;
use fs_fluids::{Flow, Path, Pipe, Tank};

fn scope(applies: bool, reason: &str) -> Scope {
    if applies { Scope::Applies } else { Scope::DoesNotApply { reason: reason.into() } }
}

fn verdict(
    id: &str,
    scope: Scope,
    measured: Vec<f64>,
    expected: Vec<f64>,
    tolerance: f64,
    unit: &'static str,
) -> Verdict {
    Verdict { law: law(id).unwrap(), scope, measured, expected, tolerance, unit }
}

/// Why the usual weight does not count in a tank that is being lifted.
fn lifted(tank: &Tank) -> &'static str {
    if tank.lift > 0.0 {
        "This formula uses the usual weight of the liquid. Here the tank speeds up upwards, so everything in it \
         feels heavier and the liquid presses harder."
    } else {
        "This formula uses the usual weight of the liquid. Here the tank speeds up downwards, so everything in it \
         feels lighter and the liquid presses less."
    }
}

pub fn check_tank(tank: &Tank, accuracy: f64) -> Vec<Verdict> {
    let level = tank.level();
    let mut out = vec![];
    if !tank.floats.is_empty() {
        let (mut found, mut expected, mut size) = (vec![], vec![], 0.0f64);
        for i in 0..tank.floats.len() {
            let moved = tank.density * tank.displaced(i, level);
            found.push(tank.buoyancy(i, level) - moved * tank.g);
            expected.push(moved * tank.lift);
            size += moved * tank.felt();
        }
        let ok = scope(tank.lift == 0.0, lifted(tank));
        // A round surface is summed ring by ring.
        let rings = 4.0 / (tank.rings * tank.rings) as f64;
        out.push(verdict("FLU-2", ok, found, expected, (accuracy + rings) * size, "N"));
    }
    // Two ways to the pressure at the floor: from the depth, and from all that
    // the liquid has to carry.
    let carried: f64 = (0..tank.floats.len()).map(|i| tank.buoyancy(i, level)).sum();
    let floor = tank.air + (tank.density * tank.liquid * tank.felt() + carried) / tank.area;
    let deep = tank.air + tank.density * tank.g * level;
    let extra = tank.density * tank.lift * level;
    let ok = scope(tank.lift == 0.0, lifted(tank));
    out.push(verdict(
        "FLU-1",
        ok,
        vec![floor - deep],
        vec![extra],
        accuracy * (floor - tank.air).abs(),
        "Pa",
    ));
    if tank.is_still() && tank.lift == 0.0 && tank.floats.iter().all(|f| !f.held) {
        let short = tank.scale() - tank.weight();
        out.push(verdict(
            "MOM-1",
            Scope::Applies,
            vec![short, 0.0, 0.0],
            vec![0.0; 3],
            accuracy * tank.weight(),
            "N",
        ));
    }
    out
}

/// How closely a grid can follow the flow: a few times (cell / narrowest gap)².
fn coarse(flow: &Flow) -> f64 {
    let [w, h] = flow.size();
    let mut least = h;
    for x in 0..w {
        let mut open = 0;
        for y in 0..=h {
            if y < h && flow.solid(x, y) == 0 {
                open += 1;
            } else {
                if open > 0 {
                    least = least.min(open);
                }
                open = 0;
            }
        }
    }
    8.0 / (least * least) as f64
}

/// Compare two cross-sections, `a` upstream of `b`.
pub fn check_flow(flow: &Flow, a: usize, b: usize, accuracy: f64) -> Vec<Verdict> {
    let s = flow.between(a, b);
    let rough = accuracy + coarse(flow);
    let size = (s.mass[0].abs() + s.mass[1].abs()) / 2.0
        + flow.density() * flow.fastest() * s.open[0] * 0.02
        + s.gathered.abs();
    let tolerance = rough * size + s.blur[0];
    let steady = scope(
        s.gathered.abs() <= tolerance,
        "The same amount flows through every part only once the flow is steady. Here it has not settled \
         yet, and liquid is still building up or draining between the two places.",
    );
    let mut out = vec![verdict(
        "FLU-3",
        steady,
        vec![s.mass[0] - s.mass[1]],
        vec![s.gathered],
        tolerance,
        "kg/s per m",
    )];
    // The largest of the terms that have to cancel.
    let speed2 = flow.fastest() * flow.fastest();
    let wall = flow.viscosity() * flow.fastest() * 8.0;
    let size =
        flow.density() * speed2 * s.open[0].max(s.open[1]) + s.entering.length() + s.gained.length() + wall;
    let tolerance = rough * size + s.blur[1];
    let steady = scope(
        s.gained.length() <= tolerance,
        "This law is for a steady flow. Here the liquid is still speeding up or slowing down, and that \
         takes part of the push.",
    );
    let left = s.entering - s.on_solids;
    out.push(verdict(
        "FLU-6",
        steady,
        left.to_array().to_vec(),
        s.gained.to_array().to_vec(),
        tolerance,
        "N per m",
    ));
    out
}

/// Bernoulli along the way of the liquid, for an observer who moves at `by`
/// relative to the channel. `path` must have been followed for that observer.
pub fn check_path(flow: &Flow, path: &Path, by: V3, accuracy: f64) -> Option<Verdict> {
    let (first, last) = (*path.points.first()?, *path.points.last()?);
    if path.points.len() < 3 {
        return None;
    }
    let passing = flow.density() * by.dot(flow.velocity_at(last) - flow.velocity_at(first));
    let expected = path.pumped + path.rubbed - path.hurried - passing;
    let size = path.scale + path.rubbed.abs() + path.pumped.abs() + path.hurried.abs() + passing.abs();
    let tolerance = (accuracy + coarse(flow)) * size + path.blur;
    let most = [
        (
            path.pumped.abs(),
            "Pressure and speed trade places only when nothing adds energy on the way. Here a pump pushes \
             the liquid along and adds energy.",
        ),
        (
            path.rubbed.abs(),
            "Pressure and speed trade places only when the liquid flows without friction. Here it is \
             thick and rubs against itself and the walls, which turns some of its energy into heat.",
        ),
        (
            path.hurried.abs(),
            "Pressure and speed trade places like this only in a steady flow. Here the flow is still \
             changing with time.",
        ),
        (
            passing.abs(),
            "This law is for a flow that looks steady to the observer. Here the observer moves past the \
             pipe, so to them the flow at each place keeps changing.",
        ),
    ];
    let (_, why) = most.into_iter().fold((0.0, ""), |m, x| if x.0 > m.0 { x } else { m });
    let ok = scope(expected.abs() <= tolerance, why);
    Some(verdict("FLU-4", ok, vec![path.change], vec![expected], tolerance, "Pa"))
}

/// A pipe whose flow has settled.
pub fn check_pipe(pipe: &Pipe, accuracy: f64) -> Verdict {
    let r = pipe.radius;
    let smooth = PI * r * r * r * r * pipe.drop / (8.0 * pipe.viscosity * pipe.length);
    let found = pipe.flow();
    if pipe.is_smooth() {
        let rings = pipe.speeds().len() as f64;
        let tolerance = (accuracy + 2.0 / (rings * rings)) * smooth.abs();
        return verdict("FLU-5", Scope::Applies, vec![found - smooth], vec![0.0], tolerance, "m³/s");
    }
    let measured = PI * r * r * pipe.measured_rough_speed();
    // The rule fitted to measurements is itself good to about a tenth.
    verdict(
        "FLU-5",
        scope(
            false,
            "This formula is for slow, smooth flow. Here the flow is so fast that it breaks up into \
             swirls, which hold it back.",
        ),
        vec![found - smooth],
        vec![measured - smooth],
        0.1 * measured,
        "m³/s",
    )
}
