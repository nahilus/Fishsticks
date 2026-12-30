//! What anything in this space is: a ball with a mass, a size, a spin, a
//! charge, and how it takes a blow.

use fs_core::V3;
use fs_core::constants::{NATURE, SUN_MASS};
use fs_core::math::{PI, cbrt, exp};

/// Metres in which air gets thinner by a factor e, as on Earth.
pub const AIR_HIGH: f64 = 8500.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Ball,
    Stone,
    /// On wheels, that do not let it tip over.
    Car,
    Planet,
    Star,
    /// A neutron star.
    Dead,
    Hole,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub kind: Kind,
    pub mass: f64,
    pub radius: f64,
    /// Its moment of inertia is this times mR².
    pub inertia: f64,
    /// Love number k₂: how much it gives way to its own spin and to tides. A
    /// ball of rubber or stone is held in shape by its material, and has 0.
    pub gives: f64,
    /// Coulombs, spread evenly.
    pub charge: f64,
    /// Young's modulus over (1 − ν²), in pascals.
    pub stiff: f64,
    /// Part of the speed that is left after a bounce.
    pub bounce: f64,
    pub friction: f64,
    /// How much a ball of its size would slow it in air: the drag coefficient.
    pub drag: f64,
    /// Kilograms of air in a cubic metre at its surface, if it has any.
    pub air: f64,
}

impl Body {
    pub fn new(kind: Kind, mass: f64, radius: f64) -> Self {
        let (inertia, gives, stiff, bounce, friction) = match kind {
            Kind::Ball => (0.4, 0.0, 2e6, 0.8, 0.5),
            Kind::Stone => (0.4, 0.0, 1e8, 0.4, 0.5),
            // Tyres that give way by a few centimetres.
            Kind::Car => (0.4, 0.0, 1e6, 0.1, 0.8),
            Kind::Planet => (0.33, 0.9, 1e9, 0.7, 0.6),
            Kind::Star => (0.07, 0.03, 0.0, 0.0, 0.0),
            Kind::Dead => (0.35, 0.3, 0.0, 0.0, 0.0),
            Kind::Hole => (1.0, 0.0, 0.0, 0.0, 0.0),
        };
        Self { kind, mass, radius, inertia, gives, charge: 0.0, stiff, bounce, friction, drag: 0.5, air: 0.0 }
    }

    /// A black hole is as large as its horizon.
    pub fn hole(mass: f64) -> Self {
        Self::new(Kind::Hole, mass, 2.0 * NATURE.g * mass / (NATURE.c * NATURE.c))
    }

    pub fn moment(&self) -> f64 {
        self.inertia * self.mass * self.radius * self.radius
    }

    /// Its quadrupole is this times S². For something that gives way,
    /// J₂MR² = k₂R⁵ω²/3G. For a black hole it is S²/Mc².
    pub fn bulges(&self) -> f64 {
        if self.kind == Kind::Hole {
            return 1.0 / (self.mass * NATURE.c * NATURE.c);
        }
        let i = self.moment();
        let r = self.radius;
        self.gives * r * r * r * r * r / (3.0 * NATURE.g * i * i)
    }

    /// How much shorter it is from pole to pole than across, as a part.
    pub fn flat(&self, spin: f64) -> f64 {
        if self.gives == 0.0 {
            return 0.0;
        }
        let r = self.radius;
        (0.5 * (1.0 + self.gives) * spin * spin * r * r * r / (NATURE.g * self.mass)).min(0.6)
    }

    /// Watts of light, by the rule that a star's light grows as M^3.5.
    pub fn light(&self) -> f64 {
        if self.kind == Kind::Star { 3.828e26 * fs_core::math::pow(self.mass / SUN_MASS, 3.5) } else { 0.0 }
    }

    /// A neutron star or a hole.
    pub fn compact(&self) -> bool {
        matches!(self.kind, Kind::Dead | Kind::Hole)
    }

    /// Kilograms of air in a cubic metre at this height over its surface.
    pub fn air_at(&self, height: f64) -> f64 {
        if self.air == 0.0 { 0.0 } else { self.air * exp(-height.max(0.0) / AIR_HIGH) }
    }

    /// Its push at the surface, in m/s².
    pub fn surface_pull(&self) -> f64 {
        NATURE.g * self.mass / (self.radius * self.radius)
    }

    /// Cubic metres.
    pub fn room(&self) -> f64 {
        4.0 / 3.0 * PI * self.radius * self.radius * self.radius
    }

    pub fn solid(&self) -> bool {
        matches!(self.kind, Kind::Ball | Kind::Stone | Kind::Car | Kind::Planet)
    }
}

/// Where a body is, its momentum and its spin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub at: V3,
    pub push: V3,
    pub spin: V3,
}

/// What two become when they do not bounce.
pub fn melt(a: &Body, b: &Body) -> Body {
    let (big, small) = if a.mass >= b.mass { (a, b) } else { (b, a) };
    let mass = a.mass + b.mass;
    let part = |x: f64, y: f64| (x * big.mass + y * small.mass) / mass;
    let mut kind = big.kind;
    if a.kind == Kind::Hole || b.kind == Kind::Hole {
        kind = Kind::Hole;
    } else if a.kind == Kind::Dead || b.kind == Kind::Dead {
        kind = Kind::Dead;
    }
    let mut out = if kind == Kind::Hole {
        Body::hole(mass)
    } else {
        let cube = |r: f64| r * r * r;
        // What falls on a neutron star is squeezed as it is.
        let radius = if kind == Kind::Dead { big.radius } else { cbrt(cube(a.radius) + cube(b.radius)) };
        Body { kind, mass, radius, ..*big }
    };
    out.charge = a.charge + b.charge;
    if kind == big.kind {
        out.inertia = part(big.inertia, small.inertia);
    }
    out
}
