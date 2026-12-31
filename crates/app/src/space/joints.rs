//! Strings and springs that a hand puts in. One end goes where they are dropped,
//! and the other to the thing that is nearest.

use super::setups::Item;
use super::{SpaceLab, View};
use crate::fields::picture::Picture;
use crate::icons::{self, Icon};
use crate::lab::Edit;
use crate::{format, theme};
use eframe::egui::{Color32, Pos2, Ui};
use fs_core::V3;
use fs_core::math::{TAU, cos, sin};
use fs_space::{Hold, Joint};

/// Seconds of watching in which a new spring swings once.
const SWINGS: f64 = 1.2;
/// A string is so stiff that it would tremble this much faster.
const STRING: f64 = 40.0;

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
        let hold = match item {
            Item::Spring => Hold::Spring { length, stiff: mass * swing * swing },
            _ => Hold::String { length, stiff: mass * swing * swing * STRING * STRING },
        };
        self.alter_all(|_, joints| joints.push(Joint { a, b, hook, hold }));
        let mut view = self.view.borrow_mut();
        (view.picked, view.light) = (None, None);
        view.joint = Some(self.world.joints().len() - 1);
        Edit::New
    }

    /// Both ends, as they are shown.
    fn ends(&self, j: &Joint) -> Option<[V3; 2]> {
        let (_, at) = self.seen(j.a)?;
        let (_, from) = self.seen(j.b)?;
        Some([from + j.hook, at])
    }

    pub(super) fn joint_under(&self, view: &View, p: Pos2) -> Option<usize> {
        let from = self.origin(view.by);
        let near = |j: &Joint| -> Option<f32> {
            let [a, b] = self.ends(j)?.map(|r| view.camera.to_screen(r - from));
            let [a, b] = [a?.0, b?.0].map(|q| Pos2::new(q[0] as f32, q[1] as f32));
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

    pub fn joint_controls(&mut self, ui: &mut Ui, which: usize) -> Edit {
        let mut edit = Edit::None;
        let hold = self.world.joints()[which].hold;
        let (name, mut length, mut stiff) = match hold {
            Hold::String { length, stiff } => ("String", length, stiff),
            Hold::Spring { length, stiff } => ("Spring", length, stiff),
            Hold::Wheels { .. } => return edit,
        };
        ui.separator();
        ui.strong(name);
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
        number(ui, &mut length, "Length", " m");
        if name == "Spring" {
            number(ui, &mut stiff, "Stiffness", " N/m");
        }
        if changed {
            let (length, stiff) = (length.clamp(1e-3, 1e15), stiff.clamp(1e-9, 1e30));
            let new = if name == "Spring" {
                Hold::Spring { length, stiff }
            } else {
                Hold::String { length, stiff }
            };
            self.alter_all(|_, joints| joints[which].hold = new);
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

    /// Strings and springs, from their hooks to the middle of what they hold.
    pub(super) fn draw_joints(&self, p: &mut Picture, view: &View, from: V3) {
        let ink = theme::INK;
        for (which, j) in self.world.joints().iter().enumerate() {
            let Some([hook, at]) = self.ends(j) else { continue };
            let (hook, at) = (hook - from, at - from);
            let ink = if view.joint == Some(which) { theme::GREEN } else { ink };
            let along = at - hook;
            let long = along.length();
            match j.hold {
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
                let wood = Color32::from_rgb(0xC9, 0xA9, 0x7C);
                let large = if which < self.setup.joints.len() { 14.0 } else { 2.0 };
                let half = [V3::X * (large * size), V3::Y * size, V3::Z * (5.0 * size)];
                super::look::cube(p, hook + V3::Y * size, half, wood, view.camera.back());
            }
        }
    }
}
