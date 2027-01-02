//! What each scene of the shared space starts with. They differ only in what is
//! there and how far one looks: the space, its effects and its things are the
//! same. See docs/engine/space.md.

use super::examples::{self, Example};
use crate::icons::Icon;
use fs_core::constants::{EARTH_MASS, EARTH_RADIUS, NATURE, SUN_MASS};
use fs_core::math::{TAU, cos, sin};
use fs_core::{V3, v3};
use fs_space::{Body, Effect, Hold, Joint, Kind, NewBody, Shape};

const YEAR: f64 = 3.155_76e7;

/// A thing to drag in.
pub type Slot = (Icon, &'static str, Item);

#[derive(Clone, Copy)]
pub enum Item {
    Thing(fn() -> Body),
    String,
    Spring,
    Rod,
    Hinge,
    Starlight,
}

/// Light of a far star that crosses the scene, as some rays side by side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// The middle ray would pass here if nothing bent it.
    pub at: V3,
    pub way: V3,
    /// Metres from the first ray to the last.
    pub wide: f64,
}

use Item::Thing;

/// How a scene on the ground of the first thing is looked at. Its places are
/// measured from the origin, which lies on the ground.
#[derive(Clone, Copy)]
pub struct Ground {
    /// The middle of the view.
    pub middle: V3,
    /// Things move in an upright plane, and a flat view looks at that.
    pub upright: bool,
    pub props: Props,
}

/// What stands around and only shows where things are.
#[derive(Clone, Copy, PartialEq)]
pub enum Props {
    /// Someone who waits in the stands, at this place.
    Stands(V3),
    /// A round road of this radius.
    Bend(f64),
    /// What a string hangs from.
    Ceiling,
    /// Two roads.
    Crossing,
    /// A round valley on Mars.
    Basin,
}

pub struct Setup {
    pub about: &'static str,
    /// The thing to touch first, and what to do with it.
    pub hint: (&'static str, &'static str),
    pub things: Vec<(&'static str, NewBody)>,
    /// Those that show while the bar is closed.
    pub pins: &'static [&'static str],
    /// Strings and wheels.
    pub joints: Vec<Joint>,
    /// It takes place on the ground of the first thing.
    pub ground: Option<Ground>,
    /// Things go round the first one, and are seen from it.
    pub round: bool,
    /// A question from a book.
    pub example: Option<&'static Example>,
    /// What is seen, in metres from the middle.
    pub reach: f64,
    pub eye: [f64; 2],
    pub step: f64,
    /// Seconds in a second of watching.
    pub speed: f64,
    /// Everything starts in the level plane, and is seen from straight above.
    pub flat: bool,
    /// How far ahead effects are judged.
    pub ahead: f64,
    pub note: &'static str,
    /// The effect this scene is about.
    pub star: Effect,
    /// The clocks of things are shown from the start.
    pub clocks: bool,
    /// Seconds of watching that the paths behind things show.
    pub tail: f64,
    pub lights: Vec<Light>,
}

impl Setup {
    /// Out of the plane that a flat view shows.
    pub fn normal(&self) -> V3 {
        if self.ground.is_some_and(|g| g.upright) { V3::Z } else { V3::Y }
    }

    /// Whom everything is seen from at first.
    pub fn first_view(&self) -> Option<usize> {
        (self.ground.is_some() || self.round).then_some(0)
    }

    /// Yaw and pitch of a flat view.
    pub fn from(&self) -> [f64; 2] {
        if self.ground.is_some_and(|g| g.upright) { super::FROM_ASIDE } else { super::FROM_ABOVE }
    }
}

fn new(body: Body, at: V3, velocity: V3, turning: V3) -> NewBody {
    NewBody { velocity, turning, ..NewBody::new(body, at) }
}

/// On a circle about a mass at the origin, `turn` round it and tilted.
fn orbit(body: Body, about: f64, r: f64, turn: f64, tilt: f64) -> NewBody {
    let v = (NATURE.g * (about + body.mass) / r).sqrt();
    let along = v3(-sin(turn), 0.0, -cos(turn));
    let at = v3(cos(turn), 0.0, -sin(turn)) * r;
    new(body, at, along * (v * cos(tilt)) + V3::Y * (v * sin(tilt)), V3::ZERO)
}

/// So that the whole of it stays where it is.
fn at_rest(mut things: Vec<(&'static str, NewBody)>) -> Vec<(&'static str, NewBody)> {
    let all: f64 = things.iter().map(|t| t.1.body.mass).sum();
    let mean = |f: fn(&NewBody) -> V3| things.iter().map(|t| f(&t.1) * t.1.body.mass).sum::<V3>() / all;
    let (middle, drift) = (mean(|b| b.at), mean(|b| b.velocity));
    for (_, b) in &mut things {
        b.at -= middle;
        b.velocity -= drift;
    }
    things
}

fn charged(charge: f64) -> Body {
    Body { charge, ..Body::new(Kind::Ball, 0.1, 0.05) }
}

fn sun() -> Body {
    Body::new(Kind::Star, SUN_MASS, 6.957e8)
}

fn earth() -> Body {
    Body { gives: 0.94, air: 1.225, ..Body::new(Kind::Planet, EARTH_MASS, EARTH_RADIUS) }
}

#[cfg(test)]
pub fn lone_earth() -> NewBody {
    new(earth(), V3::ZERO, V3::ZERO, V3::ZERO)
}

fn giant() -> Body {
    Body { gives: 0.34, inertia: 0.22, ..Body::new(Kind::Planet, 5.683e26, 6.03e7) }
}

fn dead() -> Body {
    Body::new(Kind::Dead, 1.4 * SUN_MASS, 1.2e4)
}

/// Everything that can be put in any scene, in the same order everywhere.
pub const GROUPS: &[(&str, &[Slot])] = &[
    (
        "Everyday",
        &[
            (Icon::Ball, "Ball", Thing(|| charged(0.0))),
            (Icon::Tennis, "Tennis ball", Thing(tennis)),
            (Icon::Rock, "Stone", Thing(|| Body::new(Kind::Stone, 2.0, 0.06))),
            (Icon::Box, "Box", Thing(wooden)),
            (Icon::Hoop, "Wheel", Thing(lost_wheel)),
            (Icon::Car, "Car", Thing(car)),
            (Icon::Truck, "Truck", Thing(truck)),
        ],
    ),
    (
        "Ties",
        &[
            (Icon::String, "String", Item::String),
            (Icon::Spring, "Spring", Item::Spring),
            (Icon::Rod, "Rod", Item::Rod),
            (Icon::Pin, "Hinge", Item::Hinge),
        ],
    ),
    (
        "Charges",
        &[
            (Icon::Positive, "Ball with positive charge", Thing(|| charged(1e-6))),
            (Icon::Negative, "Ball with negative charge", Thing(|| charged(-1e-6))),
        ],
    ),
    (
        "Rocks",
        &[
            (Icon::Rock, "Rock", Thing(rock)),
            (Icon::Block, "Boulder", Thing(|| Body::new(Kind::Stone, 3.7e7, 15.0))),
            (Icon::Planet, "Small world", Thing(world)),
            (Icon::Rock, "Asteroid", Thing(|| Body::new(Kind::Stone, 9.4e20, 4.7e5))),
        ],
    ),
    (
        "Space",
        &[
            (Icon::Planet, "Planet", Thing(earth)),
            (Icon::Ringed, "Giant planet", Thing(giant)),
            (Icon::Star, "Star", Thing(sun)),
            (Icon::Dead, "Neutron star", Thing(dead)),
            (Icon::Hole, "Black hole", Thing(|| Body::hole(10.0 * SUN_MASS))),
        ],
    ),
    ("Light", &[(Icon::Beams, "Starlight", Item::Starlight)]),
];

/// All of them in a row.
pub fn slots() -> impl Iterator<Item = &'static Slot> {
    GROUPS.iter().flat_map(|g| g.1)
}

const FAR: &[&str] =
    &["Asteroid", "Planet", "Giant planet", "Star", "Neutron star", "Black hole", "Starlight"];
const NEAR: &[&str] =
    &["Ball", "Box", "Spring", "Ball with positive charge", "Ball with negative charge", "Stone"];
const ROCKS: &[&str] = &["Rock", "Boulder", "Small world"];
const EVERYDAY: &[&str] = &["Tennis ball", "Box", "Car", "String", "Spring"];

const TIES: &[&str] = &["Ball", "Box", "String", "Spring", "Rod", "Hinge"];

/// Regulation size and weight. The felt gives it more drag than a smooth ball.
fn tennis() -> Body {
    Body { bounce: 0.75, drag: 0.55, ..Body::new(Kind::Ball, 0.058, 0.0335) }
}

/// Of light wood.
fn wooden() -> Body {
    Body::new_box(9.6, v3(0.4, 0.3, 0.4))
}

fn car() -> Body {
    Body::car(1200.0, v3(4.4, 1.0, 1.8))
}

fn truck() -> Body {
    Body::car(3000.0, v3(6.6, 1.8, 2.4))
}

/// Of the rover Curiosity, as the book has it.
fn lost_wheel() -> Body {
    Body::new(Kind::Wheel, 5.0, 0.25)
}

fn rock() -> Body {
    Body::new(Kind::Stone, 4.6e6, 8.0)
}

/// About as large and heavy as the asteroid Bennu.
fn world() -> Body {
    Body { gives: 0.0, inertia: 0.4, ..Body::new(Kind::Planet, 7.33e10, 245.0) }
}

pub fn planets() -> Setup {
    let planet = |mass: f64, radius: f64| Body { gives: 0.9, ..Body::new(Kind::Planet, mass, radius) };
    let round = |body, r: f64, turn: f64, tilt: f64| orbit(body, SUN_MASS, r, turn, tilt);
    let mut mercury = round(planet(3.301e23, 2.44e6), 4.6e10, 0.4, 0.122);
    // At its closest to the Sun, where it is fastest.
    mercury.velocity *= (1.0f64 + 0.2056).sqrt();
    let turning = V3::Y * 7.29e-5;
    let things = vec![
        ("Sun", new(sun(), V3::ZERO, V3::ZERO, V3::Y * 2.87e-6)),
        ("Mercury", mercury),
        ("Venus", round(planet(4.867e24, 6.05e6), 1.082e11, 2.3, 0.059)),
        ("Earth", NewBody { turning, ..round(earth(), 1.496e11, 4.0, 0.0) }),
        ("Mars", NewBody { turning, ..round(planet(6.417e23, 3.39e6), 2.279e11, 5.5, 0.032) }),
    ];
    Setup {
        about: "Everything here pulls on everything else, and nothing is on rails. Drag in a black hole, a \
                star or another planet and see who survives. Under Effects you see which rules of nature \
                matter here, and can switch each of them off.",
        hint: ("Earth", "Drag a black hole from below to somewhere near"),
        things: at_rest(things),
        pins: FAR,
        joints: vec![],
        ground: None,
        round: false,
        example: None,
        reach: 2.4e11,
        eye: [0.45, 0.75],
        step: 2e4,
        speed: 0.08 * YEAR,
        ahead: 10.0 * YEAR,
        note: "How large is an effect?",
        flat: false,
        star: Effect::Relativity,
        clocks: false,
        tail: 8.0,
        lights: vec![],
    }
}

pub fn dead_stars() -> Setup {
    let (a, e) = (4e6, 0.6);
    let near = a * (1.0 - e);
    let v = (NATURE.g * 2.8 * SUN_MASS * (1.0 + e) / near).sqrt();
    let turning = V3::Y * 200.0;
    let things = vec![
        ("Blue star", new(dead(), V3::X * (-0.5 * near), V3::Z * (0.5 * v), turning)),
        ("Other star", new(dead(), V3::X * (0.5 * near), V3::Z * (-0.5 * v), turning)),
    ];
    Setup {
        about: "Two neutron stars, each heavier than the Sun and only 24 km wide. By Newton's rule each \
                would draw the same oval for ever. Watch how the ovals turn. Switch relativity off \
                and press Compare with nature: outlines show where the stars really would be.",
        hint: ("Blue star", "Open Effects and switch Relativity off"),
        things,
        pins: FAR,
        joints: vec![],
        ground: None,
        round: false,
        example: None,
        reach: 4.6e6,
        eye: [0.3, 0.95],
        step: 0.012,
        speed: 1.4,
        ahead: 100.0,
        note: "Relativity, the first step beyond Newton",
        flat: false,
        star: Effect::Relativity,
        clocks: false,
        tail: 8.0,
        lights: vec![],
    }
}

pub fn bulge() -> Setup {
    let planet = giant();
    // It spins about an axis that leans, so that the moons do not go round its middle.
    let axis = v3(sin(0.45), cos(0.45), 0.0);
    let moon = |r: f64, turn: f64| {
        orbit(Body { gives: 0.0, ..Body::new(Kind::Planet, 4e19, 2.5e6) }, planet.mass, r, turn, 0.0)
    };
    let things = vec![
        ("Planet", new(planet, V3::ZERO, V3::ZERO, axis * (TAU / 38_000.0))),
        ("Inner moon", moon(1.05e8, 0.3)),
        ("Outer moon", moon(1.5e8, 2.6)),
    ];
    Setup {
        about: "This planet turns once in ten and a half hours, as Saturn does, and that makes it wide \
                around its middle. The extra belt pulls the moons sideways, so the planes of their orbits \
                swing round. Switch the bulge off, and they stop.",
        hint: ("Planet", "Open Effects and switch the bulge off"),
        things: at_rest(things),
        pins: FAR,
        joints: vec![],
        ground: None,
        round: false,
        example: None,
        reach: 1.65e8,
        eye: [0.35, 0.3],
        step: 600.0,
        speed: 5e4,
        ahead: 60.0 * 86_400.0,
        note: "Spinning makes things wide",
        flat: false,
        star: Effect::Bulge,
        clocks: false,
        tail: 8.0,
        lights: vec![],
    }
}

pub fn floating() -> Setup {
    let at = |x: f64, y: f64, z: f64, v: V3| (v3(x, y, z), v);
    let put = |body, (at, v): (V3, V3)| new(body, at, v, V3::ZERO);
    let things = vec![
        ("Red ball", put(charged(1e-6), at(-0.35, 0.1, 0.0, v3(0.0, 0.03, 0.2)))),
        ("Blue ball", put(charged(-1e-6), at(0.3, 0.0, 0.1, v3(0.0, -0.03, -0.2)))),
        ("Ball", put(charged(0.0), at(0.75, 0.3, -0.2, v3(-0.09, -0.03, 0.02)))),
        ("Stone", put(Body::new(Kind::Stone, 2.0, 0.06), at(0.0, -0.4, 0.0, v3(0.0, 0.02, 0.0)))),
    ];
    Setup {
        about: "Things that float inside a space station. Balls with charge pull and push each other from \
                afar, and all of them bounce. They have gravity too, but look under Effects: it is far too \
                weak to matter here, so it was left out.",
        hint: ("Red ball", "Drag it, or drag more from below"),
        things,
        pins: NEAR,
        joints: vec![],
        ground: None,
        round: false,
        example: None,
        reach: 1.0,
        eye: [0.35, 0.35],
        step: 0.01,
        speed: 1.0,
        ahead: 60.0,
        note: "How large is an effect?",
        flat: false,
        star: Effect::Electric,
        clocks: false,
        tail: 8.0,
        lights: vec![],
    }
}

pub fn small_world() -> Setup {
    let ground = world();
    let round = orbit(rock(), ground.mass, 330.0, 0.8, 0.3);
    let up = |turn: f64, high: f64| v3(cos(turn), sin(turn), 0.25).normalize() * (253.0 + high);
    let fall = |turn, high| new(rock(), up(turn, high), V3::ZERO, V3::ZERO);
    let things = vec![
        ("Small world", new(ground, V3::ZERO, V3::ZERO, V3::Y * 4.06e-4)),
        ("Rock", round),
        ("Falling rock", fall(1.9, 90.0)),
        ("Other rock", fall(0.9, 140.0)),
    ];
    Setup {
        about: "A world only 500 metres across, as heavy as the asteroid Bennu. Its pull is so weak that a \
                gentle push sends a rock right round it. Rocks that fall bounce, rub and roll until the \
                ground carries them along. Take one and give it a push with its arrow.",
        hint: ("Rock", "Tap it, then pull the tip of its arrow"),
        things: at_rest(things),
        pins: ROCKS,
        joints: vec![],
        ground: None,
        round: false,
        example: None,
        reach: 420.0,
        eye: [0.4, 0.3],
        step: 4.0,
        speed: 480.0,
        ahead: 12.0 * 3600.0,
        note: "How large is an effect?",
        flat: false,
        star: Effect::Friction,
        clocks: false,
        tail: 8.0,
        lights: vec![],
    }
}

/// Balls on nothing at all: like a table for pool, but without the table.
pub fn pool() -> Setup {
    let ball = |mass: f64| Body { bounce: 0.95, ..Body::new(Kind::Ball, mass, 0.05) };
    let names = ["Ball 1", "Ball 2", "Ball 3", "Ball 4", "Ball 5", "Ball 6"];
    let mut things = vec![("White ball", new(ball(0.17), v3(-0.6, 0.0, 0.012), V3::X * 0.8, V3::ZERO))];
    let mut names = names.into_iter();
    for row in 0..3 {
        for k in 0..=row {
            // Just apart, so that one is hit after the other.
            let at = v3(0.1 + 0.0885 * f64::from(row), 0.0, 0.102 * (f64::from(k) - 0.5 * f64::from(row)));
            things.push((names.next().expect("six"), new(ball(0.17), at, V3::ZERO, V3::ZERO)));
        }
    }
    Setup {
        about: "Seven balls that float in one plane, seen from straight above. Pull the arrow of the white \
                ball to aim, and rewind to try another shot. However they scatter, their momentum together \
                stays what the white ball brought.",
        hint: ("White ball", "Tap it, then pull the tip of its arrow"),
        things,
        pins: NEAR,
        joints: vec![],
        ground: None,
        round: false,
        example: None,
        reach: 1.3,
        eye: [0.0, 1.2],
        step: 0.01,
        speed: 1.0,
        ahead: 60.0,
        note: "How large is an effect?",
        flat: true,
        star: Effect::Loss,
        clocks: false,
        tail: 8.0,
        lights: vec![],
    }
}

/// The orbit that Moore found and Chenciner and Montgomery proved: three alike
/// that follow each other along an eight.
pub fn eight() -> Setup {
    let far = 1.0e11;
    let fast = (NATURE.g * SUN_MASS / far).sqrt();
    let at = v3(0.970_004_36, 0.0, 0.243_087_53) * far;
    let v = v3(-0.932_407_37, 0.0, 0.864_731_46) * fast;
    let star = |at, velocity| new(sun(), at, velocity, V3::ZERO);
    let things = vec![
        ("First star", star(at, v * -0.5)),
        ("Second star", star(-at, v * -0.5)),
        ("Third star", star(V3::ZERO, v)),
    ];
    Setup {
        about: "Three stars like the Sun, all as heavy as each other, chase each other along an eight. \
                Almost every other start ends with one star thrown out. Pull one a little aside and see. \
                Switch the net on to see how they bend space and time.",
        hint: ("Third star", "Drag it a little aside"),
        things,
        pins: FAR,
        joints: vec![],
        ground: None,
        round: false,
        example: None,
        reach: 1.9e11,
        eye: [0.0, 1.2],
        step: 2e4,
        speed: 2.5e6,
        ahead: 3e7,
        note: "Bent spacetime",
        flat: true,
        star: Effect::Relativity,
        clocks: false,
        tail: 8.0,
        lights: vec![],
    }
}

/// The pull at the ground that the book uses, in m/s².
pub const PULL: f64 = 9.8;

/// The real Earth, round and with a middle that pulls, not a flat floor. It is
/// made as heavy as 9.80 m/s² at its ground asks for, and does not turn.
fn ground() -> (&'static str, NewBody) {
    let mass = PULL * EARTH_RADIUS * EARTH_RADIUS / NATURE.g;
    ("Earth", new(Body { mass, ..earth() }, V3::Y * -EARTH_RADIUS, V3::ZERO, V3::ZERO))
}

/// On the ground, in the world of the book.
fn on_ground(body: (&'static str, NewBody), props: Props, middle: V3, example: &'static Example) -> Setup {
    let upright = !matches!(props, Props::Bend(_) | Props::Crossing);
    Setup {
        about: example.about,
        hint: example.hint,
        things: vec![ground(), body],
        pins: EVERYDAY,
        joints: vec![],
        ground: Some(Ground { middle, upright, props }),
        round: false,
        example: Some(example),
        reach: 1.0,
        eye: [0.35, 0.22],
        step: 0.01,
        speed: 1.0,
        ahead: 10.0,
        note: example.note,
        flat: true,
        star: Effect::Air,
        clocks: false,
        tail: 8.0,
        lights: vec![],
    }
}

/// OpenStax University Physics, volume 1, section 4.3.
pub fn stands() -> Setup {
    // 30 m/s at 45°.
    let v = 30.0 * 0.5f64.sqrt();
    let ball = new(tennis(), V3::ZERO, v3(v, v, 0.0), V3::ZERO);
    // The hand that hits it is at the height from which the book counts.
    let up = V3::Y * examples::HAND;
    let ball = NewBody { at: up, ..ball };
    let spectator = v3(80.4, examples::HAND + 10.0, 0.0);
    let props = Props::Stands(spectator);
    // On a phone the catch stays clear of the buttons on the right.
    let middle = v3(44.0, 11.0, 0.0);
    Setup { reach: 76.0, ..on_ground(("Tennis ball", ball), props, middle, &examples::STANDS) }
}

/// A car on the ground, as deep in its tyres as its weight presses it, and as much
/// lower as the ground curves away.
fn on_wheels(car: Body, at: V3, velocity: V3) -> NewBody {
    let high = car.stands() - 0.03 * PULL / 9.8 - 0.5 * at.length_squared() / EARTH_RADIUS;
    NewBody { velocity, lies: [velocity.normalize(), V3::Y], ..NewBody::new(car, at + V3::Y * high) }
}

/// The same book, section 6.3.
pub fn bend() -> Setup {
    let far = 500.0;
    let car = Body { mass: 900.0, rolls: 0.0, ..car() };
    // It leans out of the bend and stands a little askew in it from the first moment,
    // as it does after some seconds of driving round.
    let mut car = on_wheels(car, v3(far - 0.054, 0.0, 0.0), V3::Z * -25.0);
    let ahead = v3(0.002_66, 0.0, -1.0).normalize();
    let up = v3(0.005_78, 1.0, 0.0);
    car.lies = [ahead, (up - ahead * ahead.dot(up)).normalize()];
    car.turning = V3::Y * (25.0 / far);
    let hook = V3::Y * EARTH_RADIUS;
    let road = Joint::new(1, 0, hook, Hold::Wheels { bend: far });
    Setup {
        reach: 620.0,
        joints: vec![road],
        eye: [0.35, 0.7],
        step: 0.02,
        speed: 5.0,
        ahead: 60.0,
        star: Effect::Friction,
        ..on_ground(("Car", car), Props::Bend(far), V3::ZERO, &examples::BEND)
    }
}

/// The same book, section 8.3.
pub fn swing() -> Setup {
    let (length, angle) = (1.0, TAU / 12.0);
    let ball = Body::new(Kind::Stone, 0.5, 0.025);
    let hang = v3(0.0, 2.4, 0.0);
    // A thin steel wire, as long as the book says while it holds the ball there.
    let stiff = 2.5e4;
    let slack = length - ball.mass * PULL * cos(angle) / stiff;
    let at = hang + v3(-sin(angle), -cos(angle), 0.0) * length;
    let hook = V3::Y * EARTH_RADIUS + hang;
    // Steel that thin bears about this much.
    let string = Joint { most: 60.0, ..Joint::new(1, 0, hook, Hold::String { length: slack, stiff }) };
    Setup {
        reach: 1.15,
        joints: vec![string],
        eye: [0.35, 0.15],
        ..on_ground(
            ("Ball on a string", new(ball, at, V3::ZERO, V3::ZERO)),
            Props::Ceiling,
            v3(0.0, 1.75, 0.0),
            &examples::SWING,
        )
    }
}

/// The same book, section 15.4. A bar on a hinge, half as long again, swings along.
pub fn measure() -> Setup {
    // As heavy as the answer of the book says that this region is.
    let pull = 9.8281;
    let (length, angle) = (0.75, 2.5 * TAU / 360.0);
    let way = v3(-sin(angle), -cos(angle), 0.0);
    let hang = v3(-0.25, 2.0, 0.0);
    let ball = Body::new(Kind::Ball, 1.0, 0.04);
    // So stiff that a heavier ball hardly makes it longer.
    let stiff = 4e5;
    let slack = length - ball.mass * pull * cos(angle) / stiff;
    let down = V3::Y * EARTH_RADIUS;
    let rod = Joint { most: 400.0, ..Joint::new(1, 0, down + hang, Hold::Rod { length: slack, stiff }) };
    // It hangs by its very end.
    let size = v3(0.05, 1.5 * length, 0.02);
    let (bar, side) = (Body::new_box(1.0, size), hang + V3::X * 0.55);
    let arm = -way * (0.5 * size.y);
    let hinge = Joint { most: 400.0, ..Joint::hinge([2, 0], down + side, arm, V3::Z * (0.3 * size.y), 4e4) };
    let lies = [v3(cos(angle), -sin(angle), 0.0), -way];
    let ball = new(ball, hang + way * length, V3::ZERO, V3::ZERO);
    let mut setup = Setup {
        reach: 0.95,
        joints: vec![rod, hinge],
        eye: [0.35, 0.15],
        pins: TIES,
        star: Effect::Gravity,
        ..on_ground(("Ball on a rod", ball), Props::Ceiling, v3(0.0, 1.45, 0.0), &examples::MEASURE)
    };
    setup.things[0].1.body.mass *= pull / PULL;
    setup.things.push(("Bar on a hinge", NewBody { lies, ..NewBody::new(bar, side - arm) }));
    setup
}

/// The same book, section 9.5. East is to the right, and north is up.
pub fn crash() -> Setup {
    let (east, north) = (60.0 / 3.6, 40.0 / 3.6);
    // Their middles would be at the crossing at the same moment.
    let time = 2.2;
    let car = on_wheels(Body { rolls: 0.0, ..car() }, V3::X * (-east * time), V3::X * east);
    let truck = on_wheels(Body { rolls: 0.0, ..truck() }, V3::Z * (north * time), V3::Z * -north);
    let mut setup = on_ground(("Truck", truck), Props::Crossing, v3(3.0, 0.0, 0.0), &examples::CRASH);
    setup.things.push(("Car", car));
    Setup { reach: 34.0, eye: [0.5, 0.6], ahead: 20.0, star: Effect::Friction, ..setup }
}

/// The same book, section 11.1.
pub fn wheel() -> Setup {
    let (pull, radius) = (3.71, 3.3895e6);
    let (deep, wide) = (30.0, 100.0);
    // The book has nothing brake it.
    let wheel = Body { rolls: 0.0, ..lost_wheel() };
    let turn = TAU / 2.0 / wide;
    // Its middle, when it touches the side of the basin so far out.
    let middle = |x: f64| {
        let slope = 0.5 * deep * turn * sin(x * turn);
        let ground = v3(x, 0.5 * deep * (1.0 - cos(x * turn)), 0.0);
        ground + v3(-slope, 1.0, 0.0).normalize() * wheel.radius
    };
    let (mut low, mut high) = (0.0, wide);
    for _ in 0..60 {
        let x = 0.5 * (low + high);
        if middle(x).y < examples::BASIN + wheel.radius { low = x } else { high = x }
    }
    // The air of Mars is as thin as ours 35 km up.
    let shape = Shape::Bowl { deep, wide };
    let mass = pull * radius * radius / NATURE.g;
    let mars = Body { shape, air: 0.020, friction: 0.8, ..Body::new(Kind::Planet, mass, radius) };
    let wheel = NewBody::new(wheel, middle(low));
    let mut setup = on_ground(("Wheel", wheel), Props::Basin, v3(13.0, 13.0, 0.0), &examples::WHEEL);
    setup.things[0] = ("Mars", NewBody::new(mars, V3::Y * (deep - radius)));
    Setup { reach: 76.0, eye: [0.5, 0.45], speed: 2.0, ahead: 30.0, star: Effect::Friction, ..setup }
}

/// The same book, section 13.4.
pub fn station() -> Setup {
    let radius = 6.36e6;
    let earth = Body { mass: 5.96e24, radius, ..earth() };
    let station = Body { friction: 0.5, ..Body::new(Kind::Ball, 4.2e5, 30.0) };
    // As steep over the equator as the real one goes.
    let round = orbit(station, earth.mass, radius + 4.0e5, 1.2, 0.901);
    let things = vec![("Earth", new(earth, V3::ZERO, V3::ZERO, V3::Y * 7.292e-5)), ("Space station", round)];
    Setup {
        about: examples::STATION.about,
        hint: examples::STATION.hint,
        things: at_rest(things),
        pins: FAR,
        joints: vec![],
        ground: None,
        round: true,
        example: Some(&examples::STATION),
        reach: 7.8e6,
        eye: [0.35, 0.3],
        step: 4.0,
        speed: 400.0,
        ahead: 4.0 * 3600.0,
        note: examples::STATION.note,
        flat: false,
        star: Effect::Gravity,
        clocks: false,
        tail: 8.0,
        lights: vec![],
    }
}

/// Round the Sun alone, in nature and by Newton's rule.
fn round_the_sun(example: &'static Example, things: Vec<(&'static str, NewBody)>) -> Setup {
    Setup {
        about: example.about,
        hint: example.hint,
        things,
        pins: FAR,
        joints: vec![],
        ground: None,
        round: true,
        example: Some(example),
        reach: 8.2e10,
        eye: [0.45, 0.75],
        step: 4e4,
        speed: 1.2e7,
        ahead: 10.0 * YEAR,
        note: example.note,
        flat: true,
        star: Effect::Relativity,
        clocks: false,
        tail: 8.0,
        lights: vec![],
    }
}

/// OpenStax Astronomy, section 24.3. Mercury has the Sun for itself.
pub fn mercury() -> Setup {
    let (a, e) = (5.790_9e10, 0.205_63);
    let body = Body::new(Kind::Planet, 3.301e23, 2.44e6);
    // From where it is farthest, so that the first closest point is found like all others.
    let far = a * (1.0 + e);
    let v = (NATURE.g * (SUN_MASS + body.mass) * (1.0 - e) / far).sqrt();
    let sun = NewBody::new(sun(), V3::ZERO);
    let mercury = new(body, V3::X * far, V3::Z * -v, V3::ZERO);
    let things = at_rest(vec![("Sun", sun), ("Mercury", mercury)]);
    // The last round only, so that the first ones do not hide how the oval turns.
    Setup { tail: 0.6, ..round_the_sun(&examples::OVAL, things) }
}

/// The same section. The middle ray just clears the edge of the Sun.
pub fn starlight() -> Setup {
    let sun = sun();
    let edge = 1.0001 * sun.radius;
    let light = Light { at: v3(-2.4e9, 0.0, -edge), way: V3::X, wide: 2.0 * sun.radius };
    let setup = round_the_sun(&examples::STARLIGHT, vec![("Sun", new(sun, V3::ZERO, V3::ZERO, V3::ZERO))]);
    Setup { reach: 3.0e9, step: 60.0, speed: 3600.0, ahead: 86_400.0, lights: vec![light], ..setup }
}

/// The same book, section 24.4.
pub fn clocks() -> Setup {
    let round = |r: f64, turn: f64, tilt: f64| {
        let ball = Body { friction: 0.5, ..Body::new(Kind::Ball, 4.2e5, 30.0) };
        orbit(ball, EARTH_MASS, r, turn, tilt)
    };
    let things = vec![
        ("Earth", new(earth(), V3::ZERO, V3::ZERO, V3::Y * 7.292e-5)),
        ("GPS satellite", round(EARTH_RADIUS + 2.0e7, 2.6, 0.96)),
        ("Space station", round(EARTH_RADIUS + 4.0e5, 1.2, 0.901)),
    ];
    Setup {
        reach: 3.1e7,
        eye: [0.35, 0.3],
        step: 60.0,
        speed: 7200.0,
        ahead: 86_400.0,
        flat: false,
        clocks: true,
        ..round_the_sun(&examples::CLOCKS, at_rest(things))
    }
}
