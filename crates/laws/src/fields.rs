//! Laws of electricity and magnetism, read from a field scene by an observer.
//! See docs/laws/electricity-magnetism.md.

use crate::{Scope, Verdict, law};
use fs_core::{Id, V3};
use fs_fields::maxwell::{Edge, Grid, Region};
use fs_fields::{Kind, Lab, Loop, Rule, Total};

/// A sphere to test Gauss's law on. Its equator tests the laws about loops.
pub type Probe = Loop;

struct Bench(Vec<Verdict>);

impl Bench {
    fn enter(
        &mut self,
        id: &str,
        why: Option<&str>,
        measured: f64,
        expected: f64,
        tolerance: f64,
        unit: &'static str,
    ) {
        self.0.push(Verdict {
            law: law(id).unwrap(),
            scope: match why {
                None => Scope::Applies,
                Some(reason) => Scope::DoesNotApply { reason: reason.into() },
            },
            measured: vec![measured],
            expected: vec![expected],
            tolerance,
            unit,
        });
    }
}

/// Sums fine enough to judge by. Close to a point or a wire they are not.
fn clear(parts: &[Total]) -> bool {
    let size = parts.iter().map(|p| p.size).fold(0.0, f64::max);
    parts.iter().all(|p| p.doubt <= 0.01 * size)
}

/// Check every law that the scene, the observer and the probe allow. `accuracy`
/// is the scene's limit for laws that hold only as closely as the time step does.
pub fn check_fields(lab: &Lab, by: Id, probe: Option<&Probe>, accuracy: f64) -> Vec<Verdict> {
    let mut out = Bench(vec![]);
    let nature = lab.nature();
    let eye = lab.eye(by);
    let slow = lab.approximations().iter().find(|a| a.name == "Fields act at once").map_or(0.0, |a| a.error);
    if let Some(p) = probe {
        let n = 20;
        // Metal is many panels, and these sums visit it from thousands of places.
        let has_metal = lab.ids().any(|i| matches!(lab.kind(i), Kind::Metal { .. }));
        let eye = if has_metal { eye.quick() } else { eye };
        let slow = slow + if has_metal { 2e-3 } else { 0.0 };
        let flux = eye.electric_flux(p.centre, p.radius, n);
        if let Some(q) = eye.charge_inside(p.centre, p.radius)
            && clear(&[flux])
            && flux.size > 0.0
        {
            let near = 4.0 * flux.doubt + (1e-12 + slow) * flux.size;
            out.enter("ELE-3", None, flux.value - q / nature.epsilon, 0.0, near, "V·m");
        }
        let flux = eye.magnetic_flux(p.centre, p.radius, n);
        if clear(&[flux]) && flux.size > 0.0 {
            out.enter("MAG-2", None, flux.value, 0.0, 4.0 * flux.doubt + (1e-12 + slow) * flux.size, "Wb");
        }
        round_a_loop(&mut out, lab, by, p, slow);
    }
    metal(&mut out, lab);
    whole(&mut out, lab, by, accuracy, slow);
    out.0
}

fn round_a_loop(out: &mut Bench, lab: &Lab, by: Id, p: &Probe, slow: f64) {
    let (eye, nature) = (lab.eye(by).quick(), lab.nature());
    let (round, change) = (eye.electric_round(p, 64), eye.magnetic_change(p, 16));
    let rough = |parts: &[Total]| parts.iter().map(|p| 4.0 * p.doubt + (1e-11 + slow) * p.size).sum::<f64>();
    let near = rough(&[round, change]) + 1e-7 * change.value.abs();
    let size = round.size.max(change.value.abs());
    if size > 0.0 && round.doubt.max(change.doubt) <= 0.01 * size {
        let why = (change.value.abs() > near).then_some(
            "Each place has a single voltage only while nothing magnetic changes. Here the magnetic field \
             through the loop is changing, and that drives a voltage all the way round it.",
        );
        let emf = if why.is_some() { -change.value } else { 0.0 };
        out.enter("ELE-4", why, round.value, emf, near, "V");
        out.enter("MAG-4", None, round.value + change.value, 0.0, near, "V");
    }
    // Currents that charge metal are not followed.
    let metal = lab.ids().any(|i| matches!(lab.kind(i), Kind::Metal { .. }));
    let (round, change) = (eye.magnetic_round(p, 64), eye.electric_change(p, 16));
    let me = nature.mu() * nature.epsilon;
    let change = Total { value: change.value * me, doubt: change.doubt * me, size: change.size * me };
    let current = nature.mu() * eye.current_through(p);
    let size = round.size.max(change.value.abs());
    if !metal && size > 0.0 && round.doubt.max(change.doubt) <= 0.01 * size {
        // Where the field crosses the loop at right angles, only rounding is left
        // of its part along the loop, however strong it is.
        let on = fs_fields::quadrature::across(p.normal.normalize()).0 * p.radius;
        let across = eye.field(p.centre + on).b.length() * p.radius * 1e-13;
        let near = rough(&[round, change]) + across + 1e-11 * current.abs() + 1e-7 * change.value.abs();
        out.enter("MAG-3", None, round.value - current - change.value, 0.0, near, "T·m");
    }
}

fn metal(out: &mut Bench, lab: &Lab) {
    let nature = lab.nature();
    let mut plates = vec![];
    for id in lab.ids() {
        let Kind::Metal { mesh, rule } = lab.kind(id) else { continue };
        let panels = lab.eye(id).panels(id);
        let most = panels.iter().map(|p| p.1.abs()).fold(0.0, f64::max) / nature.epsilon;
        if let Rule::Charge(q) = rule {
            let area = |p: &[V3; 3]| (p[1] - p[0]).cross(p[2] - p[0]).length() / 2.0;
            let size: f64 = panels.iter().map(|(p, s)| area(p) * s.abs()).sum();
            out.enter("ELE-1", None, lab.charge(id) - q, 0.0, 1e-11 * (size + q.abs()), "C");
        }
        if mesh.closed && most > 0.0 {
            let inside = lab.eye(id).field(V3::ZERO).e.length();
            out.enter("ELE-5", None, inside, 0.0, 4.0 / (mesh.len() as f64).sqrt() * most, "V/m");
        } else if !mesh.closed {
            plates.push(id);
        }
    }
    if let [a, b] = plates[..] {
        let eye = lab.eye(a);
        let gap = eye.position(b).length();
        let radius = eye.panels(a).iter().flat_map(|p| p.0).map(|v| v.length()).fold(0.0, f64::max);
        let (q, volts) = ((lab.charge(b) - lab.charge(a)) / 2.0, lab.volts(b) - lab.volts(a));
        let alone = lab.ids().all(|i| i == a || i == b || lab.charge(i) == 0.0);
        let balanced = (lab.charge(a) + lab.charge(b)).abs() < 1e-6 * q.abs();
        if alone && balanced && volts != 0.0 {
            // Eq. 25.3 and 25.13. Kirchhoff's correction says what the edges add.
            let pi = fs_core::math::PI;
            let ideal = 0.5 * nature.epsilon * pi * radius * radius / gap * volts * volts;
            let edge = gap / (pi * radius) * (fs_core::math::ln(16.0 * pi * radius / gap) - 1.0);
            let why = (edge > 0.3).then_some(
                "This formula is for plates that are wide and close together. Here \
                                        they are so far apart that the field spreads out past the edges, \
                                        and that holds extra energy.",
            );
            let whole = lab.stored_energy();
            let (more, near) = if why.is_some() { (ideal * edge, 0.5 * edge) } else { (0.0, 1.3 * edge) };
            out.enter("ELE-6", why, whole - ideal, more, near * ideal, "J");
        }
    }
}

/// Laws about the whole scene since the last change by hand.
fn whole(out: &mut Bench, lab: &Lab, by: Id, accuracy: f64, slow: f64) {
    let free: Vec<Id> = lab.ids().filter(|&i| lab.mass(i).is_some()).collect();
    let winding =
        |i: &Id| matches!(lab.kind(*i), Kind::Magnet { .. } | Kind::Coil { .. } | Kind::Circuit { .. });
    let charged = free.iter().any(|&i| lab.charge(i) != 0.0);
    let circuits = lab.ids().any(|i| matches!(lab.kind(i), Kind::Circuit { .. }));
    // Energy between charges near light speed is not theirs alone.
    if lab.is_fast() || free.is_empty() && !circuits {
        return;
    }
    let b = lab.books(by);
    // What a loose magnet and a loose charge do to each other is of the size
    // that this level of theory leaves out, and so are its accounts.
    if !(charged && free.iter().any(winding)) {
        let near = (accuracy + slow) * (b.energy_scale + b.energy_step)
            + 1e-12 * (b.kinetic_now + lab.stored_energy().abs());
        out.enter("ENE-1", None, b.energy_error(), 0.0, near, "J");
        let crossed = b.battery + b.hand;
        let why = (crossed.abs() > near).then_some(
            "Energy stays the same only when none enters or leaves. Here a battery or a moving hand does \
             work, which adds or takes away energy.",
        );
        let change = b.kinetic + b.stored + b.heat;
        out.enter("ENE-2", why, change, if why.is_some() { crossed } else { 0.0 }, near, "J");
    }
    if free.is_empty() {
        return;
    }
    let near = (accuracy + slow) * b.momentum_scale + 1e-12 * b.momentum_now;
    let left = b.momentum - b.impulse;
    let zero = V3::ZERO;
    let mut momentum = |id: &str, why: Option<&str>, measured: V3, expected: V3| {
        out.0.push(Verdict {
            law: law(id).unwrap(),
            scope: match why {
                None => Scope::Applies,
                Some(reason) => Scope::DoesNotApply { reason: reason.into() },
            },
            measured: measured.to_array().to_vec(),
            expected: expected.to_array().to_vec(),
            tolerance: near,
            unit: "kg·m/s",
        });
    };
    momentum("MOM-1", None, left, zero);
    let why = (b.impulse.length() > near).then_some(
        "Momentum stays the same only when nothing outside pushes. Here something that is held in place, \
         or far away, pushes on the objects that are free to move.",
    );
    momentum("MOM-2", why, b.momentum, if why.is_some() { b.impulse } else { zero });
    // Only magnetic forces on loose charges.
    let still = |i: Id| lab.eye(by).velocity(i) == V3::ZERO;
    let all_charges = free.iter().all(|i| !winding(i));
    let others = lab.ids().filter(|i| !free.contains(i));
    let (mut magnetic, mut electric, mut moving) =
        (lab.far_away().b != zero, lab.far_away().e != zero, false);
    for i in others {
        let source = !matches!(lab.kind(i), Kind::Mark | Kind::Gone);
        let is_winding = winding(&i) || matches!(lab.kind(i), Kind::Wire { .. });
        (magnetic, electric) = (magnetic || is_winding, electric || (source && !is_winding));
        moving |= source && !still(i);
    }
    if all_charges && charged && free.len() == 1 && magnetic && !electric && !circuits && !lab.far_away().g {
        let start = lab.eye(by).velocity(Lab::START);
        let why = (moving || start != zero).then_some(
            "A magnetic force only turns a charge, and never speeds it up. Here the observer \
                        moves past the magnet, so to them there is an electric field too, and that can \
                        speed the charge up or slow it down.",
        );
        let expected = if why.is_some() { b.hand } else { 0.0 };
        out.enter(
            "MAG-1",
            why,
            b.kinetic,
            expected,
            1e-9 * (b.kinetic_now + b.energy_scale) + slow * b.energy_scale,
            "J",
        );
    }
}

/// Check the laws of Maxwell's equations on a whole grid.
pub fn check_light(grid: &Grid) -> Vec<Verdict> {
    let mut out = Bench(vec![]);
    let nature = grid.nature();
    let n = grid.cells();
    // The layer at the sides that soaks up light is no real material: it drains B
    // as well as E, and so has magnetic charge. Keep out of it.
    let layer = if let Edge::Fades(cells) = grid.edge() { cells + 1 } else { 0 };
    let inner = Region { low: n.map(|n| layer.max(n / 8)), high: n.map(|n| n - layer.max(n / 8)) };
    let (flux, size) = grid.magnetic_flux(&inner);
    if size > 0.0 {
        // Rounding adds up as the steps do.
        let near = 1e-15 * (100.0 + (grid.step_number() as f64).sqrt()) * size;
        let left = grid.magnetic_leak(layer);
        out.enter("MAG-2", None, flux.abs().max(left.0), 0.0, near.max(1e-11 * left.1), "Wb");
    }
    // How coarse the grid is against the smallest thing on it.
    let smooth = |w: f64| {
        let x = grid.side() / w;
        x * x
    };
    let widths = grid.clouds().iter().map(|q| q.width).chain(grid.antennas().iter().map(|a| a.width));
    let rough = widths.map(smooth).fold(0.0, f64::max);
    let (error, size) = grid.energy_error();
    if size > 0.0 {
        let limit = (0.1 * rough).max(0.02 * smooth(grid.finest()));
        out.enter("MAG-6", None, error, 0.0, limit * size, "J");
    }
    let isolated = grid.edge() == Edge::Repeats && grid.antennas().is_empty();
    if isolated && !grid.clouds().is_empty() {
        let (all, clouds) = grid.momentum_change();
        let whole = grid.field_momentum().length() + clouds.length();
        let near = 0.1 * rough * whole;
        out.enter("MAG-5", None, all.length(), 0.0, near, "kg·m/s");
        let why = (clouds.length() > near).then_some(
            "This counts the momentum of the charges alone. Here light carries momentum too, and gave \
                 some of it to the charges. With the light counted in, momentum is conserved.",
        );
        let from = if why.is_some() { grid.field_momentum_lost().length() } else { 0.0 };
        out.enter("MOM-2", why, clouds.length(), from, near, "kg·m/s");
    }
    if isolated && grid.clouds().is_empty() && size > 0.0 {
        // A flat pulse in empty space: E = cB all along it.
        let (mut e, mut b) = (0.0, 0.0);
        for x in 0..n[0] {
            let f = grid.field([x, 0, 0]);
            (e, b) = (e + f.e.length_squared(), b + f.b.length_squared());
        }
        let (e, b) = (e.sqrt(), nature.c * b.sqrt());
        // E sits half a cell from B, and is averaged to meet it.
        out.enter("MAG-7", None, e - b, 0.0, 0.2 * smooth(grid.finest()) * e, "V/m");
    }
    out.0
}
