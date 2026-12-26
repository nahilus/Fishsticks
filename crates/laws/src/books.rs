//! Laws that can be read straight from the books of a system and an observer.

use crate::{Scope, Verdict, law};
use fs_bodies::Books;
use fs_core::V3;

/// Check every law the books cover. `accuracy` is the scene's limit for laws
/// that hold only as closely as the time step allows, as a fraction of the
/// energy that has moved.
pub fn check(books: &Books, accuracy: f64) -> Vec<Verdict> {
    let mut out = vec![];
    if !books.readable() {
        return out;
    }
    let single = books.system().ids().len() == 1;

    let impulse = books.impulse();
    let shift = books.fictitious_impulse.get();
    let change = books.momentum.get();
    let rounding = books.momentum_rounding + accuracy * books.momentum_scale;
    let inertial = shift.length() <= rounding;
    let mut momentum = |id, scope, expected: V3| {
        out.push(Verdict {
            law: law(id).unwrap(),
            scope,
            measured: change.to_array().to_vec(),
            expected: expected.to_array().to_vec(),
            tolerance: rounding,
            unit: "kg·m/s",
        });
    };
    let pushed = impulse.length() > rounding;
    let scope = |ok: bool, reason: &str| {
        if ok { Scope::Applies } else { Scope::DoesNotApply { reason: reason.into() } }
    };
    let why = if inertial {
        "Something outside the system pushes on it"
    } else {
        "The observer accelerates or turns"
    };
    momentum("MOM-2", scope(inertial && !pushed, why), impulse + shift);
    if single {
        momentum("MOT-1", scope(inertial && !pushed, why), impulse + shift);
    }
    let left = change - impulse - shift;
    out.push(Verdict {
        law: law("MOM-1").unwrap(),
        scope: Scope::Applies,
        measured: left.to_array().to_vec(),
        expected: vec![0.0; 3],
        tolerance: rounding,
        unit: "kg·m/s",
    });

    let tolerance = accuracy * books.energy_scale + books.energy_rounding;
    let mut energy = |id, scope, measured: f64, expected: f64| {
        out.push(Verdict {
            law: law(id).unwrap(),
            scope,
            measured: vec![measured],
            expected: vec![expected],
            tolerance,
            unit: "J",
        });
    };
    let crossed = books.work() + books.heat_in.get() + books.fictitious_work.get();
    let mechanical = books.kinetic.get() + books.potential();
    let total = mechanical + books.internal.get();
    energy("ENE-1", Scope::Applies, books.energy_error(), 0.0);
    let closed = crossed.abs() <= tolerance;
    energy("ENE-2", scope(closed, "Energy crosses the system's boundary"), total, crossed);
    let lost = books.inner_work();
    let work = books.work() + books.fictitious_work.get() + lost;
    let why = if lost.abs() > tolerance {
        "Friction or drag turns motion into heat"
    } else {
        "Work is done from outside the system"
    };
    energy("ENE-3", scope(work.abs() <= tolerance, why), mechanical, work);
    if single {
        let left = books.kinetic.get() - books.all_work.get() - books.fictitious_work.get();
        energy("ENE-4", Scope::Applies, left, 0.0);
    }

    let twist = books.angular_impulse.get() + books.fictitious_angular.get();
    let tolerance = books.angular_rounding + accuracy * books.angular_scale;
    let change = books.angular.get();
    let mut angular = |id, scope, measured: f64, expected: f64| {
        out.push(Verdict {
            law: law(id).unwrap(),
            scope,
            measured: vec![measured],
            expected: vec![expected],
            tolerance,
            unit: "kg·m²/s",
        });
    };
    let across = books.angular_across.get();
    let late = "Something with a size was hit near light speed, and for this observer the push did not reach both at \
                one moment";
    angular("ROT-1", scope(across.abs() <= tolerance, late), change - twist, across);
    angular(
        "ROT-2",
        scope(
            (twist + across).abs() <= tolerance,
            if across.abs() > tolerance { late } else { "There is a torque from outside about this anchor" },
        ),
        change,
        twist + across,
    );
    out
}
