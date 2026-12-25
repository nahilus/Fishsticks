//! Runs a few scenes and reports a digest of every bit of the result, so that
//! desktop and browser builds can be compared. Run `tools/replay/compare.sh`.

use fs_bodies::{Drag, Force, Medium, NewBody, Solid, Surface, World};
use fs_core::{Random, Spacetime, V3, v3};
use fs_waves::{Buzzer, Driven, End, Line, Pocket, Room, Shake, Sheet, Speaker, Wall};

pub const SCENES: u32 = 9;

#[unsafe(no_mangle)]
pub extern "C" fn scenes() -> u32 {
    SCENES
}

#[unsafe(no_mangle)]
pub extern "C" fn digest(scene: u32) -> u64 {
    let mut w = match scene {
        0 => springs(Spacetime::Galilean),
        1 => orbits(),
        2 => near_earth(),
        3 => heap(),
        4 => stack(),
        5 => slope(),
        6 => return oscillator(),
        7 => return string(),
        _ => return room(),
    };
    w.run(if scene < 3 { 20_000 } else { 3_000 });
    w.digest()
}

fn springs(spacetime: Spacetime) -> World {
    let mut r = Random::new(1);
    let mut w = World::new(spacetime, 1e-3);
    let mut last = World::START;
    for i in 0..8 {
        let next = w.add(NewBody::point(&format!("p{i}"), r.range(0.5, 2.0)), last, r.flat(2.0), r.flat(1.0));
        w.add_force(Force::Spring { a: next, b: last, k: r.range(5.0, 50.0), rest: 0.7 });
        last = next;
    }
    w.settle();
    w
}

fn orbits() -> World {
    let mut r = Random::new(2);
    let mut w = World::new(Spacetime::Galilean, 1.0);
    let sun = w.add(NewBody::point("sun", 1e20), World::START, V3::ZERO, V3::ZERO);
    for i in 0..5 {
        w.add(NewBody::point(&format!("p{i}"), 1e16), sun, r.flat(1e7) + V3::X * 2e7, V3::Y * 15.0);
    }
    w.add_force(Force::Gravity);
    w.settle();
    w
}

/// Real gravity, drag, and a chain of rods.
fn near_earth() -> World {
    let mut r = Random::new(3);
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let (_, ground) = w.add_earth();
    let hook = w.add_free("hook", ground, V3::Y * 20.0, V3::ZERO);
    let mut last = hook;
    for i in 0..4 {
        let next = w.add(NewBody::point(&format!("p{i}"), r.range(0.5, 2.0)), last, V3::X, V3::ZERO);
        w.add_force(Force::Rod { a: next, b: last, length: 1.0 });
        last = next;
    }
    w.add_force(Force::Gravity);
    let law = Drag::Linear { b: 0.05 };
    w.add_force(Force::Drag { on: last, medium: Medium { anchor: ground }, law });
    w
}

/// Every kind of touch: corners, faces and round things that hit, slide and rest.
fn heap() -> World {
    let mut r = Random::new(4);
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let (_, ground) = w.add_earth();
    for i in 0..8 {
        let solid = match i % 3 {
            0 => Solid::Disk { radius: r.range(0.2, 0.4) },
            1 => Solid::rectangle(r.range(0.4, 0.9), r.range(0.3, 0.6)),
            _ => Solid::regular(3 + i % 4, r.range(0.3, 0.45)),
        };
        let body = NewBody::new(&format!("b{i}"), r.range(0.5, 3.0), solid).angle(r.range(0.0, 6.0));
        w.add(body, ground, v3(r.range(-0.5, 0.5), 1.0 + 1.2 * i as f64, 0.0), V3::ZERO);
    }
    w.add_force(Force::Gravity);
    w.add_force(Force::Contact { between: None, surface: Surface { bounce: 0.3, stick: 0.6, slide: 0.4 } });
    w.settle();
    w
}

fn stack() -> World {
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let (_, ground) = w.add_earth();
    for i in 0..6 {
        let block = NewBody::new(&format!("b{i}"), 1.0 + f64::from(i), Solid::rectangle(1.0, 0.5));
        w.add(block, ground, v3(0.05 * f64::from(i), 0.25 + 0.5 * f64::from(i), 0.0), V3::ZERO);
    }
    w.add_force(Force::Gravity);
    w.add_force(Force::Contact { between: None, surface: Surface::rough(0.2, 0.5) });
    w.settle();
    w
}

/// A wheel that rolls and a hoop that slips, on the same slope.
fn slope() -> World {
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let foot = w.add_free("foot", World::START, V3::ZERO, V3::X);
    let normal = v3(0.6, 0.8, 0.0);
    for (name, solid, along) in
        [("wheel", Solid::Sphere { radius: 0.3 }, 0.0), ("hoop", Solid::Hoop { radius: 0.5 }, 3.0)]
    {
        let at = normal * solid.round().unwrap() + v3(-0.8, 0.6, 0.0) * along;
        w.add(NewBody::new(name, 2.0, solid), foot, at, V3::ZERO);
    }
    w.add_force(Force::UniformGravity { source: foot, g: v3(0.0, -9.8, 0.0) });
    w.add_force(Force::Floor { anchor: foot, normal, surface: Surface::rough(0.0, 0.3) });
    w.settle();
    w
}

fn oscillator() -> u64 {
    let mut d = Driven::new(1.3, 40.0, 0.7, 2.0, 0.9, 1e-3).from(0.1, -0.2);
    (0..20_000).for_each(|_| d.step());
    d.x().to_bits() ^ d.velocity().to_bits().rotate_left(17) ^ d.tally.heat.get().to_bits().rotate_left(34)
}

/// Every part of a string: a hand, a joint, an open end, drag and a buzzer.
fn string() -> u64 {
    let mut l = Line::new(4.0, 300, 0.5, |x| if x < 2.0 { 0.1 } else { 0.3 }, |_| 1.6)
        .ends(End::Moved(Shake { amplitude: 0.05, frequency: 1.7, begin: 0.0 }), End::Open)
        .drag(0.02)
        .stiffness(9.0);
    l.buzzer = Some(Buzzer { start: 1.0, velocity: 0.3, force: 0.1, frequency: 3.0, reach: 0.1 });
    l.listen(3.0, -0.1);
    (0..10_000).for_each(|_| l.step());
    l.digest() ^ l.ears[0].frequency().map_or(0, f64::to_bits)
}

fn room() -> u64 {
    let mut room = Room::empty([6.0, 4.0]);
    room.speakers.push(Speaker {
        start: v3(-1.5, 0.2, 0.0),
        velocity: v3(40.0, 10.0, 0.0),
        frequency: 500.0,
        begin: 0.0,
        flow: 1e-3,
        radius: 0.2,
    });
    room.walls.push(Wall { a: v3(0.5, -1.6, 0.0), b: v3(0.8, -0.2, 0.0), thick: 0.15 });
    room.pockets.push(Pocket { at: v3(0.6, 0.9, 0.0), radius: 0.5, warmth: 0.6 });
    let mut s = Sheet::new(room, 90);
    s.listen(v3(1.5, 0.0, 0.0), V3::ZERO);
    (0..1_000).for_each(|_| s.step());
    s.digest() ^ s.ears[0].frequency().map_or(0, f64::to_bits)
}
