//! Strings, springs, rods and hinges that a hand puts in. One end goes where they are
//! dropped, and the other to the thing that is nearest. And how what hangs on them moves
//! when it is dragged.

use super::setups::Item;
use super::{SpaceLab, View};
use crate::fields::picture::{Picture, RED, blend};
use crate::icons::{self, Icon};
use crate::lab::Edit;
use crate::{format, theme};
use eframe::egui::{Color32, Pos2, Ui};
use fs_core::V3;
use fs_core::math::{TAU, cos, sin};
use fs_space::{Body, Faces, Hold, Joint};

/// Seconds of watching in which a new spring swings once.
const SWINGS: f64 = 1.2;
/// A string is so stiff that it would tremble this much faster.
const STRING: f64 = 40.0;
/// Part of its length by which a string or a rod stretches before it breaks.
const SNAPS: f64 = 0.01;

/// The mass that resists at the end of an arm, where a body can also turn.
fn at_arm(body: &Body, arm: V3) -> f64 {
    1.0 / (1.0 / body.mass + arm.length_squared() / body.moment())
}

/// Turn `v` by the shortest way that takes the first of these to the second.
fn turn([from, to]: [V3; 2], v: V3) -> V3 {
    let k = from.cross(to);
    let c = k.cross(v);
    v + c + k.cross(c) / (1.0 + from.dot(to)).max(1e-9)
}

impl SpaceLab {
    pub fn place_joint(&mut self, item: Item, at: [f64; 2]) -> Edit {
        let from = self.origin(self.view.borrow().by);
        let (Some(at), on) = ({
            let view = self.view.borrow();
            let on = self.under(&view, Pos2::new(at[0] as f32, at[1] as f32));
            (self.pointed(&view, at).map(|r| r + from), on)
        }) else {
            return Edit::None;
        };
        let place = |i: usize| self.world.place(i).at;
        let mut others: Vec<usize> =
            self.world.ids().filter(|&i| !self.is_ground(i) && Some(i) != on).collect();
        others.sort_by(|&a, &b| (place(a) - at).length().total_cmp(&(place(b) - at).length()));
        // On a thing: from there to the next. On nothing: from a nail in the air above
        // the ground, or between the two that are nearest.
        if matches!(item, Item::Hinge) {
            return self.place_hinge(at, on.or(others.first().copied()));
        }
        let nail = self.setup.ground.is_some() && on.is_none();
        let (a, b, hook) = if nail {
            let Some(&a) = others.first() else { return Edit::None };
            (a, 0, at - place(0))
        } else {
            let mut both = on.into_iter().chain(others);
            let (Some(a), Some(b)) = (both.next(), both.next()) else { return Edit::None };
            let (a, b) = if self.world.body(a).mass > self.world.body(b).mass { (b, a) } else { (a, b) };
            // Something much larger is held at its outside.
            let far = self.world.body(b).radius;
            let large = far > 5.0 * self.world.body(a).radius;
            (a, b, if large { (place(a) - place(b)).normalize_or(V3::Y) * far } else { V3::ZERO })
        };
        let length = (place(a) - place(b) - hook).length();
        let mass = self.world.body(a).mass;
        let swing = TAU / (SWINGS * self.pace().speed);
        let (soft, stiff) = (mass * swing * swing, mass * swing * swing * STRING * STRING);
        let hold = match item {
            Item::Spring => Hold::Spring { length, stiff: soft },
            Item::Rod => Hold::Rod { length, stiff },
            _ => Hold::String { length, stiff },
        };
        let most = if matches!(item, Item::Spring) { f64::INFINITY } else { SNAPS * stiff * length };
        self.tie(Joint { most, ..Joint::new(a, b, hook, hold) })
    }

    fn tie(&mut self, new: Joint) -> Edit {
        self.alter_all(|_, joints| joints.push(new));
        let mut view = self.view.borrow_mut();
        (view.picked, view.light) = (None, None);
        view.joint = Some(self.world.joints().len() - 1);
        Edit::New
    }

    /// A pin through a thing, where it was dropped or as near to that as the thing goes.
    /// It holds another thing that is there too. If there is none it is a nail in the
    /// air, or without a ground it holds the nearest.
    fn place_hinge(&mut self, at: V3, on: Option<usize>) -> Edit {
        let Some(a) = on else { return Edit::None };
        let place = |i: usize| self.world.place(i).at;
        let (high, up) = self.world.over(a, at, 0.0);
        let at = at - up * high.max(0.0);
        let others = self.world.ids().filter(|&i| !self.is_ground(i) && i != a);
        let near = |i: &usize| self.world.over(*i, at, 0.0).0;
        let next = others.min_by(|a, b| near(a).total_cmp(&near(b)));
        let b = match next.filter(|b| self.setup.ground.is_none() || near(b) <= 0.0) {
            Some(b) => b,
            None if self.setup.ground.is_some() => 0,
            None => return Edit::None,
        };
        let (a, b) = if self.world.body(a).mass > self.world.body(b).mass { (b, a) } else { (a, b) };
        let (arm, hook) = (at - place(a), at - place(b));
        let (one, two) = (self.world.body(a), self.world.body(b));
        // No part of it trembles faster than a string would.
        let (m, n) = (at_arm(one, arm), at_arm(two, hook));
        let (i, j) = (one.moment(), two.moment());
        let (mass, turns) = (m * n / (m + n), i * j / (i + j));
        let swing = STRING * TAU / (SWINGS * self.pace().speed);
        let stiff = mass * swing * swing;
        let axis = self.plane(&self.view.borrow());
        let pin = axis * (turns / mass).sqrt();
        let most = SNAPS * stiff * (one.reach() + arm.length());
        self.tie(Joint { most, ..Joint::hinge([a, b], hook, arm, pin, stiff) })
    }

    /// Drag something on rods or hinges. On one that leads to the ground it swings about
    /// that, with all that hangs on it. If nothing leads there, all go along. `false` if
    /// nothing like that holds it.
    pub(super) fn drag_held(&mut self, i: usize, to: V3) -> bool {
        let joints = self.world.joints();
        let rigid = |j: &&Joint| !j.broken && matches!(j.hold, Hold::Rod { .. } | Hold::Hinge { .. });
        let links: Vec<&Joint> = joints.iter().filter(rigid).collect();
        let other = |j: &Joint, i: usize| if j.a == i { j.b } else { j.a };
        // All that hangs together with this, but for what is behind `i`.
        let reached = |first: usize, without: Option<usize>| {
            let mut all = vec![first];
            let mut k = 0;
            while k < all.len() {
                let one = all[k];
                for j in links.iter().filter(|j| j.a == one || j.b == one) {
                    let o = other(j, one);
                    if !self.is_ground(one) && Some(o) != without && !all.contains(&o) {
                        all.push(o);
                    }
                }
                k += 1;
            }
            all
        };
        let mine: Vec<&Joint> = links.iter().copied().filter(|j| j.a == i || j.b == i).collect();
        if mine.is_empty() {
            return false;
        }
        let held = |j: &&&Joint| reached(other(j, i), Some(i)).iter().any(|&k| self.is_ground(k));
        let up: Vec<&Joint> = mine.iter().filter(held).copied().collect();
        let at = self.world.place(i).at;
        let mut moved = vec![i];
        for j in mine.iter().filter(|j| !held(j)) {
            for k in reached(other(j, i), Some(i)) {
                if !moved.contains(&k) {
                    moved.push(k);
                }
            }
        }
        // Turned like this, about here, and then moved on.
        let (way, about, by) = match up[..] {
            [] => ([V3::X; 2], V3::ZERO, to - at),
            [j] => {
                let o = self.world.place(other(j, i)).at;
                let (pin, end) = if j.a == i { (o + j.hook, j.arm) } else { (o + j.arm, j.hook) };
                if let Hold::Rod { length, stiff } = j.hold {
                    let way = (to + end - pin).normalize_or(-V3::Y);
                    let pull = self.world.body(i).mass * super::setups::PULL * -way.y;
                    ([V3::X; 2], V3::ZERO, pin + way * (length + pull / stiff) - end - at)
                } else {
                    // About the pin only.
                    let axis = j.axes[0].normalize_or_zero();
                    let flat = |v: V3| (v - axis * axis.dot(v)).normalize_or_zero();
                    let way = [flat(at - pin), flat(to - pin)];
                    if way.contains(&V3::ZERO) || way[0].dot(way[1]) < -0.999 {
                        return true;
                    }
                    (way, pin, V3::ZERO)
                }
            }
            // Held from two sides it can't be moved by hand.
            _ => return true,
        };
        let lies = self.world.lies();
        let new = |k: usize| -> (usize, V3, Faces) {
            let at = self.world.place(k).at;
            let at = if way[0] == way[1] { at } else { about + turn(way, at - about) };
            (k, at + by, lies[k].map(|v| turn(way, v)))
        };
        let new: Vec<_> = moved.iter().map(|&k| new(k)).collect();
        if !self.world.fits(&new) {
            return true;
        }
        let stops = !up.is_empty();
        self.alter_all(|all, joints| {
            for &(k, at, lies) in &new {
                let Some(b) = &mut all[k] else { continue };
                (b.at, b.lies) = (at, lies);
                if stops {
                    (b.velocity, b.turning) = (V3::ZERO, V3::ZERO);
                }
            }
            for j in joints {
                if moved.contains(&j.a) {
                    (j.arm, j.axes[1]) = (turn(way, j.arm), turn(way, j.axes[1]));
                }
                if moved.contains(&j.b) {
                    (j.hook, j.axes[0]) = (turn(way, j.hook), turn(way, j.axes[0]));
                }
            }
        });
        true
    }

    /// Both ends, as they are shown.
    fn ends(&self, j: &Joint) -> Option<[V3; 2]> {
        let (_, at) = self.seen(j.a)?;
        let (_, from) = self.seen(j.b)?;
        Some([from + j.hook, at + j.arm])
    }

    pub(super) fn joint_under(&self, view: &View, p: Pos2) -> Option<usize> {
        let from = self.origin(view.by);
        let near = |j: &Joint| -> Option<f32> {
            let [a, b] = self.ends(j)?.map(|r| view.camera.to_screen(r - from));
            let [a, b] = [a?.0, b?.0].map(|q| Pos2::new(q[0] as f32, q[1] as f32));
            if matches!(j.hold, Hold::Hinge { .. }) {
                return Some(a.distance(p));
            }
            let along = b - a;
            let t = ((p - a).dot(along) / along.length_sq().max(1e-9)).clamp(0.0, 1.0);
            Some((a + along * t).distance(p))
        };
        let all = self.world.joints();
        let all = all.iter().enumerate().filter(|x| !matches!(x.1.hold, Hold::Wheels { .. }));
        all.filter_map(|(i, j)| Some((near(j).filter(|&d| d < 12.0)?, i)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    }

    /// A hinge lies on top of what it holds, so it is asked for first.
    pub(super) fn pin_under(&self, view: &View, p: Pos2) -> Option<usize> {
        let hinge = |&i: &usize| matches!(self.world.joints()[i].hold, Hold::Hinge { .. });
        self.joint_under(view, p).filter(hinge)
    }

    pub fn joint_controls(&mut self, ui: &mut Ui, which: usize) -> Edit {
        let mut edit = Edit::None;
        let Joint { hold, mut most, broken, .. } = self.world.joints()[which];
        let (name, mut length, mut stiff) = match hold {
            Hold::String { length, stiff } => ("String", length, stiff),
            Hold::Spring { length, stiff } => ("Spring", length, stiff),
            Hold::Rod { length, stiff } => ("Rod", length, stiff),
            Hold::Hinge { stiff } => ("Hinge", 0.0, stiff),
            Hold::Wheels { .. } => return edit,
        };
        ui.separator();
        ui.strong(if broken { format!("Broken {}", name.to_lowercase()) } else { name.to_owned() });
        let mut changed = false;
        let mut number = |ui: &mut Ui, v: &mut f64, hint: &str, unit: &str| {
            let pace = 0.01 * *v;
            let r = ui.add(format::drag(v).speed(pace).suffix(unit)).on_hover_text(hint);
            let still = r.dragged() || r.has_focus();
            if r.changed() {
                changed = true;
                let begun = std::mem::replace(&mut self.view.borrow_mut().changing, still);
                edit = if begun { Edit::More } else { Edit::New };
            } else if !still && r.lost_focus() || r.drag_stopped() {
                self.view.borrow_mut().changing = false;
            }
        };
        if length > 0.0 && !broken {
            number(ui, &mut length, "Length", " m");
        }
        if name == "Spring" {
            number(ui, &mut stiff, "Stiffness", " N/m");
        }
        if most.is_finite() && !broken {
            number(ui, &mut most, "Pull at which it breaks", " N");
        }
        if changed {
            let (length, stiff) = (length.clamp(1e-3, 1e15), stiff.clamp(1e-9, 1e30));
            let new = match hold {
                Hold::Spring { .. } => Hold::Spring { length, stiff },
                Hold::String { .. } => Hold::String { length, stiff },
                Hold::Rod { .. } => Hold::Rod { length, stiff },
                _ => hold,
            };
            self.stretch_to(which, new);
            self.alter_all(|_, joints| joints[which].most = most.max(1e-9));
        }
        if icons::button(ui, Icon::Bin, "Remove").clicked() {
            self.alter_all(|_, joints| {
                joints.remove(which);
            });
            self.view.borrow_mut().joint = None;
            edit = Edit::New;
        }
        edit
    }

    /// A rod that gets another length takes along what hangs on it, or it would burst.
    fn stretch_to(&mut self, which: usize, new: Hold) {
        let j = self.world.joints()[which];
        if let (Hold::Rod { length: old, .. }, Hold::Rod { length, .. }) = (j.hold, new) {
            let way = {
                let at = self.world.place(j.a).at + j.arm;
                (at - (self.world.place(j.b).at + j.hook)).normalize_or(-V3::Y)
            };
            let to = self.world.place(j.a).at + way * (length - old);
            if length > old && !self.world.fits(&[(j.a, to, self.world.lies()[j.a])]) {
                return;
            }
            self.alter_all(|all, joints| {
                joints[which].hold = new;
                if let Some(b) = &mut all[j.a] {
                    b.at += way * (length - old);
                }
            });
            return;
        }
        self.alter_all(|_, joints| joints[which].hold = new);
    }

    /// What is left of one that broke: a bit at each end.
    fn draw_broken(&self, p: &mut Picture, [hook, at]: [V3; 2], j: &Joint, ink: Color32) {
        let (length, wide) = match j.hold {
            Hold::String { length, .. } => (length, 2.0),
            Hold::Rod { length, .. } | Hold::Spring { length, .. } => (length, 5.0),
            _ => return p.disc(hook, 0.012 * self.pace().reach, ink),
        };
        let way = (at - hook).normalize_or(-V3::Y);
        // On a nail it hangs down. On something that flies it points to where the rest was.
        let down = if self.is_ground(j.b) { -V3::Y } else { way };
        p.path(&[hook, hook + down * (0.45 * length)], wide, ink);
        p.path(&[at, at - way * (0.3 * length)], wide, ink);
    }

    /// Strings, springs, rods and hinges. They get red as they near the pull at which
    /// they break.
    pub(super) fn draw_joints(&self, p: &mut Picture, view: &View, from: V3) {
        let ink = theme::INK;
        let loads = self.world.loads();
        for (which, j) in self.world.joints().iter().enumerate() {
            let Some([hook, at]) = self.ends(j) else { continue };
            let (hook, at) = (hook - from, at - from);
            let strain = (loads[which] / j.most).min(1.0);
            let ink = if view.joint == Some(which) { theme::GREEN } else { blend(ink, RED, strain * strain) };
            if j.broken {
                self.draw_broken(p, [hook, at], j, ink);
            }
            let along = at - hook;
            let long = along.length();
            match j.hold {
                _ if j.broken => {}
                Hold::Rod { .. } => {
                    p.path(&[hook, at], 5.0, ink);
                    for end in [hook, at] {
                        p.disc(end, 0.008 * self.pace().reach, ink);
                    }
                }
                Hold::Hinge { .. } => {
                    // Over what it holds.
                    let size = 0.018 * self.pace().reach;
                    p.near = self.world.body(j.a).reach() + size;
                    p.disc(hook, size, ink);
                    p.near *= 1.01;
                    p.disc(hook, 0.5 * size, Color32::WHITE);
                    p.near = 0.0;
                }
                Hold::String { length, .. } => {
                    // A slack one hangs through.
                    let sag = (length * length - long * long).max(0.0).sqrt() * 0.4;
                    let point = |k: i32| {
                        let t = f64::from(k) / 12.0;
                        hook + along * t - V3::Y * (4.0 * sag * t * (1.0 - t))
                    };
                    p.path(&(0..=12).map(point).collect::<Vec<_>>(), 2.0, ink);
                }
                Hold::Spring { length, .. } => {
                    let way = along.normalize_or(V3::Y);
                    let u = way.cross(view.camera.back()).normalize_or(way.any_orthonormal_vector());
                    let w = way.cross(u);
                    let (turns, wide) = (9, 0.05 * length);
                    let count = 16 * turns;
                    let point = |k: i32| {
                        let t = f64::from(k) / f64::from(count);
                        let angle = TAU * f64::from(k) / 16.0;
                        // Straight at both ends.
                        let r = wide * (12.0 * t.min(1.0 - t)).min(1.0);
                        hook + along * t + (u * sin(angle) + w * cos(angle)) * r
                    };
                    p.path(&(0..=count).map(point).collect::<Vec<_>>(), 2.0, ink);
                }
                Hold::Wheels { .. } => continue,
            }
            if self.is_ground(j.b) {
                // What it is nailed to.
                let size = 0.03 * self.pace().reach;
                let wood = Color32::from_rgb(0x8C, 0x74, 0x58);
                let large = if which < self.setup.joints.len() { 14.0 } else { 2.0 };
                let half = [V3::X * (large * size), V3::Y * size, V3::Z * (5.0 * size)];
                super::look::cube(p, hook + V3::Y * size, half, wood, view.camera.back());
            }
        }
    }
}
