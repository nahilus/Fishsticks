//! What lies still on a planet goes round with it, however fast time runs, and what does
//! not lie still is never skipped. See docs/engine/space.md.

use fs_core::constants::{NATURE, SUN_MASS};
use fs_core::math::{cos, sin};
use fs_core::{V3, v3};
use fs_laws::harness::close;
use fs_laws::{State, check_space};
use fs_space::{Body, Busy, Effect, Hold, Joint, Kind, NewBody, Switch, World};

const YEAR: f64 = 365.25 * 86_400.0;
const SPIN: V3 = V3::new(0.0, 7.29e-5, 0.0);
const EARTH: f64 = 6.371e6;

fn pull() -> f64 {
    NATURE.g * 5.972e24 / (EARTH * EARTH)
}

/// Earth on its way round the Sun, and things a little above its ground at 45° north, at
/// these places to the east, up and to the north.
fn scene(things: &[(Body, V3)], spin: V3) -> Vec<NewBody> {
    let up = v3(1.0, 1.0, 0.0).normalize();
    let (east, north) = (-V3::Z, v3(-1.0, 1.0, 0.0).normalize());
    let r = 1.496e11;
    let round = V3::Z * -(NATURE.g * SUN_MASS / r).sqrt();
    let middle = up * -EARTH;
    let earth = Body { air: 1.225, ..Body::new(Kind::Planet, 5.972e24, EARTH) };
    let sun = Body::new(Kind::Star, SUN_MASS, 6.96e8);
    let mut all = vec![
        NewBody::new(sun, middle - V3::X * r),
        NewBody { velocity: round, turning: spin, ..NewBody::new(earth, middle) },
    ];
    all.extend(things.iter().map(|&(body, to)| {
        let at = east * to.x + up * (to.y + body.stands()) + north * to.z;
        let velocity = round + spin.cross(at - middle);
        NewBody { velocity, turning: spin, lies: [north, up], ..NewBody::new(body, at) }
    }));
    all
}

fn ball() -> Body {
    Body::new(Kind::Ball, 0.1, 0.05)
}

fn block() -> Body {
    Body::new_box(9.6, v3(0.4, 0.3, 0.4))
}

fn sound(w: &World, what: &str) {
    for v in check_space(w, 1e-6) {
        assert_ne!(v.state(), State::Broken, "{what}: {v:?}");
    }
}

/// From the middle of the Earth.
fn arm(w: &World, i: usize) -> V3 {
    w.place(i).at - w.place(1).at
}

fn until_still(w: &mut World, i: usize) {
    while w.rests_on(i) != Some(1) {
        w.step();
        assert!(w.stuck().is_none() && w.step_number() < 300, "{i}: {:?}", w.slowed());
    }
}

#[test]
fn what_lies_on_a_planet_is_carried_round_for_months() {
    let car = Body::car(1200.0, v3(4.4, 1.0, 1.8));
    for (name, body) in
        [("ball", ball()), ("box", block()), ("stone", Body::new(Kind::Stone, 2.0, 0.06)), ("car", car)]
    {
        let mut w = World::new(&scene(&[(body, V3::Y * 0.01)], SPIN), 2e4, 0.02, 10.0 * YEAR);
        // These turn the Earth by some metres more, and then it is not this easy to say where.
        for e in [Effect::Bulge, Effect::Relativity, Effect::Dragging] {
            w.set_switch(e, Switch::Off);
        }
        until_still(&mut w, 2);
        let (from, when) = (arm(&w, 2), w.age());
        // It did not go far before it lay still.
        assert!((from.length() - EARTH - body.stands()).abs() < 0.05, "{name}");
        while w.age() < when + 100.0 * 86_400.0 {
            w.step();
            assert_eq!(w.rests_on(2), Some(1), "{name}");
        }
        assert_eq!((w.slowed(), w.step_size()), (None, 2e4), "{name}");
        // Where the ground has turned to by then.
        let turn = SPIN.y * (w.age() - when);
        let to = v3(from.x * cos(turn) + from.z * sin(turn), from.y, from.z * cos(turn) - from.x * sin(turn));
        let off = (arm(&w, 2) - to).length();
        assert!(off < w.allowed(2) && off <= w.error() * w.allowed(2), "{name}: {off} m, {}", w.error());
        assert!(w.error() < 1.0, "{name}: {}", w.error());
        sound(&w, name);
    }
}

#[test]
fn carrying_agrees_with_the_exact_contact() {
    // On an Earth that does not spin nothing creeps, so both have to end at one place.
    let things = [(ball(), v3(0.0, 0.3, 0.0)), (block(), v3(2.0, 0.1, 0.0)), (ball(), v3(2.05, 0.6, 0.03))];
    let all = scene(&things, V3::ZERO);
    let mut exact = World::new(&all, 0.05, 0.02, 60.0);
    let mut fast = World::new(&all, 10.0, 0.02, 60.0);
    while fast.age() < 60.0 {
        fast.step();
    }
    while exact.age() < fast.age() - 0.01 {
        exact.step();
    }
    for i in 2..5 {
        assert_eq!((fast.rests_on(i), exact.rests_on(i)), (Some(1), None));
        let off = (arm(&fast, i) - arm(&exact, i)).length();
        assert!(off < fast.allowed(i), "{i}: {off}");
    }
    sound(&fast, "fast");
    let heat = |w: &World| w.energy().1[..2].iter().sum::<f64>();
    close(heat(&fast), heat(&exact), 1e-3);
}

#[test]
fn a_ball_rolls_as_far_as_its_resistance_lets_it() {
    // What presses on it brakes the turning by cNR, so it slows by 5/7 of cg.
    let speed = 1.0;
    let mut all = scene(&[(Body { drag: 0.0, ..ball() }, V3::ZERO)], V3::ZERO);
    let east = -V3::Z;
    all[2].velocity += east * speed;
    all[2].turning = v3(1.0, 1.0, 0.0).normalize().cross(east) * (speed / 0.05);
    let (mut w, start) = (World::new(&all, 1.0, 0.02, 60.0), all[2].at - all[1].at);
    until_still(&mut w, 2);
    let far = speed * speed / (2.0 * 5.0 / 7.0 * 0.01 * pull());
    close((arm(&w, 2) - start).length(), far, 1e-2);
    sound(&w, "rolls");
}

#[test]
fn what_is_hit_or_no_longer_held_is_let_go() {
    // Another ball rolls into one that lies still.
    let mut all = scene(&[(ball(), V3::ZERO), (ball(), V3::X * -0.5)], V3::ZERO);
    let mut w = World::new(&all[..3], 1.0, 0.02, 60.0);
    until_still(&mut w, 2);
    let was = arm(&w, 2);
    let mut now: Vec<NewBody> = w.bodies().into_iter().flatten().collect();
    all[3].velocity = now[1].velocity - V3::Z * 2.0;
    all[3].at = now[2].at + V3::Z * 0.5;
    now.push(all[3].clone());
    w.fill(&now, &[]);
    until_still(&mut w, 2);
    assert!((arm(&w, 2) - was).length() > 0.5, "{}", (arm(&w, 2) - was).length());
    sound(&w, "hit");
    // Without gravity the ground flings it off.
    let mut w = World::new(&scene(&[(block(), V3::ZERO)], SPIN), 100.0, 0.02, 3600.0);
    until_still(&mut w, 2);
    w.set_switch(Effect::Gravity, Switch::Off);
    (0..20).for_each(|_| w.step());
    assert_eq!(w.rests_on(2), None);
    assert!(arm(&w, 2).length() > EARTH + 1e3, "{}", arm(&w, 2).length() - EARTH);
}

#[test]
fn time_slows_down_for_what_never_rests() {
    // A pendulum swings on for ever, and no step of hours can follow that.
    let hook = v3(1.0, 1.0, 0.0).normalize() * (EARTH + 2.0);
    let rod = Joint::new(2, 1, hook, Hold::Rod { length: 1.0, stiff: 4e5 });
    let all = scene(&[(Body { drag: 0.0, ..Body::new(Kind::Ball, 1.0, 0.04) }, v3(0.6, 1.16, 0.0))], SPIN);
    let mut w = World::held_by(&[rod], &all, 2e4, 0.02, 10.0 * YEAR);
    w.set_switch(Effect::Loss, Switch::Off);
    (0..20).for_each(|_| w.step());
    assert!(w.stuck().is_none() && w.step_size() < 100.0 && w.asked_step() == 2e4);
    assert_eq!(w.slowed(), Some(Busy::Held(2, 1)));
    assert!(w.age() > 0.0);
    sound(&w, "pendulum");
}
