//! What a circuit is made of, and the equation of each part.

use crate::circuit::SIDE;
use fs_core::constants::NATURE;
use fs_core::math::{TAU, exp, ln, sin};

/// Temperature of the room, K.
pub const ROOM: f64 = 293.15;
/// Temperature of a lamp's filament when it runs as intended, K.
pub const LAMP_HOT: f64 = 2800.0;
/// How much the resistance of tungsten grows for each kelvin, as a share of its
/// resistance at room temperature.
pub const WARMING: f64 = 4.5e-3;
/// Across the gap of an open switch, air starts to conduct near this voltage,
/// and a spark holds it there.
pub const SPARK: f64 = 1000.0;

/// Copper: ohm-metres.
const COPPER: f64 = 1.7e-8;
/// Cross-section of the wire, 1 mm².
const SECTION: f64 = 1e-6;
/// A spark's own resistance.
const SPARK_OHMS: f64 = 1.0;
/// What air lets through when there is no spark, in siemens.
const AIR: f64 = 1e-12;
const CONTACT: f64 = 1e-3;
const AMMETER: f64 = 0.01;
const VOLTMETER: f64 = 1e7;

/// A silicon diode: I = I_s (e^(eV/k_BT) − 1), then the resistance of the rest.
const DIODE_LEAK: f64 = 1e-12;
const DIODE_OHMS: f64 = 0.05;

/// kT/e at room temperature, about 25 mV.
fn thermal_volts() -> f64 {
    NATURE.k_b * ROOM / NATURE.e
}

/// The current through a part counts from its first end to its second. Sources
/// push towards the second, which is their positive end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Wire,
    /// `inside` is its internal resistance.
    Battery {
        emf: f64,
        inside: f64,
    },
    /// An alternating source: emf × sin(2πft + phase).
    Supply {
        emf: f64,
        frequency: f64,
        phase: f64,
        inside: f64,
    },
    Resistor {
        ohms: f64,
    },
    /// A tungsten filament: its resistance at room temperature, the energy that
    /// warms it by a kelvin, and what it radiates, in W/K⁴.
    Lamp {
        cold: f64,
        capacity: f64,
        glow: f64,
    },
    Switch {
        closed: bool,
    },
    Capacitor {
        farads: f64,
    },
    /// `ohms` is the resistance of its wire.
    Coil {
        henries: f64,
        ohms: f64,
    },
    Diode,
    Ammeter,
    Voltmeter,
}

/// I = base + g (V + push), with V the drop from the first end to the second.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Edge {
    pub g: f64,
    pub push: f64,
    pub base: f64,
}

impl Edge {
    fn ohms(r: f64, push: f64) -> Self {
        Self { g: 1.0 / r, push, base: 0.0 }
    }
}

impl Kind {
    /// A lamp that uses this power at this voltage once it glows. Its filament
    /// needs about a tenth of a second to warm up.
    pub fn lamp(volts: f64, watts: f64) -> Self {
        let rise = LAMP_HOT - ROOM;
        Self::Lamp {
            cold: volts * volts / watts / (1.0 + WARMING * rise),
            capacity: 0.1 * watts / rise,
            glow: watts / (fourth(LAMP_HOT) - fourth(ROOM)),
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Wire => "Wire",
            Self::Battery { .. } => "Battery",
            Self::Supply { .. } => "Alternating source",
            Self::Resistor { .. } => "Resistor",
            Self::Lamp { .. } => "Lamp",
            Self::Switch { .. } => "Switch",
            Self::Capacitor { .. } => "Capacitor",
            Self::Coil { .. } => "Coil",
            Self::Diode => "Diode",
            Self::Ammeter => "Ammeter",
            Self::Voltmeter => "Voltmeter",
        }
    }

    /// Emf at time t.
    pub fn emf(&self, t: f64) -> f64 {
        match *self {
            Self::Battery { emf, .. } => emf,
            Self::Supply { emf, frequency, phase, .. } => emf * sin(TAU * frequency * t + phase),
            _ => 0.0,
        }
    }

    /// The plain resistance in it, for a length in cells. None where there is
    /// more to it than a number.
    pub fn resistance(&self, cells: f64) -> Option<f64> {
        Some(match *self {
            Self::Wire => COPPER * cells * SIDE / SECTION,
            Self::Battery { inside, .. } | Self::Supply { inside, .. } => inside,
            Self::Resistor { ohms } | Self::Coil { ohms, .. } => ohms,
            Self::Switch { closed: true } => CONTACT,
            Self::Ammeter => AMMETER,
            Self::Voltmeter => VOLTMETER,
            Self::Capacitor { .. } => 0.0,
            Self::Lamp { .. } | Self::Diode | Self::Switch { closed: false } => return None,
        })
    }

    /// Current follows from voltage alone, in proportion.
    pub fn is_linear(&self) -> bool {
        !matches!(self, Self::Lamp { .. } | Self::Diode)
    }

    /// Something in it lasts: charge, current or warmth.
    pub fn stores(&self) -> bool {
        matches!(self, Self::Capacitor { .. } | Self::Coil { .. } | Self::Lamp { .. })
    }

    pub(crate) fn needs_guess(&self) -> bool {
        matches!(self, Self::Lamp { .. } | Self::Diode | Self::Switch { closed: false })
    }

    /// What it holds when it is new.
    pub(crate) fn fresh(&self) -> f64 {
        if matches!(self, Self::Lamp { .. }) { ROOM } else { 0.0 }
    }

    /// Energy in it. Coils are counted by the circuit, since two may share a field.
    pub(crate) fn energy(&self, held: f64) -> f64 {
        match *self {
            Self::Capacitor { farads } => held * held / (2.0 * farads),
            Self::Lamp { capacity, .. } => capacity * (held - ROOM),
            _ => 0.0,
        }
    }

    /// The straight line that stands for this part over a step, near a guess.
    /// `slack` is dt/2 for the middle of a step. Coils are done in pairs elsewhere.
    pub(crate) fn edge(&self, cells: f64, t: f64, slack: f64, held: f64, guess: f64) -> Edge {
        match *self {
            Self::Capacitor { farads } => Edge::ohms(slack / farads, -held / farads),
            Self::Lamp { cold, .. } => Edge::ohms(cold * (1.0 + WARMING * (guess - ROOM)), 0.0),
            Self::Switch { closed: false } if guess == 0.0 => Edge { g: AIR, push: 0.0, base: 0.0 },
            Self::Switch { closed: false } => Edge::ohms(SPARK_OHMS, -guess * SPARK),
            Self::Diode => {
                let (i, g) = junction(guess);
                Edge { g: g / (1.0 + g * DIODE_OHMS), push: i / g - guess, base: 0.0 }
            }
            _ => Edge::ohms(self.resistance(cells).expect("a plain part"), self.emf(t)),
        }
    }

    /// A better guess after a solution, and whether the old one was good enough.
    pub(crate) fn guess(&self, drop: f64, current: f64, slack: f64, held: f64, guess: f64) -> (f64, bool) {
        match *self {
            Self::Lamp { cold, capacity, glow } => {
                let new = filament(cold, capacity, glow, current, held, slack);
                (new, (new - guess).abs() <= 1e-13 * new)
            }
            Self::Switch { closed: false } => {
                let new = if guess == 0.0 {
                    if drop.abs() > SPARK { drop.signum() } else { 0.0 }
                } else if current * guess < 0.0 {
                    0.0
                } else {
                    guess
                };
                (new, new == guess)
            }
            Self::Diode => {
                let v = calm(drop - current * DIODE_OHMS, guess);
                (v, (v - guess).abs() <= 1e-10 * (1.0 + v.abs()))
            }
            _ => (guess, true),
        }
    }

    /// The voltage across it by its own equation, from its current. It is not
    /// told the potentials at its ends.
    pub(crate) fn own_drop(
        &self,
        cells: f64,
        t: f64,
        slack: f64,
        held: f64,
        current: f64,
        guess: f64,
    ) -> f64 {
        match *self {
            Self::Capacitor { farads } => (held + current * slack) / farads,
            Self::Lamp { cold, .. } => current * cold * (1.0 + WARMING * (guess - ROOM)),
            Self::Switch { closed: false } if guess == 0.0 => current / AIR,
            Self::Switch { closed: false } => current * SPARK_OHMS + guess * SPARK,
            Self::Diode => guess + current * DIODE_OHMS,
            _ => current * self.resistance(cells).expect("a plain part") - self.emf(t),
        }
    }

    /// Power radiated by a filament.
    pub(crate) fn light(&self, temperature: f64) -> f64 {
        match *self {
            Self::Lamp { glow, .. } => glow * (fourth(temperature) - fourth(ROOM)),
            _ => 0.0,
        }
    }
}

fn fourth(t: f64) -> f64 {
    t * t * t * t
}

/// Current and slope of a diode's junction.
fn junction(v: f64) -> (f64, f64) {
    let volts = thermal_volts();
    let e = exp((v / volts).min(700.0));
    (DIODE_LEAK * (e - 1.0) + AIR * v, DIODE_LEAK * e / volts + AIR)
}

/// The exponential is so steep that a full step of Newton's method can land far
/// away. Above the knee, go only as far as the current would grow.
fn calm(new: f64, old: f64) -> f64 {
    let volts = thermal_volts();
    let knee = volts * ln(volts / (DIODE_LEAK * std::f64::consts::SQRT_2));
    if new <= knee || (new - old).abs() <= 2.0 * volts {
        return new;
    }
    if old <= 0.0 {
        return volts * ln(new / volts).max(1.0);
    }
    let grown = 1.0 + (new - old) / volts;
    if grown > 0.0 { old + volts * ln(grown) } else { knee }
}

/// The temperature in the middle of a step: C dT/dt = I²R(T) − glow (T⁴ − room⁴).
fn filament(cold: f64, capacity: f64, glow: f64, current: f64, held: f64, slack: f64) -> f64 {
    let heat = current * current * cold;
    let mut t = held;
    for _ in 0..50 {
        let gain = heat * (1.0 + WARMING * (t - ROOM)) - glow * (fourth(t) - fourth(ROOM));
        let slope = heat * WARMING - 4.0 * glow * t * t * t;
        let off = t - held - gain * slack / capacity;
        let change = off / (1.0 - slope * slack / capacity).max(1e-3);
        t = (t - change).max(1.0);
        if change.abs() < 1e-14 * t {
            break;
        }
    }
    t
}
