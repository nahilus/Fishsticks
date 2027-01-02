//! Forces between bodies, or between a body and something held from outside.
//! Each declares what it is, and the laws in scope follow from that.
//! See docs/engine/interactions.md.

use crate::world::World;
use fs_core::{Approximation, Id, Spacetime, V3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Force {
    /// F = Gm₁m₂/r² between every pair (Eq. 13.1).
    Gravity,
    /// Approximation: a constant field g made by `source`.
    UniformGravity { source: Id, g: V3 },
    /// F = −k(L − L₀) along the line between two anchors (Eq. 7.9).
    Spring { a: Id, b: Id, k: f64, rest: f64 },
    /// Resistance to motion relative to a medium (Eq. 6.2 and 6.7).
    Drag { on: Id, medium: Medium, law: Drag },
    /// Massless rod: whatever force keeps the distance between two anchors.
    Rod { a: Id, b: Id, length: f64 },
    /// Whatever force keeps two anchors at the same place, free to turn.
    Pivot { a: Id, b: Id },
    /// Uniform fields E and B, as measured by `anchor`: dp/dt = q(E + u × B)
    /// (Eq. 28.6).
    Field { anchor: Id, e: V3, b: V3 },
    /// Round bodies collide. `bounce` is separation speed over approach speed
    /// in Galilean spacetime, and the same ratio of momenta in Minkowski.
    Collisions { bounce: f64 },
    /// A flat wall or mirror through `anchor`, facing `normal`, reaching `half`
    /// to each side. If it moves, it moves along or across its own face.
    Wall { anchor: Id, normal: V3, half: f64, bounce: f64 },
    /// Solid bodies cannot pass through each other, and rub where they touch.
    /// Coefficients belong to a pair of surfaces, so a named pair overrides
    /// the rule for all the others. Pairs joined by a pivot do not touch.
    Contact { between: Option<(Id, Id)>, surface: Surface },
    /// Solid ground without end through `anchor`, facing `normal`. On a body it
    /// moves and turns with it. From outside it may move along itself, as a
    /// belt does.
    Floor { anchor: Id, normal: V3, surface: Surface },
}

/// How two surfaces behave together. These are measurements about materials,
/// not laws of nature.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Surface {
    /// Separation speed over approach speed.
    pub bounce: f64,
    /// Coefficient of static friction (Eq. 5.9).
    pub stick: f64,
    /// Coefficient of kinetic friction (Eq. 5.10).
    pub slide: f64,
}

/// The air or water, carried along by `anchor`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Medium {
    pub anchor: Id,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Drag {
    /// R = −bv
    Linear { b: f64 },
    /// R = ½DρAv² against the motion; `k` is ½DρA.
    Quadratic { k: f64 },
}

/// The other end of a force.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum End {
    Body(usize),
    /// Held by an outside agent.
    Outside(Id),
}

/// One force at one instant, acting on body `a` and, reversed, on `b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pair {
    pub cause: usize,
    pub a: usize,
    pub b: End,
    /// Force on `a`.
    pub force: V3,
    /// From b's point of action to a's.
    pub sep: V3,
    /// From each body's centre to where the force acts.
    pub arm_a: V3,
    pub arm_b: V3,
}

impl Force {
    pub fn name(&self) -> &'static str {
        match self {
            Force::Gravity => "Gravity",
            Force::UniformGravity { .. } => "Uniform gravity",
            Force::Spring { .. } => "Spring",
            Force::Drag { .. } => "Drag",
            Force::Rod { .. } => "Rod",
            Force::Pivot { .. } => "Pivot",
            Force::Field { .. } => "Field",
            Force::Collisions { .. } => "Collision",
            Force::Wall { .. } => "Wall",
            Force::Contact { .. } => "Contact",
            Force::Floor { .. } => "Floor",
        }
    }

    /// Whether this force depends on `id` being there.
    pub fn names(&self, id: Id) -> bool {
        match *self {
            Force::Gravity | Force::Collisions { .. } | Force::Contact { between: None, .. } => false,
            Force::Contact { between: Some((a, b)), .. } => a == id || b == id,
            Force::Field { anchor, .. } | Force::Wall { anchor, .. } | Force::Floor { anchor, .. } => {
                anchor == id
            }
            Force::UniformGravity { source, .. } => source == id,
            Force::Spring { a, b, .. } | Force::Rod { a, b, .. } | Force::Pivot { a, b } => {
                a == id || b == id
            }
            Force::Drag { on, medium, .. } => on == id || medium.anchor == id,
        }
    }

    /// Whether it stores energy that depends only on where things are. Uniform
    /// fields do so in Galilean scenes. In Minkowski ones that energy is not
    /// the same share of the whole for each observer, so it counts as work.
    pub fn has_potential(&self, spacetime: Spacetime) -> bool {
        if let Force::Field { .. } = self {
            return spacetime == Spacetime::Galilean;
        }
        matches!(self, Force::Gravity | Force::UniformGravity { .. } | Force::Spring { .. })
    }

    /// Does not single out a direction, so angular momentum is conserved.
    pub fn same_in_every_direction(&self) -> bool {
        !matches!(
            self,
            Force::UniformGravity { .. } | Force::Field { .. } | Force::Wall { .. } | Force::Floor { .. }
        )
    }

    pub fn allowed_in_minkowski(&self) -> bool {
        matches!(self, Force::Field { .. } | Force::Collisions { .. } | Force::Wall { .. })
    }

    pub(crate) fn evaluate(&self, w: &World, cause: usize, out: &mut Vec<Pair>) {
        match *self {
            Force::Gravity => {
                for a in 0..w.bodies.len() {
                    for b in a + 1..w.bodies.len() {
                        let sep = w.separation(w.bodies[a].id, w.bodies[b].id);
                        let force = gravity(w, a, b, sep);
                        let (arm_a, arm_b) = (V3::ZERO, V3::ZERO);
                        out.push(Pair { cause, a, b: End::Body(b), force, sep, arm_a, arm_b });
                    }
                }
            }
            Force::UniformGravity { source, g } => {
                let owner = w.owner_index(source);
                for a in (0..w.bodies.len()).filter(|&a| Some(a) != owner) {
                    let sep = w.separation(w.bodies[a].id, source);
                    // The pull on the source acts at its centre.
                    let (b, arm_b) = (end(w, source), V3::ZERO);
                    let force = g * w.bodies[a].mass;
                    out.push(Pair { cause, a, b, force, sep, arm_a: V3::ZERO, arm_b });
                }
            }
            Force::Spring { a, b, k, rest } => {
                let sep = w.separation(a, b);
                let length = sep.length();
                let force = if length > 0.0 { sep * (-k * (length - rest) / length) } else { V3::ZERO };
                match (w.owner_index(a), w.owner_index(b)) {
                    (Some(i), _) => out.push(Pair {
                        cause,
                        a: i,
                        b: end(w, b),
                        force,
                        sep,
                        arm_a: arm(w, a),
                        arm_b: arm(w, b),
                    }),
                    (None, Some(j)) => out.push(Pair {
                        cause,
                        a: j,
                        b: End::Outside(a),
                        force: -force,
                        sep: -sep,
                        arm_a: arm(w, b),
                        arm_b: V3::ZERO,
                    }),
                    (None, None) => {}
                }
            }
            Force::Field { anchor, e, b } => {
                let (e, _) = w.spacetime.relative_fields(e, b, -w.node_velocity(anchor));
                if e == V3::ZERO {
                    return;
                }
                let zero = V3::ZERO;
                for (a, body) in w.bodies.iter().enumerate().filter(|(_, b)| b.charge != 0.0) {
                    let sep = w.separation(body.id, anchor);
                    let (b, force) = (end(w, anchor), e * body.charge);
                    out.push(Pair { cause, a, b, force, sep, arm_a: zero, arm_b: zero });
                }
            }
            // Collisions happen at their own moment, see impact.rs. Drag is solved exactly over each half step, see drag.rs. Rods and pivots are found
            // from the motion they allow, see joint.rs.
            _ => {}
        }
    }

    /// Change in potential energy as the separation goes from `s0` to `s1`,
    /// where `d` is the change in separation, known more precisely than s1 − s0.
    pub(crate) fn potential_change(&self, w: &World, pair: &Pair, s1: V3, d: V3) -> f64 {
        let s0 = pair.sep;
        let (r0, r1) = (s0.length(), s1.length());
        let dr = if r0 + r1 > 0.0 { d.dot(s0 + s1) / (r0 + r1) } else { 0.0 };
        match *self {
            Force::Gravity => {
                let End::Body(b) = pair.b else { unreachable!() };
                let (ma, mb) = (w.bodies[pair.a].mass, w.bodies[b].mass);
                let gmm = w.constants.g * ma * mb;
                let edge = edge(w, pair.a, b);
                if r0 >= edge && r1 >= edge {
                    return gmm * dr / (r0 * r1);
                }
                let u = |r: f64| {
                    if r >= edge {
                        -gmm / r
                    } else {
                        -gmm * (3.0 * edge * edge - r * r) / (2.0 * edge * edge * edge)
                    }
                };
                u(r1) - u(r0)
            }
            Force::UniformGravity { g, .. } => -w.bodies[pair.a].mass * g.dot(d),
            Force::Field { .. } => -pair.force.dot(d),
            Force::Spring { k, rest, .. } => 0.5 * k * dr * (r0 + r1 - 2.0 * rest),
            _ => 0.0,
        }
    }

    /// Potential energy now. Gravity's is zero at infinite distance.
    pub fn potential(&self, w: &World) -> f64 {
        let mut pairs = vec![];
        self.evaluate(w, 0, &mut pairs);
        pairs
            .iter()
            .map(|p| match *self {
                Force::Gravity => {
                    let End::Body(b) = p.b else { unreachable!() };
                    let gmm = w.constants.g * w.bodies[p.a].mass * w.bodies[b].mass;
                    let (r, edge) = (p.sep.length(), edge(w, p.a, b));
                    if r >= edge {
                        -gmm / r
                    } else {
                        -gmm * (3.0 * edge * edge - r * r) / (2.0 * edge * edge * edge)
                    }
                }
                Force::UniformGravity { g, .. } => -w.bodies[p.a].mass * g.dot(p.sep),
                Force::Field { .. } => -p.force.dot(p.sep),
                Force::Spring { k, rest, .. } => 0.5 * k * square(p.sep.length() - rest),
                _ => 0.0,
            })
            .sum()
    }

    pub fn approximations(&self, w: &World) -> Vec<Approximation> {
        match *self {
            Force::Gravity => {
                let mut size = 0.0f64;
                for a in &w.bodies {
                    for b in &w.bodies {
                        if a.id != b.id {
                            let r = w.separation(a.id, b.id).length();
                            size = size.max(w.constants.g * a.mass / (r * w.constants.c * w.constants.c));
                        }
                    }
                }
                vec![Approximation::new("Newtonian gravity", "General relativity", size)]
            }
            Force::UniformGravity { source, .. } => {
                let size = w
                    .bodies
                    .iter()
                    .filter(|b| Some(b.id) != w.owner(source))
                    .map(|b| w.separation(b.id, source).length())
                    .fold(0.0, f64::max);
                let radius = w.owner(source).map_or(fs_core::constants::EARTH_RADIUS, |o| {
                    w.solid(o).round().unwrap_or(fs_core::constants::EARTH_RADIUS)
                });
                vec![Approximation::new("Uniform gravity", "F = Gm₁m₂/r²", 2.0 * size / radius)]
            }
            Force::Contact { .. } if w.sagging() > 0.0 => {
                vec![Approximation::new("Ground flat under each block", "Round ground", w.sagging())]
            }
            _ => vec![],
        }
    }
}

pub(crate) fn end(w: &World, anchor: Id) -> End {
    w.owner_index(anchor).map_or(End::Outside(anchor), End::Body)
}

/// From the owner's centre to the anchor.
pub(crate) fn arm(w: &World, anchor: Id) -> V3 {
    w.owner(anchor).map_or(V3::ZERO, |o| w.separation(anchor, o))
}

/// Inside this distance the smaller body is within the larger one, which is
/// treated as a uniform sphere.
fn edge(w: &World, a: usize, b: usize) -> f64 {
    let radius = |i: usize| w.bodies[i].solid.round().unwrap_or(0.0);
    radius(a).max(radius(b))
}

fn gravity(w: &World, a: usize, b: usize, sep: V3) -> V3 {
    let gmm = w.constants.g * w.bodies[a].mass * w.bodies[b].mass;
    let (r, edge) = (sep.length(), edge(w, a, b));
    #[cfg(feature = "sabotage")]
    if w.sabotage == Some(crate::step::Sabotage::WrongPower) {
        return -sep * (gmm / (r * r));
    }
    if r == 0.0 {
        V3::ZERO
    } else if r >= edge {
        -sep * (gmm / (r * r * r))
    } else {
        -sep * (gmm / (edge * edge * edge))
    }
}

fn square(x: f64) -> f64 {
    x * x
}
