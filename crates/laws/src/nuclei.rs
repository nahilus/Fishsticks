//! Laws of decay and reactions. See docs/laws/nuclear-particles.md.

use crate::{Verdict, verdict};
use fs_core::math::exp;
use fs_nuclei::reaction::{Flying, Force, Reaction, UNITS, total};
use fs_nuclei::shower::State as End;
use fs_nuclei::{Pile, Sample, Shower};

/// Nuclei that decay by chance.
pub fn check_sample(sample: &Sample) -> Vec<Verdict> {
    let mut out = vec![];
    let (t, n) = sample.since();
    let left = sample.left() as f64;
    let part = exp(-sample.rate * t);
    let bare = n as f64 * part;
    out.push(if sample.fed {
        // The number stays, so it is off by all that would have decayed.
        let why = Some(
            "This formula is for a sample that is left alone. Here new nuclei keep coming in \
                        to replace those that decay.",
        );
        verdict("NUC-1", why, left - bare, n as f64 * (1.0 - part), 1e-9 * n as f64, "nuclei")
    } else {
        // Few events have a longer tail than a bell curve.
        let scatter = (bare * (1.0 - part)).sqrt();
        verdict("NUC-1", None, left - bare, 0.0, 5.0 * scatter + 3.0, "nuclei")
    });
    // Those older than a half-life against the younger ones.
    let [young, old] = sample.by_age();
    if young.1 > 5.0 && old.1 > 5.0 {
        let off = old.0 / old.1 - young.0 / young.1;
        let scatter = (1.0 / old.1 + 1.0 / young.1).sqrt();
        out.push(verdict("NUC-2", None, 100.0 * off, 0.0, 500.0 * scatter, "%"));
    }
    out
}

/// A reaction that happened: what came in with what flew out.
pub fn check_flight(reaction: &Reaction, came: &[Flying], out: &[Flying]) -> Vec<Verdict> {
    let ((p0, e0), (p1, e1)) = (total(came), total(out));
    let near = 1e-11 * e0;
    let kinetic = |all: &[Flying]| all.iter().map(Flying::kinetic).sum::<f64>();
    let freed = kinetic(out) - kinetic(came);
    let count = |of: &dyn Fn(&Flying) -> i32| {
        f64::from(out.iter().map(of).sum::<i32>() - came.iter().map(of).sum::<i32>())
    };
    let mut all = vec![verdict("NUC-3", None, freed - reaction.q(), 0.0, near, "MeV")];
    let mut kept = verdict("NUC-4", None, e1 - e0, 0.0, near, "MeV");
    kept.measured.extend([(p1 - p0).length(), count(&|f| f.what.charge)]);
    kept.expected.extend([0.0; 2]);
    all.push(kept);
    all.push(verdict("NUC-5", None, count(&|f| f.what.baryon), 0.0, 0.0, ""));
    let mut leptons = verdict("NUC-6", None, count(&|f| f.what.lepton[0]), 0.0, 0.0, "");
    leptons.measured.push(count(&|f| f.what.lepton[1]));
    leptons.expected.push(0.0);
    all.push(leptons);
    let strange = count(&|f| f.what.strange);
    if came.iter().chain(out).any(|f| f.what.strange != 0) {
        let weak = reaction.force() == Force::Weak && strange != 0.0;
        let why = weak.then_some(
            "Strangeness stays the same under the strong and the electromagnetic \
                                  force. Here the weak force is at work, and it can change strangeness by \
                                  1.",
        );
        // One more or one less, by whether the strange quark went or came.
        let expected = if weak { strange.signum() } else { 0.0 };
        all.push(verdict("NUC-7", why, strange, expected, 0.0, ""));
    }
    all.extend(check_threshold(reaction));
    all.extend(check_bounce(came, out));
    all
}

/// The least energy, against a search for the energy at which nothing is left
/// over for an observer who sees no total momentum.
fn check_threshold(reaction: &Reaction) -> Option<Verdict> {
    let says = reaction.threshold();
    if says == 0.0 {
        return None;
    }
    let needed: f64 = reaction.after.iter().map(|p| p.mass).sum();
    let spare = |kinetic: f64| {
        let (p, e) = total(&reaction.incoming(kinetic));
        (e * e - p.length_squared()).sqrt() - needed
    };
    let (mut a, mut b) = (0.0, 100.0 * needed);
    for _ in 0..200 {
        let middle = 0.5 * (a + b);
        if spare(middle) < 0.0 { a = middle } else { b = middle }
    }
    Some(verdict("NUC-8", None, a - says, 0.0, 1e-9 * needed, "MeV"))
}

/// Light off an electron: Compton's formula for the longer wave.
fn check_bounce(came: &[Flying], out: &[Flying]) -> Option<Verdict> {
    let [light, target] = came else { return None };
    let [a, b] = out else { return None };
    let on = if a.what == light.what { a } else { b };
    if light.what.id != "photon" || on.what != light.what || target.what.mass == 0.0 {
        return None;
    }
    // Wavelengths in units of h/mc, which are mc/p.
    let m = target.what.mass;
    let longer = m / on.p.length() - m / light.p.length();
    let turned = 1.0 - on.p.normalize().dot(light.p.normalize());
    let near = 1e-11 * (1.0 + m / on.p.length() + UNITS.energy(on.p, 0.0) / m);
    Some(verdict("QUA-10", None, longer - turned, 0.0, near, "h/mc"))
}

/// Neutrons and energy in a chain reaction.
pub fn check_pile(pile: &Pile) -> Vec<Verdict> {
    let q = pile.split().q();
    let splits = pile.used as f64;
    let near = 1e-9 * q * (1.0 + splits);
    vec![
        verdict("NUC-3", None, pile.energy - q * splits, 0.0, near, "MeV"),
        // Each split must take one neutron and give three.
        verdict(
            "NUC-5",
            None,
            pile.neutron_error() as f64 + (pile.made as f64 - 3.0 * splits),
            0.0,
            0.0,
            "neutrons",
        ),
    ]
}

/// Muons: how many land, and what their clocks show.
pub fn check_shower(shower: &Shower) -> Vec<Verdict> {
    let mut out = vec![];
    let (ended, landed) = shower.ended();
    if ended > 0 {
        let [says, scatter] = shower.says();
        out.push(verdict("NUC-1", None, landed as f64 - says, 0.0, 5.0 * scatter + 3.0, "muons"));
    }
    let off = |m: &fs_nuclei::Muon| {
        let gamma = 1.0 / (1.0 - m.speed * m.speed).sqrt();
        if m.own > 0.0 { (m.age / (gamma * m.own) - 1.0).abs() } else { 0.0 }
    };
    let flown = shower.muons().iter().filter(|m| m.state != End::Decayed || m.own > 0.0);
    if let Some(worst) = flown.map(off).max_by(f64::total_cmp) {
        // Close to c, 1 − v²/c² has few digits left.
        let slack = 1e-15 / (1.0 - shower.speed) + 1e-11;
        out.push(verdict("REL-9", None, 100.0 * worst, 0.0, 100.0 * slack, "%"));
    }
    out
}
