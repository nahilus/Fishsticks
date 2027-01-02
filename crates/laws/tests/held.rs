//! Strings, wheels and air in the space that everything shares: they keep the
//! books, and agree with what is known. See docs/engine/space.md.

use fs_core::constants::{EARTH_RADIUS, NATURE};
use fs_core::math::{TAU, cos, exp, ln, sin};
use fs_core::{V3, v3};
use fs_laws::harness::close;
use fs_laws::{State, check_space};
use fs_space::{Body, Effect, Event, Hold, Joint, Kind, NewBody, Sabotage, Set, Switch, World};

const PULL: f64 = 9.8;

/// 900 kg, and as high above the ground as its tyres hold it.
fn car() -> Body {
    Body::car(900.0, v3(4.4, 1.0, 1.8))
}
const HIGH: f64 = 0.5 + 1.0 / 3.0 - 0.03;

/// It looks along z when it drives that way.
const ALONG_Z: [V3; 2] = [V3::Z, V3::Y];

fn still(body: Body, at: V3) -> NewBody {
    NewBody::new(body, at)
}

/// The Earth, with its surface at the origin.
fn ground() -> NewBody {
    let mass = PULL * EARTH_RADIUS * EARTH_RADIUS / NATURE.g;
    let body = Body { air: 1.225, ..Body::new(Kind::Planet, mass, EARTH_RADIUS) };
    still(body, V3::Y * -EARTH_RADIUS)
}

/// How far the energy account is from closing, in joules.
fn leak(w: &World) -> f64 {
    let (change, left) = w.energy();
    (change + left.iter().sum::<f64>()).abs()
}

fn sound(w: &World, what: &str) {
    for v in check_space(w, 1e-6) {
        assert_ne!(v.state(), State::Broken, "{what}: {v:?}");
    }
}

#[test]
fn two_that_spin_on_a_string_keep_every_law() {
    // Two of about the same size in empty space. The string hangs on the outside
    // of the larger one, which spins, so its hook goes round with it.
    let one = NewBody { velocity: v3(0.3, 1.0, 0.2), ..still(Body::new(Kind::Ball, 0.4, 0.05), V3::X * 1.1) };
    let two = NewBody { turning: v3(0.5, 1.0, 3.0), ..still(Body::new(Kind::Stone, 1.5, 0.2), V3::ZERO) };
    let string = Joint::new(0, 1, V3::X * 0.2, Hold::String { length: 0.9, stiff: 500.0 });
    for loss in [Switch::Off, Switch::Auto] {
        let mut w = World::held_by(&[string], &[one.clone(), two.clone()], 0.01, 0.02, 10.0);
        w.set_switch(Effect::Loss, loss);
        let start = w.bodies()[1].as_ref().unwrap().turning;
        for _ in 0..1500 {
            w.step();
        }
        let turned = w.turning(1);
        assert!((turned - start).length() > 0.1, "the string did not pull aside: {turned}");
        assert!(leak(&w) < 1e-6, "{loss:?} {}", leak(&w));
        assert!((w.energy().1[0] > 1e-3) == (loss == Switch::Auto), "{:?}", w.energy());
        assert!(w.momentum_change().length() < 1e-12);
        assert!(w.spin_change().0.length() < 1e-9, "{}", w.spin_change().0);
        sound(&w, "string");
    }
}

#[test]
fn a_pendulum_takes_the_time_of_the_whole_formula() {
    // The mean of cos 30° and 1, in the way of Gauss, gives the exact time.
    let (length, angle) = (1.0, TAU / 12.0);
    let hook = V3::Y * (EARTH_RADIUS + 2.0);
    let at = V3::Y * 2.0 + v3(-sin(angle), -cos(angle), 0.0) * length;
    let string = Joint::new(1, 0, hook, Hold::String { length, stiff: 1e6 });
    let ball = still(Body::new(Kind::Ball, 0.3, 0.03), at);
    let mut w = World::held_by(&[string], &[ground(), ball], 0.01, 0.02, 10.0);
    w.set_switch(Effect::Air, Switch::Off);
    let mut crossed = vec![];
    while crossed.len() < 5 {
        let before = w.place(1).at.x;
        w.step();
        let after = w.place(1).at.x;
        if before < 0.0 && after >= 0.0 {
            crossed.push((w.step_number() as f64 - after / (after - before)) * 0.01);
        }
    }
    let (mut a, mut g) = (1.0f64, cos(angle / 2.0));
    for _ in 0..6 {
        (a, g) = (0.5 * (a + g), (a * g).sqrt());
    }
    close((crossed[4] - crossed[0]) / 4.0, TAU * (length / PULL).sqrt() / a, 1e-5);
    assert!(leak(&w) < 1e-7, "{}", leak(&w));
}

#[test]
fn wheels_push_the_ground_as_it_pushes_them() {
    // On something small enough that the push on it shows.
    let world = Body { air: 0.0, ..Body::new(Kind::Planet, 1e15, 200.0) };
    let pull = world.surface_pull();
    let high = 200.0 + HIGH;
    let up = v3(30.0, (high * high - 900.0).sqrt(), 0.0);
    // Its back is towards the sky there.
    let lies = [V3::Z, up / high];
    let round = NewBody { velocity: V3::Z * 1.0, lies, ..still(car(), up) };
    let road = Joint::new(1, 0, V3::Y * 200.0, Hold::Wheels { bend: 30.0 });
    let mut w = World::held_by(&[road], &[still(world, V3::ZERO), round], 0.02, 0.02, 60.0);
    let mut far = 0.0f64;
    for _ in 0..3000 {
        w.step();
        let r = w.place(1).at - w.place(0).at;
        far = far.max((v3(r.x, 0.0, r.z).length() - 30.0).abs());
    }
    // Uphill towards the middle, it needs grip only for what the slope leaves.
    let slope = pull * 30.0 / high;
    assert!(pull > 1.0 && far < 1.0, "{pull} {slope} {far}");
    assert!(w.energy().1[1] > 0.0);
    assert!(leak(&w) < 1e-4, "{}", leak(&w));
    assert!(w.spin_change().0.length() < 1e-6 * w.at_play()[2], "{}", w.spin_change().0);
    sound(&w, "wheels");
}

#[test]
fn heat_from_tyres_that_nobody_writes_down_breaks_a_law() {
    let on = NewBody { velocity: V3::Z * 25.0, lies: ALONG_Z, ..still(car(), v3(80.0, HIGH, 0.0)) };
    let hook = V3::Y * EARTH_RADIUS;
    let road = Joint::new(1, 0, hook, Hold::Wheels { bend: 80.0 });
    let run = |bug: bool| {
        let mut w = World::held_by(&[road], &[ground(), on.clone()], 0.02, 0.02, 60.0);
        if bug {
            w.sabotage(Sabotage::HeatLost);
        }
        (0..100).for_each(|_| w.step());
        check_space(&w, 1e-6).into_iter().find(|v| v.law.id == "ENE-2").unwrap().state()
    };
    assert_eq!(run(false), State::Holds);
    assert_eq!(run(true), State::Broken);
}

#[test]
fn a_ball_in_air_follows_the_known_fall() {
    // v = V tanh(gt/V), and the depth is V²/g ln cosh. The lift takes a part of g.
    let ball = Body { drag: 0.55, ..Body::new(Kind::Ball, 0.058, 0.0335) };
    let from = 60.0;
    let mut w = World::new(&[ground(), still(ball, V3::Y * from)], 0.01, 0.02, 10.0);
    assert!(w.kept().has(Effect::Air));
    let time = 2.5;
    while w.age() < time - 1e-9 {
        w.step();
    }
    let rho = 1.225 * exp(-50.0 / 8500.0);
    let g = PULL * (1.0 - rho * ball.room() / ball.mass);
    let area = TAU / 2.0 * ball.radius * ball.radius;
    let last = (2.0 * ball.mass * g / (rho * ball.drag * area)).sqrt();
    let x = g * time / last;
    close(from - w.place(1).at.y, last * last / g * ln(0.5 * (exp(x) + exp(-x))), 1e-3);
    assert!(leak(&w) < 1e-6, "{}", leak(&w));
    // What it lost has gone into the air as heat.
    assert!(w.energy().1[1] > 1.0);
    sound(&w, "air");
}

#[test]
fn what_says_it_is_right_is_right_when_things_are_held() {
    // The same in finer steps with every effect, as for things that are free.
    let hook = V3::Y * (EARTH_RADIUS + 2.0);
    let string = Joint::new(1, 0, hook, Hold::String { length: 1.0, stiff: 2.5e4 });
    let ball = still(Body::new(Kind::Ball, 0.3, 0.03), v3(-0.5, 2.0 - cos(TAU / 12.0), 0.0));
    let car = NewBody { velocity: V3::Z * 25.0, lies: ALONG_Z, ..still(car(), v3(200.0, HIGH, 0.0)) };
    let road = Joint::new(1, 0, V3::Y * EARTH_RADIUS, Hold::Wheels { bend: 200.0 });
    let ball_up =
        NewBody { velocity: v3(21.2, 21.2, 0.0), ..still(Body::new(Kind::Ball, 0.058, 0.0335), V3::Y) };
    let all: [(&str, Vec<Joint>, NewBody); 3] =
        [("pendulum", vec![string], ball), ("car", vec![road], car), ("thrown", vec![], ball_up)];
    for (name, joints, body) in all {
        for off in [None, Some(Effect::Air)] {
            let mut w = World::held_by(&joints, &[ground(), body.clone()], 0.01, 0.02, 10.0);
            let mut every = Set::ALL;
            if let Some(e) = off {
                w.set_switch(e, Switch::Off);
                every = every.without(e);
            }
            let mut e = w.exact(every);
            for part in 0..8 {
                (0..50).for_each(|_| w.step());
                e.advance(0.5);
                assert!(w.stuck().is_none(), "{name} {part}");
                let ((_, off, metres), says) = (w.apart(&e), w.doubt());
                println!("{name} {part}: off {off:e} ({metres:e} m), says {says:e}");
                assert!(off <= says, "{name} {part}: off by {off:e}, not {says:e}");
            }
            assert!(w.error() < 1.0, "{name}: it promises nothing, {}", w.error());
        }
    }
}

/// Earth's ground with a pull of this much, as a place to hang things from.
fn ground_of(pull: f64) -> NewBody {
    let mass = pull * EARTH_RADIUS * EARTH_RADIUS / NATURE.g;
    still(Body::new(Kind::Planet, mass, EARTH_RADIUS), V3::Y * -EARTH_RADIUS)
}

/// A point this high above the ground, as a hook on the Earth.
fn nail(high: f64) -> V3 {
    V3::Y * (EARTH_RADIUS + high)
}

/// Seconds of one swing of `i`, from how often it passes below its nail.
fn period(w: &mut World, i: usize, swings: usize) -> f64 {
    let mut crossed = vec![];
    while crossed.len() <= swings {
        let before = w.place(i).at.x;
        w.step();
        let after = w.place(i).at.x;
        if before < 0.0 && after >= 0.0 {
            crossed.push((w.step_number() as f64 - after / (after - before)) * w.step_size());
        }
    }
    (crossed[swings] - crossed[0]) / swings as f64
}

#[test]
fn a_ball_on_a_rod_and_a_bar_half_as_long_again_swing_as_one() {
    // OpenStax 15.4: 75.000 cm and 1.7357 s, so 9.8281 m/s².
    let (pull, length, angle) = (9.8281, 0.75, 0.3 * TAU / 360.0);
    let way = v3(-sin(angle), -cos(angle), 0.0);
    let ball = still(Body::new(Kind::Ball, 1.0, 0.03), V3::Y * 2.0 + way * length);
    let rod = Joint::new(1, 0, nail(2.0), Hold::Rod { length, stiff: 1e6 });
    // Long, high and deep, in metres. It hangs by its very end.
    let size = v3(0.03, 1.125, 0.03);
    let bar = NewBody {
        lies: [v3(cos(angle), -sin(angle), 0.0), -way],
        ..still(Body::new_box(1.0, size), V3::Y * 2.0 + V3::Z + way * (0.5 * size.y))
    };
    let hang = nail(2.0) + V3::Z;
    let hinge = Joint::hinge([2, 0], hang, -way * (0.5 * size.y), V3::Z * 0.05, 1e6);
    let mut w = World::held_by(&[rod, hinge], &[ground_of(pull), ball, bar], 0.01, 0.02, 10.0);
    let mut other = w.clone();
    let time = period(&mut w, 1, 3);
    close(time, 1.7357, 5e-5);
    close(TAU * TAU * length / (time * time), pull, 2e-5);
    // Its own width makes the bar a little slower.
    let wide = 1.0 + size.x * size.x / (4.0 * size.y * size.y);
    close(period(&mut other, 2, 3), TAU * (2.0 * size.y * wide / (3.0 * pull)).sqrt(), 1e-5);
    assert!(leak(&w) < 1e-7, "{}", leak(&w));
    sound(&w, "rod and hinge");
}

#[test]
fn a_hinge_in_empty_space_keeps_every_law() {
    // Two boxes on one pin that leans, and that is at a corner of both.
    let pin = v3(0.3, 0.2, 1.0).normalize() * 0.1;
    let (one, two) = (Body::new_box(2.0, v3(0.6, 0.1, 0.2)), Body::new_box(3.0, v3(0.5, 0.2, 0.2)));
    let (arm, hook) = (v3(-0.3, 0.0, 0.0), v3(0.25, 0.1, 0.0));
    let first = NewBody { turning: pin * 20.0, velocity: v3(0.1, 0.0, 0.2), ..still(one, hook - arm) };
    let second = NewBody { turning: v3(0.4, 1.0, 0.1), ..still(two, V3::ZERO) };
    let hinge = Joint::hinge([0, 1], hook, arm, pin, 2e4);
    for loss in [Switch::Off, Switch::Auto] {
        let mut w = World::held_by(&[hinge], &[first.clone(), second.clone()], 0.01, 0.02, 10.0);
        w.set_switch(Effect::Loss, loss);
        w.set_switch(Effect::Gravity, Switch::Off);
        for _ in 0..500 {
            w.step();
        }
        let j = w.joints()[0];
        let at = [w.place(0), w.place(1)];
        assert!(j.along(&at).length() < 2e-3, "{}", j.along(&at));
        assert!((j.axes[0] - j.axes[1]).length() < 2e-3, "{:?}", j.axes);
        assert!(leak(&w) < 1e-7, "{loss:?} {}", leak(&w));
        assert!((w.energy().1[0] > 1e-3) == (loss == Switch::Auto), "{:?}", w.energy());
        assert!(w.momentum_change().length() < 1e-12);
        assert!(w.spin_change().0.length() < 1e-9, "{}", w.spin_change().0);
        sound(&w, "hinge");
    }
}

#[test]
fn a_rod_breaks_at_the_pull_that_it_bears_and_not_before() {
    // Let go level, a ball pulls three times its weight at the lowest point, and
    // 3mg·cos θ at θ from there.
    let (length, mass) = (1.0, 2.0);
    let ball = still(Body::new(Kind::Ball, mass, 0.05), v3(-length, 3.0, 0.0));
    let rod = |most| Joint { most, ..Joint::new(1, 0, nail(3.0), Hold::Rod { length, stiff: 1e6 }) };
    let run = |most: f64| {
        let mut w = World::held_by(&[rod(most)], &[ground_of(PULL), ball.clone()], 0.01, 0.02, 10.0);
        w.set_switch(Effect::Air, Switch::Off);
        for _ in 0..70 {
            w.step();
        }
        w
    };
    assert!(run(3.01 * mass * PULL).events().iter().all(|e| !matches!(e, Event::Broke { .. })));
    let part = 0.8;
    let w = run(3.0 * mass * PULL * part);
    let broke = w.events().iter().find_map(|e| match e {
        Event::Broke { load, .. } => Some(*load),
        _ => None,
    });
    close(broke.expect("it breaks"), 3.0 * mass * PULL * part, 1e-6);
    assert!(w.joints()[0].broken);
    // From then on it flies: as far as its speed and its height at that angle say.
    let (fall, side) = (part, -(1.0 - part * part).sqrt());
    let v = (2.0 * PULL * length * fall).sqrt();
    let velocity = w.velocities()[1];
    close(velocity.x, v * part, 1e-3);
    let gone = (velocity.y - v * side) / -PULL;
    // The rod trembles a little, and that moves the moment by half a millisecond.
    assert!((w.place(1).at.x - (side * length + v * part * gone)).abs() < 3e-3, "{}", w.place(1).at);
    assert!(leak(&w) < 1e-6, "{}", leak(&w));
    sound(&w, "broken rod");
}

#[test]
fn what_is_held_back_by_a_string_that_snaps_keeps_momentum() {
    // The heat of a string that breaks is what it held as a spring, F²/2k.
    let (stiff, most) = (1e4, 20.0);
    let string = Joint { most, ..Joint::new(0, 1, V3::ZERO, Hold::String { length: 0.5, stiff }) };
    let ball = |x: f64, v: f64| NewBody {
        velocity: V3::X * v,
        ..still(Body::new(Kind::Ball, 1.0, 0.05), V3::X * x)
    };
    let mut w = World::held_by(&[string], &[ball(0.2, 1.0), ball(-0.2, -1.0)], 0.01, 0.02, 10.0);
    w.set_switch(Effect::Loss, Switch::Off);
    w.set_switch(Effect::Gravity, Switch::Off);
    for _ in 0..30 {
        w.step();
    }
    let energy = most * most / (2.0 * stiff);
    close(w.energy().1[0], energy, 1e-6);
    close(w.velocities()[0].x, (1.0 - energy).sqrt(), 1e-9);
    assert!(leak(&w) < 1e-12 && w.momentum_change().length() < 1e-14);
    sound(&w, "snap");
}
