//! Everything in one space, with effects that can be switched.
//! See docs/engine/space.md.

use fs_core::constants::{EARTH_MASS, EARTH_RADIUS, NATURE, SUN_MASS};
use fs_core::math::{PI, TAU, atan2, cos, sin};
use fs_core::{Random, V3, v3};
use fs_laws::harness::close;
use fs_laws::{State, check_space};
use fs_space::{Body, Effect, Event, Kind, NewBody, Sabotage, Set, Switch, Track, World};

const G: f64 = NATURE.g;
const C: f64 = NATURE.c;
const NEWTON: Set = Set::NONE.with(Effect::Gravity);
const FIRST: Set = NEWTON.with(Effect::Relativity);

fn point(mass: f64) -> Body {
    Body::new(Kind::Dead, mass, 1.0)
}

/// Two that start at their closest, about their common middle.
fn pair(masses: [f64; 2], a: f64, e: f64, on: Set, drift: V3) -> Track {
    let all = masses[0] + masses[1];
    let near = a * (1.0 - e);
    let v = (G * all * (1.0 + e) / near).sqrt();
    let part = [-masses[1] / all, masses[0] / all];
    let at = part.map(|p| V3::X * (p * near));
    let velocity = part.map(|p| V3::Y * (p * v) + drift);
    Track::new(masses.map(point).to_vec(), &at, &velocity, &[V3::ZERO; 2], on)
}

fn apart(t: &Track) -> V3 {
    t.place(1).at - t.place(0).at
}

/// How far the closest point has turned after some rounds, in radians.
fn turned(mut t: Track, on: Set, a: f64, rounds: usize) -> f64 {
    let all: f64 = t.bodies.iter().map(|b| b.mass).sum();
    let period = TAU * (a * a * a / (G * all)).sqrt();
    let fine = 1e-13 * a;
    let start = apart(&t);
    let opens = |t: &Track| {
        let v = t.velocities(on);
        apart(t).dot(v[1] - v[0])
    };
    // Just before the last of them, and then closer and closer.
    t.advance((rounds as f64 - 0.05) * period, on, Set::NONE, fine);
    let mut h = 0.01 * period;
    while h > 1e-12 * period {
        let mut next = t.clone();
        next.advance(h, on, Set::NONE, fine);
        if opens(&next) > 0.0 { h *= 0.1 } else { t = next }
    }
    let end = apart(&t);
    atan2(start.x * end.y - start.y * end.x, start.dot(end))
}

#[test]
fn mercury_turns_by_43_seconds_of_arc_in_a_century() {
    let (a, e) = (5.790_9e10, 0.205_63);
    let masses = [SUN_MASS, 3.301e23];
    let round = turned(pair(masses, a, e, FIRST, V3::ZERO), FIRST, a, 10) / 10.0;
    let century = round * 36525.0 / 87.969 * 180.0 / PI * 3600.0;
    close(century, 42.98, 2e-3);
    // Newton alone closes the ellipse.
    let still = turned(pair(masses, a, e, NEWTON, V3::ZERO), NEWTON, a, 10);
    println!("newton {still:e}, round {round:e}");
    assert!(still.abs() < 1e-3 * round, "{still:e}");
}

#[test]
fn two_dead_stars_turn_by_their_mass_together_for_any_steady_observer() {
    // As the pair that Hulse and Taylor found, 4.2° in a year.
    let masses = [1.441 * SUN_MASS, 1.387 * SUN_MASS];
    let (a, e) = (1.950e9, 0.617);
    let all = masses[0] + masses[1];
    let says = 6.0 * PI * G * all / (C * C * a * (1.0 - e * e));
    let found = turned(pair(masses, a, e, FIRST, V3::ZERO), FIRST, a, 5) / 5.0;
    close(found, says, 2e-4);
    let period = TAU * (a * a * a / (G * all)).sqrt();
    let year = found * 365.25 * 86400.0 / period * 180.0 / PI;
    close(year, 4.22, 0.01);
    // For someone they fly past at a thousandth of the speed of light.
    let drift = v3(0.0, 0.0, 1e-3 * C);
    close(turned(pair(masses, a, e, FIRST, drift), FIRST, a, 5) / 5.0, says, 2e-3);
    // The same if one of them does not feel the first order: not at all.
    let mut bug = pair(masses, a, e, FIRST, V3::ZERO);
    bug.bug = Some(Sabotage::OneSided);
    assert!((turned(bug, FIRST, a, 5) / 5.0 / says - 1.0).abs() > 0.1);
    let mut bug = pair(masses, a, e, FIRST, V3::ZERO);
    bug.bug = Some(Sabotage::NoSelf);
    assert!((turned(bug, FIRST, a, 5) / 5.0 / says - 1.0).abs() > 0.05);
}

#[test]
fn newton_alone_comes_back_to_where_it_began() {
    let (a, e) = (1.0e11, 0.5);
    let mut t = pair([SUN_MASS, 1e27], a, e, NEWTON, V3::ZERO);
    let start = t.places();
    let period = TAU * (a * a * a / (G * (SUN_MASS + 1e27))).sqrt();
    t.advance(3.0 * period, NEWTON, Set::NONE, 1e-13 * a);
    for (i, s) in start.iter().enumerate() {
        assert!((t.place(i).at - s.at).length() < 1e-9 * a);
    }
}

/// How fast the plane of an orbit turns about z, in radians a second.
fn plane_turns(star: Body, spin: V3, a: f64, tilt: f64, on: Set, rounds: f64) -> f64 {
    let v = (G * star.mass / a).sqrt();
    let velocity = [V3::ZERO, v3(0.0, cos(tilt), sin(tilt)) * v];
    let moon = point(1e-9 * star.mass);
    let mut t = Track::new(vec![star, moon], &[V3::ZERO, V3::X * a], &velocity, &[spin, V3::ZERO], on);
    let time = rounds * TAU * a / v;
    t.advance(time, on, Set::NONE, 1e-13 * a);
    let v = t.velocities(on);
    let l = apart(&t).cross(v[1] - v[0]);
    // At the start it points along (0, −sin, cos).
    atan2(l.x, -l.y) / time
}

#[test]
fn a_bulge_turns_the_plane_of_an_orbit() {
    // Earth, and a satellite 7000 km from its middle.
    let earth = Body::new(Kind::Planet, EARTH_MASS, 6.378e6);
    let earth = Body { gives: 0.94, inertia: 0.3307, ..earth };
    let spin = V3::Z * (7.292e-5 * earth.moment());
    let j2 = earth.bulges() * spin.length_squared() / (earth.mass * 6.378e6 * 6.378e6);
    close(j2, 1.08e-3, 0.02);
    let (a, tilt) = (7.0e6, 0.9);
    let n = (G * EARTH_MASS / (a * a * a)).sqrt();
    let says = -1.5 * n * j2 * (6.378e6 / a) * (6.378e6 / a) * cos(tilt);
    let on = NEWTON.with(Effect::Bulge);
    close(plane_turns(earth, spin, a, tilt, on, 50.0), says, 5e-3);
    let none = plane_turns(earth, spin, a, tilt, NEWTON, 50.0);
    assert!(none.abs() < 1e-6 * says.abs());
}

#[test]
fn spin_drags_the_plane_of_an_orbit_along() {
    // Lense and Thirring: 2GS/c²a³.
    let hole = Body::hole(10.0 * SUN_MASS);
    let a = 3e3 * hole.radius;
    let spin = V3::Z * (0.7 * G * hole.mass * hole.mass / C);
    let on = NEWTON.with(Effect::Dragging);
    let says = 2.0 * G * spin.z / (C * C * a * a * a);
    close(plane_turns(hole, spin, a, 1.2, on, 200.0), says, 1e-2);
}

#[test]
fn a_gyroscope_turns_as_gravity_probe_b_found() {
    // Round Earth over the poles, 642 km up: 6.6″ a year in the plane.
    let earth = Body { gives: 0.0, ..Body::new(Kind::Planet, EARTH_MASS, EARTH_RADIUS) };
    let ball = Body::new(Kind::Ball, 63.0, 0.019);
    let a = EARTH_RADIUS + 642e3;
    let v = (G * EARTH_MASS / a).sqrt();
    let on = NEWTON.with(Effect::Dragging);
    let spin = V3::X * (450.0 * ball.moment());
    let at = [V3::ZERO, V3::X * a];
    let mut t = Track::new(vec![earth, ball], &at, &[V3::ZERO, V3::Z * v], &[V3::ZERO, spin], on);
    let time = 20.0 * TAU * a / v;
    t.advance(time, on, Set::NONE, 1e-6);
    let s = t.place(1).spin;
    let year = atan2(s.z, s.x) / time * 365.25 * 86400.0 * 180.0 / PI * 3600.0;
    close(year.abs(), 6.606, 5e-3);
}

#[test]
fn waves_of_gravity_shrink_an_orbit_as_peters_found() {
    let masses = [1.4 * SUN_MASS, 1.4 * SUN_MASS];
    let all = masses[0] + masses[1];
    let a = 4e6;
    let on = NEWTON.with(Effect::Waves);
    let mut t = pair(masses, a, 0.0, on, V3::ZERO);
    let period = TAU * (a * a * a / (G * all)).sqrt();
    let power = 6.4 * G * G * G * G * masses[0] * masses[0] * masses[1] * masses[1] * all
        / (C * C * C * C * C * a * a * a * a * a);
    let time = 100.0 * period;
    let energy = t.energies(on).iter().sum::<f64>();
    t.advance(time, on, Set::NONE, 1e-10 * a);
    let lost = energy - t.energies(on).iter().sum::<f64>();
    close(t.waves, power * time, 2e-2);
    close(lost, t.waves, 1e-6);
}

/// Four that pull at each other, all spinning and two charged.
fn crowd(seed: u64) -> Vec<NewBody> {
    let mut random = Random::new(seed);
    let mut near = |size: f64| {
        let mut one = || 2.0 * random.range(0.0, 1.0) - 1.0;
        v3(one(), one(), one()) * size
    };
    (0..4)
        .map(|i| {
            let mut body = Body::new(Kind::Dead, (1.0 + 0.2 * i as f64) * SUN_MASS, 1.2e4);
            body.charge = [1e20, -1e20, 0.0, 0.0][i];
            let far = v3([-1.0, 1.0, 0.0, 0.0][i], [0.0, 0.0, 1.5, -1.5][i], 0.0) * 2e7;
            let velocity = near(1.5e6) + v3(-far.y, far.x, 0.0) * 0.12;
            NewBody { body, at: far + near(2e6), velocity, turning: near(2000.0) }
        })
        .collect()
}

#[test]
fn the_books_balance_whichever_effects_are_on() {
    // Every set of the five that act at a distance beside Newton.
    let some = [Effect::Electric, Effect::Relativity, Effect::Bulge, Effect::Dragging, Effect::Waves];
    for set in 0..32 {
        let mut w = World::new(&crowd(set), 0.2, 1e3, 100.0);
        for (i, e) in some.into_iter().enumerate() {
            w.set_switch(e, if set >> i & 1 == 1 { Switch::On } else { Switch::Off });
        }
        (0..60).for_each(|_| w.step());
        for v in check_space(&w, 1e-6) {
            assert_ne!(v.state(), State::Broken, "{set:b} {v:?}");
        }
    }
}

#[test]
fn a_bulge_that_nothing_turns_back_breaks_a_law() {
    // Two worlds that spin fast and lean.
    let one = Body::new(Kind::Planet, EARTH_MASS, EARTH_RADIUS);
    let v = (G * EARTH_MASS / 1.2e8).sqrt();
    let new = |x: f64| NewBody {
        body: one,
        at: V3::X * x,
        velocity: V3::Y * v * x.signum(),
        turning: v3(2e-4, 0.0, 6e-4),
    };
    let run = |bug: bool| {
        let mut w = World::new(&[new(3e7), new(-3e7)], 600.0, 1e3, 1e6);
        assert!(w.kept().has(Effect::Bulge));
        if bug {
            w.sabotage(Sabotage::NoTorque);
        }
        (0..500).for_each(|_| w.step());
        check_space(&w, 1e-6).into_iter().find(|v| v.law.id == "ROT-2").unwrap().state()
    };
    assert_eq!(run(false), State::Holds);
    assert_eq!(run(true), State::Broken);
}

fn ball(at: V3, velocity: V3) -> NewBody {
    NewBody { body: Body::new(Kind::Ball, 0.1, 0.05), at, velocity, turning: V3::ZERO }
}

#[test]
fn a_bounce_leaves_its_part_of_the_speed_and_the_rest_is_heat() {
    let mut w = World::new(&[ball(V3::ZERO, V3::X), ball(V3::X * 0.5, V3::ZERO)], 0.01, 1e-3, 1.0);
    (0..100).for_each(|_| w.step());
    let v = w.velocities();
    close(v[1].x - v[0].x, 0.8, 1e-2);
    let (_, [bounce, rub, _]) = w.energy();
    close(bounce, 0.5 * 0.05 * (1.0 - 0.64), 2e-2);
    assert!(rub < 1e-9);
    assert!(check_space(&w, 1e-6).iter().all(|v| v.state() != State::Broken));
    // Without the loss it bounces back whole.
    let mut w = World::new(&[ball(V3::ZERO, V3::X), ball(V3::X * 0.5, V3::ZERO)], 0.01, 1e-3, 1.0);
    w.set_switch(Effect::Loss, Switch::Off);
    (0..100).for_each(|_| w.step());
    close(w.velocities()[1].x, 1.0, 1e-5);
    // The loss was taken out by hand, and it mattered.
    assert!(w.off() > 0.01);
}

/// A little world as heavy as a small moon but only 300 m across, and a ball
/// that slides on it.
fn little_world() -> Vec<NewBody> {
    let body = Body { gives: 0.0, ..Body::new(Kind::Planet, 1.5e15, 150.0) };
    let deep = 1e-4;
    vec![
        NewBody { body, at: V3::ZERO, velocity: V3::ZERO, turning: V3::ZERO },
        ball(V3::Y * (150.05 - deep), V3::X * 3.0),
    ]
}

#[test]
fn a_ball_that_slides_ends_up_rolling() {
    let mut w = World::new(&little_world(), 0.01, 1e-3, 1.0);
    (0..150).for_each(|_| w.step());
    // 5/7 of its speed is left, whatever the friction.
    close(w.velocities()[1].length(), 3.0 * 5.0 / 7.0, 1e-2);
    let rolls = w.turning(1).length() * 0.05;
    close(rolls, w.velocities()[1].length(), 1e-2);
    let all = check_space(&w, 1e-5);
    assert!(all.iter().all(|v| v.state() != State::Broken), "{all:?}");
    assert!(all.iter().any(|v| v.law.id == "ENE-3" && v.state() == State::FailsAsPredicted));
    let mut w = World::new(&little_world(), 0.01, 1e-3, 1.0);
    w.sabotage(Sabotage::HeatLost);
    (0..150).for_each(|_| w.step());
    let all = check_space(&w, 1e-5);
    assert!(all.iter().any(|v| v.law.id == "ENE-2" && v.state() == State::Broken));
}

#[test]
fn charges_that_fly_side_by_side_push_less() {
    // The same push for someone they fly past: slower by γ², as their clocks
    // and Maxwell have it.
    let drift = 0.1 * C;
    let go = |v: f64| {
        let mut one = Body::new(Kind::Ball, 0.1, 0.05);
        one.charge = 1e-3;
        let on = Set::NONE.with(Effect::Electric).with(Effect::Relativity);
        let velocity = [V3::Z * v; 2];
        let mut t = Track::new(vec![one, one], &[V3::ZERO, V3::X], &velocity, &[V3::ZERO; 2], on);
        t.advance(1e-4, on, Set::NONE, 1e-12);
        t.velocities(on)[1].x
    };
    close(go(drift), go(0.0) * (1.0 - 0.01), 2e-4);
}

/// The same with every effect and in the finest steps, to compare with.
fn exact(from: &[NewBody], time: f64) -> Track {
    let at: Vec<V3> = from.iter().map(|b| b.at).collect();
    let v: Vec<V3> = from.iter().map(|b| b.velocity).collect();
    let spin: Vec<V3> = from.iter().map(|b| b.turning * b.body.moment()).collect();
    let mut t = Track::new(from.iter().map(|b| b.body).collect(), &at, &v, &spin, Set::ALL);
    t.advance(time, Set::ALL, Set::NONE, 1e-9);
    t
}

fn farthest(w: &World, t: &Track) -> f64 {
    let apart = |i: usize| (w.place(w.root(i)).at - t.place(t.root(i)).at).length();
    (0..w.count()).map(apart).fold(0.0, f64::max)
}

/// A star, a planet, and something that falls past both.
fn visit(seed: u64) -> Vec<NewBody> {
    let mut random = Random::new(seed);
    let mut any = || random.range(0.0, 1.0);
    let star = Body::new(Kind::Star, SUN_MASS * (0.5 + any()), 7e8);
    let orbit = 5e10 * (1.0 + any());
    let v = (G * star.mass / orbit).sqrt();
    let new = |body, at, velocity, turning| NewBody { body, at, velocity, turning };
    let far = 2e11;
    let aside = 2e10 * any();
    let fall = (2.0 * G * star.mass / far).sqrt() * (0.6 + 0.5 * any());
    let heavy = Body::new(Kind::Dead, 1.4 * SUN_MASS * any() * any(), 1.2e4);
    vec![
        new(star, V3::ZERO, V3::ZERO, V3::Z * 3e-6),
        new(Body::new(Kind::Planet, 2e27, 7e7), V3::X * orbit, V3::Y * v, V3::Z * 1.8e-4),
        new(heavy, v3(-far, aside, 0.2 * aside), V3::X * fall, V3::ZERO),
    ]
}

#[test]
fn what_it_says_it_may_be_off_is_never_less_than_what_it_is_off() {
    let precision = 1e5;
    let mut left_out = 0;
    for seed in 0..60 {
        let from = visit(seed);
        let step = 2e4;
        let mut w = World::new(&from, step, precision, 1e7);
        left_out += usize::from(!w.kept().has(Effect::Dragging));
        for part in 1..=5 {
            (0..80).for_each(|_| w.step());
            let off = farthest(&w, &exact(&from, 80.0 * step * f64::from(part)));
            // Only what the comparison has as well, so without tides and the like.
            let says = 1.1 * w.off() + w.doubt();
            assert!(off <= says, "seed {seed}: off by {off:e} m, but it says {says:e}");
            // It may give up, but it has to say so.
            assert!(off < precision || says > precision);
        }
    }
    assert!(left_out > 30, "nothing was left out, so nothing was tested");
}

#[test]
fn relativity_comes_on_by_itself_when_something_dives_close() {
    // Far out Newton is enough. Then a rock falls past a neutron star.
    let star = Body::new(Kind::Dead, 1.4 * SUN_MASS, 1.2e4);
    let rock = Body::new(Kind::Stone, 1e15, 5e3);
    let v = (2.0 * G * star.mass / 1e9).sqrt();
    let at = v3(1e9, 3e7, 0.0);
    let new = |body, at, velocity| NewBody { body, at, velocity, turning: V3::ZERO };
    let from = [new(star, V3::ZERO, V3::ZERO), new(rock, at, V3::NEG_X * v)];
    let mut w = World::new(&from, 20.0, 1e4, 200.0);
    assert!(!w.kept().has(Effect::Relativity));
    (0..100).for_each(|_| w.step());
    assert!(w.kept().has(Effect::Relativity));
    assert!(w.events().iter().any(|e| matches!(e, Event::On { effect: Effect::Relativity, .. })));
    let off = farthest(&w, &exact(&from, 2000.0));
    assert!(off < 1e4 && off <= w.error(), "{off} {}", w.error());
}

#[test]
fn small_differences_that_grow_are_owned_up_to() {
    // Three equal ones at rest: what comes of it hangs on the last digits.
    let new = |x: f64, y: f64| NewBody {
        body: Body::hole(SUN_MASS),
        at: v3(x, y, 0.0),
        velocity: V3::ZERO,
        turning: V3::ZERO,
    };
    let from = [new(-3e10, -1e10), new(3e10, -2e10), new(5e9, 4e10)];
    let mut w = World::new(&from, 2e4, 1e4, 1e6);
    let start = w.doubt();
    (0..2000).for_each(|_| w.step());
    assert!(w.doubt() > 1e3 * start);
}

#[test]
fn two_that_do_not_bounce_become_one() {
    let hole = NewBody { body: Body::hole(1e28), at: V3::ZERO, velocity: V3::ZERO, turning: V3::ZERO };
    let planet = Body::new(Kind::Planet, EARTH_MASS, EARTH_RADIUS);
    let planet = NewBody { body: planet, at: V3::X * 1e8, velocity: V3::Y * 1e3, turning: V3::ZERO };
    let mut w = World::new(&[hole, planet], 10.0, 1e4, 1e3);
    let mut n = 0;
    while w.ids().count() == 2 && n < 1000 {
        w.step();
        n += 1;
    }
    let one = w.ids().next().unwrap();
    assert_eq!(w.body(one).kind, Kind::Hole);
    close(w.body(one).mass, 1e28 + EARTH_MASS, 1e-15);
    (0..10).for_each(|_| w.step());
    let all = check_space(&w, 1e-3);
    assert!(all.iter().all(|v| v.state() != State::Broken), "{all:?}");
}

#[test]
#[ignore = "prints how much work each way takes"]
fn work() {
    for (name, from, step, precision, ahead) in
        [("visit", visit(3), 2e4, 1e5, 1e7), ("crowd", crowd(3), 0.2, 1e3, 100.0)]
    {
        let mut w = World::new(&from, step, precision, ahead);
        let kept = w.kept();
        let start = std::time::Instant::now();
        (0..400).for_each(|_| w.step());
        let all = start.elapsed();
        let alone = |on: Set| {
            let mut t = w.track().clone();
            let start = std::time::Instant::now();
            t.advance(400.0 * step, on, Set::NONE, 1e-6 * precision);
            start.elapsed()
        };
        let (few, every) = (alone(kept), alone(Set::ALL));
        println!("{name}: {all:?} a run of 400 steps; alone {few:?}, with every effect {every:?}");
        println!("off {:e} doubt {:e} {:?} {:?}", w.off(), w.doubt(), w.unmodelled(), w.events());
    }
}
