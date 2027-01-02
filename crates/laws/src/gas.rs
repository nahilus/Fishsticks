//! Laws of a gas made of molecules, read from a watch kept over a run.
//! See docs/laws/heat-gases.md.

use crate::{Scope, Verdict, law};
use fs_core::V3;
use fs_core::math::{ln, pow};
use fs_particles::{BINS, Gas, PARTS, ROWS, Watch};

/// How surely a statistical law must fail before it counts, in standard errors.
const SURE: f64 = 5.0;
/// A gas is dilute while molecules take up less than this part of the room.
pub const DILUTE: f64 = 0.1;
/// A piston slower than this, in units of √(kT/m), counts as slow.
const SLOW: f64 = 0.1;

/// Check every law that can be decided by now, for an observer moving at `by`
/// relative to the box.
pub fn check_gas(watch: &Watch, gas: &Gas, by: V3, accuracy: f64) -> Vec<Verdict> {
    let mut out = vec![];
    let mut say = |id, scope, measured, expected, tolerance, unit| {
        out.push(Verdict { law: law(id).unwrap(), scope, measured, expected, tolerance, unit });
    };
    let (n, d, k) = (gas.len() as f64, gas.directions() as f64, gas.boltzmann());
    let not = |reason: &str| Scope::DoesNotApply { reason: reason.into() };

    // ---- balances
    let impulse = gas.impulse_from_walls() - watch.impulse;
    let weight = gas.impulse_from_pull() - watch.weight;
    let change = gas.momentum(by) - (watch.momentum - by * gas.total_mass());
    let left = change - impulse - weight;
    let typical = (2.0 * gas.kinetic(V3::ZERO) * gas.total_mass()).sqrt() + gas.total_mass() * by.length();
    say(
        "MOM-1",
        Scope::Applies,
        left.to_array().to_vec(),
        vec![0.0; 3],
        // Pushes are whole numbers, so only these sums round.
        1e-12 * (typical + impulse.length() + weight.length()),
        "kg·m/s",
    );
    let (heat, work) = (gas.heat() - watch.heat, gas.work() - watch.work);
    // For a moving observer every push from a wall also does work.
    let seen = |kinetic: f64, p: V3| kinetic - by.dot(p);
    let now = seen(gas.kinetic(V3::ZERO), gas.momentum(V3::ZERO)) + gas.potential();
    let before = watch.energy - by.dot(watch.momentum);
    let work_seen = work - by.dot(impulse + weight);
    let scale = watch.scale.max(gas.kinetic(V3::ZERO)) + heat.abs() + work.abs() + work_seen.abs();
    say("THE-1", Scope::Applies, vec![now - before - heat - work_seen], vec![0.0], accuracy * scale, "J");

    // ---- entropy
    let gained =
        gas.disorder(PARTS, ROWS) - watch.disorder - (gas.heat_over_temperature() - watch.heat_over_t) / k;
    let cells = (PARTS * ROWS) as f64;
    // Near its highest value, entropy scatters by about half a unit of k_B for
    // each independent number that describes the state.
    let slack = cells / 2.0 + SURE * (cells / 2.0).sqrt();
    if n >= cells && gas.pull() == 0.0 {
        say("THE-2", Scope::Applies, vec![(-gained).max(0.0) * k], vec![0.0], slack * k, "J/K");
    }

    // ---- slow and sudden change
    let t = gas.temperature();
    let t_before = 2.0 * watch.kinetic / (n * d) / k;
    let thermal = (k * t_before * n / gas.total_mass()).sqrt();
    let calm = watch.is_calm(gas);
    if watch.piston > 0.0 && !watch.warmed && !watch.divided && gas.pull() == 0.0 && calm && single(gas) {
        // The room molecules take from each other adds to the push they give.
        let room = gas.room(t);
        let mine = n * gas.room_taken((t * t_before).sqrt());
        let slow = pow(watch.room / room, 2.0 / d)
            * fs_core::math::exp(2.0 / d * mine * (1.0 / room - 1.0 / watch.room));
        let ratio = t / t_before / slow;
        let scatter = SURE * (2.0 / (n * d)).sqrt() * 2.0 / (n * d).sqrt();
        let crowded = pow(gas.crowding(t), 2.0) * ln(watch.room / room).abs();
        if watch.piston < SLOW * thermal {
            let rush = 2.0 * watch.piston / thermal * ln(watch.room / room).abs();
            let tolerance = scatter + rush + crowded + accuracy;
            say("KIN-5", Scope::Applies, vec![ratio - 1.0], vec![0.0], tolerance, "");
        } else {
            let alone = (watch.kinetic + work) / watch.kinetic / slow;
            let tolerance = 2.0 * (gas.potential() / gas.kinetic(V3::ZERO)) + scatter + accuracy;
            let scope =
                not("This formula is for a slow squeeze, in which the gas stays even throughout. Here the \
                 piston moved too fast for the gas to keep up.");
            say("KIN-5", scope, vec![ratio - 1.0], vec![alone - 1.0], tolerance, "");
        }
    }

    // ---- equilibrium
    if !calm || !watch.excess.error().is_finite() {
        return out;
    }
    let mean = watch.kinetic_mean.get();
    let nkt = 2.0 * mean / d;
    let t = nkt / n / k;
    if single(gas) {
        let crowding = gas.crowding(t);
        let error = SURE * watch.excess.error() + crowding * crowding * nkt;
        let excess = watch.excess.get();
        if crowding <= DILUTE {
            // Each molecule finds a little less room than there is.
            say("KIN-1", Scope::Applies, vec![excess - crowding * nkt], vec![0.0], error, "J");
        } else {
            let scope =
                not("An ideal gas has molecules so small that their size does not matter. Here they fill a \
                 good part of the box, so each has less room to move and they push harder.");
            say("KIN-1", scope, vec![excess], vec![crowding * nkt], error, "J");
        }
    }
    let bulk = 0.5 * gas.total_mass() * by.length_squared();
    let own = if bulk > 0.0 {
        not("Temperature counts only the random motion of the molecules. Here the observer moves past the \
             gas, so they also see all the molecules drift together, and that is not heat.")
    } else {
        Scope::Applies
    };
    let walls: Vec<f64> = (0..2 * gas.directions()).filter_map(|w| gas.wall_temperature(w)).collect();
    if let Some(&wall) = walls.first() {
        // Set by the walls, found from the molecules.
        let measured = mean + bulk - d / 2.0 * n * k * wall;
        let error = SURE * watch.kinetic_mean.error() + accuracy * mean;
        say("KIN-2", own, vec![measured], vec![bulk], error, "J");
    } else if watch.unequal.len() > 1 {
        // Heavy and light molecules share alike.
        let (found, error): (Vec<f64>, Vec<f64>) =
            watch.unequal[1..].iter().map(|m| (m.get(), m.error())).unzip();
        let error = error.iter().map(|e| e * e).sum::<f64>().sqrt();
        say(
            "KIN-2",
            Scope::Applies,
            found,
            vec![0.0; watch.unequal.len() - 1],
            SURE * error + accuracy * t,
            "K",
        );
    }
    let (found, errors): (Vec<f64>, Vec<f64>) = watch.spread().into_iter().unzip();
    if errors.iter().all(|e| e.is_finite()) && gas.partner(0).is_none() {
        let expected =
            (0..BINS).map(|b| gas.share_between(Watch::edges(b).0, Watch::edges(b).1, walls.is_empty()));
        let off: Vec<f64> = found.iter().zip(expected).map(|(f, e)| f - e).collect();
        let error = errors.iter().map(|e| e * e).sum::<f64>().sqrt();
        say("KIN-3", Scope::Applies, off, vec![0.0; BINS], SURE * error + accuracy, "");
    }
    out
}

/// Molecules of one atom each, for which the theory of `room_taken` is meant.
fn single(gas: &Gas) -> bool {
    gas.partner(0).is_none()
}
