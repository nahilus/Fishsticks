//! Laws of decay and reactions. See docs/laws/nuclear-particles.md.

use crate::{Verdict, verdict};
use fs_core::math::{acos, cbrt, exp};
use fs_nuclei::chamber::Tally;
use fs_nuclei::reaction::{Flying, Force, Reaction, UNITS, total};
use fs_nuclei::shower::State as End;
use fs_nuclei::{Chamber, Nuclide, Quark, Shower, hill};

/// Everything in the chamber: what it finds there says which laws are at work.
pub fn check_chamber(c: &Chamber) -> Vec<Verdict> {
    let mut out = check_chance(c);
    if let Some(e) = c.events().next_back() {
        out.extend(check_flight(&e.reaction, &e.came, &e.out));
    }
    // The books of the whole chamber go with those of the latest event.
    let ((energy, counts), moved) = (c.off(), c.put.energy.get().abs());
    // Moving quarks and nuclei that push each other are followed in small steps.
    let slack = if c.push || !c.bags.is_empty() { 2e-4 * moved } else { 1e-11 * moved };
    let mut also = |id: &str, off: &[f64], tolerance: f64, unit| {
        let i = out.iter().position(|v| v.law.id == id).unwrap_or_else(|| {
            out.push(Verdict {
                measured: vec![],
                expected: vec![],
                ..verdict(id, None, 0.0, 0.0, 0.0, unit)
            });
            out.len() - 1
        });
        let v = &mut out[i];
        v.measured.extend(off);
        v.expected.extend(off.iter().map(|_| 0.0));
        v.tolerance += tolerance;
    };
    if moved > 0.0 {
        also("NUC-4", &[energy, counts[0] as f64], slack, "MeV");
        also("NUC-5", &[counts[1] as f64], 0.0, "");
        also("NUC-6", &[counts[2] as f64, counts[3] as f64], 0.0, "");
    }
    if c.happened > 0 {
        // What the nuclei gained and lost, all in all.
        let size = c.freed.get().abs() + c.q.get().abs() + c.now().energy.get().min(1e6);
        also("NUC-3", &[c.freed.get() - c.q.get()], 1e-9 * size, "MeV");
    }
    out.extend(check_matter(c));
    if c.hills.came > 0 || c.hills.chance.get() > 0.01 {
        out.push(check_hills(c));
    }
    out.extend(check_bags(c));
    out
}

/// Few events have a longer tail than a bell curve.
fn five(scatter: f64) -> f64 {
    5.0 * scatter + 3.0
}

/// Decays by chance: atoms, lumps, and waits.
fn check_chance(c: &Chamber) -> Vec<Verdict> {
    let mut out = vec![];
    let t = c.since();
    let (mut off, mut would, mut scatter, mut all) = (0.0, 0.0, 0.0, 0.0);
    for (_, n, left, rate) in c.originals().into_iter().filter(|o| o.3 > 0.0 && !c.calm) {
        let (n, part) = (n as f64, exp(-rate * t));
        off += left as f64 - n * part;
        would += n * (1.0 - part);
        scatter += n * part * (1.0 - part);
        all += n;
    }
    let lumps = &c.lumps;
    if all > 0.0 && c.fed {
        // The number stays, so it is off by all that would have decayed.
        let why = Some(
            "This formula is for a sample that is left alone. Here new nuclei keep coming in to replace those that decay.",
        );
        out.push(verdict("NUC-1", why, off, would, 1e-9 * all, "nuclei"));
    } else if all > 0.0 {
        out.push(verdict("NUC-1", None, off, 0.0, five(scatter.sqrt()), "nuclei"));
    } else if lumps.chance.get() > 0.0 {
        let off = lumps.came as f64 - lumps.chance.get();
        out.push(verdict("NUC-1", None, off, 0.0, five(lumps.scatter.get().sqrt()), "nuclei"));
    } else if c.waits.0 > 0 {
        // Each wait should be 1 on average, if counted in mean lives.
        let n = c.waits.0 as f64;
        out.push(verdict("NUC-1", None, c.waits.1.get() - n, 0.0, 5.0 * n.sqrt() + 5.0, "mean lives"));
    }
    // Those older than a half-life against the younger ones.
    let [young, old] = c.by_age;
    if young.chance.get() > 5.0 && old.chance.get() > 5.0 {
        let part = |t: &Tally| t.came as f64 / t.chance.get();
        let scatter = (1.0 / old.chance.get() + 1.0 / young.chance.get()).sqrt();
        out.push(verdict("NUC-2", None, 100.0 * (part(&old) - part(&young)), 0.0, 500.0 * scatter, "%"));
    }
    out
}

/// Light that fades, and charges that slow down.
fn check_matter(c: &Chamber) -> Vec<Verdict> {
    let mut out = vec![];
    let light = &c.light;
    if light.chance.get() > 0.01 {
        let off = light.came as f64 - light.chance.get();
        out.push(verdict("NUC-9", None, off, 0.0, five(light.scatter.get().sqrt()), "rays"));
    }
    if let Some(p) = c.path.filter(|p| p.energy[0] > 1.05 * p.energy[1]) {
        // How long the way should be: energy by energy, what each bit of it takes.
        const PARTS: usize = 400;
        let [from, to] = p.energy;
        let part = (from - to) / PARTS as f64;
        let bit = |i: usize| p.stuff.loss(p.what, to + part * (i as f64 + 0.5)).map_or(0.0, |l| part / l);
        let long: f64 = (0..PARTS).map(bit).sum();
        out.push(verdict("NUC-10", None, 100.0 * (p.length / long - 1.0), 0.0, 1.0, "%"));
    }
    out
}

/// Two nuclei through the hill between them, for those that meet head on: against
/// Gamow's formula, which is the sum done with pen and paper.
fn check_hills(c: &Chamber) -> Verdict {
    let off = c.hills.came as f64 - c.hills.chance.get();
    let mut v = verdict("NUC-11", None, off, 0.0, five(c.hills.scatter.get().sqrt()), "nuclei");
    if let Some(r) = c.rules.first() {
        let (a, b) = (r.before[0], r.before[1]);
        let near = c.nearest.unwrap_or(1e-14).max(2.0 * hill::touch(a, b));
        let (found, says) = (hill::through(a, b, near, 0.0), gamow(a, b, near));
        // In parts of what a thousandth would be worth.
        v.measured.push((found / says - 1.0) * 1e3 * v.tolerance / 5.0);
        v.expected.push(0.0);
    }
    v
}

/// The chance to get from distance `near`, where it turns back, to where they touch.
pub fn gamow(a: &fs_nuclei::Particle, b: &fs_nuclei::Particle, near: f64) -> f64 {
    let part = (hill::touch(a, b) / near).min(1.0);
    let e = hill::height(a, b, near);
    let wave = (2.0 * hill::reduced(a, b) * e).sqrt() / hill::HBAR_C;
    exp(-2.0 * wave * near * (acos(part.sqrt()) - (part * (1.0 - part)).sqrt()))
}

/// Quarks: thirds of charge that add up to whole ones, and no colour left.
fn check_bags(c: &Chamber) -> Option<Verdict> {
    if c.bags.is_empty() {
        return None;
    }
    let mut v = Verdict { measured: vec![], expected: vec![], ..verdict("NUC-12", None, 0.0, 0.0, 0.0, "") };
    for b in &c.bags {
        let sum = |of: &dyn Fn(&Quark) -> i32| b.quarks.iter().map(|q| of(&q.quark)).sum::<i32>();
        let sign = |q: &Quark| if q.anti { -1 } else { 1 };
        v.measured.push(f64::from(sum(&|q| q.thirds()) - 3 * b.what.charge));
        v.measured.push(f64::from(sum(&sign) - 3 * b.what.baryon));
        v.expected.extend([0.0; 2]);
    }
    Some(v)
}

/// A nucleus as a drop of liquid, with the book's four numbers. It is meant for
/// more than twenty protons and neutrons.
pub fn check_drop(n: &Nuclide) -> Option<Verdict> {
    let (z, a) = (f64::from(n.z), f64::from(n.a));
    let third = cbrt(a);
    let more = a - 2.0 * z;
    let says = 15.7 * a - 17.8 * third * third - 0.71 * z * (z - 1.0) / third - 23.6 * more * more / a;
    let off = 100.0 * (n.binding() / says - 1.0);
    (n.a >= 20).then(|| verdict("NUC-13", None, off, 0.0, 4.0, "%"))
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
