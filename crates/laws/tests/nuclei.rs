//! Stage 13: NUC-1 to NUC-8, QUA-10 for light off electrons, and REL-9 for
//! muons.

use fs_core::constants::NATURE;
use fs_core::math::cos;
use fs_core::{Random, V3};
use fs_laws::harness::close;
use fs_laws::{State, Verdict, check_flight, check_pile, check_sample, check_shower};
use fs_nuclei::reaction::{UNITS, total};
use fs_nuclei::{PARTICLES, Pile, Reaction, Sabotage, Sample, Shower, Wrong};

#[track_caller]
fn is(all: &[Verdict], id: &str, state: State) {
    let v = all.iter().find(|v| v.law.id == id).unwrap_or_else(|| panic!("{id} was not checked"));
    assert_eq!(v.state(), state, "{id}: {v:?}");
}

// ---- chance

#[test]
fn nuc_1_2_hold_for_few_and_for_many() {
    for (count, seeds) in [(20, 40), (400, 20), (20_000, 2)] {
        for seed in 0..seeds {
            let mut s = Sample::new(count, 5730.0, 57.3, seed);
            for _ in 0..5 {
                (0..100).for_each(|_| s.step());
                for v in check_sample(&s) {
                    assert_eq!(v.state(), State::Holds, "{count} {seed}: {v:?}");
                }
            }
        }
    }
}

#[test]
fn nuc_1_fails_while_something_eats() {
    let mut s = Sample::new(400, 100.0, 1.0, 7);
    s.feed(true);
    (0..300).for_each(|_| s.step());
    is(&check_sample(&s), "NUC-1", State::FailsAsPredicted);
    is(&check_sample(&s), "NUC-2", State::Holds);
    // From the moment that it stops, the clock runs.
    s.feed(false);
    (0..100).for_each(|_| s.step());
    is(&check_sample(&s), "NUC-1", State::Holds);
    assert!((150..250).contains(&s.left()), "{}", s.left());
}

#[test]
fn sabotage_is_caught() {
    for (bug, id) in [(Sabotage::Memory, "NUC-2"), (Sabotage::Hasty, "NUC-1")] {
        let mut s = Sample::new(200_000, 100.0, 1.0, 3);
        s.sabotage = Some(bug);
        (0..200).for_each(|_| s.step());
        is(&check_sample(&s), id, State::Broken);
    }
}

// ---- reactions

fn known() -> Vec<(&'static str, Reaction, f64)> {
    let r = Reaction::of;
    vec![
        ("PET scan", r(&["positron", "electron"], &["photon", "photon"]), 1.022),
        ("Sun", r(&["proton", "proton"], &["deuteron", "positron", "neutrino"]), 0.420),
        ("Fusion reactor", r(&["deuteron", "triton"], &["alpha", "neutron"]), 17.59),
        ("Smoke alarm", r(&["americium-241"], &["neptunium-237", "alpha"]), 5.638),
        ("Banana", r(&["potassium-40"], &["calcium-40", "electron", "antineutrino"]), 1.311),
        ("Old wood", r(&["carbon-14"], &["nitrogen-14", "electron", "antineutrino"]), 0.1565),
        ("Free neutron", r(&["neutron"], &["proton", "electron", "antineutrino"]), 0.782),
        ("Muon", r(&["muon"], &["electron", "antineutrino", "muon-neutrino"]), 105.147),
        (
            "Fission",
            r(&["neutron", "uranium-235"], &["barium-141", "krypton-92", "neutron", "neutron", "neutron"]),
            173.3,
        ),
    ]
}

#[test]
fn nuc_3_to_6_hold_for_known_reactions() {
    let mut dice = Random::new(43);
    for (name, r, q) in known() {
        assert_eq!(r.wrong(), [], "{name}");
        assert!((r.q() - q).abs() < 0.002 * q + 5e-4, "{name}: {}", r.q());
        for _ in 0..50 {
            let k = if r.before.len() > 1 { dice.range(0.01, 20.0) } else { 0.0 };
            let out = r.happen(k, &mut dice).unwrap();
            let all = check_flight(&r, &r.incoming(k), &out);
            assert!(all.len() >= 4);
            for v in all {
                assert_eq!(v.state(), State::Holds, "{name}: {v:?}");
            }
        }
    }
}

#[test]
fn all_observers_agree_on_what_was_kept() {
    let (_, r, _) = known().remove(2);
    let mut dice = Random::new(1);
    let (came, out) = (r.incoming(0.1), r.happen(0.1, &mut dice).unwrap());
    let v = V3::new(0.6, -0.3, 0.1);
    let moved = |all: &[fs_nuclei::Flying]| -> Vec<_> {
        let one = |f: &fs_nuclei::Flying| fs_nuclei::Flying {
            what: f.what,
            p: UNITS.relative_momentum(f.p, f.what.mass, v),
        };
        all.iter().map(one).collect()
    };
    for v in check_flight(&r, &moved(&came), &moved(&out)) {
        assert_eq!(v.state(), State::Holds, "{v:?}");
    }
}

#[test]
fn what_nature_never_does_is_refused_for_the_right_reason() {
    let r = Reaction::of;
    for (reaction, wrong) in [
        (r(&["proton"], &["positron", "photon"]), vec![Wrong::Baryon, Wrong::Electron]),
        (r(&["neutron"], &["proton", "electron"]), vec![Wrong::Electron, Wrong::Spin]),
        (r(&["muon"], &["electron", "photon"]), vec![Wrong::Electron, Wrong::Muon]),
        (r(&["neutron"], &["photon", "photon"]), vec![Wrong::Baryon, Wrong::Spin]),
        (r(&["proton"], &["neutron", "positron", "neutrino"]), vec![Wrong::Energy]),
        (r(&["electron"], &["photon", "neutrino"]), vec![Wrong::Charge]),
        (r(&["electron", "positron"], &["photon"]), vec![Wrong::Momentum]),
        (r(&["pion-minus", "proton"], &["pion-zero", "lambda"]), vec![Wrong::Strangeness]),
    ] {
        assert_eq!(reaction.wrong(), wrong, "{reaction:?}");
    }
}

#[test]
fn nuc_7_strangeness_is_kept_unless_the_weak_force_is_at_work() {
    let mut dice = Random::new(7);
    let made = Reaction::of(&["pion-minus", "proton"], &["kaon-zero", "lambda"]);
    let decays = Reaction::of(&["lambda"], &["proton", "pion-minus"]);
    for (r, k, state) in [(made, 2000.0, State::Holds), (decays, 0.0, State::FailsAsPredicted)] {
        assert_eq!(r.wrong(), []);
        let out = r.happen(k, &mut dice).unwrap();
        is(&check_flight(&r, &r.incoming(k), &out), "NUC-7", state);
    }
}

#[test]
fn nuc_8_the_least_energy_is_the_least() {
    let mut dice = Random::new(8);
    // The first antiprotons took 5.63 GeV, not the 1.88 that they weigh.
    let r = Reaction::of(&["proton", "proton"], &["proton", "proton", "proton", "antiproton"]);
    close(r.threshold(), 6.0 * 938.272, 1e-6);
    assert!(r.happen(0.999 * r.threshold(), &mut dice).is_none());
    let k = 1.001 * r.threshold();
    let out = r.happen(k, &mut dice).unwrap();
    is(&check_flight(&r, &r.incoming(k), &out), "NUC-8", State::Holds);
    // Just above it, all move on together.
    let (p, e) = total(&out);
    for f in out {
        assert!((f.p / f.energy() - p / e).length() < 0.05);
    }
}

#[test]
fn directions_are_even_for_whoever_sees_no_momentum() {
    let r = Reaction::of(&["pion-zero"], &["photon", "photon"]);
    let mut dice = Random::new(9);
    let n = 4000;
    let mean = |f: &dyn Fn(V3) -> f64, dice: &mut Random| {
        (0..n).map(|_| f(r.happen(0.0, dice).unwrap()[0].p.normalize())).sum::<f64>() / f64::from(n)
    };
    assert!(mean(&|w| w.z, &mut dice).abs() < 0.05);
    assert!((mean(&|w| w.x * w.x, &mut dice) - 1.0 / 3.0).abs() < 0.03);
    // Three-body: the electron of a muon gets at most half of the rest energy.
    let r = Reaction::of(&["muon"], &["electron", "antineutrino", "muon-neutrino"]);
    let all: Vec<f64> = (0..n).map(|_| r.happen(0.0, &mut dice).unwrap()[0].energy()).collect();
    let most = all.iter().copied().fold(0.0, f64::max);
    assert!(most < 52.83 && most > 50.0, "{most}");
}

#[test]
fn qua_10_light_off_an_electron_gets_longer() {
    let r = Reaction::of(&["photon", "electron"], &["photon", "electron"]);
    let mut dice = Random::new(39);
    for k in [0.001, 0.0173, 0.511, 5.0] {
        for _ in 0..100 {
            let out = r.happen(k, &mut dice).unwrap();
            is(&check_flight(&r, &r.incoming(k), &out), "QUA-10", State::Holds);
        }
    }
    let _ = cos(0.0);
}

#[test]
fn particles_have_one_id_each() {
    for (i, p) in PARTICLES.iter().enumerate() {
        assert!(PARTICLES[..i].iter().all(|q| q.id != p.id), "{}", p.id);
        assert_eq!(p.spin % 2, ((p.baryon + p.lepton[0] + p.lepton[1]).abs() % 2) as u32, "{}", p.id);
    }
}

// ---- a chain reaction

#[test]
fn nuc_3_5_hold_in_a_chain_reaction_and_rods_stop_it() {
    let mut pile = Pile::new([18, 12], 4, 235);
    (0..3000).for_each(|_| pile.step());
    let calm = pile.used;
    pile.rods.fill(0.0);
    for _ in 0..3000 {
        pile.step();
        if pile.neutrons().len() > 1000 {
            break;
        }
    }
    let wild = pile.used - calm;
    for v in check_pile(&pile) {
        assert_eq!(v.state(), State::Holds, "{v:?}");
    }
    assert!(wild > 5 * calm.max(1), "{calm} {wild}");
    pile.rods.fill(1.0);
    (0..1500).for_each(|_| pile.step());
    assert!(pile.neutrons().len() < 40, "{}", pile.neutrons().len());
}

// ---- muons

#[test]
fn nuc_1_and_rel_9_hold_for_muons() {
    for speed in [0.9, 0.99, 0.998, 0.9998] {
        let mut s = Shower::new(10_000.0, speed, 2e7, 1e-7, 38);
        (0..3000).for_each(|_| s.step());
        let all = check_shower(&s);
        is(&all, "NUC-1", State::Holds);
        is(&all, "REL-9", State::Holds);
    }
    // At 0.998c, half get through 10 km or so, where hardly any would without it.
    let s = Shower::new(10_000.0, 0.998, 2e7, 1e-7, 38);
    assert!(s.chance() > 0.3 && s.chance_without() < 1e-6, "{} {}", s.chance(), s.chance_without());
    let _ = NATURE;
}
