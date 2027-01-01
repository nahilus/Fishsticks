//! Everything that a thing is, to see and to change: the panel called *Objects*. What a
//! thing has is a list of `What`, with one place that reads each and one that sets it.
//! See docs/app/effects.md.

use super::number::{self, ANGLE, CHARGE, DENSITY, Family, LENGTH, MASS, Number, PLAIN, PRESSURE, PULL};
use super::number::{SPEED, STIFFNESS, TIME, TURN};
use super::setups::Light;
use super::{SpaceLab, look};
use crate::icons::{self, Icon};
use crate::lab::Edit;
use crate::theme;
use eframe::egui::{self, Color32, Pos2, RichText, Sense, Stroke, Ui, Vec2};
use fs_core::constants::NATURE;
use fs_core::math::{TAU, atan2, cos, sin};
use fs_core::{V3, v3};
use fs_space::{Body, COULOMB, Faces, Hold, Joint, Kind, Shape};

const DEGREE: f64 = TAU / 360.0;
/// Nothing may be faster than this part of the speed of light, as with its arrow.
const FASTEST: f64 = 0.3 * NATURE.c;
/// Two that touch press into each other a little. More than this part of the smaller
/// one is too much.
const PRESSED: f64 = 0.02;

/// A property that is a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum What {
    Mass,
    Density,
    /// Of gravity at its surface.
    Pull,
    Radius,
    /// Whole length, height and width of what has edges.
    Side(usize),
    /// Of a car: from axle to axle, room under it, and from wheel to wheel.
    Wheels(usize),
    BowlDeep,
    BowlWide,
    At(usize),
    Speed,
    Velocity(usize),
    /// Seconds in which it turns once, or 0 if it does not.
    Turn,
    /// How far its axis is from upright, and to which side it leans.
    Lean,
    LeanTo,
    /// How something with edges lies: where it points, its nose up, and rolled over.
    Lies(usize),
    Bounce,
    Friction,
    Stiff,
    Sticks,
    Charge,
    Drag,
    Air,
    AirHigh,
    Inertia,
    Gives,
    Clock,
}

impl What {
    fn says(self) -> (&'static str, &'static str, &'static Family) {
        match self {
            Self::Mass => ("Mass", "Its size stays. You can type 2 Earths or 3 Suns too", &MASS),
            Self::Density => ("Density", "Changes its mass, not its size", &DENSITY),
            Self::Pull => ("Gravity at its surface", "Changes its mass, not its size", &PULL),
            Self::Radius => ("Radius", "Its mass stays. You can type 2 Earths too", &LENGTH),
            Self::Side(0) => ("Length", "Its mass stays", &LENGTH),
            Self::Side(1) => ("Height", "Its mass stays", &LENGTH),
            Self::Side(_) => ("Width", "Its mass stays", &LENGTH),
            Self::Wheels(0) => ("From axle to axle", "Front wheels to back wheels", &LENGTH),
            Self::Wheels(1) => ("Room under it", "From its floor to the road", &LENGTH),
            Self::Wheels(_) => ("From wheel to wheel", "Left wheels to right wheels", &LENGTH),
            Self::BowlDeep => ("Depth of the valley", "From its rim to its bottom", &LENGTH),
            Self::BowlWide => ("Radius of the valley", "From its middle to its rim", &LENGTH),
            Self::At(0) => ("x, sideways", "To the right at first", &LENGTH),
            Self::At(1) => ("y, up", "Upwards", &LENGTH),
            Self::At(_) => ("z, to the front", "Towards you at first", &LENGTH),
            Self::Speed => ("Speed", "It keeps its direction", &SPEED),
            Self::Velocity(0) => ("x, sideways", "To the right at first", &SPEED),
            Self::Velocity(1) => ("y, up", "Upwards", &SPEED),
            Self::Velocity(_) => ("z, to the front", "Towards you at first", &SPEED),
            Self::Turn => ("One turn takes", "0 stops it", &TURN),
            Self::Lean => ("Its axis leans by", "0° is upright, and 180° turns it the other way", &ANGLE),
            Self::LeanTo => ("It leans towards", "0° is to the right, 90° to the back", &ANGLE),
            Self::Lies(0) => ("Points towards", "0° is to the right, 90° to the back", &ANGLE),
            Self::Lies(1) => ("Nose up by", "How far its front is raised", &ANGLE),
            Self::Lies(_) => ("Rolled over by", "About its long axis", &ANGLE),
            Self::Bounce => {
                ("Bounce", "Part of the speed that is left: 1 loses nothing, 0 stays down", &PLAIN)
            }
            Self::Friction => ("Friction", "0 is smoother than ice, 1 is rubber on a road", &PLAIN),
            Self::Stiff => ("Stiffness", "Rubber is soft, steel is stiff", &PRESSURE),
            Self::Sticks => ("Breaks above", "Hit faster than this, two become one", &SPEED),
            Self::Charge => ("Charge", "Like charges push each other away, unlike ones attract", &CHARGE),
            Self::Drag => ("Drag coefficient", "A ball has about 0.5, a car 0.3, a flat plate 1.2", &PLAIN),
            Self::Air => ("Air at its ground", "Earth has 1.2, Mars 0.02, the Moon none", &DENSITY),
            Self::AirHigh => ("Air thins out over", "So high up there is only 37% of it", &LENGTH),
            Self::Inertia => (
                "Moment of inertia / mR²",
                "0.4 if it is the same all through, more if it is hollow, less if its middle is heavy",
                &PLAIN,
            ),
            Self::Gives => ("Gives way (Love number)", "0 is rigid. Earth has 0.94", &PLAIN),
            Self::Clock => ("Its clock is ahead by", "Of the clock that one looks from", &TIME),
        }
    }
}

/// The names of groups, whether each is open at first, and what is in it.
type Groups = Vec<(&'static str, bool, Vec<What>)>;

/// Metres from its middle to the farthest of it in this direction.
pub(super) fn extent(body: &Body, lies: &Faces, way: V3) -> f64 {
    let half = match body.shape {
        Shape::Car { half, wheels } => half.max(wheels),
        Shape::Box(half) => half,
        _ => return body.radius,
    };
    half.dot(look::into(lies, way).abs())
}

/// Where its nose points, how far that is up, and how far it is rolled, in degrees.
fn angles(f: &Faces) -> [f64; 3] {
    let [x, y] = *f;
    let level = (x.x * x.x + x.z * x.z).sqrt();
    let (turn, up) =
        if level > 1e-9 { (atan2(-x.z, x.x), atan2(x.y, level)) } else { (0.0, atan2(x.y, 0.0)) };
    let [_, flat] = lying([turn / DEGREE, up / DEGREE, 0.0]);
    let aside = x.cross(flat);
    [turn, up, atan2(y.dot(aside), y.dot(flat))].map(|a| a / DEGREE)
}

fn lying(angles: [f64; 3]) -> Faces {
    let [turn, up, roll] = angles.map(|a| a * DEGREE);
    let x = v3(cos(up) * cos(turn), sin(up), -cos(up) * sin(turn));
    let y = v3(-sin(up) * cos(turn), cos(up), sin(up) * sin(turn));
    let y = y * cos(roll) + x.cross(y) * sin(roll);
    let x = x.normalize_or(V3::X);
    [x, (y - x * x.dot(y)).normalize_or(V3::Y)]
}

/// A direction by how far it is from upright and to which side, in degrees.
fn way_of([lean, to]: [f64; 2]) -> V3 {
    let [lean, to] = [lean, to].map(|a| a * DEGREE);
    v3(sin(lean) * cos(to), cos(lean), -sin(lean) * sin(to))
}

fn leaning(way: V3) -> [f64; 2] {
    let level = (way.x * way.x + way.z * way.z).sqrt();
    [atan2(level, way.y), if level > 0.0 { atan2(-way.z, way.x) } else { 0.0 }].map(|a| a / DEGREE)
}

/// Seconds of the fastest turn: faster, and it would fly apart, or a hole would have no
/// horizon.
fn shortest_turn(body: &Body) -> f64 {
    let r = body.radius;
    match body.kind {
        Kind::Planet | Kind::Star | Kind::Dead => 1.2 * TAU * (r * r * r / (NATURE.g * body.mass)).sqrt(),
        Kind::Hole => TAU * 4.0 * NATURE.g * body.mass / (NATURE.c * NATURE.c * NATURE.c),
        Kind::Car | Kind::Box => 0.05,
        _ => (TAU * r / 1000.0).max(1e-3),
    }
}

/// Coulombs at which the energy of its field would be a thousandth of its own, so that
/// it would weigh something.
fn most_charge(body: &Body) -> f64 {
    let most = (2e-3 * body.mass * NATURE.c * NATURE.c * body.radius / COULOMB).sqrt();
    if body.mass < 1e5 { most.min(1.0) } else { most }
}

impl SpaceLab {
    /// What everything is measured from: the one that is looked from, or the ground
    /// under the scene.
    fn base(&self) -> V3 {
        let by = self.view.borrow().by;
        match by.map(|b| self.world.root(b)) {
            Some(0) if self.setup.ground.is_some() => self.world.place(0).at + self.foot(),
            Some(b) => self.world.place(b).at,
            None => self.middle(),
        }
    }

    /// From the middle of the ground to where the scene stands on it.
    pub(super) fn foot(&self) -> V3 {
        let body = self.world.body(0);
        V3::Y * (body.radius - if let Shape::Bowl { deep, .. } = body.shape { deep } else { 0.0 })
    }

    /// Its part of all mass, if everything is seen from the middle of it all.
    fn share(&self, i: usize) -> f64 {
        if self.view.borrow().by.is_some() {
            return 0.0;
        }
        let all: f64 = self.world.ids().map(|k| self.world.body(k).mass).sum();
        self.world.body(i).mass / all
    }

    /// Why it has no place or velocity to change.
    fn is_fixed(&self, i: usize) -> Option<&'static str> {
        let by = self.view.borrow().by.map(|b| self.world.root(b));
        if self.is_ground(i) {
            Some("The scene stands on it, and everything is measured from there.")
        } else if by == Some(i) {
            Some("Everything is seen from it, so it is always in the middle and at rest.")
        } else if self.share(i) > 0.9 {
            Some("It has nearly all the mass here, so the middle of everything moves with it.")
        } else {
            None
        }
    }

    pub(super) fn groups_of(&self, i: usize) -> Groups {
        use What::*;
        let b = self.world.body(i);
        let (edges, wreck) = (b.shape.half().is_some(), !self.things[i].wreck.is_empty());
        let round = !edges && b.kind != Kind::Hole;
        let mut is = vec![Mass];
        if round && b.kind != Kind::Wheel || b.kind == Kind::Box {
            is.push(Density);
        }
        if matches!(b.kind, Kind::Planet | Kind::Star | Kind::Dead) {
            is.push(Pull);
        }
        if !edges {
            is.push(Radius);
        } else if !wreck {
            is.extend([Side(0), Side(1), Side(2)]);
        }
        if matches!(b.shape, Shape::Car { .. }) && !wreck {
            is.extend([Wheels(0), Wheels(1), Wheels(2)]);
        }
        if matches!(b.shape, Shape::Bowl { .. }) {
            is.extend([BowlDeep, BowlWide]);
        }
        is.push(Charge);
        let mut out = vec![("What it is", true, is)];
        if self.is_fixed(i).is_none() {
            out.push(("Place", true, vec![At(0), At(1), At(2)]));
            out.push(("Velocity", true, vec![Speed, Velocity(0), Velocity(1), Velocity(2)]));
        }
        let mut turns = vec![Turn];
        let spin = self.world.turning(i);
        // The scene stands at a pole of its ground.
        if self.get(i, What::Turn) != 0.0 && !self.is_ground(i) {
            turns.push(Lean);
            if leaning(spin)[0] % 180.0 > 1e-6 {
                turns.push(LeanTo);
            }
        }
        if edges {
            turns.extend([Lies(0), Lies(1), Lies(2)]);
        }
        out.push(("Turning", true, turns));
        if b.solid() {
            out.push(("When it touches", false, vec![Bounce, Friction, Stiff, Sticks]));
            let mut air = vec![];
            if !self.is_ground(i) {
                air.push(Drag);
            }
            if b.kind == Kind::Planet {
                air.extend([Air, AirHigh]);
            }
            out.push(("Air", false, air));
        }
        let mut inside = vec![];
        if round {
            inside.push(Inertia);
        }
        if matches!(b.kind, Kind::Planet | Kind::Star | Kind::Dead) {
            inside.push(Gives);
        }
        if b.kind != Kind::Hole {
            if self.view.borrow().by.map(|b| self.world.root(b)) != Some(i) {
                inside.push(Clock);
            }
            out.push(("Inside", false, inside));
        }
        out
    }

    pub(super) fn get(&self, i: usize, what: What) -> f64 {
        let b = self.world.body(i);
        // What is left by rounding is nothing.
        let seen = |x: f64, much: f64| if x.abs() < 1e-9 * much { 0.0 } else { x };
        let quick = self.pace().reach / self.pace().speed;
        let whole = |k: usize| b.shape.half().map_or(0.0, |h| 2.0 * h[k]);
        match what {
            What::Mass => b.mass,
            What::Density => b.mass / b.room(),
            What::Pull => b.surface_pull(),
            What::Radius => b.radius,
            What::Side(k) => whole(k),
            What::Wheels(k) => match b.shape {
                Shape::Car { half, wheels } if k == 1 => wheels.y - half.y,
                Shape::Car { wheels, .. } => 2.0 * wheels[k],
                _ => 0.0,
            },
            What::BowlDeep | What::BowlWide => match b.shape {
                Shape::Bowl { deep, wide } => {
                    if what == What::BowlDeep {
                        deep
                    } else {
                        wide
                    }
                }
                _ => 0.0,
            },
            What::At(k) => seen((self.world.place(i).at - self.base())[k], self.pace().reach),
            What::Speed => seen(self.moving(&self.view.borrow(), i).length(), quick),
            What::Velocity(k) => seen(self.moving(&self.view.borrow(), i)[k], quick),
            What::Turn => {
                let spin = self.world.turning(i).length();
                if spin * 1e15 < TAU { 0.0 } else { TAU / spin }
            }
            What::Lean => seen(leaning(self.world.turning(i))[0], 1e3),
            What::LeanTo => seen(leaning(self.world.turning(i))[1], 1e3),
            What::Lies(k) => seen(angles(&self.world.lies()[i])[k], 1e3),
            What::Bounce => b.bounce,
            What::Friction => b.friction,
            What::Stiff => b.stiff,
            What::Sticks => b.sticks,
            What::Charge => b.charge,
            What::Drag => b.drag,
            What::Air => b.air,
            What::AirHigh => b.thins,
            What::Inertia => b.inertia,
            What::Gives => b.gives,
            What::Clock => self.world.clocks()[i] - self.clock_looked_from(),
        }
    }

    fn clock_looked_from(&self) -> f64 {
        let by = self.view.borrow().by.map(|b| self.world.root(b));
        by.map_or(0.0, |b| self.world.clocks()[b])
    }

    /// The least and the most that it may be. What is possible but cannot last, such as
    /// a planet that would fall in, is left to the engine, which says so.
    pub(super) fn limits(&self, i: usize, what: What) -> [f64; 2] {
        let b = self.world.body(i);
        let whole = b.shape.half().unwrap_or(V3::ONE) * 2.0;
        let mass = if self.is_ground(i) { [1e15, 1e26] } else { [1e-6, 1e40] };
        match what {
            What::Mass => mass,
            What::Density => mass.map(|m| m / b.room()),
            What::Pull => mass.map(|m| m * NATURE.g / (b.radius * b.radius)),
            What::Radius if self.is_ground(i) => [1e5, 1e8],
            What::Radius => match b.kind {
                Kind::Ball | Kind::Stone => [1e-3, 1e7],
                Kind::Wheel => [0.02, 20.0],
                Kind::Planet => [10.0, 1e9],
                Kind::Star => [1e6, 1e13],
                Kind::Dead => [5e3, 1e5],
                _ => mass.map(|m| Body::hole(m).radius),
            },
            What::Side(k) if b.kind == Kind::Car => [[1.0, 0.3, 0.8][k], [20.0, 5.0, 5.0][k]],
            What::Side(_) => [0.02, 20.0],
            What::Wheels(0) => [0.3 * whole.x, 0.95 * whole.x],
            What::Wheels(1) => [0.05, 2.0],
            What::Wheels(_) => [0.5 * whole.z, 1.5 * whole.z],
            What::BowlDeep => [0.0, 0.6 * self.get(i, What::BowlWide)],
            What::BowlWide => [(self.get(i, What::BowlDeep) / 0.6).max(1.0), 1e4],
            What::At(_) => [-1e18, 1e18],
            What::Speed => [0.0, FASTEST],
            What::Velocity(_) => [-FASTEST, FASTEST],
            What::Turn => [0.0, 1e15],
            What::Lean => [0.0, 180.0],
            What::LeanTo | What::Lies(0 | 2) => [-360.0, 360.0],
            What::Lies(_) => [-90.0, 90.0],
            What::Bounce => [0.0, 1.0],
            What::Friction => [0.0, 2.0],
            // Softer tyres would let the car down on its floor.
            What::Stiff => [if b.kind == Kind::Car { 3e5 } else { 1e4 }, 1e10],
            What::Sticks => [0.1, 1e4],
            What::Charge => [-most_charge(b), most_charge(b)],
            What::Drag => [0.0, 5.0],
            What::Air => [0.0, 100.0],
            What::AirHigh => [100.0, 1e5],
            What::Inertia => [0.02, if b.kind == Kind::Wheel { 1.0 } else { 2.0 / 3.0 }],
            What::Gives => [0.0, 1.5],
            What::Clock => [-1e12, 1e12],
        }
    }

    pub(super) fn set(&mut self, i: usize, what: What, to: f64) {
        let [least, most] = self.limits(i, what);
        let to = to.clamp(least, most);
        if let What::Clock = what {
            let mut all = self.world.clocks().to_vec();
            all[i] = self.clock_looked_from() + to;
            self.world.set_clocks(&all);
            self.found = self.nothing_found(true);
            return;
        }
        let Some(mut new) = self.world.bodies()[i].clone() else { return };
        let was = new.body;
        let foot = self.foot();
        change_body(&mut new.body, what, to);
        let b = &new.body;
        match what {
            What::At(k) => {
                let part = self.share(i);
                let mut at = new.at - self.base();
                at[k] = to;
                // Seen from the middle of everything, that moves along with it.
                let step = (at + self.base() - new.at) / (1.0 - part);
                new.at = self.on_its_string(i, new.at + step);
            }
            What::Speed | What::Velocity(_) => {
                let mine = self.moving(&self.view.borrow(), i);
                let mut v = mine;
                match what {
                    What::Velocity(k) => v[k] = to,
                    _ => v = mine.normalize_or(V3::X) * to,
                }
                new.velocity += v.clamp_length_max(FASTEST) - mine;
            }
            What::Turn => {
                let axis = new.turning.normalize_or(self.setup.normal());
                new.turning = if to == 0.0 { V3::ZERO } else { axis * (TAU / to) };
            }
            What::Lean | What::LeanTo => {
                let mut way = leaning(new.turning);
                way[usize::from(what == What::LeanTo)] = to;
                new.turning = way_of(way) * new.turning.length();
            }
            What::Lies(k) => {
                let mut all = angles(&new.lies);
                all[k] = to;
                // It goes on turning about the same axis of its own.
                let own = look::into(&new.lies, new.turning);
                new.lies = lying(all);
                new.turning = look::out_of(&new.lies, own);
            }
            _ => {}
        }
        new.turning = new.turning.clamp_length_max(TAU / shortest_turn(b));
        let (grown, ground) = (b.radius / was.radius, self.is_ground(i));
        self.alter_all(|all, joints| {
            all[i] = Some(new);
            // What is tied to its outside stays there.
            for j in joints.iter_mut().filter(|j| j.b == i && !ground && j.hook.length() > 0.5 * was.radius) {
                j.hook *= grown;
            }
        });
        let lower = self.foot() - foot;
        if ground && lower != V3::ZERO {
            // The scene stays where it is, and the middle of the ground goes down.
            self.alter_all(|all, joints| {
                if let Some(g) = &mut all[0] {
                    g.at -= lower;
                }
                joints.iter_mut().filter(|j| j.b == 0).for_each(|j| j.hook += lower);
            });
            let mut view = self.view.borrow_mut();
            if view.by == Some(0) {
                view.camera.centre += lower;
            }
        }
        let moves = !matches!(what, What::Speed | What::Velocity(_) | What::Turn | What::Lean | What::LeanTo);
        if moves {
            self.make_room(i, matches!(what, What::At(_) | What::Lies(_)));
        }
        self.keep_flat();
    }

    /// As far as a string lets it go.
    fn on_its_string(&self, i: usize, at: V3) -> V3 {
        let mut at = at;
        for j in self.world.joints().iter().filter(|j| j.a == i || j.b == i) {
            let Hold::String { length, .. } = j.hold else { continue };
            let (other, hook) = if j.a == i { (j.b, j.hook) } else { (j.a, -j.hook) };
            let other = self.world.place(other).at + hook;
            at = other + (at - other).clamp_length_max(length);
        }
        at
    }

    /// Solid things never end up in each other: whatever is in the way goes to where
    /// they touch. `goes` if it is this one that makes way for the others.
    pub(super) fn make_room(&mut self, i: usize, goes: bool) {
        let (old, lies): (Vec<V3>, _) =
            ((0..self.world.count()).map(|k| self.world.place(k).at).collect(), self.world.lies());
        let mut at = old.clone();
        let ids: Vec<usize> = self.world.ids().filter(|&k| self.world.body(k).solid()).collect();
        if !ids.contains(&i) {
            return;
        }
        let mut moved = vec![i];
        for _ in 0..200 {
            let Some(one) = moved.pop() else { break };
            for &other in ids.iter().filter(|&&k| k != one) {
                let larger = self.world.body(one).reach() > self.world.body(other).reach();
                let (small, large) = if larger { (other, one) } else { (one, other) };
                let body = self.world.body(small);
                let there = at[small] - at[large] + old[large];
                let (high, up) = self.world.over(large, there, body.reach());
                let size = extent(body, &lies[small], up);
                let deep = size - high;
                if deep <= PRESSED * size {
                    continue;
                }
                let goer = if self.is_ground(large) || !(goes && one == i) && one != small {
                    small
                } else if goes && one == i {
                    i
                } else {
                    other
                };
                at[goer] += up * if goer == small { deep } else { -deep };
                moved.push(goer);
            }
        }
        if at != old {
            self.alter(|all| all.iter_mut().zip(at).for_each(|(b, at)| b.iter_mut().for_each(|b| b.at = at)));
        }
    }

    /// A flat view cannot show what left its plane, so then it gets its depth back.
    pub(super) fn keep_flat(&mut self) {
        let flat = self.view.borrow().camera.flat;
        if flat && !self.is_level() {
            self.show_flat(&mut self.view.borrow_mut(), false);
        }
    }

    // ---- as a whole

    /// What is picked goes away. The ground stays.
    pub(super) fn remove_picked(&mut self) -> Edit {
        let (picked, joint, light) = {
            let view = self.view.borrow();
            (view.picked, view.joint, view.light)
        };
        if let Some(j) = joint.filter(|&j| j < self.world.joints().len()) {
            self.alter_all(|_, joints| {
                joints.remove(j);
            });
            self.view.borrow_mut().joint = None;
        } else if let Some(l) = light.filter(|&l| l < self.lights.len()) {
            self.lights.remove(l);
            self.view.borrow_mut().light = None;
            self.light_changed();
        } else if let Some(i) = picked.filter(|&i| self.world.here(i) && !self.is_ground(i)) {
            self.alter(|all| all[i] = None);
        } else {
            return Edit::None;
        }
        Edit::New
    }

    /// Another one beside what is picked, the same in everything else.
    pub(super) fn copy_picked(&mut self) -> Edit {
        let picked = self.view.borrow().picked;
        let Some(i) = picked.filter(|&i| self.world.here(i) && !self.is_ground(i)) else {
            return Edit::None;
        };
        if self.world.count() >= super::MOST {
            return Edit::None;
        }
        let Some(mut new) = self.world.bodies()[i].clone() else { return Edit::None };
        let aside = {
            let view = self.view.borrow();
            let (right, n) = (view.camera.right(), self.setup.normal());
            let right = (right - n * n.dot(right)).normalize_or(V3::X);
            // So that both can be seen, also where things are drawn larger than they are.
            right * (2.3 * new.body.reach()).max(34.0 / view.camera.points(view.camera.distance))
        };
        new.at += aside;
        let mut thing = self.things[i].clone();
        let plain = thing.name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
        thing.name = self.fresh_name(if plain.is_empty() { &thing.name } else { plain });
        self.things.push(thing);
        self.alter(|all| all.push(Some(new)));
        let new = self.things.len() - 1;
        self.make_room(new, true);
        let mut view = self.view.borrow_mut();
        (view.picked, view.joint, view.light) = (Some(new), None, None);
        Edit::New
    }

    fn rename(&mut self, i: usize, to: &str) -> bool {
        let to: String = to.trim().chars().take(40).collect();
        let taken = self.things.iter().enumerate().any(|(k, t)| k != i && t.name == to);
        if to.is_empty() || taken || self.things[i].name == to {
            return false;
        }
        self.things[i].name = to;
        true
    }

    // ---- the panel

    pub(super) fn show_objects(&mut self, ui: &mut Ui) -> Edit {
        ui.spacing_mut().item_spacing.y = 4.0;
        let (picked, joint, light) = {
            let view = self.view.borrow();
            (view.picked, view.joint, view.light)
        };
        if let Some(j) = joint.filter(|&j| j < self.world.joints().len()) {
            ui.push_id(("tie", j), |ui| self.show_tie(ui, j)).inner
        } else if let Some(l) = light.filter(|&l| l < self.lights.len()) {
            ui.push_id(("light", l), |ui| self.show_light(ui, l)).inner
        } else if let Some(i) = picked.filter(|&i| self.world.here(i)) {
            ui.push_id(("thing", i), |ui| self.show_thing(ui, i)).inner
        } else {
            self.show_all(ui);
            Edit::None
        }
    }

    /// Everything there is in the scene.
    fn show_all(&mut self, ui: &mut Ui) {
        ui.heading("Objects");
        soft(ui, "Tap one here or in the scene to see all that it is, and change it.");
        let line = |ui: &mut Ui, ink: Color32, name: &str| {
            let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
            if r.hovered() {
                ui.painter().rect_filled(rect, 8.0, theme::PICKED);
            }
            let dot = rect.left_center() + Vec2::new(14.0, 0.0);
            ui.painter().circle(dot, 7.0, ink, Stroke::new(1.0, theme::SOFT_INK));
            let font = egui::TextStyle::Body.resolve(ui.style());
            let words = egui::WidgetText::from(RichText::new(name).font(font).color(theme::INK));
            let room = rect.width() - 34.0;
            let words =
                words.into_galley(ui, Some(egui::TextWrapMode::Truncate), room, egui::TextStyle::Body);
            let at = Pos2::new(rect.left() + 30.0, rect.center().y - 0.5 * words.size().y);
            ui.painter().galley(at, words, theme::INK);
            r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
        };
        let mut pick = [None; 3];
        for i in self.world.ids() {
            if line(ui, self.ink_of(i), &self.things[i].name) {
                pick[0] = Some(i);
            }
        }
        for (k, j) in self.world.joints().iter().enumerate() {
            if let Some(name) = tie_name(&j.hold)
                && line(ui, theme::SOFT_INK, &format!("{name}: {} to {}", self.end(j.a), self.end(j.b)))
            {
                pick[1] = Some(k);
            }
        }
        for l in 0..self.lights.len() {
            if line(ui, theme::YELLOW, "Starlight") {
                pick[2] = Some(l);
            }
        }
        if pick.iter().any(Option::is_some) {
            let mut view = self.view.borrow_mut();
            [view.picked, view.joint, view.light] = pick;
        }
    }

    fn end(&self, i: usize) -> &str {
        &self.things[self.world.root(i)].name
    }

    /// The way back to the list, and what can be done with the whole of it.
    fn head(&mut self, ui: &mut Ui, copies: bool, goes: bool) -> Edit {
        let mut edit = Edit::None;
        ui.horizontal(|ui| {
            if ui.button("‹ All objects").clicked() {
                let mut view = self.view.borrow_mut();
                (view.picked, view.joint, view.light) = (None, None, None);
            }
            if copies && icons::button(ui, Icon::Copy, "Make another (Ctrl D)").clicked() {
                edit = self.copy_picked();
            }
            if goes && icons::button(ui, Icon::Bin, "Remove (Delete)").clicked() {
                edit = self.remove_picked();
            }
        });
        edit
    }

    fn show_thing(&mut self, ui: &mut Ui, i: usize) -> Edit {
        let ground = self.is_ground(i);
        let edit = self.head(ui, !ground, !ground);
        if edit != Edit::None || self.view.borrow().picked != Some(i) {
            return edit;
        }
        let mut edit = self.show_looks(ui, i);
        let mut change = None;
        for (name, open, all) in self.groups_of(i) {
            let head = egui::CollapsingHeader::new(RichText::new(name).strong()).default_open(open);
            head.show(ui, |ui| {
                if matches!(name, "Place" | "Velocity") {
                    let by = self.view.borrow().by.map(|b| self.world.root(b));
                    let from = match by {
                        Some(0) if self.setup.ground.is_some() => "the ground where the scene is",
                        Some(b) => &self.things[b].name,
                        None => "the middle of everything",
                    };
                    soft(ui, &format!("Seen from {from}"));
                }
                for what in all {
                    let (name, hint, family) = what.says();
                    let value = self.get(i, what);
                    let limits = self.limits(i, what);
                    let row = Number {
                        name,
                        hint,
                        family,
                        limits,
                        pace: self.pace_of(i, what, value),
                        told: !open,
                    };
                    if let Some((to, e)) = row.row(ui, value) {
                        // Dragged from no turning at all, it starts with a slow one.
                        let slow = what == What::Turn
                            && value == 0.0
                            && e != Edit::None
                            && to < 1e-3 * self.pace().speed;
                        change =
                            Some((what, if slow && to != 0.0 { 5.0 * self.pace().speed } else { to }, e));
                    }
                }
            });
            if name == "What it is"
                && let Some(why) = self.is_fixed(i)
            {
                soft(ui, why);
            }
        }
        if let Some((what, to, e)) = change {
            self.set(i, what, to);
            edit = e;
        }
        if edit != Edit::None {
            return edit;
        }
        self.show_lane(ui, i)
    }

    /// How much one point of dragging changes it.
    fn pace_of(&self, i: usize, what: What, value: f64) -> f64 {
        let view = self.view.borrow();
        match what {
            // As far as the pointer goes.
            What::At(_) => 1.0 / view.camera.points(view.camera.distance),
            What::Speed | What::Velocity(_) => 1.0 / (self.arrow * view.camera.points(view.camera.distance)),
            What::Lean | What::LeanTo | What::Lies(_) => 0.5,
            What::Bounce | What::Friction | What::Drag | What::Inertia | What::Gives => 0.005,
            What::Charge if value == 0.0 => 1e-2 * most_charge(self.world.body(i)).min(1e-6),
            What::Turn if value == 0.0 => 1e-6 * self.pace().speed,
            What::Air if value == 0.0 => 0.01,
            What::BowlDeep if value == 0.0 => 0.1,
            What::Clock if value == 0.0 => 1e-9,
            _ => 0.01 * value.abs(),
        }
    }

    /// Its name and its colour.
    fn show_looks(&mut self, ui: &mut Ui, i: usize) -> Edit {
        let mut edit = Edit::None;
        ui.horizontal(|ui| {
            let was = self.ink_of(i);
            let mut rgb = [was.r(), was.g(), was.b()];
            if self.world.body(i).kind != Kind::Hole && !self.is_ground(i) && self.things[i].wreck.is_empty()
            {
                let r = ui.color_edit_button_srgb(&mut rgb).on_hover_text("Colour");
                let held = ui.input(|i| i.pointer.any_down());
                let changed = r.changed() && Color32::from_rgb(rgb[0], rgb[1], rgb[2]) != was;
                edit = number::edit_of(ui, r.id, changed, held);
                if changed {
                    self.things[i].paint = Some(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                }
            }
            // Kept while it is typed, and used once the field is left.
            let draft = ui.scope_id().with("name");
            let mut name = ui.data(|d| d.get_temp(draft)).unwrap_or_else(|| self.things[i].name.clone());
            let field = egui::TextEdit::singleline(&mut name)
                .font(egui::TextStyle::Heading)
                .desired_width(ui.available_width())
                .frame(egui::Frame::NONE);
            let r = ui.add(field).on_hover_text("Tap to rename");
            if r.changed() {
                ui.data_mut(|d| d.insert_temp(draft, name.clone()));
            }
            if r.lost_focus() {
                ui.data_mut(|d| d.remove::<String>(draft));
                if self.rename(i, &name) {
                    edit = Edit::New;
                }
            }
        });
        edit
    }

    /// The circle that the driver of a car keeps to.
    fn show_lane(&mut self, ui: &mut Ui, i: usize) -> Edit {
        let joints = self.world.joints();
        let lane = |j: &Joint| if let Hold::Wheels { bend } = j.hold { Some(bend) } else { None };
        let Some((k, bend)) =
            joints.iter().enumerate().filter(|x| x.1.a == i).find_map(|(k, j)| Some((k, lane(j)?)))
        else {
            return Edit::None;
        };
        ui.label(RichText::new("Driver").strong());
        let row = Number {
            name: "Steers along a circle of",
            hint: "Its radius",
            family: &LENGTH,
            limits: [10.0, 1e5],
            pace: 0.01 * bend,
            told: false,
        };
        let Some((bend, edit)) = row.row(ui, bend) else { return Edit::None };
        self.alter_all(|_, joints| joints[k].hold = Hold::Wheels { bend });
        edit
    }

    fn show_tie(&mut self, ui: &mut Ui, k: usize) -> Edit {
        let edit = self.head(ui, false, true);
        if edit != Edit::None || self.view.borrow().joint != Some(k) {
            return edit;
        }
        let was = self.world.joints()[k];
        let mut new = was;
        let Some(name) = tie_name(&was.hold) else { return Edit::None };
        ui.heading(name);
        let mut edit = Edit::None;
        let mut field = |ui: &mut Ui, name, hint, family, limits: [f64; 2], pace, v: &mut f64| {
            if let Some((to, e)) = (Number { name, hint, family, limits, pace, told: false }).row(ui, *v) {
                (*v, edit) = (to, e);
            }
        };
        match &mut new.hold {
            Hold::String { length, stiff } | Hold::Spring { length, stiff } => {
                let pace = 0.01 * *length;
                field(ui, "Length", "While nothing pulls on it", &LENGTH, [1e-3, 1e15], pace, length);
                let pace = 0.01 * *stiff;
                let hint = "Newtons for each metre of stretch";
                field(ui, "Stiffness", hint, &STIFFNESS, [1e-9, 1e30], pace, stiff);
            }
            Hold::Wheels { .. } => {}
        }
        ui.add_space(4.0);
        ui.label(RichText::new("What it holds").strong());
        let ids: Vec<usize> = self.world.ids().collect();
        for first in [true, false] {
            let (here, other) = if first { (was.a, was.b) } else { (was.b, was.a) };
            ui.horizontal(|ui| {
                ui.label(if first { "From" } else { "To" });
                let pick = egui::ComboBox::from_id_salt(first).width(150.0).truncate();
                pick.selected_text(self.end(here)).show_ui(ui, |ui| {
                    for &i in ids.iter().filter(|&&i| i != other && !(first && self.is_ground(i))) {
                        if ui.selectable_label(i == here, &self.things[i].name).clicked() && i != here {
                            if first {
                                new.a = i
                            } else {
                                (new.b, new.hook) = (i, V3::ZERO)
                            }
                            edit = Edit::New;
                        }
                    }
                });
            });
        }
        if (new.a, new.b) != (was.a, was.b) {
            // It is as long as it has to be there, so that it does not snap.
            let place = |i: usize| self.world.place(i).at;
            if new.b != was.b {
                let (to, far) = (place(new.a) - place(new.b), self.world.body(new.b).radius);
                if far > 5.0 * self.world.body(new.a).radius {
                    new.hook = to.normalize_or(V3::Y) * far;
                }
            }
            let long = (place(new.a) - place(new.b) - new.hook).length().max(1e-3);
            if let Hold::String { length, .. } | Hold::Spring { length, .. } = &mut new.hold {
                *length = long;
            }
        }
        let foot = if self.is_ground(new.b) { self.foot() } else { V3::ZERO };
        ui.add_space(4.0);
        ui.label(RichText::new("Where its end is").strong());
        soft(ui, if self.is_ground(new.b) { "From the ground" } else { "From the middle of what it holds" });
        let pace = self.pace_of(new.a, What::At(0), 0.0);
        let mut change = None;
        for axis in 0..3 {
            let (name, hint, family) = What::At(axis).says();
            let row = Number { name, hint, family, limits: [-1e15, 1e15], pace, told: false };
            let at = (new.hook - foot)[axis];
            let at = if at.abs() < 1e-9 * self.pace().reach { 0.0 } else { at };
            if let Some(x) = row.row(ui, at) {
                change = Some((axis, x));
            }
        }
        if let Some((axis, (to, e))) = change {
            new.hook[axis] = to + foot[axis];
            edit = e;
        }
        if edit != Edit::None {
            self.alter_all(|_, joints| joints[k] = new);
        }
        edit
    }

    fn show_light(&mut self, ui: &mut Ui, k: usize) -> Edit {
        let edit = self.head(ui, false, true);
        if edit != Edit::None || self.view.borrow().light != Some(k) {
            return edit;
        }
        ui.heading("Starlight");
        let mut edit = Edit::None;
        let base = self.base();
        let pace = self.pace_of(0, What::At(0), 0.0);
        let mut l: Light = self.lights[k];
        let mut field = |ui: &mut Ui, name, hint, family, limits: [f64; 2], pace, v: f64| {
            let (to, e) = (Number { name, hint, family, limits, pace, told: false }).row(ui, v)?;
            edit = e;
            Some(to)
        };
        let hint = "From the first ray to the last";
        if let Some(wide) = field(ui, "Width", hint, &LENGTH, [1e-3, 1e15], 0.01 * l.wide, l.wide) {
            l.wide = wide;
        }
        let [lean, to] = leaning(l.way);
        let hint = "0° is to the right, 90° to the back";
        if let Some(to) = field(ui, "Shines towards", hint, &ANGLE, [-360.0, 360.0], 0.5, to) {
            l.way = way_of([lean, to]);
        }
        if let Some(up) = field(ui, "Upwards by", "0° is level", &ANGLE, [-90.0, 90.0], 0.5, 90.0 - lean) {
            l.way = way_of([90.0 - up, to]);
        }
        ui.label(RichText::new("The middle ray passes").strong());
        for axis in 0..3 {
            let (name, hint, family) = What::At(axis).says();
            if let Some(x) = field(ui, name, hint, family, [-1e18, 1e18], pace, (l.at - base)[axis]) {
                l.at[axis] = x + base[axis];
            }
        }
        if edit != Edit::None {
            self.lights[k] = l;
            self.light_changed();
        }
        edit
    }
}

fn tie_name(hold: &Hold) -> Option<&'static str> {
    match hold {
        Hold::String { .. } => Some("String"),
        Hold::Spring { .. } => Some("Spring"),
        Hold::Wheels { .. } => None,
    }
}

fn soft(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).small().color(theme::SOFT_INK)).wrap());
}

/// What belongs to the thing itself, not to where it is or how it moves.
fn change_body(b: &mut Body, what: What, to: f64) {
    let resize = |b: &mut Body, half: V3| {
        // Its radius is that of a ball with as much room.
        b.radius = Body::new_box(b.mass, half * 2.0).radius;
        if let Shape::Car { half: old, wheels } = b.shape {
            let under = V3::Y * (wheels.y - old.y);
            let wheels = v3(wheels.x * half.x / old.x, half.y, wheels.z * half.z / old.z) + under;
            b.shape = Shape::Car { half, wheels };
        } else {
            b.shape = Shape::Box(half);
        }
    };
    match what {
        What::Mass if b.kind == Kind::Hole => (b.mass, b.radius) = (to, Body::hole(to).radius),
        What::Radius if b.kind == Kind::Hole => {
            (b.mass, b.radius) = (to * NATURE.c * NATURE.c / (2.0 * NATURE.g), to);
        }
        What::Mass => b.mass = to,
        What::Density => b.mass = to * b.room(),
        What::Pull => b.mass = to * b.radius * b.radius / NATURE.g,
        What::Radius => b.radius = to,
        What::Side(k) => {
            if let Some(mut half) = b.shape.half() {
                half[k] = 0.5 * to;
                resize(b, half);
            }
        }
        What::Wheels(k) => {
            if let Shape::Car { half, wheels } = &mut b.shape {
                wheels[k] = if k == 1 { half.y + to } else { 0.5 * to };
            }
        }
        What::BowlDeep | What::BowlWide => {
            if let Shape::Bowl { deep, wide } = &mut b.shape {
                *(if what == What::BowlDeep { deep } else { wide }) = to;
            }
        }
        What::Bounce => b.bounce = to,
        What::Friction => b.friction = to,
        What::Stiff => b.stiff = to,
        What::Sticks => b.sticks = to,
        What::Charge => b.charge = to,
        What::Drag => b.drag = to,
        What::Air => b.air = to,
        What::AirHigh => b.thins = to,
        What::Inertia => b.inertia = to,
        What::Gives => b.gives = to,
        What::At(_)
        | What::Speed
        | What::Velocity(_)
        | What::Turn
        | What::Lean
        | What::LeanTo
        | What::Lies(_)
        | What::Clock => {}
    }
    // What was possible before may be too much now.
    let most = most_charge(b);
    b.charge = b.charge.clamp(-most, most);
}

#[cfg(test)]
mod tests {
    use super::super::{setups, tests::open};
    use super::*;
    use fs_laws::{State, Verdict};

    const SCENES: [fn() -> setups::Setup; 8] = [
        setups::planets,
        setups::dead_stars,
        setups::floating,
        setups::small_world,
        setups::swing,
        setups::bend,
        setups::wheel,
        setups::clocks,
    ];

    fn all_of(lab: &SpaceLab) -> Vec<(usize, What)> {
        let of =
            |i: usize| lab.groups_of(i).into_iter().flat_map(move |g| g.2.into_iter().map(move |w| (i, w)));
        lab.world.ids().flat_map(of).collect()
    }

    fn broken(lab: &SpaceLab) -> Vec<Verdict> {
        crate::lab::Lab::laws(lab, 1e-3).into_iter().filter(|v| v.state() == State::Broken).collect()
    }

    /// Somewhere within its limits, and not where it is.
    fn another(lab: &SpaceLab, i: usize, what: What) -> f64 {
        let ([least, most], now) = (lab.limits(i, what), lab.get(i, what));
        match what {
            What::At(_) => now + lab.world.body(i).radius,
            What::Velocity(_) => now + 1.0,
            What::Clock => now + 1.0,
            What::Turn => 2.0 * shortest_turn(lab.world.body(i)).max(0.5 * now),
            What::Lean => 30.0,
            What::LeanTo | What::Lies(_) => 20.0,
            What::BowlDeep => 0.5 * now,
            What::Gives | What::Air if now == 0.0 => 0.5,
            What::Speed | What::Charge if now == 0.0 => 1e-9 * most,
            _ if 1.1 * now > most => (0.9 * now).max(least),
            _ => 1.1 * now,
        }
    }

    #[test]
    fn each_property_can_be_set_and_changes_nothing_else() {
        for build in SCENES {
            let count = all_of(&open(build)).len();
            for k in 0..count {
                let mut lab = open(build);
                let (i, what) = all_of(&lab)[k];
                let (to, before) = (another(&lab, i, what), *lab.world.body(i));
                lab.set(i, what, to);
                let (name, now) = (&lab.things[i].name, lab.get(i, what));
                let turning = matches!(what, What::Lies(_) | What::Lean | What::LeanTo);
                let near = if turning { 1e-6 } else { 1e-6 * to.abs() };
                // The ground may have to lift it, and a string holds it back.
                let held = matches!(what, What::At(_)) && lab.setup.ground.is_some();
                assert!(held || (now - to).abs() <= near, "{name}, {what:?}: {now}, not {to}");
                // And all else that it is stayed as it was.
                let b = *lab.world.body(i);
                let same = Body { mass: b.mass, radius: b.radius, shape: b.shape, ..before };
                let mut undone = b;
                match what {
                    What::Inertia => undone.inertia = before.inertia,
                    What::Gives => undone.gives = before.gives,
                    What::Charge => undone.charge = before.charge,
                    What::Stiff => undone.stiff = before.stiff,
                    What::Bounce => undone.bounce = before.bounce,
                    What::Friction => undone.friction = before.friction,
                    What::Sticks => undone.sticks = before.sticks,
                    What::Drag => undone.drag = before.drag,
                    What::Air => undone.air = before.air,
                    What::AirHigh => undone.thins = before.thins,
                    _ => {}
                }
                assert_eq!(undone, same, "{name}, {what:?}");
            }
        }
    }

    /// A new field of `Body` does not build here until it has its place in the panel.
    #[test]
    fn nothing_that_a_body_is_was_forgotten() {
        let mut found = std::collections::HashSet::new();
        for build in SCENES {
            found.extend(all_of(&open(build)).into_iter().map(|x| x.1));
        }
        let body = Body::hole(1.0);
        let Body {
            kind: _,
            mass: _,
            radius: _,
            shape: _,
            inertia: _,
            gives: _,
            charge: _,
            stiff: _,
            bounce: _,
            friction: _,
            sticks: _,
            drag: _,
            air: _,
            thins: _,
        } = body;
        use What::*;
        for what in [Mass, Radius, Side(0), Wheels(1), BowlDeep, Inertia, Gives, Charge, Stiff, Bounce]
            .into_iter()
            .chain([Friction, Sticks, Drag, Air, AirHigh, At(0), Velocity(0), Turn, Lean, Lies(0), Clock])
        {
            assert!(found.contains(&what), "{what:?}");
        }
    }

    #[test]
    fn no_value_that_can_be_typed_breaks_a_law() {
        std::thread::scope(|all| {
            for build in SCENES {
                all.spawn(move || {
                    for k in 0..all_of(&open(build)).len() {
                        for end in 0..2 {
                            let mut lab = open(build);
                            (0..5).for_each(|_| crate::lab::Lab::step(&mut lab));
                            let Some(&(i, what)) = all_of(&lab).get(k) else { continue };
                            let to = lab.limits(i, what)[end];
                            let time = std::time::Instant::now();
                            lab.set(i, what, to);
                            (0..40).for_each(|_| crate::lab::Lab::step(&mut lab));
                            let name = &lab.things[lab.world.root(i)].name;
                            let bad = broken(&lab);
                            assert!(bad.is_empty(), "{name}, {what:?} = {to}: {bad:?}");
                            if time.elapsed().as_secs_f64() > 2.0 {
                                println!("{name}, {what:?} = {to}: {:?}", time.elapsed());
                            }
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn what_grows_or_is_put_into_another_ends_beside_it() {
        let mut lab = open(setups::small_world);
        lab.set(0, What::Radius, 300.0);
        for i in 1..4 {
            let high = lab.world.place(i).at.distance(lab.world.place(0).at);
            assert!(high > 0.97 * (300.0 + lab.world.body(i).radius), "{i}: {high}");
        }
        let mut lab = open(setups::floating);
        for axis in 0..3 {
            let to = (lab.world.place(1).at - lab.base())[axis];
            lab.set(0, What::At(axis), to);
        }
        let apart = lab.world.place(0).at.distance(lab.world.place(1).at);
        assert!(apart > 0.098, "{apart}");
    }

    #[test]
    fn a_larger_earth_leaves_the_scene_where_it_is() {
        for build in [setups::stands, setups::swing, setups::bend, setups::wheel] {
            let mut lab = open(build);
            let shown = |lab: &SpaceLab| lab.on_screen(&lab.view.borrow(), 1).unwrap().0;
            let (at, before) = (lab.world.place(1).at, shown(&lab));
            let was = lab.get(0, What::Radius);
            lab.set(0, What::Radius, 2.0 * was);
            assert!(lab.world.place(1).at.distance(at) < 0.05 && shown(&lab).distance(before) < 1.0);
            (0..50).for_each(|_| crate::lab::Lab::step(&mut lab));
            assert!(broken(&lab).is_empty());
            // Gravity can be that of the Moon.
            lab.set(0, What::Pull, 1.62);
            assert!((lab.world.body(0).surface_pull() - 1.62).abs() < 1e-9);
        }
    }

    #[test]
    fn a_copy_is_the_same_and_can_be_taken_away() {
        let mut lab = open(setups::floating);
        lab.set(1, What::Bounce, 0.25);
        lab.view.borrow_mut().picked = Some(1);
        assert_eq!(lab.copy_picked(), Edit::New);
        assert_eq!(lab.things[4].name, "Blue ball 2");
        assert_eq!(lab.world.body(4), lab.world.body(1));
        assert_eq!(lab.remove_picked(), Edit::New);
        assert_eq!((lab.world.count(), lab.remove_picked()), (4, Edit::None));
        // Another name does not change how it looks, or what a question asks for.
        let mut lab = open(setups::stands);
        let ink = lab.ink_of(1);
        assert!(lab.rename(1, " Serve ") && !lab.rename(1, "Earth") && !lab.rename(1, " "));
        assert_eq!((lab.ink_of(1), lab.asked(), &*lab.things[1].name), (ink, Some(1), "Serve"));
    }

    #[test]
    fn a_box_lies_as_its_angles_say() {
        for a in [[0.0, 0.0, 0.0], [30.0, 20.0, -50.0], [-170.0, -80.0, 120.0], [90.0, 0.0, 179.0]] {
            let f = lying(a);
            assert!(f[0].dot(f[1]).abs() < 1e-12);
            angles(&f).into_iter().zip(a).for_each(|(x, y)| assert!((x - y).abs() < 1e-9, "{a:?}"));
        }
        for a in [[30.0, 40.0], [170.0, -100.0]] {
            leaning(way_of(a)).into_iter().zip(a).for_each(|(x, y)| assert!((x - y).abs() < 1e-9));
        }
    }
}
