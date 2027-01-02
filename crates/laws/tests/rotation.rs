//! ROT-1, 2, 4, 5, 6 and 8, for shapes that turn, roll and rest.

use fs_bodies::{Books, Force, Friction, NewBody, Sabotage, Solid, Surface, World};
use fs_core::math::{cos, cross_z, sin, turn};
use fs_core::{Id, Observer, Random, Spacetime, System, V3, v3};
use fs_laws::harness::{broken, close, fails_as_predicted, holds, keep_books};

const G: f64 = 9.8;

fn space(h: f64) -> World {
    World::new(Spacetime::Galilean, h)
}

fn pull_down(source: Id) -> Force {
    Force::UniformGravity { source, g: v3(0.0, -G, 0.0) }
}

/// A convex plate with 3 to 7 corners on an ellipse, where they fall.
fn random_corners(r: &mut Random) -> Vec<V3> {
    let n = 3 + r.bits() as usize % 5;
    let (wide, high) = (r.range(0.3, 1.0), r.range(0.3, 1.0));
    let step = fs_core::math::TAU / n as f64;
    let corner = |i: usize, r: &mut Random| {
        let at = turn(V3::X, step * (i as f64 + r.range(0.0, 0.8)));
        v3(wide * at.x, high * at.y, 0.0)
    };
    (0..n).map(|i| corner(i, r)).collect()
}

// ---- ROT-4 --------------------------------------------------------------

/// ∫r² dm about `from`, and the centre of mass, summed over a fine grid of
/// strips. It shares no formula with the engine.
fn by_summing(corners: &[V3], mass: f64, from: V3) -> (f64, V3) {
    let edges = || corners.iter().zip(corners.iter().cycle().skip(1));
    let low = corners.iter().fold(f64::MAX, |m, c| m.min(c.y));
    let high = corners.iter().fold(f64::MIN, |m, c| m.max(c.y));
    let strips = 20_000;
    let thick = (high - low) / f64::from(strips);
    let (mut area, mut first, mut second) = (0.0, V3::ZERO, 0.0);
    for i in 0..strips {
        let y = low + thick * (f64::from(i) + 0.5);
        let (mut left, mut right) = (f64::MAX, f64::MIN);
        for (a, b) in edges().filter(|(a, b)| (a.y > y) != (b.y > y)) {
            let x = a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y);
            (left, right) = (left.min(x), right.max(x));
        }
        let (w, x) = (right - left, (left + right) / 2.0);
        area += w * thick;
        first += v3(x, y, 0.0) * (w * thick);
        second += w * thick * ((v3(x, y, 0.0) - from).length_squared() + w * w / 12.0);
    }
    (mass * second / area, first / area)
}

#[test]
fn rot_4_inertia_about_any_axis_follows_from_the_centre() {
    let mut r = Random::new(4);
    for _ in 0..40 {
        let (corners, mass, axis) = (random_corners(&mut r), r.range(0.5, 5.0), r.flat(2.0));
        let (summed, centre) = by_summing(&corners, mass, axis);
        let own = Solid::plate(corners.clone()).inertia(mass);
        let d = axis - centre;
        close(own + mass * d.length_squared(), summed, 1e-6);
        // Starting from an axis that is not the centre is off by 2M d·r.
        let start = r.flat(1.0);
        let (from_start, _) = by_summing(&corners, mass, start);
        let step = axis - start;
        let wrong = from_start + mass * step.length_squared() - summed;
        close(wrong, 2.0 * mass * step.dot(centre - start), 1e-5);
    }
}

#[test]
fn rot_4_catches_a_plate_that_is_not_centred() {
    let mut r = Random::new(5);
    let corners: Vec<V3> = random_corners(&mut r).iter().map(|c| *c + v3(0.3, 0.1, 0.0)).collect();
    let (_, centre) = by_summing(&corners, 2.0, V3::ZERO);
    let axis = v3(1.0, 0.0, 0.0);
    let (summed, _) = by_summing(&corners, 2.0, axis);
    let bad = Solid::Plate { corners }.inertia(2.0) + 2.0 * (axis - centre).length_squared();
    assert!((bad - summed).abs() > 1e-2 * summed);
}

/// A plate that swings on a nail, some way from its centre.
struct Swing {
    w: World,
    plate: Id,
    nail: Id,
    arm: f64,
    /// About the nail.
    inertia: f64,
}

fn swing(r: &mut Random, h: f64) -> Swing {
    let mut w = space(h);
    let nail = w.add_free("nail", World::START, V3::ZERO, r.flat(8.0));
    let (mass, hole) = (r.range(0.5, 3.0), r.flat(0.2) + v3(0.0, 0.3, 0.0));
    let plate = NewBody::new("plate", mass, Solid::plate(random_corners(r))).angle(r.range(0.5, 2.0));
    let out = turn(hole, plate.angle);
    let plate = w.add(plate, nail, -out, V3::ZERO);
    let hole_at = w.add_marker("hole", plate, hole);
    w.add_force(Force::Pivot { a: hole_at, b: nail });
    w.add_force(pull_down(nail));
    w.settle();
    let inertia = w.inertia(plate) + mass * hole.length_squared();
    Swing { w, plate, nail, arm: hole.length(), inertia }
}

#[test]
fn rot_4_gives_the_energy_of_a_plate_on_a_nail() {
    let mut r = Random::new(6);
    for _ in 0..10 {
        let mut s = swing(&mut r, 1e-3);
        s.w.run(700);
        let turning = s.w.angular_velocity(s.plate).by(s.nail).value;
        let kinetic = s.w.kinetic_energy(s.plate).by(s.nail).value;
        close(kinetic, 0.5 * s.inertia * turning * turning, 1e-9);
        // For someone who passes by, the axis moves, and the formula is off by
        // the energy of that motion.
        let past = s.w.add_free("past", s.nail, V3::ZERO, v3(-3.0, 1.0, 0.0));
        let (m, u) = (s.w.mass(s.plate), s.w.velocity(s.plate).by(s.nail).value);
        let v = v3(3.0, -1.0, 0.0);
        let extra = m * u.dot(v) + 0.5 * m * v.length_squared();
        close(s.w.kinetic_energy(s.plate).by(past).value - kinetic, extra, 1e-9);
    }
}

// ---- ROT-6 --------------------------------------------------------------

#[test]
fn rot_6_torque_is_inertia_times_angular_acceleration() {
    let mut r = Random::new(7);
    for _ in 0..10 {
        let h = 1e-3;
        let mut s = swing(&mut r, h);
        let weight = s.w.mass(s.plate) * G;
        for _ in 0..50 {
            s.w.run(20);
            let before = s.w.angular_velocity(s.plate).by(s.nail).value;
            let out = s.w.relative(s.plate, s.nail).0;
            assert!((out.length() - s.arm).abs() < 1e-9);
            let mut later = s.w.clone();
            later.step();
            let middle = (out + later.relative(s.plate, s.nail).0) / 2.0;
            let after = later.angular_velocity(s.plate).by(s.nail).value;
            // The nail pushes at the axis, so only the weight has a torque.
            let torque = cross_z(middle, v3(0.0, -weight, 0.0));
            let gained = s.inertia * (after - before) / h;
            assert!((gained - torque).abs() < 1e-4 * weight * s.arm, "{gained} {torque}");
            // About the centre instead, the nail's push cannot be left out.
            let own = s.w.inertia(s.plate) * (after - before) / h;
            let push: f64 = later
                .forces_on(s.plate)
                .iter()
                .filter(|f| f.name == "Pivot")
                .map(|f| cross_z(f.arm, f.force))
                .sum();
            assert!((own - push).abs() < 1e-2 * weight * s.arm, "{own} {push}");
        }
    }
}

/// A ball slides out along a beam that turns freely about a nail. The nail is
/// level with the ball's centre, so ball and beam turn at the same rate.
fn beam_and_ball(h: f64) -> (World, Id, Id, Id) {
    let mut w = space(h);
    let nail = w.add_free("nail", World::START, V3::ZERO, v3(2.0, -1.0, 0.0));
    let (size, thick) = (0.1, 0.2);
    let middle = v3(0.0, -size - thick / 2.0, 0.0);
    let omega = 1.5;
    let beam = NewBody::new("beam", 3.0, Solid::rectangle(6.0, thick)).omega(omega);
    let beam = w.add(beam, nail, middle, v3(-omega * middle.y, 0.0, 0.0));
    let hub = w.add_marker("hub", beam, -middle);
    let ball = NewBody::new("ball", 1.0, Solid::Sphere { radius: size });
    let ball = w.add(ball, nail, v3(0.5, 0.0, 0.0), v3(1.0, omega * 0.5, 0.0));
    w.add_force(Force::Pivot { a: hub, b: nail });
    w.add_force(Force::Contact { between: Some((beam, ball)), surface: Surface::smooth(0.0) });
    w.settle();
    (w, nail, beam, ball)
}

#[test]
fn rot_6_fails_by_the_change_of_inertia_when_mass_moves_outwards() {
    let h = 5e-4;
    let (mut w, nail, beam, ball) = beam_and_ball(h);
    let both = System::new([beam, ball]);
    let own = w.inertia(beam) + w.mass(beam) * w.relative(beam, nail).0.length_squared();
    let mut books = Books::open(&w, both, nail);
    let look = |w: &World| {
        let r = w.relative(ball, nail).0.length();
        (own + w.mass(ball) * r * r, w.angular_velocity(beam).by(nail).value)
    };
    for _ in 0..40 {
        w.run_with(20, &mut [&mut books]);
        let (i0, w0) = look(&w);
        w.run_with(1, &mut [&mut books]);
        let (i1, w1) = look(&w);
        // No torque, yet Iα is not zero. It is −ω dI/dt.
        let (missing, predicted) = ((i0 + i1) / 2.0 * (w1 - w0) / h, -(w0 + w1) / 2.0 * (i1 - i0) / h);
        assert!(missing < -0.1, "{missing}");
        close(missing, predicted, 1e-3);
    }
    // Angular momentum itself needs no fixed I.
    holds(&books, "ROT-1", 1e-6);
    holds(&books, "ROT-2", 1e-6);
}

#[test]
fn rot_6_catches_a_push_on_one_side_only() {
    let (mut w, nail, beam, ball) = beam_and_ball(5e-4);
    w.sabotage = Some(Sabotage::OneSided);
    let views = [(System::new([beam, ball]), Observer::at(nail))];
    broken(&keep_books(&mut w, 800, &views)[0], "ROT-2", 1e-3);
}

// ---- ROT-5 --------------------------------------------------------------

struct Hill {
    w: World,
    wheel: Id,
    foot: Id,
    down: V3,
}

/// A round thing of radius 0.3 m let go on a slope.
fn hill(h: f64, solid: Solid, angle: f64, surface: Surface, drift: V3) -> Hill {
    let mut w = space(h);
    let foot = w.add_free("foot", World::START, V3::ZERO, drift);
    let normal = turn(V3::Y, angle);
    let radius = solid.round().unwrap();
    let wheel = w.add(NewBody::new("wheel", 2.0, solid), foot, normal * radius, V3::ZERO);
    w.add_force(pull_down(foot));
    w.add_force(Force::Floor { anchor: foot, normal, surface });
    w.settle();
    Hill { w, wheel, foot, down: v3(-normal.y, normal.x, 0.0) }
}

const RADIUS: f64 = 0.3;

fn round_things() -> [(Solid, f64); 3] {
    [
        (Solid::Sphere { radius: RADIUS }, 0.4),
        (Solid::Disk { radius: RADIUS }, 0.5),
        (Solid::Hoop { radius: RADIUS }, 1.0),
    ]
}

/// Speed down the slope, and the slip of the surface at the bottom.
fn speeds(s: &Hill, by: impl Into<Observer>) -> (f64, f64) {
    let by = by.into();
    let foot = s.w.velocity(s.foot).by(by.clone()).value;
    let v = (s.w.velocity(s.wheel).by(by.clone()).value - foot).dot(s.down);
    // `down` points to the left, where a wheel that rolls turns anticlockwise.
    (v, v - RADIUS * s.w.angular_velocity(s.wheel).by(by).value)
}

#[test]
fn rot_5_rolls_without_slip_or_heat_when_friction_can_hold() {
    let mut r = Random::new(8);
    for (solid, c) in round_things() {
        for _ in 0..4 {
            let angle = r.range(0.05, 0.6);
            // The grip that rolling needs, and a little more.
            let need = c / (1.0 + c) * sin(angle) / cos(angle);
            let surface = Surface { bounce: 0.0, stick: need * 1.01, slide: need * 0.5 };
            let mut s = hill(1e-3, solid.clone(), angle, surface, r.flat(9.0));
            let mover = s.w.add_free("mover", s.foot, V3::ZERO, r.flat(20.0));
            let one = System::new([s.wheel]);
            let views = [(one.clone(), s.foot.into()), (one.clone(), mover.into()), (one, s.wheel.into())];
            let books = keep_books(&mut s.w, 1000, &views);
            let a = G * sin(angle) / (1.0 + c);
            for by in [s.foot, mover] {
                let (v, slip) = speeds(&s, by);
                close(v, a * s.w.time(), 1e-9);
                assert!(slip.abs() < 1e-9 * v, "slips at {slip:e}");
            }
            assert!(s.w.contacts().iter().all(|c| c.friction == Friction::Holds));
            for b in &books {
                assert!(b.heat().abs() < 1e-9 * books[0].energy_scale, "{:e}", b.heat());
                holds(b, "ENE-1", 1e-6);
                holds(b, "ROT-1", 1e-9);
            }
            // The slope turns the wheel, so it is not free of torque.
            fails_as_predicted(&books[2], "ROT-2", 1e-9);
        }
    }
}

#[test]
fn rot_5_slips_and_heats_when_friction_cannot_hold() {
    for (solid, c) in round_things() {
        for drift in [V3::ZERO, v3(5.0, -3.0, 0.0)] {
            let angle = 0.7;
            let need = c / (1.0 + c) * sin(angle) / cos(angle);
            let mu = 0.6 * need;
            let surface = Surface { bounce: 0.0, stick: 0.99 * need, slide: mu };
            let mut s = hill(1e-3, solid.clone(), angle, surface, drift);
            let one = System::new([s.wheel]);
            let views = [(one.clone(), s.foot.into()), (one, World::START.into())];
            let books = keep_books(&mut s.w, 1000, &views);
            let t = s.w.time();
            // Down the slope it gains g(sin θ − μ cos θ), and at its rim μg cos θ/c.
            let slip = G * (sin(angle) - mu * cos(angle)) - mu * G * cos(angle) / c;
            let (v, slips) = speeds(&s, s.foot);
            close(v, G * (sin(angle) - mu * cos(angle)) * t, 1e-9);
            close(slips, slip * t, 1e-9);
            // ENE-5 gives the heat, half of which stays in the wheel.
            let heat = mu * 2.0 * G * cos(angle) * 0.5 * slip * t * t;
            for b in &books {
                close(b.heat(), heat / 2.0, 1e-3);
                holds(b, "ENE-1", 1e-6);
            }
        }
    }
}

#[test]
fn rot_5_catches_a_grip_that_is_too_weak() {
    let surface = Surface { bounce: 0.0, stick: 0.5, slide: 0.05 };
    let mut s = hill(1e-3, Solid::Disk { radius: RADIUS }, 0.5, surface, V3::ZERO);
    s.w.sabotage = Some(Sabotage::WeakGrip);
    s.w.run(200);
    let (v, slip) = speeds(&s, s.foot);
    assert!(slip > 0.1 * v);
}

// ---- ROT-1 and ROT-2 with contact ----------------------------------------

#[test]
fn rot_1_and_2_hold_about_moving_and_accelerating_anchors() {
    // Two shapes that rest on each other in space, held by a spring and turning.
    for seed in 0..12 {
        let mut r = Random::new(seed);
        let mut w = space(1e-3);
        let a = NewBody::new("a", r.range(1.0, 4.0), Solid::rectangle(1.0, 0.4)).omega(r.range(-1.0, 1.0));
        let a = w.add(a, World::START, V3::ZERO, r.flat(3.0));
        let b = NewBody::new("b", r.range(0.5, 2.0), Solid::Disk { radius: 0.3 }).omega(r.range(-4.0, 4.0));
        let b = w.add(b, a, v3(r.range(-0.2, 0.2), 0.55, 0.0), V3::ZERO);
        w.add_force(Force::Spring { a, b, k: 60.0, rest: 0.1 });
        w.add_force(Force::Contact { between: None, surface: Surface::rough(0.3, r.range(0.0, 0.6)) });
        w.settle();
        let mover = w.add_free("mover", a, V3::ZERO, r.flat(10.0));
        let all = w.everything();
        let views = [
            (all.clone(), Observer::at(World::START)),
            (all.clone(), Observer::at(mover)),
            (all, Observer::at(b)),
            (System::new([b]), Observer::at(a)),
            (System::new([a]), Observer::at(mover)),
        ];
        let books = keep_books(&mut w, 1000, &views);
        for b in &books {
            holds(b, "ROT-1", 1e-9);
        }
        holds(&books[0], "ROT-2", 1e-9);
        holds(&books[1], "ROT-2", 1e-9);
        fails_as_predicted(&books[4], "ROT-2", 1e-9);
    }
}

// ---- ROT-8 --------------------------------------------------------------

struct Ladder {
    w: World,
    ladder: Id,
    foot: Id,
}

/// A uniform ladder against a smooth wall, on a rough floor.
fn ladder(angle: f64, mu: f64, drift: V3) -> Ladder {
    let mut w = space(1e-3);
    let foot = w.add_free("foot", World::START, V3::ZERO, drift);
    let (long, thick) = (4.0, 0.1);
    let solid = Solid::rectangle(long, thick);
    // The lowest corner is on the floor, and the farthest right on the wall.
    let low = turn(v3(-long / 2.0, -thick / 2.0, 0.0), angle);
    let right = turn(v3(long / 2.0, -thick / 2.0, 0.0), angle);
    let body = NewBody::new("ladder", 10.0, solid).angle(angle);
    let ladder = w.add(body, foot, v3(-right.x, -low.y, 0.0), V3::ZERO);
    w.add_force(pull_down(foot));
    w.add_force(Force::Floor { anchor: foot, normal: V3::Y, surface: Surface::rough(0.0, mu) });
    w.add_force(Force::Floor { anchor: foot, normal: -V3::X, surface: Surface::smooth(0.0) });
    w.settle();
    Ladder { w, ladder, foot }
}

/// Total force, and total torque about a point given from the body's centre.
fn totals(w: &World, body: Id, about: V3) -> (V3, f64) {
    let all = w.forces_on(body);
    let force = all.iter().fold(V3::ZERO, |s, f| s + f.force);
    (force, all.iter().map(|f| cross_z(f.arm - about, f.force)).sum())
}

#[test]
fn rot_8_forces_and_torques_cancel_about_every_anchor() {
    let mut r = Random::new(9);
    for _ in 0..8 {
        let angle = r.range(0.6, 1.3);
        // It stands while the floor can give cos θ/(2 sin θ) of the weight.
        let mut s = ladder(angle, 0.55 * cos(angle) / sin(angle), r.flat(6.0));
        s.w.run(500);
        let weight = 10.0 * G;
        for _ in 0..20 {
            let (force, torque) = totals(&s.w, s.ladder, r.flat(50.0));
            assert!(force.length() < 1e-7 * weight, "{force}");
            assert!(torque.abs() < 1e-7 * weight * 50.0, "{torque}");
        }
        assert!(s.w.velocity(s.ladder).by(s.foot).value.length() < 1e-9);
        // About the foot, the wall's push balances the weight.
        let contacts = s.w.contacts();
        let [floor, wall] = contacts.as_slice() else { panic!("{contacts:?}") };
        let up = wall.arm.y - floor.arm.y;
        close(wall.press, weight * -floor.arm.x / up, 1e-7);
        close(floor.press, weight, 1e-7);
        close(floor.rub.abs(), wall.press, 1e-7);
    }
}

#[test]
fn rot_8_fails_by_mass_times_acceleration_when_the_ladder_slips() {
    let mut s = ladder(0.7, 0.3, v3(2.0, 1.0, 0.0));
    s.w.run(100);
    let look =
        |w: &World| (w.velocity(s.ladder).by(s.foot).value, w.angular_velocity(s.ladder).by(s.foot).value);
    let (v0, w0) = look(&s.w);
    s.w.step();
    let (v1, w1) = look(&s.w);
    let (force, torque) = totals(&s.w, s.ladder, V3::ZERO);
    let h = s.w.step_size();
    let (ma, ia) = ((v1 - v0) * (10.0 / h), s.w.inertia(s.ladder) * (w1 - w0) / h);
    assert!(force.length() > 1.0 && torque.abs() > 1.0);
    assert!((force - ma).length() < 1e-3 * force.length(), "{force} {ma}");
    assert!((torque - ia).abs() < 2e-2 * torque.abs(), "{torque} {ia}");
}

#[test]
fn rot_8_catches_a_floor_that_does_not_hold() {
    let mut s = ladder(1.0, 0.5, V3::ZERO);
    s.w.sabotage = Some(Sabotage::SoftGround);
    s.w.run(10);
    let (force, _) = totals(&s.w, s.ladder, V3::ZERO);
    assert!(force.length() > 1.0);
}
