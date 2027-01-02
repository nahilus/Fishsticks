//! A world with everything around it: how it is shown, what it is about, and
//! which system and observer it starts with.

pub mod command;
mod command_build;
mod command_look;
mod command_read;
mod command_source;
mod command_write;
mod presets;
mod vector;

pub use presets::{PRESETS, Preset, preset};
pub use vector::{Arrow, Drawn, Vector, Vectors, trembles};

use fs_bodies::World;
use fs_core::{Id, Observer, System, Topic, V3};

#[derive(Clone, Debug)]
pub struct Scene {
    pub title: String,
    pub topic: Option<Topic>,
    /// What to notice, in a sentence or two.
    pub about: String,
    pub world: World,
    pub decor: Vec<Decor>,
    pub view: Observer,
    /// Observers offered first in the camera list.
    pub observers: Vec<Id>,
    /// Centre of the view relative to the camera's anchor.
    pub centre: V3,
    /// Height of the view in metres.
    pub height: f64,
    pub system: System,
    /// Bodies whose path is drawn.
    pub traced: Vec<Id>,
    /// How far the solver runs ahead of the screen, in seconds. In Minkowski
    /// scenes a moving observer's present reaches into the solver's future, by
    /// up to vL/c² over a distance L.
    pub lead: f64,
    /// Simulated seconds per second of play.
    pub speed: f64,
    /// Ways to look at the scene, one tap away, for scenes that hold very
    /// different sizes.
    pub looks: Vec<Look>,
    /// Vectors that someone defined.
    pub vectors: Vectors,
    /// Which of them are drawn, by key, and on what.
    pub arrows: Vec<(String, Id)>,
}

/// Whom to look from, how much to see, and how fast time should run for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub name: String,
    pub view: Observer,
    /// Height of the view in metres.
    pub height: f64,
    pub speed: f64,
    /// How much of each path is drawn, in seconds. All of it if not said.
    pub trail: Option<f64>,
}

impl Look {
    pub fn new(name: &str, view: impl Into<Observer>, height: f64, speed: f64) -> Self {
        Self { name: name.into(), view: view.into(), height, speed, trail: None }
    }

    pub fn trail(self, seconds: f64) -> Self {
        Self { trail: Some(seconds), ..self }
    }
}

/// Drawn, but has no physics.
#[derive(Clone, Debug, PartialEq)]
pub struct Decor {
    pub anchor: Id,
    pub at: V3,
    pub kind: DecorKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DecorKind {
    Truck { length: f64, height: f64 },
    Tree { height: f64 },
    Post { height: f64 },
}

impl Scene {
    pub fn new(title: &str, topic: impl Into<Option<Topic>>, about: &str, world: World) -> Self {
        let system = world.everything();
        Self {
            title: title.into(),
            topic: topic.into(),
            about: about.into(),
            world,
            decor: vec![],
            view: World::START.into(),
            observers: vec![],
            centre: V3::ZERO,
            height: 10.0,
            system,
            traced: vec![],
            lead: 0.0,
            speed: 1.0,
            looks: vec![],
            vectors: Vectors::default(),
            arrows: vec![],
        }
    }

    pub fn decorate(&mut self, anchor: Id, at: V3, kind: DecorKind) {
        self.decor.push(Decor { anchor, at, kind });
    }
}
