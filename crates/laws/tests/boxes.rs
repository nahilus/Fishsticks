//! Boxes, bowls, springs and cars in the space that everything shares. See
//! docs/engine/space.md.

use fs_core::constants::{EARTH_RADIUS, NATURE};
use fs_core::math::{TAU, cos, sin};
use fs_core::{V3, v3};
use fs_laws::harness::close;
use fs_laws::{State, check_space};
use fs_space::{Body, Effect, Hold, Joint, Kind, NewBody, Sabotage, Shape, Switch, World};

const PULL: f64 = 9.8;

fn ground() -> NewBody {
    let mass = PULL * EARTH_RADIUS * EARTH_RADIUS / NATURE.g;
    NewBody::new(Body::new(Kind::Planet, mass, EARTH_RADIUS), V3::Y * -EARTH_RADIUS)
}

fn block(size: V3) -> Body {
    Body::new_box(600.0 * size.x * size.y * size.z, size)
}

fn leak(w: &World) -> f64 {
    let (change, left) = w.energy();
    (change + left.iter().sum::<f64>()).abs()
}

fn sound(w: &World, what: &str) {
    for v in check_space(w, 1e-5) {
        assert_ne!(v.state(), State::Broken, "{what}: {v:?}");
    }
    assert!(w.stuck().is_none() && w.halt().is_none(), "{what}");
}

fn run(w: &mut World, time: f64) {
    let end = w.age() + time - 1e-9;
    while w.age() < end {
        w.step();
    }
}

#[test]
fn boxes_that_tumble_into_each_other_keep_every_law() {
    // In empty space, all of different sizes, two that hit edge on edge, and a ball.
    let one = NewBody {
        velocity: v3(1.0, 0.1, 0.0),
        turning: v3(2.0, 3.0, -1.0),
        ..NewBody::new(block(v3(0.4, 0.2, 0.3)), V3::X * -0.6)
    };
    let plank = NewBody {
        velocity: v3(-0.5, 0.0, 0.1),
        turning: v3(0.3, -1.0, 2.0),
        ..NewBody::new(block(v3(0.1, 1.0, 0.15)), V3::ZERO)
    };
    let ball =
        NewBody { velocity: v3(-1.0, 0.0, 0.0), ..NewBody::new(Body::new(Kind::Ball, 2.0, 0.1), V3::X) };
    for loss in [Switch::Off, Switch::Auto] {
        let mut w = World::new(&[one.clone(), plank.clone(), ball.clone()], 0.01, 0.02, 10.0);
        w.set_switch(Effect::Loss, loss);
        w.set_switch(Effect::Friction, loss);
        let mut touched = 0;
        for _ in 0..400 {
            w.step();
            touched += usize::from(w.touching());
        }
        assert!(touched > 1, "{touched}");
        let play = w.at_play();
        assert!(leak(&w) < 1e-6 * play[0], "{loss:?} {} of {}", leak(&w), play[0]);
        assert!(w.momentum_change().length() < 1e-9 * play[1]);
        assert!(w.spin_change().0.length() < 1e-7 * play[1], "{}", w.spin_change().0);
        assert!((w.energy().1[0] > 0.0) == (loss == Switch::Auto));
        sound(&w, "boxes");
    }
}

#[test]
fn a_box_that_tumbles_freely_follows_euler() {
    // About its middle axis it turns over again and again, and L and the energy stay.
    let body = block(v3(0.4, 0.1, 0.2));
    let turning = v3(0.01, 0.01, 5.0);
    let mut w = World::new(&[NewBody { turning, ..NewBody::new(body, V3::ZERO) }], 0.01, 0.02, 10.0);
    let mut low = 1.0f64;
    for _ in 0..3000 {
        w.step();
        low = low.min(w.lies()[0][0].cross(w.lies()[0][1]).dot(V3::Z));
    }
    // Half of z is 0.1, between 0.05 and 0.2, so that axis is the middle one.
    assert!(low < -0.99, "it did not turn over: {low}");
    let [x, y] = w.lies()[0];
    assert!((x.length() - 1.0).abs() < 1e-7 && x.dot(y).abs() < 1e-7, "{x} {y}");
    assert!(leak(&w) < 1e-7 * w.track().peak[0], "{}", leak(&w));
}

#[test]
fn a_box_slides_as_far_as_the_book_says() {
    let body = Body { friction: 0.4, ..block(v3(0.4, 0.3, 0.4)) };
    let v = 3.0;
    let start = NewBody { velocity: V3::X * v, ..NewBody::new(body, V3::Y * 0.15) };
    let floor = NewBody { body: Body { friction: 0.4, ..ground().body }, ..ground() };
    let mut w = World::new(&[floor, start], 0.01, 0.02, 10.0);
    run(&mut w, 1.5);
    close(w.place(1).at.x, v * v / (2.0 * 0.4 * PULL), 0.01);
    let heat = w.energy().1[1];
    close(heat, 0.5 * body.mass * v * v, 0.01);
    assert!(leak(&w) < 1e-4 * heat, "{} of {heat}", leak(&w));
    assert!(w.velocities()[1].length() < 2e-3);
    sound(&w, "slide");
}

#[test]
fn boxes_stand_on_each_other_and_a_leaning_one_falls() {
    let size = v3(0.4, 0.3, 0.4);
    let at = |k: f64, x: f64| NewBody::new(block(size), v3(x, 0.15 + 0.3 * k, 0.0));
    let mut w = World::new(&[ground(), at(0.0, 0.0), at(1.0, 0.0), at(2.0, 0.05)], 0.01, 0.02, 10.0);
    run(&mut w, 3.0);
    for k in 1..4 {
        let p = w.place(k).at;
        assert!((p.y - (0.3 * k as f64 - 0.15)).abs() < 4e-3, "{k} {p}");
        assert!(w.lies()[k][1].y > 0.999_99, "{k}");
    }
    sound(&w, "stack");
    // With more than half of it over the edge it goes.
    let mut w = World::new(&[ground(), at(0.0, 0.0), at(1.0, 0.21)], 0.01, 0.02, 10.0);
    run(&mut w, 2.0);
    assert!(w.lies()[2][1].y < 0.9, "{}", w.lies()[2][1]);
    sound(&w, "fall");
    // Stood on an edge, it goes to the side on which its middle is.
    for (lean, sign) in [(0.89, 1.0), (0.96, -1.0)] {
        // A corner at tan⁻¹(0.4/0.3) = 0.927 is where it stands on its corner.
        let lies = [v3(cos(lean), sin(lean), 0.0), v3(-sin(lean), cos(lean), 0.0)];
        let high = 0.2 * sin(lean) + 0.15 * cos(lean);
        let one = NewBody { lies, ..NewBody::new(Body { friction: 1.0, ..block(size) }, V3::Y * high) };
        let mut w = World::new(&[ground(), one], 0.01, 0.02, 10.0);
        run(&mut w, 0.5);
        assert!(w.turning(1).z * sign < 0.0 || w.lies()[1][1].y.abs() > 0.999, "{lean}");
        run(&mut w, 2.0);
        let up = w.lies()[1][1].y;
        assert!(if sign > 0.0 { up > 0.999 } else { up.abs() < 0.03 }, "{lean} {up}");
        sound(&w, "edge");
    }
}

#[test]
fn a_spring_swings_in_the_time_of_the_formula() {
    let (one, two) = (Body::new(Kind::Ball, 0.2, 0.03), Body::new(Kind::Ball, 0.6, 0.03));
    let stiff = 5.0;
    let spring = Joint::new(0, 1, V3::ZERO, Hold::Spring { length: 0.5, stiff });
    let all = [NewBody::new(one, V3::X * 0.4), NewBody::new(two, V3::X * -0.2)];
    let mut w = World::held_by(&[spring], &all, 0.01, 0.02, 10.0);
    let time = TAU * (0.2 * 0.6 / 0.8 / stiff).sqrt();
    // Longest after whole swings, and shortest after half of one.
    let long = |w: &World| (w.place(0).at - w.place(1).at).length();
    run(&mut w, 0.5 * time);
    assert!((long(&w) - 0.4).abs() < 2e-3, "{}", long(&w));
    run(&mut w, 4.5 * time);
    assert!((long(&w) - 0.6).abs() < 5e-3, "{}", long(&w));
    // It loses a little, as steel does.
    assert!(w.energy().1[0] > 0.0 && leak(&w) < 1e-8, "{}", leak(&w));
    sound(&w, "spring");
}

#[test]
fn a_ring_rolls_down_half_as_far_in_motion() {
    // v² = gh for a ring, and 10/7 gh for a ball, down the side of a bowl.
    let (deep, wide) = (30.0, 90.0);
    let floor = NewBody {
        body: Body { shape: Shape::Bowl { deep, wide }, ..ground().body },
        at: V3::Y * (deep - EARTH_RADIUS),
        ..ground()
    };
    for (kind, part) in [(Kind::Wheel, 1.0), (Kind::Ball, 10.0 / 7.0)] {
        let body = Body { friction: 0.8, rolls: 0.0, ..Body::new(kind, 5.0, 0.25) };
        let x = 60.0;
        let slope = 0.5 * deep * TAU / 2.0 / wide * sin(x * TAU / 2.0 / wide);
        let high = 0.5 * deep * (1.0 - cos(x * TAU / 2.0 / wide));
        let normal = v3(-slope, 1.0, 0.0).normalize();
        let start = NewBody::new(body, v3(x, high, 0.0) + normal * 0.25);
        let mut w = World::new(&[floor.clone(), start.clone()], 0.01, 0.02, 10.0);
        while w.place(1).at.x > 0.0 {
            w.step();
            assert!(w.age() < 60.0);
        }
        let v = w.velocities()[1].length();
        close(v, (part * PULL * (start.at.y - 0.25)).sqrt(), 3e-3);
        close(w.turning(1).length() * 0.25, v, 5e-3);
        assert!(leak(&w) < 1e-3, "{}", leak(&w));
        sound(&w, "bowl");
        assert!(w.spin_change().0.length() < 1e-6 * w.at_play()[2]);
    }
}

#[test]
fn a_car_tips_over_only_if_it_is_high_and_the_road_is_rough() {
    // It tips when the push it needs is more than half its track over its height.
    let tips = |high: f64, rub: f64| {
        let car = Body { friction: rub, ..Body::car(900.0, v3(4.4, high, 1.8)) };
        let at = v3(40.0, 0.5 * high + high / 3.0 - 0.03, 0.0);
        let on = NewBody { velocity: V3::Z * 14.0, lies: [V3::Z, V3::Y], ..NewBody::new(car, at) };
        let road = Joint::new(1, 0, V3::Y * EARTH_RADIUS, Hold::Wheels { bend: 40.0 });
        let mut w = World::held_by(&[road], &[ground(), on], 0.02, 0.02, 60.0);
        run(&mut w, 3.0);
        sound(&w, "tip");
        w.lies()[1][1].y < 0.8
    };
    assert!(!tips(1.0, 1.1));
    assert!(tips(2.2, 1.1));
    assert!(!tips(2.2, 0.3));
}

#[test]
fn a_crash_that_locks_keeps_momentum_and_books_the_heat() {
    let car = NewBody {
        velocity: V3::X * 15.0,
        ..NewBody::new(Body { rolls: 0.0, ..Body::car(1200.0, v3(4.4, 1.0, 1.8)) }, v3(-20.0, 0.8, 0.0))
    };
    let truck = Body { rolls: 0.0, ..Body::car(3000.0, v3(6.6, 1.8, 2.4)) };
    let truck = NewBody {
        velocity: V3::Z * -11.0,
        lies: [-V3::Z, V3::Y],
        ..NewBody::new(truck, v3(0.0, 1.47, 14.0))
    };
    let mut w = World::new(&[ground(), car, truck], 0.01, 0.02, 60.0);
    while w.ids().count() == 3 {
        w.step();
        assert!(w.age() < 3.0, "they never met");
    }
    let knot = w.track().knots.iter().find(|k| k.bodies.is_some()).unwrap();
    let v = knot.all[2][1];
    close(v.x, 1200.0 * 15.0 / 4200.0, 1e-3);
    close(-v.z, 3000.0 * 11.0 / 4200.0, 1e-3);
    assert!(w.energy().1[3] > 1e5, "{:?}", w.energy());
    run(&mut w, 4.0);
    // The wreck slides and comes to rest.
    assert!(w.velocities()[2].length() < 0.01, "{}", w.velocities()[2]);
    sound(&w, "crash");
}

#[test]
fn rubbing_of_a_box_that_nobody_writes_down_breaks_a_law() {
    let start = NewBody { velocity: V3::X * 3.0, ..NewBody::new(block(v3(0.4, 0.3, 0.4)), V3::Y * 0.15) };
    let mut w = World::new(&[ground(), start], 0.01, 0.02, 10.0);
    w.sabotage(Sabotage::HeatLost);
    run(&mut w, 0.5);
    let found = check_space(&w, 1e-5).into_iter().find(|v| v.law.id == "ENE-2").unwrap();
    assert_eq!(found.state(), State::Broken);
}

#[test]
fn what_says_it_is_right_is_right_for_boxes() {
    let tumbles = NewBody {
        velocity: v3(1.0, 0.0, 0.3),
        turning: v3(1.0, 2.0, -3.0),
        ..NewBody::new(block(v3(0.4, 0.3, 0.2)), V3::Y * 0.6)
    };
    let slides = NewBody { velocity: V3::X * 2.0, ..NewBody::new(block(v3(0.4, 0.3, 0.4)), V3::Y * 0.15) };
    for (name, one) in [("tumbles", tumbles), ("slides", slides)] {
        let mut w = World::new(&[ground(), one], 0.01, 0.02, 10.0);
        let mut e = w.exact(fs_space::Set::ALL);
        for part in 0..6 {
            (0..25).for_each(|_| w.step());
            e.advance(0.25);
            let ((_, off, metres), says) = (w.apart(&e), w.doubt());
            println!("{name} {part}: off {off:e} ({metres:e} m), says {says:e}");
            assert!(off <= says, "{name} {part}: off by {off:e}, not {says:e}");
        }
    }
}
