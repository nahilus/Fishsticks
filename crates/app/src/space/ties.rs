//! Everything that a string, a spring, a rod or a hinge is, to see and to change. And how
//! they keep hold when what they hold is changed.

use super::SpaceLab;
use super::joints::{SNAPS, rigid};
use super::number::{ANGLE, FORCE, Family, LENGTH, Number, STIFFNESS};
use super::properties::{What, leaning, soft, way_of};
use crate::icons::{self, Icon};
use crate::lab::Edit;
use eframe::egui::{self, RichText, Ui};
use fs_core::V3;
use fs_core::math::TAU;
use fs_space::{Hold, Joint};

/// What is stiffer than this would tremble quicker than the steps can follow without
/// falling behind: radians in a second of watching.
const QUICKEST: f64 = 1e3 * TAU;

/// A property of what holds two things.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Of {
    Length,
    Stiff,
    /// The pull at which it breaks.
    Most,
    /// Where the pin of a hinge points, and by how much that is upwards.
    Towards,
    Upwards,
    /// Where it holds the first thing, from its middle.
    Arm(usize),
    /// Where it holds the second, from its middle or from the ground.
    Hook(usize),
}

pub(super) fn tie_name(j: &Joint) -> Option<&'static str> {
    Some(match (j.hold, j.broken) {
        (Hold::String { .. }, false) => "String",
        (Hold::String { .. }, true) => "Broken string",
        (Hold::Spring { .. }, false) => "Spring",
        (Hold::Spring { .. }, true) => "Broken spring",
        (Hold::Rod { .. }, false) => "Rod",
        (Hold::Rod { .. }, true) => "Broken rod",
        (Hold::Hinge { .. }, false) => "Hinge",
        (Hold::Hinge { .. }, true) => "Broken hinge",
        (Hold::Wheels { .. } | Hold::Rest { .. }, _) => return None,
    })
}

fn length_of(hold: &mut Hold) -> Option<&mut f64> {
    match hold {
        Hold::String { length, .. } | Hold::Spring { length, .. } | Hold::Rod { length, .. } => Some(length),
        _ => None,
    }
}

impl SpaceLab {
    /// From the hook of each to the end of its arm.
    pub(super) fn gaps(&self) -> Vec<V3> {
        self.world.joints().iter().map(|j| self.gap(j)).collect()
    }

    fn gap(&self, j: &Joint) -> V3 {
        self.world.place(j.a).at - (self.world.place(j.b).at + j.hook) + j.arm
    }

    /// What was turned or has another size goes to where the first rod or hinge that
    /// holds it still fits. Something much larger than the other stays.
    pub(super) fn back_on_its_pin(&mut self, i: usize, gaps: &[V3]) {
        let size = |k: usize| self.world.body(k).radius;
        let joints = self.world.joints();
        let mine = |j: &Joint| rigid(j) && (j.a == i || j.b == i && size(i) < 5.0 * size(j.a));
        let Some(k) = joints.iter().position(mine) else { return };
        let off = self.gap(&joints[k]) - gaps[k];
        let step = if joints[k].a == i { -off } else { off };
        self.alter(|all| all[i].iter_mut().for_each(|b| b.at += step));
    }

    /// A hand that moved something does not tear it off: a rod gets as long as it has
    /// to be, and so does a string that would be too short. A pin stays where it was in
    /// the second thing.
    pub(super) fn hold_on(&mut self, before: &[V3]) {
        let mut joints = self.world.joints();
        let little = 1e-9 * self.pace().reach;
        let mut changed = false;
        for (j, was) in joints.iter_mut().zip(before).filter(|x| !x.0.broken) {
            let gap = self.gap(j);
            let longer = gap.length() - was.length();
            match &mut j.hold {
                Hold::Rod { length, .. } if longer.abs() > little => {
                    *length = (*length + longer).max(1e-3);
                }
                Hold::String { length, .. } if longer > little && gap.length() > *length => {
                    *length = gap.length() - (was.length() - *length).max(0.0);
                }
                Hold::Hinge { .. } if (gap - *was).length() > little => j.arm -= gap - *was,
                _ => continue,
            }
            changed = true;
        }
        if changed {
            self.alter_all(|_, all| *all = joints);
        }
    }

    pub(super) fn of_tie(&self, k: usize) -> Vec<Of> {
        let j = self.world.joints()[k];
        let mut out = vec![];
        if length_of(&mut { j.hold }).is_some() {
            out.push(Of::Length);
        }
        out.push(Of::Stiff);
        if j.most.is_finite() {
            out.push(Of::Most);
        }
        if matches!(j.hold, Hold::Hinge { .. }) && j.axes[0] != V3::ZERO {
            out.extend([Of::Towards, Of::Upwards]);
        }
        out.extend([0, 1, 2].map(Of::Arm));
        out.extend([0, 1, 2].map(Of::Hook));
        out
    }

    pub(super) fn get_tie(&self, k: usize, of: Of) -> f64 {
        let j = self.world.joints()[k];
        let seen = |x: f64| if x.abs() < 1e-9 * self.pace().reach { 0.0 } else { x };
        match of {
            Of::Length => length_of(&mut { j.hold }).map_or(0.0, |l| *l),
            Of::Stiff => j.hold.stiff(),
            Of::Most => j.most,
            Of::Towards => leaning(j.axes[0])[1],
            Of::Upwards => 90.0 - leaning(j.axes[0])[0],
            Of::Arm(axis) => seen(j.arm[axis]),
            Of::Hook(axis) => seen((j.hook - self.foot_of(j.b))[axis]),
        }
    }

    fn foot_of(&self, i: usize) -> V3 {
        if self.is_ground(i) { self.foot() } else { V3::ZERO }
    }

    pub(super) fn limits_of_tie(&self, k: usize, of: Of) -> [f64; 2] {
        let j = self.world.joints()[k];
        match of {
            Of::Length => [1e-3, 1e15],
            Of::Stiff if matches!(j.hold, Hold::Spring { .. }) => [1e-9, self.stiffest(&j)],
            // It is never softer than what hardly gets longer under what it carries now.
            Of::Stiff => {
                let size = length_of(&mut { j.hold }).map_or(self.world.body(j.a).reach(), |l| *l);
                let least = (20.0 * self.world.loads()[k] / size).max(1e-9);
                [least.min(j.hold.stiff()), self.stiffest(&j)]
            }
            Of::Most => [1e-3, 1e30],
            Of::Towards => [-360.0, 360.0],
            Of::Upwards => [-90.0, 90.0],
            Of::Arm(axis) => {
                let far = self.world.body(j.a).reach().max(j.arm[axis].abs());
                [-far, far]
            }
            Of::Hook(_) => [-1e15, 1e15],
        }
    }

    fn stiffest(&self, j: &Joint) -> f64 {
        let (a, b) = (self.world.body(j.a).mass, self.world.body(j.b).mass);
        let quick = QUICKEST / self.pace().speed;
        (a * b / (a + b) * quick * quick).max(j.hold.stiff())
    }

    pub(super) fn set_tie(&mut self, k: usize, of: Of, to: f64) {
        let [least, most] = self.limits_of_tie(k, of);
        let to = to.clamp(least, most);
        let mut new = self.world.joints()[k];
        match of {
            Of::Length => {
                if let Some(length) = length_of(&mut new.hold) {
                    *length = to;
                }
                return self.stretch_to(k, new.hold);
            }
            Of::Stiff => {
                match &mut new.hold {
                    Hold::String { stiff, .. } | Hold::Spring { stiff, .. } => *stiff = to,
                    Hold::Rod { stiff, .. } | Hold::Hinge { stiff } => *stiff = to,
                    Hold::Wheels { .. } | Hold::Rest { .. } => {}
                }
                return self.stretch_to(k, new.hold);
            }
            Of::Most => new.most = to,
            Of::Towards | Of::Upwards => {
                let [mut lean, mut round] = leaning(new.axes[0]);
                if of == Of::Towards {
                    round = to
                } else {
                    lean = 90.0 - to
                }
                new.axes = [way_of([lean, round]) * new.axes[0].length(); 2];
            }
            Of::Arm(axis) => {
                let step = to - new.arm[axis];
                new.arm[axis] = to;
                if matches!(new.hold, Hold::Hinge { .. }) {
                    new.hook[axis] += step;
                }
            }
            Of::Hook(axis) => {
                let step = to + self.foot_of(new.b)[axis] - new.hook[axis];
                new.hook[axis] += step;
                if matches!(new.hold, Hold::Hinge { .. }) {
                    new.arm[axis] += step;
                }
            }
        }
        self.put_tie(k, new);
    }

    /// Where its ends are now, a rod or a string is as long as it has to be.
    fn put_tie(&mut self, k: usize, new: Joint) {
        let before = self.gaps();
        self.alter_all(|_, joints| joints[k] = new);
        self.hold_on(&before);
    }

    /// Let it hold other things, where they are now.
    pub(super) fn tie_to(&mut self, k: usize, a: usize, b: usize) {
        let mut new = self.world.joints()[k];
        let place = |i: usize| self.world.place(i).at;
        if matches!(new.hold, Hold::Hinge { .. }) {
            // The pin stays where it is.
            let pin = place(new.b) + new.hook;
            (new.arm, new.hook) = (pin - place(a), pin - place(b));
        } else {
            if a != new.a {
                new.arm = V3::ZERO;
            }
            if b != new.b {
                let (to, far) = (place(a) - place(b), self.world.body(b).radius);
                let large = far > 5.0 * self.world.body(a).radius;
                new.hook = if large { to.normalize_or(V3::Y) * far } else { V3::ZERO };
            }
        }
        (new.a, new.b) = (a, b);
        self.fit(&mut new);
        self.alter_all(|_, joints| joints[k] = new);
    }

    /// As long as from one end to the other, or with its pin where that is in `b`.
    fn fit(&self, j: &mut Joint) {
        let gap = self.gap(j);
        if let Some(length) = length_of(&mut j.hold) {
            *length = gap.length().max(1e-3);
        } else {
            (j.arm, j.axes[1]) = (j.arm - gap, j.axes[0]);
        }
    }

    pub(super) fn mend(&mut self, k: usize) {
        let mut new = self.world.joints()[k];
        new.broken = false;
        self.fit(&mut new);
        self.alter_all(|_, joints| joints[k] = new);
    }

    pub(super) fn let_break(&mut self, k: usize, can: bool) {
        let j = self.world.joints()[k];
        let now = self.world.loads()[k];
        let size = length_of(&mut { j.hold }).map_or(self.world.body(j.a).reach(), |l| *l);
        let most = if can { (SNAPS * j.hold.stiff() * size).max(10.0 * now) } else { f64::INFINITY };
        self.alter_all(|_, joints| joints[k].most = most);
    }

    /// Another length or stiffness. What hangs on it goes along, so that it is pulled
    /// as much as before, or a rod would burst. A spring just pulls with what it has.
    fn stretch_to(&mut self, which: usize, mut new: Hold) {
        let j = self.world.joints()[which];
        let gap = self.gap(&j);
        let (old, mut now) = (j.hold, gap.length());
        let way = if now > 0.0 { gap / now } else { -V3::Y };
        let length = |mut hold: Hold| length_of(&mut hold).map_or(0.0, |l| *l);
        let softer = old.stiff() / new.stiff();
        let slack = matches!(old, Hold::String { .. }) && now < length(old);
        let after = match old {
            _ if j.broken => now,
            Hold::Spring { .. } | Hold::Wheels { .. } => now,
            _ if slack => now.min(length(new)),
            _ => length(new) + (now - length(old)) * softer,
        };
        let step = way * (after - now);
        let joints = self.world.joints();
        let links: Vec<&Joint> = joints.iter().filter(|j| rigid(j)).collect();
        let mut along = self.reached(&links, j.a, Some(j.b));
        if along.iter().any(|&i| self.is_ground(i)) {
            along = vec![j.a];
        }
        let lies = self.world.lies();
        let moved: Vec<_> = along.iter().map(|&i| (i, self.world.place(i).at + step, lies[i])).collect();
        if after != now && !self.world.fits(&moved) {
            // Something is in the way.
            let Some(length) = length_of(&mut new) else { return };
            *length = length_of(&mut { old }).map_or(*length, |l| *l);
            if after > now || slack {
                return;
            }
            now = after;
        }
        let before = self.gaps();
        self.alter_all(|all, joints| {
            joints[which].hold = new;
            for i in along.into_iter().filter(|_| after != now) {
                all[i].iter_mut().for_each(|b| b.at += step);
            }
        });
        // Others that hold it too.
        let mut before = before;
        before[which] = self.gap(&self.world.joints()[which]);
        self.hold_on(&before);
    }

    fn number(&self, k: usize, of: Of) -> Number<'static> {
        let now = self.get_tie(k, of);
        let a = self.world.joints()[k].a;
        let (name, hint, family, pace): (_, _, &'static Family, f64) = match of {
            Of::Length => ("Length", "While nothing pulls on it", &LENGTH, 0.01 * now),
            Of::Stiff => ("Stiffness", "Newtons for each metre of stretch", &STIFFNESS, 0.01 * now),
            Of::Most => ("Breaks at", "The pull or push that is too much for it", &FORCE, 0.01 * now),
            Of::Towards => ("Points towards", "0° is to the right, 90° to the back", &ANGLE, 0.5),
            Of::Upwards => ("Upwards by", "0° is level", &ANGLE, 0.5),
            Of::Arm(axis) | Of::Hook(axis) => {
                let (name, hint, family) = What::At(axis).says();
                let pace = self.pace_of(a, What::At(0), 0.0);
                (name, hint, family, pace)
            }
        };
        Number { name, hint, family, limits: self.limits_of_tie(k, of), pace, told: false }
    }

    fn row(&mut self, ui: &mut Ui, k: usize, of: Of) -> Edit {
        let Some((to, edit)) = self.number(k, of).row(ui, self.get_tie(k, of)) else { return Edit::None };
        self.set_tie(k, of, to);
        edit
    }

    /// In the bar below: what changes most often.
    pub(super) fn joint_controls(&mut self, ui: &mut Ui, k: usize) -> Edit {
        let j = self.world.joints()[k];
        let Some(name) = tie_name(&j) else { return Edit::None };
        ui.separator();
        ui.strong(name);
        let of = match j.hold {
            Hold::Hinge { .. } => Of::Most,
            _ => Of::Length,
        };
        if !j.broken && self.of_tie(k).contains(&of) {
            let field = self.number(k, of);
            let hint = if of == Of::Length { "Length" } else { "Pull at which it breaks" };
            let field = Number { hint, ..field };
            let now = self.get_tie(k, of);
            if let Some((to, edit)) = ui.push_id(("tie", k), |ui| field.field(ui, now)).inner {
                self.set_tie(k, of, to);
                return edit;
            }
        }
        if icons::button(ui, Icon::Details, "All that it is, to change").clicked() {
            self.view.borrow_mut().details = true;
        }
        if icons::button(ui, Icon::Bin, "Remove (Delete)").clicked() {
            return self.remove_picked();
        }
        Edit::None
    }

    pub(super) fn show_tie(&mut self, ui: &mut Ui, k: usize) -> Edit {
        let edit = self.head(ui, false, true);
        if edit != Edit::None || self.view.borrow().joint != Some(k) {
            return edit;
        }
        let j = self.world.joints()[k];
        let Some(name) = tie_name(&j) else { return Edit::None };
        ui.heading(name);
        if j.broken && ui.button("Mend it").on_hover_text("It holds them where they are now").clicked() {
            self.mend(k);
            return Edit::New;
        }
        let mut edit = Edit::None;
        let all = self.of_tie(k);
        let mut rows = |lab: &mut Self, ui: &mut Ui, want: &dyn Fn(Of) -> bool| {
            for &of in all.iter().filter(|&&of| want(of)) {
                if edit == Edit::None {
                    edit = lab.row(ui, k, of);
                }
            }
        };
        rows(self, ui, &|of| matches!(of, Of::Length | Of::Stiff));
        let mut can = j.most.is_finite();
        let asked = ui.checkbox(&mut can, "Can break").changed();
        rows(self, ui, &|of| of == Of::Most);
        if !j.broken {
            soft(ui, &format!("Now it holds with {}.", FORCE.show(self.world.loads()[k])));
        }
        let title = |ui: &mut Ui, text: &str| {
            ui.add_space(4.0);
            ui.add(egui::Label::new(RichText::new(text).strong()).wrap());
        };
        if all.contains(&Of::Towards) {
            title(ui, "Its pin, about which they turn");
            rows(self, ui, &|of| matches!(of, Of::Towards | Of::Upwards));
        }
        title(ui, "What it holds");
        let ends = self.choose_ends(ui, &j);
        for (first, i) in [(true, j.a), (false, j.b)] {
            title(ui, &format!("Where it holds {}", self.end(i)));
            soft(ui, if self.is_ground(i) { "From the ground" } else { "From its middle" });
            ui.push_id(first, |ui| {
                rows(self, ui, &|of| {
                    if first { matches!(of, Of::Arm(_)) } else { matches!(of, Of::Hook(_)) }
                });
            });
        }
        if edit != Edit::None {
            return edit;
        }
        if asked {
            self.let_break(k, can);
            return Edit::New;
        }
        if let Some([a, b]) = ends {
            self.tie_to(k, a, b);
            return Edit::New;
        }
        edit
    }

    fn choose_ends(&self, ui: &mut Ui, j: &Joint) -> Option<[usize; 2]> {
        let ids: Vec<usize> = self.world.ids().collect();
        let mut out = None;
        for first in [true, false] {
            let (here, other) = if first { (j.a, j.b) } else { (j.b, j.a) };
            ui.horizontal(|ui| {
                ui.label(if first { "From" } else { "To" });
                let pick = egui::ComboBox::from_id_salt(first).width(150.0).truncate();
                pick.selected_text(self.end(here)).show_ui(ui, |ui| {
                    for &i in ids.iter().filter(|&&i| i != other && !(first && self.is_ground(i))) {
                        if ui.selectable_label(i == here, self.end(i)).clicked() && i != here {
                            out = Some(if first { [i, j.b] } else { [j.a, i] });
                        }
                    }
                });
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::{setups, tests::open};
    use super::*;
    use crate::lab::Lab;
    use fs_laws::State;

    fn whole(lab: &SpaceLab, about: &str) {
        let bad: Vec<_> = lab.laws(1e-3).into_iter().filter(|v| v.state() == State::Broken).collect();
        assert!(bad.is_empty(), "{about}: {bad:?}");
    }

    #[test]
    fn all_that_a_rod_or_a_hinge_is_can_be_changed_while_it_holds() {
        for build in [setups::measure, setups::swing] {
            for k in 0..open(build).world.joints().len() {
                for of in open(build).of_tie(k) {
                    for end in 0..3 {
                        let mut lab = open(build);
                        (0..5).for_each(|_| lab.step());
                        let (now, limits) = (lab.get_tie(k, of), lab.limits_of_tie(k, of));
                        let to = match (of, end) {
                            (Of::Arm(_), 0 | 1) => 0.5 * limits[end],
                            (Of::Hook(_), 0 | 1) | (Of::Length, 1) => now + [-0.3, 0.3][end],
                            (_, 0 | 1) => limits[end],
                            (Of::Towards | Of::Upwards, _) => 40.0,
                            (Of::Arm(_) | Of::Hook(_), _) => now - 0.01,
                            _ => 0.9 * now,
                        };
                        lab.set_tie(k, of, to);
                        let after = lab.get_tie(k, of);
                        let about = format!("{k} {of:?} = {to}");
                        // A whole turn leaves it where it is.
                        let off = if of == Of::Towards { (after - to) % 360.0 } else { after - to };
                        assert!(off.abs() < 1e-6 * to.abs().max(1.0), "{about}: {after}");
                        (0..40).for_each(|_| lab.step());
                        whole(&lab, &about);
                        // Only one that may hardly be pulled breaks. And a string that got
                        // slack may, when what falls is caught by it.
                        let j = lab.world.joints()[k];
                        let caught = matches!((j.hold, of), (Hold::String { .. }, Of::Arm(_) | Of::Hook(_)));
                        let breaks = of == Of::Most && end == 0;
                        assert!(j.broken == breaks || caught, "{about}");
                    }
                }
            }
        }
    }

    #[test]
    fn what_hangs_on_a_rod_or_a_hinge_keeps_hanging_when_it_is_changed() {
        let changes = [
            (1, What::Radius, 0.1),
            (1, What::Mass, 3.0),
            (1, What::At(0), 0.1),
            (2, What::Side(1), 0.6),
            (2, What::Side(1), 1.6),
            (2, What::Side(0), 0.2),
            (2, What::Lies(0), 30.0),
            (2, What::Lies(1), 40.0),
            (2, What::Lies(2), 50.0),
            (2, What::At(0), 0.1),
            (0, What::Radius, 7e6),
        ];
        for (i, what, to) in changes {
            let mut lab = open(setups::measure);
            let pin = |lab: &SpaceLab| lab.world.joints()[1].hook - lab.foot();
            let before = pin(&lab);
            lab.set(i, what, to);
            let gap = lab.gaps()[1].length();
            assert!(gap < 1e-3 && pin(&lab).distance(before) < 1e-6, "{what:?} = {to}: {gap}");
            let j = lab.world.joints()[1];
            // It still hangs by its end.
            let end = lab.get(2, What::Side(1)) / 2.0;
            assert!((j.arm.length() - end).abs() < 1e-3, "{what:?} = {to}: {}", j.arm);
            (0..60).for_each(|_| lab.step());
            whole(&lab, &format!("{what:?} = {to}"));
            assert!(lab.world.joints().iter().all(|j| !j.broken), "{what:?} = {to}");
        }
    }

    #[test]
    fn it_can_hold_others_be_mended_and_never_break() {
        for k in 0..2 {
            let mut lab = open(setups::measure);
            lab.set_tie(k, Of::Most, 1e-3);
            (0..30).for_each(|_| lab.step());
            assert!(lab.world.joints()[k].broken);
            lab.let_break(k, false);
            lab.mend(k);
            (0..30).for_each(|_| lab.step());
            let j = lab.world.joints()[k];
            assert!(!j.broken && j.most == f64::INFINITY && tie_name(&j).is_some());
            whole(&lab, "mended");
            lab.let_break(k, true);
            assert!(lab.world.joints()[k].most > lab.world.loads()[k]);
            // The ball and the bar hold each other.
            let j = lab.world.joints()[k];
            lab.tie_to(k, j.a, 3 - j.a);
            let j = lab.world.joints()[k];
            assert_eq!((j.b, lab.world.loads()[k] < 1.0), (3 - j.a, true));
            (0..30).for_each(|_| lab.step());
            whole(&lab, "tied to the other");
        }
    }
}
