//! Things that float and sink in a tank on a scale.
//!
//! Each is pushed by the pressure on every part of its surface. Its buoyancy is
//! whatever that adds up to.

use fs_core::math::PI;
use fs_core::{Approximation, Sum};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Square base and height.
    Block {
        side: f64,
        high: f64,
    },
    Ball {
        radius: f64,
    },
}

impl Shape {
    pub fn volume(self) -> f64 {
        self.below(f64::INFINITY)
    }

    pub fn height(self) -> f64 {
        match self {
            Shape::Block { high, .. } => high,
            Shape::Ball { radius } => 2.0 * radius,
        }
    }

    pub fn width(self) -> f64 {
        match self {
            Shape::Block { side, .. } => side,
            Shape::Ball { radius } => 2.0 * radius,
        }
    }

    /// Volume of the part less than `s` above its lowest point.
    pub fn below(self, s: f64) -> f64 {
        let s = s.clamp(0.0, self.height());
        match self {
            Shape::Block { side, .. } => side * side * s,
            Shape::Ball { radius } => PI * s * s * (radius - s / 3.0),
        }
    }

    /// Area of the cut at `s` above its lowest point.
    fn cut(self, s: f64) -> f64 {
        if s <= 0.0 || s >= self.height() {
            return 0.0;
        }
        match self {
            Shape::Block { side, .. } => side * side,
            Shape::Ball { radius } => PI * s * (2.0 * radius - s),
        }
    }

    /// ∫ height dV below `s`, with heights from the lowest point.
    fn moment(self, s: f64) -> f64 {
        let s = s.clamp(0.0, self.height());
        match self {
            Shape::Block { side, .. } => side * side * s * s / 2.0,
            Shape::Ball { radius } => PI * s * s * s * (2.0 * radius / 3.0 - s / 4.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Float {
    pub shape: Shape,
    pub density: f64,
    /// Middle of it along the tank, for drawing.
    pub x: f64,
    /// Lowest point above the floor.
    pub y: f64,
    /// Momentum along y, relative to the tank.
    pub p: f64,
    /// Upward push by the floor.
    pub floor: f64,
    /// Held by hand: it does not move, whatever pushes it.
    pub held: bool,
}

impl Float {
    pub fn new(shape: Shape, density: f64, x: f64, y: f64) -> Self {
        Self { shape, density, x, y, p: 0.0, floor: 0.0, held: false }
    }

    pub fn mass(&self) -> f64 {
        self.density * self.shape.volume()
    }
}

#[derive(Clone, Debug)]
pub struct Tank {
    /// Area of the floor, volume of liquid, and its density.
    pub area: f64,
    pub liquid: f64,
    pub density: f64,
    /// Pressure of the air above.
    pub air: f64,
    pub g: f64,
    /// Upward acceleration of the tank, as in a lift.
    pub lift: f64,
    /// How strongly the liquid slows what moves in it, in 1/s.
    pub drag: f64,
    pub floats: Vec<Float>,
    h: f64,
    steps: u64,
    /// Kinetic energy that became heat, by drag and on the floor.
    heat: f64,
    /// Rings into which a ball's surface is cut.
    pub rings: usize,
}

impl Tank {
    pub fn new(area: f64, depth: f64, density: f64, h: f64) -> Self {
        Self {
            area,
            liquid: area * depth,
            density,
            air: 101_325.0,
            g: 9.80665,
            lift: 0.0,
            drag: 2.5,
            floats: vec![],
            h,
            steps: 0,
            heat: 0.0,
            rings: 400,
        }
    }

    pub fn step_size(&self) -> f64 {
        self.h
    }

    pub fn step_number(&self) -> u64 {
        self.steps
    }

    /// What weight feels like in the tank.
    pub fn felt(&self) -> f64 {
        self.g + self.lift
    }

    /// Height of the surface: liquid and what is under water fill the tank.
    pub fn level(&self) -> f64 {
        let volume = |level: f64| {
            self.area * level - self.floats.iter().map(|f| f.shape.below(level - f.y)).sum::<f64>()
        };
        let whole: f64 = self.floats.iter().map(|f| f.shape.volume()).sum();
        let (mut low, mut high) = (self.liquid / self.area, (self.liquid + whole) / self.area);
        for _ in 0..100 {
            let middle = (low + high) / 2.0;
            if middle <= low || middle >= high {
                break;
            }
            if volume(middle) < self.liquid { low = middle } else { high = middle }
        }
        (low + high) / 2.0
    }

    /// Pressure at a height, with the liquid at rest in the tank.
    pub fn pressure(&self, y: f64, level: f64) -> f64 {
        self.air + self.density * self.felt() * (level - y).max(0.0)
    }

    /// Upward push of liquid and air on the whole surface. The pressure of the
    /// air reaches every part and adds up to nothing, so only the rest is summed.
    pub fn buoyancy(&self, i: usize, level: f64) -> f64 {
        let f = &self.floats[i];
        let extra = |y: f64| self.pressure(y, level) - self.air;
        match f.shape {
            Shape::Block { side, high } => (extra(f.y) - extra(f.y + high)) * side * side,
            Shape::Ball { radius } => {
                // Rings of equal height have equal area, 2πR dz.
                let dz = 2.0 * radius / self.rings as f64;
                let mut up = Sum::default();
                for k in 0..self.rings {
                    let z = -radius + (k as f64 + 0.5) * dz;
                    up.add(-extra(f.y + radius + z) * z / radius * 2.0 * PI * radius * dz);
                }
                up.get()
            }
        }
    }

    /// Volume under water.
    pub fn displaced(&self, i: usize, level: f64) -> f64 {
        let f = &self.floats[i];
        f.shape.below(level - f.y)
    }

    fn kick(&mut self, level: f64) {
        for i in 0..self.floats.len() {
            let push = self.buoyancy(i, level) - self.floats[i].mass() * self.felt();
            let f = &mut self.floats[i];
            if f.held {
                (f.p, f.floor) = (0.0, 0.0);
                continue;
            }
            f.floor = 0.0;
            if f.y <= 0.0 && f.p < 0.0 {
                // The floor stops it for good.
                self.heat += f.p * f.p / (2.0 * f.mass());
                f.p = 0.0;
            }
            if f.y <= 0.0 && f.p == 0.0 && push < 0.0 {
                f.floor = -push;
            } else {
                f.p += push * self.h / 2.0;
            }
        }
    }

    pub fn step(&mut self) {
        let level = self.level();
        self.kick(level);
        for f in &mut self.floats {
            f.y = (f.y + f.p / f.mass() * self.h).max(0.0);
        }
        let level = self.level();
        for f in &mut self.floats {
            // Drag, solved exactly over the step, on the part under water.
            let wet = f.shape.below(level - f.y) / f.shape.volume();
            let kept = fs_core::math::exp(-self.drag * wet * self.density / f.density * self.h);
            self.heat += f.p * f.p * (1.0 - kept * kept) / (2.0 * f.mass());
            f.p *= kept;
        }
        self.kick(level);
        self.steps += 1;
    }

    pub fn run(&mut self, steps: u64) {
        for _ in 0..steps {
            self.step();
        }
    }

    pub fn heat(&self) -> f64 {
        self.heat
    }

    /// Kinetic energy of what floats, and potential energy of everything, in the
    /// tank's own frame.
    pub fn energy(&self) -> f64 {
        let level = self.level();
        let g = self.felt();
        // The liquid as if it filled the tank to its level, less the holes.
        let mut sum = self.density * g * self.area * level * level / 2.0;
        for f in &self.floats {
            let wet = f.shape.below(level - f.y);
            sum -= self.density * g * (wet * f.y + f.shape.moment(level - f.y));
            sum += f.p * f.p / (2.0 * f.mass()) + f.mass() * g * (f.y + f.shape.height() / 2.0);
        }
        sum
    }

    /// What the scale under the tank reads, in newtons, from the pressure on the
    /// floor and whatever stands on it.
    pub fn scale(&self) -> f64 {
        let standing: f64 = self.floats.iter().map(|f| f.floor).sum();
        (self.pressure(0.0, self.level()) - self.air) * self.area + standing
    }

    pub fn weight(&self) -> f64 {
        (self.density * self.liquid + self.floats.iter().map(Float::mass).sum::<f64>()) * self.g
    }

    /// Whether everything has stopped, so that the pressure is that of liquid at
    /// rest: what still pushes is less than 1/10 000 of the whole weight.
    pub fn is_still(&self) -> bool {
        let (level, small) = (self.level(), 1e-4 * self.weight());
        let left =
            |i: usize| self.buoyancy(i, level) + self.floats[i].floor - self.floats[i].mass() * self.felt();
        (0..self.floats.len()).all(|i| {
            let f = &self.floats[i];
            f.held || (left(i).abs() < small && (f.p / f.mass()).abs() < 1e-3)
        })
    }

    /// The liquid is taken to get out of the way at once and without effort.
    pub fn quiet_liquid(&self) -> Approximation {
        let level = self.level();
        let pushed = |i: usize| {
            let f = &self.floats[i];
            if f.held {
                return 0.0;
            }
            let push = self.buoyancy(i, level) + f.floor - f.mass() * self.felt();
            let wet = f.shape.cut((level - f.y).min(f.shape.height() / 2.0)) > 0.0;
            if wet { (push / f.mass() / self.felt()).abs() } else { 0.0 }
        };
        let error = (0..self.floats.len()).map(pushed).fold(0.0, f64::max);
        Approximation::new("Liquid that moves aside freely", "Liquid with inertia of its own", error)
    }
}

/// Pressure up a column of fluid, from dP/dy = −ρg.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Column {
    Constant {
        density: f64,
    },
    /// Density follows pressure at one temperature: ρ = P·m/(k_BT).
    Gas {
        per_pascal: f64,
    },
}

impl Column {
    /// Pressure `high` above a place where it is `below`, in `steps` steps of
    /// the midpoint rule.
    pub fn pressure(self, below: f64, g: f64, high: f64, steps: usize) -> f64 {
        let density = |p: f64| match self {
            Column::Constant { density } => density,
            Column::Gas { per_pascal } => p * per_pascal,
        };
        let dy = high / steps as f64;
        (0..steps).fold(below, |p, _| {
            let middle = p - density(p) * g * dy / 2.0;
            p - density(middle) * g * dy
        })
    }
}
