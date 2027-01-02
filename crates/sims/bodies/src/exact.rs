//! The private values that a saved scene needs to continue with the same bits.
//! They are relative to the solver frame, so they are not measurements and must
//! never be shown as such.

use crate::world::{Node, NodeKind, World};
use fs_core::{Id, V3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exact {
    /// As stored: relative to the parent, or a marker's place in its body's axes.
    pub offset: V3,
    /// Of a free marker, and otherwise zero.
    pub velocity: V3,
    pub momentum: V3,
    pub spin: f64,
    pub angle: f64,
    pub heat: f64,
    pub proper: f64,
}

impl World {
    pub fn exact(&self, id: Id) -> Exact {
        let node = self.node(id);
        let mut out = Exact {
            offset: node.offset,
            velocity: V3::ZERO,
            momentum: V3::ZERO,
            spin: 0.0,
            angle: 0.0,
            heat: 0.0,
            proper: 0.0,
        };
        match node.kind {
            NodeKind::Body(i) => {
                let b = &self.bodies[i];
                out.momentum = b.p;
                (out.spin, out.angle, out.heat, out.proper) = (b.spin, b.angle, b.heat, b.proper);
            }
            NodeKind::Marker { local } => out.offset = local,
            NodeKind::Free { velocity } => out.velocity = velocity,
            NodeKind::Gone => {}
        }
        out
    }

    pub fn set_exact(&mut self, id: Id, exact: Exact) {
        let node = self.node_mut(id);
        match &mut node.kind {
            NodeKind::Marker { local } => *local = exact.offset,
            NodeKind::Free { velocity } => (*velocity, node.offset) = (exact.velocity, exact.offset),
            NodeKind::Gone => {}
            NodeKind::Body(i) => {
                let i = *i;
                node.offset = exact.offset;
                let b = &mut self.bodies[i];
                b.p = exact.momentum;
                (b.spin, b.angle, b.heat, b.proper) = (exact.spin, exact.angle, exact.heat, exact.proper);
            }
        }
    }

    pub fn set_step_number(&mut self, step: u64) {
        self.step = step;
    }

    /// An empty place, as removing something leaves, so that what comes later
    /// keeps its number.
    pub fn add_gone(&mut self) -> Id {
        self.insert(Node::gone())
    }
}

impl Node {
    pub(crate) fn gone() -> Self {
        Self { name: String::new(), parent: None, offset: V3::ZERO, kind: NodeKind::Gone }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NewBody, Solid};
    use fs_core::{Spacetime, v3};

    #[test]
    fn copying_the_exact_values_copies_every_bit() {
        let build = |omega: f64| {
            let mut w = World::new(Spacetime::Galilean, 0.1);
            let disc = NewBody::new("disc", 3.0, Solid::Disk { radius: 0.7 }).omega(omega);
            let disc = w.add(disc, World::START, v3(0.1, 0.2, 0.0), v3(omega / 3.0, 0.0, 0.0));
            w.add_marker("rim", disc, v3(omega, 0.0, 0.0));
            let extra = w.add_free("extra", disc, V3::ZERO, v3(1.0, omega, 0.0));
            w.add_free("last", World::START, V3::X, V3::ZERO);
            (w, extra)
        };
        let (mut a, extra) = build(0.3);
        a.run(7);
        let (mut b, _) = build(5.0);
        for w in [&mut a, &mut b] {
            w.remove(extra);
        }
        for id in a.anchors() {
            b.set_exact(id, a.exact(id));
        }
        b.set_step_number(7);
        assert_eq!(a.digest(), b.digest());
    }
}
