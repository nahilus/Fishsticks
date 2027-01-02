//! Solids in three dimensions: ROT-1, 2, 3 and 7, and CON-1 to 5 again.

use fs_core::math::{cos, sin};
use fs_core::{Id, Random, V3, v3};
use fs_laws::{State, Verdict, check_solids, check_touch, top};
use fs_solids::{Change, NewBody, Sabotage, Shape, Surface, World};

const G: f64 = 9.8;
const KINDS: usize = 8;

fn any(r: &mut Random, size: f64) -> V3 {
    v3(r.range(-size, size), r.range(-size, size), r.range(-size, size))
}

/// Eight kinds, among them thin, long, round and pointed ones.
fn shape(kind: usize, r: &mut Random) -> Shape {
    let s = r.range(0.7, 1.3);
    match kind % KINDS {
        0 => Shape::ball(0.25 * s),
        1 => Shape::block(0.5 * s, 0.4, 0.3 * s),
        2 => Shape::cylinder(0.2 * s, 0.5),
        3 => Shape::cone(0.3, 0.5 * s),
        4 => Shape::tetrahedron(0.35 * s),
        5 => Shape::cylinder(0.35 * s, 0.08),
        6 => Shape::block(1.0 * s, 0.08, 0.2),
        _ => Shape::tube(0.3 * s, 0.25 * s, 0.2),
    }
}

fn told(v: &Verdict) -> String {
    format!("{} off by {:e}, allowed {:e} {}", v.law.id, v.residual(), v.tolerance, v.unit)
}

/// No law is broken, for this observer.
fn all_hold(w: &World, by: Id, of: Option<Id>, accuracy: f64) {
    for v in check_solids(w, by, of, accuracy) {
        assert!(v.state() != State::Broken, "step {}: {}", w.step_number(), told(&v));
    }
}

fn state(w: &World, by: Id, of: Option<Id>, accuracy: f64, law: &str) -> State {
    let all = check_solids(w, by, of, accuracy);
    let mut found = all.iter().filter(|v| v.law.id == law).map(Verdict::state);
    let first = found.next().unwrap_or_else(|| panic!("{law} was not checked"));
    if found.any(|s| s == State::Broken) { State::Broken } else { first }
}

/// Run, checking everything that touches after every step.
fn run(w: &mut World, steps: u64) -> usize {
    let mut hits = 0;
    for _ in 0..steps {
        w.step();
        assert!(w.solved(), "step {} was not solved", w.step_number());
        hits += w.impacts().len();
        for v in check_touch(w) {
            assert!(v.state() != State::Broken, "step {}: {}", w.step_number(), told(&v));
        }
    }
    hits
}

fn at_rest(w: &World) -> f64 {
    w.kinetic_energy(World::START)
}

// ---- contact --------------------------------------------------------------

/// Every kind against every kind, thrown at each other in empty space.
fn pairs(part: usize) {
    for a in 0..KINDS {
        for b in (0..=a).filter(|b| (a + b) % 4 == part) {
            let mut r = Random::new((10 * a + b) as u64);
            let mut w = World::in_space(1e-3);
            w.set_surface(Surface::rough(r.range(0.0, 1.0), r.range(0.0, 0.8)));
            let passer = w.add_mark("Passer-by", World::START, v3(1.0, 0.0, 0.0), v3(-3.0, 1.0, 0.5));
            let one = NewBody::new("one", r.range(0.5, 3.0), shape(a, &mut r)).turned(any(&mut r, 1.0), 2.0);
            let two = NewBody::new("two", r.range(0.5, 3.0), shape(b, &mut r)).turned(any(&mut r, 1.0), 2.0);
            w.add(one, World::START, v3(-1.0, 0.0, 0.0), v3(2.0, 0.0, 0.0), any(&mut r, 4.0));
            let spin = any(&mut r, 4.0);
            w.add(two, World::START, v3(1.0, 0.05, 0.05), v3(-2.0, 0.0, 0.0), spin);
            let hits = run(&mut w, 1000);
            assert!(hits > 0, "{a} and {b} missed each other");
            for by in [World::START, passer, Id(2)] {
                all_hold(&w, by, None, 1e-3);
                all_hold(&w, by, Some(Id(3)), 1e-3);
            }
            // With nothing from outside, these are kept as they are.
            assert_eq!(state(&w, passer, None, 1e-3, "MOM-2"), State::Holds);
            assert_eq!(state(&w, passer, None, 1e-3, "ROT-2"), State::Holds);
        }
    }
}

#[test]
fn every_pair_of_shapes_collides_by_the_laws_1() {
    pairs(0);
}

#[test]
fn every_pair_of_shapes_collides_by_the_laws_2() {
    pairs(1);
}

#[test]
fn every_pair_of_shapes_collides_by_the_laws_3() {
    pairs(2);
}

#[test]
fn every_pair_of_shapes_collides_by_the_laws_4() {
    pairs(3);
}

/// Eight mixed solids fall on a heap. Dry friction between rigid solids does not
/// always have an answer, so here a few steps may be flagged, and energy has to
/// agree with the heat made to 0.2 %.
fn heap(seed: u64) {
    let mut r = Random::new(seed);
    let mut w = World::on_earth(1e-3);
    for i in 0..8 {
        let s = shape(i + seed as usize, &mut r);
        let b = NewBody::new("b", r.range(0.5, 3.0), s).turned(any(&mut r, 1.0), 2.0);
        let at = v3(r.range(-0.2, 0.2), 0.7 + 0.9 * i as f64, r.range(-0.2, 0.2));
        w.add(b, World::START, at, V3::ZERO, any(&mut r, 3.0));
    }
    let (mut flagged, mut deepest) = (0, 0.0_f64);
    for _ in 0..1500 {
        w.step();
        flagged += u64::from(!w.solved());
        deepest = w.contacts().iter().fold(deepest, |m, c| m.min(c.gap));
    }
    let b = w.balance(World::START, None);
    let off = b.kinetic + b.potential + b.internal;
    println!("heap {seed}: energy off {:.2e}, flagged {flagged}, deepest {deepest:.1e}", off / b.internal);
    assert!(off.abs() < 2e-3 * b.internal, "heap {seed}: {off} J of {}", b.internal);
    assert!(flagged <= 3, "heap {seed}: {flagged} steps were not solved");
    assert!(deepest > -1e-4, "heap {seed}: overlap {deepest}");
    for law in ["MOM-1", "MOM-2", "ROT-1", "ROT-2", "ENE-1"] {
        assert_ne!(state(&w, World::START, None, 2e-3, law), State::Broken, "heap {seed}: {law}");
    }
}

#[test]
fn heaps_1() {
    (0..3).for_each(heap);
}

#[test]
fn heaps_2() {
    (3..6).for_each(heap);
}

#[test]
fn heaps_3() {
    (6..9).for_each(heap);
}

#[test]
fn heaps_4() {
    (9..12).for_each(heap);
}

#[test]
fn every_shape_lands_on_the_ground_by_the_laws() {
    for kind in 0..KINDS {
        let mut r = Random::new(100 * kind as u64);
        let mut w = World::on_earth(1e-3);
        let b = NewBody::new("b", 2.0, shape(kind, &mut r)).turned(any(&mut r, 1.0), 2.0);
        let id = w.add(b, World::START, V3::Y, any(&mut r, 1.0), any(&mut r, 4.0));
        run(&mut w, 2000);
        all_hold(&w, World::START, None, 1e-3);
        all_hold(&w, World::START, Some(id), 1e-3);
        assert!(w.clearance(id) > -1e-6);
    }
}

#[test]
fn a_stack_stands_still_and_carries_its_weight() {
    let mut w = World::on_earth(1e-3);
    w.set_surface(Surface::rough(0.0, 0.5));
    let mut ids = vec![];
    for i in 0..6 {
        let s = if i % 2 == 0 { Shape::block(0.4, 0.2, 0.4) } else { Shape::cylinder(0.18, 0.2) };
        let at = v3(0.01 * i as f64, 0.1 + 0.2 * i as f64, 0.0);
        ids.push(w.add(NewBody::new("b", 1.0 + i as f64, s), World::START, at, V3::ZERO, V3::ZERO));
    }
    let start: Vec<V3> = ids.iter().map(|&i| w.position(i, World::START)).collect();
    run(&mut w, 3000);
    for (&i, at) in ids.iter().zip(start) {
        assert!((w.position(i, World::START) - at).length() < 1e-8);
    }
    let floor: f64 = w.contacts().iter().filter(|c| c.a.is_none()).map(|c| c.press).sum();
    assert!((floor - 21.0 * G).abs() < 1e-6, "the ground carries {floor} N");
}

/// A held block, tilted about z, and a solid on it.
fn slope(angle: f64, friction: f64, s: Shape, lie: bool, high: f64) -> (World, Id) {
    let mut w = World::on_earth(1e-3);
    w.set_surface(Surface::rough(0.0, friction));
    let up = v3(-sin(angle), cos(angle), 0.0);
    let ramp = NewBody::new("ramp", 1.0, Shape::block(20.0, 0.2, 2.0)).turned(V3::Z, angle).held();
    w.add(ramp, World::START, v3(0.0, 9.0, 0.0), V3::ZERO, V3::ZERO);
    let body = NewBody::new("b", 2.0, s);
    let body = if lie { body.turned(V3::X, std::f64::consts::FRAC_PI_2) } else { body.turned(V3::Z, angle) };
    let id = w.add(body, World::START, v3(0.0, 9.0, 0.0) + up * (0.1 + high), V3::ZERO, V3::ZERO);
    (w, id)
}

#[test]
fn con_4_friction_holds_up_to_its_limit_and_then_slides() {
    let angle = 0.4;
    let steep = sin(angle) / cos(angle);
    let (mut w, id) = slope(angle, 1.01 * steep, Shape::block(0.4, 0.2, 0.3), false, 0.1);
    let start = w.position(id, World::START);
    run(&mut w, 1000);
    let slid = (w.position(id, World::START) - start).length();
    assert!(slid < 1e-9, "it slid {slid:e} m");

    let (mut w, id) = slope(angle, 0.5 * steep, Shape::block(0.4, 0.2, 0.3), false, 0.1);
    run(&mut w, 1000);
    let a = G * (sin(angle) - 0.5 * steep * cos(angle));
    assert!((w.velocity(id, World::START).length() - a).abs() < 1e-6 * a);
    all_hold(&w, World::START, None, 1e-6);
}

#[test]
fn rolling_down_a_slope_depends_only_on_how_mass_is_spread() {
    let angle = 0.3;
    for (s, radius, lie) in [
        (Shape::ball(0.2), 0.2, false),
        (Shape::cylinder(0.3, 0.4), 0.3, true),
        (Shape::tube(0.25, 0.2, 0.5), 0.25, true),
    ] {
        let (mut w, id) = slope(angle, 0.8, s, lie, radius);
        let share = w.inertia(id).y / (w.mass(id) * radius * radius);
        run(&mut w, 1000);
        let a = G * sin(angle) / (1.0 + share);
        let v = w.velocity(id, World::START).length();
        assert!((v - a).abs() < 1e-6 * a, "{v} instead of {a}");
        // Rolling without slipping makes no heat.
        assert!(w.heat() < 1e-9, "{:e} J of heat", w.heat());
        all_hold(&w, World::START, None, 1e-6);
    }
}

#[test]
fn con_1_to_3_a_ball_bounces_to_e_squared_of_its_height() {
    for e in [0.0, 0.5, 0.8, 1.0] {
        let mut w = World::on_earth(1e-3);
        w.set_surface(Surface::smooth(e));
        let ball = w.add(
            NewBody::new("b", 1.0, Shape::ball(0.1)),
            World::START,
            v3(0.0, 1.1, 0.0),
            V3::ZERO,
            V3::ZERO,
        );
        let mut top = 0.0_f64;
        let mut landed = false;
        while w.time() < 0.95 {
            run(&mut w, 1);
            landed |= !w.impacts().is_empty();
            if landed {
                top = top.max(w.position(ball, World::START).y - 0.1);
            }
        }
        assert!((top - e * e).abs() < 1e-5, "{e}: {top}");
        all_hold(&w, World::START, None, 1e-6);
        // In scope for an elastic bounce, and off by what was lost otherwise.
        let want = if e == 1.0 { State::Holds } else { State::FailsAsPredicted };
        assert_eq!(state(&w, World::START, None, 1e-6, "ENE-3"), want);
    }
}

#[test]
fn nothing_passes_through_a_thin_wall() {
    for speed in [5.0, 50.0, 500.0] {
        let mut w = World::in_space(1e-3);
        w.set_surface(Surface::smooth(0.5));
        w.add(
            NewBody::new("wall", 1.0, Shape::block(0.004, 2.0, 2.0)).held(),
            World::START,
            V3::ZERO,
            V3::ZERO,
            V3::ZERO,
        );
        let b = NewBody::new("b", 0.1, Shape::ball(0.01));
        let ball = w.add(b, World::START, v3(-1.0, 0.0, 0.0), v3(speed, 0.0, 0.0), V3::ZERO);
        while w.time() < 1.5 / speed + 2e-3 {
            run(&mut w, 1);
        }
        let v = w.velocity(ball, World::START).x;
        assert!((v + 0.5 * speed).abs() < 1e-9 * speed, "{speed}: {v}");
    }
}

// ---- free spin --------------------------------------------------------------

fn book(h: f64) -> (World, Id) {
    let mut w = World::in_space(h);
    // Almost exactly about the middle axis.
    let book = NewBody::new("Book", 1.0, Shape::block(0.2, 0.3, 0.05));
    let id = w.add(book, World::START, V3::ZERO, v3(0.1, 0.0, 0.0), v3(6.0, 0.01, 0.0));
    (w, id)
}

#[test]
fn rot_3_a_thrown_book_tumbles_and_keeps_its_spin() {
    let (mut w, id) = book(1e-3);
    let i = w.inertia(id);
    assert!(i.y < i.x && i.x < i.z, "x is the middle axis");
    let (mut lowest, mut highest) = (1.0_f64, -1.0_f64);
    for _ in 0..200 {
        w.run(50);
        all_hold(&w, World::START, None, 1e-5);
        let along = (w.attitude(id) * V3::X).x;
        (lowest, highest) = (lowest.min(along), highest.max(along));
    }
    // It turns over, and back.
    assert!(lowest < -0.99 && highest > 0.99, "{lowest} to {highest}");
    assert_eq!(state(&w, World::START, Some(id), 1e-5, "ROT-3"), State::Holds);
}

#[test]
fn rot_3_the_error_falls_with_the_square_of_the_step() {
    let end = |h: f64| {
        let mut w = World::in_space(h);
        let s = Shape::block(0.2, 0.5, 0.1);
        let id = w.add(NewBody::new("b", 1.0, s), World::START, V3::ZERO, V3::ZERO, v3(3.0, 1.0, 2.0));
        w.run((2.0 / h).round() as u64);
        w.attitude(id)
    };
    let best = end(1.25e-4);
    let off = |h: f64| (end(h) * V3::X - best * V3::X).length();
    let (coarse, fine) = (off(4e-3), off(2e-3));
    let order = coarse / fine;
    assert!((3.8..4.3).contains(&order), "{coarse:e} to {fine:e} is a factor {order}");
}

#[test]
fn rot_3_a_round_body_circles_at_the_rate_of_theory() {
    // The axis goes round the spin at S / I, across the axis.
    let mut w = World::in_space(1e-2);
    let id = w.add(
        NewBody::new("Coin", 1.0, Shape::cylinder(0.2, 0.02)),
        World::START,
        V3::ZERO,
        V3::ZERO,
        v3(1.0, 5.0, 0.0),
    );
    let (s, axis, i) = (w.spin(id), w.attitude(id) * V3::Y, w.inertia(id));
    w.run(700);
    let turn = fs_solids::DQuat::from_axis_angle(s.normalize(), s.length() / i.x * 7.0);
    assert!((w.attitude(id) * V3::Y - turn * axis).length() < 1e-10);
}

// ---- gyroscope --------------------------------------------------------------

/// A wheel on an axle, held at the end of the axle.
fn gyroscope(spin: f64, h: f64) -> (World, Id) {
    let mut w = World::on_earth(h);
    let wheel =
        NewBody::new("Wheel", 1.0, Shape::cylinder(0.2, 0.05)).turned(V3::Z, -std::f64::consts::FRAC_PI_2);
    let id = w.add(wheel, World::START, v3(0.2, 1.0, 0.0), V3::ZERO, v3(spin, 0.0, 0.0));
    w.pin(id, V3::NEG_Y * 0.2);
    (w, id)
}

#[test]
fn rot_7_a_fast_gyroscope_circles_at_mgr_over_spin() {
    let (mut w, id) = gyroscope(300.0, 1e-3);
    run(&mut w, 2000);
    assert_eq!(state(&w, World::START, None, 1e-3, "ROT-7"), State::Holds);
    all_hold(&w, World::START, None, 1e-3);
    all_hold(&w, World::START, Some(id), 1e-3);
    let theory = top(&w, id).unwrap();
    let rate = theory.simple();
    let want = G * 0.2 / (0.02 * 300.0);
    assert!((rate - want).abs() < 1e-9, "{rate} instead of {want}");
    // It stays up, nearly level.
    assert!(w.position(id, World::START).y > 0.99);
}

#[test]
fn rot_7_a_slow_gyroscope_fails_by_what_full_theory_says() {
    let (mut w, id) = gyroscope(40.0, 1e-3);
    for _ in 0..20 {
        run(&mut w, 100);
        assert_eq!(state(&w, World::START, None, 1e-3, "ROT-7"), State::FailsAsPredicted);
    }
    assert!(top(&w, id).unwrap().doubt() > 0.1);
    all_hold(&w, World::START, Some(id), 1e-3);
    // Without a spin it is a pendulum, and nothing holds it up.
    let (mut w, id) = gyroscope(0.0, 1e-3);
    run(&mut w, 300);
    assert!(w.position(id, World::START).y < 0.9);
    all_hold(&w, World::START, None, 1e-3);
}

// ---- systems and observers --------------------------------------------------

#[test]
fn a_chain_in_three_dimensions_holds_together() {
    let mut w = World::on_earth(5e-4);
    let mut last: Option<Id> = None;
    for i in 0..4 {
        let at = v3(0.4 * i as f64 + 0.2, 3.0, 0.0);
        let rod = NewBody::new("Rod", 1.0, Shape::block(0.4, 0.04, 0.04));
        let id = w.add(rod, World::START, at, v3(0.0, 0.0, i as f64), v3(1.0, 0.0, 0.0));
        let joint = V3::NEG_X * 0.2;
        match last {
            None => w.pin(id, joint),
            Some(to) => w.join(id, joint, to),
        }
        last = Some(id);
    }
    run(&mut w, 6000);
    for p in w.pins() {
        let apart = w.point(p.body, p.at, World::START) - w.point(p.to, p.there, World::START);
        assert!(apart.length() < 1e-9, "a joint came apart by {:e} m", apart.length());
    }
    all_hold(&w, World::START, None, 2e-3);
}

#[test]
fn rot_1_and_2_hold_for_every_observer() {
    let mut w = World::on_earth(1e-3);
    let ball = w.add(
        NewBody::new("Ball", 1.0, Shape::ball(0.2)),
        World::START,
        v3(0.0, 2.0, 0.0),
        v3(1.0, 2.0, 0.5),
        v3(2.0, 0.0, 5.0),
    );
    let bar = w.add(
        NewBody::new("Bar", 2.0, Shape::block(0.8, 0.1, 0.1)),
        World::START,
        v3(1.0, 1.0, 0.3),
        V3::ZERO,
        v3(0.0, 3.0, 1.0),
    );
    let still = w.add_mark("Corner", World::START, v3(-2.0, 0.0, 1.0), V3::ZERO);
    let moving = w.add_mark("Train", World::START, v3(5.0, 1.0, 0.0), v3(-4.0, 0.0, 2.0));
    run(&mut w, 1500);
    for by in [World::START, still, moving, ball, bar] {
        for of in [None, Some(ball), Some(bar)] {
            all_hold(&w, by, of, 2e-3);
        }
    }
    // Everything with Earth keeps its angular momentum. One body does not.
    assert_eq!(state(&w, moving, None, 2e-3, "ROT-2"), State::Holds);
    assert_eq!(state(&w, moving, Some(bar), 2e-3, "ROT-2"), State::FailsAsPredicted);
}

#[test]
fn editing_keeps_everything_clear_and_starts_new_books() {
    let mut w = World::on_earth(1e-3);
    let a = w.add(
        NewBody::new("a", 1.0, Shape::block(0.4, 0.4, 0.4)),
        World::START,
        v3(0.0, 0.2, 0.0),
        V3::ZERO,
        V3::ZERO,
    );
    let b =
        w.add(NewBody::new("b", 1.0, Shape::ball(0.2)), World::START, v3(1.0, 0.2, 0.0), V3::ZERO, V3::ZERO);
    run(&mut w, 100);
    // Into the ground, and into the other one.
    w.change(b, Change::Shape(Shape::ball(0.5)));
    w.change(b, Change::Place(v3(0.1, 0.1, 0.0)));
    w.change(a, Change::Turn(fs_solids::DQuat::from_axis_angle(V3::Z, 0.5)));
    assert!(w.gap(a, b) > -1e-6 && w.clearance(a) > -1e-6 && w.clearance(b) > -1e-6);
    assert_eq!(w.steps_kept(), 0);
    run(&mut w, 1000);
    all_hold(&w, World::START, None, 2e-3);
}

#[test]
fn the_same_start_gives_the_same_bits() {
    let end = || {
        let mut w = World::on_earth(1e-3);
        let mut r = Random::new(7);
        for i in 0..5 {
            let b = NewBody::new("b", 1.0, shape(i, &mut r)).turned(any(&mut r, 1.0), 1.0);
            w.add(b, World::START, v3(0.1 * i as f64, 0.6 + 0.8 * i as f64, 0.0), V3::ZERO, any(&mut r, 2.0));
        }
        w.run(800);
        w.digest()
    };
    assert_eq!(end(), end());
}

// ---- deliberate bugs --------------------------------------------------------

#[test]
fn sabotage_is_caught() {
    let slide = |bug: Option<Sabotage>| {
        let mut w = World::on_earth(1e-3);
        w.sabotage = bug;
        w.set_surface(Surface::rough(0.6, 0.3));
        let b = NewBody::new("b", 1.0, Shape::block(0.4, 0.2, 0.3)).turned(V3::X + V3::Z, 0.4);
        w.add(b, World::START, v3(0.0, 0.6, 0.0), v3(3.0, 0.0, 0.0), v3(0.0, 2.0, 0.0));
        let mut broken = std::collections::BTreeSet::new();
        for _ in 0..700 {
            w.step();
            broken.extend(check_touch(&w).iter().filter(|v| v.state() == State::Broken).map(|v| v.law.id));
        }
        let all = check_solids(&w, World::START, None, 2e-3);
        broken.extend(all.iter().filter(|v| v.state() == State::Broken).map(|v| v.law.id));
        broken
    };
    assert!(slide(None).is_empty(), "{:?}", slide(None));
    for (bug, law) in [
        (Sabotage::OneSided, "MOM-2"),
        (Sabotage::LostHeat, "ENE-1"),
        (Sabotage::WrongBounce, "CON-1"),
        (Sabotage::SplitPoint, "ROT-2"),
    ] {
        let broken = slide(Some(bug));
        assert!(broken.contains(law), "{bug:?} broke {broken:?}, not {law}");
    }
    for (bug, law) in [(Sabotage::Glue, "CON-4"), (Sabotage::SoftGround, "CON-5")] {
        let (mut w, _) = slope(0.4, 0.2, Shape::block(0.4, 0.2, 0.3), false, 0.1);
        w.sabotage = Some(bug);
        w.run(100);
        let broken = check_touch(&w).iter().any(|v| v.law.id == law && v.state() == State::Broken);
        assert!(broken, "{bug:?} did not break {law}");
    }
    for bug in [Sabotage::TiredSpin, Sabotage::WrongTurn] {
        let (mut w, id) = book(1e-3);
        w.sabotage = Some(bug);
        w.run(3000);
        assert_eq!(state(&w, World::START, Some(id), 1e-5, "ROT-3"), State::Broken, "{bug:?}");
    }
    let (mut w, _) = gyroscope(300.0, 1e-3);
    w.sabotage = Some(Sabotage::TiredSpin);
    w.run(2000);
    let seen = check_solids(&w, World::START, None, 1e-3);
    assert!(seen.iter().any(|v| v.state() == State::Broken));
}

#[test]
fn what_comes_to_rest_stays_at_rest() {
    let mut w = World::on_earth(1e-3);
    w.set_surface(Surface::rough(0.2, 0.6));
    let b = NewBody::new("b", 1.0, Shape::block(0.3, 0.2, 0.4)).turned(v3(1.0, 0.5, 0.2), 0.7);
    w.add(b, World::START, v3(0.0, 0.6, 0.0), V3::ZERO, V3::ZERO);
    run(&mut w, 4000);
    assert!(at_rest(&w) < 1e-12, "still moving with {:e} J", at_rest(&w));
}
