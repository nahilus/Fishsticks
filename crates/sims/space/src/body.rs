//! What anything in this space is: a ball with a mass, a size, a spin, a
//! charge, and how it takes a blow.

use crate::shape::{Faces, Shape, into, out_of};
use fs_core::V3;
use fs_core::constants::{NATURE, SUN_MASS};
use fs_core::math::{PI, cbrt, exp};

/// Metres in which air gets thinner by a factor e on Earth.
pub const AIR_HIGH: f64 = 8500.0;

/// Of a ball on short grass or a tyre on a road.
pub const ROLLS: f64 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Ball,
    Stone,
    Box,
    /// It rolls upright: a ring as heavy as its tread, that does not fall over.
    Wheel,
    /// Something on four wheels, or what a crash has left of it.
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
    /// Of a box, that of a ball with as much room in it.
    pub radius: f64,
    pub shape: Shape,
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
    /// What keeps it from rolling on for ever, as a part of what presses on it.
    pub rolls: f64,
    /// Metres a second at which it does not bounce any more, but sticks.
    pub sticks: f64,
    /// How much a ball of its size would slow it in air: the drag coefficient.
    pub drag: f64,
    /// Kilograms of air in a cubic metre at its surface, if it has any.
    pub air: f64,
    /// Metres of height in which that gets thinner by a factor e.
    pub thins: f64,
}

impl Body {
    pub fn new(kind: Kind, mass: f64, radius: f64) -> Self {
        let (inertia, gives, stiff, bounce, friction) = match kind {
            Kind::Ball => (0.4, 0.0, 2e6, 0.8, 0.5),
            Kind::Stone => (0.4, 0.0, 1e8, 0.4, 0.5),
            Kind::Box => (0.4, 0.0, 2e7, 0.3, 0.5),
            Kind::Wheel => (1.0, 0.0, 1e8, 0.5, 0.8),
            Kind::Car => (0.4, 0.0, 1e6, 0.1, 0.8),
            Kind::Planet => (0.33, 0.9, 1e9, 0.7, 0.6),
            Kind::Star => (0.07, 0.03, 0.0, 0.0, 0.0),
            Kind::Dead => (0.35, 0.3, 0.0, 0.0, 0.0),
            Kind::Hole => (1.0, 0.0, 0.0, 0.0, 0.0),
        };
        Self {
            kind,
            mass,
            radius,
            shape: Shape::Ball,
            inertia,
            gives,
            charge: 0.0,
            stiff,
            bounce,
            friction,
            rolls: if matches!(kind, Kind::Ball | Kind::Stone | Kind::Wheel | Kind::Car) {
                ROLLS
            } else {
                0.0
            },
            sticks: if kind == Kind::Car { 5.0 } else { 60.0 },
            drag: 0.5,
            air: 0.0,
            thins: AIR_HIGH,
        }
    }

    /// A box, by its whole length, height and width.
    pub fn new_box(mass: f64, size: V3) -> Self {
        Self::shaped(Kind::Box, mass, Shape::Box(size * 0.5), size * 0.5)
    }

    /// A car or a truck, by the length, height and width of its body. That floats a
    /// third of its height above the ground.
    pub fn car(mass: f64, size: V3) -> Self {
        let half = size * 0.5;
        let wheels = V3::new(0.62 * half.x, half.y + size.y / 3.0, 0.85 * half.z);
        Self { drag: 0.35, ..Self::shaped(Kind::Car, mass, Shape::Car { half, wheels }, half) }
    }

    fn shaped(kind: Kind, mass: f64, shape: Shape, half: V3) -> Self {
        let room = 8.0 * half.x * half.y * half.z;
        Self { shape, drag: 1.05, ..Self::new(kind, mass, cbrt(room / (4.0 / 3.0 * PI))) }
    }

    /// A black hole is as large as its horizon.
    pub fn hole(mass: f64) -> Self {
        Self::new(Kind::Hole, mass, 2.0 * NATURE.g * mass / (NATURE.c * NATURE.c))
    }

    /// Its moment of inertia, or the mean of the three if they differ.
    pub fn moment(&self) -> f64 {
        match self.moments() {
            Some(m) => (m.x + m.y + m.z) / 3.0,
            None => self.inertia * self.mass * self.radius * self.radius,
        }
    }

    /// About each of its axes, if they differ.
    fn moments(&self) -> Option<V3> {
        let h = self.shape.half()?;
        let q = h * h;
        Some(V3::new(q.y + q.z, q.x + q.z, q.x + q.y) * (self.mass / 3.0))
    }

    /// How fast it turns with this spin.
    pub fn turning(&self, spin: V3, lies: &Faces) -> V3 {
        match self.moments() {
            Some(m) => out_of(lies, into(lies, spin) / m),
            None => spin / self.moment(),
        }
    }

    /// The spin that it has when it turns like this.
    pub fn spin(&self, turning: V3, lies: &Faces) -> V3 {
        match self.moments() {
            Some(m) => out_of(lies, into(lies, turning) * m),
            None => turning * self.moment(),
        }
    }

    /// Joules in this spin.
    pub fn spinning(&self, spin: V3, lies: &Faces) -> f64 {
        0.5 * spin.dot(self.turning(spin, lies))
    }

    /// From its middle to the farthest of it.
    pub fn reach(&self) -> f64 {
        match self.shape {
            Shape::Ball | Shape::Bowl { .. } => self.radius,
            Shape::Box(half) => half.length(),
            Shape::Car { half, wheels } => half.length().max(wheels.length()),
        }
    }

    /// How high its middle is when it stands upright.
    pub fn stands(&self) -> f64 {
        match self.shape {
            Shape::Ball | Shape::Bowl { .. } => self.radius,
            Shape::Box(half) => half.y,
            Shape::Car { wheels, .. } => wheels.y,
        }
    }

    /// How much of the air it meets, in square metres. A box shows a quarter of its
    /// sides on average, and a car its front.
    pub fn area(&self) -> f64 {
        match self.shape {
            Shape::Ball | Shape::Bowl { .. } => PI * self.radius * self.radius,
            Shape::Box(h) => 2.0 * (h.x * h.y + h.y * h.z + h.z * h.x),
            Shape::Car { half, .. } => 4.0 * half.y * half.z,
        }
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
        if self.air == 0.0 { 0.0 } else { self.air * exp(-height.max(0.0) / self.thins) }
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
        !matches!(self.kind, Kind::Star | Kind::Dead | Kind::Hole)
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
        // Two that crashed do not roll on.
        let wreck = a.kind == Kind::Car && b.kind == Kind::Car;
        let shape = big.shape.half().filter(|_| wreck).map_or(big.shape, Shape::Box);
        Body { kind, mass, radius, shape, ..*big }
    };
    out.charge = a.charge + b.charge;
    if kind == big.kind {
        out.inertia = part(big.inertia, small.inertia);
    }
    out
}
