//! Runs a few scenes and reports a digest of every bit of the result, so that
//! desktop and browser builds can be compared. Run `tools/replay/compare.sh`.

use fs_bodies::{Drag, Force, Medium, NewBody, World};
use fs_core::{Random, Spacetime, V3};

pub const SCENES: u32 = 3;

#[unsafe(no_mangle)]
pub extern "C" fn scenes() -> u32 {
    SCENES
}

#[unsafe(no_mangle)]
pub extern "C" fn digest(scene: u32) -> u64 {
    let mut w = match scene {
        0 => springs(Spacetime::Galilean),
        1 => orbits(),
        _ => near_earth(),
    };
    w.run(20_000);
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
