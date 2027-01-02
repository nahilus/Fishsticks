//! Scenes of solids to start from. y is up, and lengths are in metres.

use crate::shape::{Face, Shape};
use crate::world::{NewBody, Surface, World};
use fs_core::math::{PI, atan2, cos, sin};
use fs_core::{Id, V3, v3};
use glam::DQuat;

/// A scene and how to look at it.
#[derive(Clone, Debug)]
pub struct Setting {
    pub world: World,
    pub about: &'static str,
    /// What to try first, and with which body.
    pub hint: Option<(&'static str, &'static str)>,
    pub centre: V3,
    /// Radius of what should be in view.
    pub reach: f64,
    /// Where the eye is: around the upright axis, and above the level, rad.
    pub eye: [f64; 2],
    /// Seconds of the scene in a second of watching.
    pub speed: f64,
    /// Whether to show how things spin, and what presses on what.
    pub spin: bool,
    pub presses: bool,
}

const START: Id = World::START;
const STEP: f64 = 1e-3;

/// Cans in a pile, as at a fair, and a ball to throw at them.
pub fn cans() -> Setting {
    let mut world = World::on_earth(STEP);
    world.set_surface(Surface::rough(0.4, 0.4));
    let (radius, high) = (0.05, 0.14);
    let mut n = 0;
    for row in 0..3 {
        for i in 0..3 - row {
            n += 1;
            let x = 0.115 * (f64::from(i) - f64::from(2 - row) / 2.0);
            let at = v3(0.35 + x, high * (f64::from(row) + 0.5), 0.0);
            let can = NewBody::new(&format!("Can {n}"), 0.1, Shape::cylinder(radius, high));
            world.add(can, START, at, V3::ZERO, V3::ZERO);
        }
    }
    let ball = NewBody::new("Ball", 0.4, Shape::ball(0.06));
    world.add(ball, START, v3(-0.55, 0.06, 0.0), V3::ZERO, V3::ZERO);
    Setting {
        world,
        about: "Fling the ball at the cans. Red arrows show where things press on each other. A ring flashes \
                where a hit turns motion into heat.",
        hint: Some(("Ball", "Drag the ball back and fling it at the cans")),
        centre: v3(0.0, 0.2, 0.0),
        reach: 0.62,
        eye: [0.2, 0.22],
        speed: 1.0,
        spin: false,
        presses: true,
    }
}

/// How far a domino is from the next.
const GAP: f64 = 0.055;

pub fn domino(name: &str) -> NewBody {
    NewBody::new(name, 0.05, Shape::block(0.016, 0.1, 0.05))
}

/// A bent row of dominoes.
pub fn dominoes() -> Setting {
    let mut world = World::on_earth(STEP);
    world.set_surface(Surface::rough(0.1, 0.4));
    let n = 12;
    let round = 0.28;
    for i in 0..n {
        // Straight at first, then along a quarter of a circle.
        let along = GAP * f64::from(i);
        let bend = ((along - 0.2) / round).max(0.0);
        let straight = along.min(0.2);
        let at = v3(straight + round * sin(bend), 0.05, round * (1.0 - cos(bend))) - v3(0.3, 0.0, 0.15);
        let one = domino(&format!("Domino {}", i + 1)).turned(V3::Y, -bend);
        world.add(one, START, at, V3::ZERO, V3::ZERO);
    }
    Setting {
        world,
        about: "Each domino falls and knocks over the next. The energy was put in when they were stood up. Take one \
                out, or bring more from the bar.",
        hint: Some(("Domino 1", "Pull the top of this one to the right")),
        centre: v3(0.0, 0.04, 0.0),
        reach: 0.36,
        eye: [0.5, 0.5],
        speed: 0.5,
        spin: false,
        presses: false,
    }
}

pub fn phone(name: &str) -> NewBody {
    NewBody::new(name, 0.2, Shape::block(0.072, 0.15, 0.012))
}

/// Three phones, each spun about another of its axes.
pub fn phones() -> Setting {
    let mut world = World::in_space(STEP);
    let nudge = 0.03;
    for (name, x, spin) in [
        ("Long way", -0.24, v3(nudge, 7.0, nudge)),
        ("Middle way", 0.0, v3(7.0, nudge, nudge)),
        ("Flat way", 0.24, v3(nudge, nudge, 7.0)),
    ] {
        world.add(phone(name), START, v3(x, 0.0, 0.0), V3::ZERO, spin);
    }
    Setting {
        world,
        about: "Toss a phone so that it flips end over end, and it also turns over sideways. Here gravity is off, so \
                that you can watch. The purple arrow is the spin of a phone. It never moves, however the phone tumbles.",
        hint: Some(("Middle way", "This one keeps turning over. Swipe a phone to spin it your way")),
        centre: V3::ZERO,
        reach: 0.32,
        eye: [0.35, 0.3],
        speed: 0.6,
        spin: true,
        presses: false,
    }
}

/// How a bicycle wheel is hung up: how far the rope is from its middle.
const AXLE: f64 = 0.18;

/// A bicycle wheel that hangs from a rope at one end of its axle.
pub fn wheel() -> Setting {
    let mut world = World::on_earth(STEP);
    let rim = Shape::tube(0.33, 0.29, 0.04);
    let wheel = NewBody::new("Wheel", 2.0, rim).turned(V3::Z, -PI / 2.0);
    let id = world.add(wheel, START, v3(AXLE, 1.0, 0.0), V3::ZERO, V3::X * 14.5 * PI);
    world.pin(id, V3::Y * -AXLE);
    Setting {
        world,
        about: "The rope holds only one end of the axle. While it spins, the wheel does not drop: it goes round. The \
                purple arrow is the spin. It always moves the way the orange arrow points, which is how gravity tries \
                to turn the wheel.",
        hint: Some(("Wheel", "Only the rope holds it. Slide the spin to zero and see")),
        centre: v3(0.0, 0.95, 0.0),
        reach: 0.6,
        eye: [0.6, 0.3],
        speed: 1.0,
        spin: true,
        presses: false,
    }
}

/// A floor and a few toys.
pub fn toys() -> Setting {
    let mut world = World::on_earth(STEP);
    world.set_surface(Surface::rough(0.4, 0.5));
    world.add(ramp("Ramp"), START, v3(-0.4, 0.1, -0.15), V3::ZERO, V3::ZERO);
    let block = |n: &str| NewBody::new(n, 0.5, Shape::block(0.16, 0.12, 0.16));
    world.add(block("Block 1"), START, v3(0.35, 0.06, -0.1), V3::ZERO, V3::ZERO);
    world.add(block("Block 2"), START, v3(0.36, 0.18, -0.1), V3::ZERO, V3::ZERO);
    world.add(top("Top"), START, v3(0.1, 0.09, 0.35), V3::ZERO, V3::Y * 60.0);
    let ball = NewBody::new("Ball", 0.3, Shape::ball(0.07));
    world.add(ball, START, v3(-0.15, 0.07, 0.45), V3::ZERO, V3::ZERO);
    for name in ["Ramp", "Top"] {
        world.rest(world.find(name).expect("it was just added"));
    }
    Setting {
        world,
        hint: Some(("Ball", "Grab anything and fling it")),
        about: "Drag toys from the bar. Fling them, stack them, make them larger, or turn one and let go while it \
                moves to keep it spinning.",
        centre: v3(0.0, 0.12, 0.05),
        reach: 0.7,
        eye: [0.4, 0.4],
        speed: 1.0,
        spin: false,
        presses: false,
    }
}

/// A spinning top: a cone on its point.
pub fn top(name: &str) -> NewBody {
    NewBody::new(name, 0.2, Shape::cone(0.08, 0.12)).turned(V3::X, PI)
}

/// A ramp on its base, rising towards x.
pub fn ramp(name: &str) -> NewBody {
    let shape = Shape::wedge(0.5, 0.2, 0.3);
    // A solid keeps its own axes, which lean here. Its slope is the largest of
    // its three flat rectangles, then comes the base.
    let size = |f: &Face| (f.ring[1] - f.ring[0]).cross(f.ring[2] - f.ring[1]).length();
    let mut flat: Vec<Face> = shape.faces().into_iter().filter(|f| f.ring.len() == 4).collect();
    flat.sort_by(|a, b| size(b).total_cmp(&size(a)));
    let down = DQuat::from_rotation_arc(flat[1].normal, V3::NEG_Y);
    let up = down * flat[0].normal;
    let round = DQuat::from_rotation_y(PI - heading(up));
    NewBody { turn: (round * down).normalize(), ..NewBody::new(name, 2.0, shape) }
}

/// The angle about y that leads from x to a level direction.
fn heading(way: V3) -> f64 {
    atan2(-way.z, way.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ramp_lies_on_its_base_and_rises_along_x() {
        let mut w = World::on_earth(STEP);
        let id = w.add(ramp("Ramp"), START, V3::Y, V3::ZERO, V3::ZERO);
        w.rest(id);
        assert!((w.clearance(id)).abs() < 1e-9);
        // Its lowest corners are at both ends, and its highest at the far one.
        let corners: Vec<V3> =
            w.shape(id).faces().iter().flat_map(|f| f.ring.clone()).map(|c| w.point(id, c, START)).collect();
        let far = corners.iter().map(|c| c.x).fold(f64::MIN, f64::max);
        assert!(corners.iter().all(|c| c.y < 1e-9 || c.y > 0.2 - 1e-9 && c.x > far - 1e-9), "{corners:?}");
    }

    #[test]
    fn every_scene_does_what_it_says() {
        let after = |s: Setting, steps: u64| {
            let mut w = s.world;
            let mut amiss = 0;
            for _ in 0..steps {
                w.step();
                amiss += u32::from(!w.solved());
            }
            assert!(amiss <= 5, "{amiss} steps");
            w
        };
        // Pull the top of the first one, as a hand would, until it tips.
        let mut s = dominoes();
        let first = s.world.find("Domino 1").unwrap();
        for _ in 0..250 {
            s.world.pull(first, v3(0.0, 0.04, 0.0), V3::X * 0.12, 0.02);
            s.world.step();
        }
        let w = after(s, 3000);
        for i in 1..=12 {
            let id = w.find(&format!("Domino {i}")).unwrap();
            assert!((w.attitude(id) * V3::Y).y < 0.8, "domino {i} still stands");
        }
        let w = after(phones(), 6000);
        let up = |name: &str, own: V3| (w.attitude(w.find(name).unwrap()) * own).dot(own);
        assert!(up("Long way", V3::Y) > 0.99 && up("Flat way", V3::Z) > 0.99);
        let w = after(wheel(), 2000);
        assert!(w.position(w.find("Wheel").unwrap(), START).y > 0.95);
        let w = after(cans(), 500);
        assert!(w.kinetic_energy(START) < 1e-9, "the cans stand still");
        after(toys(), 1000);
    }
}
