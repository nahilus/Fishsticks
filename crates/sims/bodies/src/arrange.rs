//! Moving, turning and resizing things by hand, so that solid things end up
//! beside each other and joints stay whole. Each change is made completely or
//! not at all. See docs/app/scene-editing.md.

use crate::force::Force;
use crate::solid::Solid;
use crate::touch::parting;
use crate::world::{NodeKind, World};
use fs_core::math::{atan2, turn};
use fs_core::{Id, V3, v3};

const ROUNDS: usize = 300;
/// Something this many times larger is ground, and does not come along.
const GROUND: f64 = 1e3;

impl World {
    /// Bodies that rods and pins join to `id`, itself first, and whether any of
    /// them is also joined to something that stays where it is.
    pub fn joined(&self, id: Id) -> (Vec<Id>, bool) {
        let (mut all, mut fixed) = (vec![id], false);
        let mut next = 0;
        while let Some(&one) = all.get(next) {
            next += 1;
            for (mine, other) in self.joints_of(one) {
                match self
                    .owner(other)
                    .filter(|&o| self.solid(o).reach() < GROUND * self.solid(mine.1).reach())
                {
                    Some(o) if !all.contains(&o) => all.push(o),
                    Some(_) => {}
                    None => fixed = true,
                }
            }
        }
        (all, fixed)
    }

    /// The joints of a body: its own end with its owner, and the other end.
    fn joints_of(&self, id: Id) -> Vec<((Id, Id), Id)> {
        let ends = |f: &Force| match *f {
            Force::Rod { a, b, .. } | Force::Pivot { a, b } => Some((a, b)),
            _ => None,
        };
        let mine = |(a, b)| match (self.owner(a) == Some(id), self.owner(b) == Some(id)) {
            (true, false) => Some(((a, id), b)),
            (false, true) => Some(((b, id), a)),
            _ => None,
        };
        self.forces.iter().filter_map(ends).filter_map(mine).collect()
    }

    /// Move a body by hand. `grab` is where it is held, from its centre. What it
    /// is joined to comes along, or holds it back like a pendulum.
    pub fn carry(&mut self, id: Id, grab: V3, shift: V3) -> bool {
        self.attempt(|w| {
            let (all, fixed) = w.joined(id);
            if !fixed {
                w.shift(&all, shift);
                return w.part(&all);
            }
            let pin = w.joints_of(id).into_iter().find(|&(_, other)| {
                !all.iter().any(|&i| w.owner(other) == Some(i)) && w.is_pinned(id, other)
            });
            if let Some(((mine, _), _)) = pin {
                let from = grab - crate::force::arm(w, mine);
                let to = from + shift;
                let by = atan2(to.y, to.x) - atan2(from.y, from.x);
                w.spin_in_place(id, by);
            } else {
                w.shift(&[id], shift);
            }
            w.rejoin(&all) && w.clear(&all)
        })
    }

    /// Give a body a velocity relative to `anchor` by hand. What it is joined to
    /// moves off with it, or lets it move only as the joint allows.
    pub fn throw(&mut self, id: Id, anchor: Id, velocity: V3) {
        let (all, fixed) = self.joined(id);
        if fixed {
            self.set_velocity(id, anchor, velocity);
            self.settle_joints();
            // The hand gave this, so it is not entered as work of the joints.
            self.record = Default::default();
            return;
        }
        let gain = velocity - self.velocity(id).by(anchor).value;
        let new: Vec<V3> = all.iter().map(|&i| self.velocity(i).by(anchor).value + gain).collect();
        for (&i, v) in all.iter().zip(new) {
            self.set_velocity(i, anchor, if i == id { velocity } else { v });
        }
    }

    /// Turn a body by hand, with everything that is joined to it.
    pub fn twist(&mut self, id: Id, by: f64) -> bool {
        self.attempt(|w| {
            let (all, fixed) = w.joined(id);
            if fixed {
                w.spin_in_place(id, by);
                return w.rejoin(&all) && w.clear(&all);
            }
            w.replace(&all, |w, i| {
                let around = w.separation(i, id);
                turn(around, by) - around
            });
            all.iter().for_each(|&i| w.spin_in_place(i, by));
            w.part(&all)
        })
    }

    /// Give a body a new shape, `scale` times the old one along its own axes,
    /// and move its centre. Points marked on it keep their place on the shape.
    pub fn resize(&mut self, id: Id, solid: Solid, scale: V3, shift: V3) -> bool {
        self.attempt(|w| {
            let mass = w.mass(id);
            w.reshape(id, mass, solid);
            for n in w.nodes.iter_mut().filter(|n| n.parent == Some(id)) {
                if let NodeKind::Marker { local } = &mut n.kind {
                    *local = v3(local.x * scale.x, local.y * scale.y, 0.0);
                }
            }
            w.shift(&[id], shift);
            let (all, fixed) = w.joined(id);
            if all.len() > 1 || fixed { w.rejoin(&all) && w.clear(&all) } else { w.part(&all) }
        })
    }

    /// Move a new body to the nearest free place, upwards if it can.
    pub fn make_room(&mut self, id: Id) -> bool {
        if self.attempt(|w| w.part(&[id])) {
            return true;
        }
        let step = 0.25 * self.solid(id).reach();
        let ways = [2, 1, 3, 0, 4, 5, 7, 6].map(|k| turn(V3::X, f64::from(k) * fs_core::math::PI / 4.0));
        (1..=80).any(|k| {
            ways.iter().any(|&way| {
                self.attempt(|w| {
                    w.shift(&[id], way * (step * f64::from(k)));
                    w.clear(&[id])
                })
            })
        })
    }

    /// Whether any solid thing overlaps another.
    pub fn overlaps(&self) -> bool {
        let all: Vec<Id> = self.body_ids().collect();
        all.iter().any(|&i| !self.clear(&[i]))
    }

    fn attempt(&mut self, change: impl FnOnce(&mut World) -> bool) -> bool {
        let mut trial = self.clone();
        let done = change(&mut trial);
        if done {
            *self = trial;
        }
        done
    }

    fn is_pinned(&self, id: Id, other: Id) -> bool {
        self.forces.iter().any(|f| match *f {
            Force::Pivot { a, b } => {
                (a == other && self.owner(b) == Some(id)) || (b == other && self.owner(a) == Some(id))
            }
            _ => false,
        })
    }

    fn spin_in_place(&mut self, id: Id, by: f64) {
        if let Some(i) = self.body_index(id) {
            self.bodies[i].angle += by;
        }
    }

    fn shift(&mut self, all: &[Id], by: V3) {
        self.replace(all, |_, _| by);
    }

    /// Move each body by its own amount. One may be placed relative to another,
    /// so those nearest the root of the tree go first.
    fn replace(&mut self, all: &[Id], by: impl Fn(&World, Id) -> V3) {
        let mut order = all.to_vec();
        order.sort_by_key(|&i| self.depth(i));
        let Some(root) = self.parent(order[0]) else { return };
        let to: Vec<V3> = order.iter().map(|&i| self.separation(i, root) + by(self, i)).collect();
        for (i, to) in order.into_iter().zip(to) {
            let off = to - self.separation(i, root);
            self.node_mut(i).offset += off;
        }
    }

    /// Slide bodies back until rods and pins fit, those nearest the first one
    /// first. Each looks only at what has its place already.
    fn rejoin(&mut self, all: &[Id]) -> bool {
        for (n, &id) in all.iter().enumerate() {
            let waits = |o: Option<Id>| o.is_some_and(|o| all[n..].contains(&o));
            let mut fits = false;
            for _ in 0..ROUNDS {
                let mut worst = 0.0f64;
                for k in 0..self.forces.len() {
                    let (a, b, length) = match self.forces[k] {
                        Force::Rod { a, b, length } => (a, b, length),
                        Force::Pivot { a, b } => (a, b, 0.0),
                        _ => continue,
                    };
                    let (oa, ob) = (self.owner(a), self.owner(b));
                    let sign = match (oa == Some(id), ob == Some(id)) {
                        (true, false) if !waits(ob) => 1.0,
                        (false, true) if !waits(oa) => -1.0,
                        _ => continue,
                    };
                    let sep = self.separation(a, b);
                    let miss = sep.try_normalize().unwrap_or(-V3::Y) * length - sep;
                    let size = length + self.solid(id).reach();
                    worst = worst.max(miss.length() / size.max(f64::MIN_POSITIVE));
                    self.shift(&[id], miss * sign);
                }
                if worst < 1e-13 {
                    fits = true;
                    break;
                }
            }
            if !fits {
                return false;
            }
        }
        true
    }

    /// The deepest overlap of these bodies with any others: the way out.
    fn way_out(&self, all: &[Id]) -> Option<V3> {
        let mine: Vec<usize> = all.iter().filter_map(|&i| self.body_index(i)).collect();
        let mut worst: Option<(f64, V3)> = None;
        let mut offer = |gap: f64, slop: f64, out: V3| {
            if gap < -slop && worst.is_none_or(|w| gap < w.0) {
                worst = Some((gap, out * (slop - gap)));
            }
        };
        for features in self.features(0.0, &vec![(V3::ZERO, 0.0); self.bodies.len()]) {
            let Some((gap, f)) = parting(&features) else { continue };
            let other = if let crate::force::End::Body(b) = f.b { mine.contains(&b) } else { false };
            match (mine.contains(&f.a), other) {
                (true, false) => offer(gap, f.slop, f.normal()),
                (false, true) => offer(gap, f.slop, -f.normal()),
                _ => {}
            }
        }
        if self.forces.iter().any(|f| matches!(f, Force::Collisions { .. })) {
            let radius = |i: usize| self.bodies[i].solid.round().unwrap_or(0.0);
            for &a in &mine {
                for b in (0..self.bodies.len()).filter(|b| !mine.contains(b)) {
                    let s = self.separation(self.bodies[a].id, self.bodies[b].id);
                    let reach = radius(a) + radius(b);
                    offer(s.length() - reach, 1e-9 * reach, s.try_normalize().unwrap_or(V3::Y));
                }
            }
        }
        worst.map(|w| w.1)
    }

    fn clear(&self, all: &[Id]) -> bool {
        self.way_out(all).is_none()
    }

    /// Push bodies out of whatever they overlap, the shortest way.
    fn part(&mut self, all: &[Id]) -> bool {
        for _ in 0..ROUNDS {
            match self.way_out(all) {
                Some(out) => self.shift(all, out),
                None => return true,
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NewBody, Surface};
    use fs_core::Spacetime;

    fn ground() -> (World, Id) {
        let mut w = World::new(Spacetime::Galilean, 1e-3);
        let (_, ground) = w.add_earth();
        let surface = Surface { bounce: 0.3, stick: 0.6, slide: 0.5 };
        w.add_force(Force::Contact { between: None, surface });
        w.add_force(Force::Floor { anchor: ground, normal: V3::Y, surface });
        (w, ground)
    }

    fn block(w: &mut World, name: &str, ground: Id, x: f64, y: f64) -> Id {
        w.add(NewBody::new(name, 1.0, Solid::rectangle(1.0, 1.0)), ground, v3(x, y, 0.0), V3::ZERO)
    }

    #[test]
    fn things_are_put_beside_each_other_and_on_the_ground() {
        let (mut w, ground) = ground();
        block(&mut w, "still", ground, 0.0, 0.5);
        let id = block(&mut w, "moved", ground, 5.0, 3.0);
        assert!(w.carry(id, V3::ZERO, v3(0.0, -4.0, 0.0)));
        assert!((w.separation(id, ground) - v3(5.0, 0.5, 0.0)).length() < 1e-8);
        assert!(w.carry(id, V3::ZERO, v3(-4.2, 0.0, 0.0)));
        assert!((w.separation(id, ground) - v3(1.0, 0.5, 0.0)).length() < 1e-8);
        assert!(!w.overlaps());
        // Growing pushes it away from its neighbour, and up from the ground.
        assert!(w.resize(id, Solid::rectangle(2.0, 2.0), v3(2.0, 2.0, 1.0), V3::ZERO));
        assert!((w.separation(id, ground) - v3(1.5, 1.0, 0.0)).length() < 1e-8);
        // Standing on a corner, it is higher.
        assert!(w.twist(id, fs_core::math::PI / 4.0));
        assert!((w.separation(id, ground).y - 2.0f64.sqrt()).abs() < 1e-8);
    }

    #[test]
    fn a_new_thing_finds_room_in_a_crowd() {
        let (mut w, ground) = ground();
        for i in 0..5 {
            for j in 0..4 {
                block(&mut w, &format!("{i}{j}"), ground, f64::from(i) * 1.02, 0.5 + 1.01 * f64::from(j));
            }
        }
        let id = block(&mut w, "new", ground, 2.1, 1.4);
        assert!(w.overlaps() && w.make_room(id) && !w.overlaps());
    }

    #[test]
    fn a_pendulum_is_pulled_aside_on_its_rod() {
        let (mut w, ground) = ground();
        let hook = w.add_free("hook", ground, v3(0.0, 5.0, 0.0), V3::ZERO);
        let bob = block(&mut w, "bob", ground, 0.0, 3.0);
        w.add_force(Force::Rod { a: bob, b: hook, length: 2.0 });
        assert!(w.carry(bob, V3::ZERO, v3(3.0, 2.0, 0.0)));
        assert!((w.separation(bob, hook) - v3(2.0, 0.0, 0.0)).length() < 1e-9);
    }

    #[test]
    fn a_pinned_beam_turns_and_its_load_comes_along() {
        let (mut w, ground) = ground();
        let hook = w.add_free("hook", ground, v3(0.0, 5.0, 0.0), V3::ZERO);
        let beam = NewBody::new("beam", 1.0, Solid::rectangle(4.0, 0.2));
        let beam = w.add(beam, ground, v3(0.0, 5.0, 0.0), V3::ZERO);
        let end = w.add_marker("end", beam, v3(2.0, 0.0, 0.0));
        let load = block(&mut w, "load", ground, 2.0, 3.5);
        w.add_force(Force::Pivot { a: beam, b: hook });
        w.add_force(Force::Rod { a: load, b: end, length: 1.5 });
        assert!(w.carry(beam, V3::X, V3::Y - V3::X));
        let raised = w.separation(end, hook);
        assert!((raised - v3(0.0, 2.0, 0.0)).length() < 1e-9, "{raised}");
        assert!((w.separation(load, end).length() - 1.5).abs() < 1e-12);
    }

    #[test]
    fn a_throw_goes_only_where_joints_allow() {
        let (mut w, ground) = ground();
        let hook = w.add_free("hook", ground, v3(0.0, 5.0, 0.0), V3::ZERO);
        let bob = block(&mut w, "bob", ground, 0.0, 3.0);
        w.add_force(Force::Rod { a: bob, b: hook, length: 2.0 });
        w.throw(bob, ground, v3(3.0, 2.0, 0.0));
        assert!((w.velocity(bob).by(ground).value - v3(3.0, 0.0, 0.0)).length() < 1e-9);
        let a = block(&mut w, "a", ground, 5.0, 6.0);
        let b = block(&mut w, "b", ground, 7.0, 6.0);
        w.add_force(Force::Rod { a, b, length: 2.0 });
        w.throw(a, ground, v3(3.0, 2.0, 0.0));
        assert!((w.velocity(b).by(ground).value - v3(3.0, 2.0, 0.0)).length() < 1e-9);
    }

    #[test]
    fn a_free_pair_moves_and_turns_as_one() {
        let (mut w, ground) = ground();
        let a = block(&mut w, "a", ground, 0.0, 6.0);
        let b = block(&mut w, "b", a, 2.0, 0.0);
        w.add_force(Force::Rod { a, b, length: 2.0 });
        assert!(w.carry(b, V3::ZERO, V3::Y) && w.twist(a, fs_core::math::PI / 2.0));
        assert!((w.separation(a, ground) - v3(0.0, 7.0, 0.0)).length() < 1e-9);
        assert!((w.separation(b, a) - v3(0.0, 2.0, 0.0)).length() < 1e-9);
    }
}
