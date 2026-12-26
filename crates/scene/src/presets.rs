//! Scenes built in code. Each is one function.

use crate::{DecorKind, Look, Scene};
use fs_bodies::{Drag, Force, Medium, NewBody, Solid, Surface, World};
use fs_core::constants::EARTH_RADIUS;
use fs_core::math::turn;
use fs_core::{Id, Observer, Spacetime, System, Topic, V3, v3};

pub struct Preset {
    pub id: &'static str,
    pub title: &'static str,
    pub topic: Topic,
    pub build: fn() -> Scene,
}

pub fn preset(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

pub static PRESETS: &[Preset] = &[
    Preset { id: "ship", title: "A gull, a ship and a lighthouse", topic: Topic::Motion, build: ship },
    Preset {
        id: "two-balls",
        title: "One ball dropped, one thrown up",
        topic: Topic::Motion,
        build: two_balls,
    },
    Preset { id: "truck", title: "Ball in a moving truck", topic: Topic::Motion, build: truck },
    Preset { id: "boat", title: "Boat on a river", topic: Topic::Motion, build: boat },
    Preset {
        id: "astronauts",
        title: "Two astronauts and an elastic cord",
        topic: Topic::Forces,
        build: astronauts,
    },
    Preset { id: "slope", title: "Two boxes on a slope", topic: Topic::Forces, build: slope },
    Preset { id: "stack", title: "A stack of boxes", topic: Topic::Forces, build: stack },
    Preset { id: "skydiver", title: "Falling through air", topic: Topic::Forces, build: skydiver },
    Preset { id: "platform", title: "Ball over a turning platform", topic: Topic::Forces, build: platform },
    Preset { id: "towed", title: "Work depends on who measures it", topic: Topic::Energy, build: towed },
    Preset { id: "bouncing", title: "A weight bouncing in air", topic: Topic::Energy, build: bouncing },
    Preset { id: "belt", title: "A crate on a moving belt", topic: Topic::Energy, build: belt },
    Preset { id: "drop", title: "A ball falls, and Earth rises", topic: Topic::Momentum, build: drop },
    Preset { id: "bump", title: "A bump that makes heat", topic: Topic::Momentum, build: bump },
    Preset {
        id: "disc-and-hoop",
        title: "A disc and a hoop, swinging",
        topic: Topic::Rotation,
        build: disc_and_hoop,
    },
    Preset { id: "race", title: "Ball, disc and hoop, rolling", topic: Topic::Rotation, build: race },
    Preset { id: "skaters", title: "Skaters pulling together", topic: Topic::Rotation, build: skaters },
    Preset { id: "beams", title: "Which beam stays level?", topic: Topic::Rotation, build: beams },
    Preset { id: "orbit", title: "Two stars and a planet", topic: Topic::Gravity, build: orbit },
    Preset {
        id: "solar-system",
        title: "The solar system, to scale",
        topic: Topic::Gravity,
        build: solar_system,
    },
    Preset { id: "spring", title: "Two masses and a spring", topic: Topic::Oscillations, build: spring },
    Preset {
        id: "pendulum",
        title: "Pendulums, wide and narrow",
        topic: Topic::Oscillations,
        build: pendulum,
    },
    Preset { id: "field", title: "Charge in a magnetic field", topic: Topic::Magnetism, build: field },
    Preset {
        id: "light-clock",
        title: "A clock made of light",
        topic: Topic::Relativity,
        build: light_clock,
    },
    Preset { id: "twins", title: "The twins", topic: Topic::Relativity, build: twins },
    Preset { id: "lightning", title: "Two flashes, one moment?", topic: Topic::Relativity, build: lightning },
    Preset { id: "crash", title: "Collision near light speed", topic: Topic::Relativity, build: crash },
];

fn ball(name: &str, mass: f64, radius: f64) -> NewBody {
    NewBody::new(name, mass, Solid::Sphere { radius })
}

fn earth(h: f64) -> (World, Id, Id) {
    let mut w = World::new(Spacetime::Galilean, h);
    let (earth, ground) = w.add_earth();
    (w, earth, ground)
}

fn solid_ground(w: &mut World, ground: Id) {
    let surface = Surface { bounce: 0.5, stick: 0.6, slide: 0.5 };
    w.add_force(Force::Contact { between: None, surface });
    w.add_force(Force::Floor { anchor: ground, normal: V3::Y, surface });
}

/// Nothing passes through anything else.
fn solid(w: &mut World) {
    let surface = Surface { bounce: 0.5, stick: 0.6, slide: 0.5 };
    w.add_force(Force::Contact { between: None, surface });
}

fn landscape(s: &mut Scene, ground: Id) {
    for i in -40i32..=40 {
        let x = 12.0 * f64::from(i) + 3.0 * f64::from(i % 3);
        s.decorate(ground, v3(x, 0.0, 0.0), DecorKind::Tree { height: 3.0 + f64::from(i.rem_euclid(4)) });
    }
}

/// Four bodies: a bed four metres long, a cab, and two wheels that roll freely.
/// The top of the bed is one metre up.
fn rolling_truck(w: &mut World, ground: Id, v: V3) -> Id {
    let bed = NewBody::new("Truck", 900.0, Solid::rectangle(4.0, 0.24));
    let bed = w.add(bed, ground, v3(0.0, 0.88, 0.0), v);
    let corners = [(-0.7, -0.8), (0.7, -0.8), (0.7, 0.1), (0.3, 0.9), (-0.7, 0.9)];
    let shape = Solid::plate(corners.map(|(x, y)| v3(x, y, 0.0)).to_vec());
    let cab = w.add(NewBody::new("Truck cab", 700.0, shape), bed, v3(2.75, 0.7, 0.0), V3::ZERO);
    // A pin and a rod together hold the cab still on the bed.
    let foot = w.add_marker("Truck cab foot", cab, v3(-0.75, -0.7, 0.0));
    let seat = w.add_marker("Truck cab seat", bed, v3(2.0, 0.0, 0.0));
    w.add_force(Force::Pivot { a: foot, b: seat });
    let back = w.add_marker("Truck cab back", cab, v3(-0.75, -0.1, 0.0));
    let stay = w.add_marker("Truck cab stay", bed, v3(1.4, 0.0, 0.0));
    w.add_force(Force::Rod { a: back, b: stay, length: v3(0.6, 0.6, 0.0).length() });
    for (name, on, at) in
        [("Truck back wheel", bed, v3(-1.3, -0.44, 0.0)), ("Truck front wheel", cab, v3(0.1, -1.14, 0.0))]
    {
        let axle = w.add_marker(&format!("{name} axle"), on, at);
        let wheel = NewBody::new(name, 40.0, Solid::Disk { radius: 0.44 }).omega(-v.x / 0.44);
        let wheel = w.add(wheel, axle, V3::ZERO, V3::ZERO);
        w.add_force(Force::Pivot { a: wheel, b: axle });
    }
    bed
}

fn truck() -> Scene {
    let (mut w, earth, ground) = earth(1e-3);
    let truck = rolling_truck(&mut w, ground, v3(8.0, 0.0, 0.0));
    let thrown = w.add(ball("Ball", 0.5, 0.12), truck, v3(0.0, 1.12, 0.0), v3(0.0, 9.0, 0.0));
    w.add_force(Force::Gravity);
    solid_ground(&mut w, ground);
    w.settle();
    let mut s = Scene::new(
        "Ball in a moving truck",
        Topic::Motion,
        "The passenger throws a ball straight up. Watch it from the truck, then from the ground. \
         Both descriptions are right.",
        w,
    );
    landscape(&mut s, ground);
    s.view = truck.into();
    s.observers = vec![truck, ground, thrown];
    s.centre = v3(0.6, 2.6, 0.0);
    s.height = 9.0;
    s.traced = vec![thrown];
    s.system = System::new([thrown, earth]);
    s.speed = 0.5;
    s
}

fn drop() -> Scene {
    let (mut w, earth, ground) = earth(1e-3);
    let falling = w.add(ball("Ball", 2.0, 0.3), ground, v3(0.0, 40.0, 0.0), V3::ZERO);
    w.add_force(Force::Gravity);
    solid_ground(&mut w, ground);
    w.settle();
    let mut s = Scene::new(
        "A ball falls, and Earth rises",
        Topic::Momentum,
        "The ball alone gains momentum. The ball and Earth together do not. Tick Earth in and out \
         of the system and watch the law.",
        w,
    );
    landscape(&mut s, ground);
    s.view = ground.into();
    s.observers = vec![ground, falling, World::START];
    s.centre = v3(0.0, 20.0, 0.0);
    s.height = 48.0;
    s.traced = vec![falling];
    s.system = System::new([falling, earth]);
    s
}

fn skydiver() -> Scene {
    let (mut w, earth, ground) = earth(2e-3);
    let diver = w.add(ball("Skydiver", 80.0, 0.8), ground, v3(0.0, 1500.0, 0.0), v3(40.0, 0.0, 0.0));
    w.add_force(Force::Gravity);
    solid_ground(&mut w, ground);
    let medium = Medium { anchor: ground };
    w.add_force(Force::Drag { on: diver, medium, law: Drag::Quadratic { k: 0.27 } });
    w.settle();
    let mut s = Scene::new(
        "Falling through air",
        Topic::Forces,
        "Drag grows with speed until it matches the weight. Mechanical energy is not conserved, \
         and the shortfall is exactly the heat.",
        w,
    );
    landscape(&mut s, ground);
    s.view = diver.into();
    s.observers = vec![diver, ground];
    s.height = 60.0;
    s.traced = vec![diver];
    s.system = System::new([diver, earth]);
    s.speed = 2.0;
    s
}

fn boat() -> Scene {
    // Seen from above, so gravity plays no part.
    let mut w = World::new(Spacetime::Galilean, 2e-3);
    let bank = w.add_free("Bank", World::START, V3::ZERO, V3::ZERO);
    let river = w.add_free("River", bank, v3(0.0, 0.0, 0.0), v3(2.0, 0.0, 0.0));
    let boat = w.add(ball("Boat", 300.0, 0.8), river, v3(-8.0, -9.0, 0.0), v3(0.0, 3.0, 0.0));
    let raft = w.add(ball("Raft", 80.0, 0.6), bank, v3(-8.0, 0.0, 0.0), V3::ZERO);
    let medium = Medium { anchor: river };
    w.add_force(Force::Drag { on: raft, medium, law: Drag::Linear { b: 60.0 } });
    solid(&mut w);
    let mut s = Scene::new(
        "Boat on a river",
        Topic::Motion,
        "Seen from above. The boat heads straight across the water, but the bank sees it carried \
         along. The raft starts at rest beside the bank and is dragged up to the river's speed.",
        w,
    );
    for i in -20..=20 {
        for y in [-10.0, 10.0] {
            s.decorate(bank, v3(4.0 * f64::from(i), y, 0.0), DecorKind::Post { height: 0.0 });
        }
    }
    s.view = bank.into();
    s.observers = vec![bank, river, boat];
    s.height = 26.0;
    s.traced = vec![boat, raft];
    s
}

fn spring() -> Scene {
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let a = w.add(ball("Red", 1.0, 0.25), World::START, v3(-1.5, 0.0, 0.0), v3(0.6, 1.2, 0.0));
    let b = w.add(ball("Blue", 3.0, 0.4), World::START, v3(1.5, 0.0, 0.0), v3(0.6, -0.2, 0.0));
    w.add_force(Force::Spring { a, b, k: 6.0, rest: 2.0 });
    solid(&mut w);
    let mut s = Scene::new(
        "Two masses and a spring",
        Topic::Oscillations,
        "Each mass moves in a complicated way, but their centre of mass drifts in a straight line. \
         Anchor the camera to it.",
        w,
    );
    s.view = World::START.into();
    s.centre = v3(2.0, 0.0, 0.0);
    s.observers = vec![World::START, a, b];
    s.height = 8.0;
    s.traced = vec![a, b];
    s
}

fn pendulum() -> Scene {
    let (mut w, earth, ground) = earth(1e-3);
    let mut bobs = vec![];
    for (i, (name, degrees)) in [("Narrow", 5.0), ("Middle", 45.0), ("Wide", 120.0)].into_iter().enumerate() {
        let hook = v3(4.0 * (i as f64 - 1.0), EARTH_RADIUS + 4.0, 0.0);
        let hook = w.add_marker(&format!("{name} hook"), earth, hook);
        let hang = turn(v3(0.0, -1.5, 0.0), degrees * fs_core::math::PI / 180.0);
        let bob = w.add(ball(name, 1.0, 0.15), hook, hang, V3::ZERO);
        w.set_parent(bob, ground);
        w.add_force(Force::Rod { a: bob, b: hook, length: 1.5 });
        bobs.push(bob);
    }
    w.add_force(Force::Gravity);
    solid_ground(&mut w, ground);
    w.settle();
    let mut s = Scene::new(
        "Pendulums, wide and narrow",
        Topic::Oscillations,
        "The usual formula for the period works for small swings only. The wide one falls behind. All three are \
         fixed to a real Earth, which they push back and forth.",
        w,
    );
    landscape(&mut s, ground);
    s.view = ground.into();
    s.observers = vec![ground, bobs[2]];
    s.centre = v3(0.0, 3.6, 0.0);
    s.height = 7.5;
    s.traced = bobs;
    s
}

fn orbit() -> Scene {
    let mut w = World::new(Spacetime::Galilean, 2000.0);
    let g = w.constants().g;
    let (m1, m2, apart) = (1.6e30, 1.0e30, 5e10);
    let speed = (g * (m1 + m2) / apart).sqrt() * 0.9;
    let one = w.add(ball("Gold", m1, 1.4e9), World::START, V3::ZERO, V3::ZERO);
    let two = w.add(ball("Red", m2, 1.0e9), one, v3(apart, 0.0, 0.0), v3(0.0, speed, 0.0));
    let pair = System::new([one, two]);
    let centre = w.position(one).by(Observer::centre_of_mass(pair.clone())).value;
    let far = 2.4e11;
    let round = (g * (m1 + m2) / far).sqrt();
    let drift = w.velocity(one).by(Observer::centre_of_mass(pair.clone())).value;
    let planet =
        w.add(ball("Planet", 6e24, 6e8), one, v3(0.0, far, 0.0) - centre, v3(-round, 0.0, 0.0) - drift);
    w.add_force(Force::Gravity);
    solid(&mut w);
    w.settle();
    let mut s = Scene::new(
        "Two stars and a planet",
        Topic::Gravity,
        "Nothing here is fixed. The stars circle a point between them, and the planet circles both. \
         Anchor the camera to a star to see how it looks from there.",
        w,
    );
    s.view = Observer::centre_of_mass(pair);
    s.observers = vec![one, two, planet, World::START];
    s.height = 6e11;
    s.traced = vec![one, two, planet];
    s.speed = 1.5e6;
    s
}

/// Name, mass, mean radius, and place and velocity relative to the Sun.
/// Masses and radii: JPL, Planetary Physical Parameters. Places and velocities
/// follow from JPL's Keplerian elements for 1800 to 2050 at noon on 1 January
/// 2027, with each orbit turned flat about the Sun, so that distances and
/// speeds stay true. `crates/scene/tests/solar_system.rs` works them out again.
const PLANETS: [(&str, f64, f64, V3, V3); 8] = [
    ("Mercury", 3.30103e23, 2.4394e6, v3(1.222120e10, -6.733507e10, 0.0), v3(38_310.145, 10_912.799, 0.0)),
    ("Venus", 4.86731e24, 6.0518e6, v3(-8.508706e10, 6.568352e10, 0.0), v3(-21_577.536, -27_879.552, 0.0)),
    ("Earth", 5.97217e24, 6.371e6, v3(-2.669429e10, 1.446620e11, 0.0), v3(-29_784.310, -5507.930, 0.0)),
    ("Mars", 6.41691e23, 3.3895e6, v3(-1.541086e11, 1.922311e11, 0.0), v3(-17_994.424, -13_087.918, 0.0)),
    ("Jupiter", 1.898125e27, 6.9911e7, v3(-5.976199e11, 5.287193e11, 0.0), v3(-8827.968, -9184.517, 0.0)),
    ("Saturn", 5.68317e26, 5.8232e7, v3(1.365198e12, 3.417947e11, 0.0), v3(-2864.678, 9348.588, 0.0)),
    ("Uranus", 8.68099e25, 2.5362e7, v3(1.286701e12, 2.604625e12, 0.0), v3(-6153.021, 2697.250, 0.0)),
    ("Neptune", 1.024092e26, 2.4622e7, v3(4.462319e12, 2.505155e11, 0.0), v3(-337.448, 5456.503, 0.0)),
];

fn solar_system() -> Scene {
    // Mercury and the Moon need short steps: this is 328 to a month.
    let mut w = World::new(Spacetime::Galilean, 7200.0);
    let sun = w.add(ball("Sun", 1.98841e30, 6.957e8), World::START, V3::ZERO, V3::ZERO);
    let mut all = vec![sun];
    for (name, mass, radius, r, v) in PLANETS {
        all.push(w.add(ball(name, mass, radius), sun, r, v));
    }
    let earth = all[3];
    // Relative to Earth: the real distance and speed on that day, from the main
    // terms of the theory of the Moon (Meeus, Astronomical Algorithms, 47).
    let (r, v) = (v3(-3.392891e8, -2.001575e8, 0.0), v3(457.680, -881.353, 0.0));
    let moon = w.add(ball("Moon", 7.346e22, 1.7374e6), earth, r, v);
    all.push(moon);
    w.add_force(Force::Gravity);
    solid(&mut w);
    w.settle();
    let mut s = Scene::new(
        "The solar system, to scale",
        Topic::Gravity,
        "Real masses, sizes and distances. The planets start where they were at noon on 1 January 2027, and gravity \
         alone moves them from there. The dots are drawn far too large: zoom in on one to see how small it really is. \
         Everything is laid flat, though the real orbits tilt by up to 7 degrees. Pull on a planet, or change the Sun's mass.",
        w,
    );
    s.view = sun.into();
    s.observers = vec![sun, earth, all[4], moon];
    s.height = 5.8e11;
    s.traced = all;
    s.speed = 2.5e6;
    s.looks = vec![
        Look::new("Sun to Mars", sun, 5.8e11, 2.5e6),
        Look::new("All planets", sun, 9.4e12, 3e7),
        Look::new("Earth and Moon", earth, 1e9, 2.5e5).trail(5e6),
        Look::new("Sky from Earth", earth, 8e11, 5e6).trail(7e7),
    ];
    s
}

fn platform() -> Scene {
    // Seen from above. The platform is free to turn, and nothing touches the ball.
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let disk = NewBody::new("Platform", 200.0, Solid::Disk { radius: 3.0 }).omega(1.2);
    let disk = w.add(disk, World::START, V3::ZERO, V3::ZERO);
    let thrown = w.add(ball("Ball", 0.2, 0.12), World::START, v3(-2.9, 0.0, 0.0), v3(2.4, 0.0, 0.0));
    let mut s = Scene::new(
        "Ball over a turning platform",
        Topic::Forces,
        "Seen from above. No force acts on the ball, and from the ground it goes straight. For a rider on \
         the platform it curves, and they need two extra accelerations that no object causes.",
        w,
    );
    s.view = Observer::turning_with(disk);
    s.observers = vec![disk, World::START, thrown];
    s.height = 7.5;
    s.traced = vec![thrown];
    s.speed = 0.5;
    s
}

/// The speed of light, as used by the fast scenes.
const C: f64 = 299_792_458.0;

fn fast(h: f64) -> World {
    World::new(Spacetime::Minkowski { c: C }, h)
}

fn light_clock() -> Scene {
    let mut w = fast(2e-11);
    let road = World::START;
    w.rename(road, "Road");
    // One metre apart. The second pair moves along its own mirrors at 0.6c.
    for (name, at, u) in
        [("Clock at rest", v3(0.0, -1.6, 0.0), 0.0), ("Moving clock", v3(-1.5, 0.4, 0.0), 0.6)]
    {
        let motion = V3::X * (u * C);
        let low = w.add_free(name, road, at, motion);
        let high = w.add_free(&format!("{name}, top"), road, at + V3::Y, motion);
        w.add_force(Force::Wall { anchor: low, normal: V3::Y, half: 0.4, bounce: 1.0 });
        w.add_force(Force::Wall { anchor: high, normal: -V3::Y, half: 0.4, bounce: 1.0 });
        // Straight up for whoever moves with the mirrors.
        let up = v3(u, (1.0f64 - u * u).sqrt(), 0.0) * 1e-27;
        w.add(NewBody::point(&format!("Light {}", if u == 0.0 { 1 } else { 2 }), 0.0), low, V3::ZERO, up);
    }
    let clock = w.find("Moving clock").unwrap();
    let lights: Vec<Id> = w.body_ids().collect();
    let mut s = Scene::new(
        "A clock made of light",
        Topic::Relativity,
        "Light bounces between two mirrors. In the moving clock it has farther to go, at the same speed, so \
         each tick takes longer. Now ride on the moving clock: the other one is slow.",
        w,
    );
    s.view = road.into();
    s.observers = vec![road, clock];
    s.centre = v3(0.8, 0.6, 0.0);
    s.height = 6.4;
    s.traced = lights;
    s.speed = 2.5e-9;
    s.lead = 3e-8;
    s
}

fn twins() -> Scene {
    // Distances in light-years would take years, so this trip is in seconds.
    let mut w = fast(1e-2);
    let home = w.add(ball("Twin at home", 70.0, 4e6), World::START, V3::ZERO, V3::ZERO);
    let away = w.add(ball("Travelling twin", 70.0, 4e6), World::START, v3(0.0, 3e7, 0.0), V3::X * (0.8 * C));
    let turn = w.add_free("Turning point", World::START, v3(4.0 * C, 3e7, 0.0), V3::ZERO);
    w.add_force(Force::Wall { anchor: turn, normal: -V3::X, half: 5e7, bounce: 1.0 });
    let mut s = Scene::new(
        "The twins",
        Topic::Relativity,
        "One twin stays. The other goes out at 0.8c and comes straight back. At home ten seconds pass, for \
         the traveller six. Purple numbers are their own clocks.",
        w,
    );
    s.view = home.into();
    s.observers = vec![home, away, World::START];
    s.centre = v3(2.0 * C, 0.0, 0.0);
    s.height = 1.6e9;
    s.traced = vec![away];
    s.lead = 12.0;
    s
}

fn lightning() -> Scene {
    // Two flashes at the same moment for the road, 6 m each side of the middle.
    let mut w = fast(1e-10);
    let road = World::START;
    w.rename(road, "Road");
    let train = w.add_free("Train", road, V3::ZERO, V3::X * (0.5 * C));
    let mut lights = vec![];
    for (name, x, to) in [("From the left", -6.0, 1.0), ("From the right", 6.0, -1.0)] {
        lights.push(w.add(NewBody::point(name, 0.0), road, v3(x, 0.0, 0.0), V3::X * (to * 1e-27)));
    }
    let mut s = Scene::new(
        "Two flashes, one moment?",
        Topic::Relativity,
        "For the road, both flashes start at time zero and meet in the middle. The train's rider also finds \
         that light moves at c both ways, so the right flash must have started first.",
        w,
    );
    for x in [-6.0, 6.0] {
        s.decorate(road, v3(x, -0.6, 0.0), DecorKind::Post { height: 1.2 });
    }
    s.view = road.into();
    s.observers = vec![road, train];
    s.height = 10.0;
    s.traced = lights;
    s.speed = 5e-9;
    s.lead = 4e-8;
    s
}

fn crash() -> Scene {
    let mut w = fast(1e-10);
    let light = w.add(ball("Light", 1.0, 0.25), World::START, v3(-3.0, 0.0, 0.0), V3::X * (0.8 * C));
    let heavy = w.add(ball("Heavy", 3.0, 0.4), World::START, v3(3.0, 0.0, 0.0), V3::X * (-0.5 * C));
    w.add_force(Force::Collisions { bounce: 0.6 });
    let mut s = Scene::new(
        "Collision near light speed",
        Topic::Relativity,
        "Energy and momentum are conserved together. The everyday bounce rule would send the light one back \
         faster than light. Some motion turns into rest mass: compare the masses before and after.",
        w,
    );
    s.observers = vec![World::START, light, heavy];
    s.height = 7.0;
    s.traced = vec![light, heavy];
    s.speed = 6e-9;
    s.lead = 6e-8;
    s
}

fn field() -> Scene {
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let charge = ball("Charge", 1.0, 0.15).charge(1.0);
    let charge = w.add(charge, World::START, v3(-1.0, 0.0, 0.0), v3(0.0, 2.0, 0.0));
    let rider = w.add_free("Moving observer", World::START, V3::ZERO, v3(1.0, 0.0, 0.0));
    let b = v3(0.0, 0.0, 2.0);
    w.add_force(Force::Field { anchor: World::START, e: V3::ZERO, b });
    solid(&mut w);
    let mut s = Scene::new(
        "Charge in a magnetic field",
        Topic::Magnetism,
        "The magnetic force is always sideways, so the speed never changes. For a moving observer the speed \
         does change: they find an electric field as well.",
        w,
    );
    s.observers = vec![World::START, rider, charge];
    s.height = 5.0;
    s.traced = vec![charge];
    s
}

fn ship() -> Scene {
    // Seen from above.
    let mut w = World::new(Spacetime::Galilean, 5e-3);
    let light = w.add_free("Lighthouse", World::START, V3::ZERO, V3::ZERO);
    let ship = w.add(ball("Ship", 5e4, 1.6), light, v3(-12.0, -6.0, 0.0), v3(3.0, 1.0, 0.0));
    let gull = w.add(ball("Gull", 1.0, 0.4), ship, v3(0.0, 4.0, 0.0), v3(-1.0, 1.0, 0.0));
    solid(&mut w);
    let mut s = Scene::new(
        "A gull, a ship and a lighthouse",
        Topic::Motion,
        "Seen from above. Where the gull is from the lighthouse is where the ship is from the lighthouse, \
         plus where the gull is from the ship.",
        w,
    );
    s.decorate(light, V3::ZERO, DecorKind::Post { height: 1.5 });
    s.view = light.into();
    s.observers = vec![light, ship, gull];
    s.height = 26.0;
    s.traced = vec![ship, gull];
    s
}

fn two_balls() -> Scene {
    let (mut w, earth, ground) = earth(1e-3);
    let dropped = w.add(ball("Dropped", 1.0, 0.4), ground, v3(-1.5, 30.0, 0.0), V3::ZERO);
    let thrown = w.add(ball("Thrown", 1.0, 0.4), ground, v3(1.5, 0.5, 0.0), v3(0.0, 15.0, 0.0));
    w.add_force(Force::Gravity);
    solid_ground(&mut w, ground);
    w.settle();
    let mut s = Scene::new(
        "One ball dropped, one thrown up",
        Topic::Motion,
        "Both balls accelerate downward at the same rate the whole time, even the one on its way up. So one \
         sees the other move at a steady speed.",
        w,
    );
    landscape(&mut s, ground);
    s.view = ground.into();
    s.observers = vec![ground, dropped, thrown];
    s.centre = v3(0.0, 15.0, 0.0);
    s.height = 38.0;
    s.traced = vec![dropped, thrown];
    s.system = System::new([dropped, thrown, earth]);
    s.speed = 0.5;
    s
}

fn astronauts() -> Scene {
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let a = w.add(ball("Light astronaut", 60.0, 0.4), World::START, v3(-4.0, 0.0, 0.0), v3(0.0, 0.4, 0.0));
    let b = w.add(ball("Heavy astronaut", 120.0, 0.5), World::START, v3(2.0, 0.0, 0.0), v3(0.0, -0.2, 0.0));
    w.add_force(Force::Spring { a, b, k: 40.0, rest: 1.0 });
    solid(&mut w);
    let mut s = Scene::new(
        "Two astronauts and an elastic cord",
        Topic::Forces,
        "The cord pulls both equally hard. The lighter astronaut accelerates twice as much.",
        w,
    );
    s.observers = vec![World::START, a, b];
    s.height = 7.0;
    s.traced = vec![a, b];
    s
}

fn towed() -> Scene {
    // Seen from above, on ice, so nothing else pushes.
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let ice = w.add_free("Ice", World::START, V3::ZERO, V3::ZERO);
    let truck = w.add_free("Truck", ice, V3::ZERO, v3(3.0, 0.0, 0.0));
    let sled = w.add(ball("Sled", 10.0, 0.4), ice, v3(-3.0, 0.0, 0.0), V3::ZERO);
    w.add_force(Force::Spring { a: sled, b: truck, k: 40.0, rest: 3.0 });
    solid(&mut w);
    let mut s = Scene::new(
        "Work depends on who measures it",
        Topic::Energy,
        "Seen from above, on ice. A truck tows a sled with a spring. From the ice, the truck does work on the \
         spring and sled. From the truck, its hook never moves, so it does none.",
        w,
    );
    for i in -4..=12 {
        s.decorate(ice, v3(3.0 * f64::from(i), -1.5, 0.0), DecorKind::Post { height: 0.0 });
    }
    s.view = ice.into();
    s.observers = vec![ice, truck, sled];
    s.centre = v3(3.0, 0.0, 0.0);
    s.height = 9.0;
    s.traced = vec![sled];
    s
}

fn bouncing() -> Scene {
    let (mut w, earth, ground) = earth(1e-3);
    let hook = w.add_marker("Hook", earth, v3(0.0, EARTH_RADIUS + 5.0, 0.0));
    let weight = w.add(ball("Weight", 2.0, 0.25), hook, v3(0.0, -1.2, 0.0), V3::ZERO);
    w.set_parent(weight, ground);
    w.add_force(Force::Gravity);
    w.add_force(Force::Spring { a: weight, b: hook, k: 40.0, rest: 1.2 });
    let medium = Medium { anchor: ground };
    w.add_force(Force::Drag { on: weight, medium, law: Drag::Linear { b: 0.4 } });
    solid_ground(&mut w, ground);
    w.settle();
    let mut s = Scene::new(
        "A weight bouncing in air",
        Topic::Energy,
        "Energy moves between motion, height and the spring, and the air slowly turns it into heat. The total \
         never changes.",
        w,
    );
    landscape(&mut s, ground);
    s.view = ground.into();
    s.observers = vec![ground, hook, weight];
    s.centre = v3(0.0, 3.2, 0.0);
    s.height = 6.0;
    s.system = System::new([weight, earth]);
    s
}

fn disc_and_hoop() -> Scene {
    let (mut w, earth, ground) = earth(1e-3);
    let mut round = vec![];
    for (name, x, solid) in
        [("Disc", -1.8, Solid::Disk { radius: 0.8 }), ("Hoop", 1.8, Solid::Hoop { radius: 0.8 })]
    {
        let hook = w.add_marker(&format!("{name} hook"), earth, v3(x, EARTH_RADIUS + 3.5, 0.0));
        let angle = 0.35;
        let rim = v3(0.0, 0.8, 0.0);
        let body = w.add(NewBody::new(name, 1.0, solid).angle(angle), hook, -turn(rim, angle), V3::ZERO);
        w.set_parent(body, ground);
        let rim = w.add_marker(&format!("{name} rim"), body, rim);
        w.add_force(Force::Pivot { a: rim, b: hook });
        round.push(body);
    }
    w.add_force(Force::Gravity);
    solid_ground(&mut w, ground);
    w.settle();
    let mut s = Scene::new(
        "A disc and a hoop, swinging",
        Topic::Rotation,
        "Same mass, same size, hung by the rim. The hoop has its mass farther from the middle, so it is \
         harder to turn and swings more slowly.",
        w,
    );
    landscape(&mut s, ground);
    s.view = ground.into();
    s.observers = vec![ground, round[0], round[1]];
    s.centre = v3(0.0, 2.6, 0.0);
    s.height = 5.0;
    s.traced = round.clone();
    s.system = System::new([round[0], round[1], earth]);
    s
}

fn skaters() -> Scene {
    // Seen from above, on ice.
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let a = w.add(ball("Red skater", 50.0, 0.3), World::START, v3(-2.5, 0.0, 0.0), v3(0.0, -1.0, 0.0));
    let b = w.add(ball("Blue skater", 50.0, 0.3), World::START, v3(2.5, 0.0, 0.0), v3(0.0, 1.0, 0.0));
    w.add_force(Force::Spring { a, b, k: 60.0, rest: 1.5 });
    solid(&mut w);
    let mut s = Scene::new(
        "Skaters pulling together",
        Topic::Rotation,
        "Seen from above, on ice. As the cord pulls the skaters in, they go round faster. Their angular \
         momentum stays the same.",
        w,
    );
    s.observers = vec![World::START, a, b];
    s.height = 7.0;
    s.traced = vec![a, b];
    s
}

fn beams() -> Scene {
    let (mut w, earth, ground) = earth(1e-3);
    let mut parts = vec![earth];
    for (name, x, left, right) in [("Beam A", -3.0, 4.0, 2.0), ("Beam B", 3.0, 3.0, 2.5)] {
        let hook = w.add_marker(&format!("{name} hook"), earth, v3(x, EARTH_RADIUS + 4.0, 0.0));
        let beam = w.add(NewBody::new(name, 2.0, Solid::rectangle(4.4, 0.16)), hook, V3::ZERO, V3::ZERO);
        w.set_parent(beam, ground);
        let middle = w.add_marker(&format!("{name} middle"), beam, V3::ZERO);
        w.add_force(Force::Pivot { a: middle, b: hook });
        parts.push(beam);
        for (side, arm, mass) in [("left", -1.0, left), ("right", 2.0, right)] {
            let end = w.add_marker(&format!("{name} {side} end"), beam, v3(arm, 0.0, 0.0));
            let radius = 0.18 * fs_core::math::cbrt(mass);
            let weight =
                w.add(ball(&format!("{mass} kg {side} {name}"), mass, radius), end, -V3::Y, V3::ZERO);
            w.set_parent(weight, ground);
            w.add_force(Force::Rod { a: weight, b: end, length: 1.0 });
            parts.push(weight);
        }
    }
    w.add_force(Force::Gravity);
    solid_ground(&mut w, ground);
    w.settle();
    let mut s = Scene::new(
        "Which beam stays level?",
        Topic::Rotation,
        "Each beam turns freely about its middle. It stays level when mass times distance is the same on both \
         sides.",
        w,
    );
    landscape(&mut s, ground);
    s.view = ground.into();
    s.observers = vec![ground];
    s.centre = v3(0.0, 3.2, 0.0);
    s.height = 6.5;
    s.system = System::new(parts);
    s
}

fn block(name: &str, mass: f64, width: f64, height: f64) -> NewBody {
    NewBody::new(name, mass, Solid::rectangle(width, height))
}

/// A hill falling to the right at `angle`, ending in flat ground. Returns the
/// directions down the hill and out of it.
fn hill(w: &mut World, ground: Id, angle: f64, surface: Surface) -> (V3, V3) {
    let normal = turn(V3::Y, -angle);
    w.add_force(Force::Floor { anchor: ground, normal, surface });
    w.add_force(Force::Floor { anchor: ground, normal: V3::Y, surface });
    (turn(V3::X, -angle), normal)
}

fn slope() -> Scene {
    let (mut w, earth, ground) = earth(1e-3);
    let angle = 25.0 * fs_core::math::PI / 180.0;
    let surface = Surface { bounce: 0.0, stick: 0.4, slide: 0.3 };
    let (down, up) = hill(&mut w, ground, angle, surface);
    let mut boxes = vec![];
    for (name, mass, size, far) in [("Light box", 1.0, 0.8, 7.0), ("Heavy box", 8.0, 1.2, 10.0)] {
        let at = up * (size / 2.0) - down * far;
        boxes.push(w.add(block(name, mass, size, size).angle(-angle), ground, at, V3::ZERO));
    }
    w.add_force(Force::Gravity);
    w.add_force(Force::Contact { between: None, surface });
    w.settle();
    let mut s = Scene::new(
        "Two boxes on a slope",
        Topic::Forces,
        "Friction is a share of how hard a box presses on the slope. A heavier box presses harder and is \
         harder to move, and the two cancel.",
        w,
    );
    s.view = ground.into();
    s.observers = vec![ground, boxes[0], boxes[1]];
    s.centre = v3(-3.0, 1.8, 0.0);
    s.height = 9.0;
    s.traced = boxes.clone();
    s.system = System::new([boxes[0], boxes[1], earth]);
    s
}

fn stack() -> Scene {
    let (mut w, earth, ground) = earth(1e-3);
    let surface = Surface { bounce: 0.1, stick: 0.6, slide: 0.5 };
    let mut parts = vec![earth];
    for (i, (name, mass)) in [("Bottom", 3.0), ("Middle", 2.0), ("Top", 1.0)].into_iter().enumerate() {
        let at = v3(0.0, i as f64 + 0.5, 0.0);
        parts.push(w.add(block(name, mass, 1.0, 1.0), ground, at, V3::ZERO));
    }
    let thrown = w.add(ball("Ball", 1.0, 0.3), ground, v3(-14.0, 0.3, 0.0), v3(6.6, 10.8, 0.0));
    parts.push(thrown);
    w.add_force(Force::Gravity);
    w.add_force(Force::Contact { between: None, surface });
    w.add_force(Force::Floor { anchor: ground, normal: V3::Y, surface });
    w.settle();
    let mut s = Scene::new(
        "A stack of boxes",
        Topic::Forces,
        "Each box is held up by the one below, so the pushes grow towards the ground. Then a ball arrives.",
        w,
    );
    s.view = ground.into();
    s.observers = parts[1..].iter().copied().chain([ground]).collect();
    s.centre = v3(-3.5, 2.6, 0.0);
    s.height = 9.0;
    s.traced = vec![thrown];
    s.system = System::new(parts);
    s
}

fn belt() -> Scene {
    let (mut w, earth, ground) = earth(1e-3);
    // A motor keeps the belt going, so it is held at constant velocity.
    let belt = w.add_free("Belt", ground, v3(0.0, 1.0, 0.0), v3(2.5, 0.0, 0.0));
    let crate_ = w.add(block("Crate", 5.0, 1.0, 1.0), ground, v3(-3.0, 1.5, 0.0), V3::ZERO);
    let surface = Surface { bounce: 0.0, stick: 0.4, slide: 0.25 };
    w.add_force(Force::Gravity);
    w.add_force(Force::Floor { anchor: belt, normal: V3::Y, surface });
    w.add_force(Force::Contact { between: None, surface });
    w.settle();
    let mut s = Scene::new(
        "A crate on a moving belt",
        Topic::Energy,
        "The crate is set down on a belt that is already moving, and slides until it keeps up. From the \
         ground, friction speeds the crate up. From the belt, friction stops it.",
        w,
    );
    s.view = ground.into();
    s.observers = vec![ground, belt, crate_];
    s.centre = v3(0.0, 2.0, 0.0);
    s.height = 6.0;
    s.traced = vec![crate_];
    s.system = System::new([crate_, earth]);
    s.speed = 0.5;
    s
}

fn bump() -> Scene {
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let a = w.add(ball("Red", 2.0, 0.4), World::START, v3(-4.0, 0.0, 0.0), v3(3.0, 0.0, 0.0));
    let b = w.add(ball("Blue", 1.0, 0.3), World::START, v3(1.5, 0.0, 0.0), v3(-1.0, 0.0, 0.0));
    w.add_force(Force::Contact { between: None, surface: Surface::smooth(0.5) });
    let mut s = Scene::new(
        "A bump that makes heat",
        Topic::Momentum,
        "The balls part at half the speed they met. Momentum is the same before and after. Some motion has \
         become heat, and every observer finds the same amount.",
        w,
    );
    s.observers = vec![World::START, a, b];
    s.centre = v3(0.5, 0.0, 0.0);
    s.height = 6.5;
    s.traced = vec![a, b];
    s.speed = 0.5;
    s
}

fn race() -> Scene {
    let (mut w, earth, ground) = earth(1e-3);
    let angle = 12.0 * fs_core::math::PI / 180.0;
    let surface = Surface { bounce: 0.0, stick: 0.6, slide: 0.5 };
    let (down, up) = hill(&mut w, ground, angle, surface);
    let mut racers = vec![];
    for (name, far, solid) in [
        ("Ball", 14.0, Solid::Sphere { radius: 0.5 }),
        ("Disc", 16.0, Solid::Disk { radius: 0.5 }),
        ("Hoop", 18.0, Solid::Hoop { radius: 0.5 }),
    ] {
        racers.push(w.add(NewBody::new(name, 1.0, solid), ground, up * 0.5 - down * far, V3::ZERO));
    }
    w.add_force(Force::Gravity);
    w.add_force(Force::Contact { between: None, surface });
    w.settle();
    let mut s = Scene::new(
        "Ball, disc and hoop, rolling",
        Topic::Rotation,
        "All start two metres apart. The more of its mass is at the rim, the more of its energy a body must \
         put into turning, and the slower it rolls down.",
        w,
    );
    s.view = ground.into();
    s.observers = vec![ground, racers[0], racers[1], racers[2]];
    s.centre = v3(-8.0, 1.6, 0.0);
    s.height = 13.5;
    s.traced = racers.clone();
    s.system = System::new(racers.into_iter().chain([earth]));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_builds_and_runs() {
        for p in PRESETS {
            let mut s = (p.build)();
            assert_eq!((s.title.as_str(), s.topic), (p.title, Some(p.topic)));
            s.world.run(200);
            for id in s.world.body_ids().collect::<Vec<_>>() {
                assert!(s.world.position(id).by(s.view.clone()).value.is_finite(), "{}", p.id);
            }
        }
    }
}
