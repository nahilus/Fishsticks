//! A scene of solids: what is in it, how it is built and changed, and what an
//! observer finds there. State is private. See docs/engine/state.md.

use crate::books::Tally;
use crate::near::Placed;
use crate::shape::{Form, Shape};
use crate::solver::Motion;
use crate::spin::rate;
use crate::step::Did;
use fs_core::{Approximation, Id, V3, VecSum, v3};
use glam::{DMat3, DQuat};
use std::sync::Arc;

/// How hard and how rough surfaces are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    /// Speed of parting over speed of meeting.
    pub bounce: f64,
    /// Friction over press, at most, before anything slides.
    pub stick: f64,
    /// The same while sliding.
    pub slide: f64,
}

impl Surface {
    pub const fn rough(bounce: f64, friction: f64) -> Self {
        Self { bounce, stick: friction, slide: friction }
    }

    pub const fn smooth(bounce: f64) -> Self {
        Self::rough(bounce, 0.0)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Body {
    pub shape: Shape,
    pub form: Arc<Form>,
    pub mass: f64,
    /// About the solid's own axes.
    pub inertia: V3,
    pub turn: DQuat,
    /// Momentum, and angular momentum about its own centre.
    pub p: V3,
    pub s: V3,
    pub heat: f64,
    /// Fixed to the ground. What pushes on it pushes on Earth.
    pub held: bool,
    /// Its own surface, instead of the scene's.
    pub surface: Option<Surface>,
}

#[derive(Clone, Debug)]
pub(crate) enum Part {
    /// Moves steadily and weighs nothing: an inertial observer.
    Mark {
        velocity: V3,
    },
    Body(Box<Body>),
    Gone,
}

#[derive(Clone, Debug)]
pub(crate) struct Thing {
    pub name: String,
    pub at: V3,
    pub part: Part,
}

impl Thing {
    pub fn body(&self) -> Option<&Body> {
        if let Part::Body(b) = &self.part { Some(b) } else { None }
    }

    /// A body that can move.
    pub fn loose(&self) -> Option<&Body> {
        self.body().filter(|b| !b.held)
    }

    pub fn loose_mut(&mut self) -> Option<&mut Body> {
        match &mut self.part {
            Part::Body(b) if !b.held => Some(b),
            _ => None,
        }
    }

    pub fn placed(&self) -> Option<Placed<'_>> {
        self.body().map(|b| Placed { form: &b.form, at: self.at, turn: DMat3::from_quat(b.turn) })
    }

    pub fn motion(&self) -> Motion {
        match &self.part {
            Part::Mark { velocity } => Motion { v: *velocity, ..Motion::default() },
            Part::Body(b) if !b.held => {
                let turn = DMat3::from_quat(b.turn);
                let ease = turn * DMat3::from_diagonal(V3::ONE / b.inertia) * turn.transpose();
                Motion { v: b.p / b.mass, w: rate(turn, b.s, b.inertia), light: 1.0 / b.mass, ease }
            }
            _ => Motion::default(),
        }
    }
}

/// Holds a point of a body to a point of something else. Both can turn freely
/// about it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pin {
    pub body: Id,
    /// In the body's own axes, from its centre.
    pub at: V3,
    /// Another body, or `World::START` for a place that stays.
    pub to: Id,
    /// There, in the same way.
    pub there: V3,
}

/// What to add to a scene. How it moves is said relative to an anchor when it is
/// added, never on its own.
#[derive(Clone, Debug)]
pub struct NewBody {
    pub name: String,
    pub shape: Shape,
    pub mass: f64,
    pub turn: DQuat,
    pub held: bool,
    pub surface: Option<Surface>,
}

impl NewBody {
    pub fn new(name: &str, mass: f64, shape: Shape) -> Self {
        assert!(mass > 0.0, "a solid has mass");
        Self { name: name.into(), shape, mass, turn: DQuat::IDENTITY, held: false, surface: None }
    }

    /// Turn it by an angle about an axis, after any turn before this one.
    pub fn turned(self, axis: V3, angle: f64) -> Self {
        Self { turn: (crate::spin::about(axis.normalize(), angle) * self.turn).normalize(), ..self }
    }

    pub fn held(self) -> Self {
        Self { held: true, ..self }
    }

    pub fn surface(self, surface: Surface) -> Self {
        Self { surface: Some(surface), ..self }
    }
}

/// What Earth, and anything else that holds things in place, has been given.
#[derive(Clone, Debug, Default)]
pub(crate) struct Earth {
    pub p: VecSum,
    /// About the place where the start mark was when the scene began.
    pub l: VecSum,
    /// Its mass times how far it has moved, which is ∫p dt.
    pub shift: V3,
    pub heat: f64,
}

/// Deliberate bugs. Tests switch one on and require a law to break.
#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sabotage {
    /// Pushes act on the second solid only.
    OneSided,
    /// Heat from friction goes missing.
    LostHeat,
    /// Bounces are a tenth too slow.
    WrongBounce,
    /// Friction has no limit.
    Glue,
    /// The two sides of a contact are pushed at different places.
    SplitPoint,
    /// A solid turns twice as fast as it should about one of its own axes.
    WrongTurn,
    /// Spin is lost.
    TiredSpin,
    /// What rests is caught only after it has sunk.
    SoftGround,
}

#[derive(Clone, Debug)]
pub struct World {
    pub(crate) h: f64,
    pub(crate) step: u64,
    /// Uniform. Downwards is −y.
    pub(crate) gravity: f64,
    /// Whether there is ground, at height 0.
    pub(crate) floor: bool,
    pub(crate) surface: Surface,
    pub(crate) things: Vec<Thing>,
    pub(crate) pins: Vec<Pin>,
    pub(crate) earth: Earth,
    pub(crate) did: Did,
    /// For pairs that were near: from the first to the second. Only saves time.
    pub(crate) ways: std::collections::BTreeMap<(usize, usize), V3>,
    pub(crate) tally: Tally,
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<Sabotage>,
}

pub(crate) const EARTH_RADIUS: f64 = fs_core::constants::EARTH_RADIUS;

impl World {
    /// The mark every scene starts with. On Earth it is a place on the ground.
    pub const START: Id = Id(0);

    /// On level ground.
    pub fn on_earth(step_size: f64) -> Self {
        Self::new("Ground", step_size, 9.8, true)
    }

    /// Far from everything.
    pub fn in_space(step_size: f64) -> Self {
        Self::new("Space", step_size, 0.0, false)
    }

    fn new(name: &str, h: f64, gravity: f64, floor: bool) -> Self {
        let start = Thing { name: name.into(), at: V3::ZERO, part: Part::Mark { velocity: V3::ZERO } };
        let mut w = Self {
            h,
            step: 0,
            gravity,
            floor,
            surface: Surface::rough(0.3, 0.5),
            things: vec![start],
            pins: vec![],
            earth: Earth::default(),
            did: Did::default(),
            ways: Default::default(),
            tally: Tally::default(),
            #[cfg(feature = "sabotage")]
            sabotage: None,
        };
        w.begin();
        w
    }

    // ---- building -------------------------------------------------------

    /// Add a body with its centre at `at` from `by`, moving at `velocity` as `by`
    /// sees it, and turning at `spin`, which every observer agrees on.
    pub fn add(&mut self, new: NewBody, by: Id, at: V3, velocity: V3, spin: V3) -> Id {
        let inertia = new.shape.inertia(new.mass);
        let turn = DMat3::from_quat(new.turn);
        let held = new.held;
        let u = self.thing(by).motion().v + velocity;
        let body = Body {
            form: Arc::new(new.shape.form()),
            shape: new.shape,
            mass: new.mass,
            inertia,
            turn: new.turn,
            p: if held { V3::ZERO } else { u * new.mass },
            s: if held { V3::ZERO } else { turn * (turn.transpose() * spin * inertia) },
            heat: 0.0,
            held,
            surface: new.surface,
        };
        let at = self.thing(by).at + at;
        self.things.push(Thing { name: new.name, at, part: Part::Body(Box::new(body)) });
        self.begin();
        Id(self.things.len() as u32 - 1)
    }

    /// Add an observer that moves steadily relative to `by`.
    pub fn add_mark(&mut self, name: &str, by: Id, at: V3, velocity: V3) -> Id {
        let velocity = self.thing(by).motion().v + velocity;
        let at = self.thing(by).at + at;
        self.things.push(Thing { name: name.into(), at, part: Part::Mark { velocity } });
        self.begin();
        Id(self.things.len() as u32 - 1)
    }

    /// Hold a point of a body, in its own axes, where it is now.
    pub fn pin(&mut self, body: Id, at: V3) {
        let there = self.thing(body).placed().expect("only a body can be pinned").world(at);
        self.pins.push(Pin { body, at, to: Self::START, there });
        self.begin();
    }

    /// Join a point of a body, in its own axes, to where that point is now on
    /// another one.
    pub fn join(&mut self, body: Id, at: V3, to: Id) {
        let place = self.thing(body).placed().expect("only a body can be pinned").world(at);
        let there = self.thing(to).placed().expect("this is not a body").local(place);
        self.pins.push(Pin { body, at, to, there });
        self.begin();
    }

    pub fn pins(&self) -> &[Pin] {
        &self.pins
    }

    /// Let go of whatever holds a body.
    pub fn unpin(&mut self, body: Id) {
        self.pins.retain(|p| p.body != body && p.to != body);
        self.begin();
    }

    pub fn remove(&mut self, id: Id) {
        assert!(id != Self::START, "the start mark stays");
        self.pins.retain(|p| p.body != id && p.to != id);
        self.things[id.0 as usize].part = Part::Gone;
        self.begin();
    }

    pub fn set_surface(&mut self, surface: Surface) {
        self.surface = surface;
        self.begin();
    }

    pub fn set_surface_of(&mut self, id: Id, surface: Option<Surface>) {
        if let Part::Body(b) = &mut self.things[id.0 as usize].part {
            b.surface = surface;
        }
        self.begin();
    }

    /// Strength of gravity, downwards, in m/s².
    pub fn set_gravity(&mut self, g: f64) {
        self.gravity = g;
        self.begin();
    }

    // ---- looking up -----------------------------------------------------

    pub(crate) fn thing(&self, id: Id) -> &Thing {
        &self.things[id.0 as usize]
    }

    pub(crate) fn body(&self, id: Id) -> &Body {
        self.thing(id).body().expect("this is not a body")
    }

    /// Everything that can be measured from.
    pub fn ids(&self) -> impl Iterator<Item = Id> + '_ {
        let there = |(_, t): &(usize, &Thing)| !matches!(t.part, Part::Gone);
        self.things.iter().enumerate().filter(there).map(|(i, _)| Id(i as u32))
    }

    pub fn bodies(&self) -> impl Iterator<Item = Id> + '_ {
        self.ids().filter(|&i| self.is_body(i))
    }

    pub fn exists(&self, id: Id) -> bool {
        self.ids().any(|i| i == id)
    }

    pub fn is_body(&self, id: Id) -> bool {
        self.thing(id).body().is_some()
    }

    pub fn is_held(&self, id: Id) -> bool {
        self.thing(id).body().is_some_and(|b| b.held)
    }

    pub fn find(&self, name: &str) -> Option<Id> {
        self.ids().find(|&i| self.name(i).eq_ignore_ascii_case(name))
    }

    pub fn name(&self, id: Id) -> &str {
        &self.thing(id).name
    }

    pub fn shape(&self, id: Id) -> &Shape {
        &self.body(id).shape
    }

    pub fn mass(&self, id: Id) -> f64 {
        self.body(id).mass
    }

    /// Moments of inertia about its own axes.
    pub fn inertia(&self, id: Id) -> V3 {
        self.body(id).inertia
    }

    pub fn internal_energy(&self, id: Id) -> f64 {
        self.body(id).heat
    }

    pub fn has_floor(&self) -> bool {
        self.floor
    }

    pub fn gravity(&self) -> f64 {
        self.gravity
    }

    pub fn surface(&self) -> Surface {
        self.surface
    }

    pub fn surface_of(&self, id: Id) -> Surface {
        self.body(id).surface.unwrap_or(self.surface)
    }

    pub fn step_size(&self) -> f64 {
        self.h
    }

    pub fn step_number(&self) -> u64 {
        self.step
    }

    /// Since the beginning, on a clock that moves with the start mark.
    pub fn time(&self) -> f64 {
        self.step as f64 * self.h
    }

    // ---- measuring ------------------------------------------------------

    /// Where `of` is, for someone at `by`.
    pub fn position(&self, of: Id, by: Id) -> V3 {
        self.thing(of).at - self.thing(by).at
    }

    /// Where a point of a body is, given in the body's own axes.
    pub fn point(&self, of: Id, local: V3, by: Id) -> V3 {
        self.position(of, by) + self.attitude(of) * local
    }

    pub fn velocity(&self, of: Id, by: Id) -> V3 {
        self.thing(of).motion().v - self.thing(by).motion().v
    }

    /// ω, relative to the distant stars.
    pub fn turning(&self, of: Id) -> V3 {
        self.thing(of).motion().w
    }

    /// Angular momentum of a body about its own centre. Every observer whose
    /// axes keep their direction agrees on it.
    pub fn spin(&self, of: Id) -> V3 {
        self.thing(of).loose().map_or(V3::ZERO, |b| b.s)
    }

    pub fn attitude(&self, of: Id) -> DQuat {
        self.thing(of).body().map_or(DQuat::IDENTITY, |b| b.turn)
    }

    /// The least distance between two bodies, negative if they overlap.
    pub fn gap(&self, a: Id, b: Id) -> f64 {
        let (a, b) = (self.thing(a).placed().unwrap(), self.thing(b).placed().unwrap());
        crate::near::near(&a, &b).gap
    }

    /// Height of a body's lowest point over the ground.
    pub fn clearance(&self, of: Id) -> f64 {
        self.thing(of).placed().unwrap().lowest()
    }

    /// What is simplified here, and how much it matters now.
    pub fn approximations(&self) -> Vec<Approximation> {
        let mut out = vec![];
        let loose = || self.things.iter().filter_map(|t| t.loose().map(|b| (t, b)));
        if self.gravity > 0.0 {
            let high = loose().map(|(t, _)| t.at.y.abs()).fold(0.0, f64::max);
            out.push(Approximation::new(
                "Gravity is the same everywhere",
                "GMm/r²",
                2.0 * high / EARTH_RADIUS,
            ));
        }
        if self.floor {
            // How far flat ground is above round ground, for the size of things.
            let size = loose().map(|(_, b)| b.form.reach).fold(0.0, f64::max);
            out.push(Approximation::new("The ground is flat", "A sphere", size / (2.0 * EARTH_RADIUS)));
        }
        if self.floor || self.pins.iter().any(|p| p.to == Self::START) {
            let mass: f64 = loose().map(|(_, b)| b.mass).sum();
            let earth = fs_core::constants::EARTH_MASS;
            out.push(Approximation::new("Earth does not budge", "p = mv for Earth too", mass / earth));
        }
        out
    }

    /// Changes with any bit of the state.
    pub fn digest(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        let mut eat = |x: f64| h = (h ^ x.to_bits()).wrapping_mul(0x0100_0000_01b3).rotate_left(23);
        eat(self.step as f64);
        for t in &self.things {
            t.at.to_array().into_iter().for_each(&mut eat);
            if let Some(b) = t.body() {
                let e = b.shape.extent();
                [b.p, b.s, e].iter().flat_map(|v| v.to_array()).for_each(&mut eat);
                b.turn.to_array().into_iter().chain([b.heat, b.mass]).for_each(&mut eat);
            }
        }
        h
    }

    // ---- changing by hand -----------------------------------------------

    /// Move, turn, resize or throw a body. The change is made only if it leaves
    /// nothing overlapping, and the body is moved a little if that helps.
    pub fn change(&mut self, id: Id, change: Change) -> bool {
        let mut trial = self.clone();
        let pinned = self.pins.iter().any(|p| p.body == id || p.to == id);
        let thing = &mut trial.things[id.0 as usize];
        let Part::Body(b) = &mut thing.part else { return false };
        match change {
            Change::Place(at) => {
                let shift = at - thing.at;
                thing.at = at;
                // What holds it comes along, and so do bodies joined to it.
                let mut moved = vec![id];
                while let Some(&next) = trial.pins.iter().find_map(|p| {
                    let has = |i: &Id| moved.contains(i);
                    match (has(&p.body), p.to != Self::START && has(&p.to)) {
                        (true, false) if p.to != Self::START => Some(&p.to),
                        (false, true) => Some(&p.body),
                        _ => None,
                    }
                }) {
                    trial.things[next.0 as usize].at += shift;
                    moved.push(next);
                }
                for p in trial.pins.iter_mut().filter(|p| p.to == Self::START && moved.contains(&p.body)) {
                    p.there += shift;
                }
                return trial.settle(&moved).is_some_and(|()| self.accept(trial));
            }
            Change::Turn(turn) => {
                b.turn = turn.normalize();
                // The same speed about the same own axis.
                let old = self.body(id);
                b.s = b.turn * (old.turn.conjugate() * old.s);
            }
            Change::Shape(shape) => {
                let own = b.turn.conjugate() * b.s / b.inertia;
                b.inertia = shape.inertia(b.mass);
                b.s = b.turn * (own * b.inertia);
                let by = shape.extent() / b.shape.extent();
                b.form = Arc::new(shape.form());
                b.shape = shape;
                for p in &mut trial.pins {
                    if p.body == id {
                        p.at *= by;
                    }
                    if p.to == id {
                        p.there *= by;
                    }
                }
            }
            Change::Mass(m) => {
                let k = m / b.mass;
                (b.mass, b.inertia, b.p, b.s) = (m, b.inertia * k, b.p * k, b.s * k);
                return self.accept(trial);
            }
            Change::Velocity { velocity, by } => {
                b.p = (self.thing(by).motion().v + velocity) * b.mass;
                return self.accept(trial);
            }
            Change::Spin(w) => {
                let turn = DMat3::from_quat(b.turn);
                b.s = turn * (turn.transpose() * w * b.inertia);
                return self.accept(trial);
            }
        }
        if pinned {
            // It hangs from the pin it had.
            let Some(p) = trial.pins.iter().find(|p| p.body == id || p.to == id).copied() else {
                return false;
            };
            let (mine, other, there) =
                if p.body == id { (p.at, p.to, p.there) } else { (p.there, p.body, p.at) };
            let place = trial.pin_place(other, there);
            let arm = trial.attitude(id) * mine;
            trial.things[id.0 as usize].at = place - arm;
            let kept = trial
                .pins
                .iter()
                .all(|p| (trial.pin_place(p.body, p.at) - trial.pin_place(p.to, p.there)).length() < 1e-9);
            return kept && trial.overlap(id) >= -1e-9 && self.accept(trial);
        }
        trial.settle(&[id]).is_some_and(|()| self.accept(trial))
    }

    /// Pull at a place on a body, in its own axes, as a hand does: the place is to
    /// move at `velocity`, seen from the start mark. The hand is no stronger
    /// than `most`, an impulse. A body that hangs from a fixed pin swings.
    pub fn pull(&mut self, id: Id, place: V3, velocity: V3, most: f64) {
        let pin = self.pins.iter().find(|p| p.body == id && p.to == Self::START).map(|p| p.at);
        let motion = self.thing(id).motion();
        let turn = self.attitude(id);
        let Some(b) = self.things[id.0 as usize].loose_mut() else { return };
        let arm = turn * place;
        let cross = |r: V3| DMat3::from_cols(V3::X.cross(-r), V3::Y.cross(-r), V3::Z.cross(-r));
        // About the pin, if there is one, and otherwise about the centre.
        let (light, ease, from) = match pin {
            Some(at) => {
                let r = turn * at;
                let whole = motion.ease.inverse() - cross(r) * cross(r) * b.mass;
                (0.0, whole.inverse(), arm - r)
            }
            None => (motion.light, motion.ease, arm),
        };
        let give = DMat3::IDENTITY * light - cross(from) * ease * cross(from);
        // Nothing pulls a pinned body away from its pin.
        let least = 1e-6 * (give.x_axis.x + give.y_axis.y + give.z_axis.z);
        let need = velocity - motion.at(arm);
        let j = (give + DMat3::IDENTITY * least).inverse() * need;
        let j = j.clamp_length_max(most);
        match pin {
            Some(at) => {
                let turned = ease * from.cross(j);
                b.p += turned.cross(-(turn * at)) * b.mass;
                b.s += motion.ease.inverse() * turned;
            }
            None => {
                b.p += j;
                b.s += arm.cross(j);
            }
        }
        self.begin();
    }

    /// A plane that has all of `a` on one side and all of `b` on the other: a
    /// point on it, from the start mark, and its direction towards `b`.
    pub fn between(&self, a: Id, b: Id) -> (V3, V3) {
        let (a, b) = (self.thing(a).placed().unwrap(), self.thing(b).placed().unwrap());
        let n = crate::near::near(&a, &b);
        ((n.points[0] + n.points[1]) / 2.0, n.normal)
    }

    fn accept(&mut self, trial: Self) -> bool {
        *self = trial;
        self.begin();
        true
    }

    pub(crate) fn pin_place(&self, on: Id, local: V3) -> V3 {
        let t = self.thing(on);
        t.placed().map_or(t.at + local, |p| p.world(local))
    }

    /// The deepest overlap of a body with anything, or 0.
    fn overlap(&self, id: Id) -> f64 {
        self.deepest(id, &[id]).map_or(0.0, |(gap, _)| gap)
    }

    /// The deepest overlap of a body with anything but `but`, and the way out.
    fn deepest(&self, id: Id, but: &[Id]) -> Option<(f64, V3)> {
        let me = self.thing(id).placed()?;
        let mut worst: Option<(f64, V3)> = None;
        let mut offer = |gap: f64, way: V3| {
            if gap < 0.0 && worst.is_none_or(|w| gap < w.0) {
                worst = Some((gap, way));
            }
        };
        if self.floor && !self.is_held(id) {
            offer(me.lowest(), V3::Y);
        }
        for other in self.bodies().filter(|o| !but.contains(o) && !self.joined(id, *o)) {
            if self.is_held(id) && self.is_held(other) {
                continue;
            }
            let there = self.thing(other).placed().unwrap();
            if (there.at - me.at).length() < there.form.reach + me.form.reach {
                let n = crate::near::near(&there, &me);
                offer(n.gap, n.normal);
            }
        }
        worst
    }

    /// Bodies that are pinned to each other may overlap.
    pub(crate) fn joined(&self, a: Id, b: Id) -> bool {
        self.pins.iter().any(|p| (p.body, p.to) == (a, b) || (p.body, p.to) == (b, a))
    }

    /// Move some bodies together until they overlap nothing.
    fn settle(&mut self, moved: &[Id]) -> Option<()> {
        for _ in 0..60 {
            let found = moved.iter().filter_map(|&i| self.deepest(i, moved));
            let Some((gap, way)) = found.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|w| w.0 < -1e-12) else {
                return Some(());
            };
            let shift = way * (1e-10 - gap);
            for id in moved {
                self.things[id.0 as usize].at += shift;
            }
            for p in self.pins.iter_mut().filter(|p| p.to == Self::START && moved.contains(&p.body)) {
                p.there += shift;
            }
        }
        None
    }

    /// Lower a body onto the ground, or lift it there, whatever else is in the
    /// way.
    pub fn rest(&mut self, id: Id) {
        if self.floor {
            let gap = self.clearance(id);
            self.things[id.0 as usize].at.y -= gap;
            self.begin();
        }
    }

    /// Move a body that was just added to the nearest free place. If there is
    /// none it is taken out again.
    pub fn fit(&mut self, id: Id) -> bool {
        if self.settle(&[id]).is_none() {
            self.remove(id);
            return false;
        }
        self.begin();
        true
    }
}

/// Something done by hand.
#[derive(Clone, Debug)]
pub enum Change {
    /// Its centre, from the start mark.
    Place(V3),
    Turn(DQuat),
    /// Its mass stays the same.
    Shape(Shape),
    Mass(f64),
    Velocity {
        velocity: V3,
        by: Id,
    },
    /// ω.
    Spin(V3),
}

impl Placed<'_> {
    /// Height of the lowest point.
    pub fn lowest(&self) -> f64 {
        self.at.y - self.reach_along(v3(0.0, -1.0, 0.0))
    }
}
