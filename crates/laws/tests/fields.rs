//! Stage 9: ELE-1 to ELE-6 and MAG-1 to MAG-4, on charges, currents and metal.
//! Maxwell's equations on a grid are tested in light.rs.

use fs_core::math::{PI, TAU, cos, ln, sin};
use fs_core::{Id, Random, V3, v3};
use fs_fields::{Battery, Kind, Lab, Loop, Mesh, NewThing, Rule, Sabotage, Shape, quadrature};
use fs_laws::harness::{close, converges};
use fs_laws::{Probe, State, Verdict, check_fields};

const C: f64 = 299_792_458.0;
const X: V3 = V3::X;
const Y: V3 = V3::Y;
const Z: V3 = V3::Z;

fn anywhere(r: &mut Random, size: f64) -> V3 {
    let mut one = || r.range(-size, size);
    v3(one(), one(), one())
}

fn direction(r: &mut Random) -> V3 {
    loop {
        let v = anywhere(r, 1.0);
        if v.length() > 0.1 && v.length() < 1.0 {
            return v.normalize();
        }
    }
}

fn find(all: &[Verdict], id: &str) -> Option<Verdict> {
    all.iter().find(|v| v.law.id == id).cloned()
}

#[track_caller]
fn is(all: &[Verdict], id: &str, state: State) {
    let v = find(all, id).unwrap_or_else(|| panic!("{id} was not checked"));
    assert_eq!(v.state(), state, "{id}: {v:?}");
    if state == State::FailsAsPredicted {
        assert!(v.failure() > 10.0 * v.tolerance, "{id} barely fails: {v:?}");
    }
}

fn ball(name: &str, charge: f64) -> NewThing {
    NewThing::charge(name, charge, 0.05)
}

fn magnet(name: &str) -> NewThing {
    NewThing::new(name, Kind::Magnet { radius: 0.05, half: 0.1, current: 2e5 })
}

fn coil(name: &str, ohms: f64) -> NewThing {
    let battery = Battery::default();
    NewThing::new(name, Kind::Circuit { radius: 0.1, half: 0.02, turns: 200.0, ohms, battery, linked: 0.0 })
}

/// Everything there is a shape for, thrown about. Nothing near the origin.
fn clutter(seed: u64, fast: bool, moving: bool) -> Lab {
    let mut r = Random::new(seed);
    let mut lab = if fast { Lab::fast(1e-9) } else { Lab::new(1e-3) };
    let top = if fast { 0.5 * C } else { 30.0 };
    let q = 1e-9;
    let kinds = [
        Kind::Charged { shape: Shape::Ball { radius: 0.1 }, charge: q },
        Kind::Charged { shape: Shape::Shell { radius: 0.3 }, charge: -2.0 * q },
        Kind::Charged { shape: Shape::Ring { radius: 0.4 }, charge: 3.0 * q },
        Kind::Charged { shape: Shape::Rod { half: 0.5 }, charge: -q },
        Kind::Charged { shape: Shape::Line, charge: q },
        Kind::Wire { current: 3.0 },
        Kind::Magnet { radius: 0.2, half: 0.3, current: 1000.0 },
        Kind::Coil { radius: 0.4, half: 0.1, turns: 50.0, current: -4.0 },
    ];
    for (i, kind) in kinds.into_iter().enumerate() {
        let away = direction(&mut r) * r.range(2.5, 4.0);
        let axis = direction(&mut r);
        // A line must pass well clear of the middle.
        let at = if matches!(kind, Kind::Wire { .. })
            || matches!(kind, Kind::Charged { shape: Shape::Line, .. })
        {
            axis.cross(away).normalize() * 3.0
        } else {
            away
        };
        let u = if moving { anywhere(&mut r, top) } else { V3::ZERO };
        lab.add(NewThing::new(&format!("{i}"), kind).at(at).axis(axis).moving(u));
    }
    lab
}

const PROBE: Probe = Loop { centre: V3::ZERO, normal: Z, radius: 1.0 };

#[test]
fn ele_1_everyone_counts_the_same_charge() {
    // Inside the sphere: a moving ball. Gauss's law counts its charge for
    // observers up to 0.9c.
    let mut lab = Lab::fast(1e-10);
    let q = 3e-9;
    let b = lab.add(ball("ball", q).moving(v3(0.4, 0.3, 0.1) * C));
    let mut r = Random::new(1);
    for i in 0..10 {
        let eye = lab.add(NewThing::new(&format!("eye {i}"), Kind::Mark).moving(anywhere(&mut r, 0.52) * C));
        let flux = lab.eye(eye).electric_flux(lab.eye(eye).position(b), 1.0, 96);
        close(flux.value * lab.nature().epsilon, q, 1e-9);
    }
}

#[test]
fn ele_1_charge_goes_where_the_current_brings_it() {
    let mut lab = Lab::new(1e-3);
    let gap = Kind::Gap { half: 0.5, current: 2e-6, charge: 0.0 };
    let wire = lab.add(NewThing::new("wire", gap).axis(X));
    lab.run(1000);
    let end = lab.eye(wire).axis(wire) * 0.5;
    let eye = lab.eye(wire);
    // Around one end only, off the wire's own path through the surface.
    let flux = eye.electric_flux(end, 0.2, 64);
    close(flux.value * lab.nature().epsilon, 2e-6, 1e-9);
    close(eye.charge_inside(end, 0.2).unwrap(), 2e-6, 1e-12);
    close(eye.charge_inside(-end, 0.2).unwrap(), -2e-6, 1e-12);
    assert!(eye.charge_inside(V3::ZERO, 2.0).unwrap().abs() < 1e-20);
}

#[test]
fn ele_1_metal_that_is_cut_off_keeps_its_charge() {
    let mut lab = Lab::new(1e-3);
    lab.add(NewThing::new("metal", Kind::Metal { mesh: Mesh::ball(0.3, 3), rule: Rule::Charge(2e-9) }));
    lab.add(ball("ball", 5e-9).at(v3(0.8, 0.0, 0.2)).moving(Y));
    lab.run(200);
    is(&check_fields(&lab, Lab::START, None, 1e-3), "ELE-1", State::Holds);
}

#[test]
fn ele_2_coulomb() {
    // How fast two loose charges start to move.
    let (q1, q2, d) = (3e-6, -2e-6, 0.7);
    let h = 1e-6;
    let mut lab = Lab::new(h);
    let a = lab.add(ball("a", q1).at(v3(-d, 0.0, 0.0)).free(2.0));
    let b = lab.add(ball("b", q2).free(5.0));
    lab.step();
    let k = lab.nature().k();
    let f = k * q1 * -q2 / (d * d);
    let eye = lab.eye(Lab::START);
    close(eye.velocity(a).x * 2.0 / h, f, 1e-9);
    close(-eye.velocity(b).x * 5.0 / h, f, 1e-9);
    close(k, 8.987_55e9, 1e-5);
}

#[test]
fn ele_2_fails_for_moving_charges_by_the_predicted_amount() {
    for beta in [0.1, 0.6, 0.95] {
        let mut lab = Lab::fast(1e-10);
        lab.add(ball("ball", 1e-9).moving(X * (beta * C)));
        let rest = lab.nature().k() * 1e-9;
        let g2 = 1.0 / (1.0 - beta * beta);
        let eye = lab.eye(Lab::START);
        // Weaker ahead of it and stronger to its side.
        close(eye.field(X).e.x, rest / g2, 1e-12);
        close(eye.field(Y).e.y, rest * g2.sqrt(), 1e-12);
        // Eq. 29.1 for a moving charge, exact in this direction.
        close(eye.field(Y).b.z, beta / C * rest * g2.sqrt(), 1e-12);
        assert!((eye.field(X).e.x / rest - 1.0).abs() > 0.9 * beta * beta);
    }
}

#[test]
fn ele_3_and_mag_2_through_any_sphere() {
    let mut checked = 0;
    for seed in 0..12 {
        for fast in [false, true] {
            let mut lab = clutter(seed, fast, true);
            let mut r = Random::new(100 + seed);
            let top = if fast { 0.4 * C } else { 20.0 };
            let eye = lab.add(NewThing::new("eye", Kind::Mark).moving(anywhere(&mut r, top)));
            lab.add(ball("inside", 2e-9).at(anywhere(&mut r, 0.3)).moving(anywhere(&mut r, top)));
            for by in [Lab::START, eye] {
                let all = check_fields(&lab, by, Some(&PROBE), 1e-3);
                for id in ["ELE-3", "MAG-2"] {
                    if let Some(v) = find(&all, id) {
                        assert_eq!(v.state(), State::Holds, "{seed} {fast}: {v:?}");
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(checked > 80, "{checked}");
}

#[test]
fn ele_3_catches_a_wrong_power() {
    // The flux of 1/r² does not depend on the sphere. That of 1/r^2.1 does.
    let through = |power: f64, radius: f64| -> f64 {
        let from = v3(0.2, 0.1, -0.3);
        let part = |(d, w): (V3, f64)| {
            let away = d * radius - from;
            away.normalize().dot(d) * w * radius * radius / fs_core::math::pow(away.length(), power)
        };
        quadrature::sphere(40).into_iter().map(part).sum()
    };
    close(through(2.0, 1.0), through(2.0, 3.0), 1e-12);
    assert!((through(2.1, 1.0) / through(2.1, 3.0) - 1.0).abs() > 0.05);
}

#[test]
fn ele_3_results_of_the_book() {
    let mut lab = Lab::new(1e-3);
    let line = Kind::Charged { shape: Shape::Line, charge: 4e-9 };
    lab.add(NewThing::new("line", line));
    let k = lab.nature().k();
    // Eq. 23.8, a line without end.
    close(lab.eye(Lab::START).field(v3(0.0, 0.3, 5.0)).e.y, 2.0 * k * 4e-9 / 0.3, 1e-14);
    // Eq. 24.23, on the axis of a ring.
    let mut lab = Lab::new(1e-3);
    lab.add(NewThing::new("ring", Kind::Charged { shape: Shape::Ring { radius: 0.4 }, charge: 1e-9 }));
    let cube = |x: f64| x * x * x;
    close(lab.eye(Lab::START).field(Z * 0.3).e.z, k * 1e-9 * 0.3 / cube(0.5), 1e-13);
}

#[test]
fn ele_4_and_mag_3_and_mag_4_around_any_loop() {
    let (mut steady, mut changing) = (0, 0);
    for seed in 0..10 {
        for (fast, moving) in [(false, false), (false, true), (true, true)] {
            let mut lab = clutter(seed, fast, moving);
            let mut r = Random::new(200 + seed);
            let top = if fast { 0.3 * C } else { 20.0 };
            let u = if moving { anywhere(&mut r, top) } else { V3::ZERO };
            let eye = lab.add(NewThing::new("eye", Kind::Mark).moving(u));
            let probe = Loop { normal: direction(&mut r), ..PROBE };
            for by in [Lab::START, eye] {
                for v in check_fields(&lab, by, Some(&probe), 1e-3) {
                    match v.state() {
                        State::Broken => panic!("{seed} {fast}: {v:?}"),
                        State::Holds if v.law.id == "ELE-4" => steady += 1,
                        State::FailsAsPredicted if v.law.id == "ELE-4" => changing += 1,
                        _ => {}
                    }
                }
            }
        }
    }
    assert!(steady >= 20 && changing > 20, "{steady} {changing}");
}

#[test]
fn ele_5_no_field_inside_metal() {
    for shape in [|n| Mesh::ball(0.5, n), |n| Mesh::cuboid(V3::ONE, n)] {
        let worst = |n: usize| {
            let mut lab = Lab::new(1e-3);
            let q = 1e-8;
            lab.add(ball("ball", q).at(v3(1.2, 0.3, 0.4)));
            let metal =
                lab.add(NewThing::new("metal", Kind::Metal { mesh: shape(n), rule: Rule::Volts(0.0) }));
            let alone = lab.nature().k() * q / v3(1.2, 0.3, 0.4).length_squared();
            is(&check_fields(&lab, Lab::START, None, 1e-3), "ELE-5", State::Holds);
            let eye = lab.eye(Lab::START);
            let mut r = Random::new(3);
            let e = (0..20).map(|_| eye.field(anywhere(&mut r, 0.15)).e.length()).fold(0.0, f64::max);
            // Take the ball away before the charge on the metal has moved, and
            // what is left inside is minus the field the ball had there.
            let frozen = eye.without(Id(1)).field(V3::ZERO).e;
            close(frozen.length(), alone, 0.02);
            assert!(lab.charge(metal) < 0.0);
            e / alone
        };
        let (rough, fine) = (worst(3), worst(6));
        assert!(fine < 0.012 && fine < rough / 2.0, "{rough} {fine}");
    }
}

#[test]
fn ele_5_a_ball_near_a_sphere_has_the_image_charge() {
    // A grounded sphere of radius a, a charge q at d: it draws −qa/d.
    let error = |n: usize| {
        let mut lab = Lab::new(1e-3);
        let sphere = Kind::Metal { mesh: Mesh::ball(0.5, n), rule: Rule::Volts(0.0) };
        let metal = lab.add(NewThing::new("sphere", sphere));
        lab.add(ball("ball", 1e-8).at(Z * 1.5));
        (lab.charge(metal) / (-1e-8 * 0.5 / 1.5) - 1.0).abs()
    };
    let (rough, fine) = (error(3), error(6));
    assert!(rough / fine > 3.0 && fine < 0.01, "{rough} {fine}");
}

fn plates(gap: f64, rings: usize) -> Lab {
    let mut lab = Lab::new(1e-3);
    for (name, side, volts) in [("low", -0.5, -50.0), ("high", 0.5, 50.0)] {
        let plate = Kind::Metal { mesh: Mesh::plate(1.0, rings), rule: Rule::Volts(volts) };
        lab.add(NewThing::new(name, plate).at(Z * (side * gap)));
    }
    lab
}

#[test]
fn ele_6_capacitor() {
    let lab = plates(0.1, 9);
    is(&check_fields(&lab, Lab::START, None, 1e-3), "ELE-6", State::Holds);
    // Kirchhoff's edge is itself a limit, so this one is judged more loosely.
    let wide = find(&check_fields(&plates(0.8, 9), Lab::START, None, 1e-3), "ELE-6").unwrap();
    assert_eq!(wide.state(), State::FailsAsPredicted);
    assert!(wide.failure() > 2.0 * wide.tolerance);
    // ½CV² with the C it has: Kirchhoff's formula for round plates.
    let c = lab.charge(Id(2)) / 100.0;
    let ideal = lab.nature().epsilon * PI / 0.1;
    let edge = 0.1 / PI * (ln(16.0 * PI / 0.1) - 1.0);
    close(c / ideal, 1.0 + edge, 0.02);
    close(lab.stored_energy(), 0.5 * c * 1e4, 1e-9);
    // Halfway between, far from the edges, the field is V/d.
    close(lab.eye(Lab::START).field(V3::ZERO).e.length(), 1000.0, 1e-3);
}

#[test]
fn ele_6_the_energy_is_in_the_field() {
    // A charged sphere inside a grounded one.
    let mut lab = Lab::new(1e-3);
    let (a, b) = (0.5, 1.0);
    for (name, radius, volts) in [("inner", a, 100.0), ("outer", b, 0.0)] {
        let mesh = Mesh::ball(radius, 5);
        lab.add(NewThing::new(name, Kind::Metal { mesh, rule: Rule::Volts(volts) }));
    }
    let eye = lab.eye(Lab::START);
    let mut sum = 0.0;
    for (x, w) in quadrature::gauss(8) {
        let r = a + 0.02 + (b - a - 0.04) * (x + 1.0) / 2.0;
        for (d, solid) in quadrature::sphere(8) {
            sum += 0.5 * w * (b - a - 0.04) * r * r * solid * eye.field(d * r).e.length_squared();
        }
    }
    // The thin layers next to the metal, where flat pieces show, by Eq. 25.6.
    let c = 1.0 / (lab.nature().k() * (1.0 / a - 1.0 / b));
    let part = (1.0 / (a + 0.02) - 1.0 / (b - 0.02)) / (1.0 / a - 1.0 / b);
    close(0.5 * lab.nature().epsilon * sum / part, 0.5 * c * 1e4, 0.02);
    close(lab.stored_energy(), 0.5 * c * 1e4, 0.02);
}

#[test]
fn mag_1_in_an_uneven_field() {
    // A charge between two coils: a magnetic bottle.
    let mut lab = Lab::new(2e-9);
    for (name, z) in [("left", -0.5), ("right", 0.5)] {
        let coil = Kind::Coil { radius: 0.3, half: 0.05, turns: 100.0, current: 1000.0 };
        lab.add(NewThing::new(name, coil).at(Z * z));
    }
    let u = v3(1e5, 0.0, 6e4);
    let ion = lab.add(NewThing::charge("ion", 1.6e-19, 1e-3).free(1.67e-27).at(v3(0.02, 0.0, 0.0)).moving(u));
    let by = lab.add(NewThing::new("eye", Kind::Mark).moving(v3(0.0, 2e4, 3e4)));
    let mut turned = false;
    for _ in 0..200 {
        lab.run(100);
        let z = lab.eye(Lab::START).position(ion).z;
        assert!(z.abs() < 0.5, "the ion got out: {z}");
        turned |= lab.eye(Lab::START).velocity(ion).z < 0.0;
    }
    assert!(turned);
    close(lab.eye(Lab::START).velocity(ion).length(), u.length(), 1e-11);
    is(&check_fields(&lab, Lab::START, None, 1e-3), "MAG-1", State::Holds);
    let all = check_fields(&lab, by, None, 1e-3);
    is(&all, "MAG-1", State::FailsAsPredicted);
}

#[test]
fn mag_3_needs_the_last_term_where_a_wire_ends() {
    let mut lab = Lab::new(1e-3);
    let wire = Kind::Gap { half: 0.5, current: 3.0, charge: 0.0 };
    lab.add(NewThing::new("wire", wire));
    // Around the wire, and beyond its end where no current crosses the disc.
    for (z, crosses) in [(0.1, true), (0.8, false)] {
        let l = Loop { centre: Z * z, normal: Z, radius: 0.3 };
        let eye = lab.eye(Lab::START);
        let current = eye.current_through(&l);
        assert_eq!(current, if crosses { 3.0 } else { 0.0 });
        let round = eye.magnetic_round(&l, 32).value;
        // Without the last term it is off by the part that charges the ends.
        let mu = lab.nature().mu();
        assert!((round / mu - current).abs() > 0.1);
        is(&check_fields(&lab, Lab::START, Some(&l), 1e-3), "MAG-3", State::Holds);
    }
}

#[test]
fn mag_3_results_of_the_book() {
    let mut lab = Lab::new(1e-3);
    let wire = lab.add(NewThing::new("wire", Kind::Wire { current: 5.0 }));
    // Eq. 29.14
    close(lab.eye(wire).field(X * 0.2).b.y, lab.nature().mu() * 5.0 / (TAU * 0.2), 1e-14);
    // Eq. 29.17, deep inside a long coil.
    let long = Kind::Coil { radius: 0.01, half: 1.0, turns: 1000.0, current: 2.0 };
    let coil = lab.add(NewThing::new("coil", long).at(X * 100.0));
    close(lab.eye(coil).field(V3::ZERO).b.z, lab.nature().mu() * 500.0 * 2.0, 1e-4);
    // A loop halfway into a coil's winding counts only the turns it holds.
    let half = Loop { centre: X * 0.01 + Z * 1.0, normal: Y, radius: 0.005 };
    let turns = lab.eye(coil).current_through(&half) / 2.0;
    assert!((turns.abs() - 2.5).abs() < 0.1, "{turns}");
}

#[test]
fn mag_4_the_same_current_whichever_moves() {
    // REL-2: magnet towards coil, coil towards magnet, and both.
    let run = |magnet_moves: f64| {
        let mut lab = Lab::new(1e-4);
        lab.add(magnet("magnet").at(Z * -0.5).moving(Z * (2.0 * magnet_moves)));
        let c = lab.add(coil("coil", 3.0).moving(Z * (2.0 * (magnet_moves - 1.0))));
        lab.run(2500);
        lab.current(c)
    };
    let first = run(1.0);
    assert!(first.abs() > 1e-3);
    close(run(0.0), first, 1e-9);
    close(run(0.3), first, 1e-9);
}

#[test]
fn mag_4_two_routes_to_the_emf() {
    // The change of flux drives the current. ∮(E + u × B)·ds gives its rate.
    let error = |steps: u64| {
        let h = 0.1 / steps as f64;
        let mut lab = Lab::new(h);
        lab.add(magnet("magnet").at(Z * -0.2).axis(v3(0.3, 0.0, 1.0)).moving(v3(0.1, 0.2, 2.0)));
        let c = lab.add(coil("coil", 3.0).spinning(X * 4.0));
        lab.run(steps / 2);
        let before = lab.current(c);
        let rate = lab.current_rate(c);
        lab.step();
        (lab.current(c) - before) / h - (rate + lab.current_rate(c)) / 2.0
    };
    let size = {
        let mut lab = Lab::new(1e-3);
        lab.add(magnet("magnet").at(Z * -0.2).moving(Z * 2.0));
        let c = lab.add(coil("coil", 3.0));
        lab.run(50);
        lab.current_rate(c).abs()
    };
    converges(2, 3e-3 * size, 200, error);
}

#[test]
fn mag_4_generator() {
    // Eq. 30.11, with a resistance so large that its own field hardly counts.
    let (b, omega, ohms) = (0.2, 30.0, 1e4);
    let mut lab = Lab::new(1e-4);
    let c = lab.add(coil("coil", ohms).spinning(X * omega));
    lab.uniform_magnetic(Z * b);
    let peak = 200.0 * b * PI * 0.01 * omega;
    for _ in 0..20 {
        lab.run(100);
        let emf = lab.current(c) * ohms;
        assert!((emf - peak * sin(omega * lab.time())).abs() < 1e-3 * peak);
    }
    // The hand that turns it pays for the heat.
    let all = check_fields(&lab, Lab::START, None, 1e-3);
    is(&all, "ENE-1", State::Holds);
    is(&all, "ENE-2", State::FailsAsPredicted);
    let books = lab.books(Lab::START);
    close(books.hand, books.heat, 1e-2);
}

fn falling(h: f64, ohms: f64) -> Lab {
    let mut lab = Lab::new(h);
    lab.gravity(Z * -9.8);
    lab.add(magnet("magnet").at(Z * 0.4).free(0.2));
    for i in 0..3 {
        lab.add(coil(&format!("coil {i}"), ohms).at(Z * (-0.1 * f64::from(i))));
    }
    lab
}

#[test]
fn mag_4_a_magnet_falls_slowly_through_coils() {
    let mut lab = falling(5e-4, 2.0);
    lab.run(800);
    let all = check_fields(&lab, Lab::START, None, 1e-3);
    is(&all, "ENE-1", State::Holds);
    is(&all, "ENE-2", State::Holds);
    is(&all, "MOM-2", State::FailsAsPredicted);
    let books = lab.books(Lab::START);
    assert!(books.heat > 0.05 * books.kinetic, "{books:?}");
    // With the coils cut open it falls freely.
    let mut open = falling(5e-4, 1e12);
    open.run(800);
    let speed = |l: &Lab| -l.eye(Lab::START).velocity(Id(1)).z;
    close(speed(&open), 9.8 * 0.4, 1e-6);
    assert!(speed(&lab) < 0.97 * speed(&open));
}

#[test]
fn energy_converges_as_the_step_halves() {
    converges(2, 1e-4, 200, |steps| {
        let mut lab = falling(0.4 / steps as f64, 2.0);
        lab.run(steps);
        let b = lab.books(Lab::START);
        b.energy_error() / b.energy_scale
    });
}

#[test]
fn lenz_the_other_way_round_is_caught() {
    let mut lab = falling(5e-4, 2.0);
    lab.sabotage = Some(Sabotage::Lenz);
    lab.run(800);
    is(&check_fields(&lab, Lab::START, None, 1e-3), "ENE-1", State::Broken);
}

/// A magnet and a coil that nothing holds.
fn adrift() -> Lab {
    let mut lab = Lab::new(1e-3);
    lab.add(magnet("magnet").at(v3(0.03, 0.0, -0.3)).axis(v3(0.2, 0.1, 1.0)).moving(Z * 1.5).free(0.2));
    lab.add(coil("coil", 2.0).free(0.5));
    lab
}

#[test]
fn a_loose_magnet_and_coil_keep_their_momentum() {
    let mut lab = adrift();
    let by = lab.add(NewThing::new("eye", Kind::Mark).moving(v3(1.0, -2.0, 3.0)));
    lab.run(400);
    for by in [Lab::START, by] {
        let all = check_fields(&lab, by, None, 1e-3);
        for id in ["MOM-1", "MOM-2", "ENE-1", "ENE-2"] {
            is(&all, id, State::Holds);
        }
    }
    let moved = lab.eye(Lab::START).velocity(Id(2));
    assert!(moved.length() > 0.01, "{moved}");
}

#[test]
fn a_one_sided_push_is_caught() {
    let mut lab = adrift();
    lab.sabotage = Some(Sabotage::OneSided);
    lab.run(400);
    is(&check_fields(&lab, Lab::START, None, 1e-3), "MOM-2", State::Broken);
}

fn swarm(h: f64) -> Lab {
    let mut r = Random::new(8);
    let mut lab = Lab::new(h);
    for i in 0..6 {
        let q = if i % 2 == 0 { 2e-6 } else { -1e-6 };
        let at = direction(&mut r) * r.range(0.6, 1.0);
        lab.add(NewThing::charge(&format!("{i}"), q, 0.2).at(at).free(r.range(0.1, 0.5)));
    }
    lab
}

#[test]
fn charges_keep_energy_and_momentum() {
    let mut lab = swarm(1e-3);
    let by = lab.add(NewThing::new("eye", Kind::Mark).moving(v3(1.0, -2.0, 3.0)));
    lab.run(1000);
    for by in [Lab::START, by] {
        let all = check_fields(&lab, by, None, 1e-3);
        for id in ["MOM-1", "MOM-2", "ENE-1", "ENE-2"] {
            is(&all, id, State::Holds);
        }
    }
    let mut lab = swarm(1e-3);
    lab.sabotage = Some(Sabotage::Coulomb);
    lab.run(1000);
    is(&check_fields(&lab, Lab::START, None, 1e-3), "ENE-1", State::Broken);
}

#[test]
fn a_charge_near_metal_keeps_energy() {
    for rule in [Rule::Volts(0.0), Rule::Volts(2000.0), Rule::Charge(1e-7)] {
        let mut lab = Lab::new(1e-3);
        lab.add(NewThing::new("metal", Kind::Metal { mesh: Mesh::ball(0.3, 3), rule }));
        lab.add(ball("ball", 1e-6).at(v3(0.9, 0.0, 0.1)).moving(v3(0.0, 0.3, 0.0)).free(0.05));
        lab.uniform_electric(v3(0.0, 0.0, 500.0));
        lab.run(500);
        let all = check_fields(&lab, Lab::START, None, 1e-2);
        is(&all, "ENE-1", State::Holds);
        assert!(lab.books(Lab::START).kinetic.abs() > 1e-6);
    }
}

#[test]
fn a_circuit_grows_and_fades_as_the_book_says() {
    // Section 31.2, I = (ℰ/R)(1 − e^(−Rt/L)).
    let battery = Battery { steady: 6.0, ..Default::default() };
    let kind = Kind::Circuit { radius: 0.1, half: 0.2, turns: 500.0, ohms: 3.0, battery, linked: 0.0 };
    let error = |steps: u64| {
        let mut lab = Lab::new(0.01 / steps as f64);
        let c = lab.add(NewThing::new("coil", kind.clone()));
        let l = lab.inductance(c);
        assert!(l > 0.01 && l < 0.04, "{l}");
        lab.run(steps);
        lab.current(c) / (2.0 * -fs_core::math::expm1(-3.0 * 0.01 / l)) - 1.0
    };
    converges(2, 1e-5, 50, error);
}

#[test]
fn stepping_back_from_a_copy_gives_the_same_bits() {
    let mut lab = falling(1e-3, 2.0);
    lab.run(50);
    let mut copy = lab.clone();
    lab.run(100);
    copy.run(100);
    assert_eq!(lab.digest(), copy.digest());
    assert!(cos(0.0) == 1.0);
}

#[test]
fn every_scene_obeys_every_law_it_can() {
    use fs_fields::presets::{SETTINGS, antenna, light_pushes};
    for (name, build) in SETTINGS {
        let s = build();
        let mut lab = s.lab;
        let mut seen = 0;
        for _ in 0..4 {
            lab.run(200);
            for by in lab.ids().collect::<Vec<_>>() {
                for v in check_fields(&lab, by, s.probe.as_ref(), 1e-3) {
                    assert_ne!(v.state(), State::Broken, "{name} from {}: {v:?}", lab.name(by));
                    seen += 1;
                }
            }
        }
        assert!(seen > 0, "{name} checks nothing");
    }
    for s in [antenna(), light_pushes()] {
        let mut grid = s.grid;
        for _ in 0..3 {
            grid.run(30);
            for v in fs_laws::check_light(&grid) {
                assert_ne!(v.state(), State::Broken, "{v:?}");
            }
        }
    }
}
