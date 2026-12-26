//! The state of a scene of bodies, and the tree of anchors that positions are
//! stored in. See docs/engine/state.md and docs/engine/frames.md.

use crate::force::Force;
use crate::solid::Solid;
use crate::step::{Method, Record};
use fs_core::math::{spin_cross, turn};
use fs_core::{Constants, Id, Spacetime, System, V3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum NodeKind {
    /// Index into `World::bodies`.
    Body(usize),
    /// A point fixed in its parent body, given in the body's own axes.
    Marker {
        local: V3,
    },
    /// Moves at constant velocity. Has no mass, so nothing can push it: it is
    /// either an inertial observer or something held by an outside agent.
    Free {
        velocity: V3,
    },
    Gone,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Node {
    pub name: String,
    pub parent: Option<Id>,
    /// Position relative to the parent. Markers use `local` instead.
    pub offset: V3,
    pub kind: NodeKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Body {
    pub id: Id,
    pub solid: Solid,
    pub mass: f64,
    pub inertia: f64,
    pub charge: f64,
    /// Relative to the solver frame.
    pub p: V3,
    pub angle: f64,
    /// Angular momentum about the body's own centre.
    pub spin: f64,
    pub heat: f64,
    /// Time read by a clock on the body.
    pub proper: f64,
}

impl Body {
    pub fn omega(&self) -> f64 {
        if self.inertia > 0.0 { self.spin / self.inertia } else { 0.0 }
    }
}

/// What to add to a scene. Velocities are given relative to an anchor when it
/// is added, never on their own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NewBody {
    pub name: String,
    pub solid: Solid,
    pub mass: f64,
    pub charge: f64,
    pub angle: f64,
    pub omega: f64,
}

impl NewBody {
    pub fn new(name: &str, mass: f64, solid: Solid) -> Self {
        Self { name: name.into(), solid, mass, charge: 0.0, angle: 0.0, omega: 0.0 }
    }

    pub fn point(name: &str, mass: f64) -> Self {
        Self::new(name, mass, Solid::Point)
    }

    pub fn charge(self, charge: f64) -> Self {
        Self { charge, ..self }
    }

    pub fn angle(self, angle: f64) -> Self {
        Self { angle, ..self }
    }

    pub fn omega(self, omega: f64) -> Self {
        Self { omega, ..self }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub(crate) spacetime: Spacetime,
    pub(crate) constants: Constants,
    pub(crate) h: f64,
    pub(crate) step: u64,
    pub(crate) method: Method,
    pub(crate) nodes: Vec<Node>,
    pub(crate) bodies: Vec<Body>,
    pub(crate) forces: Vec<Force>,
    pub(crate) grips: Vec<crate::contact::Grip>,
    /// What the last step did, kept for the books. Rebuilt by every step.
    #[serde(skip)]
    pub(crate) record: Record,
    #[cfg(feature = "sabotage")]
    #[serde(skip)]
    pub sabotage: Option<crate::step::Sabotage>,
}

impl World {
    /// The marker every world starts with. It moves freely, so it is an
    /// inertial observer, but it is not a special place.
    pub const START: Id = Id(0);

    pub fn new(spacetime: Spacetime, step_size: f64) -> Self {
        let mut constants = Constants::default();
        if let Spacetime::Minkowski { c } = spacetime {
            constants.c = c;
        }
        let start = Node {
            name: "Start".into(),
            parent: None,
            offset: V3::ZERO,
            kind: NodeKind::Free { velocity: V3::ZERO },
        };
        Self {
            spacetime,
            constants,
            h: step_size,
            step: 0,
            method: Method::Leapfrog,
            nodes: vec![start],
            bodies: vec![],
            forces: vec![],
            grips: vec![],
            record: Record::default(),
            #[cfg(feature = "sabotage")]
            sabotage: None,
        }
    }

    // ---- building -------------------------------------------------------

    /// Add a body at `offset` from `anchor`, moving at `velocity` relative to it.
    pub fn add(&mut self, new: NewBody, anchor: Id, offset: V3, velocity: V3) -> Id {
        assert!(new.mass >= 0.0, "mass must not be negative");
        let u = self.combine(self.node_velocity(anchor), velocity);
        let id = self.insert(Node {
            name: new.name,
            parent: Some(anchor),
            offset,
            kind: NodeKind::Body(self.bodies.len()),
        });
        let inertia = new.solid.inertia(new.mass);
        let p = if new.mass > 0.0 {
            self.spacetime.momentum(u, new.mass)
        } else {
            velocity // A massless particle is given its momentum directly.
        };
        self.bodies.push(Body {
            id,
            mass: new.mass,
            inertia,
            charge: new.charge,
            p,
            angle: new.angle,
            spin: inertia * new.omega,
            heat: 0.0,
            proper: 0.0,
            solid: new.solid,
        });
        id
    }

    /// Add a point fixed in `body`, given in the body's own axes.
    pub fn add_marker(&mut self, name: &str, body: Id, local: V3) -> Id {
        assert!(self.body_index(body).is_some(), "a marker must sit on a body");
        self.insert(Node {
            name: name.into(),
            parent: Some(body),
            offset: V3::ZERO,
            kind: NodeKind::Marker { local },
        })
    }

    /// Add a massless observer moving at constant velocity relative to `anchor`'s
    /// present motion. It is always inertial.
    pub fn add_free(&mut self, name: &str, anchor: Id, offset: V3, velocity: V3) -> Id {
        let velocity = self.combine(self.node_velocity(anchor), velocity);
        // Stored from the start marker, which is also free, so that nothing
        // that accelerates can carry it along.
        let offset = offset + self.separation(anchor, Self::START);
        self.insert(Node {
            name: name.into(),
            parent: Some(Self::START),
            offset,
            kind: NodeKind::Free { velocity },
        })
    }

    /// Add Earth as a real body, not spinning, and a marker on its surface.
    pub fn add_earth(&mut self) -> (Id, Id) {
        use fs_core::constants::{EARTH_MASS, EARTH_RADIUS};
        let solid = Solid::Sphere { radius: EARTH_RADIUS };
        let earth = NewBody::new("Earth", EARTH_MASS, solid);
        let earth = self.add(earth, Self::START, V3::new(0.0, -EARTH_RADIUS, 0.0), V3::ZERO);
        let ground = self.add_marker("Ground", earth, V3::new(0.0, EARTH_RADIUS, 0.0));
        (earth, ground)
    }

    pub fn add_force(&mut self, force: Force) -> usize {
        if let Spacetime::Minkowski { .. } = self.spacetime {
            assert!(
                force.allowed_in_minkowski(),
                "{} acts instantly at a distance, so it cannot exist in Minkowski spacetime",
                force.name()
            );
        }
        self.forces.push(force);
        self.forces.len() - 1
    }

    /// Choose the solver frame: the one in which everything's total momentum is
    /// zero. No internal force can accelerate it. Call once a scene is built.
    pub fn settle(&mut self) {
        let total: f64 = self.bodies.iter().map(|b| b.mass).sum();
        if self.spacetime != Spacetime::Galilean || total == 0.0 {
            return;
        }
        let v = self.bodies.iter().fold(V3::ZERO, |s, b| s + b.p) / total;
        self.boost(v);
        // The heaviest body takes the rounding, so the total is exactly zero.
        let heaviest = (0..self.bodies.len())
            .max_by(|&a, &b| self.bodies[a].mass.total_cmp(&self.bodies[b].mass))
            .unwrap();
        let others =
            (0..self.bodies.len()).filter(|&i| i != heaviest).fold(V3::ZERO, |s, i| s + self.bodies[i].p);
        self.bodies[heaviest].p = -others;
    }

    /// Solve from a frame moving at `v` relative to the present one. No relative
    /// measurement may change; that is law REL-2.
    pub fn boost(&mut self, v: V3) {
        assert_eq!(self.spacetime, Spacetime::Galilean, "a Minkowski boost needs worldlines");
        for b in &mut self.bodies {
            b.p -= v * b.mass;
        }
        for n in &mut self.nodes {
            if let NodeKind::Free { velocity } = &mut n.kind {
                *velocity -= v;
            }
        }
    }

    /// Take something out of the scene, with its markers and any force that
    /// names it. What was anchored to it is anchored to its parent instead.
    pub fn remove(&mut self, id: Id) {
        assert!(id != Self::START, "the start marker stays");
        let parent = self.node(id).parent.unwrap_or(Self::START);
        let markers: Vec<Id> = self
            .anchors()
            .filter(|&m| {
                self.node(m).parent == Some(id) && matches!(self.node(m).kind, NodeKind::Marker { .. })
            })
            .collect();
        for m in markers {
            self.remove(m);
        }
        let children: Vec<Id> = self.anchors().filter(|&c| self.node(c).parent == Some(id)).collect();
        for c in children {
            self.set_parent(c, parent);
        }
        self.forces.retain(|f| !f.names(id));
        if let Some(i) = self.body_index(id) {
            self.bodies.remove(i);
            for n in &mut self.nodes {
                match &mut n.kind {
                    NodeKind::Body(j) if *j > i => *j -= 1,
                    _ => {}
                }
            }
        }
        self.nodes[id.0 as usize] = Node::gone();
        self.grips.clear();
        self.record = Record::default();
    }

    /// Store `child` relative to a different anchor. Bookkeeping only (REL-1).
    pub fn set_parent(&mut self, child: Id, parent: Id) {
        if matches!(self.node(child).kind, NodeKind::Marker { .. }) {
            panic!("a marker belongs to its body");
        }
        let mut up = Some(parent);
        while let Some(id) = up {
            assert!(id != child, "an anchor cannot depend on itself");
            up = self.node(id).parent;
        }
        let offset = self.separation(child, parent);
        let node = &mut self.nodes[child.0 as usize];
        node.parent = Some(parent);
        node.offset = offset;
    }

    pub(crate) fn insert(&mut self, node: Node) -> Id {
        self.nodes.push(node);
        Id(self.nodes.len() as u32 - 1)
    }

    pub(crate) fn combine(&self, v: V3, relative: V3) -> V3 {
        self.spacetime.relative_velocity(relative, -v)
    }

    // ---- looking up -----------------------------------------------------

    pub fn spacetime(&self) -> Spacetime {
        self.spacetime
    }

    pub fn constants(&self) -> &Constants {
        &self.constants
    }

    pub fn constants_mut(&mut self) -> &mut Constants {
        &mut self.constants
    }

    pub fn step_size(&self) -> f64 {
        self.h
    }

    pub fn set_step_size(&mut self, h: f64) {
        self.h = h;
    }

    pub fn set_method(&mut self, method: Method) {
        self.method = method;
    }

    pub fn method(&self) -> Method {
        self.method
    }

    /// How many bodies and markers were ever made, removed ones included.
    pub fn places(&self) -> usize {
        self.nodes.len()
    }

    pub fn step_number(&self) -> u64 {
        self.step
    }

    /// Step number × step size: coordinate time in the solver frame.
    pub fn time(&self) -> f64 {
        self.step as f64 * self.h
    }

    pub fn forces(&self) -> &[Force] {
        &self.forces
    }

    pub fn forces_mut(&mut self) -> &mut [Force] {
        &mut self.forces
    }

    pub fn name(&self, id: Id) -> &str {
        &self.node(id).name
    }

    pub fn find(&self, name: &str) -> Option<Id> {
        let same = |n: &Node| n.name.eq_ignore_ascii_case(name) && n.kind != NodeKind::Gone;
        self.nodes.iter().position(same).map(|i| Id(i as u32))
    }

    pub fn body_ids(&self) -> impl Iterator<Item = Id> + '_ {
        self.bodies.iter().map(|b| b.id)
    }

    /// Everything that can be measured from: bodies, markers and free observers.
    pub fn anchors(&self) -> impl Iterator<Item = Id> + '_ {
        let ids = (0..self.nodes.len()).map(|i| Id(i as u32));
        ids.filter(|&id| self.node(id).kind != NodeKind::Gone)
    }

    pub fn everything(&self) -> System {
        System::new(self.body_ids())
    }

    pub(crate) fn is_gone(&self, id: Id) -> bool {
        self.node(id).kind == NodeKind::Gone
    }

    pub fn is_body(&self, id: Id) -> bool {
        self.body_index(id).is_some()
    }

    pub fn mass(&self, id: Id) -> f64 {
        self.body(id).mass
    }

    pub fn charge(&self, id: Id) -> f64 {
        self.body(id).charge
    }

    pub fn inertia(&self, id: Id) -> f64 {
        self.body(id).inertia
    }

    pub fn solid(&self, id: Id) -> &Solid {
        &self.body(id).solid
    }

    /// Internal energy gained since the start, the same for every observer.
    pub fn internal_energy(&self, id: Id) -> f64 {
        self.body(id).heat
    }

    /// What a clock on the body reads.
    pub fn proper_time(&self, id: Id) -> f64 {
        self.body(id).proper
    }

    pub fn parent(&self, id: Id) -> Option<Id> {
        self.node(id).parent
    }

    /// The body an anchor belongs to, or `None` for a free one.
    pub fn owner(&self, id: Id) -> Option<Id> {
        match self.node(id).kind {
            NodeKind::Body(_) => Some(id),
            NodeKind::Marker { .. } => self.node(id).parent,
            _ => None,
        }
    }

    pub(crate) fn node(&self, id: Id) -> &Node {
        &self.nodes[id.0 as usize]
    }

    pub(crate) fn node_mut(&mut self, id: Id) -> &mut Node {
        &mut self.nodes[id.0 as usize]
    }

    pub(crate) fn body_index(&self, id: Id) -> Option<usize> {
        match self.nodes.get(id.0 as usize)?.kind {
            NodeKind::Body(i) => Some(i),
            _ => None,
        }
    }

    pub(crate) fn body(&self, id: Id) -> &Body {
        &self.bodies[self.body_index(id).expect("this anchor is not a body")]
    }

    pub(crate) fn owner_index(&self, id: Id) -> Option<usize> {
        self.owner(id).and_then(|o| self.body_index(o))
    }

    // ---- the anchor tree ------------------------------------------------

    pub(crate) fn depth(&self, mut id: Id) -> usize {
        let mut d = 0;
        while let Some(p) = self.node(id).parent {
            id = p;
            d += 1;
        }
        d
    }

    /// Position relative to the parent, in fixed axes.
    fn offset_from_parent(&self, id: Id) -> V3 {
        let node = self.node(id);
        match node.kind {
            NodeKind::Marker { local } => turn(local, self.body(node.parent.unwrap()).angle),
            _ => node.offset,
        }
    }

    /// Where `a` is relative to `b`. Walks up only to the nearest shared anchor,
    /// so large distances from anything else never enter the sum.
    pub(crate) fn separation(&self, mut a: Id, mut b: Id) -> V3 {
        let (mut from_a, mut from_b) = (V3::ZERO, V3::ZERO);
        let (mut da, mut db) = (self.depth(a), self.depth(b));
        while a != b {
            if da >= db {
                from_a += self.offset_from_parent(a);
                a = self.node(a).parent.unwrap();
                da -= 1;
            } else {
                from_b += self.offset_from_parent(b);
                b = self.node(b).parent.unwrap();
                db -= 1;
            }
        }
        from_a - from_b
    }

    pub(crate) fn velocity_of(&self, body: usize) -> V3 {
        let b = &self.bodies[body];
        self.spacetime.velocity(b.p, b.mass)
    }

    /// Velocity of any anchor relative to the solver frame.
    pub(crate) fn node_velocity(&self, id: Id) -> V3 {
        match self.node(id).kind {
            NodeKind::Body(i) => self.velocity_of(i),
            NodeKind::Free { velocity } => velocity,
            NodeKind::Marker { local } => {
                let i = self.owner_index(id).unwrap();
                let b = &self.bodies[i];
                self.velocity_of(i) + spin_cross(b.omega(), turn(local, b.angle))
            }
            NodeKind::Gone => panic!("this anchor was removed"),
        }
    }

    // ---- saving ---------------------------------------------------------

    /// Everything the next step reads, as bytes.
    pub fn save(&self) -> Vec<u8> {
        postcard::to_stdvec(self).expect("a world can always be saved")
    }

    pub fn restore(bytes: &[u8]) -> Result<Self, postcard::Error> {
        postcard::from_bytes(bytes)
    }

    /// A short number that changes if any bit of the state does.
    pub fn digest(&self) -> u64 {
        self.save()
            .iter()
            .fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    }
}
