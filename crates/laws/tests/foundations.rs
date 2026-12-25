//! Stage 1: free particles. MOT-1, MOM-2, REL-1, REL-2, REL-4.

use fs_bodies::{Books, NewBody, Sabotage, World};
use fs_core::{Id, Observer, Random, Spacetime, System, V3, v3};
use fs_laws::harness::{broken, fails_as_predicted, holds, keep_books};

/// Particles with random positions, velocities and anchors.
fn scatter(seed: u64, count: usize) -> (World, Vec<Id>) {
    let mut r = Random::new(seed);
    let mut w = World::new(Spacetime::Galilean, 0.01);
    let mut ids = vec![];
    for i in 0..count {
        let anchor = match r.bits() as usize % (i + 1) {
            0 => World::START,
            n => ids[n - 1],
        };
        let mass = r.range(0.1, 10.0);
        ids.push(w.add(NewBody::point(&format!("p{i}"), mass), anchor, r.flat(50.0), r.flat(20.0)));
    }
    w.settle();
    (w, ids)
}

fn pairs(ids: &[Id]) -> impl Iterator<Item = (Id, Id)> + '_ {
    ids.iter().flat_map(|&a| ids.iter().map(move |&b| (a, b))).filter(|(a, b)| a != b)
}

/// Largest difference between two worlds in anything relative.
fn disagreement(a: &World, b: &World, ids: &[Id]) -> f64 {
    pairs(ids)
        .map(|(i, j)| {
            let ((r1, u1), (r2, u2)) = (a.relative(i, j), b.relative(i, j));
            (r1 - r2).length().max((u1 - u2).length())
        })
        .fold(0.0, f64::max)
}

#[test]
fn mot_1_and_mom_2_hold_for_free_particles() {
    for seed in 0..20 {
        let (mut w, ids) = scatter(seed, 8);
        let mover = w.add_free("mover", ids[0], v3(3.0, 4.0, 0.0), v3(-120.0, 35.0, 0.0));
        let one = System::new([ids[3]]);
        let views = [
            (one.clone(), Observer::at(World::START)),
            (one, Observer::at(mover)),
            (w.everything(), Observer::at(World::START)),
            (w.everything(), Observer::at(mover)),
            (w.everything(), Observer::at(ids[1])),
        ];
        let books = keep_books(&mut w, 500, &views);
        holds(&books[0], "MOT-1", 0.0);
        holds(&books[1], "MOT-1", 0.0);
        for b in &books {
            for id in ["MOM-1", "MOM-2", "ENE-1", "ENE-2", "ENE-3", "ROT-1", "ROT-2"] {
                holds(b, id, 1e-12);
            }
        }
    }
}

#[test]
fn free_particles_move_in_straight_lines() {
    let (mut w, ids) = scatter(5, 6);
    let start = w.clone();
    w.run(1000);
    for (a, b) in pairs(&ids) {
        let (r0, u0) = start.relative(a, b);
        let (r1, _) = w.relative(a, b);
        assert!((r1 - r0 - u0 * w.time()).length() < 1e-10);
    }
}

#[test]
fn a_hidden_push_breaks_inertia() {
    let (mut w, ids) = scatter(1, 5);
    w.sabotage = Some(Sabotage::Nudge);
    let views =
        [(System::new([ids[0]]), Observer::at(World::START)), (w.everything(), Observer::at(World::START))];
    let books = keep_books(&mut w, 100, &views);
    broken(&books[0], "MOT-1", 0.0);
    broken(&books[1], "MOM-2", 0.0);
    broken(&books[1], "MOM-1", 0.0);
}

#[test]
fn mot_1_fails_for_an_accelerating_observer_by_the_predicted_amount() {
    // The observer rides on a mass at the end of a spring. The spring is not in
    // the picture for the free particle, yet the particle seems to be pushed.
    let mut w = World::new(Spacetime::Galilean, 0.001);
    let rider = w.add(NewBody::point("rider", 2.0), World::START, v3(1.0, 0.0, 0.0), V3::ZERO);
    let free = w.add(NewBody::point("free", 3.0), World::START, v3(0.0, 5.0, 0.0), v3(0.0, 1.0, 0.0));
    w.add_force(fs_bodies::Force::Spring { a: rider, b: World::START, k: 8.0, rest: 0.0 });
    let views =
        [(System::new([free]), Observer::at(rider)), (System::new([free]), Observer::at(World::START))];
    let books = keep_books(&mut w, 400, &views);
    fails_as_predicted(&books[0], "MOT-1", 1e-6);
    fails_as_predicted(&books[0], "MOM-2", 1e-6);
    holds(&books[0], "MOM-1", 1e-6);
    holds(&books[0], "ENE-1", 1e-6);
    holds(&books[1], "MOT-1", 1e-6);
}

#[test]
fn rel_1_changing_anchor_changes_nothing_relative() {
    for seed in 0..20 {
        let (mut w, ids) = scatter(seed, 7);
        let mut other = w.clone();
        let mut r = Random::new(seed + 1000);
        for _ in 0..300 {
            // Hang a random particle on the start marker, then another on it.
            let a = ids[r.bits() as usize % ids.len()];
            let b = ids[r.bits() as usize % ids.len()];
            other.set_parent(a, World::START);
            if a != b {
                other.set_parent(b, World::START);
                other.set_parent(b, a);
            }
            assert!(disagreement(&w, &other, &ids) < 1e-11);
            w.step();
            other.step();
        }
    }
}

#[test]
fn rel_1_catches_a_broken_tree() {
    let (mut w, ids) = scatter(3, 6);
    let mut other = w.clone();
    other.set_parent(ids[2], World::START);
    other.set_parent(ids[4], World::START);
    other.set_parent(ids[4], ids[2]);
    for x in [&mut w, &mut other] {
        x.sabotage = Some(Sabotage::ForgetParent);
        x.run(100);
    }
    assert!(disagreement(&w, &other, &ids) > 1e-3);
}

#[test]
fn rel_2_any_inertial_solver_frame_gives_the_same_result() {
    for seed in 0..20 {
        let (mut w, ids) = scatter(seed, 6);
        let mut other = w.clone();
        other.boost(Random::new(seed).flat(1000.0));
        w.run(500);
        other.run(500);
        assert!(disagreement(&w, &other, &ids) < 1e-9);
    }
}

#[test]
fn rel_4_velocities_add_in_galilean_spacetime_only() {
    let c = 100.0;
    for spacetime in [Spacetime::Galilean, Spacetime::Minkowski { c }] {
        let mut w = World::new(spacetime, 0.01);
        let a = w.add(NewBody::point("A", 1.0), World::START, V3::ZERO, v3(60.0, 0.0, 0.0));
        let b = w.add(NewBody::point("B", 1.0), World::START, V3::ZERO, v3(-10.0, 0.0, 0.0));
        let p = w.add(NewBody::point("P", 1.0), World::START, V3::ZERO, v3(-70.0, 0.0, 0.0));
        let (pa, pb, ba) = (w.relative(p, a).1, w.relative(p, b).1, w.relative(b, a).1);
        let excess = (pb + ba - pa).x;
        match spacetime {
            Spacetime::Galilean => assert!(excess.abs() < 1e-13),
            Spacetime::Minkowski { .. } => {
                // Eq. 38.16 gives the true value; adding overshoots by this much.
                let product = pb.x * ba.x / (c * c);
                let predicted = (pb.x + ba.x) * product / (1.0 + product);
                assert!(predicted.abs() > 1.0);
                assert!((excess - predicted).abs() < 1e-12);
            }
        }
    }
}

#[test]
fn measurements_name_their_observer() {
    let (w, ids) = scatter(9, 3);
    let m = w.velocity(ids[0]).by(ids[1]);
    assert_eq!(m.by, Observer::at(ids[1]));
    assert_eq!(m.value, w.relative(ids[0], ids[1]).1);
    let everything = Observer::centre_of_mass(w.everything());
    assert!(w.momentum(fs_core::Anchor::CentreOfMass(w.everything())).by(everything).value.length() < 1e-11);
}

#[test]
fn replay_is_exact_from_any_save() {
    let (mut w, ids) = scatter(11, 10);
    w.add_force(fs_bodies::Force::Spring { a: ids[0], b: ids[1], k: 40.0, rest: 1.0 });
    w.run(137);
    let saved = w.save();
    w.run(500);
    let mut again = World::restore(&saved).unwrap();
    again.run(500);
    assert_eq!(w.digest(), again.digest());
    again.run(1);
    assert_ne!(w.digest(), again.digest());
}

#[test]
fn books_can_be_opened_at_any_time() {
    let (mut w, _) = scatter(2, 4);
    w.run(10);
    let mut b = Books::open(&w, w.everything(), World::START);
    w.run_with(10, &mut [&mut b]);
    assert_eq!(b.steps(), 10);
}
