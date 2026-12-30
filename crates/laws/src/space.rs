//! Laws in the space that everything shares. See docs/engine/space.md.

use crate::{Verdict, verdict};
use fs_space::World;

/// Momentum, energy and angular momentum of everything there, with whichever
/// effects are on.
pub fn check_space(w: &World, accuracy: f64) -> Vec<Verdict> {
    if w.ids().next().is_none() {
        return vec![];
    }
    let [energy, push, round] = w.at_play();
    // What rounding may do to the whole, however little of it is at play.
    let least = w.rounding();
    let mut out = vec![];
    // What a step may be off is a part of the wanted precision, in metres.
    let whole = 1e-9 * push + least[1];
    out.push(verdict("MOM-2", None, w.momentum_change().length(), 0.0, whole, "kg·m/s"));

    let (change, [bounce, rub, waves, inside]) = w.energy();
    let heat = bounce + rub + inside;
    let left = heat + waves;
    // Waves are worked out with Newton's speeds, so they are off by the first
    // order beyond him.
    let order = w.track().fastest.min(1.0);
    let slack = accuracy * (energy + heat.abs()) + 10.0 * order * waves + w.fuzz() + least[0];
    out.push(verdict("ENE-2", None, change + left, 0.0, slack, "J"));
    let why = match (heat.abs() > slack, waves > slack) {
        (false, false) => None,
        (true, _) => Some(
            "This law needs that no motion turns into heat. Here things bounce, rub or \
             merge, and each time some of their motion becomes heat.",
        ),
        (false, true) => {
            Some("This law needs that nothing leaves the scene. Here waves of gravity carry energy away.")
        }
    };
    let expected = if why.is_some() { -left } else { 0.0 };
    out.push(verdict("ENE-3", why, change, expected, slack, "J"));

    let (change, taken) = w.spin_change();
    let slack = accuracy * round + 10.0 * order * taken.length() + least[2];
    let why = (taken.length() > slack).then_some(
        "This law needs that nothing leaves the scene. Here waves of gravity carry some of the turning away.",
    );
    let (found, expected) = match why {
        Some(_) => (change.dot(taken) / taken.length(), -taken.length()),
        None => (change.length(), 0.0),
    };
    out.push(verdict("ROT-2", why, found, expected, slack, "kg·m²/s"));
    out
}
