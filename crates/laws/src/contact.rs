//! Laws that can be read from the impacts and contacts of the last step. They
//! are about surfaces relative to each other, so no observer is named.

use crate::{Scope, Verdict, law};
use fs_bodies::{Force, Friction, Surface, World};

/// Check every contact law on what the last step did.
pub fn check_contact(world: &World) -> Vec<Verdict> {
    let mut out = vec![];
    let surface = |cause: usize| match world.forces()[cause] {
        Force::Contact { surface, .. } | Force::Floor { surface, .. } => surface,
        _ => Surface::smooth(0.0),
    };
    let mut enter = |id, why: Option<&str>, measured: f64, expected: f64, tolerance, unit| {
        out.push(Verdict {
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
    };

    let fastest = world.impacts().iter().map(|i| i.approach.abs() + i.slip.0.abs()).fold(0.0, f64::max);
    for i in world.impacts().iter().filter(|i| i.impulse > 0.0) {
        let e = surface(i.cause).bounce;
        let speed = fastest;
        // Several points can ask for speeds that disagree by as much as round
        // ground bends under a block, and then none gets exactly its own.
        let rounding = if i.points > 1 { 5e-7 } else { 1e-10 } * speed + 1e-14;
        // The engine says when it gave up on a bounce, and the law then fails
        // by the whole rebound.
        let why = (i.used != e).then_some(
            "Each bounce should keep a fixed share of the speed. Here the next bounce would be too tiny \
             for the app to follow, so it lets the object come to rest instead.",
        );
        // Where it did not approach, another point pushed it.
        if i.approach > rounding {
            enter("CON-1", why, i.separation - e * i.approach, (i.used - e) * i.approach, rounding, "m/s");
        }

        // What a push along the surface adds to the push along the normal, when
        // the two are coupled by turning, or by another point of contact.
        let rubbed = -i.rub * (i.slip.0 + i.slip.1) / 2.0;
        let rule = 0.5 * i.effective_mass * (1.0 - i.used * i.used) * i.approach * i.approach;
        let extra = i.impulse * (i.approach - i.separation) / 2.0 - rule;
        let heat = i.heat + i.friction_heat;
        let size = 1e-10 * (i.impulse + i.rub.abs()) * (speed + 1e-4);
        let why = if i.points > 1 {
            Some(
                "This formula is for a hit at a single point. Here several points hit at once and share \
                 the push.",
            )
        } else if i.rub != 0.0 {
            Some(
                "This formula counts only the heat from squashing. Here the surfaces also rub as they \
                 hit, and friction makes more heat.",
            )
        } else {
            None
        };
        let more = if why.is_some() { rubbed + extra } else { 0.0 };
        enter("CON-2", why, heat - rule, more, size, "J");
        let why = if i.rub != 0.0 {
            Some(
                "A hit loses no motion only if it is perfectly bouncy and without friction. Here the \
                 surfaces rub as they hit, so some motion turns into heat.",
            )
        } else if i.used < 1.0 {
            Some(
                "A hit loses no motion only if it is perfectly bouncy. Here the objects bounce back \
                 slower than they came, so some motion turns into heat.",
            )
        } else {
            None
        };
        enter("CON-3", why, heat, if why.is_some() { rule + rubbed + extra } else { 0.0 }, size, "J");
    }

    for c in world.contacts() {
        let s = surface(c.cause);
        let (n, f) = (c.press, c.rub.abs());
        let excess = match c.friction {
            Friction::Slides => f - s.slide * n,
            Friction::Holds | Friction::Changes => (f - s.stick.max(s.slide) * n).max(0.0),
        };
        enter("CON-4", None, excess, 0.0, 1e-8 * (n.abs() + f), "N");
        enter("CON-5", None, n.min(0.0), 0.0, 0.0, "N");
        // Places are followed in steps, so a push that changes within one
        // leaves an overlap of the order of the square of the step.
        let size = world.solid(c.a).reach().max(1e-3);
        enter("CON-5", None, c.gap.min(0.0), 0.0, 1e-5 * size, "m");
    }
    out
}
