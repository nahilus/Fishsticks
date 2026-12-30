//! Strings, wheels and air in the space that everything shares: they keep the
//! books, and agree with what is known. See docs/engine/space.md.

use fs_core::constants::{EARTH_RADIUS, NATURE};
use fs_core::math::{TAU, cos, exp, ln, sin};
use fs_core::{V3, v3};
use fs_laws::harness::close;
use fs_laws::{State, check_space};
use fs_space::{Body, Effect, Hold, Joint, Kind, NewBody, Sabotage, Set, Switch, World};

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
    let string = Joint { a: 0, b: 1, hook: V3::X * 0.2, hold: Hold::String { length: 0.9, stiff: 500.0 } };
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
    let string = Joint { a: 1, b: 0, hook, hold: Hold::String { length, stiff: 1e6 } };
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
    let road = Joint { a: 1, b: 0, hook: V3::Y * 200.0, hold: Hold::Wheels { bend: 30.0 } };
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
    let road = Joint { a: 1, b: 0, hook, hold: Hold::Wheels { bend: 80.0 } };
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
    let string = Joint { a: 1, b: 0, hook, hold: Hold::String { length: 1.0, stiff: 2.5e4 } };
    let ball = still(Body::new(Kind::Ball, 0.3, 0.03), v3(-0.5, 2.0 - cos(TAU / 12.0), 0.0));
    let car = NewBody { velocity: V3::Z * 25.0, lies: ALONG_Z, ..still(car(), v3(200.0, HIGH, 0.0)) };
    let road = Joint { a: 1, b: 0, hook: V3::Y * EARTH_RADIUS, hold: Hold::Wheels { bend: 200.0 } };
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
