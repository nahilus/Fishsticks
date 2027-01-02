//! Laws that can be read straight from the books of a system and an observer.

use crate::{Scope, UNSTEADY, Verdict, law};
use fs_bodies::{Books, Cause};
use fs_core::V3;

/// A force of the engine, as a student would call it.
fn plain(cause: &str) -> &str {
    match cause {
        "Gravity" | "Uniform gravity" => "gravity",
        "Spring" => "a spring",
        "Drag" => "drag",
        "Rod" => "a rod",
        "Pivot" => "a pivot",
        "Field" => "a field",
        "Collision" => "a collision",
        "Wall" => "a wall",
        "Contact" => "something that touches it",
        "Floor" => "the surface under it",
        _ => "something else",
    }
}

/// The forces that did more than `least` of something, such as "gravity and
/// a rod", with `before` in front. Nothing where there are none.
fn by(causes: &[Cause], least: f64, before: &str, of: impl Fn(&Cause) -> f64) -> String {
    let mut names: Vec<&str> = vec![];
    for c in causes.iter().filter(|c| of(c) > least) {
        if !names.contains(&plain(&c.name)) {
            names.push(plain(&c.name));
        }
    }
    match names.as_slice() {
        [] => String::new(),
        [one] => format!("{before}{one}"),
        [most @ .., last] => format!("{before}{} and {last}", most.join(", ")),
    }
}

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
    let pushers = by(&books.causes, rounding, " by ", |c| c.impulse.get().length());
    // Earth is itself pushed a little by all that falls. That is true, but not
    // what a student sees, so the larger of the two is named.
    let why = |needs: &str| {
        if impulse.length() >= shift.length() {
            format!("{needs} Here it is pushed from outside{pushers}.")
        } else {
            UNSTEADY.into()
        }
    };
    let needs = "The momentum of a system stays the same only when nothing outside it gives it a net push.";
    momentum("MOM-2", scope(inertial && !pushed, &why(needs)), impulse + shift);
    if single {
        let needs = "An object keeps its speed and direction only when no net force acts on it.";
        momentum("MOT-1", scope(inertial && !pushed, &why(needs)), impulse + shift);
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
    let unsteady = "the observer rides on something that is pushed or turned, if only a little, which changes how \
                    fast everything seems to them";
    // The largest of what crossed says why.
    let (worked, warmed, seen) =
        (books.work().abs(), books.heat_in.get().abs(), books.fictitious_work.get().abs());
    let workers = by(&books.causes, tolerance, " by ", |c| c.work.get().abs());
    let outside = if seen > worked.max(warmed) {
        unsteady.into()
    } else if warmed > worked {
        "heat comes in from rubbing against something outside".into()
    } else {
        format!("work is done on it from outside{workers}")
    };
    let why =
        format!("The energy of a system stays the same only when none enters or leaves. Here {outside}.");
    energy("ENE-2", scope(closed, &why), total, crossed);
    let lost = books.inner_work();
    let work = books.work() + books.fictitious_work.get() + lost;
    let why = if lost.abs() > tolerance {
        let how = by(&books.causes, tolerance, " by ", |c| c.inner_work.get().abs())
            .replace("something that touches it", "friction or a hit between things that touch")
            .replace("the surface under it", "friction with the surface under it");
        format!(
            "Motion and stored energy only trade places when nothing turns them into heat. Here some of that \
             energy is turned into heat{how}."
        )
    } else {
        let outside = if seen > worked {
            unsteady.into()
        } else {
            format!("work is done on the system from outside{workers}")
        };
        format!(
            "Motion and stored energy add up to the same total only when nothing outside adds or takes \
             any. Here {outside}."
        )
    };
    energy("ENE-3", scope(work.abs() <= tolerance, &why), mechanical, work);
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
    let late = "A push must reach both objects at the same moment. Here things move near light speed, where observers \
                disagree about what is the same moment, and for this one the push reached them at different times.";
    angular("ROT-1", scope(across.abs() <= tolerance, late), change - twist, across);
    angular(
        "ROT-2",
        scope(
            (twist + across).abs() <= tolerance,
            if across.abs() > tolerance {
                late
            } else if books.fictitious_angular.get().abs() > books.angular_impulse.get().abs() {
                UNSTEADY
            } else {
                "Angular momentum stays the same only when nothing outside twists the system about the observer's \
                 place. Here a push from outside acts to one side of that place, and so it twists the system."
            },
        ),
        change,
        twist + across,
    );
    out
}
