//! Book chapters 4 to 6: MOT-2 to MOT-7, MOM-3, MOM-4.

use fs_bodies::{Drag, Force, Medium, NewBody, Sabotage, World};
use fs_core::constants::{EARTH_MASS, EARTH_RADIUS, NATURE};
use fs_core::math::{PI, cos, sin};
use fs_core::{Anchor, Id, Observer, Spacetime, System, V3, v3};
use fs_laws::harness::{broken, close, converges, fails_as_predicted, keep_books};

fn g() -> f64 {
    NATURE.g * EARTH_MASS / (EARTH_RADIUS * EARTH_RADIUS)
}

fn thrown(h: f64, height: f64, velocity: V3, gravity: impl Fn(Id) -> Force) -> (World, Id, Id, Id) {
    let mut w = World::new(Spacetime::Galilean, h);
    let (earth, ground) = w.add_earth();
    let ball = w.add(NewBody::point("ball", 0.5), ground, v3(0.0, height, 0.0), velocity);
    w.add_force(gravity(ground));
    w.settle();
    (w, earth, ground, ball)
}

fn uniform(source: Id) -> Force {
    Force::UniformGravity { source, g: v3(0.0, -g(), 0.0) }
}

#[test]
fn mot_2_net_force_is_the_rate_of_change_of_momentum() {
    let error = |steps: u64| {
        let (mut w, _, ground, ball) =
            thrown(1.0 / steps as f64, 10.0, v3(8.0, 3.0, 0.0), |_| Force::Gravity);
        let air = Medium { anchor: ground };
        w.add_force(Force::Drag { on: ball, medium: air, law: Drag::Quadratic { k: 0.02 } });
        w.run(steps / 2);
        let before = w.momentum(ball).by(World::START).value;
        w.step();
        let force: V3 = w.forces_on(ball).iter().fold(V3::ZERO, |s, f| s + f.force);
        w.step();
        let after = w.momentum(ball).by(World::START).value;
        ((after - before) / (2.0 * w.step_size()) - force).length() / force.length()
    };
    converges(2, 1e-5, 100, error);
}

#[test]
fn mot_3_forces_come_in_equal_and_opposite_pairs() {
    let (mut w, earth, ground, ball) = thrown(0.01, 10.0, v3(8.0, 3.0, 0.0), |_| Force::Gravity);
    let bob = w.add(NewBody::point("bob", 1.5), ball, v3(1.0, 1.0, 0.0), V3::ZERO);
    w.add_force(Force::Spring { a: ball, b: bob, k: 30.0, rest: 1.0 });
    w.add_force(Force::Drag { on: bob, medium: Medium { anchor: ground }, law: Drag::Linear { b: 0.3 } });
    w.run(50);
    let bodies = [earth, ball, bob];
    for &a in &bodies {
        for f in w.forces_on(a) {
            let b = f.by.unwrap();
            let back = w.forces_on(b).into_iter().find(|x| x.by == Some(a) && x.name == f.name).unwrap();
            assert_eq!(back.force, -f.force);
        }
    }
}

#[test]
fn mot_4_constant_acceleration_is_right_within_its_own_estimate() {
    let velocity = v3(20.0, 30.0, 0.0);
    // With the uniform model the formula is exact.
    let (mut w, _, ground, ball) = thrown(0.01, 2.0, velocity, uniform);
    w.run(300);
    let formula = |t: f64| v3(0.0, 2.0, 0.0) + velocity * t + v3(0.0, -0.5 * g() * t * t, 0.0);
    let miss = (w.position(ball).by(ground).value - formula(w.time())).length();
    assert!(miss < 1e-9, "{miss:e}");
    // Real gravity differs, by no more than the model says.
    let allowed = w.forces()[0].approximations(&w)[0].error;
    let (mut w, _, ground, ball) = thrown(0.001, 2.0, velocity, |_| Force::Gravity);
    w.run(3000);
    let miss = (w.position(ball).by(ground).value - formula(w.time())).length();
    let fallen = 0.5 * g() * 9.0;
    assert!(miss > 1e-6 && miss < allowed.max(2.0 * 60.0 / EARTH_RADIUS) * fallen, "{miss:e}");
}

/// Distance along the ground when the ball comes back to its launch height.
fn range(mut w: World, ground: Id, ball: Id) -> f64 {
    let mut last = w.position(ball).by(ground).value;
    loop {
        w.step();
        let now = w.position(ball).by(ground).value;
        if now.y <= 0.0 {
            return last.x + (now.x - last.x) * last.y / (last.y - now.y);
        }
        last = now;
    }
}

#[test]
fn mot_5_projectile_range() {
    for degrees in [20.0, 45.0, 70.0] {
        let angle = degrees * PI / 180.0;
        let v = v3(cos(angle), sin(angle), 0.0) * 25.0;
        let formula = 625.0 * sin(2.0 * angle) / g();
        let (w, _, ground, ball) = thrown(1e-3, 0.0, v, |_| Force::Gravity);
        close(range(w, ground, ball), formula, 1e-4);
        let (mut w, _, ground, ball) = thrown(1e-3, 0.0, v, |_| Force::Gravity);
        let air = Medium { anchor: ground };
        w.add_force(Force::Drag { on: ball, medium: air, law: Drag::Quadratic { k: 0.005 } });
        assert!(range(w, ground, ball) < 0.95 * formula);
    }
}

#[test]
fn mot_6_circular_motion_needs_v_squared_over_r() {
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let ball = w.add(NewBody::point("ball", 2.0), World::START, v3(0.0, 1.5, 0.0), v3(6.0, 0.0, 0.0));
    w.add_force(Force::Rod { a: ball, b: World::START, length: 1.5 });
    w.run(700);
    let r = w.position(ball).by(World::START).value;
    let a = w.acceleration(ball).by(World::START).value;
    close(a.length(), 24.0, 1e-4);
    close(a.dot(r), -24.0 * 1.5, 1e-4);
    close(r.length(), 1.5, 1e-13);
}

#[test]
fn mot_7_terminal_speed_is_relative_to_the_medium() {
    for (law, expected) in
        [(Drag::Linear { b: 0.4 }, 0.5 * g() / 0.4), (Drag::Quadratic { k: 0.05 }, (0.5 * g() / 0.05).sqrt())]
    {
        let mut w = World::new(Spacetime::Galilean, 1e-3);
        let (_, ground) = w.add_earth();
        // Air in a rising current of 3 m/s, moved by an outside agent.
        let wind = w.add_free("wind", ground, V3::ZERO, v3(5.0, 3.0, 0.0));
        let ball = w.add(NewBody::point("ball", 0.5), ground, v3(0.0, 5.0, 0.0), V3::ZERO);
        w.add_force(uniform(ground));
        w.add_force(Force::Drag { on: ball, medium: Medium { anchor: wind }, law });
        w.run(1000);
        assert!(w.velocity(ball).by(wind).value.y > -0.99 * expected, "still speeding up");
        w.run(19_000);
        let u = w.velocity(ball).by(wind).value;
        close(u.y, -expected, 1e-4);
        close(w.velocity(ball).by(ground).value.y, 3.0 - expected, 1e-4);
        assert!(u.x.abs() < 1e-3);
    }
}

#[test]
fn rel_2_the_medium_must_be_carried_into_the_new_frame() {
    let run = |bug: Option<Sabotage>| {
        let (mut w, earth, ground, ball) = thrown(0.01, 50.0, v3(20.0, 0.0, 0.0), |_| Force::Gravity);
        let air = Medium { anchor: ground };
        w.add_force(Force::Drag { on: ball, medium: air, law: Drag::Quadratic { k: 0.05 } });
        w.sabotage = bug;
        let mut moved = w.clone();
        moved.boost(v3(-300.0, 40.0, 0.0));
        w.run(200);
        moved.run(200);
        (w.relative(ball, earth).0 - moved.relative(ball, earth).0).length()
    };
    assert!(run(None) < 1e-6);
    assert!(run(Some(Sabotage::WrongFrame)) > 1.0);
}

#[test]
fn mom_3_only_the_direction_without_a_force_is_conserved() {
    let (mut w, earth, _, ball) = thrown(0.01, 10.0, v3(8.0, 3.0, 0.0), uniform);
    let books = keep_books(&mut w, 100, &[(System::new([ball]), Observer::at(World::START))]);
    let change = books[0].momentum.get();
    assert_eq!(change.x, 0.0);
    close(change.y, -0.5 * g(), 1e-12);
    fails_as_predicted(&books[0], "MOM-2", 1e-6);
    assert!(w.velocity(earth).by(World::START).value.y > 0.0);
}

#[test]
fn mom_4_the_centre_of_mass_moves_as_if_all_forces_acted_there() {
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let (_, ground) = w.add_earth();
    let a = w.add(NewBody::point("a", 1.0), ground, v3(0.0, 9.0, 0.0), v3(4.0, 12.0, 0.0));
    let b = w.add(NewBody::point("b", 3.0), ground, v3(1.0, 9.0, 0.0), v3(-2.0, 9.0, 0.0));
    w.add_force(uniform(ground));
    w.add_force(Force::Spring { a, b, k: 200.0, rest: 0.5 });
    let pair = Anchor::CentreOfMass(System::new([a, b]));
    let r0 = w.position(pair.clone()).by(ground).value;
    let u0 = w.velocity(pair.clone()).by(ground).value;
    w.run(1500);
    let t = w.time();
    let predicted = r0 + u0 * t + v3(0.0, -0.5 * g() * t * t, 0.0);
    assert!((w.position(pair).by(ground).value - predicted).length() < 1e-9);
}

#[test]
fn a_one_sided_force_is_caught() {
    let (mut w, ..) = thrown(0.01, 10.0, V3::ZERO, |_| Force::Gravity);
    w.sabotage = Some(Sabotage::OneSided);
    let views = [(w.everything(), Observer::at(World::START))];
    let books = keep_books(&mut w, 100, &views);
    broken(&books[0], "MOM-2", 1e-6);
}
