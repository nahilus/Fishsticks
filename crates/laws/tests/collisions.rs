//! Everything a person can put in a scene, thrown at everything else. No pair
//! may pass through each other, and the books must balance.

use fs_bodies::{Books, Force, NewBody, Solid, Surface, World};
use fs_core::math::{cos, sin, turn};
use fs_core::{Id, Random, Spacetime, V3, v3};
use fs_laws::{State, check, check_contact};

const KINDS: usize = 7;

/// The shapes in the hotbar, about `size` in half width.
fn shape(kind: usize, size: f64) -> Solid {
    match kind {
        0 => Solid::Sphere { radius: size },
        1 => Solid::rectangle(2.0 * size, 2.0 * size),
        2 => Solid::rectangle(8.0 * size, 0.6 * size),
        3 => Solid::Disk { radius: size },
        4 => Solid::Hoop { radius: size },
        5 => Solid::regular(3, 1.2 * size),
        _ => Solid::regular(6, size),
    }
}

struct Outcome {
    impacts: usize,
    deepest: f64,
    energy: f64,
    moved: f64,
    broken: Vec<String>,
}

fn run(w: &mut World, seconds: f64) -> Outcome {
    let mut books = Books::open(w, w.everything(), World::START);
    let steps = (seconds / w.step_size()).round() as u64;
    let ids: Vec<Id> = w.body_ids().collect();
    let mut o = Outcome { impacts: 0, deepest: 0.0, energy: 0.0, moved: 0.0, broken: vec![] };
    for step in 0..steps {
        w.run_with(1, &mut [&mut books]);
        o.impacts += w.impacts().len();
        if !w.contact_solved() {
            o.broken.push(format!("unsolved at {step}"));
        }
        for v in check_contact(w).iter().filter(|v| v.state() == State::Broken) {
            o.broken.push(format!("{} at {step} by {:e}", v.law.id, v.residual()));
        }
        for (k, &a) in ids.iter().enumerate() {
            for &b in &ids[k + 1..] {
                o.deepest = o.deepest.min(w.gap(a, b, 0.0).unwrap_or(0.0));
            }
        }
    }
    let scale = books.kinetic.get().abs() + books.internal.get().abs() + 1e-9;
    o.energy = books.energy_error().abs();
    o.moved = scale;
    for v in check(&books, 1e-2) {
        if v.state() == State::Broken {
            o.broken.push(format!("{} by {:e} of {:e}", v.law.id, v.residual(), v.tolerance));
        }
    }
    o.broken.truncate(4);
    o
}

fn surface(r: &mut Random) -> Surface {
    let stick = r.range(0.0, 0.9);
    Surface { bounce: r.range(0.0, 1.0), stick, slide: stick * r.range(0.5, 1.0) }
}

#[test]
fn every_shape_hits_every_shape() {
    let mut wrong = vec![];
    for i in 0..KINDS {
        for j in i..KINDS {
            for seed in 0..12 {
                let mut r = Random::new((100 * i + 10 * j) as u64 * 100 + seed);
                let mut w = World::new(Spacetime::Galilean, 1e-3);
                let speed = if seed % 3 == 0 { 200.0 } else { r.range(0.5, 8.0) };
                let (a, b) = (shape(i, r.range(0.1, 0.5)), shape(j, r.range(0.1, 0.5)));
                let apart = a.reach() + b.reach() + 0.02;
                let way = r.range(0.0, fs_core::math::TAU);
                let n = v3(cos(way), sin(way), 0.0);
                let spin = |r: &mut Random| r.range(-4.0, 4.0);
                let one =
                    NewBody::new("a", r.range(0.5, 4.0), a).angle(r.range(0.0, 6.0)).omega(spin(&mut r));
                let two =
                    NewBody::new("b", r.range(0.5, 4.0), b).angle(r.range(0.0, 6.0)).omega(spin(&mut r));
                let one = w.add(one, World::START, V3::ZERO, V3::ZERO);
                w.add(two, one, n * apart, -n * speed);
                w.add_force(Force::Contact { between: None, surface: surface(&mut r) });
                let o = run(&mut w, 1.0 + 0.4 / speed);
                // Two long beams can turn out of each other's way.
                let missed = o.impacts == 0 && !(i == 2 && j == 2);
                if missed || o.deepest < -1e-6 || !o.broken.is_empty() || o.energy > 1e-2 * o.moved {
                    wrong.push(format!(
                        "{i}-{j} seed {seed}: {} impacts, gap {:e}, energy {:e} of {:e}, {:?}",
                        o.impacts, o.deepest, o.energy, o.moved, o.broken
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_shape_lands_on_the_ground() {
    let mut wrong = vec![];
    for i in 0..KINDS {
        for seed in 0..12 {
            let mut r = Random::new((i * 100) as u64 + seed);
            let mut w = World::new(Spacetime::Galilean, 1e-3);
            let (_, ground) = w.add_earth();
            let s = shape(i, r.range(0.1, 0.5));
            let high = s.reach() + r.range(0.0, 3.0);
            let body =
                NewBody::new("a", r.range(0.5, 4.0), s).angle(r.range(0.0, 6.0)).omega(r.range(-6.0, 6.0));
            let id = w.add(body, ground, v3(0.0, high, 0.0), v3(r.range(-5.0, 5.0), r.range(-5.0, 2.0), 0.0));
            w.add_force(Force::Gravity);
            let surface = surface(&mut r);
            w.add_force(Force::Contact { between: None, surface });
            w.add_force(Force::Floor { anchor: ground, normal: V3::Y, surface });
            w.settle();
            let o = run(&mut w, 4.0);
            let y = w.position(id).by(ground).value.y;
            if o.impacts == 0 || y < 0.0 || !o.broken.is_empty() || o.energy > 5e-3 * o.moved {
                wrong.push(format!(
                    "{i} seed {seed}: {} impacts, y {y:e}, energy {:e} of {:e}, {:?}",
                    o.impacts, o.energy, o.moved, o.broken
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

/// 0 a spring, 1 a rod, 2 a pin, each to a fixed hook.
#[test]
fn shapes_on_springs_rods_and_pins_are_hit_too() {
    let mut wrong = vec![];
    for join in 0..3 {
        for i in 0..KINDS {
            for j in 0..KINDS {
                let mut r = Random::new((join * 100 + i * 10 + j) as u64);
                let mut w = World::new(Spacetime::Galilean, 1e-3);
                let (_, ground) = w.add_earth();
                let (a, b) = (shape(i, 0.3), shape(j, r.range(0.1, 0.3)));
                let from = a.reach() + b.reach() + 0.05;
                let angle = r.range(0.0, 6.0);
                let on = v3(0.1, 0.12, 0.0);
                let place = v3(0.0, 4.0, 0.0);
                let held = w.add(NewBody::new("held", 2.0, a).angle(angle), ground, place, V3::ZERO);
                let mark = w.add_marker("mark", held, on);
                let up = if join == 2 { V3::ZERO } else { v3(0.0, 1.5, 0.0) };
                let hook = w.add_free("hook", ground, place + turn(on, angle) + up, V3::ZERO);
                w.add_force(match join {
                    0 => Force::Spring { a: mark, b: hook, k: 80.0, rest: 1.3 },
                    1 => Force::Rod { a: mark, b: hook, length: 1.5 },
                    _ => Force::Pivot { a: mark, b: hook },
                });
                let way = v3(r.range(-1.0, 1.0), r.range(-0.6, 0.3), 0.0).normalize();
                let thrown = NewBody::new("thrown", 1.0, b).omega(r.range(-5.0, 5.0));
                w.add(thrown, held, way * from, -way * r.range(2.0, 9.0));
                w.add_force(Force::Gravity);
                let surface = surface(&mut r);
                w.add_force(Force::Contact { between: None, surface });
                w.add_force(Force::Floor { anchor: ground, normal: V3::Y, surface });
                w.settle();
                let o = run(&mut w, 2.0);
                if o.impacts == 0 || o.deepest < -1e-6 || !o.broken.is_empty() || o.energy > 5e-3 * o.moved {
                    wrong.push(format!(
                        "{join}: {i}-{j}: {} impacts, gap {:e}, energy {:e} of {:e}, {:?}",
                        o.impacts, o.deepest, o.energy, o.moved, o.broken
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}
