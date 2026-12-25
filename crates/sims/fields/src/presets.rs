//! Field scenes to start from. y is up, and lengths are in metres.

use crate::eye::Loop;
use crate::lab::{Battery, Kind, Lab, NewThing, Rule};
use crate::maxwell::{Antenna, Cloud, Edge, Grid};
use crate::mesh::Mesh;
use fs_core::math::TAU;
use fs_core::{V3, v3};

const X: V3 = V3::X;
const Y: V3 = V3::Y;
const Z: V3 = V3::Z;
/// Weight at the ground, pointing down.
pub const DOWN: V3 = v3(0.0, -9.8, 0.0);

/// A scene and how to look at it.
#[derive(Clone, Debug)]
pub struct Setting {
    pub lab: Lab,
    pub about: &'static str,
    /// The closed surface and loop that laws are tested on.
    pub probe: Option<Loop>,
    pub centre: V3,
    /// Radius of what should be in view.
    pub reach: f64,
    /// Seconds of the scene in a second of watching.
    pub speed: f64,
}

/// A small charged ball, as the app adds them.
pub fn small_ball(name: &str, charge: f64) -> NewThing {
    NewThing::charge(name, charge, 0.04)
}

pub fn bar_magnet(name: &str) -> NewThing {
    // A neodymium magnet: about a million amperes per metre.
    NewThing::new(name, Kind::Magnet { radius: 0.06, half: 0.12, current: 2.4e5 }).axis(Y)
}

pub fn closed_coil(name: &str) -> NewThing {
    let kind = Kind::Circuit {
        radius: 0.12,
        half: 0.02,
        turns: 300.0,
        ohms: 2.0,
        battery: Battery::default(),
        linked: 0.0,
    };
    NewThing::new(name, kind).axis(Y)
}

pub fn fed_coil(name: &str) -> NewThing {
    NewThing::new(name, Kind::Coil { radius: 0.2, half: 0.08, turns: 100.0, current: 5.0 }).axis(Y)
}

pub fn metal_ball(name: &str) -> NewThing {
    NewThing::new(name, Kind::Metal { mesh: Mesh::ball(0.16, 3), rule: Rule::Charge(0.0) })
}

pub fn long_wire(name: &str) -> NewThing {
    NewThing::new(name, Kind::Wire { current: 10.0 }).axis(Z)
}

pub fn charges() -> Setting {
    let mut lab = Lab::new(2e-3);
    lab.add(small_ball("Red", 1e-6).at(X * -0.4));
    lab.add(small_ball("Blue", -1e-6).at(X * 0.4));
    lab.add(small_ball("Loose", 2e-8).at(v3(-0.25, 0.3, 0.1)).free(0.002));
    Setting {
        lab,
        about: "Lines leave positive charge and end on negative charge. The loose ball starts along a line, but \
                does not stay on it.",
        probe: None,
        centre: V3::ZERO,
        reach: 0.9,
        speed: 0.5,
    }
}

pub fn bubble() -> Setting {
    let mut lab = Lab::new(2e-3);
    lab.add(small_ball("Red", 1e-6).at(v3(-0.3, 0.0, 0.0)));
    lab.add(small_ball("Yellow", 5e-7).at(v3(0.1, 0.25, 0.1)));
    lab.add(small_ball("Blue", -1e-6).at(v3(0.6, -0.1, 0.0)));
    Setting {
        lab,
        about: "Drag the bubble. The flux through it depends only on the charge inside, wherever that is.",
        probe: Some(Loop { centre: v3(-0.3, 0.0, 0.0), normal: Y, radius: 0.22 }),
        centre: X * 0.1,
        reach: 0.8,
        speed: 1.0,
    }
}

pub fn cage() -> Setting {
    let mut lab = Lab::new(2e-3);
    let mesh = Mesh::cuboid(v3(0.6, 0.6, 0.6), 5);
    lab.add(NewThing::new("Box", Kind::Metal { mesh, rule: Rule::Charge(0.0) }));
    lab.add(small_ball("Red", 1e-6).at(v3(-0.65, 0.15, 0.1)).moving(v3(0.0, 0.0, 0.1)));
    Setting {
        lab,
        about: "Charge moves over the metal until no field is left inside. Lines meet the metal at right angles.",
        probe: None,
        centre: X * -0.1,
        reach: 0.9,
        speed: 1.0,
    }
}

pub fn capacitor() -> Setting {
    let mut lab = Lab::new(2e-3);
    for (name, side, volts) in [("Upper plate", 0.5, 500.0), ("Lower plate", -0.5, -500.0)] {
        let kind = Kind::Metal { mesh: Mesh::plate(0.5, 6), rule: Rule::Volts(volts) };
        lab.add(NewThing::new(name, kind).at(Y * (side * 0.12)).axis(Y));
    }
    Setting {
        lab,
        about: "Two round plates on a battery. The field between them is even, and spreads at the edges.",
        probe: None,
        centre: V3::ZERO,
        reach: 0.7,
        speed: 1.0,
    }
}

pub fn bottle() -> Setting {
    let mut lab = Lab::new(4e-9);
    for (name, side) in [("Left coil", -0.5), ("Right coil", 0.5)] {
        let kind = Kind::Coil { radius: 0.3, half: 0.05, turns: 100.0, current: 1000.0 };
        lab.add(NewThing::new(name, kind).at(X * side).axis(X));
    }
    let u = v3(5e4, 0.0, 9e4);
    lab.add(NewThing::charge("Proton", 1.602e-19, 0.012).free(1.673e-27).at(Y * 0.05).moving(u));
    lab.add(NewThing::new("Moving observer", Kind::Mark).moving(X * 4e4));
    Setting {
        lab,
        about: "A proton winds along the field and turns back where the lines crowd. Its speed never changes.",
        probe: None,
        centre: V3::ZERO,
        reach: 0.8,
        speed: 2e-6,
    }
}

pub fn wires() -> Setting {
    let mut lab = Lab::new(2e-3);
    lab.add(NewThing::new("Left wire", Kind::Wire { current: 10.0 }).at(X * -0.25).axis(Y));
    lab.add(NewThing::new("Right wire", Kind::Wire { current: 5.0 }).at(X * 0.25).axis(Y));
    Setting {
        lab,
        about: "The field circles each wire. Added up around the loop, it counts only the current that passes \
                through.",
        probe: Some(Loop { centre: X * -0.25, normal: Y, radius: 0.2 }),
        centre: V3::ZERO,
        reach: 0.7,
        speed: 1.0,
    }
}

pub fn falling_magnet() -> Setting {
    let mut lab = Lab::new(1e-3);
    lab.gravity(DOWN);
    lab.add(bar_magnet("Magnet").at(Y * 0.55).free(0.3));
    for i in 0..4 {
        let coil = lab.add(closed_coil(&format!("Coil {}", i + 1)).at(Y * (0.15 - 0.2 * f64::from(i))));
        // Thin wire, or the first coil would all but catch the magnet.
        let mut kind = lab.kind(coil).clone();
        if let Kind::Circuit { ohms, .. } = &mut kind {
            *ohms = 60.0;
        }
        lab.set_kind(coil, kind);
    }
    Setting {
        lab,
        about: "The magnet drives a current in each coil it passes. Each current pushes back, and warms its coil.",
        probe: None,
        centre: Y * -0.05,
        reach: 0.8,
        speed: 0.2,
    }
}

pub fn magnet_and_coil() -> Setting {
    let mut lab = Lab::new(1e-3);
    lab.add(bar_magnet("Magnet").at(X * -0.7).axis(X).moving(X * 0.5));
    lab.add(closed_coil("Coil").axis(X));
    Setting {
        lab,
        about: "Magnet towards coil, or coil towards magnet: only their motion past each other matters. Look from \
                each.",
        probe: Some(Loop { centre: V3::ZERO, normal: X, radius: 0.09 }),
        centre: V3::ZERO,
        reach: 0.8,
        speed: 0.5,
    }
}

pub fn generator() -> Setting {
    let mut lab = Lab::new(1e-3);
    lab.uniform_magnetic(X * 0.1);
    let kind = Kind::Circuit {
        radius: 0.3,
        half: 0.02,
        turns: 50.0,
        ohms: 10.0,
        battery: Battery::default(),
        linked: 0.0,
    };
    lab.add(NewThing::new("Coil", kind).axis(X).spinning(Y * TAU));
    Setting {
        lab,
        about: "A hand turns the coil in a steady field. The current swings to and fro, once each turn.",
        probe: None,
        centre: V3::ZERO,
        reach: 0.7,
        speed: 0.5,
    }
}

pub fn fast_charge() -> Setting {
    let mut lab = Lab::fast(2e-11);
    let c = lab.nature().c;
    lab.add(small_ball("Red", 1e-6).at(X * -0.5).moving(X * (0.9 * c)));
    Setting {
        lab,
        about: "At 0.9c the field is squeezed to the sides, and there is a magnetic field too. Look from the ball, \
                and both are gone.",
        probe: Some(Loop { centre: V3::ZERO, normal: Y, radius: 0.75 }),
        centre: V3::ZERO,
        reach: 1.0,
        speed: 1e-9,
    }
}

/// A box of Maxwell's equations and how to look at it.
#[derive(Clone, Debug)]
pub struct Light {
    pub grid: Grid,
    pub about: &'static str,
    pub speed: f64,
}

pub fn antenna() -> Light {
    let mut grid = Grid::new([38, 30, 38], 0.06, Edge::Fades(7), 0.9);
    let omega = TAU * grid.nature().c / 0.6;
    let at = grid.size() / 2.0;
    grid.add_antenna(Antenna { at, axis: Y, width: 0.09, peak: 1e-9, omega });
    Light {
        grid,
        about: "Charge swings up and down in the middle. Its field breaks loose and travels off as light.",
        speed: 2e-9,
    }
}

pub fn light_pushes() -> Light {
    let n = 24;
    let d = 1.0 / n as f64;
    let mut grid = Grid::new([2 * n, n, n], d, Edge::Repeats, 0.8);
    let at = v3(1.0, 0.5, 0.5);
    let (q, m) = (2e-6, 1e-17);
    grid.add_pair(Cloud::new(q, m, 0.12, at), Cloud::new(-q, m, 0.12, at));
    grid.add_pulse(0, 0.5, 0.15, 0.0, 1e6);
    Light {
        grid,
        about: "A flat pulse of light meets two opposite charges. It parts them, and also pushes both along.",
        speed: 1e-9,
    }
}

type Named = (&'static str, fn() -> Setting);

/// Every scene of things, with the name the app gives it.
pub const SETTINGS: [Named; 10] = [
    ("charges", charges),
    ("bubble", bubble),
    ("cage", cage),
    ("capacitor", capacitor),
    ("bottle", bottle),
    ("wires", wires),
    ("falling-magnet", falling_magnet),
    ("magnet-and-coil", magnet_and_coil),
    ("generator", generator),
    ("fast-charge", fast_charge),
];
