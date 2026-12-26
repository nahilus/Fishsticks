//! Who is measuring. No vector leaves a simulation without one of these.
//! See docs/engine/frames.md.

use serde::{Deserialize, Serialize};

/// Names a body, a marker or a free observer inside one world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Id(pub u32);

/// A chosen set of bodies. Everything else is its environment.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct System(Vec<Id>);

impl System {
    pub fn new(ids: impl IntoIterator<Item = Id>) -> Self {
        let mut ids: Vec<Id> = ids.into_iter().collect();
        ids.sort();
        ids.dedup();
        Self(ids)
    }

    pub fn contains(&self, id: Id) -> bool {
        self.0.binary_search(&id).is_ok()
    }

    pub fn ids(&self) -> &[Id] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Something to measure from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Anchor {
    /// A body, a marker on a body, or a free marker.
    At(Id),
    CentreOfMass(System),
}

impl From<Id> for Anchor {
    fn from(id: Id) -> Self {
        Anchor::At(id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Axes {
    /// Keep their direction relative to the distant stars.
    Fixed,
    /// Turn with the body the anchor belongs to.
    Turning,
}

/// An anchor, axes and a clock carried by the anchor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Observer {
    pub anchor: Anchor,
    pub axes: Axes,
}

impl Observer {
    pub fn at(id: Id) -> Self {
        Self { anchor: Anchor::At(id), axes: Axes::Fixed }
    }

    pub fn turning_with(id: Id) -> Self {
        Self { anchor: Anchor::At(id), axes: Axes::Turning }
    }

    pub fn centre_of_mass(system: System) -> Self {
        Self { anchor: Anchor::CentreOfMass(system), axes: Axes::Fixed }
    }
}

impl From<Id> for Observer {
    fn from(id: Id) -> Self {
        Observer::at(id)
    }
}

/// A value together with what it is of, who measured it, and when.
#[derive(Clone, Debug, PartialEq)]
pub struct Measured<V> {
    pub value: V,
    pub of: Anchor,
    pub by: Observer,
    /// The observer's own time in seconds.
    pub at: f64,
}
