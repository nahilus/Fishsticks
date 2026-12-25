//! Circuits to begin with. The app shows them and the replay test runs them.

use crate::circuit::{Circuit, Core};
use crate::part::Kind;
use crate::{Kind::*, Spot};

pub struct Setting {
    pub circuit: Circuit,
    /// The part whose voltage and current are drawn to begin with.
    pub watch: usize,
    /// Seconds of the circuit in a second of watching.
    pub speed: f64,
    /// The joint that counts as 0 V.
    pub zero: Spot,
}

pub const SETTINGS: &[(&str, fn() -> Setting)] = &[
    ("bench", bench),
    ("ohm", ohm),
    ("lamps", lamps),
    ("two-batteries", two_batteries),
    ("charging", charging),
    ("sharing", sharing),
    ("coil", coil),
    ("swinging", swinging),
    ("tuning", tuning),
    ("power-line", power_line),
    ("rectifier", rectifier),
    ("around-a-magnet", around_a_magnet),
];

const fn battery(emf: f64) -> Kind {
    Battery { emf, inside: 0.5 }
}

const fn ohms(ohms: f64) -> Kind {
    Resistor { ohms }
}

const fn mains(emf: f64) -> Kind {
    Supply { emf, frequency: 50.0, phase: 0.0, inside: 0.1 }
}

const OPEN: Kind = Switch { closed: false };

fn set(h: f64, parts: &[(Kind, Spot, Spot)], watch: usize, zero: Spot) -> Setting {
    Setting { circuit: Circuit::new(h).with(parts), watch, speed: 1.0, zero }
}

/// An empty table.
pub fn bench() -> Setting {
    set(1e-3, &[], 0, [0, 0])
}

pub fn ohm() -> Setting {
    let parts = [
        (battery(9.0), [0, 0], [0, 4]),
        (Wire, [0, 4], [2, 4]),
        (Ammeter, [2, 4], [4, 4]),
        (Wire, [4, 4], [6, 4]),
        (ohms(30.0), [6, 4], [6, 0]),
        (Wire, [6, 0], [0, 0]),
        (Wire, [6, 4], [9, 4]),
        (Voltmeter, [9, 4], [9, 0]),
        (Wire, [9, 0], [6, 0]),
    ];
    set(1e-3, &parts, 4, [0, 0])
}

/// The same two lamps, one after the other and side by side.
pub fn lamps() -> Setting {
    let lamp = Kind::lamp(6.0, 3.0);
    let parts = [
        (battery(6.0), [0, 0], [0, 4]),
        (OPEN, [0, 4], [2, 4]),
        (Wire, [2, 4], [4, 4]),
        (lamp, [4, 4], [4, 2]),
        (lamp, [4, 2], [4, 0]),
        (Wire, [4, 0], [0, 0]),
        (battery(6.0), [7, 0], [7, 4]),
        (OPEN, [7, 4], [9, 4]),
        (Wire, [9, 4], [11, 4]),
        (lamp, [11, 4], [11, 0]),
        (Wire, [11, 0], [7, 0]),
        (Wire, [11, 4], [13, 4]),
        (lamp, [13, 4], [13, 0]),
        (Wire, [13, 0], [11, 0]),
    ];
    set(1e-3, &parts, 9, [0, 0])
}

pub fn two_batteries() -> Setting {
    let parts = [
        (battery(12.0), [0, 0], [0, 2]),
        (ohms(20.0), [0, 2], [0, 4]),
        (Wire, [0, 4], [4, 4]),
        (ohms(40.0), [4, 4], [4, 0]),
        (Wire, [4, 0], [0, 0]),
        (Wire, [4, 4], [8, 4]),
        (battery(6.0), [8, 0], [8, 2]),
        (ohms(10.0), [8, 2], [8, 4]),
        (Wire, [8, 0], [4, 0]),
    ];
    set(1e-3, &parts, 3, [4, 0])
}

pub fn charging() -> Setting {
    let parts = [
        (battery(9.0), [0, 0], [0, 4]),
        (OPEN, [0, 4], [2, 4]),
        (ohms(1000.0), [2, 4], [4, 4]),
        (Capacitor { farads: 1e-3 }, [4, 4], [4, 0]),
        (Wire, [4, 0], [0, 0]),
        (OPEN, [4, 4], [6, 4]),
        (Wire, [6, 4], [8, 4]),
        (ohms(2000.0), [8, 4], [8, 0]),
        (Wire, [8, 0], [4, 0]),
    ];
    set(2e-3, &parts, 3, [0, 0])
}

/// A full capacitor is joined to an empty one.
pub fn sharing() -> Setting {
    let parts = [
        (Capacitor { farads: 1e-3 }, [0, 4], [0, 0]),
        (OPEN, [0, 4], [2, 4]),
        (ohms(500.0), [2, 4], [4, 4]),
        (Wire, [4, 4], [6, 4]),
        (Capacitor { farads: 1e-3 }, [6, 4], [6, 0]),
        (Wire, [6, 0], [0, 0]),
    ];
    let mut s = set(1e-3, &parts, 0, [0, 0]);
    s.circuit.hold(0, 0.01);
    s
}

pub fn coil() -> Setting {
    let parts = [
        (battery(6.0), [0, 0], [0, 4]),
        (OPEN, [0, 4], [2, 4]),
        (ohms(10.0), [2, 4], [4, 4]),
        (Wire, [4, 4], [6, 4]),
        (Coil { henries: 6.0, ohms: 1.5 }, [6, 4], [6, 0]),
        (Wire, [6, 0], [0, 0]),
    ];
    set(1e-3, &parts, 4, [0, 0])
}

/// A charged capacitor and a coil. It swings about once a second.
pub fn swinging() -> Setting {
    let parts = [
        (Capacitor { farads: 0.025 }, [0, 4], [0, 0]),
        (Wire, [0, 4], [2, 4]),
        (ohms(0.4), [2, 4], [4, 4]),
        (Wire, [4, 4], [6, 4]),
        (Coil { henries: 1.0, ohms: 0.1 }, [6, 4], [6, 0]),
        (Wire, [6, 0], [0, 0]),
    ];
    let mut s = set(1e-3, &parts, 0, [0, 0]);
    s.circuit.hold(0, 0.15);
    s
}

/// The circuit answers most strongly at 50 Hz.
pub fn tuning() -> Setting {
    let parts = [
        (Supply { emf: 10.0, frequency: 30.0, phase: 0.0, inside: 0.1 }, [0, 0], [0, 4]),
        (Wire, [0, 4], [1, 4]),
        (ohms(10.0), [1, 4], [3, 4]),
        (Coil { henries: 0.1, ohms: 0.5 }, [3, 4], [6, 4]),
        (Wire, [6, 4], [7, 4]),
        (Capacitor { farads: 101e-6 }, [7, 4], [7, 0]),
        (Wire, [7, 0], [0, 0]),
    ];
    let mut s = set(1e-4, &parts, 2, [0, 0]);
    s.speed = 0.02;
    s
}

/// The same line to the same lamp, with transformers at both ends and without.
pub fn power_line() -> Setting {
    let lamp = Kind::lamp(12.0, 10.0);
    let low = Coil { henries: 1.0, ohms: 0.05 };
    let high = Coil { henries: 100.0, ohms: 5.0 };
    let parts = [
        (mains(17.0), [0, 5], [0, 8]),
        (Wire, [0, 8], [2, 8]),
        (low, [2, 8], [2, 5]),
        (Wire, [2, 5], [0, 5]),
        (high, [3, 8], [3, 5]),
        (Wire, [3, 8], [5, 8]),
        (ohms(10.0), [5, 8], [8, 8]),
        (Wire, [8, 8], [10, 8]),
        (high, [10, 8], [10, 5]),
        (Wire, [10, 5], [3, 5]),
        (low, [11, 8], [11, 5]),
        (Wire, [11, 8], [13, 8]),
        (lamp, [13, 8], [13, 5]),
        (Wire, [13, 5], [11, 5]),
        (mains(17.0), [0, 0], [0, 3]),
        (Wire, [0, 3], [5, 3]),
        (ohms(10.0), [5, 3], [8, 3]),
        (Wire, [8, 3], [13, 3]),
        (lamp, [13, 3], [13, 0]),
        (Wire, [13, 0], [0, 0]),
    ];
    let mut s = set(2e-4, &parts, 12, [0, 0]);
    s.circuit.couple(2, 4, 0.9995);
    s.circuit.couple(8, 10, 0.9995);
    s.speed = 0.05;
    s
}

/// Four diodes turn an alternating current into one that flows one way.
pub fn rectifier() -> Setting {
    let parts = [
        (mains(12.0), [0, 0], [0, 6]),
        (Wire, [0, 6], [5, 6]),
        (Wire, [0, 0], [5, 0]),
        (Wire, [5, 6], [5, 5]),
        (Wire, [5, 0], [5, 1]),
        (Diode, [5, 5], [7, 3]),
        (Diode, [5, 1], [7, 3]),
        (Diode, [3, 3], [5, 5]),
        (Diode, [3, 3], [5, 1]),
        (Wire, [7, 3], [9, 3]),
        (Capacitor { farads: 1e-3 }, [9, 3], [9, -2]),
        (Wire, [9, 3], [12, 3]),
        (ohms(100.0), [12, 3], [12, -2]),
        (Wire, [12, -2], [9, -2]),
        (Wire, [9, -2], [2, -2]),
        (Wire, [2, -2], [2, 3]),
        (Wire, [2, 3], [3, 3]),
    ];
    let mut s = set(2e-4, &parts, 12, [9, -2]);
    s.speed = 0.05;
    s
}

/// Two voltmeters on the same two points, on either side of a changing magnet.
pub fn around_a_magnet() -> Setting {
    let parts = [
        (ohms(100.0), [3, 4], [3, 0]),
        (Wire, [3, 4], [5, 4]),
        (Wire, [5, 4], [7, 4]),
        (ohms(900.0), [7, 4], [7, 0]),
        (Wire, [7, 0], [5, 0]),
        (Wire, [5, 0], [3, 0]),
        (Wire, [5, 4], [5, 6]),
        (Wire, [5, 6], [0, 6]),
        (Voltmeter, [0, 6], [0, -2]),
        (Wire, [0, -2], [5, -2]),
        (Wire, [5, -2], [5, 0]),
        (Wire, [5, 6], [10, 6]),
        (Voltmeter, [10, 6], [10, -2]),
        (Wire, [10, -2], [5, -2]),
    ];
    let mut s = set(1e-3, &parts, 8, [5, 0]);
    s.circuit.set_core(Some(Core { at: [5.0, 2.0], rate: 1.0 }));
    s
}
