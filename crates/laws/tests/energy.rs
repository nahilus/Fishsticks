//! ENE-1 to ENE-4, ENE-6 and OSC-1 to OSC-4.

use fs_bodies::{Drag, Force, Medium, NewBody, Sabotage, Solid, World};
use fs_core::math::{PI, exp};
use fs_core::{Id, Observer, Random, Spacetime, System, V3, v3};
use fs_laws::harness::{broken, close, converges, fails_as_predicted, holds, keep_books};

/// Balls joined by springs, thrown above a real Earth, some with drag.
fn jumble(seed: u64, h: f64, drag: bool) -> (World, Vec<Id>, Id, Id) {
    let mut r = Random::new(seed);
    let mut w = World::new(Spacetime::Galilean, h);
    let (earth, ground) = w.add_earth();
    let mut ids: Vec<Id> = vec![];
    for i in 0..5 {
        let place = v3(2.0 * f64::from(i), 30.0, 0.0) + r.flat(0.5);
        let ball = NewBody::point(&format!("p{i}"), r.range(0.5, 2.0));
        ids.push(w.add(ball, ground, place, r.flat(5.0)));
    }
    w.add_force(Force::Gravity);
    for p in ids.windows(2) {
        w.add_force(Force::Spring { a: p[0], b: p[1], k: r.range(20.0, 80.0), rest: 1.5 });
    }
    if drag {
        let medium = Medium { anchor: ground };
        w.add_force(Force::Drag { on: ids[0], medium, law: Drag::Quadratic { k: 0.05 } });
        w.add_force(Force::Drag { on: ids[3], medium, law: Drag::Linear { b: 0.5 } });
    }
    w.settle();
    (w, ids, earth, ground)
}

#[test]
fn ene_1_balances_for_every_system_and_observer() {
    for seed in 0..6 {
        let errors = |steps: u64| {
            let (mut w, ids, earth, ground) = jumble(seed, 1.0 / steps as f64, true);
            let mover = w.add_free("mover", ground, V3::ZERO, Random::new(seed).flat(60.0));
            let part = System::new([ids[0], ids[1]]);
            let views = [
                (w.everything(), Observer::at(World::START)),
                (w.everything(), Observer::at(mover)),
                (part.clone(), Observer::at(ground)),
                (part, Observer::at(mover)),
                (System::new([ids[0], earth]), Observer::at(ground)),
                // This one is shaken by springs.
                (System::new([ids[1], ids[3]]), Observer::at(ids[2])),
            ];
            let books = keep_books(&mut w, steps, &views);
            for b in &books {
                for id in ["ENE-1", "ENE-2", "ENE-3", "MOM-1", "MOM-2"] {
                    let v = fs_laws::harness::verdict(b, id, 1e-3);
                    assert_ne!(v.state(), fs_laws::State::Broken, "{v:?}");
                }
            }
            books.iter().map(|b| b.energy_error().abs() / b.energy_scale).collect::<Vec<_>>()
        };
        for i in 0..6 {
            converges(2, 1e-4, 400, |n| errors(n)[i]);
        }
    }
}

#[test]
fn ene_2_and_ene_3_part_ways_when_there_is_drag() {
    let (mut w, ids, _, ground) = jumble(3, 1e-3, true);
    let mover = w.add_free("mover", ground, V3::ZERO, v3(100.0, 0.0, 0.0));
    let views = [
        (w.everything(), Observer::at(World::START)),
        (w.everything(), Observer::at(mover)),
        (System::new([ids[0]]), Observer::at(ground)),
    ];
    let books = keep_books(&mut w, 1000, &views);
    for b in &books[..2] {
        holds(b, "ENE-2", 1e-4);
        fails_as_predicted(b, "ENE-3", 1e-4);
    }
    // Everyone agrees about the heat. With no outside push they also agree about
    // the change in kinetic energy, though not about its value.
    close(books[0].heat(), books[1].heat(), 1e-12);
    assert!((books[0].kinetic.get() - books[1].kinetic.get()).abs() < 1e-6 * books[0].energy_scale);
    fails_as_predicted(&books[2], "ENE-2", 1e-4);

    let (mut w, ..) = jumble(3, 1e-3, false);
    let views = [(w.everything(), Observer::at(World::START))];
    holds(&keep_books(&mut w, 1000, &views)[0], "ENE-3", 1e-4);
}

#[test]
fn ene_4_net_work_is_the_change_in_kinetic_energy() {
    let error = |steps: u64| {
        let (mut w, ids, _, ground) = jumble(1, 1.0 / steps as f64, true);
        let mover = w.add_free("mover", ground, V3::ZERO, v3(-30.0, 20.0, 0.0));
        let one = System::new([ids[3]]);
        let books = keep_books(&mut w, steps, &[(one.clone(), ground.into()), (one, mover.into())]);
        holds(&books[0], "ENE-4", 1e-3);
        holds(&books[1], "ENE-4", 1e-3);
        // The two disagree about both sides, but not about the balance.
        assert!((books[0].kinetic.get() - books[1].kinetic.get()).abs() > 1.0);
        books[1].kinetic.get() - books[1].all_work.get()
    };
    converges(2, 1e-2, 400, error);
}

#[test]
fn lost_heat_is_caught() {
    let (mut w, ..) = jumble(3, 1e-3, true);
    w.sabotage = Some(Sabotage::LostHeat);
    let views = [(w.everything(), Observer::at(World::START))];
    let books = keep_books(&mut w, 1000, &views);
    broken(&books[0], "ENE-1", 1e-4);
    broken(&books[0], "ENE-2", 1e-4);
}

#[test]
fn ene_6_force_is_the_slope_of_the_potential() {
    // Place the same probe at many points; differentiate U and compare.
    let build = |at: V3| {
        let mut w = World::new(Spacetime::Galilean, 1.0);
        let big = NewBody::new("big", 1e15, Solid::Sphere { radius: 3.0 });
        let big = w.add(big, World::START, V3::ZERO, V3::ZERO);
        let probe = w.add(NewBody::point("probe", 2.0), World::START, at, V3::ZERO);
        w.add_force(Force::Gravity);
        w.add_force(Force::Spring { a: probe, b: big, k: 7.0, rest: 2.0 });
        w.add_force(Force::UniformGravity { source: big, g: v3(1.0, -9.8, 0.0) });
        (w, probe)
    };
    let mut r = Random::new(8);
    for _ in 0..50 {
        let at = r.flat(6.0);
        let (w, probe) = build(at);
        if (at.length() - 3.0).abs() < 0.01 || at.length() < 0.1 {
            continue;
        }
        for cause in 0..3 {
            let name = w.forces()[cause].name();
            let force = w.forces_on(probe).iter().find(|f| f.name == name).unwrap().force;
            let d = 1e-4;
            let u = |step: V3| w.forces()[cause].potential(&build(at + step).0);
            let slope = |axis: V3| {
                (8.0 * (u(axis * d) - u(-axis * d)) - (u(axis * 2.0 * d) - u(-axis * 2.0 * d))) / (12.0 * d)
            };
            let from_u = -v3(slope(V3::X), slope(V3::Y), 0.0);
            assert!((force - from_u).length() < 1e-6 * force.length().max(1.0), "{name} {force} {from_u}");
        }
    }
}

// ---- oscillators ------------------------------------------------------------

/// A mass on a spring, pulled out by 0.2 m. Returns world, mass, spring anchor.
fn spring(h: f64, m: f64, other: Option<f64>, b: f64) -> (World, Id, Id) {
    let mut w = World::new(Spacetime::Galilean, h);
    let base = match other {
        Some(mass) => w.add(NewBody::point("other", mass), World::START, V3::ZERO, V3::ZERO),
        None => w.add_free("wall", World::START, V3::ZERO, V3::ZERO),
    };
    let ball = w.add(NewBody::point("ball", m), base, v3(1.2, 0.0, 0.0), V3::ZERO);
    w.add_force(Force::Spring { a: ball, b: base, k: 50.0, rest: 1.0 });
    if b > 0.0 {
        w.add_force(Force::Drag { on: ball, medium: Medium { anchor: base }, law: Drag::Linear { b } });
    }
    w.settle();
    (w, ball, base)
}

/// Time between the first and last of `count` + 1 upward crossings of `rest`,
/// divided by `count`.
fn period(w: &mut World, count: u32, value: impl Fn(&World) -> f64) -> f64 {
    let (mut first, mut seen, mut last) = (0.0, 0, value(w));
    loop {
        w.step();
        let now = value(w);
        if last < 0.0 && now >= 0.0 {
            let t = w.time() - w.step_size() * now / (now - last);
            if seen == 0 {
                first = t;
            }
            if seen == count {
                return (t - first) / f64::from(count);
            }
            seen += 1;
        }
        last = now;
    }
}

#[test]
fn osc_1_period_of_a_mass_on_a_spring() {
    for (other, moving) in [(None, 2.0), (Some(3.0), 2.0 * 3.0 / 5.0)] {
        let exact = 2.0 * PI * (moving / 50.0f64).sqrt();
        let error = |steps: u64| {
            let (mut w, ball, base) = spring(exact / steps as f64, 2.0, other, 0.0);
            period(&mut w, 5, |w| w.position(ball).by(base).value.x - 1.0) / exact - 1.0
        };
        converges(2, 1e-4, 100, error);
    }
}

#[test]
fn osc_2_small_angle_pendulum() {
    let g = 9.8;
    let small = 2.0 * PI * (0.8f64 / g).sqrt();
    let swing = |angle: f64| {
        let mut w = World::new(Spacetime::Galilean, small / 2000.0);
        let hook = w.add_free("hook", World::START, V3::ZERO, V3::ZERO);
        let place = fs_core::math::turn(v3(0.0, -0.8, 0.0), angle);
        let bob = w.add(NewBody::point("bob", 0.3), hook, place, V3::ZERO);
        w.add_force(Force::UniformGravity { source: hook, g: v3(0.0, -g, 0.0) });
        w.add_force(Force::Rod { a: bob, b: hook, length: 0.8 });
        let views = [(System::new([bob]), Observer::at(hook))];
        let books = keep_books(&mut w, 1500, &views);
        holds(&books[0], "ENE-1", 1e-5);
        assert!((w.position(bob).by(hook).value.length() / 0.8 - 1.0).abs() < 1e-12);
        period(&mut w, 2, |w| w.position(bob).by(hook).value.x)
    };
    for angle in [0.05, 0.1, 0.2] {
        let excess = swing(angle) / small - 1.0;
        close(excess, angle * angle / 16.0, 0.03);
    }
    // Far outside its scope: 90° takes 18% longer, the elliptic integral says.
    close(swing(PI / 2.0) / small, 1.180_340_6, 1e-5);
}

#[test]
fn osc_3_and_4_energy_and_frequency_with_light_drag() {
    let (m, k, b) = (2.0f64, 50.0f64, 0.6f64);
    let shift = (b / (2.0 * m)) * (b / (2.0 * m));
    let slow = 2.0 * PI / (k / m - shift).sqrt();
    let energy =
        |w: &World, ball: Id, base: Id| w.kinetic_energy(ball).by(base).value + w.forces()[0].potential(w);
    // No drag: ½kA² at all times.
    let (mut w, ball, base) = spring(1e-3, m, None, 0.0);
    w.run(1234);
    close(energy(&w, ball, base), 0.5 * k * 0.04, 1e-4);

    let error = |steps: u64| {
        let (mut w, ball, base) = spring(slow / steps as f64, m, None, b);
        let start = energy(&w, ball, base);
        w.run(3 * steps);
        // Over whole cycles the fall is exact, not only for light drag.
        energy(&w, ball, base) / start / exp(-b * 3.0 * slow / m) - 1.0
    };
    converges(2, 1e-4, 200, error);
    let error = |steps: u64| {
        let (mut w, ball, base) = spring(slow / steps as f64, m, None, b);
        period(&mut w, 3, |w| w.position(ball).by(base).value.x - 1.0) / slow - 1.0
    };
    converges(2, 1e-4, 200, error);
}

#[test]
fn osc_4_heavy_drag_stops_the_oscillation() {
    let critical = 2.0 * (2.0f64 * 50.0).sqrt();
    for (share, crosses) in [(0.5, true), (1.05, false)] {
        let (mut w, ball, base) = spring(1e-3, 2.0, None, share * critical);
        let mut least = 1.0f64;
        for _ in 0..5000 {
            w.step();
            least = least.min(w.position(ball).by(base).value.x - 1.0);
        }
        assert_eq!(least < -1e-6, crosses);
    }
}

#[test]
fn a_chain_of_rods_keeps_its_lengths_and_its_energy() {
    let error = |steps: u64| {
        let mut w = World::new(Spacetime::Galilean, 2.0 / steps as f64);
        let (earth, ground) = w.add_earth();
        let mut last = w.add_marker("hook", earth, v3(0.0, 6.371e6 + 10.0, 0.0));
        let mut links = vec![];
        for i in 0..4 {
            let next = w.add(NewBody::point(&format!("p{i}"), 1.0), last, v3(1.0, 0.0, 0.0), V3::ZERO);
            w.set_parent(next, ground);
            w.add_force(Force::Rod { a: next, b: last, length: 1.0 });
            links.push((next, last));
            last = next;
        }
        w.add_force(Force::Gravity);
        w.settle();
        let views = [(w.everything(), Observer::at(World::START))];
        let books = keep_books(&mut w, steps / 4, &views);
        for (a, b) in links {
            assert!((w.relative(a, b).0.length() - 1.0).abs() < 1e-8);
        }
        for id in ["MOM-2", "ENE-1", "ENE-3"] {
            holds(&books[0], id, 1e-2);
        }
        books[0].energy_error() / books[0].energy_scale
    };
    converges(2, 1e-3, 800, error);
}
