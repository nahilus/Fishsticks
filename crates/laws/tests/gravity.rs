//! Stage 2: GRA-1 to GRA-7.

use fs_bodies::{Force, Method, NewBody, Sabotage, Solid, World};
use fs_core::constants::{EARTH_MASS, EARTH_RADIUS, NATURE};
use fs_core::math::{PI, atan2, cross_z};
use fs_core::{Id, Observer, Random, Spacetime, System, V3, v3};
use fs_laws::harness::{broken, close, converges, fails_as_predicted, holds, keep_books};

const G: f64 = NATURE.g;

/// Two bodies on an ellipse. Returns the world, both bodies, and the half-axis
/// and period that Kepler's laws give.
fn binary(m1: f64, m2: f64, start: f64, share: f64, steps_per_turn: f64) -> (World, Id, Id, f64, f64) {
    // `share` is the starting speed over the speed of a circle.
    let mu = G * (m1 + m2);
    let speed = share * (mu / start).sqrt();
    let a = 1.0 / (2.0 / start - speed * speed / mu);
    let period = 2.0 * PI * (a * a * a / mu).sqrt();
    let mut w = World::new(Spacetime::Galilean, period / steps_per_turn);
    let big = w.add(NewBody::point("big", m1), World::START, V3::ZERO, v3(900.0, 0.0, 0.0));
    let small = w.add(NewBody::point("small", m2), big, v3(start, 0.0, 0.0), v3(0.0, speed, 0.0));
    w.add_force(Force::Gravity);
    w.settle();
    (w, big, small, a, period)
}

fn separation(w: &World, a: Id, b: Id) -> V3 {
    w.relative(a, b).0
}

#[test]
fn gra_1_inverse_square_outside_and_linear_inside() {
    let mut w = World::new(Spacetime::Galilean, 1.0);
    let ball = NewBody::new("planet", 5e22, Solid::Sphere { radius: 2e6 });
    let planet = w.add(ball, World::START, V3::ZERO, V3::ZERO);
    let probe = w.add(NewBody::point("probe", 7.0), planet, v3(3e6, 4e6, 0.0), V3::ZERO);
    let deep = w.add(NewBody::point("deep", 7.0), planet, v3(0.0, -1e6, 0.0), V3::ZERO);
    w.add_force(Force::Gravity);
    let pull = |id| w.forces_on(id).iter().find(|f| f.by == Some(planet)).unwrap().force;
    close(pull(probe).length(), G * 5e22 * 7.0 / 25e12, 1e-14);
    assert!(pull(probe).normalize().dot(v3(-0.6, -0.8, 0.0)) > 1.0 - 1e-14);
    // One eighth of the mass at half the radius: half the surface pull.
    close(pull(deep).y, 0.5 * G * 5e22 * 7.0 / 4e12, 1e-14);
}

#[test]
fn gra_2_fall_does_not_depend_on_the_falling_mass() {
    let fall = |mass: f64| {
        let mut w = World::new(Spacetime::Galilean, 1.0);
        let planet = w.add(NewBody::point("planet", 1e22), World::START, V3::ZERO, V3::ZERO);
        let rock = w.add(NewBody::point("rock", mass), planet, v3(3e6, 0.0, 0.0), V3::ZERO);
        w.add_force(Force::Gravity);
        // Not settled: the start marker is where the planet was at rest.
        let start = w.clone();
        let inertial = w.acceleration(rock).by(World::START).value.x;
        let relative = w.acceleration(rock).by(planet).value.x;
        assert_eq!(start, w);
        (inertial, relative)
    };
    let (light, light_relative) = fall(1.0);
    let (heavy, heavy_relative) = fall(5e21);
    close(light, -G * 1e22 / 9e12, 1e-14);
    close(heavy, light, 1e-14);
    close(light_relative, light, 1e-14);
    // The planet falls towards the heavy rock too.
    close(heavy_relative, 1.5 * light, 1e-14);
}

#[test]
fn a_dropped_ball_obeys_newton_exactly_and_earth_recoils() {
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let (earth, ground) = w.add_earth();
    let ball = w.add(NewBody::point("ball", 1.0), ground, v3(0.0, 100.0, 0.0), V3::ZERO);
    w.add_force(Force::Gravity);
    w.settle();
    let views = [
        (System::new([ball, earth]), Observer::at(World::START)),
        (System::new([ball]), Observer::at(World::START)),
        (System::new([ball, earth]), Observer::at(ground)),
    ];
    let books = keep_books(&mut w, 2000, &views);
    holds(&books[0], "MOM-2", 1e-9);
    holds(&books[0], "ENE-3", 1e-9);
    // The ball alone gains exactly what Earth gave it.
    fails_as_predicted(&books[1], "MOM-2", 1e-9);
    fails_as_predicted(&books[1], "ENE-3", 1e-9);
    // Whoever stands on Earth accelerates with it, by 10⁻²⁴ m/s². Times
    // Earth's mass that is the whole momentum of the ball.
    fails_as_predicted(&books[2], "MOM-2", 1e-9);
    let g = G * EARTH_MASS / (EARTH_RADIUS * EARTH_RADIUS);
    close(books[2].momentum.get().y, -g * 2.0, 1e-4);
    let recoil = w.velocity(earth).by(World::START).value.y;
    close(recoil, g * 2.0 / EARTH_MASS, 1e-4);
}

#[test]
fn gra_3_orbit_is_an_ellipse_with_the_focus_at_the_other_body() {
    let error = |steps: u64| {
        let (mut w, big, small, a, _) = binary(1e24, 3e23, 1e8, 0.8, steps as f64);
        // Started at the far point, so the near point is at angle π.
        let e = 1e8 / a - 1.0;
        let mut worst = 0.0f64;
        for _ in 0..3 * steps {
            w.step();
            let s = separation(&w, small, big);
            let predicted = a * (1.0 - e * e) / (1.0 - e * s.x / s.length());
            worst = worst.max((s.length() / predicted - 1.0).abs());
        }
        worst
    };
    converges(2, 1e-4, 1000, error);
}

#[test]
fn gra_3_a_third_body_turns_the_ellipse() {
    let turned = |third: bool| {
        let (mut w, big, small, a, _) = binary(1e24, 1e18, 1e8, 0.9, 4000.0);
        if third {
            w.add(NewBody::point("third", 5e22), big, v3(0.0, 4.0 * a, 0.0), v3(-900.0, 0.0, 0.0));
        }
        // The Laplace vector points at the near point, so its reverse starts at 0.
        let axis = |w: &World| {
            let (r, u) = w.relative(small, big);
            let l = cross_z(r, u);
            let e = v3(u.y * l, -u.x * l, 0.0) / (G * (1e24 + 1e18)) - r / r.length();
            atan2(-e.y, -e.x)
        };
        let before = axis(&w);
        w.run(4000);
        (axis(&w) - before).abs()
    };
    assert!(turned(false) < 1e-4);
    assert!(turned(true) > 1e-2);
}

#[test]
fn gra_4_equal_areas_in_equal_times() {
    let (mut w, big, small, ..) = binary(1e24, 5e23, 1e8, 0.7, 500.0);
    let mut last = separation(&w, small, big);
    let mut areas = vec![];
    for _ in 0..1000 {
        w.step();
        let s = separation(&w, small, big);
        areas.push(0.5 * cross_z(last, s));
        last = s;
    }
    for a in &areas {
        close(*a, areas[0], 1e-12);
    }
    let (r, u) = w.relative(small, big);
    close(areas[0] / w.step_size(), 0.5 * cross_z(r, u), 1e-12);
}

#[test]
fn gra_4_fails_with_a_torque() {
    let (mut w, big, small, ..) = binary(1e24, 1e20, 1e8, 0.9, 1000.0);
    let medium = fs_bodies::Medium { anchor: World::START };
    w.add_force(Force::Drag { on: small, medium, law: fs_bodies::Drag::Linear { b: 1e14 } });
    let views = [(w.everything(), Observer::at(World::START)), (System::new([small]), Observer::at(big))];
    let books = keep_books(&mut w, 500, &views);
    fails_as_predicted(&books[0], "ROT-2", 1e-4);
    holds(&books[0], "ROT-1", 1e-4);
}

/// Time of the `turns`-th crossing of the +x axis, found between steps.
fn turn_time(w: &mut World, big: Id, small: Id, turns: u32) -> f64 {
    let (mut seen, mut last) = (0, separation(w, small, big));
    loop {
        w.step();
        let s = separation(w, small, big);
        if last.y < 0.0 && s.y >= 0.0 && s.x > 0.0 {
            seen += 1;
            if seen == turns {
                return w.time() - w.step_size() * s.y / (s.y - last.y);
            }
        }
        last = s;
    }
}

#[test]
fn gra_5_third_law_uses_both_masses() {
    let error = |steps: u64| {
        let (mut w, big, small, _, period) = binary(1e24, 6e23, 1e8, 0.8, steps as f64);
        turn_time(&mut w, big, small, 2) / (2.0 * period) - 1.0
    };
    converges(2, 1e-5, 2000, error);
    // The common formula with the larger mass alone is off by √1.6.
    let (mut w, big, small, a, _) = binary(1e24, 6e23, 1e8, 0.8, 2000.0);
    let alone = 2.0 * PI * (a * a * a / (G * 1e24)).sqrt();
    close(alone / turn_time(&mut w, big, small, 1), 1.6f64.sqrt(), 1e-4);
}

#[test]
fn gra_6_orbit_energy() {
    let error = |steps: u64| {
        let (mut w, big, small, a, _) = binary(1e24, 3e23, 1e8, 0.8, steps as f64);
        w.run(steps / 3);
        let centre = Observer::centre_of_mass(w.everything());
        let k: f64 = [big, small].iter().map(|&b| w.kinetic_energy(b).by(centre.clone()).value).sum();
        let e = k + w.forces()[0].potential(&w);
        e / (-G * 1e24 * 3e23 / (2.0 * a)) - 1.0
    };
    converges(2, 1e-5, 1000, error);
}

#[test]
fn gra_7_escape_speed_is_relative_and_uses_both_masses() {
    let launch = |share: f64| {
        let (m1, m2, r) = (1e24, 4e23, 1e7);
        let v = share * (2.0 * G * (m1 + m2) / r).sqrt();
        let mut w = World::new(Spacetime::Galilean, 0.5);
        let big = w.add(NewBody::point("big", m1), World::START, V3::ZERO, v3(50.0, 0.0, 0.0));
        let small = w.add(NewBody::point("small", m2), big, v3(0.0, r, 0.0), v3(0.0, v, 0.0));
        w.add_force(Force::Gravity);
        w.settle();
        let mut farthest = r;
        for _ in 0..200_000 {
            w.step();
            let (s, u) = w.relative(small, big);
            if u.y < 0.0 {
                return (farthest / r, true, 0.0);
            }
            farthest = s.length();
        }
        let (s, u) = w.relative(small, big);
        (s.length() / r, false, u.length() / (2.0 * G * (m1 + m2) / s.length()).sqrt())
    };
    let (_, returned, share) = launch(1.0);
    assert!(!returned);
    close(share, 1.0, 1e-4);
    let (highest, returned, _) = launch(0.9);
    assert!(returned);
    close(highest, 1.0 / (1.0 - 0.81), 1e-4);
}

#[test]
fn random_groups_keep_every_conserved_quantity() {
    for seed in 0..5 {
        let error = |steps: u64| {
            let mut r = Random::new(seed);
            let mut w = World::new(Spacetime::Galilean, 2e4 / steps as f64);
            for i in 0..5 {
                let place = r.flat(2e6) + V3::X * 8e6 * f64::from(i);
                w.add(
                    NewBody::point(&format!("p{i}"), r.range(1e20, 1e22)),
                    World::START,
                    place,
                    r.flat(200.0),
                );
            }
            w.add_force(Force::Gravity);
            w.settle();
            let mover =
                w.add_free("mover", World::START, v3(1e6, 2e6, 0.0), Random::new(seed + 50).flat(3000.0));
            let views = [(w.everything(), Observer::at(World::START)), (w.everything(), Observer::at(mover))];
            let books = keep_books(&mut w, steps, &views);
            for b in &books {
                for id in ["MOM-1", "MOM-2", "ENE-1", "ENE-2", "ENE-3", "ROT-1", "ROT-2"] {
                    holds(b, id, 1e-3);
                }
            }
            // Both observers must find the same error, to the last digits kept.
            close(books[0].energy_error(), books[1].energy_error(), 1e-3);
            books[0].energy_error() / books[0].energy_scale
        };
        converges(2, 1e-3, 2000, error);
    }
}

#[test]
fn sabotage_is_caught() {
    let run = |bug| {
        let (mut w, ..) = binary(1e24, 3e23, 1e8, 0.8, 1000.0);
        w.sabotage = Some(bug);
        let views = [(w.everything(), Observer::at(World::START))];
        keep_books(&mut w, 300, &views).remove(0)
    };
    broken(&run(Sabotage::OneSided), "MOM-2", 1e-3);
    broken(&run(Sabotage::OneSided), "ROT-2", 1e-3);
    // The wrong power still conserves momentum. Only energy can catch it.
    let wrong = run(Sabotage::WrongPower);
    holds(&wrong, "MOM-2", 1e-3);
    broken(&wrong, "ENE-3", 1e-3);
}

#[test]
fn methods_err_as_known() {
    // Euler gains energy; leapfrog keeps angular momentum; Runge–Kutta is
    // closest at first.
    let run = |method, turns: u64| {
        let (mut w, ..) = binary(1e24, 1e20, 1e8, 0.8, 200.0);
        w.set_method(method);
        let views = [(w.everything(), Observer::at(World::START))];
        let b = keep_books(&mut w, 200 * turns, &views).remove(0);
        (b.energy_error() / b.energy_scale, b.angular.get().abs(), b.angular_rounding)
    };
    assert!(run(Method::Euler, 3).0 > 0.05);
    let (_, twist, rounding) = run(Method::Leapfrog, 50);
    assert!(twist < rounding);
    assert!(run(Method::RungeKutta, 1).0.abs() < 0.1 * run(Method::Leapfrog, 1).0.abs().max(1e-5));
}
