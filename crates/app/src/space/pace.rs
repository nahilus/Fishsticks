//! How far one looks, and how fast time runs. Both follow the size of what is
//! there: a ball falls through its picture in a second, and a planet turns in a day.

use super::setups::Setup;
use super::{SpaceLab, View};
use fs_core::V3;
use fs_core::math::{log10_floor, pow};
use fs_space::{Body, Kind};

#[derive(Clone, Debug)]
pub struct Pace {
    /// What is seen, in metres from the middle.
    pub reach: f64,
    /// Seconds in a step, and in a second of watching.
    pub step: f64,
    pub speed: f64,
    pub ahead: f64,
    /// The thing it was chosen for, if not the whole scene.
    pub by: Option<usize>,
    /// The step and the time at which it began.
    pub since: [f64; 2],
}

impl Pace {
    pub fn of(setup: &Setup) -> Self {
        let Setup { reach, step, speed, ahead, .. } = *setup;
        Self { reach, step, speed, ahead, by: None, since: [0.0; 2] }
    }
}

pub fn time_of(paces: &[Pace], step: f64) -> f64 {
    let p = paces.iter().rfind(|p| p.since[0] <= step).unwrap_or(&paces[0]);
    p.since[1] + (step - p.since[0]) * p.step
}

pub fn step_at(paces: &[Pace], time: f64) -> f64 {
    let p = paces.iter().rfind(|p| p.since[1] <= time).unwrap_or(&paces[0]);
    p.since[0] + (time - p.since[1]) / p.step
}

/// 1, 2 or 5 with zeros, and not more than this.
fn round(x: f64) -> f64 {
    let ten = pow(10.0, f64::from(log10_floor(x)));
    ten * [5.0, 2.0, 1.0].into_iter().find(|k| k * ten <= x * 1.000_001).unwrap_or(1.0)
}

impl SpaceLab {
    pub fn pace(&self) -> &Pace {
        self.paces.last().expect("there is always one")
    }

    pub fn take_pace(&mut self, mut new: Pace) {
        let now = self.world.step_number() as f64;
        let old = self.pace();
        if (old.reach, old.step, old.speed, old.by) == (new.reach, new.step, new.speed, new.by) {
            return;
        }
        new.since = [now, time_of(&self.paces, now)];
        self.arrow *=
            new.reach / old.reach * old.speed / new.speed * self.quick(&old.clone()) / self.quick(&new);
        self.paces.retain(|p| p.since[0] < now);
        self.world.set_pace(new.step, new.ahead);
        self.every = super::points_apart(self.setup.tail, new.speed, new.step);
        self.paces.push(new);
        self.trail.clear();
        self.mark();
    }

    /// Something was too quick for a step, or is no longer, and from this step on they are
    /// of another size.
    pub fn follow_steps(&mut self, from: u64) {
        let step = self.world.step_size();
        if step == self.pace().step {
            return;
        }
        let from = from as f64;
        let new = Pace { step, since: [from, time_of(&self.paces, from)], ..self.pace().clone() };
        self.paces.retain(|p| p.since[0] < from);
        self.every = super::points_apart(self.setup.tail, new.speed, step);
        self.paces.push(new);
    }

    /// How many times its view a usual arrow is worth in a second of watching. The
    /// arrows of a scene are drawn for its fastest thing, and those of a thing that was
    /// gone to for what crosses the view in two seconds.
    fn quick(&self, pace: &Pace) -> f64 {
        if pace.by.is_some() {
            return 0.5;
        }
        // 0.32 of the view is the fastest at first.
        let fastest = 0.32 * self.setup.reach / self.first_arrow;
        fastest * self.setup.speed / self.setup.reach
    }

    /// Zoom to where the pace says, if that has changed.
    pub fn fit_view(&self) {
        let mut view = self.view.borrow_mut();
        let pace = self.pace();
        if view.fitted == pace.reach {
            return;
        }
        view.fitted = pace.reach;
        view.camera.distance = pace.reach * 1.05 / view.camera.lens;
        view.by = pace.by.or(self.setup.first_view());
        view.camera.centre = self.home(view.by);
    }

    /// It is so much smaller than everything here, or so much larger than the view,
    /// that one of them could not be seen.
    pub fn is_another_size(&self, body: &Body) -> bool {
        let others = self.world.ids().filter(|&i| !self.is_ground(i));
        let least = others.map(|i| self.world.body(i).radius).fold(f64::INFINITY, f64::min);
        let least = least.min(0.1 * self.pace().reach);
        // Something small that pulls the others about is seen by what it does.
        let heaviest = self.world.ids().map(|i| self.world.body(i).mass).fold(0.0, f64::max);
        let light = body.mass < 1e-3 * heaviest;
        light && body.radius < 0.03 * least && body.radius < 1e-3 * self.pace().reach
            || body.radius > self.pace().reach
    }

    /// It is drawn much larger than it is.
    pub(super) fn is_far_too_small(&self, view: &View, i: usize) -> bool {
        let body = self.world.body(i);
        body.radius * view.camera.points(view.camera.distance) < 0.3
    }

    /// Look at this one from near, at a speed at which something happens there.
    pub fn go_to(&mut self, i: usize) {
        let (body, at) = (*self.world.body(i), self.world.place(i).at);
        let old = self.pace().reach;
        // What was seen so far stays in view beside something large.
        let from = {
            let view = self.view.borrow();
            self.origin(view.by) + view.camera.centre
        };
        let reach =
            if body.radius > old { 1.3 * body.radius.max((at - from).length()) } else { 12.0 * body.reach() };
        let mut pull = body.surface_pull();
        for k in self.world.ids().filter(|&k| k != i) {
            let r = at - self.world.place(k).at;
            if r.length() < self.world.body(k).radius + 10.0 * reach {
                pull = pull.max(fs_core::constants::NATURE.g * self.world.body(k).mass / r.length_squared());
            }
        }
        // It falls through the view in two seconds of watching, and where nothing
        // pulls it goes as fast as a hand would throw it.
        let time = (2.0 * reach / pull).sqrt().min(2.0 * reach.sqrt());
        let speed = round(0.55 * time);
        let kind = if body.kind == Kind::Hole { 0.002 } else { 0.01 };
        let pace =
            Pace { reach, step: kind * speed, speed, ahead: 60.0 * speed, by: Some(i), since: [0.0; 2] };
        if self.setup.ground.is_none() {
            // Count metres from here on, or its own few would drown in those from the
            // middle of everything.
            let mut all = self.world.bodies();
            all.iter_mut().flatten().for_each(|b| b.at -= at);
            let bodies: Vec<_> = all.into_iter().flatten().collect();
            if bodies.len() == self.things.len() {
                let clocks = self.world.clocks().to_vec();
                self.world.fill(&bodies, &self.world.joints());
                self.world.set_clocks(&clocks);
                self.lights.iter_mut().for_each(|l| l.at -= at);
                self.found = self.nothing_found(true);
            }
        }
        self.take_pace(pace);
        let mut view = self.view.borrow_mut();
        view.fitted = 0.0;
        view.camera.centre = V3::ZERO;
        drop(view);
        self.fit_view();
    }

    pub fn go_home(&mut self) {
        self.take_pace(Pace::of(&self.setup.clone()));
        self.fit_view();
    }
}
