//! Stage 13: NUC-1 to NUC-8, QUA-10 for light off electrons, and REL-9 for
//! muons.

use fs_core::constants::NATURE;
use fs_core::math::PI;
use fs_core::{Random, V3};
use fs_laws::harness::close;
use fs_laws::{State, Verdict, check_chamber, check_drop, check_flight, check_shower, gamow};
use fs_nuclei::chamber::Slab;
use fs_nuclei::matter::{AIR, ALUMINIUM, LEAD, PAPER, Stuff};
use fs_nuclei::nuclide::{ELEMENTS, Way};
use fs_nuclei::reaction::{UNITS, total};
use fs_nuclei::{
    Chamber, Flavour, PARTICLES, Particle, Quark, Reaction, Sabotage, Shower, Wrong, decay, find, hill,
    nuclide, nuclides, quarks, reactor,
};
use std::f64::consts::LN_2;

#[track_caller]
fn is(all: &[Verdict], id: &str, state: State) {
    let v = all.iter().find(|v| v.law.id == id).unwrap_or_else(|| panic!("{id} was not checked"));
    assert_eq!(v.state(), state, "{id}: {v:?}");
}

// ---- chance

const YEAR: f64 = 3.155_76e7;

fn get(id: &str) -> &'static Particle {
    find(id).unwrap_or_else(|| panic!("no particle called {id}"))
}

/// So many atoms of one kind, in steps of a hundredth of a half-life.
fn sample(id: &str, count: usize, seed: u64) -> Chamber {
    let mut c = Chamber::new([1.0, 1.0], decay::half_life(get(id)) / 100.0, seed);
    (0..count).for_each(|_| c.add_atom(get(id), V3::ZERO));
    c.mark();
    c
}

fn run(c: &mut Chamber, steps: usize) {
    (0..steps).for_each(|_| c.step());
}

#[track_caller]
fn no_law_is_broken(c: &Chamber) -> Vec<Verdict> {
    let all = check_chamber(c);
    for v in &all {
        assert_ne!(v.state(), State::Broken, "{v:?}");
    }
    all
}

#[test]
fn nuc_1_2_hold_for_few_and_for_many() {
    for (count, seeds) in [(20, 40), (400, 20), (20_000, 2)] {
        for seed in 0..seeds {
            let mut c = sample("carbon-14", count, seed);
            for _ in 0..5 {
                run(&mut c, 100);
                is(&no_law_is_broken(&c), "NUC-1", State::Holds);
            }
        }
    }
}

#[test]
fn nuc_1_fails_while_something_eats() {
    let mut c = sample("carbon-14", 400, 7);
    c.fed = true;
    run(&mut c, 300);
    is(&check_chamber(&c), "NUC-1", State::FailsAsPredicted);
    is(&check_chamber(&c), "NUC-2", State::Holds);
    // From the moment that it stops, the clock runs.
    c.fed = false;
    c.mark();
    run(&mut c, 100);
    is(&check_chamber(&c), "NUC-1", State::Holds);
    let left = c.originals()[0].2;
    assert!((150..250).contains(&left), "{left}");
}

#[test]
fn sabotage_is_caught() {
    for (bug, id) in [(Sabotage::Memory, "NUC-2"), (Sabotage::Hasty, "NUC-1")] {
        let mut c = sample("carbon-14", 60_000, 3);
        c.draws = false;
        c.sabotage = Some(bug);
        run(&mut c, 200);
        is(&check_chamber(&c), id, State::Broken);
    }
    for (bug, id) in [(Sabotage::Thin, "NUC-9"), (Sabotage::Smooth, "NUC-10"), (Sabotage::Forgetful, "NUC-4")]
    {
        let source = if bug == Sabotage::Thin { "barium-137m" } else { "americium-241" };
        let mut c = behind(source, &LEAD, 0.01, 5);
        c.sabotage = Some(bug);
        c.slabs.truncate(usize::from(bug == Sabotage::Thin));
        c.sources[0].often = 2e10;
        run(&mut c, 40_000);
        is(&check_chamber(&c), id, State::Broken);
    }
    let mut c = Chamber::new([1e-13, 1e-13], 1e-22, 3);
    c.rules.push(Reaction::of(&["deuteron", "triton"], &["alpha", "neutron"]));
    c.sabotage = Some(Sabotage::Low);
    c.many(0.05, 100_000);
    is(&check_chamber(&c), "NUC-11", State::Broken);
}

// ---- the map of nuclei

#[test]
fn the_map_knows_the_well_known_ones() {
    assert!(nuclides().len() > 3300);
    // Two thirds of an atom's mass in a million, and half-lives as books have them.
    for (id, years) in [("uranium-238", 4.47e9), ("carbon-14", 5700.0), ("radium-226", 1600.0)] {
        close(decay::half_life(get(id)) / YEAR, years, 0.01);
    }
    let stable = nuclides().iter().filter(|n| n.is_stable()).count();
    assert!((240..260).contains(&stable), "{stable}");
    // Iron and nickel are bound most tightly, at 8.8 MeV for each piece.
    let best = nuclides().iter().filter(|n| !n.guessed);
    let best = best.max_by(|a, b| (a.binding() / f64::from(a.a)).total_cmp(&(b.binding() / f64::from(b.a))));
    assert_eq!(best.unwrap().what.id, "nickel-62");
    close(nuclide(2, 4).unwrap().binding(), 28.296, 1e-3);
    assert_eq!(ELEMENTS[78].1, "Gold");
    assert_eq!(nuclide(86, 222).unwrap().ways, [(Way::Alpha, 1.0)]);
}

#[test]
fn every_decay_on_the_map_keeps_what_nature_counts() {
    let (mut dice, mut none) = (Random::new(1), 0);
    for n in nuclides().iter().filter(|n| !n.is_stable()) {
        let ways = decay::ways(n.what);
        none += usize::from(ways.is_empty());
        for (share, r) in ways {
            assert!(share > 0.0 && r.wrong().is_empty(), "{r:?}");
            let came = r.incoming(0.0);
            let out = r.happen(0.0, &mut dice).unwrap();
            for v in check_flight(&r, &came, &out) {
                assert_eq!(v.state(), State::Holds, "{}: {v:?}", n.what.id);
            }
        }
    }
    // A few are known only by name.
    assert!(none < 60, "{none}");
}

#[test]
fn nuc_13_nuclei_are_like_drops() {
    let mut off = vec![];
    for n in nuclides().iter().filter(|n| n.is_stable()) {
        let Some(v) = check_drop(n) else { continue };
        assert_eq!(v.state(), State::Holds, "{}: {v:?}", n.what.id);
        off.push(v.measured[0].abs());
    }
    assert!(off.iter().sum::<f64>() / (off.len() as f64) < 1.0);
}

#[test]
fn uranium_becomes_lead() {
    for seed in 0..20 {
        let mut c = Chamber::new([1.0, 1.0], 1e-9, seed);
        c.calm = true;
        c.add_atom(get("uranium-238"), V3::ZERO);
        c.mark();
        let mut waits = 0;
        while c.wait().is_some() {
            waits += 1;
            no_law_is_broken(&c);
        }
        assert_eq!((c.atoms[0].what.id, waits), ("lead-206", 14));
        // Eight alphas and six betas, whichever way it went.
        assert!(c.calendar > 1e13);
        close(
            c.freed.get(),
            get("uranium-238").mass - 8.0 * get("alpha").mass - 6.0 * 0.511 - get("lead-206").mass,
            1e-4,
        );
    }
}

// ---- matter

/// A source to the left of a plate, so thick in metres, in air.
fn behind(source: &str, stuff: &'static Stuff, thick: f64, seed: u64) -> Chamber {
    let mut c = Chamber::new([0.16, 0.1], 2e-11, seed);
    c.fill = &AIR;
    c.sources.push(fs_nuclei::chamber::Source { what: get(source), r: V3::ZERO, often: 1e9, spread: PI });
    c.slabs.push(Slab { stuff, at: V3::X * 0.02, half: [0.002, 0.1], thinner: 0.004 / thick });
    c
}

#[test]
fn ranges_agree_with_the_tables_of_nist() {
    // ASTAR and ESTAR: the way until it stops, in g/cm².
    for (id, k, stuff, range, near) in [
        ("alpha", 5.5, &AIR, 4.998e-3, 0.1),
        ("alpha", 8.0, &AIR, 8.95e-3, 0.1),
        ("alpha", 5.5, &ALUMINIUM, 6.6e-3, 0.1),
        ("proton", 10.0, &ALUMINIUM, 0.1717, 0.03),
        ("electron", 1.0, &AIR, 0.4912, 0.04),
        ("electron", 1.0, &ALUMINIUM, 0.5546, 0.05),
        ("electron", 2.0, &ALUMINIUM, 1.224, 0.07),
    ] {
        let parts = 4000;
        let bit = |i: usize| {
            let e = k * (i as f64 + 0.5) / parts as f64;
            stuff.loss(get(id), e).map_or(0.0, |l| k / parts as f64 / l)
        };
        let found = 100.0 * stuff.density * (0..parts).map(bit).sum::<f64>();
        assert!((found / range - 1.0).abs() < near, "{id} {k} {}: {found} {range}", stuff.id);
    }
}

#[test]
fn light_of_caesium_in_lead() {
    // Half of it is stopped by 5.6 mm.
    let mu = LEAD.fade(0.6617);
    assert!((0.0052..0.0062).contains(&(LN_2 / mu)), "{}", LN_2 / mu);
}

/// How many of each get to a counter that covers all beyond the plate.
fn through(source: &str, stuff: &'static Stuff, thick: f64) -> f64 {
    let mut n = [0, 0];
    for (k, thick) in [thick, 1e-9].into_iter().enumerate() {
        let mut c = behind(source, stuff, thick, 12);
        let half = [0.001, 0.09];
        c.counter =
            Some(fs_nuclei::chamber::Counter { at: V3::X * 0.03, half, counts: [0; 4], latest: None });
        run(&mut c, 60_000);
        no_law_is_broken(&c);
        n[k] = c.counter.unwrap().counts.iter().sum::<u64>();
    }
    n[0] as f64 / n[1] as f64
}

#[test]
fn paper_stops_alpha_aluminium_beta_and_lead_half_of_gamma() {
    assert_eq!(through("americium-241", &PAPER, 1e-4), 0.0);
    assert!(through("yttrium-90", &PAPER, 1e-4) > 0.9);
    assert!(through("yttrium-90", &ALUMINIUM, 5e-3) < 0.01);
    assert!(through("barium-137m", &ALUMINIUM, 5e-3) > 0.8);
    let lead = through("barium-137m", &LEAD, 6e-3);
    assert!((0.2..0.5).contains(&lead), "{lead}");
}

#[test]
fn a_magnet_turns_charges_in_circles() {
    let mut c = Chamber::new([1.0, 1.0], 1e-11, 1);
    c.field = 0.5;
    let p = 30.0;
    c.shoot(get("electron"), V3::ZERO, V3::X * p);
    run(&mut c, 400);
    // It turns left, and p = qBr.
    let r = p / (299.792_458 * 0.5);
    for q in &c.tracks()[0].points {
        assert!(((*q - V3::Y * r).length() / r - 1.0).abs() < 1e-3, "{q:?}");
    }
    close(c.flyers()[0].p.length(), p, 1e-12);
    no_law_is_broken(&c);
}

#[test]
fn a_positron_ends_in_two_rays_of_light() {
    let mut c = Chamber::new([0.3, 0.3], 2e-11, 4);
    c.fill = &fs_nuclei::matter::WATER;
    c.shoot(get("positron"), V3::ZERO, V3::X * 0.8);
    run(&mut c, 30);
    let e = c.events().next_back().unwrap();
    assert!(e.out.iter().all(|f| (f.energy() - 0.511).abs() < 1e-3));
    no_law_is_broken(&c);
}

// ---- two nuclei

fn pair(kinetic: f64, aside: f64) -> Chamber {
    let mut c = Chamber::new([1.5e-13, 1e-13], 1e-22, 9);
    c.push = true;
    let r = Reaction::of(&["deuteron", "triton"], &["alpha", "neutron"]);
    let came = r.incoming(kinetic);
    c.rules.push(r);
    c.shoot(came[1].what, V3::ZERO, V3::ZERO);
    c.shoot(came[0].what, V3::new(-1.4e-13, aside, 0.0), came[0].p);
    c
}

#[test]
fn two_nuclei_turn_back_where_their_energy_ends() {
    let mut c = pair(0.05, 0.0);
    while c.nearest.is_none() {
        c.step();
    }
    let (d, t) = (get("deuteron"), get("triton"));
    let e = 0.05 * t.mass / (d.mass + t.mass) + hill::height(d, t, 1.4e-13);
    close(c.nearest.unwrap(), hill::height(d, t, 1.0) / e, 2e-3);
    no_law_is_broken(&c);
}

#[test]
fn nuc_11_gamow_agrees_with_the_sum() {
    let (d, t) = (get("deuteron"), get("triton"));
    for near in [5e-15, 1.4e-14, 5e-14, 1.4e-13] {
        close(hill::through(d, t, near, 0.0), gamow(d, t, near), 1e-3);
    }
    // At the energy of the middle of the Sun, one in many thousands.
    let near = hill::height(d, t, 1.0) / 0.01;
    let p = gamow(d, t, near);
    assert!((1e-6..1e-3).contains(&p), "{p}");
    let mut c = pair(0.1, 0.0);
    assert!(c.many(0.06, 100_000) > 100);
    is(&no_law_is_broken(&c), "NUC-11", State::Holds);
}

#[test]
fn fused_nuclei_free_their_energy() {
    let mut done = 0;
    for seed in 0..40 {
        let mut c = pair(0.9, 0.0);
        c.random = Random::new(seed);
        run(&mut c, 400);
        no_law_is_broken(&c);
        if let Some(e) = c.events().next_back() {
            done += 1;
            close(e.reaction.q(), 17.59, 1e-3);
        }
    }
    assert!(done > 5, "{done}");
}

// ---- quarks

#[test]
fn quarks_make_the_particles_they_should() {
    for p in PARTICLES {
        let Some(all) = quarks::contents(p) else { continue };
        let thirds: i32 = all.iter().map(Quark::thirds).sum();
        assert_eq!(thirds, 3 * p.charge, "{}", p.id);
        let strange: i32 =
            all.iter().filter(|q| q.flavour == Flavour::Strange).map(|q| if q.anti { 1 } else { -1 }).sum();
        assert_eq!(strange, p.strange, "{}", p.id);
        let back = quarks::made_of(&all).unwrap();
        assert!(back.id == p.id, "{} {}", back.id, p.id);
    }
    let up = Quark::new(Flavour::Up, false);
    assert!(quarks::made_of(&[up]).is_none() && quarks::made_of(&[up, up]).is_none());
}

fn proton() -> Chamber {
    let mut c = Chamber::new([3e-15, 2e-15], 2e-26, 11);
    assert!(c.add_bag(get("proton"), V3::ZERO));
    c
}

#[test]
fn a_proton_keeps_its_mass_in_motion_and_strings() {
    let mut c = proton();
    run(&mut c, 20_000);
    let b = &c.bags[0];
    assert!((b.energy() - 938.27).abs() < 0.2, "{}", b.energy());
    // The bare quarks are one part in a hundred.
    assert!(b.bare() < 0.01 * b.energy());
    is(&no_law_is_broken(&c), "NUC-12", State::Holds);
}

#[test]
fn a_quark_pulled_out_brings_a_new_one_along() {
    for seed in 0..30 {
        let mut c = proton();
        c.random = Random::new(seed);
        c.hold(0, 1);
        let mut torn = false;
        for i in 1..=100 {
            c.step();
            torn = c.pull(0, V3::X * (0.015e-15 * f64::from(i)));
            if torn {
                break;
            }
        }
        assert!(torn);
        c.let_go();
        assert_eq!(c.bags.len(), 2);
        assert_eq!(c.bags.iter().map(|b| b.what.baryon).sum::<i32>(), 1);
        run(&mut c, 500);
        no_law_is_broken(&c);
    }
    // Let go early, and all is as it was.
    let mut c = proton();
    c.hold(0, 1);
    c.pull(0, V3::X * 1e-15);
    c.step();
    assert!(c.bags[0].energy() > 1500.0);
    c.let_go();
    assert!((c.bags[0].energy() - 938.27).abs() < 0.2);
    no_law_is_broken(&c);
}

#[test]
fn a_neutron_can_turn_and_a_free_proton_cannot() {
    let turn = |id: &str| {
        let mut c = Chamber::new([3e-15, 2e-15], 2e-26, 11);
        c.add_bag(get(id), V3::ZERO);
        let down =
            c.bags[0].quarks.iter().position(|q| (q.quark.flavour == Flavour::Down) == (id == "neutron"));
        let result = c.turn_quark(0, down.unwrap());
        no_law_is_broken(&c);
        (result, c.bags[0].what.id)
    };
    assert_eq!(turn("neutron"), (Ok(()), "proton"));
    assert_eq!(turn("proton"), (Err(vec![Wrong::Energy]), "proton"));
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
    let mut c = reactor([18, 12], 0.055, 1e-6, 235);
    let rods = |c: &mut Chamber, deep: f64| {
        c.slabs.clear();
        for k in 0..5 {
            let at = V3::new(0.055 * (3.0 * f64::from(k) - 6.0), 0.33 + 0.33 * (1.0 - 2.0 * deep), 0.0);
            let half = [0.25 * 0.055, 0.33];
            c.slabs.push(Slab { stuff: &fs_nuclei::matter::BORON, at, half, thinner: 1.0 });
        }
    };
    let feed = |c: &mut Chamber| {
        for _ in 0..12 {
            c.shoot(get("neutron"), V3::new(0.01, 0.0, 0.0), V3::X * 0.1);
        }
    };
    rods(&mut c, 1.0);
    feed(&mut c);
    run(&mut c, 2000);
    let calm = c.happened;
    assert!(c.flyers().len() < 5, "{}", c.flyers().len());
    rods(&mut c, 0.0);
    feed(&mut c);
    for _ in 0..3000 {
        c.step();
        if c.flyers().len() > 600 {
            break;
        }
    }
    let wild = c.happened - calm;
    no_law_is_broken(&c);
    assert!(wild > 5 * calm.max(1), "{calm} {wild}");
    rods(&mut c, 1.0);
    run(&mut c, 1500);
    assert!(c.flyers().len() < 40, "{}", c.flyers().len());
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
