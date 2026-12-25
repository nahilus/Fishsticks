//! What is in a field scene, and what each thing is made of. See
//! docs/engine/fields.md.

use crate::books::Tally;
use crate::mesh::{Factor, Mesh};
use crate::shape::{Piece, Shape, inductance};
use fs_core::constants::NATURE;
use fs_core::math::{PI, TAU, sin};
use fs_core::{Approximation, Id, Spacetime, V3};
use glam::DQuat;
use serde::{Deserialize, Serialize};
use std::rc::Rc;

/// The two constants of electromagnetism. The third, μ₀, follows from them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Nature {
    pub c: f64,
    /// ε₀, measured to about 2 parts in 10¹⁰ (CODATA 2022).
    pub epsilon: f64,
}

impl Default for Nature {
    fn default() -> Self {
        Self { c: NATURE.c, epsilon: 8.854_187_818_8e-12 }
    }
}

impl Nature {
    /// μ₀ = 1/(ε₀c²)
    pub fn mu(&self) -> f64 {
        1.0 / (self.epsilon * self.c * self.c)
    }

    /// k_e = 1/(4πε₀)
    pub fn k(&self) -> f64 {
        1.0 / (4.0 * PI * self.epsilon)
    }

    /// μ₀/4π = k_e/c²
    pub fn km(&self) -> f64 {
        self.k() / (self.c * self.c)
    }
}

/// An emf from outside: steady, or swinging as `peak` sin(`omega` t).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Battery {
    pub steady: f64,
    pub peak: f64,
    pub omega: f64,
}

impl Battery {
    pub fn volts(&self, t: f64) -> f64 {
        self.steady + if self.peak == 0.0 { 0.0 } else { self.peak * sin(self.omega * t) }
    }
}

/// What metal is held at.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Rule {
    /// Joined to a battery or, at zero, to the ground.
    Volts(f64),
    /// Cut off, so that its charge stays.
    Charge(f64),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    /// Charge fixed evenly in a shape. For `Shape::Line` it is per metre.
    Charged {
        shape: Shape,
        charge: f64,
    },
    /// A straight wire without end.
    Wire {
        current: f64,
    },
    /// A wire that charges two small balls at its ends.
    Gap {
        half: f64,
        current: f64,
        charge: f64,
    },
    /// Evenly magnetised along its axis. `current` is what circles its side,
    /// magnetisation times length.
    Magnet {
        radius: f64,
        half: f64,
        current: f64,
    },
    /// Fed so that its current stays the same.
    Coil {
        radius: f64,
        half: f64,
        turns: f64,
        current: f64,
    },
    /// Closed on itself through a resistance and perhaps a battery. `linked` is
    /// the flux through all turns, its own included; it is what the emf changes.
    Circuit {
        radius: f64,
        half: f64,
        turns: f64,
        ohms: f64,
        battery: Battery,
        linked: f64,
    },
    Metal {
        mesh: Mesh,
        rule: Rule,
    },
    /// Nothing but a place to look from.
    Mark,
    /// It was taken away.
    Gone,
}

/// How something moves.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Motion {
    /// Pushed by forces.
    Free { p: V3 },
    /// Led by a hand, at a steady velocity and spin.
    Held { u: V3, spin: V3 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Thing {
    pub name: String,
    pub kind: Kind,
    pub mass: f64,
    pub at: V3,
    pub turn: DQuat,
    pub motion: Motion,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NewThing {
    pub name: String,
    pub kind: Kind,
    pub at: V3,
    pub axis: V3,
    pub velocity: V3,
    pub spin: V3,
    /// Mass, if forces may move it.
    pub free: Option<f64>,
}

impl NewThing {
    pub fn new(name: &str, kind: Kind) -> Self {
        let zero = V3::ZERO;
        Self { name: name.into(), kind, at: zero, axis: V3::Z, velocity: zero, spin: zero, free: None }
    }

    /// A small charged ball.
    pub fn charge(name: &str, charge: f64, radius: f64) -> Self {
        Self::new(name, Kind::Charged { shape: Shape::Ball { radius }, charge })
    }

    pub fn at(mut self, at: V3) -> Self {
        self.at = at;
        self
    }

    pub fn axis(mut self, axis: V3) -> Self {
        self.axis = axis;
        self
    }

    pub fn moving(mut self, velocity: V3) -> Self {
        self.velocity = velocity;
        self
    }

    pub fn spinning(mut self, spin: V3) -> Self {
        self.spin = spin;
        self
    }

    pub fn free(mut self, mass: f64) -> Self {
        self.free = Some(mass);
        self
    }
}

/// Fields from far away, the same everywhere in the scene, as measured by its
/// starting point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Uniform {
    pub e: V3,
    pub b: V3,
    /// Gravity near the ground.
    pub g: V3,
}

/// The even fields of a scene, as its starting point measures them, and whether
/// things have weight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FarAway {
    pub e: V3,
    pub b: V3,
    pub g: bool,
}

/// What follows from where things are: charge on metal, and currents.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Settled {
    /// Charge per area, and place, of each panel of all metal.
    pub sheet: Vec<([V3; 3], f64)>,
    /// Potential of each thing that is metal, else 0.
    pub volts: Vec<f64>,
    /// Current in one turn, or the total around a magnet, and how fast it changes.
    pub current: Vec<f64>,
    pub rate: Vec<f64>,
    /// Energy in the currents of circuits.
    pub magnetic: f64,
    /// Currents in the middle of the last step.
    pub middle: Vec<f64>,
}

/// The metal a factor was made for, and the factor.
pub(crate) type Solved = (Vec<([V3; 3], usize, Rule)>, Factor);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lab {
    pub(crate) nature: Nature,
    pub(crate) spacetime: Spacetime,
    pub(crate) things: Vec<Thing>,
    pub(crate) uniform: Uniform,
    pub(crate) h: f64,
    pub(crate) step: u64,
    pub(crate) now: Settled,
    /// Pieces that each force or flux is added over, per direction.
    pub(crate) fineness: usize,
    pub(crate) tally: Tally,
    #[serde(skip)]
    pub(crate) factor: Option<Rc<Solved>>,
    #[cfg(feature = "sabotage")]
    #[serde(skip)]
    pub sabotage: Option<crate::Sabotage>,
}

impl Lab {
    /// The scene's starting point: an observer that nothing pushes.
    pub const START: Id = Id(0);

    /// Slow motion: Coulomb, Biot and Savart, and Faraday, all acting at once.
    pub fn new(h: f64) -> Self {
        Self::with(Nature::default(), false, h)
    }

    /// Steady motion at any speed, with exact fields. Only charges may move
    /// freely here.
    pub fn fast(h: f64) -> Self {
        Self::with(Nature::default(), true, h)
    }

    fn with(nature: Nature, fast: bool, h: f64) -> Self {
        let start = Thing {
            name: "Start".into(),
            kind: Kind::Mark,
            mass: 0.0,
            at: V3::ZERO,
            turn: DQuat::IDENTITY,
            motion: Motion::Held { u: V3::ZERO, spin: V3::ZERO },
        };
        let mut lab = Self {
            nature,
            spacetime: if fast { Spacetime::Minkowski { c: nature.c } } else { Spacetime::Galilean },
            things: vec![start],
            uniform: Uniform::default(),
            h,
            step: 0,
            now: Settled::default(),
            fineness: 8,
            tally: Tally::default(),
            factor: None,
            #[cfg(feature = "sabotage")]
            sabotage: None,
        };
        lab.edited();
        lab
    }

    /// Place, velocity and axis are relative to the starting point.
    pub fn add(&mut self, new: NewThing) -> Id {
        let u = new.velocity;
        assert!(new.free.is_none() || !matches!(new.kind, Kind::Metal { .. }), "metal is held in place");
        let motion = match new.free {
            Some(m) => Motion::Free { p: self.spacetime.momentum(u, m) },
            None => Motion::Held { u, spin: new.spin },
        };
        if self.is_fast() {
            let charged = matches!(new.kind, Kind::Charged { .. });
            assert!(charged || new.free.is_none(), "near light speed only charges move freely");
            assert!(!matches!(new.kind, Kind::Metal { .. } | Kind::Circuit { .. }), "settles at once");
            assert!(new.spin == V3::ZERO, "nothing is rigid near light speed");
        }
        let thing = Thing {
            name: new.name,
            kind: new.kind,
            mass: new.free.unwrap_or(0.0),
            at: new.at,
            turn: DQuat::from_rotation_arc(V3::Z, new.axis.normalize()),
            motion,
        };
        self.keeping_currents(|l| l.things.push(thing));
        Id(self.things.len() as u32 - 1)
    }

    /// Its place in the list stays, so that no other thing changes its `Id`.
    pub fn remove(&mut self, id: Id) {
        self.keeping_currents(|l| {
            let t = &mut l.things[id.0 as usize];
            (t.kind, t.name) = (Kind::Gone, String::new());
            t.motion = Motion::Held { u: V3::ZERO, spin: V3::ZERO };
        });
    }

    /// Exact fields of steady motion, at any speed.
    pub fn is_fast(&self) -> bool {
        self.spacetime != Spacetime::Galilean
    }

    pub fn uniform_electric(&mut self, e: V3) {
        self.uniform.e = e;
        self.edited();
    }

    pub fn uniform_magnetic(&mut self, b: V3) {
        self.keeping_currents(|l| l.uniform.b = b);
    }

    /// Weight near the ground: the constant field g, pointing down.
    pub fn gravity(&mut self, g: V3) {
        self.uniform.g = g;
        self.edited();
    }

    pub fn set_fineness(&mut self, n: usize) {
        self.fineness = n;
        self.edited();
    }

    /// Change something by hand. Currents stay what they were, and the books
    /// start again.
    fn keeping_currents(&mut self, change: impl FnOnce(&mut Self)) {
        let mut currents = self.now.current.clone();
        change(self);
        currents.resize(self.things.len(), 0.0);
        let circuits = self.circuits();
        let link = |&i: &usize| {
            let mutual: f64 = circuits.iter().map(|&k| self.mutual(i, k) * currents[k]).sum();
            self.linked_from_others(i) + mutual
        };
        let links: Vec<f64> = circuits.iter().map(link).collect();
        for (&i, l) in circuits.iter().zip(links) {
            if let Kind::Circuit { linked, .. } = &mut self.things[i].kind {
                *linked = l;
            }
        }
        self.edited();
    }

    pub fn set_place(&mut self, id: Id, at: V3) {
        self.keeping_currents(|l| l.things[id.0 as usize].at = at);
    }

    pub fn set_axis(&mut self, id: Id, axis: V3) {
        self.keeping_currents(|l| {
            l.things[id.0 as usize].turn = DQuat::from_rotation_arc(V3::Z, axis.normalize());
        });
    }

    /// Let go of something with this mass, or take hold of it where it is.
    pub fn set_free(&mut self, id: Id, mass: Option<f64>) {
        let i = id.0 as usize;
        let u = self.velocity_of(i);
        let t = &mut self.things[i];
        t.mass = mass.unwrap_or(0.0);
        t.motion = match mass {
            Some(m) => Motion::Free { p: self.spacetime.momentum(u, m) },
            None => Motion::Held { u: V3::ZERO, spin: V3::ZERO },
        };
        self.edited();
    }

    pub fn set_velocity(&mut self, id: Id, velocity: V3) {
        let spacetime = self.spacetime;
        let t = &mut self.things[id.0 as usize];
        match &mut t.motion {
            Motion::Free { p } => *p = spacetime.momentum(velocity, t.mass),
            Motion::Held { u, .. } => *u = velocity,
        }
        self.edited();
    }

    /// A hand leads something at this velocity from now on. Unlike the changes
    /// above, this is part of the motion: currents answer to it, and the work of
    /// the hand is counted.
    pub fn lead(&mut self, id: Id, velocity: V3) {
        if let Motion::Held { u, .. } = &mut self.things[id.0 as usize].motion {
            *u = velocity;
        }
    }

    /// The same for turning, in radians per second about this axis.
    pub fn crank(&mut self, id: Id, turning: V3) {
        if let Motion::Held { spin, .. } = &mut self.things[id.0 as usize].motion {
            *spin = turning;
        }
    }

    pub fn set_kind(&mut self, id: Id, kind: Kind) {
        self.keeping_currents(|l| l.things[id.0 as usize].kind = kind);
    }

    /// Recompute what follows from the state, and open new books.
    pub(crate) fn edited(&mut self) {
        self.now.middle.clear();
        self.settle();
        self.tally = Tally { on_metal: self.metal_charge(), ..Tally::default() };
        self.tally.stored = self.stored();
        self.tally.kinetic = self.kinetic();
        self.tally.momentum = self.momentum();
    }

    // ---- reading what does not depend on the observer

    pub fn ids(&self) -> impl Iterator<Item = Id> + '_ {
        (0..self.things.len()).filter(|&i| self.things[i].kind != Kind::Gone).map(|i| Id(i as u32))
    }

    pub fn find(&self, name: &str) -> Option<Id> {
        self.things.iter().position(|t| t.name == name).map(|i| Id(i as u32))
    }

    pub fn name(&self, id: Id) -> &str {
        &self.things[id.0 as usize].name
    }

    pub fn kind(&self, id: Id) -> &Kind {
        &self.things[id.0 as usize].kind
    }

    pub fn mass(&self, id: Id) -> Option<f64> {
        let t = &self.things[id.0 as usize];
        matches!(t.motion, Motion::Free { .. }).then_some(t.mass)
    }

    /// Current in each turn, or the total around a magnet.
    pub fn current(&self, id: Id) -> f64 {
        self.now.current[id.0 as usize]
    }

    /// Amperes per second in each turn of a circuit.
    pub fn current_rate(&self, id: Id) -> f64 {
        self.now.rate[id.0 as usize]
    }

    /// How a hand turns it, in radians per second about this axis.
    pub fn spin(&self, id: Id) -> V3 {
        self.spin_of(id.0 as usize)
    }

    /// Self-inductance of a circuit, else 0.
    pub fn inductance(&self, id: Id) -> f64 {
        self.mutual(id.0 as usize, id.0 as usize)
    }

    /// Potential of a piece of metal, against a point far away.
    pub fn volts(&self, id: Id) -> f64 {
        self.now.volts[id.0 as usize]
    }

    /// Charge is the same for every observer.
    pub fn charge(&self, id: Id) -> f64 {
        let i = id.0 as usize;
        match self.things[i].kind {
            Kind::Charged { charge, .. } => charge,
            Kind::Metal { .. } => self.metal_charge()[i],
            _ => 0.0,
        }
    }

    pub fn nature(&self) -> Nature {
        self.nature
    }

    pub fn step_size(&self) -> f64 {
        self.h
    }

    pub fn step_number(&self) -> u64 {
        self.step
    }

    pub fn time(&self) -> f64 {
        self.step as f64 * self.h
    }

    /// Fields from far away, as the starting point measures them.
    pub fn far_away(&self) -> FarAway {
        FarAway { e: self.uniform.e, b: self.uniform.b, g: self.uniform.g != V3::ZERO }
    }

    /// Energy kept in the arrangement of charges and in currents.
    pub fn stored_energy(&self) -> f64 {
        self.stored()
    }

    /// Charge on each thing that is metal, else 0.
    pub(crate) fn metal_charge(&self) -> Vec<f64> {
        let own = |i| self.sheet_of(i).iter().map(|(p, s)| crate::mesh::area(p) * s).sum();
        (0..self.things.len()).map(own).collect()
    }

    /// The panels of a piece of metal and the charge per area on each.
    pub(crate) fn sheet_of(&self, i: usize) -> &[([V3; 3], f64)] {
        let size = |t: &Thing| if let Kind::Metal { mesh, .. } = &t.kind { mesh.len() } else { 0 };
        let from: usize = self.things[..i].iter().map(size).sum();
        &self.now.sheet[from..from + size(&self.things[i])]
    }

    /// Everything left out of the equations, and its size now.
    pub fn approximations(&self) -> Vec<Approximation> {
        let mut out = vec![];
        let add =
            |out: &mut Vec<_>, name, replaces, error| out.push(Approximation::new(name, replaces, error));
        if !self.is_fast() {
            let speed = (0..self.things.len()).map(|i| self.velocity_of(i).length()).fold(0.0, f64::max);
            let beta = speed / self.nature.c;
            add(&mut out, "Fields act at once", "Fields travelling at c", beta * beta);
        }
        let metal = |t: &&Thing| matches!(t.kind, Kind::Metal { .. });
        if let Some(n) = self.things.iter().filter(metal).map(|t| t.panels()).min() {
            add(&mut out, "Metal made of flat pieces", "A smooth surface", 4.0 / n as f64);
        }
        if self.uniform.g != V3::ZERO {
            let high = self.things.iter().map(|t| t.at.length()).fold(0.0, f64::max);
            add(&mut out, "Uniform gravity", "GMm/r²", 2.0 * high / fs_core::constants::EARTH_RADIUS);
        }
        out
    }

    /// A number that changes if any bit of the state does.
    pub fn digest(&self) -> u64 {
        let bytes = postcard::to_allocvec(self).expect("a lab can always be written");
        bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    }

    // ---- helpers in the solver's frame

    pub(crate) fn velocity_of(&self, i: usize) -> V3 {
        let t = &self.things[i];
        match t.motion {
            Motion::Free { p } => self.spacetime.velocity(p, t.mass),
            Motion::Held { u, .. } => u,
        }
    }

    pub(crate) fn spin_of(&self, i: usize) -> V3 {
        match self.things[i].motion {
            Motion::Free { .. } => V3::ZERO,
            Motion::Held { spin, .. } => spin,
        }
    }

    pub(crate) fn circuits(&self) -> Vec<usize> {
        (0..self.things.len()).filter(|&i| matches!(self.things[i].kind, Kind::Circuit { .. })).collect()
    }

    /// Flux that circuit `i` gets from circuit `j` for each ampere in `j`.
    pub(crate) fn mutual(&self, i: usize, j: usize) -> f64 {
        let km = self.nature.km();
        if i == j {
            let Kind::Circuit { radius, half, turns, .. } = self.things[i].kind else { return 0.0 };
            return km * turns * turns * inductance(radius, half);
        }
        self.linkage(i, j) * km * self.things[j].turns()
    }

    /// ∮A·ds through all turns of `i`, for one ampere-turn in `j`, over μ₀/4π.
    fn linkage(&self, i: usize, j: usize) -> f64 {
        let (to, from) = (&self.things[i], &self.things[j]);
        let Some(shape) = from.shape() else { return 0.0 };
        let back = from.turn.inverse();
        let part = |p: Placed| (back * p.run).dot(shape.unit(back * (to.at + p.at - from.at)).a);
        self.pieces_facing(i, j).0.into_iter().map(part).sum::<f64>() * to.turns()
    }

    /// The pieces of `i` to add over in the field of `j`. Two windings on one
    /// axis need far fewer, and push each other only along it: that axis is
    /// given as well.
    pub(crate) fn pieces_facing(&self, i: usize, j: usize) -> (Vec<Placed>, Option<V3>) {
        let (a, b) = (&self.things[i], &self.things[j]);
        let (Some(own @ Shape::Coil { .. }), Some(Shape::Coil { .. })) = (a.shape(), b.shape()) else {
            return (a.pieces(self.fineness), None);
        };
        let (axis, other, apart) = (a.turn * V3::Z, b.turn * V3::Z, b.at - a.at);
        let near = 1e-14;
        let straight = |v: V3| v.cross(axis).length_squared() <= near * near * own.reach() * own.reach();
        // Sideways motion, or a turn, makes an emf that differs around the axis.
        let u = self.velocity_of(i) - self.velocity_of(j);
        let level = u.cross(axis).length_squared() <= near * near * u.length_squared()
            && self.spin_of(i) == V3::ZERO
            && self.spin_of(j) == V3::ZERO;
        if level && other.cross(axis).length_squared() <= near * near && straight(apart) {
            (a.placed(own.heights(self.fineness)), Some(axis))
        } else {
            (a.pieces(self.fineness), None)
        }
    }

    /// Flux through all turns of `i` from the steady current in `j`.
    pub(crate) fn flux_from(&self, i: usize, j: usize) -> f64 {
        let amps = self.things[j].steady();
        if amps == 0.0 { 0.0 } else { self.nature.km() * amps * self.linkage(i, j) }
    }

    /// Flux through all turns of `i` from far away.
    pub(crate) fn far_flux(&self, i: usize) -> f64 {
        let t = &self.things[i];
        let Some(Shape::Coil { radius, .. }) = t.shape() else { return 0.0 };
        self.uniform.b.dot(t.turn * V3::Z) * PI * radius * radius * t.turns()
    }

    /// Flux through circuit `i` from everything that is not a circuit.
    pub(crate) fn linked_from_others(&self, i: usize) -> f64 {
        let steady = |&j: &usize| !matches!(self.things[j].kind, Kind::Circuit { .. });
        let near: f64 = (0..self.things.len()).filter(steady).map(|j| self.flux_from(i, j)).sum();
        near + self.far_flux(i)
    }
}

/// A piece of a thing, turned with it, and measured from its middle.
pub(crate) struct Placed {
    pub at: V3,
    pub charge: f64,
    pub run: V3,
}

impl Thing {
    pub fn shape(&self) -> Option<Shape> {
        match self.kind {
            Kind::Charged { shape, .. } => Some(shape),
            Kind::Wire { .. } => Some(Shape::Line),
            Kind::Gap { half, .. } => Some(Shape::Gap { half }),
            Kind::Magnet { radius, half, .. }
            | Kind::Coil { radius, half, .. }
            | Kind::Circuit { radius, half, .. } => Some(Shape::Coil { radius, half }),
            Kind::Metal { .. } | Kind::Mark | Kind::Gone => None,
        }
    }

    pub fn turns(&self) -> f64 {
        match self.kind {
            Kind::Coil { turns, .. } | Kind::Circuit { turns, .. } => turns,
            _ => 1.0,
        }
    }

    pub fn charge(&self) -> f64 {
        match self.kind {
            Kind::Charged { charge, .. } | Kind::Gap { charge, .. } => charge,
            _ => 0.0,
        }
    }

    /// Ampere-turns that do not depend on anything else.
    pub fn steady(&self) -> f64 {
        match self.kind {
            Kind::Wire { current } | Kind::Gap { current, .. } | Kind::Magnet { current, .. } => current,
            Kind::Coil { turns, current, .. } => turns * current,
            _ => 0.0,
        }
    }

    pub fn panels(&self) -> usize {
        if let Kind::Metal { mesh, .. } = &self.kind { mesh.len() } else { 0 }
    }

    pub fn pieces(&self, n: usize) -> Vec<Placed> {
        self.placed(self.shape().map_or(vec![], |s| s.pieces(n)))
    }

    fn placed(&self, pieces: Vec<Piece>) -> Vec<Placed> {
        let place = |p: Piece| Placed { at: self.turn * p.at, charge: p.charge, run: self.turn * p.run };
        pieces.into_iter().map(place).collect()
    }

    /// The attitude after `dt` seconds of this spin.
    pub fn turned(&self, spin: V3, dt: f64) -> DQuat {
        let angle = spin.length() * dt;
        if angle == 0.0 {
            return self.turn;
        }
        let about = spin.normalize();
        (DQuat::from_axis_angle(about, angle % TAU) * self.turn).normalize()
    }
}
