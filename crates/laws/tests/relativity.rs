//! Stage 4: REL-3 to REL-11 and MAG-1.

use fs_bodies::{Books, Force, History, NewBody, Sabotage, Sight, Solid, World};
use fs_core::math::PI;
use fs_core::spacetime::{Event, gamma_of_speed};
use fs_core::{Id, Observer, Random, Spacetime, System, V3, v3};
use fs_laws::harness::{broken, close, converges, fails_as_predicted, holds, keep_books};

const C: f64 = 299_792_458.0;
const FAST: Spacetime = Spacetime::Minkowski { c: C };
const X: V3 = V3::X;
const Y: V3 = V3::Y;

fn record(w: &mut World, steps: u64) -> History {
    let mut h = History::new(1 << 20);
    h.record(w);
    for _ in 0..steps {
        w.step();
        h.record(w);
    }
    h
}

#[test]
fn rel_3_turning_and_accelerating_observers() {
    // Watch a free ball from a spinning disc that also hangs on a spring.
    let error = |steps: u64| {
        let mut w = World::new(Spacetime::Galilean, 0.5 / steps as f64);
        let disc = NewBody::new("disc", 50.0, Solid::Disk { radius: 3.0 }).omega(1.3);
        let disc = w.add(disc, World::START, v3(1.0, 0.0, 0.0), v3(0.2, 0.5, 0.0));
        let rim = w.add_marker("rim", disc, v3(3.0, 0.0, 0.0));
        let ball = w.add(NewBody::point("ball", 1.0), World::START, v3(-2.0, 1.0, 0.0), v3(1.5, 0.3, 0.0));
        // Pulling at the rim changes the spin as well.
        w.add_force(Force::Spring { a: rim, b: World::START, k: 60.0, rest: 0.0 });
        let by = Observer::turning_with(disc);
        let see = |w: &World| w.position(ball).by(by.clone()).value;
        w.run(steps / 2);
        let (before, mut rest) = (see(&w), w.clone());
        rest.run(1);
        let middle = see(&rest);
        let predicted = rest.acceleration(ball).by(by.clone()).value;
        let speed = rest.velocity(ball).by(by.clone()).value;
        rest.run(1);
        let (after, h) = (see(&rest), w.step_size());
        // The ball feels no force, yet it speeds up for this observer.
        assert!(rest.forces_on(ball).is_empty() && predicted.length() > 1.0);
        let slope = (after - before) / (2.0 * h);
        assert!((slope - speed).length() < 1e-2);
        ((after - middle * 2.0 + before) / (h * h) - predicted).length() / predicted.length()
    };
    converges(2, 1e-4, 200, error);
}

#[test]
fn rel_3_books_kept_on_a_turning_body() {
    // A spinning disc on a spring, a ball on another spring held from outside,
    // and drag between them. Every balance must still close.
    let errors = |steps: u64| {
        let mut w = World::new(Spacetime::Galilean, 1.0 / steps as f64);
        let disc = NewBody::new("disc", 5.0, Solid::Disk { radius: 2.0 }).omega(1.7).angle(0.4);
        let disc = w.add(disc, World::START, v3(1.0, 0.0, 0.0), v3(0.2, 0.5, 0.0));
        let rim = w.add_marker("rim", disc, v3(2.0, 0.0, 0.0));
        let ball = w.add(NewBody::point("ball", 1.0), World::START, v3(-2.0, 1.0, 0.0), v3(1.5, 0.3, 0.0));
        let hand = w.add_free("hand", World::START, v3(0.0, 3.0, 0.0), v3(0.4, 0.0, 0.0));
        w.add_force(Force::Spring { a: rim, b: World::START, k: 30.0, rest: 0.5 });
        w.add_force(Force::Spring { a: ball, b: hand, k: 9.0, rest: 1.0 });
        let medium = fs_bodies::Medium { anchor: disc };
        w.add_force(Force::Drag { on: ball, medium, law: fs_bodies::Drag::Linear { b: 0.4 } });
        let by = Observer::turning_with(disc);
        let views = [(w.everything(), by.clone()), (System::new([ball]), by.clone())];
        let start = w.kinetic_energy(ball).by(by.clone()).value;
        let books = keep_books(&mut w, steps, &views);
        // The running total is what the observer measures at the end.
        let end = w.kinetic_energy(ball).by(by).value;
        assert!((books[1].kinetic.get() - (end - start)).abs() < 1e-9);
        let mut out = vec![];
        for b in &books {
            for id in ["MOM-1", "ENE-1", "ROT-1"] {
                holds(b, id, 1e-2);
                out.push(fs_laws::harness::verdict(b, id, 1e-2).residual());
            }
            fails_as_predicted(b, "MOM-2", 1e-3);
        }
        out
    };
    for i in 0..6 {
        converges(2, 1e-2, 400, |n| errors(n)[i]);
    }
}

#[test]
fn rel_5_everyone_measures_the_same_speed_of_light() {
    let mut r = Random::new(4);
    let w = {
        let mut w = World::new(FAST, 1e-9);
        for i in 0..20 {
            let angle = r.range(0.0, 2.0 * PI);
            let p = fs_core::math::turn(X, angle) * 1e-20;
            w.add(NewBody::point(&format!("light {i}"), 0.0), World::START, V3::ZERO, p);
        }
        w
    };
    for _ in 0..20 {
        let mut w = w.clone();
        let v = r.flat(0.7 * C);
        let eye = w.add_free("eye", World::START, V3::ZERO, v);
        for id in w.body_ids() {
            close(w.velocity(id).by(eye).value.length(), C, 1e-13);
        }
    }
    // A Galilean observer would find something else.
    let naive = Spacetime::Galilean.relative_velocity(X * C, X * (0.5 * C));
    close(naive.x, 0.5 * C, 1e-15);
}

#[test]
fn rel_6_velocity_transformation() {
    let mut w = World::new(FAST, 1e-9);
    let eye = w.add_free("eye", World::START, V3::ZERO, X * (0.75 * C));
    let ship = w.add(NewBody::point("ship", 1.0), World::START, V3::ZERO, v3(-0.85 * C, 0.0, 0.0));
    let side = w.add(NewBody::point("side", 1.0), World::START, V3::ZERO, v3(0.0, 0.9 * C, 0.0));
    close(w.velocity(ship).by(eye).value.x, (-0.85 - 0.75) * C / (1.0 + 0.85 * 0.75), 1e-14);
    let u = w.velocity(side).by(eye).value;
    close(u.x, -0.75 * C, 1e-14);
    close(u.y, 0.9 * C * (1.0f64 - 0.75 * 0.75).sqrt(), 1e-14);
    // Going there and back changes nothing.
    let mut r = Random::new(1);
    for _ in 0..200 {
        let (u, v) = (r.flat(0.7 * C), r.flat(0.7 * C));
        let back = FAST.relative_velocity(FAST.relative_velocity(u, v), -v);
        assert!((back - u).length() < 1e-9 * C);
    }
}

/// Round particles that meet head-on or at an angle.
fn crash(bounce: f64) -> World {
    let mut w = World::new(FAST, 1e-10);
    let ball = |n: &str, m| NewBody::new(n, m, Solid::Sphere { radius: 0.05 });
    w.add(ball("a", 1.0), World::START, v3(-1.0, 0.02, 0.0), X * (0.8 * C));
    w.add(ball("b", 3.0), World::START, v3(1.0, 0.0, 0.0), X * (-0.5 * C));
    w.add(ball("c", 2.0), World::START, v3(0.0, -1.5, 0.0), Y * (0.6 * C));
    w.add_force(Force::Collisions { bounce });
    w
}

#[test]
fn rel_7_energy_and_momentum_are_conserved_together() {
    for bounce in [1.0, 0.5, 0.0] {
        let mut w = crash(bounce);
        let eye = w.add_free("eye", World::START, V3::ZERO, v3(0.3 * C, -0.6 * C, 0.0));
        let rest: f64 = w.body_ids().map(|i| w.mass(i)).sum();
        let views = [(w.everything(), Observer::at(World::START)), (w.everything(), Observer::at(eye))];
        let books = keep_books(&mut w, 200, &views);
        for b in &books {
            holds(b, "MOM-2", 1e-12);
            holds(b, "ENE-2", 1e-12);
        }
        let after: f64 = w.body_ids().map(|i| w.mass(i)).sum();
        for id in w.body_ids() {
            assert!(w.velocity(id).by(eye).value.length() < C);
            // E² = p²c² + m²c⁴
            let (p, k) = (w.momentum(id).by(eye).value.length(), w.kinetic_energy(id).by(eye).value);
            let e = k + w.mass(id) * C * C;
            close(e * e, p * p * C * C + w.mass(id) * w.mass(id) * C * C * C * C, 1e-13);
        }
        if bounce == 1.0 {
            assert_eq!(after, rest);
        } else {
            // Rest mass alone is not conserved: it is made from motion.
            assert!(after > 1.05 * rest);
            close((after - rest) * C * C, books[0].heat(), 1e-12);
            fails_as_predicted(&books[0], "ENE-3", 1e-12);
        }
    }
}

#[test]
fn con_1_would_break_the_speed_limit() {
    // The everyday bounce rule, used at 0.8c against −0.5c, sends the light
    // particle back faster than light.
    let (m1, m2, u1, u2) = (1.0f64, 3.0, 0.8, -0.5);
    let impulse = 2.0 * m1 * m2 / (m1 + m2) * (u1 - u2);
    assert!((u1 - impulse / m1).abs() > 1.0);
}

#[test]
fn rel_8_what_all_observers_share() {
    let mut r = Random::new(12);
    for _ in 0..200 {
        let v = r.flat(0.7 * C);
        let a = Event { t: r.range(-1.0, 1.0), r: r.flat(C) };
        let b = FAST.change_observer(a, v);
        let interval = |e: Event| e.r.length_squared() - (C * e.t) * (C * e.t);
        let size = a.r.length_squared() + b.r.length_squared();
        assert!((interval(a) - interval(b)).abs() < 1e-12 * size);

        let (e, m) = (v3(r.range(-1e6, 1e6), r.range(-1e6, 1e6), r.range(-1e6, 1e6)), v3(0.01, -0.02, 0.03));
        let (e2, m2) = FAST.relative_fields(e, m, v);
        let one = |e: V3, b: V3| e.dot(b);
        let two = |e: V3, b: V3| e.length_squared() - C * C * b.length_squared();
        let size = e2.length() * m2.length() + e.length() * m.length();
        assert!((one(e, m) - one(e2, m2)).abs() < 1e-11 * size);
        assert!(
            (two(e, m) - two(e2, m2)).abs() < 1e-11 * (C * C * m2.length_squared() + e2.length_squared())
        );
    }
}

#[test]
fn rel_9_moving_clocks_run_slow_and_the_twin_comes_back_younger() {
    let v = 0.6 * C;
    let mut w = World::new(FAST, 1e-3);
    let home = w.add(NewBody::point("home", 1.0), World::START, V3::ZERO, V3::ZERO);
    let twin = w.add(NewBody::point("twin", 1.0), World::START, V3::ZERO, X * v);
    // A distant wall turns the traveller around at once.
    let far = w.add_free("far", World::START, X * v, V3::ZERO);
    w.add_force(Force::Wall { anchor: far, normal: -X, half: 1.0, bounce: 1.0 });
    let history = record(&mut w, 2000);
    assert!(w.relative(home, twin).0.length() < 1.0);
    close(w.proper_time(home), 2.0, 1e-12);
    close(w.proper_time(twin), 2.0 * 0.8, 1e-12);
    // Half way out, each finds the other's clock slow. Both are right.
    let of_twin = history.glimpse(FAST, twin, home, 0.5, Sight::Now).unwrap();
    close(of_twin.proper / 0.5, 0.8, 1e-9);
    let of_home = history.glimpse(FAST, home, twin, 0.5, Sight::Now).unwrap();
    close(of_home.proper / (0.5 * 0.8), 0.8, 1e-9);
}

#[test]
fn rel_9_an_accelerated_clock_adds_up_its_path() {
    // Constant force F: τ = (mc/F) asinh(Ft/mc).
    let error = |steps: u64| {
        let mut w = World::new(FAST, 3.0 / steps as f64);
        let probe = w.add(NewBody::point("probe", 2.0).charge(1.0), World::START, V3::ZERO, V3::ZERO);
        let e = X * (2.0 * C);
        w.add_force(Force::Field { anchor: World::START, e, b: V3::ZERO });
        w.run(steps);
        let exact = fs_core::math::ln(3.0 + 10.0f64.sqrt());
        let distance = C * (10.0f64.sqrt() - 1.0);
        close(w.relative(probe, World::START).0.x, distance, 1e-3);
        w.proper_time(probe) / exact - 1.0
    };
    converges(2, 1e-4, 100, error);
}

#[test]
fn rel_10_moving_rods_are_short_and_simultaneity_is_relative() {
    let mut w = World::new(FAST, 1e-9);
    let v = 0.8 * C;
    let (back, front) = (
        w.add(NewBody::point("back", 1.0), World::START, V3::ZERO, X * v),
        w.add(NewBody::point("front", 1.0), World::START, X * 6.0, X * v),
    );
    let post = w.add(NewBody::point("post", 1.0), World::START, X * 10.0, V3::ZERO);
    let history = record(&mut w, 100);
    // Six metres for the road is ten metres for a rider.
    let t = 3e-8;
    let g = history.glimpse(FAST, front, back, t, Sight::Now).unwrap();
    close(g.position.x, 10.0, 1e-9);
    // The rider finds the ten metres of road to the post, less what has been
    // covered, contracted in turn.
    let g = history.glimpse(FAST, post, back, t, Sight::Now).unwrap();
    close(g.position.x, (10.0 - v * t) * 0.6, 1e-9);
    // The rider's "now" at the front is not the road's.
    let lag = history.glimpse(FAST, front, back, t, Sight::Now).unwrap().lag;
    close(lag, 10.0 / 0.6 * v / (C * C), 1e-9);
}

#[test]
fn what_is_seen_is_older_than_what_is() {
    let mut w = World::new(FAST, 1e-8);
    let eye = w.add_free("eye", World::START, V3::ZERO, V3::ZERO);
    let ship = w.add(NewBody::point("ship", 1.0), World::START, X * 30.0, X * (0.6 * C));
    let history = record(&mut w, 100);
    // Sent at t₁ from x₁ = 30 + 0.6ct₁, arriving at t = t₁ + x₁/c.
    let t = 5e-7;
    let sent = (t - 30.0 / C) / 1.6;
    let g = history.glimpse(FAST, ship, eye, t, Sight::Seen).unwrap();
    close(g.position.x, 30.0 + 0.6 * C * sent, 1e-9);
    // Its clock seems to run at the Doppler rate √((1−β)/(1+β)) = ½.
    let later = history.glimpse(FAST, ship, eye, 2.0 * t, Sight::Seen).unwrap();
    close((later.proper - g.proper) / t, 0.5, 1e-9);
}

#[test]
fn rel_11_slow_scenes_agree_with_newton() {
    let run = |spacetime: Spacetime, speed: f64| {
        let mut w = World::new(spacetime, 1.0 / speed);
        let ball = w.add(NewBody::point("ball", 1.0).charge(1.0), World::START, V3::ZERO, X * speed);
        // A field that turns it once in the time it takes to go 100 m.
        let b = v3(0.0, 0.0, speed / 16.0);
        w.add_force(Force::Field { anchor: World::START, e: V3::ZERO, b });
        w.run(80);
        w.relative(ball, World::START).0
    };
    let gap = |share: f64| (run(FAST, share * C) - run(Spacetime::Galilean, share * C)).length();
    // Ten times slower, a hundred times closer.
    let ratio = gap(0.02) / gap(0.002);
    assert!((ratio - 100.0).abs() < 2.0, "{ratio}");
    assert!(gap(1e-6) < 1e-9);
}

#[test]
fn mag_1_magnetic_force_does_no_work() {
    for (spacetime, speed) in [(Spacetime::Galilean, 5.0), (FAST, 0.9 * C)] {
        let mut w = World::new(spacetime, 0.02 / speed);
        let ball = w.add(NewBody::point("ball", 1.0).charge(2.0), World::START, V3::ZERO, X * speed);
        let field = Force::Field { anchor: World::START, e: V3::ZERO, b: v3(0.0, 0.0, speed) };
        w.add_force(field);
        let eye = w.add_free("eye", World::START, V3::ZERO, Y * (0.3 * speed));
        let start = w.kinetic_energy(ball).by(World::START).value;
        let one = System::new([ball]);
        let books = keep_books(&mut w, 5000, &[(one.clone(), World::START.into()), (one, eye.into())]);
        close(w.kinetic_energy(ball).by(World::START).value, start, 1e-12);
        // The moving observer also finds an electric field, which does work.
        assert!(books[1].work().abs().max(books[1].potential().abs()) > 0.01 * start);
        holds(&books[1], "MOM-1", 1e-6);
        holds(&books[1], "ENE-1", 1e-3);
    }
}

#[test]
fn mag_1_catches_a_force_that_does_work() {
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let ball = w.add(NewBody::point("ball", 1.0).charge(2.0), World::START, V3::ZERO, X * 5.0);
    w.add_force(Force::Field { anchor: World::START, e: V3::ZERO, b: v3(0.0, 0.0, 5.0) });
    w.sabotage = Some(Sabotage::MagneticWork);
    let start = w.kinetic_energy(ball).by(World::START).value;
    w.run(5000);
    assert!((w.kinetic_energy(ball).by(World::START).value / start - 1.0).abs() > 1e-3);
}

#[test]
fn circular_orbit_in_a_field_has_the_relativistic_radius() {
    let error = |steps: u64| {
        let u = 0.8 * C;
        let (m, q, b) = (2.0, 1.5, 4.0);
        let radius = gamma_of_speed(X * u, C) * m * u / (q * b);
        let round = 2.0 * PI * radius / u;
        let mut w = World::new(FAST, round / steps as f64);
        let ball = w.add(NewBody::point("ball", m).charge(q), World::START, V3::ZERO, X * u);
        w.add_force(Force::Field { anchor: World::START, e: V3::ZERO, b: v3(0.0, 0.0, b) });
        w.run(steps / 2);
        // Half way round it is one diameter away, on the clockwise side.
        w.relative(ball, World::START).0.y / (-2.0 * radius) - 1.0
    };
    converges(2, 1e-3, 100, error);
}

#[test]
fn a_one_sided_collision_is_caught() {
    let mut w = crash(1.0);
    w.sabotage = Some(Sabotage::Nudge);
    let mut b = Books::open(&w, w.everything(), World::START);
    w.run_with(200, &mut [&mut b]);
    broken(&b, "MOM-2", 1e-12);
}

#[test]
fn light_clock_ticks_slowly_for_whoever_it_passes() {
    // Light between two mirrors one metre apart, all moving at 0.6c.
    let v = 0.6 * C;
    let mut w = World::new(FAST, 1e-10);
    let clock = w.add_free("clock", World::START, V3::ZERO, X * v);
    let top = w.add_free("top", World::START, Y, X * v);
    w.add_force(Force::Wall { anchor: clock, normal: Y, half: 1.0, bounce: 1.0 });
    w.add_force(Force::Wall { anchor: top, normal: -Y, half: 1.0, bounce: 1.0 });
    // Straight up for the clock, slanted for the road.
    let light = w.add(NewBody::point("light", 0.0), clock, V3::ZERO, v3(0.6, 0.8, 0.0) * 1e-20);
    let mut ticks: Vec<f64> = vec![];
    let up = |w: &World, l: Id| w.velocity(l).by(World::START).value.y > 0.0;
    let mut was = up(&w, light);
    for _ in 0..2000 {
        let y = w.relative(light, clock).0.y;
        w.step();
        if up(&w, light) != was {
            was = !was;
            let gap = if was { y } else { 1.0 - y };
            ticks.push(w.time() - w.step_size() + gap / (0.8 * C));
        }
        assert!(w.relative(light, clock).0.x.abs() < 1e-9);
    }
    // One metre at c, stretched by γ = 1.25.
    for t in ticks.windows(2) {
        close(t[1] - t[0], 1.25 / C, 1e-9);
    }
    assert!(ticks.len() > 40);
}

#[test]
fn rot_1_fast_balls_that_meet_off_centre() {
    let mut met = 0;
    for seed in 0..30 {
        let mut r = Random::new(seed);
        let mut w = World::new(FAST, 1e-11);
        let mut add = |w: &mut World, name: &str, x: f64, u: f64| {
            let ball = NewBody::new(name, r.range(0.5, 4.0), Solid::Sphere { radius: r.range(0.2, 0.5) });
            let at = v3(x, r.range(-0.2, 0.2), 0.0);
            w.add(ball, World::START, at, v3(u, r.range(-0.1, 0.1), 0.0) * C)
        };
        add(&mut w, "a", -2.0, 0.8);
        add(&mut w, "b", 0.0, 0.0);
        add(&mut w, "c", 2.0, -0.6);
        if seed % 3 == 0 {
            let light = NewBody::point("light", 0.0);
            w.add(light, World::START, v3(-4.0, 0.05, 0.0), v3(1.0, 0.0, 0.0) * C);
        }
        let passing = w.add_free("passing", World::START, v3(0.0, 5.0, 0.0), v3(0.3, 0.4, 0.0) * C);
        w.add_force(Force::Collisions { bounce: [1.0, 0.4][(seed % 2) as usize] });
        for by in [World::START, passing] {
            let mut w = w.clone();
            let view = [(w.everything(), Observer::at(by))];
            let books = &keep_books(&mut w, 2500, &view)[0];
            for v in fs_laws::check(books, 1e-3) {
                assert_ne!(v.state(), fs_laws::State::Broken, "{seed} from {by:?}: {v:?}");
            }
            if by == World::START {
                holds(books, "ROT-2", 0.0);
            } else {
                met += u32::from(books.angular_across.get().abs() > 1e-3 * C);
            }
        }
    }
    // Balls have a size, and a push that crosses it at one moment does so for
    // one observer only.
    assert!(met > 20, "{met}");
}
